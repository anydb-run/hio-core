[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio vienkodža sinhhronizācijas primitīvas, kas aptver mutesa blokus, lasīšanas-rakstīšanas blokus, semaforus, paziņojumus un divu veidu kanālus.

Darbinājuma laikā katram operētājsistēmas pavedienam ir ekskluzīvi viens izpildes kodis, un primitīvas nekad netiek koplietotas starp pavedieniem, tāpēc viss stāvoklis tiek pildīts ar parastām šūnām, un karajā ceļā nav atomāro komandu. Mutesa bloku, lasīšanas-rakstīšanas bloku, semaforu, paziņojumu un daudzproducentu kanālu gaidītāji izvieto mezglus saucēja stosā un pievieno tos intruzīvajai saistītajai sarakstei; apturēšana, modināšana un atcelšana nesadaļo atmiņu; vienvērtības kanāls sadala `Rc` tikai vienam kopīgajam stāvoklim. Atbrīvojot resursus, īpašumtiesības tiek tieši pārdotas rindas sākumam — neizraisot dūmu efektu, nezaudējot modinājumu.

## Disainas pamatprincipi

- Atcelšanas drošums: kad `select` vai laika limitācija atmet gaidāmo `Future`, tas tiek precīzi noņemts no sarakstes; gaidītājs, kurš jau ir guvis īpašumtiesības, atdod resursus un turpina modināt nākamos gaidītājus.
- Rakstītāja prioritāte: tiklīdz lasīšanas-rakstīšanas bloka rinda nav tukša, jauni lasītāji vairs neielīdosies, tādējādi izvairās no tā, ka pastāvīga lasītāju plūsma izsalkina rakstītāju.
- Daļēja aizpildīšana: viena semafora atbrīvošana vispirs var apmierināt rindas sākuma gaidītāja daļējo pieprasījumu, atlikušās licences tiek atstātas nākamajam kārtem, ne secība, ne licences netiek zaudētas.
- Aizkavēta buferizācija: daudzproducentu vienkonsumenta kanāls tiek sadalīts tikai pie pirmā sūtījuma, augot līdz pieprasītajai kapacitātei, un pēc ilgas zemas izmantošanas automātiski sarauj.

## Failu izkārtojums

| Fails                   | Saturs                                                                                               |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Pakas līmeņa kopsavilkums, publiskās eksporti un kopīgie gaidīšanas mezgli.                          |
| `src/error.rs`          | Bloku, licenču un kanālu kļūdu tipi.                                                                 |
| `src/mutex.rs`          | Mutesa bloks, mutesa sargātājs un gaidīšanas `Future`.                                               |
| `src/rwlock.rs`         | Lasīšanas-rakstīšanas bloks, lasīšanas sargātājs, rakstīšanas sargātājs un divi gaidīšanas `Future`. |
| `src/sem.rs`            | Skaitļa semafori, licenču nomas līgums un gaidīšanas `Future`.                                       |
| `src/notify.rs`         | Viena reiza un platrīta paziņojumi.                                                                  |
| `src/oneshot.rs`        | Vienvērtības kanāls.                                                                                 |
| `src/mpsc.rs`           | Ierobežots daudzproducentu vienkonsumenta kanāls.                                                    |
| `examples/sync_core.rs` | Demonstrācija, kā darbināt visus sešus primitīvus vienkodža kontekstā.                               |

## Lietošana un saskarne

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

Demonstrācija tiek izpildīta deterministiskā vienkodža vidē, izeja ir `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Saskarne

### Mutesa bloks

`Mutex<T>` piedāvā `new`, `try_lock`, `lock`, `is_locked`, `get_mut` un `into_inner`. `lock` atgriež `MutexLockFut`, gaidītāji rindo pēc FIFO principa; `MutexGuard` implementē `Deref` un `DerefMut`, un destruktori nodod bloku rindas sākumam. `Mutex` papildus implementē `Default`, `From<T>` un `Debug`.

### Lasīšanas-rakstīšanas bloks

`RwLock<T>` piedāvā `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` un `into_inner`. `RwLockReadFut` un `RwLockWriteFut` attiecīgi rada `RwLockReadGuard` un `RwLockWriteGuard`. Ja rinda nav tukša, jauni lasītāji vairs neielīdosies, un atbrīvojot rakstīšanas bloku, vienā reizā tiek atlaisti rindas sākuma secīgie lasītāji.

### Semafori

`Semaphore::new` izveido semaforu, licenšu ierobežojums ir `MAX_PERMIT`. `acquire(n)` atgriež `AcquireFut`, gaidītāji iegūst pēc FIFO principa; `try_acquire(n)` nekavējoties atgriež `SemaphorePermit` vai `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` un `close` pārvalda licenču skaitu un aizvērtības stāvokli. `SemaphorePermit` piedāvā `cnt`, `forget`, `split` un `merge`, un destruktori automātiski atgriež licenci.

### Paziņojumi

`Notify` piedāvā `new`, `notified`, `notify_one` un `notify_waiter_li`. `notify_one` modina rindas sākuma gaidītāju, ja nav gaidītāju, saglabā nākamo licenci; `notify_waiter_li` platrīti modina gaidītājus, kas jau ir rindā piezvanīšanas brīdī. `Notified` implementē `Future<Output = ()>`, `enable` var iepriekš reģistrēt, nesniedzot modinātāju.

### Vienvērtības kanāls

`oneshot::channel::<T>()` atgriež `(Sender<T>, Receiver<T>)`. `Sender::send` patērē sevi un raksta vienīgo vērtību, `is_closed` un `closed` va vai gaida saņemšanas gala aizvērtību. `Receiver` pats ir `Future<Output = Result<T, RecvError>>`, `try_recv` un `close` veido sinhrono ceļu.

### Daudzproducentu vienkonsumenta kanāls

`mpsc::channel::<T>(cap)` atgriež kopējamu `Sender<T>` un vienīgo `Receiver<T>`, `cap` ir jābūt lielākam par nulli.

`Sender` piedāvā `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` un `max_capacity`. Buferis tiek sadalīts tikai pie pirmā sūtījuma, augot pēc nepieciešamības līdz `cap`; kad sloti ir izsmelti, `send` atgriež `SendFut`, apturēdams sūtītājus pēc FIFO principa.

`Receiver` piedāvā `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` un `max_capacity`. `recv_many(out, limit)` vienā reizā pārvieto ne vairāk kā `limit` vērtības un atgriež to skaitu; atgriešana `0` nozīmē, ka kanāls ir aizvērts un iztukšots, vai `limit` pats ir nulle. `close` apstāj jaunu vērtību saņemšanu un ar `SendError` modina bloķētos sūtītājus.

### Kļūdas

`TryLockError::WouldBlock` norāda, ka neblokējošs bloks ir neizdevies. `TryAcquireError` atšķir `Closed` no `NoPermit`, `ClosedError` norāda, ka semafori ir aizvērti. `TryRecvError` atšķir `Empty` no `Closed`, `RecvError` norāda, ka vienvērtības kanāls ir aizvērts. `SendError<T>` un `TrySendError<T>` saglabā vērtību, kuru nevarēja nosūtīt, otrajā gadījumā atšķir `Full` no `Closed` un piedāvā `into_inner`.
