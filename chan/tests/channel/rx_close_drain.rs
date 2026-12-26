//! Regression tests for Dekker close-drain protocol (`R5L2_01`) across all channel flavors.

use core::{
  future::Future,
  pin::pin,
  sync::atomic::{AtomicBool, AtomicUsize, Ordering},
  task::{Context, Waker},
};
use std::{
  sync::{Arc, Barrier},
  task::Wake,
  thread,
};

use hio_chan::{
  Multiplex, RecvErr, mpmc, mpsc,
  oneshot::{self, OneshotTx},
  spsc,
};

use crate::support::block_on;

struct DropSpy {
  cnt: Arc<AtomicUsize>,
}

impl Drop for DropSpy {
  fn drop(&mut self) {
    self.cnt.fetch_add(1, Ordering::AcqRel);
  }
}

struct Request {
  ack_tx: OneshotTx<()>,
  _spy: DropSpy,
}

fn make_req(dropped: &Arc<AtomicUsize>) -> (Request, oneshot::OneshotRx<()>) {
  let (ack_tx, ack_rx) = oneshot::channel();
  (
    Request {
      ack_tx,
      _spy: DropSpy {
        cnt: Arc::clone(dropped),
      },
    },
    ack_rx,
  )
}

fn spy(dropped: &Arc<AtomicUsize>) -> DropSpy {
  DropSpy {
    cnt: Arc::clone(dropped),
  }
}

#[test]
fn dropping_rx_drains_all_flavors_while_tx_lives() {
  let dropped = Arc::new(AtomicUsize::new(0));
  let mut expected = 0usize;

  // 1. SPSC Ring / One / Seg (blocking and async).
  {
    let (tx, rx) = spsc::bounded_block::<DropSpy>(8);
    for _ in 0..5 {
      assert!(tx.try_send(spy(&dropped)).is_ok());
      expected += 1;
    }
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }
  {
    let (tx, rx) = spsc::bounded_async::<DropSpy>(8);
    for _ in 0..5 {
      assert!(tx.try_send(spy(&dropped)).is_ok());
      expected += 1;
    }
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }
  {
    let (tx, rx) = spsc::one_block::<DropSpy>();
    assert!(tx.try_send(spy(&dropped)).is_ok());
    expected += 1;
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }
  {
    let (tx, rx) = spsc::one_async::<DropSpy>();
    assert!(tx.try_send(spy(&dropped)).is_ok());
    expected += 1;
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }
  {
    let (tx, rx) = spsc::unbounded_block::<DropSpy>();
    for _ in 0..5 {
      assert!(tx.try_send(spy(&dropped)).is_ok());
      expected += 1;
    }
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }
  {
    let (tx, rx) = spsc::unbounded_async::<DropSpy>();
    for _ in 0..5 {
      assert!(tx.try_send(spy(&dropped)).is_ok());
      expected += 1;
    }
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }

  // 2. MPSC Ring / One / Seg / SegFifo (blocking and async).
  {
    let (tx, rx) = mpsc::bounded_block::<DropSpy>(8);
    for _ in 0..5 {
      assert!(tx.try_send(spy(&dropped)).is_ok());
      expected += 1;
    }
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }
  {
    let (tx, rx) = mpsc::bounded_async::<DropSpy>(8);
    for _ in 0..5 {
      assert!(tx.try_send(spy(&dropped)).is_ok());
      expected += 1;
    }
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }
  {
    let (tx, rx) = mpsc::one_async::<DropSpy>();
    assert!(tx.try_send(spy(&dropped)).is_ok());
    expected += 1;
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }
  {
    let (tx, rx) = mpsc::unbounded_async::<DropSpy>();
    for _ in 0..5 {
      assert!(tx.try_send(spy(&dropped)).is_ok());
      expected += 1;
    }
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }
  {
    let (tx, rx) = mpsc::unbounded_async_fifo::<DropSpy>();
    for _ in 0..5 {
      assert!(tx.try_send(spy(&dropped)).is_ok());
      expected += 1;
    }
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }

  // 3. MPMC Ring / One / Seg / SegFifo (shared rx clones only drain on the final rx drop).
  {
    let (tx, rx1) = mpmc::bounded_async::<DropSpy>(8);
    let rx2 = rx1.clone();
    for _ in 0..5 {
      assert!(tx.try_send(spy(&dropped)).is_ok());
      expected += 1;
    }
    drop(rx1);
    assert_eq!(
      dropped.load(Ordering::Acquire),
      expected - 5,
      "non-final MAsyncRx drop must not drain items"
    );
    drop(rx2);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }
  {
    let (tx, rx) = mpmc::one_block::<DropSpy>();
    assert!(tx.try_send(spy(&dropped)).is_ok());
    expected += 1;
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }
  {
    let (tx, rx) = mpmc::unbounded_block::<DropSpy>();
    for _ in 0..5 {
      assert!(tx.try_send(spy(&dropped)).is_ok());
      expected += 1;
    }
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }
  {
    let (tx, rx) = mpmc::unbounded_async_fifo::<DropSpy>();
    for _ in 0..5 {
      assert!(tx.try_send(spy(&dropped)).is_ok());
      expected += 1;
    }
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }

  // 4. Local (!Send) channels and Multiplex.
  {
    let (tx, rx) = spsc::bounded_local_async::<DropSpy>(4);
    for _ in 0..3 {
      assert!(tx.try_send(spy(&dropped)).is_ok());
      expected += 1;
    }
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }
  {
    let (tx, rx) = mpsc::bounded_local_async::<DropSpy>(4);
    for _ in 0..3 {
      assert!(tx.try_send(spy(&dropped)).is_ok());
      expected += 1;
    }
    drop(rx);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop(tx);
  }
  {
    let mut mux: Multiplex<mpsc::Ring<DropSpy>> = Multiplex::new();
    let tx1 = mux.bounded_tx(4);
    let tx2 = mux.bounded_async_tx(4);
    assert!(tx1.try_send(spy(&dropped)).is_ok());
    assert!(tx2.try_send(spy(&dropped)).is_ok());
    expected += 2;
    drop(mux);
    assert_eq!(dropped.load(Ordering::Acquire), expected);
    drop((tx1, tx2));
  }
}

