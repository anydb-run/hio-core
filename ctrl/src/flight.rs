//! Single-flight queue that collapses concurrent loads of one key.
//!
//! Followers lazily share a [`hio_sync::Notify`] backed by an intrusive waiter
//! list, so uncontended leader acquisitions perform zero heap allocations, a
//! cancelled follower unlinks itself on drop, and wakeup stays O(1) per waiter.
//! The leader guard always removes its entry and wakes followers, including on
//! cancellation or unwind, so no waiter can ever be stranded.

use core::{cell::RefCell, hash::Hash};
use std::rc::Rc;

use hio_sync::Notify;
use ihash::{Entry, HashMap, HashMapExt};

/// Optional waiter notification created lazily when a follower arrives.
type WaiterSlot = Option<Rc<Notify>>;

/// Single-flight queue keyed by the identity of one load.
#[derive(Debug)]
pub struct SingleFlight<K> {
  entry: RefCell<HashMap<K, WaiterSlot>>,
}

impl<K: Eq + Hash + Clone> SingleFlight<K> {
  /// Creates an empty queue.
  #[inline]
  #[must_use]
  pub fn new() -> Self {
    Self {
      entry: RefCell::new(HashMap::new()),
    }
  }

  /// Registers `key` as led by the caller, or reports that a leader exists.
  #[inline]
  pub fn enter(&self, key: K) -> Option<FlightLead<'_, K>> {
    let mut map = self.entry.borrow_mut();
    match map.entry(key) {
      Entry::Occupied(_) => None,
      Entry::Vacant(vac) => {
        let key_copy = vac.key().clone();
        vac.insert(None);
        Some(FlightLead {
          flight: self,
          key: key_copy,
        })
      }
    }
  }

  /// Awaits the completion of the current leader, if any.
  pub async fn wait(&self, key: &K) {
    let notify = {
      let mut map = self.entry.borrow_mut();
      match map.get_mut(key) {
        None => None,
        Some(Some(existing)) => Some(Rc::clone(existing)),
        Some(slot @ None) => {
          let created = Rc::new(Notify::new());
          *slot = Some(Rc::clone(&created));
          Some(created)
        }
      }
    };
    if let Some(notify) = notify {
      notify.notified().await;
    }
  }

  /// Whether a leader currently owns `key`.
  #[inline]
  pub fn is_leader(&self, key: &K) -> bool {
    self.entry.borrow().contains_key(key)
  }

  /// Wakes every follower of one completed leader.
  #[inline]
  fn finish(&self, key: &K) {
    let Some(maybe_notify) = self.entry.borrow_mut().remove(key) else {
      return;
    };
    if let Some(notify) = maybe_notify {
      notify.notify_waiter_li();
    }
  }
}

impl<K: Eq + Hash + Clone> Default for SingleFlight<K> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Leader guard that always releases its followers.
#[derive(Debug)]
pub struct FlightLead<'a, K: Eq + Hash + Clone> {
  flight: &'a SingleFlight<K>,
  key: K,
}

impl<K: Eq + Hash + Clone> Drop for FlightLead<'_, K> {
  #[inline]
  fn drop(&mut self) {
    self.flight.finish(&self.key);
  }
}
