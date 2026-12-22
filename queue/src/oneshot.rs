//! Reference-count-free single-value handoff shared by blocking jobs and spawns.
//!
//! The sender publishes the value and its exit with one `fetch_or`; the
//! receiver takes the value and frees or recycles the kernel with the same
//! protocol word. Lifetime is settled by two exit flags instead of an `Arc`
//! count, so an uncontended round costs one RMW on each side. The kernel is one
//! `Box` that whichever side finishes last reclaims, and the inline waker slot
//! is guarded by a single protocol bit, so an async poll installs a waker
//! without a heap allocation. This is the same kernel algorithm as
//! [`hio_chan::oneshot`](https://docs.rs/hio_chan), without that crate's pool,
//! UI-hook and runtime-timer extensions, so both crates share one protocol.

use core::{
  cell::{Cell, UnsafeCell},
  fmt::{self, Debug, Formatter},
  future::Future,
  mem::{ManuallyDrop, MaybeUninit},
  pin::Pin,
  ptr::{NonNull, drop_in_place},
  sync::atomic::{AtomicU32, Ordering},
  task::{Context, Poll, Waker},
};
use std::alloc::{Layout, dealloc};

use crate::{Backoff, barrier};

/// Guards the `waker` cell.
const OS_LOCK: u32 = 1 << 0;
/// Receiver parked with an async waker.
const OS_ASYNC_WAIT: u32 = 1 << 1;
/// Sender wrote the value.
const OS_EXIST: u32 = 1 << 3;
/// Sender is done with `val`, but may still be waking the receiver.
const OS_TX_EXIT: u32 = 1 << 4;
/// Sender will never touch the kernel again when waiters were armed.
const OS_TX_FIN: u32 = 1 << 5;
/// Receiver consumed the value, met a dropped sender, or was dropped.
const OS_RX_EXIT: u32 = 1 << 6;
/// Receiver ever armed a waiter prior to observing `OS_TX_EXIT` (sticky).
const OS_ARMED: u32 = 1 << 7;

#[inline]
const fn can_rx_free(s: u32) -> bool {
  s & OS_TX_FIN != 0 || (s & (OS_TX_EXIT | OS_ARMED) == OS_TX_EXIT)
}

/// Kernel of one single-value handoff.
pub(crate) struct Oneshot<T: Send> {
  state: AtomicU32,
  /// Set once the receiver moved `val` out, so a later free knows whether to drop it.
  taken: Cell<bool>,
  waker: UnsafeCell<Option<Waker>>,
  val: UnsafeCell<MaybeUninit<T>>,
}

// SAFETY: `val` is written by the single sender before `OS_EXIST` (`Release`)
// and read by the single receiver after observing it (`Acquire`); `waker`
// serializes on `OS_LOCK`; `taken` is published through `OS_RX_EXIT`.
unsafe impl<T: Send> Send for Oneshot<T> {}
// SAFETY: every cross-thread transition serializes through `state` and `OS_LOCK`.
unsafe impl<T: Send> Sync for Oneshot<T> {}

impl<T: Send> Oneshot<T> {
  #[inline]
  fn new() -> Self {
    Self {
      state: AtomicU32::new(0),
      taken: Cell::new(false),
      waker: UnsafeCell::new(None),
      val: UnsafeCell::new(MaybeUninit::uninit()),
    }
  }

  /// Acquires `OS_LOCK`, spinning with backoff.
  #[inline]
  fn lock_state(&self) -> u32 {
    let mut backoff = Backoff::new();
    loop {
      let prev = self.state.fetch_or(OS_LOCK, Ordering::AcqRel);
      if (prev & OS_LOCK) == 0 {
        return prev;
      }
      while (self.state.load(Ordering::Relaxed) & OS_LOCK) != 0 {
        backoff.spin();
      }
    }
  }

  /// Releases `OS_LOCK` without modifying any bit a lock-free peer set.
  #[inline]
  fn unlock_plain(&self) {
    self.state.fetch_and(!OS_LOCK, Ordering::Release);
  }

