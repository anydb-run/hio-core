//! Single-bit spin lock over one atomic word, shared by the channel wait kernels.
//!
//! [`crate::wait::SingleWait`] and the oneshot kernel reserve one bit of their
//! protocol word as a mutual-exclusion flag over cold slots. Acquisition is a
//! `fetch_or` plus a backoff spin; release publishes the bit-free value with
//! `Release`, so the same store also carries any state transition decided under
//! the lock.

use core::{
  ops::{BitAnd, Not},
  sync::atomic::{AtomicU8, AtomicU32, Ordering},
};

use hio_queue::Backoff;

/// Atomic integer usable as the carrier of a one-bit spin lock.
pub(crate) trait BitLockWord: Sync {
  /// Unsigned primitive matching the atomic word width.
  type Mask: Copy + Eq + BitAnd<Output = Self::Mask> + Not<Output = Self::Mask>;

  /// All-bits-zero value, i.e. every lock bit free.
  const EMPTY: Self::Mask;

  /// Relaxed load used only to observe the lock bit while spinning.
  fn probe(&self) -> Self::Mask;
  /// Sets `mask` (`AcqRel`), returning the whole previous word.
  fn fetch_or_mask(&self, mask: Self::Mask) -> Self::Mask;
  /// Publishes `val` with `Release`.
  fn store_release(&self, val: Self::Mask);
  /// Clears `mask` with `Release`, keeping concurrent lock-free updates.
  fn fetch_and_release(&self, mask: Self::Mask);
}

impl BitLockWord for AtomicU8 {
  type Mask = u8;
  const EMPTY: u8 = 0;

  #[inline]
  fn probe(&self) -> u8 {
    self.load(Ordering::Relaxed)
  }

  #[inline]
  fn fetch_or_mask(&self, mask: u8) -> u8 {
    self.fetch_or(mask, Ordering::AcqRel)
  }

  #[inline]
  fn store_release(&self, val: u8) {
    self.store(val, Ordering::Release)
  }

  #[inline]
  fn fetch_and_release(&self, mask: u8) {
    self.fetch_and(mask, Ordering::Release);
  }
}

impl BitLockWord for AtomicU32 {
  type Mask = u32;
  const EMPTY: u32 = 0;

  #[inline]
  fn probe(&self) -> u32 {
    self.load(Ordering::Relaxed)
  }

  #[inline]
  fn fetch_or_mask(&self, mask: u32) -> u32 {
    self.fetch_or(mask, Ordering::AcqRel)
  }

  #[inline]
  fn store_release(&self, val: u32) {
    self.store(val, Ordering::Release)
  }

  #[inline]
  fn fetch_and_release(&self, mask: u32) {
    self.fetch_and(mask, Ordering::Release);
  }
}

/// Acquires `bit` on `word`, spinning with backoff until the bit is free.
///
/// Returns the whole word observed before `bit` was set.
#[inline]
pub(crate) fn lock_bit<W: BitLockWord>(word: &W, bit: W::Mask) -> W::Mask {
  let mut backoff = Backoff::new();
  loop {
    let prev = word.fetch_or_mask(bit);
    if (prev & bit) == W::EMPTY {
      return prev;
    }
    while (word.probe() & bit) != W::EMPTY {
      backoff.spin();
    }
  }
}

/// Releases `bit` by publishing `val` (already bit-free) with one `Release` store.
///
/// The store doubles as the state transition, exactly like the previous inline
/// `unlock_state` / `publish_state` writers.
#[inline]
pub(crate) fn unlock_store<W: BitLockWord>(word: &W, bit: W::Mask, val: W::Mask) {
  word.store_release(val & !bit);
}

/// Releases `bit` with a `Release` `fetch_and`, preserving any lock-free bit
/// updates other threads made to the word while the lock was held.
#[inline]
pub(crate) fn unlock_keep<W: BitLockWord>(word: &W, bit: W::Mask) {
  word.fetch_and_release(!bit);
}
