//! Behavior of the four-level timing wheel and the timer primitives.
//!
//! Wheel-only tests drive [`TimerWheel`] with pinned [`TimerNode`] values and a
//! no-op waker, so every assertion about a boundary or a skip is exact. The
//! context tests poll real futures through a manual context and move a purely
//! deterministic clock, so no test sleeps on the host wall clock.

#![expect(
  clippy::disallowed_methods,
  reason = "the test crosses a real thread boundary to exercise cross-core wake paths"
)]
use std::{
  cell::{Cell, RefCell},
  future::{Future, pending, poll_fn, ready},
  io,
  mem::forget,
  num::NonZeroU64,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::{Context, Poll, RawWaker, RawWakerVTable, Waker},
  thread,
  time::{Duration, Instant},
};

use hio_trait::{IoError, ReclaimHook};

use super::*;
use crate::{CoreContext, ExecError, spawn_local, try_spawn_local};

/// Nodes used by the same-millisecond batch test.
#[cfg(miri)]
const BATCH_CNT: usize = 64;
/// Nodes used by the same-millisecond batch test.
#[cfg(not(miri))]
const BATCH_CNT: usize = 500;

/// Operations used by the randomized wheel test.
#[cfg(miri)]
const RAND_OP_CNT: usize = 120;
/// Operations used by the randomized wheel test.
#[cfg(not(miri))]
const RAND_OP_CNT: usize = 2_000;

/// Operations used by the randomized sleep-drop test.
#[cfg(miri)]
const RAND_SLEEP_OP_CNT: usize = 120;
/// Operations used by the randomized sleep-drop test.
#[cfg(not(miri))]
const RAND_SLEEP_OP_CNT: usize = 1_000;

// ---------------------------------------------------------------------------
// Wheel helpers
// ---------------------------------------------------------------------------

/// Pointer type alias that keeps the helper signatures short.
type NonNullNode = NonNull<TimerNode>;

/// Returns the pinned node address of a boxed node.
fn raw_node(node: &Pin<Box<TimerNode>>) -> NonNullNode {
  NonNull::from(&**node)
}

/// Arms `node` at the current wheel clock.
fn arm_node(wheel: &mut TimerWheel, node: NonNullNode) -> bool {
  // SAFETY: the caller keeps the node pinned and unlinked from every wheel.
  let (armed, old) = unsafe { wheel.arm(node, Waker::noop().clone()) };
  drop(old);
  armed
}

/// Disarms `node`, ignoring a node that is already unlinked.
fn disarm_node(wheel: &mut TimerWheel, node: NonNullNode) {
  // SAFETY: the caller keeps the node pinned, and its slot index names this
  // wheel or `UNLINKED`.
  let old = unsafe { wheel.disarm(node) };
  drop(old);
}

/// Advances `wheel` and drops the fired wakers at once.
fn advance(wheel: &mut TimerWheel, now_ns: u64) -> usize {
  let mut waker_li = Vec::new();
  let fired = wheel.advance_into(now_ns, &mut waker_li);
  waker_li.clear();
  fired
}

/// Advances a wheel by whole ticks.
fn advance_tick(wheel: &mut TimerWheel, tick: u64) -> usize {
  advance(wheel, tick.saturating_mul(NS_PER_TICK))
}

// ---------------------------------------------------------------------------
// Waker helpers
// ---------------------------------------------------------------------------

/// Payload byte of the first token waker.
static TOKEN_ZERO: u8 = 0;
/// Payload byte of the second token waker.
static TOKEN_ONE: u8 = 1;

/// Clones a token waker, keeping its payload.
///
/// # Safety
///
/// `data` must be a token payload created by [`token_waker`].
unsafe fn token_clone(data: *const ()) -> RawWaker {
  RawWaker::new(data, &TOKEN_VTABLE)
}

/// Ignores a wake of a token waker.
///
/// # Safety
///
/// `data` must be a token payload created by [`token_waker`].
unsafe fn token_wake(_data: *const ()) {}

/// Ignores a borrowed wake of a token waker.
///
/// # Safety
///
/// `data` must be a token payload created by [`token_waker`].
unsafe fn token_wake_ref(_data: *const ()) {}

/// Ignores the drop of a token waker.
///
/// # Safety
///
/// `data` must be a token payload created by [`token_waker`].
unsafe fn token_drop(_data: *const ()) {}

/// Vtable whose payload is a static byte and owns no state.
static TOKEN_VTABLE: RawWakerVTable =
  RawWakerVTable::new(token_clone, token_wake, token_wake_ref, token_drop);

/// Builds a token waker that differs from the other tag only in its payload.
fn token_waker(tag: usize) -> Waker {
  let data = if tag == 0 {
    NonNull::from(&TOKEN_ZERO)
  } else {
    NonNull::from(&TOKEN_ONE)
  };
  // SAFETY: every vtable function ignores the payload and owns no state.
  unsafe {
    Waker::from_raw(RawWaker::new(
      data.cast::<()>().as_ptr().cast_const(),
      &TOKEN_VTABLE,
    ))
  }
}

/// State behind a waker whose last reference drops a victim sleep.
struct HookState {
  /// Boxed victim sleep, reclaimed when the last waker reference drops.
  victim: *mut Sleep,
  /// Number of live waker references.
  live: Cell<u32>,
  /// Whether the victim was already dropped.
  dropped: Cell<bool>,
}

/// Clones a hook waker and counts the new reference.
///
/// # Safety
///
/// `data` must point to a live `HookState` owned by this test.
unsafe fn hook_clone(data: *const ()) -> RawWaker {
  // SAFETY: `data` points to a live `HookState` owned by this test.
  let state = unsafe { &*data.cast::<HookState>() };
  state.live.set(state.live.get() + 1);
  RawWaker::new(data, &HOOK_VTABLE)
}

