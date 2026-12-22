[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

La unukoraj sinkronigaj primitivoj de hio: interlockoj, leg-skrib-lockoj, signalantoj, avizoj kaj du specoj da kanaloj.

En la funkciotempo, ĉiu operacisistema ĉefeto okupas ununuran ekzekvian nukleon; la primitivoj neniam kompartikas super ĉefetoj, do la tuta stato estas tenata per ordinaj ĉeloj, kaj la varmaj vojoj ne enhavas atomajn instrukciojn. Atendantoj de interlockoj, leg-skrib-lockoj, signalantoj, avizoj kaj multprodusantaj kanaloj metas siajn nodojn sur la vokanta ŝtopo kaj aldonas ilin al enmaraj ligitaj listoj; suspendo, vekigo kaj nuligo neniam asignas memoron. La unuvalora kanalo asignas `Rc` nur por unu kompartikata stato. Ĉe eldonado de rimedoj, la posedaĵo transdonas rekte al la pinta atendanto — nek kaŭzas vekiĝon de ĉiuj samtempe, nek perdas vekojn.

## Dezajnaj punktoj

- Sekura nuligo: kiam `select` aŭ temoĝeno forlasas atendantan Futuron, la nodo estas precize forigita de la listo; atendanto, kiu jam ricevis la posedaĵon, redonas la rimedon kaj daŭrigas vekojn de sekvaj atendantoj.
- Skribanto-prioro: kiam la vico de la leg-skrib-locko ne estas malplena, novaj legantoj ne plu saltas la vicon, evitante ke kontinua leganto-fluo malsatigu skribantojn.
- Parta plenigo: unufoja eldonado de signalanto povas unue partojn respondi al la peto de la pinta atendanto; la restanta permeso restas por la sekvanta rondo — nek la ordo, nek la permesoj perdas.
- Malfrua bufrado: multprodusa-unukonsumanta kanalo asignas nur ĉe la unua sendado, kreskas ĝis la petita kapacito, kaj aŭtomate mallongiĝas post longa malmulta okupado.

## Dosiera aranĝo

| Dosiero                 | Enhavo                                                                |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Paka resumo, publikaj eksportaĵoj kaj kompartikataj atendantaj nodoj. |
| `src/error.rs`          | Erartipoj por lockoj, permesoj kaj kanaloj.                           |
| `src/mutex.rs`          | Interlocko, interlocko-ĝardeno kaj atendantaj Futoj.                  |
| `src/rwlock.rs`         | Leg-skrib-locko, leg-ĝardeno, skrib-ĝardeno kaj du atendantaj Futoj.  |
| `src/sem.rs`            | Nombranta signalanto, permesa arendo kaj atendantaj Futoj.            |
| `src/notify.rs`         | Unufoja kaj ĉiuj-vekanta avizoj.                                      |
| `src/oneshot.rs`        | Unuvalora kanalo.                                                     |
| `src/mpsc.rs`           | Limigita multprodusa-unukonsumanta kanalo.                            |
| `examples/sync_core.rs` | Demonstranta egzercadon de ĉiuj ses primitivoj en unukora konteksto.  |

## Uzado kaj interfacoj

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

La demonstro funkcias sur determinisma unukoro, kaj la eligo estas `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interfacoj

### Interlocko

`Mutex<T>` provizas `new`, `try_lock`, `lock`, `is_locked`, `get_mut` kaj `into_inner`. `lock` redonas `MutexLockFut`; atendantoj eniras la vicon laŭ FIFO. `MutexGuard` plenumas `Deref` kaj `DerefMut` kaj ĉe disfaligo donas la lockon al la pinta atendanto. `Mutex` ankaŭ plenumas `Default`, `From<T>` kaj `Debug`.

### Leg-skrib-locko

`RwLock<T>` provizas `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` kaj `into_inner`. `RwLockReadFut` kaj `RwLockWriteFut` respektive produktas `RwLockReadGuard` kaj `RwLockWriteGuard`. Kiam la vico ne estas malplena, novaj legantoj ne plu saltas la vicon; ĉe eldonado de la skriblocko, la konsecivaj legantoj ĉe la vico estas samtempe permesitaj eniri.

### Signalanto

`Semaphore::new` kreas signalanton, kies maksimuma permeslimo estas `MAX_PERMIT`. `acquire(n)` redonas `AcquireFut`; atendantoj akiras laŭ FIFO. `try_acquire(n)` tuj redonas `SemaphorePermit` aŭ `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` kaj `close` administras la permesnombraĵon kaj la fermitan staton. `SemaphorePermit` provizas `cnt`, `forget`, `split` kaj `merge`; ĉe disfaligo la permeso aŭtomate redonas.

### Avizo

`Notify` provizas `new`, `notified`, `notify_one` kaj `notify_waiter_li`. `notify_one` vekas la pintan atendanton; sen atendantoj, ĝi konservas unu permeson por poste. `notify_waiter_li` buntavize vekas ĉiujn atendantojn, kiuj jam estis en la vico ĉe la voko. `Notified` plenumas `Future<Output = ()>`; `enable` ebligas antaŭen registri sin sen provizi vekilon.

### Unuvalora kanalo

`oneshot::channel::<T>()` redonas `(Sender<T>, Receiver<T>)`. `Sender::send` konsumas sin kaj skribas la unikan valoron; `is_closed` kaj `closed` enkuras aŭ atendas la fermon de la ricevanto. `Receiver` mem estas `Future<Output = Result<T, RecvError>>`; `try_recv` kaj `close` formas la sinkronajn vojojn.

### Multprodusa-unukonsumanta kanalo

`mpsc::channel::<T>(cap)` redonas kopieblan `Sender<T>` kaj unikan `Receiver<T>`; `cap` devas esti pli granda ol nulo.

`Sender` provizas `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` kaj `max_capacity`. La bufro asigniĝas nur ĉe la unua sendado kaj kreskas laŭ bezono ĝis `cap`; kiam la slotoj elĉezas, `send` redonas `SendFut` kaj suspendas la sendanton laŭ FIFO.

`Receiver` provizas `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` kaj `max_capacity`. `recv_many(out, limit)` transmetas ĝis `limit` valorojn en unu fojo kaj redonas la nombraĵon; redono de `0` indikas, ke la kanalo fermitas kaj malplenigis, aŭ ke `limit` mem estas nulo. `close` ĉesas ricevi novajn valorojn kaj vekas blokitajn sendantojn per `SendError`.

### Eraroj

`TryLockError::WouldBlock` indikas ne-blokan lockan fiemon. `TryAcquireError` distingiĝas inter `Closed` kaj `NoPermit`; `ClosedError` indikas, ke la signalanto fermitas. `TryRecvError` distingiĝas inter `Empty` kaj `Closed`; `RecvError` indikas, ke la unuvalora kanalo fermitas. `SendError<T>` kaj `TrySendError<T>` konservas la nelsenditan valoron; la lasta distingiĝas inter `Full` kaj `Closed` kaj provizas `into_inner`.