  /// Releases `OS_LOCK`, arming `set_mask | OS_ARMED` only while `OS_TX_EXIT` is still clear.
  #[inline]
  fn unlock_arm_if_open(&self, set_mask: u32, clear_mask: u32) -> u32 {
    let mut cur = self.state.load(Ordering::Relaxed);
    loop {
      let arm = if (cur & OS_TX_EXIT) == 0 && set_mask != 0 {
        set_mask | OS_ARMED
      } else {
        0
      };
      let next = (cur & !(OS_LOCK | clear_mask)) | arm;
      match self
        .state
        // AcqRel: the receiver reads `val` right after seeing `OS_EXIST` in the
        // value this CAS returns.
        .compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Relaxed)
      {
        Ok(_) => return next,
        Err(observed) => cur = observed,
      }
    }
  }

  /// Publishes the sender's exit with a single atomic `fetch_or` and returns
  /// the prior protocol word.
  ///
  /// # Safety
  ///
  /// `inner` points to the kernel of the calling sender, which has not exited yet.
  #[inline]
  unsafe fn tx_exit(inner: NonNull<Oneshot<T>>, exist: bool) -> u32 {
    let flag_mask = OS_TX_EXIT | if exist { OS_EXIST } else { 0 };
    // SAFETY: the caller owns the sender side, so the kernel is alive here.
    unsafe {
      (*inner.as_ptr())
        .state
        .fetch_or(flag_mask, Ordering::AcqRel)
    }
  }

  /// Wakes an async waiter without taking `OS_LOCK`, then publishes `OS_TX_FIN`.
  ///
  /// # Safety
  ///
  /// `inner` holds a live kernel where `OS_TX_EXIT` was just published with
  /// `OS_LOCK == 0 && OS_ASYNC_WAIT != 0`.
  #[inline]
  unsafe fn wake_async_lockless(inner: NonNull<Oneshot<T>>) -> bool {
    // SAFETY: `OS_TX_EXIT` and `OS_ARMED` are both set and `OS_TX_FIN` is clear,
    // so neither `poll_wait` nor receiver teardown can touch `waker` or free `inner`.
    let waker = unsafe { (*(*inner.as_ptr()).waker.get()).take() };
    // Publish `OS_TX_FIN` before calling `waker.wake()` so fast receiver
    // teardown can reclaim cleanly once notified.
    // SAFETY: sender still owes `OS_TX_FIN`, so `inner` stays allocated.
    let fin_prev = unsafe {
      (*inner.as_ptr())
        .state
        .fetch_or(OS_TX_FIN, Ordering::AcqRel)
    };
    if let Some(waker) = waker {
      waker.wake();
    }
    fin_prev & OS_RX_EXIT != 0
  }

  /// Slow wake path when the lock is contended, then publishes `OS_TX_FIN`
  /// through a raw pointer.
  ///
  /// # Safety
  ///
  /// `inner` points to a live kernel whose sender has published `OS_TX_EXIT`
  /// and still owes `OS_TX_FIN`, so no free can race the accesses below.
  #[cold]
  #[inline(never)]
  unsafe fn wake_rx_slow(inner: NonNull<Oneshot<T>>) -> bool {
    // SAFETY: `OS_TX_FIN` is still clear, so the receiver cannot free yet.
    let kernel = unsafe { inner.as_ref() };
    let _ = kernel.lock_state();
    // SAFETY: `OS_LOCK` held exclusively.
    let waker = unsafe { (*kernel.waker.get()).take() };
    kernel.unlock_plain();
    if let Some(waker) = waker {
      waker.wake();
    }
    // SAFETY: still the sender's kernel; the same argument as above applies.
    let fin_prev = unsafe {
      (*inner.as_ptr())
        .state
        .fetch_or(OS_TX_FIN, Ordering::AcqRel)
    };
    fin_prev & OS_RX_EXIT != 0
  }

  /// Marks the receiver gone through a raw pointer and returns `true` when the
  /// sender already finished.
  ///
  /// # Safety
  ///
  /// `inner` points to a live kernel whose receiver has not exited yet.
  #[inline]
  unsafe fn exit_rx(inner: NonNull<Oneshot<T>>) -> bool {
    // SAFETY: the caller owns the receiver side, so the kernel is alive here.
    let prev = unsafe {
      (*inner.as_ptr())
        .state
        .fetch_or(OS_RX_EXIT, Ordering::AcqRel)
    };
    can_rx_free(prev)
  }

  /// Closes the receiving side and wakes the waiter this receiver installed.
  ///
  /// `OS_LOCK` serializes the waker slot against a concurrent poll, so the
  /// receiver can take its waker without racing the sender's fast wake path.
  /// `OS_RX_EXIT` is published last: the sender frees the kernel as soon as it
  /// observes that bit, so every kernel access below must happen before it.
  ///
  /// # Safety
  ///
  /// `inner` points to a live kernel whose receiver has not exited yet.
  fn rx_cancel(inner: NonNull<Oneshot<T>>) {
    // SAFETY: the caller owns the receiver side, so the kernel is alive here.
    let kernel = unsafe { inner.as_ref() };
    let prev = kernel.lock_state();
    // A concurrent `tx_exit` is a lock-free RMW, so reload the protocol word
    // instead of trusting the snapshot taken before the lock was acquired.
    let cur = kernel.state.load(Ordering::Acquire);
    if cur & OS_TX_EXIT != 0 {
      // The sender already exited and owns the wake path, so only record the
      // exit; it frees the kernel once it observes `OS_RX_EXIT`.
      kernel.unlock_plain();
      exit_rx_or_release(inner, cur);
      return;
    }
    // SAFETY: `OS_LOCK` is held and the sender has not exited yet, so this
    // receiver owns `waker`.
    let waker = if prev & OS_ASYNC_WAIT != 0 {
      // SAFETY: `OS_LOCK` is held and the sender has not exited, so this
      // receiver owns the slot.
      unsafe { (*kernel.waker.get()).take() }
    } else {
      None
    };
    kernel.unlock_plain();
    if let Some(waker) = waker {
      waker.wake();
    }
    // Publish `OS_RX_EXIT` after the last kernel access: the sender may free
    // the box the moment it observes the bit.
    exit_rx_or_release(inner, cur);
  }
}

