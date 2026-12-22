[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Zana za msingi za sync za kiini kimoja cha hio, zinazojumuisha mutex, lock ya kusoma-na-kuandika, semaphore, taarifa na aina mbili za chanel.

Kwenye runtime, kila thread ya OS inabeba kiini kimoja cha kutumia; zana hizi hushirikiwi kati ya thread, hivyo hali yote inabebwa na seli za kawaida, na njia moto haina agizo la atomiki. Wastahimi wa mutex, lock ya kusoma-na-kuandika, semaphore, taarifa na chanel ya makilishi wengi wanaweka nodi kwenye stack ya kiitaji na kuunganisha kwenye mfululizo wa kujiingilia; kusitisha, kuamsha na kuikata hupanga memory. Chani ya thamani moja inaweka `Rc` kwa hali ya pamoja moja. Wakati wa kurudisha rasilimali, mamlaka inatolewa moja kwa moja kwa kifushi cha mfululizo—hakuna mwingiliano wa wengi wote, na hakuna kuamsho uliopotea.

## Vipengele vya Muundo

- Usalama wa kuikata: `select` au kupita muda ukichukua Future inayostahimisha, kufuta nodi kwa usahihi; mwastahimi aliyeshaona mamlaka atarudisha rasilimali na kuendelea kuamsha wastahimi wafuata.
- Hakika la mwandikishi: mfululizo wa lock ya kusoma-na-kuandika ukisita tu, wasomaji wapya hawatakiuka mfululizo, kwa kujikinga na mabadiliko ya kusoma yenye mara kwa mara kuukomesha mwandikishi.
- Jaza sehemu: kurudisha semaphore mara moja linaweza kumtimuza sehemu ya ombi la mwastahimi wa kifushi; ruhusa zilizobaki zinatolewa kwa ziki zinazofuata; mpangilio na ruhusa hazipotezi.
- Bufa ya kuchelewa: chanel ya makilishi wengi na mteja mmoja hupangwa wakati wa kutuma kwanza tu; huzidhiti hadi uwezo uliowasilishwa; baada ya kutumia chini kwa muda mrefu, hupunguzwa yenyewe.

## Mpangilio wa Faili

| Faili                   | Maudizi                                                                                                 |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Muhtasari wa kituo, vitambulisho vya awali na nodi pamoja za kustahimisha.                              |
| `src/error.rs`          | Aina za hitili za lock, ruhusa na chanel.                                                               |
| `src/mutex.rs`          | Mutex, kiangozi cha mutex na Future ya kustahimisha.                                                    |
| `src/rwlock.rs`         | Lock ya kusoma-na-kuandika, kiangozi cha kusoma, kiangozi cha kuandika na Future mbili za kustahimisha. |
| `src/sem.rs`            | Semaphore ya hesabu, mkopa wa ruhusa na Future ya kustahimisha.                                         |
| `src/notify.rs`         | Taarifa ya mara moja na ya msaada.                                                                      |
| `src/oneshot.rs`        | Chanel ya thamani moja.                                                                                 |
| `src/mpsc.rs`           | Chanel yenye mipaka ya makilishi wengi na mteja mmoja.                                                  |
| `examples/sync_core.rs` | Onyesho la kuteleza zana zote sita za msingi kwenye muktadha wa kiini kimoja.                           |

## Matumizi na Interface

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

Onyesho hutumika kwenye kiini kimoja kinachojulikana; matokeo ni `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interface

### Mutex

`Mutex<T>` inatoa `new`, `try_lock`, `lock`, `is_locked`, `get_mut` na `into_inner`. `lock` inarudisha `MutexLockFut`, wastahimi hutandikilishwa kwa FIFO; `MutexGuard` inajalisha `Deref` na `DerefMut`, wakati wa kumalizika inamwrekebia lock kwa kifushi cha mfululizo. `Mutex` pia inajalisha `Default`, `From<T>` na `Debug`.

### Lock ya Kusoma-na-Kuandika

`RwLock<T>` inatoa `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` na `into_inner`. `RwLockReadFut` na `RwLockWriteFut` kila mmoja unatengeneza `RwLockReadGuard` na `RwLockWriteGuard`. Mfululizo ukiwa si tupu, wasomaji wapya hawatakiuka mfululizo; wakati lock ya kuandika inaruhusiwa, wasomaji wenye mfululizo wa kwanza hupitishwa pamoja.

### Semaphore

`Semaphore::new` inatengeneza semaphore, ukizo wa ruhusa ni `MAX_PERMIT`. `acquire(n)` inarudisha `AcquireFut`, wastahimi husafirishwa kwa FIFO; `try_acquire(n)` inarudisha mara moja `SemaphorePermit` au `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` na `close` hushughulikia idadi ya ruhusa na hali ya kufunga. `SemaphorePermit` inatoa `cnt`, `forget`, `split` na `merge`, wakati wa kumalizika inarudisha ruhusa kiotomatiki.

### Taarifa

`Notify` inatoa `new`, `notified`, `notify_one` na `notify_waiter_li`. `notify_one` inaamsha mwastahimi wa kifushi; kama hawana, inahifadhi ruhusa kwa mara zinazofuata; `notify_waiter_li` inaeneza kuamsha wastahimi walioandikishwa kwenye mfululizo wakati wa mikitano. `Notified` inajalisha `Future<Output = ()>`, `enable` inaweza kuandikishwa kwa awali bila kutoa wake-up.

### Chanel ya Thamani Moja

`oneshot::channel::<T>()` inarudisha `(Sender<T>, Receiver<T>)`. `Sender::send` inatumia yenyewe na kuandika thamani pekee; `is_closed` na `closed` huuliza au kustahimisha mupokeaji kufungwa. `Receiver` yenyewe ni `Future<Output = Result<T, RecvError>>`, `try_recv` na `close` huhusisha njia ya sync.

### Chanel ya Makilishi Wengi na Mteja Mmoja

`mpsc::channel::<T>(cap)` inarudisha `Sender<T>` inayoweza kugeuzwa na `Receiver<T>` pekee, `cap` lazima iwe kubwa kuliko sifuri.

`Sender` inatoa `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` na `max_capacity`. Bufa hupangwa wakati wa kutuma kwanza tu, ikikua hadi `cap` kama inavyohitajika; usiku wa nafasi zimenunua, `send` inarudisha `SendFut`, ikimwagete mwandishi kwa FIFO.

`Receiver` inatoa `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` na `max_capacity`. `recv_many(out, limit)` inahamisha hadi `limit` thamani mara moja na kurudisha idadi; kurudisha `0` kunamaanisha chanel imefungwa na kuchomwa, au `limit` yenyewe ni sifuri. `close` inasimamisha kupokea thamani mpya, na kuwagete kwa `SendError` mwandishi aliyeangukwa.

### Hitili

`TryLockError::WouldBlock` inamaanisha kushindwa kwa lock isio-na-block. `TryAcquireError` inatofautisha `Closed` na `NoPermit`; `ClosedError` inamaanisha semaphore imefungwa. `TryRecvError` inatofautisha `Empty` na `Closed`; `RecvError` inamaanisha chanel ya thamani moja imefungwa. `SendError<T>` na `TrySendError<T>` vinahifadhi thamani isiyokomaa kutumwa, ile ya pili inatofautisha `Full` na `Closed`, na kuutoa `into_inner`.
