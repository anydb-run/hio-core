[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

primitive ซิงโครไนซ์แบบ single-core ของ hio ครอบคลุม mutex, rwlock, semaphore, notification และ channel สองประเภท

ใน runtime แต่ละ OS thread จะครอบครอง execution core หนึ่งตัวแบบ exclusive primitive ไม่เคย share ข้าม thread ดังนั้น state ทั้งหมดจึงใช้ cell ธรรมดา ไม่มี atomic instruction ใน hot path ผู้รอของ mutex, rwlock, semaphore, notification และ multi-producer channel จะวาง node บน stack ของผู้เรียกแล้วแขวนเป็น intrusive list การ suspend, wakeup และ cancel ไม่ alloc memory; single-value channel ใช้ `Rc` สำหรับ state หนึ่งตัวเท่านั้น เมื่อปล่อย resource จะส่ง ownership ให้หัวคิวโดยตรง ไม่เกิด thundering herd และไม่หล่น wakeup

## จุดเน้นการออกแบบ

- ปลอดภัยต่อการ cancel: เมื่อ `select` หรือ timeout ทิ้ง Future ที่กำลังรอ จะตัดออกจาก intrusive list ได้อย่างแม่นยำ; ผู้รอที่ได้ ownership แล้วจะคืน resource และไป wakeup ผู้รอถัดไป
- Writer-priority: เมื่อคิวของ rwlock ไม่ว่างแล้ว ผู้อ่านรายใหม่จะไม่แทรกคิว ป้องกันไม่ให้ stream ของ reader ต่อเนื่อง starve ผู้รอเขียน
- เติมบางส่วน: การคืน permit หนึ่งครั้งของ semaphore สามารถตอบสนองคำขอส่วนเดียวของหัวคิวได้ก่อน ส่วน permit ที่เหลือจะเก็บไว้สำหรับรอบถัดไป ทั้งลำดับและ permit ไม่สูญหาย
- บัฟเฟอร์แบบ lazy: multi-producer single-consumer channel จะถูกจัดสรรเมื่อนำส่งครั้งแรก โตจนถึง capacity ที่ต้องการ แล้วหดลงอัตโนมัติเมื่อการใช้งานต่ำเป็นเวลานาน

## โครงสร้างไฟล์

| ไฟล์                    | เนื้อหา                                                    |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | ภาพรวมระดับ package, export สาธารณะ และ shared wait node   |
| `src/error.rs`          | ประเภท error ของการ lock, permit และ channel               |
| `src/mutex.rs`          | mutex, mutex guard และ Future สำหรับรอ                     |
| `src/rwlock.rs`         | rwlock, read guard, write guard และ Future สำหรับรอ 2 ตัว  |
| `src/sem.rs`            | counting semaphore, permit lease และ Future สำหรับรอ       |
| `src/notify.rs`         | notification แบบเดียวและแบบ broadcast                      |
| `src/oneshot.rs`        | single-value channel                                       |
| `src/mpsc.rs`           | bounded multi-producer single-consumer channel             |
| `examples/sync_core.rs` | ตัวอย่างที่รัน primitive ทั้ง 6 ชนิดบน single-core context |

## การใช้งานและ interface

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

ตัวอย่างรันบน deterministic single-core ให้ออกมาเป็น `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`

## Interface

### Mutex

`Mutex<T>` มี `new`, `try_lock`, `lock`, `is_locked`, `get_mut` และ `into_inner` `lock` คืนค่า `MutexLockFut` ผู้รอเข้าคิวแบบ FIFO; `MutexGuard` implement `Deref` และ `DerefMut` เมื่อ drop จะส่ง lock ให้หัวคิว `Mutex` ยัง implement `Default`, `From<T>` และ `Debug`

### RwLock

`RwLock<T>` มี `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` และ `into_inner` `RwLockReadFut` และ `RwLockWriteFut` ผลิต `RwLockReadGuard` และ `RwLockWriteGuard` ตามลำดับ เมื่อคิวไม่ว่างแล้วผู้อ่านรายใหม่จะไม่แทรกคิว เมื่อปล่อย write lock จะปล่อยผู้อ่านที่ติดต่อกันที่หัวคิวพร้อมกัน

### Semaphore

`Semaphore::new` สร้าง semaphore มีเพดาน permit ที่ `MAX_PERMIT` `acquire(n)` คืนค่า `AcquireFut` ผู้รอรับแบบ FIFO; `try_acquire(n)` คืนค่า `SemaphorePermit` หรือ `TryAcquireError` ทันที `add_permit`, `forget_permit`, `available_permit`, `is_closed` และ `close` ควบคุมจำนวน permit และสถานะการปิด `SemaphorePermit` มี `cnt`, `forget`, `split` และ `merge` คืน permit อัตโนมัติเมื่อ drop

### Notification

`Notify` มี `new`, `notified`, `notify_one` และ `notify_waiter_li` `notify_one` wakeup ผู้รอที่หัวคิว ถ้าไม่มีผู้รอจะเก็บสิทธิ์สำหรับครั้งถัดไป; `notify_waiter_li` broadcast wakeup ผู้รอที่เข้าคิวอยู่แล้ว ณ ขณะเรียก `Notified` implement `Future<Output = ()>` และ `enable` สามารถลงทะเบียนล่วงหน้าได้โดยไม่ต้องมี waker

### Single-value channel

`oneshot::channel::<T>()` คืนค่า `(Sender<T>, Receiver<T>)` `Sender::send` หมดตัวและเขียนค่าเดียว `is_closed` และ `closed` ตรวจสอบหรือรอก่อนที่ receiver จะปิด `Receiver` โดยตัวมันเองคือ `Future<Output = Result<T, RecvError>>` ส่วน `try_recv` และ `close` เป็น synchronous path

### Multi-producer single-consumer channel

`mpsc::channel::<T>(cap)` คืนค่า `Sender<T>` ที่ clone ได้และ `Receiver<T>` ตัวเดียว `cap` ต้องมากกว่าศูนย์

`Sender` มี `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` และ `max_capacity` บัฟเฟอร์จะถูกจัดสรรเมื่อนำส่งครั้งแรก โตตามต้องการจนถึง `cap`; เมื่อ slot หมด `send` จะคืนค่า `SendFut` และ suspend ผู้ส่งแบบ FIFO

`Receiver` มี `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` และ `max_capacity` `recv_many(out, limit)` โยกค่าไม่เกิน `limit` รายการพร้อมกันแล้วคืนจำนวน; คืน `0` หมายความว่า channel ปิดและว่างแล้ว หรือ `limit` เป็นศูนย์ `close` หยุดรับค่าใหม่และ wakeup ผู้ส่งที่ block อยู่ด้วย `SendError`

### Error

`TryLockError::WouldBlock` หมายถึงการ lock แบบ non-blocking ไม่สำเร็จ `TryAcquireError` แยก `Closed` กับ `NoPermit` ส่วน `ClosedError` หมายถึง semaphore ปิดแล้ว `TryRecvError` แยก `Empty` กับ `Closed` และ `RecvError` หมายถึง single-value channel ปิดแล้ว `SendError<T>` และ `TrySendError<T>` เก็บค่าที่ไม่สามารถส่งได้ ตัวหลังแยก `Full` กับ `Closed` และให้ `into_inner`
