//! Reference-count-free oneshot channel on a `Box` kernel owned by whichever side finishes last.
//!
//! A round that is already complete costs one atomic read-modify-write on the
//! sender and none on the receiver: lifetime is settled by two exit flags
//! instead of an `Arc` count.

#[cfg(feature = "rt")]
use core::mem::replace;
use core::{
  alloc::Layout,
  cell::{Cell, UnsafeCell},
  future::Future,
  mem::{ManuallyDrop, MaybeUninit},
  num::NonZeroUsize,
  pin::Pin,
  ptr::{NonNull, drop_in_place},
  sync::atomic::{AtomicU32, Ordering},
  task::{Context, Poll},
  time::Duration,
};
use std::{alloc::dealloc, sync::Arc, time::Instant};

use hio_queue::{Backoff, MpmcRing, RawQueue, barrier, park};

#[cfg(feature = "rt")]
use crate::rt::wait_wheel;
#[cfg(feature = "rt")]
use crate::ui_wake::{ChanUiGate, UiWakeHook};
use crate::{
  bit_lock,
  error::{RecvErr, RecvTimeoutErr, SendErr, TryRecvErr},
  shared::deadline_after,
  stream::race_timer,
  wait::{WaitHandle, replace_wait_handle},
};

/// Guards the `waker` and `ui_hook` cells.
const OS_LOCK: u32 = 1 << 0;
/// Receiver parked with an async waker.
const OS_ASYNC_WAIT: u32 = 1 << 1;
/// Receiver parked on the futex word.
const OS_FUTEX_WAIT: u32 = 1 << 2;
/// Receiver bound a UI wake hook.
const OS_UI_HOOK: u32 = 1 << 3;
/// Sender wrote the value.
const OS_EXIST: u32 = 1 << 4;
/// Sender is done with `val`, but may still be waking the receiver.
const OS_TX_EXIT: u32 = 1 << 5;
/// Sender will never touch the kernel again when waiters were armed.
const OS_TX_FIN: u32 = 1 << 6;
/// Receiver consumed the value, met a dropped sender, or was dropped.
const OS_RX_EXIT: u32 = 1 << 7;
/// Receiver ever armed a waiter or UI hook prior to observing `OS_TX_EXIT` (sticky).
const OS_ARMED: u32 = 1 << 8;
/// Kernel carries boxed [`ColdData`] (a `OneshotPool` handle or a bound `UiWakeHook`).
const OS_COLD: u32 = 1 << 9;

const WAIT_MASK: u32 = OS_ASYNC_WAIT | OS_FUTEX_WAIT;
const WAKE_MASK: u32 = WAIT_MASK | OS_UI_HOOK;

#[inline]
const fn can_rx_free(s: u32) -> bool {
  s & OS_TX_FIN != 0 || (s & (OS_TX_EXIT | OS_ARMED) == OS_TX_EXIT)
}

/// Rarely needed pool and UI hook sidecar boxed outside the inline [`Inner`] frame.
struct ColdData<T: Send> {
  pool: KernelPool<T>,
  #[cfg(feature = "rt")]
  ui_hook: Option<UiWakeHook>,
}

/// Compact kernel holding inline `MaybeUninit<T>`, the protocol / futex word, and the waker slot.
struct Inner<T: Send> {
  state: AtomicU32,
  /// Set once the receiver moved `val` out, so a later free knows whether to drop it.
  taken: Cell<bool>,
  waker: UnsafeCell<Option<WaitHandle>>,
  cold: UnsafeCell<Option<Box<ColdData<T>>>>,
  val: UnsafeCell<MaybeUninit<T>>,
}

/// Recycled kernel pool that lets a finished oneshot pair skip the allocator.
type KernelPool<T> = Option<Arc<MpmcRing<Box<Inner<T>>>>>;

// SAFETY: `val` is written by the single sender before `OS_EXIST` (`Release`) and read by the
// single receiver after observing it (`Acquire`); `waker` and `cold` serialize on `OS_LOCK`.
unsafe impl<T: Send> Send for Inner<T> {}
// SAFETY: every cross-thread transition serializes through `state` and `OS_LOCK`.
unsafe impl<T: Send> Sync for Inner<T> {}

impl<T: Send> Inner<T> {
  #[inline]
  fn new() -> Self {
    Self {
      state: AtomicU32::new(0),
      taken: Cell::new(false),
      waker: UnsafeCell::new(None),
      cold: UnsafeCell::new(None),
      val: UnsafeCell::new(MaybeUninit::uninit()),
    }
  }

