//! Cooperative time-slice preemption and multi-group WFQ scheduling tests.

use core::{
  array,
  cell::{Cell, RefCell},
  future::{Future, poll_fn},
  hint::spin_loop,
  num::{NonZeroU8, NonZeroU32},
  task::{Poll, Waker},
  time::Duration,
};
use std::{rc::Rc, time::Instant};

use hio_exec::{
  CoreContext, Executor, JoinHandle, MAX_SCHED_GROUP, PollBudget, SchedGroup, maybe_yield,
  need_preempt, preempt_slice_ns, sched_group, set_group_share, set_preempt_slice_ns, sleep,
  spawn_local, spawn_local_in, yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{Clock, DriverCfg, ReclaimHook};

fn mock_exec() -> Executor<MockDriver> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::default()).expect("mock driver");
  Executor::new(driver)
}

/// One worker loop: burn a fixed CPU burst, count it, then hand the core back.
async fn spin_task(cnt: Rc<Cell<u64>>, stop: Rc<Cell<bool>>, burst: Duration) {
  while !stop.get() {
    let start = Instant::now();
    while start.elapsed() < burst {
      spin_loop();
    }
    cnt.set(cnt.get() + 1);
    yield_now().await;
  }
}

/// Scheduler polls one measurement window runs under Miri.
///
/// Miri interprets a single poll in milliseconds, so a wall-clock window closes
/// after the first step and leaves most groups unmeasured. Counting the polls
/// instead keeps the same fairness ratio observable, and every poll still
/// charges its measured duration through the WFQ table.
const MIRI_STEP: u64 = 32;

/// Measurement rounds a share-ratio assertion may take.
///
/// A window is one sample of a long-run weight: on a shared host an unrelated
/// process can hold the thread for most of it, and the gate runs this binary
/// beside thirty others. A registry that lost the weight skews every round, so
/// best-of-three keeps the detection while dropping the false failures. Miri
/// interprets each poll, so it keeps the single round.
const SHARE_ROUND_MAX: usize = if cfg!(miri) { 1 } else { 3 };

/// Retries `round` until `ok` accepts its result, and returns the last result.
///
/// The caller asserts on the returned value, so a failure still reports the
/// numbers of the final attempt.
///
/// Only valid for a judge whose failure can come from a spoiled sample of a
/// long-run ratio. A deterministic property, such as a strict WFQ rotation,
/// must be asserted directly: retrying it would only hide the regression.
fn best_of_rounds<R>(mut round: impl FnMut() -> R, ok: impl Fn(&R) -> bool) -> R {
  let mut last = round();
  for _ in 1..SHARE_ROUND_MAX {
    if ok(&last) {
      break;
    }
    last = round();
  }
  last
}

/// Runs the root future until the measurement window closes.
///
/// Under Miri the window is a definite poll count: the shared step counters
/// must advance by `step_target`, so the WFQ rotation is exercised regardless
/// of interpreter speed.
#[cfg(miri)]
async fn wait_window(step_li: &[Rc<Cell<u64>>], _window: Duration, step_target: u64) {
  let base: u64 = step_li.iter().map(|step| step.get()).sum();
  while step_li.iter().map(|step| step.get()).sum::<u64>() - base < step_target {
    yield_now().await;
  }
}

/// Runs the root future for the wall-clock measurement window.
#[cfg(not(miri))]
async fn wait_window(_step_li: &[Rc<Cell<u64>>], window: Duration, _step_target: u64) {
  sleep(window).await;
}

