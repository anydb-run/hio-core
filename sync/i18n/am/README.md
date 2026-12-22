[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

የhio ሳንግል-ኮር ሲንክሮናይዜሽን ፕሪሚቲቭስ፣ ማዩትክስ፣ ሪድ-ዋይት ሎክ፣ ሲማፎሬ፣ ኖታፋይ እና ሁለት አይነት ሻናላትን ያጠቃለሉ።

ራንታይም ላይ እያንዳንዱ ኦ.ኤስ ትረድ ልዩ የሆነ የአክሱቴሽን ኮር ይይዛል፤ ፕሪሚቲቭቶች በትረዶች መካከል ሁልጊዜ አይጋራም፣ ስለዚህ ሁሉ ከፍተኛ ሁነታ ቀላል ሴሎች ይስጋኑታል፣ ሁት ፓስ ላይ አስዮሚክ ኢንስትሩክሽኖች የሉም። ማዩትክስ፣ ሪድ-ዋይት ሎክ፣ ሲማፎሬ፣ ኖታፋይ እና ሙልቲ-ፕሮድውሰር ሻናላ ጠቢቲዎች ኖድቶቻቸውን ጠሪ ስቴክ ላይ ያደርጋሉ እንዲሁም ውጭፊያ ቅንጠጥ ውስጥ ይገባሉ፤ ማገድ፣ ማቻል እና ማቃጠል ሁሉም ሜሞሪ አይዘግጋም፤ ቅንጠት ሻናላ ለአንድ ንብ ድርህዮች ያለው `Rc` ብቻ ይመዝግባል። ህልፈ ጊዜ ሲፈታ ድርህዮች ቀጥተኛ በሆነ መልኩ ወደ ሥር ጠቢቲ ይሄዳል፤ ፓራለል ማቻል አይፈጥርም፣ ምንም ማቻልም አይጠፋም።

## የዲዛይን ጠቀሶች

- የማቃጠል ጥበቃ፦ `select` ወይም ጊዜ መፍጠር የሚጠብቅ ፊውቸር ሲጣላ በትክክል ከቅንጠጥ ይወጣል፤ ድርህዮችን ያገኘው ጠቢቲ ህልፈን ይመልሰዋል እና ቀጣዮችን ያቻላል።
- ጸራጅ ቅድሚያ፦ ሪድ-ዋይት ሎክ ቅንጠጥ ሲረጋጭ፣ አዳዲስ አነብቢዎች ጊዜን አይጠሉም፣ ዓይነታዊ የአነባቢ ፍሰት ጸራጅን እንዲቀብህ ይከላከላል።
- ምላክ ምላክ፦ ሲማፎሬ ማስገባት ጊዜ ሥር ጠቢቲ ምላክ ጥያቄ ለማከፋፈል ይቻላል፣ ቀሪ ፈቃዶች ለቀጣይ ዙር ይቀራል፤ ቅደም ተከል እና ፈቃዶች ሁሉም አይጠፉም።
- ጥንቃቄ ምላክ፦ ሙልቲ-ፕሮድውሰር ሲንግል-ኮንሰውመር ሻናላ ለመጀመሪያ ጊዜ ሲገባ ብቻ ይመዝግባል፣ እስከ ጠያቂ ክፍል ድረስ ይስፋል፣ ለረጅም ጊዜ ትንሽ ጥቅም ሲደረግ በራስ-ራስ ይቀንሳል።

## የፋይል አቀማመጥ

| ፋይል                     | አስቸኳይ                                            |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | ፓክ ገደብ ግምገማ፣ ክፍት አውጪ እና ጋራ ጠቢቲ ኖድ።               |
| `src/error.rs`          | ሎክ፣ ፈቃድ እና ሻናላ ስሌት ዓይነቶች።                        |
| `src/mutex.rs`          | ማዩትክስ፣ ማዩትክስ ጌርዲ እና የሚጠብቅ ፊውቸር።                  |
| `src/rwlock.rs`         | ሪድ-ዋይት ሎክ፣ አነባቢ ጌርዲ፣ ጸራጅ ጌርዲ እና ሁለት የሚጠብቁ ፊውቸሮች። |
| `src/sem.rs`            | የቁጥር ሲማፎሬ፣ የፈቃድ ቅጣጥ እና የሚጠብቅ ፊውቸር።               |
| `src/notify.rs`         | ገደብ እና ብራድካስት ኖታፋይ።                              |
| `src/oneshot.rs`        | ቅንጠት ሻናላ።                                        |
| `src/mpsc.rs`           | ገደብ-ለበሰ ሙልቲ-ፕሮድውሰር ሲንግል-ኮንሰውመር ሻናላ።              |
| `examples/sync_core.rs` | ሁሉንም ስድስቅ ፕሪሚቲቭስ በሳንግል-ኮር አካባቢ ላይ የሚሰሩ ዴሞ።       |

## ጥቅም እና ኢንተርፊስ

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

ዴሞው በወሰነ ሳንግል-ኮር ላይ ይሰራል፣ ውጤቱም `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` ይሆናል።

## ኢንተርፊስ

### ማዩትክስ

`Mutex<T>` `new`፣ `try_lock`፣ `lock`፣ `is_locked`፣ `get_mut` እና `into_inner` ያቀርባል። `lock` `MutexLockFut` ይመልሳል፣ ጠቢቲዎች በFIFO ይደረጋሉ፤ `MutexGuard` `Deref` እና `DerefMut` ያካሂዳል፣ ሲጠፋ ሎኩን ወደ ሥር ጠቢቲ ይሰጣል። `Mutex` `Default`፣ `From<T>` እና `Debug`ንም ያካሂዳል።

### ሪድ-ዋይት ሎክ

`RwLock<T>` `new`፣ `try_read`፣ `try_write`፣ `read`፣ `write`፣ `get_mut` እና `into_inner` ያቀርባል። `RwLockReadFut` እና `RwLockWriteFut` በተለየ መልኩ `RwLockReadGuard` እና `RwLockWriteGuard` ይፈጥራሉ። ቅንጠጥ ሲረጋጭ አዳዲስ አነብቢዎች ጊዜን አይጠሉም፤ የጽሕፈት ሎክ ሲፈታ በአንድ ጊዜ ሥር ቅንጣቶችን አነባቢዎች ይተርፋል።

### ሲማፎሬ

`Semaphore::new` ሲማፎሬ ይፈጥራል፣ የፈቃድ ከፍተኛ ደረጃ `MAX_PERMIT` ነው። `acquire(n)` `AcquireFut` ይመልሳል፣ ጠቢቲዎች በFIFO ያገኛሉ፤ `try_acquire(n)` ወዲያውኑ `SemaphorePermit` ወይም `TryAcquireError` ይመልሳል። `add_permit`፣ `forget_permit`፣ `available_permit`፣ `is_closed` እና `close` የፈቃድ ብዛትን እና የመዝጊያ ሁኔታ ይቆጣጠራሉ። `SemaphorePermit` `cnt`፣ `forget`፣ `split` እና `merge` ያቀርባል፣ ሲጠፋ ፈቃዶች በራስ-ራስ ይመለሳሉ።

### ኖታፋይ

`Notify` `new`፣ `notified`፣ `notify_one` እና `notify_waiter_li` ያቀርባል። `notify_one` ሥር ጠቢቲን ያቻላል፣ ጠቢቲ ሳይኖር ለቀጣይ ጊዜ ፈቃድ ይቀምጣል፤ `notify_waiter_li` በጠራ ጊዜ በቅንጠጥ ያሉ ጠቢቲዎችን ሁሉ ያቻላል። `Notified` `Future<Output = ()>` ያካሂዳል፣ `enable` ማቻሊያ ሳይገኝ ለፊት መዝጋቱ ይቻላል።

### ቅንጠት ሻናላ

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` ይመልሳል። `Sender::send` በራሱ ሲጠቀም ቅንጠት ዋጋ ይጻፋል፣ `is_closed` እና `closed` የተቀባይ ጫፍን ይፈትሹ ወይም ይጠባሉ። `Receiver` በራስ ልኬት `Future<Output = Result<T, RecvError>>` ነው፣ `try_recv` እና `close` ሲንክሮኑስ ባህሪ ይፈጥራሉ።

### ሙልቲ-ፕሮድውሰር ሲንግል-ኮንሰውመር ሻናላ

`mpsc::channel::<T>(cap)` ቅጂ ሊሆን የሚችል `Sender<T>` እና ቅንጠት `Receiver<T>` ይመልሳል፣ `cap` ከዜሮ በላይ መሆን አለበት።

`Sender` `send`፣ `try_send`፣ `is_closed`፣ `len`፣ `is_empty`፣ `capacity` እና `max_capacity` ያቀርባል። ቆርጭ ለመጀመሪያ ጊዜ ሲገባ ብቻ ይመዝግባል፣ በፍላጎት እስከ `cap` ድረስ ይስፋል፤ ማዕጫ ሲያልፍ `send` `SendFut` ይመልሳል፣ ላኪያን በFIFO ይያዛል።

`Receiver` `recv`፣ `recv_many`፣ `try_recv`፣ `close`፣ `is_closed`፣ `len`፣ `is_empty`፣ `capacity` እና `max_capacity` ያቀርባል። `recv_many(out, limit)` በአንድ ጊዜ ከ `limit` ያላነስ ዋጋዎችን ያንቀሳቅሳል እና ቁጥሩን ይመልሳል፤ `0` መመለስ ሻናላው እንደዝጋ እና እንደባህላ ያሳያል፣ ወይም `limit` በራሱ ዜሮ ነው። `close` አዳዲስ ዋጋዎችን ከመቀበል ይቆጣል፣ ሲቆሙ ላኪያን በ `SendError` ያቻላል።

### ስሌቶች

`TryLockError::WouldBlock` ያልተፈታ ሎክ ማታጠፍ ያሳያል። `TryAcquireError` `Closed` እና `NoPermit`ን ይለይ፣ `ClosedError` ሲማፎሬው እንደዝጋ ያሳያል። `TryRecvError` `Empty` እና `Closed`ን ይለይ፣ `RecvError` ቅንጠት ሻናላው እንደዝጋ ያሳያል። `SendError<T>` እና `TrySendError<T>` ላይልቀየረ ዋጋ ይጠብቃሉ፣ ሁለተኙ `Full` እና `Closed`ን ይለያል፣ እና `into_inner` ያቀርባል።
