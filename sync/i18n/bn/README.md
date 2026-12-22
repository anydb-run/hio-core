[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio-এর সিঙ্গেল-কোর সিঙ্ক্রোনাইজেশন প্রিমিটিভ, যা মিউটেক্স, রিড-রাইট লক, সিগন্যাল, নোটিফিকেশন এবং দুই ধরনের চ্যানেল কভার করে।

রানটাইমে প্রতিটি OS থ্রেড একটি এক্সিকিউশন কোর নিবেদিত করে, প্রিমিটিভ কখনও ক্রস-থ্রেড শেয়ার হয় না, তাই সম্পূর্ণ স্টেট সাধারণ সেলে বহন হয়, হট পাথে কোনো অ্যাটমিক ইনস্ট্রাকশন নেই। মিউটেক্স, রিড-রাইট লক, সিগন্যাল, নোটিফিকেশন এবং মাল্টি-প্রোডিউসার চ্যানেলের অপেক্ষকারাই নোড কলার স্ট্যাকে রেখে ইনভেসিভ লিঙ্কেড লিস্টে যুক্ত রাখে; সাসপেন্ড, রেসিউম ও ক্যানসেল—এগুলোর কোনোটিই মেমোরি বরাদ্দ করে না। সিঙ্গেল-ভ্যালু চ্যানেল মাত্র একটি শেয়ার্ড স্টেটের জন্য `Rc` বরাদ্দ করে। রিসোর্স মুক্ত করার সময় সরাসরি মালিকানা কাতারের শীর্ষে হস্তান্তর করা হয়, তাই থান্ডারিং হার্ড নেই, মিসড ওয়েকআপও নেই।

## নকশার মূল বৈশিষ্ট্য

- ক্যানসেল-সেফ: `select` বা টাইমআউটে অপেক্ষমাণ Future ফেলে দেওয়া হলে লিস্ট থেকে নির্ভুলভাবে ছিন্ন করা হয়; যে অপেক্ষক আগেই মালিকানা পেয়েছে সে রিসোর্স ফেরত দেয় এবং পরবর্তী অপেক্ষকদের রেসিউম করতে থাকে।
- রাইটার-প্রায়োরিটি: রিড-রাইট লকের কিউর এমপটি হলে নতুন রিডার আর কিউয়ের মাঝে ঢুকতে পারবে না, ফলে ধারাবাহিক রিডার স্ট্রিম রাইটারকে স্টাভেশন থেকে বাঁচায়।
- পার্টিয়াল ফিল: সিগন্যালের একটি রিলিউজ কাতারের শীর্ষের অপেক্ষকের আংশিক অনুরোধ মেটানো শুরু করতে পারে, অবশিষ্ট পারমিট পরের রাউন্ডের জন্য রাখা হয়; ক্রম ও পারমিট—দুটোই হারায় না।
- লেজি বাফার: মাল্টি-প্রোডিউসার সিঙ্গেল-কনজিউমার চ্যানেল প্রথম সেন্ডের পরেই বরাদ্দ হয়, অনুরোধিত ক্ষমতা পর্যন্ত বৃদ্ধি পায়, দীর্ঘ সময় ধরে কম ব্যবহারের পর স্বয়ংক্রিয়ভাবে সংকোচিত হয়।

## ফাইল ব্যবস্থা

| ফাইল                    | বিষয়বস্তু                                                        |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | প্যাক-লেভেল সারসংক্ষেপ, পাবলিক এক্সপোর্ট এবং শেয়ার্ড অপেক্ষ নোড। |
| `src/error.rs`          | লক, পারমিট এবং চ্যানেলের এরর টাইপ।                                |
| `src/mutex.rs`          | মিউটেক্স, মিউটেক্স গার্ড এবং অপেক্ষমাণ Future।                    |
| `src/rwlock.rs`         | রিড-রাইট লক, রিড গার্ড, রাইট গার্ড এবং দুটি অপেক্ষমাণ Future।     |
| `src/sem.rs`            | কাউন্টিং সিগন্যাল, পারমিট লিজ এবং অপেক্ষমাণ Future।               |
| `src/notify.rs`         | সিঙ্গেল ও ব্রডকাস্ট নোটিফিকেশন।                                   |
| `src/oneshot.rs`        | সিঙ্গেল-ভ্যালু চ্যানেল。                                          |
| `src/mpsc.rs`           | বাউন্ডেড মাল্টি-প্রোডিউসার সিঙ্গেল-কনজিউমার চ্যানেল।              |
| `examples/sync_core.rs` | সিঙ্গেল-কোর কনটেক্সটে ছয়টি প্রিমিটিভের সবগুলো চালাতে ডেমো।       |

## ব্যবহার ও ইন্টারফেস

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

ডেমোটি ডিটারমিনিস্টিক সিঙ্গেল-কোরে চলে, আউটপুট হবে `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`।

## ইন্টারফেস

### মিউটেক্স

`Mutex<T>` দেয় `new`, `try_lock`, `lock`, `is_locked`, `get_mut` এবং `into_inner`। `lock` `MutexLockFut` ফেরত দেয়, অপেক্ষকরা FIFO ক্রমে কিউ হয়; `MutexGuard` `Deref` ও `DerefMut` ইমপ্লিমেন্ট করে, ডিস্ট্রাক্টার লককে কাতারের শীর্ষে হস্তান্তর করে। `Mutex` এছাড়া `Default`, `From<T>` ও `Debug` ইমপ্লিমেন্ট করে।

### রিড-রাইট লক

`RwLock<T>` দেয় `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` এবং `into_inner`। `RwLockReadFut` ও `RwLockWriteFut` যথাক্রমে `RwLockReadGuard` ও `RwLockWriteGuard` উৎপাদন করে। কিউর এমপটি হলে নতুন রিডার কিউয়ের মাঝে ঢুকতে পারবে না, রাইট লক মুক্ত করলে কাতারের শীর্ষের ধারাবাহিক রিডারদের একসাথে ছেড়ে দেওয়া হয়।

### সিগন্যাল

`Semaphore::new` সিগন্যাল তৈরি করে, পারমিটের সর্বোচ্চ সীমা `MAX_PERMIT`। `acquire(n)` `AcquireFut` ফেরত দেয়, অপেক্ষকরা FIFO ক্রমে পারমিট পায়; `try_acquire(n)` তৎক্ষণাৎ `SemaphorePermit` বা `TryAcquireError` ফেরত দেয়। `add_permit`, `forget_permit`, `available_permit`, `is_closed` এবং `close` পারমিট সংখ্যা ও বন্ধ অবস্থা পরিচালনা করে। `SemaphorePermit` দেয় `cnt`, `forget`, `split` এবং `merge`, ডিস্ট্রাক্টার পারমিট স্বয়ংক্রিয়ভাবে ফেরত দেয়।

### নোটিফিকেশন

`Notify` দেয় `new`, `notified`, `notify_one` এবং `notify_waiter_li`। `notify_one` কাতারের শীর্ষের অপেক্ষককে রেসিউম করে, কোনো অপেক্ষক না থাকলে পরেরবারের জন্য পারমিট সংরক্ষণ করে; `notify_waiter_li` কল মুহূর্তে কিউ করা অপেক্ষকদের ব্রডকাস্ট রেসিউম করে। `Notified` `Future<Output = ()>` ইমপ্লিমেন্ট করে, `enable` ওয়ারকার প্রদান ছাড়াই আগাম নিবন্ধন করতে দেয়।

### সিঙ্গেল-ভ্যালু চ্যানেল

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` ফেরত দেয়। `Sender::send` নিজে কনজিউম করে এবং একমাত্র মান লেখে, `is_closed` ও `closed` রিসিভার পক্ষের বন্ধ অবস্থা জানতে বা অপেক্ষায় থাকা যায়। `Receiver` নিজেই `Future<Output = Result<T, RecvError>>`, `try_recv` ও `close` সিঙ্ক্রোনাস পথ তৈরি করে।

### মাল্টি-প্রোডিউসার সিঙ্গেল-কনজিউমার চ্যানেল

`mpsc::channel::<T>(cap)` ক্লোনযোগ্য `Sender<T>` এবং একমাত্র `Receiver<T>` ফেরত দেয়, `cap` অবশ্যই শূন্যের বেশি হতে হবে।

`Sender` দেয় `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` এবং `max_capacity`। বাফার প্রথম সেন্ডের পরেই বরাদ্দ হয়, প্রয়োজনে `cap` পর্যন্ত বৃদ্ধি পায়; স্লট শেষ হলে `send` `SendFut` ফেরত দেয়, সেন্ডারকে FIFO ক্রমে সাসপেন্ড করে।

`Receiver` দেয় `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` এবং `max_capacity`। `recv_many(out, limit)` একবারে সর্বোচ্চ `limit`টি মান স্থানান্তর করে এবং সংখ্যা ফেরত দেয়; `0` ফেরত দেওয়া মানে চ্যানেল বন্ধ ও খালি, অথবা `limit` নিজেই শূন্য। `close` নতুন মান গ্রহণ বন্ধ করে এবং `SendError` দিয়ে ব্লকড সেন্ডারদের রেসিউম করে।

### এরর

`TryLockError::WouldBlock` নন-ব্লকিং লক ব্যর্থতা নির্দেশ করে। `TryAcquireError` `Closed` ও `NoPermit` পালাই করে, `ClosedError` সিগন্যাল বন্ধ হওয়া নির্দেশ করে। `TryRecvError` `Empty` ও `Closed` পালাই করে, `RecvError` সিঙ্গেল-ভ্যালু চ্যানেল বন্ধ হওয়া নির্দেশ করে। `SendError<T>` ও `TrySendError<T>` সেন্ড করা যায়নি মান সংরক্ষণ করে, পিছনেরটি `Full` ও `Closed` পালাই করে এবং `into_inner` দেয়।
