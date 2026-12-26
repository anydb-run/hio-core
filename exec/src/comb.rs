//! Stack-first future combinators for single-core executors.
//!
//! Binary combinators ([`join`], [`try_join`], [`select`]) pin both operands
//! on the caller's stack with [`pin!`] and never allocate or touch `unsafe`.
//! Variable-length combinators ([`join_all`], [`join_wave`], [`try_join_all`])
//! allocate slots dynamically with `Box::pin` and dispatch per-slot wakes via a
//! thread-safe `RawWaker` readiness queue, clearing each completed slot as soon
//! as it resolves so a finished future is dropped immediately and never polled
//! again.

use alloc::{boxed::Box, collections::VecDeque, vec::Vec};
use core::{
  future::{Future, poll_fn},
  iter,
  ops::ControlFlow,
  pin::{Pin, pin},
  task::{Context, Poll, Waker},
};

use sync_wake::{HubHandle, SlotHandle};

const WAVE_POLL_BUDGET: usize = 64;
const MAX_PREALLOC_SLOTS: usize = 1024;

/// Synchronized cross-thread waker storage behind [`SlotDriver`].
mod sync_wake {
  #![expect(
    clippy::disallowed_types,
    reason = "Waker is unconditionally Send + Sync, so per-slot wake state must synchronize across threads"
  )]

  use alloc::{collections::VecDeque, sync::Arc};
  use core::{
    sync::atomic::{AtomicBool, Ordering},
    task::{RawWaker, RawWakerVTable, Waker},
  };

  use crate::cold_mutex::ColdMutex;

  struct WakeHubState {
    outer: Option<Waker>,
    ready: VecDeque<usize>,
  }

  pub(super) struct WakeHub {
    state: ColdMutex<WakeHubState>,
  }

  impl WakeHub {
    pub(super) fn new(cap: usize) -> Self {
      Self {
        state: ColdMutex::new(WakeHubState {
          outer: None,
          ready: VecDeque::with_capacity(cap),
        }),
      }
    }

    pub(super) fn arm_parent(&self, outer: &Waker) {
      let same = self
        .state
        .lock()
        .outer
        .as_ref()
        .is_some_and(|prev| prev.will_wake(outer));
      if same {
        return;
      }
      let cloned = outer.clone();
      let displaced = self.state.lock().outer.replace(cloned);
      drop(displaced);
    }

    pub(super) fn push_ready(&self, slot_idx: usize) -> Option<Waker> {
      let mut state = self.state.lock();
      state.ready.push_back(slot_idx);
      state.outer.take()
    }

    pub(super) fn pop_ready(&self) -> Option<usize> {
      self.state.lock().ready.pop_front()
    }

    pub(super) fn clear(&self) {
      let displaced = {
        let mut state = self.state.lock();
        state.ready.clear();
        state.outer.take()
      };
      drop(displaced);
    }
  }

  pub(super) struct SlotWake {
    slot_idx: usize,
    queued: AtomicBool,
    alive: AtomicBool,
    hub: Arc<WakeHub>,
  }

  impl SlotWake {
    fn wake_by_ref(&self) {
      if !self.alive.load(Ordering::Acquire) || self.queued.swap(true, Ordering::AcqRel) {
        return;
      }
      if let Some(waker) = self.hub.push_ready(self.slot_idx) {
        waker.wake();
      }
    }

    #[inline]
    pub(super) fn try_mark_queued(&self) -> bool {
      self.alive.load(Ordering::Acquire) && !self.queued.swap(true, Ordering::AcqRel)
    }

    #[inline]
    pub(super) fn clear_queued(&self) {
      self.queued.store(false, Ordering::Release);
    }

    #[inline]
    pub(super) fn mark_dead(&self) {
      self.alive.store(false, Ordering::Release);
    }
  }

  static SLOT_WAKER_VTABLE: RawWakerVTable =
    RawWakerVTable::new(slot_clone, slot_wake, slot_wake_by_ref, slot_drop);

  /// Clones a slot waker safely from any thread.
  ///
  /// # Safety
  ///
  /// `data` must be a non-null pointer produced by `Arc::into_raw` on a live
  /// `SlotWake` with strong count at least one.
  unsafe fn slot_clone(data: *const ()) -> RawWaker {
    let ptr = data.cast::<SlotWake>();
    // SAFETY: `data` came from `Arc::into_raw` on a live `SlotWake` whose
    // strong count stays >= 1 across this clone.
    unsafe { Arc::increment_strong_count(ptr) };
    RawWaker::new(data, &SLOT_WAKER_VTABLE)
  }

  /// Wakes the target slot and consumes this waker's strong reference.
  ///
  /// # Safety
  ///
  /// `data` must own one strong `Arc<SlotWake>` reference created by `Arc::into_raw`.
  unsafe fn slot_wake(data: *const ()) {
    // SAFETY: `wake` consumes one strong `Arc<SlotWake>` ownership created by `Arc::into_raw`.
    let slot = unsafe { Arc::from_raw(data.cast::<SlotWake>()) };
    slot.wake_by_ref();
  }

  /// Wakes the target slot without consuming the waker.
  ///
  /// # Safety
  ///
  /// `data` must point to a live `SlotWake` whose strong count remains >= 1
  /// across this call.
  unsafe fn slot_wake_by_ref(data: *const ()) {
    // SAFETY: caller keeps the waker alive during `wake_by_ref`, and
    // `SlotWake` uses only atomic flags and synchronized `WakeHub` state.
    let slot = unsafe { &*data.cast::<SlotWake>() };
    slot.wake_by_ref();
  }

  /// Releases one strong reference to the target slot.
  ///
  /// # Safety
  ///
  /// `data` must own one strong `Arc<SlotWake>` reference created by `Arc::into_raw`.
  unsafe fn slot_drop(data: *const ()) {
    // SAFETY: `drop` releases one strong `Arc<SlotWake>` ownership created by `Arc::into_raw`.
    drop(unsafe { Arc::from_raw(data.cast::<SlotWake>()) });
  }

  pub(super) type SlotHandle = Arc<SlotWake>;
  pub(super) type HubHandle = Arc<WakeHub>;

  pub(super) fn new_hub(cap: usize) -> HubHandle {
    Arc::new(WakeHub::new(cap))
  }

  pub(super) fn new_slot(hub: &HubHandle, slot_idx: usize) -> (SlotHandle, Waker) {
    let target = Arc::new(SlotWake {
      slot_idx,
      queued: AtomicBool::new(true),
      alive: AtomicBool::new(true),
      hub: Arc::clone(hub),
    });
    let raw = RawWaker::new(
      Arc::into_raw(Arc::clone(&target)).cast(),
      &SLOT_WAKER_VTABLE,
    );
    // SAFETY: `SLOT_WAKER_VTABLE` obeys `RawWaker` clone/wake/wake_by_ref/drop
    // atomic refcounting contracts for `Arc<SlotWake>` across threads.
    let waker = unsafe { Waker::from_raw(raw) };
    (target, waker)
  }
}

