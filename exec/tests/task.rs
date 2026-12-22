//! Behavior of the task header, biased references and dual-path wakers.
//!
//! Every future embeds an [`OwnerDrop`] that fails the test when it is dropped
//! off its birth thread, so the assertions prove the `!Send` future always dies
//! on the owner core even when other threads hold remote wakers.

#![expect(
  clippy::disallowed_methods,
  reason = "the test crosses a real thread boundary to exercise cross-core wake paths"
)]
use std::{
  cell::{Cell, RefCell},
  future::Future,
  marker::PhantomData,
  mem::offset_of,
  pin::Pin,
  ptr::{NonNull, from_ref},
  rc::Rc,
  sync::mpsc,
  task::{Context, Poll, RawWaker, RawWakerVTable, Waker},
  thread,
};

use hio_exec::{
  ExecError, RawTask, TaskHdr, TaskSched, TaskWakeRef, WakeDrainQueue, WakeReturn, current_owner_id,
};
use hio_slab::LinkTarget;
use hio_trait::{DropReturn, DropTicket, WakeSink};

/// Threads used by the remote-reference stress test.
#[cfg(miri)]
const THREAD_CNT: usize = 3;
/// Threads used by the remote-reference stress test.
#[cfg(not(miri))]
const THREAD_CNT: usize = 4;

/// Tasks used by the remote-reference stress test.
#[cfg(miri)]
const TASK_CNT: usize = 2;
/// Tasks used by the remote-reference stress test.
#[cfg(not(miri))]
const TASK_CNT: usize = 8;

/// Operations per task per thread in the stress test.
#[cfg(miri)]
const OP_CNT: usize = 12;
/// Operations per task per thread in the stress test.
#[cfg(not(miri))]
const OP_CNT: usize = 64;

// ---------------------------------------------------------------------------
// Future-side drop probe
// ---------------------------------------------------------------------------

/// Records that a future was dropped on the thread that created it.
struct OwnerDrop {
  birth: u64,
  cnt: &'static Cell<usize>,
}

impl OwnerDrop {
  fn new(cnt: &'static Cell<usize>) -> Self {
    Self {
      birth: current_owner_id(),
      cnt,
    }
  }
}

