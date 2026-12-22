[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio को एक-कस्र सिङ्क्रनाइजेसन प्रिमिटिभ, जुन एक्स्क्लुसिभ लक, रिड-राइट लक, सेमेफोर, नोटिफिकेशन र दुई प्रकारका च्यानल समेट्छ।

राइनटाइममा हरेक अपरेटिङ सिस्टम त्रिदले एक सञ्चालन कोर एक्स्क्लुसिभ रूपमा धान्छ, प्रिमिटिभहरू कहिल्यै त्रिदमै बाँडिँदैनन्, त्यसैले सबै अवस्था साधारण सेलले सम्भाल्छन् र तह-बाटमा कुनै एटमिक निर्देशन हुँदैन। एक्स्क्लुसिभ लक, रिड-राइट लक, सेमेफोर, नोटिफिकेशन र बहु-उत्पादक च्यानलका पर्नेहरूले नोडसँग कोरियर स्ट्याकमा राखेर इनलाइन लिङ्क सूचीमा जोड्छन्; स्थगित, जागृत र रद्दीकरणमा कुनै मेमोरी आवंटन हुँदैन। एकल-मूल्य च्यानलले साझा अवस्थाका लागि मात्र `Rc` आवंटन गर्छ। स्रोत छोड्दा स्वामित्व सिधै सिरमा हस्तान्तरण हुन्छ — न थराल्ने, न जागृति गुम्ने।

## डिजाइन बिन्दुहरू

- रद्दीकरण सुरक्षित: `select` वा टाइमआउटले पर्ने भविष्य हटाउँदा सूचीबाट न्यूनतम नोड हट्छ; स्वामित्व प्राप्त गर्ने पर्नेले स्रोत फिर्ता गर्छ र पछाडका पर्नेहरू जागृत गर्छ।
- लेखक प्राथमिकता: रिड-राइट लकको पंक्ति खाली नभएको बित्तिकै नयाँ पढ्नेले पंक्तिमा नजोडिन्छ, यसरी निरन्तर पढ्नेको प्रवाहले लेखकलाई भोक नपर्ने गर्छ।
- आंशिक भराइ: सेमेफोरको एकपटकको छोड्दा पंक्तिको सिरमा पर्नेको आंशिक अनुरोध पूरा हुन सक्छ, बाँकी अनुमति अर्को चक्रका लागि बाँकी रहन्छ; क्रम र अनुमति दुवै गुम्दैन।
- ढिला बफर: बहु-उत्पादक एक-उपभोक्ता च्यानल पहिलो पठाउँदा मात्र आवंटन हुन्छ, अनुरोध क्षमतासम्म बढ्छ, दीर्घकालीन कम प्रयोग पछि आफैँ सिकिन्छ।

## फाइल व्यवस्था

| फाइल                    | सामग्री                                                   |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | प्याकेज स्तरको परिचय, सार्वजनिक निर्यात र साझा पर्ने नोड। |
| `src/error.rs`          | लक, अनुमति र च्यानलका त्रुटि प्रकारहरू।                   |
| `src/mutex.rs`          | एक्स्क्लुसिभ लक, लक गार्ड र पर्ने भविष्य।                 |
| `src/rwlock.rs`         | रिड-राइट लक, रिड गार्ड, राइट गार्ड र दुई पर्ने भविष्यहरू। |
| `src/sem.rs`            | गणना सेमेफोर, अनुमति किराया र पर्ने भविष्य।               |
| `src/notify.rs`         | एकल र प्रसार नोटिफिकेशन।                                  |
| `src/oneshot.rs`        | एकल-मूल्य च्यानल।                                         |
| `src/mpsc.rs`           | सीमित बहु-उत्पादक एक-उपभोक्ता च्यानल।                     |
| `examples/sync_core.rs` | एक-कस्र सन्दर्भमा सबै छ प्रिमिटिभ चलाउने प्रदर्शन।        |

## प्रयोग र इन्टरफेस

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

प्रदर्शन निर्धारित एक-कस्रमा चल्छ, आउटपुट `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` हुन्छ।

## इन्टरफेस

### एक्स्क्लुसिभ लक

`Mutex<T>` ले `new`, `try_lock`, `lock`, `is_locked`, `get_mut` र `into_inner` दिन्छ। `lock` ले `MutexLockFut` फिर्ता गर्छ, पर्नेहरू FIFO मा राखिन्छन्; `MutexGuard` ले `Deref` र `DerefMut` लागू गर्छ, विनाश गर्दा लक सिरमा दिन्छ। `Mutex` ले `Default`, `From<T>` र `Debug` पनि लागू गर्छ।

### रिड-राइट लक

`RwLock<T>` ले `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` र `into_inner` दिन्छ। `RwLockReadFut` र `RwLockWriteFut` ले क्रमशः `RwLockReadGuard` र `RwLockWriteGuard` उत्पादन गर्छन्। पंक्ति खाली नभएको बित्तिकै नयाँ पढ्नेले पंक्तिमा नजोडिन्छ, राइट लक छोड्दा सिरमा पंक्तिमा रहेका कथित पढ्नेहरू एकपटकमा छुटाइन्छन्।

### सेमेफोर

`Semaphore::new` ले सेमेफोर बनाउँछ, अनुमति सीमा `MAX_PERMIT` हो। `acquire(n)` ले `AcquireFut` फिर्ता गर्छ, पर्नेहरू FIFO मा प्राप्त गर्छन्; `try_acquire(n)` ले तुरुन्तै `SemaphorePermit` वा `TryAcquireError` फिर्ता गर्छ। `add_permit`, `forget_permit`, `available_permit`, `is_closed` र `close` ले अनुमति सङ्ख्या र बन्द अवस्था सञ्चालन गर्छन्। `SemaphorePermit` ले `cnt`, `forget`, `split` र `merge` दिन्छ, विनाश गर्दा अनुमति आफैँ फिर्ता हुन्छ।

### नोटिफिकेशन

`Notify` ले `new`, `notified`, `notify_one` र `notify_waiter_li` दिन्छ। `notify_one` ले सिरमा पर्ने जागृत गर्छ, पर्ने नभएको बित्तिकै अर्को अनुमति सङ्केत राख्छ; `notify_waiter_li` ले पुकार गर्दा पंक्तिमा भएको सबै पर्नेलाई प्रसार जागृति गर्छ। `Notified` ले `Future<Output = ()>` लागू गर्छ, `enable` ले जागृतकर्ता नदिई अगाडि नै पंक्तिमा राख्न सक्छ।

### एकल-मूल्य च्यानल

`oneshot::channel::<T>()` ले `(Sender<T>, Receiver<T>)` फिर्ता गर्छ। `Sender::send` ले आफ्नै उपभोग गरी एकमात्र मूल्य लेख्छ, `is_closed` र `closed` ले पाने बन्द भएकै सोध्छ वा पर्छ। `Receiver` आफैं `Future<Output = Result<T, RecvError>>` हो, `try_recv` र `close` ले सिङ्क्रोनस बाटो बन्छ।

### बहु-उत्पादक एक-उपभोक्ता च्यानल

`mpsc::channel::<T>(cap)` ले क्लोनयोग्य `Sender<T>` र एकमात्र `Receiver<T>` फिर्ता गर्छ, `cap` शून्यभन्दा ठूलो हुनुपर्छ।

`Sender` ले `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` र `max_capacity` दिन्छ। बफर पहिलो पठाउँदा मात्र आवंटन हुन्छ, आवश्यकता अनुसार `cap` सम्म बढ्छ; स्लट बट्टी भए `send` ले `SendFut` फिर्ता गर्छ, पठाउनेलाई FIFO मा स्थगित गर्छ।

`Receiver` ले `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` र `max_capacity` दिन्छ। `recv_many(out, limit)` ले एकपटकमा बढीमा `limit` वटा मूल्य सार्छ र सङ्ख्या फिर्ता गर्छ; `0` फिर्ता हुँदा च्यानल बन्द भइसकेको र खाली भएको वा `limit` नै शून्य भन्ने हुन्छ। `close` ले नयाँ मूल्य प्राप्त रोक्छ र `SendError` ले ब्लक भएका पठाउनेहरू जागृत गर्छ।

### त्रुटि

`TryLockError::WouldBlock` ले गैर-ब्लकिङ लक असफल भएकै जनाउँछ। `TryAcquireError` ले `Closed` र `NoPermit` छुट्याउँछ, `ClosedError` ले सेमेफोर बन्द भएको जनाउँछ। `TryRecvError` ले `Empty` र `Closed` छुट्याउँछ, `RecvError` ले एकल-मूल्य च्यानल बन्द भएको जनाउँछ। `SendError<T>` र `TrySendError<T>` ले पठाउन नसकेको मूल्य राख्छन्, पछिल्लोले `Full` र `Closed` छुट्याउँछ र `into_inner` दिन्छ।
