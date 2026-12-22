use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::{
  panic::{AssertUnwindSafe, catch_unwind},
  sync::{Arc, Barrier},
  thread,
  time::{Duration, Instant},
};

use hio_trait::{CoreId, IoError, IoResult, RemoteWake};

use super::{CORE_NOTIFIED, CORE_PENDING, CORE_SLEEPING, CoreState, CoreWakeGate};

/// Remote wake handle that only counts invocations.
#[derive(Clone)]
struct CountWake {
  wake_cnt: Arc<AtomicUsize>,
}

impl RemoteWake for CountWake {
  fn wake(&self) -> IoResult<()> {
    self.wake_cnt.fetch_add(1, Ordering::AcqRel);
    Ok(())
  }

  fn wake_from_core(&self, _from: CoreId) -> IoResult<()> {
    self.wake()
  }
}

/// Remote wake handle that panics on its first call and succeeds afterwards.
#[derive(Clone)]
struct PanicOnce {
  panicked: Arc<AtomicBool>,
}

impl RemoteWake for PanicOnce {
  fn wake(&self) -> IoResult<()> {
    if !self.panicked.swap(true, Ordering::AcqRel) {
      panic!("the first user wake panics");
    }
    Ok(())
  }

  fn wake_from_core(&self, _from: CoreId) -> IoResult<()> {
    self.wake()
  }
}

/// A panicking user wake must return the claim to `CORE_SLEEPING`, so a later
/// producer can claim the edge and deliver the wake instead of spinning in
/// `await_claim` forever.
#[cfg(panic = "unwind")]
#[test]
fn a_panicking_wake_rolls_the_claim_back() {
  let state = CoreState::new();
  let gate = CoreWakeGate::new_with_state(
    PanicOnce {
      panicked: Arc::new(AtomicBool::new(false)),
    },
    state.clone(),
  );
  assert!(gate.prepare_sleep(|| false));
  let unwound = catch_unwind(AssertUnwindSafe(|| gate.notify()));
  assert!(unwound.is_err(), "the user wake must panic");
  assert_eq!(
    gate.state(),
    CORE_SLEEPING,
    "a panicking wake must release the claim"
  );
  gate
    .notify()
    .expect("the next producer delivers the released claim");
  assert_eq!(gate.state(), CORE_NOTIFIED);
  gate.finish_sleep();
}

/// Set once the delivered-claim producer entered the pending-claim wait.
static DELIVERED_CLAIM_WAIT: AtomicBool = AtomicBool::new(false);

/// Set once the rolled-back-claim producer entered the pending-claim wait.
static ROLLBACK_CLAIM_WAIT: AtomicBool = AtomicBool::new(false);

/// Probe reporting the pending-claim wait of the delivered-claim test.
fn report_delivered_claim_wait() {
  DELIVERED_CLAIM_WAIT.store(true, Ordering::Release);
}

/// Probe reporting the pending-claim wait of the rollback test.
fn report_rollback_claim_wait() {
  ROLLBACK_CLAIM_WAIT.store(true, Ordering::Release);
}

/// Spins until the pending-claim probe reported, failing instead of hanging.
///
/// Waiting for the probe is what makes the following `is_finished` check
/// meaningful: the producer is then inside the wait for a claim the test still
/// holds, so it cannot have reported the notification yet.
fn wait_claim_probe(flag: &AtomicBool, what: &str) {
  let deadline = Instant::now() + Duration::from_secs(10);
  while !flag.load(Ordering::Acquire) {
    assert!(
      Instant::now() < deadline,
      "the producer never reached {what}"
    );
    thread::yield_now();
  }
}

