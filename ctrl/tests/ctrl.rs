//! Integration and edge-case tests for `hio_ctrl`.

use core::{
  cell::Cell,
  future::Future,
  pin::{Pin, pin},
  task::{Context, Poll, Waker},
  time::Duration,
};
use std::{rc::Rc, time::Instant};

use hio_ctrl::{
  AbortableBackoff, BackoffErr, CAS_BACKOFF_BASE_US, CAS_BACKOFF_CAP_US, DeadlineCheck,
  DeadlineElapsed, ExpBackoff, SingleFlight, WindowRateLimiter, cas_backoff_dur, cas_backoff_wait,
  equal_jitter_us, min_nonzero_3, min_nonzero_4, smaller_nonzero,
};
use hio_exec::{Executor, sleep, spawn_local};
use hio_mock::MockDriver;
use hio_sync::AbortSource;
use hio_test_support::block_on;
use hio_trait::DriverCfg;

#[test]
fn exp_backoff_policy_clamps_bounds_and_advances_state() {
  let clamped = ExpBackoff::new(500, 100, 99);
  assert_eq!(clamped.base_us(), 500);
  assert_eq!(clamped.cap_us(), 500);
  assert_eq!(clamped.max_shift(), 63);

  let cas = ExpBackoff::cas();
  assert_eq!(cas.base_us(), CAS_BACKOFF_BASE_US);
  assert_eq!(cas.cap_us(), CAS_BACKOFF_CAP_US);
  assert_eq!(ExpBackoff::default(), cas);

  let mut state = cas.state();
  assert_eq!(state.attempt(), 0);
  for attempt in 0..8 {
    let ceiling = (CAS_BACKOFF_BASE_US << attempt.min(4)).min(CAS_BACKOFF_CAP_US);
    let d = state.next_delay();
    assert!(d >= Duration::from_micros(1));
    assert!(d <= Duration::from_micros(ceiling));
    assert_eq!(state.attempt(), attempt + 1);
  }
  state.reset();
  assert_eq!(state.attempt(), 0);

  assert_eq!(cas_backoff_dur(0, Some(Duration::ZERO)), Duration::ZERO);
  let capped = cas_backoff_dur(10, Some(Duration::from_micros(5)));
  assert!(capped <= Duration::from_micros(5));
}

#[test]
fn abortable_backoff_handles_abort_timeout_and_success_on_mock_clock() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let cfg = ExpBackoff::new(5_000, 5_000, 0);

    // 1. Pre-aborted token stops before mutating attempt counter.
    let src = AbortSource::new();
    let tok = src.token();
    src.abort();
    let mut pre_aborted = AbortableBackoff::new(cfg, None, &tok);
    assert_eq!(pre_aborted.wait().await, Err(BackoffErr::Aborted));
    assert_eq!(pre_aborted.attempt(), 0);

    // 2. Pre-expired deadline returns TimedOut cleanly.
    let src = AbortSource::new();
    let tok = src.token();
    let past = Instant::now() - Duration::from_millis(5);
    let mut expired = AbortableBackoff::new(cfg, Some(past), &tok);
    assert_eq!(expired.deadline(), Some(past));
    assert_eq!(expired.wait().await, Err(BackoffErr::TimedOut));
    assert_eq!(expired.attempt(), 0);

    // 3. Normal wait inside budget returns slept duration and increments attempt.
    let far = Instant::now() + Duration::from_secs(10);
    let mut normal = AbortableBackoff::new(cfg, Some(far), &tok);
    let slept = normal.wait().await.expect("within deadline");
    assert!(slept >= Duration::from_micros(1));
    assert_eq!(normal.attempt(), 1);
    normal.reset();
    assert_eq!(normal.attempt(), 0);

    // 4. Mid-sleep abort cancels immediately.
    let slow_cfg = ExpBackoff::new(2_000_000, 2_000_000, 0);
    let src = Rc::new(AbortSource::new());
    let tok = src.token();
    let src_wake = Rc::clone(&src);
    let cancel_task = spawn_local(async move {
      sleep(Duration::from_millis(10)).await;
      src_wake.abort();
    });
    let mut aborted = AbortableBackoff::new(
      slow_cfg,
      Some(Instant::now() + Duration::from_secs(10)),
      &tok,
    );
    assert_eq!(aborted.wait().await, Err(BackoffErr::Aborted));
    cancel_task.await.expect("cancel task");

    // 5. Clamped delay near deadline reports TimedOut cleanly.
    let src = AbortSource::new();
    let tok = src.token();
    let clamp_cfg = ExpBackoff::new(50_000, 50_000, 0);
    let tight = Instant::now() + Duration::from_micros(100);
    let check = DeadlineCheck::at(tight);
    let mut tight_bo = AbortableBackoff::from_check(clamp_cfg, check, &tok);
    let _ = tight_bo.wait().await;
    // After draining tight deadline, subsequent check fails with TimedOut.
    sleep(Duration::from_millis(2)).await;
    assert_eq!(tight_bo.wait().await, Err(BackoffErr::TimedOut));

    // 6. cas_backoff_wait honors deadline expiry and success.
    assert!(
      cas_backoff_wait(0, Some(Instant::now() + Duration::from_secs(10)))
        .await
        .is_ok()
    );
    assert_eq!(
      cas_backoff_wait(0, Some(Instant::now() - Duration::from_millis(1))).await,
      Err(BackoffErr::TimedOut)
    );
  });
}

