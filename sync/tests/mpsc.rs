//! Behavior of the bounded single-core mpsc channel.
//!
//! Every test drives one ordering of send, poll, cancel, close and drop, and
//! tracks a `DropProbe` so a leak or a double drop fails the test instead of
//! passing silently. Wakers come from the shared `support::probe_waker` fixture,
//! whose clone, wake and drop calls are counted and can run a re-entrant
//! callback, so the re-entrancy the channel must survive is exercised directly.
//! The tests are deterministic and allocation-light so Miri can run them
//! quickly.

#[cfg(panic = "unwind")]
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::{
  cell::Cell,
  pin::{Pin, pin},
  ptr,
  rc::Rc,
  task::Poll,
};

use hio_sync::{
  SendError, TryRecvError, TrySendError,
  mpsc::{Receiver, SendFut, Sender, channel},
};

mod support;

#[cfg(panic = "unwind")]
use support::EXPECT_PANIC_MSG;
use support::{poll_once, probe_waker};

/// Panic message of a probe destructor configured to panic.
#[cfg(panic = "unwind")]
const PROBE_DROP_PANIC_MSG: &str = "probe waker destructor asked to panic";
/// Assertion message for a future that must stay pending.
const PENDING_MSG: &str = "the future must stay pending";
/// Assertion message for a future that must resolve.
const READY_MSG: &str = "the future must resolve";
/// Assertion message for a send that must succeed.
const SEND_MSG: &str = "the send must succeed";
/// Assertion message for a receive that must yield a value.
const RECV_MSG: &str = "the receive must yield a value";
/// Assertion message for a channel that must reject a full send.
const FULL_MSG: &str = "the channel must reject a full send";
/// Assertion message for a channel that must be empty.
const EMPTY_MSG: &str = "the channel must be empty";
/// Assertion message for a channel that must look closed.
const CLOSED_MSG: &str = "the channel must look closed";
/// Assertion message for a value that must still be alive.
const LIVE_MSG: &str = "the value must still be alive";
/// Assertion message for a value that must be dropped exactly once.
const DROP_ONCE_MSG: &str = "the value must be dropped exactly once";
/// Assertion message for a value that must not be dropped yet.
const NO_DROP_MSG: &str = "the value must not be dropped yet";
/// Assertion message for a wake that must not happen.
const NO_WAKE_MSG: &str = "no wake must happen";
/// Assertion message for a peer that must be woken exactly once.
const WAKE_ONE_MSG: &str = "the peer must be woken exactly once";
/// Assertion message for a waker that must be cloned exactly once.
const CLONE_ONE_MSG: &str = "the waker must be cloned exactly once";
/// Assertion message for a value tag that must match the send order.
const TAG_MSG: &str = "the value tag must match the send order";
/// Assertion message for a buffered length that must match.
const LEN_MSG: &str = "the buffered length must match";
/// Assertion message for a capacity that must match.
const CAP_MSG: &str = "the buffer capacity must match";
/// Assertion message for the requested capacity.
const MAX_CAP_MSG: &str = "the requested capacity must match";
/// Assertion message for a receiver that a hook must have taken.
const SLOT_MSG: &str = "the slot must hold the receiver";
/// Assertion message for a handle that a hook must have consumed.
const CONSUMED_MSG: &str = "the hook must consume the handle";
/// Assertion message for a batch that must respect its limit.
const LIMIT_MSG: &str = "the batch must respect its limit";

/// Panics with `msg` when `cond` is false.
fn ensure(cond: bool, msg: &str) {
  assert!(cond, "{msg}");
}

/// Returns the value of a ready poll.
fn take_ready<T>(poll: Poll<T>) -> Option<T> {
  if let Poll::Ready(val) = poll {
    Some(val)
  } else {
    None
  }
}

// ---------------------------------------------------------------------------
// Tracked value
// ---------------------------------------------------------------------------

/// Counters shared by a probe value and the test that watches it.
#[derive(Debug)]
struct Shared {
  /// Values currently alive.
  live: Cell<usize>,
  /// Values dropped so far.
  drop_cnt: Cell<usize>,
}

impl Shared {
  /// Creates zeroed counters.
  fn new() -> Rc<Self> {
    Rc::new(Self {
      live: Cell::new(0),
      drop_cnt: Cell::new(0),
    })
  }
}

/// Value whose drop is counted, so a leak or a double drop fails the test.
#[derive(Debug)]
struct DropProbe {
  /// Counters this value reports to.
  shared: Rc<Shared>,
  /// Position of this value in the expected send order.
  tag: usize,
}

impl DropProbe {
  /// Creates one live value and counts it.
  fn new(shared: &Rc<Shared>, tag: usize) -> Self {
    shared.live.set(shared.live.get() + 1);
    Self {
      shared: Rc::clone(shared),
      tag,
    }
  }
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.shared.live.set(self.shared.live.get() - 1);
    self.shared.drop_cnt.set(self.shared.drop_cnt.get() + 1);
  }
}

/// Value that re-enters the channel from its own destructor.
///
/// Every probe holds a sender clone, so reading the channel inside `drop`
/// would panic if the receiver still borrowed the buffer while dropping its
/// leftover values.
#[derive(Debug)]
struct ReenterProbe {
  /// Counters this value reports to.
  shared: Rc<Shared>,
  /// Sender clone used to query the channel from `drop`.
  tx: Sender<ReenterProbe>,
}

