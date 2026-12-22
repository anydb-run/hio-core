[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio نىڭ يەككە يادرو سىنخرونلاشتۇرۇش ئاساسىي ۋاسىتىلىرى، ئۆزكارىلىق قۇلۇپ، ئوقۇش-يېزىش قۇلۇپى، سېمالفور، خەۋەرلىتىش ۋە ئىككى تۈرلىك قانالنى ئۆز ئىچىگە ئالىدۇ.

رۇنىم ۋاقتىدا ھەر بىر ئوپېراتسىيونلۇق سىستېمىلىق تىرېد بىر ئىجرا يادروسىنى بىر تەرەپلىمە ئىگىلەيدۇ، ئاساسىي ۋاسىتىلەر ھەرگىز تىرېدلار ئارىسىدا ئورتاقلىشىلمايدۇ، شۇڭا بارلىق ھالەتلەر ئاددىي ئۈنۈملەر تەرىپىدىن مەسئۇلىيەتلىنىدۇ، ئىسسىق يولدا ئاتوم بۇيرۇق يوق. ئۆزكارىلىق قۇلۇپ، ئوقۇش-يېزىش قۇلۇپى، سېمالفور، خەۋەرلىتىش ۋە كۆپ ئىھاتىشچى قانالنىڭ ساقلىغۇچىلىرى تۈيۈنلەرنى چاقىرىغۇچى ستېكىدا ساقلاپ ئىچكى زەنجىرگە تاقاش بىلەن ساقلايدۇ، توختىتىش، ئويغانتىرىش ۋە بىكار قىلىش ھاجىن خاتىرە ئورنى ئايرىلمايدۇ؛ يەككە قىممەت قانال پەقەت بىر ئورتاق ھالەت ئۈچۈن `Rc` ئايرىيدۇ. ۋاسىتىنى بوشىتىش ئارقىلىق ئىگىلىكنى بىۋاسىتە ۋاق قۇيۇغىغا تاپشۇرىدۇ، ھەم ئامىر ئېقىمىنى كەلتۈرمەيدۇ، ھەم ئۇقتۇرۇشنى يوقىتمايدۇ.

## لايىھەلەشتۈرۈش نۇقتىلىرى

- بىكار قىلغاندا بىخەتەرلىك: `select` ياكى ۋاقىت ئۆتۈپ ساقلىغان Futures نى تاشلاشتا زەنجىردىن ئېنىق بۆلىدۇ؛ ئىگىلىكنى ئالغان ساقلىغۇچى ۋاسىتىنى قايتۇرۇپ، كېيىنكى ساقلىغۇچىلارنى ئويغانتىرىشنى داۋاملاشتۇرىدۇ.
- يېزىغۇچى ئالدىغا: ئوقۇش-يېزىش قۇلۇپىنىڭ ۋاقى بوش بولمىغاندا، يېڭى ئوقۇغۇچىلار تەرتىپسىز كىرمەيدۇ، داۋاملىق ئوقۇغۇچىلار ئېقىمى يېزىغۇچىنى ئاقلىتىشنىڭ ئالدىنى ئالىدۇ.
- قىسىملىق تولۇقلاش: سېمالفورنىڭ بىر قېتىملىق بوشىتىلىشى ۋاق قۇيۇقتىكى ساقلىغۇچىنىڭ قىسىملىق تەلىپىنى ئالدىن قاندۇرالايدۇ، قالغان رۇخسەتلەر كېيىنكى بۆلەككە قالدۇرۇلىدۇ، تەرتىپ ۋە رۇخسەتلەر بىرلىك قىلىپ يوقىلمايدۇ.
- كېچىككەن بۇففېر: كۆپ ئىھاتىشچى، يەككە قوبۇل قىلغۇچى قانالدا بىرىنچى قېتىم يەتكۈزۈشتىلا خاتىرە ئورنى ئايرىلىدۇ، تەلىپ قىلغان سىغىمغىچە ئۆسۈپ، ئۇزۇن ۋاقىت تۆۋەن ئىشلىتىلگەندىن كېيىن ئۆزىدىن كىچىكرەيدۇ.

## ھۆججەت تەرتىپى

| ھۆججەت                  | مەزمۇن                                                                              |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | پاكېت سەۋىيەسىدە ئومۇمىي تەشۋىش، ئوچۇق چىقىرىش ۋە ئورتاق ساقلىنىش تۈيۈنى.           |
| `src/error.rs`          | قۇلۇپلاش، رۇخسەت ۋە قانال خاتالىق تۈرلىرى.                                          |
| `src/mutex.rs`          | ئۆزكارىلىق قۇلۇپ، قوغدىغۇچى ۋە ساقلىنىش Futures.                                    |
| `src/rwlock.rs`         | ئوقۇش-يېزىش قۇلۇپى، ئوقۇش قوغدىغۇچىسى، يېزىش قوغدىغۇچىسى ۋە ئىككى ساقلىنىش Futures. |
| `src/sem.rs`            | سانلىق سېمالفور، رۇخسەت كىرالىشى ۋە ساقلىنىش Futures.                               |
| `src/notify.rs`         | يەككە قېتىملىق ۋە يايىلما خەۋەرلىتىش.                                               |
| `src/oneshot.rs`        | يەككە قىممەت قانالى.                                                                |
| `src/mpsc.rs`           | چەكلىك كۆپ ئىھاتىشچى، يەككە قوبۇل قىلغۇچى قانال.                                    |
| `examples/sync_core.rs` | يەككە يادرو مۇھىتىدا بارلىق ئالتە ئاساسىي ۋاسىتىنى ئىجرا قىلىدىغان كۆرسىتىش.        |

## ئىشلىتىش ۋە ئۇچۇرلىنىش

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

كۆرسىتىش بەلگىلىك يەككە يادرودا ئىجرا قىلىنىدۇ، چىقىرىش نەتىجىسى `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## ئۇچۇرلىنىش

### ئۆزكارىلىق قۇلۇپ

`Mutex<T>` دا `new`، `try_lock`، `lock`، `is_locked`، `get_mut` ۋە `into_inner` بېرىلىدۇ. `lock` `MutexLockFut` قايتۇرىدۇ، ساقلىغۇچىلار FIFO بويىچە تەرتىپلىنىدۇ؛ `MutexGuard` دا `Deref` ۋە `DerefMut` ئىجرا قىلىنىدۇ، ۋەت بولغاندا قۇلۇپ ۋاق قۇيۇغىغا تاپشۇرىلىدۇ. `Mutex` شۇنداقلا `Default`، `From<T>` ۋە `Debug` نى ئىجرا قىلىدۇ.

### ئوقۇش-يېزىش قۇلۇپى

`RwLock<T>` دا `new`، `try_read`، `try_write`، `read`، `write`، `get_mut` ۋە `into_inner` بېرىلىدۇ. `RwLockReadFut` ۋە `RwLockWriteFut` ماس ھالدا `RwLockReadGuard` ۋە `RwLockWriteGuard` نى ھاسىل قىلىدۇ. ۋاق بوش بولمىغاندا يېڭى ئوقۇغۇچىلار تەرتىپسىز كىرمەيدۇ، يېزىش قۇلۇپى بوشىتىلغاندا ۋاق قۇيۇقتىكى كۆچەك ئوقۇغۇچىلار بىر قېتىمدا سىلىنىدۇ.

### سېمالفور

`Semaphore::new` سېمالفور ھاسىل قىلىدۇ، رۇخسەت يۇقىرى چەكلىمىسى `MAX_PERMIT`. `acquire(n)` `AcquireFut` قايتۇرىدۇ، ساقلىغۇچىلار FIFO بويىچە تەرتىپ بىلەن رۇخسەت ئالىدۇ؛ `try_acquire(n)` بىۋاسىتە `SemaphorePermit` ياكى `TryAcquireError` قايتۇرىدۇ. `add_permit`، `forget_permit`، `available_permit`، `is_closed` ۋە `close` رۇخسەت سانى ۋە يېپىلغۇچى ھالەتنى باشقۇرىدۇ. `SemaphorePermit` دا `cnt`، `forget`، `split` ۋە `merge` بېرىلىدۇ، ۋەت بولغاندا رۇخسەت ئۆزلۈك-ئۆزى قايتۇرۇلىدۇ.

### خەۋەرلىتىش

`Notify` دا `new`، `notified`، `notify_one` ۋە `notify_waiter_li` بېرىلىدۇ. `notify_one` ۋاق قۇيۇقتىكى ساقلىغۇچىنى ئويغانتىرىدۇ، ساقلىغۇچى بولمىسا بىر قېتىملىق رۇخسەت ساقلىنىدۇ؛ `notify_waiter_li` چاقىرىش ۋاقتىدا ھالقاق تەرتىپكە تۇرغان ساقلىغۇچىلارنى يايىلما ئويغانتىرىدۇ. `Notified` دا `Future<Output = ()>` ئىجرا قىلىنىدۇ، `enable` ئويغىتىغۇچىسىزلا ئالدىن تىزىملىتىشكە بولىدۇ.

### يەككە قىممەت قانالى

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` قايتۇرىدۇ. `Sender::send` ئۆزىنى ئىشلەپ ئۆزىگە تەۋە بولغان يەككە قىممەتنى يېزىدۇ، `is_closed` ۋە `closed` قوبۇل تەرەپنىڭ يېپىلغان-يېپىلمىغانلىقىنى سورايدۇ ياكى ساقلايدۇ. `Receiver` ئۆزى `Future<Output = Result<T, RecvError>>` بولۇپ، `try_recv` ۋە `close` بىرلەشتۈرۈلگەن يولنى تەشكىل قىلىدۇ.

### كۆپ ئىھاتىشچى، يەككە قوبۇل قىلغۇچى قانال

`mpsc::channel::<T>(cap)` كۆچۈرۈشكە بولىدىغان `Sender<T>` ۋە يەككە `Receiver<T>` قايتۇرىدۇ، `cap` چوقۇم نۆلدىن چوڭ بولۇشى كېرەك.

`Sender` دا `send`، `try_send`، `is_closed`، `len`، `is_empty`، `capacity` ۋە `max_capacity` بېرىلىدۇ. بۇففېر پەقەت بىرىنچى قېتىم يەتكۈزۈشتىلا خاتىرە ئورنى ئايرىلىدۇ، تەلەپكە قاراپ `cap` گىچە ئۆسۈدۇ؛ ئورۇن تۈگەپ كەتسە `send` `SendFut` قايتۇرىدۇ، يەتكۈزۈگۈچىنى FIFO بويىچە توختىتىدۇ.

`Receiver` دا `recv`، `recv_many`، `try_recv`، `close`، `is_closed`، `len`، `is_empty`، `capacity` ۋە `max_capacity` بېرىلىدۇ. `recv_many(out, limit)` بىر قېتىمدا كۆپىدە `limit` قىممەتنى كۆچۈرۈپ سانىنى قايتۇرىدۇ؛ `0` قايتۇرسا قانال يېپىلغان ۋە بوشىتىلغانلىقىنى ياكى `limit` نىڭ ئۆزى نۆل ئىكەنلىكىنى كۆرسىتىدۇ. `close` يېڭى قىممەتنى قوبۇل قىلىشنى توختىتىدۇ ۋە توسۇلغان يەتكۈزۈگۈچىلەرنى `SendError` بىلەن ئويغانتىرىدۇ.

### خاتالىقلار

`TryLockError::WouldBlock` توسۇمسىز قۇلۇپلاشنىڭ مەغلۇب بولغانلىقىنى كۆرسىتىدۇ. `TryAcquireError` `Closed` بىلەن `NoPermit` نى پەرقلەندۈرىدۇ، `ClosedError` سېمالفورنىڭ يېپىلغانلىقىنى كۆرسىتىدۇ. `TryRecvError` `Empty` بىلەن `Closed` نى پەرقلەندۈرىدۇ، `RecvError` يەككە قىممەت قانالنىڭ يېپىلغانلىقىنى كۆرسىتىدۇ. `SendError<T>` ۋە `TrySendError<T>` يەتكۈزۈلمىگەن قىممەتنى ساقلاپ قالىدۇ، ئىككىنچىسى `Full` بىلەن `Closed` نى پەرقلەندۈرۈپ، `into_inner` نى تەمىنلەيدۇ.
