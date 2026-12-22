//! Edge-case tests for `Guarded`.

use core::{
  cell::Cell,
  future::Future,
  pin::Pin,
  task::{Context, Poll},
  time::Duration,
};
use std::{rc::Rc, time::Instant};

use hio_ctrl::{Guarded, GuardedOut};
use hio_exec::{Executor, sleep, spawn_local};
use hio_mock::MockDriver;
use hio_sync::AbortSource;
use hio_trait::DriverCfg;

/// Future that stays pending and counts how often it was polled.
struct CountingPending<'a>(&'a Cell<usize>);

impl Future for CountingPending<'_> {
  type Output = ();

  fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
    self.0.set(self.0.get() + 1);
    Poll::Pending
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
  Statement,
  Transaction,
}

#[test]
fn guarded_reports_done_abort_and_expired_on_mock_clock() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    // 1. A ready inner future wins over both signals.
    let src = AbortSource::new();
    let token = src.token();
    let out = Guarded::tagged(
      async { 7 },
      Some(&token),
      Some((Instant::now() + Duration::from_secs(10), Kind::Statement)),
    )
    .await;
    assert_eq!(out, GuardedOut::Done(7));

    // 2. An already-aborted token is reported after one poll of the inner future.
    src.abort();
    let poll_cnt = Cell::new(0);
    let out = Guarded::new(CountingPending(&poll_cnt), Some(&token), None).await;
    assert_eq!(out, GuardedOut::Aborted);
    assert_eq!(poll_cnt.get(), 1);

    // 3. An elapsed deadline reports its tag.
    let src = AbortSource::new();
    let token = src.token();
    let out = Guarded::tagged(
      CountingPending(&poll_cnt),
      Some(&token),
      Some((Instant::now() - Duration::from_millis(1), Kind::Transaction)),
    )
    .await;
    assert_eq!(out, GuardedOut::Expired(Kind::Transaction));
    assert_eq!(poll_cnt.get(), 2);

    // 4. An abort while pending stops the race without waiting for the deadline.
    let src = Rc::new(AbortSource::new());
    let token = src.token();
    let src_wake = Rc::clone(&src);
    let cancel_task = spawn_local(async move {
      sleep(Duration::from_millis(10)).await;
      src_wake.abort();
    });
    let out = Guarded::tagged(
      CountingPending(&poll_cnt),
      Some(&token),
      Some((Instant::now() + Duration::from_secs(10), Kind::Statement)),
    )
    .await;
    assert_eq!(out, GuardedOut::Aborted);
    cancel_task.await.expect("cancel task");

    // 5. The deadline elapses while the inner future stays pending.
    let src = AbortSource::new();
    let token = src.token();
    let out = Guarded::tagged(
      CountingPending(&poll_cnt),
      Some(&token),
      Some((Instant::now() + Duration::from_millis(10), Kind::Statement)),
    )
    .await;
    assert_eq!(out, GuardedOut::Expired(Kind::Statement));
    assert!(poll_cnt.get() >= 5);

    // 6. Without any signal the race is the inner future itself.
    let out = Guarded::new(async { 1 }, None, None).await;
    assert_eq!(out, GuardedOut::Done(1));
  });
}
