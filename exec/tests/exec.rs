//! Closed-loop behavior of the executor over the chaos mock backend.
//!
//! Every test drives a real [`Executor`] on one thread and lets it park in the
//! mock driver's `submit_wait`, so the cooperative budget, the timing wheel, the
//! remote ticket inbox, the 1 Hz reclamation and the shutdown drain all run the
//! way production uses them. The mock clock advances one simulated millisecond
//! per loop step, which keeps the assertions deterministic and also lets the
//! whole file run under Miri's Tree Borrows checker.

#![expect(
  clippy::disallowed_methods,
  reason = "the test crosses a real thread boundary to exercise the cross-core wake and process path"
)]
use core::num::NonZeroU32;
use std::{
  cell::{Cell, RefCell},
  collections::VecDeque,
  future::{Future, poll_fn},
  pin::{Pin, pin},
  rc::Rc,
  sync::mpsc,
  task::{Context, Poll, Waker},
  thread,
  time::Duration,
};

use hio_exec::{
  Executor, JoinHandle, RECLAIM_INTERVAL_NS, SystemClock, cached_now_ns, set_backoff_from_profile,
  set_wall_clock_us, sleep, spawn_blocking, timeout, try_cached_now_ns, wall_clock_us, yield_now,
};
use hio_mock::{ChaosCfg, MockDriver, MockWake};
use hio_queue::backoff::{Backoff, BackoffCfg, active_cfg, set_cfg};
use hio_trait::{
  Cap, Clock, DriverCfg, ErrorKind, HardwareProfile, IoDriver, IoError, IoResult, LocalSpawn,
  ReclaimHook, RemoteWake, TcpDriver,
};

/// Tasks of the ping-pong test.
const PING_TASK_CNT: usize = 8;
/// Turns per ping-pong task; the total exceeds every cooperative budget.
const PING_TURN_CNT: usize = 24;

/// Reading the manual clock jumps to after the timer-free turn, before the delay
/// is armed.
const MANUAL_STEP_NS: u64 = 50_000_000;
/// Delay of the sleep armed after the timer-free turns.
const MANUAL_DELAY_NS: u64 = 20_000_000;

/// Clock jump that crosses every one of the 64 ticks of Level 0 while the wheel
/// holds no node, so its cursor must follow the jump before the next arm.
const LEVEL0_JUMP_NS: u64 = 100_000_000;
/// Delay of the sleep armed after the Level 0 jump.
const LEVEL0_DELAY_NS: u64 = 20_000_000;

/// Connected pairs of the concurrent read/write test.
const RW_PAIR_CNT: usize = 3;
/// Chunks written by each writer.
const RW_CHUNK_CNT: usize = 6;
/// Bytes in one written chunk.
const RW_CHUNK_LEN: usize = 16;
/// Receive capacity of one read.
const RW_READ_CAP: usize = 24;
/// Seed of the concurrent read/write chaos stream.
const RW_SEED: u64 = 0x5eed_1024_u64;

/// Seed of the reclamation chaos stream.
const RECLAIM_SEED: u64 = 0x1eaf_0001_u64;
/// Operations submitted to hold more than one 4KB page of mock slots; Miri
/// allocates a slightly smaller burst but still crosses one page.
#[cfg(miri)]
const RECLAIM_OP_CNT: usize = 68;
/// Operations submitted to hold more than one 4KB page of mock slots.
#[cfg(not(miri))]
const RECLAIM_OP_CNT: usize = 70;
/// Simulated time that crosses the executor's 1 Hz reclamation tick.
const RECLAIM_SLEEP: Duration = Duration::from_millis(1200);

/// Loop steps allowed while draining the abandoned operations of a driver.
const TICK_MAX: usize = 4096;

/// Ticks `driver` until no operation owns a slot.
fn tick_until_idle(driver: &MockDriver) {
  let mut spin = 0;
  while driver.live_slot_cnt() > 0 && spin < TICK_MAX {
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0, "abandoned operations must drain");
}

/// Reclaim hook that only counts how often the loop offers it a tick.
struct CountHook {
  /// Number of offered ticks.
  cnt: Rc<Cell<usize>>,
}

impl ReclaimHook for CountHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Clones `waker` on a fresh thread, so the returned waker uses the remote path.
fn remote_clone_of(waker: Waker) -> Waker {
  let (tx, rx) = mpsc::channel();
  thread::spawn(move || {
    let _ = tx.send(waker.clone());
  })
  .join()
  .expect("remote clone thread");
  rx.recv().expect("remote waker")
}

/// Waker kept inside a task that wakes it from its own destructor.
struct RemoteDropHook {
  /// Cross-thread waker kept by the task while it is suspended.
  waker: Waker,
  /// Number of destructor wakes observed by the test.
  cnt: Rc<Cell<usize>>,
}

