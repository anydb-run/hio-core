//! Segmented MPSC inbox for external producers.
//!
//! Callers hold an arbitrary `T`, so [`MpscInbox`] stores the values directly in
//! a [`MpscSeg`]: the queue allocates nothing until the first push, then reuses
//! 64-slot blocks and two spare blocks, so steady-state traffic performs no heap
//! allocation per message.
//!
//! The inbox is intentionally not `Sync`: only the owning core thread may pop,
//! while any producer thread holds a [`MpscPush`] handle that only exposes push.

use core::{
  cell::{Cell, UnsafeCell},
  future::poll_fn,
  hint::spin_loop,
  marker::PhantomData,
  sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering, fence},
  task::{Poll, Waker},
};
use std::sync::Arc;

use hio_queue::{
  Backoff, CachePad, MpscSeg, RawQueue,
  barrier::{heavy_barrier, light_probe_u8},
};

/// Consumer backoff rounds tolerated while a producer is still publishing.
const POP_SPIN_CNT: u32 = 32;

/// No async consumer waker is armed.
const WAKER_EMPTY: u8 = 0;
/// Consumer is installing or updating its waker slot.
const WAKER_REGISTERING: u8 = 1;
/// Consumer parked with a waker stored in the slot.
const WAKER_ARMED: u8 = 2;
/// One producer claimed ownership of the waker slot and is extracting it.
const WAKER_WAKING: u8 = 3;

/// Inline 1-byte Dekker wakeup slot embedded inside [`MpscInbox`].
///
/// Active producers read [`Self::state`] through [`light_probe_u8`] and pay zero
/// atomic RMWs or heap allocations until a consumer actually arms a wait.
struct InboxWaker {
  state: AtomicU8,
  slot: UnsafeCell<Option<Waker>>,
}

impl InboxWaker {
  #[inline]
  const fn new() -> Self {
    Self {
      state: AtomicU8::new(WAKER_EMPTY),
      slot: UnsafeCell::new(None),
    }
  }

  /// Wakes an armed consumer if present; fast path executes only a light probe load.
  #[inline]
  fn notify_if_armed(&self) {
    if light_probe_u8(&self.state) != WAKER_ARMED {
      return;
    }
    self.notify_slow();
  }

  #[cold]
  fn notify_slow(&self) {
    if self
      .state
      .compare_exchange(
        WAKER_ARMED,
        WAKER_WAKING,
        Ordering::Acquire,
        Ordering::Relaxed,
      )
      .is_ok()
    {
      // SAFETY: Winning `WAKER_ARMED -> WAKER_WAKING` grants exclusive ownership of `slot`
      // until `WAKER_EMPTY` is published below.
      let waker = unsafe { (*self.slot.get()).take() };
      self.state.store(WAKER_EMPTY, Ordering::Release);
      if let Some(waker) = waker {
        waker.wake();
      }
    }
  }

  /// Arms or refreshes `waker` and emits [`heavy_barrier`] to close the Dekker edge.
  fn register(&self, waker: &Waker) {
    loop {
      match self.state.load(Ordering::Acquire) {
        WAKER_EMPTY => {
          // SAFETY: Only the single consumer accesses `slot` while `state == WAKER_EMPTY`.
          unsafe { *self.slot.get() = Some(waker.clone()) };
          self.state.store(WAKER_ARMED, Ordering::Release);
          heavy_barrier();
          return;
        }
        WAKER_ARMED => {
          if self
            .state
            .compare_exchange(
              WAKER_ARMED,
              WAKER_REGISTERING,
              Ordering::Acquire,
              Ordering::Relaxed,
            )
            .is_ok()
          {
            // SAFETY: No producer may claim `slot` while `state == WAKER_REGISTERING`.
            let same = unsafe {
              (*self.slot.get())
                .as_ref()
                .is_some_and(|old| old.will_wake(waker))
            };
            let old = if same {
              None
            } else {
              // SAFETY: Exclusive access held in `WAKER_REGISTERING`.
              unsafe { (*self.slot.get()).replace(waker.clone()) }
            };
            self.state.store(WAKER_ARMED, Ordering::Release);
            heavy_barrier();
            drop(old);
            return;
          }
        }
        WAKER_WAKING | WAKER_REGISTERING => spin_loop(),
        _ => spin_loop(),
      }
    }
  }