impl Drop for OwnerDrop {
  fn drop(&mut self) {
    assert_eq!(
      current_owner_id(),
      self.birth,
      "the !Send future must drop on its birth thread"
    );
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Reclaims the leaked drop counter when the test ends.
struct CntGuard(&'static Cell<usize>);

impl Drop for CntGuard {
  fn drop(&mut self) {
    let ptr = from_ref(self.0).cast_mut();
    // SAFETY: the counter came from `Box::leak` in this test, and every future
    // that bumped it was dropped before this guard.
    unsafe { drop(Box::from_raw(ptr)) };
  }
}

/// Leaks a fresh owner-side drop counter and a guard reclaiming it.
fn leak_cnt() -> (&'static Cell<usize>, CntGuard) {
  let cnt: &'static Cell<usize> = Box::leak(Box::new(Cell::new(0)));
  (cnt, CntGuard(cnt))
}

/// Future that returns one fixed value on the first poll.
struct ReadyFut {
  out: i32,
  _drop: OwnerDrop,
}

impl Future for ReadyFut {
  type Output = i32;

  fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<i32> {
    Poll::Ready(self.out)
  }
}

/// `!Send` output probe that counts its drops on the owner thread.
struct OutProbe {
  birth: u64,
  cnt: &'static Cell<usize>,
  _marker: PhantomData<Rc<()>>,
}

impl OutProbe {
  fn new(cnt: &'static Cell<usize>) -> Self {
    Self {
      birth: current_owner_id(),
      cnt,
      _marker: PhantomData,
    }
  }
}

impl Drop for OutProbe {
  fn drop(&mut self) {
    assert_eq!(
      current_owner_id(),
      self.birth,
      "the !Send output must drop on its birth thread"
    );
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Future that returns a shared `!Send` output on the first poll.
struct ReadyRcFut {
  out: Rc<OutProbe>,
  _drop: OwnerDrop,
}

impl Future for ReadyRcFut {
  type Output = Rc<OutProbe>;

  fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Rc<OutProbe>> {
    Poll::Ready(Rc::clone(&self.out))
  }
}

/// Future that never completes.
struct PendingFut {
  _drop: OwnerDrop,
}

impl Future for PendingFut {
  type Output = ();

  fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
    Poll::Pending
  }
}

/// Future that completes once `open` is set.
struct GateFut {
  open: Rc<Cell<bool>>,
  _drop: OwnerDrop,
}

impl Future for GateFut {
  type Output = ();

  fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
    if self.open.get() {
      Poll::Ready(())
    } else {
      Poll::Pending
    }
  }
}

/// Future that panics on the first poll.
struct PanicFut {
  _drop: OwnerDrop,
}

impl Future for PanicFut {
  type Output = ();

  fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
    panic!("test panic");
  }
}

// ---------------------------------------------------------------------------
// Test scheduler and ready queue
// ---------------------------------------------------------------------------

/// Owner-side ready queue shared with the test scheduler.
#[derive(Default)]
struct SchedCell {
  ready: RefCell<Vec<NonNull<TaskHdr>>>,
  schedule_cnt: Cell<usize>,
}

/// Test scheduler that queues tasks and forwards tickets to a real inbox.
#[derive(Clone)]
struct TestSched {
  cell: &'static SchedCell,
  ret: WakeReturn,
}

// SAFETY: `schedule_local` only runs on the owner thread, which owns `cell`,
// and `send_remote_ticket` only touches `ret`, which is `Send + Sync`.
unsafe impl Send for TestSched {}
// SAFETY: the `Cell` and `RefCell` payload is only reached from the owner
// thread; a remote thread only ever calls `send_remote_ticket`.
unsafe impl Sync for TestSched {}

impl TaskSched for TestSched {
  fn schedule_local(&self, hdr: NonNull<TaskHdr>) {
    self.cell.ready.borrow_mut().push(hdr);
    self.cell.schedule_cnt.set(self.cell.schedule_cnt.get() + 1);
  }

  fn send_remote_ticket(&self, ticket: DropTicket) -> Result<(), DropTicket> {
    self.ret.send_ticket(ticket)
  }
}

/// Reclaims the leaked ready queue when the test ends.
struct CellGuard(&'static SchedCell);

impl Drop for CellGuard {
  fn drop(&mut self) {
    let ptr = from_ref(self.0).cast_mut();
    // SAFETY: the queue came from `Box::leak` in this test, and every scheduler
    // holding a reference was dropped before this guard.
    unsafe { drop(Box::from_raw(ptr)) };
  }
}

/// Leaks a fresh ready queue and a guard reclaiming it.
fn leak_cell() -> (&'static SchedCell, CellGuard) {
  let cell: &'static SchedCell = Box::leak(Box::new(SchedCell::default()));
  (cell, CellGuard(cell))
}

/// Builds a scheduler bound to `cell` and the sink's ticket inbox.
fn sched(cell: &'static SchedCell, sink: &WakeDrainQueue) -> TestSched {
  TestSched {
    cell,
    ret: sink.drop_return(),
  }
}

/// Scheduler that signals the drop of its cell-resident instance.
///
/// Clones made by `send_remote_ticket_task` carry no sender, so exactly one
/// token ever reaches the channel: the one sent when the cell is freed.
struct ProbeSched {
  sched: TestSched,
  tx: Option<mpsc::Sender<()>>,
}

impl Clone for ProbeSched {
  fn clone(&self) -> Self {
    Self {
      sched: self.sched.clone(),
      tx: None,
    }
  }
}

impl Drop for ProbeSched {
  fn drop(&mut self) {
    if let Some(tx) = self.tx.take() {
      let _ = tx.send(());
    }
  }
}

impl TaskSched for ProbeSched {
  fn schedule_local(&self, hdr: NonNull<TaskHdr>) {
    self.sched.schedule_local(hdr);
  }

  fn send_remote_ticket(&self, ticket: DropTicket) -> Result<(), DropTicket> {
    self.sched.send_remote_ticket(ticket)
  }
}

/// Increments the leaked counter carried by a test ticket.
unsafe fn count_ticket(ptr: NonNull<()>) {
  // SAFETY: every ticket in this test carries a leaked owner-side counter.
  let cnt = unsafe { &*ptr.cast::<Cell<usize>>().as_ptr() };
  cnt.set(cnt.get() + 1);
}

/// Builds a ticket that bumps `cnt` once it runs on the owner thread.
fn count_ticket_of(cnt: &'static Cell<usize>) -> DropTicket {
  // SAFETY: the leaked counter outlives the ticket and the ticket only runs on
  // the owner thread.
  unsafe { DropTicket::new(NonNull::from(cnt).cast::<()>(), count_ticket) }
}

/// Executes every ticket waiting in the inbox on the owner thread.
fn drain(sink: &WakeDrainQueue) -> usize {
  sink.drain_ticket_li(|ticket| {
    // SAFETY: the sink lives on the owner thread that created it.
    unsafe { ticket.exec_on_owner() };
  })
}

/// Drains tickets and polls every queued task until both are empty.
fn run_ready(cell: &SchedCell, sink: &WakeDrainQueue) {
  loop {
    drain(sink);
    let hdr = cell.ready.borrow_mut().pop();
    let Some(hdr) = hdr else {
      if drain(sink) == 0 {
        break;
      }
      continue;
    };
    // SAFETY: every queue entry owns exactly one reference transferred by
    // `schedule_local`, so the handle may adopt it and consume it by polling.
    let task = unsafe { RawTask::from_raw(hdr) };
    task.poll_once();
  }
  drain(sink);
}

/// Clones every local waker from a fresh thread so it becomes a remote waker.
fn clone_remote_li(waker_li: &[Waker]) -> Vec<Waker> {
  thread::scope(|scope| {
    let mut handle_li = Vec::new();
    for waker in waker_li {
      handle_li.push(scope.spawn(move || waker.clone()));
    }
    handle_li
      .into_iter()
      .map(|handle| handle.join().unwrap())
      .collect()
  })
}

/// Drops every remote waker on a fresh thread.
fn drop_on_thread(remote_li: Vec<Waker>) {
  thread::scope(|scope| {
    for waker in remote_li {
      scope.spawn(move || drop(waker));
    }
  });
}

/// Builds a detached pending task and its local waker.
fn pending_task(
  cnt: &'static Cell<usize>,
  cell: &'static SchedCell,
  sink: &WakeDrainQueue,
) -> (RawTask, Waker) {
  let task = RawTask::new_detached(
    PendingFut {
      _drop: OwnerDrop::new(cnt),
    },
    sched(cell, sink),
  );
  let waker = task.waker();
  (task, waker)
}

// ---------------------------------------------------------------------------
// Counting waker
// ---------------------------------------------------------------------------

/// Increments the leaked counter carried by a counting waker.
fn count_inc(data: *const ()) {
  // SAFETY: the payload is a leaked owner-side counter.
  let cnt = unsafe { &*data.cast::<Cell<usize>>() };
  cnt.set(cnt.get() + 1);
}

unsafe fn count_clone(data: *const ()) -> RawWaker {
  RawWaker::new(data, &COUNT_VTABLE)
}

unsafe fn count_wake(data: *const ()) {
  count_inc(data);
}

unsafe fn count_wake_by_ref(data: *const ()) {
  count_inc(data);
}

unsafe fn count_drop(_data: *const ()) {}

static COUNT_VTABLE: RawWakerVTable =
  RawWakerVTable::new(count_clone, count_wake, count_wake_by_ref, count_drop);

/// Builds a waker that increments `cnt` on every wake and is never freed.
fn count_waker(cnt: &'static Cell<usize>) -> Waker {
  // SAFETY: the payload is a leaked counter that outlives the waker.
  unsafe { Waker::from_raw(RawWaker::new(from_ref(cnt).cast::<()>(), &COUNT_VTABLE)) }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn task_cell_address_is_stable_across_poll_and_wake() {
  let (cnt, _cnt_guard) = leak_cnt();
  let (cell, _guard) = leak_cell();
  let sink = WakeDrainQueue::new();
  let (task, waker) = pending_task(cnt, cell, &sink);
  let hdr = task.hdr_ptr();

  // One poll consumes the queue reference but the waker keeps the cell alive.
  task.poll_once();
  let probe = TaskWakeRef::try_from_waker(&waker).expect("owner waker");
  assert_eq!(probe.hdr_ptr(), hdr);
  drop(probe);

  // A local wake re-queues the same cell, and a full drive round must not move
  // it either.
  waker.wake_by_ref();
  run_ready(cell, &sink);
  let probe = TaskWakeRef::try_from_waker(&waker).expect("owner waker");
  assert_eq!(probe.hdr_ptr(), hdr);
  drop(probe);

  drop(waker);
  drop(sink);
}

#[test]
fn active_link_offset_matches_header() {
  assert_eq!(
    <TaskHdr as LinkTarget>::NODE_OFFSET,
    offset_of!(TaskHdr, active_node)
  );
}

#[test]
fn ready_pair_output() {
  let (cnt, _cnt) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  let (run, join) = RawTask::new(
    ReadyFut {
      out: 7,
      _drop: OwnerDrop::new(cnt),
    },
    sched(cell, &sink),
  );
  run.poll_once();
  assert!(join.is_done());
  let mut cx = Context::from_waker(Waker::noop());
  assert_eq!(join.poll_output::<i32>(&mut cx), Poll::Ready(Ok(7)));
  assert_eq!(
    join.poll_output::<i32>(&mut cx),
    Poll::Ready(Err(ExecError::Closed))
  );
  drop(join);
  assert_eq!(cnt.get(), 1);
  assert!(!sink.has_pending());
  assert_eq!(cell.schedule_cnt.get(), 0);
}

#[test]
fn join_awaiter_wake() {
  let (cnt, _cnt) = leak_cnt();
  let (woke, _woke) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  let open = Rc::new(Cell::new(false));
  let (run, join) = RawTask::new(
    GateFut {
      open: Rc::clone(&open),
      _drop: OwnerDrop::new(cnt),
    },
    sched(cell, &sink),
  );
  run.poll_once();
  let counter = count_waker(woke);
  let mut cx = Context::from_waker(&counter);
  assert_eq!(join.poll_output::<()>(&mut cx), Poll::Pending);
  open.set(true);
  let waker = join.waker();
  waker.wake();
  run_ready(cell, &sink);
  assert_eq!(woke.get(), 1);
  assert_eq!(join.poll_output::<()>(&mut cx), Poll::Ready(Ok(())));
  drop(counter);
  drop(join);
  assert_eq!(cnt.get(), 1);
}

#[test]
fn cancel_before_poll() {
  let (cnt, _cnt) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  let (run, join) = RawTask::new(
    PendingFut {
      _drop: OwnerDrop::new(cnt),
    },
    sched(cell, &sink),
  );
  run.schedule();
  join.cancel();
  run_ready(cell, &sink);
  assert_eq!(cell.schedule_cnt.get(), 1, "exactly one queue entry");
  assert!(join.is_done());
  let mut cx = Context::from_waker(Waker::noop());
  assert_eq!(
    join.poll_output::<()>(&mut cx),
    Poll::Ready(Err(ExecError::Cancelled))
  );
  drop(join);
  assert_eq!(cnt.get(), 1);
}

#[test]
fn cancel_completed_is_noop() {
  let (cnt, _cnt) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  let (run, join) = RawTask::new(
    ReadyFut {
      out: 3,
      _drop: OwnerDrop::new(cnt),
    },
    sched(cell, &sink),
  );
  run.poll_once();
  join.cancel();
  let mut cx = Context::from_waker(Waker::noop());
  assert_eq!(join.poll_output::<i32>(&mut cx), Poll::Ready(Ok(3)));
  drop(join);
  assert_eq!(cnt.get(), 1);
  assert_eq!(cell.schedule_cnt.get(), 0);
}

#[cfg(panic = "unwind")]
#[test]
fn panic_marks_output() {
  let (cnt, _cnt) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  let (run, join) = RawTask::new(
    PanicFut {
      _drop: OwnerDrop::new(cnt),
    },
    sched(cell, &sink),
  );
  run.poll_once();
  let mut cx = Context::from_waker(Waker::noop());
  assert_eq!(
    join.poll_output::<()>(&mut cx),
    Poll::Ready(Err(ExecError::Panicked))
  );
  drop(join);
  assert_eq!(cnt.get(), 1);
}

#[test]
fn stress_mixed_remote_op() {
  let (cnt, _cnt) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  let mut task_li = Vec::new();
  let mut waker_li = Vec::new();
  for _ in 0..TASK_CNT {
    let (task, waker) = pending_task(cnt, cell, &sink);
    task_li.push(task);
    waker_li.push(waker);
  }
  let remote_li = thread::scope(|scope| {
    let mut handle_li = Vec::new();
    for tid in 0..THREAD_CNT {
      let local_li = &waker_li;
      handle_li.push(scope.spawn(move || {
        let mut out = Vec::new();
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64 ^ (tid as u64 + 1);
        for waker in local_li {
          let remote = waker.clone();
          for _ in 0..OP_CNT {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            match seed & 3 {
              0 => remote.wake_by_ref(),
              1 => {
                let clone = remote.clone();
                clone.wake();
              }
              2 => {
                let clone = remote.clone();
                drop(clone);
              }
              _ => {
                let clone = remote.clone();
                clone.wake_by_ref();
                drop(clone);
              }
            }
          }
          out.push(remote);
        }
        out
      }));
    }
    handle_li
      .into_iter()
      .flat_map(|handle| handle.join().unwrap())
      .collect::<Vec<_>>()
  });
  run_ready(cell, &sink);
  for waker in remote_li {
    waker.wake();
  }
  for waker in waker_li {
    drop(waker);
  }
  run_ready(cell, &sink);
  for task in task_li {
    drop(task);
  }
  run_ready(cell, &sink);
  assert_eq!(cnt.get(), TASK_CNT);
  assert!(!sink.has_pending());
}

#[test]
fn remote_drop_before_sink_drop() {
  let (cnt, _cnt) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  let mut task_li = Vec::new();
  let mut waker_li = Vec::new();
  for _ in 0..TASK_CNT {
    let (task, waker) = pending_task(cnt, cell, &sink);
    task_li.push(task);
    waker_li.push(waker);
  }
  let remote_li = clone_remote_li(&waker_li);
  for waker in waker_li {
    drop(waker);
  }
  for task in task_li {
    drop(task);
  }
  assert_eq!(cnt.get(), TASK_CNT);
  assert!(!sink.has_pending());
  drop_on_thread(remote_li);
  assert!(sink.has_pending());
  assert_eq!(drain(&sink), TASK_CNT);
  assert!(!sink.has_pending());
}

#[test]
fn remote_drop_after_sink_drop() {
  let (cnt, _cnt) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  let mut task_li = Vec::new();
  let mut waker_li = Vec::new();
  for _ in 0..TASK_CNT {
    let (task, waker) = pending_task(cnt, cell, &sink);
    task_li.push(task);
    waker_li.push(waker);
  }
  let remote_li = clone_remote_li(&waker_li);
  for waker in waker_li {
    drop(waker);
  }
  for task in task_li {
    drop(task);
  }
  assert_eq!(cnt.get(), TASK_CNT);
  drop(sink);
  drop_on_thread(remote_li);
  assert_eq!(cnt.get(), TASK_CNT);
}

#[test]
fn owner_exit_with_live_remote_waker() {
  let (cnt, _cnt) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  let (task, waker) = pending_task(cnt, cell, &sink);
  let waker_li = [waker];
  let remote_li = clone_remote_li(&waker_li);
  // Drop the owner references while a foreign thread still holds a remote one.
  drop(waker_li);
  drop(task);
  assert_eq!(cnt.get(), 1);
  // Close the inbox, then let the foreign threads release the remote wakers.
  drop(sink);
  drop_on_thread(remote_li);
  assert_eq!(cnt.get(), 1);
}

#[test]
fn owner_released_remote_waker_on_owner() {
  let (cnt, _cnt) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  for mode in 0..2 {
    let (task, waker) = pending_task(cnt, cell, &sink);
    let waker_li = [waker];
    let mut remote_li = clone_remote_li(&waker_li);
    drop(waker_li);
    drop(task);
    assert_eq!(cnt.get(), mode + 1);
    let remote = remote_li.pop().unwrap();
    if mode == 0 {
      remote.wake();
    } else {
      remote.wake_by_ref();
      drop(remote);
    }
  }
  // A released task must never re-enter the ready queue.
  assert_eq!(cell.schedule_cnt.get(), 0);
  run_ready(cell, &sink);
  assert_eq!(cnt.get(), 2);
}

#[test]
fn cancel_pending_with_awaiter() {
  let (cnt, _cnt) = leak_cnt();
  let (woke, _woke) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  let open = Rc::new(Cell::new(false));
  let (run, join) = RawTask::new(
    GateFut {
      open: Rc::clone(&open),
      _drop: OwnerDrop::new(cnt),
    },
    sched(cell, &sink),
  );
  run.poll_once();
  let counter = count_waker(woke);
  let mut cx = Context::from_waker(&counter);
  assert_eq!(join.poll_output::<()>(&mut cx), Poll::Pending);
  join.cancel();
  run_ready(cell, &sink);
  assert_eq!(woke.get(), 1, "cancellation wakes the join awaiter");
  assert_eq!(
    join.poll_output::<()>(&mut cx),
    Poll::Ready(Err(ExecError::Cancelled))
  );
  drop(counter);
  drop(join);
  assert_eq!(cnt.get(), 1, "the !Send future drops on the owner core");
}

#[test]
fn join_drop_releases_output_while_waker_live() {
  let (cnt, _cnt) = leak_cnt();
  let (out_cnt, _out) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  let (run, join) = RawTask::new(
    ReadyRcFut {
      out: Rc::new(OutProbe::new(out_cnt)),
      _drop: OwnerDrop::new(cnt),
    },
    sched(cell, &sink),
  );
  // Keeping this local waker alive holds `local_ref > 0` for the whole test.
  let waker = run.waker();
  run.schedule();
  run_ready(cell, &sink);
  assert_eq!(cell.schedule_cnt.get(), 1);
  assert_eq!(out_cnt.get(), 0, "the join handle retains the output");
  drop(join);
  assert_eq!(out_cnt.get(), 1, "the output drops with the join handle");
  drop(waker);
  assert_eq!(cnt.get(), 1);
  assert!(!sink.has_pending());
}

#[test]
fn drain_reentrant() {
  let (cnt, _cnt) = leak_cnt();
  let sink = WakeDrainQueue::new();
  let ret = sink.drop_return();
  assert!(ret.send_ticket(count_ticket_of(cnt)).is_ok());
  let mut reentered = false;
  let outer = sink.drain_ticket_li(|ticket| {
    // SAFETY: the sink lives on the owner thread that created it.
    unsafe { ticket.exec_on_owner() };
    if reentered {
      return;
    }
    reentered = true;
    assert!(ret.send_ticket(count_ticket_of(cnt)).is_ok());
    let inner = sink.drain_ticket_li(|inner| {
      // SAFETY: same owner-thread contract as the outer drain.
      unsafe { inner.exec_on_owner() };
    });
    assert_eq!(inner, 1, "the re-entrant drain runs the new ticket");
  });
  assert_eq!(outer, 1);
  assert_eq!(cnt.get(), 2, "no ticket was lost or run twice");
  assert!(!sink.has_pending());
  assert_eq!(drain(&sink), 0);
}

#[test]
fn boomerang_waker_on_live_task() {
  let (cnt, _cnt) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  let open = Rc::new(Cell::new(false));
  let (run, join) = RawTask::new(
    GateFut {
      open: Rc::clone(&open),
      _drop: OwnerDrop::new(cnt),
    },
    sched(cell, &sink),
  );
  run.poll_once();
  let waker = join.waker();
  let (tx, rx) = mpsc::channel();
  thread::scope(|scope| {
    let local = &waker;
    scope.spawn(move || {
      let _ = tx.send(local.clone());
    });
  });
  let boomerang = rx.try_recv().expect("the remote waker must arrive");
  // Clone and wake the boomerang on the owner thread while the task is live.
  let clone = boomerang.clone();
  clone.wake();
  run_ready(cell, &sink);
  assert_eq!(cell.schedule_cnt.get(), 1);
  assert!(!join.is_done(), "the gate future is still pending");
  // Drop the boomerang on another thread and drain its ticket.
  drop_on_thread(vec![boomerang]);
  run_ready(cell, &sink);
  open.set(true);
  let owned = waker.clone();
  owned.wake();
  run_ready(cell, &sink);
  let mut cx = Context::from_waker(Waker::noop());
  assert_eq!(join.poll_output::<()>(&mut cx), Poll::Ready(Ok(())));
  drop(waker);
  drop(join);
  assert_eq!(cnt.get(), 1);
  assert!(!sink.has_pending());
}

#[test]
fn concurrent_remote_and_owner_loop() {
  let (cnt, _cnt) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  let (done_tx, done_rx) = mpsc::channel::<()>();
  let mut task_li = Vec::new();
  let mut waker_li = Vec::new();
  for _ in 0..TASK_CNT {
    let (task, waker) = pending_task(cnt, cell, &sink);
    task_li.push(task);
    waker_li.push(waker);
  }
  thread::scope(|scope| {
    for tid in 0..THREAD_CNT {
      let local_li = &waker_li;
      let tx = done_tx.clone();
      scope.spawn(move || {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64 ^ (tid as u64 + 1);
        for waker in local_li {
          let remote = waker.clone();
          for _ in 0..OP_CNT {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            match seed & 3 {
              0 => remote.wake_by_ref(),
              1 => {
                let owned = remote.clone();
                owned.wake();
              }
              2 => drop(remote.clone()),
              _ => {
                let clone = remote.clone();
                clone.wake_by_ref();
                drop(clone);
              }
            }
          }
        }
        let _ = tx.send(());
      });
    }
    drop(done_tx);
    // Interleave owner polling, cancellation and handle drops with the remote
    // threads still running.
    let mut done = 0;
    while done < THREAD_CNT {
      run_ready(cell, &sink);
      match done_rx.try_recv() {
        Ok(()) => done += 1,
        Err(mpsc::TryRecvError::Empty) => {}
        Err(mpsc::TryRecvError::Disconnected) => break,
      }
      if let Some(task) = task_li.pop() {
        if done % 2 == 0 {
          task.cancel();
        }
        drop(task);
      }
    }
  });
  run_ready(cell, &sink);
  for waker in waker_li {
    drop(waker);
  }
  for task in task_li {
    drop(task);
  }
  run_ready(cell, &sink);
  assert_eq!(cnt.get(), TASK_CNT, "every future drops exactly once");
  assert!(!sink.has_pending());
}

#[test]
fn sched_dealloc_probe_after_remote_drop() {
  let (cnt, _cnt) = leak_cnt();
  let (cell, _cell) = leak_cell();

  // The final remote waker drops while the sink is still alive.
  {
    let sink = WakeDrainQueue::new();
    let (tx, rx) = mpsc::channel();
    let task = RawTask::new_detached(
      PendingFut {
        _drop: OwnerDrop::new(cnt),
      },
      ProbeSched {
        sched: sched(cell, &sink),
        tx: Some(tx),
      },
    );
    let waker_li = [task.waker()];
    let remote_li = clone_remote_li(&waker_li);
    drop(waker_li);
    drop(task);
    assert!(rx.try_recv().is_err(), "the scheduler outlives the locals");
    drop_on_thread(remote_li);
    assert_eq!(drain(&sink), 1);
    assert_eq!(rx.try_recv(), Ok(()), "the cell scheduler drops once");
    assert!(rx.try_recv().is_err(), "exactly one dealloc token exists");
    assert!(!sink.has_pending());
  }

  // The sink is already gone when the final remote waker drops.
  {
    let sink = WakeDrainQueue::new();
    let (tx, rx) = mpsc::channel();
    let task = RawTask::new_detached(
      PendingFut {
        _drop: OwnerDrop::new(cnt),
      },
      ProbeSched {
        sched: sched(cell, &sink),
        tx: Some(tx),
      },
    );
    let waker_li = [task.waker()];
    let remote_li = clone_remote_li(&waker_li);
    drop(waker_li);
    drop(task);
    assert!(rx.try_recv().is_err(), "the scheduler outlives the locals");
    drop(sink);
    drop_on_thread(remote_li);
    assert_eq!(rx.try_recv(), Ok(()), "the closed inbox frees remotely");
    assert!(rx.try_recv().is_err(), "exactly one dealloc token exists");
  }

  assert_eq!(cnt.get(), 2);
}

#[test]
#[cfg(not(miri))]
fn local_waker_dropped_off_core_after_close_abandons_the_cell() {
  let (cnt, _cnt) = leak_cnt();
  let (cell, _cell) = leak_cell();
  let sink = WakeDrainQueue::new();
  let (tx, rx) = mpsc::channel();
  let task = RawTask::new_detached(
    PendingFut {
      _drop: OwnerDrop::new(cnt),
    },
    ProbeSched {
      sched: sched(cell, &sink),
      tx: Some(tx),
    },
  );
  // The waker is the only reference that outlives the owner.
  let waker = task.waker();
  // Cancelling on the owner thread consumes the stage, so the future is released
  // exactly once before the sink closes.
  task.cancel();
  drop(task);
  run_ready(cell, &sink);
  assert_eq!(cnt.get(), 1, "the owner releases the future once");
  drop(sink);

  // The closed inbox refuses the ticket of the foreign drop, and the local
  // reference that ticket was meant to consume is abandoned: only the owner may
  // touch the non-atomic count, so nothing here can release the cell.
  drop_on_thread(vec![waker]);
  assert_eq!(cnt.get(), 1, "the future is not dropped a second time");
  assert!(
    rx.try_recv().is_err(),
    "the abandoned cell keeps its allocation and its scheduler"
  );
}