  /// Drops an unconsumed value and clears every protocol bit for pool reuse.
  ///
  /// Any already-boxed [`ColdData`] allocation stays attached with `pool = None`
  /// so acquiring from [`OneshotPool`] reuses it without another heap write or
  /// an `Arc` reference cycle back into the pool.
  fn reset(&mut self) {
    if (*self.state.get_mut() & OS_EXIST) != 0 && !self.taken.get() {
      // SAFETY: the sender wrote `val` and nobody took it.
      unsafe { (*self.val.get_mut()).assume_init_drop() };
    }
    *self.state.get_mut() = 0;
    self.taken.set(false);
    self.waker = UnsafeCell::new(None);
    if let Some(cold) = self.cold.get_mut().as_deref_mut() {
      cold.pool = None;
      #[cfg(feature = "rt")]
      {
        cold.ui_hook = None;
      }
    }
  }

  #[inline]
  fn lock_state(&self) -> u32 {
    bit_lock::lock_bit(&self.state, OS_LOCK)
  }

  /// Releases `OS_LOCK` via CAS, arming `set_mask | OS_ARMED` only while `OS_TX_EXIT` is still clear.
  ///
  /// `OS_COLD` is always preserved so a post-send `ColdData` install cannot trigger the raw
  /// `dealloc` shortcut and leak `cold`.
  #[inline]
  fn unlock_arm_if_open(&self, set_mask: u32, clear_mask: u32) -> u32 {
    let mut cur = self.state.load(Ordering::Relaxed);
    let cold_bit = set_mask & OS_COLD;
    loop {
      let arm = if (cur & OS_TX_EXIT) == 0 && (set_mask & !OS_COLD) != 0 {
        set_mask | OS_ARMED
      } else {
        cold_bit
      };
      let next = (cur & !(OS_LOCK | clear_mask)) | arm;
      match self
        .state
        // AcqRel, not Release: the receiver reads `val` right after seeing
        // `OS_EXIST` in the value this CAS returns, which only synchronizes
        // with the sender's publish when the read half acquires.
        .compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Relaxed)
      {
        Ok(_) => return next,
        Err(observed) => cur = observed,
      }
    }
  }

  /// Releases `OS_LOCK` without modifying `OS_ARMED` or any bit a lock-free
  /// peer (`tx_exit`, the receiver's futex wait clear) set while the lock was held.
  #[inline]
  fn unlock_plain(&self) {
    bit_lock::unlock_keep(&self.state, OS_LOCK);
  }

  /// Publishes the sender's exit with a single atomic `fetch_or` and returns
  /// the prior protocol word.
  ///
  /// The transition goes through a raw pointer instead of a `&self` method: the
  /// receiver frees the kernel as soon as it observes this exit, and a protected
  /// borrow still alive on this stack would make that free undefined under Tree
  /// Borrows.
  ///
  /// # Safety
  ///
  /// `inner` points to the kernel of the calling sender, which has not exited yet.
  #[inline]
  unsafe fn tx_exit(inner: NonNull<Inner<T>>, exist: bool) -> u32 {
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
  /// `OS_LOCK == 0 && OS_UI_HOOK == 0 && OS_FUTEX_WAIT == 0 && OS_ASYNC_WAIT != 0`.
  #[inline]
  unsafe fn wake_async_lockless(inner: NonNull<Inner<T>>) -> bool {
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

  /// Slow wake path when futex, UI hook, or contended lock bits are present,
  /// then publishes `OS_TX_FIN` through a raw pointer.
  ///
  /// # Safety
  ///
  /// `inner` points to a live kernel whose sender has published `OS_TX_EXIT`
  /// and still owes `OS_TX_FIN`, so no free can race the accesses below.
  #[cold]
  #[inline(never)]
  unsafe fn wake_rx_slow(inner: NonNull<Inner<T>>, wake: u32) -> bool {
    // SAFETY: `OS_TX_FIN` is still clear, so the receiver cannot free yet.
    let kernel = unsafe { inner.as_ref() };
    if wake & OS_FUTEX_WAIT != 0 {
      park::wake_all(&kernel.state);
    }
    if wake & (OS_ASYNC_WAIT | OS_UI_HOOK) != 0 {
      let _ = kernel.lock_state();
      // SAFETY: `OS_LOCK` held exclusively.
      let waker = unsafe { (*kernel.waker.get()).take() };
      #[cfg(feature = "rt")]
      // SAFETY: `OS_LOCK` held exclusively.
      let ui_wake = unsafe {
        (*kernel.cold.get())
          .as_deref()
          .and_then(|c| c.ui_hook.as_ref())
          .and_then(UiWakeHook::try_take_wake)
      };
      kernel.unlock_plain();
      if let Some(waker) = waker {
        waker.wake();
      }
      #[cfg(feature = "rt")]
      if let Some(adapter) = ui_wake {
        adapter.wake_ui();
      }
    }
    // SAFETY: still the sender's kernel; the same argument as above applies.
    let fin_prev = unsafe {
      (*inner.as_ptr())
        .state
        .fetch_or(OS_TX_FIN, Ordering::AcqRel)
    };
    fin_prev & OS_RX_EXIT != 0
  }

  /// Wakes the receiver after the sender published `OS_TX_EXIT` and reports
  /// whether the kernel became freeable.
  ///
  /// `OS_RX_EXIT` is decided by the callers: a receiver that already exited has
  /// no waiter to wake, so this helper only runs while the receiver is live.
  ///
  /// # Safety
  ///
  /// `inner` points to a live kernel whose sender has published `OS_TX_EXIT`
  /// and still owes `OS_TX_FIN`.
  #[inline]
  unsafe fn wake_rx_after_tx_exit(inner: NonNull<Inner<T>>, prev: u32) -> bool {
    if (prev & (OS_LOCK | OS_UI_HOOK | OS_FUTEX_WAIT | OS_ASYNC_WAIT)) == OS_ASYNC_WAIT {
      // SAFETY: the lockless bit pattern above matches `wake_async_lockless`.
      unsafe { Inner::wake_async_lockless(inner) }
    } else if (prev & OS_ARMED) != 0 {
      // SAFETY: the sender still owes `OS_TX_FIN`, so the kernel cannot be freed yet.
      unsafe { Inner::wake_rx_slow(inner, prev & WAKE_MASK) }
    } else {
      false
    }
  }

  /// Marks the receiver gone through a raw pointer and returns `true` when the
  /// sender already finished.
  ///
  /// # Safety
  ///
  /// `inner` points to a live kernel whose receiver has not exited yet.
  #[inline]
  unsafe fn exit_rx(inner: NonNull<Inner<T>>) -> bool {
    // SAFETY: the caller owns the receiver side, so the kernel is alive here.
    let prev = unsafe {
      (*inner.as_ptr())
        .state
        .fetch_or(OS_RX_EXIT, Ordering::AcqRel)
    };
    can_rx_free(prev)
  }

  #[cfg(feature = "rt")]
  fn reset_ui_idle(&self) {
    let _ = self.lock_state();
    // SAFETY: `OS_LOCK` held exclusively.
    if let Some(hook) = unsafe {
      (*self.cold.get())
        .as_deref()
        .and_then(|c| c.ui_hook.as_ref())
    } {
      hook.reset_idle();
    }
    self.unlock_plain();
  }
}

impl<T: Send> Drop for Inner<T> {
  fn drop(&mut self) {
    if (*self.state.get_mut() & OS_EXIST) != 0 && !self.taken.get() {
      // SAFETY: the sender wrote `val` and nobody took it.
      unsafe { (*self.val.get_mut()).assume_init_drop() };
    }
  }
}

/// Retires an exiting receiver, freeing or recycling `inner` when the sender
/// is already fully done.
#[inline(always)]
fn exit_rx_or_release<T: Send>(inner: NonNull<Inner<T>>, s: u32) {
  // SAFETY: the caller is a receiver that did not exit yet, so the kernel is alive.
  if can_rx_free(s) || unsafe { Inner::exit_rx(inner) } {
    release_slow(inner);
  }
}

/// Frees or recycles a kernel whose sender and receiver are both done with it.
#[cold]
#[inline(never)]
fn release_slow<T: Send>(inner: NonNull<Inner<T>>) {
  // SAFETY: the caller observed the peer finished or gone, so it owns the allocation.
  let mut kernel = unsafe { Box::from_raw(inner.as_ptr()) };
  let ring = kernel
    .cold
    .get_mut()
    .as_deref_mut()
    .and_then(|c| c.pool.take());
  if let Some(ring) = ring {
    kernel.reset();
    // SAFETY: the MPMC pool admits any producer.
    drop(unsafe { ring.try_push(kernel) });
  }
}

/// Constructs a oneshot pair `(OneshotTx<T>, OneshotRx<T>)`.
#[inline]
pub fn channel<T: Send>() -> (OneshotTx<T>, OneshotRx<T>) {
  let inner = NonNull::from(Box::leak(Box::new(Inner::new())));
  (
    OneshotTx { inner },
    OneshotRx {
      state: RxState::Open(inner),
    },
  )
}

/// Optional reusable kernel pool eliminating heap allocation across repeated RPC responses.
pub struct OneshotPool<T: Send> {
  pool: Arc<MpmcRing<Box<Inner<T>>>>,
}

impl<T: Send> OneshotPool<T> {
  /// Creates a pool caching up to `cap` reusable oneshot kernels.
  pub fn new(cap: NonZeroUsize) -> Self {
    Self {
      pool: Arc::new(MpmcRing::new(cap.get())),
    }
  }

  /// Acquires a pooled or freshly allocated oneshot channel pair.
  pub fn channel(&self) -> (OneshotTx<T>, OneshotRx<T>) {
    // Pool entries are reset when they are released, keeping their `ColdData`
    // box ready so reuse installs only the pool handle before marking `OS_COLD`.
    // SAFETY: the MPMC pool admits any consumer.
    let mut kernel = unsafe { self.pool.try_pop() }.unwrap_or_else(|| Box::new(Inner::new()));
    let pool_handle = Some(Arc::clone(&self.pool));
    if let Some(cold) = kernel.cold.get_mut().as_deref_mut() {
      cold.pool = pool_handle;
    } else {
      *kernel.cold.get_mut() = Some(Box::new(ColdData {
        pool: pool_handle,
        #[cfg(feature = "rt")]
        ui_hook: None,
      }));
    }
    *kernel.state.get_mut() = OS_COLD;
    let inner = NonNull::from(Box::leak(kernel));
    (
      OneshotTx { inner },
      OneshotRx {
        state: RxState::Open(inner),
      },
    )
  }
}

impl<T: Send> Clone for OneshotPool<T> {
  fn clone(&self) -> Self {
    Self {
      pool: Arc::clone(&self.pool),
    }
  }
}

/// Single-use oneshot sender executing a single atomic RMW on an uncontended send.
pub struct OneshotTx<T: Send> {
  inner: NonNull<Inner<T>>,
}

// SAFETY: moving the unique `OneshotTx` across threads moves the single-writer ownership.
unsafe impl<T: Send> Send for OneshotTx<T> {}
// SAFETY: `&OneshotTx` only loads the protocol state.
unsafe impl<T: Send> Sync for OneshotTx<T> {}

impl<T: Send> OneshotTx<T> {
  /// Sends `val` with a single atomic RMW; returns `Err(SendErr(val))` if receiver already dropped.
  #[inline]
  pub fn send(self, val: T) -> Result<(), SendErr<T>> {
    // Suppress `OneshotTx::drop`: `send` takes ownership of the kernel itself.
    let this = ManuallyDrop::new(self);
    // `send` consumes the sender, so its kernel is always present.
    let inner = this.inner;
    // SAFETY: exclusive sender access to `val` until `tx_exit` publishes it.
    unsafe { (*(*inner.as_ptr()).val.get()).write(val) };
    // SAFETY: `inner` still holds the sender side of the kernel here.
    let prev = unsafe { Inner::tx_exit(inner, true) };
    if (prev & OS_RX_EXIT) != 0 {
      // The receiver exited before `OS_EXIST` was published, so it could not
      // free the kernel; the sender exclusively owns it until `release_slow`.
      // SAFETY: the sender exclusively owns the kernel in this branch.
      let kernel = unsafe { inner.as_ref() };
      // SAFETY: the receiver exited before `OS_EXIST` was published, so it never took `val`.
      let val = unsafe { (*kernel.val.get()).assume_init_read() };
      kernel.taken.set(true);
      release_slow(inner);
      return Err(SendErr(val));
    }
    // SAFETY: the sender still owes `OS_TX_FIN`, so the kernel cannot be freed yet.
    if unsafe { Inner::wake_rx_after_tx_exit(inner, prev) } {
      release_slow(inner);
    }
    Ok(())
  }

  /// Returns `true` if the paired receiver was dropped before receiving.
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
    let prev = unsafe { Inner::tx_exit(inner, false) };
    // An exited receiver has no waiter, so skip the wake path entirely.
    // SAFETY: the sender still owes `OS_TX_FIN`, so the kernel cannot be freed yet.
    if (prev & OS_RX_EXIT) != 0 || unsafe { Inner::wake_rx_after_tx_exit(inner, prev) } {
      release_slow(inner);
    }
  }
}

