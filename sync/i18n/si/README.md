[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio හි තනි-මූල සමමුහුර්තකරණ ප්‍රාථමික, mutex, read-write lock, semaphore, notification සහ ආකාර දෙකක channel ආවරණය කරයි.

Runtime එකේ සෑම OS thread එකක්ම execution core එකක් තමන්ටම exclusive ලෙස භාරගනී; primitives කිසිදා thread අතර බෙදා නොගැනේ, එබැවින් සියලු state සාමාන්‍ය cells මගින් දරයි, hot path එකේ atomic instruction නැත. Mutex, read-write lock, semaphore, notification සහ multi-producer channel සඳහා waiters node caller stack එකේ තබා intrusive linked list එකකට සම්බන්ධ කරයි; suspend, wake සහ cancel කිරීම් memory allocate නොකරයි; oneshot channel එක එක් shared state එකක් සඳහා පමණක් `Rc` allocate කරයි. Resource එකක් release කරන විට ownership එක queue head එකට කෙලින්ම ලබා දෙයි; එය thundering herd එකක් ඇති නොකරයි, wakeup එකක්ද අහිමි නොකරයි.

## නිර්මාණ විශේෂාංග

- Cancel safety: `select` හෝ timeout එකක් රැඳී සිටින Future එකක් ඉවත් කරන විට linked list එකෙන් නිශ්චිතවම ඉවත් කරයි; ownership එක දැනටමත් ලබාගෙන ඇති waiter කෙනෙක් resource එක ආපසු භාර දී ඉන්පසු waiters අවදි කිරීම දිගටම කරයි.
- ලේඛක ප්‍රමුඛතාව: read-write lock එකේ පෝලිම හිස් නොවූ පසු, නව readers පෝලිමට නොකඩා ඇතුළු නොවේ; එයින් අඛණ්ඩ reader ධාරාවක් writer starve වීම වළක්වයි.
- අර්ධ පිරවීම: semaphore එකක එක් release එකක් queue head waiter ගේ ඉල්ලීමේ කොටසක් පළමුව සපුරාලිය හැක; ඉතිරි permit ඊළඟ වටය සඳහා ඉතිරි වේ; order සහ permit කිසිවක් අහිමි නොවේ.
- ප්‍රමාද බෆරින්: multi-producer single-consumer channel එක පළමු send එකේදී පමණක් allocate කරයි, ඉල්ලා ඇති capacity එක දක්වා වර්ධනය වේ, දිගු කාලයක් low occupancy පැවතුන පසු ස්වයංක්‍රීයව හැකිලී යයි.

## ගොනු සැලැස්ම

| ගොනුව                   | අන්තර්ගතය                                                        |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Package මට්ටමේ සාරාංශය, public exports සහ shared wait nodes.     |
| `src/error.rs`          | Locking, permits සහ channels සඳහා දෝෂ වර්ග.                      |
| `src/mutex.rs`          | Mutex, mutex guard සහ රැඳී සිටින Future.                         |
| `src/rwlock.rs`         | RwLock, read guard, write guard සහ රැඳී සිටින Future දෙක.        |
| `src/sem.rs`            | Counting semaphore, permit lease සහ රැඳී සිටින Future.           |
| `src/notify.rs`         | One-shot සහ broadcast notification.                              |
| `src/oneshot.rs`        | Oneshot channel.                                                 |
| `src/mpsc.rs`           | Bounded multi-producer single-consumer channel.                  |
| `examples/sync_core.rs` | Single-core context එකක සියලුම ප්‍රාථමික වර්ග හය ධාවනය කරන demo. |

## භාවිතය සහ API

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

Demo එක deterministic single-core එකක ධාවනය වේ; output එක `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` වේ.

## API

### Mutex

`Mutex<T>` මගින් `new`, `try_lock`, `lock`, `is_locked`, `get_mut` සහ `into_inner` ලබා දෙයි. `lock` මගින් `MutexLockFut` ආපසු දෙයි; waiters FIFO අනුපිළිවෙලින් පෝලිමට වේ; `MutexGuard` මගින් `Deref` සහ `DerefMut` implement කරයි, drop වන විට lock එක පෝලිමේ හිසට භාර දෙයි. `Mutex` මගින් `Default`, `From<T>` සහ `Debug` ද implement කරයි.

### RwLock

`RwLock<T>` මගින් `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` සහ `into_inner` ලබා දෙයි. `RwLockReadFut` සහ `RwLockWriteFut` පිළිවෙලින් `RwLockReadGuard` සහ `RwLockWriteGuard` ලබා දෙයි. පෝලිම හිස් නොවන විට නව readers පෝලිමට නොකඩා ඇතුළු නොවේ; write lock එක release කරන විට, පෝලිමේ හිසෙහි අඛණ්ඩව සිටින readers එකවරට ඉඩ දෙයි.

### Semaphore

`Semaphore::new` මගින් semaphore එකක් සාදයි, permit උපරිමය `MAX_PERMIT` වේ. `acquire(n)` මගින් `AcquireFut` ආපසු දෙයි; waiters FIFO අනුව ලබා ගනී; `try_acquire(n)` මගින් `SemaphorePermit` හෝ `TryAcquireError` වහාම ආපසු දෙයි. `add_permit`, `forget_permit`, `available_permit`, `is_closed` සහ `close` මගින් permit ගණන සහ closed state කළමනාකරණය කරයි. `SemaphorePermit` මගින් `cnt`, `forget`, `split` සහ `merge` ලබා දෙයි; drop වන විට permit ස්වයංක්‍රීයව ආපසු භාර දෙයි.

### දැනුම්දීම

`Notify` මගින් `new`, `notified`, `notify_one` සහ `notify_waiter_li` ලබා දෙයි. `notify_one` පෝලිමේ හිසෙහි ඇති waiter අවදි කරයි; waiter කිසිවක් නොමැති විට ඊළඟ වරට permit එකක් ගබඩා කරයි; `notify_waiter_li` ඇමතුම් වන විට දැනටමත් පෝලිමට එක්ව සිටින waiters සියලුදෙනාට broadcast ලෙස අවදි කරයි. `Notified` මගින් `Future<Output = ()>` implement කරයි; `enable` මගින් waker එකක් ලබා නොදී කලින්ම ලියාපදිංචි කළ හැක.

### Oneshot channel

`oneshot::channel::<T>()` මගින් `(Sender<T>, Receiver<T>)` ආපසු දෙයි. `Sender::send` තමාම consume කර එකම අගය ලියයි; `is_closed` සහ `closed` මගින් receiving end එක වැසුනේදැයි විමසයි හෝ වැසෙන තෙක් රැඳී සිටී. `Receiver` යනුම `Future<Output = Result<T, RecvError>>` වේ; `try_recv` සහ `close` synchronous path එක සාදයි.

### Multi-producer single-consumer channel

`mpsc::channel::<T>(cap)` මගින් clone කළ හැකි `Sender<T>` එකක් සහ අනන්‍ය `Receiver<T>` එකක් ආපසු දෙයි; `cap` අගය බිංදුවට වඩා වැඩි විය යුතුය.

`Sender` මගින් `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` සහ `max_capacity` ලබා දෙයි. Buffer එක පළමු send එකේදී පමණක් allocate වේ, අවශ්‍ය පරිදි `cap` දක්වා වර්ධනය වේ; slots අවසන් වූ විට `send` මගින් `SendFut` ආපසු දෙයි, සහ sender FIFO අනුපිළිවෙලින් suspend කරයි.

`Receiver` මගින් `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` සහ `max_capacity` ලබා දෙයි. `recv_many(out, limit)` එක් වරකට උපරිම `limit` අගයන් ගෙනයයි සහ ගණන ආපසු දෙයි; `0` ආපසු දීම යනු channel එක වසා දමා හිස් කර ඇති බව හෝ `limit` අගයම බිංදුව වන බවයි. `close` නව අගයන් ගැනීම නවත්වයි, සහ blocked senders `SendError` සමඟ අවදි කරයි.

### දෝෂ

`TryLockError::WouldBlock` යනු non-blocking lock කිරීම අසාර්ථක වීමයි. `TryAcquireError` මගින් `Closed` සහ `NoPermit` වෙන් කරයි; `ClosedError` යනු semaphore එක වසා ඇති බවයි. `TryRecvError` මගින් `Empty` සහ `Closed` වෙන් කරයි; `RecvError` යනු oneshot channel එක වසා ඇති බවයි. `SendError<T>` සහ `TrySendError<T>` මගින් යැවීමට නොහැකි වූ අගය රඳවා තබා ගනී; දෙවැන්න `Full` සහ `Closed` වෙන් කරයි, සහ `into_inner` ලබා දෙයි.
