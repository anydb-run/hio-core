[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio primitivi za sinkronizaciju na jednoj jezgri, obuhvaćaju mutex, čitačko-pisačku bravu, semafor, obavijest i dvije vrste kanala.

Tijekom izvođenja svaka nit operacijskog sustava isključivo zauzima jednu izvršnu jezgru; primitivi se nikada ne dijele među nitima, pa sve stanje nose obične ćelije, a vrući put ne sadrži atomske instrukcije. Čekatelji mutexa, čitačko-pisačke brave, semafora, obavijesti i višeproizvođačkog kanala postavljaju svoje čvorove na stog pozivatelja i uvezuju ih u intruzivni povezani popis; suspendiranje, buđenje i otkazivanje ne alociraju memoriju. Kanal s jednom vrijednošću alocira `Rc` samo za jedno dijeljeno stanje. Pri otpuštanju resursa vlasništvo se izravno predaje prvome u redu, tako da nema ni efekta krda ni izgubljenih buđenja.

## Dizajnerske točke

- Sigurnost otkazivanja: kada `select` ili istek vremena odbaci Future koja čeka, precizno je uklanja iz povezanog popisa; čekatelj koji je već preuzeo vlasništvo vraća resurs i nastavlja buditi sljedeće čekatelje.
- Prioritet pisaca: čim je red čitačko-pisačke brave neprazan, novi čitači ne preskaču red, čime se izbjegava da neprekinuti mlaz čitača izgladni pisače.
- Djelomično popunjavanje: jedno otpuštanje semafora može najprije zadovoljiti dio zahtjeva čekatelja na čelu reda, a preostale dozvole ostaviti za sljedeći krug; ni redoslijed ni dozvole se ne gube.
- Lijeno međuspremanje: višeproizvođački jedno-potrošački kanal alocira međuspremnik tek pri prvom slanju, raste do zatraženog kapaciteta i automatski se skuplja nakon duljeg razdoblja niske zauzetosti.

## Raspored datoteka

| Datoteka                | Sadržaj                                                                     |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Pregled paketa, javna izlaganja i zajednički čvorovi čekanja.               |
| `src/error.rs`          | Vrste pogrešaka za zaključavanje, dozvole i kanale.                         |
| `src/mutex.rs`          | Mutex, čuvar mutexa i Future čekanja.                                       |
| `src/rwlock.rs`         | Čitačko-pisačka brava, čitački čuvar, pisački čuvar i dvije Future čekanja. |
| `src/sem.rs`            | Brojivi semafor, najam dozvola i Future čekanja.                            |
| `src/notify.rs`         | Pojedinačne i broadcast obavijesti.                                         |
| `src/oneshot.rs`        | Kanal s jednom vrijednošću.                                                 |
| `src/mpsc.rs`           | Ograničeni višeproizvođački jedno-potrošački kanal.                         |
| `examples/sync_core.rs` | Demonstracija svih šest primitiva u kontekstu jedne jezgre.                 |

## Upotreba i sučelje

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

Demonstracija se izvodi na determinističkoj jednoj jezgri, a izlaz je `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Sučelje

### Mutex

`Mutex<T>` nudi `new`, `try_lock`, `lock`, `is_locked`, `get_mut` i `into_inner`. `lock` vraća `MutexLockFut`, a čekatelji se redaju FIFO; `MutexGuard` implementira `Deref` i `DerefMut` te pri uništenju predaje bravu prvome u redu. `Mutex` također implementira `Default`, `From<T>` i `Debug`.

### Čitačko-pisačka brava

`RwLock<T>` nudi `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` i `into_inner`. `RwLockReadFut` i `RwLockWriteFut` redom daju `RwLockReadGuard` i `RwLockWriteGuard`. Kada red nije prazan, novi čitači ne preskaču red; pri otpuštanju brave za pisanje odjednom se puštaju uzastopni čitači s čela reda.

### Semafor

`Semaphore::new` stvara semafor, a gornja granica dozvola je `MAX_PERMIT`. `acquire(n)` vraća `AcquireFut`, a čekatelji dozvolu dobivaju FIFO; `try_acquire(n)` odmah vraća `SemaphorePermit` ili `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` i `close` upravljaju brojem dozvola i stanjem zatvorenosti. `SemaphorePermit` nudi `cnt`, `forget`, `split` i `merge` te pri uništenju automatski vraća dozvolu.

### Obavijest

`Notify` nudi `new`, `notified`, `notify_one` i `notify_waiter_li`. `notify_one` budi čekatelja na čelu reda; ako čekatelja nema, pohranjuje jednu dozvolu za sljedeći put. `notify_waiter_li` broadcastom budi čekatelje koji su već bili u redu u trenutku poziva. `Notified` implementira `Future<Output = ()>`, a `enable` omogućuje prethodnu registraciju bez dostavljanja wakera.

### Kanal s jednom vrijednošću

`oneshot::channel::<T>()` vraća `(Sender<T>, Receiver<T>)`. `Sender::send` troši sam sebe i upisuje jedinu vrijednost; `is_closed` i `closed` provjeravaju ili čekaju zatvaranje prijamne strane. `Receiver` je i sam `Future<Output = Result<T, RecvError>>`, a `try_recv` i `close` čine sinkroni put.

### Višeproizvođački jedno-potrošački kanal

`mpsc::channel::<T>(cap)` vraća `Sender<T>` koji se može klonirati i jedinstveni `Receiver<T>`; `cap` mora biti veći od nule.

`Sender` nudi `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` i `max_capacity`. Međuspremnik se alocira tek pri prvom slanju i po potrebi raste do `cap`; kada se slotovi potroše, `send` vraća `SendFut` i stavlja pošiljatelja na FIFO čekanje.

`Receiver` nudi `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` i `max_capacity`. `recv_many(out, limit)` odjednom prenosi najviše `limit` vrijednosti i vraća njihov broj; povratna vrijednost `0` znači da je kanal zatvoren i ispražnjen ili da je sam `limit` jednak nuli. `close` zaustavlja primanje novih vrijednosti i blokirane pošiljatelje budi pomoću `SendError`.

### Pogreške

`TryLockError::WouldBlock` označava neuspjeh neblokirajućeg zaključavanja. `TryAcquireError` razlikuje `Closed` i `NoPermit`, a `ClosedError` znači da je semafor zatvoren. `TryRecvError` razlikuje `Empty` i `Closed`, a `RecvError` znači da je kanal s jednom vrijednošću zatvoren. `SendError<T>` i `TrySendError<T>` čuvaju vrijednost koja nije poslana; potonji razlikuje `Full` i `Closed` te nudi `into_inner`.