/// Single-word receiver state, keeping repeated `try_recv` calls stable after completion.
///
/// `Open` is the only variant that still owns a kernel; `Taken` and `Closed`
/// are terminal and never carry a pointer, so one field encodes both "which
/// kernel" and "which terminal outcome".
enum RxState<T: Send> {
  /// Still waiting for the value or the sender's exit.
  Open(NonNull<Inner<T>>),
  /// Value consumed; the kernel is gone.
  Taken,
  /// Sender dropped without sending; the kernel is gone.
  Closed,
}

/// Single-use hybrid blocking/async oneshot receiver.
pub struct OneshotRx<T: Send> {
  state: RxState<T>,
}

// SAFETY: moving the unique `OneshotRx` across threads moves the single-reader ownership.
unsafe impl<T: Send> Send for OneshotRx<T> {}
// SAFETY: shared access only installs the UI hook under `OS_LOCK`.
unsafe impl<T: Send> Sync for OneshotRx<T> {}

/// Marks a terminal protocol snapshot where the sender exited without a value.
struct RxClosed;

impl<T: Send> OneshotRx<T> {
  /// Resolves a lock-free protocol snapshot, moving the value out or retiring
  /// this receiver. Returns `None` while the word holds no completion.
  #[inline(always)]
  fn resolve(&mut self, inner: NonNull<Inner<T>>, s: u32) -> Option<Result<T, RxClosed>> {
    if s & OS_EXIST != 0 {
      Some(Ok(self.take_published(inner, s)))
    } else if s & OS_TX_EXIT != 0 {
      self.retire_closed(inner, s);
      Some(Err(RxClosed))
    } else {
      None
    }
  }