#[test]
fn preempt_slice_interrupts_cpu_loop_for_foreground_task() {
  let exec = mock_exec();
  let bg = SchedGroup::from_raw(1).expect("group 1 is in range");
  let prev = preempt_slice_ns();
  set_preempt_slice_ns(200_000);
  exec.set_group_share(SchedGroup::DEFAULT, NonZeroU32::new(1000).unwrap());
  exec.set_group_share(bg, NonZeroU32::new(100).unwrap());

  let outcome = exec.block_on(async move {
    // The verdict must not depend on a wall-clock window: a loaded host can
    // hold the foreground task past any fixed millisecond budget. The
    // background loop publishes how many preemptions it observed, and the
    // foreground task yields until that count proves it was interrupted; the
    // only bounds left are iteration counts, which do not move with load.
    const BG_BURST_MAX: u32 = 10_000;
    const FG_YIELD_MAX: u32 = 1_000_000;
    let stop = Rc::new(Cell::new(false));
    let fg_ran = Rc::new(Cell::new(false));
    let bg_done = Rc::new(Cell::new(false));
    let fg_saw_bg_incomplete = Rc::new(Cell::new(false));
    let bg_preempted = Rc::new(Cell::new(0_u32));

    let bg_task = spawn_local_in(bg, {
      let stop = Rc::clone(&stop);
      let bg_done = Rc::clone(&bg_done);
      let bg_preempted = Rc::clone(&bg_preempted);
      async move {
        let mut preempted_cnt = 0_u32;
        let mut burst_cnt = 0_u32;
        while !stop.get() && burst_cnt < BG_BURST_MAX {
          burst_cnt += 1;
          let chunk = Instant::now();
          while chunk.elapsed() < Duration::from_micros(25) && !need_preempt() {
            spin_loop();
          }
          if need_preempt() {
            preempted_cnt += 1;
            bg_preempted.set(preempted_cnt);
            yield_now().await;
          } else {
            maybe_yield().await;
          }
        }
        bg_done.set(true);
        preempted_cnt
      }
    });

    let fg_task = spawn_local_in(SchedGroup::DEFAULT, {
      let stop = Rc::clone(&stop);
      let fg_ran = Rc::clone(&fg_ran);
      let bg_done = Rc::clone(&bg_done);
      let fg_saw_bg_incomplete = Rc::clone(&fg_saw_bg_incomplete);
      let bg_preempted = Rc::clone(&bg_preempted);
      async move {
        let mut yield_cnt = 0_u32;
        while bg_preempted.get() < 3 && !bg_done.get() && yield_cnt < FG_YIELD_MAX {
          yield_cnt += 1;
          yield_now().await;
        }
        fg_saw_bg_incomplete.set(bg_preempted.get() >= 3 && !bg_done.get());
        fg_ran.set(true);
        stop.set(true);
      }
    });

    let _ = fg_task.await;
    let preempted = bg_task.await.expect("bg task join");
    (fg_ran.get(), fg_saw_bg_incomplete.get(), preempted)
  });

  set_preempt_slice_ns(prev);
  assert!(outcome.0, "foreground task must finish");
  assert!(
    outcome.1,
    "foreground timer task must preempt background CPU loop before completion"
  );
  assert!(outcome.2 > 0, "need_preempt must report slice exhaustion");
}

#[test]
fn maybe_yield_cpu_loop_preempted_by_foreground() {
  let exec = mock_exec();
  let bg = SchedGroup::from_raw(1).expect("group 1 is in range");
  let prev = preempt_slice_ns();
  set_preempt_slice_ns(100_000);
  exec.set_group_share(SchedGroup::DEFAULT, NonZeroU32::new(1000).unwrap());
  exec.set_group_share(bg, NonZeroU32::new(100).unwrap());

  let (fg_ran, fg_saw_bg_running, bg_burst_cnt) = exec.block_on(async move {
    // Same rule as the preemption test above: wait for the background loop to
    // prove it made progress instead of sleeping a fixed millisecond and
    // hoping a loaded host scheduled the foreground task inside the window.
    const BG_BURST_MAX: u64 = 10_000;
    const FG_YIELD_MAX: u32 = 1_000_000;
    let stop = Rc::new(Cell::new(false));
    let bg_done = Rc::new(Cell::new(false));
    let fg_ran = Rc::new(Cell::new(false));
    let fg_saw_bg_running = Rc::new(Cell::new(false));
    let bg_burst_cnt = Rc::new(Cell::new(0_u64));

    // The loop never inspects `need_preempt`: `maybe_yield` alone must surrender
    // the core within its sampling stride.
    let bg_task = spawn_local_in(bg, {
      let stop = Rc::clone(&stop);
      let bg_done = Rc::clone(&bg_done);
      let bg_burst_cnt = Rc::clone(&bg_burst_cnt);
      async move {
        let mut burst_cnt = 0_u64;
        while !stop.get() && burst_cnt < BG_BURST_MAX {
          let chunk = Instant::now();
          while chunk.elapsed() < Duration::from_micros(20) {
            spin_loop();
          }
          burst_cnt += 1;
          bg_burst_cnt.set(burst_cnt);
          maybe_yield().await;
        }
        bg_done.set(true);
      }
    });

    let fg_task = spawn_local_in(SchedGroup::DEFAULT, {
      let stop = Rc::clone(&stop);
      let bg_done = Rc::clone(&bg_done);
      let fg_ran = Rc::clone(&fg_ran);
      let fg_saw_bg_running = Rc::clone(&fg_saw_bg_running);
      let bg_burst_cnt = Rc::clone(&bg_burst_cnt);
      async move {
        let mut yield_cnt = 0_u32;
        while bg_burst_cnt.get() < 3 && !bg_done.get() && yield_cnt < FG_YIELD_MAX {
          yield_cnt += 1;
          yield_now().await;
        }
        fg_saw_bg_running.set(bg_burst_cnt.get() >= 3 && !bg_done.get());
        fg_ran.set(true);
        stop.set(true);
      }
    });

    let _ = fg_task.await;
    bg_task.await.expect("bg task join");
    (fg_ran.get(), fg_saw_bg_running.get(), bg_burst_cnt.get())
  });

  set_preempt_slice_ns(prev);
  assert!(fg_ran, "foreground task must run");
  assert!(
    fg_saw_bg_running,
    "a loop that only awaits maybe_yield must still be preempted"
  );
  assert!(bg_burst_cnt > 0, "background loop must make progress");
}