/// Releases one hook waker reference and drops the victim on the last one.
///
/// # Safety
///
/// `data` must point to a live `HookState`, and the caller must own one live
/// reference to it.
unsafe fn hook_release(data: *const ()) {
  // SAFETY: `data` points to a live `HookState` owned by this test.
  let state = unsafe { &*data.cast::<HookState>() };
  let next = state.live.get() - 1;
  state.live.set(next);
  if next != 0 {
    return;
  }
  let victim = state.victim;
  // SAFETY: the last reference reclaims the leaked state exactly once.
  let state = unsafe { Box::from_raw(data.cast_mut().cast::<HookState>()) };
  let drop_victim = !state.dropped.replace(true);
  drop(state);
  if drop_victim {
    // SAFETY: `victim` came from `Box::into_raw` and is dropped exactly once.
    drop(unsafe { Box::from_raw(victim) });
  }
}

/// Wakes a hook waker, consuming its reference.
///
/// # Safety
///
/// The caller must own one live reference to the `HookState` behind `data`.
unsafe fn hook_wake(data: *const ()) {
  // SAFETY: the caller owns one reference, which this wake consumes.
  unsafe { hook_release(data) };
}

/// Ignores a borrowed wake of a hook waker.
///
/// # Safety
///
/// `data` must point to a live `HookState` owned by this test.
unsafe fn hook_wake_ref(_data: *const ()) {}

/// Ignores the drop of a hook waker; the release path owns the payload.
///
/// # Safety
///
/// The caller must own one live reference to the `HookState` behind `data`.
unsafe fn hook_drop(data: *const ()) {
  // SAFETY: dropping the waker releases exactly one reference.
  unsafe { hook_release(data) };
}

/// Vtable of a waker whose last reference drops a victim sleep.
static HOOK_VTABLE: RawWakerVTable =
  RawWakerVTable::new(hook_clone, hook_wake, hook_wake_ref, hook_drop);

/// Builds a waker owning one reference to a fresh hook state.
fn hook_waker(victim: *mut Sleep) -> Waker {
  let state = Box::into_raw(Box::new(HookState {
    victim,
    live: Cell::new(1),
    dropped: Cell::new(false),
  }));
  // SAFETY: `state` is leaked and stays live until the last reference releases
  // it through `hook_release`.
  unsafe { Waker::from_raw(RawWaker::new(state.cast::<()>().cast_const(), &HOOK_VTABLE)) }
}

/// Polls `fut` once with `waker`.
fn poll_fut<F: Future>(fut: Pin<&mut F>, waker: &Waker) -> Poll<F::Output> {
  let mut cx = Context::from_waker(waker);
  fut.poll(&mut cx)
}

/// Polls a boxed sleep once with `waker`, which pins it at its box address.
fn poll_box(sleep_box: &mut Box<Sleep>, waker: &Waker) -> Poll<()> {
  // SAFETY: the box keeps the sleep at a fixed address for its whole life.
  let mut pinned = unsafe { Pin::new_unchecked(&mut **sleep_box) };
  poll_fut(pinned.as_mut(), waker)
}

/// Deterministic linear congruential step for the randomized test.
fn lcg_next(state: &mut u64) -> u64 {
  *state = state
    .wrapping_mul(6_364_136_223_846_793_005)
    .wrapping_add(1_442_695_040_888_963_407);
  *state
}

// ---------------------------------------------------------------------------
// Wheel layout and boundaries
// ---------------------------------------------------------------------------

#[test]
fn empty_wheel_has_no_deadline() {
  let wheel = TimerWheel::new(0);
  assert!(wheel.is_empty());
  assert!(wheel.next_deadline_ns().is_none());
}

#[test]
fn level_boundary_precision() {
  let boundary_tick_li = [
    1,
    63,
    64,
    4095,
    4096,
    262_143,
    262_144,
    WHEEL_SPAN - 1,
    WHEEL_SPAN,
  ];
  for tick in boundary_tick_li {
    let deadline_ns = tick * NS_PER_TICK;
    let mut wheel = TimerWheel::new(0);
    let node = Box::pin(TimerNode::new(deadline_ns));
    assert!(arm_node(&mut wheel, raw_node(&node)), "tick {tick}");
    assert_eq!(advance(&mut wheel, deadline_ns - 1), 0, "tick {tick}");
    assert!(!node.is_fired(), "tick {tick} must not fire early");
    assert_eq!(advance(&mut wheel, deadline_ns), 1, "tick {tick}");
    assert!(node.is_fired(), "tick {tick} must fire at its deadline");
    assert!(wheel.next_deadline_ns().is_none());
  }
}

#[test]
fn ultra_long_replay() {
  let deadline_tick = 3 * WHEEL_SPAN + 12_345;
  let deadline_ns = deadline_tick * NS_PER_TICK;

  let mut wheel = TimerWheel::new(0);
  let node = Box::pin(TimerNode::new(deadline_ns));
  assert!(arm_node(&mut wheel, raw_node(&node)));
  let step_ns = (WHEEL_SPAN / 2) * NS_PER_TICK;
  let mut now_ns = 0;
  while now_ns + step_ns < deadline_ns {
    now_ns += step_ns;
    assert_eq!(advance(&mut wheel, now_ns), 0, "step at {now_ns}");
    assert!(!node.is_fired());
  }
  assert_eq!(advance(&mut wheel, deadline_ns - 1), 0);
  assert!(!node.is_fired());
  assert_eq!(advance(&mut wheel, deadline_ns), 1);
  assert!(node.is_fired());

  let mut jump_wheel = TimerWheel::new(0);
  let jump_node = Box::pin(TimerNode::new(deadline_ns));
  assert!(arm_node(&mut jump_wheel, raw_node(&jump_node)));
  assert_eq!(advance(&mut jump_wheel, deadline_ns - 1), 0);
  assert!(!jump_node.is_fired());
  assert_eq!(advance(&mut jump_wheel, deadline_ns), 1);
  assert!(jump_node.is_fired());
}