impl Drop for RemoteDropHook {
  fn drop(&mut self) {
    self.waker.wake_by_ref();
    let owned = self.waker.clone();
    owned.wake();
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Coordination phase of [`RemoteDropFut`].
#[derive(Clone, Copy)]
enum FutPhase {
  /// Hand the first local waker to the test.
  HandOutWaker,
  /// Wait for the test to return a remote waker.
  InstallHook,
  /// Keep the remote waker until the future is dropped.
  Suspended,
}

/// Future that hands its own waker to the test, then holds a remote waker.
struct RemoteDropFut {
  /// Channel that carries the first local waker to the test.
  tx: mpsc::Sender<Waker>,
  /// Slot through which the test returns the remote waker.
  remote_slot: Rc<RefCell<Option<Waker>>>,
  /// Guard that wakes the remote waker when the future drops.
  hook: Option<RemoteDropHook>,
  /// Local self-waker kept to hold the task alive after it suspends.
  local: Option<Waker>,
  /// Whether this future keeps a local self-waker.
  keep_local: bool,
  /// Number of destructor wakes observed by the test.
  cnt: Rc<Cell<usize>>,
  /// Coordination phase of the future.
  phase: FutPhase,
}

impl Future for RemoteDropFut {
  type Output = ();

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
    let this = self.get_mut();
    match this.phase {
      FutPhase::HandOutWaker => {
        if this.keep_local {
          this.local = Some(cx.waker().clone());
        }
        let _ = this.tx.send(cx.waker().clone());
        this.phase = FutPhase::InstallHook;
      }
      FutPhase::InstallHook => {
        if let Some(waker) = this.remote_slot.borrow_mut().take() {
          this.hook = Some(RemoteDropHook {
            waker,
            cnt: Rc::clone(&this.cnt),
          });
          this.phase = FutPhase::Suspended;
        }
      }
      FutPhase::Suspended => {}
    }
    Poll::Pending
  }
}

/// Output probe that counts how often it is dropped.
struct DropProbe {
  /// Number of drops observed by the test.
  cnt: Rc<Cell<usize>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Action the future takes on its own join handle while it is being dropped.
#[derive(Clone, Copy)]
enum JoinAction {
  /// Drops the join handle.
  Drop,
  /// Cancels through the join handle.
  Cancel,
}

/// Future that drops or cancels its own join handle from its destructor.
struct SelfJoinFut {
  /// Slot holding this task's join handle.
  slot: Rc<RefCell<Option<JoinHandle<DropProbe>>>>,
  /// Slot that keeps the captured local waker alive outside the task.
  waker_slot: Rc<RefCell<Option<Waker>>>,
  /// Action applied to the join handle from the destructor.
  action: JoinAction,
  /// Output probe returned on the ready path.
  probe: Option<DropProbe>,
  /// Whether the first poll panics instead of returning.
  panic: bool,
}

impl Future for SelfJoinFut {
  type Output = DropProbe;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<DropProbe> {
    let this = self.get_mut();
    *this.waker_slot.borrow_mut() = Some(cx.waker().clone());
    if this.panic {
      panic!("self join panic");
    }
    Poll::Ready(this.probe.take().expect("output probe"))
  }
}

impl Drop for SelfJoinFut {
  fn drop(&mut self) {
    if let Some(join) = self.slot.borrow_mut().take() {
      match self.action {
        JoinAction::Drop => drop(join),
        JoinAction::Cancel => join.cancel(),
      }
    }
  }
}

/// Runs one self-join completion case and checks the immediate drop count.
fn run_self_join(action: JoinAction, panic: bool) {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let exec = Executor::with_driver_clock(driver);
  let drop_cnt = Rc::new(Cell::new(0_usize));
  let slot = Rc::new(RefCell::new(None::<JoinHandle<DropProbe>>));
  let waker_slot = Rc::new(RefCell::new(None::<Waker>));
  let join = exec.spawn(SelfJoinFut {
    slot: Rc::clone(&slot),
    waker_slot: Rc::clone(&waker_slot),
    action,
    probe: Some(DropProbe {
      cnt: Rc::clone(&drop_cnt),
    }),
    panic,
  });
  *slot.borrow_mut() = Some(join);
  exec.ctx().drive_until_idle();
  assert_eq!(
    drop_cnt.get(),
    1,
    "the output or the panicking future drops once"
  );
  let captured = waker_slot.borrow_mut().take().expect("captured waker");
  // The captured local waker keeps the cell alive, so the assertion above ran
  // before the completed task could be freed.
  assert_eq!(drop_cnt.get(), 1);
  drop(captured);
  exec.ctx().drive_until_idle();
  assert!(!exec.ctx().has_active());
  assert!(!exec.ctx().has_queued());
}

#[test]
fn coop_multi_task_ping_pong() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let exec = Executor::with_driver_clock(driver);
  let turn_cnt = Rc::new(Cell::new(0_usize));
  exec.block_on(async {
    let mut join_li = Vec::with_capacity(PING_TASK_CNT);
    for _ in 0..PING_TASK_CNT {
      let cnt = Rc::clone(&turn_cnt);
      join_li.push(exec.spawn(async move {
        for turn in 0..PING_TURN_CNT {
          if turn % 4 == 0 {
            sleep(Duration::from_millis(1)).await;
          }
          yield_now().await;
          cnt.set(cnt.get() + 1);
        }
      }));
    }
    for join in join_li {
      join.await.expect("ping-pong task");
    }
  });
  assert_eq!(turn_cnt.get(), PING_TASK_CNT * PING_TURN_CNT);
}

#[test]
fn mock_net_concurrent_rw_and_random_cancel() {
  let chaos = ChaosCfg::new(RW_SEED)
    .with_reorder_pct(30)
    .with_short_io_pct(35)
    .with_short_max_len(8)
    .with_zc_notif_delay_max(NonZeroU32::new(2).unwrap());
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("new driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let want = RW_CHUNK_CNT * RW_CHUNK_LEN;
  exec.block_on(async {
    let mut join_li = Vec::with_capacity(RW_PAIR_CNT * 2);
    for _ in 0..RW_PAIR_CNT {
      let (tx, rx) = driver.tcp_pair().expect("tcp pair");
      let write_drv = Rc::clone(&driver);
      join_li.push(exec.spawn(async move {
        for chunk in 0..RW_CHUNK_CNT {
          let byte = u8::try_from(chunk % 250 + 1).expect("byte fits");
          let data = [byte; RW_CHUNK_LEN];
          let mut off = 0;
          while off < data.len() {
            let (res, _buf) = write_drv.tcp_send(&tx, data[off..].to_vec()).await;
            let sent = res.expect("send");
            assert!(sent > 0, "a completed send must make progress");
            off += sent;
          }
        }
      }));
      let read_drv = Rc::clone(&driver);
      join_li.push(exec.spawn(async move {
        let mut got = 0;
        while got < want {
          let (res, _buf) = read_drv.tcp_recv(&rx, vec![0_u8; RW_READ_CAP]).await;
          let len = res.expect("recv");
          assert!(len > 0, "a completed receive must deliver bytes");
          got += len;
        }
        assert_eq!(got, want);
      }));
    }

    // One receiver is abandoned through its join handle, another through a
    // timeout; both leave an in-flight operation behind.
    let (_tx_abort, rx_abort) = driver.tcp_pair().expect("abort pair");
    let abort_drv = Rc::clone(&driver);
    let abort_join = exec.spawn(async move {
      let (_res, _buf) = abort_drv.tcp_recv(&rx_abort, vec![0_u8; 8]).await;
    });
    let (_tx_timeout, rx_timeout) = driver.tcp_pair().expect("timeout pair");
    let timeout_drv = Rc::clone(&driver);
    sleep(Duration::from_millis(2)).await;
    abort_join.abort();
    let raced = timeout(Duration::from_millis(2), async move {
      let (_res, _buf) = timeout_drv.tcp_recv(&rx_timeout, vec![0_u8; 8]).await;
    })
    .await;
    assert!(raced.is_err(), "the pending receive must time out");

    for join in join_li {
      join.await.expect("transfer task");
    }
  });
  drop(exec);
  tick_until_idle(&driver);
}

#[test]
fn external_thread_remote_wake_and_blocking() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  // The root future parks with no timer and no local work; only the waker
  // captured by the child thread can finish it.
  let (tx, rx) = mpsc::channel::<Waker>();
  let child = thread::spawn(move || {
    let waker = rx.recv().expect("root waker");
    waker.wake();
  });
  let mut sent = false;
  let out = exec.block_on(poll_fn(move |cx| {
    if sent {
      return Poll::Ready(7_u32);
    }
    sent = true;
    tx.send(cx.waker().clone()).expect("send root waker");
    Poll::Pending
  }));
  assert_eq!(out, 7);
  child.join().expect("external waker thread");

  // A blocking job reports back through the remote task waker of its awaiting
  // task, which also signals the loop through the ticket inbox.
  let out = exec.block_on(async {
    let join = exec.spawn(async { spawn_blocking(|| 20_u32).await.expect("job") + 1 });
    join.await.expect("blocking task")
  });
  assert_eq!(out, 21);

  // A wake handle used from another thread must report success.
  let wake = exec.local_wake();
  let child = thread::spawn(move || {
    for _ in 0..3 {
      wake.wake().expect("remote wake");
    }
  });
  child.join().expect("wake thread");

  // A root waker that outlives the executor must keep its signal alive and
  // signal nothing once the executor closed it.
  let late_waker = exec.block_on(poll_fn(|cx| Poll::Ready(cx.waker().clone())));
  drop(exec);
  let child = thread::spawn(move || {
    late_waker.wake_by_ref();
    late_waker.wake();
  });
  child.join().expect("late waker thread");
}

#[test]
fn reclaim_1hz_driver_and_hook() {
  // The driver itself never reclaims, so only the executor's 1 Hz call can.
  let chaos = ChaosCfg::new(RECLAIM_SEED).with_reclaim_every_tick(0);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("new driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let hook_cnt = Rc::new(Cell::new(0_usize));
  let id = exec.register_reclaim(Rc::new(CountHook {
    cnt: Rc::clone(&hook_cnt),
  }));
  let (tx, rx) = driver.tcp_pair().expect("tcp pair");
  exec.block_on(async {
    // Submitting the whole burst before polling it keeps more than one 4KB page
    // of slots live, so a page can become fully free afterwards.
    let mut fut_li: Vec<_> = (0..RECLAIM_OP_CNT)
      .map(|_| driver.tcp_send(&tx, vec![0_u8; 8]))
      .collect();
    assert!(
      driver.live_page_cnt() >= 2,
      "the burst must span more than one mock page"
    );
    for fut in &mut fut_li {
      let (res, _buf) = fut.await;
      res.expect("send");
    }
    // One receive keeps a slot of the first reused page alive, so only the
    // other, fully free page can be reclaimed.
    let pending = driver.tcp_recv(&rx, vec![0_u8; 8]);
    let mut pending = pin!(pending);
    let _ = pending
      .as_mut()
      .poll(&mut Context::from_waker(Waker::noop()));
    sleep(RECLAIM_SLEEP).await;
  });
  assert!(hook_cnt.get() >= 1, "the reclaim hook must run at 1 Hz");
  assert!(
    driver.reclaim_idle_cnt() > 0,
    "the executor must drive the driver reclamation"
  );
  assert!(exec.unregister_reclaim(id));
}

#[test]
fn exit_block_on_with_background_loop_and_drop_miri() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (_tx, rx) = driver.tcp_pair().expect("tcp pair");
  let (gate_tx, gate_rx) = mpsc::channel::<()>();
  let out = exec.block_on(async {
    // A background timer loop that never finishes on its own.
    exec.spawn(async {
      loop {
        sleep(Duration::from_millis(5)).await;
      }
    });
    // A background receive that never becomes ready.
    let recv_drv = Rc::clone(&driver);
    exec.spawn(async move {
      let (_res, _buf) = recv_drv.tcp_recv(&rx, vec![0_u8; 8]).await;
    });
    // A background blocking job parked on a gate released after this future
    // returned.
    exec.spawn(async move {
      let _ = spawn_blocking(move || {
        let _ = gate_rx.recv();
        0_u32
      })
      .await;
    });
    // Let every background task reach its suspended state before returning.
    sleep(Duration::from_millis(3)).await;
    99_u32
  });
  assert_eq!(out, 99);
  // Releasing the gate finishes the worker, so the executor can join it while
  // cancelling the tasks that still await it.
  drop(gate_tx);
  drop(exec);
  tick_until_idle(&driver);
}

#[cfg(panic = "unwind")]
#[test]
fn nested_block_on_reject() {
  use std::panic::{AssertUnwindSafe, catch_unwind};

  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let exec = Executor::with_driver_clock(driver);
  let panicked = catch_unwind(AssertUnwindSafe(|| {
    let _ = exec.block_on(async { exec.block_on(async { 1_u32 }) });
  }));
  assert!(panicked.is_err(), "a nested block_on must be rejected");
  // The re-entrancy flag is reset by its guard, so the executor stays usable.
  assert_eq!(exec.block_on(async { 42_u32 }), 42);
}

#[test]
fn system_clock_default_executor() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let exec = Executor::new(driver);
  // A default clock is anchored at construction, so its reading stays small.
  assert!(SystemClock::default().now_ns() < 60_000_000_000);
  let done = Rc::new(Cell::new(0_u32));
  let flag = Rc::clone(&done);
  exec.spawn_boxed(Box::pin(async move {
    yield_now().await;
    sleep(Duration::ZERO).await;
    flag.set(9);
  }));
  let join = exec.spawn(async { 5_u32 });
  let out = exec.block_on(async { join.await.expect("spawned task") });
  assert_eq!(out, 5);
  exec.ctx().drive_until_idle();
  assert_eq!(done.get(), 9);
  // The executor clock reports the context timeline, not the host clock.
  let before = Clock::now_ns(&exec);
  let after = before.saturating_add(5_000_000);
  exec.ctx().advance_time(after);
  assert_eq!(Clock::now_ns(&exec), after);
  assert!(exec.local_wake().wake().is_ok());
}

