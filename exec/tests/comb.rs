//! Black-box tests of the zero-allocation future combinators.

use core::{
  future::Future,
  mem, pin as core_pin,
  pin::Pin,
  task::{Context, Poll, RawWaker, RawWakerVTable, Waker},
};
use std::{
  cell::{Cell, RefCell},
  rc::Rc,
};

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
    let Some(val) = this.value.take() else {
      return Poll::Pending;
    };
    Poll::Ready(val)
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
    let Some(val) = this.value.take() else {
      return Poll::Pending;
    };
    Poll::Ready(val)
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

static RC_WAKE_VTABLE: RawWakerVTable =
  RawWakerVTable::new(rc_clone, rc_wake, rc_wake_by_ref, rc_drop);

unsafe fn rc_clone(data: *const ()) -> RawWaker {
  // SAFETY: `data` came from `Rc::into_raw` on `Cell<usize>` and stays valid until `rc_drop`.
  unsafe { Rc::increment_strong_count(data.cast::<Cell<usize>>()) };
  RawWaker::new(data, &RC_WAKE_VTABLE)
}

unsafe fn rc_wake(data: *const ()) {
  // SAFETY: `wake` consumes one strong `Rc<Cell<usize>>` reference created by `Rc::into_raw`.
  let hits = unsafe { Rc::from_raw(data.cast::<Cell<usize>>()) };
  hits.set(hits.get() + 1);
}

unsafe fn rc_wake_by_ref(data: *const ()) {
  // SAFETY: `wake_by_ref` borrows a live `Cell<usize>` owned by the active `Rc`.
  let hits = unsafe { &*data.cast::<Cell<usize>>() };
  hits.set(hits.get() + 1);
}

unsafe fn rc_drop(data: *const ()) {
  // SAFETY: `drop` releases one strong `Rc<Cell<usize>>` reference created by `Rc::into_raw`.
  drop(unsafe { Rc::from_raw(data.cast::<Cell<usize>>()) });
}

fn rc_waker(hits: &Rc<Cell<usize>>) -> Waker {
  let cloned = Rc::clone(hits);
  // SAFETY: `RC_WAKE_VTABLE` implements exact `Rc::into_raw` refcounting semantics.
  unsafe { Waker::from_raw(RawWaker::new(Rc::into_raw(cloned).cast(), &RC_WAKE_VTABLE)) }
}

struct ManualSlotCtrl {
  ready: Rc<Cell<bool>>,
  waker: Rc<RefCell<Option<Waker>>>,
  poll_cnt: Rc<Cell<usize>>,
}

struct ManualSlotFut<T> {
  value: Option<T>,
  ready: Rc<Cell<bool>>,
  waker: Rc<RefCell<Option<Waker>>>,
  poll_cnt: Rc<Cell<usize>>,
}

impl<T> ManualSlotFut<T> {
  fn new(value: T) -> (Self, ManualSlotCtrl) {
    let ready = Rc::new(Cell::new(false));
    let waker = Rc::new(RefCell::new(None));
    let poll_cnt = Rc::new(Cell::new(0));
    let fut = Self {
      value: Some(value),
      ready: Rc::clone(&ready),
      waker: Rc::clone(&waker),
      poll_cnt: Rc::clone(&poll_cnt),
    };
    let ctrl = ManualSlotCtrl {
      ready,
      waker,
      poll_cnt,
    };
    (fut, ctrl)
  }
}

impl<T: Unpin> Future for ManualSlotFut<T> {
  type Output = T;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
    let this = self.get_mut();
    this.poll_cnt.set(this.poll_cnt.get() + 1);
    if this.ready.get()
      && let Some(val) = this.value.take()
    {
      return Poll::Ready(val);
    }
    *this.waker.borrow_mut() = Some(cx.waker().clone());
    Poll::Pending
  }
}

struct BigFut([u8; 4096]);

