//! Zero-allocation single-core counting semaphore.
//!
//! The available permit count lives in one `Cell<usize>`, so
//! [`Semaphore::try_acquire`] and the uncontended poll of [`AcquireFut`] only
//! read and write that cell. A blocked acquirer links a stack-pinned node at
//! the tail of an intrusive chain, so waiting and cancellation never allocate.
//!
//! Permits are handed out in FIFO order: a permit release first fills the front
//! waiter, partially if the release is too small, and only spare permits reach
//! later waiters. A new acquirer therefore never barges ahead of a queued one,
//! and cancelling a partially filled waiter refunds its partial grant to the
//! next waiter instead of losing it.

use alloc::rc::Rc;
#[cfg(feature = "hio_exec")]
use core::time::Duration;
use core::{
  cell::{Cell, RefCell},
  fmt::{Debug, Formatter, Result as FmtResult},
  future::Future,
  mem::offset_of,
  pin::Pin,
  ptr::{self, NonNull},
  task::{Context, Poll},
};

use hio_slab::{IntrusiveList, LinkTarget};

#[cfg(feature = "hio_exec")]
use crate::error::AcquireTimeoutError;
use crate::{
  error::{ClosedError, TryAcquireError},
  waiter::{Enqueue, Settle, WaiterNode, WaiterState, unlink_node},
};

/// Largest permit count a [`Semaphore`] can ever hold.
///
/// The half-address-space cap keeps permit arithmetic away from overflow.
/// [`Semaphore::add_permit`] asserts it for an explicit release, while an
/// internal refund caps at this value so a destructor can never panic.
pub const MAX_PERMIT: usize = usize::MAX >> 1;

/// Panic message of an acquire request larger than [`MAX_PERMIT`].
const REQ_EXCEED_MSG: &str = "a semaphore request may not exceed MAX_PERMIT permits";

/// Stack-pinned wait node of [`AcquireFut`].
///
/// It embeds the shared [`WaiterNode`] at offset zero and adds the permit
/// accounting the partial-grant loop needs to settle a waiter.
#[repr(C)]
struct SemWaiter {
  /// Shared intrusive link, state byte and waker slot.
  node: WaiterNode,
  /// Permits still required before the grant completes.
  needed: Cell<usize>,
  /// Permits already handed to this waiter by partial grants.
  assigned: Cell<usize>,
}

// SAFETY: `node` is the first field, and it keeps its own `LinkNode` at offset
// zero, so `NODE_OFFSET` names the embedded link exactly.
unsafe impl LinkTarget for SemWaiter {
  const NODE_OFFSET: usize = offset_of!(SemWaiter, node) + offset_of!(WaiterNode, link);
}

impl SemWaiter {
  /// Creates an unlinked waiter that still needs `needed` permits.
  #[inline]
  const fn new(needed: usize) -> Self {
    Self {
      node: WaiterNode::new(),
      needed: Cell::new(needed),
      assigned: Cell::new(0),
    }
  }
}

/// Single-core counting semaphore.
///
/// The semaphore is neither `Sync` nor cross-core: `Cell` and `RefCell` forbid
/// sharing it between threads, which matches the thread-per-core runtime.
pub struct Semaphore {
  /// Maximum capacity tracked by [`Self::update_limit`].
  limit: Cell<usize>,
  /// Unapplied downward limit delta while permits remain leased out.
  deficit: Cell<usize>,
  /// Permits currently available to a new acquirer.
  permit: Cell<usize>,
  /// `true` once [`Semaphore::close`] ran; no new acquisition can start.
  closed: Cell<bool>,
  /// Number of waiters linked in `waiter_li`.
  waiter_cnt: Cell<usize>,
  /// Waiters in FIFO order.
  waiter_li: RefCell<IntrusiveList<SemWaiter>>,
}