#[test]
fn maybe_yield_root_future_yields_expired_slice() {
  let exec = mock_exec();
  let prev = preempt_slice_ns();
  let task_ran = Rc::new(Cell::new(false));

  exec.block_on(async move {
    // A zero slice makes every preemption check report an expired trigger.
    set_preempt_slice_ns(0);
    let _task = spawn_local({
      let task_ran = Rc::clone(&task_ran);
      async move {
        task_ran.set(true);
      }
    });
    // The root future owns no task header, so the yield must wake its own waker
    // and let the drive step poll the spawned task before the root resumes.
    maybe_yield().await;
    set_preempt_slice_ns(prev);
    assert!(
      task_ran.get(),
      "a root future awaiting maybe_yield must yield to the drive step"
    );
  });
}

#[test]
fn sched_group_wfq_converges_to_share_ratio() {
  let exec = mock_exec();
  let fg_group = SchedGroup::DEFAULT;
  let bg_group = SchedGroup::from_raw(2).expect("group 2 is in range");
  exec.set_group_share(fg_group, NonZeroU32::new(1000).unwrap());
  exec.set_group_share(bg_group, NonZeroU32::new(100).unwrap());
  assert_eq!(exec.group_share(bg_group), 100);

  let (fg_step_cnt, bg_step_cnt) = best_of_rounds(
    || {
      exec.block_on(async move {
        let stop = Rc::new(Cell::new(false));
        let fg_cnt = Rc::new(Cell::new(0_u64));
        let bg_cnt = Rc::new(Cell::new(0_u64));
        let step_li = [Rc::clone(&fg_cnt), Rc::clone(&bg_cnt)];

        let j_fg = spawn_local_in(
          fg_group,
          spin_task(
            Rc::clone(&fg_cnt),
            Rc::clone(&stop),
            Duration::from_micros(60),
          ),
        );

        let j_bg = spawn_local_in(
          bg_group,
          spin_task(
            Rc::clone(&bg_cnt),
            Rc::clone(&stop),
            Duration::from_micros(60),
          ),
        );

        wait_window(&step_li, Duration::from_millis(50), MIRI_STEP).await;
        stop.set(true);
        let _ = j_fg.await;
        let _ = j_bg.await;
        (fg_cnt.get(), bg_cnt.get())
      })
    },
    |(fg, bg)| *fg >= *bg * 4 && *bg >= 1,
  );

  assert!(
    fg_step_cnt >= bg_step_cnt * 4,
    "1000:100 share ratio must favor foreground heavily: fg={fg_step_cnt} bg={bg_step_cnt}"
  );
  assert!(bg_step_cnt >= 1, "background group must not starve");
}

#[test]
fn set_group_share_runtime_converges() {
  let exec = mock_exec();
  let fg_group = SchedGroup::DEFAULT;
  let bg_group = SchedGroup::from_raw(2).expect("group 2 is in range");

  let (fg_hot, bg_hot, fg_cold, bg_cold) = best_of_rounds(
    || {
      // The weights are part of the round, not of the test: a retry after a
      // spoiled window must start from the original split, or the second and
      // third rounds measure the flipped split they inherited and can never
      // satisfy the first assertion.
      exec.set_group_share(fg_group, NonZeroU32::new(1000).unwrap());
      exec.set_group_share(bg_group, NonZeroU32::new(100).unwrap());
      exec.block_on(async move {
        let stop = Rc::new(Cell::new(false));
        let fg_cnt = Rc::new(Cell::new(0_u64));
        let bg_cnt = Rc::new(Cell::new(0_u64));
        let step_li = [Rc::clone(&fg_cnt), Rc::clone(&bg_cnt)];

        let j_fg = spawn_local_in(
          fg_group,
          spin_task(
            Rc::clone(&fg_cnt),
            Rc::clone(&stop),
            Duration::from_micros(40),
          ),
        );
        let j_bg = spawn_local_in(
          bg_group,
          spin_task(
            Rc::clone(&bg_cnt),
            Rc::clone(&stop),
            Duration::from_micros(40),
          ),
        );

        // Phase one keeps the configured 1000:100 ratio long enough to settle.
        wait_window(&step_li, Duration::from_millis(50), MIRI_STEP).await;
        let fg_hot = fg_cnt.get();
        let bg_hot = bg_cnt.get();

        // Flip the weights at runtime; only the second window is measured.
        set_group_share(fg_group, NonZeroU32::new(100).unwrap());
        set_group_share(bg_group, NonZeroU32::new(1000).unwrap());
        wait_window(&step_li, Duration::from_millis(50), MIRI_STEP).await;
        let fg_cold = fg_cnt.get() - fg_hot;
        let bg_cold = bg_cnt.get() - bg_hot;

        stop.set(true);
        let _ = j_fg.await;
        let _ = j_bg.await;
        (fg_hot, bg_hot, fg_cold, bg_cold)
      })
    },
    |(fg_hot, bg_hot, fg_cold, bg_cold)| *fg_hot >= *bg_hot * 3 && *bg_cold >= *fg_cold * 3,
  );

  assert!(
    fg_hot >= bg_hot * 3,
    "1000:100 must favor foreground before the switch: fg={fg_hot} bg={bg_hot}"
  );
  assert!(
    bg_cold >= fg_cold * 3,
    "100:1000 must favor background after the switch: fg={fg_cold} bg={bg_cold}"
  );
}

