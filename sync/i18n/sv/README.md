[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hios enkelkärniga synkroniseringsprimitiver, med exklusivlås, läs/skriv-lås, semaforer, aviseringar och två typer av kanaler.

Varje OS-tråd i körtiden äger exklusivt en exekveringskärna och primitiverna delas aldrig mellan trådar, så all tillstånd hanteras av vanliga celler och den varma sökvägen innehåller inga atomära instruktioner. Väntare för exklusivlås, läs/skriv-lås, semaforer, aviseringar och multiproducentkanaler placerar sina noder på anroparens stack och länkar in dem i en intrusive länklist. Att sätta på vänta, väcka och avbryta allokerar inget minne; enkelvärdskanalen allokerar enbart `Rc` för ett delat tillstånd. Vid resursfrigivning överlämnas äganderätten direkt till den första i köan – varken thundering herd eller förlorade vakningar.

## Designpunkter

- Avbrottssäker: När en väntande Future discardas via `select` eller tidsgräns, hämtas länken exakt; en väntare som redan fått äganderätt lämnar tillbaka resursen och fortsätter väcka påföljande väntare.
- Skrivarprioritet: När läs/skriv-låsets kö är icke-tom, intejter nya läsare längre i kön, för att undvika att ett fortlöpande läsflöde svälter ut skrivaren.
- Partiell fyllning: En semafors frigivning kan först tillgodose den första väntarens delvis request, kvarvarande tillstånd lämnas till nästa rond – varken ordning eller tillstånd tappas.
- Försenad buffert: Multiproducentenkelkonsumentkanalen allokeras först vid första sändningen, växter till önskad kapacitet och krymper automatiskt efter långvarigt låg utnyttjande.

## Filstruktur

| Fil                     | Innehåll                                                       |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Pakets översikt, publika export och delade väntnod.            |
| `src/error.rs`          | Feltyper för lås, semafortillstånd och kanaler.                |
| `src/mutex.rs`          | Exklusivlås, exklusivlås-vakt och vänt-Future.                 |
| `src/rwlock.rs`         | Läs/skriv-lås, läsvakt, skrivvakt och två vänt-Futures.        |
| `src/sem.rs`            | Räkningssemafor, semafortillståndsläsa och vänt-Future.        |
| `src/notify.rs`         | Enskild och brett avisering.                                   |
| `src/oneshot.rs`        | Enkelvärdekanal.                                               |
| `src/mpsc.rs`           | Begränsad multiproducent-enkelkonsument-kanal.                 |
| `examples/sync_core.rs` | Demonstration av alla sex primitiver i en enkelkärnig kontext. |

## Användning och gränssnitt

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

Demonstrationen körs på en deterministisk enkelkärna, med utmatningen `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Gränssnitt

### Exklusivlås

`Mutex<T>` tillhandahåller `new`, `try_lock`, `lock`, `is_locked`, `get_mut` och `into_inner`. `lock` returnerar `MutexLockFut`, väntare ställer sig i FIFO-kö; `MutexGuard` implementerar `Deref` och `DerefMut` och lämnar låset till köhuvudet vid dekonstruktion. `Mutex` implementerar även `Default`, `From<T>` och `Debug`.

### Läs/skriv-lås

`RwLock<T>` tillhandahåller `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` och `into_inner`. `RwLockReadFut` och `RwLockWriteFut` producerar respektive `RwLockReadGuard` och `RwLockWriteGuard`. När kön är icke-tom intejter nya läsare, och vid skrivlåsfriläggning släpps de konsekutiva läsare vid köhuvudet.

### Semafor

`Semaphore::new` skapar en semafor med maxgräns för tillstånd som är `MAX_PERMIT`. `acquire(n)` returnerar `AcquireFut`, väntare hämtar i FIFO-ordning; `try_acquire(n)` returnerar omedelbart `SemaphorePermit` eller `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` och `close` hanterar tillståndsantal och stängningsstatus. `SemaphorePermit` tillhandahåller `cnt`, `forget`, `split` och `merge`, och lämnar tillbaka tillstånd automatiskt vid dekonstruktion.

### Avisering

`Notify` tillhandahåller `new`, `notified`, `notify_one` och `notify_waiter_li`. `notify_one` väcker köhuvudet, och sparar en tillstånd vid frånvaro av väntare; `notify_waiter_li` sänder en brett avisering till alla väntare som ställt sig vid anropstillfället. `Notified` implementerar `Future<Output = ()>`, och `enable` kan registrera förhands utan att tillhandahålla en väckare.

### Enkelvärdekanal

`oneshot::channel::<T>()` returnerar `(Sender<T>, Receiver<T>)`. `Sender::send` konsumerar sig själv och skriver det enda värdet, `is_closed` och `closed` frågar eller väntar på mottagarens stängning. `Receiver` är själv en `Future<Output = Result<T, RecvError>>`, och `try_recv` och `close` utgör den synkrona sökvägen.

### Multiproducent-enkelkonsument-kanal

`mpsc::channel::<T>(cap)` returnerar en klonbar `Sender<T>` och en unik `Receiver<T>`, där `cap` måste vara större än noll.

`Sender` tillhandahåller `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` och `max_capacity`. Bufferten allokeras först vid första sändningen, växter efter behov till `cap`; när platserna tar slut returnerar `send` en `SendFut` och sätter sändaren på vänta i FIFO-ordning.

`Receiver` tillhandahåller `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` och `max_capacity`. `recv_many(out, limit)` flyttar högst `limit` värden på en gång och returnerar antalet; en returnerad `0` betyder att kanalen är stängd och tömd, eller att `limit` i sig är noll. `close` stoppar mottagning av nya värden och väcker blockerade sändare med `SendError`.

### Fel

`TryLockError::WouldBlock` indikerar misslyckad icke-blockerande låsning. `TryAcquireError` skiljer på `Closed` och `NoPermit`, `ClosedError` indikerar att semaforn är stängd. `TryRecvError` skiljer på `Empty` och `Closed`, `RecvError` indikerar att enkelvärdekanalen är stängd. `SendError<T>` och `TrySendError<T>` bevarar värdet som inte kunde skickas, senare skiljer på `Full` och `Closed` och tillhandahåller `into_inner`.
