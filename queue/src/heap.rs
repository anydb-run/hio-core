//! Batched return of freed segmented-queue blocks to the operating system.
//!
//! A segmented queue allocates one small block per few dozen messages, so a
//! burst such as a million-message flood leaves thousands of blocks on the C
//! allocator's free lists. glibc keeps those pages resident after `free`, so a
//! dropped queue looks unreclaimed in resident-memory measurements until the
//! heap is trimmed. Trimming once per batch amortizes the (cold) call and keeps
//! an ordinary channel drop from paying it at all.

#[cfg(all(feature = "std", target_os = "linux", target_env = "gnu", not(miri)))]
mod imp {
  use core::sync::atomic::{AtomicUsize, Ordering};

  /// Blocks freed across queues before the C heap is asked to return pages.
  const TRIM_BATCH: usize = 256;

  static PENDING_BLOCK: AtomicUsize = AtomicUsize::new(0);

  /// Records `block` freshly freed blocks, trimming the C heap once a batch is gone.
  #[inline]
  pub(super) fn note_freed_block(block: usize) {
    if block == 0 {
      return;
    }
    let prev = PENDING_BLOCK.fetch_add(block, Ordering::Relaxed);
    if prev + block >= TRIM_BATCH {
      // The batch threshold is already crossed, so the counter is only reset:
      // the `fetch_add` above, not this store, is the RMW that observed it.
      PENDING_BLOCK.store(0, Ordering::Relaxed);
      // SAFETY: `malloc_trim` takes no pointers and only releases already free
      // heap pages back to the kernel.
      unsafe { libc::malloc_trim(0) };
    }
  }
}

#[cfg(not(all(feature = "std", target_os = "linux", target_env = "gnu", not(miri))))]
mod imp {
  /// No allocator-wide trim exists on this target; frees still return to the allocator.
  #[inline]
  pub(super) fn note_freed_block(_block: usize) {}
}

/// Records freed segmented-queue blocks, trimming the C heap once per batch.
#[inline]
pub(crate) fn note_freed_block(block: usize) {
  imp::note_freed_block(block);
}