/// Cooperative slice used by the equal-share test.
///
/// Far below the spin burst, so 2067's clamp charges every poll exactly this
/// quantum and the WFQ pick becomes a load-independent rotation.
const EQUAL_SHARE_SLICE_NS: u64 = 1_000;

/// Wall-clock length of one spin burst in the equal-share test.
const EQUAL_SHARE_BURST_US: u64 = 30;

/// Polls the equal-share test drives before asserting rotation.
///
/// A multiple of the four groups leaves a strict rotation level. Miri interprets
/// one poll per step, so it takes a shorter window with the same 8-per-group
/// coverage.
const EQUAL_SHARE_STEPS: u64 = if cfg!(miri) { 32 } else { 4096 };

#[test]
fn sched_group_multi_group_no_starvation() {
  let exec = mock_exec();
  let group_li = [0_u8, 1, 2, 3].map(|id| SchedGroup::from_raw(id).expect("group id is in range"));
  for group in group_li {
    exec.set_group_share(group, NonZeroU32::new(1000).unwrap());
  }

  // Equal shares make the WFQ pick a strict `0,1,2,3` rotation once every poll
  // is charged the same quantum, so any prefix differs by at most one poll.
  // This is a deterministic property, not a wall-clock ratio: no retry.
  let cnt_li = measure_equal_share(&exec, group_li);
  let min_cnt = *cnt_li.iter().min().expect("four counters");
  let max_cnt = *cnt_li.iter().max().expect("four counters");
  assert!(
    min_cnt > 0,
    "every equal-share group must run at least once: {cnt_li:?}"
  );
  assert!(
    max_cnt - min_cnt <= 1,
    "equal shares must rotate strictly across groups: {cnt_li:?}"
  );
}

/// Drives the four equal-share groups for a fixed poll count.
///
/// The window closes on the counter sum, never on the clock, so an OS
/// preemption only stretches the duration. Pinning the cooperative slice below
/// the spin burst makes every poll charge one quantum, which turns the count
/// difference into a pure rotation test.
fn measure_equal_share(exec: &Executor<MockDriver>, group_li: [SchedGroup; 4]) -> [u64; 4] {
  let prev = preempt_slice_ns();
  set_preempt_slice_ns(EQUAL_SHARE_SLICE_NS);
  let cnt_li = exec.block_on(async move {
    let stop = Rc::new(Cell::new(false));
    let cnt_li: [Rc<Cell<u64>>; 4] = array::from_fn(|_| Rc::new(Cell::new(0_u64)));
    let join_li: [JoinHandle<()>; 4] = array::from_fn(|i| {
      spawn_local_in(
        group_li[i],
        spin_task(
          Rc::clone(&cnt_li[i]),
          Rc::clone(&stop),
          Duration::from_micros(EQUAL_SHARE_BURST_US),
        ),
      )
    });

    while cnt_li.iter().map(|cnt| cnt.get()).sum::<u64>() < EQUAL_SHARE_STEPS {
      yield_now().await;
    }
    stop.set(true);
    for join in join_li {
      let _ = join.await;
    }
    cnt_li.each_ref().map(|cnt| cnt.get())
  });
  set_preempt_slice_ns(prev);
  cnt_li
}

#[test]
fn sched_group_inherit_and_clamp() {
  assert_eq!(SchedGroup::DEFAULT.as_u8(), 0);
  assert!(SchedGroup::from_raw(MAX_SCHED_GROUP as u8 - 1).is_some());
  assert!(SchedGroup::from_raw(MAX_SCHED_GROUP as u8).is_none());

  let exec = mock_exec();
  let g3 = SchedGroup::from_raw(3).expect("group 3 is in range");
  exec.block_on(async move {
    assert_eq!(sched_group(), SchedGroup::DEFAULT);
    let child = spawn_local_in(g3, async move {
      let parent_g = sched_group();
      set_group_share(g3, NonZeroU32::MIN);
      let grand = spawn_local(async move { sched_group() })
        .await
        .expect("grand child join");
      (parent_g, grand)
    })
    .await
    .expect("child join");
    assert_eq!(child.0, g3);
    assert_eq!(child.1, g3);
  });
  assert_eq!(exec.group_share(g3), 1, "the smallest share is 1");
}