impl ReenterProbe {
  /// Creates one live value and counts it.
  fn new(shared: &Rc<Shared>, tx: Sender<ReenterProbe>) -> Self {
    shared.live.set(shared.live.get() + 1);
    Self {
      shared: Rc::clone(shared),
      tx,
    }
  }
}

impl Drop for ReenterProbe {
  fn drop(&mut self) {
    self.shared.live.set(self.shared.live.get() - 1);
    self.shared.drop_cnt.set(self.shared.drop_cnt.get() + 1);
    // The buffer borrow must already be released when a value drops.
    ensure(self.tx.is_empty(), LEN_MSG);
    let _ = self.tx.capacity();
  }
}

/// Panics from a probe destructor, to exercise cleanup under unwind.
#[cfg(panic = "unwind")]
unsafe fn panic_drop(_arg: *const ()) {
  panic!("{PROBE_DROP_PANIC_MSG}");
}

// ---------------------------------------------------------------------------
// Re-entrant hook payloads
// ---------------------------------------------------------------------------

/// Context for a hook that sends one value through a stored sender.
struct SendCtx {
  /// Sender the hook consumes.
  tx: Cell<Option<Sender<DropProbe>>>,
  /// Counters the sent value reports to.
  shared: Rc<Shared>,
  /// Tag of the sent value.
  tag: usize,
}

/// Sends a fresh probe through the sender stored behind `arg`.
///
/// # Safety
///
/// `arg` must point to a live `SendCtx` that outlives the probe waker, and the
/// hook must run outside any borrow of its slot.
unsafe fn send_probe(arg: *const ()) {
  // SAFETY: the caller upholds the context contract above.
  let ctx = unsafe { &*arg.cast::<SendCtx>() };
  let Some(tx) = ctx.tx.take() else {
    return;
  };
  ensure(
    tx.try_send(DropProbe::new(&ctx.shared, ctx.tag)).is_ok(),
    SEND_MSG,
  );
}

/// Future that releases the reserved sender slot when dropped.
type ProbeFut<'a> = Pin<Box<SendFut<'a, DropProbe>>>;

/// Context for a hook that cancels a granted sender.
struct CancelCtx<'a> {
  /// Future the hook drops to release its reserved slot.
  fut: Cell<Option<ProbeFut<'a>>>,
}

