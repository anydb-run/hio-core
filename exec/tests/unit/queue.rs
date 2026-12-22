//! Internal behavior of the hybrid ready queue: layout, ring cursors, overflow
//! chain and drop accounting. These tests build queues directly, which the
//! public API intentionally does not expose.

use std::{
  cell::{Cell, RefCell},
  future::{Future, ready},
  mem::size_of,
  pin::Pin,
  ptr::NonNull,
  rc::Rc,
  task::{Context, Poll},
};

use hio_trait::{DropReturn, DropTicket};

use super::*;
use crate::waker::WakeReturn;

/// Tasks used by the burst test; Miri needs a much smaller count.
#[cfg(miri)]
const BURST_TASK_CNT: usize = 1_000;
/// Tasks used by the burst test; Miri needs a much smaller count.
#[cfg(not(miri))]
const BURST_TASK_CNT: usize = 100_000;

/// Scheduler for tasks that never reschedule themselves.
#[derive(Clone)]
struct SoloSched {
  /// Producer handle of the ticket inbox used by remote wakers.
  ret: WakeReturn,
}

impl TaskSched for SoloSched {
  fn schedule_local(&self, _hdr: NonNull<TaskHdr>) {
    panic!("a self-driving burst task must never reschedule itself");
  }

  fn send_remote_ticket(&self, ticket: DropTicket) -> Result<(), DropTicket> {
    self.ret.send_ticket(ticket)
  }
}

/// Future that re-queues itself on every poll until `stop` is set.
struct SelfWakeFut {
  /// Number of polls that actually requested a wake.
  cnt: Rc<Cell<usize>>,
  /// Set by a sibling task to let this future finish.
  stop: Rc<Cell<bool>>,
}

impl Future for SelfWakeFut {
  type Output = ();

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
    if self.stop.get() {
      return Poll::Ready(());
    }
    self.cnt.set(self.cnt.get() + 1);
    cx.waker().wake_by_ref();
    Poll::Pending
  }
}

/// A self-waking task may retake the LIFO slot at most [`LIFO_STREAK_MAX`] times.
#[test]
fn lifo_streak_cap_three() {
  let ctx = CoreContext::new();
  let poll_cnt = Rc::new(Cell::new(0));
  let stop = Rc::new(Cell::new(false));
  let seen = Rc::new(Cell::new(0));

  {
    let _guard = ctx.enter();
    // The sibling is spawned first, so the self-waking task sits in the LIFO
    // slot and runs first.
    let seen_slot = Rc::clone(&seen);
    let stop_slot = Rc::clone(&stop);
    let poll_slot = Rc::clone(&poll_cnt);
    spawn_local(async move {
      seen_slot.set(poll_slot.get());
      stop_slot.set(true);
    })
    .detach();
    spawn_local(SelfWakeFut {
      cnt: Rc::clone(&poll_cnt),
      stop: Rc::clone(&stop),
    })
    .detach();
    ctx.drive_until_idle();
  }

  assert!(stop.get());
  assert_eq!(poll_cnt.get(), usize::from(LIFO_STREAK_MAX));
  assert_eq!(seen.get(), usize::from(LIFO_STREAK_MAX));
  assert!(!ctx.has_active());
}

/// Future that asserts it is polled in its enqueue order.
struct OrderFut {
  /// Position of this task in the burst.
  id: usize,
  /// Next id the queue must hand out.
  next: Rc<Cell<usize>>,
}

impl Future for OrderFut {
  type Output = ();

  fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
    assert_eq!(
      self.next.get(),
      self.id,
      "ring and overflow chain must stay in strict FIFO order"
    );
    self.next.set(self.id + 1);
    Poll::Ready(())
  }
}

/// Future that never completes and counts its own drop.
struct ProbeFut {
  /// Number of times this future was dropped.
  probe: Rc<Cell<usize>>,
}

impl Future for ProbeFut {
  type Output = ();

  fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
    Poll::Pending
  }
}

impl Drop for ProbeFut {
  fn drop(&mut self) {
    self.probe.set(self.probe.get() + 1);
  }
}

/// Releases nothing; the test only checks that a ticket arrived.
unsafe fn ignore_ticket(_ptr: NonNull<()>) {}

/// Scheduler that records one inbox ticket for every local schedule.
#[derive(Clone)]
struct CountSched {
  /// Producer handle of the ticket inbox used by remote wakers.
  ret: WakeReturn,
}

impl TaskSched for CountSched {
  fn schedule_local(&self, _hdr: NonNull<TaskHdr>) {
    // SAFETY: the callback ignores its argument, so the dangling pointer is
    // never dereferenced; the ticket only marks that a schedule happened.
    let ticket = unsafe { DropTicket::new(NonNull::dangling(), ignore_ticket) };
    let _ = self.ret.send_ticket(ticket);
  }

  fn send_remote_ticket(&self, ticket: DropTicket) -> Result<(), DropTicket> {
    self.ret.send_ticket(ticket)
  }
}

