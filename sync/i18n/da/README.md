[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hios enkeltkernede synkroniseringsprimitiver, der dækker mutex, læse/skriv-lås, signaler, notifikationer og to typer kanaler.

Runtime giver hvert OS-tråd udelukkende en eksekveringskerne, og primitiverne deles aldrig tværs tråde, så al tilstand bæres af almindelige celler og varmesporingen indeholder ingen atomære instruktioner. Venterne for mutex, læse/skriv-lås, signaler, notifikationer og multiproducent-kanaler placerer deres noder på kallerens stack og hænger dem i en intrusive linked list; pause, wake og annullering alierer aldrig hukommelse. Enkeltværdi-kanalen alierer kun én fælles tilstand som `Rc`. Ved frigivelse af ressourcer gives ejerskab direkte til køens front — hverken thundering herd eller tabte wakeups.

## Designovervejslser

- Annulleringssikkerhed: Når `select` eller timeout kasserer en ventende Future, fjernes noden præcist fra listen; en venter, der allerede har opnået ejerskab, afleverer ressourcen og fortsætter med at wake de efterfølgende ventere.
- Skriver prioritet: Når læse/skriv-lås' kø ikke er tom, får nye læsere ikke lov til at køre forbi, så en løbende strøm af læsere ikke sulte skribenten ud.
- Partiel opfyldelse: Én frigivelse af et signal kan først imødekomme en del af køens frontventers anmodning; de tilbageværende tilladelser reserveres til næste runde — hverken rækkefølge eller tilladelser tabes.
- Udskudt buffring: Multiproducent-enkeltforbruger-kanalen alierer først ved den første sende-opgave og vokser op til den anmodede kapacitet; efter en periode med lav udnyttelse trækker den sig automatisk sammen.

## Filstruktur

| Fil                     | Indhold                                                         |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Pakkeoversigt, offentlige eksport og fælles vent-noder.         |
| `src/error.rs`          | Fejltyper for låse, tilladelser og kanaler.                     |
| `src/mutex.rs`          | Mutex, mutex-guard og ventende Future.                          |
| `src/rwlock.rs`         | Læse/skriv-lås, læse-guard, skriv-guard og to ventende Futures. |
| `src/sem.rs`            | Tællende signal, tilladelsesleje og ventende Future.            |
| `src/notify.rs`         | Éngangs- og broadcast-notifikationer.                           |
| `src/oneshot.rs`        | Enkeltværdi-kanal.                                              |
| `src/mpsc.rs`           | Begrænset multiproducent-enkeltforbruger-kanal.                 |
| `examples/sync_core.rs` | Demo, der kører alle seks primitiver i enkeltkernediskontekst.  |

## Brug og interface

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

Demoen kører på en deterministisk enkeltkerne og udskriver `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interface

### Mutex

`Mutex<T>` tilbyder `new`, `try_lock`, `lock`, `is_locked`, `get_mut` og `into_inner`. `lock` returnerer `MutexLockFut`; ventere står i kø ifølge FIFO. `MutexGuard` implementerer `Deref` og `DerefMut` og afleverer låsen til køens front ved destrukt. `Mutex` implementerer desuden `Default`, `From<T>` og `Debug`.

### Læse/skriv-lås

`RwLock<T>` tilbyder `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` og `into_inner`. `RwLockReadFut` og `RwLockWriteFut` producerer henholdsvis `RwLockReadGuard` og `RwLockWriteGuard`. Når køen ikke er tom, får nye læsere ikke lov til at køre forbi; ved frigivelse af skrive-låsen slippes en kontinuerlig sekvens af frontens læsere fri ad gangen.

### Signal

`Semaphore::new` opretter signalet; maksimum tilladelser er `MAX_PERMIT`. `acquire(n)` returnerer `AcquireFut`; ventere skaffer tilladelser ifølge FIFO. `try_acquire(n)` returnerer straks `SemaphorePermit` eller `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` og `close` administrerer antallet af tilladelser og lukkestatus. `SemaphorePermit` tilbyder `cnt`, `forget`, `split` og `merge` og returnerer tilladelser automatisk ved destrukt.

### Notifikation

`Notify` tilbyder `new`, `notified`, `notify_one` og `notify_waiter_li`. `notify_one` wake køens frontventer; uden ventere gemmes en wake for næste gang. `notify_waiter_li` udsender en broadcast-wake til alle ventere, der allerede var i kø ved opkaldstidspunktet. `Notified` implementerer `Future<Output = ()>`; `enable` muliggør forudregistrering uden at levere en waker.

### Enkeltværdi-kanal

`oneshot::channel::<T>()` returnerer `(Sender<T>, Receiver<T>)`. `Sender::send` forbruger sig selv og skriver den unikke værdi; `is_closed` og `closed` spørger om eller venter på modtagerens lukning. `Receiver` er selv `Future<Output = Result<T, RecvError>>`; `try_recv` og `close` udgør den synkronte sti.

### Multiproducent-enkeltforbruger-kanal

`mpsc::channel::<T>(cap)` returnerer en klonbar `Sender<T>` og en unik `Receiver<T>`; `cap` skal være større end nul.

`Sender` tilbyder `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` og `max_capacity`. Bufferen alierer først ved den første sende-opgave og vokser efter behov op til `cap`; når alle slots er opbrugt, returnerer `send` en `SendFut` og parkerer afsenderen ifølge FIFO.

`Receiver` tilbyder `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` og `max_capacity`. `recv_many(out, limit)` transporterer højst `limit` værdier ad gangen og returnerer antallet; en returnering af `0` betyder, at kanalen er lukket og udlyst, eller at `limit` er nul. `close` stopper modtagelse af nye værdier og wake blokerede afsendere med `SendError`.

### Fejl

`TryLockError::WouldBlock` angiver, at en ikke-blokerende lås mislykkedes. `TryAcquireError` skelner mellem `Closed` og `NoPermit`; `ClosedError` angiver, at signalet er lukket. `TryRecvError` skelner mellem `Empty` og `Closed`; `RecvError` angiver, at enkeltværdi-kanalen er lukket. `SendError<T>` og `TrySendError<T>` bevarer den værdi, der ikke kunne sendes; sidstnævnte skelner mellem `Full` og `Closed` og tilbyder `into_inner`.
