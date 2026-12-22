//! Remote spawn of `!Send` futures onto a chosen core.
//!
//! A producer on any thread pushes a type-erased [`SpawnJob`] into the inbox of
//! one target core, then claims the `SLEEPING -> NOTIFIED` edge of that core
//! through [`WakeMatrix`]. The owning thread drains the inbox while its
//! [`CoreContext`](hio_exec::CoreContext) is entered, calls the stored
//! [`AsyncFnOnce`] there, and schedules the resulting future with
//! [`hio_exec::try_spawn_local`].
//!
//! The split is intentional: the closure environment and the output must be
//! `Send`, while the future the closure builds on the target core may hold
//! `Rc`, `Cell`, `RefCell` or any other thread-local state, because it is
//! constructed and polled on that one core.
//!
//! The output travels back through a lock-free single-value cell, so the
//! awaiting [`RemoteJoinHandle`] may live on another core, in an external async
//! executor or in a plain `block_on` loop.

use core::{
  cell::Cell,
  future::Future,
  marker::PhantomData,
  pin::Pin,
  task::{Context, Poll},
};
use std::{
  panic::{AssertUnwindSafe, catch_unwind},
  sync::Arc,
};

use hio_exec::try_spawn_local;
use hio_queue::{OneshotRx, OneshotTx, RecvErr, oneshot};
use hio_trait::RemoteWake;

use crate::{
  error::{MeshError, Result},
  mpsc::MpscInbox,
  wake::WakeMatrix,
};

/// Awaitable result of one [`SpawnClient::spawn_on`] call.
///
/// The handle is `Unpin` and `Send` for `T: Send`, so it may be awaited
/// on the origin core, on a third core or in a foreign executor. Dropping it
/// detaches the task: the closure keeps running on its target core and the
/// output is dropped when it arrives.
///
/// The handoff is one [`hio_queue::oneshot`], so the target core publishes the
/// result with a single release and never takes a lock to wake the awaiter. The
/// receiver owns its slot directly, so the handle is not `Sync`.
///
/// The handle settles only after the destination [`SpawnWorker`] drains its
/// inbox and the target core polls the task, so a core that is never driven
/// leaves it pending.
#[must_use = "dropping the handle detaches the task and discards its output"]
pub struct RemoteJoinHandle<T: Send> {
  /// Single-value handoff filled by the target core.
  rx: OneshotRx<Result<T>>,
}

impl<T: Send> Future for RemoteJoinHandle<T> {
  type Output = Result<T>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    match Pin::new(&mut self.get_mut().rx).poll(cx) {
      Poll::Ready(Ok(res)) => Poll::Ready(res),
      // The target core shut down before the job ran, or dropped its sender.
      Poll::Ready(Err(RecvErr::Closed)) => Poll::Ready(Err(MeshError::ChannelClosed)),
      Poll::Pending => Poll::Pending,
    }
  }
}

/// Builds the two halves of one remote single-value channel.
#[inline]
fn remote_oneshot<T: Send>() -> (OneshotTx<Result<T>>, RemoteJoinHandle<T>) {
  let (tx, rx) = oneshot();
  (tx, RemoteJoinHandle { rx })
}

/// Future adapter that turns a panic raised while polling into [`MeshError::TaskPanicked`].
struct CatchUnwind<F> {
  /// Future built on the target core; it need not be `Send`.
  fut: F,
}

impl<F: Future> Future for CatchUnwind<F> {
  type Output = Result<F::Output>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    // SAFETY: the future is never moved out of the adapter; only a pinned
    // reference to the field is produced, so its address stays stable.
    let fut = unsafe { self.map_unchecked_mut(|this| &mut this.fut) };
    match catch_unwind(AssertUnwindSafe(move || fut.poll(cx))) {
      Ok(Poll::Ready(val)) => Poll::Ready(Ok(val)),
      Ok(Poll::Pending) => Poll::Pending,
      Err(_) => Poll::Ready(Err(MeshError::TaskPanicked)),
    }
  }
}