  /// Resolves a protocol snapshot, mapping the closed marker to the timeout API's error.
  #[inline(always)]
  fn resolve_deadline(
    &mut self,
    inner: NonNull<Inner<T>>,
    s: u32,
  ) -> Option<Result<T, RecvTimeoutErr>> {
    self
      .resolve(inner, s)
      .map(|res| res.map_err(|RxClosed| RecvTimeoutErr::Closed))
  }

  /// Non-blocking check consuming the value on arrival with a single `Acquire` load on hit.
  #[inline(always)]
  pub fn try_recv(&mut self) -> Result<T, TryRecvErr> {
    let inner = match &self.state {
      RxState::Open(inner) => *inner,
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

  /// Moves the published value out and retires this receiver.
  #[inline(always)]
  fn take_published(&mut self, inner: NonNull<Inner<T>>, s: u32) -> T {
    self.state = RxState::Taken;
    let ptr = inner.as_ptr();
    // SAFETY: `OS_EXIST` was observed, and only this receiver reads `val`, at most once.
    let val = unsafe { (*(*ptr).val.get()).assume_init_read() };
    if (s & OS_COLD) == 0 && can_rx_free(s) {
      // SAFETY: `ptr` owns the `Box::leak` allocation; `val` is moved out,
      // `OS_COLD == 0` guarantees `cold` is `None`, and `can_rx_free` guarantees
      // the sender will never touch `ptr` again.
      unsafe {
        drop_in_place((*ptr).waker.get());
        dealloc(ptr.cast::<u8>(), Layout::new::<Inner<T>>());
      }
    } else {
      // SAFETY: `ptr` stays alive until `retire_taken_slow` publishes `OS_RX_EXIT` / releases it.
      unsafe { (*ptr).taken.set(true) };
      retire_taken_slow(inner, s);
    }
    val
  }

  /// Retires this receiver on a dropped sender without a value.
  fn retire_closed(&mut self, inner: NonNull<Inner<T>>, s: u32) {
    self.state = RxState::Closed;
    exit_rx_or_release(inner, s);
  }

  /// Blocks via adaptive backoff + Futex until value arrives or sender drops.
  #[inline]
  pub fn recv(mut self) -> Result<T, RecvErr> {
    match self.recv_deadline(None) {
      Ok(val) => Ok(val),
      Err(RecvTimeoutErr::Closed | RecvTimeoutErr::Timeout) => Err(RecvErr),
    }
  }

  /// Blocks until value arrives, sender drops, or `dur` elapses.
  #[inline]
  pub fn recv_timeout(&mut self, dur: Duration) -> Result<T, RecvTimeoutErr> {
    self.recv_deadline(Some(deadline_after(Instant::now(), dur)))
  }

  fn recv_deadline(&mut self, deadline: Option<Instant>) -> Result<T, RecvTimeoutErr> {
    match self.try_recv() {
      Ok(v) => return Ok(v),
      Err(TryRecvErr::Closed) => return Err(RecvTimeoutErr::Closed),
      Err(TryRecvErr::Empty) => {}
    }
    // An already expired deadline must not pay the spin and yield budget.
    if deadline.is_some_and(|dl| Instant::now() >= dl) {
      return Err(RecvTimeoutErr::Timeout);
    }

    let mut backoff = Backoff::new();
    while !backoff.is_done() {
      backoff.snooze();
      match self.try_recv() {
        Ok(v) => {
          // The spin budget succeeded; no time-based hook remains.
          return Ok(v);
        }
        Err(TryRecvErr::Closed) => return Err(RecvTimeoutErr::Closed),
        Err(TryRecvErr::Empty) => {}
      }
      if deadline.is_some_and(|dl| Instant::now() >= dl) {
        return Err(RecvTimeoutErr::Timeout);
      }
    }

    loop {
      if deadline.is_some_and(|dl| Instant::now() >= dl) {
        return Err(RecvTimeoutErr::Timeout);
      }
      // `try_recv` reports `Empty` for a value this receiver already took, so a
      // repeated call after completion lands on this terminal path.
      let inner = match &self.state {
        RxState::Open(inner) => *inner,
        RxState::Taken => return Err(RecvTimeoutErr::Closed),
        // `try_recv` maps a closed receiver to `TryRecvErr::Closed`, handled above.
        RxState::Closed => unreachable!("a closed receiver exits through TryRecvErr::Closed"),
      };
      // SAFETY: `self.state` keeps the shared oneshot kernel alive until `tx_exit` releases it.
      let kernel = unsafe { inner.as_ref() };
      // The sender publishes with a single `fetch_or`, so an uncontended
      // completion needs no `OS_LOCK` spinlock at all: one plain load is enough
      // to retire the kernel before the slower arm-and-park path below.
      let ready = kernel.state.load(Ordering::Acquire);
      if let Some(res) = self.resolve_deadline(inner, ready) {
        return res;
      }
      let prev = kernel.lock_state();
      if prev & (OS_EXIST | OS_TX_EXIT) != 0 {
        kernel.unlock_plain();
        if let Some(res) = self.resolve_deadline(inner, prev) {
          return res;
        }
      }
      let armed = kernel.unlock_arm_if_open(OS_FUTEX_WAIT, WAIT_MASK);
      if armed & OS_TX_EXIT != 0
        && let Some(res) = self.resolve_deadline(inner, armed)
      {
        return res;
      }
      // Parking edge: the sender publishes and probes in one `AcqRel` RMW, so a
      // local fence closes the StoreLoad edge without a process-wide IPI flush.
      barrier::park_fence();

      let s = kernel.state.load(Ordering::Acquire);
      if s & (OS_EXIST | OS_TX_EXIT) != 0 {
        kernel.state.fetch_and(!OS_FUTEX_WAIT, Ordering::AcqRel);
        if let Some(res) = self.resolve_deadline(inner, s) {
          return res;
        }
      }

      match deadline {
        None => park::wait(&kernel.state, armed),
        Some(dl) => {
          let now = Instant::now();
          if now >= dl {
            kernel.state.fetch_and(!OS_FUTEX_WAIT, Ordering::AcqRel);
            return Err(RecvTimeoutErr::Timeout);
          }
          let _ = park::wait_timeout(&kernel.state, armed, dl - now);
        }
      }
      kernel.state.fetch_and(!OS_FUTEX_WAIT, Ordering::AcqRel);
    }
  }

  /// Races async reception against `timer`, remaining retryable if `Timeout` is returned.
  pub async fn recv_with_timer<'a, TF>(&'a mut self, timer: TF) -> Result<T, RecvTimeoutErr>
  where
    TF: Future<Output = ()> + 'a,
  {
    race_timer(
      Pin::new(&mut *self),
      timer,
      |res| res.map_err(|RecvErr| RecvTimeoutErr::Closed),
      |_| Err(RecvTimeoutErr::Timeout),
    )
    .await
  }

  /// Races async reception against `hio_exec`'s 4KB timing wheel (`#[cfg(feature = "rt")]`).
  #[cfg(feature = "rt")]
  pub async fn recv_timeout_async(&mut self, dur: Duration) -> Result<T, RecvTimeoutErr> {
    self.recv_with_timer(wait_wheel(dur)).await
  }

  /// Binds a coalesced UI wake adapter notified when the sender sends or drops (`#[cfg(feature = "rt")]`).
  #[cfg(feature = "rt")]
  pub fn bind_ui_wake<A: hio_trait::UiWakeAdapter + 'static>(&self, adapter: A) -> Arc<ChanUiGate> {
    let (hook, gate) = UiWakeHook::new(adapter);
    if let RxState::Open(inner) = &self.state {
      let inner = *inner;
      let mut spare = Some(Box::new(ColdData {
        pool: None,
        ui_hook: Some(hook),
      }));
      // SAFETY: `self.state` keeps the shared oneshot kernel alive until `tx_exit` releases it.
      let kernel = unsafe { inner.as_ref() };
      let _ = kernel.lock_state();
      // SAFETY: `OS_LOCK` held exclusively.
      let old = unsafe {
        let cold = &mut *kernel.cold.get();
        if let Some(existing) = cold.as_deref_mut() {
          let incoming = spare.as_deref_mut().and_then(|c| c.ui_hook.take());
          replace(&mut existing.ui_hook, incoming)
        } else {
          *cold = spare.take();
          None
        }
      };
      let _ = kernel.unlock_arm_if_open(OS_UI_HOOK | OS_COLD, 0);
      drop(old);
      drop(spare);
    }
    gate
  }
  /// Async wait registration path extracted so `Future::poll` stays a compact `try_recv` probe.
  #[inline]
  fn poll_wait(&mut self, cx: &mut Context<'_>) -> Poll<Result<T, RecvErr>> {
    // `try_recv` reports `Empty` for a value this receiver already took, so a
    // poll after completion reports the terminal state instead of waiting.
    let inner = match &self.state {
      RxState::Open(inner) => *inner,
      RxState::Taken => return Poll::Ready(Err(RecvErr)),
      // `try_recv` maps a closed receiver to `TryRecvErr::Closed`, handled by the caller.
      RxState::Closed => unreachable!("a closed receiver exits through TryRecvErr::Closed"),
    };
    // SAFETY: `self.state` keeps the shared oneshot kernel alive until `retire_closed` or `take_published`.
    let kernel = unsafe { inner.as_ref() };
    // The sender's single `fetch_or` needs no lock for the receiver to retire:
    // recheck the protocol word plainly before taking `OS_LOCK` to arm a waker.
    let ready = kernel.state.load(Ordering::Acquire);
    if let Some(res) = self.resolve(inner, ready) {
      return Poll::Ready(res.map_err(|RxClosed| RecvErr));
    }
    let mut wrote_speculative = false;
    if (ready & (OS_LOCK | OS_ASYNC_WAIT | OS_FUTEX_WAIT | OS_UI_HOOK | OS_TX_EXIT | OS_EXIST)) == 0
    {
      // SAFETY: `OS_LOCK`, `OS_ASYNC_WAIT`, `OS_FUTEX_WAIT`, and `OS_UI_HOOK` are
      // all clear and `&mut self` owns the unique receiver, so no concurrent access
      // to `kernel.waker` can happen until `compare_exchange` publishes `OS_ASYNC_WAIT`.
      let stale = unsafe { replace_wait_handle(&mut *kernel.waker.get(), cx.waker()) };
      drop(stale);
      wrote_speculative = true;
      match kernel.state.compare_exchange(
        ready,
        ready | OS_ASYNC_WAIT | OS_ARMED,
        Ordering::AcqRel,
        Ordering::Acquire,
      ) {
        Ok(_) => return Poll::Pending,
        Err(obs) if (obs & (OS_LOCK | OS_UI_HOOK)) == 0 && (obs & (OS_EXIST | OS_TX_EXIT)) != 0 => {
          // `tx_exit` ran before `OS_ASYNC_WAIT` was published and never touched
          // `waker`; clear our speculative waker before `resolve` frees `inner`.
          // SAFETY: sole access to `waker` still holds because `OS_ASYNC_WAIT` was not published.
          let orphan = unsafe { (*kernel.waker.get()).take() };
          drop(orphan);
          wrote_speculative = false;
          if let Some(res) = self.resolve(inner, obs) {
            return Poll::Ready(res.map_err(|RxClosed| RecvErr));
          }
        }
        Err(_) => {}
      }
    }
    let prev = kernel.lock_state();
    if prev & (OS_EXIST | OS_TX_EXIT) != 0 {
      // Clear a speculative waker only when `OS_ASYNC_WAIT` was not already
      // armed before this poll; if it was already armed, the lockless wake
      // path may concurrently take `waker` without holding `OS_LOCK`.
      let stale = if wrote_speculative {
        // SAFETY: `OS_LOCK` is held and `OS_ASYNC_WAIT` was not set before this poll,
        // so the lockless wake path cannot access `kernel.waker` concurrently.
        unsafe { (*kernel.waker.get()).take() }
      } else {
        None
      };
      kernel.unlock_plain();
      drop(stale);
      if let Some(res) = self.resolve(inner, prev) {
        return Poll::Ready(res.map_err(|RxClosed| RecvErr));
      }
    }
    // SAFETY: `OS_LOCK` held exclusively.
    let old_waker = unsafe { replace_wait_handle(&mut *kernel.waker.get(), cx.waker()) };
    #[cfg(feature = "rt")]
    if prev & OS_UI_HOOK != 0 {
      // SAFETY: `OS_LOCK` held exclusively.
      if let Some(hook) = unsafe {
        (*kernel.cold.get())
          .as_deref()
          .and_then(|c| c.ui_hook.as_ref())
      } {
        hook.arm();
      }
    }
    let post = kernel.unlock_arm_if_open(OS_ASYNC_WAIT, WAIT_MASK);
    drop(old_waker);
    if (post & OS_ASYNC_WAIT) == 0 {
      // `tx_exit` set `OS_TX_EXIT` while `OS_LOCK` was held, so `OS_ARMED` was not set:
      // clear `waker` before fast deallocation can observe `OS_ARMED == 0`.
      let _ = kernel.lock_state();
      // SAFETY: `OS_LOCK` held exclusively.
      let orphan = unsafe { (*kernel.waker.get()).take() };
      kernel.unlock_plain();
      drop(orphan);
    }
    // Async registration edge: the sender publishes and probes in one AcqRel
    // RMW, so only this side needs the StoreLoad order between its registration
    // and the recheck. A local fence closes it; the process-wide membarrier is
    // reserved for the futex parking edge above, where a real sleep amortises
    // the IPI. A runtime that polls this future on the same core as its sender
    // would otherwise pay one process-wide IPI per round trip.
    barrier::park_fence();

    match self.try_recv() {
      Ok(val) => Poll::Ready(Ok(val)),
      Err(TryRecvErr::Closed) => Poll::Ready(Err(RecvErr)),
      Err(TryRecvErr::Empty) => Poll::Pending,
    }
  }
}

