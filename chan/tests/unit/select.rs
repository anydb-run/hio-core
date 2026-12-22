//! Same-core wake-locality tests for `Select`, included from `src/select.rs`.

use std::{
  pin::pin,
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use super::{Select, SelectMode};
use crate::{
  error::SelectError,
  mpmc, mpsc,
  sel_state::{SLOT_CAP, SelState},
  spsc,
};

struct CountWaker(AtomicUsize);

impl Wake for CountWaker {
  fn wake(self: Arc<Self>) {
    self.0.fetch_add(1, Ordering::Relaxed);
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.0.fetch_add(1, Ordering::Relaxed);
  }
}

/// A selector wake reports the thread that armed the wait, not the thread
/// that happens to run the producer.
///
/// The selector records its arm thread, so a producer task that wakes its own
/// selector on the same thread flips the channel hint on. A cross-thread wake
/// still reports `false`, which keeps the conservative cross-core budget.
#[test]
fn select_wake_reports_same_core() {
  let (tx, rx) = mpsc::bounded_block::<u64>(4);
  let mut sel = Select::new(SelectMode::Rr);
  let slot = sel.add(&rx).expect("add");
  {
    let mut fut = pin!(sel.select_async());
    let wake_cnt = Arc::new(CountWaker(AtomicUsize::new(0)));
    let waker = Waker::from(Arc::clone(&wake_cnt));
    let mut cx = Context::from_waker(&waker);
    let mut parked = false;
    for _ in 0..4 {
      let before = wake_cnt.0.load(Ordering::Relaxed);
      assert!(
        fut.as_mut().poll(&mut cx).is_pending(),
        "an empty selector must stay pending"
      );
      if wake_cnt.0.load(Ordering::Relaxed) == before {
        parked = true;
        break;
      }
    }
    assert!(
      parked,
      "the selector must reach a parked arm without a pending self-wake"
    );
    // Same thread: the producer task would run here, so a same-thread wake
    // is the honest classification of this wake.
    tx.try_send(7).expect("send");
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready(Ok(tok)) => {
        assert_eq!(tok.slot_idx(), slot);
        assert_eq!(tok.recv(&rx), 7);
      }
      other => panic!("selector did not become ready: {}", other.is_ready()),
    }
  }
  assert!(
    rx.shared.is_same_core(),
    "a same-thread select wake must report a same-thread handoff"
  );
}

/// Control: the hint exists and a same-thread peer can set it, it is just
/// never reached through a selector.
#[test]
fn plain_same_thread_park_wake_sets_the_hint() {
  let (tx, rx) = mpsc::bounded_block::<u64>(1);
  let mut arx = rx.into_async();
  {
    let mut fut = pin!(arx.recv());
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    assert!(fut.as_mut().poll(&mut cx).is_pending(), "must park");
    tx.try_send(7).expect("send");
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready(Ok(v)) => assert_eq!(v, 7),
      other => panic!("recv did not become ready: {}", other.is_ready()),
    }
  }
  assert!(
    arx.shared.is_same_core(),
    "a same-thread async wake must flip the hint on"
  );
}

/// A producer on another thread must keep the conservative cross-core budget.
#[test]
fn select_wake_from_other_thread_reports_non_local() {
  let (tx, rx) = mpsc::bounded_block::<u64>(4);
  let mut sel = Select::new(SelectMode::Rr);
  let slot = sel.add(&rx).expect("add");
  {
    let mut fut = pin!(sel.select_async());
    let wake_cnt = Arc::new(CountWaker(AtomicUsize::new(0)));
    let waker = Waker::from(Arc::clone(&wake_cnt));
    let mut cx = Context::from_waker(&waker);
    let mut parked = false;
    for _ in 0..4 {
      let before = wake_cnt.0.load(Ordering::Relaxed);
      assert!(
        fut.as_mut().poll(&mut cx).is_pending(),
        "an empty selector must stay pending"
      );
      if wake_cnt.0.load(Ordering::Relaxed) == before {
        parked = true;
        break;
      }
    }
    assert!(parked, "the selector must park before the producer runs");
    // A scoped spawn joins before returning without naming the banned
    // free-function `std::thread::spawn`.
    thread::scope(|scope| {
      scope.spawn(|| tx.try_send(7).expect("send"));
    });
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready(Ok(tok)) => {
        assert_eq!(tok.slot_idx(), slot);
        assert_eq!(tok.recv(&rx), 7);
      }
      other => panic!("selector did not become ready: {}", other.is_ready()),
    }
  }
  assert!(
    !rx.shared.is_same_core(),
    "a cross-thread select wake must keep the cross-core hint off"
  );
}

