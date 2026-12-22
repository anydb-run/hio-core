//! Cross-thread waker slot of one shard loop.

use core::task::Waker;

use hio_queue::RetireSlot;

/// Cross-thread waker slot shared between producers and one shard worker loop.
///
/// The shard registers its loop waker before it reports phase-2 readiness and
/// re-registers on every poll, so every `invoke_on`, `invoke_on_all` or `stop`
/// issued after [`crate::Sharded::start_with_arg`] returns finds a live waker. A wake
/// hands the stored waker to `wake_by_ref()` without cloning it, and a replaced
/// box is retired until the slot drops, so the hot path allocates nothing and
/// the slot stays registered for every later round.
pub(super) struct WakeSlot {
  /// Current waker box and every replaced one, kept alive for a concurrent wake.
  waker: RetireSlot<Waker>,
}

impl WakeSlot {
  pub(super) fn new() -> Self {
    Self {
      waker: RetireSlot::empty(),
    }
  }

  pub(super) fn set_waker(&self, waker: &Waker) {
    let cur = self.waker.load();
    if !cur.is_null() {
      // SAFETY: the current box stays alive until the slot drops, and this is
      // the only writer that replaces it.
      if unsafe { (*cur).will_wake(waker) } {
        return;
      }
    }
    // Cloned only after the `will_wake` check, so a re-poll that targets the
    // already stored waker costs no allocation.
    self.waker.replace(Box::new(waker.clone()));
  }

  pub(super) fn clear(&self) {
    let _ = self.waker.swap_out();
  }

  pub(super) fn wake(&self) {
    let ptr = self.waker.load();
    if !ptr.is_null() {
      // SAFETY: a retired box is freed only when the slot drops, and a live
      // caller holds the slot.
      let waker = unsafe { &*ptr };
      waker.wake_by_ref();
    }
  }

  pub(super) fn wake_take(&self) {
    let old = self.waker.swap_out();
    if !old.is_null() {
      // SAFETY: the swap removes the box from every later lookup, and a
      // producer that loaded it earlier still finds it alive until the slot
      // drops, so a borrowed wake is the only valid operation here.
      let waker = unsafe { &*old };
      waker.wake_by_ref();
    }
  }
}