  /// Clears any still-armed consumer waker before the waiting future completes or drops.
  fn disarm(&self) {
    loop {
      match self.state.load(Ordering::Acquire) {
        WAKER_EMPTY => return,
        WAKER_ARMED => {
          if self
            .state
            .compare_exchange(
              WAKER_ARMED,
              WAKER_REGISTERING,
              Ordering::Acquire,
              Ordering::Relaxed,
            )
            .is_ok()
          {
            // SAFETY: Exclusive access held in `WAKER_REGISTERING`.
            let old = unsafe { (*self.slot.get()).take() };
            self.state.store(WAKER_EMPTY, Ordering::Release);
            drop(old);
            return;
          }
        }
        WAKER_WAKING | WAKER_REGISTERING => spin_loop(),
        _ => spin_loop(),
      }
    }
  }
}

/// Drop guard disarming [`InboxWaker`] when a registered consumer future resolves or cancels.
struct WakerDisarm<'a> {
  waker: &'a InboxWaker,
  armed: bool,
}

impl<'a> WakerDisarm<'a> {
  #[inline]
  const fn new(waker: &'a InboxWaker) -> Self {
    Self {
      waker,
      armed: false,
    }
  }

  #[inline]
  fn arm(&mut self, waker: &Waker) {
    self.armed = true;
    self.waker.register(waker);
  }
}

impl Drop for WakerDisarm<'_> {
  #[inline]
  fn drop(&mut self) {
    if self.armed {
      self.waker.disarm();
    }
  }
}

/// Safe MPSC inbox that owns every queued `T` until it is popped or dropped.
///
/// Producers push through [`MpscPush`] handles; the owning core drains the inbox.
/// [`MpscSeg`] advances its tail index before publishing each slot, so
/// [`Self::has_pending`] reuses that index with zero extra atomic RMW per message.
pub struct MpscInbox<T> {
  mpsc: MpscSeg<T>,
  waker: CachePad<InboxWaker>,
  /// `Cell<T>` keeps the inbox `!Sync` (single consumer) and `Send` only for `T: Send`.
  single_cons: PhantomData<Cell<T>>,
}

impl<T> MpscInbox<T> {
  /// Builds an empty inbox.
  #[inline]
  pub fn new() -> Self {
    Self {
      mpsc: MpscSeg::new(),
      waker: CachePad::new(InboxWaker::new()),
      single_cons: PhantomData,
    }
  }

  /// Creates a producer handle that may be sent to any thread.
  #[inline]
  pub fn producer(&self) -> MpscPush<'_, T> {
    MpscPush { inbox: self }
  }

  /// Pushes one value into the segmented queue and wakes an armed async consumer if any.
  ///
  /// The uncontended case is one lock-free exchange plus a light probe load, and
  /// a new 128-slot block allocates only when the tail crosses a block boundary.
  #[inline]
  pub fn push(&self, val: T) {
    self.mpsc.push(val);
    self.waker.notify_if_armed();
  }

  /// Pops one value, or `None` when nothing is available right now.
  ///
  /// A failed pop with a nonzero pending count means a producer claimed its
  /// slot but has not published it yet. The consumer backs off for a bounded
  /// number of rounds and then returns `None`, so a producer preempted between
  /// claiming its ticket and publishing its slot never stalls the owner core.
  #[inline]
  pub fn try_pop(&self) -> Option<T> {
    if let Some(val) = self.pop_ready() {
      return Some(val);
    }
    if !self.has_pending() {
      return None;
    }
    let mut backoff = Backoff::new();
    for _ in 1..POP_SPIN_CNT {
      backoff.snooze();
      if let Some(val) = self.pop_ready() {
        return Some(val);
      }
      if !self.has_pending() {
        return None;
      }
    }
    None
  }

  /// Pops one published value from the underlying segmented queue.
  #[inline]
  fn pop_ready(&self) -> Option<T> {
    // SAFETY: the inbox is single-consumer.
    unsafe { self.mpsc.try_pop() }
  }

  /// Pops up to `limit` values, passing each to `on_val`, and returns the count.
  ///
  /// Stops early when the inbox empties, leaving the remaining values queued.
  pub fn drain_batch(&self, limit: usize, mut on_val: impl FnMut(T)) -> usize {
    let mut cnt = 0;
    while cnt < limit {
      let Some(val) = self.try_pop() else {
        break;
      };
      on_val(val);
      cnt += 1;
    }
    cnt
  }

  /// Reports whether at least one value is queued or still being published.
  #[inline]
  pub fn has_pending(&self) -> bool {
    self.mpsc.len() > 0
  }

  /// Releases the cached spare blocks and returns how many were freed.
  #[inline]
  pub fn trim_spare(&self) -> usize {
    self.mpsc.trim_spare()
  }

  /// Waits asynchronously for the next value without allocating heap memory.
  pub async fn recv_async(&self) -> T {
    let mut disarm = WakerDisarm::new(&self.waker);
    poll_fn(|cx| {
      if let Some(val) = self.try_pop() {
        return Poll::Ready(val);
      }
      disarm.arm(cx.waker());
      if let Some(val) = self.try_pop() {
        return Poll::Ready(val);
      }
      Poll::Pending
    })
    .await
  }

  /// Waits until at least one item is available and drains up to `limit` items into `on_val`.
  ///
  /// Returns immediately when `limit == 0` with count `0`.
  pub async fn drain_async(&self, limit: usize, mut on_val: impl FnMut(T)) -> usize {
    if limit == 0 {
      return 0;
    }
    let mut disarm = WakerDisarm::new(&self.waker);
    poll_fn(|cx| {
      let cnt = self.drain_batch(limit, &mut on_val);
      if cnt > 0 {
        return Poll::Ready(cnt);
      }
      disarm.arm(cx.waker());
      let cnt = self.drain_batch(limit, &mut on_val);
      if cnt > 0 {
        return Poll::Ready(cnt);
      }
      Poll::Pending
    })
    .await
  }
}

