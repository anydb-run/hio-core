[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

De single-core-synchronisatieprimitieven van hio omvatten mutex, read-write lock, semafoor, notificatie en twee soorten kanalen.

Tijdens de uitvoering heeft elke OS-thread exclusief de beschikking over één uitvoeringskern; de primitieven worden nooit tussen threads gedeeld, dus alle toestand wordt door gewone cellen gedragen en de hot path bevat geen atomaire instructies. Wachtenden van de mutex, rwlock, semafoor, notificatie en multi-producerkanalen plaatsen hun knooppunten op de stack van de aanroeper en koppelen ze in een intrusieve gekoppelde lijst; opschorten, wekken en annuleren alloceren geen geheugen. Het oneshot-kanaal alloceert slechts één `Rc` voor één gedeelde toestand. Bij het vrijgeven van resources wordt het eigendom direct aan de kop van de wachtrij overgedragen, zonder thundering-herd-effect en zonder een wake-up te verliezen.

## Ontwerppunten

- Annuleringsveiligheid: wanneer `select` of een timeout een wachtende Future weggooit, wordt deze exact uit de gekoppelde lijst verwijderd; een wachtende die het eigendom al heeft verkregen, geeft de resource terug en wekt vervolgens de volgende wachtenden.
- Schrijversvoorkeur: zodra de wachtrij van de read-write lock niet leeg is, kunnen nieuwe lezers niet meer voordringen, zodat een aanhoudende stroom lezers schrijvers niet uithongert.
- Gedeeltelijke vervulling: één vrijgave van de semafoor kan eerst een deel van de aanvraag van de wachtende aan de kop vervullen; de resterende permits blijven voor de volgende ronde, en zowel de volgorde als de permits gaan niet verloren.
- Lazy buffer: het multi-producer-/single-consumer-kanaal wordt pas bij de eerste verzending toegewezen, groeit tot de gevraagde capaciteit en krimpt automatisch na langdurig laag gebruik.

## Bestandsindeling

| Bestand                 | Inhoud                                                                     |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | crate-overzicht, openbare exports en gedeelde wachtnodes.                  |
| `src/error.rs`          | Fouttypen voor vergrendelen, permits en kanalen.                           |
| `src/mutex.rs`          | Mutex, mutex-guard en wacht-Future.                                        |
| `src/rwlock.rs`         | RwLock, leesguard, schrijfguard en twee wacht-Futures.                     |
| `src/sem.rs`            | Telsemafoor, permit-lease en wacht-Future.                                 |
| `src/notify.rs`         | Eenmalige en broadcast-notificaties.                                       |
| `src/oneshot.rs`        | Oneshot-kanaal.                                                            |
| `src/mpsc.rs`           | Begrensd multi-producer-/single-consumer-kanaal.                           |
| `examples/sync_core.rs` | Demonstratie die alle zes primitieven in een single-core-context uitvoert. |

## Gebruik en interface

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

De demonstratie draait op een deterministische single-core en produceert als uitvoer `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interface

### Mutex

`Mutex<T>` biedt `new`, `try_lock`, `lock`, `is_locked`, `get_mut` en `into_inner`. `lock` retourneert `MutexLockFut`; wachtenden worden in FIFO-volgorde in de wachtrij geplaatst. `MutexGuard` implementeert `Deref` en `DerefMut` en geeft de lock bij destructie aan de kop van de wachtrij. `Mutex` implementeert ook `Default`, `From<T>` en `Debug`.

### RwLock

`RwLock<T>` biedt `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` en `into_inner`. `RwLockReadFut` en `RwLockWriteFut` leveren respectievelijk `RwLockReadGuard` en `RwLockWriteGuard` op. Wanneer de wachtrij niet leeg is, dringen nieuwe lezers niet meer voor; bij het vrijgeven van de schrijflock worden aaneengesloten lezers aan de kop van de wachtrij in één keer doorgelaten.

### Semafoor

`Semaphore::new` maakt een semafoor met een maximum aantal permits van `MAX_PERMIT`. `acquire(n)` retourneert `AcquireFut`; wachtenden verwerven in FIFO-volgorde. `try_acquire(n)` retourneert onmiddellijk `SemaphorePermit` of `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` en `close` beheren het aantal permits en de gesloten status. `SemaphorePermit` biedt `cnt`, `forget`, `split` en `merge` en geeft permits automatisch terug bij destructie.

### Notificatie

`Notify` biedt `new`, `notified`, `notify_one` en `notify_waiter_li`. `notify_one` wekt de wachtende aan de kop van de wachtrij; als er geen wachtenden zijn, wordt één permit opgeslagen. `notify_waiter_li` wekt met een broadcast de wachtenden die op het moment van de aanroep al in de wachtrij stonden. `Notified` implementeert `Future<Output = ()>`; `enable` maakt vooraf registreren mogelijk zonder een waker te verstrekken.

### Oneshot-kanaal

`oneshot::channel::<T>()` retourneert `(Sender<T>, Receiver<T>)`. `Sender::send` consumeert zichzelf en schrijft de enige waarde; `is_closed` en `closed` vragen de sluiting van de ontvanger op of wachten daarop. `Receiver` is zelf een `Future<Output = Result<T, RecvError>>`; `try_recv` en `close` vormen het synchrone pad.

### Multi-producer-/single-consumer-kanaal

`mpsc::channel::<T>(cap)` retourneert een kloonbare `Sender<T>` en een unieke `Receiver<T>`; `cap` moet groter dan nul zijn.

`Sender` biedt `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` en `max_capacity`. De buffer wordt pas bij de eerste verzending toegewezen en groeit indien nodig tot `cap`; wanneer de slots uitgeput zijn, retourneert `send` een `SendFut` en worden de zenders in FIFO-volgorde opgeschort.

`Receiver` biedt `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` en `max_capacity`. `recv_many(out, limit)` verplaatst in één keer ten hoogste `limit` waarden en retourneert het aantal; een retourwaarde van `0` betekent dat het kanaal is gesloten en geleegd, of dat `limit` zelf nul is. `close` stopt met het ontvangen van nieuwe waarden en wekt geblokkeerde zenders met een `SendError`.

### Fouten

`TryLockError::WouldBlock` geeft aan dat een niet-blokkerende vergrendeling is mislukt. `TryAcquireError` onderscheidt `Closed` en `NoPermit`; `ClosedError` betekent dat de semafoor is gesloten. `TryRecvError` onderscheidt `Empty` en `Closed`; `RecvError` betekent dat het oneshot-kanaal is gesloten. `SendError<T>` en `TrySendError<T>` behouden de waarde die niet kon worden verzonden; de laatste onderscheidt `Full` en `Closed` en biedt `into_inner`.