#[test]
fn release_local_last_remote_waker_in_drop() {
  // (a) The last owner reference goes away while the join handle still owns the
  // task, so the stage destructor itself wakes the remote waker it holds.
  {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
    let exec = Executor::with_driver_clock(driver);
    let (tx, rx) = mpsc::channel::<Waker>();
    let slot = Rc::new(RefCell::new(None::<Waker>));
    let drop_cnt = Rc::new(Cell::new(0_usize));
    let join = exec.spawn(RemoteDropFut {
      tx,
      remote_slot: Rc::clone(&slot),
      hook: None,
      local: None,
      keep_local: false,
      cnt: Rc::clone(&drop_cnt),
      phase: FutPhase::HandOutWaker,
    });
    exec.ctx().drive_until_idle();
    let local = rx.recv().expect("task waker");
    let remote = remote_clone_of(local);
    *slot.borrow_mut() = Some(remote.clone());
    let later = remote.clone();
    remote.wake();
    exec.ctx().drive_until_idle();
    // Releasing the join handle reaches `release_local_last` while the remote
    // waker inside the future is still alive.
    drop(join);
    assert_eq!(drop_cnt.get(), 1, "the future drops exactly once");
    assert!(!exec.ctx().has_active());
    assert!(!exec.ctx().has_queued());
    // A remote wake that arrives after the release must not re-queue the cell.
    later.wake();
    assert!(!exec.ctx().has_queued());
  }

  // (b) Shutdown consumes the stage of a live task, so the same destructor
  // wakes its remote waker while the core tears the task down.
  {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
    let exec = Executor::with_driver_clock(driver);
    let (tx, rx) = mpsc::channel::<Waker>();
    let slot = Rc::new(RefCell::new(None::<Waker>));
    let drop_cnt = Rc::new(Cell::new(0_usize));
    exec.spawn_boxed(Box::pin(RemoteDropFut {
      tx,
      remote_slot: Rc::clone(&slot),
      hook: None,
      local: None,
      keep_local: true,
      cnt: Rc::clone(&drop_cnt),
      phase: FutPhase::HandOutWaker,
    }));
    exec.ctx().drive_until_idle();
    let local = rx.recv().expect("task waker");
    let remote = remote_clone_of(local);
    *slot.borrow_mut() = Some(remote.clone());
    let later = remote.clone();
    remote.wake();
    exec.ctx().drive_until_idle();
    {
      let _guard = exec.enter();
      exec.ctx().shutdown_active();
    }
    assert_eq!(drop_cnt.get(), 1, "shutdown drops the live future once");
    assert!(!exec.ctx().has_active());
    assert!(!exec.ctx().has_queued());
    later.wake();
    assert!(!exec.ctx().has_queued());
  }
}

