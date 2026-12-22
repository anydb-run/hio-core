[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Jednojadrové synchronizačné primitívy hio pokrývajú mutex, zámok pre čítanie/zápis, semafor, notifikáciu a dva typy kanálov.

Runtime prideľuje každému vláknu operačného systému výhradne jedno vykonávacie jadro; primitívy sa nikdy nezdieľajú medzi vláknami, preto všetok stav nesú bežné bunky a horúca cesta neobsahuje atómové inštrukcie. Čakatelia mutexu, zámku pre čítanie/zápis, semaforu, notifikácie a kanála s viacerými producentmi ukladajú uzly na zásobník volajúceho a vkladajú ich do intruzívneho zoznamu; pozastavenie, prebudenie ani zrušenie nealokujú pamäť. Kanál s jednou hodnotou alokuje `Rc` iba pre jeden zdieľaný stav. Pri uvoľnení prostriedku sa vlastníctvo odovzdá priamo čelu fronty, bez hromadného prebudenia a bez straty prebudenia.

## Kľúčové body návrhu

- Bezpečnosť pri zrušení: keď `select` alebo časový limit zahodí čakajúci Future, presne ho odpojí z reťazca; čakateľ, ktorý už získal vlastníctvo, vráti zdroj a pokračuje v prebúdzaní ďalších čakateľov.
- Prednosť zapisovateľov: keď je fronta zámku pre čítanie/zápis neprázdna, noví čitatelia sa už nepredbiehajú, aby nepretržitý prúd čitateľov nevyhladoval zapisovateľov.
- Čiastočné naplnenie: jedno uvoľnenie semaforu môže najprv uspokojiť časť požiadavky čakateľa na čele fronty; zostávajúce povolenia ostanú na ďalšie kolo a ani poradie, ani povolenia sa nestratia.
- Lenivý buffer: buffer kanála s viacerými producentmi a jedným konzumentom sa alokuje až pri prvom odoslaní, rastie po požadovanú kapacitu a po dlhodobom nízkom využití sa automaticky zmenší.

## Usporiadanie súborov

| Súbor                   | Obsah                                                                        |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Prehľad balíka, verejné exporty a zdieľaný čakací uzol.                      |
| `src/error.rs`          | Chybové typy pre uzamykanie, povolenia a kanály.                             |
| `src/mutex.rs`          | Mutex, mutexový guard a čakajúci Future.                                     |
| `src/rwlock.rs`         | Zámok pre čítanie/zápis, čítací guard, zápisový guard a dva čakajúce Future. |
| `src/sem.rs`            | Počítajúci semafor, nájom povolenia a čakajúci Future.                       |
| `src/notify.rs`         | Jednorazová a hromadná notifikácia.                                          |
| `src/oneshot.rs`        | Kanál s jednou hodnotou.                                                     |
| `src/mpsc.rs`           | Ohraničený kanál s viacerými producentmi a jedným konzumentom.               |
| `examples/sync_core.rs` | Ukážka spustenia všetkých šiestich primitív v kontexte jedného jadra.        |

## Použitie a rozhranie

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

Ukážka beží na deterministickom jednom jadre, výstup je `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Rozhranie

### Mutex

`Mutex<T>` poskytuje `new`, `try_lock`, `lock`, `is_locked`, `get_mut` a `into_inner`. `lock` vracia `MutexLockFut`; čakatelia sú zaraďovaní vo FIFO poradí. `MutexGuard` implementuje `Deref` a `DerefMut`; pri zániku odovzdá zámok čelu fronty. `Mutex` tiež implementuje `Default`, `From<T>` a `Debug`.

### Zámok pre čítanie/zápis

`RwLock<T>` poskytuje `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` a `into_inner`. `RwLockReadFut` a `RwLockWriteFut` postupne produkujú `RwLockReadGuard` a `RwLockWriteGuard`. Keď je fronta neprázdna, noví čitatelia sa už nepredbiehajú; pri uvoľnení zámku zápisu sa naraz vpustia po sebe idúci čitatelia na čele fronty.

### Semafor

`Semaphore::new` vytvára semafor s horným limitom povolení `MAX_PERMIT`. `acquire(n)` vracia `AcquireFut`; čakatelia ich získavajú vo FIFO poradí. `try_acquire(n)` okamžite vracia `SemaphorePermit` alebo `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` a `close` spravujú počet povolení a stav zatvorenia. `SemaphorePermit` poskytuje `cnt`, `forget`, `split` a `merge`; pri zániku automaticky vráti povolenie.

### Notifikácia

`Notify` poskytuje `new`, `notified`, `notify_one` a `notify_waiter_li`. `notify_one` prebudí čakateľa na čele fronty; ak nie sú žiadni čakatelia, uloží jedno povolenie. `notify_waiter_li` hromadne prebudí čakateľov, ktorí už boli vo fronte v čase volania. `Notified` implementuje `Future<Output = ()>`; `enable` umožňuje vopred sa zaregistrovať bez poskytnutia prebúdzača.

### Kanál s jednou hodnotou

`oneshot::channel::<T>()` vracia `(Sender<T>, Receiver<T>)`. `Sender::send` spotrebuje seba samého a zapíše jedinú hodnotu; `is_closed` a `closed` zisťujú alebo čakajú na zatvorenie prijímacej strany. `Receiver` je sám o sebe `Future<Output = Result<T, RecvError>>`; `try_recv` a `close` tvoria synchronnú cestu.

### Kanál s viacerými producentmi a jedným konzumentom

`mpsc::channel::<T>(cap)` vracia klonovateľný `Sender<T>` a jediný `Receiver<T>`; `cap` musí byť väčší ako nula.

`Sender` poskytuje `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` a `max_capacity`. Buffer sa alokuje až pri prvom odoslaní a podľa potreby rastie po `cap`; keď sa sloty vyčerpajú, `send` vráti `SendFut` a odosielateľa pozastaví vo FIFO poradí.

`Receiver` poskytuje `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` a `max_capacity`. `recv_many(out, limit)` naraz presunie najviac `limit` hodnôt a vráti ich počet; návrat `0` znamená, že kanál je zatvorený a vyprázdnený, alebo že samotný `limit` je nula. `close` zastaví prijímanie nových hodnôt a zablokovaných odosielateľov prebudí s `SendError`.

### Chyby

`TryLockError::WouldBlock` znamená zlyhanie neblokujúceho uzamknutia. `TryAcquireError` rozlišuje `Closed` a `NoPermit`; `ClosedError` znamená, že semafor je zatvorený. `TryRecvError` rozlišuje `Empty` a `Closed`; `RecvError` znamená, že kanál s jednou hodnotou je zatvorený. `SendError<T>` a `TrySendError<T>` uchovávajú hodnotu, ktorú nebolo možné odoslať; druhý z nich rozlišuje `Full` a `Closed` a poskytuje `into_inner`.