/// One type-erased action that must execute on a specific core.
pub(crate) struct SpawnJob {
  /// Action invoked by the owning core thread.
  call: Box<dyn FnOnce() + Send + 'static>,
}

impl SpawnJob {
  /// Wraps `call` into a job that may cross a core boundary.
  #[inline]
  pub fn new(call: impl FnOnce() + Send + 'static) -> Self {
    Self {
      call: Box::new(call),
    }
  }

  /// Runs the action on the calling thread.
  #[inline]
  fn run(self) {
    (self.call)();
  }
}

/// Per-core MPSC inbox of [`SpawnJob`] shared between producers and its worker.
///
/// The push side is lock-free and safe from any thread, which is what
/// [`SpawnClient`] exposes. Draining stays private: the `pub(crate)` `drain`
/// runs only from the unique `!Sync` worker of the core or from the one
/// [`Sharded`](crate::Sharded) worker thread that owns this inbox, so the
/// single-consumer contract of [`MpscInbox`] is never violated.
pub(crate) struct SpawnInbox {
  /// Queue of jobs waiting for the owning core.
  inbox: MpscInbox<SpawnJob>,
  /// Dense index of the owning core.
  core: usize,
}

// SAFETY: producers only reach `push` and `has_pending`, which are the lock-free
// MPSC entry points of the inbox and may run concurrently. The single-consumer
// `drain` runs only from the unique `!Sync` worker of the core, or from the one
// shard thread that owns this particular inbox, so no two threads ever pop at
// the same time.
unsafe impl Sync for SpawnInbox {}

impl SpawnInbox {
  /// Builds an empty inbox for `core`.
  #[inline]
  pub(crate) fn new(core: usize) -> Self {
    Self {
      inbox: MpscInbox::new(),
      core,
    }
  }

  /// Dense index of the owning core.
  #[inline]
  pub fn core(&self) -> usize {
    self.core
  }

  /// Pushes one job from any thread.
  #[inline]
  pub(crate) fn push(&self, job: SpawnJob) {
    self.inbox.push(job);
  }

  /// Reports whether a job is queued or still being linked.
  #[inline]
  pub fn has_pending(&self) -> bool {
    self.inbox.has_pending()
  }

  /// Queues `f` for the owning core and returns its result handle.
  ///
  /// The closure and its output must be `Send`; the future it builds is created
  /// later, on the owning core, so it may borrow `!Send` state there.
  pub(crate) fn spawn_on<F, T>(&self, f: F) -> RemoteJoinHandle<T>
  where
    F: AsyncFnOnce() -> T + Send + 'static,
    T: Send + 'static,
  {
    let (tx, handle) = remote_oneshot();
    self.push(SpawnJob::new(move || dispatch(f, tx)));
    handle
  }

  /// Runs up to `limit` queued jobs on the calling core thread.
  pub(crate) fn drain(&self, limit: usize) -> usize {
    self.inbox.drain_batch(limit, SpawnJob::run)
  }
}

/// Core-thread half of a split [`SpawnHub`].
///
/// The worker is `Send` but deliberately `!Sync`: only the thread that owns it
/// drains the shared inbox, and that uniqueness is what keeps the single-consumer
/// pop sound across producers.
pub struct SpawnWorker<R: RemoteWake> {
  /// Dense index of the owning core.
  core: usize,
  /// Inbox drained by this worker.
  inbox: Arc<SpawnInbox>,
  /// Gates that wake parked cores.
  wake: Arc<WakeMatrix<R>>,
  /// Keeps the worker `!Sync` so a second thread cannot drain the inbox.
  _not_sync: PhantomData<Cell<()>>,
}

impl<R: RemoteWake> SpawnWorker<R> {
  /// Dense index of the owning core.
  #[inline]
  pub fn core(&self) -> usize {
    self.core
  }

  /// Reports whether a job is queued or still being linked.
  #[inline]
  pub fn has_pending(&self) -> bool {
    self.inbox.has_pending()
  }