#[test]
fn complete_drop_cancels_or_drops_own_join() {
  run_self_join(JoinAction::Drop, false);
  run_self_join(JoinAction::Cancel, false);
  #[cfg(panic = "unwind")]
  {
    run_self_join(JoinAction::Drop, true);
    run_self_join(JoinAction::Cancel, true);
  }
}

#[test]
fn register_reclaim_erased_rc_dyn() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let exec = Executor::with_driver_clock(driver);
  let hook_cnt = Rc::new(Cell::new(0_usize));
  let hook: Rc<dyn ReclaimHook> = Rc::new(CountHook {
    cnt: Rc::clone(&hook_cnt),
  });
  let id = exec.register_reclaim(hook);
  let start_ns = exec.ctx().now_ns();
  exec.ctx().advance_time(start_ns + RECLAIM_INTERVAL_NS / 2);
  assert_eq!(hook_cnt.get(), 0, "half an interval fires nothing");
  exec.ctx().advance_time(start_ns + RECLAIM_INTERVAL_NS);
  assert_eq!(hook_cnt.get(), 1, "the erased hook fires at 1 Hz");
  exec.ctx().advance_time(start_ns + 2 * RECLAIM_INTERVAL_NS);
  assert_eq!(hook_cnt.get(), 2, "the hook keeps firing every interval");
  assert!(exec.unregister_reclaim(id));
}