#[test]
fn ultra_long_no_short_churn() {
  let mut wheel = TimerWheel::new(0);
  assert_eq!(advance_tick(&mut wheel, 1), 0);

  let ultra = Box::pin(TimerNode::new(2 * WHEEL_SPAN * NS_PER_TICK));
  assert!(arm_node(&mut wheel, raw_node(&ultra)));

  let short_tick_li = [2, 10, 64];
  let short_li: Vec<_> = short_tick_li
    .iter()
    .map(|&tick| Box::pin(TimerNode::new(tick * NS_PER_TICK)))
    .collect();
  for node in &short_li {
    assert!(arm_node(&mut wheel, raw_node(node)));
  }

  assert_eq!(advance_tick(&mut wheel, 64), 3);
  assert!(short_li.iter().all(|node| node.is_fired()));
  assert!(!ultra.is_fired());
  assert!(ultra.is_armed(), "the ultra-long timer stays linked");
  assert_eq!(
    wheel.next_deadline_ns(),
    Some(WHEEL_SPAN * NS_PER_TICK),
    "short ticks must not detach and re-insert the clamped timer",
  );
  // Drop the wheel while the surviving node is still alive.
  drop(wheel);
}

#[test]
fn next_deadline_skip_empty() {
  let mut wheel = TimerWheel::new(0);
  let late = Box::pin(TimerNode::new(5000 * NS_PER_TICK));
  let early = Box::pin(TimerNode::new(50 * NS_PER_TICK));

  assert!(arm_node(&mut wheel, raw_node(&late)));
  // The coarse slot of 5000 ticks starts at 4096 ticks, which is the moment the
  // wheel actually needs to cascade it.
  assert_eq!(wheel.next_deadline_ns(), Some(4096 * NS_PER_TICK));

  assert!(arm_node(&mut wheel, raw_node(&early)));
  assert_eq!(wheel.next_deadline_ns(), Some(50 * NS_PER_TICK));

  disarm_node(&mut wheel, raw_node(&early));
  assert_eq!(wheel.next_deadline_ns(), Some(4096 * NS_PER_TICK));

  assert_eq!(advance_tick(&mut wheel, 50), 0);
  assert_eq!(advance_tick(&mut wheel, 5000), 1);
  assert!(late.is_fired());
  assert!(wheel.next_deadline_ns().is_none());
  assert!(wheel.is_empty());
}

#[test]
fn clear_resets_cached_next_deadline() {
  let mut wheel = TimerWheel::new(0);
  let lane = Box::pin(TimerNode::new(250_000));
  let coarse = Box::pin(TimerNode::new(100 * NS_PER_TICK));
  assert!(arm_node(&mut wheel, raw_node(&lane)));
  assert!(arm_node(&mut wheel, raw_node(&coarse)));
  assert_eq!(wheel.next_deadline_ns(), Some(250_000));

  let mut waker_li = Vec::new();
  wheel.clear(&mut waker_li);
  assert!(wheel.is_empty());
  assert_eq!(wheel.next_deadline_ns(), None);
}

#[test]
fn same_ms_batch_fire() {
  let mut wheel = TimerWheel::new(0);
  let deadline_ns = 100 * NS_PER_TICK;
  let mut node_li = Vec::with_capacity(BATCH_CNT);
  for _ in 0..BATCH_CNT {
    let node = Box::pin(TimerNode::new(deadline_ns));
    assert!(arm_node(&mut wheel, raw_node(&node)));
    node_li.push(node);
  }
  assert_eq!(advance(&mut wheel, deadline_ns), BATCH_CNT);
  assert!(node_li.iter().all(|node| node.is_fired()));
  assert!(wheel.next_deadline_ns().is_none());
}

#[test]
fn aligned_deadline_mixed_level() {
  // A deadline aligned to a coarse slot can be armed from two cursor
  // positions and still land in the same slot: both nodes occupy level 2 slot
  // 32 and fire together at the aligned tick.
  let deadline_tick = 1 << 17;
  let deadline_ns = deadline_tick * NS_PER_TICK;
  let mut wheel = TimerWheel::new(0);

  let coarse = Box::pin(TimerNode::new(deadline_ns));
  assert!(arm_node(&mut wheel, raw_node(&coarse)));
  assert_eq!(advance_tick(&mut wheel, deadline_tick - 64), 0);

  let fine = Box::pin(TimerNode::new(deadline_ns));
  assert!(arm_node(&mut wheel, raw_node(&fine)));
  assert_eq!(advance_tick(&mut wheel, deadline_tick), 2);
  assert!(coarse.is_fired());
  assert!(fine.is_fired());
  assert!(wheel.next_deadline_ns().is_none());
}

#[test]
fn aligned_span_deadline_mixed_level() {
  // A deadline exactly one span ahead is clamped into the last level's slot 0
  // when armed at the origin; armed just before the span boundary it lands in
  // that same slot. Both replay and fire together at the span boundary.
  let deadline_tick = WHEEL_SPAN;
  let deadline_ns = deadline_tick * NS_PER_TICK;
  let mut wheel = TimerWheel::new(0);

  let coarse = Box::pin(TimerNode::new(deadline_ns));
  assert!(arm_node(&mut wheel, raw_node(&coarse)));
  assert_eq!(advance_tick(&mut wheel, deadline_tick - 64), 0);

  let fine = Box::pin(TimerNode::new(deadline_ns));
  assert!(arm_node(&mut wheel, raw_node(&fine)));
  assert_eq!(advance_tick(&mut wheel, deadline_tick), 2);
  assert!(coarse.is_fired());
  assert!(fine.is_fired());
  assert!(wheel.is_empty());
}

