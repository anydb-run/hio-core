//! Keyed sliding-window rate limiting.
//!
//! Each key tracks at most `limit` timestamps using inline storage for small
//! bursts and promoting to a heap queue only when a single key exceeds the
//! inline threshold. Total tracked keys are bounded by `max_keys` with O(1) LRU
//! eviction so high-cardinality key floods cannot grow memory without bound.

use core::{
  borrow::Borrow,
  hash::{BuildHasher, Hash},
  time::Duration,
};
use std::collections::VecDeque;

use ihash::{Entry, HashMap, HashMapExt, IBuildHasher};

/// Default upper bound on concurrently tracked keys when callers use `new`.
pub const DEFAULT_MAX_KEYS: usize = 65_536;

/// Maximum timestamps kept inline inside each key slot before heap promotion.
const INLINE_STAMP_CAP: usize = 16;

/// Maximum initial heap queue capacity when a slot promotes beyond inline size.
const INIT_QUEUE_CAP: usize = 64;

/// Sentinel index for empty intrusive links.
const NONE_IDX: u32 = u32::MAX;

/// Sliding-window limiter keyed by any hashable identity.
#[derive(Debug)]
pub struct WindowRateLimiter<K> {
  limit: u32,
  window_ns: u64,
  max_keys: usize,
  hasher: IBuildHasher,
  buckets: HashMap<u64, u32>,
  slots: Vec<Slot<K>>,
  live_len: usize,
  lru_head: u32,
  lru_tail: u32,
  free_head: u32,
}

#[derive(Debug)]
struct Slot<K> {
  data: Option<KeySlot<K>>,
  free_next: u32,
}

#[derive(Debug)]
struct KeySlot<K> {
  key: K,
  hash: u64,
  stamps: StampWindow,
  bucket_next: u32,
  lru_prev: u32,
  lru_next: u32,
}

#[derive(Debug)]
enum StampWindow {
  Inline {
    buf: [u64; INLINE_STAMP_CAP],
    head: u8,
    len: u8,
  },
  Heap(VecDeque<u64>),
}

impl StampWindow {
  #[inline]
  fn new(now_ns: u64) -> Self {
    let mut buf = [0_u64; INLINE_STAMP_CAP];
    buf[0] = now_ns;
    Self::Inline {
      buf,
      head: 0,
      len: 1,
    }
  }

  #[inline]
  fn reset(&mut self, now_ns: u64) {
    *self = Self::new(now_ns);
  }

  #[inline]
  fn len(&self) -> usize {
    match self {
      Self::Inline { len, .. } => *len as usize,
      Self::Heap(queue) => queue.len(),
    }
  }

  #[inline]
  fn is_empty(&self) -> bool {
    self.len() == 0
  }

  #[inline]
  fn expire(&mut self, now_ns: u64, window_ns: u64) {
    match self {
      Self::Inline { buf, head, len } => {
        while *len > 0 {
          let idx = *head as usize;
          if now_ns.saturating_sub(buf[idx]) >= window_ns {
            *head = ((idx + 1) % INLINE_STAMP_CAP) as u8;
            *len -= 1;
          } else {
            break;
          }
        }
      }
      Self::Heap(queue) => {
        while queue
          .front()
          .is_some_and(|stamp| now_ns.saturating_sub(*stamp) >= window_ns)
        {
          queue.pop_front();
        }
      }
    }
  }

  #[inline]
  fn push(&mut self, limit: usize, window_ns: u64, now_ns: u64) -> bool {
    self.expire(now_ns, window_ns);
    if self.len() >= limit {
      return false;
    }
    match self {
      Self::Inline { buf, head, len } => {
        let used = *len as usize;
        if used < INLINE_STAMP_CAP {
          let tail = (*head as usize + used) % INLINE_STAMP_CAP;
          buf[tail] = now_ns;
          *len += 1;
          return true;
        }
        let mut queue = VecDeque::with_capacity(limit.clamp(INLINE_STAMP_CAP + 1, INIT_QUEUE_CAP));
        let start = *head as usize;
        for off in 0..INLINE_STAMP_CAP {
          queue.push_back(buf[(start + off) % INLINE_STAMP_CAP]);
        }
        queue.push_back(now_ns);
        *self = Self::Heap(queue);
        true
      }
      Self::Heap(queue) => {
        queue.push_back(now_ns);
        true
      }
    }
  }
}

impl<K: Eq + Hash> WindowRateLimiter<K> {
  /// Builds a limiter accepting at most `limit` events per `window` across at
  /// most [`DEFAULT_MAX_KEYS`] tracked keys.
  ///
  /// A zero window is clamped to one nanosecond so the limiter still makes
  /// progress instead of rejecting every event.
  #[must_use]
  pub fn new(limit: u32, window: Duration) -> Self {
    Self::with_max_keys(limit, window, DEFAULT_MAX_KEYS)
  }

