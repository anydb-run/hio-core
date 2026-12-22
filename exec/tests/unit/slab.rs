//! Block reuse, class bounds and idle reclaim of the task slab.

use alloc::vec::Vec;

use super::*;
use crate::{CoreContext, RECLAIM_INTERVAL_NS};

/// A released block comes back from the same class free list with the same
/// address, so a task cell never moves while it is alive.
#[test]
fn reuses_the_same_class_block_address() {
  TaskSlab::reclaim_idle();
  TaskSlab::reclaim_idle();
  let first = TaskSlab::alloc(0);
  TaskSlab::free(0, first);
  let second = TaskSlab::alloc(0);
  assert_eq!(first, second);
  TaskSlab::free(0, second);
}

/// A class touched since the last tick keeps its cache; a class left idle for
/// a whole tick returns every block to the arena.
#[test]
fn idle_reclaim_keeps_recent_and_releases_stale() {
  TaskSlab::reclaim_idle();
  TaskSlab::reclaim_idle();
  let block = TaskSlab::alloc(0);
  TaskSlab::free(0, block);
  assert!(TaskSlab::has_cached());

  // The block was used in this tick, so the first reclaim keeps it.
  TaskSlab::reclaim_idle();
  assert!(TaskSlab::has_cached());

  // A full untouched tick releases it.
  TaskSlab::reclaim_idle();
  assert!(!TaskSlab::has_cached());
}

/// Cells above the largest class keep a dedicated allocation instead of a
/// pooled block.
#[test]
fn class_of_bounds_the_pooled_cell() {
  assert_eq!(TaskSlab::class_of(1, 1), Some(0));
  assert_eq!(
    TaskSlab::class_of(CLASS_SIZE_LI[CLASS_CNT - 1], BLOCK_ALIGN),
    Some(CLASS_CNT - 1)
  );
  assert_eq!(
    TaskSlab::class_of(CLASS_SIZE_LI[CLASS_CNT - 1] + 1, 8),
    None
  );
  // An over-aligned cell also stays out of the pool.
  assert_eq!(TaskSlab::class_of(8, BLOCK_ALIGN + 1), None);
}

/// Returning every block of a page and flushing the cache keeps the pool
/// usable: the next allocation still yields a valid, aligned block.
#[test]
fn page_reclaims_when_every_block_is_free() {
  TaskSlab::reclaim_idle();
  TaskSlab::reclaim_idle();
  let block_li: Vec<_> = (0..block_cnt(0)).map(|_| TaskSlab::alloc(0)).collect();
  for block in block_li {
    TaskSlab::free(0, block);
  }
  TaskSlab::reclaim_idle();
  TaskSlab::reclaim_idle();
  let fresh = TaskSlab::alloc(0);
  assert_eq!(fresh.as_ptr().addr() % BLOCK_ALIGN, 0);
  TaskSlab::free(0, fresh);
}

/// A cached block with the clock at `u64::MAX` has no next reclaim deadline, so
/// the executor parks instead of spinning on a zero timeout.
#[test]
fn saturated_clock_slab_reclaim_has_no_deadline() {
  TaskSlab::reclaim_idle();
  let block = TaskSlab::alloc(0);
  TaskSlab::free(0, block);
  assert!(TaskSlab::has_cached());

  let ctx = CoreContext::with_now_ns(u64::MAX);
  assert_eq!(ctx.next_slab_reclaim_ns(), None);
  assert_eq!(ctx.next_wakeup_ns(), None);

  // One interval below the end of the timeline the tick still resolves.
  let ctx = CoreContext::with_now_ns(u64::MAX - RECLAIM_INTERVAL_NS);
  assert_eq!(ctx.next_slab_reclaim_ns(), Some(u64::MAX));
}
