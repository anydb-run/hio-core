//! Protocol-selection tests for the MPMC constructors, included from `src/mpmc.rs`.

use core::time::Duration;
use std::thread;

use crate::{mpmc, mpsc, shared::async_sc, spsc, wait::WaitReg};

/// Every unbounded blocking constructor keeps its receiver on the shared
/// default: a blocking end parks on an empty queue like an async one, so the
/// free hot path is worth the flush on the rare park.
#[test]
fn unbounded_block_follows_the_shared_default() {
  let (_tx, rx) = mpmc::unbounded_block::<u64>();
  assert_eq!(rx.shared.rx_wait.sc(), async_sc(), "mpmc rx protocol");
  let (_tx, rx) = mpsc::unbounded_block::<u64>();
  assert_eq!(rx.shared.rx_wait.sc(), async_sc(), "mpsc rx protocol");
  let (_tx, rx) = spsc::unbounded_block::<u64>();
  assert_eq!(rx.shared.rx_wait.sc(), async_sc(), "spsc rx protocol");
}

/// A receiver parked on the empty queue must be woken by a producer that
/// publishes afterwards, under whichever protocol the constructor picked.
///
/// A `Seg` sender is a `DummyWait` end that never registers, so the receiver's
/// registration edge is the whole wake protocol of this shape. Waiting for the
/// registration instead of sleeping keeps the send on the far side of that edge.
#[test]
fn parked_unbounded_mpmc_receiver_wakes_on_a_late_send() {
  let (tx, rx) = mpmc::unbounded_block::<u64>();
  thread::scope(|scope| {
    let consumer = scope.spawn(|| rx.recv_timeout(Duration::from_secs(5)));
    let mut spin = 0_u32;
    while !rx.shared.rx_wait.has_waiter() {
      thread::sleep(Duration::from_millis(1));
      spin += 1;
      assert!(spin < 2_000, "the consumer never registered a waiter");
    }
    tx.send(7).expect("send on an open channel");
    let got = consumer.join().expect("consumer panicked");
    assert_eq!(got.expect("parked receiver timed out"), 7);
  });
}