impl Semaphore {
  /// Creates a semaphore holding `permit` available permits.
  ///
  /// # Panics
  ///
  /// Panics when `permit` exceeds [`MAX_PERMIT`].
  #[inline]
  pub const fn new(permit: usize) -> Self {
    assert!(
      permit <= MAX_PERMIT,
      "a semaphore may not hold more than MAX_PERMIT permits"
    );
    Self {
      limit: Cell::new(permit),
      deficit: Cell::new(0),
      permit: Cell::new(permit),
      closed: Cell::new(false),
      waiter_cnt: Cell::new(0),
      waiter_li: RefCell::new(IntrusiveList::new()),
    }
  }

  /// Returns the capacity tracked by [`Self::update_limit`].
  #[inline]
  pub fn limit(&self) -> usize {
    self.limit.get()
  }

  /// Adjusts the tracked semaphore capacity dynamically on the owning core.
  ///
  /// Capacity increases first cancel any unapplied downward deficit before adding
  /// available permits and waking queued waiters; decreases take free permits
  /// first and absorb remaining reductions as active leases return.
  ///
  /// # Panics
  ///
  /// Panics when `new_max` exceeds [`MAX_PERMIT`].
  pub fn update_limit(&self, new_max: usize) {
    assert!(
      new_max <= MAX_PERMIT,
      "semaphore limit may not exceed MAX_PERMIT"
    );
    let old_max = self.limit.replace(new_max);
    if new_max > old_max {
      let inc = new_max - old_max;
      let def = self.deficit.get();
      if def >= inc {
        self.deficit.set(def - inc);
      } else {
        self.deficit.set(0);
        self.add_permit(inc - def);
      }
    } else if new_max < old_max {
      let dec = old_max - new_max;
      let taken = self.forget_permit(dec);
      let rem = dec - taken;
      if rem > 0 {
        self.deficit.set(self.deficit.get().saturating_add(rem));
      }
    }
  }

  /// Returns the number of permits available right now.
  #[inline]
  pub fn available_permit(&self) -> usize {
    self.permit.get()
  }

  /// Returns whether the semaphore has been closed.
  #[inline]
  pub fn is_closed(&self) -> bool {
    self.closed.get()
  }

  /// Closes the semaphore and wakes every queued waiter with an error.
  ///
  /// The available permit count survives so permits already lent out can be
  /// returned, and a waiter that was granted before the close still resolves to
  /// [`Ok`] on its next poll.
  ///
  /// The drain is resumable: a waker that panics or that drops another queued
  /// future leaves the remaining chain consistent, and a later `close` call
  /// finishes the drain. Repeating `close` on an empty chain is a no-op.
  pub fn close(&self) {
    self.closed.set(true);
    // Wake one waiter per iteration so no batch buffer, and therefore no heap
    // allocation, is needed to release the chain borrow before a waker runs.
    loop {
      let waiter = self.waiter_li.borrow_mut().pop_front();
      let Some(waiter) = waiter else {
        break;
      };
      // Count the pop before any user code runs, so a waker callback that drops
      // another still-queued future balances its own decrement.
      self.waiter_cnt.set(self.waiter_cnt.get() - 1);
      // SAFETY: a linked waiter lives in a pinned future until it unlinks or
      // its owning future is dropped, and both remove it from this chain first.
      let waiter = unsafe { waiter.as_ref() };
      // Mark the waiter closed before the refund so a re-entrant callback cannot
      // observe it as queued, then return the partial grant so it is not lost.
      waiter.needed.set(0);
      waiter.node.state.set(WaiterState::Closed);
      let refund = waiter.assigned.replace(0);
      // `refund_permit` pays down any outstanding deficit and never asserts.
      self.refund_permit(refund);
      let waker = waiter.node.waker.take();
      // The chain borrow ended above, so a waker destructor may re-enter `self`.
      if let Some(waker) = waker {
        waker.wake();
      }
    }
    debug_assert_eq!(self.waiter_cnt.get(), 0, "a close left waiters counted");
  }