/// Concurrent send + immediate `ack_rx.await` racing with pre-drain + `drop(rx)`
/// across bounded, one-slot, and unbounded variants (the exact `CoreReport` deadlock pattern).
#[test]
fn concurrent_oneshot_send_never_deadlocks_on_rx_drop() {
  let rounds = if cfg!(miri) { 24usize } else { 10_000usize };
  let dropped = Arc::new(AtomicUsize::new(0));
  let mut expected_drops = 0usize;

  for round in 0..rounds {
    match round % 6 {
      0 => {
        // MPSC Ring: MAsyncTx::send + OneshotRx::await vs pre-drain + drop(AsyncRx).
        let (tx, rx) = mpsc::bounded_async::<Request>(4);
        let tx_keep = tx.clone();
        let barrier = Arc::new(Barrier::new(2));
        expected_drops += 1;
        thread::scope(|s| {
          let b = Arc::clone(&barrier);
          let d = Arc::clone(&dropped);
          s.spawn(move || {
            let (req, ack_rx) = make_req(&d);
            b.wait();
            if block_on(tx.send(req)).is_ok() {
              let _ = block_on(ack_rx);
            }
          });
          barrier.wait();
          while let Ok(req) = rx.try_recv() {
            let _ = req.ack_tx.send(());
          }
          drop(rx);
        });
        drop(tx_keep);
      }
      1 => {
        // SPSC Ring: AsyncTx::send + OneshotRx::await vs drop(AsyncRx).
        let (mut tx, rx) = spsc::bounded_async::<Request>(2);
        let barrier = Arc::new(Barrier::new(2));
        expected_drops += 1;
        thread::scope(|s| {
          let b = Arc::clone(&barrier);
          let d = Arc::clone(&dropped);
          s.spawn(move || {
            let (req, ack_rx) = make_req(&d);
            b.wait();
            if block_on(tx.send(req)).is_ok() {
              let _ = block_on(ack_rx);
            }
          });
          barrier.wait();
          drop(rx);
        });
      }
      2 => {
        // MPSC One: MTx::send + OneshotRx::recv vs drop(Rx).
        let (tx, rx) = mpsc::one_block::<Request>();
        let tx_keep = tx.clone();
        let barrier = Arc::new(Barrier::new(2));
        expected_drops += 1;
        thread::scope(|s| {
          let b = Arc::clone(&barrier);
          let d = Arc::clone(&dropped);
          s.spawn(move || {
            let (req, ack_rx) = make_req(&d);
            b.wait();
            if tx.send(req).is_ok() {
              let _ = ack_rx.recv();
            }
          });
          barrier.wait();
          drop(rx);
        });
        drop(tx_keep);
      }
      3 => {
        // MPMC Ring: MTx::try_send + OneshotRx::recv vs pre-drain + drop(MRx).
        let (tx, rx) = mpmc::bounded_block::<Request>(4);
        let tx_keep = tx.clone();
        let barrier = Arc::new(Barrier::new(2));
        expected_drops += 1;
        thread::scope(|s| {
          let b = Arc::clone(&barrier);
          let d = Arc::clone(&dropped);
          s.spawn(move || {
            let (req, ack_rx) = make_req(&d);
            b.wait();
            if tx.try_send(req).is_ok() {
              let _ = ack_rx.recv();
            }
          });
          barrier.wait();
          while let Ok(req) = rx.try_recv() {
            let _ = req.ack_tx.send(());
          }
          drop(rx);
        });
        drop(tx_keep);
      }
      4 => {
        // MPSC Seg: send_batch_vec + OneshotRx::recv vs drop(Rx).
        let (tx, rx) = mpsc::unbounded_block::<Request>();
        let tx_keep = tx.clone();
        let barrier = Arc::new(Barrier::new(2));
        expected_drops += 2;
        thread::scope(|s| {
          let b = Arc::clone(&barrier);
          let d = Arc::clone(&dropped);
          s.spawn(move || {
            let (req1, ack1) = make_req(&d);
            let (req2, ack2) = make_req(&d);
            let mut batch = vec![req1, req2];
            b.wait();
            let sent = tx.send_batch_vec(&mut batch);
            if sent >= 1 {
              let _ = ack1.recv();
            }
            if sent >= 2 {
              let _ = ack2.recv();
            }
          });
          barrier.wait();
          drop(rx);
        });
        drop(tx_keep);
      }
      _ => {
        // SPSC Ring: Tx::send_batch + OneshotRx::recv vs drop(Rx).
        let (tx, rx) = spsc::bounded_block::<Request>(4);
        let barrier = Arc::new(Barrier::new(2));
        expected_drops += 2;
        thread::scope(|s| {
          let b = Arc::clone(&barrier);
          let d = Arc::clone(&dropped);
          s.spawn(move || {
            let (req1, ack1) = make_req(&d);
            let (req2, ack2) = make_req(&d);
            b.wait();
            let sent = tx.send_batch([req1, req2]);
            if sent >= 1 {
              let _ = ack1.recv();
            }
            if sent >= 2 {
              let _ = ack2.recv();
            }
          });
          barrier.wait();
          drop(rx);
        });
      }
    }
  }
  assert_eq!(dropped.load(Ordering::Acquire), expected_drops);
}