#[test]
fn random_insert_and_drop_miri() {
  let seed_li = [
    0x2545_f491_4f6c_dd1d_u64,
    0x9e37_79b9_7f4a_7c15,
    0x5851_f42d_4c95_7f2d,
  ];
  for seed in seed_li {
    let mut wheel = TimerWheel::new(0);
    let mut node_li: Vec<Pin<Box<TimerNode>>> = Vec::new();
    let mut state = seed;
    for _ in 0..RAND_OP_CNT {
      match lcg_next(&mut state) % 3 {
        0 => {
          let offset_tick = 1 + lcg_next(&mut state) % (4 * WHEEL_SPAN);
          let deadline_tick = wheel.elapsed_tick().saturating_add(offset_tick);
          let node = Box::pin(TimerNode::new(deadline_tick.saturating_mul(NS_PER_TICK)));
          assert!(arm_node(&mut wheel, raw_node(&node)));
          node_li.push(node);
        }
        1 => {
          if node_li.is_empty() {
            continue;
          }
          let idx = (lcg_next(&mut state) as usize) % node_li.len();
          disarm_node(&mut wheel, raw_node(&node_li[idx]));
        }
        _ => {
          let delta_tick = 1 + lcg_next(&mut state) % WHEEL_SPAN;
          let now_ns = wheel
            .now_ns()
            .saturating_add(delta_tick.saturating_mul(NS_PER_TICK));
          advance(&mut wheel, now_ns);
        }
      }
      assert!(wheel.next_deadline_ns().is_some() == !wheel.is_empty());
    }
    for node in &node_li {
      disarm_node(&mut wheel, raw_node(node));
    }
    assert!(wheel.is_empty());
    assert!(wheel.next_deadline_ns().is_none());
  }
}

// ---------------------------------------------------------------------------
// Sleep and context lifetime
// ---------------------------------------------------------------------------

#[test]
fn sleep_outlive_ctx_drop() {
  let ctx1 = CoreContext::with_now_ns(0);
  let ctx2 = CoreContext::with_now_ns(0);
  let noop = Waker::noop();
  let mut sleep_fut = pin!(sleep(Duration::from_millis(10)));

  {
    let _guard = ctx1.enter();
    assert!(poll_fut(sleep_fut.as_mut(), noop).is_pending());
    assert!(sleep_fut.node().is_some_and(TimerNode::is_armed));
  }
  drop(ctx1);
  assert!(
    !sleep_fut.node().is_some_and(TimerNode::is_armed),
    "context drop must unlink the surviving node"
  );

  {
    let _guard = ctx2.enter();
    assert!(poll_fut(sleep_fut.as_mut(), noop).is_pending());
    let deadline_ns = ctx2
      .next_deadline_ns()
      .expect("re-armed on the new context");
    ctx2.advance_time(deadline_ns);
    assert!(poll_fut(sleep_fut.as_mut(), noop).is_ready());
  }
}

#[test]
fn sleep_waker_replace_and_zero_dur() {
  let ctx = CoreContext::with_now_ns(0);
  {
    let _guard = ctx.enter();
    let mut zero_fut = pin!(sleep(Duration::ZERO));
    assert!(poll_fut(zero_fut.as_mut(), Waker::noop()).is_ready());
    assert!(!zero_fut.node().is_some_and(TimerNode::is_armed));

    let mut past_fut = pin!(sleep_until(Deadline::Ns(0)));
    assert!(poll_fut(past_fut.as_mut(), Waker::noop()).is_ready());

    let mut wake_fut = pin!(sleep(Duration::from_millis(10)));
    assert!(poll_fut(wake_fut.as_mut(), &token_waker(0)).is_pending());
    // A different payload yields a different waker, so the stored one is
    // replaced instead of kept.
    assert!(poll_fut(wake_fut.as_mut(), &token_waker(1)).is_pending());
    assert!(wake_fut.node().is_some_and(TimerNode::is_armed));
    assert_eq!(ctx.next_deadline_ns(), Some(10 * NS_PER_TICK));
    ctx.advance_time(10 * NS_PER_TICK);
    assert!(poll_fut(wake_fut.as_mut(), &token_waker(1)).is_ready());
  }

  let past_ctx = CoreContext::with_now_ns(5_000_000);
  {
    let _guard = past_ctx.enter();
    let mut past_fut = pin!(sleep_until(Deadline::Ns(1)));
    assert!(poll_fut(past_fut.as_mut(), Waker::noop()).is_ready());
  }
}

#[test]
fn sleep_node_is_unmaterialized_until_polled() {
  let ctx = CoreContext::with_now_ns(0);
  let _guard = ctx.enter();
  let mut sleep_fut = pin!(sleep(Duration::from_millis(10)));
  assert!(
    sleep_fut.node().is_none(),
    "a sleep that was never polled owns no timer node"
  );
  assert_eq!(ctx.next_deadline_ns(), None);

  // A timeout whose inner future is ready never polls its sleep, so it must
  // neither materialize a node nor touch the wheel.
  let mut ready_fut = pin!(timeout(Duration::from_millis(10), async {}));
  assert!(poll_fut(ready_fut.as_mut(), Waker::noop()).is_ready());
  assert_eq!(ctx.next_deadline_ns(), None);

  assert!(poll_fut(sleep_fut.as_mut(), Waker::noop()).is_pending());
  assert!(sleep_fut.node().is_some());
}