/// A producer that meets a claim waits for its outcome before deciding
/// whether another backend call is needed.
fn check_waiter(probe: fn(), entered: &AtomicBool, outcome: IoResult<()>) {
  let wake_cnt = Arc::new(AtomicUsize::new(0));
  let state = CoreState::new();
  let mut gate = CoreWakeGate::new_with_state(
    CountWake {
      wake_cnt: Arc::clone(&wake_cnt),
    },
    state.clone(),
  );
  entered.store(false, Ordering::Relaxed);
  gate.set_claim_wait_probe(probe);
  assert!(gate.prepare_sleep(|| false));
  let retry = outcome.is_err();
  thread::scope(|scope| {
    let mut waiter = None;
    let result = state.try_notify(|| {
      assert_eq!(gate.state(), CORE_PENDING);
      let peer = scope.spawn(|| gate.notify_from(CoreId(1)));
      wait_claim_probe(entered, "the claim wait");
      assert!(!peer.is_finished());
      waiter = Some(peer);
      outcome
    });
    assert_eq!(result.expect("claimed").is_err(), retry);
    waiter.expect("waiter").join().expect("join").expect("wake");
  });
  assert_eq!(wake_cnt.load(Ordering::Acquire), usize::from(retry));
  assert_eq!(gate.state(), CORE_NOTIFIED);
  gate.finish_sleep();
}

#[test]
fn a_producer_waits_for_a_claim_in_flight() {
  check_waiter(report_delivered_claim_wait, &DELIVERED_CLAIM_WAIT, Ok(()));
}

#[test]
fn a_rolled_back_claim_hands_the_wake_to_the_waiting_producer() {
  check_waiter(
    report_rollback_claim_wait,
    &ROLLBACK_CLAIM_WAIT,
    Err(IoError::closed()),
  );
}

/// The first wake reaches the consumer before its callback returns. The next
/// wake belongs to a later sleep and fails after the first callback settles.
#[derive(Clone)]
struct DelayedWake(Arc<WakeRace>);

struct WakeRace {
  old: Barrier,
  new: Barrier,
  count: AtomicUsize,
  outcome: fn() -> IoResult<()>,
}

impl RemoteWake for DelayedWake {
  fn wake(&self) -> IoResult<()> {
    let race = &self.0;
    match race.count.fetch_add(1, Ordering::Relaxed) {
      0 => {
        race.old.wait();
        race.old.wait();
        (race.outcome)()
      }
      1 => {
        race.new.wait();
        race.new.wait();
        Err(IoError::closed())
      }
      _ => Ok(()),
    }
  }
}

fn check_late_wake(outcome: fn() -> IoResult<()>) -> thread::Result<IoResult<()>> {
  let race = Arc::new(WakeRace {
    old: Barrier::new(2),
    new: Barrier::new(2),
    count: AtomicUsize::new(0),
    outcome,
  });
  let gate = CoreWakeGate::new(DelayedWake(Arc::clone(&race)));
  thread::scope(|scope| {
    assert!(gate.prepare_sleep(|| false));
    let old = scope.spawn(|| gate.notify());
    race.old.wait();
    // A consumer may leave on either a delivered or an unrelated wake.
    gate.finish_sleep();
    for _ in 0..3 {
      assert!(!gate.prepare_sleep(|| true));
    }
    assert!(gate.prepare_sleep(|| false));
    let new = scope.spawn(|| gate.notify_from(CoreId(1)));
    race.new.wait();
    race.old.wait();
    let result = old.join();
    let pending = gate.state();
    race.new.wait();
    assert!(new.join().expect("join").is_err());
    assert_eq!(pending, CORE_PENDING);
    assert_eq!(gate.state(), CORE_SLEEPING);
    gate.notify().expect("retry");
    assert_eq!(race.count.load(Ordering::Relaxed), 3);
    assert_eq!(gate.state(), CORE_NOTIFIED);
    gate.finish_sleep();
    result
  })
}

#[test]
fn late_delivery_does_not_confirm_a_new_claim() {
  check_late_wake(|| Ok(()))
    .expect("join")
    .expect("first wake");
}

#[test]
fn late_failure_does_not_release_a_new_claim() {
  assert!(
    check_late_wake(|| Err(IoError::closed()))
      .expect("join")
      .is_err()
  );
}

#[cfg(panic = "unwind")]
#[test]
fn late_unwind_does_not_release_a_new_claim() {
  assert!(check_late_wake(|| panic!("old wake")).is_err());
}
