[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio ၏ single-core synchronization primitives များ၊ mutex၊ read-write lock၊ semaphore၊ notification နှင့် channel နှစ်မျိုးကို ကြီးကြပ်ဆောင်ရွက်သည်။

Runtime တွင် operating system thread တစ်ခုစီက execution core တစ်ခုကို သီးခြားပိုင်ဆိုင်ပြီး၊ primitives များသည် thread ကြားတွင် မမျှဝေကြသဖြင့် state အားလုံးကို ordinary cell များဖြင့်သာ သက်မှားထားကာ hot path တွင် atomic instruction မပါဝင်ပါ။ Mutex၊ read-write lock၊ semaphore၊ notification နှင့် multi-producer channel ၏ waiter များသည် node များကို caller stack ပေါ်တွင် ထားရှိပြီး intrusive linked list တွင် ချိတ်ဆက်ထားသည်။ Suspend၊ wake နှင့် cancel တွင် memory allocation မပြုလုပ်ပါ။ Single-value channel သည် shared state တစ်ခုအတွက် `Rc` သာ allocate လုပ်သည်။ Resource များကို release လုပ်သည့်အခါ ownership ကို queue head သို့ တိုက်ရိုက် ပေးအပ်သဖြင့် thundering herd မဖြစ်စေဘဲ wake မပျက်စေပါ။

## Design Points

- Cancellation safety — `select` သို့မဟုတ် timeout တွင် waiting Future ကို drop လုပ်သည့်အခါ chain ကို တိတိကျကျ remove လုပ်သည်။ Ownership ရယူပြီးသော waiter သည် resource ကို ပြန်အပ်ပြီး subsequent waiter များကို ဆက်လက် wake လုပ်သည်။
- Write priority — read-write lock ၏ queue သည် non-empty ဖြစ်သည့်အခါမှစ၍ new reader များသည် queue မှ မဖြတ်တောက်တော့ကြ၊ reader stream ဆက်တိုက် ဖြစ်နေခြင်းကြောင့် writer သည် starve မခံရအောင် ကာကွယ်သည်။
- Partial fill — semaphore ၏ permit တစ်ကြိမ် release သည် queue head waiter ၏ request ကို partial satisfy လုပ်နိုင်ပြီး၊ ပျန်ကျသော permit များကို next round သို့ ရန်ကူးအပ်သည်။ Order နှင့် permit များ မပျောက်မသွားပါ။
- Lazy buffering — multi-producer single-consumer channel သည် first send အခါတွင်သာ allocate လုပ်ပြီး၊ requested capacity အထိ grow လုပ်ကာ၊ extended low utilization ဖြစ်ပါက automatically shrink လုပ်သည်။

## File Layout

| File                    | Content                                                                               |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Package-level overview, public exports နှင့် shared waiting node။                     |
| `src/error.rs`          | Lock, permit နှင့် channel error types များ။                                          |
| `src/mutex.rs`          | Mutex, mutex guard နှင့် waiting Future။                                              |
| `src/rwlock.rs`         | Read-write lock, read guard, write guard နှင့် waiting Future နှစ်ခု။                 |
| `src/sem.rs`            | Counting semaphore, permit lease နှင့် waiting Future။                                |
| `src/notify.rs`         | One-shot နှင့် broadcast notification များ။                                           |
| `src/oneshot.rs`        | Single-value channel။                                                                 |
| `src/mpsc.rs`           | Bounded multi-producer single-consumer channel။                                       |
| `examples/sync_core.rs` | Single-core context ပေါ်တွင် primitives ချိန် ၆ မျိုးအားလုံး လည်ပတ်ကြည့်ရှုရသော demo။ |

## Usage and Interface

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

Demo သည် deterministic single-core ပေါ်တွင် လည်ပတ်ပြီး၊ output မှာ `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` ဖြစ်သည်။

## Interface

### Mutex

`Mutex<T>` သည် `new`, `try_lock`, `lock`, `is_locked`, `get_mut` နှင့် `into_inner` များကို ဖြစ်ပေါ်ပေးသည်။ `lock` သည် `MutexLockFut` ကို ပြန်လည်ပေးပြီး၊ waiter များသည် FIFO queue တွင် စီသည်။ `MutexGuard` သည် `Deref` နှင့် `DerefMut` ကို implement လုပ်ပြီး၊ drop လုပ်သည့်အခါ lock ကို queue head သို့ ပြန်အပ်သည်။ `Mutex` သည် `Default`, `From<T>` နှင့် `Debug` များကိုလည်း implement လုပ်သည်။

### Read-Write Lock

`RwLock<T>` သည် `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` နှင့် `into_inner` များကို ဖြစ်ပေါ်ပေးသည်။ `RwLockReadFut` နှင့် `RwLockWriteFut` များသည် `RwLockReadGuard` နှင့် `RwLockWriteGuard` များကို အသီးသီး ထုတ်ပေးသည်။ Queue non-empty ဖြစ်နေချိန်တွင် new reader များသည် queue မှ မဖြတ်တောက်တော့ကြ၊ write lock ကို release လုပ်သည့်အခါ queue head တွင် ဆက်တိုက်ရှိသော reader များကို တစ်ပြိုင်နက် ထုတ်ပေးသည်။

### Semaphore

`Semaphore::new` သည် semaphore ကို ဖန်တီးပြီး၊ permit limit မှာ `MAX_PERMIT` ဖြစ်သည်။ `acquire(n)` သည် `AcquireFut` ကို ပြန်လည်ပေးပြီး၊ waiter များသည် FIFO ဖြင့် ရယူကြသည်။ `try_acquire(n)` သည် `SemaphorePermit` သို့မဟုတ် `TryAcquireError` ကို တိုက်ရိုက် ပြန်လည်ပေးသည်။ `add_permit`, `forget_permit`, `available_permit`, `is_closed` နှင့် `close` များသည် permit count နှင့် closed state ကို စီမံဆောင်ရွက်သည်။ `SemaphorePermit` သည် `cnt`, `forget`, `split` နှင့် `merge` များကို ဖြစ်ပေါ်ပေးပြီး၊ drop လုပ်သည့်အခါ အလိုအလျောက် permit ကို ပြန်အပ်သည်။

### Notification

`Notify` သည် `new`, `notified`, `notify_one` နှင့် `notify_waiter_li` များကို ဖြစ်ပေါ်ပေးသည်။ `notify_one` သည် queue head waiter ကို wake လုပ်ပြီး၊ waiter မရှိပါက next permission ကို သိမ်းသိန်းထားသည်။ `notify_waiter_li` သည် call လုပ်ချိန်တွင် queue တွင် ရောက်နေသော waiter များအားလုံးကို broadcast wake လုပ်သည်။ `Notified` သည် `Future<Output = ()>` ကို implement လုပ်ပြီး၊ `enable` သည် waker မပေးဘဲ advance registration လုပ်နိုင်သည်။

### Single-Value Channel

`oneshot::channel::<T>()` သည် `(Sender<T>, Receiver<T>)` ကို ပြန်လည်ပေးသည်။ `Sender::send` သည် ကိုယ်တိုင်ကို consume လုပ်ပြီး တစ်ခုတည်းသော value ကို ရိုက်သည်၊ `is_closed` နှင့် `closed` များသည် receiver ကို close ပြီးသို့မဟုတ် close အထိ wait လုပ်သည်။ `Receiver` သည် ကိုယ်တိုင် `Future<Output = Result<T, RecvError>>` ဖြစ်ပြီး၊ `try_recv` နှင့် `close` များသည် synchronous path ကို ဖွဲ့စည်းသည်။

### Multi-Producer Single-Consumer Channel

`mpsc::channel::<T>(cap)` သည် clonable `Sender<T>` နှင့် unique `Receiver<T>` ကို ပြန်လည်ပေးပြီး၊ `cap` သည် zero ထက်ကြီးရမည်။

`Sender` သည် `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` နှင့် `max_capacity` များကို ဖြစ်ပေါ်ပေးသည်။ Buffer သည် first send အခါတွင်သာ allocate လုပ်ပြီး၊ demand အပေါ်တွင် မူတည်ကာ `cap` အထိ grow လုပ်သည်။ Slot များအားလုံး ပြည့်သွားပါက `send` သည် `SendFut` ကို ပြန်လည်ပေးပြီး၊ sender ကို FIFO ဖြင့် suspend လုပ်သည်။

`Receiver` သည် `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` နှင့် `max_capacity` များကို ဖြစ်ပေါ်ပေးသည်။ `recv_many(out, limit)` သည် တစ်ကြိမ်တွင် `limit` ခန့်တန် value များအထိ move လုပ်ပြီး count ကို ပြန်လည်ပေးသည်။ `0` ပြန်လည်ပေးခြင်းမှာ channel ကို close လုပ်ပြီး drain ပြီးသွားသည့်အပြင် `limit` ကိုယ်တိုင် zero ဖြစ်ခြင်းကိုလည်း ညွှန်ပြသည်။ `close` သည် value အသစ်များကို receive လုပ်ခြင်းကို ရပ်တန့်ပြီး၊ blocked sender များကို `SendError` ဖြင့် wake လုပ်သည်။

### Errors

`TryLockError::WouldBlock` သည် non-blocking lock ပြုလုပ်ခြင်း မအောင်မြင်ကြောင်း ညွှန်ပြသည်။ `TryAcquireError` သည် `Closed` နှင့် `NoPermit` ကို သီးသန့် ခွဲခြားသည်၊ `ClosedError` သည် semaphore ကို close လုပ်ပြီးကြောင်း ညွှန်ပြသည်။ `TryRecvError` သည် `Empty` နှင့် `Closed` ကို သီးသန့် ခွဲခြားပြီး၊ `RecvError` သည် single-value channel ကို close လုပ်ပြီးကြောင်း ညွှန်ပြသည်။ `SendError<T>` နှင့် `TrySendError<T>` များသည် မပေးအပ်နိုင်သော value ကို ထိန်းသိမ်းထားပြီး၊ နောက်ဆုံးတွင် `Full` နှင့် `Closed` ကို ခွဲခြားကာ `into_inner` ကို ပေးအပ်သည်။
