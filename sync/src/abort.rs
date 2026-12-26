//! Single-core cooperative cancellation broadcast (`AbortSource` / `AbortToken`).
//!
//! Sharing within a single core uses plain `Rc` and `Cell` state with zero atomic
//! instructions. Awaiting cancellation links a stack-pinned wait node into an
//! intrusive list so awaiting and dropping cancelled futures allocate zero heap
//! memory.

use alloc::rc::Rc;
use core::{
  cell::{Cell, RefCell},
  fmt::{Debug, Formatter, Result as FmtResult},
  future::Future,
  mem::ManuallyDrop,
  ops::Deref,
  pin::Pin,
  ptr::NonNull,
  task::{Context, Poll},
};

use hio_slab::IntrusiveList;

use crate::{
  error::AbortedError,
  waiter::{Enqueue, Settle, WaiterNode, WaiterState, grant_all},
};

/// Shared single-core state behind [`AbortSource`] and [`AbortToken`].
struct AbortInner {
  aborted: Cell<bool>,
  waiter_li: RefCell<IntrusiveList<WaiterNode>>,
}

impl AbortInner {
  #[inline]
  fn new() -> Self {
    Self {
      aborted: Cell::new(false),
      waiter_li: RefCell::new(IntrusiveList::new()),
    }
  }

  /// Marks the source aborted and wakes every linked listener.
  ///
  /// The flag is set before the drain so a listener polled from a wake callback
  /// already observes the abort, and the drain stays resumable instead of being
  /// guarded by the flag: a waker that panics leaves the remaining listeners
  /// linked, and the next `abort` call finishes waking them.
  ///
  /// Each node is popped and marked granted before its waker runs, so a
  /// re-entrant `abort` from a wake callback drains the following nodes and the
  /// outer drain never touches a node twice. The chain borrow ends before the
  /// wake, so a waker destructor may re-enter this source.
  fn trigger(&self) {
    self.aborted.set(true);
    grant_all(&self.waiter_li);
  }
}

/// Signal emitter that cancels all associated [`AbortToken`] listeners on one core.
pub struct AbortSource {
  inner: Rc<AbortInner>,
}

impl AbortSource {
  /// Creates a new un-aborted cancellation source.
  #[inline]
  pub fn new() -> Self {
    Self {
      inner: Rc::new(AbortInner::new()),
    }
  }

  /// Returns a stable single-core identity for the shared cancellation source.
  #[inline]
  #[must_use]
  pub fn id(&self) -> usize {
    Rc::as_ptr(&self.inner).addr()
  }

  /// Creates a lightweight single-core cloneable listener token.
  #[inline]
  pub fn token(&self) -> AbortToken {
    AbortToken {
      inner: Rc::clone(&self.inner),
    }
  }

  /// Triggers abort immediately and wakes all currently registered listeners.
  #[inline]
  pub fn abort(&self) {
    self.inner.trigger();
  }

  /// Whether abort has already been requested.
  #[inline]
  pub fn is_aborted(&self) -> bool {
    self.inner.aborted.get()
  }

  /// Returns `Err(AbortedError)` once aborted, or `Ok(())` while active.
  #[inline]
  pub fn check(&self) -> Result<(), AbortedError> {
    if self.is_aborted() {
      Err(AbortedError)
    } else {
      Ok(())
    }
  }

  /// Closes this cancellation source and consumes it into an RAII drop guard.
  #[inline]
  pub fn into_guard(self) -> AbortGuard {
    AbortGuard::from_source(self)
  }

  /// Waits until [`Self::abort`] is invoked.
  #[inline]
  pub fn aborted(&self) -> AbortFut<'_> {
    AbortFut {
      inner: &self.inner,
      waiter: WaiterNode::new(),
    }
  }
}

impl Default for AbortSource {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Debug for AbortSource {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("AbortSource")
      .field("aborted", &self.is_aborted())
      .finish()
  }
}

/// Guard that calls [`AbortSource::abort`] when dropped unless disarmed.
pub struct AbortGuard {
  source: ManuallyDrop<AbortSource>,
}

impl AbortGuard {
  /// Creates a guard backed by a fresh [`AbortSource`].
  #[inline]
  pub fn new() -> Self {
    Self::from_source(AbortSource::new())
  }

  /// Wraps an existing [`AbortSource`].
  #[inline]
  pub const fn from_source(source: AbortSource) -> Self {
    Self {
      source: ManuallyDrop::new(source),
    }
  }

  /// Borrows the underlying [`AbortSource`].
  #[inline]
  pub fn source(&self) -> &AbortSource {
    &self.source
  }

