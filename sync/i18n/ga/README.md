[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Príomhghéartha síncráitiacha aon-chroí hio, a ghlacann le cluaise múchta, glasanna léamh-scríbe, semafóirí, fógraíocht agus dhá chineál cnáil.

Sa rith, ghlacann gach léine córais oibriúcháin croí rith ar leith, agus ní roghnaítear na príomhghéartha riamh trasna na léintí; mar sin glanann cinnéil ginearálta ar staid iomlán, agus níl aon treoisín uathair ar an gcoshán te. Cuirtear nósanna na n-iontasóirí do chlaíse múchta, do ghlais léamh-scríbe, do sheamfóir, do fhógraíocht agus do chnl iolraí-táirgeadaí ar stac an ghlaoigh agus nua-ordaithe i sluaire iongreamaithe; ní dháiltear meabhair ar gáire, claith ná ceal. Ní dháiltear `Rc` don chnl aon-phuimic ach do staid choiteann amháin. Nuair a scaoiltear acmhainní, cuirtear an ceannas go díreach ar cheann na hairim — gan trompáil mhór, gan claith caillte.

## Pointí dearúcháin

- Sábháil an cheala: nuair a chaithtear Future ina iontas le `select` nó le timíriú, baintear ón sluaire go beacht; má ghlac an t-iontasóir an ceannas, aisghearrfaidh sé an acmhainn agus leanfaidh sé ag claoth na n-iontasóirí eile.
- Príomhacht don scríbhneoir: nuair a bhíonn ceo an ghlasa léamh-scríbe ar cheart ann, ní chuirfidh léitheoir nua os cionn, chun scríbhneoir a chur amach ó shruth léitheoirí leanúnacha a sheachaint.
- Lúiadh páirteach: is féidir le seachadadh amháin den sheamfóir páirt den iarratas ó cheann na hairim a shásamh, agus scaoiltear na ceaduithe sosa don chur eile; ní chailleann nua-ordú ná ceadú riamh.
- Buaf moillte: ní dháiltear an cnáil iolraí-táirgeadaí, aon-chustaiméara ach ar an gcéad seachad; méadaíonn sí go dtí an toilleadh iarrtha, agus lúithíonn sí go huathoibríoch i ndiaidh tréimhsí úsáide ísle fada.

## Socrú comhad

| Comhad                  | Ábhar                                                                               |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Achoimre leibhéal an phacáiste, asghearrtha poiblí agus nósanna iontasa choiteanna. |
| `src/error.rs`          | Cinn earráide do ghlasú, ceadú agus cnáil.                                          |
| `src/mutex.rs`          | Cluais múchta, cosantóir múchta agus Future iontasa.                                |
| `src/rwlock.rs`         | Glas léamh-scríbe, cosantóir léite, cosantóir scríbbe agus dhá Future iontasa.      |
| `src/sem.rs`            | Seamfóir áireamhach, leas ceadaithe agus Future iontasa.                            |
| `src/notify.rs`         | Fógra amháin agus fógra ar fud.                                                     |
| `src/oneshot.rs`        | Cnl aon-phuimic.                                                                    |
| `src/mpsc.rs`           | Cnl teoranta iolraí-táirgeadaí, aon-chustaiméara.                                   |
| `examples/sync_core.rs` | Taispeántas a rith ar gach ceann de na sé phríomhghéar ar chomhthéacs aon-chroí.    |

## Úsáid agus comhéadan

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

Ríomhfar an taispeántas ar aon-chroí cinnte, agus is é `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` an aschur.

## Comhéadan

### Cluais múchta

Soláthraíonn `Mutex<T>` `new`, `try_lock`, `lock`, `is_locked`, `get_mut` agus `into_inner`. Filleann `lock` `MutexLockFut`; cuimsíonn na hoiontasóirí de réir FIFO. Déanann `MutexGuard` cur chun cinn `Deref` agus `DerefMut`, agus seolann sé an cluais chuig ceann na hairim ag meath. Déanann `Mutex` cur chun cinn `Default`, `From<T>` agus `Debug` freisin.

### Glas léamh-scríbe

Soláthraíonn `RwLock<T>` `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` agus `into_inner`. Táirgeann `RwLockReadFut` agus `RwLockWriteFut` `RwLockReadGuard` agus `RwLockWriteGuard` ar leith. Nuair a bhíonn ceo an ghlasa ar cheart ann, ní chuirfidh léitheoir nua os cionn; ag scaoileadh an ghlasa scríbbe, seoltar na léitheoirí leanúnacha ó cheann na hairim i n-aon babháltach amháin.

### Seamfóir

Cruthaíonn `Semaphore::new` seamfóir, agus is é `MAX_PERMIT` an teorainn uachtair ceadaithe. Filleann `acquire(n)` `AcquireFut`; faigheann na hoiontasóirí de réir FIFO. Filleann `try_acquire(n)` `SemaphorePermit` nó `TryAcquireError` láithreach. Bainistíonn `add_permit`, `forget_permit`, `available_permit`, `is_closed` agus `close` líon na gceaduithe agus staid an dúnadh. Soláthraíonn `SemaphorePermit` `cnt`, `forget`, `split` agus `merge`; aisgharraítear ceaduithe go huathoibríoch ag meath.

### Fógraíocht

Soláthraíonn `Notify` `new`, `notified`, `notify_one` agus `notify_waiter_li`. Claithíonn `notify_one` an t-iontasóir ar cheann na hairim; nuair nach bhfuil aon iontasóir ann, stóráiltear ceadú aonair eile. Léimíonn `notify_waiter_li` gach iontasóir atá ar an gceo ag am an ghlaoigh. Déanann `Notified` cur chun cinn `Future<Output = ()>`; is féidir le `enable` iomráth roimh ré gan claothóir a sholáthar.

### Cnl aon-phuimic

Filleann `oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)`. Ithann `Sender::send` féin agus scríobhann sé an luach aonair; deimhneoidh `is_closed` agus `closed` an dúnmhacadh nó fanfaidh siad air. Is é `Receiver` féin `Future<Output = Result<T, RecvError>>`; is iad `try_recv` agus `close` an cosán shioncrónach.

### Cnl iolraí-táirgeadaí, aon-chustaiméara

Filleann `mpsc::channel::<T>(cap)` `Sender<T>` a d'fhéadfaí a chlónú agus `Receiver<T>` aonair; ní mór do `cap` a bheith níos mó ná nialas.

Soláthraíonn `Sender` `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` agus `max_capacity`. Ní dháiltear an bhufair ach ar an gcéad seachad; méadaíonn sé go dtí `cap` de réir na dírthe. Nuair a bhíonn gach sloc lán, filleann `send` `SendFut` agus gáireann an t-eisitheoir de réir FIFO.

Soláthraíonn `Receiver` `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` agus `max_capacity`. Iompraíonn `recv_many(out, limit)` go leor luachanna go dtí `limit` i n-aon babháltach amháin agus filleann sé an líon; ciallaíonn `0` go bhfuil an cnáil dúnta agus folamh, nó go bhfuil `limit` féin nialas. Stopann `close` glacadh luachanna nua, agus cloisíníonn sé na heisitheoirí atá gáireach le `SendError`.

### Earráidí

Ciallaíonn `TryLockError::WouldBlock` d'fhéalú glas neamhbhlocach. Idirghníomhaíonn `TryAcquireError` idir `Closed` agus `NoPermit`; ciallaíonn `ClosedError` go bhfuil an seamfóir dúnta. Idirghníomhaíonn `TryRecvError` idir `Empty` agus `Closed`; ciallaíonn `RecvError` go bhfuil an cnáil aon-phuimic dúnta. Coinníonn `SendError<T>` agus `TrySendError<T>` an luach nach raibh féidir a sheoladh; idirghníomhaíonn an dara ceann idir `Full` agus `Closed`, agus soláthraíonn sé `into_inner`.
