[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

ສັກກະພັນການຈັດຕັ້ງດິ່ງດຽວຂອງ hio, ປົກກຸ້ມໂຄກມູຕເຊັກ, ໂຄກອ່ານ-ຂຽນ, ສີໂມເອຊ, ສັບ ແລະ ຊ່ອງສອງປະເພດ.

ໃນ runtime, ລູ້ວລະບົບປະຕິບັດການແຕ່ລະລູ້ວຢູ່ຄິ່ງປະຕິບັດດຽວໂດຍດຽວ, ສັກກະພັນບໍ່ເຄີຍແບ່ງປັນຂ້າມລູ້ວ, ດັ່ງນັ້ນສະຖານະທັງໝົດແມ່ນໂຈມທ້າຍເຊັ່ນ cell ທຳມະດາ, ຖະໜົນຮ້ອນບໍ່ມີຄຳສັ່ງແອຕອມ. ຜູ້ຢູ່ລໍຖ້າຂອງໂຄກມູຕເຊັກ, ໂຄກອ່ານ-ຂຽນ, ສີໂມເອຊ, ສັບ ແລະ ຊ່ອງຫຼາຍຜູ້ສ້າງ ຈະໄວ້ໂຕ່ໃສ່ສຕັກຂອງຜູ້ກ່າວຄະ ແລະ ເຊື່ອມເຂົ້າລິສຖະຕະແຊັກ; ການຢຸດ, ເຫຼຽມ ແລະ ລ້າ ບໍ່ເຄີຍວາງເວລາທາງໜ້າ; ຊ່ອງຄ່າດຽວວາງ `Rc` ໃຫ້ສະຖານະແບ່ງປັນດຽວໜຶ່ງ. ເວລາປ່ອຍຊື່, ຈະສົ່ງອຸດົມຄັບໄປຫາໜ້າແຕະໂດຍກົງ, ບໍ່ເຮັດໃຫ້ຜູ້ຊູກຫຼາຍ ແລະ ບໍ່ສູນເຫຼືມການເຫຼຼຽມ.

## ຈຸດສຳຄັນຂອງການອອກແຮ່ງ

- ການລ້າທີ່ປອດໄພ: ເວລາ `select` ຫຼື ເວລາຜ່ານທັບຖອນ Future ທີ່ຢູ່ລໍຖ້າ, ຊ່ອງທີ່ຖືກຕັດອອກຈະຖືກຂຶ້ນແບບຖືກຕ້ອງ; ຜູ້ຢູ່ລໍຖ້າທີ່ໄດ້ຮັບອຸດົມຄັບຈະສຶກຄືນຊື່ ແລະ ສືບຕໍ່ເຫຼຼຽມຜູ້ຢູ່ລໍຖ້າຕໍ່ໄປ.
- ຜູ້ຂຽນເປັນໄພກ່ອນ: ເມື່ອແຕະຂອງໂຄກອ່ານ-ຂຽນບໍ່ຫວ່າງ, ຜູ້ອ່ານໃໝ່ບໍ່ເດີນຖີ່, ເພື່ອຊັບກັນຫຼຸດຜ່ອນການສະທ້ອນຂອງຜູ້ອ່ານຕໍ່ເນື່ອງຈະຍຸດຜູ້ຂຽນ.
- ບັນທຶກບາງສ່ວນ: ການປ່ອຍສີໂມເອຊຄັ້ງໜຶ່ງສາມາດຕອບສະໜອງຄວາມຕ້ອງການບາງສ່ວນຂອງຜູ້ຢູ່ລໍຖ້າໜ້າແຕະໄດ້ກ່ອນ, ລິຂໍທີ່ເຫຼືອຈະຖືກກັບກ່ຽວໄປຫາຮອບຕໍ່ໄປ, ຕົວເລກ ແລະ ລິຂໍບໍ່ສູນເຫຼືມ.
- ບັບເຈີລັງ: ຊ່ອງຫຼາຍຜູ້ສ້າງ-ດຽວເຮັດໃຊ້ຈະວາງພຽງໃນການສົ່ງຄັ້ງທຳອິດ, ຂະຫຍາຍຈົນເຖິງຈຳນວນທີ່ຕ້ອງການ, ແລະ ຫົດອັດຕະໂນມັດເມື່ອມີການໃຊ້ໜ້ອຍເປັນເວລາດົນ.

## ແຜ່ນໂຄງສ້າງໄຟລ໌

| ໄຟລ໌                    | ບຸກຄວາມເປັນຕົວ                                                         |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | ສະເພາະຂອງ package, ຄູນນຳສະເດີນປະກາດ ແລະ ທີ່ຮັກສາຄູນຢູ່ລໍຖ້າແບ່ງປັນ.    |
| `src/error.rs`          | ແຍະຂອງຄວາມຜິດສຳລັບໂຄກ, ລິຂໍ ແລະ ຊ່ອງ.                                  |
| `src/mutex.rs`          | ໂຄກມູຕເຊັກ, ຜູ້ບັງຄັບໂຄກ ແລະ Future ທີ່ຢູ່ລໍຖ້າ.                       |
| `src/rwlock.rs`         | ໂຄກອ່ານ-ຂຽນ, ຜູ້ບັງຄັບອ່ານ, ຜູ້ບັງຄັບຂຽນ ແລະ Future ທີ່ຢູ່ລໍຖ້າສອງແຍະ. |
| `src/sem.rs`            | ສີໂມເອຊບັນທຶກ, ລິຂໍແບບເຊັກ ແລະ Future ທີ່ຢູ່ລໍຖ້າ.                     |
| `src/notify.rs`         | ສັບດຽວຄັ້ງ ແລະ ສັບແບບກະຊາຍ.                                            |
| `src/oneshot.rs`        | ຊ່ອງຄ່າດຽວ.                                                            |
| `src/mpsc.rs`           | ຊ່ອງຫຼາຍຜູ້ສ້າງ-ດຽວເຮັດໃຊ້ຢູ່ໃນຈຳນວນຈຳກັດ.                             |
| `examples/sync_core.rs` | ການສະແດງຕົວຢ່າງການໃຊ້ສັກກະພັນທັງຫົວຢ່າງໃນບໍລິບໍດດິ່ງດຽວ.               |

## ການໃຊ້ ແລະ ເນື້ອທີ່ເຊື່ອມຕໍ່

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

ການສະແດງຕົວຢ່າງຈະໃຊ້ການປະຕິບັດໃນດິ່ງດຽວທີ່ເດັດ, ຜົນຜະລັດເປັນ `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## ເນື້ອທີ່ເຊື່ອມຕໍ່

### ໂຄກມູຕເຊັກ

`Mutex<T>` ໃຫ້ `new`, `try_lock`, `lock`, `is_locked`, `get_mut` ແລະ `into_inner`. `lock` ຄືນ `MutexLockFut`, ຜູ້ຢູ່ລໍຖ້າຈະຖືກຈັດຖີ່ຕາມ FIFO; `MutexGuard` ຮອງຮັບ `Deref` ແລະ `DerefMut`, ເມື່ອຖືກຍ່ອຍຈະສົ່ງໂຄກໄປຫາໜ້າແຕະ. `Mutex` ຍັງຮອງຮັບ `Default`, `From<T>` ແລະ `Debug` ອີກດ້ວຍ.

### ໂຄກອ່ານ-ຂຽນ

`RwLock<T>` ໃຫ້ `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` ແລະ `into_inner`. `RwLockReadFut` ແລະ `RwLockWriteFut` ຈະຜະລັດ `RwLockReadGuard` ແລະ `RwLockWriteGuard` ແຍກກັນ. ເມື່ອແຕະບໍ່ຫວ່າງ, ຜູ້ອ່ານໃໝ່ບໍ່ເດີນຖີ່, ແລະ ເວລາປ່ອຍໂຄກຂຽນຈະປ່ອຍຜູ້ອ່ານທີ່ຢູ່ຫຼັງໆຕໍ່ເນື່ອງໄປໜ້າແຕະ.

### ສີໂມເອຊ

`Semaphore::new` ສ້າງສີໂມເອຊ, ລີມິດຂອງລິຂໍແມ່ນ `MAX_PERMIT`. `acquire(n)` ຄືນ `AcquireFut`, ຜູ້ຢູ່ລໍຖ້າຈະຕອບສະໜອງຕາມ FIFO; `try_acquire(n)` ຄືນ `SemaphorePermit` ຫຼື `TryAcquireError` ໂດຍກົງ. `add_permit`, `forget_permit`, `available_permit`, `is_closed` ແລະ `close` ວາງແຈກຈຳນວນລິຂໍ ແລະ ສະຖານະປິດ. `SemaphorePermit` ໃຫ້ `cnt`, `forget`, `split` ແລະ `merge`, ແລະ ຈະຄືນລິຂໍອັດຕະໂນມັດເມື່ອທຳການເອີ້ນ.

### ສັບ

`Notify` ໃຫ້ `new`, `notified`, `notify_one` ແລະ `notify_waiter_li`. `notify_one` ຈະເຫຼຼຽມຜູ້ຢູ່ລໍຖ້າໜ້າແຕະ, ເມື່ອບໍ່ມີຜູ້ຢູ່ລໍຖ້າຈະຮັກສາລິຂໍຄັ້ງຕໍ່ໄປ; `notify_waiter_li` ຈະກະຊາຍເຫຼຼຽມຜູ້ຢູ່ລໍຖ້າທັງໝົດທີ່ຢູ່ໃນແຕະ. `Notified` ເຮັດໃຊ້ `Future<Output = ()>`, `enable` ສາມາດຈັດຫຼຸກໄວ້ໂດຍບໍ່ມີຜູ້ເຫຼຼຽມ.

### ຊ່ອງຄ່າດຽວ

`oneshot::channel::<T>()` ຄືນ `(Sender<T>, Receiver<T>)`. `Sender::send` ຈະໃຊ້ຕົວເອງ ແລະ ຂຽນຄ່າດຽວໜຶ່ງ, `is_closed` ແລະ `closed` ສຳຫຼຸດ ຫຼື ຢູ່ລໍຖ້າການປິດຂອງຜູ້ຮັບ. `Receiver` ເປັນ `Future<Output = Result<T, RecvError>>` ໂດຍຕົວເອງ, `try_recv` ແລະ `close` ເປັນທາງກາງທີ່ມີ.

### ຊ່ອງຫຼາຍຜູ້ສ້າງ-ດຽວເຮັດໃຊ້

`mpsc::channel::<T>(cap)` ຄືນ `Sender<T>` ທີ່ສາມາດເກັດລວງໄດ້ ແລະ `Receiver<T>` ດຽວໜຶ່ງ, `cap` ຕ້ອງໃຫຍ່ກວ່າສູນ.

`Sender` ໃຫ້ `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` ແລະ `max_capacity`. ບັບເຈີຈະຖືກວາງພຽງເທື່ອທຳອິດທີ່ສົ່ງ, ຂະຫຍາຍຕາມຄວາມຕ້ອງການຈົນເຖິງ `cap`; ເມື່ອຈຳນວນທີ່ບັນທຶກພໍ, `send` ຄືນ `SendFut`, ເຮັດໃຫ້ຜູ້ສົ່ງຖືກຈັດຕາມ FIFO ແລະ ຢູ່ລໍຖ້າ.

`Receiver` ໃຫ້ `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` ແລະ `max_capacity`. `recv_many(out, limit)` ຈະຍ້າຍຄ່າຈຳນວນນຳໜາ `limit` ແລະ ຄືນຈຳນວນ; ຄືນ `0` ໝາຍເຖິງວ່າຊ່ອງຖືກປິດ ແລະ ຫວ່າງແລ້ວ, ຫຼື `limit` ເອງເປັນສູນ. `close` ຈະຢຸດການຮັບຄ່າໃໝ່, ແລະ ສະແດງ `SendError` ເພື່ອເຫຼຼຽມຜູ້ສົ່ງທີ່ຢູ່ລໍຖ້າ.

### ຄວາມຜິດ

`TryLockError::WouldBlock` ໝາຍເຖິງວ່າການໂຄກທີ່ບໍ່ບັງຄັບຂອງລົ້ມເຫຼວ. `TryAcquireError` ສະແດງແຍກ `Closed` ກັບ `NoPermit`, `ClosedError` ໝາຍເຖິງວ່າສີໂມເອຊຖືກປິດ. `TryRecvError` ສະແດງແຍກ `Empty` ກັບ `Closed`, `RecvError` ໝາຍເຖິງວ່າຊ່ອງຄ່າດຽວຖືກປິດ. `SendError<T>` ແລະ `TrySendError<T>` ຈະຮັກສາຄ່າທີ່ສົ່ງບໍ່ພື້ນ, ທີ່ສອງສະແດງແຍກ `Full` ກັບ `Closed`, ແລະ ໃຫ້ `into_inner`.
