//! Single-waiter registry edge tests.

use core::task::Waker;
use std::sync::Arc;

use hio_chan::{
  sel_state::{SelHandle, SelState},
  wait::{BlockNode, SingleWait, WaitReg},
};

/// A blocking registration must clear the async wake token, otherwise the
/// lockless `fast == SW_FUTEX` path stays off for the rest of the channel.
#[test]
fn blocking_registration_clears_stale_async_token() {
  let reg = SingleWait::new();
  // SAFETY: `BlockNode` stays on this stack frame until the test returns.
  unsafe {
    assert!(reg.reg_async(&(), Waker::noop()));
    assert!(reg.wake_one().is_some());
    let _ = reg.cancel_async(&());
    let block = BlockNode::new();
    assert!(reg.reg_blocking(&block));
    assert_eq!(
      reg.__state_byte(),
      SingleWait::__SW_FUTEX,
      "the stale SW_WOKEN_BIT must not survive a blocking registration"
    );
    assert_eq!(reg.wake_one(), Some(false));
    assert_eq!(reg.__state_byte(), SingleWait::__SW_EMPTY);
  }
}

/// A wake that lands between `arm_all(true)` and the selector publishing its
/// wait kind must not clear the channel-side selector bit.
#[test]
fn arm_window_wake_keeps_the_selector_bit() {
  let reg = SingleWait::new();
  let state = SelState::new();
  assert!(reg.add_sel(SelHandle::__new(Arc::clone(&state), 0)));
  state.set_armed(true);
  reg.arm_sel();
  assert!(!state.is_armed(), "the wait kind must still be unpublished");
  assert!(reg.has_waiter(), "arming must publish the selector bit");

  let _ = reg.wake_one();
  assert!(
    reg.has_waiter(),
    "a wake inside the arm window must not clear the selector bit"
  );

  state.set_armed(false);
  reg.disarm_sel();
  assert!(!reg.has_waiter(), "disarming must clear the selector bit");
}
