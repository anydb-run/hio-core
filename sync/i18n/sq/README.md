[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Primitivat e sinkronizimit me një bërthamë të hio, që mbulojnë kllavën mutualiste, kllavën lexo-shkruaj, semaforat, njoftimet dhe dy lloje kanalesh.

Çdo tread i sistemit operues në runtime monopolizon një bërthamë ekzekutimi; primitive-t kurrë nuk përdoren në mes treadesh, prandaj gjithë gjendja mbahej nga qeliza të zakonshme dhe rruga e nxehtë nuk përmban instruksione atomike. Pritësit e kllavës mutualiste, kllavës lexo-shkruaj, semaforit, njoftimit dhe kanaleve me shumë prodhues vendosin nyjet në stakën e thirrësit dhe i ngrenë në listë hyrëse; pezullimi, zgjimi dhe anulimi nuk alokojnë memorie. Kanali me një vlerë alokon vetëm `Rc` për një gjendje të përbashkët. Në lirimin e burimeve, pronësia i dorëzohet direkt kokës së radhës — as nuk krijon turmë të zhurmshme, as nuk humbet zgjimi.

## Pika kyçe të dizajnit

- Siguria e anulimit: Kur `select` ose kufiri i kohës e hedh Future-in e pritjes, nyja hiqet me saktësi nga lista; pritësi që ka marrë tashmë pronësinë e kthen burimet dhe vazhdon të zgjojë pritësit e mëpashtë.
- Prioriteti i shkruesit: Sa herë që radha e kllavës lexo-shkruaj nuk është bosh, lexuesit e rinj nuk futen në mes, duke parandaluar që rrjedha e vazhdueshme e lexuesve t'i urisësojë shkruesit.
- Plotësimi i pjesshëm: Një liri e semaforit mund të plotësojë fillimisht pjesën e kërkesës së pritësit në kokë radhe; lejet e mbetura i lënë për radhën tjetër — as radha as lejet nuk humbasen.
- Bufësimi i vonuar: Kanali me shumë prodhues dhe konsumator të vetëm alokon vetëm te dërgesa e parë, rritet deri në kapacitetin e kërkuar dhe tërhiqet automatikisht pas periudhash të gjata me mbushje të ulët.

## Struktura e skedarëve

| Skedar                  | Përmbajtje                                                                        |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Përmbledhje në nivel pake, eksporte publike dhe nyja e përbashkët e pritjes.      |
| `src/error.rs`          | Llojet e gabimeve për kllavën, lejet dhe kanalet.                                 |
| `src/mutex.rs`          | Kllava mutualiste, ruajtësi mutualist dhe Future i pritjes.                       |
| `src/rwlock.rs`         | Kllava lexo-shkruaj, ruajtësi lexues, ruajtësi shkrues dhe dy Future-t e pritjes. |
| `src/sem.rs`            | Semafori numërues, qira e lejes dhe Future i pritjes.                             |
| `src/notify.rs`         | Njoftime të veqanta dhe difuzioni.                                                |
| `src/oneshot.rs`        | Kanali me një vlerë.                                                              |
| `src/mpsc.rs`           | Kanali me kufizime me shumë prodhues dhe konsumator të vetëm.                     |
| `examples/sync_core.rs` | Demonstrim që ekzekuton të gjashtë primitive-t në kontekst me një bërthamë.       |

## Përdorimi dhe ndërfaqja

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

Demonstrimi ekzekutohet në një bërthamë deterministe; dalja është `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Ndërfaqja

### Kllava mutualiste

`Mutex<T>` ofron `new`, `try_lock`, `lock`, `is_locked`, `get_mut` dhe `into_inner`. `lock` kthen `MutexLockFut`; pritësit renditen sipas FIFO. `MutexGuard` zbaton `Deref` dhe `DerefMut` dhe në shkatëllim i dorëzon kllavën kokës së radhës. `Mutex` zbaton gjithashtu `Default`, `From<T>` dhe `Debug`.

### Kllava lexo-shkruaj

`RwLock<T>` ofron `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` dhe `into_inner`. `RwLockReadFut` dhe `RwLockWriteFut` prodhojnë përkatësisht `RwLockReadGuard` dhe `RwLockWriteGuard`. Kur radha nuk është bosh, lexuesit e rinj nuk futen në mes; kur lihet kllava e shkruesit, lejon njëkohësisht lexuesit e njëpasnjëshëm në kokë radhe.

### Semafori

`Semaphore::new` krijon semaforin me kufi suprem leje `MAX_PERMIT`. `acquire(n)` kthen `AcquireFut`; pritësit i marrin lejet sipas FIFO. `try_acquire(n)` kthen menjëherë `SemaphorePermit` ose `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` dhe `close` administrojnë numrin e lejeve dhe gjendjen e mbylljes. `SemaphorePermit` ofron `cnt`, `forget`, `split` dhe `merge`; në shkatëllim lihet lejat automatikisht.

### Njoftimi

`Notify` ofron `new`, `notified`, `notify_one` dhe `notify_waiter_li`. `notify_one` zgjon pritësin në kokë radhe; nëse nuk ka pritës, ruaj një leje për radhën tjetër. `notify_waiter_li` dërgon një difuzion që zgjon pritësit e renditur gjatë thirrjes. `Notified` zbaton `Future<Output = ()>`; `enable` lejon regjistrimin paraprak pa ofruar zgjues.

### Kanali me një vlerë

`oneshot::channel::<T>()` kthen `(Sender<T>, Receiver<T>)`. `Sender::send` konsumon veten dhe shkruan vlerën e vetme; `is_closed` dhe `closed` pyesin ose presin mbylljen e anës së marrëses. `Receiver` vetë është `Future<Output = Result<T, RecvError>>`; `try_recv` dhe `close` formojnë rrugën e sinkronizuar.

### Kanali me shumë prodhues dhe konsumator të vetëm

`mpsc::channel::<T>(cap)` kthen `Sender<T>` të klonueshëm dhe `Receiver<T>` të vetëm; `cap` duhet të jetë më i madh se zero.

`Sender` ofron `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` dhe `max_capacity`. Bufëri alokohet vetëm te dërgesa e parë dhe rritet sipas nevojës deri në `cap`; kur sllotët mbarojnë, `send` kthen `SendFut` dhe e pezullon dërguesin sipas FIFO.

`Receiver` ofron `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` dhe `max_capacity`. `recv_many(out, limit)` transporton në një herë deri në `limit` vlera dhe kthen sasinë; kthimi `0` tregon se kanali u mbyll dhe u zbrihet, ose `limit` është zero. `close` ndalon marrjen e vlerave të reja dhe zgjon dërguesit e bllokuar me `SendError`.

### Gabimet

`TryLockError::WouldBlock` tregon dështimin e kllavës jo-blokuese. `TryAcquireError` dallon `Closed` nga `NoPermit`; `ClosedError` tregon se semafori u mbyll. `TryRecvError` dallon `Empty` nga `Closed`; `RecvError` tregon se kanali me një vlerë u mbyll. `SendError<T>` dhe `TrySendError<T>` rruajnë vlerën e padërguar; e fundmi dallon `Full` nga `Closed` dhe ofron `into_inner`.
