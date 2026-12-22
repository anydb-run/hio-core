[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Primitive de sincronizare mononucle pentru hio, cuprinzând mutex, lock de citire-scriere, semfor, notificări și două tipuri de canale.

În timpul rulării, fiecare thread de sistem de operare deține exclusiv un nucleu de execuție; primitivele nu sunt niciodată partajate între threads, deci întreaga stare este deținută de celule ordinare, iar calea fierbinte nu conține instrucțiuni atomice. Așteptătorii pentru mutex, lock de citire-scriere, semfor, notificări și canale multiproducător plasează nodurile pe stiva apelantului, atașate în liste intruzive; suspendarea, trezirea și anularea nu alocă memorie. Canalul de valoare unică alocă `Rc` doar pentru o singură stare partajată. La eliberarea resurselor, proprietatea este transferată direct capetei cozii, fără a provoca o trezire în masă și fără a pierde notificări.

## Puncte de design

- Siguranță la anulare: când `select` sau un timeout abandona un Future în așteptare, nodul este decuplat cu precizie; un așteptător care a obținut deja proprietatea va restitui resursa și va continua să trezească așteptătorii următori.
- Prioritate pentru scriere: odată ce coada lock-ului de citire-scriere nu este goală, noii cititori nu mai iau loc în coadă, evitând ca un flux continuu de cititori să înfometeze scriitorul.
- Completare parțială: o eliberare a semforului poate satisface mai întâi o parte din solicitarea așteptătorului din capul cozii, iar permisiunile rămase rămân pentru runda următoare; nici ordinea, nici permisiunile nu se pierd.
- Bufferizare tardivă: canalul multiproducător-consumator unic este alocat doar la prima trimitere, crește la cerere până la capacitatea solicitată și se contractează automat după o perioadă lungă de utilizare redusă.

## Structura fișierelor

| Fișier                  | Conținut                                                                                   |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Prezentare generală la nivel de pachet, exporturi publice și nod de așteptare partajat.    |
| `src/error.rs`          | Tipuri de erori pentru lock, permisiuni și canale.                                         |
| `src/mutex.rs`          | Mutex, gardă mutex și Future de așteptare.                                                 |
| `src/rwlock.rs`         | Lock de citire-scriere, gardă de citire, gardă de scriere și două Future-uri de așteptare. |
| `src/sem.rs`            | Semfor cu contor, lease de permisiune și Future de așteptare.                              |
| `src/notify.rs`         | Notificare unică și notificare broadcast.                                                  |
| `src/oneshot.rs`        | Canal de valoare unică.                                                                    |
| `src/mpsc.rs`           | Canal cu limită multiproducător-consumator unic.                                           |
| `examples/sync_core.rs` | Demonstrație de rulare a tuturor celor șase primitive într-un context mononucle.           |

## Utilizare și interfață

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

Demonstrarea rulează pe un nucleu determinist, iar ieșirea este `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interfață

### Mutex

`Mutex<T>` oferă `new`, `try_lock`, `lock`, `is_locked`, `get_mut` și `into_inner`. `lock` returnează `MutexLockFut`, așteptătorii se așază în coadă în ordinea FIFO; `MutexGuard` implementează `Deref` și `DerefMut`, iar la distruge transferă proprietatea lock-ului capetei cozii. `Mutex` implementează de asemenea `Default`, `From<T>` și `Debug`.

### Lock de citire-scriere

`RwLock<T>` oferă `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` și `into_inner`. `RwLockReadFut` și `RwLockWriteFut` produc respective `RwLockReadGuard` și `RwLockWriteGuard`. Când coada nu este goală, noii cititori nu mai iau loc în coadă, iar la eliberarea lock-ului de scriere cititorii consecutivi din capul cozii sunt eliberați într-un singur lot.

### Semfor

`Semaphore::new` creează semforul, limita maximă de permisiuni fiind `MAX_PERMIT`. `acquire(n)` returnează `AcquireFut`, așteptătorii obțin în ordinea FIFO; `try_acquire(n)` returnează imediat `SemaphorePermit` sau `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` și `close` gestionează numărul de permisiuni și starea de închidere. `SemaphorePermit` oferă `cnt`, `forget`, `split` și `merge`, iar la distruge restituie automat permisiunea.

### Notificare

`Notify` oferă `new`, `notified`, `notify_one` și `notify_waiter_li`. `notify_one` trezește așteptătorul din capul cozii; dacă nu există așteptători, stochează o singură permisiune pentru următoarea notificare. `notify_waiter_li` emite o notificare broadcast către toți așteptătorii deja în coadă la momentul apelului. `Notified` implementează `Future<Output = ()>`, iar `enable` permite înregistrarea preliminară fără a furniza un trezitor.

### Canal de valoare unică

`oneshot::channel::<T>()` returnează `(Sender<T>, Receiver<T>)`. `Sender::send` consumă instanța și scrie valoarea unică; `is_closed` și `closed` interoghează sau așteaptă închiderea primitorului. `Receiver` este în sine `Future<Output = Result<T, RecvError>>`, iar `try_recv` și `close` constituie calea de sincronizare.

### Canal multiproducător-consumator unic

`mpsc::channel::<T>(cap)` returnează un `Sender<T>` care poate fi clonat și un unic `Receiver<T>`; `cap` trebuie să fie mai mare decât zero.

`Sender` oferă `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` și `max_capacity`. Bufferul este alocat doar la prima trimitere și crește la cerere până la `cap`; când locurile sunt epuizate, `send` returnează `SendFut`, suspendând trimițătorul în ordinea FIFO.

`Receiver` oferă `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` și `max_capacity`. `recv_many(out, limit)` transferă o singură dată cel mult `limit` valori și returnează numărul; o valoare returnată de `0` indică faptul că canalul este închis și gol sau că `limit` este în sine zero. `close` oprește primirea valorilor noi și trezește trimițătorii blocați cu `SendError`.

### Erori

`TryLockError::WouldBlock` indică eșecul unui lock ne-blocant. `TryAcquireError` distinge `Closed` de `NoPermit`, iar `ClosedError` indică faptul că semforul este închis. `TryRecvError` distinge `Empty` de `Closed`, iar `RecvError` indică închiderea canalului de valoare unică. `SendError<T>` și `TrySendError<T>` păstrează valoarea ne-trimisă; al doilea distinge `Full` de `Closed` și oferă `into_inner`.