  /// Adds `n` permits and hands them to the queued waiters.
  ///
  /// On a closed semaphore the permits are still counted but no waiter is
  /// woken, because every queued waiter already resolved with an error.
  ///
  /// A release pays down an outstanding deficit first, exactly like a lease
  /// refund does: after [`Self::update_limit`] shrank the capacity below the
  /// outstanding leases, the surplus has to be absorbed instead of raised into
  /// available permits past the new limit.
  ///
  /// # Panics
  ///
  /// Panics when the remaining permit count would exceed [`MAX_PERMIT`].
  pub fn add_permit(&self, n: usize) {
    if n == 0 {
      return;
    }
    let rest = self.absorb_deficit(n);
    if rest == 0 {
      return;
    }
    // Checked after the absorption, so a release that only paid down the deficit
    // cannot panic on a count it never reaches.
    assert!(
      rest <= MAX_PERMIT - self.permit.get(),
      "semaphore permit count exceeds MAX_PERMIT"
    );
    // Store before waking: a waker callback may acquire or release permits, and
    // an unassigned permit must never be lost in that re-entry.
    self.permit.set(self.permit.get() + rest);
    self.assign_permit();
  }

  /// Permanently removes up to `n` available permits.
  ///
  /// Returns how many permits were actually removed.
  #[inline]
  pub fn forget_permit(&self, n: usize) -> usize {
    let taken = self.permit.get().min(n);
    self.permit.set(self.permit.get() - taken);
    taken
  }