#[test]
fn preempt_slice_zero_and_restore_consistency() {
  let prev = preempt_slice_ns();
  // A fresh thread has no armed deadline, so the restore below must clear the
  // expiry without relying on a deadline rewrite.
  set_preempt_slice_ns(0);
  assert!(
    need_preempt(),
    "zero slice must report preemption immediately"
  );
  assert!(need_preempt(), "zero slice must keep reporting preemption");

  set_preempt_slice_ns(1_000_000);
  assert!(
    !need_preempt(),
    "restoring a non-zero slice must withdraw the explicit expiry"
  );

  // With the slice armed and the sampler warmed, an explicit zero slice must
  // still win over the sampling fast path.
  let _ = need_preempt();
  set_preempt_slice_ns(0);
  assert!(
    need_preempt(),
    "zero slice must bypass the sampling fast path"
  );
  set_preempt_slice_ns(1_000_000);
  assert!(
    !need_preempt(),
    "restoring a non-zero slice must withdraw the explicit expiry"
  );

  set_preempt_slice_ns(prev);
}

/// Group-0 polls that accumulate virtual time before the wake-up under test.
///
/// Miri interprets every poll and charges at least one virtual nanosecond each,
/// so a smaller window still builds a gap far above [`AUX_POLL_MAX`] while
/// keeping the run short.
#[cfg(miri)]
const GROUP0_ACCUM_STEP: usize = 512;
/// Group-0 polls that accumulate virtual time before the wake-up under test.
#[cfg(not(miri))]
const GROUP0_ACCUM_STEP: usize = 2_000;

/// Group-0 polls the steady-state fairness of the woken group is measured over.
const FAIR_WINDOW: usize = 32;

/// Auxiliary polls allowed inside [`FAIR_WINDOW`]: a one-for-one rotation plus
/// slack for the per-poll cost difference between the two tasks.
const AUX_POLL_MAX: u64 = 4 * FAIR_WINDOW as u64;

/// Hard stop of the auxiliary task, far above any fair window, so a lost
/// wake-up floor terminates instead of spinning forever.
const AUX_STEP_STOP: u64 = 1_024;

#[test]
fn ring_fast_path_wake_keeps_group0_floor() {
  // A group-0 task polled by the ring-only drive path never records its group in
  // `running_gid`, and the ready queue no longer holds it. When that task wakes
  // an auxiliary group while the queue is empty, the wake-up floor must still
  // count it, otherwise the auxiliary group keeps its stale lower `vruntime` and
  // bursts until it catches up with group 0.
  let exec = mock_exec();
  // One polled task per drive call: once group 2 finishes, the next drive call
  // enters the ring fast path instead of continuing a WFQ round, which is the
  // window this test needs.
  exec.set_poll_budget(PollBudget::new(NonZeroU8::MIN, 0));
  let aux = SchedGroup::from_raw(1).expect("group 1 is in range");
  let co = SchedGroup::from_raw(2).expect("group 2 is in range");
  exec.block_on(async move {
    spawn_local(async move {
      // Phase 1: use the auxiliary group briefly, so it starts at a low virtual
      // runtime that later becomes stale.
      let aux_done = Rc::new(Cell::new(false));
      {
        let aux_done = Rc::clone(&aux_done);
        spawn_local_in(aux, async move {
          for _ in 0..4 {
            yield_now().await;
          }
          aux_done.set(true);
        });
      }
      while !aux_done.get() {
        yield_now().await;
      }

      // Phase 2: charge group 0 against group 2 while group 1 stays idle, so
      // group 0 ends up far ahead of the idle group's stale value.
      let co_stop = Rc::new(Cell::new(false));
      let co_done = Rc::new(Cell::new(false));
      {
        let co_stop = Rc::clone(&co_stop);
        let co_done = Rc::clone(&co_done);
        spawn_local_in(co, async move {
          while !co_stop.get() {
            yield_now().await;
          }
          co_done.set(true);
        });
      }
      for _ in 0..GROUP0_ACCUM_STEP {
        yield_now().await;
      }
      co_stop.set(true);
      // Phase 3: group 2 clears the mask as it completes, so the poll that
      // observes `co_done` is the ring fast path of a fresh drive call.
      while !co_done.get() {
        yield_now().await;
      }

      let aux_step = Rc::new(Cell::new(0_u64));
      let aux_stop = Rc::new(Cell::new(false));
      {
        let aux_step = Rc::clone(&aux_step);
        let aux_stop = Rc::clone(&aux_stop);
        spawn_local_in(aux, async move {
          while !aux_stop.get() && aux_step.get() < AUX_STEP_STOP {
            aux_step.set(aux_step.get() + 1);
            yield_now().await;
          }
        });
      }
      // The spawn above happened with no group-0 task recorded and an empty
      // ready queue. The window starts here so the first repay of the slice
      // charged to this task still counts against the auxiliary group.
      let base = aux_step.get();
      for _ in 0..FAIR_WINDOW {
        yield_now().await;
      }
      let aux_cnt = aux_step.get() - base;
      aux_stop.set(true);
      assert!(aux_step.get() > 0, "the auxiliary group must still run");
      assert!(
        aux_cnt <= AUX_POLL_MAX,
        "the wake-up from the group-0 fast path let the auxiliary group run {aux_cnt} polls in {FAIR_WINDOW} group-0 polls"
      );
    })
    .await
    .expect("group-0 wake-up task");
  });
}

