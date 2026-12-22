//! Reclaim hook registration, clearing and weak-owner behavior.

use alloc::rc::Rc;
use core::cell::Cell;

use super::*;
use crate::CoreContext;

/// Hook that registers a sibling the first time its destructor runs.
struct RegisterOnDrop {
  /// List the destructor re-enters.
  list: *const ReclaimHookList,
  /// Guards against a destructor that fires more than once.
  fired: Cell<bool>,
}

impl ReclaimHook for RegisterOnDrop {
  fn on_reclaim(&self, _now_ns: u64) {}
}

impl Drop for RegisterOnDrop {
  fn drop(&mut self) {
    if self.fired.replace(true) {
      return;
    }
    // SAFETY: `clear` owns the list for the whole call and drops this hook
    // synchronously inside it, so the pointer stays valid.
    let list = unsafe { &*self.list };
    list.register(Rc::new(NoopHook), 0);
  }
}

/// Hook that does nothing; stands in for a reentrantly registered sibling.
struct NoopHook;

impl ReclaimHook for NoopHook {
  fn on_reclaim(&self, _now_ns: u64) {}
}

/// Hook that counts the reclaim ticks it receives.
struct TickHook {
  /// Ticks offered so far.
  cnt: Rc<Cell<usize>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// A clock at `u64::MAX` has no next reclaim interval, so the list and the
/// context report no deadline and never replay the hooks on every turn.
#[test]
fn saturated_clock_has_no_reclaim_deadline() {
  let cnt = Rc::new(Cell::new(0));
  let origin = u64::MAX - RECLAIM_INTERVAL_NS / 2;
  let list = ReclaimHookList::new(origin, 0);
  list.register(
    Rc::new(TickHook {
      cnt: Rc::clone(&cnt),
    }),
    origin,
  );
  assert_eq!(list.next_reclaim_ns(), None);
  assert_eq!(list.run_due(u64::MAX), 0);
  assert_eq!(cnt.get(), 0, "a saturated deadline must not fire hooks");

  // The context follows the same rule on every turn instead of busy-looping on
  // a deadline the clock already reached.
  let ctx = CoreContext::with_now_ns(u64::MAX);
  let id = ctx.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&cnt),
  }));
  assert_eq!(ctx.next_reclaim_ns(), None);
  let stat = ctx.advance_time(u64::MAX);
  assert_eq!(stat.reclaimed, 0);
  assert_eq!(cnt.get(), 0);
  // A clock one interval below the end of the timeline still has a deadline.
  assert!(ctx.unregister_reclaim(id));
  let ctx = CoreContext::with_now_ns(u64::MAX - RECLAIM_INTERVAL_NS);
  ctx.register_reclaim(Rc::new(NoopHook));
  assert_eq!(ctx.next_reclaim_ns(), Some(u64::MAX));
}

/// A hook destructor that re-enters `register` must not survive `clear`.
#[test]
fn clear_drops_hooks_registered_during_drop() {
  let list = ReclaimHookList::new(0, 1);
  list.register(
    Rc::new(RegisterOnDrop {
      list: &raw const list,
      fired: Cell::new(false),
    }),
    0,
  );
  assert!(!list.is_empty());
  list.clear();
  assert!(
    list.is_empty(),
    "a hook registered during Drop is swept by the same clear"
  );
}

/// Dropping an armed slot outside any entered context must still remove the hook.
#[test]
fn dropping_a_reclaim_slot_outside_an_entered_context_unregisters_it() {
  let ctx = CoreContext::new();
  let slot = ReclaimSlot::new();
  let id = {
    let _guard = ctx.enter();
    slot
      .arm(Rc::new(NoopHook))
      .expect("register on the entered context")
  };
  // The slot leaves the drive loop, so no context is entered any more.
  drop(slot);
  let _guard = ctx.enter();
  assert!(
    !ctx.unregister_reclaim(id),
    "a dropped slot left its hook registered in the owning context"
  );
}

/// A slot armed on one context must never remove a hook of another one, even
/// when the other context is the innermost one while it drops.
#[test]
fn dropping_a_slot_of_one_context_never_touches_another_context() {
  let a = CoreContext::new();
  let b = CoreContext::new();
  let slot = ReclaimSlot::new();
  let id_a = {
    let _guard = a.enter();
    slot.arm(Rc::new(NoopHook)).expect("arm on a")
  };
  let id_b = {
    let _guard = b.enter();
    b.register_reclaim(Rc::new(NoopHook))
  };
  {
    // A different context is innermost while A's slot drops.
    let _guard = b.enter();
    drop(slot);
  }
  let _guard = b.enter();
  assert!(
    b.unregister_reclaim(id_b),
    "dropping A's slot removed B's hook (id_a={id_a:?} id_b={id_b:?})"
  );
}
