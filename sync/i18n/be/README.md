[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Прымітывы сінхранізацыі hio для аднаго ядра, якія ахопліваюць м'ютэкс, блок чытання-запісу, семафор, апавяшчэнні і два тыпы каналаў.

Падчас выканання кожны паток аперацыйнай сістэмы валодае асобным выканальным ядром; прымітывы ніколі не выкарыстоўваюцца сумесна паміж патокамі, таму ўвесь стан захоўваецца ў звычайных ячэйках, а на гарачым шляху няма атамных інструкцый. Чакальнікі м'ютэкса, блоку чытання-запісу, семафора, апавяшчэнняў і шматпрадусарскага канала размяшчаюць вузлы ў стэку выклікаючага і ўключаюць іх у інтрузіўны звязаны спіс; прыпыненне, абуджэнне і адмена не выдзяляюць памяць; адназначны канал выдзяляе `Rc` толькі для аднаго агульнага стану. Пры вызваленні рэсурсаў валоданне непасрэдна перадаецца галаве чаргі, без абуджэння ўсіх адразу і без страты абуджэння.

## Ключавыя рашэнні праектавання

- Бяспека адмены: калі `select` або тайм-аўт адкідае чакальны Future, дакладна выдаляе вузол са спіса; чакальнік, які ўжо атрымаў валоданне, вяртае рэсурс і працягвае абуджаць наступных чакальнікаў.
- Прыярытэт пісьменніка: як толькі чарга блоку чытання-запісу не пустая, новыя чытачы больш не ўкліньваюцца ў чаргу, каб пазбегнуць галадання пісьменнікаў з-за пастаяннага патоку чытачоў.
- Частковае задавальненне: адно вызваленне семафора можа спачатку задаволіць частку запытаў першага чакальніка ў чарзе, а астатнія дазволы застаюцца на наступны круг; ні парадак, ні дазволы не губляюцца.
- Адкладзены буфер: шматпрадусарскі аднаспажывецкі канал выдзяляе памяць толькі пры першай адпраўцы, расце да запытанай ёмістасці, а пасля працяглага нізкага выкарыстання аўтаматычна скарачаецца.

## Размяшчэнне файлаў

| Файл                    | Змест                                                                          |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Агляд пакета, публічныя экспарты і агульныя вузлы чакання.                     |
| `src/error.rs`          | Тыпы памылак для блакіроўкі, дазволаў і каналаў.                               |
| `src/mutex.rs`          | М'ютэкс, м'ютэксны вартаўнік і Future чакання.                                 |
| `src/rwlock.rs`         | Блок чытання-запісу, вартаўнік чытання, вартаўнік запісу і два Future чакання. |
| `src/sem.rs`            | Лікавы семафор, арэнда дазволаў і Future чакання.                              |
| `src/notify.rs`         | Аднаразовыя і шырокавяшчальныя апавяшчэнні.                                    |
| `src/oneshot.rs`        | Адназначны канал.                                                              |
| `src/mpsc.rs`           | Абмежаваны шматпрадусарскі аднаспажывецкі канал.                               |
| `examples/sync_core.rs` | Дэма, якая запускае ўсе шэсць прымітываў у кантэксце аднаго ядра.              |

## Выкарыстанне і інтэрфейс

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

Дэма запускаецца на дэтэрмінаваным адным ядры; вывад: `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Інтэрфейс

### М'ютэкс

`Mutex<T>` прадастаўляе `new`, `try_lock`, `lock`, `is_locked`, `get_mut` і `into_inner`. `lock` вяртае `MutexLockFut`; чакальнікі стаяць у чарзе ў парадку FIFO. `MutexGuard` рэалізуе `Deref` і `DerefMut`, а пры знішчэнні перадае блакіроўку галаве чаргі. `Mutex` таксама рэалізуе `Default`, `From<T>` і `Debug`.

### Блок чытання-запісу

`RwLock<T>` прадастаўляе `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` і `into_inner`. `RwLockReadFut` і `RwLockWriteFut` адпаведна ствараюць `RwLockReadGuard` і `RwLockWriteGuard`. Калі чарга не пустая, новыя чытачы больш не ўкліньваюцца ў яе; пры вызваленні блоку запісу за адзін раз прапускаецца бесперапынная група чытачоў у галаве чаргі.

### Семафор

`Semaphore::new` стварае семафор; максімальная колькасць дазволаў — `MAX_PERMIT`. `acquire(n)` вяртае `AcquireFut`, чакальнікі атрымліваюць дазволы ў парадку FIFO; `try_acquire(n)` адразу вяртае `SemaphorePermit` або `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` і `close` кіруюць колькасцю дазволаў і станам закрыцця. `SemaphorePermit` прадастаўляе `cnt`, `forget`, `split` і `merge`; пры знішчэнні дазвол аўтаматычна вяртаецца.

### Апавяшчэнне

`Notify` прадастаўляе `new`, `notified`, `notify_one` і `notify_waiter_li`. `notify_one` абуджае чакальніка ў галаве чаргі, а калі чакальнікаў няма — захоўвае адзін дазвол; `notify_waiter_li` шырокавяшчальна абуджае чакальнікаў, якія ўжо былі ў чарзе на момант выкліку. `Notified` рэалізуе `Future<Output = ()>`; `enable` дазваляе загадзя зарэгістравацца без перадачы абуджальніка.

### Адназначны канал

`oneshot::channel::<T>()` вяртае `(Sender<T>, Receiver<T>)`. `Sender::send` спажывае сам сябе і запісвае адзінае значэнне; `is_closed` і `closed` правяраюць або чакаюць закрыцця прымальнага боку. `Receiver` сам з'яўляецца `Future<Output = Result<T, RecvError>>`; `try_recv` і `close` утвараюць сінхронны шлях.

### Шматпрадусарскі аднаспажывецкі канал

`mpsc::channel::<T>(cap)` вяртае кланавальны `Sender<T>` і адзіны `Receiver<T>`; `cap` павінен быць большим за нуль.

`Sender` прадастаўляе `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` і `max_capacity`. Буфер выдзяляецца толькі пры першай адпраўцы і расце па меры патрэбы да `cap`; калі слоты вычарпаны, `send` вяртае `SendFut` і ставіць адпраўшчыка ў чаргу FIFO.

`Receiver` прадастаўляе `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` і `max_capacity`. `recv_many(out, limit)` за адзін раз пераносіць не больш за `limit` значэнняў і вяртае іх колькасць; вяртанне `0` азначае, што канал зачынены і апусцеў, або што `limit` сам роўны нулю. `close` спыняе прыём новых значэнняў і абуджае заблакаваных адпраўшчыкоў праз `SendError`.

### Памылкі

`TryLockError::WouldBlock` азначае няўдачу няблокіруючай блакіроўкі. `TryAcquireError` адрознівае `Closed` і `NoPermit`; `ClosedError` азначае, што семафор зачынены. `TryRecvError` адрознівае `Empty` і `Closed`; `RecvError` азначае, што адназначны канал зачынены. `SendError<T>` і `TrySendError<T>` захоўваюць значэнне, якое не ўдалося адправіць; апошні адрознівае `Full` і `Closed` і прадастаўляе `into_inner`.
