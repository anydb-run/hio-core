[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio'дун бир ядролук синхронизация примитивдери жабындуу кулпуну, окуу-жазма кулпуну, семафорду, билдирүүнү жана эки типтеги каналды камтыйт.

Иштөө убактында ар бир операциялык системанын нитеси бир аткаруу ядросун гана өзүнө калтырып, примитивдер эч качан нителер аралыгында бөлүшүлбөйт, ошондуктан бардык акыбаты жөнөкөй клеткалар менен камсыз кылынат, ысык жолдо атомдук буйруктар жок. Жабындуу кулпу, окуу-жазма кулпу, семафор, билдирүү жана көп өндүрүүчү каналдардын күтүүчүлөрү түйүндү чакыруучунун стекине коюп, колдонулуучу тизмеге туташтырат; токтотуу, ойготуу жана четтетүү эч кандай жашак бөлбөйт; бир маанилүү канал болгону бир бөлүшүлгөн акыбат үчүн `Rc` бөлөт. Ресурстарды бошотканда owned-ды түздөн-түз тизмедеги биринчи күтүүчүгө тапшырат, топтоо болбой, ойготууну да кетирбейт.

## Башкы ой-пикирлер

- Четтетүү коопсуздугу: `select` же убакыттан кечигип күтүү Future'ин таштап жибергенде так тизмектен чыгарылат; owned-ды алган күтүүчү ресурсту кайрып, кийинки күтүүчүдөрдү ойготууну уланта берет.
- Жазуучуларга артыкчылык: окуу-жазма кулпунун тору бош эмес болсо, жаңы окурмандар кара тизмеге кире албайт, ансыз тынымсыз окурмандар агымы жазуучуларды ачка калтырбайт.
- Бөлүктүү толуктоо: семафордун бир жолку бошотулушу тизмедеги биринчи күтүүчүнүн бөлүкчө суранычын канаттандыра алат, калган уруксаттарды кийинки айлампага калтырат, ирет жана уруксаттар эч нерсе кетирилбейт.
- Кечеңдетилген жашак: көп өндүрүүчү бир керектөөчү канал биринчи жөнөткөндө гана жашак бөлөт, суралып жаткан көлөмгө чейин чоңоят, узак убакыт төмөнкү колдонулгандан кийин автоматтык түрдө кичийет.

## Файлдардын жайгашуусу

| Файл                    | мазмуну                                                                                |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | топтун деңгээлиндеги жалпы баяндама, асыраачы экспорттор жана бөлүшүлгөн күтүү түйүнү. |
| `src/error.rs`          | кулпулоо, уруксаттар жана каналдарга байланыштуу ката түрлөрү.                         |
| `src/mutex.rs`          | жабындуу кулпу, жабындуу коргоочу жана күтүү Future.                                   |
| `src/rwlock.rs`         | окуу-жазма кулпу, окуу коргоочу, жазуу коргоочу жана эки күтүү Future.                 |
| `src/sem.rs`            | сандоочу семафор, уруксаттык мөөнөт жана күтүү Future.                                 |
| `src/notify.rs`         | бир жолку жана жапырт билдирүү.                                                        |
| `src/oneshot.rs`        | бир маанилүү канал.                                                                    |
| `src/mpsc.rs`           | чеги бар көп өндүрүүчү бир керектөөчү канал.                                           |
| `examples/sync_core.rs` | бир ядролук контекстте бардык шест примитивдүү көрсөтүү.                               |

## Колдонуу жана интерфейс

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

Көрсөтүү анык бир ядролук контекстте иштейт, чыгарылышы: `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Интерфейс

### Жабындуу кулпу

`Mutex<T>` `new`, `try_lock`, `lock`, `is_locked`, `get_mut` жана `into_inner` чыгарат. `lock` `MutexLockFut` кайтылат, күтүүчүлөр FIFO боюнча тизмеге түшөт; `MutexGuard` `Deref` жана `DerefMut` аткарат, жок кылынганда кулпуну тизмедеги биринчи күтүүчүгө тапшырат. `Mutex` дагы `Default`, `From<T>` жана `Debug` аткарат.

### Окуу-жазма кулпу

`RwLock<T>` `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` жана `into_inner` чыгарат. `RwLockReadFut` жана `RwLockWriteFut` тиешелүүдө `RwLockReadGuard` жана `RwLockWriteGuard` чыгарат. Тору бош эмес болгондо жаңы окурмандар кара тизмеге кире албайт, жазуу кулпуну бошоткондо тизмедеги башкы удаалаш окурмандарды бир жолу өткөрөт.

### Семафор

`Semaphore::new` семафорду түзөт, уруксаттардын жогорку чеги `MAX_PERMIT`. `acquire(n)` `AcquireFut` кайтылат, күтүүчүлөр FIFO боюнча алышат; `try_acquire(n)` дароо `SemaphorePermit` же `TryAcquireError` кайтылат. `add_permit`, `forget_permit`, `available_permit`, `is_closed` жана `close` уруксаттардын санын жана жабык абалын башкарат. `SemaphorePermit` `cnt`, `forget`, `split` жана `merge` чыгарат, жок кылынганда уруксатты автоматтык кайтарат.

### Билдирүү

`Notify` `new`, `notified`, `notify_one` жана `notify_waiter_li` чыгарат. `notify_one` тизмедеги биринчи күтүүчүнү ойготот, күтүүчү жок болсо кийинки уруксатты сактайт; `notify_waiter_li` чакыруу убактысында тизмеде турган күтүүчүдөрдү жапырт ойготот. `Notified` `Future<Output = ()>` аткарат, `enable` ойготкуч бербей туруп алдын ала каттай алат.

### Бир маанилүү канал

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` кайтылат. `Sender::send` өзүн жоготот жана бирдиктүү маанини жазат, `is_closed` жана `closed` алуучу тараптын жабык абалын сурайт же күтүү үчүн пайдаланылат. `Receiver` өзү `Future<Output = Result<T, RecvError>>`, `try_recv` жана `close` синхрондук жолду түзөт.

### Көп өндүрүүчү бир керектөөчү канал

`mpsc::channel::<T>(cap)` клоптоголгон `Sender<T>` жана жалгыз `Receiver<T>` кайтылат, `cap` нөлдөн чоң болушу керек.

`Sender` `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` жана `max_capacity` чыгарат. Жашак биринчи жөнөткөндө гана бөлүнөт, `cap` көлөмүнө чейин суроо-талап боюнча чоңоят; орун толгондо `send` `SendFut` кайтылат, жөнөтүүчүнү FIFO боюнча токтотуп калат.

`Receiver` `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` жана `max_capacity` чыгарат. `recv_many(out, limit)` бир жолу `limit` дан көп эмес маанини алып чыгып, санын кайтылат; `0` кайтышы канал жабык жана бошонгондугун, же `limit` өзү нөл экенин билдирет. `close` жаңы маанилерди алууну токтотот, жана `SendError` менен токтотулган жөнөтүүчүнү ойготот.

### Ката

`TryLockError::WouldBlock` токтотпой кулпулоо утушун билдирет. `TryAcquireError` `Closed` жана `NoPermit` айырмалайт, `ClosedError` семафордун жабык экенин билдирет. `TryRecvError` `Empty` жана `Closed` айырмалайт, `RecvError` бир маанилүү каналдын жабык экенин билдирет. `SendError<T>` жана `TrySendError<T>` жөнөтүлбөгөн маанини сактайт, кийинкиси `Full` жана `Closed` айырмалайт, жана `into_inner` чыгарат.
