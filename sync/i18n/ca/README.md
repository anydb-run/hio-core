[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Primitives de sincronització d'un sol nucli de hio, que inclouen mutex, pany de lectura/escriptura, semàfor, notificació i dos tipus de canals.

En temps d'execució, cada fil del sistema operatiu té un nucli d'execució exclusiu; les primitives no es comparteixen mai entre fils, de manera que tot l'estat es gestiona amb cel·les normals i el camí calent no conté cap instrucció atòmica. Els esperadors de mutex, pany de lectura/escriptura, semàfor, notificació i canal de múltiples productors col·loquen el node a la pila del cridador i l'enllacen a una llista enllaçada intrusiva; suspendre, despertar i cancel·lar no assignen memòria. El canal d'un sol valor només assigna un `Rc` per a un estat compartit. En alliberar un recurs, la propietat es transfereix directament al cap de la cua, sense efecte d'estampida i sense perdre cap despertar.

## Punts de disseny

- Seguretat de cancel·lació: quan `select` o un temps d'espera exhaurit descarta un Future d'espera, es desenllaça amb precisió; els esperadors que ja han adquirit la propietat retornen el recurs i continuen despertant els esperadors següents.
- Prioritat per als escriptors: quan la cua del pany de lectura/escriptura no és buida, els nous lectors ja no s'hi avancen, cosa que evita que un flux continu de lectors provoqui la inanició dels escriptors.
- Emplenament parcial: un alliberament del semàfor pot satisfer primer part de la petició de l'esperador del cap de la cua; la resta de permisos es reserva per a la ronda següent, sense perdre'n ni l'ordre ni els permisos.
- Memòria intermèdia diferida: el canal de múltiples productors i un sol consumidor només assigna en el primer enviament, creix fins a la capacitat sol·licitada i es contreu automàticament després d'un període prolongat de baixa ocupació.

## Disposició dels fitxers

| Fitxer                  | Contingut                                                                                 |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Visió general del paquet, exportacions públiques i nodes d'espera compartits.             |
| `src/error.rs`          | Tipus d'error per a panys, permisos i canals.                                             |
| `src/mutex.rs`          | Mutex, guarda de mutex i Future d'espera.                                                 |
| `src/rwlock.rs`         | Pany de lectura/escriptura, guarda de lectura, guarda d'escriptura i dos Future d'espera. |
| `src/sem.rs`            | Semàfor comptador, arrendament de permisos i Future d'espera.                             |
| `src/notify.rs`         | Notificació única i notificació de difusió.                                               |
| `src/oneshot.rs`        | Canal d'un sol valor.                                                                     |
| `src/mpsc.rs`           | Canal acotat de múltiples productors i un sol consumidor.                                 |
| `examples/sync_core.rs` | Demostració que executa les sis primitives en un context d'un sol nucli.                  |

## Ús i interfície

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

La demostració s'executa en un sol nucli determinista i la sortida és `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interfície

### Pany d'exclusió mútua

`Mutex<T>` ofereix `new`, `try_lock`, `lock`, `is_locked`, `get_mut` i `into_inner`. `lock` retorna `MutexLockFut`, i els esperadors fan cua per FIFO; `MutexGuard` implementa `Deref` i `DerefMut`, i quan es destrueix passa el pany al cap de la cua. `Mutex` també implementa `Default`, `From<T>` i `Debug`.

### Pany de lectura/escriptura

`RwLock<T>` ofereix `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` i `into_inner`. `RwLockReadFut` i `RwLockWriteFut` produeixen respectivament `RwLockReadGuard` i `RwLockWriteGuard`. Quan la cua no és buida, els nous lectors no s'hi avancen; en alliberar el pany d'escriptura, es deixen passar alhora els lectors consecutius del cap de la cua.

### Semàfor

`Semaphore::new` crea un semàfor, amb un límit màxim de permisos `MAX_PERMIT`. `acquire(n)` retorna `AcquireFut`; els esperadors l'obtenen per ordre FIFO. `try_acquire(n)` retorna immediatament `SemaphorePermit` o `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` i `close` gestionen el nombre de permisos i l'estat de tancament. `SemaphorePermit` ofereix `cnt`, `forget`, `split` i `merge`; en destruir-se, retorna automàticament el permís.

### Notificació

`Notify` ofereix `new`, `notified`, `notify_one` i `notify_waiter_li`. `notify_one` desperta l'esperador del cap de la cua; si no n'hi ha cap, emmagatzema un permís. `notify_waiter_li` desperta per difusió els esperadors que ja estaven en cua en el moment de la crida. `Notified` implementa `Future<Output = ()>`, i `enable` permet registrar-se prèviament sense proporcionar cap despertador.

### Canal d'un sol valor

`oneshot::channel::<T>()` retorna `(Sender<T>, Receiver<T>)`. `Sender::send` es consumeix a si mateix i escriu l'únic valor; `is_closed` i `closed` consulten o esperen el tancament del costat receptor. `Receiver` és en si mateix un `Future<Output = Result<T, RecvError>>`, i `try_recv` i `close` formen la via síncrona.

### Canal de múltiples productors i un sol consumidor

`mpsc::channel::<T>(cap)` retorna un `Sender<T>` clonable i un únic `Receiver<T>`; `cap` ha de ser més gran que zero.

`Sender` ofereix `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` i `max_capacity`. El buffer només s'assigna en el primer enviament i creix segons calgui fins a `cap`; quan s'esgoten les posicions, `send` retorna `SendFut` i posa els emissors en espera per FIFO.

`Receiver` ofereix `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` i `max_capacity`. `recv_many(out, limit)` trasllada alhora com a màxim `limit` valors i en retorna la quantitat; retornar `0` significa que el canal s'ha tancat i s'ha buidat, o que `limit` mateix és zero. `close` deixa de rebre nous valors i desperta amb `SendError` els emissors bloquejats.

### Errors

`TryLockError::WouldBlock` indica un error d'adquisició de pany no bloquejant. `TryAcquireError` distingeix entre `Closed` i `NoPermit`; `ClosedError` indica que el semàfor s'ha tancat. `TryRecvError` distingeix entre `Empty` i `Closed`; `RecvError` indica que el canal d'un sol valor s'ha tancat. `SendError<T>` i `TrySendError<T>` conserven el valor que no s'ha pogut enviar; el segon distingeix entre `Full` i `Closed` i ofereix `into_inner`.
