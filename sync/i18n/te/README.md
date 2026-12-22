[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio యొక్క సింగిల్-కోర్ సింక్రనైజేషన్ ప్రాథమికాలు, మ్యూటెక్స్, రీడ్-రైట్ లాక్స్, సిగ్నెమఫోర్లు, నోటిఫికేషన్లు, రెండు రకాల ఛానెల్స్‌లను కవర్ చేస్తాయి.

రన్‌టైమ్‌లో ప్రతి ఆపరేటింగ్ సిస్టమ్ థ్రెడ్ ఒక ఇగ్జిక్యూషన్ కోర్‌ను విడిగా కేటాయించుకుంటుంది, ప్రాథమికాలు ఎన్నడూ థ్రెడ్ల మధ్య షేర్ అవ్వవు, కాబట్టి అంతా స్టేట్‌ను సాధారణ సెల్‌లు భరం చేస్తాయి, హాట్ పాథ్‌లో ఏతామోనిక్ ఇన్స్ట్రక్షన్లు ఉండవు. మ్యూటెక్స్, రీడ్-రైట్ లాక్స్, సిగ్నెమఫోర్లు, నోటిఫికేషన్లు, ఎంపిస్సి ఛానెల్స్‌లో వేచి ఉండే వారు నోడ్‌లను కాల్‌ఆయింట్ స్ట్యాక్‌పై పెట్టి ఇన్‌వాసివ్ లింక్డ్ లిస్టులో చేర్చుతారు; సస్పెండ్, వేక్-అప్, కాన్సల్ ప్రక్రియలు మెమరీ అలకేషన్ చేయవు; సింగిల్-వ్యాల్యూ ఛానెల్ ఒకే షేర్డ్ స్టేట్‌కు `Rc` అలకేట్ చేస్తుంది. రీసోర్స్లు విడుదల చేయడానికి ఓవ్నర్షిప్‌ను నేరుగా క్యూ హెడ్‌కి అందిస్తారు, తరంగ ప్రభావం సృష్టించకపోతే, వేక్-అప్‌ను కూడా కోల్పోదు.

## ముఖ్యమైన డిజైన్ అంశాలు

- కాన్సల్ సేఫ్టీ: `select` లేదా టైమ్‌అవుట్ వేచి ఉండే Futureని వదిలేయడంలో లింక్‌ను సరిగ్గా తీస్తుంది; ఓవ్నర్షిప్ పొందిన వేచి ఉండే వ్యక్తి రీసోర్స్‌ను తిరిగి అందించి, తర్వాత వేచి ఉండే వారిని వేకావల్సే చేస్తారు.
- రైటర్ ప్రాయోగత్యం: రీడ్-రైట్ లాక్ క్యూ ఒకసారి ఖాళీ కాకుండా ఉంటే, కొత్త రీడర్లు లైన్‌లో తగలడం జరగదు, అప్పుడే వస్తున్న రీడర్ ప్రవాహం రైటర్‌ను బలవంతంగా వేచి ఉండేలా చేయదు.
- పార్షియల్ ఫిల్లు: సిగ్నెమఫోర్‌లోని ఒక విడుదల ముందుగా క్యూ హెడ్‌లో ఉన్న వేచి ఉండే వ్యక్తి యొక్క కొంత అభ్యర్థనను తృప్తిపరచగలదు, మిగతా పెర్మిట్స్ తర్వాత రౌండ్‌కు వదలుస్తాయి; సీక్వెన్స్ మరియు పెర్మిట్స్ రెండూ కోల్పోవు.
- డిలేయెడ్ బఫరింగ్: ఎంపిస్సి ఛానెల్ మొదటిసారి సెండ్ వద్ద మాత్రమే అలకేట్ అవుతుంది, అభ్యర్థించిన కపాసిటీ వరకు పెరుగుతుంది, ఎక్కువ సేపు తక్కువ ఉపయోగం తర్వాత ఆటోమేటిక్‌గా కుంఠిస్తుంది.

## ఫైల్ లేఅవుట్

| ఫైల్                    | విషయాలు                                                                    |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | ప్యాక్జీ స్థాయి ఓవర్వ్యూ, పబ్లిక్ ఎక్స్‌పోర్ట్లు, షేర్డ్ వేచి ఉండే నోడ్.   |
| `src/error.rs`          | లాక్, పెర్మిట్ మరియు ఛానెల్ ఎర్రర్ రకాలు.                                  |
| `src/mutex.rs`          | మ్యూటెక్స్, మ్యూటెక్స్ గార్డ్ మరియు వేచి ఉండే Future.                      |
| `src/rwlock.rs`         | రీడ్-రైట్ లాక్స్, రీడ్ గార్డ్, రైట్ గార్డ్ మరియు రెండు వేచి ఉండే Futureలు. |
| `src/sem.rs`            | కౌంటింగ్ సిగ్నెమఫోర్, పెర్మిట్ లీస్ మరియు వేచి ఉండే Future.                |
| `src/notify.rs`         | సింగిల్ మరియు బ్రాడ్‌కాస్ట్ నోటిఫికేషన్లు.                                 |
| `src/oneshot.rs`        | సింగిల్-వ్యాల్యూ ఛానెల్.                                                   |
| `src/mpsc.rs`           | బౌండెడ్ ఎంపిస్సి ఛానెల్.                                                   |
| `examples/sync_core.rs` | సింగిల్-కోర్ కంటెక్స్ట్‌లో అన్ని ఆరు ప్రాథమికాలను వ్యాయామం చేయడం.          |

## ఉపయోగం మరియు ఇంటర్‌ఫేస్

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

డెమో డీటర్మినిస్టిక్ సింగిల్-కోర్‌పై పనిచేస్తుంది, అవుట్‌పుట్ `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## ఇంటర్‌ఫేస్

### మ్యూటెక్స్

`Mutex<T>` `new`, `try_lock`, `lock`, `is_locked`, `get_mut`, `into_inner` అందిస్తుంది. `lock` `MutexLockFut` వాపరదు, వేచి ఉండే వారు FIFO క్రమంలో నిల్వలు ఉంటాయి; `MutexGuard` `Deref` మరియు `DerefMut` నిర్వహిస్తుంది, డిస్‌ట్రక్షన్ వద్ద లాక్‌ను క్యూ హెడ్‌కి అందిస్తుంది. `Mutex` `Default`, `From<T>`, `Debug` నిర్వహిస్తుంది.

### రీడ్-రైట్ లాక్

`RwLock<T>` `new`, `try_read`, `try_write`, `read`, `write`, `get_mut`, `into_inner` అందిస్తుంది. `RwLockReadFut` మరియు `RwLockWriteFut` వరుసగా `RwLockReadGuard` మరియు `RwLockWriteGuard` ఉత్పత్తి చేస్తాయి. క్యూ ఖాళీ కాకపోతే కొత్త రీడర్లు లైన్‌లో తగలడం జరగదు, రైట్ లాక్ విడుదల చేయడంలో క్యూ హెడ్‌లోని అనుసరణ రీడర్లను ఒకసారి విడుదల చేస్తుంది.

### సిగ్నెమఫోర్

`Semaphore::new` సిగ్నెమఫోర్‌ను సృష్టిస్తుంది, పెర్మిట్ సగరిష్ఠం `MAX_PERMIT`. `acquire(n)` `AcquireFut` వాపరదు, వేచి ఉండే వారు FIFO క్రమంలో పొందుతారు; `try_acquire(n)` తక్షణమే `SemaphorePermit` లేదా `TryAcquireError` వాపరదు. `add_permit`, `forget_permit`, `available_permit`, `is_closed`, `close` పెర్మిట్ల సంఖ్య మరియు క్లోజ్డ్ స్టేట్‌ను నిర్వహిస్తాయి. `SemaphorePermit` `cnt`, `forget`, `split`, `merge` అందిస్తుంది, డిస్‌ట్రక్షన్ వద్ద ఆటోమేటిక్‌గా పెర్మిట్లను తిరిగి అందిస్తుంది.

### నోటిఫికేషన్

`Notify` `new`, `notified`, `notify_one`, `notify_waiter_li` అందిస్తుంది. `notify_one` క్యూ హెడ్‌లోని వేచి ఉండే వ్యక్తిని వేకావల్సే చేస్తుంది, వేచి ఉండే వ్యక్తి లేకపోతే ముగ్గర పెర్మిట్‌ను నిల్వ చేస్తుంది; `notify_waiter_li` కాల్ వేళ నిల్వలలో ఉన్న వేచి ఉండే వ్యక్తులను బ్రాడ్‌కాస్ట్ చేస్తూ వేకావల్సే చేస్తుంది. `Notified` `Future<Output = ()>` నిర్వహిస్తుంది, `enable` వేకెర్రర్ లేకుండా ముందే నమోదు చేయగలదు.

### సింగిల్-వ్యాల్యూ ఛానెల్

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` వాపరదు. `Sender::send` తనను స్వయంగా ఉపయోగించి ఏకైక విలువను రాయుతుంది, `is_closed` మరియు `closed` రసీవర్ ఎండ్ క్లోజ్డ్‌ను ప్రశ్నించడం లేదా వేచి ఉండడం. `Receiver` తాను `Future<Output = Result<T, RecvError>>`, `try_recv` మరియు `close` సింక్రనస్ పాథ్‌ను రూపొందిస్తాయి.

### ఎంపిస్సి ఛానెల్

`mpsc::channel::<T>(cap)` క్లోన్ చేయగల `Sender<T>` మరియు ఏకైక `Receiver<T>` వాపరదు, `cap` సున్నా కంటే ఎక్కువగా ఉండాలి.

`Sender` `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity`, `max_capacity` అందిస్తుంది. బఫర్ మొదటిసారి సెండ్ వద్ద మాత్రమే అలకేట్ అవుతుంది, అవసరంకొరకు `cap` వరకు పెరుగుతుంది; స్లాట్లు అ用完 అయితే `send` `SendFut` వాపరదు, సెండర్లను FIFOలో సస్పెండ్ చేస్తుంది.

`Receiver` `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity`, `max_capacity` అందిస్తుంది. `recv_many(out, limit)` ఒకసారి `limit` విలువలు మోసుకువెళ్లి సంఖ్యను వాపరదు; `0` వాపరడం ఛానెల్ క్లోజ్డ్ మరియు డ్రెయిన్ అయిందని, లేదా `limit` తాను సున్నా అని సూచిస్తుంది. `close` కొత్త విలువలను రసీవ్ చేయడం ఆపుతుంది, మరియు `SendError` తో బ్లాక్ అయిన సెండర్లను వేకావల్సే చేస్తుంది.

### ఎర్రర్లు

`TryLockError::WouldBlock` నాన్-బ్లాకింగ్ లాక్‌ప్రింగ్‌ఫైల్‌యూరు. `TryAcquireError` `Closed` మరియు `NoPermit` వేరు చేస్తుంది, `ClosedError` సిగ్నెమఫోర్ క్లోజ్డ్‌ని సూచిస్తుంది. `TryRecvError` `Empty` మరియు `Closed` వేరు చేస్తుంది, `RecvError` సింగిల్-వ్యాల్యూ ఛానెల్ క్లోజ్డ్‌ని సూచిస్తుంది. `SendError<T>` మరియు `TrySendError<T>` సెండ్ కాలేని విలువను నిల్వ చేస్తాయి, తర్వాతది `Full` మరియు `Closed` వేరు చేస్తుంది, మరియు `into_inner` అందిస్తుంది.
