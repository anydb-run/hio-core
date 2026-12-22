[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio egymagos szinkronizációs primitívjei, amelyek lefedik a mutexet, az olvasó-író zárat, a szemaforokat, az értesítést és két csatornatípust.

Futásidőben minden operációs rendszer szál kizárólagosan egy végrehajtási magot foglal el, a primitívek soha nem osztoznak szálak között, ezért az összes állapotot egyszerű cellák hordozzák, és a forró útvonalon nincsenek atomi utasítások. A mutex, az olvasó-író zár, a szemafor, az értesítés és a többtermelős csatorna várakozói a hívó fél vermére teszik a csomópontot, és felfűzik egy intruzív láncolt listára; a felfüggesztés, az ébresztés és a visszavonás nem foglal memóriát. Az egyértékű csatorna csak egy megosztott állapothoz foglal `Rc`-t. Erőforrás felszabadításakor a tulajdonjogot közvetlenül a sor elejének adjuk át, így elkerüljük a csordaébresztést, és nem veszítünk ébresztést sem.

## Tervezési alapelvek

- Törlésbiztonság: amikor a `select` vagy egy időtúllépés eldob egy várakozó Future-t, pontosan kiveszi a láncból; az a várakozó, amely már megkapta a tulajdonjogot, visszaadja az erőforrást, és tovább ébreszti a következő várakozókat.
- Íróprioritás: amint az olvasó-író zár sora nem üres, az új olvasók már nem előznek be, így elkerülhető, hogy a folyamatos olvasói áradat éheztesse az írókat.
- Részleges kitöltés: egy szemafor-felszabadítás először kielégítheti a sor elején várakozó részleges kérését, a fennmaradó engedélyeket a következő körre hagyva; sem a sorrend, sem az engedély nem vész el.
- Késleltetett pufferelés: a többtermelős egyfogyasztós csatorna csak az első küldéskor foglal, az igényelt kapacitásig növekszik, és hosszan tartó alacsony kihasználtság után automatikusan zsugorodik.

## Fájlelrendezés

| Fájl                    | Tartalom                                                                        |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Crate-szintű áttekintés, nyilvános exportok és megosztott várakozó csomópontok. |
| `src/error.rs`          | A zárolás, az engedélyek és a csatornák hibatípusai.                            |
| `src/mutex.rs`          | Mutex, mutex-őr és várakozó Future.                                             |
| `src/rwlock.rs`         | Olvasó-író zár, olvasóőr, íróőr és két várakozó Future.                         |
| `src/sem.rs`            | Számláló szemafor, engedélybérlet és várakozó Future.                           |
| `src/notify.rs`         | Egyszeri és szórásos értesítés.                                                 |
| `src/oneshot.rs`        | Egyértékű csatorna.                                                             |
| `src/mpsc.rs`           | Korlátos többtermelős egyfogyasztós csatorna.                                   |
| `examples/sync_core.rs` | Demó mind a hat primitív futtatására egymagos kontextusban.                     |

## Használat és interfész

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

A demó determinisztikus egymagos környezetben fut, kimenete: `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interfész

### Mutex

A `Mutex<T>` biztosítja a `new`, `try_lock`, `lock`, `is_locked`, `get_mut` és `into_inner` metódusokat. A `lock` `MutexLockFut`-ot ad vissza; a várakozók FIFO-sorrendben állnak sorba. A `MutexGuard` implementálja a `Deref` és `DerefMut` traitet, és megszűnésekor a zárat a sor elejének adja át. A `Mutex` emellett implementálja a `Default`, `From<T>` és `Debug` traitet.

### Olvasó-író zár

A `RwLock<T>` biztosítja a `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` és `into_inner` metódusokat. A `RwLockReadFut` és a `RwLockWriteFut` rendre `RwLockReadGuard`-ot és `RwLockWriteGuard`-ot ad. Amikor a sor nem üres, az új olvasók már nem előznek be; az írózár elengedésekor egyszerre engedjük át a sor elején álló összefüggő olvasókat.

### Szemafor

A `Semaphore::new` létrehozza a szemafort; az engedélyek felső korlátja `MAX_PERMIT`. Az `acquire(n)` `AcquireFut`-ot ad vissza; a várakozók FIFO-sorrendben jutnak engedélyhez. A `try_acquire(n)` azonnal `SemaphorePermit`-et vagy `TryAcquireError`-t ad vissza. Az `add_permit`, `forget_permit`, `available_permit`, `is_closed` és `close` kezelik az engedélyek számát és a lezárt állapotot. A `SemaphorePermit` biztosítja a `cnt`, `forget`, `split` és `merge` metódusokat, és megszűnésekor automatikusan visszaadja az engedélyt.

### Értesítés

A `Notify` biztosítja a `new`, `notified`, `notify_one` és `notify_waiter_li` metódusokat. A `notify_one` felébreszti a sor elején álló várakozót; ha nincs várakozó, eltárol egy engedélyt. A `notify_waiter_li` szórásos ébresztést végez a híváskor már sorban álló várakozók számára. A `Notified` implementálja a `Future<Output = ()>`-t; az `enable` ébresztő nélkül is lehetővé teszi az előzetes regisztrációt.

### Egyértékű csatorna

Az `oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)`-t ad vissza. A `Sender::send` elfogyasztja önmagát, és beírja az egyetlen értéket; az `is_closed` és a `closed` lekérdezi, illetve megvárja a fogadó oldal lezárását. A `Receiver` maga egy `Future<Output = Result<T, RecvError>>`; a `try_recv` és a `close` alkotja a szinkron útvonalat.

### Többtermelős egyfogyasztós csatorna

Az `mpsc::channel::<T>(cap)` klónozható `Sender<T>`-t és egyetlen `Receiver<T>`-t ad vissza; a `cap`-nek nullánál nagyobbnak kell lennie.

A `Sender` biztosítja a `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` és `max_capacity` metódusokat. A puffer csak az első küldéskor foglalódik, és szükség szerint a `cap` értékig növekszik; ha a slotok elfogynak, a `send` `SendFut`-ot ad vissza, és a küldőket FIFO-sorrendben felfüggeszti.

A `Receiver` biztosítja a `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` és `max_capacity` metódusokat. A `recv_many(out, limit)` egy lépésben legfeljebb `limit` értéket mozgat át, és visszaadja a számukat; a `0` érték azt jelzi, hogy a csatorna lezárult és kiürült, vagy hogy maga a `limit` nulla. A `close` leállítja az új értékek fogadását, és `SendError`-ral ébreszti fel a blokkolt küldőket.

### Hibák

A `TryLockError::WouldBlock` a nem blokkoló zárolás sikertelenségét jelzi. A `TryAcquireError` megkülönbözteti a `Closed` és a `NoPermit` esetet; a `ClosedError` a szemafor lezárását jelzi. A `TryRecvError` megkülönbözteti az `Empty` és a `Closed` esetet; a `RecvError` az egyértékű csatorna lezárását jelzi. A `SendError<T>` és a `TrySendError<T>` megőrzik a nem elküldhető értéket; utóbbi megkülönbözteti a `Full` és a `Closed` esetet, és biztosítja az `into_inner` metódust.
