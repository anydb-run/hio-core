[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio ର ସିଙ୍ଗଲ୍-କୋର୍ ସିଙ୍କ୍ରୋନାଇଜେସନ୍ ପ୍ରିମିଟିଭ୍ଗୁଡ଼ିକ, ଯେଉଁଥିରେ ମ୍ୟୁଟେକ୍ସ ଲକ୍, ରିଡ୍-ରାଇଟ୍ ଲକ୍, ସେମାଫୋର୍, ନୋଟିଫିକେସନ୍ ଏବଂ ଦୁଇ ପ୍ରକାରର ଚ୍ୟାନେଲ୍ ଅନ୍ତର୍ଭୁକ୍ତ।

ରନଟାଇମରେ ପ୍ରତ୍ୟେକ ଅପରେଟିଂ ସିଷ୍ଟମ୍ ଥ୍ରେଡ୍ ଏକ କାର୍ଯ୍ୟନିର୍ବାହୀ କୋର୍ ଏକ୍ସକ୍ଲୁସିଭ୍ ଭାବେ ଧରିରଖେ, ଏବଂ ପ୍ରିମିଟିଭ୍ଗୁଡ଼ିକ କଦାପି ଥ୍ରେଡ୍ ମଧ୍ୟରେ ଅଂଶୀଦାର ହୁଏ ନାହିଁ, ତେଣୁ ସମସ୍ତ ସ୍ଥିତି ସାଧାରଣ ସେଲ୍ ଦ୍ୱାରା ବହନ କରାଯାଏ ଏବଂ ହଟ୍ ପାଥ୍ରେ କୌଣସି ଆଟୋମିକ୍ ନିର୍ଦ୍ଦେଶ ନଥାଏ। ମ୍ୟୁଟେକ୍ସ ଲକ୍, ରିଡ୍-ରାଇଟ୍ ଲକ୍, ସେମାଫୋର୍, ନୋଟିଫିକେସନ୍ ଏବଂ ମଲ୍ଟି-ପ୍ରୋଡ୍ୟୁସର୍ ଚ୍ୟାନେଲ୍ର ଅପେକ୍ଷାକାରୀମାନେ ନୋଡ୍କୁ କଲର୍ ଷ୍ଟାକ୍ ଉପରେ ରଖି ଏକ ଇନଭେସିଭ୍ ଲିଙ୍କଡ୍ ଲିଷ୍ଟରେ ଯୋଡ଼ିଥାନ୍ତି; ସସ୍ପେଣ୍ଡ୍, ୱେକ୍ ଅପ୍ ଏବଂ କ୍ୟାନସେଲେସନ୍ ସମୟରେ କୌଣସି ମେମୋରୀ ଆଲୋକେଟ୍ ହୁଏ ନାହିଁ; ୱାନ୍ସଟ୍ ଚ୍ୟାନେଲ୍ କେବଳ ଏକ ଅଂଶୀଦାର ସ୍ଥିତି ପାଇଁ `Rc` ଆଲୋକେଟ୍ କରେ। ସମ୍ପଦ ମୁକ୍ତ କରିବାବେଳେ ସିଧାସଳଖ କ୍ୱିଉର ମୁଖ୍ୟକୁ ମାଲିକାନା ଦିଆଯାଏ, ଯାହା ଦ୍ୱାରା ଥଣ୍ଡରିଂ ହର୍ଡ୍ ହୁଏ ନାହିଁ କିମ୍ବା ୱେକ୍ ଅପ୍ ହରାଯାଏ ନାହିଁ।

## ଡିଜାଇନ୍ ମୁଖ୍ୟ ବିନ୍ଦୁ

- କ୍ୟାନସେଲ୍ ସୁରକ୍ଷିତ: `select` କିମ୍ବା ଟାଇମଆଉଟ୍ ଅପେକ୍ଷାରତ Future କୁ ଛାଡ଼ିଦେବା ସମୟରେ ଲିଙ୍କକୁ ସଠିକ୍ ଭାବରେ ହଟାଇ ଦିଆଯାଏ; ଯେଉଁ ଅପେକ୍ଷାକାରୀ ମାଲିକାନା ପାଇସାରିଛି ସେ ସମ୍ପଦ ଫେରାଇ ଦେବ ଏବଂ ପରବର୍ତ୍ତୀ ଅପେକ୍ଷାକାରୀମାନଙ୍କୁ ୱେକ୍ କରିବା ଜାରି ରଖିବ।
- ରାଇଟର୍ ପ୍ରାଧାନ୍ୟ: ରିଡ୍-ରାଇଟ୍ ଲକ୍ ର କ୍ୱିଉ ଏକଦା ଅଣ-ଖାଲି ହେଲେ, ନୂଆ ପାଠକମାନେ ଆଉ ଆଗରେ ପଶିବେ ନାହିଁ, ଯାହା ଦ୍ୱାରା ଅବିରତ ପାଠକ ପ୍ରବାହ ଲେଖକମାନଙ୍କୁ ଷ୍ଟାର୍ଭ୍ କରିବ ନାହିଁ।
- ଆଂଶିକ ପୂରଣ: ସେମାଫୋର୍ ର ଏକ ରିଲିଜ୍ ପ୍ରଥମେ କ୍ୱିଉ ମୁଖ୍ୟ ଅପେକ୍ଷାକାରୀର ଆଂଶିକ ଅନୁରୋଧ ପୂରଣ କରିପାରେ, ଅବଶିଷ୍ଟ ପରମିଟ୍ ପରବର୍ତ୍ତୀ ରାଉଣ୍ଡ ପାଇଁ ରଖାଯାଏ; କ୍ରମ ଏବଂ ପରମିଟ୍ ଉଭୟ ହରାଯିବ ନାହିଁ।
- ବିଳମ୍ବିତ ବଫରିଂ: ମଲ୍ଟି-ପ୍ରୋଡ୍ୟୁସର୍ ସିଙ୍ଗଲ୍-କନ୍ସ୍ୟୁମର୍ ଚ୍ୟାନେଲ୍ ପ୍ରଥମ ପଠାଇବା ସମୟରେ ହିଁ ଆଲୋକେଟ୍ ହୁଏ, ଅନୁରୋଧିତ କ୍ଷମତା ପର୍ଯ୍ୟନ୍ତ ବଢ଼େ, ଏବଂ ଦୀର୍ଘକାଳ କମ୍ ବ୍ୟବହାର ପରେ ସ୍ୱୟଂଚାଳିତ ଭାବେ ସଙ୍କୁଚିତ ହୁଏ।

## ଫାଇଲ୍ ବିନ୍ୟାସ

| ଫାଇଲ୍                   | ବିଷୟବସ୍ତୁ                                                             |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | ପ୍ୟାକେଜ୍-ସ୍ତରୀୟ ସାରାଂଶ, ସାର୍ବଜନୀନ ଏକ୍ସପୋର୍ଟ ଏବଂ ଅଂଶୀଦାର ଅପେକ୍ଷା ନୋଡ୍। |
| `src/error.rs`          | ଲକ୍, ପରମିଟ୍ ଏବଂ ଚ୍ୟାନେଲ୍ ର ତ୍ରୁଟି ପ୍ରକାର।                             |
| `src/mutex.rs`          | ମ୍ୟୁଟେକ୍ସ ଲକ୍, ମ୍ୟୁଟେକ୍ସ ଗାର୍ଡ ଏବଂ ଅପେକ୍ଷାରତ Future।                  |
| `src/rwlock.rs`         | ରିଡ୍-ରାଇଟ୍ ଲକ୍, ରିଡ୍ ଗାର୍ଡ, ରାଇଟ୍ ଗାର୍ଡ ଏବଂ ଦୁଇଟି ଅପେକ୍ଷାରତ Future।   |
| `src/sem.rs`            | କାଉଣ୍ଟିଂ ସେମାଫୋର୍, ପରମିଟ୍ ଲିଜ୍ ଏବଂ ଅପେକ୍ଷାରତ Future।                  |
| `src/notify.rs`         | ଏକଥର ଓ ପ୍ରସାରଣ ନୋଟିଫିକେସନ୍।                                           |
| `src/oneshot.rs`        | ୱାନ୍ସଟ୍ ଚ୍ୟାନେଲ୍।                                                     |
| `src/mpsc.rs`           | ସୀମିତ ମଲ୍ଟି-ପ୍ରୋଡ୍ୟୁସର୍ ସିଙ୍ଗଲ୍-କନ୍ସ୍ୟୁମର୍ ଚ୍ୟାନେଲ୍।                  |
| `examples/sync_core.rs` | ସିଙ୍ଗଲ୍-କୋର୍ କନଟେକ୍ସଟ୍ରେ ସମସ୍ତ ଛଅ ପ୍ରକାରର ପ୍ରିମିଟିଭ୍ ଚଲାଉଥିବା ଡେମୋ।   |

## ବ୍ୟବହାର ଏବଂ ଇଣ୍ଟରଫେସ୍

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

ଏହି ଡେମୋ ଏକ ଡିଟର୍ମିନିଷ୍ଟିକ୍ ସିଙ୍ଗଲ୍-କୋର୍ ଉପରେ ଚାଲେ ଏବଂ ଏହାର ଆଉଟପୁଟ୍ ହେଉଛି `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`।

## ଇଣ୍ଟରଫେସ୍

### ମ୍ୟୁଟେକ୍ସ ଲକ୍

`Mutex<T>` ଏ `new`, `try_lock`, `lock`, `is_locked`, `get_mut` ଏବଂ `into_inner` ପ୍ରଦାନ କରେ। `lock` `MutexLockFut` ଫେରାଏ, ଅପେକ୍ଷାକାରୀମାନେ FIFO ଅନୁସାରେ ଲାଇନ୍ କରନ୍ତି; `MutexGuard` `Deref` ଏବଂ `DerefMut` ଲାଗୁ କରେ, ଏବଂ ଡ୍ରପ୍ ସମୟରେ ଲକ୍କୁ କ୍ୱିଉ ମୁଖ୍ୟକୁ ଦେଇଦିଏ। `Mutex` ଆହୁରି `Default`, `From<T>` ଏବଂ `Debug` ଲାଗୁ କରେ।

### ରିଡ୍-ରାଇଟ୍ ଲକ୍

`RwLock<T>` ଏ `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` ଏବଂ `into_inner` ପ୍ରଦାନ କରେ। `RwLockReadFut` ଏବଂ `RwLockWriteFut` ଯଥାକ୍ରମେ `RwLockReadGuard` ଏବଂ `RwLockWriteGuard` ଉତ୍ପାଦନ କରେ। କ୍ୱିଉ ଅଣ-ଖାଲି ଥିଲେ ନୂଆ ପାଠକମାନେ ଆଉ ଆଗରେ ପଶିବେ ନାହିଁ; ରାଇଟ୍ ଲକ୍ ମୁକ୍ତ କରିବା ସମୟରେ କ୍ୱିଉ ମୁଖ୍ୟରେ କ୍ରମାଗତ ଭାବରେ ଥିବା ପାଠକମାନଙ୍କୁ ଏକାଥରେ ଅନୁମତି ଦିଆଯାଏ।

### ସେମାଫୋର୍

`Semaphore::new` ଏକ ସେମାଫୋର୍ ସୃଷ୍ଟି କରେ, ଯାହାର ପରମିଟ୍ ସର୍ବୋଚ୍ଚ ସୀମା `MAX_PERMIT`। `acquire(n)` `AcquireFut` ଫେରାଏ, ଅପେକ୍ଷାକାରୀମାନେ FIFO ଅନୁସାରେ ପାଆନ୍ତି; `try_acquire(n)` ତୁରନ୍ତ `SemaphorePermit` କିମ୍ବା `TryAcquireError` ଫେରାଏ। `add_permit`, `forget_permit`, `available_permit`, `is_closed` ଏବଂ `close` ପରମିଟ୍ ସଂଖ୍ୟା ଓ ବନ୍ଦ ସ୍ଥିତିକୁ ପରିଚାଳନା କରେ। `SemaphorePermit` `cnt`, `forget`, `split` ଏବଂ `merge` ପ୍ରଦାନ କରେ, ଏବଂ ଡ୍ରପ୍ ସମୟରେ ସ୍ୱୟଂଚାଳିତ ଭାବେ ପରମିଟ୍ ଫେରାଇଦିଏ।

### ନୋଟିଫିକେସନ୍

`Notify` `new`, `notified`, `notify_one` ଏବଂ `notify_waiter_li` ପ୍ରଦାନ କରେ। `notify_one` କ୍ୱିଉ ମୁଖ୍ୟ ଅପେକ୍ଷାକାରୀକୁ ୱେକ୍ କରେ; କୌଣସି ଅପେକ୍ଷାକାରୀ ନ ଥିଲେ ଏକ ପରମିଟ୍ ସଞ୍ଚୟ କରେ; `notify_waiter_li` କଲ୍ ସମୟରେ ଲାଇନରେ ଥିବା ଅପେକ୍ଷାକାରୀମାନଙ୍କୁ ପ୍ରସାରଣ କରି ୱେକ୍ କରେ। `Notified` `Future<Output = ()>` ଲାଗୁ କରେ, ଏବଂ `enable` ୱେକର୍ ନ ଦେଇ ମଧ୍ୟ ପୂର୍ବରୁ ପଞ୍ଜୀକରଣ କରିପାରେ।

### ୱାନ୍ସଟ୍ ଚ୍ୟାନେଲ୍

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` ଫେରାଏ। `Sender::send` ନିଜକୁ ଗ୍ରହଣ କରେ ଏବଂ ଏକକ ମୂଲ୍ୟ ଲେଖେ; `is_closed` ଏବଂ `closed` ରିସିଭର୍ ପାଶ୍ୱ ବନ୍ଦ ହେବା ବିଷୟରେ ପଚାରେ ବା ଅପେକ୍ଷା କରେ। `Receiver` ନିଜେ `Future<Output = Result<T, RecvError>>`; `try_recv` ଏବଂ `close` ସିଙ୍କ୍ରୋନସ୍ ପାଥ୍ ଗଠନ କରେ।

### ମଲ୍ଟି-ପ୍ରୋଡ୍ୟୁସର୍ ସିଙ୍ଗଲ୍-କନ୍ସ୍ୟୁମର୍ ଚ୍ୟାନେଲ୍

`mpsc::channel::<T>(cap)` କ୍ଲୋନ୍ କରାଯାଇପାରୁଥିବା `Sender<T>` ଏବଂ ଅନନ୍ୟ `Receiver<T>` ଫେରାଏ, `cap` ଅବଶ୍ୟ ଶୂନ୍ୟରୁ ଅଧିକ ହେବା ଆବଶ୍ୟକ।

`Sender` `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` ଏବଂ `max_capacity` ପ୍ରଦାନ କରେ। ବଫର୍ ପ୍ରଥମ ପଠାଇବା ସମୟରେ ହିଁ ଆଲୋକେଟ୍ ହୁଏ ଏବଂ ଆବଶ୍ୟକତା ଅନୁସାରେ `cap` ପର୍ଯ୍ୟନ୍ତ ବଢ଼େ; ସ୍ଲଟ୍ ଶେଷ ହେଲେ `send` `SendFut` ଫେରାଏ, ଯାହା ପଠାକାରୀକୁ FIFO ଅନୁସାରେ ସସ୍ପେଣ୍ଡ୍ କରେ।

`Receiver` `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` ଏବଂ `max_capacity` ପ୍ରଦାନ କରେ। `recv_many(out, limit)` ଏକକ ଥରରେ ଅଧିକରୁ ଅଧିକ `limit` ଟି ମୂଲ୍ୟ ସ୍ଥାନାନ୍ତର କରେ ଏବଂ ସଂଖ୍ୟା ଫେରାଏ; `0` ଫେରାଇବା ଅର୍ଥ ଚ୍ୟାନେଲ୍ ବନ୍ଦ ହୋଇଛି ଏବଂ ଖାଲି ହୋଇଗଲାଣି, କିମ୍ବା `limit` ନିଜେ ଶୂନ୍ୟ ଅଟେ। `close` ନୂଆ ମୂଲ୍ୟ ଗ୍ରହଣ କରିବା ବନ୍ଦ କରେ ଏବଂ ଅବରୋଧିତ ପ୍ରେରକମାନଙ୍କୁ `SendError` ସହ ୱେକ୍ କରେ।

### ତ୍ରୁଟି

`TryLockError::WouldBlock` ଅବରୋଧକ ନ କରି ଲକ୍ କରିବା ବିଫଳତାକୁ ସୂଚାଏ। `TryAcquireError` `Closed` ଏବଂ `NoPermit` ମଧ୍ୟରେ ଭେଦ କରେ; `ClosedError` ସେମାଫୋର୍ ବନ୍ଦ ହୋଇଥିବା ସୂଚାଏ। `TryRecvError` `Empty` ଏବଂ `Closed` ମଧ୍ୟରେ ଭେଦ କରେ; `RecvError` ୱାନ୍ସଟ୍ ଚ୍ୟାନେଲ୍ ବନ୍ଦ ହୋଇଥିବା ସୂଚାଏ। `SendError<T>` ଏବଂ `TrySendError<T>` ପଠାଇ ହୋଇନଥିବା ମୂଲ୍ୟକୁ ସଂରକ୍ଷିତ ରଖେ; ପରବର୍ତ୍ତୀଟି `Full` ଏବଂ `Closed` ମଧ୍ୟରେ ଭେଦ କରେ ଏବଂ `into_inner` ପ୍ରଦାନ କରେ।