/// Busy time one auxiliary poll burns before yielding, in microseconds.
///
/// The charge is capped by the cooperative slice, so a burst below the default
/// slice still builds a virtual-runtime lead of at least one unit per poll.
const CROSS_CTX_BURST_US: u64 = if cfg!(miri) { 20 } else { 50 };

/// Auxiliary polls used to build a virtual-runtime lead on a context.
///
/// Every poll charges at least one virtual nanosecond, so this many polls put
/// the auxiliary group that far above an idle group-0 virtual runtime.
const CROSS_CTX_CHARGE_POLL: u64 = if cfg!(miri) { 8 } else { 32 };

/// Auxiliary task that burns a micro-burst and yields, so each poll charges
/// roughly [`CROSS_CTX_BURST_US`] of virtual runtime.
fn burst_yield_task(cnt: Rc<Cell<u64>>) -> impl Future<Output = ()> {
  let burst = Duration::from_micros(CROSS_CTX_BURST_US);
  async move {
    loop {
      let start = Instant::now();
      while start.elapsed() < burst {
        spin_loop();
      }
      cnt.set(cnt.get() + 1);
      yield_now().await;
    }
  }
}

/// Waking an auxiliary group of another context must floor it on that
/// context's active groups, not on the polling context's group 0.
///
/// `ctx1` polls a group-0 task that wakes a parked group-2 task of `ctx2` while
/// `ctx2` runs only an auxiliary group. The woken group must inherit the group-1
/// virtual runtime as its floor, so the tie-break picks group 1 first. A probe
/// that accepts the task polled by `ctx1` would treat `ctx2`'s idle group 0 as
/// active and floor group 2 at zero, letting it burst ahead.
#[test]
fn cross_ctx_wake_keeps_aux_wake_floor() {
  let ctx1 = CoreContext::new();
  let ctx2 = CoreContext::new();
  let aux = SchedGroup::from_raw(1).expect("group 1 is in range");
  let woken = SchedGroup::from_raw(2).expect("group 2 is in range");

  let parked = Rc::new(Cell::new(false));
  let waker_slot = Rc::new(RefCell::new(None::<Waker>));
  let woken_cnt = Rc::new(Cell::new(0_u64));
  let _parked_task = {
    let slot = Rc::clone(&waker_slot);
    let cnt = Rc::clone(&woken_cnt);
    let parked = Rc::clone(&parked);
    ctx2.spawn_in(woken, async move {
      poll_fn(move |cx| {
        cnt.set(cnt.get() + 1);
        *slot.borrow_mut() = Some(cx.waker().clone());
        parked.set(true);
        Poll::Pending::<()>
      })
      .await
    })
  };
  ctx2.drive_budget(1);
  assert!(parked.get(), "the group-2 task must park before the wake");
  let woken_before = woken_cnt.get();

  // Charge the auxiliary group far above the idle group-0 virtual runtime.
  let aux_cnt = Rc::new(Cell::new(0_u64));
  let _aux_task = ctx2.spawn_in(aux, burst_yield_task(Rc::clone(&aux_cnt)));
  for _ in 0..CROSS_CTX_CHARGE_POLL {
    ctx2.drive_budget(1);
  }
  let aux_before = aux_cnt.get();
  assert_eq!(
    aux_before, CROSS_CTX_CHARGE_POLL,
    "every charging drive must poll the auxiliary group"
  );

  // The group-0 fast path of `ctx1` wakes the parked group-2 task of `ctx2`.
  let _waker_task = ctx1.spawn_in(SchedGroup::DEFAULT, {
    let slot = Rc::clone(&waker_slot);
    async move {
      let waker = slot.borrow().clone().expect("group-2 task parked");
      waker.wake();
    }
  });
  ctx1.drive_budget(1);
  assert!(
    ctx2.has_queued(),
    "the cross-context wake must enqueue work"
  );

  // The woken group ties the auxiliary floor, so group 1 wins the lower-index
  // tie-break instead of the woken group bursting from a zero floor.
  ctx2.drive_budget(1);
  assert_eq!(
    aux_cnt.get(),
    aux_before + 1,
    "the woken auxiliary group must not burst ahead of an already-running group"
  );
  assert_eq!(
    woken_cnt.get(),
    woken_before,
    "the woken group must sit on the auxiliary floor, not at zero"
  );
}

