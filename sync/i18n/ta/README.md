[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio இன் ஒற்றை-கரு ஒத்திசைவு அணுப்பணிகள் — மறைகாணி, வாசி-எழுது காணி, சிக்னலைஸ், அறிவிப்பு மற்றும் இரண்டு வகை சேனல்களை உள்ளடக்கியது.

இயக்கநேரத்தில் ஒவ்வொரு இயக்கதளத் திரும் (OS thread) இடும் ஒரு இயக்கக் கரத்தை தனிமையாகப் பெறுகிறது; அணுப்பணிகள் திருகளுக்கு நடுவில் எப்போதும் பகிரப்படாது. எனவே, எல்லா நிலையும் சாதாரண கலங்களால் தாங்கப்படுகிறது, அதிக-தீவிர பாதையில் (hot path) அணு கட்டளைகள் இல்லை. மறைகாணி, வாசி-எழுது காணி, சிக்னலைஸ், அறிவிப்பு மற்றும் பல-உற்பத்திச்சாளர் சேனல்களின் காத்திருப்பவர்கள் தம்முடைய முனைகளை அழைப்பாளர் அடுக்கில் வைத்து நுழைவழி இணைப்புப் பட்டியலில் இணைப்பர்; தள்ளிப்போக்கு, எழுப்பல் மற்றும் ரத்து ஆகியவற்றில் நினைவகம் ஒதுக்காது. ஒற்றை-மதிப்பு சேனல் ஒரு பகிர்வு நிலைக்கு மட்டுமே `Rc` ஒதுக்குகிறது. ஆதாரத்தை விடுக்கும்போது உரிமையை நேரடியாக நடுமுனைக்கு வழங்குகிறது — கூட்டத் தூண்டலும் இல்லை, எழுப்பு இழப்பும் இல்லை.

## திட்டமிடல் முக்கியக் கோடுகள்

- ரத்து பாதுகாப்பு: `select` அல்லது காலக்கிழுப்பு காத்திருக்கும் Future ஐ விலகும்போது துல்லியமாகப் பட்டியலிலிருந்து நீக்குதல்; உரிமையை ஏற்கும் காத்திருப்பவர் ஆதாரத்தைத் திருப்பித் தந்து பின்வருபவர்களைத் தொடர்ந்து எழுப்புவார்.
- எழுதும்வர் மூத்தவர்: வாசி-எழுது காணியின் வரிசை தாழ்நிலையில் இல்லாதபோது, புதிய வாசகர் நடுவிலுக்கு விடாமல் தள்ளிப்போடுகிறார், தொடர்ச்சியான வாசகர் ஓட்டம் எழுதுபவரை ஊட்டமோர் செய்வதைத் தடுக்கிறது.
- பகுதி நிரப்புதல்: சிக்னலைஸின் ஒரு விடுதல் முதல் காத்திருப்பவரின் பகுதி கோரிக்கையை நிறைவு செய்யலாம்; மீதியான அனுமதிகள் அடுத்த நெறிக்காக இடையூறாக வைக்கப்படுகின்றன; வரிசை மற்றும் அனுமதிகள் எதுவும் இழக்காது.
- தாமதப் புள்ளிப்புகுப்பிப்பு: பல-உற்பத்திச்சாளர் ஒரு-வாசிப்பாளர் சேனல் முதல் அனுப்புநோக்கில் ஒதுக்கப்படுகிறது, கோரிக்கைக் கொள்ளளவு வரை வளர்க்கப்படுகிறது, நீண்டநேரம் மலிந்த பயன்பாட்டின் பின் தானாகச் சுருக்கப்படுகிறது.

## கோப்பு அமைப்பு

| கோப்பு                  | உள்ளடக்கம்                                                                           |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | தொகுப்பு-தொகுப்பு சுருக்கம், பொதுவான வழங்குதல்கள் மற்றும் பகிர்வு காத்திருப்பு முனை. |
| `src/error.rs`          | காணி, அனுமதி மற்றும் சேனல்களுக்கான பிழை வகைகள்.                                      |
| `src/mutex.rs`          | மறைகாணி, மறைகாணி காவல் மற்றும் காத்திருப்பு Future.                                  |
| `src/rwlock.rs`         | வாசி-எழுது காணி, வாசி காவல், எழுது காவல் மற்றும் இரண்டு காத்திருப்பு Futures.        |
| `src/sem.rs`            | எண்ணிக்கை சிக்னலைஸ், அனுமதி குறியீடு மற்றும் காத்திருப்பு Future.                    |
| `src/notify.rs`         | ஒருமுறை மற்றும் பிரசார அறிவிப்பு.                                                    |
| `src/oneshot.rs`        | ஒற்றை-மதிப்பு சேனல்.                                                                 |
| `src/mpsc.rs`           | எல்லை-உடைய பல-உற்பத்திச்சாளர் ஒரு-வாசிப்பாளர் சேனல்.                                 |
| `examples/sync_core.rs` | ஒற்றை-கரு பின்னணியில் அனைத்து ஆறு அணுப்பணிகளையும் இயக்கும் காட்சி.                   |

## பயன்பாடு மற்றும் இடைமுகம்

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

காட்சி தீர்மானமூல ஒற்றை-கருவில் இயக்கப்படுகிறது, வெளியீடு `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## இடைமுகம்

### மறைகாணி

`Mutex<T>` `new`, `try_lock`, `lock`, `is_locked`, `get_mut` மற்றும் `into_inner` ஐ வழங்குகிறது. `lock` ஒரு `MutexLockFut` ஐத் திருப்புகிறது, காத்திருப்பவர்கள் FIFO வரிசையில் குலையப்படுகின்றனர்; `MutexGuard` `Deref` மற்றும் `DerefMut` ஐ நிறைவு செய்கிறது, கட்டமைப்பு விடுதல் நேரத்தில் காணியை நடுமுனைக்கு வழங்குகிறது. `Mutex` மேலும் `Default`, `From<T>` மற்றும் `Debug` ஐ நிறைவு செய்கிறது.

### வாசி-எழுது காணி

`RwLock<T>` `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` மற்றும் `into_inner` ஐ வழங்குகிறது. `RwLockReadFut` மற்றும் `RwLockWriteFut` தனித்துவமாக `RwLockReadGuard` மற்றும் `RwLockWriteGuard` ஐ வெளியீடு செய்கின்றன. வரிசை தாழ்நிலையில் இல்லாதபோது புதிய வாசகர் நடுவிலுக்கு விடாமல் தள்ளிப்போடுகிறார்; எழுதும் காணி விடுதல் நேரத்தில் நடுமுனையிலிருந்து தொடர்ச்சியான வாசகர்களை ஒருமுறையில் விடுவிக்கிறது.

### சிக்னலைஸ்

`Semaphore::new` ஒரு சிக்னலைஸை உருவாக்குகிறது, அனுமதி மேல் எல்லை `MAX_PERMIT`. `acquire(n)` ஒரு `AcquireFut` ஐத் திருப்புகிறது, காத்திருப்பவர்கள் FIFO வரிசையில் பெறுகின்றனர்; `try_acquire(n)` உடனடியாக `SemaphorePermit` அல்லது `TryAcquireError` ஐத் திருப்புகிறது. `add_permit`, `forget_permit`, `available_permit`, `is_closed` மற்றும் `close` அனுமதி எண்ணிக்கையையும் மூடல் நிலையையும் நிர்வகிக்கின்றன. `SemaphorePermit` `cnt`, `forget`, `split` மற்றும் `merge` ஐ வழங்குகிறது, கட்டமைப்பு விடுதல் நேரத்தில் அனுமதிகள் தானாகத் திருப்பப்படுகின்றன.

### அறிவிப்பு

`Notify` `new`, `notified`, `notify_one` மற்றும் `notify_waiter_li` ஐ வழங்குகிறது. `notify_one` நடுமுனை காத்திருப்பவரை எழுப்புகிறது, காத்திருப்பவர் இல்லாதபோது அடுத்த அனுமதியை சேமிக்கிறது; `notify_waiter_li` அழைப்பின் போது தயாராக இருந்த காத்திருப்பவர்களுக்கு வலிமையான எழுப்பலை வழங்குகிறது. `Notified` `Future<Output = ()>` ஐ நிறைவு செய்கிறது, `enable` எழுப்பி வழங்கப்படாமல் முன்கூட்டியே பதிவு செய்யக்கூடியது.

### ஒற்றை-மதிப்பு சேனல்

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` ஐத் திருப்புகிறது. `Sender::send` தன்னை நுகர்ந்து ஒரே மதிப்பை எழுதுகிறது, `is_closed` மற்றும் `closed` சேமிப்பாளர் மூடலை அறிவிக்க அல்லது காத்திருக்க அனுமதிக்கிறது. `Receiver` தானாகவே `Future<Output = Result<T, RecvError>>` ஆகும், `try_recv` மற்றும் `close` ஒரு ஒத்திசைவு பாதையை உருவாக்குகின்றன.

### பல-உற்பத்திச்சாளர் ஒரு-வாசிப்பாளர் சேனல்

`mpsc::channel::<T>(cap)` நகலெடுக்கக்கூடிய `Sender<T>` மற்றும் தனிமையான `Receiver<T>` ஐத் திருப்புகிறது, `cap` நூலாவிடையிருக்க வேண்டும்.

`Sender` `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` மற்றும் `max_capacity` ஐ வழங்குகிறது. புள்ளிப்புகுப்பிப்பு முதல் அனுப்புநோக்கில் ஒதுக்கப்படுகிறது, தேவைக்கு ஏற்ப `cap` வரை வளர்க்கப்படுகிறது; இடம் அழிந்துபோகும்போது `send` ஒரு `SendFut` ஐத் திருப்புகிறது, அனுப்பியவரை FIFO வரிசையில் தள்ளிப்போக்குகிறது.

`Receiver` `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` மற்றும் `max_capacity` ஐ வழங்குகிறது. `recv_many(out, limit)` ஒருமுறை அதிகபட்சமாக `limit` மதிப்புகளை நகர்த்தி எண்ணிக்கையைத் திருப்புகிறது; `0` திருப்புவது சேனல் மூடப்பட்டு காலியாகிவிட்டது அல்லது `limit` தன்னாலேயே நூலாகும் என்பதைக் குறிக்கிறது. `close` புதிய மதிப்புகளை ஏற்க நிறுத்துகிறது, மற்றும் அடைக்கப்பட்ட அனுப்பியவர்களை `SendError` மூலம் எழுப்புகிறது.

### பிழைகள்

`TryLockError::WouldBlock` அகலகால காணி சோதனை தோல்வியைக் குறிக்கிறது. `TryAcquireError` `Closed` மற்றும் `NoPermit` ஐ வேறுபடுத்துகிறது, `ClosedError` சிக்னலைஸ் மூடப்பட்டுள்ளது என்பதைக் குறிக்கிறது. `TryRecvError` `Empty` மற்றும் `Closed` ஐ வேறுபடுத்துகிறது, `RecvError` ஒற்றை-மதிப்பு சேனல் மூடப்பட்டுள்ளது என்பதைக் குறிக்கிறது. `SendError<T>` மற்றும் `TrySendError<T>` அனுப்ப முடியாத மதிப்பைத் திருப்பிப் பெறுகின்றன, பின்னது `Full` மற்றும் `Closed` ஐ வேறுபடுத்துகிறது, மேலும் `into_inner` ஐ வழங்குகிறது.
