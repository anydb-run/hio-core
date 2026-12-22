//! `MultiWait` must release a replaced wait handle outside its registry lock.

use core::{
  ptr,
  sync::atomic::{AtomicPtr, Ordering},
  task::{RawWaker, RawWakerVTable, Waker},
};
use std::sync::Arc;

use parking_lot::{Mutex, MutexGuard};

use super::*;
use crate::sel_state::{SelHandle, SelState};

/// Registry observed from the drop branch of a probe waker.
static TARGET: AtomicPtr<MultiWait> = AtomicPtr::new(ptr::null_mut());

/// Serializes the tests that publish `TARGET`, because the probe drop branch
/// reads whatever registry the last publisher stored.
static TARGET_LOCK: Mutex<()> = Mutex::new(());

/// Serializes one probe test against the other `TARGET` publisher.
fn target_guard() -> MutexGuard<'static, ()> {
  TARGET_LOCK.lock()
}

/// Builds a raw waker whose drop branch asserts the registry lock is free.
fn probe_raw() -> RawWaker {
  RawWaker::new(ptr::null(), &PROBE_VTABLE)
}

static PROBE_VTABLE: RawWakerVTable = RawWakerVTable::new(
  |_| probe_raw(),
  |_| {},
  |_| {},
  |_| {
    // SAFETY: `TARGET` names the `MultiWait` that outlives this poll.
    let mw = unsafe { &*TARGET.load(Ordering::Relaxed) };
    assert!(
      mw.inner.try_lock().is_some(),
      "the replaced wait handle was dropped while the registry lock was held"
    );
  },
);

#[test]
fn replacing_an_async_waker_drops_the_old_handle_outside_the_lock() {
  let _guard = target_guard();
  let mw = MultiWait::new();
  TARGET.store(ptr::from_ref(&mw).cast_mut(), Ordering::Relaxed);
  let node = MultiWait::new_async_node();
  // SAFETY: this test owns `mw` for the whole synchronous poll.
  let a = unsafe { Waker::from_raw(probe_raw()) };
  // SAFETY: `node` stays pinned on this stack for the whole test.
  assert!(unsafe { mw.reg_async(&node, &a) });
  // A different waker misses `will_wake`, so the previous handle is replaced.
  // SAFETY: same pinning contract.
  assert!(unsafe { mw.reg_async(&node, Waker::noop()) });
  // SAFETY: the node is still owned by this scope.
  let _ = unsafe { mw.cancel_async(&node) };
}

#[test]
fn replacing_an_edge_async_waker_drops_the_old_handle_outside_the_lock() {
  let _guard = target_guard();
  let mw = MultiWait::new();
  TARGET.store(ptr::from_ref(&mw).cast_mut(), Ordering::Relaxed);
  let node = MultiWait::new_async_node();
  // SAFETY: this test owns `mw` for the whole synchronous poll.
  let a = unsafe { Waker::from_raw(probe_raw()) };
  // SAFETY: `node` stays pinned on this stack for the whole test.
  assert!(unsafe { mw.reg_async_edge(&node, &a) });
  // A different waker misses `will_wake`, so the previous handle is replaced.
  // SAFETY: same pinning contract.
  assert!(unsafe { mw.reg_async_edge(&node, Waker::noop()) });
  // SAFETY: the node is still owned by this scope.
  let _ = unsafe { mw.cancel_async(&node) };
}

/// A wake that lands between `arm_all(true)` and the selector publishing its
/// wait kind must not clear the registry's selector bit.
///
/// `arm_sel` publishes the intent while `wait_kind` is still `WAIT_IDLE`, so
/// `is_armed()` is false in that window; deriving `sel_armed` from it would
/// leave every later send on the fast path with nobody to wake.
#[test]
fn arm_window_wake_keeps_the_selector_bit() {
  let mw = MultiWait::new();
  let state = SelState::new();
  assert!(mw.add_sel(SelHandle::new(Arc::clone(&state), 0)));
  // Same order as `Select::arm_all(true)`: intent first, then the registries.
  state.set_armed(true);
  mw.arm_sel();
  assert!(!state.is_armed(), "the wait kind must still be unpublished");
  assert!(mw.has_waiter(), "arming must publish the selector bit");

  // A producer wake hits the arm window.
  let _ = mw.wake_one();
  assert!(
    mw.has_waiter(),
    "a wake inside the arm window must not clear the selector bit"
  );

  // The matching disarm still clears it.
  state.set_armed(false);
  mw.sync_sel_armed();
  assert!(!mw.has_waiter(), "disarming must clear the selector bit");
}
