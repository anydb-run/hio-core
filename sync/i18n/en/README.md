# hio_sync

hio's single-core synchronization primitives, covering mutexes, read-write locks, semaphores, notifications, shutdown gates, cancellation broadcasts, state broadcasts (`Watch`), and multi-producer single-consumer channels.

At runtime, each OS thread owns one execution core exclusively; primitives are never shared across threads, so all state lives in plain cells and the hot paths contain no atomic instructions. Waiters for mutexes, reader-writer locks, semaphores, notifications, and multi-producer channels park their nodes on the caller's stack in an intrusive linked list; suspend, wake, and cancel all run without heap allocation. When a resource is released, ownership is handed directly to the head of the queue—no thundering herd, no lost wakeup.

## Performance Evaluation

${ ./bench.md }

## Core features

- Cancellation safety: when `select` or a timeout drops a waiting Future, the node is unlinked precisely; a waiter that already holds ownership returns the resource and continues waking subsequent waiters.
- Writer priority: once the read-write lock queue is non-empty, new readers no longer cut in line, preventing a steady stream of readers from starving writers.
- Partial fill: a single semaphore release can satisfy part of the head waiter's request first, leaving the remaining permits for the next round—neither order nor permits are lost.
- State broadcast: `watch` provides single-core, zero-allocation broadcasting of the latest value; producers overwrite the state in place and increment a version number, while consumers subscribe to updates via an intrusive linked list, skipping intermediate states.

## Feature Gates

- `std` (default): only pass-through for `hio_slab/std`; the primitives themselves are always compiled with `#![no_std]` + `alloc`.
- `hio_exec`: brings in `hio_exec`, providing `acquire_timeout`, `acquire_pair_timeout`, `acquire_pair_timeout_owned`, and `AcquireTimeoutError`.

## File Layout

- `src/lib.rs`: Package-level overview and public exports.
- `src/waiter.rs`: Shared wait nodes and batch authorization.
- `src/error.rs`: Error types for locking, permits, and channels.
- `src/mutex.rs`: Mutex, mutex guard, and waiting Future.
- `src/rwlock.rs`: Read-write lock, read guard, write guard, and waiting Future.
- `src/sem.rs`: Counting semaphore, permit lease, and waiting Future.
- `src/notify.rs`: One-shot and broadcast notifications.
- `src/gate.rs`: Closing gate, in-flight count, and drain waiting.
- `src/abort.rs`: canceling broadcasts, `AbortGuard` destructors for cancellation guards, clonable tokens, and listening futures.
- `src/mpsc.rs`: Bounded multi-producer single-consumer channel.
- `src/watch.rs`: Single-core latest-value broadcast channel (`Watch`).
- `examples/sync_core.rs`: Demo running core primitives on a single-core context.

## Usage and Interface