#[test]
fn window_rate_limiter_enforces_sliding_window_and_prunes() {
  let mut zero_lim = WindowRateLimiter::<u32>::new(0, Duration::from_secs(1));
  assert!(!zero_lim.allow(1, 0));
  assert!(zero_lim.is_empty());

  // Zero duration clamps to 1 ns.
  let mut ns_lim = WindowRateLimiter::<u32>::new(1, Duration::ZERO);
  assert_eq!(ns_lim.window_ns(), 1);
  assert!(ns_lim.allow(7, 100));
  assert!(!ns_lim.allow(7, 100));
  assert!(ns_lim.allow(7, 101));

  let mut lim = WindowRateLimiter::<String>::new(2, Duration::from_millis(10));
  assert_eq!(lim.limit(), 2);
  assert_eq!(lim.window_ns(), 10_000_000);
  assert!(lim.allow_ref("k1", 1_000_000));
  assert!(lim.allow_ref("k1", 5_000_000));
  assert!(!lim.allow_ref("k1", 9_999_999));
  assert_eq!(lim.count(&"k1".to_string(), 9_999_999), 2);
  // First timestamp expires cleanly at 1_000_000 + 10_000_000.
  assert!(lim.allow_ref("k1", 11_000_000));
  assert_eq!(lim.count(&"k1".to_string(), 14_999_999), 2);
  assert_eq!(lim.count(&"k1".to_string(), 15_000_000), 1);
  assert_eq!(lim.len(), 1);

  assert!(lim.allow("k2".to_string(), 12_000_000));
  assert_eq!(lim.len(), 2);
  lim.prune(21_000_000);
  assert_eq!(lim.len(), 1);
  assert!(lim.remove(&"k2".to_string()));
  assert!(!lim.remove(&"k2".to_string()));
  assert!(lim.is_empty());

  assert!(lim.allow("k3".to_string(), 1));
  lim.clear();
  assert!(lim.is_empty());
}

