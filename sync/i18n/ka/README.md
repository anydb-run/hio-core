[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio-ს ერთბირთვიანი სინქრონიზაციის პრიმიტივები, რომლებიც მოიცავს მუტექსს, მკითხველ-მწერის საკეტს, სემაფორს, შეტყობინებასა და ორი ტიპის არხს.

რანთაიმში ყოველი OS ნაკადი ექსკლუზიურად ფლობს ერთ შესრულების ბირთვს, პრიმიტივები არასდროს იზიარება ნაკადებს შორის, ამიტომ მთელი მდგომარეობა ჩვეულებრივ უჯრედებში ინახება და ცხელ გზაზე ატომური ინსტრუქციები არ არის. მუტექსის, მკითხველ-მწერის საკეტის, სემაფორის, შეტყობინებისა და მრავალმწარმოებლიანი არხის მლოდინეები კვანძს მოწვევის მხარის სტეკზე ათავსებენ და ინტრუზიულ დაკავშირებულ სიაში აბამენ; შეჩერება, გაღვიძება და გაუქმება მეხსიერებას არ ანაწილებენ. ერთმნიშვნელობიანი არხი მხოლოდ ერთი საერთო მდგომარეობისთვის ანაწილებს `Rc`-ს. რესურსის გათავისუფლებისას მფლობელობას პირდაპირ რიგის თავს გადასცემს — არც „thundering herd“ ეფექტს იწვევს და არც გაღვიძებას კარგავს.

## დიზაინის ძირითადი პუნქტები

- გაუქმების მიმართ უსაფრთხო: `select`-ის ან ტაიმაუტის მიერ მლოდინე Future-ის მიტოვებისას ზუსტად იხსნება ჯაჭვიდან; მლოდინე, რომელმაც უკვე მიიღო მფლობელობა, დააბრუნებს რესურსს და განაგრძობს შემდგომი მლოდინეების გაღვიძებას.
- მწერლის უპირატესობა: როგორც კი მკითხველ-მწერის საკეტის რიგი არაცარიელი გახდება, ახალი მკითხველები აღარ ჩაერჭიპებიან, რათა მკითხველთა უწყვეტმა ნაკადმა მწერალი არ მოაშიმშილოს.
- ნაწილობრივი შევსება: სემაფორის ერთ გათავისუფლებას შეუძლია ჯერ დააკმაყოფილოს რიგის თავში მდგომი მლოდინის მოთხოვნის ნაწილი, დარჩენილი ნებართვები კი შემდეგ რაუნდს დარჩება — არც თანმიმდევრობა და არც ნებართვები არ დაიკარგება.
- გადავადებული ბუფერიზაცია: მრავალმწარმოებლიანი-ერთმომხმარებლიანი არხი ბუფერს მხოლოდ პირველი გაგზავნისას ანაწილებს, რომელიც იზრდება მოთხოვნილ ტევადობამდე და ხანგრძლივი დაბალი დატვირთვის შემდეგ ავტომატურად იკუმშება.

## ფაილების განლაგება

| ფაილი                   | შიგთავსი                                                                          |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | პაკეტის დონის მიმოხილვა, საჯარო ექსპორტები და საერთო ლოდინის კვანძები.            |
| `src/error.rs`          | ჩაკეტვის, ნებართვისა და არხის შეცდომების ტიპები.                                  |
| `src/mutex.rs`          | მუტექსი, მუტექსის მცველი და მოსაცდელი Future.                                     |
| `src/rwlock.rs`         | მკითხველ-მწერის საკეტი, წაკითხვის მცველი, ჩაწერის მცველი და ორი მოსაცდელი Future. |
| `src/sem.rs`            | მთვლელი სემაფორი, ნებართვის იჯარა და მოსაცდელი Future.                            |
| `src/notify.rs`         | ერთჯერადი და ბროდკასტური შეტყობინება.                                             |
| `src/oneshot.rs`        | ერთმნიშვნელობიანი არხი.                                                           |
| `src/mpsc.rs`           | შემოზღუდული მრავალმწარმოებლიანი-ერთმომხმარებლიანი არხი.                           |
| `examples/sync_core.rs` | დემონსტრაცია, რომელიც ერთბირთვიან კონტექსტზე უშვებს ექვსივე ტიპის პრიმიტივს.      |

## გამოყენება და ინტერფეისი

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

დემონსტრაცია მუშაობს დეტერმინისტულ ერთბირთვიან გარემოზე, გამომავალია `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## ინტერფეისი

### მუტექსი

`Mutex<T>` გვთავაზობს `new`-ს, `try_lock`-ს, `lock`-ს, `is_locked`-ს, `get_mut`-სა და `into_inner`-ს. `lock` აბრუნებს `MutexLockFut`-ს; მლოდინეები FIFO-ს მიხედვით რიგდებიან. `MutexGuard` ახორციელებს `Deref`-სა და `DerefMut`-ს და დესტრუქციისას საკეტს რიგის თავს გადასცემს. `Mutex` ასევე ახორციელებს `Default`-ს, `From<T>`-სა და `Debug`-ს.

### მკითხველ-მწერის საკეტი

`RwLock<T>` გვთავაზობს `new`-ს, `try_read`-ს, `try_write`-ს, `read`-ს, `write`-ს, `get_mut`-სა და `into_inner`-ს. `RwLockReadFut` და `RwLockWriteFut` შესაბამისად წარმოქმნიან `RwLockReadGuard`-სა და `RwLockWriteGuard`-ს. როცა რიგი არაცარიელია, ახალი მკითხველები აღარ ჩაერჭიპებიან; ჩაწერის საკეტის გათავისუფლებისას ერთდროულად უშვებს რიგის თავში ზედიზედ მდგომ მკითხველებს.

### სემაფორი

`Semaphore::new` ქმნის სემაფორს; ნებართვების ზედა ზღვარია `MAX_PERMIT`. `acquire(n)` აბრუნებს `AcquireFut`-ს; მლოდინეები იღებენ FIFO-ს მიხედვით. `try_acquire(n)` მაშინვე აბრუნებს `SemaphorePermit`-ს ან `TryAcquireError`-ს. `add_permit`, `forget_permit`, `available_permit`, `is_closed` და `close` მართავენ ნებართვების რაოდენობასა და დახურვის მდგომარეობას. `SemaphorePermit` გვთავაზობს `cnt`-ს, `forget`-ს, `split`-სა და `merge`-ს; დესტრუქციისას ნებართვა ავტომატურად ბრუნდება.

### შეტყობინება

`Notify` გვთავაზობს `new`-ს, `notified`-ს, `notify_one`-სა და `notify_waiter_li`-ს. `notify_one` აღვიძებს რიგის თავში მდგომ მლოდინს; თუ მლოდინე არ არსებობს, ინახავს ერთ ნებართვას. `notify_waiter_li` ბროდკასტურად აღვიძებს გამოძახების მომენტისთვის უკვე რიგში მდგომ მლოდინეებს. `Notified` ახორციელებს `Future<Output = ()>`-ს; `enable` საშუალებას იძლევა წინასწარ დარეგისტრირდეს გამღვიძებელის მიწოდების გარეშე.

### ერთმნიშვნელობიანი არხი

`oneshot::channel::<T>()` აბრუნებს `(Sender<T>, Receiver<T>)`-ს. `Sender::send` მოიხმარს თავის თავს და წერს ერთადერთ მნიშვნელობას; `is_closed` და `closed` ამოწმებენ ან ელოდებიან მიმღები მხარის დახურვას. `Receiver` თავისთავად `Future<Output = Result<T, RecvError>>`-ია; `try_recv` და `close` ქმნიან სინქრონულ გზას.

### მრავალმწარმოებლიანი-ერთმომხმარებლიანი არხი

`mpsc::channel::<T>(cap)` აბრუნებს დაკლონებად `Sender<T>`-სა და ერთადერთ `Receiver<T>`-ს; `cap` უნდა იყოს ნულზე მეტი.

`Sender` გვთავაზობს `send`-ს, `try_send`-ს, `is_closed`-ს, `len`-ს, `is_empty`-ს, `capacity`-სა და `max_capacity`-ს. ბუფერი მხოლოდ პირველი გაგზავნისას ანაწილდება და საჭიროებისამებრ იზრდება `cap`-მდე; სლოტების ამოწურვისას `send` აბრუნებს `SendFut`-ს და გამგზავნებს FIFO-ს მიხედვით აჩერებს.

`Receiver` გვთავაზობს `recv`-ს, `recv_many`-ს, `try_recv`-ს, `close`-ს, `is_closed`-ს, `len`-ს, `is_empty`-ს, `capacity`-სა და `max_capacity`-ს. `recv_many(out, limit)` ერთ ჯერზე გადაიტანს მაქსიმუმ `limit` მნიშვნელობას და აბრუნებს რაოდენობას; `0`-ის დაბრუნება ნიშნავს, რომ არხი დახურულია და გამოცარიელებული, ან რომ თავად `limit` ნულის ტოლია. `close` წყვეტს ახალი მნიშვნელობების მიღებას და `SendError`-ით აღვიძებს დაბლოკილ გამგზავნებს.

### შეცდომები

`TryLockError::WouldBlock` აღნიშნავს არადაბლოკავი ჩაკეტვის წარუმატებლობას. `TryAcquireError` განასხვავებს `Closed`-სა და `NoPermit`-ს; `ClosedError` ნიშნავს, რომ სემაფორი დახურულია. `TryRecvError` განასხვავებს `Empty`-სა და `Closed`-ს; `RecvError` ნიშნავს, რომ ერთმნიშვნელობიანი არხი დახურულია. `SendError<T>` და `TrySendError<T>` ინახავენ ვერ გაგზავნილ მნიშვნელობას; ეს უკანასკნელი განასხვავებს `Full`-სა და `Closed`-ს და გვთავაზობს `into_inner`-ს.
