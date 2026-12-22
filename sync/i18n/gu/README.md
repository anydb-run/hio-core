[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio નું એકલ-કોર સિંક્રોનાઇઝેશન પ્રિમિટિવ, જે મ્યુચ્યુઅલ એક્સક્લુઝિવ લોક, રીડ-વ્રાઇટ લોક, સિમફોર, નોટિફિકેશન અને બે પ્રકારની ચેનલોને ડખે છે.

રનટાઇમમાં દરેક ઓપરેટિંગ સિસ્ટમ થ્રેડ એક એક્ઝિક્યુશન કોરને એકાગ્ર કરે છે, પ્રિમિટિવ કદી થ્રેડ-પારે શેર નથી થતા, તેથી બધો સ્ટેટ સામાન્ય સેલ્સ દ્વારા વહીવટી કામગીરી કરાય છે, હોટ પાથ પર કોઈ એટમિક ઇન્સ્ટ્રક્શન નથી. મ્યુચ્યુઅલ એક્સક્લુઝિવ લોક, રીડ-વ્રાઇટ લોક, સિમફોર, નોટિફિકેશન અને મલ્ટી-પ્રોડ્યૂસર ચેનલના રાહીદારો નોડ્સ કોલર સ્ટેક પર રાખીને ઇન્ટ્રૂઝિવ લિંક્ડ લિસ્ટમાં ઘૂસે છે, સસ્પેન્ડ, વેક અને કેન્સલ કોઈ મેમોરી અલાકેટ કરતા નથી; એકલ-મૂલ્ય ચેનલ માત્ર એક શેર કરેલા સ્ટેટ માટે `Rc` અલાકેટ કરે છે. સંસાધન મુક્ત કરતી વખતે સમાન અધિકાર સીધો કૂ પૂરે હાથમાં આપવામાં આવે છે, તો થંડરિંગ હર્ડ નથી થતું, નહીં વેક-અપ ખોવાતું.

## ડિઝાઇન મુદ્દા

- કેન્સલેશન સુરક્ષિત: `select` અથવા ટાઇમઆઉટ દ્વારા રાહ જોતાં ફ્યુચર નાખતી વખતે ચોકસાઈપૂર્વક ચેઇનમાંથી દૂર કરવામાં આવે છે; જે રાહીદારે પહેલેથી અધિકાર મેળવ્યું હોય તો તે સંસાધન પાછું મૂકે છે અને આગળના રાહીદારોને વેક કરવાનું ચાલુ રાખે છે.
- લેખક પ્રથમતા: રીડ-વ્રાઇટ લોકની કૂ એકવાર ખાલી ન હોય તો, નવા રીડર કૂમાં ગોઠવાતા નથી, જેથી સતત રીડર પ્રવાહથી લેખકને ઉપરાડવા ન પડે.
- આંશિક ભરત: સિમફોરનું એકવાર મુક્તિ કૂ પૂરે રાહીદારની આંશિક વિનંતી પૂરી કરી શકે છે, બાકીના પરમિટ આગલા ગોળા માટે રાખવામાં આવે છે, ક્રમ અને પરમિટ બંને ખોવાતા નથી.
- વિલમ્બિત બફરિંગ: મલ્ટી-પ્રોડ્યૂસર સિંગલ-કન્ઝ્યૂમર ચેનલ પ્રથમ સેન્ડ દરમીયાન જ અલાકેટ થાય છે, વિનંતી ક્ષમતા સુધી વધે છે, લાંબા સમયની ઓછી વપરાશ પછી આપોઆપ સંકોચાય છે.

## ફાઇલ ડિસ્પોઝિશન

| ફાઇલ                    | સામગ્રી                                                            |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | પેક-સ્તરનું આલોચન, સાર્વજનિક એક્સપોર્ટ અને શેર કરેલો રાહીદાર નોડ.  |
| `src/error.rs`          | લોક કરવા, પરમિટ અને ચેનલના ટેવિયા પ્રકાર.                          |
| `src/mutex.rs`          | મ્યુચ્યુઅલ એક્સક્લુઝિવ લોક, મ્યુચ્યુઅલ ગાર્ડ અને રાહ જોતું ફ્યુચર. |
| `src/rwlock.rs`         | રીડ-વ્રાઇટ લોક, રીડ ગાર્ડ, વ્રાઇટ ગાર્ડ અને બે રાહ જોતાં ફ્યુચર.   |
| `src/sem.rs`            | કાઉન્ટિંગ સિમફોર, પરમિટ લીઝ અને રાહ જોતું ફ્યુચર.                  |
| `src/notify.rs`         | એકલવારી અને બ્રોડકાસ્ટ નોટિફિકેશન.                                 |
| `src/oneshot.rs`        | એકલ-મૂલ્ય ચેનલ.                                                    |
| `src/mpsc.rs`           | મર્યાદિત મલ્ટી-પ્રોડ્યૂસર સિંગલ-કન્ઝ્યૂમર ચેનલ.                    |
| `examples/sync_core.rs` | એકલ-કોર કૉન્ટેક્સ્ટ પર બધા છ પ્રિમિટિવ્સ ચલાવવાની ડેમો.            |

## ઉપયોગ અને ઇન્ટરફેસ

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

ડેમો નિર્ણાયક એકલ-કોર પર ચાલે છે, આઉટપટ `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` છે.

## ઇન્ટરફેસ

### મ્યુચ્યુઅલ એક્સક્લુઝિવ લોક

`Mutex<T>` માં `new`, `try_lock`, `lock`, `is_locked`, `get_mut` અને `into_inner` ઉપલબ્ધ છે. `lock` `MutexLockFut` પરત કરે છે, રાહીદારો FIFO ક્રમે કૂમાં ગોઠવાય છે; `MutexGuard` `Deref` અને `DerefMut` લાગુ પાડે છે, ડીસ્ટ્રક્શન દરમીયાન લોક કૂ પૂરે હાથમાં આપે છે. `Mutex` `Default`, `From<T>` અને `Debug` પણ લાગુ પાડે છે.

### રીડ-વ્રાઇટ લોક

`RwLock<T>` માં `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` અને `into_inner` ઉપલબ્ધ છે. `RwLockReadFut` અને `RwLockWriteFut` અનુક્રમે `RwLockReadGuard` અને `RwLockWriteGuard` ઉત્પન્ન કરે છે. કૂ ખાલી ન હોય ત્યારે નવા રીડર કૂમાં ગોઠવાતા નથી, વ્રાઇટ લોક મુક્ત કરતી વખતે કૂ પૂરેથી સતત રીડરોને એકવાર મુક્ત કરવામાં આવે છે.

### સિમફોર

`Semaphore::new` સિમફોર બનાવે છે, પરમિટ ઊંચાઈની મર્યાદા `MAX_PERMIT` છે. `acquire(n)` `AcquireFut` પરત કરે છે, રાહીદારો FIFO ક્રમે મેળવે છે; `try_acquire(n)` ત્વરિત `SemaphorePermit` અથવા `TryAcquireError` પરત કરે છે. `add_permit`, `forget_permit`, `available_permit`, `is_closed` અને `close` પરમિટ સંખ્યા અને બંધ સ્થિતિનો વહીવટ કરે છે. `SemaphorePermit` માં `cnt`, `forget`, `split` અને `merge` ઉપલબ્ધ છે, ડીસ્ટ્રક્શન દરમીયાન પરમિટ આપોઆપ પાછું મૂકાય છે.

### નોટિફિકેશન

`Notify` માં `new`, `notified`, `notify_one` અને `notify_waiter_li` ઉપલબ્ધ છે. `notify_one` કૂ પૂરે રાહીદારને વેક કરે છે, કોઈ રાહીદાર ન હોય તો બાકીની એક પરમિટ સાચવે છે; `notify_waiter_li` કૉલ સમયે કૂમાં ગોઠવાયેલા રાહીદારોને બ્રોડકાસ્ટ વેક કરે છે. `Notified` `Future<Output = ()>` લાગુ પાડે છે, `enable` વેકર પૂરો પાડ્યા વિના પૂરવંત રજિસ્ટર કરી શકે છે.

### એકલ-મૂલ્ય ચેનલ

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` પરત કરે છે. `Sender::send` સ્વયં નામૂલ્યમાં ફેરવાય છે અને એકમાત્ર મૂલ્ય લખે છે, `is_closed` અને `closed` રિસીવર બંધ થવાનું પૂછપરખું કે રાહ જોવા છે. `Receiver` એ સ્વયં `Future<Output = Result<T, RecvError>>` છે, `try_recv` અને `close` સિંક્રોનસ પાથ બનાવે છે.

### મલ્ટી-પ્રોડ્યૂસર સિંગલ-કન્ઝ્યૂમર ચેનલ

`mpsc::channel::<T>(cap)` ક્લોન કરી શકાય એવું `Sender<T>` અને એકમાત્ર `Receiver<T>` પરત કરે છે, `cap` શૂન્ય કરતા મોટું હોવું જરૂરી છે.

`Sender` માં `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` અને `max_capacity` ઉપલબ્ધ છે. બફર પ્રથમ સેન્ડ દરમીયાન જ અલાકેટ થાય છે, જરૂર મુજબ `cap` સુધી વધે છે; સ્લૉટ પૂરા થતાં `send` `SendFut` પરત કરે છે અને સેન્ડરને FIFO ક્રમે સસ્પેન્ડ કરે છે.

`Receiver` માં `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` અને `max_capacity` ઉપલબ્ધ છે. `recv_many(out, limit)` એકવાર સૌથી વધુ `limit` મૂલ્યો ઘસારે છે અને સંખ્યા પરત કરે છે; `0` પરત થવું એટલે ચેનલ બંધ થઈ અને ખાલી થઈ ગઈ છે, અથવા `limit` પોતે જ શૂન્ય છે. `close` નવા મૂલ્યો મેળવવાનું બંધ કરે છે અને બ્લોકેડ થયેલા સેન્ડરોને `SendError` થી વેક કરે છે.

### ટેવિયા

`TryLockError::WouldBlock` નોન્-બ્લોકિંગ લોક કરવામાં નિષ્ફળતા દર્શાવે છે. `TryAcquireError` `Closed` અને `NoPermit` વચ્ચે તફાવત કરે છે, `ClosedError` સિમફોર બંધ હોવાનું દર્શાવે છે. `TryRecvError` `Empty` અને `Closed` વચ્ચે તફાવત કરે છે, `RecvError` એકલ-મૂલ્ય ચેનલ બંધ હોવાનું દર્શાવે છે. `SendError<T>` અને `TrySendError<T>` સેન્ડ ન થઈ શકેલા મૂલ્યો રાખે છે, બીજું `Full` અને `Closed` વચ્ચે તફાવત કરે છે અને `into_inner` પ્રદાન કરે છે.