  /// Builds a limiter with an explicit `max_keys` ceiling.
  ///
  /// When `max_keys` keys are already tracked, inserting a new key evicts the
  /// least recently used key in O(1) time. Setting `max_keys` to `0` rejects
  /// every event.
  #[must_use]
  pub fn with_max_keys(limit: u32, window: Duration, max_keys: usize) -> Self {
    let window_ns = u64::try_from(window.as_nanos()).unwrap_or(u64::MAX).max(1);
    let max_keys = max_keys.min((u32::MAX - 1) as usize);
    Self {
      limit,
      window_ns,
      max_keys,
      hasher: IBuildHasher::default(),
      buckets: HashMap::new(),
      slots: Vec::new(),
      live_len: 0,
      lru_head: NONE_IDX,
      lru_tail: NONE_IDX,
      free_head: NONE_IDX,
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

  /// Maximum number of simultaneously tracked keys before LRU eviction.
  #[inline]
  #[must_use]
  pub const fn max_keys(&self) -> usize {
    self.max_keys
  }

  /// Number of tracked keys.
  #[inline]
  #[must_use]
  pub const fn len(&self) -> usize {
    self.live_len
  }

  /// Whether no key is tracked.
  #[inline]
  #[must_use]
  pub const fn is_empty(&self) -> bool {
    self.live_len == 0
  }

  /// Records one event at `now_ns` and reports whether it is allowed.
  #[inline]
  pub fn allow(&mut self, key: K, now_ns: u64) -> bool {
    if self.limit == 0 || self.max_keys == 0 {
      return false;
    }
    let (hash, found) = self.find_slot(&key);
    if let Some(idx) = found {
      return self.touch_and_push(idx, now_ns);
    }
    self.insert_new(key, hash, now_ns);
    true
  }

  /// Borrowed-key lookup variant of [`Self::allow`] that clones `key` only on
  /// first sight.
  #[inline]
  pub fn allow_ref<Q>(&mut self, key: &Q, now_ns: u64) -> bool
  where
    K: Borrow<Q>,
    Q: ?Sized + Eq + Hash + ToOwned<Owned = K>,
  {
    if self.limit == 0 || self.max_keys == 0 {
      return false;
    }
    let (hash, found) = self.find_slot(key);
    if let Some(idx) = found {
      return self.touch_and_push(idx, now_ns);
    }
    self.insert_new(key.to_owned(), hash, now_ns);
    true
  }

  /// Events recorded for `key` inside the current window.
  pub fn count(&mut self, key: &K, now_ns: u64) -> u32 {
    let (_, Some(idx)) = self.find_slot(key) else {
      return 0;
    };
    let window_ns = self.window_ns;
    let Some(slot) = self.slot_mut(idx) else {
      return 0;
    };
    slot.stamps.expire(now_ns, window_ns);
    u32::try_from(slot.stamps.len()).unwrap_or(u32::MAX)
  }

  /// Drops expired timestamps for every key and reclaims keys whose windows
  /// are completely empty.
  pub fn prune(&mut self, now_ns: u64) {
    let window_ns = self.window_ns;
    let mut curr = self.lru_head;
    while curr != NONE_IDX {
      let Some(slot) = self.slot_mut(curr) else {
        break;
      };
      let next = slot.lru_next;
      slot.stamps.expire(now_ns, window_ns);
      if slot.stamps.is_empty() {
        self.evict_slot(curr);
      }
      curr = next;
    }
  }

  /// Forgets every event recorded for `key`.
  #[inline]
  pub fn remove(&mut self, key: &K) -> bool {
    let (_, Some(idx)) = self.find_slot(key) else {
      return false;
    };
    self.evict_slot(idx);
    true
  }

  /// Drops every key and its history.
  #[inline]
  pub fn clear(&mut self) {
    self.buckets.clear();
    self.slots.clear();
    self.live_len = 0;
    self.lru_head = NONE_IDX;
    self.lru_tail = NONE_IDX;
    self.free_head = NONE_IDX;
  }

  #[inline]
  fn slot(&self, idx: u32) -> Option<&KeySlot<K>> {
    self.slots.get(idx as usize).and_then(|s| s.data.as_ref())
  }

  #[inline]
  fn slot_mut(&mut self, idx: u32) -> Option<&mut KeySlot<K>> {
    self
      .slots
      .get_mut(idx as usize)
      .and_then(|s| s.data.as_mut())
  }

  #[inline]
  fn find_slot<Q>(&self, key: &Q) -> (u64, Option<u32>)
  where
    K: Borrow<Q>,
    Q: ?Sized + Eq + Hash,
  {
    let hash = self.hasher.hash_one(key);
    let mut curr = self.buckets.get(&hash).copied().unwrap_or(NONE_IDX);
    while curr != NONE_IDX {
      let Some(slot) = self.slot(curr) else {
        break;
      };
      if slot.key.borrow() == key {
        return (hash, Some(curr));
      }
      curr = slot.bucket_next;
    }
    (hash, None)
  }

  #[inline]
  fn touch_and_push(&mut self, idx: u32, now_ns: u64) -> bool {
    let limit = self.limit as usize;
    let window_ns = self.window_ns;
    let Some(slot) = self.slot_mut(idx) else {
      return false;
    };
    let ok = slot.stamps.push(limit, window_ns, now_ns);
    self.move_to_tail(idx);
    ok
  }

  #[inline]
  fn insert_new(&mut self, key: K, hash: u64, now_ns: u64) {
    if self.live_len >= self.max_keys {
      let evict_idx = self.lru_head;
      if evict_idx != NONE_IDX {
        self.reuse_oldest(evict_idx, key, hash, now_ns);
        return;
      }
    }

    let idx = if self.free_head != NONE_IDX {
      let free = self.free_head;
      self.free_head = self.slots[free as usize].free_next;
      free
    } else {
      let next_idx = self.slots.len() as u32;
      self.slots.push(Slot {
        data: None,
        free_next: NONE_IDX,
      });
      next_idx
    };

    let bucket_next = match self.buckets.entry(hash) {
      Entry::Occupied(mut occ) => {
        let head = *occ.get();
        *occ.get_mut() = idx;
        head
      }
      Entry::Vacant(vac) => {
        vac.insert(idx);
        NONE_IDX
      }
    };

    self.slots[idx as usize].data = Some(KeySlot {
      key,
      hash,
      stamps: StampWindow::new(now_ns),
      bucket_next,
      lru_prev: NONE_IDX,
      lru_next: NONE_IDX,
    });
    self.slots[idx as usize].free_next = NONE_IDX;
    self.live_len += 1;
    self.link_tail(idx);
  }

  #[inline]
  fn reuse_oldest(&mut self, idx: u32, key: K, hash: u64, now_ns: u64) {
    let Some(old_hash) = self.slot(idx).map(|slot| slot.hash) else {
      return;
    };
    self.unlink_bucket(idx, old_hash);
    self.move_to_tail(idx);

    let bucket_next = match self.buckets.entry(hash) {
      Entry::Occupied(mut occ) => {
        let head = *occ.get();
        *occ.get_mut() = idx;
        head
      }
      Entry::Vacant(vac) => {
        vac.insert(idx);
        NONE_IDX
      }
    };

    if let Some(slot) = self.slot_mut(idx) {
      slot.key = key;
      slot.hash = hash;
      slot.stamps.reset(now_ns);
      slot.bucket_next = bucket_next;
    }
  }

  #[inline]
  fn evict_slot(&mut self, idx: u32) {
    let Some(hash) = self.slot(idx).map(|slot| slot.hash) else {
      return;
    };
    self.unlink_bucket(idx, hash);
    self.unlink_lru(idx);
    self.slots[idx as usize].data = None;
    self.slots[idx as usize].free_next = self.free_head;
    self.free_head = idx;
    self.live_len -= 1;
  }

  #[inline]
  fn unlink_bucket(&mut self, target_idx: u32, hash: u64) {
    let target_next = self
      .slot(target_idx)
      .map_or(NONE_IDX, |slot| slot.bucket_next);
    let Entry::Occupied(mut occ) = self.buckets.entry(hash) else {
      return;
    };
    let mut curr = *occ.get();
    if curr == target_idx {
      if target_next == NONE_IDX {
        occ.remove();
      } else {
        *occ.get_mut() = target_next;
      }
      return;
    }
    while curr != NONE_IDX {
      let next = self.slot(curr).map_or(NONE_IDX, |slot| slot.bucket_next);
      if next == target_idx {
        if let Some(prev_slot) = self.slot_mut(curr) {
          prev_slot.bucket_next = target_next;
        }
        return;
      }
      curr = next;
    }
  }

  #[inline]
  fn link_tail(&mut self, idx: u32) {
    let old_tail = self.lru_tail;
    if let Some(slot) = self.slot_mut(idx) {
      slot.lru_prev = old_tail;
      slot.lru_next = NONE_IDX;
    }
    if old_tail == NONE_IDX {
      self.lru_head = idx;
      self.lru_tail = idx;
    } else {
      if let Some(tail_slot) = self.slot_mut(old_tail) {
        tail_slot.lru_next = idx;
      }
      self.lru_tail = idx;
    }
  }

  #[inline]
  fn unlink_lru(&mut self, idx: u32) {
    let Some((prev, next)) = self.slot(idx).map(|slot| (slot.lru_prev, slot.lru_next)) else {
      return;
    };
    if prev == NONE_IDX {
      self.lru_head = next;
    } else if let Some(prev_slot) = self.slot_mut(prev) {
      prev_slot.lru_next = next;
    }
    if next == NONE_IDX {
      self.lru_tail = prev;
    } else if let Some(next_slot) = self.slot_mut(next) {
      next_slot.lru_prev = prev;
    }
    if let Some(slot) = self.slot_mut(idx) {
      slot.lru_prev = NONE_IDX;
      slot.lru_next = NONE_IDX;
    }
  }

  #[inline]
  fn move_to_tail(&mut self, idx: u32) {
    if self.lru_tail == idx {
      return;
    }
    self.unlink_lru(idx);
    self.link_tail(idx);
  }
}