```rust
//! Runs cooperative tasks on a single-core context, demonstrating mutexes, reader-writer locks, semaphores, notifications,
//! and multi-producer channels.

use std::{cell::Cell, rc::Rc};

use hio_exec::{CoreContext, spawn_local, yield_now};
use hio_sync::{Mutex, Notify, RwLock, Semaphore, mpsc};

fn main() {
  let ctx = CoreContext::new();
  let _guard = ctx.enter();

  // Mutex: four tasks hold the lock across yields and each increment it by one.
  let counter = Rc::new(Mutex::new(0_u32));
  for _ in 0..4 {
    let counter = Rc::clone(&counter);
    spawn_local(async move {
      let mut val = counter.lock().await;
      let seen = *val;
      // The guard remains held, so the next task can see the updated value.
      yield_now().await;
      *val = seen + 1;
    })
    .detach();
  }

  // Read/write lock: three readers share the lease, and the writer waits for the last reader to finish.
  let rw = Rc::new(RwLock::new(5_u32));
  let live_reader = Rc::new(Cell::new(0_u32));
  let peak_reader = Rc::new(Cell::new(0_u32));
  let read_sum = Rc::new(Cell::new(0_u32));
  for _ in 0..3 {
    let rw = Rc::clone(&rw);
    let live = Rc::clone(&live_reader);
    let peak = Rc::clone(&peak_reader);
    let sum = Rc::clone(&read_sum);
    spawn_local(async move {
      let read = rw.read().await;
      live.set(live.get() + 1);
      peak.set(peak.get().max(live.get()));
      yield_now().await;
      sum.set(sum.get() + *read);
      live.set(live.get() - 1);
    })
    .detach();
  }
  {
    let rw = Rc::clone(&rw);
    spawn_local(async move {
      let mut write = rw.write().await;
      *write += 10;
      yield_now().await;
      *write += 1;
    })
    .detach();
  }

  // Semaphore: a batch request is partially satisfied first, then fully satisfied.
  let sem = Rc::new(Semaphore::new(0));
  let sem_held = Rc::new(Cell::new(0_usize));
  let sem_left = Rc::new(Cell::new(0_usize));
  {
    let sem = Rc::clone(&sem);
    let held = Rc::clone(&sem_held);
    let left = Rc::clone(&sem_left);
    spawn_local(async move {
      let mut permit = sem.acquire(3).await.expect("the semaphore stays open");
      held.set(permit.cnt());
      let one = permit
        .split(1)
        .expect("the lease holds at least one permit");
      // A split-off lease returns its permit as soon as it is dropped.
      drop(one);
      held.set(permit.cnt());
      drop(permit);
      left.set(sem.available_permit());
    })
    .detach();
  }
  {
    let sem = Rc::clone(&sem);
    spawn_local(async move {
      yield_now().await;
      // Two permits fill only part of the queued requests.
      sem.add_permit(2);
      yield_now().await;
      // Adding two more fills the requests and leaves one remaining.
      sem.add_permit(2);
    })
    .detach();
  }

  // Notification: a pre-stored one-shot permit plus one broadcast wakes every waiter.
  let notify = Rc::new(Notify::new());
  let notify_cnt = Rc::new(Cell::new(0_u32));
  notify.notify_one();
  for _ in 0..3 {
    let notify = Rc::clone(&notify);
    let cnt = Rc::clone(&notify_cnt);
    spawn_local(async move {
      notify.notified().await;
      cnt.set(cnt.get() + 1);
    })
    .detach();
  }
  {
    let notify = Rc::clone(&notify);
    spawn_local(async move {
      yield_now().await;
      notify.notify_waiter_li();
    })
    .detach();
  }

  // Multi-producer channel: two senders block on a channel with only two slots,
  // a receiver drains them in batches.
  let (tx, mut rx) = mpsc::channel::<u32>(2);
  let recv_cnt = Rc::new(Cell::new(0_usize));
  let batch_cnt = Rc::new(Cell::new(0_usize));
  let mpsc_cap = Rc::new(Cell::new(0_usize));
  {
    let tx = tx.clone();
    spawn_local(async move {
      for val in 0..4 {
        tx.send(val).await.expect("the receiver stays open");
      }
    })
    .detach();
  }
  spawn_local(async move {
    for val in 4..8 {
      tx.send(val).await.expect("the receiver stays open");
    }
  })
  .detach();
  {
    let cnt = Rc::clone(&recv_cnt);
    let batch_n = Rc::clone(&batch_cnt);
    let cap = Rc::clone(&mpsc_cap);
    spawn_local(async move {
      let mut out = Vec::new();
      loop {
        let n = rx.recv_many(&mut out, 3).await;
        if n == 0 {
          break;
        }
        batch_n.set(batch_n.get() + 1);
      }
      cnt.set(out.len());
      cap.set(rx.max_capacity());
    })
    .detach();
  }

  ctx.drive_until_idle();

  println!(
    "sync: mutex {}, read sum {}, reader peak {}, rw {}, sem held {}, sem left {}, notify {}, mpsc {} in {} batch, mpsc cap {}",
    *counter.try_lock().expect("the mutex is free"),
    read_sum.get(),
    peak_reader.get(),
    *rw.try_read().expect("the rwlock is free"),
    sem_held.get(),
    sem_left.get(),
    notify_cnt.get(),
    recv_cnt.get(),
    batch_cnt.get(),
    mpsc_cap.get(),
  );
}
```

The demo runs on a deterministic single core and prints `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, mpsc 8 in 4 batch, mpsc cap 2`.

## Interface

### Mutex

`Mutex<T>` provides `new`, `try_lock`, `lock`, `is_locked`, `get_mut`, and `into_inner`. `lock` returns a `MutexLockFut`; waiters queue in FIFO order. `MutexGuard` implements `Deref` and `DerefMut`, handing the lock to the head of the queue on drop. `Mutex` also implements `Default`, `From<T>`, and `Debug`.

### Read-Write Lock

`RwLock<T>` provides `new`, `try_read`, `try_write`, `read`, `write`, `get_mut`, and `into_inner`. `RwLockReadFut` and `RwLockWriteFut` yield `RwLockReadGuard` and `RwLockWriteGuard` respectively. When the queue is non-empty, new readers do not cut in line; releasing the write lock admits a contiguous run of readers at the head in one batch.

### Semaphore

`Semaphore::new(permit)` creates a semaphore; `MAX_PERMIT` is the upper limit for a single request and the total permit count. `acquire(n)` returns an `AcquireFut`; waiters acquire in FIFO order, and the head of the queue may receive partial permits first. `try_acquire(n)` returns a `SemaphorePermit` or `TryAcquireError` immediately, and rejects cut-in-line when waiters are already queued.

`add_permit`, `forget_permit`, `available_permit`, `limit`, `update_limit`, `is_closed`, and `close` manage permit counts, limits, and closed state. `SemaphorePermit` provides `cnt`, `forget`, `split`, and `merge`, automatically returning permits on drop; `OwnedSemaphorePermit` owns an `Rc<Semaphore>` and can be moved across `.await`.

