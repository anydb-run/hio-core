[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Karanînên heman-demiyê yên yek-kern ên hio, ku mutex, rwlock, sînyal, agahdarî û du cure kanal dihewînin.

Di dema karanînê de, her hêla pervegera pergala karûbarê yek karnîsa karanînê bi awayê serbixwe digire; karanînên heman-demiyê qet di navbera hêlan de nayên parvekirin, ji ber vê yekê hemû rewş bi xaneyên asayî tên girtin û di riya germ de fermanên atomî tune ne. Çavdêrên mutex, rwlock, sînyal, agahdarî û kanala pir-çêker guhêran li ser stoka bangaçerê dixin rêzikê têxer; rawestandin, vekirin û betal qet bîrê par naxwe. Kanala yek-nirx tenê ji bo yek rewşa parvekirî `Rc` dide. Dema çavkanî werin berdan, xwedîbûn rasterast dide serekeya rêzê, ne lêdana komekê çêdibe, ne jî vekirin winda dibe.

## Xalên sereke yên sêwirînê

- Betalbûn a ewle: dema `select` an derbasbûna demê Futureya çavdêrî xera dike, girêdan bi awayekî rast tê paqijkirin; çavdêrê ku xwedîbûnê girtiye çavkanî vedigere û ji berê ve çavdêrên paşê vedike.
- Bijandina nivîser: dema rêzika rwlock ne vala be, xwendekarên nû êdî di rêzê de nakevin, da ku rêza domdar a xwendekaran nivîserê ne bi rêyê bide.
- Dopana qismî: berdana yekcarî ya sînyalê dikare pêşî daxwaza qismî ya çavdêrê serekeya rêzê bicîh bîne, cesaretên mayî ji bo gerrê din tên hiştin, rêz û cesaret qet nayên windakirin.
- Bufera dereng: kanala pir-çêker yek-xwendekar tenê di navgihandina yekem de tê danîn, li gorî daxwazê heta kapasîteya xwestî mezin dibe, piştî karanîna kêm a dirêj bi xwe dakeve.

## Rêzkirina pelan

| Pel                     | Naver                                                                           |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Gotineya sereke ya pakêtê, derxistinên veqetandî û guhêrên çavdêriya parvekirî. |
| `src/error.rs`          | Cureyên xeletiyên quliffkirin, cesaret û kanal.                                 |
| `src/mutex.rs`          | Mutex, sêrê mutex û Futureya çavdêr.                                            |
| `src/rwlock.rs`         | Rwlock, sêrê xwendin, sêrê nivîsîn û du Futureyên çavdêr.                       |
| `src/sem.rs`            | Sînyala hejmarî, kirêya cesaretê û Futureya çavdêr.                             |
| `src/notify.rs`         | Agahdariya yekcarî û belavkirinî.                                               |
| `src/oneshot.rs`        | Kanala yek-nirx.                                                                |
| `src/mpsc.rs`           | Kanala pir-çêker yek-xwendekar bi sînor.                                        |
| `examples/sync_core.rs` | Dîmendana şeş karanînên heman-demiyê li ser mijarê yek-kern.                    |

## Bikaranîn û interfey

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

Dîmendana li ser yek-kernê diyarkirî pêk tê, encam `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` e.

## Interfey

### Mutex

`Mutex<T>` `new`, `try_lock`, `lock`, `is_locked`, `get_mut` û `into_inner` peyda dike. `lock` `MutexLockFut` vedigere, çavdêr bi rêya FIFO li rêzê diçin; `MutexGuard` `Deref` û `DerefMut` pêk tîne, dema tunebûnê quliffê dide serekeya rêzê. `Mutex` jî `Default`, `From<T>` û `Debug` pêk tîne.

### Rwlock

`RwLock<T>` `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` û `into_inner` peyda dike. `RwLockReadFut` û `RwLockWriteFut` bi rêz `RwLockReadGuard` û `RwLockWriteGuard` çêdikin. Dema rêzik ne vala be, xwendekarên nû di rêzê de nakevin; dema quliffa nivîsîn were berdan, xwendekarên li pey hev ên serekeya rêzê bi awayekî yekcarî derbas dibin.

### Sînyal

`Semaphore::new` sînyalekê çêdike, sînora jorîn a cesaretê `MAX_PERMIT` e. `acquire(n)` `AcquireFut` vedigere, çavdêr bi rêya FIFO digirin; `try_acquire(n)` bi awayekî rasterast `SemaphorePermit` an `TryAcquireError` vedigere. `add_permit`, `forget_permit`, `available_permit`, `is_closed` û `close` hejmara cesaretê û rewşa girtî dibinire. `SemaphorePermit` `cnt`, `forget`, `split` û `merge` peyda dike, dema tunebûnê bi xwe cesaretê vedigere.

### Agahdarî

`Notify` `new`, `notified`, `notify_one` û `notify_waiter_li` peyda dike. `notify_one` çavdêrê serekeya rêzê vedike, dema çavdêr nebin cesareta piştgirê li xwe dihêle; `notify_waiter_li` bi belavkirinê çavdêrên di wexta banga de li rêzê de vedike. `Notified` `Future<Output = ()>` pêk tîne, `enable` dikare bêya vekînerê li pêşî qeydkirinê bike.

### Kanala yek-nirx

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` vedigere. `Sender::send` xwe dixure û nirxa yekane dinivîse, `is_closed` û `closed` rewşa girtina aliyê wergirê dipirsin an çavdêrî dikin. `Receiver` xwe `Future<Output = Result<T, RecvError>>` ye, `try_recv` û `close` riya heman-demiyê pêk tînin.

### Kanala pir-çêker yek-xwendekar

`mpsc::channel::<T>(cap)` `Sender<T>`-ê ku dikare were nûvekirin û `Receiver<T>`-ê yekane vedigere, `cap` divê ji sifirê mezintir be.

`Sender` `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` û `max_capacity` peyda dike. Bufere tenê di navgihandina yekem de tê veqetandin, bi daxwazê heta `cap` mezin dibe; dema cih hatin dagirtin, `send` `SendFut` vedigere û çêkeran bi rêya FIFO rawestîne.

`Receiver` `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` û `max_capacity` peyda dike. `recv_many(out, limit)` heta `limit` nirxan bi carekî derdixe û hejmarê vedigere; vegirtina `0` tê wateya ku kanal hatiye girtin û valakiye, an `limit` xwe sifir e. `close` wergirtina nirxên nû rawestainedin û bi `SendError` çêkerên ku rawestane vedike.

### Xeletî

`TryLockError::WouldBlock` tê wateya ku quliffkirina ne-rastê rawestandî serkeft. `TryAcquireError` `Closed` û `NoPermit` ji hev cuda dike, `ClosedError` tê wateya ku sînyal hatiye girtin. `TryRecvError` `Empty` û `Closed` ji hev cuda dike, `RecvError` tê wateya ku kanala yek-nirx hatiye girtin. `SendError<T>` û `TrySendError<T>` nirxa ku nehat navgihandin diparêzin, ya duyem `Full` û `Closed` ji hev cuda dike û `into_inner` peyda dike.
