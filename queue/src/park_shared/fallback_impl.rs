use core::{
  ptr,
  sync::atomic::{AtomicU32, Ordering},
  time::Duration,
};
use std::sync::{Condvar, Mutex};

use hio_trait::{IoResult, WaitOutcome};

use crate::pad::CachePad;

const BUCKET_CNT: usize = 64;
const BUCKET_MASK: usize = BUCKET_CNT - 1;

struct ParkBucket {
  waiter_cnt: Mutex<usize>,
  cv: Condvar,
}

impl ParkBucket {
  #[expect(
    clippy::disallowed_methods,
    reason = "the macOS/miri fallback has no wait-on-address primitive and parks on a std condvar"
  )]
  const fn new() -> Self {
    Self {
      waiter_cnt: Mutex::new(0),
      cv: Condvar::new(),
    }
  }
}

static BUCKET_TBL: [CachePad<ParkBucket>; BUCKET_CNT] =
  [const { CachePad::new(ParkBucket::new()) }; BUCKET_CNT];

#[inline]
fn bucket_of(atom: &AtomicU32) -> &'static ParkBucket {
  let idx = (ptr::from_ref(atom).addr() >> 2) & BUCKET_MASK;
  &BUCKET_TBL[idx].0
}

pub(crate) fn wait_u32(
  atom: &AtomicU32,
  expected: u32,
  timeout: Option<Duration>,
) -> IoResult<WaitOutcome> {
  let entry = bucket_of(atom);
  let mut guard = entry.waiter_cnt.lock().expect("park waiter mutex poisoned");
  if atom.load(Ordering::Acquire) != expected {
    return Ok(WaitOutcome::ValueMismatch);
  }
  *guard += 1;
  let outcome = match timeout {
    Some(dur) => {
      let (next_g, wait_res) = entry
        .cv
        .wait_timeout(guard, dur)
        .expect("park waiter mutex poisoned");
      guard = next_g;
      if wait_res.timed_out() {
        WaitOutcome::TimedOut
      } else {
        WaitOutcome::Woken
      }
    }
    None => {
      guard = entry.cv.wait(guard).expect("park waiter mutex poisoned");
      WaitOutcome::Woken
    }
  };
  *guard -= 1;
  Ok(outcome)
}

pub(crate) fn wake_one(atom: &AtomicU32) -> IoResult<()> {
  // Unrelated addresses share a bucket, so a lone permit could wake a waiter
  // that is not parked on `atom` and strand the target; wake the whole bucket
  // and let peers recheck their own word and re-park.
  wake_all(atom)
}

pub(crate) fn wake_all(atom: &AtomicU32) -> IoResult<()> {
  let entry = bucket_of(atom);
  let guard = entry.waiter_cnt.lock().expect("park waiter mutex poisoned");
  if *guard > 0 {
    entry.cv.notify_all();
  }
  Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/fallback_impl.rs"]
mod tests;
