//! Regression test for the `invoke_on` / `stop` race (#1390).
//!
//! A job queued before the stop request must settle even though the worker may
//! leave its run loop before draining it normally, so no `RemoteJoinHandle` is
//! left pending in an inbox nothing drains again. Producers cannot outlive the
//! stop request: `stop` consumes the container.

#![expect(
  clippy::disallowed_methods,
  reason = "the test blocks a poller on a condition variable to observe cross-core wakeups"
)]

use core::{
  future::Future,
  pin::pin,
  task::{Context, Poll, Waker},
};
use std::{
  rc::Rc,
  sync::{Arc, Condvar, Mutex},
  task::Wake,
  thread,
  time::{Duration, Instant},
};

use hio_trait::{CoreId, IoDriver, IoResult, RemoteWake};

use super::{MeshError, Sharded};

/// Portable wake handle that parks the driver on a condition variable.
#[derive(Clone)]
struct ParkWake {
  state: Arc<(Mutex<bool>, Condvar)>,
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let mut fired = self
      .state
      .0
      .lock()
      .unwrap_or_else(|poison| poison.into_inner());
    *fired = true;
    self.state.1.notify_all();
    Ok(())
  }

  fn wake_from_core(&self, _core: CoreId) -> IoResult<()> {
    self.wake()
  }
}

/// Blocking driver that parks until a wake or the requested timeout.
struct ParkDriver {
  state: Arc<(Mutex<bool>, Condvar)>,
}

impl ParkDriver {
  fn new() -> Self {
    Self {
      state: Arc::new((Mutex::new(false), Condvar::new())),
    }
  }
}

impl IoDriver for ParkDriver {
  type Wake = ParkWake;

  fn local_wake(&self) -> Self::Wake {
    ParkWake {
      state: Arc::clone(&self.state),
    }
  }

  fn flush_submit(&self) -> IoResult<usize> {
    Ok(0)
  }

  fn submit_wait(&self, timeout: Option<Duration>) -> IoResult<usize> {
    let mut fired = self
      .state
      .0
      .lock()
      .unwrap_or_else(|poison| poison.into_inner());
    if !*fired {
      fired = match timeout {
        Some(dur) => {
          self
            .state
            .1
            .wait_timeout(fired, dur)
            .unwrap_or_else(|poison| poison.into_inner())
            .0
        }
        None => self
          .state
          .1
          .wait(fired)
          .unwrap_or_else(|poison| poison.into_inner()),
      };
    }
    *fired = false;
    Ok(0)
  }
}

/// Waker that unparks the thread driving the test future.
struct ThreadWake(thread::Thread);

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.0.unpark();
  }
}

/// Drives `fut` to completion, failing the test instead of hanging forever.
fn block_settled<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake(thread::current())));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  let deadline = Instant::now() + Duration::from_secs(10);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let now = Instant::now();
    assert!(now < deadline, "shard job never settled after stop");
    thread::park_timeout(deadline - now);
  }
}

/// Sentinel service value handed to every shard.
///
/// A single shard calls `init` with `core_idx == 0`, so the old `Ok` shorthand
/// built a service of `0`. Using an explicit non-zero value makes a job that
/// actually ran distinguishable from the default and from `ChannelClosed`.
const SVC: usize = 7;

#[test]
fn stop_settles_jobs_queued_before_shutdown() {
  let mut cluster = Sharded::start_with(
    1,
    |_core| Ok(Rc::new(ParkDriver::new())),
    |_core_idx| Ok::<usize, ()>(SVC),
  )
  .expect("start one shard");

  // Queue one job before the stop request; its handle must settle even though
  // the worker never gets to run it in the normal drain.
  let early = cluster
    .spawn_shard_call(0, async |svc: &usize| *svc * 2)
    .expect("queue before stop");

  // `stop` consumes the container, so this publishes the same flag it would.
  cluster.request_stop();

  let settled = block_settled(early);
  // A job queued before the stop request has exactly two legal settlements:
  //  * the worker drained it before observing the flag, so the handle yields
  //    the job's real result, `*svc * 2 == SVC * 2`;
  //  * the worker observed the flag first, so the not-yet-started job is
  //    dropped with the executor and surfaces as `ChannelClosed`, either as the
  //    job's own error (`Ok(Err(..))`) or as the cancelled join (`Err(..)`).
  // Anything else, such as the old `Ok(Ok(2))` from assuming `core_idx == 1`,
  // means either the value or the shutdown contract is wrong.
  const EXECUTED: usize = SVC * 2;
  assert!(
    matches!(
      settled,
      Ok(Ok(EXECUTED)) | Ok(Err(MeshError::ChannelClosed)) | Err(MeshError::ChannelClosed)
    ),
    "queued job must settle as `{EXECUTED}` or ChannelClosed, got {settled:?}"
  );

  drop(cluster);
}