impl<T: Send> Future for OneshotRx<T> {
  type Output = Result<T, RecvErr>;

  #[inline]
  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    match this.try_recv() {
      Ok(val) => Poll::Ready(Ok(val)),
      Err(TryRecvErr::Closed) => Poll::Ready(Err(RecvErr)),
      Err(TryRecvErr::Empty) => this.poll_wait(cx),
    }
  }
}

/// Cold retirement path after taking a published value when `ColdData` or waiter cleanup applies.
#[cold]
#[inline(never)]
fn retire_taken_slow<T: Send>(inner: NonNull<Inner<T>>, s: u32) {
  #[cfg(feature = "rt")]
  if s & OS_UI_HOOK != 0 {
    // SAFETY: `inner` stays alive until `exit_rx_or_release` publishes `OS_RX_EXIT`.
    unsafe { inner.as_ref() }.reset_ui_idle();
  }
  exit_rx_or_release(inner, s);
}

impl<T: Send> Drop for OneshotRx<T> {
  fn drop(&mut self) {
    if let RxState::Open(inner) = &self.state {
      let inner = *inner;
      // SAFETY: the receiver did not exit yet, so the kernel is alive.
      let rx_owns = unsafe { Inner::exit_rx(inner) };
      if rx_owns {
        release_slow(inner);
      }
    }
  }
}
