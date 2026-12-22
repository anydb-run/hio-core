//! Bare core-local slots and the hook dispatch of the scheduler TLS.

use alloc::boxed::Box;

use super::*;

/// A test slot is initialized once and keeps its values across accesses.
#[test]
fn bare_slot_keeps_state_across_access() {
  let slot = Box::new(BareCoreTlsSlot::new());
  let first = slot.state();
  let id = first.next_ctx_id();
  assert_eq!(id, 1);
  first.cur_task.set(None);
  first.owner_id.set(0);
  let second = slot.state();
  assert_eq!(second.next_ctx_id(), 2);
  assert_eq!(second.owner_id(), second.owner_id());
  assert_ne!(second.owner_id(), 0);
}

/// Two slots never share an identifier sequence.
#[test]
fn bare_slot_is_independent() {
  let first = Box::new(BareCoreTlsSlot::new());
  let second = Box::new(BareCoreTlsSlot::new());
  let a = first.state();
  let b = second.state();
  assert_eq!(a.next_ctx_id(), 1);
  assert_eq!(a.next_ctx_id(), 2);
  assert_eq!(b.next_ctx_id(), 1);
}

/// The hook dispatch names the running core and returns the slot it owns.
#[test]
fn bare_hook_selects_the_registered_core_slot() {
  static SLOT_LOW: BareCoreTlsSlot = BareCoreTlsSlot::new();
  static SLOT_HIGH: BareCoreTlsSlot = BareCoreTlsSlot::new();

  fn cur_core_id() -> usize {
    1
  }

  fn slot_of(core_id: usize) -> *mut BareCoreTlsSlot {
    let slot = if core_id == 1 {
      &raw const SLOT_LOW
    } else {
      &raw const SLOT_HIGH
    };
    // The registry only reads through the returned pointer; a firmware owns
    // the storage and keeps it alive for the whole process.
    slot.cast_mut()
  }

  let hook = BareTlsHook {
    cur_core_id,
    slot_of,
  };
  let other = (&raw const SLOT_HIGH).cast_mut();
  let selected = resolve_slot(Some(hook), other);
  assert_eq!(selected, (&raw const SLOT_LOW).cast_mut());

  let fallback = (&raw const SLOT_HIGH).cast_mut();
  let chosen = resolve_slot(None, fallback);
  assert_eq!(chosen, fallback);
}

/// The host accessor reaches the same state for consecutive calls.
#[test]
fn with_state_is_stable_on_one_thread() {
  let id = with_state(ExecTlsState::owner_id).unwrap();
  assert_eq!(id, current_owner_id());
  assert_eq!(try_current_owner_id(), Some(id));
  let ctx = with_state(|state| state.next_ctx_id()).unwrap();
  let next = with_state(|state| state.core_ctx.get()).unwrap();
  assert!(next.is_none());
  assert!(ctx >= 1);
}