#[test]
fn single_flight_coalesces_followers_and_handles_drop_cancellation() {
  let sf = Rc::new(SingleFlight::<u64>::new());
  assert!(!sf.is_leader(&42));

  {
    let lead = sf.enter(42).expect("first caller leads");
    assert!(sf.is_leader(&42));
    assert!(
      sf.enter(42).is_none(),
      "second caller must not lead while active"
    );

    let waker = Waker::noop().clone();
    let mut cx = Context::from_waker(&waker);
    let mut f1 = pin!(sf.wait(&42));
    let mut f2 = pin!(sf.wait(&42));
    assert_eq!(Pin::as_mut(&mut f1).poll(&mut cx), Poll::Pending);
    assert_eq!(Pin::as_mut(&mut f2).poll(&mut cx), Poll::Pending);
    {
      let mut dropped_early = pin!(sf.wait(&42));
      assert_eq!(Pin::as_mut(&mut dropped_early).poll(&mut cx), Poll::Pending);
    }
    drop(lead);
    assert!(!sf.is_leader(&42));
    assert_eq!(Pin::as_mut(&mut f1).poll(&mut cx), Poll::Ready(()));
    assert_eq!(Pin::as_mut(&mut f2).poll(&mut cx), Poll::Ready(()));
  }

  // Wait on an inactive key resolves immediately.
  block_on(sf.wait(&42));

  // Uncontended leader enter + drop + re-enter works across tasks.
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(driver);
  let sf2 = Rc::clone(&sf);
  exec.block_on(async move {
    let lead = sf2.enter(7).expect("lead");
    let done = Rc::new(Cell::new(false));
    let done_clone = Rc::clone(&done);
    let sf_wait = Rc::clone(&sf2);
    let follower = spawn_local(async move {
      sf_wait.wait(&7).await;
      done_clone.set(true);
    });
    hio_exec::yield_now().await;
    assert!(!done.get());
    drop(lead);
    follower.await.expect("follower");
    assert!(done.get());
  });
}

#[test]
fn deadline_check_and_nonzero_clamps_work_consistently() {
  let now = Instant::now();
  let empty = DeadlineCheck::EMPTY;
  assert!(!empty.is_expired(now));
  assert_eq!(empty.check(now), Ok(()));
  assert_eq!(empty.remaining(now), None);
  assert_eq!(empty.remaining_ms(now), None);
  assert_eq!(
    empty.clamp_delay(now, Duration::from_millis(25)),
    (Duration::from_millis(25), false)
  );

  let d1 = now + Duration::from_millis(10);
  let d2 = now + Duration::from_millis(50);
  let c1 = DeadlineCheck::at(d1);
  let c2 = DeadlineCheck::at(d2);
  assert_eq!(c1.min(c2).deadline(), Some(d1));
  assert_eq!(
    DeadlineCheck::earliest_of([None, Some(d2), Some(d1)]),
    Some(d1)
  );
  assert_eq!(c1.remaining(now), Some(Duration::from_millis(10)));
  assert_eq!(c1.remaining_ms(now), Some(10));
  assert_eq!(
    c1.clamp_delay(now, Duration::from_millis(15)),
    (Duration::from_millis(10), true)
  );
  assert_eq!(
    c1.clamp_delay(now, Duration::from_millis(5)),
    (Duration::from_millis(5), false)
  );
  assert_eq!(c1.check(d1), Err(DeadlineElapsed));

  assert_eq!(smaller_nonzero(0, 10), 10);
  assert_eq!(smaller_nonzero(10, 0), 10);
  assert_eq!(smaller_nonzero(10, 5), 5);
  assert_eq!(min_nonzero_3(0, 30, 10), 10);
  assert_eq!(min_nonzero_4(50, 0, 20, 40), 20);
}

#[test]
fn window_rate_limiter_bounds_keys_evicts_lru_and_promotes_overflow() {
  let mut zero_cap = WindowRateLimiter::<u64>::with_max_keys(2, Duration::from_secs(1), 0);
  assert_eq!(zero_cap.max_keys(), 0);
  assert!(!zero_cap.allow(1, 0));
  assert!(zero_cap.is_empty());

  let mut lim = WindowRateLimiter::<u64>::with_max_keys(2, Duration::from_secs(10), 1024);
  assert_eq!(lim.max_keys(), 1024);
  for k in 0_u64..100_000 {
    assert!(lim.allow(k, k));
    assert!(lim.len() <= 1024);
  }
  assert_eq!(lim.len(), 1024);
  assert_eq!(lim.count(&0, 100_000), 0);
  assert_eq!(lim.count(&99_999, 100_000), 1);

  // Touching an older key keeps it ahead of cold entries during O(1) eviction.
  let mut lru = WindowRateLimiter::<u32>::with_max_keys(2, Duration::from_secs(10), 2);
  assert!(lru.allow(1, 0));
  assert!(lru.allow(2, 0));
  assert!(lru.allow(1, 1));
  assert!(lru.allow(3, 2));
  assert_eq!(lru.count(&1, 2), 2);
  assert_eq!(lru.count(&2, 2), 0);
  assert_eq!(lru.count(&3, 2), 1);

  // Single key bursting past inline storage promotes cleanly without losing exact counts.
  let mut burst = WindowRateLimiter::<u32>::with_max_keys(20, Duration::from_nanos(100), 8);
  for ts in 0_u64..20 {
    assert!(burst.allow(9, ts));
  }
  assert!(!burst.allow(9, 20));
  assert_eq!(burst.count(&9, 99), 20);
  assert!(burst.allow(9, 100));
  assert_eq!(burst.count(&9, 100), 20);
}

