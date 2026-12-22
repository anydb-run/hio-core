// Recycle safety of the cold ticket inbox: a closed generation must preserve
// the count of a straggling producer and hand a clean inbox to its next owner.

use core::ptr::{self, NonNull};
use std::{
  sync::{
    Barrier,
    atomic::{AtomicU16, Ordering},
  },
  thread,
};

use hio_trait::DropTicket;

use super::*;

/// Current owner generation of `inbox`.
fn gen_of(inbox: &WakeInbox) -> u32 {
  (inbox.state.load(Ordering::Acquire) >> GEN_SHIFT) as u32
}

/// Recycle rounds that prove an inbox is reusable indefinitely; Miri runs far
/// fewer because each round touches an atomic queue.
#[cfg(miri)]
const ROUND_CNT: usize = 16;
/// Recycle rounds that prove an inbox is reusable indefinitely.
#[cfg(not(miri))]
const ROUND_CNT: usize = 100_000;

/// Release hook of the placeholder tickets the reuse loop drains itself.
unsafe fn forget_ticket(_ptr: NonNull<()>) {}

/// Pool owned by the straggler test, so parallel unit tests never share one.
static RACE_POOL: InboxPool = InboxPool::new();
/// Pool owned by the reuse loop test.
static REUSE_POOL: InboxPool = InboxPool::new();

/// User hook that blocks inside `wake` until the test releases it.
#[derive(Clone)]
struct StuckWake {
  /// Signalled once the hook is inside the user code.
  entered: Arc<Barrier>,
  /// Released by the test after `close` returned.
  release: Arc<Barrier>,
}

impl hio_trait::RemoteWake for StuckWake {
  fn wake(&self) -> hio_trait::IoResult<()> {
    self.entered.wait();
    self.release.wait();
    Ok(())
  }
}

/// A hook stuck in user code must not pin executor teardown: `close` leaks the
/// retired boxes and reports `None` after a finite wait instead of spinning on
/// the user count forever.
#[cfg_attr(
  miri,
  ignore = "close deliberately leaks the retired hook boxes a stuck caller may still hold"
)]
#[test]
fn close_is_bounded_when_a_hook_is_stuck() {
  let entered = Arc::new(Barrier::new(2));
  let release = Arc::new(Barrier::new(2));
  let slot = WakeHookSlot::new(WakeHook::new(StuckWake {
    entered: Arc::clone(&entered),
    release: Arc::clone(&release),
  }));
  thread::scope(|scope| {
    let remote = scope.spawn(|| slot.wake());
    entered.wait();
    let closed = slot.close();
    release.wait();
    remote
      .join()
      .expect("the blocked hook thread must not panic");
    // Returning at all proves the wait is bounded; `None` proves it gave up
    // instead of unboxing hooks a stuck caller may still hold.
    assert!(
      closed.is_none(),
      "a stuck hook must keep its retired boxes leaked"
    );
  });
}

/// A producer that entered its counted region after the owner's settle snapshot
/// must decrement the count it incremented, not a zeroed word.
#[test]
fn recycle_preserves_a_straggling_sender_count() {
  let pool = &RACE_POOL;
  let (inbox, epoch) = inbox_acquire(pool);

  // The owner closed the inbox and read its settle snapshot before the
  // straggler entered the counted region.
  inbox.state.fetch_or(CLOSED_BIT, Ordering::SeqCst);
  assert_eq!(inbox.state.load(Ordering::Acquire) & SENDER_MASK, 0);

  let entered = Barrier::new(2);
  let release = Barrier::new(2);
  thread::scope(|s| {
    s.spawn(|| {
      // The two `SENDER_UNIT` steps of `send_ticket` that a generation closed
      // between them still runs before returning the ticket.
      let prev = inbox.state.fetch_add(SENDER_UNIT, Ordering::Acquire);
      assert_ne!(
        prev & CLOSED_BIT,
        0,
        "the inbox was closed before the probe"
      );
      entered.wait();
      release.wait();
      inbox.state.fetch_sub(SENDER_UNIT, Ordering::Release);
    });
    entered.wait();
    // The owner recycles without another snapshot, exactly as it does after
    // `settled`.
    inbox_recycle(pool, inbox);
    release.wait();
  });

  assert_eq!(
    inbox.state.load(Ordering::Acquire) & SENDER_MASK,
    0,
    "the straggler decrement must cancel its increment instead of wrapping"
  );
  assert_eq!(gen_of(inbox), epoch.wrapping_add(1));

  // The next owner takes the same inbox back and retires it again.
  let (next, next_epoch) = inbox_acquire(pool);
  assert!(
    ptr::eq(next, inbox),
    "the pool must hand back the retired inbox"
  );
  assert_eq!(next_epoch, epoch.wrapping_add(1));
  inbox_recycle(pool, next);
  assert_eq!(next.state.load(Ordering::Acquire) & SENDER_MASK, 0);
}