#[test]
fn u64_max_deadline_fire() {
  let ctx = CoreContext::with_now_ns(0);
  let _guard = ctx.enter();
  let mut max_deadline = pin!(sleep_until(Deadline::Ns(u64::MAX)));
  let mut max_dur = pin!(sleep(Duration::MAX));
  assert!(poll_fut(max_deadline.as_mut(), Waker::noop()).is_pending());
  assert!(poll_fut(max_dur.as_mut(), Waker::noop()).is_pending());

  // The ceiling tick of `u64::MAX` is one past the floor tick of `u64::MAX - 1`,
  // so neither wait may fire before the maximum reading.
  ctx.advance_time(u64::MAX - 1);
  assert!(poll_fut(max_deadline.as_mut(), Waker::noop()).is_pending());
  assert!(poll_fut(max_dur.as_mut(), Waker::noop()).is_pending());

  ctx.advance_time(u64::MAX);
  assert!(poll_fut(max_deadline.as_mut(), Waker::noop()).is_ready());
  assert!(poll_fut(max_dur.as_mut(), Waker::noop()).is_ready());
}

#[test]
fn random_sleep_drop_miri() {
  let seed_li = [
    0x2545_f491_4f6c_dd1d_u64,
    0x9e37_79b9_7f4a_7c15,
    0x5851_f42d_4c95_7f2d,
  ];
  for seed in seed_li {
    let ctx = CoreContext::with_now_ns(0);
    {
      let _guard = ctx.enter();
      let mut sleep_li: Vec<Box<Sleep>> = Vec::new();
      let mut state = seed;
      let mut now_ns = 0u64;
      for _ in 0..RAND_SLEEP_OP_CNT {
        match lcg_next(&mut state) % 4 {
          0 => {
            let tick = 1 + lcg_next(&mut state) % (2 * WHEEL_SPAN);
            let mut sleep_box = Box::new(sleep(Duration::from_nanos(tick * NS_PER_TICK)));
            let _ = poll_box(&mut sleep_box, Waker::noop());
            sleep_li.push(sleep_box);
          }
          1 => {
            if let Some(sleep_box) = sleep_li.last_mut() {
              let _ = poll_box(sleep_box, Waker::noop());
            }
          }
          2 => {
            if !sleep_li.is_empty() {
              let idx = (lcg_next(&mut state) as usize) % sleep_li.len();
              drop(sleep_li.swap_remove(idx));
            }
          }
          _ => {
            now_ns = now_ns.saturating_add((1 + lcg_next(&mut state) % WHEEL_SPAN) * NS_PER_TICK);
            ctx.advance_time(now_ns);
          }
        }
      }
      drop(sleep_li);
      assert!(ctx.next_deadline_ns().is_none());
    }
  }
}

#[test]
fn timeout_ready_and_elapsed() {
  let ctx = CoreContext::with_now_ns(0);
  {
    let _guard = ctx.enter();
    let mut fast = pin!(timeout(Duration::from_secs(1), ready(7u32)));
    assert_eq!(poll_fut(fast.as_mut(), Waker::noop()), Poll::Ready(Ok(7)));
    assert!(
      ctx.next_deadline_ns().is_none(),
      "a ready future must not arm the wheel"
    );

    let mut slow = pin!(timeout(Duration::from_millis(10), pending::<u32>()));
    assert!(poll_fut(slow.as_mut(), Waker::noop()).is_pending());
    ctx.advance_time(10 * NS_PER_TICK);
    let out = poll_fut(slow.as_mut(), Waker::noop());
    let Poll::Ready(Err(elapsed)) = out else {
      panic!("the slow future must time out");
    };
    assert_eq!(
      IoError::from(io::Error::from(elapsed)).kind(),
      io::ErrorKind::TimedOut
    );

    let anchor = Instant::now();
    ctx.set_clock_anchor(anchor, 0);
    let target = anchor + Duration::from_millis(20);
    let mut instant_fut = pin!(timeout_at(target, pending::<u32>()));
    assert!(poll_fut(instant_fut.as_mut(), Waker::noop()).is_pending());
    assert_eq!(ctx.next_deadline_ns(), Some(20 * NS_PER_TICK));
    ctx.advance_time(20 * NS_PER_TICK);
    assert!(matches!(
      poll_fut(instant_fut.as_mut(), Waker::noop()),
      Poll::Ready(Err(_))
    ));
  }
}

#[test]
fn timeout_late_ready_disarm() {
  let ctx = CoreContext::with_now_ns(0);
  let _guard = ctx.enter();
  let ready_flag = Rc::new(Cell::new(false));
  let inner = {
    let ready_flag = Rc::clone(&ready_flag);
    poll_fn(move |_| {
      if ready_flag.get() {
        Poll::Ready(7u32)
      } else {
        Poll::Pending
      }
    })
  };
  let mut fut = pin!(timeout(Duration::from_millis(10), inner));
  assert!(poll_fut(fut.as_mut(), Waker::noop()).is_pending());
  assert!(
    ctx.next_deadline_ns().is_some(),
    "the pending inner future arms the sleep"
  );

  ready_flag.set(true);
  assert_eq!(poll_fut(fut.as_mut(), Waker::noop()), Poll::Ready(Ok(7)));
  assert!(
    ctx.next_deadline_ns().is_none(),
    "a late ready must disarm the sleep before the timeout drops",
  );
}

