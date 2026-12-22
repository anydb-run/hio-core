[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio کے سنگل کور سِنکریوسن پرائمےز، جن میں میوٹکس، ریڈ-رائٹ لاک، سیمی فور، نوٹیفیکیشن اور دو قسم کے چینلز شامل ہیں۔

رن ٹائم میں ہر آپریٹنگ سسٹم تھریڈ ایک ایکشن کور کو منفرد طور پر استعمال کرتا ہے، پرائمےز کبھی بھی تھریڈز کے درمیان شیئر نہیں کی جاتیں، اس لیے پورا اسٹیٹ عام سیلز سے کام لیا جاتا ہے، ہات پاتھ میں کوئی اٹومک انسٹرکشنز نہیں ہیں۔ میوٹکس، ریڈ-رائٹ لاک، سیمی فور، نوٹیفیکیشن اور ملٹی پروڈیوسر چینل کے انتظار کرنے والے نڈز کو کالر کے اسٹیک پر پلگڈ ان لِنکنڈ لسٹ میں لگاتے ہیں، سسپینڈ، ری اکٹیویٹ اور کینسل میں کوئی میموری آلکیشن نہیں ہوتی؛ سنگل ویلیو چینل صرف ایک شیئرڈ اسٹیٹ کے لیے `Rc` اٹیلاٹ کرتا ہے۔ ریسورس ریلیز کرتے وقت ملکیت براہِ راست قطار کے سر کو منتقل کی جاتی ہے، نہ ٹھریگٹ سٹارم ہوتا ہے اور نہ کوئی ری اکٹیویٹ ضائع ہوتا ہے۔

## ڈیزائن کے اہم نکات

- کینسل سیفٹی: `select` یا ٹائم آؤٹ کے وقت انتظار کرنے والے فیوچر کو چھوڑنے پر پیرا مینٹانک لنک ہٹایا جاتا ہے؛ جو انتظار کرنے والا ملکیت پا چکا ہو وہ ریسورس واپس کر کے بعد کے انتظار کرنے والوں کو ری اکٹیویٹ کرنا جاری رکھتا ہے۔
- رائٹر پرائورٹی: ریڈ-رائٹ لاک کی قطار جیسے ہی خالی نہ ہو، نئے ریڈرز قطار میں جگہ نہیں لیتے، تاکہ مسلسل ریڈرز کی ریسٹامپ رائٹرز کو بھوکے نہ رہنے دیں۔
- جزوی فل: سیمی فور کی ایک ریلیز پہلے قطار کے سر پر موجود انتظار کرنے والے کی جزوی درخواست پوری کر سکتا ہے، باقی پرمٹس اگلے راؤنڈ کے لیے چھوڑے جاتے ہیں، ترتیب اور پرمٹس میں سے کوئی ضائع نہیں ہوتا۔
- لیٹڈ بافرنگ: ملٹی پروڈیوسر سنگل کنزیومر چینل پہلی بار بھیجنے پر ہی اٹیلاٹ ہوتا ہے، مطلوبہ کپیسٹی تک بڑھتا ہے، طویل عرصے کم استعمال کے بعد خود بخود سکڑ جاتا ہے۔

## فائلز کا ترتیب

| فائل                    | مواد                                                   |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | پیکیج لیول جائزہ، پبلک ایکسپورٹس اور شیئرڈ وِٹنگ نڈز۔  |
| `src/error.rs`          | لاک، پرمٹس اور چینلز سے متعلق غلطی کی قسمیں۔           |
| `src/mutex.rs`          | میوٹکس، میوٹکس گارڈ اور وِٹنگ فیوچر۔                   |
| `src/rwlock.rs`         | ریڈ-رائٹ لاک، ریڈ گارڈ، رائٹ گارڈ اور دو وِٹنگ فیوچرز۔ |
| `src/sem.rs`            | کائونٹنگ سیمی فور، پرمٹ لیز اور وِٹنگ فیوچر۔           |
| `src/notify.rs`         | سنگل اور براسٹ نوٹیفیکیشن۔                             |
| `src/oneshot.rs`        | سنگل ویلیو چینل۔                                       |
| `src/mpsc.rs`           | باؤنڈڈ ملٹی پروڈیوسر سنگل کنزیومر چینل۔                |
| `examples/sync_core.rs` | سنگل کور کنٹیکسٹ پر چھوں پرائمےز چلانے کا ڈیمو۔        |

## استعمال اور انٹرفیس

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

ڈیمو ڈیٹرمینیسٹک سنگل کور پر چلتا ہے، آؤٹ پٹ `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` ہے۔

## انٹرفیس

### میوٹکس

`Mutex<T>` میں `new`، `try_lock`، `lock`، `is_locked`، `get_mut` اور `into_inner` دستیاب ہیں۔ `lock` `MutexLockFut` واپس کرتا ہے، انتظار کرنے والے FIFO ترتیب میں قطار لگاتے ہیں؛ `MutexGuard` `Deref` اور `DerefMut` پر عمل پیرا ہے، ڈی سٹرکشن پر لاک قطار کے سر کو دے دیتا ہے۔ `Mutex` اسی طرح `Default`، `From<T>` اور `Debug` پر بھی عمل پیرا ہے۔

### ریڈ-رائٹ لاک

`RwLock<T>` میں `new`، `try_read`، `try_write`، `read`، `write`، `get_mut` اور `into_inner` دستیاب ہیں۔ `RwLockReadFut` اور `RwLockWriteFut` بالترتیب `RwLockReadGuard` اور `RwLockWriteGuard` پیدا کرتے ہیں۔ قطار خالی نہ ہو تو نئے ریڈرز قطار میں جگہ نہیں لیتے، رائٹ لاک ریلیز کرتے وقت قطار کے سر پر مسلسل ریڈرز کو ایک ساتھ جانے کی اجازت دی جاتی ہے۔

### سیمی فور

`Semaphore::new` سے سیمی فور بنایا جاتا ہے، پرمٹ کی حد `MAX_PERMIT` ہے۔ `acquire(n)` `AcquireFut` واپس کرتا ہے، انتظار کرنے والے FIFO میں پرمٹس حاصل کرتے ہیں؛ `try_acquire(n)` فوری طور پر `SemaphorePermit` یا `TryAcquireError` واپس کرتا ہے۔ `add_permit`، `forget_permit`، `available_permit`، `is_closed` اور `close` پرمٹس کی تعداد اور بند ہونے کی حالت کا انتظام کرتے ہیں۔ `SemaphorePermit` میں `cnt`، `forget`، `split` اور `merge` دستیاب ہیں، ڈی سٹرکشن پر پرمٹس خود بخود واپس کیے جاتے ہیں۔

### نوٹیفیکیشن

`Notify` میں `new`، `notified`، `notify_one` اور `notify_waiter_li` دستیاب ہیں۔ `notify_one` قطار کے سر پر انتظار کرنے والے کو ری اکٹیویٹ کرتا ہے، کوئی انتظار کرنے والا نہ ہو تو اگلی پرمٹ محفوظ کی جاتی ہے؛ `notify_waiter_li` کال کے وقت قطار میں موجود انتظار کرنے والوں کو براسٹ ری اکٹیویٹ کرتا ہے۔ `Notified` `Future<Output = ()>` پر عمل پیرا ہے، `enable` بغیر وِیکر کی فراہمی کے پہلے سے رجسٹر کر سکتا ہے۔

### سنگل ویلیو چینل

`oneshot::channel::<T>()` سے `(Sender<T>, Receiver<T>)` واپس ہوتا ہے۔ `Sender::send` خود کو کھاتا ہے اور منفرد ویلیو لکھتا ہے، `is_closed` اور `closed` ری سیور کے بند ہونے کا پوچھتے ہیں یا اس کا انتظار کرتے ہیں۔ `Receiver` خود `Future<Output = Result<T, RecvError>>` ہے، `try_recv` اور `close` سنگکرونس پاتھ بناتے ہیں۔

### ملٹی پروڈیوسر سنگل کنزیومر چینل

`mpsc::channel::<T>(cap)` کلب ایبل `Sender<T>` اور منفرد `Receiver<T>` واپس کرتا ہے، `cap` کو صفر سے زیادہ ہونا ضروری ہے۔

`Sender` میں `send`، `try_send`، `is_closed`، `len`، `is_empty`، `capacity` اور `max_capacity` دستیاب ہیں۔ بافر صرف پہلی بار بھیجنے پر ہی اٹیلاٹ ہوتا ہے، ضرورت کے مطابق `cap` تک بڑھتا ہے؛ سلاٹس ختم ہو جائیں تو `send` `SendFut` واپس کرتا ہے، سینڈر کو FIFO میں سسپینڈ کرتا ہے۔

`Receiver` میں `recv`، `recv_many`، `try_recv`، `close`، `is_closed`، `len`، `is_empty`، `capacity` اور `max_capacity` دستیاب ہیں۔ `recv_many(out, limit)` ایک بار میں زیادہ سے زیادہ `limit` ویلیوز منتقل کرتا ہے اور تعداد واپس کرتا ہے؛ `0` واپس آنے کا مطلب ہے کہ چینل بند ہو چکا اور خالی ہے، یا `limit` خود صفر ہے۔ `close` نئی ویلیوز حاصل کرنا روکتا ہے اور بلاکڈ سینڈرز کو `SendError` کے ساتھ ری اکٹیویٹ کرتا ہے۔

### غلطیاں

`TryLockError::WouldBlock` غیر بلاکنگ لاک کی ناکامی ظاہر کرتا ہے۔ `TryAcquireError` `Closed` اور `NoPermit` میں فرق کرتا ہے، `ClosedError` ظاہر کرتا ہے کہ سیمی فور بند ہو چکا ہے۔ `TryRecvError` `Empty` اور `Closed` میں فرق کرتا ہے، `RecvError` ظاہر کرتا ہے کہ سنگل ویلیو چینل بند ہو چکا ہے۔ `SendError<T>` اور `TrySendError<T>` جن ویلیوز کو نہیں بھیجا جا سکا ان کو محفوظ رکھتے ہیں، پچھلا `Full` اور `Closed` میں فرق کرتا ہے اور `into_inner` فراہم کرتا ہے۔