/// An inbox survives an unbounded create/recycle cycle: every generation starts
/// with clean flags, accepts a ticket and returns its count to zero.
#[test]
fn recycled_inbox_stays_reusable() {
  let pool = &REUSE_POOL;
  let (first, _) = inbox_acquire(pool);
  inbox_recycle(pool, first);
  for _ in 0..ROUND_CNT {
    let (inbox, epoch) = inbox_acquire(pool);
    assert!(
      ptr::eq(inbox, first),
      "recycle must return the inbox to its pool"
    );
    // SAFETY: the loop drains the placeholder ticket itself, and its release
    // hook ignores the dangling pointer.
    let ticket = unsafe { DropTicket::new(NonNull::dangling(), forget_ticket) };
    inbox
      .send_ticket(epoch, ticket)
      .expect("a fresh generation accepts a ticket");
    // SAFETY: the test is the single consumer of this inbox.
    while let Some(ticket) = unsafe { inbox.ticket_queue.try_pop() } {
      // SAFETY: the ticket carries a dangling pointer and a no-op release hook.
      unsafe { ticket.exec_on_owner() };
    }
    inbox_recycle(pool, inbox);
    assert_eq!(
      inbox.state.load(Ordering::Acquire) & SENDER_MASK,
      0,
      "a recycled inbox must keep no flag or sender count"
    );
  }
  assert_eq!(
    pool.free_li.lock().len(),
    1,
    "one inbox must serve every recycle round"
  );
}

#[derive(Clone)]
struct CoreTrackWake {
  plain_cnt: Arc<AtomicUsize>,
  core_cnt: Arc<AtomicUsize>,
  last_core: Arc<AtomicU16>,
}

impl hio_trait::RemoteWake for CoreTrackWake {
  fn wake(&self) -> hio_trait::IoResult<()> {
    self.plain_cnt.fetch_add(1, Ordering::Relaxed);
    Ok(())
  }

  fn wake_from_core(&self, src_core: hio_trait::CoreId) -> hio_trait::IoResult<()> {
    self.core_cnt.fetch_add(1, Ordering::Relaxed);
    self.last_core.store(src_core.0, Ordering::Relaxed);
    Ok(())
  }
}

/// `hook_wake` routes through `wake_from_core` when the TLS core id is set.
#[test]
fn hook_wake_routes_to_wake_from_core_when_core_id_set() {
  use hio_trait::CoreId;

  use crate::tls::{current_core_id, set_current_core_id};

  let tracker = CoreTrackWake {
    plain_cnt: Arc::new(AtomicUsize::new(0)),
    core_cnt: Arc::new(AtomicUsize::new(0)),
    last_core: Arc::new(AtomicU16::new(u16::MAX)),
  };
  let hook = WakeHook::new(tracker.clone());

  set_current_core_id(None);
  assert_eq!(current_core_id(), None);
  hook.wake();
  assert_eq!(tracker.plain_cnt.load(Ordering::Relaxed), 1);
  assert_eq!(tracker.core_cnt.load(Ordering::Relaxed), 0);

  set_current_core_id(Some(CoreId(3)));
  assert_eq!(current_core_id(), Some(CoreId(3)));
  hook.wake();
  set_current_core_id(None);

  assert_eq!(tracker.plain_cnt.load(Ordering::Relaxed), 1);
  assert_eq!(tracker.core_cnt.load(Ordering::Relaxed), 1);
  assert_eq!(tracker.last_core.load(Ordering::Relaxed), 3);
}
