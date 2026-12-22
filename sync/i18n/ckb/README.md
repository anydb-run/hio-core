[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

پرێمیتیڤەکانی هاوکاتخستنی تاکەناوەکی hio، کە موتێکس، قوفڵی خوێندن/نووسین، سیمافۆر، ئاگادارکردنەوە و دوو جۆر کەناڵ لەخۆدەگرێت.

لە کاتی جێبەجێکردنەوەدا هەر تێردێکی سیستەمی کارپێکردن بە تەنیا خاوەنی یەک ناوەکی جێبەجێکردنە؛ پرێمیتیڤەکان هەرگیز بەسەر تێردەکاندا هاوبەش ناکرێن، بۆیە هەموو دۆخەکان لەلایەن خانە ئاساییەکانەوە هەڵدەگیرێن و ڕێڕەوی گەرم هیچ فەرمانێکی ئەتۆمیی تێدا نییە. چاوەڕوانەکانی موتێکس، قوفڵی خوێندن/نووسین، سیمافۆر، ئاگادارکردنەوە و کەناڵی فرەبەرهەمهێنەر گرێیەک لە سەر ستێکی بانگکەر دادەنێن و دەیخەنە ناو لیستێکی بەستراوی چەسپاو؛ ڕاگرتن، هەڵبەزاندن و هەڵوەشاندنەوە هیچ بیرگەیەک تەرخان ناکەن. کەناڵی یەک بەها تەنها یەک `Rc` بۆ دۆخێکی هاوبەش تەرخان دەکات. لە کاتی ئازادکردنی سەرچاوەدا خاوەندارێتی ڕاستەوخۆ دەدرێتە سەرەتای ڕیز؛ نە هەڵبەزاندنی کۆمەڵی دروست دەکات، نە هەڵبەزاندنێک لەدەست دەدات.

## خاڵە سەرەکییەکانی دیزاین

- پارێزراو لە هەڵوەشاندنەوە: کاتێک `select` یان تێپەڕبوونی کات Futureێکی چاوەڕوانی فڕێدەداتەوە، بە وردی لە زنجیرەکە لادەبرێت؛ ئەو چاوەڕوانانەی کە خاوەندارێتییان وەرگرتووە سەرچاوەکە دەگەڕێننەوە و بەردەوام دەبن لە هەڵبەزاندنی چاوەڕوانەکانی دواتر.
- پێشینەی نووسەر: هەر کاتێک ڕیزی قوفڵی خوێندن/نووسین بەتاڵ نەبوو، خوێنەرە نوێیەکان چیتر ڕیز نابڕن، بۆ ئەوەی ڕەوتی بەردەوامی خوێنەرەکان نووسەران بە برسیای نەهێڵێتەوە.
- پڕکردنی بەشەکی: ئازادکردنێکی سیمافۆر دەتوانێت سەرەتا بەشێک لە داواکارییەکانی چاوەڕوانیی سەرەتای ڕیز پڕ بکات؛ مۆڵەتە ماوەکان بۆ خولی داهاتوو دەهێڵرێنەوە و نە ڕیز نە مۆڵەت لەدەست ناچن.
- بافرکردنی دواکەوتوو: کەناڵی فرەبەرهەمهێنەر-تاکەبەکارهێنەر تەنها لە یەکەم ناردندا تەرخان دەکرێت، تا دەگاتە توانای داواکراو گەشە دەکات، و دوای بەکارهێنانی کەم بۆ ماوەیەکی درێژ بە خۆکاری کۆم دەبێتەوە.

## ڕێکخستنی فایلەکان

| فایل                    | ناوەڕۆک                                                                        |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | پێشەکی ئاستی پاکەت، هەناردەکردنە گشتییەکان و گرێی چاوەڕوانی هاوبەش.            |
| `src/error.rs`          | جۆرەکانی هەڵە بۆ قفڵکردن، مۆڵەت و کەناڵ.                                       |
| `src/mutex.rs`          | موتێکس، پارێزەری موتێکس و Futureی چاوەڕوانی.                                   |
| `src/rwlock.rs`         | قوفڵی خوێندن/نووسین، پارێزەری خوێندن، پارێزەری نووسین و دوو Futureی چاوەڕوانی. |
| `src/sem.rs`            | سیمافۆری ژمێرەر، مۆڵەتی کرێ و Futureی چاوەڕوانی.                               |
| `src/notify.rs`         | ئاگادارکردنەوەی یەکجار و پەخشی.                                                |
| `src/oneshot.rs`        | کەناڵی یەک بەها.                                                               |
| `src/mpsc.rs`           | کەناڵی فرەبەرهەمهێنەر-تاکەبەکارهێنەر بە سنوور.                                 |
| `examples/sync_core.rs` | نمایشی کارپێکردنی هەموو شەش پرێمیتیڤەکە لە چوارچێوەی تاکەناوەک.                |

## بەکارهێنان و ڕووکار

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

نمایشەکە لەسەر تاکەناوەکێکی جێگیر کار دەکات؛ دەرچوونەکە بریتییە لە `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## ڕووکار

### موتێکس

`Mutex<T>` `new`، `try_lock`، `lock`، `is_locked`، `get_mut` و `into_inner` پێشکەش دەکات. `lock` `MutexLockFut` دەگەڕێنێتەوە؛ چاوەڕوانەکان بەپێی FIFO ڕیزدەکرێن؛ `MutexGuard` `Deref` و `DerefMut` جێبەجێ دەکات و لە کاتی لەناوچووندا قوفڵەکە دەداتە سەرەتای ڕیز. `Mutex` هەروەها `Default`، `From<T>` و `Debug` جێبەجێ دەکات.

### قوفڵی خوێندن/نووسین

`RwLock<T>` `new`، `try_read`، `try_write`، `read`، `write`، `get_mut` و `into_inner` پێشکەش دەکات. `RwLockReadFut` و `RwLockWriteFut` بە جیا `RwLockReadGuard` و `RwLockWriteGuard` بەرهەم دەهێنن. کاتێک ڕیز بەتاڵ نییە، خوێنەرە نوێیەکان چیتر ڕیز نابڕن؛ لە کاتی ئازادکردنی قوفڵی نووسین، یەک جار ڕێگە بە خوێنەرە بەردەوامەکانی سەرەتای ڕیز دەدرێت.

### سیمافۆر

`Semaphore::new` سیمافۆرێک دروست دەکات، سنووری بەرزترین مۆڵەت `MAX_PERMIT`ە. `acquire(n)` `AcquireFut` دەگەڕێنێتەوە؛ چاوەڕوانەکان بەپێی FIFO مۆڵەت وەردەگرن؛ `try_acquire(n)` دەستبەجێ `SemaphorePermit` یان `TryAcquireError` دەگەڕێنێتەوە. `add_permit`، `forget_permit`، `available_permit`، `is_closed` و `close` ژمارەی مۆڵەتەکان و دۆخی داخستن بەڕێوە دەبەن. `SemaphorePermit` `cnt`، `forget`، `split` و `merge` پێشکەش دەکات و لە کاتی لەناوچووندا مۆڵەتەکە بە خۆکاری دەگەڕێنێتەوە.

### ئاگادارکردنەوە

`Notify` `new`، `notified`، `notify_one` و `notify_waiter_li` پێشکەش دەکات. `notify_one` چاوەڕوانی سەرەتای ڕیز هەڵدەبەزێنێت؛ کاتێک هیچ چاوەڕوانێک نییە، یەک مۆڵەت پاشەکەوت دەکات؛ `notify_waiter_li` ئەو چاوەڕوانانە بە پەخش هەڵدەبەزێنێت کە لە کاتی بانگکردن لە ڕیزدا بوون. `Notified` `Future<Output = ()>` جێبەجێ دەکات؛ `enable` دەتوانێت بەبێ دابینکردنی هەڵبەزێنەر پێشوەخت تۆمار بکات.

### کەناڵی یەک بەها

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` دەگەڕێنێتەوە. `Sender::send` خۆی بەکاردەهێنێت و بەهای تاکە دەنووسێت؛ `is_closed` و `closed` دۆخی داخستنی وەرگر دەپرسن یان چاوەڕوانی دەکەن. `Receiver` خۆی `Future<Output = Result<T, RecvError>>`ە؛ `try_recv` و `close` ڕێڕەوی هاوکات پێکدەهێنن.

### کەناڵی فرەبەرهەمهێنەر-تاکەبەکارهێنەر

`mpsc::channel::<T>(cap)` `Sender<T>`ی کلۆنبار و `Receiver<T>`ی تاکە دەگەڕێنێتەوە؛ `cap` دەبێت لە سفر گەورەتر بێت.

`Sender` `send`، `try_send`، `is_closed`، `len`، `is_empty`، `capacity` و `max_capacity` پێشکەش دەکات. بافر تەنها لە یەکەم ناردندا تەرخان دەکرێت و بەپێی پێویست تا `cap` گەشە دەکات؛ کاتێک خانەکان تەواو دەبن، `send` `SendFut` دەگەڕێنێتەوە و نێرەرەکە بەپێی FIFO ڕادەگرێت.

`Receiver` `recv`، `recv_many`، `try_recv`، `close`، `is_closed`، `len`، `is_empty`، `capacity` و `max_capacity` پێشکەش دەکات. `recv_many(out, limit)` یەک جار زۆرترین `limit` بەها دەگوازێتەوە و ژمارەکە دەگەڕێنێتەوە؛ گەڕاندنەوەی `0` ئەوە دەگەیەنێت کە کەناڵەکە داخراوە و بەتاڵ کراوە، یان `limit` خۆی سفرە. `close` وەرگرتنی بەهای نوێ دەوەستێنێت و نێرەرە بلۆککراوەکان بە `SendError` هەڵدەبەزێنێت.

### هەڵەکان

`TryLockError::WouldBlock` نیشانەی شکستهێنانی قفڵکردنی بەربەستنەکراوە. `TryAcquireError` جیاوازی دەکات لە نێوان `Closed` و `NoPermit`؛ `ClosedError` نیشانەی داخراوی سیمافۆرە. `TryRecvError` جیاوازی دەکات لە نێوان `Empty` و `Closed`؛ `RecvError` نیشانەی داخراوی کەناڵی یەک بەهایە. `SendError<T>` و `TrySendError<T>` ئەو بەهایە دەپارێزن کە نەتوانرا بنێردریت؛ دووەمیان جیاوازی دەکات لە نێوان `Full` و `Closed` و `into_inner` پێشکەش دەکات.