#[test]
fn self_waking_root_fair_io_harvest() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (tx, rx) = driver.tcp_pair().expect("tcp pair");
  let send_drv = Rc::clone(&driver);
  let recv_drv = Rc::clone(&driver);
  let got = exec.block_on(async move {
    let send = send_drv.tcp_send(&tx, vec![0x5a_u8; 4]);
    let recv = recv_drv.tcp_recv(&rx, vec![0_u8; 8]);
    let mut send = pin!(send);
    let mut recv = pin!(recv);
    let mut sent = false;
    poll_fn(|cx| {
      if !sent && let Poll::Ready((res, _buf)) = send.as_mut().poll(cx) {
        res.expect("send");
        sent = true;
      }
      match recv.as_mut().poll(cx) {
        Poll::Ready((res, buf)) => {
          let len = res.expect("recv");
          assert_eq!(buf, [0x5a_u8; 4]);
          Poll::Ready(len)
        }
        Poll::Pending => {
          // Keep the root hot: without the cooperative spin bound the loop
          // would never harvest the queued completion.
          cx.waker().wake_by_ref();
          Poll::Pending
        }
      }
    })
    .await
  });
  assert_eq!(got, 4);
}

/// Clock the test moves by hand, so a turn that skips its clock read leaves the
/// wheel reading behind without waiting on the host clock.
struct ManualClock(Rc<Cell<u64>>);

