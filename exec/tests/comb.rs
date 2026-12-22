//! Black-box tests of the zero-allocation future combinators.

use core::{
  future::Future,
  pin as core_pin,
  pin::Pin,
  task::{Context, Poll, Waker},
};
use std::{cell::Cell, rc::Rc};

use hio_exec::{Either, join, select, try_join};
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