impl Future for BigFut {
  type Output = usize;

  fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
    Poll::Ready(self.0.len())
  }
}

struct BigResultFut([u8; 4096]);

impl Future for BigResultFut {
  type Output = Result<usize, ()>;

  fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
    Poll::Ready(Ok(self.0.len()))
  }
}

struct HugeHintIter {
  next_val: usize,
  limit: usize,
}

impl Iterator for HugeHintIter {
  type Item = Probe<usize>;

  fn next(&mut self) -> Option<Self::Item> {
    if self.next_val >= self.limit {
      return None;
    }
    let val = self.next_val;
    self.next_val += 1;
    Some(Probe::new(val, 0))
  }

  fn size_hint(&self) -> (usize, Option<usize>) {
    (usize::MAX, None)
  }
}

#[test]
fn ur4_01_join_wave_never_repolls_pending_slot_in_single_poll() {
  let p0 = Probe::new(10_usize, 5);
  let p1 = Probe::new(20_usize, 0);
  let p2 = Probe::new(30_usize, 0);
  let polls = [p0.poll_cnt(), p1.poll_cnt(), p2.poll_cnt()];
  let drops = [p0.drop_cnt(), p1.drop_cnt(), p2.drop_cnt()];

  let wake_hits = Rc::new(Cell::new(0));
  let waker = rc_waker(&wake_hits);
  let mut cx = Context::from_waker(&waker);
  {
    let mut fut = core_pin::pin!(join_wave([p0, p1, p2], 2));
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(polls[0].get(), 1, "pending slot 0 must only be polled once");
    assert_eq!(polls[1].get(), 1);
    assert_eq!(polls[2].get(), 1);
  }
  for d in drops {
    assert_eq!(d.get(), 1);
  }
}

#[test]
fn ur4_01_join_wave_yields_on_poll_budget_for_continuous_ready_stream() {
  let total = 200_usize;
  let mut polls = Vec::with_capacity(total);
  let mut drops = Vec::with_capacity(total);
  let mut futs = Vec::with_capacity(total);
  for idx in 0..total {
    let p = Probe::new(idx, 0);
    polls.push(p.poll_cnt());
    drops.push(p.drop_cnt());
    futs.push(p);
  }

  let wake_hits = Rc::new(Cell::new(0));
  let waker = rc_waker(&wake_hits);
  let mut cx = Context::from_waker(&waker);
  let mut fut = core_pin::pin!(join_wave(futs, 4));

  assert!(
    fut.as_mut().poll(&mut cx).is_pending(),
    "continuous ready stream must yield once poll budget is reached"
  );
  assert!(
    wake_hits.get() >= 1,
    "budget yield must reschedule outer waker"
  );
  let polled_after_first = polls.iter().filter(|p| p.get() > 0).count();
  assert!(
    polled_after_first < total,
    "single poll consumed {polled_after_first}/{total} items without yielding"
  );

  let mut final_out = None;
  for _ in 0..16 {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      final_out = Some(out);
      break;
    }
  }
  let want: Vec<usize> = (0..total).collect();
  assert_eq!(final_out, Some(want));
  for d in drops {
    assert_eq!(d.get(), 1);
  }
}