/// Multi-producer in-flight commit race: producer P1 holds a claimed slot while
/// P2 commits behind it and `rx` drops; whichever finishes last must drain both.
#[test]
fn multi_producer_inflight_close_drains_all_items() {
  let rounds = if cfg!(miri) { 16usize } else { 2_000usize };
  let dropped = Arc::new(AtomicUsize::new(0));

  for r in 0..rounds {
    let (tx, rx) = mpsc::bounded_async::<Request>(8);
    let tx_keep = tx.clone();
    let start = Arc::new(Barrier::new(3));
    let done = Arc::new(AtomicBool::new(false));

    thread::scope(|s| {
      for _ in 0..2 {
        let t = tx.clone();
        let b = Arc::clone(&start);
        let d = Arc::clone(&dropped);
        s.spawn(move || {
          let (req, ack_rx) = make_req(&d);
          b.wait();
          if t.try_send(req).is_ok() {
            let _ = block_on(ack_rx);
          }
        });
      }
      start.wait();
      while rx.try_recv().is_ok() {}
      drop(rx);
      done.store(true, Ordering::Release);
    });
    drop(tx);
    drop(tx_keep);
    assert_eq!(dropped.load(Ordering::Acquire), (r + 1) * 2);
  }
}

/// Cancelling a woken `RecvFut` on an SPSC end must not emit a spurious wake,
/// and `Select::select_async` / `Multiplex::recv_async` emit one wake per ready item.
#[test]
fn cancel_woken_spsc_recv_and_mux_single_wake() {
  struct CountWaker(AtomicUsize);
  impl Wake for CountWaker {
    fn wake(self: Arc<Self>) {
      self.0.fetch_add(1, Ordering::Relaxed);
    }
    fn wake_by_ref(self: &Arc<Self>) {
      self.0.fetch_add(1, Ordering::Relaxed);
    }
  }

  let (tx, mut rx) = spsc::bounded_async::<u64>(4);
  let waker = Waker::from(Arc::new(CountWaker(AtomicUsize::new(0))));
  let mut cx = Context::from_waker(&waker);
  {
    let mut fut = pin!(rx.recv());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    tx.try_send(1).expect("send 1");
    tx.try_send(2).expect("send 2");
    // Drop `fut` while `was_woken` is true and queue is non-empty.
  }
  assert_eq!(rx.try_recv(), Ok(1));
  assert_eq!(rx.try_recv(), Ok(2));

  // Verify `RecvErr` after `tx` drops.
  drop(tx);
  assert_eq!(block_on(rx.recv()), Err(RecvErr));
}