  /// Tries to take `n` permits without blocking.
  ///
  /// # Panics
  ///
  /// Panics when `n` exceeds [`MAX_PERMIT`].
  #[inline]
  pub fn try_acquire(&self, n: usize) -> Result<SemaphorePermit<'_>, TryAcquireError> {
    assert!(n <= MAX_PERMIT, "{}", REQ_EXCEED_MSG);
    if self.closed.get() {
      return Err(TryAcquireError::Closed);
    }
    if n == 0 {
      return Ok(SemaphorePermit { sem: self, cnt: 0 });
    }
    // A queued waiter always owns the available permits, so serving a barging
    // request here could starve a large front waiter forever.
    if self.waiter_cnt.get() > 0 || self.permit.get() < n {
      return Err(TryAcquireError::NoPermit);
    }
    self.permit.set(self.permit.get() - n);
    Ok(SemaphorePermit { sem: self, cnt: n })
  }

  /// Acquires `n` permits, waiting in FIFO order while they are unavailable.
  ///
  /// # Panics
  ///
  /// Panics when `n` exceeds [`MAX_PERMIT`].
  #[inline]
  pub fn acquire(&self, n: usize) -> AcquireFut<'_> {
    assert!(n <= MAX_PERMIT, "{}", REQ_EXCEED_MSG);
    AcquireFut {
      sem: self,
      waiter: SemWaiter::new(n),
    }
  }

  /// Tries to acquire `na` permits from `self` and `nb` permits from `other`
  /// atomically without blocking.
  pub fn try_acquire_pair<'a>(
    &'a self,
    other: &'a Self,
    na: usize,
    nb: usize,
  ) -> Result<(SemaphorePermit<'a>, SemaphorePermit<'a>), TryAcquireError> {
    try_acquire_pair(self, na, other, nb)
  }

  /// Acquires `na` permits from `self` and `nb` permits from `other` without
  /// holding one semaphore while waiting on the other.
  pub async fn acquire_pair<'a>(
    &'a self,
    other: &'a Self,
    na: usize,
    nb: usize,
  ) -> Result<(SemaphorePermit<'a>, SemaphorePermit<'a>), ClosedError> {
    acquire_pair(self, na, other, nb).await
  }

  /// Acquires `n` permits, failing with timeout error if `dur` elapses first.
  #[cfg(feature = "hio_exec")]
  pub async fn acquire_timeout(
    &self,
    n: usize,
    dur: Duration,
  ) -> Result<SemaphorePermit<'_>, AcquireTimeoutError> {
    within_deadline(dur, self.acquire(n)).await
  }

  /// Acquires `na` permits from `self` and `nb` from `other`, failing with a
  /// timeout error if `dur` elapses first.
  ///
  /// A timeout or a cancel refunds every permit the paired attempt had already
  /// taken from either semaphore.
  #[cfg(feature = "hio_exec")]
  pub async fn acquire_pair_timeout<'a>(
    &'a self,
    other: &'a Self,
    na: usize,
    nb: usize,
    dur: Duration,
  ) -> Result<(SemaphorePermit<'a>, SemaphorePermit<'a>), AcquireTimeoutError> {
    acquire_pair_timeout(self, na, other, nb, dur).await
  }

  /// Owned variant of [`Self::try_acquire_pair`] for semaphores held in `Rc`.
  ///
  /// The returned permits keep the semaphores alive, so a caller can hold them
  /// across an `.await` or move them into a task without borrowing the owner.
  pub fn try_acquire_pair_owned(
    self: &Rc<Self>,
    other: &Rc<Self>,
    na: usize,
    nb: usize,
  ) -> Result<(OwnedSemaphorePermit, OwnedSemaphorePermit), TryAcquireError> {
    let (a, b) = try_acquire_pair(self, na, other, nb)?;
    Ok((
      a.into_owned(Rc::clone(self)),
      b.into_owned(Rc::clone(other)),
    ))
  }

  /// Owned variant of [`Self::acquire_pair_timeout`] for semaphores held in
  /// `Rc`.
  ///
  /// A timeout or cancellation refunds every permit already taken, exactly like
  /// the borrowing variant.
  #[cfg(feature = "hio_exec")]
  pub async fn acquire_pair_timeout_owned(
    self: &Rc<Self>,
    other: &Rc<Self>,
    na: usize,
    nb: usize,
    dur: Duration,
  ) -> Result<(OwnedSemaphorePermit, OwnedSemaphorePermit), AcquireTimeoutError> {
    let (a, b) = acquire_pair_timeout(self, na, other, nb, dur).await?;
    Ok((
      a.into_owned(Rc::clone(self)),
      b.into_owned(Rc::clone(other)),
    ))
  }

  /// Hands available permits to queued waiters until the permits run out.
  ///
  /// The front waiter takes a partial grant when the release is too small for
  /// it, and stays queued, so a later release completes that same waiter before
  /// any later waiter is served.
  fn assign_permit(&self) {
    loop {
      if self.closed.get() {
        return;
      }
      let avail = self.permit.get();
      if avail == 0 {
        return;
      }
      let waker = {
        let mut waiter_li = self.waiter_li.borrow_mut();
        let Some(waiter) = waiter_li.peek_front() else {
          return;
        };
        // SAFETY: a linked waiter lives in a pinned future until it unlinks or
        // its owning future is dropped, and both remove it from this chain
        // before the future memory is released.
        let waiter = unsafe { waiter.as_ref() };
        let need = waiter.needed.get();
        debug_assert!(need > 0, "a queued waiter must still need permits");
        if avail < need {
          // Partial grant: keep the waiter at the front with a smaller request.
          self.permit.set(0);
          waiter.needed.set(need - avail);
          waiter.assigned.set(waiter.assigned.get() + avail);
          return;
        }
        let _ = waiter_li.pop_front();
        self.waiter_cnt.set(self.waiter_cnt.get() - 1);
        self.permit.set(avail - need);
        waiter.assigned.set(waiter.assigned.get() + need);
        waiter.needed.set(0);
        waiter.node.state.set(WaiterState::Granted);
        waiter.node.waker.take()
      };
      // The chain borrow ended above, so a waker destructor may re-enter `self`.
      if let Some(waker) = waker {
        waker.wake();
      }
    }
  }

  /// Applies `n` released permits against any outstanding limit reduction deficit
  /// and returns the remaining permits available for reuse.
  #[inline]
  fn absorb_deficit(&self, n: usize) -> usize {
    let def = self.deficit.get();
    if def == 0 || n == 0 {
      return n;
    }
    let absorbed = def.min(n);
    self.deficit.set(def - absorbed);
    n - absorbed
  }

  /// Returns `n` permits from a cancelled or released lease.
  ///
  /// A refund may run from a destructor or from a wake callback, so it must
  /// never assert: a caller that already over-released permits caps the count
  /// at [`MAX_PERMIT`] instead of aborting the process. [`Self::assign_permit`]
  /// returns immediately on a closed semaphore, so no closed waiter is woken.
  fn refund_permit(&self, n: usize) {
    let rest = self.absorb_deficit(n);
    if rest == 0 {
      return;
    }
    let total = self.permit.get().saturating_add(rest);
    self.permit.set(total.min(MAX_PERMIT));
    self.assign_permit();
  }
}