impl<T: Send> Drop for Oneshot<T> {
  fn drop(&mut self) {
    if (*self.state.get_mut() & OS_EXIST) != 0 && !self.taken.get() {
      // SAFETY: the sender wrote `val` and nobody took it.
      unsafe { (*self.val.get_mut()).assume_init_drop() };
    }
  }
}

impl<T: Send> Debug for Oneshot<T> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("Oneshot")
      .field("state", &self.state.load(Ordering::Relaxed))
      .finish()
  }
}

/// Frees a kernel whose sender and receiver are both done with it.
#[cold]
#[inline(never)]
fn release_slow<T: Send>(inner: NonNull<Oneshot<T>>) {
  // SAFETY: the caller observed the peer finished or gone, so it owns the allocation.
  drop(unsafe { Box::from_raw(inner.as_ptr()) });
}

/// Retires an exiting receiver, freeing the kernel when the sender is done too.
#[inline]
fn exit_rx_or_release<T: Send>(inner: NonNull<Oneshot<T>>, s: u32) {
  // SAFETY: the caller owns the receiver side, so the kernel is alive.
  if can_rx_free(s) || unsafe { Oneshot::exit_rx(inner) } {
    release_slow(inner);
  }
}

/// Terminal receiver state kept after the kernel is reclaimed.
enum RxState<T: Send> {
  /// Still waiting for the value or the sender's exit.
  Open(NonNull<Oneshot<T>>),
  /// The value was consumed.
  Taken,
  /// The sender or this receiver closed without a value.
  Closed,
}

impl<T: Send> Clone for RxState<T> {
  #[inline]
  fn clone(&self) -> Self {
    *self
  }
}

impl<T: Send> Copy for RxState<T> {}

/// Marks a terminal protocol snapshot where the sender exited without a value.
struct RxClosed;

/// Single-value sender; publishing consumes it.
pub struct OneshotTx<T: Send> {
  inner: NonNull<Oneshot<T>>,
}

// SAFETY: moving the unique `OneshotTx` across threads moves single-writer ownership.
unsafe impl<T: Send> Send for OneshotTx<T> {}
// SAFETY: `&OneshotTx` only loads the protocol state.
unsafe impl<T: Send> Sync for OneshotTx<T> {}

