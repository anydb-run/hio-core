//! Behavior of the single-core mutex and reader/writer lock.
//!
//! Every waker comes from the shared `support::probe_waker` fixture, so wake,
//! drop and re-entrant callback counts are exact and allocation only happens in
//! the test harness. The randomized cases use a deterministic xorshift stream
//! instead of an external crate, so a failure reproduces byte for byte.

use std::{
  cell::{Cell, RefCell},
  fmt::{Debug, Formatter, Result as FmtResult},
  future::Future,
  panic::{AssertUnwindSafe, catch_unwind},
  pin::{Pin, pin},
  ptr,
  rc::{Rc, Weak},
  task::{Context, Poll, Waker},
};

use hio_sync::{
  Mutex, MutexGuard, MutexLockFut, RwLock, RwLockReadFut, RwLockReadGuard, RwLockWriteFut,
  RwLockWriteGuard, TryLockError,
};

mod support;

#[cfg(panic = "unwind")]
use support::EXPECT_PANIC_MSG;
use support::{poll_once, probe_waker};

/// Waiters queued by one randomized round.
#[cfg(miri)]
const WAITER_CNT: usize = 6;
/// Waiters queued by one randomized round.
#[cfg(not(miri))]
const WAITER_CNT: usize = 48;

/// Rounds of one randomized test.
#[cfg(miri)]
const ROUND_CNT: usize = 2;
/// Rounds of one randomized test.
#[cfg(not(miri))]
const ROUND_CNT: usize = 8;

/// Seed of the deterministic xorshift stream.
const SEED: u64 = 0x1234_5678_9abc_def1;

/// One queued mutex future together with the waker that drives it.
type MutexSlot<'a> = (Pin<Box<MutexLockFut<'a, u32>>>, Waker);

/// One queued read future together with the waker that drives it.
type ReadSlot<'a> = (Pin<Box<RwLockReadFut<'a, u64>>>, Waker);

/// One queued write future together with the waker that drives it.
type WriteSlot<'a> = (Pin<Box<RwLockWriteFut<'a, u64>>>, Waker);

/// Polls `fut` once with a no-op waker.
fn poll_noop<F: Future>(fut: Pin<&mut F>) -> Poll<F::Output> {
  fut.poll(&mut Context::from_waker(Waker::noop()))
}

/// Re-enters a mutex from inside a waker callback and queues one more waiter.
///
/// # Safety
///
/// `arg` must point to a live `Mutex<u32>` that outlives the probe waker.
unsafe fn reenter_lock(arg: *const ()) {
  // SAFETY: the caller guarantees `arg` points to a live mutex.
  let lock = unsafe { &*arg.cast::<Mutex<u32>>() };
  let mut fut = pin!(lock.lock());
  assert!(
    poll_noop(fut.as_mut()).is_pending(),
    "re-entrant lock poll acquired a held mutex"
  );
}

/// Re-enters a reader/writer lock from inside a waker callback and queues one
/// writer.
///
/// # Safety
///
/// `arg` must point to a live `RwLock<u64>` that outlives the probe waker.
unsafe fn reenter_rwlock(arg: *const ()) {
  // SAFETY: the caller guarantees `arg` points to a live reader/writer lock.
  let lock = unsafe { &*arg.cast::<RwLock<u64>>() };
  let mut fut = pin!(lock.write());
  assert!(
    poll_noop(fut.as_mut()).is_pending(),
    "re-entrant write poll acquired a held rwlock"
  );
}

