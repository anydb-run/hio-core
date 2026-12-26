//! Black-box tests of the zero-allocation future combinators.

use core::{
  future::Future,
  pin as core_pin,
  pin::Pin,
  task::{Context, Poll, Waker},
};
use std::{cell::Cell, rc::Rc};

use hio_exec::{Either, join, join_all, join_wave, select, try_join, try_join_all};
use hio_test_support::block_on;

/// Future that reports `Pending` a fixed number of times before yielding
/// `value`, counting polls and recording when it drops.
struct Probe<T> {
  value: Option<T>,
  pending_left: usize,
  poll_cnt: Rc<Cell<usize>>,
  drop_cnt: Rc<Cell<usize>>,
}

impl<T> Probe<T> {
  fn new(value: T, pending_left: usize) -> Self {
    Self {
      value: Some(value),
      pending_left,
      poll_cnt: Rc::new(Cell::new(0)),
      drop_cnt: Rc::new(Cell::new(0)),
    }
  }

  fn poll_cnt(&self) -> Rc<Cell<usize>> {
    Rc::clone(&self.poll_cnt)
  }

  fn drop_cnt(&self) -> Rc<Cell<usize>> {
    Rc::clone(&self.drop_cnt)
  }
}

impl<T: Unpin> Future for Probe<T> {
  type Output = T;

  fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
    let this = self.get_mut();
    this.poll_cnt.set(this.poll_cnt.get() + 1);
    if this.pending_left > 0 {
      this.pending_left -= 1;
      return Poll::Pending;
    }
    Poll::Ready(this.value.take().expect("a ready probe yields once"))
  }
}

impl<T> Drop for Probe<T> {
  fn drop(&mut self) {
    self.drop_cnt.set(self.drop_cnt.get() + 1);
  }
}

#[test]
fn join_never_repolls_a_ready_arm() {
  let a = Probe::new(7u8, 0);
  let b = Probe::new(9u16, 2);
  let a_poll = a.poll_cnt();
  let b_poll = b.poll_cnt();

  assert_eq!(block_on(join(a, b)), (7, 9));
  assert_eq!(a_poll.get(), 1, "the ready arm is polled exactly once");
  assert_eq!(b_poll.get(), 3, "the pending arm polls until ready");
}

#[test]
fn join_cancelled_drops_both() {
  let a = Probe::new(1u8, 10);
  let b = Probe::new(2u8, 10);
  let a_drop = a.drop_cnt();
  let b_drop = b.drop_cnt();

  {
    let mut fut = core_pin::pin!(join(a, b));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
  }

  assert_eq!(a_drop.get(), 1, "cancelling join must drop the left arm");
  assert_eq!(b_drop.get(), 1, "cancelling join must drop the right arm");
}

