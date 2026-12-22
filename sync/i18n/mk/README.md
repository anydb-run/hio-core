[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Еднојадрени синхронизациони примитиви на hio, кои покриваат mutex, read-write lock, семафор, известување и два вида канали.

Во извршното време секоја нишка на оперативниот систем ексклузивно поседува едно извршно јадро, а примитивите никогаш не се споделуваат меѓу нишки, па сите состојби ги носат обични ќелии; жешките патеки немаат атомски инструкции. Чекачите на mutex, read-write lock, семафор, известување и каналот со повеќе производители ги ставаат јазлите на стекот на повикувачот и ги врзуваат во интрузивна поврзана листа; суспендирањето, разбудувањето и откажувањето не алоцираат меморија; каналот со една вредност алоцира `Rc` само за една споделена состојба. При ослободување на ресурс, сопственоста директно се предава на главата на редот, без ефект на исплашено стадо и без загубени разбудувања.

## Дизајнерски цели

- Безбедност при откажување: кога `select` или истекувањето на времето отфрла Future што чека, јазолот прецизно се отстранува од листата; чекачот што веќе добил сопственост го враќа ресурсот и продолжува да ги разбудува следните чекачи.
- Приоритет на писатели: штом редот на заклучувачот за читање/пишување не е празен, новите читачи повеќе не се вметнуваат, со што се избегнува постојан тек на читачи да предизвика глад кај писателите.
- Делумно задоволување: едно ослободување на семафор може прво да задоволи дел од барањето на чекачот на главата на редот, а преостанатите дозволи се оставаат за следниот круг; ниту редоследот, ниту дозволите не се губат.
- Одложен бафер: баферот на каналот со повеќе производители и еден потрошувач се алоцира само при првото праќање, расте до бараниот капацитет, а по долг период на ниска употреба автоматски се намалува.

## Распоред на датотеки

| Датотека                | Содржина                                                                                  |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Преглед на пакетот, јавни експорти и споделени јазли за чекање.                           |
| `src/error.rs`          | Типови грешки за заклучување, дозволи и канали.                                           |
| `src/mutex.rs`          | Mutex, mutex guard и Future за чекање.                                                    |
| `src/rwlock.rs`         | Заклучувач за читање/пишување, чувар за читање, чувар за пишување и два Future за чекање. |
| `src/sem.rs`            | Бројачки семафор, закуп на дозвола и Future за чекање.                                    |
| `src/notify.rs`         | Еднократно и емитувано известување.                                                       |
| `src/oneshot.rs`        | Канал со една вредност.                                                                   |
| `src/mpsc.rs`           | Ограничен канал со повеќе производители и еден потрошувач.                                |
| `examples/sync_core.rs` | Демонстрација која ги извршува сите шест вида примитиви во еднојадрен контекст.           |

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

Демонстрацијата се извршува на детерминистичко еднојадрено јадро, а излезот е `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Интерфејс

### Mutex

`Mutex<T>` ги обезбедува `new`, `try_lock`, `lock`, `is_locked`, `get_mut` и `into_inner`. `lock` враќа `MutexLockFut`, а чекачите се редат по FIFO; `MutexGuard` ги имплементира `Deref` и `DerefMut`, и при уништување го предава заклучувањето на главата на редот. `Mutex` исто така ги имплементира `Default`, `From<T>` и `Debug`.

### Заклучувач за читање/пишување

`RwLock<T>` ги обезбедува `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` и `into_inner`. `RwLockReadFut` и `RwLockWriteFut` соодветно враќаат `RwLockReadGuard` и `RwLockWriteGuard`. Кога редот не е празен, новите читачи повеќе не се вметнуваат; при ослободување на заклучувањето за пишување, одеднаш се пуштаат последователните читачи од главата на редот.

### Семафор

`Semaphore::new` создава семафор со максимален број дозволи `MAX_PERMIT`. `acquire(n)` враќа `AcquireFut`, а чекачите добиваат по FIFO; `try_acquire(n)` веднаш враќа `SemaphorePermit` или `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` и `close` управуваат со бројот на дозволи и состојбата на затворање. `SemaphorePermit` обезбедува `cnt`, `forget`, `split` и `merge`, и при уништување автоматски ја враќа дозволата.

### Известување

`Notify` ги обезбедува `new`, `notified`, `notify_one` и `notify_waiter_li`. `notify_one` го разбудува чекачот на главата на редот; ако нема чекачи, зачувува една дозвола. `notify_waiter_li` со емитување ги разбудува чекачите што биле во редот во моментот на повикувањето. `Notified` го имплементира `Future<Output = ()>`, а `enable` овозможува однапред да се регистрира без да се обезбеди разбудувач.

### Канал со една вредност

`oneshot::channel::<T>()` враќа `(Sender<T>, Receiver<T>)`. `Sender::send` го консумира себе и ја запишува единствената вредност; `is_closed` и `closed` проверуваат или чекаат приемниот крај да се затвори. `Receiver` е самиот `Future<Output = Result<T, RecvError>>`, а `try_recv` и `close` го сочинуваат синхрониот пат.

### Канал со повеќе производители и еден потрошувач

`mpsc::channel::<T>(cap)` враќа `Sender<T>` што може да се клонира и единствен `Receiver<T>`; `cap` мора да биде поголем од нула.

`Sender` ги обезбедува `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` и `max_capacity`. Баферот се алоцира само при првото праќање и по потреба расте до `cap`; кога слотовите ќе се исцрпат, `send` враќа `SendFut` и го става праќачот на чекање по FIFO.

`Receiver` ги обезбедува `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` и `max_capacity`. `recv_many(out, limit)` одеднаш пренесува најмногу `limit` вредности и го враќа бројот; враќањето `0` значи дека каналот е затворен и испразнет или дека самиот `limit` е нула. `close` запира примање нови вредности и со `SendError` ги разбудува блокираните праќачи.

### Грешки

`TryLockError::WouldBlock` означува неуспешно неблокирачко заклучување. `TryAcquireError` прави разлика меѓу `Closed` и `NoPermit`, а `ClosedError` означува дека семафорот е затворен. `TryRecvError` прави разлика меѓу `Empty` и `Closed`, а `RecvError` означува дека каналот со една вредност е затворен. `SendError<T>` и `TrySendError<T>` ја зачувуваат вредноста што не можела да се испрати; вториот прави разлика меѓу `Full` и `Closed` и обезбедува `into_inner`.
