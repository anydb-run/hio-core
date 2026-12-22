[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio ನ ಏಕ-ಕೋರ್ ಸಿಂಕ್ರೊನೈಸೇಶನ್ ಪ್ರIMITIVEಗಳು, ಪರಸ್ಪರ ನಿರ್ವಿರೋಧಾಂತ ಲಾಕ್, ಪಠನ-ಲಿಖನ ಲಾಕ್, ಸೆಮಾಫೋರ್, ಅಧಿಸೂಚನೆ ಮತ್ತು ಎರಡು ಪ್ರಕಾರದ ಚಾನೆಲ್‌ಗಳನ್ನು ಆವರಿಸಿದೆ.

ರನ್‌ಟೈಮ್‌ನಲ್ಲಿ ಪ್ರತಿ ಆಪರೇಟಿಂಗ್ ಸಿಸ್ಟಮ್ ಧ್ರುವವು ಒಂದು ಎಕ್ಸಿಕ್ಯೂಷನ್ ಕೋರ್ ಅನ್ನು ಸ್ವಂತವಾಗಿ ಬಳಸಿಕೊಳ್ಳುತ್ತದೆ; ಪ್ರIMITIVEಗಳು ಯಾವುದೇ ಧ್ರುವಗಳ ನಡುವೆ ಪಾಲು ಮಾಡಲ್ಪಡುವುದಿಲ್ಲ, ಆದ್ದರಿಂದ ಸಂಪೂರ್ಣ ಸ್ಥಿತಿ ಸಾಧಾರಣ ಕೋಶಗಳಿಂದ ಸಂಚಾಲನೆಯಾಗುತ್ತದೆ — ಹಾಟ್‌ಪಾಸ್‌ನಲ್ಲಿ ಯಾವುದೇ ಎಟಾಮಿಕ್ ಇನ್‌ಸ್ಟ್ರಕ್ಷನ್‌ಗಳಿಲ್ಲ. ಪರಸ್ಪರ ನಿರ್ವಿರೋಧಾಂತ ಲಾಕ್, ಪಠನ-ಲಿಖನ ಲಾಕ್, ಸೆಮಾಫೋರ್, ಅಧಿಸೂಚನೆ ಮತ್ತು ಬಹು-ಉತ್ಪಾದಕ ಚಾನೆಲ್‌ಗಳ ಕಾಯುವವರು ತಮ್ಮ ನೋಡುಗಳನ್ನು ಕಾಲ್ಮಾಡುವವರ ಸ್ಟ್ಯಾಕ್‌ನಲ್ಲಿ ಇರಿಸಿ ಇನ್‌ವೇಸಿಬಲ್ ಲಿಂಕ್ಡ್ ಲಿಸ್ಟ್‌ನಲ್ಲಿ ಜೊತೆಗೊಳಿಸುತ್ತಾರೆ; ಸ್ಥಗಿತಗೊಳಿಸುವಿಕೆ, ಎಚ್ಚರಿಸುವಿಕೆ ಮತ್ತು ರದ್ದುಗೊಳಿಸುವಿಕೆ ಎಷ್ಟರಲ್ಲಿಯೂ ಮೆಮೊರಿ ಅಲೋಕೇಟ್ ಮಾಡುವುದಿಲ್ಲ; ಏಕ-ಮೌಲ್ಯ ಚಾನೆಲ್ ಒಂದೇ ಸಹ-ಸ್ಥಿತಿಗೆ ಮಾತ್ರ `Rc` ಅಲೋಕೇಟ್ ಮಾಡುತ್ತದೆ. ಸಂಪನ್ಮೂಲ ಬಿಡುಗಡೆ ಮಾಡುವಾಗ ಒಡೆತನವನ್ನು ನೇರವಾಗಿ ಕಾತಿನ ಮುಖ್ಯಸ್ಥನಿಗೆ ಹಸ್ತಾಂತರಿಸಲಾಗುತ್ತದೆ — ಇದರಿಂದ ಹರ್ಡ್ ಅಸ್ತವ್ಯ ಉಂಟಾಗುವುದಿಲ್ಲ, ಎಚ್ಚರಿಕೆ ಕಳೆದುಹೋಗುವುದಿಲ್ಲ.

## ವಿನ್ಯಾಸದ ಮುಖ್ಯಬಿಂದುಗಳು

- ರದ್ದು ಸುರಕ್ಷತೆ: `select` ಅಥವಾ ಸಮಯ ಮಿತಿ ಸಿಹಿ ತೆಗೆದುಕೊಂಡಾದರೂ ಕಾಯುತ್ತಿರುವ Future ಅನ್ನು ತೊರೆಯುವಾಗ ನಿಖರವಾಗಿ ಲಿಸ್ಟ್‌ನಿಂದ ತೆಗೆಯಲಾಗುತ್ತದೆ; ಒಡೆತನ ಪಡೆದ ಕಾಯುವವನು ಸಂಪನ್ಮೂಲವನ್ನು ಹಿಂದಿರುಗಿಸಿ ಮುಂದಿನ ಕಾಯುವವರಿಗೆ ಎಚ್ಚರಿಸುತ್ತಲೇ ಇರುತ್ತಾನೆ.
- ಲೇಖಕ prioritization: ಪಠನ-ಲಿಖನ ಲಾಕ್‌ನ ಕಾತು ಖಾಲಿಯಲ್ಲದಿದ್ದಾಗ, ಹೊಸ ಪಠಕರು ಮುಂದೆ ಬರುವುದಿಲ್ಲ — ನಿರಂತರ ಪಠನ ಪ್ರವಾಹವು ಲೇಖಕನನ್ನು ಹಂಗಾಮಿಗೆ ಬೀಳದಂತೆ ನೋಡಿಕೊಳ್ಳುತ್ತದೆ.
- ಭಾಗಶಃ ಭರ್ತಿ: ಸೆಮಾಫೋರ್‌ನ ಒಂದು ಬಿಡುಗಡೆ ಮೊದಲ ಕಾಯುವವನ ಭಾಗಶಃ ವಿನಂತಿಯನ್ನು ಮೊದಲು ಪೂರೈಸಬಹುದು; ಉಳಿದ ಪೆರ್ಮಿಟ್‌ಗಳು ಮುಂದಿನ ಸುತ್ತುಗೆ ಮೂಡುತ್ತವೆ — ಕ್ರಮ ಮತ್ತು ಪೆರ್ಮಿಟ್‌ಗಳೂ ಕಳೆದುಹೋಗುವುದಿಲ್ಲ.
- ವಿಳಂಬದ ಬ್ಯುಫರ್: ಬಹು-ಉತ್ಪಾದಕ ಏಕ-ಸೇವಕ ಚಾನೆಲ್ ಮೊದಲ ಸಂದೇಶ ಕಳುಹಿಸಿದಾಗ ಮಾತ್ರ ಅಲೋಕೇಟ್ ಆಗುತ್ತದೆ; ಬೇಡಿಕೆ ಸಾಮರ್ಥ್ಯಕ್ಕೆ ವಿಸ್ತರಿಸುತ್ತದೆ, ದೀರ್ಘಕಾಲ ತಕರ್‌ಅಳಿಸಿಕೊಂಡ ನಂತರ ತಾನೇ ಕುಗ್ಗುತ್ತದೆ.

## ಫೈಲ್ ಜೋಡಣೆ

| ಫೈಲ್                    | ವಿಷಯ                                                                           |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | ಪ್ಯಾಕೇಜ್-ಮಟ್ಟದ ಅರಿವು, ಸಾರ್ವಜನಿಕ ಎಕ್ಸ್‌ಪೋರ್ಟ್‌ಗಳು ಮತ್ತು ಹಂಚಿಕೊಳ್ಳುವ ಕಾಯುವ ನೋಡು. |
| `src/error.rs`          | ಲಾಕ್, ಪೆರ್ಮಿಟ್ ಮತ್ತು ಚಾನೆಲ್‌ಗಳ ದೋಷ ರೀತಿಯಗಳು.                                   |
| `src/mutex.rs`          | ಪರಸ್ಪರ ನಿರ್ವಿರೋಧಾಂತ ಲಾಕ್, ಲಾಕ್ ಗಾರ್ಡ್ ಮತ್ತು ಕಾಯುವ Future.                      |
| `src/rwlock.rs`         | ಪಠನ-ಲಿಖನ ಲಾಕ್, ಪಠನ ಗಾರ್ಡ್, ಲಿಖನ ಗಾರ್ಡ್ ಮತ್ತು ಎರಡು ಕಾಯುವ Futureಗಳು.             |
| `src/sem.rs`            | ಲೆಕ್ಕ ಸೆಮಾಫೋರ್, ಪೆರ್ಮಿಟ್ ಲೀಸ್ ಮತ್ತು ಕಾಯುವ Future.                              |
| `src/notify.rs`         | ಏಕ ಮತ್ತು ಪ್ರಸಾರ ಅಧಿಸೂಚನೆ.                                                      |
| `src/oneshot.rs`        | ಏಕ-ಮೌಲ್ಯ ಚಾನೆಲ್.                                                               |
| `src/mpsc.rs`           | ಮಿತಿ-ಬಹು-ಉತ್ಪಾದಕ ಏಕ-ಸೇವಕ ಚಾನೆಲ್.                                               |
| `examples/sync_core.rs` | ಏಕ-ಕೋರ್ ಸಂದರ್ಭದಲ್ಲಿ ಎಲ್ಲಾ ಆರು ಪ್ರIMITIVEಗಳ ಪ್ರದರ್ಶನ.                           |

## ಬಳಕೆ ಮತ್ತು ಇಂಟರ್‌ಫೇಸ್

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

ಪ್ರದರ್ಶನವು ನಿರ್ಧಾರಕ ಏಕ-ಕೋರ್‌ನಲ್ಲಿ ಚಾಲನೆಯಾಗುತ್ತದೆ; ಫಲಿತಾಂಶ: `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## ಇಂಟರ್‌ಫೇಸ್

### ಪರಸ್ಪರ ನಿರ್ವಿರೋಧಾಂತ ಲಾಕ್

`Mutex<T>` — `new`, `try_lock`, `lock`, `is_locked`, `get_mut` ಮತ್ತು `into_inner` ಒದಗಿಸುತ್ತದೆ. `lock` — `MutexLockFut` ಮರಳುತ್ತದೆ; ಕಾಯುವವರು FIFO ಕ್ರಮದಲ್ಲಿ ಕಾತು ಹಾಕಿಕೊಳ್ಳುತ್ತಾರೆ. `MutexGuard` — `Deref` ಮತ್ತು `DerefMut` ಅನುಸರಿಸುತ್ತದೆ, ನಿಷ್ಕ್ರಿಯಗೊಂಡಾಗ ಲಾಕ್ ಅನ್ನು ಕಾತಿನ ಮುಖ್ಯಸ್ಥನಿಗೆ ಒಪ್ಪಿಸುತ್ತದೆ. `Mutex` ಇದರೊಂದಿಗೆ `Default`, `From<T>` ಮತ್ತು `Debug` ಅನುಸರಿಸುತ್ತದೆ.

### ಪಠನ-ಲಿಖನ ಲಾಕ್

`RwLock<T>` — `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` ಮತ್ತು `into_inner` ಒದಗಿಸುತ್ತದೆ. `RwLockReadFut` ಮತ್ತು `RwLockWriteFut` ಒಂದೊಂದಕ್ಕೆ `RwLockReadGuard` ಮತ್ತು `RwLockWriteGuard` ಉತ್ಪಾದಿಸುತ್ತವೆ. ಕಾತು ಖಾಲಿಯಲ್ಲದಿದ್ದಾಗ ಹೊಸ ಪಠಕರು ಮುಂದೆ ಬರುವುದಿಲ್ಲ; ಲಿಖನ ಲಾಕ್ ಬಿಡುಗಡೆ ಮಾಡಿದಾಗ ಕಾತಿನ ಮುಖ್ಯಸ್ಥ ಸರಣಿಯ ಪಠಕರನ್ನು ಒಮ್ಮೆಗೆ ಪರಿಹರಿಸಲಾಗುತ್ತದೆ.

### ಸೆಮಾಫೋರ್

`Semaphore::new` ಸೆಮಾಫೋರ್‌ರನ್ನು ಸೃಷ್ಟಿಸುತ್ತದೆ; ಪೆರ್ಮಿಟ್ ಗರಿಷ್ಠ ಮಿತಿ `MAX_PERMIT`. `acquire(n)` — `AcquireFut` ಮರಳುತ್ತದೆ; ಕಾಯುವವರು FIFO ಆಗಿ ಪಡೆಯುತ್ತಾರೆ. `try_acquire(n)` — ತಕ್ಷಣ `SemaphorePermit` ಅಥವಾ `TryAcquireError` ಮರಳುತ್ತದೆ. `add_permit`, `forget_permit`, `available_permit`, `is_closed` ಮತ್ತು `close` ಪೆರ್ಮಿಟ್ ಸಂಖ್ಯೆ ಮತ್ತು ಮುಚ್ಚುವ ಸ್ಥಿತಿಯನ್ನು ನಿರ್ವಹಿಸುತ್ತವೆ. `SemaphorePermit` — `cnt`, `forget`, `split` ಮತ್ತು `merge` ಒದಗಿಸುತ್ತದೆ; ನಿಷ್ಕ್ರಿಯಗೊಂಡಾಗ ಪೆರ್ಮಿಟ್ ಸ್ವಯಂಪರಿಣಾಮವಾಗಿ ಹಿಂತಿರುಗುತ್ತದೆ.

### ಅಧಿಸೂಚನೆ

`Notify` — `new`, `notified`, `notify_one` ಮತ್ತು `notify_waiter_li` ಒದಗಿಸುತ್ತದೆ. `notify_one` ಕಾತಿನ ಮುಖ್ಯಸ್ಥನನ್ನು ಎಚ್ಚರಿಸುತ್ತದೆ; ಕಾಯುವವನಿಲ್ಲದಿದ್ದರೆ ಮುಂದಿನ ಪೆರ್ಮಿಟ್ ಸಂಗ್ರಹಿಸುತ್ತದೆ. `notify_waiter_li` ಕರೆ ಮಾಡುವಾಗಲೇ ಕಾತಿನಲ್ಲಿರುವ ಎಲ್ಲಾ ಕಾಯುವವರಿಗೆ ಪ್ರಸಾರ-ಎಚ್ಚರಿಕೆ ನೀಡುತ್ತದೆ. `Notified` — `Future<Output = ()>` ಅನುಸರಿಸುತ್ತದೆ; `enable` ಎಚ್ಚರಿಸುವವನಿಲ್ಲದೆ ಮೊದಲೇ ದಾಖಲಿಸಿಕೊಳ್ಳಬಹುದು.

### ಏಕ-ಮೌಲ್ಯ ಚಾನೆಲ್

`oneshot::channel::<T>()` — `(Sender<T>, Receiver<T>)` ಮರಳುತ್ತದೆ. `Sender::send` ತನ್ನನ್ನೇ ಕಳೆದು ಏಕ-ಮೌಲ್ಯವನ್ನು ಬರೆಯುತ್ತದೆ; `is_closed` ಮತ್ತು `closed` ಸ್ವೀಕರಕ ಬಂದ್ ಆದದನ್ನು ಕೇಳುತ್ತದೆ ಅಥವಾ ಕಾಯುತ್ತದೆ. `Receiver` ಸ್ವಯಂ `Future<Output = Result<T, RecvError>>`; `try_recv` ಮತ್ತು `close` ಸಮನ್ವಯ ಪಥವನ್ನು ರಚಿಸುತ್ತವೆ.

### ಬಹು-ಉತ್ಪಾದಕ ಏಕ-ಸೇವಕ ಚಾನೆಲ್

`mpsc::channel::<T>(cap)` — ಕ್ಲೋನ್ ಮಾಡಬಹುದಾದ `Sender<T>` ಮತ್ತು ಏಕ-`Receiver<T>` ಮರಳುತ್ತದೆ; `cap` ಶೂನ್ಯಕ್ಕಿಂತ ದೊಡ್ಡದಾಗಿರಬೇಕು.

`Sender` — `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` ಮತ್ತು `max_capacity` ಒದಗಿಸುತ್ತದೆ. ಬ್ಯುಫರ್ ಮೊದಲ ಸಂದೇಶ ಕಳುಹಿಸಿದಾಗ ಮಾತ್ರ ಅಲೋಕೇಟ್ ಆಗುತ್ತದೆ; ಬೇಕಾದಂತೆ `cap` ಗೆ ವಿಸ್ತರಿಸುತ್ತದೆ. ಸ್ಲಾಟ್ ತೀರಿಕೊಂಡಾಗ `send` — `SendFut` ಮರಳಿ ಉತ್ಪಾದಕನನ್ನು FIFO ಕ್ರಮದಲ್ಲಿ ಸ್ಥಗಿತಗೊಳಿಸುತ್ತದೆ.

`Receiver` — `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` ಮತ್ತು `max_capacity` ಒದಗಿಸುತ್ತದೆ. `recv_many(out, limit)` ಒಮ್ಮೆಗೆ ಗರಿಷ್ಠ `limit` ಮೌಲ್ಯಗಳನ್ನು ಕಳುಹಿಸಿ ಸಂಖ್ಯೆಯನ್ನು ಮರಳುತ್ತದೆ; `0` ಮರಿಯುವುದು ಎಂದರೆ ಚಾನೆಲ್ ಮುಚ್ಚಿಸಿ ಖಾಲಿಯಾಗಿದೆ ಅಥವಾ `limit` ಸ್ವಯಂ ಶೂನ್ಯ. `close` ಹೊಸ ಮೌಲ್ಯಗಳನ್ನು ಸ್ವೀಕರಿಸುವುದನ್ನು ನಿಲ್ಲಿಸಿ, ಬ್ಲಾಕ್ ಆಗಿದ್ದ ಉತ್ಪಾದಕರನ್ನು `SendError` ಯಿಂದ ಎಚ್ಚರಿಸುತ್ತದೆ.

### ದೋಷಗಳು

`TryLockError::WouldBlock` — ನಾನ್-ಬ್ಲಾಕ್ ಲಾಕ್ ವಿಫಲವಾದದ್ದನ್ನು ಸೂಚಿಸುತ್ತದೆ. `TryAcquireError` — `Closed` ಮತ್ತು `NoPermit` ವೇರ್ಬಿಸುತ್ತದೆ; `ClosedError` ಸೆಮಾಫೋರ್ ಮುಚ್ಚಲ್ಪಟ್ಟಿದ್ದನ್ನು ಸೂಚಿಸುತ್ತದೆ. `TryRecvError` — `Empty` ಮತ್ತು `Closed` ವೇರ್ಬಿಸುತ್ತದೆ; `RecvError` ಏಕ-ಮೌಲ್ಯ ಚಾನೆಲ್ ಮುಚ್ಚಲ್ಪಟ್ಟಿದ್ದನ್ನು ಸೂಚಿಸುತ್ತದೆ. `SendError<T>` ಮತ್ತು `TrySendError<T>` ಕಳುಹಿಸಲು ಆಗದ ಮೌಲ್ಯವನ್ನು ಕಾಪಾಡಿಕೊಳ್ಳುತ್ತವೆ; ತ್ರುತೀಯವು `Full` ಮತ್ತು `Closed` ವೇರ್ಬಿಸಿ, `into_inner` ಒದಗಿಸುತ್ತದೆ.