  /// Runs up to `limit` jobs on the calling core thread.
  ///
  /// The caller must have entered the target `CoreContext`; without it every
  /// job is rejected and its join handle observes [`MeshError::ChannelClosed`].
  #[inline]
  pub fn drain_on_core(&self, limit: usize) -> usize {
    self.inbox.drain(limit)
  }

  /// Arms this core for sleep and rechecks the inbox under a full barrier.
  ///
  /// `has_pending` reports the caller's own work, such as a non-empty ready
  /// queue. Returns `true` when the core may park; call [`Self::finish_sleep`]
  /// after the park returns.
  pub fn prepare_sleep(&self, has_pending: impl FnOnce() -> bool) -> bool {
    // SAFETY: `split` takes `self.core` from `inbox.core()`, an index of the
    // `inbox_li` that `SpawnHub::new` sized from `wake.core_cnt()`.
    let gate = unsafe { self.wake.gate_at(self.core) };
    gate.prepare_sleep(|| self.inbox.has_pending() || has_pending())
  }

  /// Restores the running state after a parked core wakes up.
  #[inline]
  pub fn finish_sleep(&self) {
    // SAFETY: same constructor invariant as `prepare_sleep`.
    let gate = unsafe { self.wake.gate_at(self.core) };
    gate.finish_sleep();
  }

  /// Drains one batch and then tries to park.
  ///
  /// Returns `true` when the caller may park, in which case it must call
  /// [`Self::finish_sleep`] afterwards and loop back to [`Self::drain_on_core`].
  /// Returns `false` when work is already queued and the caller must keep
  /// running.
  #[inline]
  pub fn run_step(&self, limit: usize, has_pending: impl FnOnce() -> bool) -> bool {
    self.drain_on_core(limit);
    self.prepare_sleep(has_pending)
  }
}

/// Thread-safe producer half of a split [`SpawnHub`].
///
/// A client may be cloned into any thread or external pool. It only pushes and
/// notifies, so it never touches the single-consumer path of an inbox.
pub struct SpawnClient<R: RemoteWake> {
  /// Gates that wake parked cores.
  wake: Arc<WakeMatrix<R>>,
  /// One inbox per core, indexed by dense core position.
  inbox_li: Arc<[Arc<SpawnInbox>]>,
}

impl<R: RemoteWake> Clone for SpawnClient<R> {
  fn clone(&self) -> Self {
    Self {
      wake: Arc::clone(&self.wake),
      inbox_li: Arc::clone(&self.inbox_li),
    }
  }
}

/// Job queued by [`SpawnClient::spawn_on`], paired with its wake edge.
///
/// The handle always refers to a published job; the second element reports
/// whether the target core was notified.
pub type QueuedJob<T> = (RemoteJoinHandle<T>, Result<()>);

impl<R: RemoteWake> SpawnClient<R> {
  /// Number of cores reachable through this client.
  #[inline]
  pub fn core_cnt(&self) -> usize {
    self.inbox_li.len()
  }

  /// Schedules `f` to run on `target_core`.
  ///
  /// The closure environment must be `Send`, while the future it builds on the
  /// target core may be `!Send`: the body only runs while the destination
  /// thread is inside its `CoreContext`, and the future is polled there.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::InvalidCore`] when `target_core` is outside the
  /// matrix; nothing was queued in that case.
  ///
  /// The inner `Result` reports the wake edge of an already queued job. On
  /// [`MeshError::WakeFailed`] the job stays queued and its handle stays valid:
  /// retry only the notification with [`Self::notify`], never the push, then
  /// await the returned handle. The gate returns the edge to `CORE_SLEEPING`,
  /// so a retried notification still reaches a parked core.
  pub fn spawn_on<F, T>(&self, target_core: usize, f: F) -> Result<QueuedJob<T>>
  where
    F: AsyncFnOnce() -> T + Send + 'static,
    T: Send + 'static,
  {
    // Validated before anything is allocated or published.
    let gate = self.wake.gate(target_core)?;
    let handle = self.push_job(target_core, f);
    // The job is already published, so the wake outcome cannot be an outer
    // error: returning it there would drop the only handle to the queued job.
    let wake = gate.notify().map_err(MeshError::from);
    Ok((handle, wake))
  }

