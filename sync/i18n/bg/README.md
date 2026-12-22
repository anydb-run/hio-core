[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Едноядрени примитиви за синхронизация на hio, обхващащи mutex, заключване за четене/запис, семафор, нотификация и два вида канали.

По време на изпълнение всяка нишка на операционната система разполага изключително с едно изпълнително ядро; примитивите никога не се споделят между нишки, затова цялото състояние се пази в обикновени клетки, а по горещия път няма атомарни инструкции. Чакащите при mutex, заключване за четене/запис, семафор, нотификация и MPSC канал поставят възел в стека на извикващия и го включват в интрузивен свързан списък; приспиването, събуждането и отменянето не разпределят памет; oneshot каналът разпределя `Rc` само за едно споделено състояние. При освобождаване на ресурс собствеността се предава направо на първия в опашката, като така се избягват както ефектът „thundering herd“, така и загубените събуждания.

## Акценти на дизайна

- Безопасност при отмяна: когато `select` или таймаут изхвърли чакащ Future, връзката се премахва точно; чакащият, който вече е получил собствеността, връща ресурса и продължава да събужда следващите чакащи.
- Приоритет на писателите: щом опашката на заключването за четене/запис стане непразна, новите читатели не се вмъкват напред, което предотвратява непрекъснат поток от читатели да доведе до гладуване на писателите.
- Частично запълване: едно освобождаване на семафор може първо да удовлетвори частична заявка на чакащия начело на опашката, а останалите разрешения се оставят за следващия кръг; нито редът, нито разрешенията се губят.
- Мързелив буфер: MPSC каналът се разпределя едва при първото изпращане, расте до заявения капацитет и след продължително ниско натоварване автоматично се свива.

## Файлова структура

| Файл                    | Съдържание                                                                       |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Обзор на пакета, публични експорти и споделен възел за изчакване.                |
| `src/error.rs`          | Типове грешки за заключване, разрешения и канали.                                |
| `src/mutex.rs`          | Mutex, mutex guard и чакащ Future.                                               |
| `src/rwlock.rs`         | Заключване за четене/запис, guard за четене, guard за запис и два чакащи Future. |
| `src/sem.rs`            | Броящ семафор, наем на разрешение и чакащ Future.                                |
| `src/notify.rs`         | Единична и широкоизлъчваща нотификация.                                          |
| `src/oneshot.rs`        | Канал с една стойност.                                                           |
| `src/mpsc.rs`           | Ограничен MPSC канал.                                                            |
| `examples/sync_core.rs` | Демонстрация, изпълняваща всичките шест примитива в едноядрен контекст.          |

## Употреба и интерфейси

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

Демонстрацията се изпълнява на детерминистично едно ядро и извежда `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Интерфейси

### Mutex

`Mutex<T>` предоставя `new`, `try_lock`, `lock`, `is_locked`, `get_mut` и `into_inner`. `lock` връща `MutexLockFut`; чакащите се нареждат във FIFO ред; `MutexGuard` реализира `Deref` и `DerefMut` и при унищожаване предава заключването на първия в опашката. `Mutex` също реализира `Default`, `From<T>` и `Debug`.

### Заключване за четене/запис

`RwLock<T>` предоставя `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` и `into_inner`. `RwLockReadFut` и `RwLockWriteFut` съответно произвеждат `RwLockReadGuard` и `RwLockWriteGuard`. Когато опашката не е празна, новите читатели не се вмъкват напред; при освобождаване на заключването за запис наведнъж се допускат последователните читатели в началото на опашката.

### Семафор

`Semaphore::new` създава семафор с горна граница на разрешенията `MAX_PERMIT`. `acquire(n)` връща `AcquireFut`; чакащите получават достъп по FIFO; `try_acquire(n)` веднага връща `SemaphorePermit` или `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` и `close` управляват броя на разрешенията и състоянието на затваряне. `SemaphorePermit` предоставя `cnt`, `forget`, `split` и `merge`; при унищожаване разрешението автоматично се връща.

### Нотификация

`Notify` предоставя `new`, `notified`, `notify_one` и `notify_waiter_li`. `notify_one` събужда чакащия начело на опашката; ако няма чакащи, запазва едно разрешение. `notify_waiter_li` излъчва събуждане към чакащите, които вече са били на опашката към момента на извикването. `Notified` реализира `Future<Output = ()>`, а `enable` позволява предварителна регистрация без предоставяне на waker.

### Oneshot канал

`oneshot::channel::<T>()` връща `(Sender<T>, Receiver<T>)`. `Sender::send` консумира себе си и записва единствената стойност; `is_closed` и `closed` проверяват или изчакват затваряне от страна на получателя. `Receiver` самият е `Future<Output = Result<T, RecvError>>`; `try_recv` и `close` образуват синхронния път.

### MPSC канал

`mpsc::channel::<T>(cap)` връща клонируем `Sender<T>` и единствен `Receiver<T>`; `cap` трябва да е по-голямо от нула.

`Sender` предоставя `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` и `max_capacity`. Буферът се разпределя едва при първото изпращане и расте при нужда до `cap`; когато слотовете се изчерпат, `send` връща `SendFut` и поставя изпращача на опашка за изчакване по FIFO.

`Receiver` предоставя `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` и `max_capacity`. `recv_many(out, limit)` премества наведнъж най-много `limit` стойности и връща броя им; връщане на `0` означава, че каналът е затворен и изпразнен, или че самият `limit` е нула. `close` спира приемането на нови стойности и събужда блокираните изпращачи с `SendError`.

### Грешки

`TryLockError::WouldBlock` означава неуспешно неблокиращо заключване. `TryAcquireError` различава `Closed` и `NoPermit`; `ClosedError` означава, че семафорът е затворен. `TryRecvError` различава `Empty` и `Closed`; `RecvError` означава, че каналът с една стойност е затворен. `SendError<T>` и `TrySendError<T>` запазват стойността, която не е могла да бъде изпратена; вторият различава `Full` и `Closed` и предоставя `into_inner`.
