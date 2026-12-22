[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Frumgerðir samstillingar fyrir einn karn frá hio, sem nær gálsprum, lestra- og ritgálsprum, semphoróm, tilkynningum og tveimur tegundum rása.

Í klérinu eigur hver vistkerfisþráð eigin útfærslukarn fyrir sig, frumgerðirnar deilast aldrei milli þráða, þess vegna ber allt ástand í venjulegum reitum og engin atómskipun er í heitri slóð. Bíðendur gálspra, lestra- og ritgálspra, semphora, tilkynninga og fleirsenda rása setja hnúta á hleppstack boðanda og tengja þá inn í innhermanlegar keðjur; henging, vekja og afsaga þjóna engum minnisúthlutunum; rásin með einu gildi úthlutar aðeins `Rc` fyrir eitt samdeilt ástand. Við fríggingu er eigandi beint fært fyrsta í röðinni, hvorki hnjórsveifla hvorki tapaðar vekjur.

## Höfuðatriði hönnunar

- Öryggi við afsögn: þegar `select` eða tímaeðli fleygur bíðandi framtíð (Future), er hnútur nákvæmlega afkappi; bíðandi sem hefur þegar náð eiganda gefur aftur lausnann og vekur næstu bíðendur.
- Ritará: þegar röð lestra- og ritgálspra er ekki tóm, stokka nýjir lesendur ekki fram, til að forðast stöðugan lesandastraum að hanga ritendum.
- Hjálpauppfylling: frígging semphora getur fyrst fullnægt hluta beiðni fyrsta bíðanda í röð, afgangi leyfa liggur til næstu umferðar, hvorki röð né leyfin eru tapuð.
- Seinkaður búflær: fleirsenda einn-lokandi rás er aðeins úthlutað við fyrsta sendi, vex þar til beiðna rás er náð og minnkar sjálfkrafa eftir lengri tíma við lága notkun.

## Skráauppdráttur

| Skrá                    | Innihald                                                                      |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Yfirferð pakka, opinberar framför og samdeildur bíðandi hnútur.               |
| `src/error.rs`          | Villutegundir fyrir gálsper, leyfi og rásir.                                  |
| `src/mutex.rs`          | Gálsper, gálsper varðberg og bíðandi framtíð.                                 |
| `src/rwlock.rs`         | Lestra- og ritgálsper, les varðberg, rit varðberg og tveir bíðandi framtíðir. |
| `src/sem.rs`            | Tal semphora, leyfasamningur og bíðandi framtíð.                              |
| `src/notify.rs`         | Einkatilkynning og útbreiðslutilkynning.                                      |
| `src/oneshot.rs`        | Rás með einu gildi.                                                           |
| `src/mpsc.rs`           | Takmarkuð fleirsenda einn-lokandi rás.                                        |
| `examples/sync_core.rs` | Sýning á að keyra alla sex frumgerðirnar á einhrufa samhengi.                 |

## Notkun og gögn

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

Sýningin keyrir á ákvæmandi einhrufa, úttakið er `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Gögn

### Gálsper

`Mutex<T>` veitir `new`, `try_lock`, `lock`, `is_locked`, `get_mut` og `into_inner`. `lock` skilar `MutexLockFut`, bíðendur stefna í röð (FIFO); `MutexGuard` keyrir `Deref` og `DerefMut`, við sundrun gefur sperrunni fyrsta í röðinni. `Mutex` keyrir einnig `Default`, `From<T>` og `Debug`.

### Lestra- og ritgálsper

`RwLock<T>` veitir `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` og `into_inner`. `RwLockReadFut` og `RwLockWriteFut` framleiða hvort um sig `RwLockReadGuard` og `RwLockWriteGuard`. Þegar röð er ekki tóm stokka nýjir lesendur ekki fram, og við frígging ritgálspra eru samfelldir lesendur framan í röð farnir á eða.

### Semphora

`Semaphore::new` býtur til semphora, hámark leyfa er `MAX_PERMIT`. `acquire(n)` skilar `AcquireFut`, bíðendur taka í röð (FIFO); `try_acquire(n)` skilar strax `SemaphorePermit` eða `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` og `close` stýra fjölda leyfa og lokaástandi. `SemaphorePermit` veitir `cnt`, `forget`, `split` og `merge`, og vegir leyfi sjálfkrafa við sundrun.

### Tilkynning

`Notify` veitir `new`, `notified`, `notify_one` og `notify_waiter_li`. `notify_one` vekur fyrsta bíðandann í röð, ef enginn bíðandi er, er leyfi geymt til næstu ferli; `notify_waiter_li` birtir vekju fyrir bíðendur sem voru komin í röð við köllun. `Notified` keyrir `Future<Output = ()>`, `enable` getur skráð áfram án vekjara.

### Rás með einu gildi

`oneshot::channel::<T>()` skilar `(Sender<T>, Receiver<T>)`. `Sender::send` notar sjálfan sig og skrifar eina gildið, `is_closed` og `closed` skoða eða bíða eftir að móttakandi sé lokið. `Receiver` er sjálfur `Future<Output = Result<T, RecvError>>`, `try_recv` og `close` mynda samstilli slóð.

### Fleirsenda einn-lokandi rás

`mpsc::channel::<T>(cap)` skilar klónebara `Sender<T>` og eina `Receiver<T>`, `cap` verður að vera stærra en núll.

`Sender` veitir `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` og `max_capacity`. Búflær er aðeins úthlutað við fyrsta sendi, vex eftir þörf þar til `cap`; þegar sleddar renna út skilar `send` `SendFut` og hengir sendanda í röð (FIFO).

`Receiver` veitir `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` og `max_capacity`. `recv_many(out, limit)` flytur allt að `limit` gildi á einu og skilar fjölda; skilar `0` þegar rásin er lokuð og tóm, eða `limit` er sjálfur núll. `close` stöðvar móttöku nýrra gilda og vekur hindraða sendendur með `SendError`.

### Villur

`TryLockError::WouldBlock` táknar að ósamstill gálsper mistókst. `TryAcquireError` greinir `Closed` frá `NoPermit`, `ClosedError` táknar að semphora er lokið. `TryRecvError` greinir `Empty` frá `Closed`, `RecvError` táknar að rás með einu gildi er lokuð. `SendError<T>` og `TrySendError<T>` varðveita gildið sem ekki var sent, seinni greinir `Full` frá `Closed` og veitir `into_inner`.