/// Releases one reference returned by a queue.
fn release_task(hdr: NonNull<TaskHdr>) {
  // SAFETY: the queue handed back exactly one reference to the caller.
  drop(unsafe { RawTask::from_raw(hdr) });
}

/// Pushes one FIFO entry whose reference the caller transfers.
fn push_fifo(queue: &mut ReadyQueue, hdr: NonNull<TaskHdr>) {
  // SAFETY: the caller transfers one unqueued reference and the task belongs to
  // this thread.
  unsafe { queue.push_fifo(hdr) };
}

/// Pushes one LIFO entry whose reference the caller transfers.
fn push_lifo(queue: &mut ReadyQueue, hdr: NonNull<TaskHdr>) {
  // SAFETY: the caller transfers one unqueued reference and the task belongs to
  // this thread.
  unsafe { queue.push_lifo(hdr) };
}

#[test]
fn ready_queue_layout_and_initial_state() {
  // 2 KB ring plus head, tail, streak, LIFO slot and overflow cursors.
  assert_eq!(size_of::<ReadyQueue>(), 2088);

  let queue = ReadyQueue::<L1_RING_CAP>::new();
  assert!(queue.is_empty());
  assert_eq!(queue.len(), 0);
  assert_eq!(queue.ring_len(), 0);
  assert_eq!(queue.overflow_len(), 0);
}

#[test]
fn burst_100k_zero_queue_alloc() {
  let sink = WakeDrainQueue::new();
  let sched = SoloSched {
    ret: sink.drop_return(),
  };
  let next = Rc::new(Cell::new(0));
  let ready = RefCell::new(ReadyQueue::<L1_RING_CAP>::new());

  for id in 0..BURST_TASK_CNT {
    let task = RawTask::new_detached(
      OrderFut {
        id,
        next: Rc::clone(&next),
      },
      sched.clone(),
    );
    // SAFETY: the handle owns one unqueued reference and the queue takes it.
    unsafe { ready.borrow_mut().push_fifo(task.into_raw()) };
  }

  {
    let queue = ready.borrow();
    assert_eq!(queue.ring_len(), L1_RING_CAP);
    assert_eq!(queue.overflow_len(), BURST_TASK_CNT - L1_RING_CAP);
    assert_eq!(queue.len(), BURST_TASK_CNT);
  }

  // Drive the full budget; the loop must drain every entry of ring and chain.
  let mut polled = 0;
  while polled < BURST_TASK_CNT {
    let Some(hdr) = ({ ready.borrow_mut().pop() }) else {
      break;
    };
    // SAFETY: the queue entry owns one reference and transfers it to the poll.
    unsafe { RawTask::from_raw(hdr) }.poll_once();
    polled += 1;
  }
  assert_eq!(polled, BURST_TASK_CNT);
  assert_eq!(next.get(), BURST_TASK_CNT);

  let queue = ready.borrow();
  assert!(queue.is_empty());
  assert_eq!(queue.ring_len(), 0);
  assert_eq!(queue.overflow_len(), 0);
}

#[test]
fn ring_u16_wraparound() {
  const TASK_CNT: usize = 200;
  const ROUND_CNT: usize = 350;
  let sink = WakeDrainQueue::new();
  let sched = SoloSched {
    ret: sink.drop_return(),
  };
  let mut queue = ReadyQueue::new();
  let hdr_li: Vec<NonNull<TaskHdr>> = (0..TASK_CNT)
    .map(|_| RawTask::new_detached(ready(()), sched.clone()).into_raw())
    .collect();

  for round in 0..ROUND_CNT {
    for &hdr in &hdr_li {
      push_fifo(&mut queue, hdr);
    }
    assert_eq!(queue.ring_len(), TASK_CNT, "round {round}");
    for &hdr in &hdr_li {
      assert_eq!(queue.pop_fifo(), Some(hdr), "round {round}");
    }
    assert_eq!(queue.ring_len(), 0, "round {round}");
  }

  for hdr in hdr_li {
    release_task(hdr);
  }
}

