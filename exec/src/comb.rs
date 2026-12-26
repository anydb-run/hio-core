//! Stack-first, zero-`unsafe` future combinators for single-core executors.
//!
//! Binary combinators ([`join`], [`try_join`], [`select`]) pin both operands
//! on the caller's stack with [`pin!`] and never allocate. Variable-length
//! combinators ([`join_all`], [`join_wave`], [`try_join_all`]) keep up to 16
//! futures inline on the stack before spilling excess slots to `Box::pin`,
//! clearing every completed slot at once so a finished future is dropped
//! immediately and never polled again.

use alloc::{boxed::Box, vec::Vec};
use core::{
  future::{Future, poll_fn},
  pin::{Pin, pin},
  task::Poll,
};

const INLINE_SLOTS: usize = 16;

type OverflowSlotList<F> = Vec<Pin<Box<Option<F>>>>;

macro_rules! pin_inline_16 {
  ($name:ident) => {
    let mut s0 = pin!(None);
    let mut s1 = pin!(None);
    let mut s2 = pin!(None);
    let mut s3 = pin!(None);
    let mut s4 = pin!(None);
    let mut s5 = pin!(None);
    let mut s6 = pin!(None);
    let mut s7 = pin!(None);
    let mut s8 = pin!(None);
    let mut s9 = pin!(None);
    let mut s10 = pin!(None);
    let mut s11 = pin!(None);
    let mut s12 = pin!(None);
    let mut s13 = pin!(None);
    let mut s14 = pin!(None);
    let mut s15 = pin!(None);
    let mut $name: [Pin<&mut Option<_>>; INLINE_SLOTS] = [
      s0.as_mut(),
      s1.as_mut(),
      s2.as_mut(),
      s3.as_mut(),
      s4.as_mut(),
      s5.as_mut(),
      s6.as_mut(),
      s7.as_mut(),
      s8.as_mut(),
      s9.as_mut(),
      s10.as_mut(),
      s11.as_mut(),
      s12.as_mut(),
      s13.as_mut(),
      s14.as_mut(),
      s15.as_mut(),
    ];
  };
}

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
    if a_out.is_some()
      && b_out.is_some()
      && let (Some(av), Some(bv)) = (a_out.take(), b_out.take())
    {
      Poll::Ready((av, bv))
    } else {
      Poll::Pending
    }
  })
  .await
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
    if a_out.is_some()
      && b_out.is_some()
      && let (Some(av), Some(bv)) = (a_out.take(), b_out.take())
    {
      Poll::Ready(Ok((av, bv)))
    } else {
      Poll::Pending
    }
  })
  .await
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

/// Awaits every future in `fut_li` concurrently and returns outputs in input order.
///
/// Up to 16 futures stay inline on the caller's stack; additional futures spill
/// to `Vec<Pin<Box<Option<F>>>>`. Each completed future is dropped immediately
/// and never polled again.
pub async fn join_all<F: Future>(fut_li: impl IntoIterator<Item = F>) -> Vec<F::Output> {
  pin_inline_16!(inline_futs);
  let mut inline_idx: [Option<usize>; INLINE_SLOTS] = [None; INLINE_SLOTS];
  let mut overflow_futs: OverflowSlotList<F> = Vec::new();
  let mut overflow_idx: Vec<Option<usize>> = Vec::new();
  let mut total = 0_usize;

  for fut in fut_li {
    if total < INLINE_SLOTS {
      inline_idx[total] = Some(total);
      inline_futs[total].as_mut().set(Some(fut));
    } else {
      overflow_idx.push(Some(total));
      overflow_futs.push(Box::pin(Some(fut)));
    }
    total += 1;
  }

  if total == 0 {
    return Vec::new();
  }

  let mut results: Vec<Option<F::Output>> = Vec::with_capacity(total);
  results.resize_with(total, || None);
  let mut remaining = total;
  let inline_used = total.min(INLINE_SLOTS);

  poll_fn(|cx| {
    for (slot_idx, orig_slot) in inline_idx.iter_mut().enumerate().take(inline_used) {
      let Some(orig_idx) = *orig_slot else {
        continue;
      };
      if let Some(fut) = inline_futs[slot_idx].as_mut().as_pin_mut()
        && let Poll::Ready(out) = fut.poll(cx)
      {
        inline_futs[slot_idx].as_mut().set(None);
        *orig_slot = None;
        results[orig_idx] = Some(out);
        remaining -= 1;
      }
    }
    for (ov_idx, orig_slot) in overflow_idx.iter_mut().enumerate() {
      let Some(orig_idx) = *orig_slot else {
        continue;
      };
      if let Some(fut) = overflow_futs[ov_idx].as_mut().as_pin_mut()
        && let Poll::Ready(out) = fut.poll(cx)
      {
        overflow_futs[ov_idx].as_mut().set(None);
        *orig_slot = None;
        results[orig_idx] = Some(out);
        remaining -= 1;
      }
    }
    if remaining == 0 {
      Poll::Ready(())
    } else {
      Poll::Pending
    }
  })
  .await;

  results.into_iter().flatten().collect()
}