/// A rejected add must not raise `word_cnt` or leave an empty overflow block.
#[test]
fn rejected_add_leaves_bitmap_untouched() {
  let mut null_li = Vec::with_capacity(64);
  for _ in 0..64 {
    null_li.push(mpmc::null_block());
  }
  // Receivers outlive the selector, which borrows them for its whole life.
  let (_tx, other_rx) = spsc::bounded_block::<u32>(4);
  let mut sel = Select::new(SelectMode::Rr);
  for (_, rx) in &null_li {
    sel.add(rx).expect("fill inline word");
  }
  assert_eq!(sel.active_cnt(), 64);
  assert_eq!(sel.state.word_cnt(), 1);

  // A single-waiter receiver already bound elsewhere is rejected after the
  // selector has filled its inline word, which used to allocate overflow state
  // before the binding was refused.
  let mut other = Select::new(SelectMode::Rr);
  other.add(&other_rx).expect("bind elsewhere");
  assert_eq!(sel.add(&other_rx), Err(SelectError::AlreadySelected));
  assert_eq!(sel.state.word_cnt(), 1);
  assert_eq!(sel.active_cnt(), 64);
}

/// An empty selector parks on its first poll and again after draining its only
/// item: `add` and the probe sweep must not leave stale readiness bits that
/// fake a self-wake and force an extra armed round.
#[test]
fn empty_select_parks_without_stale_bit_self_wake() {
  let mut tx_li = Vec::with_capacity(4);
  let mut rx_li = Vec::with_capacity(4);
  for _ in 0..4 {
    let (tx, rx) = mpsc::bounded_block::<u64>(4);
    tx_li.push(tx);
    rx_li.push(rx);
  }
  let mut sel = Select::new(SelectMode::Rr);
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }
  let wake_cnt = Arc::new(CountWaker(AtomicUsize::new(0)));
  let waker = Waker::from(Arc::clone(&wake_cnt));
  let mut cx = Context::from_waker(&waker);
  let state = Arc::clone(sel.state());
  let sc = sel.sc_all();

  {
    let mut fut = pin!(sel.select_async());
    assert!(fut.as_mut().poll(&mut cx).is_pending(), "nothing buffered");
    assert_eq!(
      wake_cnt.0.load(Ordering::Relaxed),
      0,
      "an empty selector must park without a self-wake"
    );
    assert!(!state.any_ready(), "add must not seed a stale bit");
    assert!(
      state.is_waiting_sc(sc),
      "the selector must park on the first poll"
    );

    tx_li[3].try_send(99).expect("send after park");
    assert_eq!(
      wake_cnt.0.load(Ordering::Relaxed),
      1,
      "the send must be the only wake"
    );
    let tok = match fut.as_mut().poll(&mut cx) {
      Poll::Ready(Ok(tok)) => tok,
      _ => panic!("the selector did not become ready after its channel woke it"),
    };
    assert_eq!(tok.recv(&rx_li[3]), 99);
  }

  // The drained slot must not leave a bit behind for the next empty park.
  let mut fut = pin!(sel.select_async());
  assert!(fut.as_mut().poll(&mut cx).is_pending(), "empty again");
  assert_eq!(
    wake_cnt.0.load(Ordering::Relaxed),
    1,
    "the second empty park must not self-wake"
  );
  assert!(!state.any_ready(), "the drained bit stays clear");
  assert!(
    state.is_waiting_sc(sc),
    "the selector must park again on the first poll"
  );
}

