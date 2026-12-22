[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio sin enkeltkjernesykroniseringsprimitiver, som dekker mutex, lese/skrivelåser, semaforer, varsler og to typer kanaler.

Ved kjøringen eier hvert operativsystemtråd eksklusivt én utføringskjerne, og primitive deles aldri mellom tråder, slik at all tilstand bæres av vanlige celler og hete stier inneholder ingen atomare instruksjoner. Ventere for mutex, lese/skrivelåser, semaforer, varsler og flerprodusentkanaler plasserer noder på kallerens stakk og henger dem i intrusivt lenkede lister; suspendering, vekking og avlysning allokerer ikke minne. Enkelverdikanaler allokerer kun én `Rc` for delt tilstand. Ved frigjøring av ressurser overføres eierskapet direkte til første i køen – verken thunderherd eller mistet vekking.

## Designmessige nøkkelpunkter

- Avlysningsikker: Når `select` eller timeout forkaster en ventende Future, rikes noden nøyaktig ut av listen; ventere som allerede har fått eierskapet gir tilbake ressursen og fortsetter å vekke de påfølgende ventere.
- Skriveforrang: Når køen for lese/skrivelåsen er ikke-tom, får nye lesere ikke lenger snuppe plassen, slik at en kontinuerlig leserstrøm ikke sultener skriveren.
- Delvis fylling: En frigjøring fra en semafor kan først dekke en del av den første ventens krav i køen, mens gjenværende tillatelser reserveres for neste runde – verken rekkefølge eller tillatelser forsvinner.
- Forsinket buffring: Flerprodusent–enkelkonsumentkanaler allokeres først ved første sending, vokser til den forespurte kapasiteten og krymper automatisk etter langvarig lav utnyttelse.

## Filopplegg

| Fil                     | Innhold                                                                 |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Pakkenivå-oversikt, offentlige eksporter og delte ventenoder.           |
| `src/error.rs`          | Feiltyper for låsing, tillatelser og kanaler.                           |
| `src/mutex.rs`          | Mutex, mutexvakt og ventende Future.                                    |
| `src/rwlock.rs`         | Lese/skrivelås, lesevakt, skrivesvakt og to ventende Futures.           |
| `src/sem.rs`            | Tallsemafor, tillatelsesleie og ventende Future.                        |
| `src/notify.rs`         | Enkelt- og broadcastvarsling.                                           |
| `src/oneshot.rs`        | Enkelverdikanal.                                                        |
| `src/mpsc.rs`           | Begrenset flerprodusent–enkelkonsumentkanal.                            |
| `examples/sync_core.rs` | Demonstrasjon som kjører alle seks primitive i en enkeltkjernekontekst. |

## Bruk og grensesnitt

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

Demonstrasjonen kjøres på en deterministisk enkeltkjerne, og utdataet er `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Grensesnitt

### Mutex

`Mutex<T>` tilbyr `new`, `try_lock`, `lock`, `is_locked`, `get_mut` og `into_inner`. `lock` returnerer `MutexLockFut`, og ventere stilles i FIFO-kø; `MutexGuard` implementerer `Deref` og `DerefMut` og gir låsen til første i køen ved dekonstruksjon. `Mutex` implementerer også `Default`, `From<T>` og `Debug`.

### Lese/skrivelås

`RwLock<T>` tilbyr `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` og `into_inner`. `RwLockReadFut` og `RwLockWriteFut` produserer henholdsvis `RwLockReadGuard` og `RwLockWriteGuard`. Når køen er ikke-tom får nye lesere ikke snuppe plassen, og ved frigjøring av skrivelåsen slippes de samtidige lesere foran i køen.

### Semafor

`Semaphore::new` oppretter en semafor med tillatelsesgrense på `MAX_PERMIT`. `acquire(n)` returnerer `AcquireFut`, og ventere henter i FIFO-rekkefølge; `try_acquire(n)` returner umiddelbart en `SemaphorePermit` eller en `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` og `close` styrer antall tillatelser og lukketilstand. `SemaphorePermit` tilbyr `cnt`, `forget`, `split` og `merge`, og returnerer tillatelser automatisk ved dekonstruksjon.

### Varsling

`Notify` tilbyr `new`, `notified`, `notify_one` og `notify_waiter_li`. `notify_one` vekker den første venteren i køen; hvis ingen venter, lagres ett forbruk til neste gang. `notify_waiter_li` sender et broadcastvarsling til alle ventere som var i køen ved kallet. `Notified` implementerer `Future<Output = ()>`, og `enable` kan forhåndsregistreres uten å levere en vekker.

### Enkelverdikanal

`oneshot::channel::<T>()` returnerer `(Sender<T>, Receiver<T>)`. `Sender::send` forbruker seg selv og skriver den eneste verdien; `is_closed` og `closed` forespør eller venter på at mottakeren lukker. `Receiver` er selv en `Future<Output = Result<T, RecvError>>`, og `try_recv` og `close` utgjør den synkrone veien.

### Flerprodusent–enkelkonsumentkanal

`mpsc::channel::<T>(cap)` returnerer en klonbar `Sender<T>` og en unik `Receiver<T>`; `cap` må være større enn null.

`Sender` tilbyr `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` og `max_capacity`. Bufferen allokeres først ved første sending og vokser etter behov opp til `cap`; når plasser er uttømt, returnerer `send` en `SendFut` som suspenderer senderen i FIFO.

`Receiver` tilbyr `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` og `max_capacity`. `recv_many(out, limit)` flytter opp til `limit` verdier om gangen og returnerer antallet; retur av `0` betyr at kanalen er lukket og tom, eller at `limit` selv er null. `close` stopper mottak av nye verdier og vekker blokkerte sendere med `SendError`.

### Feil

`TryLockError::WouldBlock` betyr at ikke-blokkerende låsing feilet. `TryAcquireError` skiller mellom `Closed` og `NoPermit`; `ClosedError` betyr at semaforen er lukket. `TryRecvError` skiller mellom `Empty` og `Closed`; `RecvError` betyr at enkelverdikanalen er lukket. `SendError<T>` og `TrySendError<T>` beholder den ikke sendte verdien; sistnevnte skiller mellom `Full` og `Closed` og tilbyr `into_inner`.
