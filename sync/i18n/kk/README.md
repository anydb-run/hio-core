[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio ның бір ядролы синхрондау примитивтері: мутекс, оқу-жазу құлыптары, семафор, хабарлама және екі түрлі арна қамтылған.

Орындау кезінде әрбір ОЖ жиегі бірегей орындау ядросын иемденеді; примитивтер жиектер арасында ешқашан ортақпайтындықтан, барлық күй қалыпты ұяшықтар арқылы ұсталады, ыстық жолдарда атомдық нұсқаулар қолданылмайды. Мутекс, оқу-жазу құлыптары, семафор, хабарлама және көп өндіруші арналардың күтпешілері түйіндерді шақырушы стекіндегі интрузивті тізбекке қосады; тоқтату, ояту және болдырмау ешқандай жады бөлмейді; бір мән арнасы тек бір ортақ күй үшін `Rc` бөледі. Ресурстарды босатқанда меншік қатардың басына тікелей тапсырылады — тобырға ояту да, оятудың жоғалуы да болмайды.

## Жобалау ерекшеліктері

- Болдырмау қауіпсіздігі: `select` немесе таймер күтіп тұрған Future-ді тастағанда нақты тізбектен алынады; меншік алған күтпеші ресурсты қайтарады және келесі күтпешілерді оятуды жалғастырады.
- Жазушыға басымдық: оқу-жазу құлыптың қатары бос емес болғанда жаңа оқырмандар кезекті бұзбайды, үздіксіз оқу ағыны жазушыны аштыққа ұшыратпау үшін.
- Қолданылған бөлік орындалу: семафордың бір рет босатуы қатардың басындағы күтпешінің сұрамының бір бөлігін алдымен қанағаттандыра алады, қалған рұқсаттар келесі айналымға қалдырылады; кезек реті де, рұқсаттар да жоғалмайды.
- Кешіктірілген буферлеу: көп өндіруші, бір тұтынушы арнасы алғашқы жібергенде ғана бөлінеді, сұралған сыйымдылыққа дейін өседі, ұзақ уақыт төмен жүктеме болғаннан кейін автоматты түрде қысқады.

## Файл құрылымы

| Файл                    | Мазмұны                                                                  |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Пакет шолуы, ашық экспорттар және ортақ күту түйіні.                     |
| `src/error.rs`          | Құлыптау, рұқсат және арна қателік түрлері.                              |
| `src/mutex.rs`          | Мутекс құлыбы, мутекс қорғаушысы және күту Future-і.                     |
| `src/rwlock.rs`         | Оқу-жазу құлыбы, оқу қорғаушысы, жазу қорғаушысы және екі күту Future-і. |
| `src/sem.rs`            | Санау семафоры, рұқсат жалғауы және күту Future-і.                       |
| `src/notify.rs`         | Бір реттік және таратылған хабарлама.                                    |
| `src/oneshot.rs`        | Бір мән арнасы.                                                          |
| `src/mpsc.rs`           | Шектеулі көп өндіруші, бір тұтынушы арнасы.                              |
| `examples/sync_core.rs` | Бір ядролы контексте барлық алты примитивті орындау демонстрациясы.      |

## Пайдалану және интерфейс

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

Демонстрация анық бір ядролыда орындалады, нәтиже: `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Интерфейс

### Мутекс құлыбы

`Mutex<T>` `new`, `try_lock`, `lock`, `is_locked`, `get_mut` және `into_inner` ұсынады. `lock` `MutexLockFut` қайтарады, күтпешілер FIFO бойынша кезектеседі; `MutexGuard` `Deref` және `DerefMut` іске асырады, құрылым кезінде құлыпты қатардың басына тапсырады. `Mutex` қосымша `Default`, `From<T>` және `Debug` іске асырады.

### Оқу-жазу құлыбы

`RwLock<T>` `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` және `into_inner` ұсынады. `RwLockReadFut` және `RwLockWriteFut` сәйкесінше `RwLockReadGuard` және `RwLockWriteGuard` береді. Қатар бос емес болғанда жаңа оқырмандар кезекті бұзбайды, жазу құлыбын босатқанда қатардың басындағы жалғасқан оқырмандар бір ретте жігерледі.

### Семафор

`Semaphore::new` семафор жасайды, рұқсат шегі `MAX_PERMIT`. `acquire(n)` `AcquireFut` қайтарады, күтпешілер FIFO бойынша алады; `try_acquire(n)` бірден `SemaphorePermit` немесе `TryAcquireError` қайтарады. `add_permit`, `forget_permit`, `available_permit`, `is_closed` және `close` рұқсат саны мен жабу күйін басқарады. `SemaphorePermit` `cnt`, `forget`, `split` және `merge` ұсынады, құрылым кезінде рұқсатты автоматты түрде қайтарады.

### Хабарлама

`Notify` `new`, `notified`, `notify_one` және `notify_waiter_li` ұсынады. `notify_one` қатардың басындағы күтпешіні оятады, күтпеші болмаса келесі рұқсатты сақтайды; `notify_waiter_li` шақыру кезінде қатарда тұрған күтпешілерге таратып оятады. `Notified` `Future<Output = ()>` іске асырады, `enable` оятырмансыз алдын ала тіркеуге мүмкіндік береді.

### Бір мән арнасы

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` қайтарады. `Sender::send` өзін жұтады және жалғыз мәнді жазып, `is_closed` және `closed` қабылдаушы жағының жабылғанын сұрайды немесе күтеді. `Receiver` өзін `Future<Output = Result<T, RecvError>>` ретінде іске асырады, `try_recv` және `close` синхронды жол құрайды.

### Көп өндіруші, бір тұтынушы арнасы

`mpsc::channel::<T>(cap)` клондалатын `Sender<T>` және жалғыз `Receiver<T>` қайтарады, `cap` нөлден үлкен болуы тиіс.

`Sender` `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` және `max_capacity` ұсынады. Буфер алғашқы жібергенде ғана бөлінеді, `cap` дейін қажеттілік бойынша өседі; ұяшықтар таусылғанда `send` `SendFut` қайтарады, жіберушіні FIFO бойынша тоқтатады.

`Receiver` `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` және `max_capacity` ұсынады. `recv_many(out, limit)` бір ретте ең көбі `limit` мәнді көшіріп, санын қайтарады; `0` қайтару арнаның жабылып босағанын немесе `limit`-тің өзінде нөл екенін білдіреді. `close` жаңа мәндерді қабылдауды тоқтатады және блогтанған жіберушілерді `SendError` арқылы оятады.

### Қателіктер

`TryLockError::WouldBlock` блоктаспау құлыптау сәтсіз болғанын білдіреді. `TryAcquireError` `Closed` және `NoPermit` айырады, `ClosedError` семафор жабылғанын білдіреді. `TryRecvError` `Empty` және `Closed` айырады, `RecvError` бір мән арнасы жабылғанын білдіреді. `SendError<T>` және `TrySendError<T>` жіберілмеген мәнді сақтайды, соңғысы `Full` және `Closed` айырады және `into_inner` ұсынады.