#[test]
fn ring_overflow_lifo_edge() {
  const EXTRA: usize = 4;
  let sink = WakeDrainQueue::new();
  let sched = SoloSched {
    ret: sink.drop_return(),
  };
  let mut queue = ReadyQueue::new();
  let hdr_li: Vec<NonNull<TaskHdr>> = (0..L1_RING_CAP + EXTRA)
    .map(|_| RawTask::new_detached(ready(()), sched.clone()).into_raw())
    .collect();

  for &hdr in &hdr_li {
    push_fifo(&mut queue, hdr);
  }
  assert_eq!(queue.ring_len(), L1_RING_CAP);
  assert_eq!(queue.overflow_len(), EXTRA);

  let first = queue.pop_fifo().expect("ring entry");
  assert_eq!(first, hdr_li[0]);
  assert_eq!(queue.ring_len(), L1_RING_CAP - 1);
  assert!(queue.overflow_len() > 0);

  // A push while the ring has room but the overflow chain is live must join the
  // chain, otherwise the order across both structures would break.
  let tail_task = RawTask::new_detached(ready(()), sched.clone()).into_raw();
  push_fifo(&mut queue, tail_task);
  assert_eq!(queue.ring_len(), L1_RING_CAP - 1);
  assert_eq!(queue.overflow_len(), EXTRA + 1);

  release_task(first);
  for (idx, &hdr) in hdr_li.iter().enumerate().skip(1) {
    let got = queue.pop_fifo().expect("strict fifo entry");
    assert_eq!(got, hdr, "fifo idx {idx}");
    release_task(got);
  }
  let got = queue.pop_fifo().expect("overflow tail");
  assert_eq!(got, tail_task);
  release_task(got);
  assert_eq!(queue.pop_fifo(), None);
  assert!(queue.is_empty());

  // A displaced LIFO entry goes to the FIFO tail.
  let fifo_li: Vec<NonNull<TaskHdr>> = (0..3)
    .map(|_| RawTask::new_detached(ready(()), sched.clone()).into_raw())
    .collect();
  for &hdr in &fifo_li {
    push_fifo(&mut queue, hdr);
  }
  let lifo_d = RawTask::new_detached(ready(()), sched.clone()).into_raw();
  let lifo_e = RawTask::new_detached(ready(()), sched.clone()).into_raw();
  push_lifo(&mut queue, lifo_d);
  push_lifo(&mut queue, lifo_e);
  for &hdr in &fifo_li {
    let got = queue.pop_fifo().expect("fifo entry");
    assert_eq!(got, hdr);
    release_task(got);
  }
  let got = queue.pop_fifo().expect("displaced lifo entry");
  assert_eq!(got, lifo_d);
  release_task(got);
  assert_eq!(queue.pop_fifo(), None);
  let got = queue.pop().expect("lifo slot");
  assert_eq!(got, lifo_e);
  release_task(got);

  // Reaching the streak cap must not strand the LIFO slot when the FIFO is
  // empty; the pick restarts the streak instead of clearing it. A fresh queue
  // starts every counter at zero.
  let mut streak_q = ReadyQueue::new();
  for _ in 0..LIFO_STREAK_MAX {
    let hdr = RawTask::new_detached(ready(()), sched.clone()).into_raw();
    push_lifo(&mut streak_q, hdr);
    assert_eq!(streak_q.pop(), Some(hdr));
    release_task(hdr);
  }
  let edge = RawTask::new_detached(ready(()), sched.clone()).into_raw();
  push_lifo(&mut streak_q, edge);
  assert_eq!(streak_q.pop(), Some(edge));
  release_task(edge);
  assert!(streak_q.is_empty());
}

#[test]
fn ready_queue_drop_clears_state() {
  let sink = WakeDrainQueue::new();
  let sched = CountSched {
    ret: sink.drop_return(),
  };
  let probe = Rc::new(Cell::new(0));
  let mut queue = ReadyQueue::new();
  let mut keep = Vec::new();

  // Fill the ring, the overflow chain and the LIFO slot with tasks that keep a
  // surviving waker alive.
  for _ in 0..L1_RING_CAP {
    let task = RawTask::new_detached(
      ProbeFut {
        probe: Rc::clone(&probe),
      },
      sched.clone(),
    );
    let waker = task.waker();
    let hdr = task.into_raw();
    push_fifo(&mut queue, hdr);
    keep.push((hdr, waker));
  }
  for fifo in [true, false] {
    let task = RawTask::new_detached(
      ProbeFut {
        probe: Rc::clone(&probe),
      },
      sched.clone(),
    );
    let waker = task.waker();
    let hdr = task.into_raw();
    if fifo {
      push_fifo(&mut queue, hdr);
    } else {
      push_lifo(&mut queue, hdr);
    }
    keep.push((hdr, waker));
  }
  let detached_probe = Rc::new(Cell::new(0));
  let detached = RawTask::new_detached(
    ProbeFut {
      probe: Rc::clone(&detached_probe),
    },
    sched.clone(),
  )
  .into_raw();
  push_fifo(&mut queue, detached);

  assert_eq!(queue.ring_len(), L1_RING_CAP);
  assert_eq!(queue.overflow_len(), 2);
  assert_eq!(queue.len(), L1_RING_CAP + 3);

  drop(queue);
  assert_eq!(
    detached_probe.get(),
    1,
    "a lone queue reference drops at once"
  );
  assert_eq!(probe.get(), 0, "a surviving waker keeps its task alive");
  assert!(!sink.has_pending());

  // The queue cleared `STATE_SCHEDULED` for every entry, so this wake must reach
  // the scheduler instead of being swallowed by a stale marker.
  let (woke_hdr, woke_waker) = keep.remove(0);
  woke_waker.wake();
  assert!(
    sink.has_pending(),
    "the wake must be scheduled after the queue cleared the state"
  );
  // The recorded schedule consumed the waker reference, so release it manually.
  release_task(woke_hdr);
  drop(keep);
  assert_eq!(probe.get(), L1_RING_CAP + 2);
}
