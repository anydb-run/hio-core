[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio синхронизациони примитиви за једно језгро, који покривају мутекс, RW браву, семафор, обавештења и две врсте канала.

У време извршавања свака нит оперативног система поседује сопствено извршно језгро; примитиви се никада не деле између нити, па је целокупно стање смештено у обичне ћелије, а врућа путања не садржи атомичне инструкције. Чекачи мутекса, RW браве, семафора, обавештења и канала са више произвођача стављају чвор на стек позиваоца и повезују га у интрузивну повезану листу; суспендовање, буђење и отказивање не алоцирају меморију; канал са једном вредношћу алоцира `Rc` само за једно дељено стање. Приликом ослобађања ресурса власништво се директно предаје глави реда, без ефекта крда и без изгубљених буђења.

## Кључне пројектне одлике

- Безбедност отказивања: када `select` или истек временског ограничења одбаци Future који чека, чвор се прецизно уклања из повезане листе; чекач који је већ добио власништво враћа ресурс и наставља да буди наредне чекаче.
- Предност писаца: када ред RW браве није празан, нови читачи више не прескачу ред, што спречава да стални прилив читача изгладни писце.
- Делимично попуњавање: једно ослобађање семафора може прво да задовољи делимичан захтев чекача на почетку реда, а преостале дозволе остају за следећи круг; ни редослед ни дозволе се не губе.
- Одложени пуфер: канал са више произвођача и једним потрошачем алоцира се тек при првом слању, расте до захтеваног капацитета и аутоматски се смањује након дужег периода ниске искоришћености.

## Распоред датотека

| Датотека                | Садржај                                                                    |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Преглед на нивоу пакета, јавни извози и дељени чворови чекања.             |
| `src/error.rs`          | Типови грешака за закључавање, дозволе и канале.                           |
| `src/mutex.rs`          | Мутекс, мутекс-гарда и Future за чекање.                                   |
| `src/rwlock.rs`         | RW брава, гарда за читање, гарда за писање и два Future-а за чекање.       |
| `src/sem.rs`            | Бројећи семафор, закуп дозволе и Future за чекање.                         |
| `src/notify.rs`         | Појединачна и групна обавештења.                                           |
| `src/oneshot.rs`        | Канал са једном вредношћу.                                                 |
| `src/mpsc.rs`           | Ограничени канал са више произвођача и једним потрошачем.                  |
| `examples/sync_core.rs` | Демонстрација која покреће свих шест примитива у једнојезгарном контексту. |

## Употреба и интерфејс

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

Демонстрација се извршава у детерминистичком једнојезгарном контексту, а излаз је `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Интерфејс

### Мутекс

`Mutex<T>` пружа `new`, `try_lock`, `lock`, `is_locked`, `get_mut` и `into_inner`. `lock` враћа `MutexLockFut`, а чекачи се редослеђују у FIFO редоследу; `MutexGuard` имплементира `Deref` и `DerefMut` и приликом уништавања предаје закључавање глави реда. `Mutex` такође имплементира `Default`, `From<T>` и `Debug`.

### RW брава

`RwLock<T>` пружа `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` и `into_inner`. `RwLockReadFut` и `RwLockWriteFut` редом дају `RwLockReadGuard` и `RwLockWriteGuard`. Док ред није празан, нови читачи не прескачу ред; приликом ослобађања браве за писање једнократно се пропуштају узастопни читачи са почетка реда.

### Семафор

`Semaphore::new` ствара семафор, са горњом границом дозвола `MAX_PERMIT`. `acquire(n)` враћа `AcquireFut`, а чекачи добијају дозволе у FIFO редоследу; `try_acquire(n)` одмах враћа `SemaphorePermit` или `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` и `close` управљају бројем дозвола и стањем затварања. `SemaphorePermit` пружа `cnt`, `forget`, `split` и `merge` и аутоматски враћа дозволу приликом уништавања.

### Обавештења

`Notify` пружа `new`, `notified`, `notify_one` и `notify_waiter_li`. `notify_one` буди чекача на почетку реда, а ако нема чекача, чува једну дозволу за будућност; `notify_waiter_li` групно буди чекаче који су били у реду у тренутку позива. `Notified` имплементира `Future<Output = ()>`, а `enable` омогућава претходну регистрацију без достављања објекта за буђење.

### Канал са једном вредношћу

`oneshot::channel::<T>()` враћа `(Sender<T>, Receiver<T>)`. `Sender::send` троши себе и уписује једину вредност; `is_closed` и `closed` проверавају или чекају да се пријемна страна затвори. `Receiver` је сам `Future<Output = Result<T, RecvError>>`, а `try_recv` и `close` чине синхрони пут.

### Канал са више произвођача и једним потрошачем

`mpsc::channel::<T>(cap)` враћа `Sender<T>` који се може клонирати и јединствени `Receiver<T>`; `cap` мора бити већи од нуле.

`Sender` пружа `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` и `max_capacity`. Пуфер се алоцира тек при првом слању и расте по потреби до `cap`; када се слотови исцрпе, `send` враћа `SendFut` и суспендује пошиљаоца у FIFO редоследу.

`Receiver` пружа `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` и `max_capacity`. `recv_many(out, limit)` у једном позиву премешта највише `limit` вредности и враћа њихов број; повратак `0` значи да је канал затворен и испражњен, или да је сам `limit` нула. `close` зауставља пријем нових вредности и буди блокиране пошиљаоце грешком `SendError`.

### Грешке

`TryLockError::WouldBlock` означава неуспех неблокирајућег закључавања. `TryAcquireError` разликује `Closed` и `NoPermit`, а `ClosedError` означава да је семафор затворен. `TryRecvError` разликује `Empty` и `Closed`, а `RecvError` означава да је канал са једном вредношћу затворен. `SendError<T>` и `TrySendError<T>` чувају вредност која није могла бити послата; потоњи разликује `Full` и `Closed` и нуди `into_inner`.