/// Tries to acquire `(na, nb)` permits from two single-core semaphores cleanly,
/// refunding immediately if either fails.
pub fn try_acquire_pair<'a>(
  a: &'a Semaphore,
  na: usize,
  b: &'a Semaphore,
  nb: usize,
) -> Result<(SemaphorePermit<'a>, SemaphorePermit<'a>), TryAcquireError> {
  assert!(na <= MAX_PERMIT, "{}", REQ_EXCEED_MSG);
  assert!(nb <= MAX_PERMIT, "{}", REQ_EXCEED_MSG);
  if ptr::eq(a, b) {
    let total = na.checked_add(nb).expect(REQ_EXCEED_MSG);
    let mut both = a.try_acquire(total)?;
    // `both.cnt == total == na + nb >= nb`, so splitting `nb` off always succeeds.
    let second = SemaphorePermit { sem: b, cnt: nb };
    both.cnt -= nb;
    return Ok((both, second));
  }
  let pa = a.try_acquire(na)?;
  match b.try_acquire(nb) {
    Ok(pb) => Ok((pa, pb)),
    Err(err) => {
      drop(pa);
      Err(err)
    }
  }
}

/// Acquires `(na, nb)` permits from two single-core semaphores without holding one
/// lease while blocked on the other.
///
/// The request takes `a`, try-locks `b`, and only when that fails does it return
/// `a` and queue on `b`, so no task ever waits while holding a lease. Both sides
/// serve waiters in FIFO order and `try_acquire` refuses while any waiter is
/// queued, so a released permit reaches the queued pair instead of a barging
/// request, and the handshake cannot deadlock. A cancel at any await point drops
/// the lease already taken, so a timed-out or dropped pair leaks no permit.
pub async fn acquire_pair<'a>(
  a: &'a Semaphore,
  na: usize,
  b: &'a Semaphore,
  nb: usize,
) -> Result<(SemaphorePermit<'a>, SemaphorePermit<'a>), ClosedError> {
  assert!(na <= MAX_PERMIT, "{}", REQ_EXCEED_MSG);
  assert!(nb <= MAX_PERMIT, "{}", REQ_EXCEED_MSG);
  if ptr::eq(a, b) {
    let total = na.checked_add(nb).expect(REQ_EXCEED_MSG);
    let mut both = a.acquire(total).await?;
    // `both.cnt == total == na + nb >= nb`, so splitting `nb` off always succeeds.
    let second = SemaphorePermit { sem: b, cnt: nb };
    both.cnt -= nb;
    return Ok((both, second));
  }
  if na == 0 {
    let pa = a.acquire(0).await?;
    let pb = b.acquire(nb).await?;
    return Ok((pa, pb));
  }
  if nb == 0 {
    let pa = a.acquire(na).await?;
    let pb = b.acquire(0).await?;
    return Ok((pa, pb));
  }
  loop {
    let pa = a.acquire(na).await?;
    match b.try_acquire(nb) {
      Ok(pb) => return Ok((pa, pb)),
      Err(TryAcquireError::Closed) => return Err(ClosedError),
      Err(TryAcquireError::NoPermit) => {}
    }
    drop(pa);
    let pb = b.acquire(nb).await?;
    match a.try_acquire(na) {
      Ok(pa) => return Ok((pa, pb)),
      Err(TryAcquireError::Closed) => return Err(ClosedError),
      Err(TryAcquireError::NoPermit) => {}
    }
    drop(pb);
  }
}