  /// Retries the wake edge of `target_core` without pushing another job.
  ///
  /// Use this after the inner result of [`Self::spawn_on`] reported
  /// [`MeshError::WakeFailed`]; the job is already queued, must not be submitted
  /// again, and its handle stays valid while the notification is retried.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::InvalidCore`] when `target_core` is outside the
  /// matrix, or [`MeshError::WakeFailed`] when the retried backend wake fails.
  pub fn notify(&self, target_core: usize) -> Result<()> {
    self.wake.gate(target_core)?.notify()?;
    Ok(())
  }

  /// Queues `f` on `target_core` and returns its result handle.
  ///
  /// The caller has already validated `target_core` against the wake matrix.
  fn push_job<F, T>(&self, target_core: usize, f: F) -> RemoteJoinHandle<T>
  where
    F: AsyncFnOnce() -> T + Send + 'static,
    T: Send + 'static,
  {
    // SAFETY: `spawn_on` validated `target_core` against `wake.core_cnt()`, and
    // `SpawnHub::new` sized `inbox_li` from the same count.
    let inbox = unsafe { self.inbox_li.get_unchecked(target_core) };
    inbox.spawn_on(f)
  }
}

/// Owns every per-core inbox and the wake matrix that gates them.
pub struct SpawnHub<R: RemoteWake> {
  /// Gates that wake parked cores.
  wake: Arc<WakeMatrix<R>>,
  /// One inbox per core, indexed by dense core position.
  inbox_li: Vec<Arc<SpawnInbox>>,
}

impl<R: RemoteWake> SpawnHub<R> {
  /// Builds one inbox per gate of `wake`.
  pub fn new(wake: WakeMatrix<R>) -> Self {
    let core_cnt = wake.core_cnt();
    let mut inbox_li = Vec::with_capacity(core_cnt);
    inbox_li.extend((0..core_cnt).map(|core| Arc::new(SpawnInbox::new(core))));
    Self {
      wake: Arc::new(wake),
      inbox_li,
    }
  }

  /// Number of cores reachable through this hub.
  #[inline]
  pub fn core_cnt(&self) -> usize {
    self.inbox_li.len()
  }

  /// Splits the hub into one worker per core and one cloneable client.
  pub fn split(self) -> (Vec<SpawnWorker<R>>, SpawnClient<R>) {
    let Self { wake, inbox_li } = self;
    let mut worker_li = Vec::with_capacity(inbox_li.len());
    worker_li.extend(inbox_li.iter().map(|inbox| SpawnWorker {
      core: inbox.core(),
      inbox: Arc::clone(inbox),
      wake: Arc::clone(&wake),
      _not_sync: PhantomData,
    }));
    let client = SpawnClient {
      wake,
      inbox_li: inbox_li.into(),
    };
    (worker_li, client)
  }
}

/// Runs on the target core: builds the future, contains its panic and schedules it.
///
/// The closure body and every poll execute on this thread, so the future may
/// borrow thread-local state freely. Its panic is converted into
/// [`MeshError::TaskPanicked`] instead of unwinding into the scheduler loop.
fn dispatch<F, T>(f: F, tx: OneshotTx<Result<T>>)
where
  F: AsyncFnOnce() -> T + 'static,
  T: Send + 'static,
{
  let fut = match catch_unwind(AssertUnwindSafe(move || f())) {
    Ok(fut) => fut,
    Err(_) => {
      // A dropped handle refuses the value, which simply drops here.
      let _ = tx.send(Err(MeshError::TaskPanicked));
      return;
    }
  };
  let deliver = async move {
    let res = CatchUnwind { fut }.await;
    // A detached or already-closed handle refuses the value; dropping it is
    // the documented behaviour of a dropped join handle.
    let _ = tx.send(res);
  };
  // A rejected spawn drops the future, and with it the sender, so a wait on the
  // handle ends with `ChannelClosed` instead of hanging.
  if let Ok(join) = try_spawn_local(deliver) {
    join.detach();
  }
}
