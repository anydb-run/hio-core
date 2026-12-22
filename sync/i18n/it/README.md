[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Primi di sincronizzazione single-core di `hio`, che coprono mutex, lock let/scrittura, semafori, notifiche e due tipi di canali.

A runtime ogni thread del sistema operativo monopolizza un core di esecuzione e le primitive non sono mai condivise tra thread: l'intero stato è gestito da celle ordinarie, senza istruzioni atomiche sul percorso critico. Gli attensori di mutex, lock let/scrittura, semafori, notifiche e canali a più produttori inseriscono i nodi sullo stack del chiamante in liste intrusive; suspend, wake e cancel non allocano memoria. Il canale a valore singolo alloca un `Rc` solo per lo stato condiviso. Al rilascio, la proprietà viene trasferita direttamente al primo della coda: nessun thundering herd, nessuna perdita di wake.

## Punti di progettazione

- Sicurezza alla cancellazione: quando `select` o un timeout scarta un Future in attesa, il nodo viene rimosso con precisione dalla lista; un attesore che ha già acquisito la proprietà restituisce la risorsa e continua a svegliare gli attensori successivi.
- Priorità al writer: quando la coda della lock let/scrittura non è vuota, i nuovi lettori non si interpolano, evitando che un flusso continuo di lettori affamiti il writer.
- Compilazione parziale: un rilascio del semaforo può soddisfare parzialmente la richiesta del primo attesore, lasciando le licenze residue per il giro successivo; né l'ordine né le licenze vengono persi.
- Buffer ritardato: il canale a più produttori e singolo consumatore alloca solo al primo invio; cresce fino alla capacità richiesta e si riduce automaticamente dopo un periodo prolungato di bassa occupazione.

## Layout dei file

| File                    | Contenuto                                                                        |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Panoramica del pacchetto, esportazioni pubbliche e nodi di attesa condivisi.     |
| `src/error.rs`          | Tipi di errore per lock, licenze e canali.                                       |
| `src/mutex.rs`          | Mutex, guard del mutex e Future di attesa.                                       |
| `src/rwlock.rs`         | Lock let/scrittura, guard di lettura, guard di scrittura e due Future di attesa. |
| `src/sem.rs`            | Semaforo a conteggio, lease di licenza e Future di attesa.                       |
| `src/notify.rs`         | Notifica singola e broadcast.                                                    |
| `src/oneshot.rs`        | Canale a valore singolo.                                                         |
| `src/mpsc.rs`           | Canale a più produttori e singolo consumatore con limite.                        |
| `examples/sync_core.rs` | Demo che esegue tutte sei le primitive in un contesto single-core.               |

## Utilizzo e interfacce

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

La demo si esegue su un singolo core deterministico; l'output è `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interfacce

### Mutex

`Mutex<T>` offre `new`, `try_lock`, `lock`, `is_locked`, `get_mut` e `into_inner`. `lock` restituisce `MutexLockFut`; gli attensori sono in coda FIFO. `MutexGuard` implementa `Deref` e `DerefMut`, e al rilascio trasferisce la lock al primo della coda. `Mutex` implementa anche `Default`, `From<T>` e `Debug`.

### Lock let/scrittura

`RwLock<T>` offre `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` e `into_inner`. `RwLockReadFut` e `RwLockWriteFut` producono rispettivamente `RwLockReadGuard` e `RwLockWriteGuard`. Quando la coda non è vuota, i nuovi lettori non si interpolano; al rilascio della lock di scrittura si sbloccano i lettori consecutivi in testa alla coda.

### Semaforo

`Semaphore::new` crea un semaforo con limite di licenze `MAX_PERMIT`. `acquire(n)` restituisce `AcquireFut`; gli attensori acquisiscono in coda FIFO. `try_acquire(n)` restituisce immediatamente `SemaphorePermit` o `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` e `close` gestiscono il numero di licenze e lo stato di chiusura. `SemaphorePermit` offre `cnt`, `forget`, `split` e `merge`; al rilascio restituisce automaticamente le licenze.

### Notifica

`Notify` offre `new`, `notified`, `notify_one` e `notify_waiter_li`. `notify_one` sveglia il primo attesore; in assenza di attensori, salva una licenza per il successivo wake. `notify_waiter_li` diffonde il wake a tutti gli attensori già in coda al momento della chiamata. `Notified` implementa `Future<Output = ()>`; `enable` consente di registrarsi preventivamente senza fornire un wake-up token.

### Canale a valore singolo

`oneshot::channel::<T>()` restituisce `(Sender<T>, Receiver<T>)`. `Sender::send` consuma sé stesso e scrive l'unico valore; `is_closed` e `closed` interrogano o attendono la chiusura del ricevitore. `Receiver` è esso stesso `Future<Output = Result<T, RecvError>>`; `try_recv` e `close` costituiscono il percorso sincrono.

### Canale a più produttori e singolo consumatore

`mpsc::channel::<T>(cap)` restituisce un `Sender<T>` clonabile e un unico `Receiver<T>`; `cap` deve essere maggiore di zero.

`Sender` offre `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` e `max_capacity`. Il buffer viene allocato solo al primo invio e cresce fino a `cap`. Quando le slot sono esaurite, `send` restituisce `SendFut` e sospende il mittente in coda FIFO.

`Receiver` offre `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` e `max_capacity`. `recv_many(out, limit)` sposta al massimo `limit` valori in un'operazione e restituisce il conteggio; un `0` indica canale chiuso e svuotato, oppure `limit` pari a zero. `close` interrompe la ricezione di nuovi valori e sveglia i mittenti bloccati con `SendError`.

### Errori

`TryLockError::WouldBlock` indica il fallimento di una lock non bloccante. `TryAcquireError` distingue `Closed` da `NoPermit`; `ClosedError` indica che il semaforo è chiuso. `TryRecvError` distingue `Empty` da `Closed`; `RecvError` indica che il canale a valore singolo è chiuso. `SendError<T>` e `TrySendError<T>` conservano il valore non inviato; il secondo distingue `Full` da `Closed` e offre `into_inner`.
