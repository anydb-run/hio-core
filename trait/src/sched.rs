//! Single-core scheduling and time contract.
//!
//! A protocol layer that needs to hand work back to the loop, read the clock or
//! register a periodic clean-up task must not name the concrete executor.
//! [`LocalSpawn`] covers the cold path of queueing one boxed task, [`Clock`]
//! gives a monotonic nanosecond reading on the same core, and [`ReclaimHook`]
//! lets an idle-time memory owner subscribe to the loop's low-frequency reclaim
//! tick, so a buffer pool or a connection table can shrink itself without
//! owning a timer.

use alloc::{boxed::Box, rc::Rc};
use core::{future::Future, pin::Pin};

/// Handle that queues one boxed task on the owning core.
///
/// The future carries no `Send` bound: every task stays on the thread that
/// created it, so it may capture `Rc`, `RefCell` and other single-thread state.
/// Boxed futures are the cold fallback; a hot path spawns a concrete future
/// through the executor's generic entry instead.
pub trait LocalSpawn {
  /// Queues `fut` on the loop that owns this handle.
  fn spawn_boxed(&self, fut: Pin<Box<dyn Future<Output = ()>>>);
}

/// Monotonic clock read from the owning core.
///
/// A reading is only comparable with another reading from the same clock and
/// must not be treated as wall-clock time.
pub trait Clock {
  /// Nanoseconds since an arbitrary fixed origin of this clock.
  fn now_ns(&self) -> u64;
}

/// Subscription to the loop's periodic idle-memory reclaim tick.
///
/// The method takes `&self` and no generic parameter, so an owner can be kept
/// as `Rc<dyn ReclaimHook>` and dispatched by one registry that outlives the
/// concrete pool type.
pub trait ReclaimHook {
  /// Offers one reclaim opportunity stamped with `now_ns`.
  ///
  /// The hook decides how much state to release; a fast tick releases nothing
  /// and simply refreshes the pressure estimate.
  fn on_reclaim(&self, now_ns: u64);

  /// Whether an idle pass could still release memory.
  ///
  /// A loop arms its reclaim deadline only while this reports `true`, so an
  /// idle owner that already returned everything can let the loop sleep
  /// unbounded. The default keeps the previous behaviour for hooks that cannot
  /// tell, and a hook that tracks its own idle state overrides it.
  #[inline]
  fn has_reclaim(&self) -> bool {
    true
  }

  /// Whether the hook owner is still alive.
  ///
  /// A live hook keeps the loop's reclaim schedule armed even when it
  /// currently has nothing to release, because it may become reclaimable
  /// later. A weak adapter whose owner already dropped returns `false` here,
  /// so an otherwise idle loop can park unbounded instead of waking for a
  /// callback that can never do anything. The default reports `true` for
  /// hooks that own their state directly.
  #[inline]
  fn is_alive(&self) -> bool {
    true
  }
}

impl<T: LocalSpawn + ?Sized> LocalSpawn for &T {
  #[inline]
  fn spawn_boxed(&self, fut: Pin<Box<dyn Future<Output = ()>>>) {
    T::spawn_boxed(self, fut);
  }
}

impl<T: LocalSpawn + ?Sized> LocalSpawn for Rc<T> {
  #[inline]
  fn spawn_boxed(&self, fut: Pin<Box<dyn Future<Output = ()>>>) {
    T::spawn_boxed(self, fut);
  }
}

impl<T: Clock + ?Sized> Clock for &T {
  #[inline]
  fn now_ns(&self) -> u64 {
    T::now_ns(self)
  }
}

impl<T: Clock + ?Sized> Clock for Rc<T> {
  #[inline]
  fn now_ns(&self) -> u64 {
    T::now_ns(self)
  }
}

impl<T: ReclaimHook + ?Sized> ReclaimHook for &T {
  #[inline]
  fn on_reclaim(&self, now_ns: u64) {
    T::on_reclaim(self, now_ns);
  }

  #[inline]
  fn has_reclaim(&self) -> bool {
    T::has_reclaim(self)
  }

  #[inline]
  fn is_alive(&self) -> bool {
    T::is_alive(self)
  }
}

impl<T: ReclaimHook + ?Sized> ReclaimHook for Rc<T> {
  #[inline]
  fn on_reclaim(&self, now_ns: u64) {
    T::on_reclaim(self, now_ns);
  }

  #[inline]
  fn has_reclaim(&self) -> bool {
    T::has_reclaim(self)
  }

  #[inline]
  fn is_alive(&self) -> bool {
    T::is_alive(self)
  }
}
