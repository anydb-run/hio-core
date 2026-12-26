//! Owned semaphore acquisition tests for `Rc<Semaphore>` (`try_acquire_owned`, `acquire_owned`,
//! and `acquire_timeout_owned`).

#[cfg(feature = "hio_exec")]
use core::time::Duration;
use core::{
  cell::Cell,
  future::Future,
  pin::pin,
  task::{Context, Poll, Waker},
};
use std::rc::Rc;

use hio_exec::{CoreContext, JoinHandle, spawn_local};
#[cfg(feature = "hio_exec")]
use hio_sync::AcquireTimeoutError;
use hio_sync::{ClosedError, OwnedSemaphorePermit, Semaphore, TryAcquireError};

type TestResult = Result<(), String>;

fn take_joined<T: 'static>(join: JoinHandle<T>) -> Result<T, String> {
  let mut join = pin!(join);
  let mut cx = Context::from_waker(Waker::noop());
  match join.as_mut().poll(&mut cx) {
    Poll::Ready(Ok(val)) => Ok(val),
    Poll::Ready(Err(err)) => Err(format!("task failed to join: {err:?}")),
    Poll::Pending => Err(String::from("expected joined task to be ready")),
  }
}

#[test]
fn try_acquire_owned_keeps_semaphore_alive_and_refunds_on_drop() -> TestResult {
  let sem = Rc::new(Semaphore::new(3));
  let weak = Rc::downgrade(&sem);
  let permit = sem
    .try_acquire_owned(2)
    .map_err(|err| format!("free permits should succeed: {err:?}"))?;
  assert_eq!(permit.cnt(), 2);
  assert_eq!(sem.available_permit(), 1);
  assert_eq!(
    sem.try_acquire_owned(2).err(),
    Some(TryAcquireError::NoPermit)
  );

  // Drop the caller handle; the owned permit keeps the semaphore alive and releases on drop.
  drop(sem);
  let strong = weak
    .upgrade()
    .ok_or_else(|| String::from("owned permit must keep semaphore alive"))?;
  assert_eq!(strong.available_permit(), 1);
  drop(permit);
  assert_eq!(strong.available_permit(), 3);

  strong.close();
  assert_eq!(
    strong.try_acquire_owned(1).err(),
    Some(TryAcquireError::Closed)
  );
  Ok(())
}

#[test]
fn acquire_owned_waits_fifo_and_handles_close() -> TestResult {
  let ctx = CoreContext::with_now_ns(0);
  let _enter = ctx.enter();

  let sem = Rc::new(Semaphore::new(2));
  let held = sem
    .try_acquire_owned(2)
    .map_err(|err| format!("initial try_acquire_owned failed: {err:?}"))?;

  let granted: Rc<Cell<Option<OwnedSemaphorePermit>>> = Rc::new(Cell::new(None));
  let task = spawn_local({
    let sem = Rc::clone(&sem);
    let granted = Rc::clone(&granted);
    async move { sem.acquire_owned(2).await.map(|p| granted.set(Some(p))) }
  });

  ctx.drive_until_idle();
  assert!(granted.take().is_none());

  drop(held);
  ctx.drive_until_idle();
  let res = take_joined(task)?;
  res.map_err(|err| format!("acquire_owned failed after release: {err:?}"))?;
  let permit = granted
    .take()
    .ok_or_else(|| String::from("missing granted owned permit"))?;
  assert_eq!(permit.cnt(), 2);
  assert_eq!(sem.available_permit(), 0);
  drop(permit);
  assert_eq!(sem.available_permit(), 2);

  // Contended waiter receives `ClosedError` once the semaphore closes.
  let hold_one = sem
    .try_acquire_owned(1)
    .map_err(|err| format!("hold_one failed: {err:?}"))?;
  let wait_closed = spawn_local({
    let sem = Rc::clone(&sem);
    async move { sem.acquire_owned(2).await }
  });
  ctx.drive_until_idle();
  sem.close();
  ctx.drive_until_idle();
  let closed_res = take_joined(wait_closed)?;
  assert!(matches!(closed_res, Err(ClosedError)));
  drop(hold_one);
  Ok(())
}

#[cfg(feature = "hio_exec")]
#[test]
fn acquire_timeout_owned_expires_and_succeeds_when_free() -> TestResult {
  let ctx = CoreContext::with_now_ns(0);
  let _enter = ctx.enter();

  let sem = Rc::new(Semaphore::new(1));
  let hold = sem
    .try_acquire_owned(1)
    .map_err(|err| format!("initial hold failed: {err:?}"))?;

  let timed_task = spawn_local({
    let sem = Rc::clone(&sem);
    async move { sem.acquire_timeout_owned(1, Duration::from_millis(2)).await }
  });
  ctx.drive_until_idle();
  ctx.advance_time(3_000_000);
  ctx.drive_until_idle();
  let timed_res = take_joined(timed_task)?;
  assert!(matches!(timed_res, Err(AcquireTimeoutError::TimedOut)));

  drop(hold);
  assert_eq!(sem.available_permit(), 1);
  let ok_task = spawn_local({
    let sem = Rc::clone(&sem);
    async move {
      let permit = sem
        .acquire_timeout_owned(1, Duration::from_millis(2))
        .await
        .map_err(|err| format!("free acquire_timeout_owned failed: {err:?}"))?;
      assert_eq!(permit.cnt(), 1);
      drop(permit);
      Ok::<(), String>(())
    }
  });
  ctx.drive_until_idle();
  take_joined(ok_task)??;
  assert_eq!(sem.available_permit(), 1);
  Ok(())
}
