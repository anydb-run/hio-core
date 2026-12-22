[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio ਦੇ ਸਿੰਗਲ-ਕੋਰ ਸਿੰਕ੍ਰੋਨਾਈਜ਼ੇਸ਼ਨ ਪ੍ਰਮਿਟਿਵ, ਜੋ ਮਿਊਚੁਅਲ ਇਕਸਲੁਸ਼ਨ ਲਾਕ, ਰਿਡ-ਰਾਈਟ ਲਾਕ, ਸਿਮਾਫੋਰ, ਨੋਟੀਫੀਕੇਸ਼ਨ ਅਤੇ ਦੋ ਤਰ੍ਹਾਂ ਦੇ ਚੈਨਲ ਨੂੰ ਕਵਰ ਕਰਦੇ ਹਨ।

ਰੱਨਟਾਈਮ 'ਚ ਹਰ OS ਥ੍ਰਿੱਡ ਇੱਕ ਐਕਜ਼ਿਊਸ਼ਨ ਕੋਰ ਨੂੰ ਖੁਦ ਲਈ ਰਿਜ਼ਰਵ ਕਰਦੀ ਹੈ; ਪ੍ਰਮਿਟਿਵ ਕਦੇ ਵੀ ਥ੍ਰਿੱਡਾਂ ਵਿਚਕਾਰ ਸ਼ੇਅਰ ਨਹੀਂ ਹੁੰਦੇ, ਇਸ ਲਈ ਸਾਰਾ ਸਟੇਟ ਆਮ ਸੈੱਲਾਂ 'ਤੇ ਰਹਿੰਦਾ ਹੈ ਅਤੇ ਹੋਟ ਪਾਥ 'ਚ ਕੋਈ ਐਟਮਿਕ ਇੰਸਟ੍ਰਕਸ਼ਨ ਨਹੀਂ। ਮਿਊਚੁਅਲ ਇਕਸਲੁਸ਼ਨ ਲਾਕ, ਰਿਡ-ਰਾਈਟ ਲਾਕ, ਸਿਮਾਫੋਰ, ਨੋਟੀਫੀਕੇਸ਼ਨ ਅਤੇ ਮਲਟੀ-ਪ੍ਰੋਡਿਊਸਰ ਚੈਨਲ ਦੇ waiters nodes ਨੂੰ caller stack 'ਤੇ ਰੱਖ ਕੇ intrusively linked list 'ਚ ਜੋੜਦੇ ਹਨ; suspend, wake ਅਤੇ cancel ਵਿੱਚੋਂ ਕੋਈ ਵੀ memory allocate ਨਹੀਂ ਕਰਦਾ; ਸਿੰਗਲ-ਵੈਲਿਊ ਚੈਨਲ ਸਿਰਫ਼ ਇੱਕ shared state ਲਈ `Rc` allocate ਕਰਦਾ ਹੈ। resource release ਕਰਦੇ ਸਮੇਂ ownership ਸਿੱਧਾ queue head ਨੂੰ ਸੌਂਪੀ ਜਾਂਦੀ ਹੈ — ਨਾ thundering herd ਹੁੰਦੀ ਹੈ, ਨਾ lost wakeup।

## ਡਿਜ਼ਾਈਨ ਬਿੰਦੂ

- Cancel ਸੁਰੱਖਿਆ: `select` ਜਾਂ timeout ਨਾਲ await ਕਰ ਰਿਹਾ Future drop ਕਰਦੇ ਸਮੇਂ chain 'ਚੋਂ ਬਿਲਕੁਲ ਸਹੀ ਆਡੇ ਹਟਾਇਆ ਜਾਂਦਾ ਹੈ; ownership ਪ੍ਰਾਪਤ ਕਰ ਚੁੱਕੇ waiters resource ਵਾਪਸ ਕਰਦੇ ਹਨ ਅਤੇ ਅੱਗੇ ਦੇ waiters ਨੂੰ ਜਾਗ੍ਹਿੰਦੇ ਰਹਿੰਦੇ ਹਨ।
- Writers-ਅੱਗੇ: ਰਿਡ-ਰਾਈਟ ਲਾਕ ਦੀ queue ਜਦੋਂ non-empty ਹੋ ਜਾਂਦੀ ਹੈ, ਨਵੇਂ readers queue 'ਚ ਨਾਹੀਂ ਅੱਗੇ ਜਾਪਦੇ, ਤਾਂ ਜੋ ਲਗਾਤਾਰ readers ਦੇ flow ਨਾਲ writers starve ਨਾ ਹੋਣ।
- Partial fill: ਸਿਮਾਫੋਰ ਦੀ ਇੱਕ release ਪਹਿਲਾਂ queue head waiters ਦੇ partial request ਨੂੰ ਪੂਰਾ ਕਰ ਸਕਦੀ ਹੈ; ਬਾਕੀ permits ਅਗਲੇ round ਲਈ ਰਹਿੰਦੇ ਹਨ, sequence ਅਤੇ permits ਦੋਵੇਂ ਖੁੱਲ੍ਹੇ ਨਹੀਂ ਜਾਂਦੇ।
- Lazy buffer: ਮਲਟੀ-ਪ੍ਰੋਡਿਊਸਰ ਸਿੰਗਲ-ਕਨਜ਼ਿਊਮਰ ਚੈਨਲ ਪਹਿਲੇ send 'ਤੇ ਹੀ allocate ਹੁੰਦਾ ਹੈ, requested capacity ਤੱਕ ਵਧਦਾ ਹੈ, ਲੰਬੇ ਸਮੇਂ ਘੱਟ usage ਤੋਂ ਬਾਅਦ ਆਪਣੇ ਆਪ shrink ਹੋ ਜਾਂਦਾ ਹੈ।

## ਫਾਈਲ ਲੇਆਉਟ

| ਫਾਈਲ                    | ਆਧਾਰਿਤ                                                     |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | ਪੈਕਿਜ-ਲੈਵਲ ਓਵਰਵਿਊ, public exports ਅਤੇ shared wait node।    |
| `src/error.rs`          | lock, permit ਅਤੇ channel ਦੇ error types।                   |
| `src/mutex.rs`          | ਮਿਊਚੁਅਲ ਇਕਸਲੁਸ਼ਨ ਲਾਕ, mutex guard ਅਤੇ await Future।        |
| `src/rwlock.rs`         | ਰਿਡ-ਰਾਈਟ ਲਾਕ, read guard, write guard ਅਤੇ ਦੋ await Future। |
| `src/sem.rs`            | counting ਸਿਮਾਫੋਰ, permit lease ਅਤੇ await Future।           |
| `src/notify.rs`         | single ਅਤੇ broadcast notification।                         |
| `src/oneshot.rs`        | ਸਿੰਗਲ-ਵੈਲਿਊ ਚੈਨਲ।                                          |
| `src/mpsc.rs`           | bounded ਮਲਟੀ-ਪ੍ਰੋਡਿਊਸਰ ਸਿੰਗਲ-ਕਨਜ਼ਿਊਮਰ ਚੈਨਲ।                |
| `examples/sync_core.rs` | ਸਿੰਗਲ-ਕੋਰ context 'ਤੇ ਸਾਰੇ six primitive ਚਲਾਉਣ ਦੀ demo।    |

## ਵਰਤੋਂ ਅਤੇ interface

```rust
//! Runs cooperative tasks on one core context and exercises every primitive:
//! mutex, reader/writer lock, semaphore, notify, one-shot and mpsc.

use std::{cell::Cell, rc::Rc};

use hio_exec::{CoreContext, spawn_local, yield_now};
use hio_sync::{Mutex, Notify, RwLock, Semaphore, mpsc, oneshot};

fn main() {
  let ctx = CoreContext::new();
  let _guard = ctx.enter();

  // Mutex: four tasks add one while holding the lock across a yield.
  let counter = Rc::new(Mutex::new(0_u32));
  for _ in 0..4 {
    let counter = Rc::clone(&counter);
    spawn_local(async move {
      let mut val = counter.lock().await;
      let seen = *val;
      // The guard stays held, so the next task observes the updated value.
      yield_now().await;
      *val = seen + 1;
    })
    .detach();
  }

  // RwLock: three readers share a lease while a writer waits for the last one.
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

  // Semaphore: a batch request is filled partially, then completely.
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
      // The split lease returns its permit as soon as it drops.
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
      // Two permits only fill part of the queued request.
      sem.add_permit(2);
      yield_now().await;
      // Two more complete it and leave one spare.
      sem.add_permit(2);
    })
    .detach();
  }

  // Notify: a stored one-shot permit plus one broadcast wake every waiter.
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

  // Oneshot: a request and a reply travel over two single-value channels.
  let (req_tx, req_rx) = oneshot::channel::<u32>();
  let (rsp_tx, rsp_rx) = oneshot::channel::<u32>();
  let answer = Rc::new(Cell::new(0_u32));
  {
    let answer = Rc::clone(&answer);
    spawn_local(async move {
      req_tx.send(21).expect("the worker is waiting");
      answer.set(rsp_rx.await.expect("the worker replies"));
    })
    .detach();
  }
  spawn_local(async move {
    let req = req_rx.await.expect("the request arrives");
    rsp_tx.send(req * 2).expect("the caller waits");
  })
  .detach();

  // mpsc: two senders block on a channel of two slots while one receiver
  // drains in batches.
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
    "sync: mutex {}, read sum {}, reader peak {}, rw {}, sem held {}, sem left {}, notify {}, oneshot {}, mpsc {} in {} batch, mpsc cap {}",
    *counter.try_lock().expect("the mutex is free"),
    read_sum.get(),
    peak_reader.get(),
    *rw.try_read().expect("the rwlock is free"),
    sem_held.get(),
    sem_left.get(),
    notify_cnt.get(),
    answer.get(),
    recv_cnt.get(),
    batch_cnt.get(),
    mpsc_cap.get(),
  );
}
```

Demo deterministic ਸਿੰਗਲ-ਕੋਰ 'ਤੇ ਚਲਦੀ ਹੈ, output `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` ਹੈ।

## interface

### ਮਿਊਚੁਅਲ ਇਕਸਲੁਸ਼ਨ ਲਾਕ

`Mutex<T>` ਵਿੱਚ `new`, `try_lock`, `lock`, `is_locked`, `get_mut` ਅਤੇ `into_inner` ਮੌਜੂਦ ਹਨ। `lock` `MutexLockFut` return ਕਰਦੀ ਹੈ, waiters FIFO 'ਚ line ਲਗਾਉਂਦੇ ਹਨ; `MutexGuard` `Deref` ਅਤੇ `DerefMut` implement ਕਰਦਾ ਹੈ, drop ਕਰਦੇ ਸਮੇਂ lock queue head ਨੂੰ ਸੌਂਪਦਾ ਹੈ। `Mutex` ਇਸ ਤੋਂ ਇਲਾਵਾ `Default`, `From<T>` ਅਤੇ `Debug` ਵੀ implement ਕਰਦਾ ਹੈ।

### ਰਿਡ-ਰਾਈਟ ਲਾਕ

`RwLock<T>` ਵਿੱਚ `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` ਅਤੇ `into_inner` ਮੌਜੂਦ ਹਨ। `RwLockReadFut` ਅਤੇ `RwLockWriteFut` ਕ੍ਰਮਵਾਰ `RwLockReadGuard` ਅਤੇ `RwLockWriteGuard` produce ਕਰਦੇ ਹਨ। Queue non-empty ਹੋਣ 'ਤੇ ਨਵੇਂ readers line 'ਚ ਨਾਹੀਂ ਅੱਗੇ ਜਾਪਦੇ; write lock release ਕਰਦੇ ਸਮੇਂ queue head ਦੇ consecutive readers ਇੱਕ ਵਾਰ 'ਚ release ਕੀਤੇ ਜਾਂਦੇ ਹਨ।

### ਸਿਮਾਫੋਰ

`Semaphore::new` ਸਿਮਾਫੋਰ ਬਣਾਉਂਦੀ ਹੈ, permits ਦਾ limit `MAX_PERMIT` ਹੈ। `acquire(n)` `AcquireFut` return ਕਰਦੀ ਹੈ, waiters FIFO 'ਚ permits ਪ੍ਰਾਪਤ ਕਰਦੇ ਹਨ; `try_acquire(n)` ਤੁਰੰਤ `SemaphorePermit` ਜਾਂ `TryAcquireError` return ਕਰਦੀ ਹੈ। `add_permit`, `forget_permit`, `available_permit`, `is_closed` ਅਤੇ `close` permits ਦੀ quantity ਅਤੇ close state ਨੂੰ manage ਕਰਦੇ ਹਨ। `SemaphorePermit` ਵਿੱਚ `cnt`, `forget`, `split` ਅਤੇ `merge` ਮੌਜੂਦ ਹਨ, drop ਕਰਦੇ ਸਮੇਂ permits ਆਪਣੇ ਆਪ ਵਾਪਸ ਹੁੰਦੇ ਹਨ।

### ਨੋਟੀਫੀਕੇਸ਼ਨ

`Notify` ਵਿੱਚ `new`, `notified`, `notify_one` ਅਤੇ `notify_waiter_li` ਮੌਜੂਦ ਹਨ। `notify_one` queue head waiters ਨੂੰ ਜਾਗ੍ਹਿੰਦੀ ਹੈ, ਕੋਈ waiters ਨਾ ਹੋਣ 'ਤੇ ਅਗਲੇ permit 'ਚ store ਕਰ ਲੈਂਦੀ ਹੈ; `notify_waiter_li` call ਦੇ ਸਮੇਂ line 'ਚ ਖੜ੍ਹੇ waiters ਸਭ ਨੂੰ broadcast ਜਾਗ੍ਹਿੰਦੀ ਹੈ। `Notified` `Future<Output = ()>` implement ਕਰਦਾ ਹੈ, `enable` ਕੋਈ waker provide ਕਰੇ ਬਿਨਾਂ ਆਗੇ-ਮੁੱਠੀ register ਕਰਦਾ ਹੈ।

### ਸਿੰਗਲ-ਵੈਲਿਊ ਚੈਨਲ

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` return ਕਰਦੀ ਹੈ। `Sender::send` ਖੁਦ ਨੂੰ consume ਕਰ ਕੇ unique value ਲਿਖਦੀ ਹੈ, `is_closed` ਅਤੇ `closed` receiver ਦੇ bandh ਹੋਣ 'ਤੇ query ਜਾਂ wait ਕਰਦੇ ਹਨ। `Receiver` ਖੁਦ `Future<Output = Result<T, RecvError>>` ਹੈ, `try_recv` ਅਤੇ `close` synchronous path ਬਣਾਉਂਦੇ ਹਨ।

### ਮਲਟੀ-ਪ੍ਰੋਡਿਊਸਰ ਸਿੰਗਲ-ਕਨਜ਼ਿਊਮਰ ਚੈਨਲ

`mpsc::channel::<T>(cap)` clonable `Sender<T>` ਅਤੇ unique `Receiver<T>` return ਕਰਦੀ ਹੈ, `cap` zero ਤੋਂ ਵੱਡਾ ਹੋਣਾ ਲਾਜ਼ਮੀ ਹੈ।

`Sender` ਵਿੱਚ `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` ਅਤੇ `max_capacity` ਮੌਜੂਦ ਹਨ। Buffer ਪਹਿਲੇ send 'ਤੇ ਹੀ allocate ਹੁੰਦਾ ਹੈ, ਲੋੜ ਅਨੁਸਾਰ `cap` ਤੱਕ ਵਧਦਾ ਹੈ; slots ਖਤਮ ਹੋਣ 'ਤੇ `send` `SendFut` return ਕਰਦੀ ਹੈ, sender ਨੂੰ FIFO 'ਚ suspend ਕਰਦੀ ਹੈ।

`Receiver` ਵਿੱਚ `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` ਅਤੇ `max_capacity` ਮੌਜੂਦ ਹਨ। `recv_many(out, limit)` ਇੱਕ ਵਾਰ 'ਚ ਵੱਧ ਤੋਂ ਵੱਧ `limit` values move ਕਰ ਕੇ quantity return ਕਰਦੀ ਹੈ; `0` return ਹੋਣਾ ਮੰਨਾਉਂਦਾ ਹੈ ਕਿ channel close ਹੋ ਚੁੱਕੀ ਹੈ ਅਤੇ ਖਾਲੀ ਹੋ ਚੁੱਕੀ ਹੈ, ਜਾਂ `limit` ਖੁਦ zero ਹੈ। `close` ਨਵੀਂ values ਦੇ ਲਿਣੇ 'ਤੇ ਰੋਕ ਲਾਉਂਦਾ ਹੈ, ਅਤੇ blocked senders ਨੂੰ `SendError` ਨਾਲ ਜਾਗ੍ਹਿੰਦਾ ਹੈ।

### errors

`TryLockError::WouldBlock` non-blocking lock ਦੇ fail ਹੋਣ ਦਾ signal ਕਰਦਾ ਹੈ। `TryAcquireError` `Closed` ਅਤੇ `NoPermit` ਵਿੱਚ ਵੱਖਰਾ ਕਰਦਾ ਹੈ, `ClosedError` ਦਰਸਾਉਂਦਾ ਹੈ ਕਿ ਸਿਮਾਫੋਰ close ਹੋ ਚੁੱਕੀ ਹੈ। `TryRecvError` `Empty` ਅਤੇ `Closed` ਵਿੱਚ ਵੱਖਰਾ ਕਰਦਾ ਹੈ, `RecvError` ਦਰਸਾਉਂਦਾ ਹੈ ਕਿ ਸਿੰਗਲ-ਵੈਲਿਊ ਚੈਨਲ close ਹੋ ਚੁੱਕੀ ਹੈ। `SendError<T>` ਅਤੇ `TrySendError<T>` ਉਹ value ਜੋ send ਨਾਹੀਂ ਹੋ ਸਕੀ ਉਹ preserve ਕਰਦੇ ਹਨ; ਦੂਜਾ `Full` ਅਤੇ `Closed` ਵਿੱਚ ਵੱਖਰਾ ਕਰਦਾ ਹੈ, ਅਤੇ `into_inner` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।
