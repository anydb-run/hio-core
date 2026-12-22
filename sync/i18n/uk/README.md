[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Одноядерні синхронізаційні примітиви hio: виключний лок, lock для читання/запису, семафор, сповіщення та два види каналів.

У рантаймі кожен потік ОС має виключно одне ядро виконання, примітиви ніколи не спільні між потоками, тому весь стан зберігається у звичайних клітинах, а гарячий шлях не містить атомних інструкцій. Очікувачі виключного лока, lock для читання/запису, семафора, сповіщення та багатопроизвідникового каналу розміщують вузли на стеку викликанта в інтрузивному зв'язковому списку; підвіс, пробудження та скасування не виділяють пам'ять; канал з одним значенням виділяє лише один спільний стан `Rc`. При звільненні ресурсів власність безпосередньо передається голові черги, що унеможливлює й «розбуркане стадо», й втрату пробудження.

## Ключові аспекти проєкту

- Безпека скасування: при відкиданні Future очікування через `select` або тайм-аут відбувається точне зняття з ланцюжка; очікувач, що вже отримав власність, повертає ресурс та продовжує пробуджувати наступних очікувачів.
- Пріоритет запису: якщо черга lock для читання/запису не порожня, нові читачі не вставляються в чергу, щоб постійний потік читачів не голодував виконавця.
- Часткове заповнення: одне звільнення семафора може задовольнити частковий запит очікувача на чолі черги, а залишкові дозволи зберігаються для наступного кола; ні порядок, ні дозволи не втрачаються.
- Лінгаровий буфер: багатопроизвідниково-односпоживачий канал виділяє буфер лише при першому відправленні, розширюється на вимогу до запитаної ємності та автоматично звужується після тривалого низького навантаження.

## Структура файлів

| Файл                    | Зміст                                                                                |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Огляд на рівні пакета, публічний експорт та спільний вузол очікування.               |
| `src/error.rs`          | Типи помилок для блокування, дозволів і каналів.                                     |
| `src/mutex.rs`          | Виключний лок, виключна охоронка та Future очікування.                               |
| `src/rwlock.rs`         | Lock для читання/запису, охоронка читання, охоронка запису та два Future очікування. |
| `src/sem.rs`            | Лічильний семафор, оренда дозволів та Future очікування.                             |
| `src/notify.rs`         | Одноразове та широке сповіщення.                                                     |
| `src/oneshot.rs`        | Канал з одним значенням.                                                             |
| `src/mpsc.rs`           | Обмежений багатопроизвідниково-односпоживачий канал.                                 |
| `examples/sync_core.rs` | Демонстрація всіх шести примітивів у контексті одного ядра.                          |

## Використання та інтерфейс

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

Демонстрація працює у детермінованому одноядерному середовищі, вивід: `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Інтерфейс

### Виключний лок

`Mutex<T>` надає `new`, `try_lock`, `lock`, `is_locked`, `get_mut` та `into_inner`. `lock` повертає `MutexLockFut`; очікувачі ставляться в чергу за FIFO; `MutexGuard` реалізує `Deref` та `DerefMut` і при руйнуванні передає лок голові черги. `Mutex` також реалізує `Default`, `From<T>` та `Debug`.

### Lock для читання/запису

`RwLock<T>` надає `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` та `into_inner`. `RwLockReadFut` та `RwLockWriteFut` утворюють відповідно `RwLockReadGuard` та `RwLockWriteGuard`. Якщо черга не порожня, нові читачі не вставляються в чергу; при звільненні lock запису одразу відпускаються послідовні читачі на чолі черги.

### Семафор

`Semaphore::new` створює семафор із обмеженням дозволів `MAX_PERMIT`. `acquire(n)` повертає `AcquireFut`; очікувачі отримують дозволи за FIFO; `try_acquire(n)` негайно повертає `SemaphorePermit` або `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` та `close` керують кількістю дозволів і станом закриття. `SemaphorePermit` надає `cnt`, `forget`, `split` та `merge`; при руйнуванні дозволи повертаються автоматично.

### Сповіщення

`Notify` надає `new`, `notified`, `notify_one` та `notify_waiter_li`. `notify_one` пробуджує очікувача на чолі черги; якщо очікувачів немає, зберігає один дозвіл для наступного разу. `notify_waiter_li` пробуджує всіх очікувачів, що стояли в черзі на момент виклику. `Notified` реалізує `Future<Output = ()>`; `enable` дозволяє заздалегіть зареєструватися без надання пробуджувача.

### Канал з одним значенням

`oneshot::channel::<T>()` повертає `(Sender<T>, Receiver<T>)`. `Sender::send` споживає себе й записує єдине значення; `is_closed` та `closed` опитують або очікують закриття кінця прийому. `Receiver` сам є `Future<Output = Result<T, RecvError>>`; `try_recv` та `close` утворюють синхронний шлях.

### Багатопроизвідниково-односпоживачий канал

`mpsc::channel::<T>(cap)` повертає клонуваного `Sender<T>` та єдиного `Receiver<T>`; `cap` має бути більшим за нуль.

`Sender` надає `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` та `max_capacity`. Буфер виділяється лише при першому відправленні та розширюється на вимогу до `cap`; при вичерпанні слотів `send` повертає `SendFut` і підвішує відправника за FIFO.

`Receiver` надає `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` та `max_capacity`. `recv_many(out, limit)` за раз переміщує до `limit` значень і повертає кількість; повернення `0` означає, що канал закрито та вичерпано, або сам `limit` дорівнює нулю. `close` припиняє прийом нових значень і пробуджує заблокованих відправників з `SendError`.

### Помилки

`TryLockError::WouldBlock` означає невдале неблокувальне блокування. `TryAcquireError` розрізняє `Closed` та `NoPermit`; `ClosedError` вказує на закриття семафора. `TryRecvError` розрізняє `Empty` та `Closed`; `RecvError` вказує на закриття каналу з одним значенням. `SendError<T>` та `TrySendError<T>` зберігають невідправлене значення; друге розрізняє `Full` та `Closed` і надає `into_inner`.