struct SlotDriver<F> {
  slots: Vec<Pin<Box<Option<F>>>>,
  orig_idx: Vec<Option<usize>>,
  targets: Vec<SlotHandle>,
  wakers: Vec<Waker>,
  hub: HubHandle,
  scratch: VecDeque<usize>,
  active: usize,
}

impl<F> Drop for SlotDriver<F> {
  fn drop(&mut self) {
    for target in &self.targets {
      target.mark_dead();
    }
    self.hub.clear();
  }
}

impl<F> SlotDriver<F> {
  fn with_capacity(cap: usize) -> Self {
    Self {
      slots: Vec::with_capacity(cap),
      orig_idx: Vec::with_capacity(cap),
      targets: Vec::with_capacity(cap),
      wakers: Vec::with_capacity(cap),
      hub: sync_wake::new_hub(cap),
      scratch: VecDeque::with_capacity(cap),
      active: 0,
    }
  }

  fn from_all(fut_li: impl IntoIterator<Item = F>) -> Self {
    let iter = fut_li.into_iter();
    let (lo, _) = iter.size_hint();
    let mut driver = Self::with_capacity(lo.min(MAX_PREALLOC_SLOTS));
    for fut in iter {
      let orig = driver.slots.len();
      driver.push_slot(fut, orig);
    }
    driver
  }

