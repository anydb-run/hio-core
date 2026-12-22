//! Weak hook list scratch drain: registration, dead pruning and idle capacity reclaim.

use std::rc::Rc;

use hio_slab::WeakHookList;

trait Hook {
  fn hit(&self) -> u8;
}

struct Owner(u8);

impl Hook for Owner {
  fn hit(&self) -> u8 {
    self.0
  }
}

#[test]
fn drain_runs_live_hooks_and_keeps_them_registered() {
  let mut list = WeakHookList::<dyn Hook>::new();
  assert!(list.is_empty());
  let first = Rc::new(Owner(3)) as Rc<dyn Hook>;
  let dead = Rc::new(Owner(5)) as Rc<dyn Hook>;
  let second = Rc::new(Owner(8)) as Rc<dyn Hook>;
  list.register_rc(&first);
  list.register_rc(&dead);
  list.register(Rc::downgrade(&second));
  drop(dead);

  let mut seen = Vec::new();
  list.drain_with(|hook| seen.push(hook.hit()));
  assert_eq!(seen, [3, 8]);
  assert_eq!(list.upgrade_all().len(), 2, "the dead hook is pruned");

  list.drain_with(|hook| seen.push(hook.hit()));
  assert_eq!(seen, [3, 8, 3, 8]);
}

#[test]
fn reclaim_idle_releases_allocations_of_an_empty_list() {
  let mut list = WeakHookList::<Owner>::new();
  let owner_li: Vec<Rc<Owner>> = (0..64u8).map(|idx| Rc::new(Owner(idx))).collect();
  for owner in &owner_li {
    list.register_rc(owner);
  }
  assert!(list.has_idle_capacity());

  drop(owner_li);
  list.reclaim_idle();
  assert!(list.is_empty());
  assert!(!list.has_idle_capacity());
}

#[test]
fn clear_drops_every_hook() {
  let mut list = WeakHookList::<Owner>::new();
  let owner = Rc::new(Owner(1));
  list.register_rc(&owner);
  list.clear();
  assert!(list.is_empty());
  drop(owner);
  assert!(!list.has_idle_capacity());
}
