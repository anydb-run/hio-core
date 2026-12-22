//! Lane-table tests shared by the MPSC and MPMC sharded queues.
//!
//! Both queues own the same `Shard` table and first-install race; only the
//! consumer scan differs, so one macro generates the common coverage.

use crate::raw::{RawQueue, RawSelectQueue};

/// Safe test-only adapters over the raw queue entry points.
pub(crate) trait TestRaw: RawQueue {
  #[inline]
  fn t_push(&self, item: Self::Item) -> Result<(), Self::Item> {
    // SAFETY: the test drives the queue's documented producer cardinality.
    unsafe { self.try_push(item) }
  }

  #[inline]
  fn t_pop(&self) -> Option<Self::Item> {
    // SAFETY: the test drives the queue's documented consumer cardinality.
    unsafe { self.try_pop() }
  }
}

impl<Q: RawQueue + ?Sized> TestRaw for Q {}

/// Safe test-only selection wrapper over the raw select entry point.
pub(crate) trait TestSelectRaw: RawSelectQueue {
  #[inline]
  fn t_select(&self) -> Option<Self::Token> {
    // SAFETY: the test drives the queue's documented consumer cardinality.
    unsafe { self.try_select() }
  }
}

impl<Q: RawSelectQueue + ?Sized> TestSelectRaw for Q {}

macro_rules! shard_lane_tests {
  ($queue:ty) => {
    use core::{ptr, sync::atomic::Ordering};
    use std::{sync::Barrier, thread};

    use super::*;
    use crate::seg_shard::{
      LANE, NEXT_LANE,
      seg_shard_common::{TestRaw as _, TestSelectRaw as _},
    };

    #[test]
    fn single_thread_roundtrip_and_len() {
      let q = <$queue>::new();
      for i in 0..300 {
        assert!(q.t_push(i).is_ok());
      }
      assert_eq!(q.len(), 300);
      let mut seen = 0;
      while let Some(v) = q.t_pop() {
        assert!(v < 300);
        seen += 1;
      }
      assert_eq!(seen, 300);
      assert!(q.t_pop().is_none());
    }

    #[test]
    fn select_reads_available_item() {
      let q = <$queue>::new();
      assert!(q.t_select().is_none());
      assert!(q.t_push(7).is_ok());
      let tok = q.t_select().expect("one lane is ready");
      // SAFETY: token came from `try_select` on this queue.
      assert_eq!(unsafe { q.read_token(tok) }, 7);
      assert!(q.t_pop().is_none());
    }

    /// First-push race on one lane: every racer allocates a shell before its
    /// CAS, so all but one free the fresh shell and resolve to the winner's.
    /// Values pushed through the published shell must all pop exactly once.
    #[test]
    fn same_lane_first_install_race_keeps_one_shell() {
      let racer_cnt = if cfg!(miri) { 2 } else { 4 };
      let per = if cfg!(miri) { 2 } else { 4 };
      let lane = 5usize;
      let q = <$queue>::new();
      let barrier = Barrier::new(racer_cnt);
      thread::scope(|scope| {
        for racer in 0..racer_cnt {
          let q = &q;
          let barrier = &barrier;
          scope.spawn(move || {
            LANE.with(|c| c.set(lane));
            barrier.wait();
            for k in 0..per {
              let v = (racer * per + k) as u64;
              while q.t_push(v).is_err() {
                thread::yield_now();
              }
            }
          });
        }
      });
      let total = racer_cnt * per;
      let mut got = 0;
      while let Some(v) = q.t_pop() {
        assert!(v < total as u64);
        got += 1;
      }
      assert_eq!(got, total, "a push through a foreign shell was lost");
      assert_eq!(q.len(), 0);
      let _ = q.trim_spare();
    }

    #[test]
    fn producer_lands_on_a_high_lane() {
      // `NEXT_LANE` is process-wide, so a parallel test can consume lane 15
      // between the store and the spawn; retry with a fresh queue until the
      // spawned producer actually owns the high lane.
      for _ in 0..64 {
        let q = <$queue>::new();
        NEXT_LANE.store(15, Ordering::Relaxed);
        let lane = thread::scope(|scope| {
          let qr = &q;
          scope
            .spawn(|| {
              let v = 7u64;
              // SAFETY: `q` outlives the scope, and the value is copied once.
              assert!(unsafe { RawQueue::try_push_ptr(qr, ptr::from_ref(&v)) });
              LANE.with(|c| c.get())
            })
            .join()
            .expect("producer thread")
        });
        if lane == 15 {
          assert_eq!(q.shard.used(), 1 << 15);
          assert_eq!(q.t_pop(), Some(7));
          return;
        }
      }
      panic!("could not place a producer on lane 15");
    }
  };
}

pub(crate) use shard_lane_tests;
