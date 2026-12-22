[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio sine enkjernesynkronisingsprimitivar, som dekkjer sperringslås, les-skriv-lås, semaførarar, varslar og to typar kanal.

Kjøraren gir kvar operativsystemtråd ein eigen utføyrarkjerne, primitivane delast aldri tvers over trådar, og all tilstand handterast av vanlege cellear – den varma veggen har ingen atomare instruksjonar. Ventarane i sperringslås, les-skriv-lås, semaførarar, varslar og fleirprodusent-kanal plasserer noder på kallar sine stakk og heng dei i intrusivt lenkeliste; suspendering, oppvaking og avbryting allokerer ikkje minne. Enkelverdi-kanalen allokerer berre éin `Rc` for ein delt tilstand. Ved frigjering av ressursar overrekast eigeikskapen direkte til det føreste i køa – utan thundering herd og utan tapte oppvakingar.

## Designpunkt

- Avbrytingsikkerheit: Når `select` eller tidsavklipp forkastar ein ventande Future, blir noden nøyaktig fjernad frå lenkea. Ein ventar som allereie har eigeikskapen gjev attende ressursen og held fram med å vekje dei neste ventarane.
- Skrivar-først: Når køen i les-skriv-låsen ikkje er tom, skal ikkje nye lesarar skote fram, for å unngå at ein kontinuerleg lesarstrøm svelt skrivaren.
- Delt fylling: Ein frigjering av semaføraren kan først dekkje ein del av førespørsla frå det føreste ventande, medan de attvarande tillatingane vert liggande til neste runde – noko rekkefølgje eller tillatingar går ikkje tapt.
- Deila buffring: Fleirprodusent-einkonsument-kanalen allokerast først ved første sending, vaks til den berørte kapasiteten og trekkjer seg attende automatisk etter langvarig låg bruk.

## Filstuktur

| Fil                     | Innhald                                                   |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Pakkeoversikt, opne eksportar og delte vent-noder.        |
| `src/error.rs`          | Feiletypar for låsesetting, tillatingar og kanal.         |
| `src/mutex.rs`          | Sperringslås, sperringsvakter og vent-Future.             |
| `src/rwlock.rs`         | Les-skriv-lås, lesvakter, skrivevakter og to vent-Future. |
| `src/sem.rs`            | Tellesemaførar, tillatingsleie og vent-Future.            |
| `src/notify.rs`         | Enkel- og direkte-sende varsling.                         |
| `src/oneshot.rs`        | Enkelverdi-kanal.                                         |
| `src/mpsc.rs`           | Avgrensa fleirprodusent-einkonsument-kanal.               |
| `examples/sync_core.rs` | Demonstrasjon av alle seks primitive i ein enkjerneramme. |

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

Demonstrasjonen køyrast på ein deterministisk enkjerneramme med utskrift `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Grensesnitt

### Sperringslås

`Mutex<T>` tilbyr `new`, `try_lock`, `lock`, `is_locked`, `get_mut` og `into_inner`. `lock` gjev att `MutexLockFut`; ventarane køyrast i FIFO-rekkefølgje. `MutexGuard` implementerer `Deref` og `DerefMut` og gjev låsen til det føreste i køa ved destruksjon. `Mutex` implementerer elles `Default`, `From<T>` og `Debug`.

### Les-skriv-lås

`RwLock<T>` tilbyr `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` og `into_inner`. `RwLockReadFut` og `RwLockWriteFut` gjev hhandsom `RwLockReadGuard` og `RwLockWriteGuard`. Når køen ikkje er tom, skal ikkje nye lesarar skote fram; ved frigjering av skrivelåsen slippast ei rekkje lesarar frå køa i éin operasjon.

### Semaførar

`Semaphore::new` lagar ein semaførar med maksimalt `MAX_PERMIT` tillatingar. `acquire(n)` gjev att `AcquireFut`; ventarane får tilgang i FIFO-rekkefølgje. `try_acquire(n)` gjev umiddelbart `SemaphorePermit` eller `TryAcquireError` att. `add_permit`, `forget_permit`, `available_permit`, `is_closed` og `close` handterer talet på tillatingar og lukke-status. `SemaphorePermit` tilbyr `cnt`, `forget`, `split` og `merge`; ved destruksjon gjevast tillatinga automatisk att.

### Varsling

`Notify` tilbyr `new`, `notified`, `notify_one` og `notify_waiter_li`. `notify_one` vekjer det føreste ventande og lagrar éin tillatting til neste gong om ingen ventar. `notify_waiter_li` sendar ut ein direkte-sende varsling til alle ventarane som allereie er køyrde ved kallet. `Notified` implementerer `Future<Output = ()>`; `enable` kan registrerast i forvegen utan å gje opp ein vekkar.

### Enkelverdi-kanal

`oneshot::channel::<T>()` gjev att `(Sender<T>, Receiver<T>)`. `Sender::send` forbrukar seg sjølv og skriv inn den einskilde verdien; `is_closed` og `closed` spurar på eller ventar på at mottakersida er lukka. `Receiver` er sjølv ein `Future<Output = Result<T, RecvError>>`; `try_recv` og `close` utgjer den synkrona vegen.

### Fleirprodusent-einkonsument-kanal

`mpsc::channel::<T>(cap)` gjev att ein kopierbar `Sender<T>` og ein éinaste `Receiver<T>`; `cap` må vere større enn null.

`Sender` tilbyr `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` og `max_capacity`. Pufferommet allokerast først ved første sending og vaks etter behov til `cap`; når plassane er brukt opp, gjev `send` att `SendFut` og set senderen i vent i FIFO-rekkefølgje.

`Receiver` tilbyr `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` og `max_capacity`. `recv_many(out, limit)` flyttar inntil `limit` verdiar i éin operasjon og gjev att talet; `0` betyr at kanalen er lukka og tømtd, eller at sjølv `limit` er null. `close` stoppar mottak av nye verdiar og vekjer dei blokkerte sendarane med `SendError`.

### Feil

`TryLockError::WouldBlock` markerer at ikkje-blokkerande låsesetting feilsløkt. `TryAcquireError` skil mellom `Closed` og `NoPermit`; `ClosedError` markerer at semaføraren er lukka. `TryRecvError` skil mellom `Empty` og `Closed`; `RecvError` markerer at enkelverdi-kanalen er lukka. `SendError<T>` og `TrySendError<T>` held att verdien som ikkje vart sendt; sistnemnde skil mellom `Full` og `Closed` og tilbyr `into_inner`.