#[test]
fn interval_cadence_and_catchup() {
  let ctx = CoreContext::with_now_ns(0);
  let mut itv = interval(Duration::from_millis(100));
  {
    let _guard = ctx.enter();
    {
      let mut fut = pin!(itv.tick());
      assert!(poll_fut(fut.as_mut(), Waker::noop()).is_pending());
      assert_eq!(ctx.next_deadline_ns(), Some(64 * NS_PER_TICK));
      ctx.advance_time(100 * NS_PER_TICK);
      assert_eq!(
        poll_fut(fut.as_mut(), Waker::noop()),
        Poll::Ready(100 * NS_PER_TICK)
      );
    }
    {
      let mut fut = pin!(itv.tick());
      assert!(poll_fut(fut.as_mut(), Waker::noop()).is_pending());
      assert_eq!(ctx.next_deadline_ns(), Some(192 * NS_PER_TICK));
      ctx.advance_time(200 * NS_PER_TICK);
      assert_eq!(
        poll_fut(fut.as_mut(), Waker::noop()),
        Poll::Ready(200 * NS_PER_TICK)
      );
    }
    {
      // The caller stalls past two periods; the tick returns the current
      // reading once instead of burst-firing the missed ones.
      let mut fut = pin!(itv.tick());
      assert!(poll_fut(fut.as_mut(), Waker::noop()).is_pending());
      ctx.advance_time(550 * NS_PER_TICK);
      assert_eq!(
        poll_fut(fut.as_mut(), Waker::noop()),
        Poll::Ready(550 * NS_PER_TICK)
      );
    }
    {
      // The next deadline restarts one period after the stalled reading.
      let mut fut = pin!(itv.tick());
      assert!(poll_fut(fut.as_mut(), Waker::noop()).is_pending());
      assert_eq!(ctx.next_deadline_ns(), Some(640 * NS_PER_TICK));
    }
    assert_eq!(ctx.next_deadline_ns(), None, "a cancelled tick must disarm");
  }
  assert_eq!(itv.period(), Duration::from_millis(100));
  itv.reset();
}

#[test]
#[should_panic(expected = "interval period must not be zero")]
fn interval_zero_period_reject() {
  let _itv = interval(Duration::ZERO);
}

// ---------------------------------------------------------------------------
// Reclaim hooks
// ---------------------------------------------------------------------------

/// Hook that counts its invocations.
struct CountHook {
  /// Number of reclaimed ticks seen.
  cnt: Rc<Cell<usize>>,
}

impl ReclaimHook for CountHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Hook that registers a sibling on its first tick and drops it on its third.
struct StageHook {
  /// Number of reclaimed ticks seen.
  a_cnt: Rc<Cell<usize>>,
  /// Counter of the sibling hook.
  b_cnt: Rc<Cell<usize>>,
  /// Handle of the sibling hook.
  b_id: Rc<Cell<Option<ReclaimId>>>,
}

impl ReclaimHook for StageHook {
  fn on_reclaim(&self, _now_ns: u64) {
    let next = self.a_cnt.get() + 1;
    self.a_cnt.set(next);
    if next == 1 {
      let id = register_reclaim(Rc::new(CountHook {
        cnt: Rc::clone(&self.b_cnt),
      }));
      self.b_id.set(Some(id));
    } else if next == 3
      && let Some(id) = self.b_id.get()
    {
      unregister_reclaim(id);
    }
  }
}

#[test]
fn reclaim_1hz_and_reentrant() {
  assert_eq!(
    try_register_reclaim(Rc::new(CountHook {
      cnt: Rc::new(Cell::new(0))
    }))
    .err(),
    Some(ExecError::NoExecutor),
  );

  let ctx = CoreContext::with_now_ns(0);
  let _guard = ctx.enter();
  let a_cnt = Rc::new(Cell::new(0));
  let b_cnt = Rc::new(Cell::new(0));
  let b_id = Rc::new(Cell::new(None));
  let _id = ctx.register_reclaim(Rc::new(StageHook {
    a_cnt: Rc::clone(&a_cnt),
    b_cnt: Rc::clone(&b_cnt),
    b_id: Rc::clone(&b_id),
  }));
  assert_eq!(ctx.next_wakeup_ns(), Some(RECLAIM_INTERVAL_NS));

  let mut sleep_fut = pin!(sleep(Duration::from_millis(50)));
  assert!(poll_fut(sleep_fut.as_mut(), Waker::noop()).is_pending());
  assert_eq!(ctx.next_wakeup_ns(), Some(50 * NS_PER_TICK));
  assert_eq!(ctx.advance_time(50 * NS_PER_TICK).fired, 1);

  assert_eq!(ctx.advance_time(RECLAIM_INTERVAL_NS).reclaimed, 1);
  assert_eq!(a_cnt.get(), 1, "the first hook registered a sibling");
  assert_eq!(b_cnt.get(), 0, "the sibling waits for the next tick");

  assert_eq!(ctx.advance_time(2 * RECLAIM_INTERVAL_NS).reclaimed, 2);
  assert_eq!(a_cnt.get(), 2);
  assert_eq!(b_cnt.get(), 1);

  assert_eq!(
    ctx.advance_time(3 * RECLAIM_INTERVAL_NS).reclaimed,
    1,
    "a sibling unregistered inside a callback is skipped"
  );
  assert_eq!(a_cnt.get(), 3);
  assert_eq!(b_cnt.get(), 1);
}

// ---------------------------------------------------------------------------
// Re-entrant waker drop
// ---------------------------------------------------------------------------

