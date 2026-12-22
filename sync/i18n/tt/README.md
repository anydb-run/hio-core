[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio бер төшле синхронлаштыру башлангычлары: mutex, укыру-язылу кәләгече, semaphore, хәбәр итү һәм ике төр канал.

Рантимда һәр ОС трекы үз башкару төшен тоташтыра, башлангычлар треклар аша уртаклаштырылмый, шуңа күрә барлык халәт гади cell-ларда тотыла, җылы юлда атомар буйлар юк. Mutex, укыру-язылу кәләгече, semaphore, хәбәр итү һәм күп җитештерүче каналларның көтеүчеләре узелларын чакыручы стекина тоташтырып, кертүчеле зәңгәргә эләктерәләр; туктату, уяту һәм юкка чыгару яңа хәтер бүлеми. Бер кыйммәтле канал бер генә уртак халәт өчен `Rc` бүлә. Ресурсларны чыгаргач, тизмә башына бирелә — җирәү (thundering herd) тудырмый, уяту югалмый да.

## Дизайн нокталары

- Кире алу иминлеге: `select` яки вакыт чикләнүе көтүчелек (Future) ташлагач, төгәл зәңгәрдән алына; ресурсны алып алган көтеүче аны кире бирә һәм арттагы көтеүчеләрне дә уята.
- Язу өстенлекле: укыру-язылу кәләгече тизмәсе буш булмаса, яңа укучылар алда үтмиләр — озак укучы агымы язучыларны асларга (starve) бирмәсен өчен.
- Кисәген тутыру: semaphore бер тапкыр чыгару тизмә башындагы көтеүченең кисәген генә үтәргә мөмкин, калганы икенче туклама өчен кала; тәртип дә, рөхсәт дә югалмый.
- Кичектерелгән буфер: күп җитештерүче бер алу каналы буферны беренче җибәргәндә генә бүлә, соралган сыйлыкка кадәр арта, озак киме юклангач автоматик кимә.

## Файллар бүленеше

| Файл                    | Эчтәлек                                                                       |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Пакет тасвирламасы, ачык экспортлаулар һәм уртак көтү узеле.                  |
| `src/error.rs`          | Кәләгә салу, рөхсәт һәм канал хаталары.                                       |
| `src/mutex.rs`          | Mutex, кәләгә саклаучы (guard) һәм көтү Future.                               |
| `src/rwlock.rs`         | Укыру-язылу кәләгече, укыру саклаучысы, язылу саклаучысы һәм ике көтү Future. |
| `src/sem.rs`            | Санала торган semaphore, рөхсәт ижарасы һәм көтү Future.                      |
| `src/notify.rs`         | Бер тапкырлы һәм җәяүле хәбәр итү.                                            |
| `src/oneshot.rs`        | Бер кыйммәтле канал.                                                          |
| `src/mpsc.rs`           | Чикле күп җитештерүче бер алу каналы.                                         |
| `examples/sync_core.rs` | Бер төш контекстында алты башлангычны да кулланып күрсәтү.                    |

## Куллану һәм интерфейс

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

Күрсәтү билгеле бер төш өстендә бара, чыгу: `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Интерфейс

### Mutex

`Mutex<T>` `new`, `try_lock`, `lock`, `is_locked`, `get_mut` һәм `into_inner` бирә. `lock` `MutexLockFut` кайтара, көтеүчеләр FIFO тәртип белән тизмәлә; `MutexGuard` `Deref` һәм `DerefMut` кабул итә, аерганда кәләгә тизмә башына бирә. `Mutex` шунысы белән `Default`, `From<T>` һәм `Debug` кабул итә.

### Укыру-язылу кәләгече

`RwLock<T>` `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` һәм `into_inner` бирә. `RwLockReadFut` һәм `RwLockWriteFut` аерылырлыча `RwLockReadGuard` һәм `RwLockWriteGuard` бирә. Тизмә буш булмаса яңа укучылар алда үтмиләр, язылу кәләгече чыгарылгач тизмә башындагы әкрен укучылар бер тапкыр җибәрелә.

### Semaphore

`Semaphore::new` semaphore тудыра, рөхсәт чиге `MAX_PERMIT`. `acquire(n)` `AcquireFut` кайтара, көтеүчеләр FIFO тәртип белән ала; `try_acquire(n)` аңа `SemaphorePermit` яки `TryAcquireError` кайтара. `add_permit`, `forget_permit`, `available_permit`, `is_closed` һәм `close` рөхсәт санын һәм ябу халәтен башкара. `SemaphorePermit` `cnt`, `forget`, `split` һәм `merge` бирә, аерганда рөхсәт автометик кире кайтыла.

### Хәбәр итү

`Notify` `new`, `notified`, `notify_one` һәм `notify_waiter_li` бирә. `notify_one` тизмә башындагы көтеүчене уята, көтеүче юк булса бер киләсе рөхсәт саклана; `notify_waiter_li` чагыштырудагы барлык көтеүчеләрне җәяүле уята. `Notified` `Future<Output = ()>` кабул итә, `enable` уятучы бирмичә алдан теркәләргә мөмкин.

### Бер кыйммәтле канал

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` кайтара. `Sender::send` үзен куллана һәм бер генә кыйммәт языла, `is_closed` һәм `closed` алу ягын янгынча яки көтеп тикшерә. `Receiver` үзе `Future<Output = Result<T, RecvError>>` кабул итә, `try_recv` һәм `close` синхрон юл тәшкил итә.

### Күп җитештерүче бер алу каналы

`mpsc::channel::<T>(cap)` клонлана алырлы `Sender<T>` һәм бер генә `Receiver<T>` кайтара, `cap` нульдән зуррак булырга тиеш.

`Sender` `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` һәм `max_capacity` бирә. Буфер беренче җибәргәндә генә бүлә, `cap` кадәр арта; урын беткәч `send` `SendFut` кайтара, җибәрүчене FIFO белән туктата.

`Receiver` `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` һәм `max_capacity` бирә. `recv_many(out, limit)` бер тапкырда иң күп `limit` кыйммәт күчерә һәм санын кайтара; `0` канал ябылып бушланган яки `limit` үзе нуль дигән сүз. `close` яңа кыйммәтләр кабул итүне туктата, кыскырганы яки беткәни җибәрүчеләрне `SendError` белән уята.

### Хаталар

`TryLockError::WouldBlock` синхрон кәләгә салу җитмәгәнлеген күрсәтә. `TryAcquireError` `Closed` һәм `NoPermit` аера, `ClosedError` semaphore ябылган сүзен әйли. `TryRecvError` `Empty` һәм `Closed` аера, `RecvError` бер кыйммәтле канал ябылган сүзен әйли. `SendError<T>` һәм `TrySendError<T>` җибәрелмәгән кыйммәтне саклый, икенчесе `Full` һәм `Closed` аера һәм `into_inner` бирә.