/// Cancels the granted sender stored behind `arg`, releasing its slot.
///
/// # Safety
///
/// `arg` must point to a live `CancelCtx` that outlives the probe waker, and the
/// hook must run outside any borrow of its slot.
unsafe fn cancel_send(arg: *const ()) {
  // SAFETY: the caller upholds the context contract above.
  let ctx = unsafe { &*arg.cast::<CancelCtx<'_>>() };
  drop(ctx.fut.take());
}

/// Context for a hook that drains one value through a stored receiver.
struct RxCtx {
  /// Receiver the hook borrows for the duration of the call.
  rx: Cell<Option<Receiver<DropProbe>>>,
}

/// Pops one value through the receiver stored behind `arg`.
///
/// # Safety
///
/// `arg` must point to a live `RxCtx` that outlives the probe waker, and the
/// hook must run while the receiver is not borrowed by the polling future.
unsafe fn drain_rx(arg: *const ()) {
  // SAFETY: the caller upholds the context contract above.
  let ctx = unsafe { &*arg.cast::<RxCtx>() };
  let Some(mut rx) = ctx.rx.take() else {
    return;
  };
  let val = rx.try_recv().expect(RECV_MSG);
  drop(val);
  ctx.rx.set(Some(rx));
}

// ---------------------------------------------------------------------------
// Lazy growth and capacity
// ---------------------------------------------------------------------------

#[test]
fn lazy_growth_and_capacity() {
  let (tx, mut rx) = channel::<usize>(4);
  ensure(tx.capacity() == 0, CAP_MSG);
  ensure(rx.capacity() == 0, CAP_MSG);
  ensure(tx.max_capacity() == 4, MAX_CAP_MSG);
  ensure(rx.max_capacity() == 4, MAX_CAP_MSG);
  ensure(tx.is_empty(), EMPTY_MSG);

  for tag in 0..4 {
    tx.try_send(tag).expect(SEND_MSG);
  }
  ensure(tx.capacity() == 4, CAP_MSG);
  ensure(tx.len() == 4, LEN_MSG);
  ensure(rx.len() == 4, LEN_MSG);
  ensure(
    matches!(tx.try_send(4), Err(TrySendError::Full(4))),
    FULL_MSG,
  );

  for tag in 0..4 {
    ensure(rx.try_recv().expect(RECV_MSG) == tag, TAG_MSG);
  }
  ensure(matches!(rx.try_recv(), Err(TryRecvError::Empty)), EMPTY_MSG);

  // A larger channel grows in powers of two and never past its request.
  let (tx, mut rx) = channel::<usize>(256);
  for tag in 0..256 {
    tx.try_send(tag).expect(SEND_MSG);
  }
  ensure(tx.capacity() >= 128, CAP_MSG);
  ensure(tx.capacity() <= 256, CAP_MSG);
  for tag in 0..256 {
    ensure(rx.try_recv().expect(RECV_MSG) == tag, TAG_MSG);
  }
}

// ---------------------------------------------------------------------------
// Backpressure and FIFO wakeup
// ---------------------------------------------------------------------------

#[test]
fn backpressure_fifo() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(2);
  tx.try_send(DropProbe::new(&shared, 100)).expect(SEND_MSG);
  tx.try_send(DropProbe::new(&shared, 101)).expect(SEND_MSG);

  let mut fut_li = Vec::new();
  let mut waker_li = Vec::new();
  let mut probe_li = Vec::new();
  for tag in 0..4 {
    let (waker, probe) = probe_waker();
    fut_li.push(Box::pin(tx.send(DropProbe::new(&shared, tag))));
    waker_li.push(waker);
    probe_li.push(probe);
  }
  for (fut, waker) in fut_li.iter_mut().zip(&waker_li) {
    ensure(
      matches!(poll_once(fut.as_mut(), waker), Poll::Pending),
      PENDING_MSG,
    );
  }
  ensure(shared.live.get() == 6, LIVE_MSG);
  ensure(shared.drop_cnt.get() == 0, NO_DROP_MSG);

  let first = rx.try_recv().expect(RECV_MSG);
  ensure(first.tag == 100, TAG_MSG);
  ensure(probe_li[0].wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(probe_li[1].wake_cnt.get() == 0, NO_WAKE_MSG);
  drop(first);

  let second = rx.try_recv().expect(RECV_MSG);
  ensure(second.tag == 101, TAG_MSG);
  ensure(probe_li[1].wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(probe_li[2].wake_cnt.get() == 0, NO_WAKE_MSG);
  drop(second);

  // Each polled grant pushes the value that frees the next sender.
  ensure(
    matches!(
      poll_once(fut_li[0].as_mut(), &waker_li[0]),
      Poll::Ready(Ok(()))
    ),
    READY_MSG,
  );
  let third = rx.try_recv().expect(RECV_MSG);
  ensure(third.tag == 0, TAG_MSG);
  ensure(probe_li[2].wake_cnt.get() == 1, WAKE_ONE_MSG);
  drop(third);

  ensure(
    matches!(
      poll_once(fut_li[1].as_mut(), &waker_li[1]),
      Poll::Ready(Ok(()))
    ),
    READY_MSG,
  );
  let fourth = rx.try_recv().expect(RECV_MSG);
  ensure(fourth.tag == 1, TAG_MSG);
  ensure(probe_li[3].wake_cnt.get() == 1, WAKE_ONE_MSG);
  drop(fourth);

  for (fut, waker) in fut_li.iter_mut().skip(2).zip(waker_li.iter().skip(2)) {
    ensure(
      matches!(poll_once(fut.as_mut(), waker), Poll::Ready(Ok(()))),
      READY_MSG,
    );
  }
  let fifth = rx.try_recv().expect(RECV_MSG);
  ensure(fifth.tag == 2, TAG_MSG);
  drop(fifth);
  let sixth = rx.try_recv().expect(RECV_MSG);
  ensure(sixth.tag == 3, TAG_MSG);
  drop(sixth);

  ensure(matches!(rx.try_recv(), Err(TryRecvError::Empty)), EMPTY_MSG);
  ensure(shared.drop_cnt.get() == 6, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

// ---------------------------------------------------------------------------
// Cancelling a sender future
// ---------------------------------------------------------------------------

#[test]
fn cancel_queued_sender() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(1);
  tx.try_send(DropProbe::new(&shared, 0)).expect(SEND_MSG);

  let (waker_a, probe_a) = probe_waker();
  let (waker_b, probe_b) = probe_waker();
  let mut fut_a = Box::pin(tx.send(DropProbe::new(&shared, 1)));
  let mut fut_b = pin!(tx.send(DropProbe::new(&shared, 2)));
  ensure(
    matches!(poll_once(fut_a.as_mut(), &waker_a), Poll::Pending),
    PENDING_MSG,
  );
  ensure(
    matches!(poll_once(fut_b.as_mut(), &waker_b), Poll::Pending),
    PENDING_MSG,
  );
  ensure(probe_a.wake_cnt.get() == 0, NO_WAKE_MSG);

  drop(fut_a);
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(probe_b.wake_cnt.get() == 0, NO_WAKE_MSG);

  // Draining the buffered value hands the slot to the surviving sender.
  let val = rx.try_recv().expect(RECV_MSG);
  ensure(val.tag == 0, TAG_MSG);
  ensure(probe_b.wake_cnt.get() == 1, WAKE_ONE_MSG);
  drop(val);

  ensure(
    matches!(poll_once(fut_b.as_mut(), &waker_b), Poll::Ready(Ok(()))),
    READY_MSG,
  );
  let val = rx.try_recv().expect(RECV_MSG);
  ensure(val.tag == 2, TAG_MSG);
  drop(val);
  ensure(matches!(rx.try_recv(), Err(TryRecvError::Empty)), EMPTY_MSG);
  ensure(shared.drop_cnt.get() == 3, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

#[test]
fn cancel_granted_sender_relays_slot() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(1);
  tx.try_send(DropProbe::new(&shared, 10)).expect(SEND_MSG);

  let (waker_a, probe_a) = probe_waker();
  let (waker_b, probe_b) = probe_waker();
  let mut fut_a = Box::pin(tx.send(DropProbe::new(&shared, 11)));
  let mut fut_b = pin!(tx.send(DropProbe::new(&shared, 12)));
  ensure(
    matches!(poll_once(fut_a.as_mut(), &waker_a), Poll::Pending),
    PENDING_MSG,
  );
  ensure(
    matches!(poll_once(fut_b.as_mut(), &waker_b), Poll::Pending),
    PENDING_MSG,
  );

  // Freeing the slot grants the front sender, which now holds the baton.
  let val = rx.try_recv().expect(RECV_MSG);
  ensure(val.tag == 10, TAG_MSG);
  ensure(probe_a.wake_cnt.get() == 1, WAKE_ONE_MSG);
  drop(val);

  // Cancelling a granted sender must relay the baton, never lose the slot.
  drop(fut_a);
  ensure(probe_b.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(shared.drop_cnt.get() == 2, DROP_ONCE_MSG);

  ensure(
    matches!(poll_once(fut_b.as_mut(), &waker_b), Poll::Ready(Ok(()))),
    READY_MSG,
  );
  let val = rx.try_recv().expect(RECV_MSG);
  ensure(val.tag == 12, TAG_MSG);
  drop(val);
  ensure(matches!(rx.try_recv(), Err(TryRecvError::Empty)), EMPTY_MSG);
  ensure(shared.drop_cnt.get() == 3, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

// ---------------------------------------------------------------------------
// Batch drain
// ---------------------------------------------------------------------------

#[test]
fn recv_many_limit_and_partial() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(8);
  for tag in 0..3 {
    tx.try_send(DropProbe::new(&shared, tag)).expect(SEND_MSG);
  }
  let (waker, probe) = probe_waker();
  let mut out = Vec::new();
  let mut fut = rx.recv_many(&mut out, 0);
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &waker), Poll::Ready(0)),
    LIMIT_MSG,
  );
  drop(fut);
  ensure(out.is_empty(), EMPTY_MSG);
  ensure(rx.len() == 3, LEN_MSG);

  let mut fut = rx.recv_many(&mut out, 2);
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &waker), Poll::Ready(2)),
    LIMIT_MSG,
  );
  drop(fut);
  ensure(out.len() == 2, LEN_MSG);
  ensure(out[0].tag == 0 && out[1].tag == 1, TAG_MSG);

  let mut fut = rx.recv_many(&mut out, 5);
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &waker), Poll::Ready(1)),
    LIMIT_MSG,
  );
  drop(fut);
  ensure(out.len() == 3, LEN_MSG);
  ensure(out[2].tag == 2, TAG_MSG);
  ensure(probe.wake_cnt.get() == 0, NO_WAKE_MSG);

  out.clear();
  ensure(shared.drop_cnt.get() == 3, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

#[test]
fn recv_many_wakes_send_li() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(4);
  for tag in 10..14 {
    tx.try_send(DropProbe::new(&shared, tag)).expect(SEND_MSG);
  }
  let mut fut_li = Vec::new();
  let mut waker_li = Vec::new();
  let mut probe_li = Vec::new();
  for tag in 0..4 {
    let (waker, probe) = probe_waker();
    fut_li.push(Box::pin(tx.send(DropProbe::new(&shared, tag))));
    waker_li.push(waker);
    probe_li.push(probe);
  }
  for (fut, waker) in fut_li.iter_mut().zip(&waker_li) {
    ensure(
      matches!(poll_once(fut.as_mut(), waker), Poll::Pending),
      PENDING_MSG,
    );
  }

  let (waker, _) = probe_waker();
  let mut out = Vec::new();
  let mut fut = rx.recv_many(&mut out, 4);
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &waker), Poll::Ready(4)),
    LIMIT_MSG,
  );
  drop(fut);
  ensure(out.len() == 4, LEN_MSG);
  for (probe, index) in probe_li.iter().zip(0..4) {
    ensure(probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
    ensure(out[index].tag == index + 10, TAG_MSG);
  }
  out.clear();

  for (fut, waker) in fut_li.iter_mut().zip(&waker_li) {
    ensure(
      matches!(poll_once(fut.as_mut(), waker), Poll::Ready(Ok(()))),
      READY_MSG,
    );
  }
  let mut fut = rx.recv_many(&mut out, 4);
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &waker), Poll::Ready(4)),
    LIMIT_MSG,
  );
  drop(fut);
  for (index, val) in out.iter().enumerate() {
    ensure(val.tag == index, TAG_MSG);
  }
  out.clear();
  ensure(shared.drop_cnt.get() == 8, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

#[test]
fn recv_many_after_close_drains() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(4);
  for tag in 0..2 {
    tx.try_send(DropProbe::new(&shared, tag)).expect(SEND_MSG);
  }
  rx.close();
  let (waker, _) = probe_waker();
  let mut out = Vec::new();
  let mut fut = rx.recv_many(&mut out, 4);
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &waker), Poll::Ready(2)),
    LIMIT_MSG,
  );
  drop(fut);
  ensure(out.len() == 2, LEN_MSG);
  out.clear();

  let mut fut = rx.recv_many(&mut out, 4);
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &waker), Poll::Ready(0)),
    LIMIT_MSG,
  );
  drop(fut);
  let mut fut = rx.recv();
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &waker), Poll::Ready(None)),
    CLOSED_MSG,
  );
  drop(fut);
  ensure(shared.drop_cnt.get() == 2, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

// ---------------------------------------------------------------------------
// Close and drop cleanup
// ---------------------------------------------------------------------------

#[test]
fn close_wakes_blocked_send_li() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(2);
  tx.try_send(DropProbe::new(&shared, 0)).expect(SEND_MSG);
  tx.try_send(DropProbe::new(&shared, 1)).expect(SEND_MSG);

  let mut fut_li = Vec::new();
  let mut waker_li = Vec::new();
  let mut probe_li = Vec::new();
  for tag in 2..5 {
    let (waker, probe) = probe_waker();
    fut_li.push(Box::pin(tx.send(DropProbe::new(&shared, tag))));
    waker_li.push(waker);
    probe_li.push(probe);
  }
  for (fut, waker) in fut_li.iter_mut().zip(&waker_li) {
    ensure(
      matches!(poll_once(fut.as_mut(), waker), Poll::Pending),
      PENDING_MSG,
    );
  }

  rx.close();
  ensure(rx.is_closed(), CLOSED_MSG);
  ensure(tx.is_closed(), CLOSED_MSG);
  for probe in &probe_li {
    ensure(probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  }

  // Values buffered before the close stay readable, then the channel reports
  // closed instead of empty.
  let first = rx.try_recv().expect(RECV_MSG);
  ensure(first.tag == 0, TAG_MSG);
  drop(first);
  let second = rx.try_recv().expect(RECV_MSG);
  ensure(second.tag == 1, TAG_MSG);
  drop(second);
  ensure(
    matches!(rx.try_recv(), Err(TryRecvError::Closed)),
    CLOSED_MSG,
  );

  for (fut, waker) in fut_li.iter_mut().zip(&waker_li) {
    match poll_once(fut.as_mut(), waker) {
      Poll::Ready(Err(SendError(val))) => drop(val),
      _ => ensure(false, CLOSED_MSG),
    }
  }
  ensure(
    matches!(
      tx.try_send(DropProbe::new(&shared, 9)),
      Err(TrySendError::Closed(_))
    ),
    CLOSED_MSG,
  );
  let (waker, _) = probe_waker();
  let mut fut = pin!(tx.send(DropProbe::new(&shared, 9)));
  match poll_once(fut.as_mut(), &waker) {
    Poll::Ready(Err(SendError(val))) => drop(val),
    _ => ensure(false, CLOSED_MSG),
  }
  ensure(shared.drop_cnt.get() == 7, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

#[test]
fn receiver_drop_clears_buffer() {
  let shared = Shared::new();
  let (tx, rx) = channel::<DropProbe>(4);
  for tag in 0..3 {
    tx.try_send(DropProbe::new(&shared, tag)).expect(SEND_MSG);
  }
  ensure(shared.live.get() == 3, LIVE_MSG);
  drop(rx);
  ensure(shared.drop_cnt.get() == 3, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
  ensure(tx.is_closed(), CLOSED_MSG);
}

#[test]
fn receiver_drop_is_reentrant() {
  let shared = Shared::new();
  let (tx, rx) = channel::<ReenterProbe>(4);
  for _ in 0..2 {
    tx.try_send(ReenterProbe::new(&shared, tx.clone()))
      .expect(SEND_MSG);
  }
  ensure(shared.live.get() == 2, LIVE_MSG);
  // Each value queries the channel from its destructor, so a buffer borrow
  // still held by `Receiver::drop` would panic here.
  drop(rx);
  ensure(shared.drop_cnt.get() == 2, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

// ---------------------------------------------------------------------------
// Last sender drop wakes the receiver
// ---------------------------------------------------------------------------

#[test]
fn last_sender_wakes_recv() {
  let (tx, mut rx) = channel::<DropProbe>(4);
  let tx_clone = tx.clone();
  let (waker, probe) = probe_waker();
  let mut fut = rx.recv();
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &waker), Poll::Pending),
    PENDING_MSG,
  );
  // The waker stays registered in the channel after the future is dropped.
  drop(fut);
  drop(tx_clone);
  ensure(probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  ensure(!rx.is_closed(), CLOSED_MSG);
  drop(tx);
  ensure(probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(rx.is_closed(), CLOSED_MSG);
  let mut fut = rx.recv();
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &waker), Poll::Ready(None)),
    CLOSED_MSG,
  );
  drop(fut);
}

#[test]
fn last_sender_wakes_recv_many() {
  let (tx, mut rx) = channel::<DropProbe>(4);
  let tx_clone = tx.clone();
  let (waker, probe) = probe_waker();
  let mut out = Vec::new();
  let mut fut = rx.recv_many(&mut out, 2);
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &waker), Poll::Pending),
    PENDING_MSG,
  );
  drop(tx_clone);
  ensure(probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  drop(tx);
  ensure(probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &waker), Poll::Ready(0)),
    CLOSED_MSG,
  );
  drop(fut);
  ensure(out.is_empty(), EMPTY_MSG);
}