/// Waking group 0 of another context must still normalize it against that
/// context's active auxiliary groups.
///
/// `ctx1` polls a group-0 task that wakes `ctx2`'s parked group-0 task while
/// `ctx2` runs only an auxiliary group. If the scheduler accepts the task polled
/// by `ctx1` as a self-requeue of `ctx2`, the normalization is skipped and the
/// woken group-0 task bursts until it repays the auxiliary virtual runtime.
#[test]
fn cross_ctx_wake_normalizes_group0() {
  let ctx1 = CoreContext::new();
  let ctx2 = CoreContext::new();
  let aux = SchedGroup::from_raw(1).expect("group 1 is in range");

  let armed = Rc::new(Cell::new(false));
  let waker_slot = Rc::new(RefCell::new(None::<Waker>));
  let group0_cnt = Rc::new(Cell::new(0_u64));
  let _parked_task = {
    let armed = Rc::clone(&armed);
    let slot = Rc::clone(&waker_slot);
    let cnt = Rc::clone(&group0_cnt);
    ctx2.spawn_in(SchedGroup::DEFAULT, async move {
      poll_fn(move |cx| {
        if !armed.replace(true) {
          *slot.borrow_mut() = Some(cx.waker().clone());
          return Poll::Pending::<()>;
        }
        cnt.set(cnt.get() + 1);
        // Requeue after every poll to emulate a yielding group-0 task.
        cx.waker().wake_by_ref();
        Poll::Pending::<()>
      })
      .await
    })
  };
  ctx2.drive_budget(1);
  assert!(!waker_slot.borrow().is_none(), "the group-0 task must park");
  assert_eq!(group0_cnt.get(), 0);

  // Charge the auxiliary group far above the idle group-0 virtual runtime.
  let aux_cnt = Rc::new(Cell::new(0_u64));
  let _aux_task = ctx2.spawn_in(aux, burst_yield_task(Rc::clone(&aux_cnt)));
  for _ in 0..CROSS_CTX_CHARGE_POLL {
    ctx2.drive_budget(1);
  }
  let aux_before = aux_cnt.get();
  assert_eq!(aux_before, CROSS_CTX_CHARGE_POLL);

  // The group-0 fast path of `ctx1` wakes the parked group-0 task of `ctx2`.
  let _waker_task = ctx1.spawn_in(SchedGroup::DEFAULT, {
    let slot = Rc::clone(&waker_slot);
    async move {
      let waker = slot.borrow().clone().expect("group-0 task parked");
      waker.wake();
    }
  });
  ctx1.drive_budget(1);
  assert!(
    ctx2.has_queued(),
    "the cross-context wake must enqueue work"
  );

  // The first poll must run group 0, and the second must hand off to the
  // auxiliary group instead of letting group 0 burst. Driving one poll at a
  // time avoids breaking the round early on Miri's wall-clock slice limit.
  ctx2.drive_budget(1);
  assert_eq!(
    group0_cnt.get(),
    1,
    "a normalized group 0 must run once, not burst ahead of the auxiliary group"
  );
  assert_eq!(aux_cnt.get(), aux_before);

  ctx2.drive_budget(1);
  assert_eq!(
    group0_cnt.get(),
    1,
    "a normalized group 0 must not burst ahead of the auxiliary group"
  );
  assert_eq!(
    aux_cnt.get(),
    aux_before + 1,
    "the auxiliary group must run right after the normalized group-0 poll"
  );
}

/// Clock the test moves by hand, so a huge reading never touches the host clock.
struct ManualClock(Rc<Cell<u64>>);

impl Clock for ManualClock {
  fn now_ns(&self) -> u64 {
    self.0.get()
  }
}

/// Hook that keeps the context dirty, so every turn refreshes the preemption
/// anchor from the clock reading.
struct DirtyHook;

impl ReclaimHook for DirtyHook {
  fn on_reclaim(&self, _now_ns: u64) {}
}