Paired acquisition avoids holding one lock while waiting on another: `try_acquire_pair(a, na, b, nb)` atomically attempts both semaphores, immediately refunding on any failure. `acquire_pair` first acquires `a`, then makes a single non-blocking attempt on `b`; on failure it returns `a` and queues on `b`, so no deadlock can occur. `Semaphore` also has same-named methods, along with `try_acquire_pair_owned` which accepts `Rc<Self>`.

With the `hio_exec` feature enabled, `acquire_timeout(n, dur)`, `acquire_pair_timeout`, and `acquire_pair_timeout_owned` are additionally available; both timeout and cancellation refund already-acquired permits, with the error type being `AcquireTimeoutError`.

### Notification

`Notify` provides `new`, `notified`, `notify_one`, and `notify_waiter_li`. `notify_one` wakes the head waiter; if no waiters exist, it stores a single permit for the next call. `notify_waiter_li` broadcasts a wakeup to all waiters queued at the time of the call. `Notified` implements `Future<Output = ()>`; `enable` allows pre-registration without providing a waker.

### Multi-Producer, Single-Consumer Channel

`mpsc::channel::<T>(cap)` returns a clonable `Sender<T>` and a unique `Receiver<T>`; `cap` must be greater than zero.

`Sender` provides `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity`, and `max_capacity`. The buffer is allocated on the first send and grows on demand up to `cap`; when slots are exhausted, `send` returns a `SendFut` that suspends the sender in FIFO order.

`Receiver` provides `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity`, and `max_capacity`. `recv` returns `RecvFut`, yielding `Option<T>`; `recv_many(out, limit)` returns `RecvManyFut`, moving up to `limit` values in one call and returning the count; a return of `0` indicates the channel is closed and drained, or `limit` itself is zero. `close` stops receiving new values and wakes blocked senders with `SendError`.

### State Broadcast

`watch::channel(init)` creates a `(WatchTx<T>, WatchRx<T>)` pair sharing the same `Watch`, with an initial version of `0` and the returned receiver considered read by default.

- `Watch<T>`: can be embedded directly without `Rc`; provides `new`, `version`, `is_closed`, `borrow`, `send`, `send_replace`, `send_modify`, `send_if_modified`, `close`, and `changed`, and implements `Default` and `Debug`.
- `WatchTx<T>`: a cloneable sender providing `send`, `send_replace`, `send_modify`, `send_if_modified`, `borrow`, `subscribe`, `is_closed`, and `close`; the channel is automatically closed when the last sender is dropped.
- `WatchRx<T>`: a cloneable subscriber that tracks its own read version; provides `borrow`, `borrow_and_update`, `has_changed`, `mark_unchanged`, `mark_changed`, `changed`, and `wait_until`.
- `WatchRef<'a, T>`: a shared borrow guard implementing `Deref<Target = T>`, providing `version` and `has_changed`.
- `WatchChangedFut<'a, T>`: a zero-allocation `!Unpin` Future returned by `Watch::changed` and `WatchRx::changed`, completing with `Result<(), WatchClosed>`.

### Close gate

`Gate::enter` returns a `GateGuard` while the gate is still open and increments the in-progress count; `enter_owned` returns a non-borrowing `GateGuardOwned` backed by `Rc<Gate>`, which can be moved into tasks. `close` closes the gate immediately; the returned `GateCloseFut` completes once all guards are dropped. `active_cnt`, `is_closed`, and `close` are used for drain-on-shutdown; a closed gate rejects new entries and returns `GateClosed`.

### Abort broadcast

`AbortSource::abort` sets the flag immediately and wakes all listeners; `token` returns a clonable `AbortToken`. Both `AbortSource` and `AbortToken` provide `is_aborted`, `check`, and `aborted`: `check` returns `AbortedError` if already cancelled, and `aborted` returns an `AbortFut`. Listeners place their node on the stack to join the wait chain; neither cancellation nor drop allocates memory.

### Errors

`TryLockError::WouldBlock` indicates a failed non-blocking lock attempt, shared between mutex and read-write lock. `TryAcquireError` distinguishes `Closed` from `NoPermit`; `ClosedError` indicates the semaphore is closed; `GateClosed` indicates the gate is closed; `WatchClosed` indicates the state broadcast channel is closed with no unread version; `AbortedError` indicates cancellation has been signaled.

`TryRecvError` distinguishes `Empty` from `Closed`. `SendError<T>` and `TrySendError<T>` retain the value that could not be sent; the latter further distinguishes `Full` from `Closed` and provides `into_inner`.

Errors with fixed messages implement `Display` and `Error` via the internal `fixed_error!` macro, performing no allocation and carrying no text. With `hio_exec` enabled, `AcquireTimeoutError` distinguishes `Closed` from `TimedOut`.

## Performance Benchmark Details

${ ./bench/detail.md }