#[test]
fn select_add_ready_and_closed_then_empty_park_does_not_self_wake() {
  let (tx0, rx0) = mpsc::bounded_block::<u64>(4);
  let (tx1, rx1) = mpsc::bounded_block::<u64>(4);
  tx0.try_send(1).expect("send 0");
  drop(tx1);

  let mut sel = Select::new(SelectMode::Rr);
  let s0 = sel.add(&rx0).expect("add 0");
  let _s1 = sel.add(&rx1).expect("add 1");

  let tok = sel.try_select().expect("ready 0");
  assert_eq!(tok.slot_idx(), s0);
  assert_eq!(tok.recv(&rx0), 1);

  let wake_cnt = Arc::new(CountWaker(AtomicUsize::new(0)));
  let waker = Waker::from(Arc::clone(&wake_cnt));
  let mut cx = Context::from_waker(&waker);
  let state = Arc::clone(sel.state());
  let sc = sel.sc_all();

  {
    let mut fut = pin!(sel.select_async());
    assert!(fut.as_mut().poll(&mut cx).is_pending(), "must park empty");
    assert_eq!(
      wake_cnt.0.load(Ordering::Relaxed),
      0,
      "empty park after consuming pre-seeded slot and closed peer must not self-wake"
    );
    assert!(!state.any_ready(), "bitmap must have no stale bits");
    assert!(state.is_waiting_sc(sc), "selector must park on first poll");
  }
  drop(tx0);
}

#[test]
fn select_dual_wake_unarmed_drain_then_empty_park_does_not_self_wake() {
  let (tx0, rx0) = mpsc::bounded_block::<u64>(4);
  let (tx1, rx1) = mpsc::bounded_block::<u64>(4);
  let mut sel = Select::new(SelectMode::Rr);
  let s0 = sel.add(&rx0).expect("add 0");
  let _s1 = sel.add(&rx1).expect("add 1");

  let wake_cnt = Arc::new(CountWaker(AtomicUsize::new(0)));
  let waker = Waker::from(Arc::clone(&wake_cnt));
  let mut cx = Context::from_waker(&waker);
  let state = Arc::clone(sel.state());
  let sc = sel.sc_all();

  {
    let mut fut = pin!(sel.select_async());
    assert!(fut.as_mut().poll(&mut cx).is_pending(), "initial park");
    assert_eq!(wake_cnt.0.load(Ordering::Relaxed), 0);

    tx0.try_send(10).expect("send 0");
    tx1.try_send(20).expect("send 1");

    let tok = match fut.as_mut().poll(&mut cx) {
      Poll::Ready(Ok(tok)) => tok,
      _ => panic!("selector did not become ready"),
    };
    assert_eq!(tok.slot_idx(), s0);
    assert_eq!(tok.recv(&rx0), 10);
  }

  assert_eq!(rx1.try_recv(), Ok(20));

  let before = wake_cnt.0.load(Ordering::Relaxed);
  {
    let mut fut = pin!(sel.select_async());
    assert!(fut.as_mut().poll(&mut cx).is_pending(), "must park empty");
    assert_eq!(
      wake_cnt.0.load(Ordering::Relaxed) - before,
      0,
      "empty park after unarmed drain must not self-wake"
    );
    assert!(!state.any_ready(), "stale readiness bit must be cleared");
    assert!(state.is_waiting_sc(sc), "selector must park on first poll");
  }
  drop((tx0, tx1));
}

#[test]
fn slot_cap_rejects_exactly_at_capacity() {
  assert_eq!(SelState::check_slot(SLOT_CAP - 1), Ok(()));
  assert_eq!(SelState::check_slot(SLOT_CAP), Err(SelectError::Full));
}