/// A `u64::MAX` slice must not overflow the host `Instant`, even with the
/// anchored clock reading `u64::MAX`: the slice simply never expires.
#[test]
fn max_slice_and_saturated_anchor_never_overflow_the_instant() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::default()).expect("mock driver");
  let now = Rc::new(Cell::new(0_u64));
  let exec = Executor::with_clock(driver, ManualClock(Rc::clone(&now)));
  // The anchor maps the clock reading onto `Instant + Duration`, the exact
  // arithmetic that used to panic on macOS and Windows.
  exec.ctx().set_clock_anchor(Instant::now(), 0);
  let id = exec.register_reclaim(Rc::new(DirtyHook));
  let prev = preempt_slice_ns();
  set_preempt_slice_ns(u64::MAX);
  now.set(u64::MAX);
  let done = Rc::new(Cell::new(false));
  let flag = Rc::clone(&done);
  exec.block_on(async move {
    // Burn past the sampling stride so the clock check arms a deadline, then
    // hand the core back through the cooperative path.
    for _ in 0..64 {
      let _ = need_preempt();
      spin_loop();
    }
    maybe_yield().await;
    flag.set(true);
  });
  set_preempt_slice_ns(prev);
  assert!(
    done.get(),
    "the root future must complete under a max slice"
  );
  assert!(exec.unregister_reclaim(id));
}

/// Ring fast-path self-requeue must preserve Group 0's `vruntime` lead when
/// the same poll wakes an auxiliary group.
#[test]
fn ring_fast_path_self_requeue_keeps_group0_vruntime_lead() {
  let ctx = CoreContext::new();
  let aux = SchedGroup::from_raw(1).expect("group 1 is in range");
  let prev_slice = preempt_slice_ns();
  // Cap each poll charge so Group 0 (`share = 1_000_000`) adds at most ~50 ns
  // of virtual time per poll while Group 1 (`share = 1`) adds at least 1000 ns
  // per poll regardless of OS scheduling or Miri speed.
  set_preempt_slice_ns(50_000);
  ctx.set_group_share(SchedGroup::DEFAULT, NonZeroU32::new(1_000_000).unwrap());
  ctx.set_group_share(aux, NonZeroU32::MIN);

  let g0_step = Rc::new(Cell::new(0_u64));
  let aux_step = Rc::new(Cell::new(0_u64));

  let g0_join = {
    let g0_step = Rc::clone(&g0_step);
    let aux_step = Rc::clone(&aux_step);
    ctx.spawn_in(SchedGroup::DEFAULT, async move {
      g0_step.set(g0_step.get() + 1);
      yield_now().await;

      // Polled via the `drive_budget` ring fast path once `aux_init` drains:
      // wake `aux` and self-requeue in the same poll.
      let aux2 = {
        let aux_step = Rc::clone(&aux_step);
        spawn_local_in(aux, async move {
          aux_step.set(aux_step.get() + 1);
        })
      };
      g0_step.set(g0_step.get() + 1);
      yield_now().await;

      // Subsequent WFQ rounds must still pick Group 0 while it leads `aux`.
      g0_step.set(g0_step.get() + 1);
      yield_now().await;

      g0_step.set(g0_step.get() + 1);
      aux2.detach();
    })
  };

  let aux_init = {
    let aux_step = Rc::clone(&aux_step);
    ctx.spawn_in(aux, async move {
      aux_step.set(aux_step.get() + 1);
    })
  };

  // Poll 1: WFQ tie-break picks Group 0; `vruntime_li[0]` gains at most 49 ns.
  ctx.drive_budget(1);
  let g0_after_1 = g0_step.get();
  let aux_after_1 = aux_step.get();

  // Poll 2: WFQ picks Group 1, which completes (`non_default_mask` becomes 0)
  // and gains >= 1000 vruntime while Group 0 remains queued in `ready`.
  ctx.drive_budget(1);
  let aux_after_2 = aux_step.get();

  // Poll 3: `non_default_mask == 0`, so `drive_budget` runs Group 0 on the ring
  // fast path; Group 0 spawns `aux2` and self-requeues in `complete_pending`.
  ctx.drive_budget(1);
  let g0_after_3 = g0_step.get();
  let aux_after_3 = aux_step.get();

  // Poll 4 & 5: Group 0 must retain its lead and run both polls before `aux2`.
  ctx.drive_budget(1);
  let g0_after_4 = g0_step.get();
  let aux_after_4 = aux_step.get();

  ctx.drive_budget(1);
  let g0_after_5 = g0_step.get();
  let aux_after_5 = aux_step.get();

  // Poll 6: Group 0 finished, so `aux2` runs now.
  ctx.drive_budget(1);
  let aux_after_6 = aux_step.get();

  set_preempt_slice_ns(prev_slice);

  assert_eq!(g0_after_1, 1);
  assert_eq!(aux_after_1, 0);
  assert_eq!(aux_after_2, 1);
  assert_eq!(g0_after_3, 2);
  assert_eq!(aux_after_3, 1);
  assert_eq!(g0_after_4, 3);
  assert_eq!(aux_after_4, 1);
  assert_eq!(g0_after_5, 4);
  assert_eq!(
    aux_after_5, 1,
    "Group 0 must retain its vruntime lead across ring fast-path self-requeue"
  );
  assert_eq!(aux_after_6, 2);
  drop((g0_join, aux_init));
}