  fn from_wave(iter: &mut impl Iterator<Item = F>, limit: usize) -> (Self, usize) {
    let mut driver = Self::with_capacity(limit.min(MAX_PREALLOC_SLOTS));
    let mut count = 0_usize;
    for _ in 0..limit {
      let Some(fut) = iter.next() else {
        break;
      };
      driver.push_slot(fut, count);
      count += 1;
    }
    (driver, count)
  }

  fn push_slot(&mut self, fut: F, orig: usize) {
    let slot_idx = self.slots.len();
    self.slots.push(Box::pin(Some(fut)));
    self.orig_idx.push(Some(orig));
    let (target, waker) = sync_wake::new_slot(&self.hub, slot_idx);
    self.targets.push(target);
    self.wakers.push(waker);
    let _ = self.hub.push_ready(slot_idx);
    self.active += 1;
  }

  #[inline]
  fn replace_slot(&mut self, slot_idx: usize, fut: F, orig: usize) {
    self.slots[slot_idx].as_mut().set(Some(fut));
    self.orig_idx[slot_idx] = Some(orig);
  }

  #[inline]
  fn retire_slot_cleared(&mut self, slot_idx: usize) {
    self.targets[slot_idx].mark_dead();
    self.orig_idx[slot_idx] = None;
    self.active -= 1;
  }

  #[inline]
  fn push_ready_local(&mut self, slot_idx: usize) {
    self.scratch.push_back(slot_idx);
  }

  fn drop_all(&mut self) {
    for target in &self.targets {
      target.mark_dead();
    }
    self.hub.clear();
    for (slot, orig) in self.slots.iter_mut().zip(self.orig_idx.iter_mut()) {
      if orig.take().is_some() {
        slot.as_mut().set(None);
      }
    }
    self.active = 0;
  }

  fn prepare_poll(&mut self, cx: &Context<'_>) {
    self.scratch.clear();
    self.hub.arm_parent(cx.waker());
    while let Some(slot_idx) = self.hub.pop_ready() {
      if let Some(target) = self.targets.get(slot_idx) {
        target.clear_queued();
      }
      if self.orig_idx.get(slot_idx).copied().flatten().is_some() {
        self.scratch.push_back(slot_idx);
      }
    }

    // Tight-loop drivers (such as `Waker::noop()`) never wake individual slots,
    // so fall back to one pass across active slots when the wake queue is empty.
    if self.scratch.is_empty() && cx.waker().will_wake(Waker::noop()) {
      for (slot_idx, orig) in self.orig_idx.iter().enumerate() {
        if orig.is_some() {
          self.scratch.push_back(slot_idx);
        }
      }
    }
  }

  #[inline]
  fn pop_ready(&mut self) -> Option<usize> {
    self.scratch.pop_front()
  }

  fn requeue_ready_and_wake(&mut self, first: usize, cx: &Context<'_>) {
    for slot_idx in iter::once(first).chain(self.scratch.drain(..)) {
      if let Some(target) = self.targets.get(slot_idx)
        && target.try_mark_queued()
      {
        let _ = self.hub.push_ready(slot_idx);
      }
    }
    cx.waker().wake_by_ref();
  }