/// Races `fut` against `dur`, mapping a closed semaphore or an elapsed deadline.
///
/// The shared mapping keeps [`Semaphore::acquire_timeout`] and
/// [`acquire_pair_timeout`] on one error path.
#[cfg(feature = "hio_exec")]
async fn within_deadline<T, F>(dur: Duration, fut: F) -> Result<T, AcquireTimeoutError>
where
  F: Future<Output = Result<T, ClosedError>>,
{
  match hio_exec::timeout(dur, fut).await {
    Ok(Ok(value)) => Ok(value),
    Ok(Err(ClosedError)) => Err(AcquireTimeoutError::Closed),
    Err(_elapsed) => Err(AcquireTimeoutError::TimedOut),
  }
}

/// Acquires `(na, nb)` permits from two single-core semaphores, giving up after
/// `dur` elapses.
///
/// A closed semaphore resolves to [`AcquireTimeoutError::Closed`], while an
/// expired deadline drops the paired attempt, so every permit already taken is
/// refunded and no waiter stays queued.
#[cfg(feature = "hio_exec")]
pub async fn acquire_pair_timeout<'a>(
  a: &'a Semaphore,
  na: usize,
  b: &'a Semaphore,
  nb: usize,
  dur: Duration,
) -> Result<(SemaphorePermit<'a>, SemaphorePermit<'a>), AcquireTimeoutError> {
  within_deadline(dur, acquire_pair(a, na, b, nb)).await
}

impl Debug for Semaphore {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    // Every field is a plain cell, so the snapshot reads no wait chain.
    f.debug_struct("Semaphore")
      .field("permit", &self.permit.get())
      .field("closed", &self.closed.get())
      .field("waiter_cnt", &self.waiter_cnt.get())
      .finish()
  }
}

/// RAII lease of `cnt` permits borrowed from a [`Semaphore`].
///
/// Dropping the lease returns its permits to the semaphore and wakes the front
/// waiter, so `select` cancellation never leaks capacity.
pub struct SemaphorePermit<'a> {
  /// Semaphore the permits are borrowed from.
  sem: &'a Semaphore,
  /// Number of permits held by this lease.
  cnt: usize,
}

impl SemaphorePermit<'_> {
  /// Returns the number of permits held by this lease.
  #[inline]
  pub fn cnt(&self) -> usize {
    self.cnt
  }

  /// Consumes the lease without returning its permits.
  #[inline]
  pub fn forget(mut self) {
    // Dropping the lease still runs, but returns nothing.
    self.cnt = 0;
  }

  /// Splits `n` permits off this lease, or returns `None` when it holds fewer.
  #[inline]
  pub fn split(&mut self, n: usize) -> Option<Self> {
    if n > self.cnt {
      return None;
    }
    self.cnt -= n;
    Some(Self {
      sem: self.sem,
      cnt: n,
    })
  }

  /// Merges `other` into this lease, leaving `other` empty.
  ///
  /// # Panics
  ///
  /// Panics when `other` comes from a different semaphore, because merging
  /// would move capacity between two independent instances, or when the merged
  /// count would overflow `usize`.
  #[inline]
  pub fn merge(&mut self, mut other: Self) {
    assert!(
      ptr::eq(self.sem, other.sem),
      "a permit may only merge into a lease of the same semaphore"
    );
    // Merge before clearing `other`, so a panic still lets its destructor
    // refund the permits it still holds.
    self.cnt = self
      .cnt
      .checked_add(other.cnt)
      .expect("merged semaphore permit count overflows usize");
    other.cnt = 0;
  }

  /// Converts the borrowing lease into one that keeps `sem` alive.
  ///
  /// The `Rc` must be the semaphore this lease was acquired from.
  #[inline]
  fn into_owned(mut self, sem: Rc<Semaphore>) -> OwnedSemaphorePermit {
    assert!(
      ptr::eq(self.sem, Rc::as_ptr(&sem)),
      "owned permit must come from the same semaphore"
    );
    let cnt = self.cnt;
    self.cnt = 0;
    OwnedSemaphorePermit { sem, cnt }
  }
}

