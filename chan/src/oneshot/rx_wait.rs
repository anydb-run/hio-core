//! Async receive wait registration and drop retirement for [`OneshotRx`].

use core::{
  future::Future,
  pin::Pin,
  ptr::NonNull,
  sync::atomic::Ordering,
  task::{Context, Poll},
};

use hio_queue::barrier;

use super::{
  Inner, OS_ARMED, OS_ASYNC_WAIT, OS_EXIST, OS_FUTEX_WAIT, OS_LOCK, OS_TX_EXIT, OS_UI_HOOK,
  OneshotRx, RxClosed, RxState, WAIT_MASK, exit_rx_or_release, release_slow,
};
use crate::{
  error::{RecvErr, TryRecvErr},
  wait::replace_wait_handle,
};

impl<T: Send> OneshotRx<T> {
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
pub(super) fn retire_taken_slow<T: Send>(inner: NonNull<Inner<T>>, s: u32) {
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