  #[inline]
  fn poll_slot_with<R>(
    &mut self,
    slot_idx: usize,
    mut on_ready: impl FnMut(&mut Self, usize, usize, F::Output) -> ControlFlow<R>,
  ) -> ControlFlow<R>
  where
    F: Future,
  {
    let Some(orig) = self.orig_idx[slot_idx] else {
      return ControlFlow::Continue(());
    };
    let mut slot_cx = Context::from_waker(&self.wakers[slot_idx]);
    let polled = self.slots[slot_idx]
      .as_mut()
      .as_pin_mut()
      .map(|fut| fut.poll(&mut slot_cx));
    if let Some(Poll::Ready(out)) = polled {
      self.slots[slot_idx].as_mut().set(None);
      on_ready(self, slot_idx, orig, out)
    } else {
      ControlFlow::Continue(())
    }
  }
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
/// Allocates one `Pin<Box<Option<F>>>` slot per input future and dispatches
/// per-slot wakeups through a thread-safe readiness queue. Each completed future
/// is dropped immediately and never polled again.
pub async fn join_all<F: Future>(fut_li: impl IntoIterator<Item = F>) -> Vec<F::Output> {
  let mut driver = SlotDriver::from_all(fut_li);
  let total = driver.active;
  if total == 0 {
    return Vec::new();
  }

  let mut results: Vec<Option<F::Output>> = Vec::with_capacity(total);
  results.resize_with(total, || None);

  poll_fn(|cx| {
    driver.prepare_poll(cx);
    while let Some(slot_idx) = driver.pop_ready() {
      let _ = driver.poll_slot_with(slot_idx, |drv, s_idx, orig, out| {
        drv.retire_slot_cleared(s_idx);
        results[orig] = Some(out);
        ControlFlow::<()>::Continue(())
      });
    }
    if driver.active == 0 {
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
  let (lo, _) = iter.size_hint();
  let (mut driver, initial) = SlotDriver::from_wave(&mut iter, limit);
  if initial == 0 {
    return Vec::new();
  }

  let cap = lo
    .min(limit.saturating_mul(4))
    .min(MAX_PREALLOC_SLOTS)
    .max(initial);
  let mut results: Vec<Option<F::Output>> = Vec::with_capacity(cap);
  results.resize_with(initial, || None);
  let mut iter_done = false;

  poll_fn(|cx| {
    driver.prepare_poll(cx);
    let mut polls = 0_usize;
    while let Some(slot_idx) = driver.pop_ready() {
      if polls >= WAVE_POLL_BUDGET {
        driver.requeue_ready_and_wake(slot_idx, cx);
        return Poll::Pending;
      }
      polls += 1;
      let _ = driver.poll_slot_with(slot_idx, |drv, s_idx, orig, out| {
        results[orig] = Some(out);
        if !iter_done && let Some(next_fut) = iter.next() {
          let next_idx = results.len();
          results.push(None);
          drv.replace_slot(s_idx, next_fut, next_idx);
          drv.push_ready_local(s_idx);
        } else {
          iter_done = true;
          drv.retire_slot_cleared(s_idx);
        }
        ControlFlow::<()>::Continue(())
      });
    }
    if driver.active == 0 {
      Poll::Ready(())
    } else {
      Poll::Pending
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
  let mut driver = SlotDriver::from_all(fut_li);
  let total = driver.active;
  if total == 0 {
    return Ok(Vec::new());
  }

  let mut results: Vec<Option<T>> = Vec::with_capacity(total);
  results.resize_with(total, || None);

  poll_fn(|cx| {
    driver.prepare_poll(cx);
    let mut first_err = None;
    while let Some(slot_idx) = driver.pop_ready() {
      let flow = driver.poll_slot_with(slot_idx, |drv, s_idx, orig, res| {
        drv.retire_slot_cleared(s_idx);
        match res {
          Ok(out) => {
            results[orig] = Some(out);
            ControlFlow::Continue(())
          }
          Err(err) => ControlFlow::Break(err),
        }
      });
      if let ControlFlow::Break(err) = flow {
        first_err = Some(err);
        break;
      }
    }
    if let Some(err) = first_err {
      driver.drop_all();
      return Poll::Ready(Err(err));
    }
    if driver.active == 0 {
      Poll::Ready(Ok(()))
    } else {
      Poll::Pending
    }
  })
  .await?;

  Ok(results.into_iter().flatten().collect())
}