  /// Releases the underlying [`AbortSource`] without triggering abort.
  #[inline]
  pub fn disarm(self) -> AbortSource {
    let mut this = ManuallyDrop::new(self);
    // SAFETY: `this` is suppressed from running `Drop`, so taking `source` moves
    // it out exactly once.
    unsafe { ManuallyDrop::take(&mut this.source) }
  }
}

impl Default for AbortGuard {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Deref for AbortGuard {
  type Target = AbortSource;

  #[inline]
  fn deref(&self) -> &Self::Target {
    &self.source
  }
}

impl Debug for AbortGuard {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("AbortGuard")
      .field("aborted", &self.is_aborted())
      .finish()
  }
}

impl Drop for AbortGuard {
  #[inline]
  fn drop(&mut self) {
    // Move `source` out before triggering wakers so an unwinding wake still
    // decrements the `Rc<AbortInner>` refcount.
    // SAFETY: `Drop` runs at most once and nothing accesses `self.source` afterwards.
    let source = unsafe { ManuallyDrop::take(&mut self.source) };
    source.abort();
  }
}

/// Cloneable single-core abort observer produced by [`AbortSource::token`].
#[derive(Clone)]
pub struct AbortToken {
  inner: Rc<AbortInner>,
}

impl AbortToken {
  /// Returns a stable single-core identity matching the owning [`AbortSource`].
  #[inline]
  #[must_use]
  pub fn id(&self) -> usize {
    Rc::as_ptr(&self.inner).addr()
  }

  /// Whether the owning [`AbortSource`] has triggered abort.
  #[inline]
  pub fn is_aborted(&self) -> bool {
    self.inner.aborted.get()
  }

  /// Returns `Err(AbortedError)` once aborted, or `Ok(())` while active.
  #[inline]
  pub fn check(&self) -> Result<(), AbortedError> {
    if self.is_aborted() {
      Err(AbortedError)
    } else {
      Ok(())
    }
  }

  /// Waits until the owning [`AbortSource`] triggers abort.
  #[inline]
  pub fn aborted(&self) -> AbortFut<'_> {
    AbortFut {
      inner: &self.inner,
      waiter: WaiterNode::new(),
    }
  }
}

impl Debug for AbortToken {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("AbortToken")
      .field("aborted", &self.is_aborted())
      .finish()
  }
}

/// Zero-allocation future returned by [`AbortSource::aborted`] and [`AbortToken::aborted`].
#[must_use = "an abort future does nothing unless awaited"]
pub struct AbortFut<'a> {
  inner: &'a AbortInner,
  waiter: WaiterNode,
}

impl Debug for AbortFut<'_> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("AbortFut")
      .field("aborted", &self.inner.aborted.get())
      .field("state", &self.waiter.state.get())
      .finish()
  }
}

impl Future for AbortFut<'_> {
  type Output = ();

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
    let this = self.as_ref().get_ref();
    let inner = this.inner;
    if inner.aborted.get() || this.waiter.state.get() == WaiterState::Granted {
      this.finish(inner);
      return Poll::Ready(());
    }
    if this.waiter.state.get() == WaiterState::Queued {
      let ready = this.waiter.poll_queued(cx, || {
        inner.aborted.get() || this.waiter.state.get() == WaiterState::Granted
      });
      if ready {
        this.finish(inner);
        return Poll::Ready(());
      }
      return Poll::Pending;
    }
    // SAFETY: the waiter is pinned inside this future while it may be linked.
    match unsafe {
      this.waiter.enqueue(
        cx,
        || {
          if inner.aborted.get() {
            Settle::Ready(())
          } else {
            Settle::Pending
          }
        },
        || {},
        |cloned| {
          // SAFETY: covered by the enclosing `unsafe` block: the waiter is
          // pinned inside this future while it may be linked, and `node` embeds
          // it.
          this
            .waiter
            .link(NonNull::from(&this.waiter), &inner.waiter_li, Some(cloned));
        },
      )
    } {
      Enqueue::Ready((), waker) => {
        drop(waker);
        this.finish(inner);
        Poll::Ready(())
      }
      Enqueue::Queued => Poll::Pending,
    }
  }
}

impl AbortFut<'_> {
  /// Unlinks a queued waiter, marks it idle and releases its waker.
  ///
  /// Shared access is enough: the link rewires raw pointers and the state and
  /// waker are interior-mutable, so no `&mut AbortFut` is formed.
  fn finish(&self, inner: &AbortInner) {
    // SAFETY: the node is pinned inside this future while it may be linked.
    unsafe { self.waiter.unlink(&inner.waiter_li) };
    self.waiter.settle();
  }
}

impl Drop for AbortFut<'_> {
  fn drop(&mut self) {
    let this = &*self;
    // SAFETY: the node is pinned inside this future while it may be linked.
    unsafe { this.waiter.unlink(&this.inner.waiter_li) };
    this.waiter.settle();
  }
}