/// Drives `fut_li` concurrently with at most `width.max(1)` active futures at a time,
/// returning all outputs in input order.
pub async fn join_wave<F: Future>(
  fut_li: impl IntoIterator<Item = F>,
  width: usize,
) -> Vec<F::Output> {
  let limit = width.max(1);
  let mut iter = fut_li.into_iter();
  pin_inline_16!(inline_futs);
  let mut inline_idx: [Option<usize>; INLINE_SLOTS] = [None; INLINE_SLOTS];
  let mut overflow_futs: OverflowSlotList<F> = Vec::new();
  let mut overflow_idx: Vec<Option<usize>> = Vec::new();

  let (lo, _) = iter.size_hint();
  let mut results: Vec<Option<F::Output>> = Vec::with_capacity(lo);
  let mut active = 0_usize;

  for slot in 0..limit {
    let Some(fut) = iter.next() else {
      break;
    };
    let orig_idx = results.len();
    results.push(None);
    if slot < INLINE_SLOTS {
      inline_idx[slot] = Some(orig_idx);
      inline_futs[slot].as_mut().set(Some(fut));
    } else {
      overflow_idx.push(Some(orig_idx));
      overflow_futs.push(Box::pin(Some(fut)));
    }
    active += 1;
  }

  if active == 0 {
    return Vec::new();
  }

  let inline_used = active.min(INLINE_SLOTS);
  let mut iter_done = false;

  poll_fn(|cx| {
    loop {
      let mut made_progress = false;
      for (slot_idx, orig_slot) in inline_idx.iter_mut().enumerate().take(inline_used) {
        let Some(orig_idx) = *orig_slot else {
          continue;
        };
        if let Some(fut) = inline_futs[slot_idx].as_mut().as_pin_mut()
          && let Poll::Ready(out) = fut.poll(cx)
        {
          inline_futs[slot_idx].as_mut().set(None);
          results[orig_idx] = Some(out);
          if !iter_done && let Some(next_fut) = iter.next() {
            let next_idx = results.len();
            results.push(None);
            *orig_slot = Some(next_idx);
            inline_futs[slot_idx].as_mut().set(Some(next_fut));
            made_progress = true;
          } else {
            iter_done = true;
            *orig_slot = None;
            active -= 1;
          }
        }
      }
      for (ov_idx, orig_slot) in overflow_idx.iter_mut().enumerate() {
        let Some(orig_idx) = *orig_slot else {
          continue;
        };
        if let Some(fut) = overflow_futs[ov_idx].as_mut().as_pin_mut()
          && let Poll::Ready(out) = fut.poll(cx)
        {
          overflow_futs[ov_idx].as_mut().set(None);
          results[orig_idx] = Some(out);
          if !iter_done && let Some(next_fut) = iter.next() {
            let next_idx = results.len();
            results.push(None);
            *orig_slot = Some(next_idx);
            overflow_futs[ov_idx].as_mut().set(Some(next_fut));
            made_progress = true;
          } else {
            iter_done = true;
            *orig_slot = None;
            active -= 1;
          }
        }
      }
      if active == 0 {
        return Poll::Ready(());
      }
      if !made_progress {
        return Poll::Pending;
      }
    }
  })
  .await;

  results.into_iter().flatten().collect()
}

