[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Одинадужные примитивы синхронизации hio: мьютекс, RWLock, семафор, Notify и два вида каналов.

В рантайме каждый поток ОС独占ивает одно ядро; примитивы никогда не разделяются между потоками, поэтому всё состояние хранится в обычных ячейках, а в горячих путях отсутствуют атомарные инструкции. Ожидатели мьютекса, RWLock, семафора, Notify и мультисанк-канала размещают узлы на стеке вызывающего и встраивают их в интрузивные списки; приостановка, пробуждение и отмена не выделяют память; одновальный канал выделяет `Rc` только для одного общего состояния. При освобождении ресурса право собственности передаётся сразу в голову очереди — без толпы и без потери пробуждений.

## Ключевые решения

- Безопасность отмены: при отбрасывании ожидающего Future через `select` или по таймауту узел точно вытесняется из списка; получивший право собственности ожидатель возвращает ресурс и продолжает пробуждать последующих ожидателей.
- Приоритет писателя: как только очередь RWLock становится непустой, новые читатели не встают впереди, что исключает голод писателя при непрерывном потоке читателей.
- Частичное заполнение: одно освобождение семафора может удовлетворить лишь часть запроса ведущего ожидателя; оставшиеся разрешения откладываются до следующего цикла — ни порядок, ни разрешения не теряются.
- Ленивое буферизация: у мультисанк-однопотреблительного канала память выделяется только при первой отправке, буфер растёт до запрашиваемой ёмкости, а при длительном низком использовании автоматически сжимается.

## Структура файлов

| Файл                    | Содержание                                                        |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Общее описание пакета, публичные экспорт и общий узел ожидания.   |
| `src/error.rs`          | Типы ошибок для блокировок, разрешений и каналов.                 |
| `src/mutex.rs`          | Мьютекс, мьютекс-гард и Future ожидания.                          |
| `src/rwlock.rs`         | RWLock, guard для чтения, guard для записи и два Future ожидания. |
| `src/sem.rs`            | Счётный семафор, лизинг разрешения и Future ожидания.             |
| `src/notify.rs`         | Одиночное и broadcast-уведомление.                                |
| `src/oneshot.rs`        | Одновальный канал.                                                |
| `src/mpsc.rs`           | Ограниченный мультисанк-однопотреблительный канал.                |
| `examples/sync_core.rs` | Демонстрация всех шести примитивов в контексте одного ядра.       |

## Использование и интерфейс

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

Демонстрация выполняется на детерминированном одинадужном ядре; вывод: `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Интерфейс

### Мьютекс

`Mutex<T>` предоставляет `new`, `try_lock`, `lock`, `is_locked`, `get_mut` и `into_inner`. `lock` возвращает `MutexLockFut`; ожидатели выстраиваются по FIFO. `MutexGuard` реализует `Deref` и `DerefMut`; при деструкции передаёт блокировку в голову очереди. `Mutex` также реализует `Default`, `From<T>` и `Debug`.

### RWLock

`RwLock<T>` предоставляет `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` и `into_inner`. `RwLockReadFut` и `RwLockWriteFut` порождают `RwLockReadGuard` и `RwLockWriteGuard` соответственно. Если очередь непустая, новые читатели не встают впереди; при освобождении блокировки записи пропускается весь блок последовательных читателей в голове очереди.

### Семафор

`Semaphore::new` создаёт семафор с верхним пределом разрешений `MAX_PERMIT`. `acquire(n)` возвращает `AcquireFut`; ожидатели получают разрешения по FIFO. `try_acquire(n)` немедленно возвращает `SemaphorePermit` или `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` и `close` управляют числом разрешений и состоянием закрытия. `SemaphorePermit` предоставляет `cnt`, `forget`, `split` и `merge`; при деструкции разрешение автоматически возвращается.

### Уведомление

`Notify` предоставляет `new`, `notified`, `notify_one` и `notify_waiter_li`. `notify_one` пробуждает ожидателя в голове очереди; если ожидателей нет, запоминает разрешение на одно следующее срабатывание. `notify_waiter_li` рассылает пробуждение всем ожидателям, уже стоящим в очереди на момент вызова. `Notified` реализует `Future<Output = ()>`; `enable` позволяет зарегистрироваться без предоставления пробуждателя.

### Одновальный канал

`oneshot::channel::<T>()` возвращает `(Sender<T>, Receiver<T>)`. `Sender::send` потребляет себя и записывает единственное значение; `is_closed` и `closed` запрашивают или ожидают закрытие на стороне приёмника. `Receiver` сам является `Future<Output = Result<T, RecvError>>`; `try_recv` и `close` образуют синхронный путь.

### Мультисанк-однопотреблительный канал

`mpsc::channel::<T>(cap)` возвращает клонируемый `Sender<T>` и единственный `Receiver<T>`; `cap` должен быть больше нуля.

`Sender` предоставляет `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` и `max_capacity`. Буфер выделяется только при первой отправке и растёт по мере необходимости до `cap`; при исчерпании слотов `send` возвращает `SendFut`, приостанавливая отправителя по FIFO.

`Receiver` предоставляет `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` и `max_capacity`. `recv_many(out, limit)` переносит за один вызов не более `limit` значений и возвращает их количество; возвращаемое `0` означает, что канал закрыт и опорожнен, или `limit` равен нулю. `close` прекращает приём новых значений и пробуждает заблокированных отправителей с `SendError`.

### Ошибки

`TryLockError::WouldBlock` обозначает неудачу неблокирующей блокировки. `TryAcquireError` различает `Closed` и `NoPermit`; `ClosedError` означает, что семафор закрыт. `TryRecvError` различает `Empty` и `Closed`; `RecvError` означает закрытие одновального канала. `SendError<T>` и `TrySendError<T>` сохраняют не отправленное значение; второе различает `Full` и `Closed` и предоставляет `into_inner`.
