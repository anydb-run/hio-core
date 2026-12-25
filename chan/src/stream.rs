//! Zero-box timer racing helpers and reusable async stream/sink polling state.

use core::{
  future::{Future, poll_fn},
  hint::unreachable_unchecked,
  pin::{Pin, pin},
  task::{Context, Poll},
};

use crate::{
  async_rx::{AsyncRx, RecvFut},
  async_tx::{AsyncTx, SendFut},
  error::{RecvErr, RecvTimeoutErr, SendErr, SendTimeoutErr, SinkErr},
  flavor::Flavor,
  shared::ChanShared,
};

/// Send progress of one item on a channel endpoint.
type SendPoll<I> = Poll<Result<(), SinkErr<I>>>;

/// Races `fut` against `timer` on one stack frame, without heap allocation.
///
/// `on_done` maps the future's output; `on_timeout` receives the still-pinned
/// future so a caller can recover a payload it had not handed over yet.
pub(crate) async fn race_timer<Fu, TF, O>(
  fut: Fu,
  timer: TF,
  on_done: impl FnOnce(Fu::Output) -> O,
  on_timeout: impl FnOnce(Pin<&mut Fu>) -> O,
) -> O
where
  Fu: Future,
  TF: Future<Output = ()>,
{
  enum RaceOutcome<T> {
    Done(T),
    Timeout,
  }

  let mut fut = pin!(fut);
  let mut timer = pin!(timer);
  let outcome = poll_fn(|cx| {
    if let Poll::Ready(out) = fut.as_mut().poll(cx) {
      return Poll::Ready(RaceOutcome::Done(out));
    }
    if timer.as_mut().poll(cx).is_ready() {
      return Poll::Ready(RaceOutcome::Timeout);
    }
    Poll::Pending
  })
  .await;
  match outcome {
    RaceOutcome::Done(out) => on_done(out),
    RaceOutcome::Timeout => on_timeout(fut.as_mut()),
  }
}

/// Races a stack-pinned `SendFut` against `timer`, recovering original payload on timeout.
pub(crate) async fn send_fut_with_timer<'a, F, TF>(
  send_fut: SendFut<'a, F>,
  timer: TF,
) -> Result<(), SendTimeoutErr<F::Item>>
where
  F: Flavor,
  TF: Future<Output = ()>,
{
  race_timer(
    send_fut,
    timer,
    |res| res.map_err(|SendErr(v)| SendTimeoutErr::Closed(v)),
    |mut send_pin| {
      let Some(item) = send_pin.as_mut().take_unsent() else {
        debug_assert!(false, "timed out send must retain payload");
        // SAFETY: `race_timer` takes the timeout branch only when `send_fut`
        // has not returned `Poll::Ready`, so `SendFut` still owns `item`.
        unsafe { unreachable_unchecked() }
      };
      Err(SendTimeoutErr::Timeout(item))
    },
  )
  .await
}

/// Races a stack-pinned `RecvFut` against `timer`.
pub(crate) async fn recv_fut_with_timer<'a, F, TF>(
  recv_fut: RecvFut<'a, F>,
  timer: TF,
) -> Result<F::Item, RecvTimeoutErr>
where
  F: Flavor,
  TF: Future<Output = ()>,
{
  race_timer(
    recv_fut,
    timer,
    |res| res.map_err(|RecvErr| RecvTimeoutErr::Closed),
    |_| Err(RecvTimeoutErr::Timeout),
  )
  .await
}

/// Reusable zero-box async receive helper implementing stream-style item polling.
///
/// The constructor takes an exclusive `&mut AsyncRx`, so no other pending wait
/// future can exist on that endpoint while the helper lives.
pub struct AsyncStream<'a, F: Flavor> {
  shared: &'a ChanShared<F>,
  fut: Option<RecvFut<'a, F>>,
}

impl<'a, F: Flavor> AsyncStream<'a, F> {
  /// Constructs an idle async stream helper bound to `rx`.
  #[inline]
  pub fn new(rx: &'a mut AsyncRx<F>) -> Self {
    Self {
      shared: &rx.shared,
      fut: None,
    }
  }

  /// Polls next item from the bound receiver without heap boxing, returning `None` on close.
  pub fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<F::Item>> {
    // SAFETY: `RecvFut` field is stored in place and only cleared once ready or dropped.
    let this = unsafe { self.get_unchecked_mut() };
    let fut = this.fut.get_or_insert_with(|| RecvFut::new(this.shared));
    // SAFETY: `self` is pinned so the stored `RecvFut` stays pinned until cleared.
    let res = unsafe { Pin::new_unchecked(fut) }.poll(cx);
    if let Poll::Ready(val) = res {
      this.fut = None;
      Poll::Ready(val.ok())
    } else {
      Poll::Pending
    }
  }
}

/// Reusable zero-box async send helper implementing sink-style item polling.
///
/// The constructor takes an exclusive `&mut AsyncTx`, so no other pending wait
/// future can exist on that endpoint while the helper lives.
pub struct AsyncSink<'a, F: Flavor> {
  shared: &'a ChanShared<F>,
  fut: Option<SendFut<'a, F>>,
}

impl<'a, F: Flavor> AsyncSink<'a, F> {
  /// Constructs an idle async sink helper bound to `tx`.
  #[inline]
  pub fn new(tx: &'a mut AsyncTx<F>) -> Self {
    Self {
      shared: &tx.shared,
      fut: None,
    }
  }

  /// Drives a pending send or starts a new one on the bound sender without heap allocation.
  ///
  /// Polling an idle sink with `None` returns [`SinkErr::Idle`] instead of
  /// panicking, because there is no payload to start a send with.
  pub fn poll_send(
    self: Pin<&mut Self>,
    item: Option<F::Item>,
    cx: &mut Context<'_>,
  ) -> SendPoll<F::Item> {
    // SAFETY: `SendFut` lives in place inside pinned `Self` until ready.
    let this = unsafe { self.get_unchecked_mut() };
    let fut = match this.fut.as_mut() {
      Some(fut) => fut,
      None => {
        let Some(val) = item else {
          return Poll::Ready(Err(SinkErr::Idle));
        };
        this.fut.insert(SendFut::new(this.shared, val))
      }
    };
    // SAFETY: `self` is pinned so `fut` stays pinned until cleared.
    let res = unsafe { Pin::new_unchecked(fut) }.poll(cx);
    if let Poll::Ready(out) = res {
      this.fut = None;
      Poll::Ready(out.map_err(|SendErr(val)| SinkErr::Closed(val)))
    } else {
      Poll::Pending
    }
  }
}
