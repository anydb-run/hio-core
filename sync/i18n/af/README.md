[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio se enkelkern-sinkronisasieprimitiewe, wat meksluitings, lees/skryf-sluitings, semafore, kennisgewings en twee tipes kanale dek.

By die tydraam word elke bedryfstelseldraad aan een uitvoeringskern toegewys; primitiewe word nooit oor draade gedeel nie, dus dra gewone selle al die toestand, en die hotpad bevat geen atoominstruksies nie. Die wagters vir meksluitings, lees/skryf-sluitings, semafore, kennisgewings en meerproduisentkanaale plaas knoepassies op die roeper se stapel en hêk hulle in in intrusielyse; suspensie, wekker en kansellering alloceer geen geheue nie. Die enkeldraagganaal alloceer slegs een gedeelde toestand met `Rc`. By die vrylating van bronne word eienaarskap direk aan die kop van die ry oorgedra – nog 'n swerm-efek, nog 'n verlore wekker.

## Ontwerp-kenmerke

- Kanselleringveiligheid: `select` of tyduitloop wat 'n waggende Future weggooi, ontkoppel presies uit die lys; 'n wagter wat eienaarskap al gekry het, gee die bronne terug en gaan voort om opvolgende wagters te wek.
- Skrywergesondheid: Sodra die lees/skryf-sluiterk ry nie-leeg is, spring nuwe lesers nie in nie, om te vermy dat 'n aanhoudende stroom lesers skrywers uitsoor.
- Deeltwis vulling: 'n semaforvrylating kan eers 'n deel van die kop-wagter se versoek voldoen; die oorblywende permissies word vir die volgende rondte gelaat – volgorde en permissies word nooit verloor nie.
- Vertroude buft: Die meerproduent-enkeldraaierskanaal word eers by die eerste stuur toegewys, groei tot die versoekte kapasiteit, en trek outomaties saam na 'n lang tyd van laag benutting.

## Lês-inhoud

| Lês                     | Inhoud                                                            |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Pakkiet-opsomming, openbare eksport en gedeelde wagknoop.         |
| `src/error.rs`          | Fouttipes vir sluiting, permissies en kanale.                     |
| `src/mutex.rs`          | Meksluiting, mekskerm en wag-Future.                              |
| `src/rwlock.rs`         | Lees/skryf-sluiting, leeswagter, skryfwagter en twee wag-Futures. |
| `src/sem.rs`            | Telsendsemafor, permissieleasing en wag-Future.                   |
| `src/notify.rs`         | Enkele- en breedkasting-kennisgewing.                             |
| `src/oneshot.rs`        | Enkeldraagganaal.                                                 |
| `src/mpsc.rs`           | Begrenste meerproduent-enkeldraaierskanaal.                       |
| `examples/sync_core.rs` | Demonstrasie wat al ses primitiewe in 'n enkelkernkonteks loop.   |

## Gebruik en koppelvlak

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

Die demonstrasie loop op 'n deterministiese enkelkern; die uitset is `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Koppelvlak

### Meksluiting

`Mutex<T>` bied `new`, `try_lock`, `lock`, `is_locked`, `get_mut` en `into_inner`. `lock` terugkeer `MutexLockFut`; wagters staan in FIFO-ordening in ry. `MutexGuard` implementeer `Deref` en `DerefMut` en gee die slot by ontmanteling aan die kop van die ry. `Mutex` implementeer ook `Default`, `From<T>` en `Debug`.

### Lees/skryf-sluiting

`RwLock<T>` bied `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` en `into_inner`. `RwLockReadFut` en `RwLockWriteFut` lewer onderskeidelik `RwLockReadGuard` en `RwLockWriteGuard`. Wanneer die ry nie-leeg is, spring nuwe lesers nie in nie; by die vrylating van die skryfslot word 'n aaneenlopende groep lesers aan die kop in een slag toegelaat.

### Semafor

`Semaphore::new` skep 'n semafor met 'n permissiebo-pek van `MAX_PERMIT`. `acquire(n)` terugkeer `AcquireFut`; wagters verkry in FIFO-ordening. `try_acquire(n)` terugkeer onmiddellik `SemaphorePermit` of `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` en `close` bestuur permissietaal en geslote status. `SemaphorePermit` bied `cnt`, `forget`, `split` en `merge`; permissies word outomaties by ontmanteling teruggedra.

### Kennisgewing

`Notify` bied `new`, `notified`, `notify_one` en `notify_waiter_li`. `notify_one` wek die kop-wagter; sonder wagters word een toekomspermissie opgespaar. `notify_waiter_li` stuur 'n breedkasting na al die wagters wat by die oproep reeds in die ry is. `Notified` implementeer `Future<Output = ()>`; `enable` kan sonder 'n wekker vooraf registreer.

### Enkeldraagganaal

`oneshot::channel::<T>()` terugkeer `(Sender<T>, Receiver<T>)`. `Sender::send` verbruik homself en skryf die enigste waarde; `is_closed` en `closed` query of wag vir die ontvanger se sluiting. `Receiver` is self 'n `Future<Output = Result<T, RecvError>>`; `try_recv` en `close` vorm die sinkroniseringspad.

### Meerproduent-enkeldraaierskanaal

`mpsc::channel::<T>(cap)` terugkeer 'n kloonbare `Sender<T>` en 'n unieke `Receiver<T>`; `cap` moet groter as nul wees.

`Sender` bied `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` en `max_capacity`. Die buft word eers by die eerste stuur toegewys en groei op versoek tot `cap`; wanneer plekke uitgeput is, terugkeer `send` `SendFut` en suspendeer die stuurders in FIFO-ordening.

`Receiver` bied `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` en `max_capacity`. `recv_many(out, limit)` beweeg tot `limit` waardes in een slag en terugkeer die aantal; 'n terugkeerwaarde van `0` beteken die kanaal is gesluit en ontdra, of `limit` self is nul. `close` stop die ontvangs van nuwe waardes en wek geblokeerde stuurders met `SendError`.

### Foute

`TryLockError::WouldBlock` beteken nie-blokkerende sluiting het misluk. `TryAcquireError` onderskei `Closed` van `NoPermit`; `ClosedError` beteken die semafor is gesluit. `TryRecvError` onderskei `Empty` van `Closed`; `RecvError` beteken die enkeldraagganaal is gesluit. `SendError<T>` en `TrySendError<T>` behou die waarde wat nie gestuur kon word nie; laasgenoemde onderskei `Full` van `Closed` en bied `into_inner`.