#[test]
fn ur4_01_join_all_and_try_join_all_dispatch_by_slot_waker_in_linear_polls() {
  let n = 64_usize;

  let mut ctrls = Vec::with_capacity(n);
  let mut fut_li = Vec::with_capacity(n);
  for idx in 0..n {
    let (f, ctrl) = ManualSlotFut::new(idx * 3);
    ctrls.push(ctrl);
    fut_li.push(f);
  }

  let wake_hits = Rc::new(Cell::new(0));
  let outer_waker = rc_waker(&wake_hits);
  let mut cx = Context::from_waker(&outer_waker);
  let mut fut = core_pin::pin!(join_all(fut_li));

  assert!(fut.as_mut().poll(&mut cx).is_pending());
  for ctrl in &ctrls {
    assert_eq!(ctrl.poll_cnt.get(), 1);
  }

  let mut done = None;
  for step in 0..n {
    let slot = n - 1 - step;
    ctrls[slot].ready.set(true);
    let slot_waker = ctrls[slot].waker.borrow_mut().take();
    assert!(slot_waker.is_some());
    if let Some(w) = slot_waker {
      w.wake();
    }
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready(out) => {
        done = Some(out);
      }
      Poll::Pending => {
        assert!(step + 1 < n);
      }
    }
  }
  let want: Vec<usize> = (0..n).map(|i| i * 3).collect();
  assert_eq!(done, Some(want));
  let total_polls: usize = ctrls.iter().map(|c| c.poll_cnt.get()).sum();
  assert_eq!(total_polls, 2 * n, "expected O(N) polls across N wakeups");

  let mut try_ctrls = Vec::with_capacity(n);
  let mut try_fut = Vec::with_capacity(n);
  for idx in 0..n {
    let (f, ctrl) = ManualSlotFut::new(Ok::<usize, ()>(idx * 5));
    try_ctrls.push(ctrl);
    try_fut.push(f);
  }

  let mut fut = core_pin::pin!(try_join_all(try_fut));
  assert!(fut.as_mut().poll(&mut cx).is_pending());
  let mut try_done = None;
  for step in 0..n {
    let slot = (step * 17) % n;
    try_ctrls[slot].ready.set(true);
    if let Some(w) = try_ctrls[slot].waker.borrow_mut().take() {
      w.wake();
    }
    if let Poll::Ready(res) = fut.as_mut().poll(&mut cx) {
      try_done = Some(res);
    }
  }
  let try_want: Vec<usize> = (0..n).map(|i| i * 5).collect();
  assert_eq!(try_done, Some(Ok(try_want)));
  let total_try_polls: usize = try_ctrls.iter().map(|c| c.poll_cnt.get()).sum();
  assert_eq!(total_try_polls, 2 * n);
}

#[test]
fn ur4_01_small_concurrency_avoids_16_slot_inline_stack_bloat() {
  let inline_budget_16 = 16 * mem::size_of::<Option<BigFut>>();
  let f_all = join_all([BigFut([0; 4096])]);
  let f_wave = join_wave([BigFut([0; 4096])], 1);
  let f_try = try_join_all([BigResultFut([0; 4096])]);
  let f_vec = join_all(Vec::<BigFut>::new());

  assert!(
    mem::size_of_val(&f_all) * 4 < inline_budget_16,
    "join_all frame {} must stay far below 16-slot budget {inline_budget_16}",
    mem::size_of_val(&f_all)
  );
  assert!(
    mem::size_of_val(&f_wave) * 4 < inline_budget_16,
    "join_wave frame {} must stay far below 16-slot budget {inline_budget_16}",
    mem::size_of_val(&f_wave)
  );
  assert!(
    mem::size_of_val(&f_try) * 4 < inline_budget_16,
    "try_join_all frame {} must stay far below 16-slot budget {inline_budget_16}",
    mem::size_of_val(&f_try)
  );
  assert!(
    mem::size_of_val(&f_vec) < 1024,
    "heap-backed driver frame {} should not embed F inline",
    mem::size_of_val(&f_vec)
  );
  assert_eq!(block_on(f_all), vec![4096]);
  assert_eq!(block_on(f_wave), vec![4096]);
  assert_eq!(block_on(f_try), Ok(vec![4096]));
  assert!(block_on(f_vec).is_empty());
}

#[test]
fn ur4_01_join_wave_caps_inflated_size_hint_without_oom() {
  let iter = HugeHintIter {
    next_val: 0,
    limit: 5,
  };
  assert_eq!(block_on(join_wave(iter, 2)), vec![0, 1, 2, 3, 4]);
}