impl Clock for ManualClock {
  fn now_ns(&self) -> u64 {
    self.0.get()
  }
}

/// Wraps a [`ManualClock`] and counts every reading the loop asks for.
struct CountingClock {
  /// Hand-moved reading.
  clock: ManualClock,
  /// Readings served so far.
  read_cnt: Rc<Cell<usize>>,
}

impl Clock for CountingClock {
  fn now_ns(&self) -> u64 {
    self.read_cnt.set(self.read_cnt.get() + 1);
    self.clock.now_ns()
  }
}

/// Reclaim hook that counts its ticks and wakes the root future.
struct WakeCountHook {
  /// Number of ticks offered so far.
  tick_cnt: Rc<Cell<usize>>,
  /// Waker of the root future, empty until the root registers itself.
  root: Rc<RefCell<Option<Waker>>>,
}

impl ReclaimHook for WakeCountHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.tick_cnt.set(self.tick_cnt.get() + 1);
    let waker = self.root.borrow().clone();
    if let Some(waker) = waker {
      waker.wake();
    }
  }
}

/// Clock readings a due reclaim tick may cost before the loop parks.
///
/// The zero-timeout branch used to read the clock once per skipped turn, so the
/// timer-free stretch of 63 turns cost about 65 readings.
const DUE_TICK_READ_MAX: usize = 8;
/// Reading the counting clock jumps to inside the spawned task, leaving the
/// reclaim tick armed at construction already due.
const DUE_TICK_JUMP_NS: u64 = 2 * RECLAIM_INTERVAL_NS;

#[test]
fn sleep_armed_after_a_timer_free_turn_keeps_its_delay() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let now = Rc::new(Cell::new(0_u64));
  let exec = Executor::with_clock(driver, ManualClock(Rc::clone(&now)));
  let done = Rc::new(Cell::new(false));
  let flag = Rc::clone(&done);
  exec.spawn_boxed(Box::pin(async move {
    // A turn that only yields arms nothing, so the executor skips its clock read
    // and the wheel reading stays at zero.
    yield_now().await;
    sleep(Duration::from_nanos(MANUAL_DELAY_NS)).await;
    flag.set(true);
  }));
  assert_eq!(exec.poll_step(1).expect("yield turn").polled, 1);
  // The clock jumps while the wheel still reads zero, which is what a busy loop
  // or a long park leaves behind.
  now.set(MANUAL_STEP_NS);
  assert_eq!(exec.poll_step(1).expect("arming turn").polled, 1);
  assert!(
    !done.get(),
    "the armed delay must not fire before it is due"
  );
  // A quarter of the delay has passed: a deadline resolved against the stale
  // reading would already have fired here.
  now.set(MANUAL_STEP_NS + MANUAL_DELAY_NS / 4);
  exec.poll_step(1).expect("partial turn");
  assert!(
    !done.get(),
    "a delay armed after a timer-free turn must keep its full length"
  );
  now.set(MANUAL_STEP_NS + MANUAL_DELAY_NS);
  exec.poll_step(1).expect("expiry turn");
  assert!(
    done.get(),
    "the delay must expire on its refreshed deadline"
  );
}

#[test]
fn jump_past_level_zero_keeps_a_relative_delay() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let now = Rc::new(Cell::new(0_u64));
  let exec = Executor::with_clock(driver, ManualClock(Rc::clone(&now)));
  let done = Rc::new(Cell::new(false));
  let flag = Rc::clone(&done);
  exec.spawn_boxed(Box::pin(async move {
    // A turn that only yields arms nothing, so the executor skips its clock read.
    yield_now().await;
    sleep(Duration::from_nanos(LEVEL0_DELAY_NS)).await;
    flag.set(true);
  }));
  assert_eq!(exec.poll_step(1).expect("yield turn").polled, 1);
  // The clock crosses all 64 ticks of Level 0 while the wheel still reads zero.
  // Arming against that stale cursor would place the node in a Level 1 slot whose
  // deadline already passed, so the reported deadline would be behind the clock.
  now.set(LEVEL0_JUMP_NS);
  let armed = exec.poll_step(1).expect("arming turn");
  assert_eq!(armed.polled, 1);
  assert_eq!(
    armed.next_user_deadline_ns,
    Some(LEVEL0_JUMP_NS + LEVEL0_DELAY_NS),
    "the arm must place the node against the jumped cursor"
  );
  assert!(
    !done.get(),
    "the armed delay must not fire before it is due"
  );
  now.set(LEVEL0_JUMP_NS + LEVEL0_DELAY_NS / 4);
  exec.poll_step(1).expect("partial turn");
  assert!(
    !done.get(),
    "a delay armed after a Level 0 jump must keep its full length"
  );
  now.set(LEVEL0_JUMP_NS + LEVEL0_DELAY_NS);
  exec.poll_step(1).expect("expiry turn");
  assert!(done.get(), "the delay must expire on its placed deadline");
}

