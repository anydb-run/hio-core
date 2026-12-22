[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio के एक-कॉर सिंक प्रिमिटिव, जो म्यूचुअल एक्सक्लूज़न लॉक, रीड-राइट लॉक, सिग्नल, नोटिफिकेशन एवं दो प्रकार के चैनल को कवर करते हैं।

रनटाइम में प्रत्येक OS थ्रेड एक एक्सिक्यूशन कोर का एक्सक्लूसिव मालिक होता है; प्रिमिटिव कभी भी इंट्रा-थ्रेड साझा नहीं होते, इसलिए सम्पूर्ण स्टेट साधारण सेल्स द्वारा संभाला जाता है और हॉट पाथ में कोई अटॉमिक इंस्ट्रक्शन नहीं होता। म्यूचुअल एक्सक्लूज़न लॉक, रीड-राइट लॉक, सिग्नल, नोटिफिकेशन एवं मल्टी-प्रोड्यूसर चैनल के प्रतीका नोड को कॉलर की स्टैक पर रखा जाकर इनलाइन लिस्ट में जोड़ा जाता है; सस्पेंड, वेक-अप और कैंसलेशन में कोई मेमोरी एलोकेशन नहीं होता; सिंगल-वैल्यू चैनल केवल एक साझा स्टेट के लिए `Rc` एलोकेट करता है। संसाधन रिहा करते समय स्वामित्व सीधे कतार के प्रथम प्रतीका को सौंपा जाता है — न थंडरिंग हेर्ड होता है, न वेक-अप छूटता है।

## डिज़ाइन के मुख्य बिंदु

- कैंसलेशन-सुरक्षित: `select` या टाइमआउट द्वारा प्रतीक्षा-रत फ्यूचर को ड्रॉप करते समय सटीक रूप से लिस्ट से हटाया जाता है; स्वामित्व प्राप्त कर चुके प्रतीका संसाधन वापस करके आगे के प्रतीकाओं को वेक-अप करते रहते हैं।
- राइटर-प्रथमता: रीड-राइट लॉक की कतार जैसे ही गैर-खाली हो जाती है, नए रीडर कतार में नहीं फिसलते, ताकि लगातार रीडर-प्रवाह से राइटर का भूखा रहना न हो।
- आंशिक भरण: सिग्नल की एक रिहाई कतार के प्रथम प्रतीका के आंशिक अनुरोध को पहले पूरा कर सकती है; शेष परमिट अगले दौर के लिए छोड़ दिए जाते हैं — न क्रम छूटता है, न परमिट।
- विलंबित बफरिंग: मल्टी-प्रोड्यूसर सिंगल-कन्ज्यूमर चैनल की पहली भेजने पर ही एलोकेशन होता है, अनुरोधित क्षमता तक बढ़ता है, और दीर्घकालीन कम उपयोग के बाद स्वतः सिकुड़ जाता है।

## फ़ाइल लेआउट

| फ़ाइल                   | सामग्री                                                     |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | पैकेज-स्तर का सारांश, पब्लिक एक्सपोर्ट और साझा प्रतीका नोड। |
| `src/error.rs`          | लॉकिंग, परमिट और चैनल के त्रुटि-प्रकार।                     |
| `src/mutex.rs`          | म्यूचुअल एक्सक्लूज़न लॉक, लॉक गार्ड और प्रतीका फ्यूचर।      |
| `src/rwlock.rs`         | रीड-राइट लॉक, रीड गार्ड, राइट गार्ड और दो प्रतीका फ्यूचर।   |
| `src/sem.rs`            | काउंटिंग सिग्नल, परमिट लीज़ और प्रतीका फ्यूचर।              |
| `src/notify.rs`         | एकल और ब्राडकास्ट नोटिफिकेशन।                               |
| `src/oneshot.rs`        | सिंगल-वैल्यू चैनल।                                          |
| `src/mpsc.rs`           | बॉउंडेड मल्टी-प्रोड्यूसर सिंगल-कन्ज्यूमर चैनल।              |
| `examples/sync_core.rs` | एक-कॉर कंटैक्स्ट में सभी छह प्रिमिटिव चलाने का डेमो।        |

## उपयोग और इंटरफ़ेस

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

डेमो डिटर्मिनिस्टिक एक-कॉर पर चलता है; आउटपुट है `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`।

## इंटरफ़ेस

### म्यूचुअल एक्सक्लूज़न लॉक

`Mutex<T>` में `new`, `try_lock`, `lock`, `is_locked`, `get_mut` एवं `into_inner` उपलब्ध हैं। `lock` `MutexLockFut` लौटाता है; प्रतीका FIFO क्रम में कतार बनाते हैं; `MutexGuard` `Deref` एवं `DerefMut` को लागू करता है और डीस्ट्रक्शन पर लॉक को कतार के प्रथम प्रतीका को सौंपता है। `Mutex` में `Default`, `From<T>` एवं `Debug` भी लागू हैं।

### रीड-राइट लॉक

`RwLock<T>` में `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` एवं `into_inner` उपलब्ध हैं। `RwLockReadFut` एवं `RwLockWriteFut` क्रमशः `RwLockReadGuard` एवं `RwLockWriteGuard` उत्पन्न करते हैं। कतार गैर-खाली होने पर नए रीडर कतार में नहीं फिसलते; राइट लॉक रिहा होते समय कतार के प्रथम संचालीन रीडर एक साथ आज़ाद किए जाते हैं।

### सिग्नल

`Semaphore::new` सिग्नल बनाता है; परमिट की सीमा `MAX_PERMIT` है। `acquire(n)` `AcquireFut` लौटाता है; प्रतीका FIFO क्रम में प्राप्त करते हैं; `try_acquire(n)` तुरंत `SemaphorePermit` या `TryAcquireError` लौटाता है। `add_permit`, `forget_permit`, `available_permit`, `is_closed` एवं `close` परमिट संख्या और बंद-स्थिति को प्रबंधित करते हैं। `SemaphorePermit` में `cnt`, `forget`, `split` एवं `merge` उपलब्ध हैं; डीस्ट्रक्शन पर परमिट स्वतः लौट जाता है।

### नोटिफिकेशन

`Notify` में `new`, `notified`, `notify_one` एवं `notify_waiter_li` उपलब्ध हैं। `notify_one` कतार के प्रथम प्रतीका को जागृत करता है; प्रतीका न होने पर अगली परमिट संग्रहित की जाती है; `notify_waiter_li` कॉल के समय कतार में मौजूदा सभी प्रतीकाओं को ब्राडकास्ट-वेक-अप करता है। `Notified` `Future<Output = ()>` को लागू करता है; `enable` वेकर प्रदान किए बिना पूर्व-पंजीकरण करने की अनुमति देता है।

### सिंगल-वैल्यू चैनल

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` लौटाता है। `Sender::send` स्वयं का उपभोग करके एकमात्र मान लिखता है; `is_closed` एवं `closed` रिसीवर के बंद होने की पूछताछ या प्रतीक्षा करते हैं। `Receiver` स्वयं `Future<Output = Result<T, RecvError>>` है; `try_recv` एवं `close` सिंक पाथ बनाते हैं।

### मल्टी-प्रोड्यूसर सिंगल-कन्ज्यूमर चैनल

`mpsc::channel::<T>(cap)` क्लोन करने योग्य `Sender<T>` एवं एकमात्र `Receiver<T>` लौटाता है; `cap` शून्य से अधिक होना आवश्यक है।

`Sender` में `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` एवं `max_capacity` उपलब्ध हैं। बफर प्रथम भेजने पर ही एलोकेट होता है और आवश्यकता अनुसार `cap` तक बढ़ता है; स्लॉट समाप्त होने पर `send` `SendFut` लौटाता है, भेजने वाले को FIFO क्रम में सस्पेंड करता है।

`Receiver` में `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` एवं `max_capacity` उपलब्ध हैं। `recv_many(out, limit)` एक बार में अधिकतम `limit` मान स्थानांतरित करता है और संख्या लौटाता है; `0` का लौटना यंत्र बंद एवं खाली होने का, या `limit` स्वयं शून्य होने का संकेत है। `close` नए मान ग्रहण को रोकता है एवं अवरुद्ध भेजने वालों को `SendError` से जागृत करता है।

### त्रुटियाँ

`TryLockError::WouldBlock` गैर-ब्लॉकिंग लॉकिंग की विफलता दर्शाता है। `TryAcquireError` `Closed` एवं `NoPermit` में भेद करता है; `ClosedError` दर्शाता है कि सिग्नल बंद हो चुका है। `TryRecvError` `Empty` एवं `Closed` में भेद करता है; `RecvError` दर्शाता है कि सिंगल-वैल्यू चैनल बंद हो चुका है। `SendError<T>` एवं `TrySendError<T>` असफल भेजे गए मान को सुरक्षित रखते हैं; `TrySendError` `Full` एवं `Closed` में भेद करता है एवं `into_inner` प्रदान करता है।
