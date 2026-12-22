[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Gweithredion cydlynu un craidd hio, sy'n gorchuddio gwialen, gwialen darllenysgrifennu, semaphore, hysbyseb a dwy fath o sianel.

Mae pob gornell OS ar y runtime yn dal craidd gweithredu ar wahân; nid yw'r gweithredion byth yn cael eu rhannu rhwng gornell, felly mae'r holl statys yn cael ei dal gan gelloedd arferol, heb unrhyw gyfeiriadau atomig ar y llwybr poeth. Mae arhoswyr y gwialen, gwialen darllenysgrifennu, semaphore, hysbyseb a sianel lluosog gynhyrchwr yn gosod nodynnau ar stack y galwyr ac yn eu cysylltu mewn cadwyn rhyngddodol; nid yw oedi, gwythru na chynslo'n rhannu cof. Dim ond am un statys rhannol y mae sianel un gwerth yn rhannu `Rc`. Ar rhyddhau adnoddau, rhoir y feddiant yn uniongyrchol at ben y ciwr – dim digysglym na gwythriadau coll.

## Pwyntiau dylunio

- Diogelwch canslo: wrth i `select` neu amserterfyn adael Perygwr arosol, tynnir y nodyn yn gywir; bydd yr arhosydd sydd wedi cael y feddiant yn dychwelyd yr adnodd a pharhau i wyythro arhoswyr diweddariol.
- Blaenoriaeth y ysgrifennydd: pan fo ciwr y gwialen darllenysgrifennu yn anwag, nid yw darllenyddion newydd yn cysylltu, gan atal llif parhaus o ddarllenyddion rhag hynnu'r ysgrifennydd.
- Llenwi rannol: gall gadael unwaith o semaphore gannog cyfannol galw pen y ciwr yn rhannol, gyda'r caniatâd sy'n weddill ar gyfer yr olwyn nesaf; ni chaiff drefn na chaniatâd eu colli.
- Buffer diweddynol: nid yw sianel lluosog gynhyrchwr un defnyddiwr yn cael ei rhannu hyd yn oed ar y cyntaf anfon, yn tyfu i'r cymwysedd a ofannu, ac yn cywasgu'n awtomatig ar ôl defnydd isel yn hir.

## Trefn ffeiliau

| Ffeil                   | Cynnwys                                                                                    |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Crynodeb lefel y pecyn, allanfyddiadau cyhoeddus a nodyn arhosi rhannol.                   |
| `src/error.rs`          | Mathau gwall atal, caniatâd a sianel.                                                      |
| `src/mutex.rs`          | Gwialen, gwarcheid gwialen a Perygwr arhosi.                                               |
| `src/rwlock.rs`         | Gwialen darllenysgrifennu, gwarcheid darllen, gwarcheid ysgrifennu a pherygwyr arhosi dau. |
| `src/sem.rs`            | Semaphore cyfrifol, fentiant caniatâd a Perygwr arhosi.                                    |
| `src/notify.rs`         | Hysbyseb unwaith a diffodd.                                                                |
| `src/oneshot.rs`        | Sianel un gwerth.                                                                          |
| `src/mpsc.rs`           | Sianel lluosog gynhyrchwr un defnyddiwr â chymwysedd.                                      |
| `examples/sync_core.rs` | Dangos y chwe gweithredyn ar gyd-destun un craidd.                                         |

## Defnydd a rhyngwyneb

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

Mae'r dangos yn gweithredu ar un craidd penodol, gyda allbwn `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Rhyngwyneb

### Gwialen

Mae `Mutex<T>` yn darparu `new`, `try_lock`, `lock`, `is_locked`, `get_mut` a `into_inner`. Mae `lock` yn dychwelyd `MutexLockFut`; mae arhoswyr yn cael eu trefnu'n FIFO. Mae `MutexGuard` yn gweithredu `Deref` a `DerefMut`, ac wrth ddadleoli rhoddir y gwialen at ben y ciwr. Mae `Mutex` hefyd yn gweithredu `Default`, `From<T>` a `Debug`.

### Gwialen darllenysgrifennu

Mae `RwLock<T>` yn darparu `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` a `into_inner`. Mae `RwLockReadFut` a `RwLockWriteFut` yn cynhyrchu `RwLockReadGuard` a `RwLockWriteGuard` yn eu tro. Pan fo'r ciwr yn anwag, nid yw darllenyddion newydd yn cysylltu; ar rhyddhau gwialen ysgrifennu, gwythryddir darllenyddion cefndrol pen y ciwr mewn un cam.

### Semaphore

Mae `Semaphore::new` yn creu semaphore, gyda chymwysedd uchaf o `MAX_PERMIT`. Mae `acquire(n)` yn dychwelyd `AcquireFut`; mae arhoswyr yn cael eu trefnu'n FIFO. Mae `try_acquire(n)` yn dychwelyd `SemaphorePermit` neu `TryAcquireError` yn syth. Mae `add_permit`, `forget_permit`, `available_permit`, `is_closed` a `close` yn rheoli nifer y caniatâd a statys cau. Mae `SemaphorePermit` yn darparu `cnt`, `forget`, `split` a `merge`, ac wrth ddadleoli caiff y caniatâd ei dychwelyd yn awtomatig.

### Hysbyseb

Mae `Notify` yn darparu `new`, `notified`, `notify_one` a `notify_waiter_li`. Mae `notify_one` yn gwythru arhosydd pen y ciwr; pan na bai arhosydd, storir hysbyseb nesaf. Mae `notify_waiter_li` yn diffodd i arhoswyr a oedd ar y ciwr ar amser y galw. Mae `Notified` yn gweithredu `Future<Output = ()>`, ac mae `enable` yn cofrestru ymlaen llaw heb roi gwythydd.

### Sianel un gwerth

Mae `oneshot::channel::<T>()` yn dychwelyd `(Sender<T>, Receiver<T>)`. Mae `Sender::send` yn defnyddio ei hun ac yn ysgrifennu'r unig werth; mae `is_closed` a `closed` yn ymchwilio neu'n aros am gau'r derbynnydd. Mae `Receiver` ei hun yn `Future<Output = Result<T, RecvError>>`, ac mae `try_recv` a `close` yn ffurfio llwybr cydlynu.

### Sianel lluosog gynhyrchwr un defnyddiwr

Mae `mpsc::channel::<T>(cap)` yn dychwelyd `Sender<T>` a gellir ei gopi a `Receiver<T>` unigol; rhaid i `cap` fod yn fwy na sero.

Mae `Sender` yn darparu `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` a `max_capacity`. Nid yw'r buffer yn cael ei rhannu hyd yn oed ar y cyntaf anfon, yn tyfu yn ôl ei angen i `cap`; pan fo'r slotau wedi'u defnyddio, mae `send` yn dychwelyd `SendFut`, gan oedi'r anfonwr yn FIFO.

Mae `Receiver` yn darparu `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` a `max_capacity`. Mae `recv_many(out, limit)` yn cludo hyd at `limit` gwerth mewn un cam a dychwelyd y nifer; mae dychwelyd `0` yn golygu bod y sianel wedi cau ac ei gwacáu, neu bod `limit` ei hun yn sero. Mae `close` yn oedi gwerthoedd newydd, ac yn gwythru anfonwyr atal gyda `SendError`.

### Gwallau

Mae `TryLockError::WouldBlock` yn golygu gwall ar alu gwialen anghydgynnil. Mae `TryAcquireError` yn gwahaniaethu rhwng `Closed` a `NoPermit`; mae `ClosedError` yn golygu bod y semaphore wedi cau. Mae `TryRecvError` yn gwahaniaethu rhwng `Empty` a `Closed`; mae `RecvError` yn golygu bod y sianel un gwerth wedi cau. Mae `SendError<T>` a `TrySendError<T>` yn cadw'r gwerth nad oedd yn cael ei anfon; mae'r olaf yn gwahaniaethu rhwng `Full` a `Closed`, ac yn darparu `into_inner`.