#[test]
fn block_on_parks_for_a_delay_armed_after_a_level_zero_jump() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  // Apart from the explicit jump above, the backend clock only moves inside
  // `submit_wait`, so the loop reaches the sleep deadline exactly when it parks
  // instead of spinning on a due deadline.
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    // A turn that only yields leaves the wheel reading stale.
    yield_now().await;
    driver.advance_clock(Duration::from_nanos(LEVEL0_JUMP_NS));
    sleep(Duration::from_nanos(LEVEL0_DELAY_NS)).await;
  });
  assert_eq!(
    driver.now_ns(),
    LEVEL0_JUMP_NS + LEVEL0_DELAY_NS,
    "the loop must sleep through the whole delay instead of spinning"
  );
}

#[test]
fn park_advances_to_a_due_reclaim_tick_instead_of_spinning() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let now = Rc::new(Cell::new(0_u64));
  let read_cnt = Rc::new(Cell::new(0_usize));
  let exec = Executor::with_clock(
    driver,
    CountingClock {
      clock: ManualClock(Rc::clone(&now)),
      read_cnt: Rc::clone(&read_cnt),
    },
  );
  let tick_cnt = Rc::new(Cell::new(0_usize));
  let root = Rc::new(RefCell::new(None::<Waker>));
  let id = exec.register_reclaim(Rc::new(WakeCountHook {
    tick_cnt: Rc::clone(&tick_cnt),
    root: Rc::clone(&root),
  }));
  // Registration belongs to the setup; count only the readings the loop issues.
  read_cnt.set(0);
  // The child runs after this turn already sampled the clock, so the wheel keeps
  // its old reading while the context reclaim tick falls due behind it.
  let jump_now = Rc::clone(&now);
  exec.spawn(async move {
    jump_now.set(DUE_TICK_JUMP_NS);
  });
  exec.block_on(poll_fn(|cx| {
    if tick_cnt.get() > 0 {
      return Poll::Ready(());
    }
    *root.borrow_mut() = Some(cx.waker().clone());
    Poll::Pending
  }));
  assert_eq!(
    tick_cnt.get(),
    1,
    "the due reclaim tick must run before the loop parks"
  );
  assert!(
    read_cnt.get() <= DUE_TICK_READ_MAX,
    "a due reclaim tick must not cost one clock read per skipped turn: {} reads",
    read_cnt.get()
  );
  assert!(exec.unregister_reclaim(id));
}

/// A built runtime hands the profile's spin and yield depths to the
/// process-wide backoff that every hot path reads through `Backoff::new`.
#[test]
fn profile_backoff_reaches_the_process_cfg() {
  // A depth no host derives by default, so the lazily probed value cannot make
  // this assertion pass by coincidence.
  let profile = HardwareProfile::default().with_backoff(3, 2);
  // The word is process-wide, so put the previous value back before asserting;
  // the other tests in this binary run in parallel and may build a backoff.
  let saved = active_cfg();
  set_backoff_from_profile(&profile);
  let applied_cfg = active_cfg();
  // The constructor every hot path uses now follows the applied profile.
  let mut applied = Backoff::new();
  let mut expected = Backoff::with_profile(3, 2);
  let mut same = true;
  for _ in 0..6 {
    same &= applied.is_done() == expected.is_done();
    applied.snooze();
    expected.snooze();
  }
  let done = applied.is_done();
  set_cfg(saved);
  // The profile counts two yield steps after three spins, so the sequence ends
  // at step index four.
  assert_eq!(applied_cfg, BackoffCfg::with_profile(3, 2));
  assert!(same, "the applied profile must drive `Backoff::new`");
  assert!(done, "the applied profile must reach its budget");
}

/// Test driver wrapper that injects scripted `submit_wait` errors and clock steps.
struct FaultDriver {
  inner: Rc<MockDriver>,
  err_li: RefCell<VecDeque<ErrorKind>>,
  clock_now: Option<Rc<Cell<u64>>>,
  park_step_ns: Cell<u64>,
  park_wake: RefCell<Option<Waker>>,
}

impl FaultDriver {
  fn new(inner: Rc<MockDriver>) -> Self {
    Self {
      inner,
      err_li: RefCell::new(VecDeque::new()),
      clock_now: None,
      park_step_ns: Cell::new(0),
      park_wake: RefCell::new(None),
    }
  }

  fn with_manual_clock(inner: Rc<MockDriver>, clock_now: Rc<Cell<u64>>) -> Self {
    Self {
      inner,
      err_li: RefCell::new(VecDeque::new()),
      clock_now: Some(clock_now),
      park_step_ns: Cell::new(0),
      park_wake: RefCell::new(None),
    }
  }
}

impl IoDriver for FaultDriver {
  type Wake = MockWake;

  const CAP: Cap = MockDriver::CAP;

  #[inline]
  fn cap(&self) -> Cap {
    self.inner.cap()
  }