impl<T> Default for MpscInbox<T> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl<T> Drop for MpscInbox<T> {
  fn drop(&mut self) {
    // No producer handle can outlive the inbox, so this drain sees a stable queue.
    self.drain_batch(usize::MAX, drop);
  }
}

/// Producer half of an [`MpscInbox`], usable from any thread.
///
/// The handle borrows the inbox, so it cannot outlive it, and it exposes only the
/// lock-free push path.
pub struct MpscPush<'a, T> {
  inbox: &'a MpscInbox<T>,
}

impl<T> Clone for MpscPush<'_, T> {
  #[inline]
  fn clone(&self) -> Self {
    *self
  }
}

impl<T> Copy for MpscPush<'_, T> {}

// SAFETY: the handle exposes only `push`, whose atomic hand-off and pending bump
// are valid from any thread, and the borrowed inbox outlives the handle.
unsafe impl<T: Send> Send for MpscPush<'_, T> {}

// SAFETY: `&MpscPush` only forwards `push(&self, val)` through `&MpscInbox`, whose
// push and inline wakeup state are thread-safe atomic operations.
unsafe impl<T: Send> Sync for MpscPush<'_, T> {}

impl<T> MpscPush<'_, T> {
  /// Pushes one value into the borrowed inbox.
  #[inline]
  pub fn push(&self, val: T) {
    self.inbox.push(val);
  }
}

/// Shared state behind an owned [`InboxTx`] / [`InboxRx`] channel.
struct InboxChanInner<T> {
  inbox: MpscInbox<T>,
  tx_cnt: CachePad<AtomicUsize>,
  tx_closed: CachePad<AtomicBool>,
  rx_closed: CachePad<AtomicBool>,
}

/// Creates an owned lock-free multi-producer / single-consumer async channel backed by [`MpscInbox`].
pub fn inbox_channel<T>() -> (InboxTx<T>, InboxRx<T>) {
  let inner = Arc::new(InboxChanInner {
    inbox: MpscInbox::new(),
    tx_cnt: CachePad::new(AtomicUsize::new(1)),
    tx_closed: CachePad::new(AtomicBool::new(false)),
    rx_closed: CachePad::new(AtomicBool::new(false)),
  });
  (
    InboxTx {
      inner: Arc::clone(&inner),
    },
    InboxRx { inner },
  )
}

/// Cloneable owned producer handle of [`inbox_channel`].
pub struct InboxTx<T> {
  inner: Arc<InboxChanInner<T>>,
}

impl<T> InboxTx<T> {
  /// Sends `val`, returning `Err(val)` if the receiver has already dropped.
  #[inline]
  pub fn send(&self, val: T) -> Result<(), T> {
    if self.inner.rx_closed.load(Ordering::Acquire) {
      return Err(val);
    }
    self.inner.inbox.push(val);
    Ok(())
  }

  /// Whether the receiver end has been dropped.
  #[inline]
  pub fn is_closed(&self) -> bool {
    self.inner.rx_closed.load(Ordering::Acquire)
  }
}

