[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Mga single-core na synchronization primitive ng hio, na saklaw ang mutex, read-write lock, semaphore, notification, at dalawang uri ng channel.

Sa runtime, bawat OS thread ay may dedikadong execution core; ang mga primitive ay hindi kailanman pinagkakalooban sa pagitan ng mga thread, kaya ang buong estado ay dala ng ordinaryong cell at walang atomic instruction sa hot path. Ang mga waiter ng mutex, read-write lock, semaphore, notification, at multi-producer channel ay naglalagay ng node sa stack ng tawag at inii-inject sa intrusive linked list; walang memory allocation sa suspend, wake, at cancel. Ang single-value channel ay nag-a-allocate lamang ng isang `Rc` para sa isang shared state. Sa paglabas ng resource, direktang ipinapasa ang ownership sa unahan ng queue — walang thundering herd, walang nawawalang pagwawakasin.

## Mga Pangunahing Disenyo

- Kaligtasan sa cancel: Kapag tinatanggal ng `select` o timeout ang naghihinting Future, eksaktong binubura ang link; ang nakuhanang may-ari ay ibinabalik ang resource at patuloy na nagwawakasin ang mga sumunod na waiter.
- Prioridad ng manunulat: Kapag hindi walang laman ang queue ng read-write lock, ang bagong mambabasa ay hindi na maglilipad sa unahan, upang maiwasang ma-starve ang manunulat ng patuloy na daloy ng mambabasa.
- Bahagyang pagsasaglap: Ang isang release ng semaphore ay maaaring muna pong matugunan ang bahaging kahilingan ng unahan ng queue, at ang natirang permit ay ibinibigay sa susunod na round; hindi nawawala ang pagkakasunod-sunod ni ang permit.
- Delayed buffering: Ang multi-producer single-consumer channel ay pinagagagustuhan ang allocation sa unang pagpapadala lamang, naglilinga hanggang sa hinagalingang capacity, at awtomatikong lumiliit pagkatapos ng matagal na mababang paggamit.

## Disenyo ng mga File

| File                    | Nilalaman                                                          |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Pagsusuri ng pakete, pampublikong export, at shared na wait node.  |
| `src/error.rs`          | Mga error type sa locking, permits, at channels.                   |
| `src/mutex.rs`          | Mutex, mutex guard, at wait Future.                                |
| `src/rwlock.rs`         | Read-write lock, read guard, write guard, at dalawang wait Future. |
| `src/sem.rs`            | Counting semaphore, permit lease, at wait Future.                  |
| `src/notify.rs`         | Single at broadcast notification.                                  |
| `src/oneshot.rs`        | Single-value channel.                                              |
| `src/mpsc.rs`           | Bounded na multi-producer single-consumer channel.                 |
| `examples/sync_core.rs` | Demo ng lahat ng anim na primitive sa single-core context.         |

## Paggamit at Interface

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

Ang demo ay tumatawag sa deterministic single-core; ang output ay `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interface

### Mutex

`Mutex<T>` ay nag-aalok ng `new`, `try_lock`, `lock`, `is_locked`, `get_mut`, at `into_inner`. Ang `lock` ay nagbabalik ng `MutexLockFut`; ang mga waiter ay nakasunod ng FIFO. Ang `MutexGuard` ay sumasailalim sa `Deref` at `DerefMut`, at sa destructor ay ipinapasa ang lock sa unahan ng queue. Ang `Mutex` ay sumasailalim din sa `Default`, `From<T>`, at `Debug`.

### Read-Write Lock

`RwLock<T>` ay nag-aalok ng `new`, `try_read`, `try_write`, `read`, `write`, `get_mut`, at `into_inner`. Ang `RwLockReadFut` at `RwLockWriteFut` ay nagpapakita ng `RwLockReadGuard` at `RwLockWriteGuard` sa pagkakabuo. Kapag hindi walang laman ang queue, ang bagong mambabasa ay hindi na maglilipad sa unahan; sa paglabas ng write lock, isang beses ilalabas ang mga mambabasa na nasa unahan ng queue.

### Semaphore

`Semaphore::new` ay lumilikha ng semaphore; ang limit ng permits ay `MAX_PERMIT`. Ang `acquire(n)` ay nagbabalik ng `AcquireFut`; ang mga waiter ay nakasunod ng FIFO. Ang `try_acquire(n)` ay agad na nagbabalik ng `SemaphorePermit` o `TryAcquireError`. Ang `add_permit`, `forget_permit`, `available_permit`, `is_closed`, at `close` ay pamamahala sa bilang ng permits at estado ng pagse-close. Ang `SemaphorePermit` ay nag-aalok ng `cnt`, `forget`, `split`, at `merge`; sa destructor ay awtomatikong ibinabalik ang permit.

### Notification

`Notify` ay nag-aalok ng `new`, `notified`, `notify_one`, at `notify_waiter_li`. Ang `notify_one` ay nagwawakasin ng unahan ng queue; kung walang waiter, iniaalkot ang susunod na permit. Ang `notify_waiter_li` ay nagb-broadcast ng pagwawakasin sa mga waiter na nakapila na sa panahon ng tawag. Ang `Notified` ay sumasailalim sa `Future<Output = ()>`; ang `enable` ay maaaring mag-rehistro nang maaga nang walang pager.

### Single-Value Channel

`oneshot::channel::<T>()` ay nagbabalik ng `(Sender<T>, Receiver<T>)`. Ang `Sender::send` ay nagkonsumo ng sarili at naglalaman ng isang value; ang `is_closed` at `closed` ay nagtatanong o naghihintay sa pagse-close ng receiver. Ang `Receiver` ay `Future<Output = Result<T, RecvError>>`, at ang `try_recv` at `close` ay bumubuo ng synchronous path.

### Multi-Producer Single-Consumer Channel

`mpsc::channel::<T>(cap)` ay nagbabalik ng cloneable na `Sender<T>` at isang `Receiver<T>`; dapat ang `cap` ay higit sa zero.

Ang `Sender` ay nag-aalok ng `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity`, at `max_capacity`. Ang buffer ay pinagagagustuhan ang allocation sa unang pagpapadala lamang, naglilinga ayon sa pangangailangan hanggang sa `cap`; kapag naubos ang slots, ang `send` ay nagbabalik ng `SendFut` at nag-suspend sa sender ayon sa FIFO.

Ang `Receiver` ay nag-aalok ng `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity`, at `max_capacity`. Ang `recv_many(out, limit)` ay isang beses na nagpapaalam ng hanggang sa `limit` na values at nagbabalik ng bilang; ang `0` ay nangangahulugang nakasara ang channel at walang laman na, o ang `limit` ay zero. Ang `close` ay humihinto sa pagtanggap ng bagong values, at nagwawakasin ng mga naka-block na senders gamit ang `SendError`.

### Mga Error

Ang `TryLockError::WouldBlock` ay nangangahulugang nabigo ang non-blocking na pag-lock. Ang `TryAcquireError` ay naiiiba ang `Closed` at `NoPermit`; ang `ClosedError` ay nangangahulugang nakasara na ang semaphore. Ang `TryRecvError` ay naiiiba ang `Empty` at `Closed`; ang `RecvError` ay nangangahulugang nakasara na ang single-value channel. Ang `SendError<T>` at `TrySendError<T>` ay pinapanatili ang value na hindi nai-padala; ang huli ay naiiiba ang `Full` at `Closed`, at nag-aalok ng `into_inner`.