// ---------------------------------------------------------------------------
// Capacity auto-shrink
// ---------------------------------------------------------------------------

#[test]
fn capacity_auto_shrink() {
  let (tx, mut rx) = channel::<usize>(256);
  for tag in 0..256 {
    tx.try_send(tag).expect(SEND_MSG);
  }
  ensure(rx.capacity() == 256, CAP_MSG);

  // Drain down to a quarter occupancy and keep popping there.
  for tag in 0..224 {
    ensure(rx.try_recv().expect(RECV_MSG) == tag, TAG_MSG);
  }
  ensure(rx.len() == 32, LEN_MSG);
  for tag in 0..128 {
    tx.try_send(tag).expect(SEND_MSG);
    let _ = rx.try_recv().expect(RECV_MSG);
  }
  ensure(rx.capacity() <= 128, CAP_MSG);

  // Drain to an eighth occupancy, then shrink twice more towards the floor.
  for _ in 0..16 {
    let _ = rx.try_recv().expect(RECV_MSG);
  }
  ensure(rx.len() == 16, LEN_MSG);
  for tag in 0..128 {
    tx.try_send(tag).expect(SEND_MSG);
    let _ = rx.try_recv().expect(RECV_MSG);
  }
  ensure(rx.capacity() == 32, CAP_MSG);
}