impl Debug for SemaphorePermit<'_> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("SemaphorePermit")
      .field("cnt", &self.cnt)
      .finish()
  }
}

impl Drop for SemaphorePermit<'_> {
  #[inline]
  fn drop(&mut self) {
    // A drop must never panic, so the lease uses the capping refund instead of
    // the asserting `add_permit`.
    self.sem.refund_permit(self.cnt);
  }
}

/// RAII lease of permits that keeps its [`Semaphore`] alive through an `Rc`.
///
/// Returned by the owned acquire variants when a guard must outlive a borrow of
/// the semaphore owner, for example a lease stored next to the owner handle.
pub struct OwnedSemaphorePermit {
  sem: Rc<Semaphore>,
  cnt: usize,
}

impl OwnedSemaphorePermit {
  /// Returns the number of permits held by this lease.
  #[inline]
  pub fn cnt(&self) -> usize {
    self.cnt
  }

  /// Consumes the lease without returning its permits.
  #[inline]
  pub fn forget(mut self) {
    self.cnt = 0;
  }
}

impl Debug for OwnedSemaphorePermit {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("OwnedSemaphorePermit")
      .field("cnt", &self.cnt)
      .finish()
  }
}

impl Drop for OwnedSemaphorePermit {
  #[inline]
  fn drop(&mut self) {
    self.sem.refund_permit(self.cnt);
  }
}

/// Future returned by [`Semaphore::acquire`].
#[must_use = "a permit future does nothing unless awaited"]
pub struct AcquireFut<'a> {
  /// Semaphore this future waits on.
  sem: &'a Semaphore,
  /// Stack-pinned wait node.
  waiter: SemWaiter,
}

impl Debug for AcquireFut<'_> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    // Only plain cells are read; the intrusive link is never inspected.
    f.debug_struct("AcquireFut")
      .field("state", &self.waiter.node.state.get())
      .field("needed", &self.waiter.needed.get())
      .field("assigned", &self.waiter.assigned.get())
      .finish()
  }
}

impl<'a> Future for AcquireFut<'a> {
  type Output = Result<SemaphorePermit<'a>, ClosedError>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    // Only shared access is taken, so no `&mut AcquireFut` ever aliases the
    // wait-chain write into the pinned node.
    let this = self.as_ref().get_ref();
    let sem = this.sem;
    if let Some(settled) = this.poll_settled() {
      return settled;
    }
    if this.waiter.node.state.get() == WaiterState::Queued {
      this
        .waiter
        .node
        .poll_queued(cx, || this.waiter.node.state.get().is_settled());
      if let Some(settled) = this.poll_settled() {
        return settled;
      }
      if sem.closed.get() {
        // A close aborted before reaching this waiter (a panicking waker or a
        // re-entrant callback), so leave the chain now instead of staying
        // pending on a closed semaphore.
        Self::cancel_queued(this);
        drop(this.waiter.node.waker.take());
        return Poll::Ready(Err(ClosedError));
      }
      return Poll::Pending;
    }
    // Idle: `needed` still holds the original request.
    // SAFETY: the waiter is pinned inside this future while it may be linked.
    match unsafe {
      this.waiter.node.enqueue(
        cx,
        || {
          if sem.closed.get() {
            return Settle::Ready(Err(ClosedError));
          }
          let n = this.waiter.needed.get();
          if n == 0 {
            return Settle::Ready(Ok(SemaphorePermit { sem, cnt: 0 }));
          }
          if sem.waiter_cnt.get() == 0 && sem.permit.get() >= n {
            sem.permit.set(sem.permit.get() - n);
            return Settle::Ready(Ok(SemaphorePermit { sem, cnt: n }));
          }
          Settle::Pending
        },
        || {
          // Only an unqueued request may take a partial grant: with waiters
          // ahead, it would let this request starve the front waiter.
          let n = this.waiter.needed.get();
          let take = if sem.waiter_cnt.get() == 0 {
            let take = sem.permit.get().min(n);
            sem.permit.set(sem.permit.get() - take);
            take
          } else {
            0
          };
          this.waiter.assigned.set(take);
          this.waiter.needed.set(n - take);
        },
        |cloned| {
          sem.waiter_cnt.set(sem.waiter_cnt.get() + 1);
          // SAFETY: covered by the enclosing `unsafe` block: the waiter is
          // pinned inside this future while it may be linked, and `node` embeds
          // it.
          this
            .waiter
            .node
            .link(NonNull::from(&this.waiter), &sem.waiter_li, Some(cloned));
        },
      )
    } {
      Enqueue::Ready(res, waker) => {
        // Build the lease before dropping the redundant waker, so a panicking
        // destructor still returns the permits through the ready value.
        drop(waker);
        Poll::Ready(res)
      }
      Enqueue::Queued => Poll::Pending,
    }
  }
}