/// Awaits fallible futures in `fut_li` concurrently, returning all `Ok` outputs
/// in input order or aborting on the first `Err` while immediately dropping all
/// remaining futures.
pub async fn try_join_all<F, T, E>(fut_li: impl IntoIterator<Item = F>) -> Result<Vec<T>, E>
where
  F: Future<Output = Result<T, E>>,
{
  pin_inline_16!(inline_futs);
  let mut inline_idx: [Option<usize>; INLINE_SLOTS] = [None; INLINE_SLOTS];
  let mut overflow_futs: OverflowSlotList<F> = Vec::new();
  let mut overflow_idx: Vec<Option<usize>> = Vec::new();
  let mut total = 0_usize;

  for fut in fut_li {
    if total < INLINE_SLOTS {
      inline_idx[total] = Some(total);
      inline_futs[total].as_mut().set(Some(fut));
    } else {
      overflow_idx.push(Some(total));
      overflow_futs.push(Box::pin(Some(fut)));
    }
    total += 1;
  }

  if total == 0 {
    return Ok(Vec::new());
  }

  let mut results: Vec<Option<T>> = Vec::with_capacity(total);
  results.resize_with(total, || None);
  let mut remaining = total;
  let inline_used = total.min(INLINE_SLOTS);

  poll_fn(|cx| {
    let mut first_err = None;
    for (slot_idx, orig_slot) in inline_idx.iter_mut().enumerate().take(inline_used) {
      let Some(orig_idx) = *orig_slot else {
        continue;
      };
      if let Some(fut) = inline_futs[slot_idx].as_mut().as_pin_mut() {
        match fut.poll(cx) {
          Poll::Ready(Ok(out)) => {
            inline_futs[slot_idx].as_mut().set(None);
            *orig_slot = None;
            results[orig_idx] = Some(out);
            remaining -= 1;
          }
          Poll::Ready(Err(err)) => {
            inline_futs[slot_idx].as_mut().set(None);
            *orig_slot = None;
            first_err = Some(err);
            break;
          }
          Poll::Pending => {}
        }
      }
    }
    if first_err.is_none() {
      for (ov_idx, orig_slot) in overflow_idx.iter_mut().enumerate() {
        let Some(orig_idx) = *orig_slot else {
          continue;
        };
        if let Some(fut) = overflow_futs[ov_idx].as_mut().as_pin_mut() {
          match fut.poll(cx) {
            Poll::Ready(Ok(out)) => {
              overflow_futs[ov_idx].as_mut().set(None);
              *orig_slot = None;
              results[orig_idx] = Some(out);
              remaining -= 1;
            }
            Poll::Ready(Err(err)) => {
              overflow_futs[ov_idx].as_mut().set(None);
              *orig_slot = None;
              first_err = Some(err);
              break;
            }
            Poll::Pending => {}
          }
        }
      }
    }
    if let Some(err) = first_err {
      for (i, slot) in inline_idx.iter_mut().enumerate().take(inline_used) {
        if slot.take().is_some() {
          inline_futs[i].as_mut().set(None);
        }
      }
      for (ov, slot) in overflow_idx.iter_mut().enumerate() {
        if slot.take().is_some() {
          overflow_futs[ov].as_mut().set(None);
        }
      }
      return Poll::Ready(Err(err));
    }
    if remaining == 0 {
      Poll::Ready(Ok(()))
    } else {
      Poll::Pending
    }
  })
  .await?;

  Ok(results.into_iter().flatten().collect())
}
