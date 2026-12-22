[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Bun-togalaan sioncronaidh aon-nùicle aig hio, a' còmhdach muineachan, blocaidhean leugh-sgrìobh, comharran, airisichean agus dà sheòrsa canal.

Ann am pròiseas aig an àm ruith, bidh gach snàithne siostam obrach a' gabhail aon chruth-tarraidh gu sònraichte; chan eil na togalaan a-riamh air an roinn eadar snàithnean, agus mar sin tha an staid gu lèir air a chumail ann an ceallan àbhaisteach, gun bheachdan atomach air na slighean taise. Tha bhaileadairean nan muineachan, nan blocaidhean leugh-sgrìobh, nan comharran, nan airisichean agus nan canail iomadh-thiodhaireach a' cur nan nodan air stac an gairteir ann an liosta ionnsaigheach; chan eil cur gu sìos, dèigh a bhriseadh no cur às a' dèanamh cuimhne sam bith. Tha an canal luach aonair a' toirt a-mach `Rc` airson staid cho-roinnte aon a-mhàin. Nuair a tha goireasan air an leigeal, thathar a' toirt seachad seilbh gu dìreach ris a' chiad aghaidh; chan eil seo a' cur air dèigh a h-uile duine aig aon àm, agus chan eil deasachadh air a chall.

## Puingean dealbhaidh

- Sàbhailteachd cuir às: nuair a thèid Future a bha a' feitheamh a chur às le `select` no dàimh, thathar a' toirt a-mach gu mionaideach bhon cheangal; bidh bhaileadair a gheibh seilbh a' tilleadh a' ghoireis agus a' leantainn le deasachadh nan bhaileadairean a leanas.
- Prìomhachd an sgrìobhadair: nuair a tha cìu a' bhoilg leugh-sgrìobh neo-fhalamh, chan eil luchd-leughadh ùra a' briseadh a-steach, a' seachnadh leantainneach sruth leughaichean a bhith a' creachadh an sgrìobhadair.
- Lìonadh pàirteach: faodaidh leigeas aon chomharra na feumalachd phàirteach den bhaileadair aig a' chiad aghaidh a shàsachadh an toiseach, agus an chead a dh'fheumas a-rèir air a chumail airson an ath-chuairt; chan eil òrdugh no chead air an call.
- Bùfar mu dheireadh: chan eil canal iomadh-thiodhaireach singil-teachdaire a' toirt a-mach ach air a' chiad chur thar; bidh e a' fàs gu crìoch an comas a thathar a' faighneachd; nuair a tha cleachdadh ìosal airson ùine fhada, bidh e a' laighe gu fèin-ghnìomhach.

## Rèiteachadh nan faidhl

| Faidhl                  | Susbaint                                                                                   |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Geàrr-chunntas pacaid, seachdadh poblach agus nodan a bha a' feitheamh a tha air an roinn. |
| `src/error.rs`          | Seòrsaichean mearachdan airson blocaidh, chead agus canail.                                |
| `src/mutex.rs`          | Muineachan, dìon muineach agus Future a bha a' feitheamh.                                  |
| `src/rwlock.rs`         | Blocaidh leugh-sgrìobh, dìon leugh, dìon sgrìobh agus dà Future a bha a' feitheamh.        |
| `src/sem.rs`            | Comharra àireamhach, seilbh chead agus Future a bha a' feitheamh.                          |
| `src/notify.rs`         | Airis aon-thursan agus airis bruidhneachd.                                                 |
| `src/oneshot.rs`        | Canal luach aonair.                                                                        |
| `src/mpsc.rs`           | Canal iomadh-thiodhaireach singil-teachdaire le crìoch.                                    |
| `examples/sync_core.rs` | Taisbeanadh a' ruith na sia togalan uile ann an co-theacs aon-nùicle.                      |

## Cleachdadh is eadar-ghnìomh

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

Bidh an taisbeanadh a' ruith air aon-nùicle dheimhinneach, le toradh `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Eadar-ghnìomh

### Muineachan

Tha `Mutex<T>` a' toirt seachad `new`, `try_lock`, `lock`, `is_locked`, `get_mut` agus `into_inner`. Tha `lock` a' tilleadh `MutexLockFut`, agus tha bhaileadairean a' cur an còmhraidh a-rèir FIFO; tha `MutexGuard` a' cur an gnìomh `Deref` is `DerefMut`, a' toirt seachad a' bhoilg ris a' chiad aghaidh nuair a thèid a dhhèantachadh. Tha `Mutex` cuideachd a' cur an gnìomh `Default`, `From<T>` is `Debug`.

### Blocaidh leugh-sgrìobh

Tha `RwLock<T>` a' toirt seachad `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` agus `into_inner`. Tha `RwLockReadFut` is `RwLockWriteFut` a' toirt seachad `RwLockReadGuard` is `RwLockWriteGuard` fa chomharrach. Nuair a tha an cìu neo-fhalamh, chan eil luchd-leughadh ùra a' briseadh a-steach; nuair a thèid a' bhoilg sgrìobh a leigeal, thathar a' leigeil a-mach luchd-leughadh leantainneach aig a' chiad aghaidh aig aon àm.

### Comharra

Tha `Semaphore::new` a' cruthachadh comharra, le `MAX_PERMIT` mar a' charbad as àirde. Tha `acquire(n)` a' tilleadh `AcquireFut`, agus tha bhaileadairean a' faighinn a-rèir FIFO; tha `try_acquire(n)` a' tilleadh `SemaphorePermit` no `TryAcquireError` sa bhad. Tha `add_permit`, `forget_permit`, `available_permit`, `is_closed` agus `close` a' stiùireadh àireamh chead is staid dhùnaidh. Tha `SemaphorePermit` a' toirt seachad `cnt`, `forget`, `split` agus `merge`, a' tilleadh chead gu fèin-ghnìomhach nuair a thèid a dhhèantachadh.

### Airis

Tha `Notify` a' toirt seachad `new`, `notified`, `notify_one` agus `notify_waiter_li`. Tha `notify_one` a' deasachadh bhaileadair aig a' chiad aghaidh; nuair nach eil bhaileadair ann, thathar a' glacadh cead airson a' chùis eile. Tha `notify_waiter_li` a' deasachadh le bruidhneachd na bhaileadairean a bh' ann mu thràtha sa chiu aig àm an gairt. Tha `Notified` a' cur an gnìomh `Future<Output = ()>`, agus faodaidh `enable` clàradh ro-làimh gun dèigh a chur air.

### Canal luach aonair

Tha `oneshot::channel::<T>()` a' tilleadh `(Sender<T>, Receiver<T>)`. Tha `Sender::send` a' cleachdadh fhèin agus a' sgrìobhadh an luach aonair; tha `is_closed` agus `closed` a' faighneachd no a' feitheamh airson an t-seisean gabhail a dhhùn. Tha `Receiver` fhèin na `Future<Output = Result<T, RecvError>>`, agus tha `try_recv` agus `close` a' cruthachadh slighe sioncronaich.

### Canal iomadh-thiodhaireach singil-teachdaire

Tha `mpsc::channel::<T>(cap)` a' tilleadh `Sender<T>` a ghabhar a dhèanamh copaidh, agus `Receiver<T>` aonair; feumaidh `cap` a bhith nas motha na neoni.

Tha `Sender` a' toirt seachad `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` agus `max_capacity`. Chan eil am bùfar air a thoirt a-mach ach air a' chiad chur thar, a' fàs gu `cap` rèidh ri feum; nuair a tha slotan air an cur às, tha `send` a' tilleadh `SendFut`, a' cur an t-seandaire gu sìos a-rèir FIFO.

Tha `Receiver` a' toirt seachad `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` agus `max_capacity`. Tha `recv_many(out, limit)` a' gluasad suas ri `limit` luachan aig aon àm agus a' tilleadh an àireamh; tha `0` a' ciallachadh gu bheil an canal dùinte agus falamh, no gu bheil `limit` fhèin neoni. Tha `close` a' stad gabhail luachan ùra, agus a' deasachadh seandairean a tha air an cur às le `SendError`.

### Mearachdan

Tha `TryLockError::WouldBlock` a' ciallachadh theich blocaidh neo-bhlocach. Tha `TryAcquireError` a' toirt eadar-dhealachadh eadar `Closed` agus `NoPermit`; tha `ClosedError` a' ciallachadh gu bheil a' chomharra dùinte. Tha `TryRecvError` a' toirt eadar-dhealachadh eadar `Empty` agus `Closed`; tha `RecvError` a' ciallachadh gu bheil an canal luach aonair dùinte. Tha `SendError<T>` agus `TrySendError<T>` a' cumail an luach nach do chaidh a chur thar; tha an darna fear a' toirt eadar-dhealachadh eadar `Full` agus `Closed`, agus a' toirt seachad `into_inner`.
