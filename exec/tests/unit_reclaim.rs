//! Reclaim hook registration, clearing and weak-owner behavior.

#![cfg(feature = "std")]

use core::cell::Cell;
use std::rc::Rc;

use hio_exec::{__test_reclaim::ReclaimHookList, CoreContext, RECLAIM_INTERVAL_NS, ReclaimSlot};
use hio_trait::ReclaimHook;

struct RegisterOnDrop {
  list: *const ReclaimHookList,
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
    // synchronously inside it.
    let list = unsafe { &*self.list };
    list.register(Rc::new(NoopHook), 0);
  }
}

struct NoopHook;

impl ReclaimHook for NoopHook {
  fn on_reclaim(&self, _now_ns: u64) {}
}

struct TickHook {
  cnt: Rc<Cell<usize>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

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

  let ctx = CoreContext::with_now_ns(u64::MAX);
  let id = ctx.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&cnt),
  }));
  assert_eq!(ctx.next_reclaim_ns(), None);
  let stat = ctx.advance_time(u64::MAX);
  assert_eq!(stat.reclaimed, 0);
  assert_eq!(cnt.get(), 0);
  assert!(ctx.unregister_reclaim(id));
  let ctx = CoreContext::with_now_ns(u64::MAX - RECLAIM_INTERVAL_NS);
  ctx.register_reclaim(Rc::new(NoopHook));
  assert_eq!(ctx.next_reclaim_ns(), Some(u64::MAX));
}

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
  drop(slot);
  let _guard = ctx.enter();
  assert!(
    !ctx.unregister_reclaim(id),
    "a dropped slot left its hook registered in the owning context"
  );
}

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
    let _guard = b.enter();
    drop(slot);
  }
  let _guard = b.enter();
  assert!(
    b.unregister_reclaim(id_b),
    "dropping A's slot removed B's hook (id_a={id_a:?} id_b={id_b:?})"
  );
}
