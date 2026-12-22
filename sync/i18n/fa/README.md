[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

پرایمیتوهای همگام‌سازی تک‌هسته‌ی hio، شامل قفل متقابل، قفل خواندن/نوشتن، سیگنال، اعلان و دو گونه‌ی کانال.

در زمان اجرا هر رشته‌ی سیستم‌عامل به‌طور انحصاری یک هسته‌ی اجرایی را مالک است؛ پرایمیتوها هرگز بین رشته‌ها به اشتراک گذاشته نمی‌شوند، بنابراین همه‌ی وضعیت با سلول‌های ساده بر عهده است و هیچ دستور اتمی در مسیرهای داغ وجود ندارد. منتظرانِ قفل متقابل، قفل خواندن/نوشتن، سیگنال، اعلان و کانال چندتولیدگر گره‌ها را روی استک فراخواننده قرار داده و در فهرست زنجیری حمله‌گر وارد می‌کنند؛ تعلیق، بیدارکردن و لغو هیچ‌گاه حافظه تخصیص نمی‌دهند. کانال تک‌مقدار تنها یک `Rc` برای یک وضعیت مشترک تخصیص می‌دهد. هنگام آزادسازی منبع، مالکیت مستقیماً به سر صف تحویل داده می‌شود؛ نه طوفان گله رخ می‌دهد و نه بیدارشدنی گم می‌شود.

## نکات طراحی

- ایمنی لغو: هنگامی که `select` یا مهلت زمانی فیوچرِ منتظر را از بین می‌برد، گره با دقت از زنجیره جدا می‌شود؛ منتظری که مالکیت به دست آورده، منبع را بازمی‌گردانده و بیدارکردن منتظران بعدی را ادامه می‌دهد.
- اولویت نویسنده: به‌محض آنکه صفِ قفل خواندن/نوشتن خالی نباشد، خواننده‌های جدید دیگر صف نمی‌شکنند تا جریانِ مداومِ خواننده‌ها نویسنده را گرسنه نگه ندارد.
- پرکردن جزئی: یک آزادسازی سیگنال می‌تواند نخست بخشی از درخواستِ منتظرِ سر صف را برآورده کند؛ مجوزهای باقی‌مانده برای دور بعد نگه داشته می‌شوند، نه ترتیبی گم می‌شود و نه مجوزی.
- بافرِ به‌تأخیر: کانال چندتولیدگر/یکمصرف‌کننده تنها با نخستین ارسال تخصیص می‌یابد، تا ظرفیت درخواستی رشد می‌کند و پس از اشغالِ طولانیِ پایینی به‌طور خودکار جمع می‌شود.

## چیدمان فایل‌ها

| فایل                    | محتوا                                                        |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | نمایه‌ی سطح بسته، خروجی‌های عمومی و گره‌ی مشترک انتظار.      |
| `src/error.rs`          | انواع خطای قفل‌گیری، مجوز و کانال.                           |
| `src/mutex.rs`          | قفل متقابل، حافظ قفل متقابل و فیوچر انتظار.                  |
| `src/rwlock.rs`         | قفل خواندن/نوشتن، حافظ خواندن، حافظ نوشتن و دو فیوچر انتظار. |
| `src/sem.rs`            | سیگنال شمارشی، اجاره‌ی مجوز و فیوچر انتظار.                  |
| `src/notify.rs`         | اعلان تک‌بار و پهن (برادکاست).                               |
| `src/oneshot.rs`        | کانال تک‌مقدار.                                              |
| `src/mpsc.rs`           | کانال محدودِ چندتولیدگر/یکمصرف‌کننده.                        |
| `examples/sync_core.rs` | نمونه‌ای که هر شش پرایمیتو را در بافت تک‌هسته اجرا می‌کند.   |

## استفاده و رابط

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

نمونه در یک هسته‌ی قطعیِ تک‌هسته اجرا می‌شود و خروجی آن `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` است.

## رابط

### قفل متقابل

`Mutex<T>` شامل `new`، `try_lock`، `lock`، `is_locked`، `get_mut` و `into_inner` است. `lock` یک `MutexLockFut` برمی‌گرداند و منتظران به شیوه‌ی FIFO صف‌بندی می‌شوند؛ `MutexGuard` پیاده‌سازی `Deref` و `DerefMut` را دارد و هنگام تخریب‌شدن قفل را به سر صف تحویل می‌دهد. `Mutex` همچنین `Default`، `From<T>` و `Debug` را پیاده‌سازی می‌کند.

### قفل خواندن/نوشتن

`RwLock<T>` شامل `new`، `try_read`، `try_write`، `read`، `write`، `get_mut` و `into_inner` است. `RwLockReadFut` و `RwLockWriteFut` به‌ترتیب `RwLockReadGuard` و `RwLockWriteGuard` تولید می‌کنند. وقتی صف خالی نباشد، خواننده‌های جدید دیگر صف نمی‌شکنند؛ هنگام آزادسازی قفل نوشتن، خواننده‌های پی‌در‌پیِ سر صف یک‌جا عبور می‌کنند.

### سیگنال

`Semaphore::new` یک سیگنال می‌سازد که سقف مجوز آن `MAX_PERMIT` است. `acquire(n)` یک `AcquireFut` برمی‌گرداند و منتظران به شیوه‌ی FIFO مجوز می‌گیرند؛ `try_acquire(n)` بلافاصله یا `SemaphorePermit` یا `TryAcquireError` برمی‌گرداند. `add_permit`، `forget_permit`، `available_permit`، `is_closed` و `close` تعداد مجوزها و وضعیت بستن را مدیریت می‌کنند. `SemaphorePermit` شامل `cnt`، `forget`، `split` و `merge` است و هنگام تخریب‌شدن به‌طور خودکار مجوز را بازمی‌گرداند.

### اعلان

`Notify` شامل `new`، `notified`، `notify_one` و `notify_waiter_li` است. `notify_one` منتظرِ سر صف را بیدار می‌کند و اگر منتظری نباشد، یک‌بار مجوز را ذخیره می‌کند؛ `notify_waiter_li` بیدارکردن پهن (برادکاست) به منتظرانی که در لحظه‌ی فراخوانی صف‌یابی کرده‌اند انجام می‌دهد. `Notified` پیاده‌سازی `Future<Output = ()>` است و `enable` امکان ثبت از پیش بدون ارائه‌ی بیدارکننده را دارد.

### کانال تک‌مقدار

`oneshot::channel::<T>()` یک `(Sender<T>, Receiver<T>)` برمی‌گرداند. `Sender::send` خود را مصرف کرده و مقدارِ یکتا را می‌نویسد؛ `is_closed` و `closed` وضعیتِ بسته شدنِ گیرنده را استعلام می‌کنند یا به انتظار می‌نشینند. خودِ `Receiver` یک `Future<Output = Result<T, RecvError>>` است و `try_recv` با `close` مسیرِ همگام را می‌سازند.

### کانال چندتولیدگر/یکمصرف‌کننده

`mpsc::channel::<T>(cap)` یک `Sender<T>` قابل تکثیر و یک `Receiver<T>` یکتا برمی‌گرداند؛ `cap` باید بزرگ‌تر از صفر باشد.

`Sender` شامل `send`، `try_send`، `is_closed`، `len`، `is_empty`، `capacity` و `max_capacity` است. بافر تنها هنگام نخستین ارسال تخصیص می‌یابد و بر اساس نیاز تا `cap` رشد می‌کند؛ وقتی اسلات‌ها تمام شد، `send` یک `SendFut` برمی‌گرداند و فرستنده‌ها را به شیوه‌ی FIFO معلق می‌کند.

`Receiver` شامل `recv`، `recv_many`، `try_recv`، `close`، `is_closed`، `len`، `is_empty`، `capacity` و `max_capacity` است. `recv_many(out, limit)` حداکثر `limit` مقدار را یک‌جا جابه‌جا کرده و تعداد را برمی‌گرداند؛ برگشت `0` یعنی کانال بسته و تخلیه‌شده است یا خودِ `limit` صفر است. `close` دریافتِ مقادیرِ جدید را متوقف کرده و فرستنده‌های مسدودشده را با `SendError` بیدار می‌کند.

### خطاها

`TryLockError::WouldBlock` نشانه‌ی شکستِ قفل‌گیریِ همگام‌ناتوان است. `TryAcquireError` بین `Closed` و `NoPermit` تمایز قائل می‌شود؛ `ClosedError` یعنی سیگنال بسته شده است. `TryRecvError` بین `Empty` و `Closed` تمایز قائل می‌شود و `RecvError` یعنی کانال تک‌مقدار بسته است. `SendError<T>` و `TrySendError<T>` مقدارِ ارسال‌نشده را نگه می‌دارند؛ دومی بین `Full` و `Closed` تمایز قائل شده و `into_inner` ارائه می‌دهد.
