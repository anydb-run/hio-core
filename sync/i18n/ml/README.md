[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio-യുടെ ഏക-കോർ സിംക്രൊണൈസേഷൻ പ്രിമിറ്റീവുകൾ; മ്യൂടക്സ്, റീഡ്-വൈറ്റ് ലോക്ക്, സിഗ്നലൈസം, നോട്ടിഫിക്കേഷൻ, രണ്ട് തരം ചാനലുകൾ എന്നിവ ഉൾക്കൊള്ളുന്നു.

റട്ടൈമിൽ ഓരോ ഓ.എസ്. ത്രെഡും ഒരു എക്സക്യൂഷൻ കോർ മാത്രം വാങ്ങിപ്പിടിക്കുന്നു; പ്രിമിറ്റീവുകൾ ഒരിക്കലും ത്രെഡുകൾക്കിടയിൽ പങ്കിടപ്പെടുന്നില്ല; അതിനാൽ മുഴുവൻ സ്റ്റേറ്റും സാധാരണ സെല്ലുകൾ വഹിക്കുന്നു, ഹോറ്റ് പാത്ത്‌ൽ അടിയന്തര ഇൻസ്ട്രക്ഷനുകളില്ല. മ്യൂടക്സ്, റീഡ്-വൈറ്റ് ലോക്ക്, സിഗ്നലൈസം, നോട്ടിഫിക്കേഷൻ, മൾട്ടി-പ്രൊഡ്യൂസർ ചാനലുകളുടെ കാക്കുന്നവർ നോഡുകൾ കാലിംഗ് സ്ടാക്കിൽ വെച്ച് ഇൻട്രൂസീവ് ലിസ്റ്റിൽ ചേർക്കുന്നു; സസ്പെൻഡ്, വേക്കഅപ്പ്, ക്യാൻസൽ എന്നിവ ഓണിമറി അലോക്കേഷൻ ചെയ്യുന്നില്ല; സിംഗിൾ-വെല്യൂ ചാനൽ ഒരു പൊതു സ്റ്റേറ്റിനായി മാത്രം `Rc` അലോക്ക ചെയ്യുന്നു. റിസോഴ്സ് വിടുവിക്കുമ്പോൾ മൽകനം നേരിട്ട് ടീം ഹെഡിന് ഹാൻഡ്ഓവർ ചെയ്യുന്നു—തിണ്ടർഹെർഡ് ഇല്ല, വേക്കഅപ്പ് നഷ്ടപ്പെടുന്നതുമില്ല.

## ഡിസൈൻ അടിസ്ഥാനങ്ങൾ

- ക്യാൻസൽ-സുരക്ഷിതം: `select` അല്ലെങ്കിൽ ടൈംഔട്ട് കാത്തിരിക്കുന്ന Futurerെ കൈവിടുമ്പോൾ ലിസ്റ്റിൽ നിന്ന് കൃത്യമായി നീക്കം ചെയ്യുന്നു; മൽകനം നേടിയ കാക്കുന്നവൻ റിസോഴ്സ് തിരികെ നൽകി പിന്നീടുള്ള കാക്കുന്നവരെ ഉണർത്തുന്നു.
- വൈറ്റർ-പ്രിയോറിറ്റി: റീഡ്-വൈറ്റ് ലോക്കിന്റെ ക്യൂ ഒരിക്കൽ ശൂന്യമല്ലെങ്കിൽ, പുതിയ റീഡർമാർ ക്യൂ കടക്കുന്നില്ല; നിർതരം റീഡർ സ്ട്രീം വൈറ്ററെ ഭുക്കിക്കുന്നത് തടയുന്നു.
- ഭാഗിക നിറവേറ്റൽ: സിഗ്നലൈസത്തിന്റെ ഒരൊതീം റിലീസ് ടീം ഹെഡ് കാക്കുന്നവന്റെ ഭാഗിക അപേക്ഷ പൂർത്തിയാക്കി, ശേഷിക്കുന്ന പെർമിറ്റുകൾ അടുത്ത റൗണ്ടിന് നിക്ഷേപിക്കുന്നു; ക്രമവും പെർമിറ്റുകളും നഷ്ടപ്പെടുന്നില്ല.
- താമസിച്ച ബഫറിംഗ്: മൾട്ടി-പ്രൊഡ്യൂസർ സിംഗിൾ-കൺസ്യൂമർ ചാനൽ ആദ്യമായ സെൻഡിൽ അലോക്കേഷൻ നടക്കുന്നു, അഭ്യർത്ഥിത കപ്പാസിറ്റി വരെ വളരുന്നു, ദീർഘകാലം താഴ്ന്ന ഉപയോഗത്തിന് ശേഷം സ്വയം ചേർക്കുന്നു.

## ഫയൽ വ്യവസ്ഥ

| ഫയൽ                     | ഉള്ളടക്കം                                                                      |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | പാക്ക്-തല അറിവ്, പബ്ലിക് എക്സ്പോർട്ടുകൾ, പൊതു കാക്കുന്നവർ നോഡ്.                |
| `src/error.rs`          | ലോക്കിംഗ്, പെർമിറ്റ്, ചാനലുകളുടെ ഏറർ തരങ്ങൾ.                                   |
| `src/mutex.rs`          | മ്യൂടക്സ്, മ്യൂടക്സ് ഗാർഡ്, കാത്തിരിക്കുന്ന Futurer.                           |
| `src/rwlock.rs`         | റീഡ്-വൈറ്റ് ലോക്ക്, റീഡ് ഗാർഡ്, വൈറ്റ് ഗാർഡ്, രണ്ട് കാത്തിരിക്കുന്ന Futurerകൾ. |
| `src/sem.rs`            | കൗണ്ടിംഗ് സിഗ്നലൈസം, പെർമിറ്റ് ലീസ്, കാത്തിരിക്കുന്ന Futurer.                  |
| `src/notify.rs`         | ഒറ്റ-മറുപടിയും ബ്രോഡ്കാസ്റ്റ് നോട്ടിഫിക്കേഷനും.                                |
| `src/oneshot.rs`        | സിംഗിൾ-വെല്യൂ ചാനൽ.                                                            |
| `src/mpsc.rs`           | ബൗണ്ടഡ് മൾട്ടി-പ്രൊഡ്യൂസർ സിംഗിൾ-കൺസ്യൂമർ ചാനൽ.                                |
| `examples/sync_core.rs` | ഏക-കോർ കോണ്ടെക്സറിൽ ആറ് പ്രിമിറ്റീവുകളും പ്രവർത്തിപ്പിക്കുന്ന ഡെമോ.            |

## ഉപയോഗവും ഇന്റർഫേസും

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

ഡെമോ ഡിറ്റർമിനിസ്റ്റിക് ഏക-കോറിൽ പ്രവർത്തിക്കുന്നു, ഔട്ട്പുട്ട് `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## ഇന്റർഫേസ്

### മ്യൂടക്സ്

`Mutex<T>` `new`, `try_lock`, `lock`, `is_locked`, `get_mut`, `into_inner` എന്നിവ നൽകുന്നു. `lock` `MutexLockFut` തിരികെ നൽകുന്നു; കാക്കുന്നവർ FIFO ക്രമത്തിൽ ക്യൂയിൽ ചേരുന്നു. `MutexGuard` `Deref`, `DerefMut` നടപ്പിലാക്കുന്നു; ഡിസ്ട്രക്ഷനിൽ ലോക്ക് ടീം ഹെഡിന് ഹാൻഡ്ഓവർ ചെയ്യുന്നു. `Mutex` അപേക്ഷിച്ച് `Default`, `From<T>`, `Debug` എന്നിവയും നടപ്പിലാക്കുന്നു.

### റീഡ്-വൈറ്റ് ലോക്ക്

`RwLock<T>` `new`, `try_read`, `try_write`, `read`, `write`, `get_mut`, `into_inner` എന്നിവ നൽകുന്നു. `RwLockReadFut` ഉം `RwLockWriteFut` ഉം യഥാക്രമം `RwLockReadGuard` ഉം `RwLockWriteGuard` ഉം ഉത്പാദിപ്പിക്കുന്നു. ക്യൂ ശൂന്യമല്ലെങ്കിൽ പുതിയ റീഡർമാർ ക്യൂ കടക്കുന്നില്ല; വൈറ്റ് ലോക്ക് വിടുവിക്കുമ്പോൾ ടീം ഹെഡിലെ തുടർ റീഡർമാരെ ഒറ്റവട്ടം വിടുന്നു.

### സിഗ്നലൈസം

`Semaphore::new` സിഗ്നലൈസം സൃഷ്ടിക്കുന്നു; പെർമിറ്റ് പരിധി `MAX_PERMIT`. `acquire(n)` `AcquireFut` തിരികെ നൽകുന്നു; കാക്കുന്നവർ FIFO ക്രമത്തിൽ നേടുന്നു. `try_acquire(n)` ഉടൻ `SemaphorePermit` അല്ലെങ്കിൽ `TryAcquireError` തിരികെ നൽകുന്നു. `add_permit`, `forget_permit`, `available_permit`, `is_closed`, `close` എന്നിവ പെർമിറ്റ് എണ്ണവും ക്ലോസ് അവസ്ഥയും നിയന്ത്രിക്കുന്നു. `SemaphorePermit` `cnt`, `forget`, `split`, `merge` എന്നിവ നൽകുന്നു; ഡിസ്ട്രക്ഷനിൽ പെർമിറ്റ് സ്വയം തിരികെ നൽകുന്നു.

### നോട്ടിഫിക്കേഷൻ

`Notify` `new`, `notified`, `notify_one`, `notify_waiter_li` എന്നിവ നൽകുന്നു. `notify_one` ടീം ഹെഡ് കാക്കുന്നവനെ ഉണർത്തുന്നു; കാക്കുന്നവർ ഇല്ലെങ്കിൽ അടുത്ത വേക്കഅപ്പ് സൂചിക്കുന്നു. `notify_waiter_li` വിളിക്കുമ്പോൾ ക്യൂയിൽ ഉള്ള കാക്കുന്നവരെ ബ്രോഡ്കാസ്റ്റ്-വേക്കഅപ്പ് ചെയ്യുന്നു. `Notified` `Future<Output = ()>` നടപ്പിലാക്കുന്നു; `enable` വേക്കഅപ്പർ ഇല്ലാതെ മുൻകൂട്ടി രജിസ്റ്റർ ചെയ്യാം.

### സിംഗിൾ-വെല്യൂ ചാനൽ

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` തിരികെ നൽകുന്നു. `Sender::send` സ്വയം കളഞ്ഞ് ഒരൊതു വെല്യു എഴുതുന്നു; `is_closed` ഉം `closed` ഉം റിസീവർ ക്ലോസ് ചെയ്ത否/കാത്തിരിക്കൽ. `Receiver` തന്നെ `Future<Output = Result<T, RecvError>>` ആണ്; `try_recv` ഉം `close` ഉം സിംക്രൊണസ് പാത്ത് ഉണ്ടാക്കുന്നു.

### മൾട്ടി-പ്രൊഡ്യൂസർ സിംഗിൾ-കൺസ്യൂമർ ചാനൽ

`mpsc::channel::<T>(cap)` ക്ലോണ ചെയ്യാനാകുന്ന `Sender<T>` ഉം ഒരൊതു `Receiver<T>` ഉം തിരികെ നൽകുന്നു; `cap` സൂനിയും അതിലധികവുമായിരിക്കണം.

`Sender` `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity`, `max_capacity` എന്നിവ നൽകുന്നു. ബഫർ ആദ്യ സെൻഡിൽ മാത്രം അലോക്ക ചെയ്യപ്പെടുന്നു, ആവശ്യമുള്ള വരെ `cap` വരെ വളരുന്നു; സ്ലോട്ട് തീർന്നാൽ `send` `SendFut` തിരികെ നൽകി, സെൻഡറെ FIFO അടിസ്ഥാനത്തിൽ സസ്പെൻഡ് ചെയ്യുന്നു.

`Receiver` `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity`, `max_capacity` എന്നിവ നൽകുന്നു. `recv_many(out, limit)` ഒറ്റവട്ടം പരമാവധി `limit` വെല്യുകൾ കൈമാറിയത് എണ്ണം തിരികെ നൽകുന്നു; `0` തിരികെ നൽകിയാൽ ചാനൽ ക്ലോസ് ചെയ്ത് ശൂന്യമാക്കിയതോ `limit` തന്നെ സൂനിയോ ആണ്. `close` പുതിയ വെല്യുകൾ സ്വീകരിക്കുന്നത് നിർത്തി, ബ്ലോക്ക് ആയ സെൻഡർമാരെ `SendError` ഉടെ ഉണർത്തുന്നു.

### ഏററുകൾ

`TryLockError::WouldBlock` നോൺ-ബ്ലോക്കിംഗ് ലോക്ക് ഫെയിൽ സൂചിപ്പിക്കുന്നു. `TryAcquireError` `Closed` ഉം `NoPermit` ഉം വേർതിരിക്കുന്നു; `ClosedError` സിഗ്നലൈസം ക്ലോസ് ചെയ്തിരിക്കുന്നു എന്ന് സൂചിപ്പിക്കുന്നു. `TryRecvError` `Empty` ഉം `Closed` ഉം വേർതിരിക്കുന്നു; `RecvError` സിംഗിൾ-വെല്യൂ ചാനൽ ക്ലോസ് ചെയ്തിരിക്കുന്നു എന്ന് സൂചിപ്പിക്കുന്നു. `SendError<T>` ഉം `TrySendError<T>` ഉം സെൻഡ ചെയ്യാതെ പോയ വെല്യു സൂക്ഷിക്കുന്നു; രണ്ടാമത്തേത് `Full` ഉം `Closed` ഉം വേർതിരിച്ച് `into_inner` നൽകുന്നു.