/// Releases the mutex guard stored in a test slot.
///
/// # Safety
///
/// `arg` must point to a live `Cell<Option<MutexGuard<'_, u32>>>` that outlives
/// the probe waker, and the hook must run while no other borrow of that slot is
/// active. A repeated run no-ops because `take` leaves `None` behind.
unsafe fn release_mutex(arg: *const ()) {
  // SAFETY: the caller upholds the slot contract above; the hook runs from a
  // waker destructor, after every lock borrow has ended.
  let slot = unsafe { &*arg.cast::<Cell<Option<MutexGuard<'_, u32>>>>() };
  drop(slot.take());
}

/// Releases the write guard stored in a test slot.
///
/// # Safety
///
/// `arg` must point to a live `Cell<Option<RwLockWriteGuard<'_, u64>>>` that
/// outlives the probe waker, and the hook must run while no other borrow of that
/// slot is active. A repeated run no-ops because `take` leaves `None` behind.
unsafe fn release_rwlock_write(arg: *const ()) {
  // SAFETY: the caller upholds the slot contract above; the hook runs from a
  // waker destructor, after every lock borrow has ended.
  let slot = unsafe { &*arg.cast::<Cell<Option<RwLockWriteGuard<'_, u64>>>>() };
  drop(slot.take());
}

/// Releases the read guard stored in a test slot.
///
/// # Safety
///
/// `arg` must point to a live `Cell<Option<RwLockReadGuard<'_, u64>>>` that
/// outlives the probe waker, and the hook must run while no other borrow of that
/// slot is active. A repeated run no-ops because `take` leaves `None` behind.
unsafe fn release_rwlock_read(arg: *const ()) {
  // SAFETY: the caller upholds the slot contract above; the hook runs from a
  // waker destructor, after every lock borrow has ended.
  let slot = unsafe { &*arg.cast::<Cell<Option<RwLockReadGuard<'_, u64>>>>() };
  drop(slot.take());
}

/// Advances the deterministic xorshift stream.
fn rng_next(state: &mut u64) -> u64 {
  let mut next = *state;
  next ^= next << 13;
  next ^= next >> 7;
  next ^= next << 17;
  *state = next;
  next
}

/// Draws a value below `upper`.
fn rng_below(state: &mut u64, upper: usize) -> usize {
  debug_assert!(upper > 0);
  (rng_next(state) >> 33) as usize % upper
}

/// Drops one random slot, if any.
fn cancel_slot<T>(slot_li: &mut Vec<T>, state: &mut u64) {
  if slot_li.is_empty() {
    return;
  }
  let idx = rng_below(state, slot_li.len());
  drop(slot_li.swap_remove(idx));
}

// ---------------------------------------------------------------------------
// Re-entrant debug payloads
// ---------------------------------------------------------------------------

/// Payload that re-enters the mutex protecting it from `Debug::fmt`.
struct ReenterMutex {
  /// Weak handle to the mutex under test.
  lock: RefCell<Weak<Mutex<Self>>>,
}

impl Debug for ReenterMutex {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    let lock = self.lock.borrow().upgrade().expect("mutex is still alive");
    // The formatter must hold a real guard, so this attempt cannot acquire.
    assert_eq!(lock.try_lock().unwrap_err(), TryLockError::WouldBlock);
    f.write_str("reenter")
  }
}

/// Payload that re-enters the reader/writer lock from `Debug::fmt`.
struct ReenterRwLock {
  /// Weak handle to the lock under test.
  lock: RefCell<Weak<RwLock<Self>>>,
}

impl Debug for ReenterRwLock {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    let lock = self.lock.borrow().upgrade().expect("rwlock is still alive");
    // The formatter must hold a read guard, so this attempt cannot acquire.
    assert_eq!(lock.try_write().unwrap_err(), TryLockError::WouldBlock);
    f.write_str("reenter")
  }
}

// ---------------------------------------------------------------------------
// Mutex
// ---------------------------------------------------------------------------

#[test]
fn mutex_fast_path() {
  let lock = Mutex::from(7_u32);
  assert!(!lock.is_locked());
  let mut guard = lock.try_lock().expect("free mutex must lock");
  assert!(lock.is_locked());
  *guard += 1;
  assert_eq!(*guard, 8);
  assert_eq!(lock.try_lock().unwrap_err(), TryLockError::WouldBlock);
  assert_eq!(format!("{lock:?}"), "Mutex { locked: true }");
  drop(guard);
  assert!(!lock.is_locked());
  let guard = lock.try_lock().expect("released mutex must lock");
  assert_eq!(*guard, 8);
}

#[test]
fn mutex_value_access() {
  let mut lock = Mutex::new(1_u32);
  *lock.get_mut() = 2;
  assert_eq!(format!("{lock:?}"), "Mutex { locked: false, val: 2 }");
  assert_eq!(lock.into_inner(), 2);
  assert_eq!(Mutex::<u32>::default().into_inner(), 0);
}

#[test]
fn mutex_handoff() {
  let lock = Mutex::new(0_u32);
  let guard = lock.try_lock().expect("free mutex must lock");
  let (waker, probe) = probe_waker();
  let mut fut = Box::pin(lock.lock());
  assert!(poll_once(fut.as_mut(), &waker).is_pending());
  assert_eq!(probe.wake_cnt.get(), 0);
  drop(guard);
  assert_eq!(probe.wake_cnt.get(), 1);
  match poll_once(fut.as_mut(), &waker) {
    Poll::Ready(mut guard) => *guard = 1,
    Poll::Pending => panic!("granted mutex waiter stayed pending"),
  }
  drop(fut);
  assert!(!lock.is_locked());
}

#[test]
fn mutex_mutual_exclusion() {
  let lock = Mutex::new(0_u32);
  let guard = lock.try_lock().expect("free mutex must lock");
  let mut slot_li: Vec<MutexSlot<'_>> = Vec::new();
  for _ in 0..3 {
    let (waker, _probe) = probe_waker();
    let fut = Box::pin(lock.lock());
    slot_li.push((fut, waker));
  }
  for (fut, waker) in &mut slot_li {
    assert!(poll_once(fut.as_mut(), waker).is_pending());
  }
  drop(guard);
  let mut held = None;
  let mut pending_cnt = 0;
  for (fut, waker) in &mut slot_li {
    match poll_once(fut.as_mut(), waker) {
      Poll::Ready(guard) => {
        assert!(held.is_none(), "two mutex guards were live at once");
        held = Some(guard);
      }
      Poll::Pending => pending_cnt += 1,
    }
  }
  assert!(held.is_some(), "the front waiter was not granted");
  assert_eq!(pending_cnt, 2);
  drop(held);
  drop(slot_li);
  assert!(!lock.is_locked());
  assert!(lock.try_lock().is_ok());
}

#[test]
fn mutex_waker_replace() {
  let lock = Mutex::new(0_u32);
  let guard = lock.try_lock().expect("free mutex must lock");
  let (waker_a, probe_a) = probe_waker();
  let (waker_b, probe_b) = probe_waker();
  let mut fut = Box::pin(lock.lock());
  assert!(poll_once(fut.as_mut(), &waker_a).is_pending());
  assert!(poll_once(fut.as_mut(), &waker_b).is_pending());
  drop(guard);
  assert_eq!(
    probe_a.wake_cnt.get(),
    0,
    "the replaced waker must not wake"
  );
  assert_eq!(probe_b.wake_cnt.get(), 1, "the latest waker must wake");
  assert!(matches!(poll_once(fut.as_mut(), &waker_b), Poll::Ready(_)));
  drop(fut);
  assert!(!lock.is_locked());
}

#[test]
fn mutex_refresh_release() {
  let lock = Mutex::new(0_u32);
  let guard_slot = Cell::new(Some(lock.try_lock().expect("free mutex must lock")));
  let (waker_a, probe_a) = probe_waker();
  let (waker_b, _probe_b) = probe_waker();
  probe_a.drop_hook.set(Some(release_mutex));
  probe_a.arg.set(ptr::from_ref(&guard_slot).cast::<()>());
  let mut fut = Box::pin(lock.lock());
  assert!(poll_once(fut.as_mut(), &waker_a).is_pending());
  assert!(lock.is_locked());
  // Replacing the stored waker drops the old one, whose destructor releases the
  // mutex and hands the baton to this waiter. The re-poll must observe the
  // grant and return the guard instead of stranding the task.
  match poll_once(fut.as_mut(), &waker_b) {
    Poll::Ready(guard) => drop(guard),
    Poll::Pending => panic!("release during waker refresh stranded the mutex waiter"),
  }
  assert_eq!(
    probe_a.wake_cnt.get(),
    0,
    "the replaced waker must not wake"
  );
  drop(fut);
  assert!(!lock.is_locked());
  assert!(lock.try_lock().is_ok());
}

#[test]
fn mutex_cancel_queued() {
  let lock = Mutex::new(0_u32);
  let guard = lock.try_lock().expect("free mutex must lock");
  let (waker, _probe) = probe_waker();
  let mut fut = Box::pin(lock.lock());
  assert!(poll_once(fut.as_mut(), &waker).is_pending());
  drop(fut);
  drop(guard);
  assert!(!lock.is_locked());
  assert!(lock.try_lock().is_ok());
}

#[test]
fn mutex_cancel_granted() {
  let lock = Mutex::new(0_u32);
  let guard = lock.try_lock().expect("free mutex must lock");
  let (waker, probe) = probe_waker();
  let mut fut = Box::pin(lock.lock());
  assert!(poll_once(fut.as_mut(), &waker).is_pending());
  drop(guard);
  assert_eq!(probe.wake_cnt.get(), 1);
  // The future owns the baton, so cancelling it must hand the lock on.
  drop(fut);
  assert!(!lock.is_locked());
  assert!(lock.try_lock().is_ok());
}

#[test]
fn mutex_debug_reenter() {
  let lock = Rc::new_cyclic(|weak| {
    Mutex::new(ReenterMutex {
      lock: RefCell::new(weak.clone()),
    })
  });
  let guard = lock.try_lock().expect("free mutex must lock");
  assert_eq!(format!("{lock:?}"), "Mutex { locked: true }");
  drop(guard);
  // The free lock is formatted under a real guard, so the payload's own
  // `try_lock` hits `WouldBlock` instead of aliasing the guarded value.
  assert_eq!(format!("{lock:?}"), "Mutex { locked: false, val: reenter }");
}

#[test]
fn mutex_wake_reenter() {
  let lock = Mutex::new(0_u32);
  let guard = lock.try_lock().expect("free mutex must lock");
  let (waker, probe) = probe_waker();
  probe.wake_hook.set(Some(reenter_lock));
  probe.arg.set(ptr::from_ref(&lock).cast::<()>());
  let mut fut = pin!(lock.lock());
  assert!(poll_once(fut.as_mut(), &waker).is_pending());
  drop(guard);
  assert_eq!(probe.wake_cnt.get(), 1);
  match poll_once(fut.as_mut(), &waker) {
    Poll::Ready(guard) => drop(guard),
    Poll::Pending => panic!("granted mutex waiter stayed pending"),
  }
  assert!(!lock.is_locked());
}

#[test]
fn mutex_drop_reenter() {
  let lock = Mutex::new(0_u32);
  let guard = lock.try_lock().expect("free mutex must lock");
  let (waker, probe) = probe_waker();
  probe.drop_hook.set(Some(reenter_lock));
  probe.arg.set(ptr::from_ref(&lock).cast::<()>());
  // Leave the queued future's stored clone as the last strong reference, so
  // dropping the future runs the re-entrant destructor hook.
  drop(probe);
  let mut fut = Box::pin(lock.lock());
  assert!(poll_once(fut.as_mut(), &waker).is_pending());
  drop(waker);
  drop(fut);
  drop(guard);
  assert!(!lock.is_locked());
  assert!(lock.try_lock().is_ok());
}

#[cfg(panic = "unwind")]
#[test]
fn mutex_wake_panic() {
  let lock = Mutex::new(0_u32);
  let guard = lock.try_lock().expect("free mutex must lock");
  let (waker, probe) = probe_waker();
  probe.panic_on_wake.set(true);
  let mut fut = Box::pin(lock.lock());
  assert!(poll_once(fut.as_mut(), &waker).is_pending());
  let result = catch_unwind(AssertUnwindSafe(|| drop(guard)));
  assert!(result.is_err(), "{}", EXPECT_PANIC_MSG);
  // The baton still belongs to the granted waiter, so the lock stays taken.
  assert!(lock.try_lock().is_err());
  drop(fut);
  assert!(!lock.is_locked());
  assert!(lock.try_lock().is_ok());
}

#[test]
fn mutex_cancel_fuzz() {
  let mut state = SEED;
  for _ in 0..ROUND_CNT {
    let lock = Mutex::new(0_u32);
    let guard = lock.try_lock().expect("free mutex must lock");
    // Churn short-lived waiters to model repeated `select` timeouts.
    for _ in 0..4 {
      let (waker, _probe) = probe_waker();
      let mut fut = pin!(lock.lock());
      assert!(poll_once(fut.as_mut(), &waker).is_pending());
    }
    let mut slot_li: Vec<MutexSlot<'_>> = Vec::new();
    for _ in 0..WAITER_CNT {
      let (waker, _probe) = probe_waker();
      let mut fut = Box::pin(lock.lock());
      assert!(poll_once(fut.as_mut(), &waker).is_pending());
      slot_li.push((fut, waker));
    }
    while !slot_li.is_empty() && rng_below(&mut state, 3) == 0 {
      cancel_slot(&mut slot_li, &mut state);
    }
    drop(guard);
    // A slot dropped here may already own the baton, so its cancellation has
    // to pass the lock on instead of leaking it.
    cancel_slot(&mut slot_li, &mut state);
    while !slot_li.is_empty() {
      let mut progressed = false;
      let mut idx = 0;
      while idx < slot_li.len() {
        let slot = &mut slot_li[idx];
        let ready = match poll_once(slot.0.as_mut(), &slot.1) {
          Poll::Ready(guard) => Some(guard),
          Poll::Pending => None,
        };
        if let Some(guard) = ready {
          drop(guard);
          drop(slot_li.swap_remove(idx));
          progressed = true;
        } else {
          idx += 1;
        }
      }
      assert!(progressed, "mutex waiters made no progress");
    }
    assert!(!lock.is_locked());
    assert!(lock.try_lock().is_ok());
  }
}

// ---------------------------------------------------------------------------
// RwLock
// ---------------------------------------------------------------------------

#[test]
fn rwlock_fast_path() {
  let lock = RwLock::from(7_u32);
  let read_a = lock.try_read().expect("free rwlock must read");
  assert_eq!(*read_a, 7);
  let read_b = lock.try_read().expect("shared read must join");
  assert!(lock.try_write().is_err());
  drop(read_a);
  assert!(lock.try_write().is_err());
  drop(read_b);
  let mut write = lock.try_write().expect("last reader left");
  *write = 8;
  assert_eq!(format!("{lock:?}"), "RwLock { state: -1 }");
  drop(write);
  assert_eq!(*lock.try_read().expect("free rwlock must read"), 8);
}

#[test]
fn rwlock_value_access() {
  let mut lock = RwLock::new(3_u32);
  *lock.get_mut() = 4;
  assert_eq!(format!("{lock:?}"), "RwLock { state: 0, val: 4 }");
  assert_eq!(lock.into_inner(), 4);
  assert_eq!(RwLock::<u32>::default().into_inner(), 0);
}

#[test]
fn rwlock_read_fanout() {
  let lock = RwLock::new(5_u32);
  let write = lock.try_write().expect("free rwlock must write");
  let mut fut_a = pin!(lock.read());
  let mut fut_b = pin!(lock.read());
  assert!(poll_noop(fut_a.as_mut()).is_pending());
  assert!(poll_noop(fut_b.as_mut()).is_pending());
  assert!(lock.try_read().is_err());
  drop(write);
  let read_a = match poll_noop(fut_a.as_mut()) {
    Poll::Ready(guard) => guard,
    Poll::Pending => panic!("leading reader was not granted"),
  };
  let read_b = match poll_noop(fut_b.as_mut()) {
    Poll::Ready(guard) => guard,
    Poll::Pending => panic!("contiguous reader was not granted"),
  };
  assert_eq!(*read_a, 5);
  assert_eq!(*read_b, 5);
  assert!(lock.try_write().is_err());
  drop(read_a);
  drop(read_b);
  assert!(lock.try_write().is_ok());
}

#[test]
fn rwlock_write_preference() {
  let lock = RwLock::new(0_u32);
  let read_a = lock.try_read().expect("free rwlock must read");
  let (waker, probe) = probe_waker();
  let mut write_fut = pin!(lock.write());
  assert!(poll_once(write_fut.as_mut(), &waker).is_pending());
  assert!(
    lock.try_read().is_err(),
    "a queued writer must block new readers"
  );
  let mut read_fut = pin!(lock.read());
  assert!(poll_noop(read_fut.as_mut()).is_pending());
  for _ in 0..8 {
    assert!(
      lock.try_read().is_err(),
      "a stream of readers must not starve the queued writer"
    );
  }
  drop(read_a);
  assert_eq!(probe.wake_cnt.get(), 1, "the queued writer must wake");
  let mut write = match poll_once(write_fut.as_mut(), &waker) {
    Poll::Ready(guard) => guard,
    Poll::Pending => panic!("granted writer stayed pending"),
  };
  *write = 1;
  assert!(poll_noop(read_fut.as_mut()).is_pending());
  for _ in 0..8 {
    assert!(lock.try_read().is_err());
  }
  drop(write);
  let read_b = match poll_noop(read_fut.as_mut()) {
    Poll::Ready(guard) => guard,
    Poll::Pending => panic!("reader behind the writer was not granted"),
  };
  assert_eq!(*read_b, 1);
  drop(read_b);
  assert!(lock.try_write().is_ok());
}

#[test]
fn rwlock_write_cancel() {
  let lock = RwLock::new(0_u32);
  let read_a = lock.try_read().expect("free rwlock must read");
  let mut write_fut = Box::pin(lock.write());
  assert!(poll_noop(write_fut.as_mut()).is_pending());
  let mut read_fut = pin!(lock.read());
  assert!(poll_noop(read_fut.as_mut()).is_pending());
  assert!(lock.try_read().is_err());
  // Cancelling the queued writer must let the readers behind it proceed even
  // while an earlier reader still holds its lease.
  drop(write_fut);
  let read_b = match poll_noop(read_fut.as_mut()) {
    Poll::Ready(guard) => guard,
    Poll::Pending => panic!("reader stayed blocked by a cancelled writer"),
  };
  assert!(lock.try_write().is_err());
  drop(read_a);
  drop(read_b);
  assert!(lock.try_write().is_ok());
}

#[test]
fn rwlock_waker_replace() {
  let lock = RwLock::new(0_u64);
  let write = lock.try_write().expect("free rwlock must write");
  let (waker_a, probe_a) = probe_waker();
  let (waker_b, probe_b) = probe_waker();
  let mut fut = pin!(lock.write());
  assert!(poll_once(fut.as_mut(), &waker_a).is_pending());
  assert!(poll_once(fut.as_mut(), &waker_b).is_pending());
  drop(write);
  assert_eq!(
    probe_a.wake_cnt.get(),
    0,
    "the replaced waker must not wake"
  );
  assert_eq!(probe_b.wake_cnt.get(), 1, "the latest waker must wake");
  assert!(matches!(poll_once(fut.as_mut(), &waker_b), Poll::Ready(_)));
  assert!(lock.try_write().is_ok());
}

#[test]
fn rwlock_read_refresh_release() {
  let lock = RwLock::new(0_u64);
  let write_slot = Cell::new(Some(lock.try_write().expect("free rwlock must write")));
  let (waker_a, probe_a) = probe_waker();
  let (waker_b, _probe_b) = probe_waker();
  probe_a.drop_hook.set(Some(release_rwlock_write));
  probe_a.arg.set(ptr::from_ref(&write_slot).cast::<()>());
  let mut fut = pin!(lock.read());
  assert!(poll_once(fut.as_mut(), &waker_a).is_pending());
  assert!(lock.try_read().is_err());
  // Replacing the stored waker drops the old one, whose destructor releases the
  // writer lease and grants the queued reader. The re-poll must observe the
  // grant and return the read guard instead of stranding the task.
  match poll_once(fut.as_mut(), &waker_b) {
    Poll::Ready(guard) => drop(guard),
    Poll::Pending => panic!("release during waker refresh stranded the read waiter"),
  }
  assert!(lock.try_write().is_ok());
}

#[test]
fn rwlock_write_refresh_release() {
  let lock = RwLock::new(0_u64);
  let read_slot = Cell::new(Some(lock.try_read().expect("free rwlock must read")));
  let (waker_a, probe_a) = probe_waker();
  let (waker_b, _probe_b) = probe_waker();
  probe_a.drop_hook.set(Some(release_rwlock_read));
  probe_a.arg.set(ptr::from_ref(&read_slot).cast::<()>());
  let mut fut = pin!(lock.write());
  assert!(poll_once(fut.as_mut(), &waker_a).is_pending());
  assert!(lock.try_write().is_err());
  // Replacing the stored waker drops the old one, whose destructor releases the
  // last read lease and grants the queued writer. The re-poll must observe the
  // grant and return the write guard instead of stranding the task.
  match poll_once(fut.as_mut(), &waker_b) {
    Poll::Ready(guard) => drop(guard),
    Poll::Pending => panic!("release during waker refresh stranded the write waiter"),
  }
  assert!(lock.try_write().is_ok());
}

#[test]
fn rwlock_debug_reenter() {
  let lock = Rc::new_cyclic(|weak| {
    RwLock::new(ReenterRwLock {
      lock: RefCell::new(weak.clone()),
    })
  });
  // A free lock is formatted under a read guard, so the payload's own
  // `try_write` hits `WouldBlock` instead of aliasing the guarded value.
  assert_eq!(format!("{lock:?}"), "RwLock { state: 0, val: reenter }");

  // A queued writer blocks `try_read`, so the payload stays unformatted and no
  // reference to the value is ever formed.
  let read = lock.try_read().expect("free rwlock must read");
  let mut write_fut = Box::pin(lock.write());
  assert!(poll_noop(write_fut.as_mut()).is_pending());
  assert_eq!(format!("{lock:?}"), "RwLock { state: 1 }");
  drop(write_fut);
  drop(read);
  assert!(lock.try_write().is_ok());
}

#[test]
fn rwlock_wake_reenter() {
  let lock = RwLock::new(0_u64);
  let write = lock.try_write().expect("free rwlock must write");
  let (waker, probe) = probe_waker();
  probe.wake_hook.set(Some(reenter_rwlock));
  probe.arg.set(ptr::from_ref(&lock).cast::<()>());
  let mut read_fut = pin!(lock.read());
  assert!(poll_once(read_fut.as_mut(), &waker).is_pending());
  drop(write);
  assert_eq!(probe.wake_cnt.get(), 1);
  let read = match poll_once(read_fut.as_mut(), &waker) {
    Poll::Ready(guard) => guard,
    Poll::Pending => panic!("granted reader stayed pending"),
  };
  drop(read);
  assert!(lock.try_write().is_ok());
}

#[test]
fn rwlock_cancel_queued_write_behind_write() {
  let lock = RwLock::new(0_u64);
  let write = lock.try_write().expect("free rwlock must write");
  let mut write_fut = Box::pin(lock.write());
  assert!(poll_noop(write_fut.as_mut()).is_pending());
  let mut read_fut = pin!(lock.read());
  assert!(poll_noop(read_fut.as_mut()).is_pending());
  // The remaining writer still holds the lock, so this cancellation must not
  // grant the reader yet.
  drop(write_fut);
  assert!(poll_noop(read_fut.as_mut()).is_pending());
  assert!(lock.try_read().is_err());
  drop(write);
  let read = match poll_noop(read_fut.as_mut()) {
    Poll::Ready(guard) => guard,
    Poll::Pending => panic!("reader was not granted after the writer released"),
  };
  drop(read);
  assert!(lock.try_write().is_ok());
}

#[test]
fn rwlock_cancel_granted_write() {
  let lock = RwLock::new(0_u64);
  let read = lock.try_read().expect("free rwlock must read");
  let mut write_fut = Box::pin(lock.write());
  assert!(poll_noop(write_fut.as_mut()).is_pending());
  let mut read_fut = pin!(lock.read());
  assert!(poll_noop(read_fut.as_mut()).is_pending());
  // Releasing the reader grants the queued writer, which is then cancelled
  // before it polls; the reader behind it must take over.
  drop(read);
  drop(write_fut);
  let read_b = match poll_noop(read_fut.as_mut()) {
    Poll::Ready(guard) => guard,
    Poll::Pending => panic!("reader behind the cancelled writer was not granted"),
  };
  drop(read_b);
  assert!(lock.try_write().is_ok());
}

#[test]
fn rwlock_cancel_granted() {
  let lock = RwLock::new(0_u32);
  let read = lock.try_read().expect("free rwlock must read");
  let mut write_fut = Box::pin(lock.write());
  assert!(poll_noop(write_fut.as_mut()).is_pending());
  drop(read);
  // The writer baton arrived, so cancelling must release the write lease.
  drop(write_fut);
  assert!(lock.try_write().is_ok());

  let write = lock.try_write().expect("free rwlock must write");
  let mut read_a = Box::pin(lock.read());
  let mut read_b = Box::pin(lock.read());
  assert!(poll_noop(read_a.as_mut()).is_pending());
  assert!(poll_noop(read_b.as_mut()).is_pending());
  drop(write);
  // Both readers own a granted lease, so cancelling one leaves one count.
  drop(read_a);
  assert!(lock.try_write().is_err());
  drop(read_b);
  assert!(lock.try_write().is_ok());
}

#[test]
fn rwlock_cancel_fuzz() {
  let mut state = SEED;
  for _ in 0..ROUND_CNT {
    let lock = RwLock::new(0_u64);
    let write_guard = lock.try_write().expect("free rwlock must write");
    // Churn short-lived waiters to model repeated `select` timeouts.
    for idx in 0..4 {
      let (waker, _probe) = probe_waker();
      if idx % 2 == 0 {
        let mut fut = pin!(lock.read());
        assert!(poll_once(fut.as_mut(), &waker).is_pending());
      } else {
        let mut fut = pin!(lock.write());
        assert!(poll_once(fut.as_mut(), &waker).is_pending());
      }
    }
    let mut read_li: Vec<ReadSlot<'_>> = Vec::new();
    let mut write_li: Vec<WriteSlot<'_>> = Vec::new();
    for _ in 0..WAITER_CNT {
      let (waker, _probe) = probe_waker();
      if rng_below(&mut state, 2) == 0 {
        let mut fut = Box::pin(lock.read());
        assert!(poll_once(fut.as_mut(), &waker).is_pending());
        read_li.push((fut, waker));
      } else {
        let mut fut = Box::pin(lock.write());
        assert!(poll_once(fut.as_mut(), &waker).is_pending());
        write_li.push((fut, waker));
      }
    }
    // Cancel queued waiters before any baton can be handed out.
    for _ in 0..2 {
      if rng_below(&mut state, 2) == 0 {
        cancel_slot(&mut read_li, &mut state);
      } else {
        cancel_slot(&mut write_li, &mut state);
      }
    }
    drop(write_guard);
    // Cancelling now may release a lease that a baton already granted.
    cancel_slot(&mut read_li, &mut state);
    cancel_slot(&mut write_li, &mut state);
    while !read_li.is_empty() || !write_li.is_empty() {
      let mut progressed = false;
      let mut idx = 0;
      while idx < read_li.len() {
        let slot = &mut read_li[idx];
        let ready = match poll_once(slot.0.as_mut(), &slot.1) {
          Poll::Ready(guard) => Some(guard),
          Poll::Pending => None,
        };
        if let Some(guard) = ready {
          drop(guard);
          drop(read_li.swap_remove(idx));
          progressed = true;
        } else {
          idx += 1;
        }
      }
      let mut idx = 0;
      while idx < write_li.len() {
        let slot = &mut write_li[idx];
        let ready = match poll_once(slot.0.as_mut(), &slot.1) {
          Poll::Ready(guard) => Some(guard),
          Poll::Pending => None,
        };
        if let Some(guard) = ready {
          drop(guard);
          drop(write_li.swap_remove(idx));
          progressed = true;
        } else {
          idx += 1;
        }
      }
      assert!(progressed, "rwlock waiters made no progress");
    }
    assert!(lock.try_write().is_ok());
  }
}