#[test]
fn waker_drop_disarm_reentrant() {
  // The hook waker is consumed by advance_time, which drops the victim sleep.
  {
    let ctx = CoreContext::with_now_ns(0);
    let _guard = ctx.enter();
    let mut victim = Box::new(sleep(Duration::from_millis(100)));
    assert!(poll_box(&mut victim, Waker::noop()).is_pending());
    let victim_raw = Box::into_raw(victim);

    let mut probe = Box::new(sleep(Duration::from_millis(10)));
    let hook = hook_waker(victim_raw);
    assert!(poll_box(&mut probe, &hook).is_pending());
    drop(hook);
    assert_eq!(ctx.next_deadline_ns(), Some(10 * NS_PER_TICK));

    assert_eq!(ctx.advance_time(10 * NS_PER_TICK).fired, 1);
    assert_eq!(
      ctx.next_deadline_ns(),
      None,
      "the victim must be unlinked by the waker drop"
    );
    assert!(poll_box(&mut probe, Waker::noop()).is_ready());
  }

  // A dropped probe sleep disarms its node, drops the hook waker, and the victim
  // sleep then disarms itself from inside that destructor.
  {
    let ctx = CoreContext::with_now_ns(0);
    let _guard = ctx.enter();
    let mut victim = Box::new(sleep(Duration::from_millis(100)));
    assert!(poll_box(&mut victim, Waker::noop()).is_pending());
    let victim_raw = Box::into_raw(victim);

    let mut probe = Box::new(sleep(Duration::from_millis(10)));
    let hook = hook_waker(victim_raw);
    assert!(poll_box(&mut probe, &hook).is_pending());
    drop(hook);
    drop(probe);
    assert_eq!(ctx.next_deadline_ns(), None);
  }

  // The context drop clears the wheel and releases the hook waker afterwards.
  {
    let ctx = CoreContext::with_now_ns(0);
    let mut probe = Box::new(sleep(Duration::from_millis(10)));
    {
      let _guard = ctx.enter();
      let mut victim = Box::new(sleep(Duration::from_millis(100)));
      assert!(poll_box(&mut victim, Waker::noop()).is_pending());
      let victim_raw = Box::into_raw(victim);
      let hook = hook_waker(victim_raw);
      assert!(poll_box(&mut probe, &hook).is_pending());
      drop(hook);
    }
    drop(ctx);
    assert!(!probe.node().is_some_and(TimerNode::is_armed));
    drop(probe);
  }
}

// ---------------------------------------------------------------------------
// Context teardown
// ---------------------------------------------------------------------------

#[test]
fn forgotten_guard_context_drop_miri() {
  let ctx = CoreContext::with_now_ns(0);
  forget(ctx.enter());
  let _join = spawn_local(async {});
  let mut sleep_box = Box::new(sleep(Duration::from_millis(10)));
  assert!(poll_box(&mut sleep_box, Waker::noop()).is_pending());
  let _id = ctx.register_reclaim(Rc::new(CountHook {
    cnt: Rc::new(Cell::new(0)),
  }));

  drop(ctx);
  assert_eq!(
    try_spawn_local(async {}).err(),
    Some(ExecError::NoExecutor),
    "a forgotten guard must not keep a dying context entered",
  );
  assert!(!sleep_box.node().is_some_and(TimerNode::is_armed));
  drop(sleep_box);
}

thread_local! {
  /// Context holder registered before the core context TLS of one child thread.
  static EARLY_CTX: RefCell<Option<CoreContext>> = const { RefCell::new(None) };
  /// Context holder of the standalone sleep ordering tests.
  static CTX_SLOT: RefCell<Option<CoreContext>> = const { RefCell::new(None) };
  /// Standalone sleep holder of the standalone sleep ordering tests.
  static SLEEP_SLOT: RefCell<Option<Box<Sleep>>> = const { RefCell::new(None) };
}

/// Leaves a context with one suspended task in TLS when the child thread exits.
fn tls_exit_with_early_ctx() {
  // Register the holder first, so `CORE_MAP` and `CORE_CTX` are destroyed before
  // the context they describe.
  EARLY_CTX.with(|cell| {
    *cell.borrow_mut() = Some(CoreContext::with_now_ns(0));
  });
  EARLY_CTX.with(|cell| {
    let cell = cell.borrow();
    let ctx = cell.as_ref().expect("early context");
    let _guard = ctx.enter();
    let _join = spawn_local(async {
      sleep(Duration::from_millis(10)).await;
    });
    assert_eq!(ctx.drive_budget(1).polled, 1);
    assert!(
      ctx.next_deadline_ns().is_some(),
      "the task must stay suspended with its sleep armed"
    );
  });
}

/// Stores and arms one standalone sleep against the context held in TLS.
fn arm_tls_sleep() {
  CTX_SLOT.with(|slot| {
    let cell = slot.borrow();
    let ctx = cell.as_ref().expect("context");
    let _guard = ctx.enter();
    SLEEP_SLOT.with(|slot| {
      *slot.borrow_mut() = Some(Box::new(sleep(Duration::from_millis(10))));
    });
    SLEEP_SLOT.with(|slot| {
      let mut slot = slot.borrow_mut();
      let sleep_box = slot.as_mut().expect("sleep");
      assert!(poll_box(sleep_box, Waker::noop()).is_pending());
    });
    assert!(
      ctx.next_deadline_ns().is_some(),
      "the standalone sleep must arm"
    );
  });
}

/// The sleep holder is registered before the context holder, and both are
/// registered before `CORE_MAP`, so the context drops first, once the registry
/// is already gone.
fn tls_exit_sleep_before_ctx() {
  SLEEP_SLOT.with(|slot| assert!(slot.borrow().is_none()));
  CTX_SLOT.with(|slot| assert!(slot.borrow().is_none()));
  CTX_SLOT.with(|slot| {
    *slot.borrow_mut() = Some(CoreContext::with_now_ns(0));
  });
  arm_tls_sleep();
}

/// The sleep holder is registered after the context holder, and both are
/// registered before `CORE_MAP`, so the sleep drops first, once the registry is
/// already gone.
fn tls_exit_sleep_after_ctx() {
  CTX_SLOT.with(|slot| assert!(slot.borrow().is_none()));
  SLEEP_SLOT.with(|slot| assert!(slot.borrow().is_none()));
  CTX_SLOT.with(|slot| {
    *slot.borrow_mut() = Some(CoreContext::with_now_ns(0));
  });
  arm_tls_sleep();
}

#[test]
fn tls_exit_task_and_standalone_sleep_miri() {
  thread::spawn(tls_exit_with_early_ctx).join().unwrap();
  thread::spawn(tls_exit_sleep_before_ctx).join().unwrap();
  thread::spawn(tls_exit_sleep_after_ctx).join().unwrap();
}

