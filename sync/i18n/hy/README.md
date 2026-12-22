[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio-ի մեկուղային սինխրոնիզացիայի պրիմիտիվներ, որոնք ծածկում են մյուտեքս, կարդալ/գրել փակփող, սեմաֆոր, ծանուցում և երկու տեսակի խողովակ։

Ռոնտայմում ամեն օպերացիոն համակարգի թրեդ բացառապես մեկ կատարման կոր է գրավում, պրիմիտիվները երբեք չեն բաժանվում թրեդերի միջև, ուստի ամբողջ իրավիճակը կրվում է սովորական բջիջներով, իսկ արագ ճանապարհում ատոմային հրամաններ չկան։ Մյուտեքսի, կարդալ/գրել փակփողի, սեմաֆորի, ծանուցման և բազմաարտադրող խողովակի սպասողները իրենց հանգույցները տեղադրում են կանչողի ստեկում՝ միանալով արգանդային շղթային. կասեցումը, արթնացումը և չեղարկումը հիշողություն չեն վերագործում. եզակի արժեքի խողովակը `Rc` վերագործում է միայն մեկ ընդհանուր իրավիճակի համար։ Ռեսուրսի ազատման ժամանակ սեփականության իրավունքը ուղղակիորեն փոխանցվում է հերթի սկզբին՝ առանց բազմության զարհավարության և առանց արթնացումների կորստի։

## Նախագծի հիմնական կետեր

- Չեղարկման անվտանգություն. `select` կամ օվերտայմ Future-ը կլանելիս հանգույցը ճշգրիտ անջատվում է շղթայից. արդեն սեփականություն ստացած սպասողը ռեսուրսը արտաշնորհում և շարունակում է արթնացնել հաջորդ սպասողներին։
- Գրողների առաջնահայտություն. կարդալ/գրել փակփողի հերթը որոշաբար ոչ դատարկ է, և նոր ընթերցողները արդեն չեն միանում խոշտանում. խուսափում է ընթերցողների անընդհատ հոսքից գրողի քաղցից։
- Մասնական լիցքավորում. սեմաֆորի մեկ ազատումը կարող է նախ բավարարել հերթի սկզբում սպասողի մասնական պահանջը, իսկ մնացած թույլտվությունները թողնել հաջորդ փուլի համար. ոչ շարադրանքը, ոչ թույլտվությունները չեն կորչում։
- Հետաձգված բուֆերավորում. բազմաարտադրող-մեկփառատարող խողովակը բուֆերը վերագործում է միայն առաջին ուղարկման ժամանակ, աճում է մինչև պահանջված արդյունավետություն, իսկ երկարատև ցածր շարժունքից հետո ավտոմատ կոմպակտվում է։

## Ֆայլերի դասավորություն

| Ֆայլ                    | Կոնտենտ                                                                                     |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Փաκέտային ընդհանուր նկարագրություն, հանրային արտահանումներ և ընդհանուր սպասման հանգույցներ։ |
| `src/error.rs`          | Փակփողերի, թույլտվությունների և խողովակների սխալների տեսակներ։                              |
| `src/mutex.rs`          | Մյուտեքս, մյուտեքսի պաշտպանիչ և սպասման Future։                                             |
| `src/rwlock.rs`         | Կարդալ/գրել փակփող, կարդման պաշտպանիչ, գրության պաշտպանիչ և երկու սպասման Future։           |
| `src/sem.rs`            | Գրաֆվորված սեմաֆոր, թույլտվության վարձակալություն և սպասման Future։                         |
| `src/notify.rs`         | Եզակի և զանգվածային ծանուցումներ։                                                           |
| `src/oneshot.rs`        | Եզակի արժեքի խողովակ։                                                                       |
| `src/mpsc.rs`           | Սահմանափակված բազմաարտադրող-մեկփառատարող խողովակ։                                           |
| `examples/sync_core.rs` | Զուգընդամենը վեց պրիմիտիվների կատարում մեկուղային համատեքստում։                             |

## Օգտագործում և ինտերֆեյս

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

Դեմոնստրացիան կատարվում է որոշյալ մեկուղային վիճակում, արտադրված արդյունքը՝ `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`։

## Ինտերֆեյս

### Մյուտեքս

`Mutex<T>` ընդառաջում է `new`, `try_lock`, `lock`, `is_locked`, `get_mut` և `into_inner` մեթոդները։ `lock`-ը վերադարձնում է `MutexLockFut`, սպասողները դասավորվում են FIFO սկզբունքով. `MutexGuard`-ը իրականացնում է `Deref` և `DerefMut` միջակներ, արտաշնորհման ժամանակ փակփողը փոխանցում է հերթի սկզբին։ `Mutex`-ը նաև իրականացնում է `Default`, `From<T>` և `Debug`։

### Կարդալ/գրել փակփող

`RwLock<T>` ընդառաջում է `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` և `into_inner` մեթոդները։ `RwLockReadFut` և `RwLockWriteFut` համապատասխանաբար արտադրում են `RwLockReadGuard` և `RwLockWriteGuard`։ Հերթը որոշաբար ոչ դատարկ է, և նոր ընթերցողները արդեն չեն միանում խոշտանում. գրափական փակփողի ազատման ժամանակ հերթի սկզբում գտնվող ամբողջ ընթերցողները մեկ անգամին արձակ են թողնվում։

### Սեմաֆոր

`Semaphore::new`-ը ստեղծում է սեմաֆոր, թույլտվությունների սահմանաչափը՝ `MAX_PERMIT`։ `acquire(n)`-ը վերադարձնում է `AcquireFut`, սպասողները դասավորվում են FIFO սկզբունքով. `try_acquire(n)`-ը անմիջապես վերադարձնում է `SemaphorePermit` կամ `TryAcquireError`։ `add_permit`, `forget_permit`, `available_permit`, `is_closed` և `close` մեթոդները կառավարում են թույլտվությունների քանակը և փակման վիճակը։ `SemaphorePermit`-ը ընդառաջում է `cnt`, `forget`, `split` և `merge` մեթոդներ, արտաշնորհման ժամանակ թույլտվությունը ավտոմատ վերադարձվում է։

### Ծանուցում

`Notify`-ը ընդառաջում է `new`, `notified`, `notify_one` և `notify_waiter_li` մեթոդները։ `notify_one`-ը արթնացնում է հերթի սկզբում սպասողին. սպասող չգտնվելիս պահում է հաջորդ թույլտվությունը։ `notify_waiter_li`-ը զանգվածային արթնացում կատարում է՝ արթնացնելով կանչի պահին հերթում գտնվող բոլոր սպասողներին։ `Notified`-ը իրականացնում է `Future<Output = ()>`, իսկ `enable`-ը թույլ է տալիս նախամեկնափոխել առանց արթնացնողի տրամադրելու։

### Եզակի արժեքի խողովակ

`oneshot::channel::<T>()`-ը վերադարձնում է `(Sender<T>, Receiver<T>)`։ `Sender::send`-ը սպառում է իր և գրում է եզակի արժեքը, `is_closed` և `closed` հարցում են կամ սպասում են ընդունող կողմի փակմանը։ `Receiver`-ը ինքնին `Future<Output = Result<T, RecvError>>` է, `try_recv` և `close` կազմում են սինխրոն ճանապարհ։

### Բազմաարտադրող-մեկփառատարող խողովակ

`mpsc::channel::<T>(cap)`-ը վերադարձնում է կլոնվող `Sender<T>` և եզակի `Receiver<T>`, `cap`-ը պետք է մեծ լինի զրոյից։

`Sender`-ը ընդառաջում է `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` և `max_capacity` մեթոդները։ Բուֆերը վերագործվում է միայն առաջին ուղարկման ժամանակ և աճում է մինչև `cap`։ Կողմնակիների սպառման դեպքում `send`-ը վերադարձնում է `SendFut` և կասեցնում է ուղարկողին FIFO սկզբունքով։

`Receiver`-ը ընդառաջում է `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` և `max_capacity` մեթոդները։ `recv_many(out, limit)`-ը մեկ անգամ տեղափոխում է առավելագույնը `limit` արժեքներ և վերադարձնում է քանակը. `0` վերադարձը նշանակում է, որ խողովակը փակված է և դատարկ, կամ `limit`-ը ինքնին զրո է։ `close`-ը դադարեցնում է նոր արժեքների ընդունումը և արթնացնում է ձգձգված ուղարկողներին՝ `SendError`-ով։

### Սխալներ

`TryLockError::WouldBlock`-ը նշանակում է, որ ոչ բլոկույց փակփողավորումը ձախողված է։ `TryAcquireError`-ը տարբերում է `Closed` և `NoPermit` դեպքերը, `ClosedError`-ը նշանակում է, որ սեմաֆորը փակված է։ `TryRecvError`-ը տարբերում է `Empty` և `Closed` դեպքերը, `RecvError`-ը նշանակում է, որ եզակի արժեքի խողովակը փակված է։ `SendError<T>` և `TrySendError<T>` պահում են ոչ ուղարկված արժեքը, երկրորդը տարբերում է `Full` և `Closed` դեպքերը և ընդառաջում է `into_inner`։
