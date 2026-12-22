//! Zero-allocation, zero-`unsafe` future combinators.
//!
//! Each combinator pins its two operands on the caller's stack with [`pin!`],
//! so it allocates nothing and works under `#![no_std]`. A branch that returned
//! [`Poll::Ready`] is never polled again: [`join`] and [`try_join`] remember
//! every completed output in a `None`/`Some` slot, and [`select`] returns as
//! soon as one side is ready, dropping the losing future before the caller sees
//! the value. [`try_join`] likewise returns on the first error, releasing the
//! sibling future at once.

use core::{
  future::{Future, poll_fn},
  pin::pin,
  task::Poll,
};

/// Which of the two futures of [`select`] produced the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Either<A, B> {
  /// The left future completed first.
  Left(A),
  /// The right future completed first.
  Right(B),
}

/// Awaits both futures concurrently and returns their outputs in operand order.
///
/// The two futures are polled on the same task, so each must make progress on
/// its own waker; a future that only wakes the other branch cannot be combined
/// this way. A completed branch is never polled again.
pub async fn join<A: Future, B: Future>(a: A, b: B) -> (A::Output, B::Output) {
  let mut a = pin!(a);
  let mut b = pin!(b);
  let mut a_out = None;
  let mut b_out = None;
  poll_fn(|cx| {
    if a_out.is_none()
      && let Poll::Ready(out) = a.as_mut().poll(cx)
    {
      a_out = Some(out);
    }
    if b_out.is_none()
      && let Poll::Ready(out) = b.as_mut().poll(cx)
    {
      b_out = Some(out);
    }
    if a_out.is_some() && b_out.is_some() {
      Poll::Ready(())
    } else {
      Poll::Pending
    }
  })
  .await;
  // Both slots were filled before `poll_fn` reported completion.
  (
    a_out.expect("join filled both slots"),
    b_out.expect("join filled both slots"),
  )
}

/// Awaits two fallible futures concurrently, returning the first error at once.
///
/// Operand order decides ties: the left error wins when both are ready. On an
/// error the sibling future is dropped immediately, so its resources are
/// released before the caller observes the result. A completed branch is never
/// polled again.
pub async fn try_join<A, B, T, U, E>(a: A, b: B) -> Result<(T, U), E>
where
  A: Future<Output = Result<T, E>>,
  B: Future<Output = Result<U, E>>,
{
  let mut a = pin!(a);
  let mut b = pin!(b);
  let mut a_out = None;
  let mut b_out = None;
  poll_fn(|cx| {
    if a_out.is_none() {
      match a.as_mut().poll(cx) {
        Poll::Ready(Ok(out)) => a_out = Some(out),
        Poll::Ready(Err(err)) => return Poll::Ready(Err(err)),
        Poll::Pending => {}
      }
    }
    if b_out.is_none() {
      match b.as_mut().poll(cx) {
        Poll::Ready(Ok(out)) => b_out = Some(out),
        Poll::Ready(Err(err)) => return Poll::Ready(Err(err)),
        Poll::Pending => {}
      }
    }
    if a_out.is_some() && b_out.is_some() {
      Poll::Ready(Ok(()))
    } else {
      Poll::Pending
    }
  })
  .await?;
  // Both slots were filled before `poll_fn` reported success.
  Ok((
    a_out.expect("try_join filled both slots"),
    b_out.expect("try_join filled both slots"),
  ))
}

/// Races two futures on one task and yields the first output.
///
/// The race is left-biased: the left future is polled first, so when both are
/// ready the result is [`Either::Left`]. As soon as one side completes, the
/// other is dropped before this function returns.
pub async fn select<A: Future, B: Future>(a: A, b: B) -> Either<A::Output, B::Output> {
  let mut a = pin!(a);
  let mut b = pin!(b);
  poll_fn(|cx| {
    if let Poll::Ready(out) = a.as_mut().poll(cx) {
      return Poll::Ready(Either::Left(out));
    }
    if let Poll::Ready(out) = b.as_mut().poll(cx) {
      return Poll::Ready(Either::Right(out));
    }
    Poll::Pending
  })
  .await
}