#[test]
fn sub_ms_exact_precision() {
  let mut wheel = TimerWheel::new(0);
  let n1 = Box::pin(TimerNode::new(150_000));
  let n2 = Box::pin(TimerNode::new(350_000));
  let n3 = Box::pin(TimerNode::new(1_500_000));

  assert!(arm_node(&mut wheel, raw_node(&n1)));
  assert!(arm_node(&mut wheel, raw_node(&n2)));
  assert!(arm_node(&mut wheel, raw_node(&n3)));
  assert_eq!(wheel.next_deadline_ns(), Some(150_000));

  assert_eq!(advance(&mut wheel, 149_999), 0);
  assert!(!n1.is_fired());
  assert_eq!(wheel.next_deadline_ns(), Some(150_000));

  assert_eq!(advance(&mut wheel, 150_000), 1);
  assert!(n1.is_fired());
  assert_eq!(wheel.next_deadline_ns(), Some(350_000));

  disarm_node(&mut wheel, raw_node(&n2));
  assert_eq!(wheel.next_deadline_ns(), Some(1_000_000));

  assert_eq!(advance(&mut wheel, 1_000_000), 0);
  assert!(!n3.is_fired());
  assert_eq!(wheel.next_deadline_ns(), Some(1_500_000));

  assert_eq!(advance(&mut wheel, 1_500_000), 1);
  assert!(n3.is_fired());
  assert!(wheel.is_empty());
  assert_eq!(wheel.next_deadline_ns(), None);
}

#[test]
fn batch_cascade_crosses_every_level() {
  let mut wheel = TimerWheel::new(0);
  // One deadline per level: Level 0 (bit 0), Level 1 (bit 6), Level 2 (bit 12)
  // and Level 3 (bit 23). One advance must detach and redistribute all of them.
  let tick_li = [1u64, 64, 4096, WHEEL_SPAN - 1];
  let node_li: Vec<_> = tick_li
    .iter()
    .map(|&tick| Box::pin(TimerNode::new(tick * NS_PER_TICK)))
    .collect();
  for node in &node_li {
    assert!(arm_node(&mut wheel, raw_node(node)));
  }

  // The earliest deadlines fire first while the deepest node stays linked.
  assert_eq!(advance(&mut wheel, 64 * NS_PER_TICK), 2);
  assert!(node_li[0].is_fired());
  assert!(node_li[1].is_fired());
  assert!(!node_li[2].is_fired());
  assert!(!node_li[3].is_fired());

  // A single advance to the last deadline drains the remaining two levels.
  let fired = advance(&mut wheel, (WHEEL_SPAN - 1) * NS_PER_TICK);
  assert_eq!(fired, 2);
  assert!(node_li[2].is_fired());
  assert!(node_li[3].is_fired());
  assert!(wheel.is_empty());
  assert_eq!(wheel.next_deadline_ns(), None);
}

/// Timers armed on one tick by the thousand-timer batch test.
#[cfg(not(miri))]
const SAME_TICK_CNT: usize = 1000;
/// Reduced batch that still fills several slots under Miri.
#[cfg(miri)]
const SAME_TICK_CNT: usize = 64;

#[test]
fn thousand_timer_on_one_tick_fire_once() {
  let mut wheel = TimerWheel::new(0);
  let deadline_tick = 100u64;
  let node_li: Vec<_> = (0..SAME_TICK_CNT)
    .map(|_| Box::pin(TimerNode::new(deadline_tick * NS_PER_TICK)))
    .collect();
  for node in &node_li {
    assert!(arm_node(&mut wheel, raw_node(node)));
  }
  // The wheel reports the slot that holds the bucket, which may lie up to one
  // Level 1 span before the exact deadline.
  assert!(wheel.next_deadline_ns().is_some());

  // One tick before the deadline nothing may fire.
  assert_eq!(advance(&mut wheel, (deadline_tick - 1) * NS_PER_TICK), 0);
  assert!(node_li.iter().all(|node| !node.is_fired()));

  // The whole bucket fires in one batch, and a repeated advance fires nothing.
  assert_eq!(
    advance(&mut wheel, deadline_tick * NS_PER_TICK),
    SAME_TICK_CNT
  );
  assert!(node_li.iter().all(|node| node.is_fired()));
  assert!(wheel.is_empty());
  assert_eq!(advance(&mut wheel, deadline_tick * NS_PER_TICK), 0);
}

#[test]
fn configurable_tick_preserves_layout_and_rounds_up() {
  let wheel = TimerWheel::with_tick_ns(0, NonZeroU64::new(250_000).unwrap());
  assert_eq!(wheel.tick_ns(), 250_000);
  assert_eq!(wheel.span_ns(), WHEEL_SPAN * 250_000);
  assert_eq!(
    TimerWheel::with_tick_ns(0, NS_PER_TICK_NZ).tick_ns(),
    NS_PER_TICK
  );
  drop(wheel);

  let mut wheel = TimerWheel::with_tick_ns(0, NonZeroU64::new(250_000).unwrap());
  // 50 µs is shorter than one tick, so it rides the exact nanosecond lane.
  let short = Box::pin(TimerNode::new(50_000));
  assert!(arm_node(&mut wheel, raw_node(&short)));
  assert_eq!(wheel.next_deadline_ns(), Some(50_000));
  assert_eq!(advance(&mut wheel, 49_999), 0);
  assert_eq!(advance(&mut wheel, 50_000), 1);
  assert!(short.is_fired());

  // 260 µs past the current reading lands in the wheel and never fires early.
  let long = Box::pin(TimerNode::new(310_000));
  assert!(arm_node(&mut wheel, raw_node(&long)));
  assert_eq!(advance(&mut wheel, 309_999), 0);
  assert!(!long.is_fired());
  assert_eq!(advance(&mut wheel, 310_000), 1);
  assert!(long.is_fired());
  assert!(wheel.is_empty());
}
