//! Keyed sliding-window rate limiting.
//!
//! Each key keeps at most `limit` timestamps, bounding memory by the configured
//! quota instead of traffic volume. Timestamps are caller-supplied nanoseconds
//! so tests can drive a virtual clock without reading OS time internally.

use core::{borrow::Borrow, hash::Hash, time::Duration};
use std::collections::VecDeque;

use ihash::{Entry, HashMap, HashMapExt};

/// Maximum initial queue capacity pre-reserved per new key.
const INIT_QUEUE_CAP: usize = 64;

/// Sliding-window limiter keyed by any hashable identity.
#[derive(Debug)]
pub struct WindowRateLimiter<K> {
  limit: u32,
  window_ns: u64,
  accepted: HashMap<K, VecDeque<u64>>,
}

impl<K: Eq + Hash> WindowRateLimiter<K> {
  /// Builds a limiter accepting at most `limit` events per `window`.
  ///
  /// A zero window is clamped to one nanosecond so the limiter still makes
  /// progress instead of rejecting every event.
  #[must_use]
  pub fn new(limit: u32, window: Duration) -> Self {
    let window_ns = u64::try_from(window.as_nanos()).unwrap_or(u64::MAX).max(1);
    Self {
      limit,
      window_ns,
      accepted: HashMap::new(),
    }
  }

  /// Maximum events accepted inside one window.
  #[inline]
  #[must_use]
  pub const fn limit(&self) -> u32 {
    self.limit
  }

  /// Window width in nanoseconds.
  #[inline]
  #[must_use]
  pub const fn window_ns(&self) -> u64 {
    self.window_ns
  }

  /// Number of tracked keys.
  #[inline]
  #[must_use]
  pub fn len(&self) -> usize {
    self.accepted.len()
  }

  /// Whether no key is tracked.
  #[inline]
  #[must_use]
  pub fn is_empty(&self) -> bool {
    self.accepted.is_empty()
  }

  /// Records one event at `now_ns` and reports whether it is allowed.
  #[inline]
  pub fn allow(&mut self, key: K, now_ns: u64) -> bool {
    if self.limit == 0 {
      return false;
    }
    let window_ns = self.window_ns;
    let limit = self.limit as usize;
    match self.accepted.entry(key) {
      Entry::Occupied(mut occ) => Self::push_window(occ.get_mut(), limit, window_ns, now_ns),
      Entry::Vacant(vac) => {
        let mut queue = VecDeque::with_capacity(limit.min(INIT_QUEUE_CAP));
        queue.push_back(now_ns);
        vac.insert(queue);
        true
      }
    }
  }

  /// Borrowed-key lookup variant of [`Self::allow`] that clones `key` only on
  /// first sight.
  #[inline]
  pub fn allow_ref<Q>(&mut self, key: &Q, now_ns: u64) -> bool
  where
    K: Borrow<Q>,
    Q: ?Sized + Eq + Hash + ToOwned<Owned = K>,
  {
    if self.limit == 0 {
      return false;
    }
    let window_ns = self.window_ns;
    let limit = self.limit as usize;
    if let Some(queue) = self.accepted.get_mut(key) {
      return Self::push_window(queue, limit, window_ns, now_ns);
    }
    let mut queue = VecDeque::with_capacity(limit.min(INIT_QUEUE_CAP));
    queue.push_back(now_ns);
    self.accepted.insert(key.to_owned(), queue);
    true
  }

  #[inline]
  fn push_window(queue: &mut VecDeque<u64>, limit: usize, window_ns: u64, now_ns: u64) -> bool {
    while queue
      .front()
      .is_some_and(|stamp| now_ns.saturating_sub(*stamp) >= window_ns)
    {
      queue.pop_front();
    }
    if queue.len() >= limit {
      return false;
    }
    queue.push_back(now_ns);
    true
  }

  /// Events recorded for `key` inside the current window.
  pub fn count(&mut self, key: &K, now_ns: u64) -> u32 {
    let window_ns = self.window_ns;
    let Some(entry) = self.accepted.get_mut(key) else {
      return 0;
    };
    while entry
      .front()
      .is_some_and(|stamp| now_ns.saturating_sub(*stamp) >= window_ns)
    {
      entry.pop_front();
    }
    u32::try_from(entry.len()).unwrap_or(u32::MAX)
  }

  /// Drops expired timestamps for every key.
  pub fn prune(&mut self, now_ns: u64) {
    let window_ns = self.window_ns;
    self.accepted.retain(|_, entry| {
      while entry
        .front()
        .is_some_and(|stamp| now_ns.saturating_sub(*stamp) >= window_ns)
      {
        entry.pop_front();
      }
      !entry.is_empty()
    });
  }

  /// Forgets every event recorded for `key`.
  #[inline]
  pub fn remove(&mut self, key: &K) -> bool {
    self.accepted.remove(key).is_some()
  }

  /// Drops every key and its history.
  #[inline]
  pub fn clear(&mut self) {
    self.accepted.clear();
  }
}