  fn flush_submit(&self) -> IoResult<usize> {
    self.inner.flush_submit()
  }

  fn submit_wait(&self, timeout: Option<Duration>) -> IoResult<usize> {
    if let Some(kind) = self.err_li.borrow_mut().pop_front() {
      return Err(IoError::new(kind));
    }
    let step = self.park_step_ns.get();
    if step > 0 {
      if let Some(now) = &self.clock_now {
        now.set(now.get().saturating_add(step));
      }
      if let Some(waker) = self.park_wake.borrow_mut().take() {
        waker.wake();
      }
      return Ok(1);
    }
    self.inner.submit_wait(timeout)
  }

  fn reclaim_idle(&self) {
    self.inner.reclaim_idle();
  }

  fn local_wake(&self) -> Self::Wake {
    self.inner.local_wake()
  }
}

/// Fatal driver errors must abort `try_block_on` immediately instead of looping,
/// while `ErrorKind::Interrupted` is retried.
#[test]
fn try_block_on_fails_fast_on_non_interrupted_driver_error() {
  let (mock, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let driver = Rc::new(FaultDriver::new(mock));
  driver.err_li.borrow_mut().push_back(ErrorKind::Interrupted);
  driver.err_li.borrow_mut().push_back(ErrorKind::OutOfMemory);
  let exec = Executor::new(Rc::clone(&driver));
  let res = exec.try_block_on(poll_fn::<(), _>(|_| Poll::Pending));
  assert_eq!(
    res.expect_err("fatal driver error must return Err").kind(),
    ErrorKind::OutOfMemory
  );
  assert!(
    driver.err_li.borrow().is_empty(),
    "Interrupted must be retried and OutOfMemory must stop immediately"
  );
}

/// Consecutive short parks (< 10ms) keep extrapolating from the pinned wall anchor,
/// while a single long park (>= 10ms) marks the wall clock stale for resync.
#[test]
fn wall_clock_skips_resync_on_short_parks_and_resyncs_on_long_park() {
  const ANCHOR_US: u64 = 1_000_000_000;
  const SHORT_PARK_NS: u64 = 2_000_000;
  const LONG_PARK_NS: u64 = 12_000_000;
  let (mock, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let now = Rc::new(Cell::new(0_u64));
  let driver = Rc::new(FaultDriver::with_manual_clock(mock, Rc::clone(&now)));
  let exec = Executor::with_clock(Rc::clone(&driver), ManualClock(Rc::clone(&now)));

  exec.block_on(async {
    set_wall_clock_us(ANCHOR_US);
    driver.park_step_ns.set(SHORT_PARK_NS);

    // Six consecutive 2ms parks total 12ms elapsed, yet each park stays below 10ms.
    for _ in 0..6 {
      let mut parked = false;
      poll_fn(|cx| {
        if parked {
          return Poll::Ready(());
        }
        parked = true;
        *driver.park_wake.borrow_mut() = Some(cx.waker().clone());
        Poll::Pending
      })
      .await;
      let expected_us = ANCHOR_US + now.get() / 1_000;
      assert_eq!(
        wall_clock_us(),
        expected_us,
        "short parks below 10ms must extrapolate without resyncing from SystemTime"
      );
    }

    // A single 12ms park exceeds the threshold and triggers resync from SystemTime.
    #[cfg(not(miri))]
    {
      driver.park_step_ns.set(LONG_PARK_NS);
      let mut parked = false;
      poll_fn(|cx| {
        if parked {
          return Poll::Ready(());
        }
        parked = true;
        *driver.park_wake.borrow_mut() = Some(cx.waker().clone());
        Poll::Pending
      })
      .await;
      let resynced = wall_clock_us();
      let extrapolated = ANCHOR_US + now.get() / 1_000;
      assert_ne!(
        resynced, extrapolated,
        "a park >= 10ms must mark the wall clock stale and resync from SystemTime"
      );
    }
    #[cfg(miri)]
    let _ = LONG_PARK_NS;
  });
}

/// A timer-free busy loop still refreshes `cached_now_ns()` on the 1/64 sample turn.
#[test]
fn timer_free_busy_loop_refreshes_cached_now_ns() {
  assert_eq!(try_cached_now_ns(), None);
  let (mock, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let now = Rc::new(Cell::new(100_u64));
  let exec = Executor::with_clock(mock, ManualClock(Rc::clone(&now)));
  let max_seen = exec.block_on(async {
    let mut max_ns = cached_now_ns();
    for step in 1..=140_u64 {
      now.set(step * 1_000);
      yield_now().await;
      let cur = cached_now_ns();
      assert!(cur >= max_ns, "cached_now_ns must stay monotonic");
      max_ns = cur;
    }
    max_ns
  });
  assert!(
    max_seen >= 64_000,
    "timer-free busy loop must refresh cached_now_ns at least once per 64 turns, got {max_seen}"
  );
}
