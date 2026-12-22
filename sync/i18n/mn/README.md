[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio-ийн ган цасцын синхронизацийн эхлэлүүд, mutex, унших-бичлэх зэрэг, semaphore, мэдэгдэл болон хоёр төрлийн каналыг агуулна.

Гүйлгэлттэд OS хандалт бүр нэг гүйцэтгэл цасцыг өөрөө даах бөгөөд эхлэлүүд хэзээ ч хандалт хооронд хуваалцагддаггүй. Тиймээс бүх төлөвийг хуучин нэгжээр дамжуулдаг, халуун замд атом заавар байхгүй. Mutex, унших-бичлэх зэрэг, semaphore, мэдэгдэл болон олон үйлдвэрлэгчтэй каналын хүлээгчид нодыг дуудлагчийн stack дээр хийж оршуулсан холбоосын жагсаалт руу хадгалдаг; түхэгдэх, охирчлах, цуцлах үед дэлгэрүүлэлт хийхгүй. Нэг утгатай канал зөвхөн нэг хуваасан төлөвд `Rc` дэлгэрүүлдэг. Сунгуулахдаа эзэншлэлийг шууд багийн түүвэр рүү өгдөг, иймд толгойн бүлэг үүсгэхгүй, сэргэлт алдагдахгүй.

## Зарчимд гол зүйлүүд

- Цуцлахад хамгаалах: `select` эсвэл хугацаа дуусгасны үед хүлээгч Future-ийг наашдаг бол нарийн зэрэгцүүлэх; эзэншлэлийг эдлсэн хүлээгч сунгуулалтыг буцааж нийлүүлнэ.
- Бичигч түүвэр: унших-бичлэх зэргийн жагсаалт хоосон биш үед шинэ уншагч хэсгэлэхгүй, илүү урт уншагчийн урсгаар бичигчийг унахаас сэргийлнэ.
- Хэсэгтэй дүүргэх: semaphore-ийн нэг сунгуулалт багийн түүврийн хүлээгчийн зарим хүссэн зүйлээ эхлээд хангаж, үлдсэн зөвшөөрлийг дараагийн эргэлтэд үлдээдэг; дараалал болон зөвшөөрөл хоёулаа алдагдахгүй.
- Хойд хувь: олон үйлдвэрлэгч нэг хүлээн авагчтай канал эхний илгээлд дэлгэрүүлдэг, шаардсан хүчин чадалд хүртэл өсгөж, урт хугацаагай бага ашиглалтын дараа автоматаар бууруулдаг.

## Файлын бүтц

| Файл                    | Агуулга                                                                           |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Пакетийн ерөнхий тайлбар, нийтлэг экспортууд болон хуваасан хүлээх нод.           |
| `src/error.rs`          | Зэрэг олох, зөвшөөрөл, каналын алдааны төрлүүд.                                   |
| `src/mutex.rs`          | Mutex, mutex хамгаалалт болон хүлээх Future.                                      |
| `src/rwlock.rs`         | Унших-бичлэх зэрэг, унших хамгаалалт, бичлэх хамгаалалт болон хоёр хүлээх Future. |
| `src/sem.rs`            | Тоолох semaphore, зөвшөөрлийн түрээс болон хүлээх Future.                         |
| `src/notify.rs`         | Нэг удаа болон ясагдсан мэдэгдэл.                                                 |
| `src/oneshot.rs`        | Нэг утгатай канал.                                                                |
| `src/mpsc.rs`           | Хязгаартай олон үйлдвэрлэгч нэг хүлээн авагчтай канал.                            |
| `examples/sync_core.rs` | Ган цасцын контекст дээр бүх зургад эхлэлийг ажиллуулах demo.                     |

## Ашиглалт болон хэлүүрлэл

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

Demo-г тодорхойлолтын ган цасц дээр гүйцэтгэнэ, гаралт нь `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` байна.

## Хэлүүрлэл

### Mutex

`Mutex<T>` нь `new`, `try_lock`, `lock`, `is_locked`, `get_mut`, `into_inner`-ийг дэвшүүлдэг. `lock` нь `MutexLockFut` буцааж, хүлээгчид FIFO дарааллаар жагсаж; `MutexGuard` нь `Deref` болон `DerefMut`-ийг хэрэгжүүлж, таслалтад зэргийг багийн түүвэр рүү өгнө. `Mutex` нь `Default`, `From<T>`, `Debug`-ийг мөн хэрэгжүүлдэг.

### Унших-бичлэх зэрэг

`RwLock<T>` нь `new`, `try_read`, `try_write`, `read`, `write`, `get_mut`, `into_inner`-ийг дэвшүүлдэг. `RwLockReadFut` болон `RwLockWriteFut` нь харгалзан `RwLockReadGuard` болон `RwLockWriteGuard` үүсгэнэ. Жагсаалт хоосон биш үед шинэ уншагч хэсгэлэхгүй, бичлэх зэргийг сунгуулахдаа багийн түүврийн дараалсан уншагчдыг нэгэн зэрэг өгнө.

### Semaphore

`Semaphore::new` нь semaphore үүсгэж, зөвшөөрлийн дээд хязгаар нь `MAX_PERMIT` байна. `acquire(n)` нь `AcquireFut` буцааж, хүлээгчид FIFO дарааллаар эдлэнэ; `try_acquire(n)` нь шууд `SemaphorePermit` эсвэл `TryAcquireError` буцаана. `add_permit`, `forget_permit`, `available_permit`, `is_closed`, `close` нь зөвшөөрлийн тоо болон хаагдсан төлөвийг удирдана. `SemaphorePermit` нь `cnt`, `forget`, `split`, `merge`-ийг дэвшүүлж, таслалтад зөвшөөрлийг автоматаар буцаана.

### Мэдэгдэл

`Notify` нь `new`, `notified`, `notify_one`, `notify_waiter_li`-ийг дэвшүүлдэг. `notify_one` нь багийн түүврийн хүлээгчийг охирчолно, хүлээгч байхгүй үед дараагийн зөвшөөрлийг хадгална; `notify_waiter_li` нь дуудлага үед аль хэдийн жагссан хүлээгчдийг ясагдсан мэдэгдлээр охирчолно. `Notified` нь `Future<Output = ()>`-ийг хэрэгжүүлж, `enable` нь охирчлагчгүйгээр урьдчилан бүртгэл хийж болно.

### Нэг утгатай канал

`oneshot::channel::<T>()` нь `(Sender<T>, Receiver<T>)` буцаана. `Sender::send` нь өөрийгөө хэрэглээд цорын ганц утгыг бичнэ, `is_closed` болон `closed` нь хүлээн авагчийн хаагдсаныг шалгах эсвэл хүлээхэд ашиглагдана. `Receiver` нь өөрөө `Future<Output = Result<T, RecvError>>` бөгөөд `try_recv` болон `close` нь синхрон замаар ашиглагдана.

### Олон үйлдвэрлэгч нэг хүлээн авагчтай канал

`mpsc::channel::<T>(cap)` нь давж болно `Sender<T>` болон цорын ганц `Receiver<T>`-ийг буцаана, `cap` нь тэгээс том байх ёстой.

`Sender` нь `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity`, `max_capacity`-ийг дэвшүүлдэг. Буфер зөвхөн эхний илгээлд дэлгэрүүлдэг, шаардлаас нь хамааран `cap` хүртэл өсгөдөг; орон зай дуусгасны үед `send` нь `SendFut` буцааж, илгээгчийг FIFO-аар түхэгдүүлнэ.

`Receiver` нь `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity`, `max_capacity`-ийг дэвшүүлдэг. `recv_many(out, limit)` нь нэг удаад хамгийн ихдээ `limit` тооны утгыг зурвасдаж тоог буцаана; `0` буцаах нь канал хаагдсан хоосон эсвэл `limit` нь тэг гэдгээр илэрхийлэнэ. `close` нь шинэ утгын хүлээлтийг зогсоож, `SendError`-ээр татсан илгээгчдийг охирчолно.

### Алдаа

`TryLockError::WouldBlock` нь блок хийхгүй зэрэг олох хэтийг илэрхийлнэ. `TryAcquireError` нь `Closed` болон `NoPermit`-ийг ялж, `ClosedError` нь semaphore хаагдсан гэсэн утгатай. `TryRecvError` нь `Empty` болон `Closed`-ийг ялж, `RecvError` нь нэг утгатай канал хаагдсан гэдгийг илэрхийлнэ. `SendError<T>` болон `TrySendError<T>` нь илгээгдээгүй утгыг хадгалдаг, хоёр дахь нь `Full` болон `Closed`-ийг ялгаж, `into_inner`-ийг дэвшүүлдэг.
