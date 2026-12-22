[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio-ren nukleo-sinpleko sinkronizazio-primitiboak; mutxu-blokeoa, irakurri-idazteko blokeoa, semaforoa, jakinarazpena eta bi motatako kanala barne.

Erabilerako unean, eragiketa-sistemako hode bakoitzek exekuzio-nukleo bakar bat jabetzen du, eta primitiboak inoiz ez dira hodeen artean partekatzen; beraz, guztizko egoera oinarrizko gelaxkek eramate dute, eta bide hotzean ez dago aginte atomikorik. Mutxu-blokeoa, irakurri-idazteko blokeoa, semaforoa, jakinarazpena eta produktore anitzeko kanala itxaraitzen dutenek nodoak deitzen dutenaren pilean kokatzen dituzte, lotura intrusiboko ilaran. Geldiarazteak, pizketak eta utziz-egiteak ez dute memoria esleitzen; balio-sinpleko kanalak `Rc` bakarra esleitzen du partekatutako egoera baten alde. Baliabidea askatzean, jabetza zuzenean ilararen buruari ematen zaio, ez da pizketa-elkartea eta ez du pizketa galdirik.

## Diseinu-gakoak

- Utzi-segurtasuna: `select` edo denbora-mugak itxararazten ari den `Future`a baztertzen duenean, zehazki lotura desegin egiten da; jabetza lortu duen itxarailuak baliabidea itzultzen du eta jarraipeneko itxarailuak pizten jarraitzen du.
- Idazle-prioritatea: irakurri-idazteko blokeoaren ilara ez-bakarrik badu, irakurle berriak ez dute ilara gainditzen, irakurle-zeru jarraituak idazleak izurzi dezadan saihesteko.
- Betzera partziala: semaforoaren askatze batek ilararen buruko itxarailuaren eskaera parte bat lehenbetiko betetzen du, gainerako baimenak hurrengo birari uzten zaizkio; ordena zein baimenak ez dira galtzen.
- Tamaina bideratua: produktore anitzeko eta kontsumodun bakarreko kanala lehenbidaltzean esleitzen da, eta gaitasun-eskaera handia arte hazi egiten da; erabilera baxu luzatua izan ondoren, automatikoki txikitzen da.

## Fitxategi-antolaketa

| Fitxategia              | Edukia                                                                                           |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Pakete-mailako ikuspegia, esportazio publikoak eta itxarailu-nodo partekatua.                    |
| `src/error.rs`          | Blokeo, baimen eta kanalen errore-tipoak.                                                        |
| `src/mutex.rs`          | Mutxu-blokeoa, mutxu-zaindariak eta itxararazteko `Future`ak.                                    |
| `src/rwlock.rs`         | Irakurri-idazteko blokeoa, irakurli-zaindariak, idazle-zaindariak eta bi itxararazteko `Future`. |
| `src/sem.rs`            | Zenbatutako semaforoa, baimen-lizentziak eta itxararazteko `Future`ak.                           |
| `src/notify.rs`         | Bakartzeko eta zabaldu-azalera jakinarazpenak.                                                   |
| `src/oneshot.rs`        | Balio-sinpleko kanala.                                                                           |
| `src/mpsc.rs`           | Mugatutako produktore anitzeko eta kontsumodun bakarreko kanala.                                 |
| `examples/sync_core.rs` | Sei primitibo guztiak nukleo-sinpleko testuinguruan exekutatzen dituen erakusketa.               |

## Erabilera eta interfazea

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

Erakusketa nukleo-sinple deterministan exekutatzen da, irteera hau izanik: `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interfazea

### Mutxu-blokeoa

`Mutex<T>`-k `new`, `try_lock`, `lock`, `is_locked`, `get_mut` eta `into_inner` eskaintzen ditu. `lock`-ek `MutexLockFut` itzultzen du; itxarailuak FIFO ilaran jarri. `MutexGuard`-k `Deref` eta `DerefMut` betetzen ditu, desegiterakoan blokeoa ilararen buruari emanez. `Mutex`-ak `Default`, `From<T>` eta `Debug` ere betetzen ditu.

### Irakurri-idazteko blokeoa

`RwLock<T>`-k `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` eta `into_inner` eskaintzen ditu. `RwLockReadFut` eta `RwLockWriteFut`-k beren `RwLockReadGuard` eta `RwLockWriteGuard` sortzen dituzte. ilara ez-bakarrik badu, irakurle berriak ez dute ilara gainditzen; idazle-blokeoa askatzean, ilararen buruko irakurle jarraien talde bat pasatzen da.

### Semaforoa

`Semaphore::new`-ek semaforoa sortzen du, baimen-ceila `MAX_PERMIT`. `acquire(n)`-k `AcquireFut` itzultzen du; itxarailuak FIFO ordenean lortzen dute. `try_acquire(n)`-k berehala `SemaphorePermit` edo `TryAcquireError` itzultzen du. `add_permit`, `forget_permit`, `available_permit`, `is_closed` eta `close`-ek baimen-zenbakia eta itxita-egoera kudeatzen dituzte. `SemaphorePermit`-k `cnt`, `forget`, `split` eta `merge` eskaintzen ditu, eta desegiterakoan baimena automatikoki itzultzen du.

### Jakinarazpena

`Notify`-k `new`, `notified`, `notify_one` eta `notify_waiter_li` eskaintzen ditu. `notify_one`-k ilararen buruko itxarailua pizten du; itxarailurik ez dagoenean, baimen bat gordetzen du hurrengoerako. `notify_waiter_li`-k deialdi-unean ilaran zeuden itxarailu guztiak pizten dituen jakinarazpen zabaldu-azalera. `Notified`-k `Future<Output = ()>` betetzen du, eta `enable`-k piztaile berik eman gabe aurretik izena ematea ahalbidetzen du.

### Balio-sinpleko kanala

`oneshot::channel::<T>()`-k `(Sender<T>, Receiver<T>)` itzultzen du. `Sender::send`-k bere burua kontsumitzen du eta balio bakarra idazten du; `is_closed` eta `closed` jasotzailea itxita dagoen egiaztatzeko edo itxararazteko balio dituzte. `Receiver`-k berez `Future<Output = Result<T, RecvError>>` betetzen du, eta `try_recv` eta `close` bide sinkronikoak osatzen dituzte.

### Produktore anitzeko eta kontsumodun bakarreko kanala

`mpsc::channel::<T>(cap)`-k klonagarri `Sender<T>` eta `Receiver<T>` bakarra itzultzen ditu; `cap` nulutik handiagoa izan behar da.

`Sender`-k `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` eta `max_capacity` eskaintzen ditu. Tamaina lehenbidean esleitzen da, eta behar izanik `cap` arte hazi egiten da; posizioak agortzean `send`-ek `SendFut` itzultzen du, eta bidaltzailea FIFO ordenean geldiarazten da.

`Receiver`-k `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` eta `max_capacity` eskaintzen ditu. `recv_many(out, limit)`-k gehienez `limit` balio bat eramaten du eta kopurua itzultzen du; `0` itzultzea kanal itxita eta hustuta dagoela, edo `limit` bera nulua dagoela adierazten du. `close`-k balio berrien jaso egitea gelditzen du, eta blokeaturiko bidaltzaileak `SendError` bidez pizten ditu.

### Erroreak

`TryLockError::WouldBlock`-k blokeo ez-blokeoa huts egin duela adierazten du. `TryAcquireError`-k `Closed` eta `NoPermit` bereizten ditu, eta `ClosedError`-k semaforoa itxita dagoela adierazten du. `TryRecvError`-k `Empty` eta `Closed` bereizten ditu, eta `RecvError`-k balio-sinpleko kanala itxita dagoela adierazten du. `SendError<T>` eta `TrySendError<T>` ez-biditako balia gordetzen dute; azkenak `Full` eta `Closed` bereizten ditu, eta `into_inner` eskaintzen du.
