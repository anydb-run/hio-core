[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Ejojedrumske sinhronizacijske primitive knjižnice hio, ki pokrivajo izključevalni ključan, biralno-pisalni ključan, semafor, obvestila in dve vrsti kanalov.

Vsak operacijski sistemski niz ima v času izvajanja izključno lastno jedro; primitive se nikoli ne delijo med nizi, zato ves stanje nosijo navadne celice in vroča pot ne vsebuje atomskih ukazov. Čakalci za izključevalni ključan, biralno-pisalni ključan, semafor, obvestila in večproducentski kanal vozle postavijo na sklop klicevalca ter jih vstavijo v invazivni vezani seznam; obveza, prebujenje in preklic ne zahtevajo dodelitve pomnilnika. Enovrednostni kanal dodeli `Rc` samo za eno skupno stanje. Ob sprostitvi virov se lastništvo neposredno preda glavi vrste, pri čemer ne pride do efekta roja ne do izgube prebujenja.

## Oblikovalne točke

- Varnost preklica: ko `select` ali časovno iztekanje odvrže čakajoči Future, se natančno odveže iz seznama; čakalec, ki je že pridobil lastništvo, vrne vir in nadaljuje s prebujanjem naslednjih čakalcev.
- Prioriteta zapisovanja: ko je vrsta biralno-pisalnega ključana neprazna, novi bralci ne vstopijo pred vrsto, da se prepreči gladovanje pisalcev zaradi neprekinjenega toka bralcev.
- Delno polnjenje: ena sprostitev semaforja lahko najprej zadovolji delni zahtevek glave čakalcev, preostala dovoljenja pa ostanejo za naslednji krog; vrstni red in dovoljenja se ne izgubijo.
- Odloženo bafriranje: večproducentski enopotraviteljski kanal se dodeli šele pri prvem pošiljanju, raste do zahtevane kapacitete, po dolgotrajni nizki rabi pa se samodejno skrči.

## Razporeditev datotek

| Datoteka                | Vsebina                                                                           |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Pregled paketa, javni izvozi in skupni čakalni vozli.                             |
| `src/error.rs`          | Tipi napak za ključanje, dovoljenja in kanale.                                    |
| `src/mutex.rs`          | Izključevalni ključan, izključevalni stražnik in čakalni Future.                  |
| `src/rwlock.rs`         | Biralno-pisalni ključan, bralni stražnik, pisalni stražnik in dva čakalna Future. |
| `src/sem.rs`            | Števčni semafor, zakup dovoljenj in čakalni Future.                               |
| `src/notify.rs`         | Enkratno in razširjeno obvestilo.                                                 |
| `src/oneshot.rs`        | Enovrednostni kanal.                                                              |
| `src/mpsc.rs`           | Omejen večproducentski enopotraviteljski kanal.                                   |
| `examples/sync_core.rs` | Demonstracija vseh šestih primitivov v enojedrnem kontekstu.                      |

## Uporaba in vmesnik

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

Demonstracija se izvajaja na determinističnem enojedrnem okolju, izpis pa je `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Vmesnik

### Izključevalni ključan

`Mutex<T>` ponuja `new`, `try_lock`, `lock`, `is_locked`, `get_mut` in `into_inner`. `lock` vrne `MutexLockFut`; čakalci se vrstijo po pravilu FIFO. `MutexGuard` implementira `Deref` in `DerefMut`, ob uničenju pa ključan preda glavi vrste. `Mutex` implementira tudi `Default`, `From<T>` in `Debug`.

### Biralno-pisalni ključan

`RwLock<T>` ponuja `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` in `into_inner`. `RwLockReadFut` in `RwLockWriteFut` razdeloma izzata `RwLockReadGuard` in `RwLockWriteGuard`. Ko vrsta ni prazna, novi bralci ne vstopijo pred vrsto; ob sprostitvi pisalnega ključana se enkratno pusti skozi zaporedje bralcev od glave vrste.

### Semafor

`Semaphore::new` ustvari semafor z zgornjo mejo `MAX_PERMIT`. `acquire(n)` vrne `AcquireFut`; čakalci pridobivajo po pravilu FIFO. `try_acquire(n)` takoj vrne `SemaphorePermit` ali `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` in `close` upravljaštevilo dovoljenj in stanje zaprtja. `SemaphorePermit` ponuja `cnt`, `forget`, `split` in `merge`; ob uničenju se dovoljenja samodejno vrnejo.

### Obvestilo

`Notify` ponuja `new`, `notified`, `notify_one` in `notify_waiter_li`. `notify_one` prebudi glavo čakalcev; če čakalcev ni, se shrani naslednje dovoljenje za prebujanje. `notify_waiter_li` razširjeno prebudi vse čakalce, ki so bili že v vrsti ob klicu. `Notified` implementira `Future<Output = ()>`; `enable` omogoča predhodno prijavo brez ponudnika prebujenja.

### Enovrednostni kanal

`oneshot::channel::<T>()` vrne `(Sender<T>, Receiver<T>)`. `Sender::send` porabi samostansko in zapiše edinstveno vrednost; `is_closed` in `closed` preverita stanje zaprtja oziroma čakata na zaprtje prejemniške strani. `Receiver` sam po sebi je `Future<Output = Result<T, RecvError>>`; `try_recv` in `close` sestavljata sinhrono pot.

### Večproducentski enopotraviteljski kanal

`mpsc::channel::<T>(cap)` vrne klonabilen `Sender<T>` in edinstven `Receiver<T>`; `cap` mora biti večji od nič.

`Sender` ponuja `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` in `max_capacity`. Bafer se dodeli šele pri prvem pošiljanju in raste po potrebi do `cap`; ko so prostori izčrpani, `send` vrne `SendFut`, ki pošiljatelja obveže po pravilu FIFO.

`Receiver` ponuja `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` in `max_capacity`. `recv_many(out, limit)` enkratno prenese do `limit` vrednosti in vrne število; povrnjena vrednost `0` pomeni, da je kanal zaprt in izpraznjen, ali pa da je `limit` sam po sebi nič. `close` ustavi sprejemanje novih vrednosti in z `SendError` prebudi blokiranega pošiljatelja.

### Napake

`TryLockError::WouldBlock` pomeni, da ključanje brez blokiranja ni uspelo. `TryAcquireError` loči `Closed` in `NoPermit`; `ClosedError` pomeni, da je semafor zaprt. `TryRecvError` loči `Empty` in `Closed`; `RecvError` pomeni, da je enovrednostni kanal zaprt. `SendError<T>` in `TrySendError<T>` zadržita vrednost, ki se ni dala poslati; slednji loči `Full` in `Closed` ter ponuja `into_inner`.