impl<T: Send> OneshotTx<T> {
  /// Wakes a receiver armed before the sender's exit, then frees the kernel
  /// when that receiver already left.
  ///
  /// # Safety
  ///
  /// `prev` is the protocol word returned by `Oneshot::tx_exit` for `inner`,
  /// whose sender side this call owns.
  #[inline]
  unsafe fn tx_finish(inner: NonNull<Oneshot<T>>, prev: u32) -> bool {
    let mut rx_gone = (prev & OS_RX_EXIT) != 0;
    if !rx_gone {
      if (prev & (OS_LOCK | OS_ASYNC_WAIT)) == OS_ASYNC_WAIT {
        // SAFETY: `OS_ASYNC_WAIT` is set with the lock clear, and the sender
        // still owes `OS_TX_FIN`.
        rx_gone = unsafe { Oneshot::wake_async_lockless(inner) };
      } else if (prev & OS_ARMED) != 0 {
        // SAFETY: the sender still owes `OS_TX_FIN`, so the kernel is alive.
        rx_gone = unsafe { Oneshot::wake_rx_slow(inner) };
      }
    }
    if rx_gone {
      release_slow(inner);
    }
    rx_gone
  }

  /// Publishes `val` with a single atomic RMW and wakes the receiver.
  ///
  /// Returns `Err(val)` when the receiver already dropped or cancelled.
  pub fn send(self, val: T) -> Result<(), T> {
    // `send` consumes the sender, so `Drop` must not run the close path again.
    let this = ManuallyDrop::new(self);
    let inner = this.inner;
    // SAFETY: `send` consumes the only sender handle, so no other sender writes
    // the value.
    unsafe { (*(*inner.as_ptr()).val.get()).write(val) };
    // SAFETY: `inner` still holds the sender side of the kernel here.
    let prev = unsafe { Oneshot::tx_exit(inner, true) };
    if (prev & OS_RX_EXIT) != 0 {
      // SAFETY: the receiver exited before `OS_EXIST` was published, so it
      // never took `val`; the sender still owns the allocation.
      let ptr = inner.as_ptr();
      // SAFETY: the receiver exited before taking the published value.
      let val = unsafe { (*(*ptr).val.get()).assume_init_read() };
      // SAFETY: same exclusive sender ownership; suppress the kernel's own drop.
      unsafe { (*ptr).taken.set(true) };
      release_slow(inner);
      return Err(val);
    }
    // SAFETY: `inner` still holds the sender side and `prev` came from its exit.
    unsafe { Self::tx_finish(inner, prev) };
    Ok(())
  }

  /// Returns `true` when the receiver already dropped or cancelled.
  #[inline]
  pub fn is_closed(&self) -> bool {
    // SAFETY: the kernel outlives every live `OneshotTx`.
    unsafe { self.inner.as_ref() }.state.load(Ordering::Acquire) & OS_RX_EXIT != 0
  }
}

impl<T: Send> Drop for OneshotTx<T> {
  fn drop(&mut self) {
    let inner = self.inner;
    // SAFETY: `inner` still holds the sender side of the kernel here.
    let prev = unsafe { Oneshot::tx_exit(inner, false) };
    // SAFETY: `prev` came from this sender's exit.
    unsafe { Self::tx_finish(inner, prev) };
  }
}

/// Single-value receiver; retires itself once it takes the value or observes
/// the sender's exit.
pub struct OneshotRx<T: Send> {
  state: Cell<RxState<T>>,
}

// SAFETY: moving the unique `OneshotRx` across threads moves single-reader ownership.
unsafe impl<T: Send> Send for OneshotRx<T> {}

impl<T: Send> OneshotRx<T> {
  /// Resolves a lock-free protocol snapshot, moving the value out or retiring
  /// this receiver. Returns `None` while the word holds no completion.
  #[inline]
  fn resolve(&self, inner: NonNull<Oneshot<T>>, s: u32) -> Option<Result<T, RxClosed>> {
    if s & OS_EXIST != 0 {
      Some(Ok(self.take_published(inner, s)))
    } else if s & OS_TX_EXIT != 0 {
      self.retire_closed(inner, s);
      Some(Err(RxClosed))
    } else {
      None
    }
  }

  /// Moves the published value out and retires this receiver.
  #[inline]
  fn take_published(&self, inner: NonNull<Oneshot<T>>, s: u32) -> T {
    self.state.set(RxState::Taken);
    let ptr = inner.as_ptr();
    // SAFETY: `OS_EXIST` was observed, and only this receiver reads `val`, at most once.
    let val = unsafe { (*(*ptr).val.get()).assume_init_read() };
    if can_rx_free(s) {
      // SAFETY: `ptr` owns the `Box` allocation, `val` is moved out, and
      // `can_rx_free` guarantees the sender will never touch `ptr` again.
      unsafe {
        drop_in_place((*ptr).waker.get());
        dealloc(ptr.cast::<u8>(), Layout::new::<Oneshot<T>>());
      }
    } else {
      // SAFETY: `ptr` stays alive until the sender observes `OS_RX_EXIT` and releases it.
      unsafe { (*ptr).taken.set(true) };
      exit_rx_or_release(inner, s);
    }
    val
  }

