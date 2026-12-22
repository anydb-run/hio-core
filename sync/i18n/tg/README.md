[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Примитивҳои синхронизатсияи якрамакраи hio, ки қулфи дихкӯнакӣ, қулфи хондан-навиштан, сигнали, огоҳсозӣ ва ду навъи каналро дар бар мегиранд.

Ҳангоми иҷро ҳар риштаи тизими оператсионӣ як ядро́и иҷроро эксклюзивӣ дороӣ аст; примитивҳо ҳаргиз дар миёни риштаҳо мубодила намешаванд, бинобар ин тамоми ҳолатҳо тавассути ҳуҷайраҳои муқаррарӣ сардохта шудаанд ва дар роҳҳои гарм фармони атоми мавҷуд нест. Интизорандагони қулфи дихкӯнакӣ, қулфи хондан-навиштан, сигнали, огоҳсозӣ ва канали бисёр истиҳолкунанда гурӯҳҳоро ба стопкаи даъваткунанда мегузоранд ва ба занҷори дохилшаванда пайваст мекунанд; мутаввақ кардан, бодоронидан ва бекор кардан ҳеҷ гоҳ хотираро ҷудонамекунанд; канали якқимата танҳо барои як ҳолати мубодилашаванда `Rc` ҷудо мекунад. Ҳангоми озод кардани захираҳо милкият мустақиман ба сари навбат супорида мешавад — на таҳлука, на отрофташавии огоҳсозӣ.

## Нуқтаҳои асосии тарроҳӣ

- Бехатарии бекор кардан: ҳангоми пазироии ояндаи интизорӣ бо `select` ё таъхир пайвастагии дақиқ отрофта мешавад; интизорандае, ки ба дастоварди милкият расидааст, захираҳоро бармегардонад ва бодоронидани интизорандагони ояндавиро идома медиҳад.
- Афзалияти нависанда: агар навбати қулфи хондан-навиштан холӣ набошад, хонандагони нав ба миёнаи навбат дохил намешаванд, то равиши доимии хонандагон нависандаро гурганӣ надиҳад.
- Пур кардани қисман: озод кардани якбораи сигнали метавонад аввал қисме аз даъои интизорандаи сари навбатро қонеъ кунад ва иҷозатҳои боқимонандаро ба давраи ояндавӣ нигоҳ дорад; тартиб ва иҷозатҳо ҳеҷ гоҳ отрофта намешаванд.
- Таъхиршавии буфер: канали бисёр истиҳолкунанда-як истеъмолкунанда танҳо ҳангоми фиристоди аввал ҷудо мешавад, вобаста ба қобилияти дархостшуда меафтад ва баъд аз истифодаи дарозмуддати паст худбахуд таъризи мекунад.

## Ҷойгиршавии файлҳо

| Файл                    | Мундариҷа                                                                  |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Мулохисаи сатҳи баста, баровари кушода ва гурӯҳҳои умумии интизорӣ.        |
| `src/error.rs`          | Намуди хатоҳои қулфшавӣ, иҷозат ва каналҳо.                                |
| `src/mutex.rs`          | Қулфи дихкӯнакӣ, ҳомии қулфи дихкӯнакӣ ва ояндаи интизорӣ.                 |
| `src/rwlock.rs`         | Қулфи хондан-навиштан, ҳомии хондан, ҳомии навиштан ва ду ояндаи интизорӣ. |
| `src/sem.rs`            | Сигнали ҳисобкунанда, сарпайдои иҷозат ва ояндаи интизорӣ.                 |
| `src/notify.rs`         | Огоҳсозии якмаротиба ва паҳншаванда.                                       |
| `src/oneshot.rs`        | Канали якқимата.                                                           |
| `src/mpsc.rs`           | Канали маҳдуди бисёр истиҳолкунанда-як истеъмолкунанда.                    |
| `examples/sync_core.rs` | Намунаи иҷрои ҳамаи шаш примитив дар контексти якрамакра.                  |

## Истифода ва интерфейсҳо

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

Намуна дар ядраи детерминистикӣ иҷро мешавад ва хуруҷи он `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` аст.

## Интерфейсҳо

### Қулфи дихкӯнакӣ

`Mutex<T>` `new`, `try_lock`, `lock`, `is_locked`, `get_mut` ва `into_inner`-ро пешниҳод мекунад. `lock` `MutexLockFut`-ро бармегардонад; интизорандагон бо тартиби FIFO навбат мегиранд; `MutexGuard` `Deref` ва `DerefMut`-ро амалӣ мекунад ва ҳангоми вайроншавӣ қулфро ба сари навбат супоридааст. `Mutex` инчунин `Default`, `From<T>` ва `Debug`-ро амалӣ мекунад.

### Қулфи хондан-навиштан

`RwLock<T>` `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` ва `into_inner`-ро пешниҳод мекунад. `RwLockReadFut` ва `RwLockWriteFut` мутаносибан `RwLockReadGuard` ва `RwLockWriteGuard`-ро истеҳол мекунанд. Ҳангоми пур будани навбат, хонандагони нав ба миёнаи навбат дохил намешаванд; ҳангоми озод кардани қулфи навиштан, хонандагони пайдарпаи сари навбат якбора озод карда мешаванд.

### Сигнал

`Semaphore::new` сигналеро месозад, ҳадди болоии иҷозатҳо `MAX_PERMIT` аст. `acquire(n)` `AcquireFut`-ро бармегардонад; интизорандагон бо тартиби FIFO иҷозат мегиранд; `try_acquire(n)` фавран `SemaphorePermit` ё `TryAcquireError`-ро бармегардонад. `add_permit`, `forget_permit`, `available_permit`, `is_closed` ва `close` миқдори иҷозатҳо ва ҳолати пӯшидаро идора мекунанд. `SemaphorePermit` `cnt`, `forget`, `split` ва `merge`-ро пешниҳод мекунад; ҳангоми вайроншавӣ иҷозатҳо худбахуд баргардида мешаванд.

### Огоҳсозӣ

`Notify` `new`, `notified`, `notify_one` ва `notify_waiter_li`-ро пешниҳод мекунад. `notify_one` интизорандаи сари навбатро бодоронидан; ҳангоми набудани интизоранда як иҷозати якмаротиба нигоҳ дошта мешавад; `notify_waiter_li` ба ҳамаи интизорандагони навбатшикарда ҳангоми даъват огоҳсозии паҳншаванда мефиристад. `Notified` `Future<Output = ()>`-ро амалӣ мекунад; `enable` метавонад бе пешниҳоди бодоронанда пешакӣ ба қайд гирад.

### Канали якқимата

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)`-ро бармегардонад. `Sender::send` худро истеъмол мекунад ва ягона қиматро менависад; `is_closed` ва `closed` пӯшидани қабулкунандаро санҷида ё интизорӣ мекунанд. `Receiver` худ `Future<Output = Result<T, RecvError>>` аст; `try_recv` ва `close` роҳи синхрониро ташкил медиҳанд.

### Канали бисёр истиҳолкунанда-як истеъмолкунанда

`mpsc::channel::<T>(cap)` `Sender<T>`-и копияшаванда ва `Receiver<T>`-и ягонаро бармегардонад; `cap` бояд аз сифр калон бошад.

`Sender` `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` ва `max_capacity`-ро пешниҳод мекунад. Буфер танҳо ҳангоми фиристоди аввал ҷудо мешавад ва вобаста ба ниёз то `cap` меафтад; ҳангоми тамом шудани ҷоҳо `send` `SendFut`-ро бармегардонад ва фиристакунандаро бо тартиби FIFO мутаввақ мекунад.

`Receiver` `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` ва `max_capacity`-ро пешниҳод мекунад. `recv_many(out, limit)` дар як даъват то `limit` қиматро интиқол медиҳад ва шумораро бармегардонад; баргаштани `0` маънои онро дорад, ки канал пӯшида ва хомӯш шудааст ё худ `limit` сифр аст. `close` қабули қиматҳои навро қатъ мекунад ва фиристакунандагони мутаввақро бо `SendError` бодоронидан.

### Хатоҳо

`TryLockError::WouldBlock` набурдани қулфшавии наблокикунанда аст. `TryAcquireError` `Closed` ва `NoPermit`-ро фарқ мекунад; `ClosedError` нишон медиҳад, ки сигнал пӯшида аст. `TryRecvError` `Empty` ва `Closed`-ро фарқ мекунад; `RecvError` нишон медиҳад, ки канали якқимата пӯшида аст. `SendError<T>` ва `TrySendError<T>` қимати фиристодида нашударо нигоҳ медоранд; дуюм `Full` ва `Closed`-ро фарқ мекунад ва `into_inner`-ро пешниҳод мекунад.