impl<T> Clone for InboxTx<T> {
  #[inline]
  fn clone(&self) -> Self {
    self.inner.tx_cnt.fetch_add(1, Ordering::Relaxed);
    Self {
      inner: Arc::clone(&self.inner),
    }
  }
}

impl<T> Drop for InboxTx<T> {
  fn drop(&mut self) {
    if self.inner.tx_cnt.fetch_sub(1, Ordering::Release) == 1 {
      fence(Ordering::Acquire);
      self.inner.tx_closed.store(true, Ordering::Release);
      self.inner.inbox.waker.notify_if_armed();
    }
  }
}

// SAFETY: `InboxTx` only reads `rx_closed` and pushes into thread-safe `MpscInbox`.
unsafe impl<T: Send> Send for InboxTx<T> {}
// SAFETY: `InboxTx` exposes only atomic/thread-safe shared operations.
unsafe impl<T: Send> Sync for InboxTx<T> {}

/// Exclusive consumer handle of [`inbox_channel`] (`Send + !Sync`).
pub struct InboxRx<T> {
  inner: Arc<InboxChanInner<T>>,
}

// SAFETY: moving the exclusive consumer handle across cores transfers the sole consumer capability.
unsafe impl<T: Send> Send for InboxRx<T> {}

impl<T> InboxRx<T> {
  /// Attempts to pop one queued value without waiting.
  #[inline]
  pub fn try_pop(&mut self) -> Option<T> {
    self.inner.inbox.try_pop()
  }

  /// Drains up to `limit` currently queued values without waiting.
  #[inline]
  pub fn drain_batch(&mut self, limit: usize, on_val: impl FnMut(T)) -> usize {
    self.inner.inbox.drain_batch(limit, on_val)
  }

  /// Returns `true` when all [`InboxTx`] handles have dropped and no item remains queued.
  #[inline]
  pub fn is_closed(&self) -> bool {
    self.inner.tx_closed.load(Ordering::Acquire) && !self.inner.inbox.has_pending()
  }

  /// Releases spare cached segments in the underlying inbox.
  #[inline]
  pub fn trim_spare(&mut self) -> usize {
    self.inner.inbox.trim_spare()
  }

  /// Receives the next value, or `None` once all senders have dropped and all items are drained.
  pub async fn recv(&mut self) -> Option<T> {
    let inbox = &self.inner.inbox;
    let mut disarm = WakerDisarm::new(&inbox.waker);
    poll_fn(|cx| {
      if let Some(val) = inbox.try_pop() {
        return Poll::Ready(Some(val));
      }
      if self.inner.tx_closed.load(Ordering::Acquire) {
        return Poll::Ready(inbox.try_pop());
      }
      disarm.arm(cx.waker());
      if let Some(val) = inbox.try_pop() {
        return Poll::Ready(Some(val));
      }
      if self.inner.tx_closed.load(Ordering::Acquire) {
        return Poll::Ready(inbox.try_pop());
      }
      Poll::Pending
    })
    .await
  }

  /// Waits until at least one value arrives (or the channel closes) and drains up to `limit` items.
  ///
  /// Returns `0` when closed and empty or when `limit == 0`.
  pub async fn drain_async(&mut self, limit: usize, mut on_val: impl FnMut(T)) -> usize {
    if limit == 0 {
      return 0;
    }
    let inbox = &self.inner.inbox;
    let mut disarm = WakerDisarm::new(&inbox.waker);
    poll_fn(|cx| {
      let cnt = inbox.drain_batch(limit, &mut on_val);
      if cnt > 0 {
        return Poll::Ready(cnt);
      }
      if self.inner.tx_closed.load(Ordering::Acquire) {
        return Poll::Ready(inbox.drain_batch(limit, &mut on_val));
      }
      disarm.arm(cx.waker());
      let cnt = inbox.drain_batch(limit, &mut on_val);
      if cnt > 0 {
        return Poll::Ready(cnt);
      }
      if self.inner.tx_closed.load(Ordering::Acquire) {
        return Poll::Ready(inbox.drain_batch(limit, &mut on_val));
      }
      Poll::Pending
    })
    .await
  }
}

impl<T> Drop for InboxRx<T> {
  fn drop(&mut self) {
    self.inner.inbox.waker.disarm();
    self.inner.rx_closed.store(true, Ordering::Release);
    self.inner.inbox.drain_batch(usize::MAX, drop);
  }
}