  /// Retires this receiver on a dropped sender without a value.
  fn retire_closed(&self, inner: NonNull<Oneshot<T>>, s: u32) {
    self.state.set(RxState::Closed);
    exit_rx_or_release(inner, s);
  }

  /// Non-blocking check consuming the value on arrival with a single `Acquire`
  /// load on a hit.
  pub fn try_recv(&self) -> Result<T, TryRecvErr> {
    let inner = match self.state.get() {
      RxState::Open(inner) => inner,
      RxState::Taken => return Err(TryRecvErr::Empty),
      RxState::Closed => return Err(TryRecvErr::Closed),
    };
    // SAFETY: the receiver did not exit, so the kernel is alive.
    let s = unsafe { inner.as_ref() }.state.load(Ordering::Acquire);
    match self.resolve(inner, s) {
      Some(Ok(val)) => Ok(val),
      Some(Err(RxClosed)) => Err(TryRecvErr::Closed),
      None => Err(TryRecvErr::Empty),
    }
  }

  /// Cancels the handoff, waking an async waiter if one is registered.
  pub fn cancel(&self) {
    if let RxState::Open(inner) = self.state.get() {
      self.state.set(RxState::Closed);
      Oneshot::rx_cancel(inner);
    }
  }

  /// Returns `true` once the sender published or dropped.
  #[inline]
  pub fn is_ready(&self) -> bool {
    match self.state.get() {
      RxState::Open(inner) => {
        // SAFETY: the receiver did not exit, so the kernel is alive.
        unsafe { inner.as_ref() }.state.load(Ordering::Acquire) & (OS_EXIST | OS_TX_EXIT) != 0
      }
      RxState::Taken | RxState::Closed => true,
    }
  }