#[test]
fn try_join_returns_in_order_and_stops_polling_ready_arm() {
  let a = Probe::new(Ok::<u8, &'static str>(3), 2);
  let b = Probe::new(Ok::<u16, &'static str>(4), 0);
  let a_poll = a.poll_cnt();
  let b_poll = b.poll_cnt();

  assert_eq!(block_on(try_join(a, b)), Ok((3, 4)));
  assert_eq!(a_poll.get(), 3);
  assert_eq!(b_poll.get(), 1, "a ready arm is not polled again");
}

#[test]
fn try_join_short_circuits_on_first_error_and_drops_sibling() {
  let a = Probe::new(Err::<u8, &'static str>("left"), 0);
  let b = Probe::new(Ok::<u16, &'static str>(9), 0);
  let b_poll = b.poll_cnt();
  let a_drop = a.drop_cnt();
  let b_drop = b.drop_cnt();

  assert_eq!(block_on(try_join(a, b)), Err("left"));
  assert_eq!(
    b_poll.get(),
    0,
    "the sibling must not be polled after an error"
  );
  assert_eq!(a_drop.get(), 1);
  assert_eq!(b_drop.get(), 1, "the sibling must be dropped at once");
}

#[test]
fn select_left_wins_and_drops_right_without_polling_it() {
  let a = Probe::new(11u8, 0);
  let b = Probe::new(22u8, 0);
  let b_poll = b.poll_cnt();
  let a_drop = a.drop_cnt();
  let b_drop = b.drop_cnt();

  assert_eq!(block_on(select(a, b)), Either::Left(11));
  assert_eq!(
    b_poll.get(),
    0,
    "a left-biased win never polls the right side"
  );
  assert_eq!(a_drop.get(), 1);
  assert_eq!(
    b_drop.get(),
    1,
    "the losing future is dropped before return"
  );
}

#[test]
fn select_right_wins_and_drops_pending_left() {
  let a = Probe::new(11u8, 5);
  let b = Probe::new(22u8, 0);
  let a_poll = a.poll_cnt();
  let b_poll = b.poll_cnt();
  let a_drop = a.drop_cnt();

  assert_eq!(block_on(select(a, b)), Either::Right(22));
  assert_eq!(
    a_poll.get(),
    1,
    "the left side is polled once before the right"
  );
  assert_eq!(b_poll.get(), 1);
  assert_eq!(a_drop.get(), 1, "the pending loser is dropped immediately");
}

#[test]
fn select_returns_on_the_first_ready_poll() {
  let a = Probe::new(1u8, 1);
  let b = Probe::new(2u8, 3);
  let a_poll = a.poll_cnt();
  let b_poll = b.poll_cnt();

  assert_eq!(block_on(select(a, b)), Either::Left(1));
  assert_eq!(a_poll.get(), 2);
  assert_eq!(
    b_poll.get(),
    1,
    "the right side is not polled again once the left is ready"
  );
}

/// Future probe tracking peak concurrent in-flight polls alongside poll and drop counts.
struct WaveProbe<T> {
  value: Option<T>,
  pending_left: usize,
  active_now: Rc<Cell<usize>>,
  peak_active: Rc<Cell<usize>>,
  poll_cnt: Rc<Cell<usize>>,
  drop_cnt: Rc<Cell<usize>>,
  entered: bool,
}

impl<T> WaveProbe<T> {
  fn new(
    value: T,
    pending_left: usize,
    active_now: Rc<Cell<usize>>,
    peak_active: Rc<Cell<usize>>,
  ) -> Self {
    Self {
      value: Some(value),
      pending_left,
      active_now,
      peak_active,
      poll_cnt: Rc::new(Cell::new(0)),
      drop_cnt: Rc::new(Cell::new(0)),
      entered: false,
    }
  }

  fn poll_cnt(&self) -> Rc<Cell<usize>> {
    Rc::clone(&self.poll_cnt)
  }

  fn drop_cnt(&self) -> Rc<Cell<usize>> {
    Rc::clone(&self.drop_cnt)
  }
}

impl<T: Unpin> Future for WaveProbe<T> {
  type Output = T;

  fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
    let this = self.get_mut();
    this.poll_cnt.set(this.poll_cnt.get() + 1);
    if !this.entered {
      this.entered = true;
      let next = this.active_now.get() + 1;
      this.active_now.set(next);
      if next > this.peak_active.get() {
        this.peak_active.set(next);
      }
    }
    if this.pending_left > 0 {
      this.pending_left -= 1;
      return Poll::Pending;
    }
    this.entered = false;
    this.active_now.set(this.active_now.get() - 1);
    Poll::Ready(this.value.take().expect("a ready probe yields once"))
  }
}

impl<T> Drop for WaveProbe<T> {
  fn drop(&mut self) {
    if self.entered {
      self.entered = false;
      self.active_now.set(self.active_now.get() - 1);
    }
    self.drop_cnt.set(self.drop_cnt.get() + 1);
  }
}

#[test]
fn join_all_empty_and_preserves_order_across_inline_and_overflow() {
  assert!(block_on(join_all(Vec::<Probe<u8>>::new())).is_empty());

  for n in [1_usize, 16, 17, 64] {
    let mut polls = Vec::with_capacity(n);
    let mut drops = Vec::with_capacity(n);
    let mut expected_polls = Vec::with_capacity(n);
    let mut futs = Vec::with_capacity(n);

    for idx in 0..n {
      // Stagger pending counts in reverse so later items finish earlier.
      let pending = (n - 1 - idx) % 5;
      let p = Probe::new(idx, pending);
      polls.push(p.poll_cnt());
      drops.push(p.drop_cnt());
      expected_polls.push(pending + 1);
      futs.push(p);
    }

    let got = block_on(join_all(futs));
    let want: Vec<usize> = (0..n).collect();
    assert_eq!(got, want, "join_all({n}) must preserve input order");

    for idx in 0..n {
      assert_eq!(
        polls[idx].get(),
        expected_polls[idx],
        "slot {idx} of {n} must not be repolled after completion"
      );
      assert_eq!(drops[idx].get(), 1, "slot {idx} of {n} must drop once");
    }
  }
}

#[test]
fn join_all_cancelled_drops_all_inline_and_overflow() {
  for n in [16_usize, 24] {
    let mut drops = Vec::with_capacity(n);
    let mut futs = Vec::with_capacity(n);
    for idx in 0..n {
      let p = Probe::new(idx, 10);
      drops.push(p.drop_cnt());
      futs.push(p);
    }
    {
      let mut fut = core_pin::pin!(join_all(futs));
      let mut cx = Context::from_waker(Waker::noop());
      assert!(fut.as_mut().poll(&mut cx).is_pending());
    }
    for (idx, d) in drops.iter().enumerate() {
      assert_eq!(d.get(), 1, "cancelled join_all must drop slot {idx} of {n}");
    }
  }
}

#[test]
fn join_wave_bounds_concurrency_preserves_order_and_drops_on_cancel() {
  assert!(block_on(join_wave(Vec::<Probe<u8>>::new(), 4)).is_empty());
  assert!(block_on(join_wave(Vec::<Probe<u8>>::new(), 0)).is_empty());

  // width = 0 clamps to 1 (strictly sequential).
  let active = Rc::new(Cell::new(0_usize));
  let peak = Rc::new(Cell::new(0_usize));
  let mut futs = Vec::new();
  for idx in 0..10_usize {
    futs.push(WaveProbe::new(
      idx,
      idx % 3,
      Rc::clone(&active),
      Rc::clone(&peak),
    ));
  }
  assert_eq!(block_on(join_wave(futs, 0)), (0..10).collect::<Vec<_>>());
  assert_eq!(peak.get(), 1);
  assert_eq!(active.get(), 0);

  // Bounded inline wave (width = 4, total = 25) and overflow wave (width = 20, total = 40).
  for (width, total) in [(4_usize, 25_usize), (20, 40)] {
    let active = Rc::new(Cell::new(0_usize));
    let peak = Rc::new(Cell::new(0_usize));
    let mut polls = Vec::with_capacity(total);
    let mut drops = Vec::with_capacity(total);
    let mut expected_polls = Vec::with_capacity(total);
    let mut futs = Vec::with_capacity(total);

    for idx in 0..total {
      let pending = (total - idx) % 4;
      let p = WaveProbe::new(idx, pending, Rc::clone(&active), Rc::clone(&peak));
      polls.push(p.poll_cnt());
      drops.push(p.drop_cnt());
      expected_polls.push(pending + 1);
      futs.push(p);
    }

    let got = block_on(join_wave(futs, width));
    assert_eq!(got, (0..total).collect::<Vec<_>>());
    assert!(peak.get() >= 1 && peak.get() <= width);
    assert_eq!(active.get(), 0);
    for idx in 0..total {
      assert_eq!(polls[idx].get(), expected_polls[idx]);
      assert_eq!(drops[idx].get(), 1);
    }
  }

  // Cancelling mid-wave drops all remaining futures and never polls unstarted tail.
  let active = Rc::new(Cell::new(0_usize));
  let peak = Rc::new(Cell::new(0_usize));
  let mut polls = Vec::new();
  let mut drops = Vec::new();
  let mut futs = Vec::new();
  for idx in 0..8_usize {
    let p = WaveProbe::new(idx, 5, Rc::clone(&active), Rc::clone(&peak));
    polls.push(p.poll_cnt());
    drops.push(p.drop_cnt());
    futs.push(p);
  }
  {
    let mut fut = core_pin::pin!(join_wave(futs, 3));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(active.get(), 3);
  }
  assert_eq!(active.get(), 0);
  for idx in 0..8 {
    assert_eq!(drops[idx].get(), 1);
    if idx < 3 {
      assert_eq!(polls[idx].get(), 1);
    } else {
      assert_eq!(polls[idx].get(), 0);
    }
  }
}

#[test]
fn try_join_all_ok_and_short_circuit_drops_remaining() {
  assert_eq!(
    block_on(try_join_all(Vec::<Probe<Result<u8, &'static str>>>::new())),
    Ok(Vec::new())
  );

  // All Ok across inline (16) and overflow (24).
  for n in [1_usize, 16, 17, 24] {
    let mut polls = Vec::with_capacity(n);
    let mut drops = Vec::with_capacity(n);
    let mut expected_polls = Vec::with_capacity(n);
    let mut futs = Vec::with_capacity(n);

    for idx in 0..n {
      let pending = idx % 4;
      let p = Probe::new(Ok::<usize, usize>(idx * 10), pending);
      polls.push(p.poll_cnt());
      drops.push(p.drop_cnt());
      expected_polls.push(pending + 1);
      futs.push(p);
    }
    let got = block_on(try_join_all(futs));
    let want: Vec<usize> = (0..n).map(|i| i * 10).collect();
    assert_eq!(got, Ok(want));
    for idx in 0..n {
      assert_eq!(polls[idx].get(), expected_polls[idx]);
      assert_eq!(drops[idx].get(), 1);
    }
  }

  // First Err in an inline slot (5 of 24) and in an overflow slot (18 of 24)
  // immediately drops every remaining slot without polling trailing arms.
  for err_idx in [5_usize, 18] {
    let mut polls = Vec::with_capacity(24);
    let mut drops = Vec::with_capacity(24);
    let mut futs = Vec::with_capacity(24);
    for idx in 0..24_usize {
      let out = if idx == err_idx { Err(idx) } else { Ok(idx) };
      let pending = if idx == err_idx { 0 } else { 3 };
      let p = Probe::new(out, pending);
      polls.push(p.poll_cnt());
      drops.push(p.drop_cnt());
      futs.push(p);
    }
    assert_eq!(block_on(try_join_all(futs)), Err(err_idx));
    for idx in 0..24 {
      assert_eq!(drops[idx].get(), 1, "slot {idx} must drop on early error");
      if idx <= err_idx {
        assert_eq!(polls[idx].get(), 1);
      } else {
        assert_eq!(
          polls[idx].get(),
          0,
          "trailing slot {idx} must not poll after err"
        );
      }
    }
  }
}