#[test]
fn exp_backoff_from_duration_equal_jitter_respects_min_floor_and_bounds() {
  let zero = ExpBackoff::from_duration(Duration::ZERO, Duration::ZERO);
  assert_eq!(zero.base_us(), 1);
  assert_eq!(zero.cap_us(), 1);
  assert_eq!(zero.max_shift(), 63);

  let inverted = ExpBackoff::from_duration(Duration::from_secs(10), Duration::from_secs(2));
  assert_eq!(inverted.base_us(), 10_000_000);
  assert_eq!(inverted.cap_us(), 10_000_000);

  let min = Duration::from_secs(5);
  let max = Duration::from_secs(60);
  let policy = ExpBackoff::from_duration(min, max);
  assert_eq!(policy.base_us(), 5_000_000);
  assert_eq!(policy.cap_us(), 60_000_000);

  for attempt in 0..8_u32 {
    let ceiling = Duration::from_micros(policy.ceiling_us(attempt));
    let half = ceiling / 2;
    let floor = half.max(min);
    for _ in 0..64 {
      let delay = policy.equal_jitter_delay(attempt);
      assert!(delay >= min, "attempt {attempt}: {delay:?} < {min:?}");
      assert!(delay >= floor, "attempt {attempt}: {delay:?} < {floor:?}");
      assert!(delay >= half, "attempt {attempt}: {delay:?} < {half:?}");
      assert!(
        delay <= ceiling,
        "attempt {attempt}: {delay:?} > {ceiling:?}"
      );
    }
  }

  let mut state = policy.state();
  for attempt in 0..8_u32 {
    assert_eq!(state.attempt(), attempt);
    let ceiling = Duration::from_micros(policy.ceiling_us(attempt));
    let floor = (ceiling / 2).max(min);
    let delay = state.next_equal_jitter();
    assert!(delay >= min && delay >= floor && delay <= ceiling);
  }
  assert_eq!(state.attempt(), 8);
  state.reset();
  assert_eq!(state.attempt(), 0);
  assert_eq!(state.next_equal_jitter(), min);
}

#[test]
fn equal_jitter_us_is_deterministic_and_bounded() {
  assert_eq!(equal_jitter_us(0, 1_000, 0, 42), 0);
  assert_eq!(equal_jitter_us(1_000, 0, 0, 42), 0);

  let base = 25_000_u64;
  let cap = 5_000_000_u64;
  for attempt in [0_u32, 1, 2, 5, 10, 63, 70] {
    let ceiling = 1_u64
      .checked_shl(attempt.min(63))
      .and_then(|mul| base.checked_mul(mul))
      .map_or(cap, |v| v.min(cap));
    let floor = (ceiling / 2).max(base);
    let a = equal_jitter_us(base, cap, attempt, 0x1234_5678_9abc_def0);
    let b = equal_jitter_us(base, cap, attempt, 0x1234_5678_9abc_def0);
    assert_eq!(a, b);
    for seed in 0_u64..128 {
      let val = equal_jitter_us(base, cap, attempt, seed);
      assert!(
        val >= floor && val >= base && val <= ceiling,
        "attempt {attempt} seed {seed}: {val} not in [{floor}, {ceiling}]"
      );
    }
  }
}
