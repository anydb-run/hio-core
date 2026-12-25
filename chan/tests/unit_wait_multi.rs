//! `MultiWait` must release a replaced wait handle outside its registry lock.

use core::{
  ptr,
  sync::atomic::{AtomicPtr, Ordering},
  task::{RawWaker, RawWakerVTable, Waker},
};
use std::sync::Arc;

use hio_chan::{
  sel_state::{SelHandle, SelState},
  wait::{MultiWait, WaitReg},
};
use parking_lot::{Mutex, MutexGuard};

/// Registry observed from the drop branch of a probe waker.
static TARGET: AtomicPtr<MultiWait> = AtomicPtr::new(ptr::null_mut());

/// Serializes the tests that publish `TARGET`, because the probe drop branch
/// reads whatever registry the last publisher stored.
static TARGET_LOCK: Mutex<()> = Mutex::new(());

fn target_guard() -> MutexGuard<'static, ()> {
  TARGET_LOCK.lock()
}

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
      mw.__is_unlocked(),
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
  // SAFETY: same pinning contract.
  assert!(unsafe { mw.reg_async_edge(&node, Waker::noop()) });
  // SAFETY: the node is still owned by this scope.
  let _ = unsafe { mw.cancel_async(&node) };
}

#[test]
fn arm_window_wake_keeps_the_selector_bit() {
  let mw = MultiWait::new();
  let state = SelState::new();
  assert!(mw.add_sel(SelHandle::__new(Arc::clone(&state), 0)));
  state.set_armed(true);
  mw.arm_sel();
  assert!(!state.is_armed(), "the wait kind must still be unpublished");
  assert!(mw.has_waiter(), "arming must publish the selector bit");

  let _ = mw.wake_one();
  assert!(
    mw.has_waiter(),
    "a wake inside the arm window must not clear the selector bit"
  );

  state.set_armed(false);
  mw.__sync_sel_armed();
  assert!(!mw.has_waiter(), "disarming must clear the selector bit");
}
