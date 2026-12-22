[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio ৰ এক-কেৰেল সমন্বয় প্ৰিমিটিভ, একক ৰোধী লক, ৰিড-ৰাইট লক, সেমফেৰ, ন'টিফিকেচন আৰু দুটা প্ৰকাৰৰ চেনেল অন্তৰ্ভুক্ত।

ৰাণটাইমত প্ৰতিটো অপাৰেটিং-চিষ্টেম থ্ৰেডে একডাল ইক্সিকিউশন কেৰেল নিযুক্তিভাৱে ধৰে, প্ৰিমিটিববোৰ কথাকেইবাৰে থ্ৰেডৰ মাজত শেয়াৰ নহয়, সেয়ে সকলো ষ্টেট সাধাৰণ চেলৰ দ্বাৰা বহন হয়, তৰম পাথত কোনো এটমিক ইনষ্ট্ৰুচন নাই। একক ৰোধী লক, ৰিড-ৰাইট লক, সেমফেৰ, ন'টিফিকেচন আৰু বহু-প্ৰদানকাৰী চেনেলৰ অপেক্ষামীবোৰে ন'ডক কলকাৰৰ স্টেকত ৰাখে আৰু ইনচাৰ্টিভ লিংকত যুক্ত কৰে; suspend, wake আৰু cancel-ত কোনো মেমৰী অল'কেশন নহয়; এক-মূল চেনেলে মাতৃ এটা ভাগা-ভাগি ষ্টেটৰ বাবে `Rc` অল'ক কৰে। সংৰোপ মুক্ত কৰোঁতে পোনপটীয়াকৈ মালিকানা ৰাণ্ডৰকৈ দিয়া হয়, না-herd নহয়, আৰু কেতিয়াও wake-up হেৰুৱা নহয়।

## পৰিকল্পনাৰ মুখ্য বিন্দু

- Cancel-নিৰাপদ: `select` বা timeout-ত অপেক্ষামান Future বৰ্জন কৰিলে নিখুঁতভাৱে লিংকত পৰিবৰ্তন কৰা হয়; যি অপেক্ষামীয়ে ইতিমধ্যে মালিকানা লাভ কৰিছে, সি সংৰোপ ঘূৰাই দি পাছৰ অপেক্ষামীবোৰক wake কৰি আগবঢ়ে।
- ৰাইটাৰ-প্ৰাধান: ৰিড-ৰাইট লকৰ ৰাণ্ডত এনকী ন'ড থাকিলে নতুন ৰিডাৰে আগতীয়ান নহয়, যাৰ দ্বাৰা ক্ৰমাগত ৰিডাৰ-ধাৰাই ৰাইটাক স্যাফ কৰিব নোৱাৰে।
- আংশিক পূৰণ: সেমফেৰৰ এটা release-ত ৰাণ্ডৰ অপেক্ষামানীৰ আংশিক অনুৰোধ পূৰণ কৰিব পাৰি, বাকী permit পাছৰ পলত ৰখা হয়, ক্ৰম আৰু permit দুয়োটাই হেৰুৱা নহয়।
- বিলম্বিত ভাফাৰ: বহু-প্ৰদানকাৰী এক-গ্ৰাহক চেনেলে প্ৰথম send-তহে অল'ক হয়, প্ৰয়োজনমতে চাহিত capacity পৰ্যন্ত বৃদ্ধি পায়, দীৰ্ঘকালীন কম ব্যৱহাৰৰ পিছত স্বয়ংক্ৰিয়ভাৱে সংকোচ হয়।

## ফাইল বিন্যাস

| ফাইল                    | পৰিৱৰ্তি                                                               |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | পেকেজ-স্তৰৰ সৰল চিত্ৰ, পাব্লিক এক্সপ'ৰ্ট আৰু ভাগা-ভাগি অপেক্ষামান ন'ড। |
| `src/error.rs`          | lock, permit আৰু চেনেলৰ ত্ৰুটি প্ৰকাৰ।                                 |
| `src/mutex.rs`          | একক ৰোধী লক, একক ৰোধী ৰক্ষক আৰু অপেক্ষামান Future।                     |
| `src/rwlock.rs`         | ৰিড-ৰাইট লক, ৰিড ৰক্ষক, ৰাইট ৰক্ষক আৰু দুটা অপেক্ষামান Future।         |
| `src/sem.rs`            | গণনা-সেমফেৰ, permit ৰাষ্ট্ৰ আৰু অপেক্ষামান Future।                     |
| `src/notify.rs`         | একক আৰু বিগ্ৰাডকাস্ট ন'টিফিকেচন।                                       |
| `src/oneshot.rs`        | এক-মূল চেনেল।                                                          |
| `src/mpsc.rs`           | সীমাযুক্ত বহু-প্ৰদানকাৰী এক-গ্ৰাহক চেনেল।                              |
| `examples/sync_core.rs` | এক-কেৰেল সংক্ৰিয়তাত সকলো ছয় প্ৰিমিটিভ চলাই থকা প্ৰদৰ্শন।             |

## ব্যৱহাৰ আৰু ইণ্টাৰফেচ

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

প্ৰদৰ্শনে নিৰ্ধাৰিত এক-কেৰেলত চলি, নিৰ্গত মান `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`।

## ইণ্টাৰফেচ

### একক ৰোধী লক

`Mutex<T>`-ত `new`, `try_lock`, `lock`, `is_locked`, `get_mut` আৰু `into_inner` আছে। `lock`-য়ে `MutexLockFut` পুনৰ্প্ৰদান কৰে, অপেক্ষামীবোৰ FIFO ক্ৰমত ৰাণ্ডত থাকে; `MutexGuard`-এ `Deref` আৰু `DerefMut` প্ৰতিষ্ঠা কৰে, drop-ত লক ৰাণ্ডৰকৈ দিয়া হয়। `Mutex`-ত `Default`, `From<T>` আৰু `Debug` আছে।

### ৰিড-ৰাইট লক

`RwLock<T>`-ত `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` আৰু `into_inner` আছে। `RwLockReadFut` আৰু `RwLockWriteFut` ক্ৰমে `RwLockReadGuard` আৰু `RwLockWriteGuard` উৎপন্ন কৰে। ৰাণ্ডত এনকী ন'ড থাকিলে নতুন ৰিডাৰে আগতীয়ান নহয়, ৰাইট লক মুক্ত কৰিলে ৰাণ্ডৰ ক্ৰমিক ৰিডাৰবোৰক একেলগে মুক্ত কৰা হয়।

### সেমফেৰ

`Semaphore::new`-ে সেমফেৰ সৃষ্টি কৰে, permit সীমা `MAX_PERMIT`। `acquire(n)`-য়ে `AcquireFut` পুনৰ্প্ৰদান কৰে, অপেক্ষামীবোৰ FIFO ক্ৰমত লাভ কৰে; `try_acquire(n)` পোনপটীয়াকৈ `SemaphorePermit` বা `TryAcquireError` পুনৰ্প্ৰদান কৰে। `add_permit`, `forget_permit`, `available_permit`, `is_closed` আৰু `close`-ই permit সংখ্যা আৰু বন্ধ-অৱস্থা পৰিচালনা কৰে। `SemaphorePermit`-ত `cnt`, `forget`, `split` আৰু `merge` আছে, drop-ত স্বয়ংক্ৰিয়ভাৱে permit ঘূৰাই দিয়া হয়।

### ন'টিফিকেচন

`Notify`-ত `new`, `notified`, `notify_one` আৰু `notify_waiter_li` আছে। `notify_one`-এ ৰাণ্ডৰ অপেক্ষামানীক wake কৰে, অপেক্ষামানী নাথাকিলে পৰৱৰ্তী এটা permission সঁজুলি ৰখা হয়; `notify_waiter_li`-এ কল-সময়ত ৰাণ্ডত থকা সকলো অপেক্ষামানীক বিগ্ৰাডকাস্ট wake কৰে। `Notified`-এ `Future<Output = ()>` প্ৰতিষ্ঠা কৰে, `enable`-ই wake-উপকৰণ নদিয়েই পূৰৱাৰত পঞ্জীকৰণ কৰিব পাৰে।

### এক-মূল চেনেল

`oneshot::channel::<T>()`-য়ে `(Sender<T>, Receiver<T>)` পুনৰ্প্ৰদান কৰে। `Sender::send`-ই নিজকে consume কৰি একমাত্ৰ মূল লেখে, `is_closed` আৰু `closed`-ই গ্ৰাহক-পক্ষৰ বন্ধ পৰীক্ষা বা অপেক্ষা কৰে। `Receiver` নিজেই `Future<Output = Result<T, RecvError>>`, `try_recv` আৰু `close`-ই সমন্বয় পথ গঠন কৰে।

### বহু-প্ৰদানকাৰী এক-গ্ৰাহক চেনেল

`mpsc::channel::<T>(cap)`-এ ক্ল'ন কৰিব পৰা `Sender<T>` আৰু একমাত্ৰ `Receiver<T>` পুনৰ্প্ৰদান কৰে, `cap` শূন্যতকৈ ডাঙৰ হ'ব লাগিব।

`Sender`-ত `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` আৰু `max_capacity` আছে। ভাফাৰ প্ৰথম send-তহে অল'ক হয়, প্ৰয়োজনমতে `cap` পৰ্যন্ত বৃদ্ধি পায়; slot শেষ হ'লে `send`-য়ে `SendFut` পুনৰ্প্ৰদান কৰে, প্ৰদানকাৰীক FIFO ক্ৰমত suspend কৰে।

`Receiver`-ত `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` আৰু `max_capacity` আছে। `recv_many(out, limit)`-এ এবাৰত সৰ্বাধিক `limit` সংখ্যক মূল সৰিকৰি পুনৰ্প্ৰদান কৰে; `0` পুনৰ্প্ৰদানে মানে চেনেল বন্ধ আৰু খালী, অথবা `limit` নিজেই শূন্য। `close`-ই নতুন মূল গ্ৰহণ বন্ধ কৰে, আৰু `SendError`-ৰে block-হৈ থকা প্ৰদানকাৰীবোৰক wake কৰে।

### ত্ৰুটি

`TryLockError::WouldBlock`-ই ন-ব্লকিং লক-বিফলতা বুজায়। `TryAcquireError`-ই `Closed` আৰু `NoPermit` ভাগ কৰে, `ClosedError`-ই সেমফেৰ বন্ধ হৈছে বুজায়। `TryRecvError`-ই `Empty` আৰু `Closed` ভাগ কৰে, `RecvError`-ই এক-মূল চেনেল বন্ধ হৈছে বুজায়। `SendError<T>` আৰু `TrySendError<T>`-ই প্ৰেৰণ নহা মূল ৰাখে, পশ্চাদ্ধ ৰে `Full` আৰু `Closed` ভাগ কৰে, আৰু `into_inner` প্ৰদান কৰে।