impl<'a> AcquireFut<'a> {
  /// Resolves a waiter the semaphore already granted or closed.
  ///
  /// Returns `None` while the waiter is still idle or queued, so the caller
  /// keeps driving the acquisition. Shared access is enough because the state
  /// and grant counters are `Cell`s and the waker slot is interior-mutable.
  fn poll_settled(&self) -> Option<Poll<Result<SemaphorePermit<'a>, ClosedError>>> {
    match self.waiter.node.state.get() {
      WaiterState::Granted => {
        self.waiter.node.state.set(WaiterState::Idle);
        let permit = SemaphorePermit {
          sem: self.sem,
          cnt: self.waiter.assigned.replace(0),
        };
        // The grant took the queued waker; a re-entrant refresh may have put a
        // new one back, so release it here instead of leaking it.
        drop(self.waiter.node.waker.take());
        Some(Poll::Ready(Ok(permit)))
      }
      WaiterState::Closed => {
        drop(self.waiter.node.waker.take());
        Some(Poll::Ready(Err(ClosedError)))
      }
      _ => None,
    }
  }

  /// Unlinks a queued waiter and returns its partial grant to the semaphore.
  ///
  /// Shared access is enough: every mutated field is a `Cell` and the link
  /// rewires raw pointers, so no `&mut AcquireFut` is formed.
  fn cancel_queued(this: &Self) {
    let sem = this.sem;
    let waiter = NonNull::from(&this.waiter);
    // SAFETY: the waiter is pinned inside this future while it may be linked.
    let removed = unsafe { unlink_node(waiter, &this.waiter.node.state, &sem.waiter_li) };
    // The count follows the link: a node another drain already took has
    // already been subtracted, so subtracting again would underflow.
    if removed {
      sem.waiter_cnt.set(sem.waiter_cnt.get() - 1);
    }
    this.waiter.needed.set(0);
    // Return a partial grant before waking the next waiter, so the refund is
    // visible to the front waiter that inherits it.
    let refund = this.waiter.assigned.replace(0);
    sem.refund_permit(refund);
  }
}

impl Drop for AcquireFut<'_> {
  fn drop(&mut self) {
    // Only shared access is taken, so the pinned node may be unlinked and its
    // `Cell` fields updated while the chain still holds its raw pointer.
    let this = &*self;
    let sem = this.sem;
    match this.waiter.node.state.get() {
      WaiterState::Queued => Self::cancel_queued(this),
      WaiterState::Granted => {
        // The grant arrived but this future is being cancelled, so return the
        // permits to the wait chain.
        this.waiter.node.state.set(WaiterState::Idle);
        let refund = this.waiter.assigned.replace(0);
        sem.refund_permit(refund);
      }
      _ => {}
    }
    // Dropping a waker may run a destructor, so it happens after every chain
    // and permit update.
    drop(this.waiter.node.waker.take());
  }
}
