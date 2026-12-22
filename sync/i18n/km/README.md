[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Primitive ស្របគ្នា single-core របស់ hio គ្របដណ្តប់ mutex, read-write lock, semaphore, notification និង channel ពីរប្រភេទ។

ក្នុង runtime ម្តង់ OS thread មួយមាន execution core មួយ មិន share primitive រវាង thread ដូច្នេះ state ទាំងអស់ដោយ ordinary cell hot path មិនប្រើ atomic instruction។ waiter នៃ mutex, read-write lock, semaphore, notification និង multi-producer channel ដាក់ node លើ caller stack ហើយ link ចូល intrusive linked list ការ suspend, wake និង cancel មិន allocate memory; single-value channel តែ allocate `Rc` សម្រាប់ shared state មួយ។ ពេល release resource ដោយផ្ទាល់ hand-off ownership ទៅ head of queue មិនមាន thundering herd ក៏មិន drop wakeup ដែរ។

## ចំណុចសំខាន់នៃការរចនា

- ត្រឹមត្រូវសម្រាប់ cancel: ពេល `select` ឬ timeout បោះបង់ Future ដែលកំពុងរង់ចាំ ដក link ចេញត្រឹមត្រូវ; waiter ដែលបាន ownership ហើយ ត្រឡប់ resource ហើយបន្ត wake waiter បន្ទាប់។
- អាស៊ីន៌សម្រាប់ writer: ពេល queue នៃ read-write lock មិនទទេ reader ថ្មីមិន queue ជាមុន ដើម្បីជៀសវាង reader stream ជាប់ៗ រហូតដល់ writer មិនអាច run បាន។
- ព្យាបាលផ្នែក: ពេល semaphore release ម្តង់ អាច satisfy តែផ្នែកនៃ request របស់ head waiter អ្វីដែលនៅសល់ ទុកសម្រាប់ round បន្ទាប់ order និង permit មិនបាត់។
- ព្យាបាល buffer ពេលវេលា: multi-producer single-consumer channel តែ allocate ពេល send លើកដំបូង ពង្រីកដល់ request capacity បើប្រើប្រាស់ទាបរយៈពេលវេលា រួមតបស្ទួន។

## រចនាសម្ព័ន្ធ ឯកសារ

| ឯកសារ                   | ខ្លឹមសម្ព័ន្ធ                                                       |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | អត្ថន័យ package-level, ធាតុ export ទូទៅ និង shared wait node។       |
| `src/error.rs`          | error type សម្រាប់ lock, permit និង channel។                        |
| `src/mutex.rs`          | mutex, mutex guard និង wait Future។                                 |
| `src/rwlock.rs`         | read-write lock, read guard, write guard និង wait Future ពីរ។       |
| `src/sem.rs`            | counting semaphore, permit lease និង wait Future។                   |
| `src/notify.rs`         | notification លើកម្តង និង broadcast។                                 |
| `src/oneshot.rs`        | single-value channel។                                               |
| `src/mpsc.rs`           | bounded multi-producer single-consumer channel។                     |
| `examples/sync_core.rs` | ការបង្ហាញ ការដំណើរការ primitive ទាំងបី នៅក្នុង single-core context។ |

## ការប្រើប្រាស់ និង interface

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

ការបង្ហាញ ដំណើរការនៅក្នុង deterministic single-core ផលវិភាគជា `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`។

## interface

### mutex

`Mutex<T>` ផ្តល់ `new`, `try_lock`, `lock`, `is_locked`, `get_mut` និង `into_inner`។ `lock` ត្រឡប់ `MutexLockFut` 等待者 រង់ចាំ FIFO; `MutexGuard` កំណត់ `Deref` និង `DerefMut` ពេល destruct លើ ផ្តល់ lock ទៅ head of queue។ `Mutex` កំណត់ `Default`, `From<T>` និង `Debug` ផងដែរ។

### read-write lock

`RwLock<T>` ផ្តល់ `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` និង `into_inner`។ `RwLockReadFut` និង `RwLockWriteFut` ផលិត `RwLockReadGuard` និង `RwLockWriteGuard` រៀងៗខ្លួន។ ពេល queue មិនទទេ reader ថ្មីមិន queue ជាមុន ពេល release write lock អនុញ្ញាត reader ជាប់គ្នា ពី head of queue ម្តង់។

### semaphore

`Semaphore::new` បង្កើត semaphore permit ខ្ពស់បំផុតជា `MAX_PERMIT`។ `acquire(n)` ត្រឡប់ `AcquireFut` 等待者 FIFO ទទួល; `try_acquire(n)` ត្រឡប់ `SemaphorePermit` ឬ `TryAcquireError` ភ្លាមៗ។ `add_permit`, `forget_permit`, `available_permit`, `is_closed` និង `close` គ្រប់គ្រង permit count និង closed state។ `SemaphorePermit` ផ្តល់ `cnt`, `forget`, `split` និង `merge` ពេល destruct ត្រឡប់ permit ដោយស្វ័យប្រវត្តិ។

### notification

`Notify` ផ្តល់ `new`, `notified`, `notify_one` និង `notify_waiter_li`។ `notify_one` wake head of queue waiter បើមិនមាន waiter ទុក next permit; `notify_waiter_li` ជំហាន broadcast wake waiter ដែល queue មុន call។ `Notified` កំណត់ `Future<Output = ()>` `enable` អាច register មុន ដោយមិនផ្តល់ waker។

### single-value channel

`oneshot::channel::<T>()` ត្រឡប់ `(Sender<T>, Receiver<T>)`។ `Sender::send` consume ខ្លួនឯង និង សរសេរ value មួយ, `is_closed` និង `closed` រកឃើញ ឬ រង់ចាំ receiver close។ `Receiver` ខ្លួនឯងជា `Future<Output = Result<T, RecvError>>` `try_recv` និង `close` ជា sync path។

### multi-producer single-consumer channel

`mpsc::channel::<T>(cap)` ត្រឡប់ `Sender<T>` ដែល clone បាន និង `Receiver<T>` តែមួយ, `cap` ត្រូវតែ លើសពី 0។

`Sender` ផ្តល់ `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` និង `max_capacity`។ buffer តែ allocate ពេល send លើកដំបូង ពង្រីកដល់ `cap` តាមតម្រូវការ; ពេល slot អស់ `send` ត្រឡប់ `SendFut` ដាក់ sender FIFO suspend។

`Receiver` ផ្តល់ `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` និង `max_capacity`។ `recv_many(out, limit)` ដឹក value ច្រើនបំផុត `limit` ម្តង និង ត្រឡប់ count; ត្រឡប់ `0` មានន័យ channel បាន close និង ទទេ ឬ `limit` ជា 0។ `close` stop ការទទួល value ថ្មី និង wake sender ដែល block ដោយ `SendError`។

### error

`TryLockError::WouldBlock` មានន័យ non-blocking lock មិនជោគជ័យ។ `TryAcquireError` ចែក `Closed` និង `NoPermit`, `ClosedError` មានន័យ semaphore បាន close។ `TryRecvError` ចែក `Empty` និង `Closed`, `RecvError` មានន័យ single-value channel បាន close។ `SendError<T>` និង `TrySendError<T>` រក្សា value ដែលមិនបាន send, ខាងក្រោយ ចែក `Full` និង `Closed` ហើយ ផ្តល់ `into_inner`។