// ---------------------------------------------------------------------------
// Re-entrant waker hooks around refresh
// ---------------------------------------------------------------------------

#[test]
fn send_refresh_clone_hook() {
  let shared = Shared::new();
  let (tx, rx) = channel::<DropProbe>(1);
  tx.try_send(DropProbe::new(&shared, 0)).expect(SEND_MSG);
  let (old_waker, old_probe) = probe_waker();
  let (new_waker, new_probe) = probe_waker();
  let mut fut = pin!(tx.send(DropProbe::new(&shared, 1)));
  ensure(
    matches!(poll_once(fut.as_mut(), &old_waker), Poll::Pending),
    PENDING_MSG,
  );
  let ctx = RxCtx {
    rx: Cell::new(Some(rx)),
  };
  new_probe.clone_hook.set(Some(drain_rx));
  new_probe.arg.set(ptr::from_ref(&ctx).cast());
  ensure(
    matches!(poll_once(fut.as_mut(), &new_waker), Poll::Ready(Ok(()))),
    READY_MSG,
  );
  ensure(new_probe.clone_cnt.get() == 1, CLONE_ONE_MSG);
  // Draining the buffer granted this sender and woke the stored old waker.
  ensure(old_probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(new_probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  let mut rx = ctx.rx.take().expect(SLOT_MSG);
  let val = rx.try_recv().expect(RECV_MSG);
  ensure(val.tag == 1, TAG_MSG);
  drop(val);
  ensure(shared.drop_cnt.get() == 2, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

#[test]
fn send_refresh_drop_hook() {
  let shared = Shared::new();
  let (tx, rx) = channel::<DropProbe>(1);
  tx.try_send(DropProbe::new(&shared, 0)).expect(SEND_MSG);
  let (old_waker, old_probe) = probe_waker();
  let (new_waker, new_probe) = probe_waker();
  let mut fut = pin!(tx.send(DropProbe::new(&shared, 1)));
  ensure(
    matches!(poll_once(fut.as_mut(), &old_waker), Poll::Pending),
    PENDING_MSG,
  );
  let ctx = RxCtx {
    rx: Cell::new(Some(rx)),
  };
  old_probe.drop_hook.set(Some(drain_rx));
  old_probe.arg.set(ptr::from_ref(&ctx).cast());
  ensure(
    matches!(poll_once(fut.as_mut(), &new_waker), Poll::Ready(Ok(()))),
    READY_MSG,
  );
  // The refresh stored the new waker, so draining the buffer wakes it.
  ensure(new_probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  // The waker outlives the context, so disarm the hook before it drops.
  old_probe.drop_hook.set(None);
  let mut rx = ctx.rx.take().expect(SLOT_MSG);
  let val = rx.try_recv().expect(RECV_MSG);
  ensure(val.tag == 1, TAG_MSG);
  drop(val);
  ensure(shared.drop_cnt.get() == 2, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

#[test]
fn recv_refresh_clone_hook() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(4);
  let (old_waker, old_probe) = probe_waker();
  let (new_waker, new_probe) = probe_waker();
  let mut fut = rx.recv();
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &old_waker), Poll::Pending),
    PENDING_MSG,
  );
  let ctx = SendCtx {
    tx: Cell::new(Some(tx)),
    shared: Rc::clone(&shared),
    tag: 7,
  };
  new_probe.clone_hook.set(Some(send_probe));
  new_probe.arg.set(ptr::from_ref(&ctx).cast());
  let val = take_ready(poll_once(Pin::new(&mut fut), &new_waker))
    .flatten()
    .expect(RECV_MSG);
  ensure(val.tag == 7, TAG_MSG);
  ensure(new_probe.clone_cnt.get() == 1, CLONE_ONE_MSG);
  // The clone hook sent while the old waker was still stored, so the send
  // consumed and woke that clone.
  ensure(old_probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(ctx.tx.take().is_none(), CONSUMED_MSG);
  drop(val);
  drop(fut);
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

#[test]
fn recv_refresh_drop_hook() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(4);
  let (old_waker, old_probe) = probe_waker();
  let (new_waker, new_probe) = probe_waker();
  let mut fut = rx.recv();
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &old_waker), Poll::Pending),
    PENDING_MSG,
  );
  let ctx = SendCtx {
    tx: Cell::new(Some(tx)),
    shared: Rc::clone(&shared),
    tag: 8,
  };
  old_probe.drop_hook.set(Some(send_probe));
  old_probe.arg.set(ptr::from_ref(&ctx).cast());
  let val = take_ready(poll_once(Pin::new(&mut fut), &new_waker))
    .flatten()
    .expect(RECV_MSG);
  ensure(val.tag == 8, TAG_MSG);
  // The refresh stored the new waker before the old one dropped, so the send
  // woke that new clone.
  ensure(new_probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(ctx.tx.take().is_none(), CONSUMED_MSG);
  old_probe.drop_hook.set(None);
  drop(val);
  drop(fut);
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

#[test]
fn recv_many_refresh_clone_hook() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(4);
  let (old_waker, old_probe) = probe_waker();
  let (new_waker, new_probe) = probe_waker();
  let mut out = Vec::new();
  let mut fut = rx.recv_many(&mut out, 2);
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &old_waker), Poll::Pending),
    PENDING_MSG,
  );
  let ctx = SendCtx {
    tx: Cell::new(Some(tx)),
    shared: Rc::clone(&shared),
    tag: 9,
  };
  new_probe.clone_hook.set(Some(send_probe));
  new_probe.arg.set(ptr::from_ref(&ctx).cast());
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &new_waker), Poll::Ready(1)),
    LIMIT_MSG,
  );
  // The clone hook sent while the old waker was still stored, so the send
  // consumed and woke that clone.
  ensure(old_probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(new_probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  ensure(ctx.tx.take().is_none(), CONSUMED_MSG);
  drop(fut);
  ensure(out.len() == 1 && out[0].tag == 9, TAG_MSG);
  out.clear();
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

#[test]
fn recv_many_refresh_drop_hook() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(4);
  let (old_waker, old_probe) = probe_waker();
  let (new_waker, new_probe) = probe_waker();
  let mut out = Vec::new();
  let mut fut = rx.recv_many(&mut out, 2);
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &old_waker), Poll::Pending),
    PENDING_MSG,
  );
  let ctx = SendCtx {
    tx: Cell::new(Some(tx)),
    shared: Rc::clone(&shared),
    tag: 9,
  };
  old_probe.drop_hook.set(Some(send_probe));
  old_probe.arg.set(ptr::from_ref(&ctx).cast());
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &new_waker), Poll::Ready(1)),
    LIMIT_MSG,
  );
  ensure(new_probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(ctx.tx.take().is_none(), CONSUMED_MSG);
  old_probe.drop_hook.set(None);
  drop(fut);
  ensure(out.len() == 1 && out[0].tag == 9, TAG_MSG);
  out.clear();
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

#[test]
fn recv_ready_clears_stale_waker() {
  // The refresh hook sends while the old waker is still stored, so the send
  // wakes that clone and the refresh then stores the new one. Completion must
  // clear the stored clone, or a later send and the last sender drop would wake
  // a task that already received its value.
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(4);
  let (old_waker, old_probe) = probe_waker();
  let (new_waker, new_probe) = probe_waker();
  let mut fut = rx.recv();
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &old_waker), Poll::Pending),
    PENDING_MSG,
  );
  let ctx = SendCtx {
    tx: Cell::new(Some(tx.clone())),
    shared: Rc::clone(&shared),
    tag: 7,
  };
  new_probe.clone_hook.set(Some(send_probe));
  new_probe.arg.set(ptr::from_ref(&ctx).cast());
  let val = take_ready(poll_once(Pin::new(&mut fut), &new_waker))
    .flatten()
    .expect(RECV_MSG);
  ensure(val.tag == 7, TAG_MSG);
  ensure(old_probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(new_probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  ensure(ctx.tx.take().is_none(), CONSUMED_MSG);
  drop(val);
  drop(fut);

  // Neither a later send nor the last sender drop may wake the cleared waker.
  tx.try_send(DropProbe::new(&shared, 8)).expect(SEND_MSG);
  ensure(new_probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  drop(tx);
  ensure(new_probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  ensure(old_probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  let val = rx.try_recv().expect(RECV_MSG);
  ensure(val.tag == 8, TAG_MSG);
  drop(val);
  ensure(shared.drop_cnt.get() == 2, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);

  // A batch receive must clear the refreshed waker the same way.
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(4);
  let (old_waker, old_probe) = probe_waker();
  let (new_waker, new_probe) = probe_waker();
  let mut out = Vec::new();
  let mut fut = rx.recv_many(&mut out, 2);
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &old_waker), Poll::Pending),
    PENDING_MSG,
  );
  let ctx = SendCtx {
    tx: Cell::new(Some(tx.clone())),
    shared: Rc::clone(&shared),
    tag: 9,
  };
  new_probe.clone_hook.set(Some(send_probe));
  new_probe.arg.set(ptr::from_ref(&ctx).cast());
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &new_waker), Poll::Ready(1)),
    LIMIT_MSG,
  );
  ensure(old_probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(new_probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  ensure(ctx.tx.take().is_none(), CONSUMED_MSG);
  drop(fut);

  tx.try_send(DropProbe::new(&shared, 10)).expect(SEND_MSG);
  ensure(new_probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  drop(tx);
  ensure(new_probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  ensure(old_probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(out.len() == 1 && out[0].tag == 9, TAG_MSG);
  out.clear();
  let val = rx.try_recv().expect(RECV_MSG);
  ensure(val.tag == 10, TAG_MSG);
  drop(val);
  ensure(shared.drop_cnt.get() == 2, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

// ---------------------------------------------------------------------------
// Unwind safety
// ---------------------------------------------------------------------------

#[cfg(panic = "unwind")]
#[test]
fn wake_panic_on_send_keeps_value() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(4);
  let (waker, probe) = probe_waker();
  let mut fut = rx.recv();
  ensure(
    matches!(poll_once(Pin::new(&mut fut), &waker), Poll::Pending),
    PENDING_MSG,
  );
  probe.panic_on_wake.set(true);
  let result = catch_unwind(AssertUnwindSafe(|| tx.try_send(DropProbe::new(&shared, 3))));
  ensure(result.is_err(), EXPECT_PANIC_MSG);
  drop(fut);
  // The value was buffered before the wake, so the panic cannot lose it.
  ensure(rx.len() == 1, LEN_MSG);
  let val = rx.try_recv().expect(RECV_MSG);
  ensure(val.tag == 3, TAG_MSG);
  drop(val);
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

#[cfg(panic = "unwind")]
#[test]
fn close_wake_panic_is_resumable() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(1);
  tx.try_send(DropProbe::new(&shared, 0)).expect(SEND_MSG);
  let mut fut_li = Vec::new();
  let mut waker_li = Vec::new();
  let mut probe_li = Vec::new();
  for tag in 1..4 {
    let (waker, probe) = probe_waker();
    fut_li.push(Box::pin(tx.send(DropProbe::new(&shared, tag))));
    waker_li.push(waker);
    probe_li.push(probe);
  }
  for (fut, waker) in fut_li.iter_mut().zip(&waker_li) {
    ensure(
      matches!(poll_once(fut.as_mut(), waker), Poll::Pending),
      PENDING_MSG,
    );
  }
  probe_li[0].panic_on_wake.set(true);
  let result = catch_unwind(AssertUnwindSafe(|| rx.close()));
  ensure(result.is_err(), EXPECT_PANIC_MSG);
  // A later close resumes the drain, so no sender is stranded.
  rx.close();
  ensure(rx.is_closed(), CLOSED_MSG);
  for (fut, waker) in fut_li.iter_mut().zip(&waker_li) {
    match poll_once(fut.as_mut(), waker) {
      Poll::Ready(Err(SendError(val))) => drop(val),
      _ => ensure(false, CLOSED_MSG),
    }
  }
  let val = rx.try_recv().expect(RECV_MSG);
  ensure(val.tag == 0, TAG_MSG);
  drop(val);
  ensure(shared.drop_cnt.get() == 4, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

#[cfg(panic = "unwind")]
#[test]
fn wake_rx_survives_sender_waker_drop_panic() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(1);
  tx.try_send(DropProbe::new(&shared, 0)).expect(SEND_MSG);

  // Queue a sender on the full channel, then drain it to grant the baton.
  let (a_waker, _a_probe) = probe_waker();
  let mut fut_a = Box::pin(tx.send(DropProbe::new(&shared, 1)));
  ensure(
    matches!(poll_once(fut_a.as_mut(), &a_waker), Poll::Pending),
    PENDING_MSG,
  );
  let taken = rx.try_recv().expect(RECV_MSG);
  ensure(taken.tag == 0, TAG_MSG);
  drop(taken);

  // The buffer is empty but the granted sender holds the only slot, so a
  // receive waits and stores its waker.
  let (rx_waker, rx_probe) = probe_waker();
  let mut recv_fut = rx.recv();
  ensure(
    matches!(poll_once(Pin::new(&mut recv_fut), &rx_waker), Poll::Pending),
    PENDING_MSG,
  );

  // Polling a second sender clones its waker, and the clone hook cancels the
  // granted sender so the re-check finds a free slot.
  let cancel = CancelCtx {
    fut: Cell::new(Some(fut_a)),
  };
  let (send_waker, send_probe) = probe_waker();
  send_probe.clone_hook.set(Some(cancel_send));
  send_probe.arg.set(ptr::from_ref(&cancel).cast());
  let mut fut_b = pin!(tx.send(DropProbe::new(&shared, 2)));

  // The redundant clone now panics when it drops.
  send_probe.drop_hook.set(Some(panic_drop));
  let polled = catch_unwind(AssertUnwindSafe(|| poll_once(fut_b.as_mut(), &send_waker)));
  ensure(polled.is_err(), EXPECT_PANIC_MSG);

  // The receiver was woken before the panicking waker dropped, and the value
  // reached the buffer exactly once.
  ensure(rx_probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  send_probe.drop_hook.set(None);
  drop(recv_fut);
  ensure(rx.len() == 1, LEN_MSG);
  let val = rx.try_recv().expect(RECV_MSG);
  ensure(val.tag == 2, TAG_MSG);
  drop(val);
  ensure(shared.drop_cnt.get() == 3, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

#[cfg(panic = "unwind")]
#[test]
fn recv_wake_panic_drops_popped_value() {
  let shared = Shared::new();
  let (tx, mut rx) = channel::<DropProbe>(2);
  tx.try_send(DropProbe::new(&shared, 10)).expect(SEND_MSG);
  tx.try_send(DropProbe::new(&shared, 11)).expect(SEND_MSG);
  let (waker, probe) = probe_waker();
  let mut fut = pin!(tx.send(DropProbe::new(&shared, 12)));
  ensure(
    matches!(poll_once(fut.as_mut(), &waker), Poll::Pending),
    PENDING_MSG,
  );
  probe.panic_on_wake.set(true);
  let result = catch_unwind(AssertUnwindSafe(|| {
    let _ = rx.try_recv();
  }));
  ensure(result.is_err(), EXPECT_PANIC_MSG);
  // The popped value stayed on the stack frame, so the unwind dropped it once.
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  probe.panic_on_wake.set(false);
  ensure(
    matches!(poll_once(fut.as_mut(), &waker), Poll::Ready(Ok(()))),
    READY_MSG,
  );
  let val = rx.try_recv().expect(RECV_MSG);
  ensure(val.tag == 11, TAG_MSG);
  drop(val);
  let val = rx.try_recv().expect(RECV_MSG);
  ensure(val.tag == 12, TAG_MSG);
  drop(val);
  ensure(shared.drop_cnt.get() == 3, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, LIVE_MSG);
}

#[test]
fn receiver_debug_reports_one_consistent_snapshot() {
  let (tx, rx) = channel::<u8>(4);
  tx.try_send(1).expect(SEND_MSG);
  tx.try_send(2).expect(SEND_MSG);
  let text = format!("{rx:?}");
  ensure(
    text.contains("len: 2"),
    "the debug output must report the length",
  );
  ensure(
    text.contains("cap: 4"),
    "the same snapshot must report the capacity",
  );
  drop(tx);
}