  /// Async wait registration path extracted so `Future::poll` stays a compact
  /// `try_recv` probe.
  #[inline]
  fn poll_wait(&self, cx: &mut Context<'_>) -> Poll<Result<T, RecvErr>> {
    // Reaching here means `try_recv` reported `Empty`, so the kernel is present.
    let inner = match self.state.get() {
      RxState::Open(inner) => inner,
      RxState::Taken | RxState::Closed => return Poll::Ready(Err(RecvErr::Closed)),
    };
    // SAFETY: `self.state` keeps the shared kernel alive until the receiver exits.
    let kernel = unsafe { inner.as_ref() };
    // The sender's single `fetch_or` needs no lock for the receiver to retire:
    // recheck the protocol word plainly before taking `OS_LOCK` to arm a waker.
    let ready = kernel.state.load(Ordering::Acquire);
    if let Some(res) = self.resolve(inner, ready) {
      return Poll::Ready(res.map_err(|RxClosed| RecvErr::Closed));
    }
    let mut wrote_speculative = false;
    if (ready & (OS_LOCK | OS_ASYNC_WAIT | OS_TX_EXIT | OS_EXIST)) == 0 {
      // SAFETY: `OS_LOCK` and `OS_ASYNC_WAIT` are clear and `&self` owns the
      // unique receiver, so no concurrent access to
      // `kernel.waker` can happen until `compare_exchange` publishes `OS_ASYNC_WAIT`.
      let stale = unsafe { install_waker(&mut *kernel.waker.get(), cx.waker()) };
      drop(stale);
      wrote_speculative = true;
      match kernel.state.compare_exchange(
        ready,
        ready | OS_ASYNC_WAIT | OS_ARMED,
        Ordering::AcqRel,
        Ordering::Acquire,
      ) {
        Ok(_) => return Poll::Pending,
        Err(obs) if (obs & OS_LOCK) == 0 && (obs & (OS_EXIST | OS_TX_EXIT)) != 0 => {
          // `tx_exit` ran before `OS_ASYNC_WAIT` was published and never touched
          // `waker`; clear our speculative waker before `resolve` frees `inner`.
          // SAFETY: sole access to `waker` still holds because `OS_ASYNC_WAIT` was not published.
          let orphan = unsafe { (*kernel.waker.get()).take() };
          drop(orphan);
          wrote_speculative = false;
          if let Some(res) = self.resolve(inner, obs) {
            return Poll::Ready(res.map_err(|RxClosed| RecvErr::Closed));
          }
        }
        Err(_) => {}
      }
    }
    let prev = kernel.lock_state();
    if prev & (OS_EXIST | OS_TX_EXIT) != 0 {
      // Clear a speculative waker only when `OS_ASYNC_WAIT` was not already
      // armed before this poll; if it was already armed, `wake_async_lockless`
      // may concurrently take `waker` without holding `OS_LOCK`.
      let stale = if wrote_speculative {
        // SAFETY: `OS_LOCK` is held and `OS_ASYNC_WAIT` was not set before this
        // poll, so `wake_async_lockless` cannot access `kernel.waker`.
        unsafe { (*kernel.waker.get()).take() }
      } else {
        None
      };
      kernel.unlock_plain();
      drop(stale);
      if let Some(res) = self.resolve(inner, prev) {
        return Poll::Ready(res.map_err(|RxClosed| RecvErr::Closed));
      }
    }
    // SAFETY: `OS_LOCK` held exclusively.
    let old_waker = unsafe { install_waker(&mut *kernel.waker.get(), cx.waker()) };
    let post = kernel.unlock_arm_if_open(OS_ASYNC_WAIT, OS_ASYNC_WAIT);
    drop(old_waker);
    if (post & OS_ASYNC_WAIT) == 0 {
      // `tx_exit` set `OS_TX_EXIT` while `OS_LOCK` was held, so `OS_ARMED` was
      // not set: clear `waker` before fast deallocation observes `OS_ARMED == 0`.
      let _ = kernel.lock_state();
      // SAFETY: `OS_LOCK` held exclusively.
      let orphan = unsafe { (*kernel.waker.get()).take() };
      kernel.unlock_plain();
      drop(orphan);
    }
    // Async registration edge: the sender publishes and probes in one AcqRel
    // RMW, so only this side needs the StoreLoad order between registration and
    // recheck. A local fence closes it.
    barrier::park_fence();

    match self.try_recv() {
      Ok(val) => Poll::Ready(Ok(val)),
      Err(TryRecvErr::Closed) => Poll::Ready(Err(RecvErr::Closed)),
      Err(TryRecvErr::Empty) => Poll::Pending,
    }
  }
}

/// Installs `waker` into `slot`, returning the replaced waker only when it must
/// change so a repeated poll of the same task costs no clone.
#[inline]
fn install_waker(slot: &mut Option<Waker>, waker: &Waker) -> Option<Waker> {
  if slot.as_ref().is_some_and(|old| old.will_wake(waker)) {
    return None;
  }
  slot.replace(waker.clone())
}

impl<T: Send> Future for OneshotRx<T> {
  type Output = Result<T, RecvErr>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    match this.try_recv() {
      Ok(val) => Poll::Ready(Ok(val)),
      Err(TryRecvErr::Closed) => Poll::Ready(Err(RecvErr::Closed)),
      Err(TryRecvErr::Empty) => this.poll_wait(cx),
    }
  }
}

impl<T: Send> Drop for OneshotRx<T> {
  fn drop(&mut self) {
    if let RxState::Open(inner) = self.state.get() {
      // SAFETY: the receiver did not exit yet, so the kernel is alive.
      let s = unsafe { inner.as_ref() }.state.load(Ordering::Acquire);
      self.retire_closed(inner, s);
    }
  }
}

/// Creates a single-value handoff pair.
#[inline]
pub fn oneshot<T: Send>() -> (OneshotTx<T>, OneshotRx<T>) {
  let inner = NonNull::from(Box::leak(Box::new(Oneshot::new())));
  (
    OneshotTx { inner },
    OneshotRx {
      state: Cell::new(RxState::Open(inner)),
    },
  )
}

/// Non-blocking receive failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TryRecvErr {
  /// No value and no cancellation yet.
  Empty,
  /// The sender cancelled or dropped without a value.
  Closed,
}

/// Async or non-blocking receive failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecvErr {
  /// The sender cancelled or dropped without a value.
  Closed,
}
