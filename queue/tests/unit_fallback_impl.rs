//! Bucket-collision tests for the fallback parker.

#![cfg(all(
  feature = "std",
  any(
    miri,
    target_os = "macos",
    not(any(target_os = "linux", target_os = "windows"))
  )
))]
#![expect(
  clippy::disallowed_methods,
  reason = "the test signals a woken waiter that would otherwise deadlock without a timeout"
)]

use core::sync::atomic::{AtomicU32, Ordering};
use std::{sync::mpsc, thread, time::Duration};

use hio_queue::__test_fallback::{bucket_id, wait_u32, waiter_cnt, wake_all, wake_one};

/// Two atoms exactly 256 bytes apart hash onto the same fallback bucket.
#[repr(C)]
struct BucketPair {
  decoy: AtomicU32,
  _pad: [u8; 252],
  target: AtomicU32,
}

static PAIR: BucketPair = BucketPair {
  decoy: AtomicU32::new(0),
  _pad: [0; 252],
  target: AtomicU32::new(0),
};

fn wait_registered(atom: &AtomicU32, cnt: usize) {
  for _ in 0..1_000_000 {
    if waiter_cnt(atom) == cnt {
      return;
    }
    thread::yield_now();
  }
  panic!("waiters did not reach {cnt}");
}

#[test]
fn wake_one_wakes_target_across_bucket_collision() {
  let decoy = &PAIR.decoy;
  let target = &PAIR.target;
  assert_eq!(
    bucket_id(decoy),
    bucket_id(target),
    "atoms must share a bucket"
  );
  let round_cnt = if cfg!(miri) { 4 } else { 16 };

  for _ in 0..round_cnt {
    decoy.store(0, Ordering::Release);
    target.store(0, Ordering::Release);
    let (tx, rx) = mpsc::channel();
    thread::scope(|scope| {
      let decoy_thread = scope.spawn(|| {
        let _ = wait_u32(decoy, 0, None);
      });
      wait_registered(target, 1);
      let target_thread = scope.spawn(move || {
        let _ = wait_u32(target, 0, None);
        tx.send(()).expect("target returned");
      });
      wait_registered(target, 2);

      target.store(1, Ordering::Release);
      wake_one(target).expect("wake one");
      let woken = rx.recv_timeout(Duration::from_secs(5)).is_ok();

      decoy.store(1, Ordering::Release);
      wake_all(target).expect("release the bucket");
      target_thread.join().expect("target thread");
      decoy_thread.join().expect("decoy thread");
      assert!(woken, "bucket collision stranded the target wake");
    });
  }
}
