[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio च्या एक-कोर सिंक प्रिमिटिव्ह्स, ज्यांमध्ये म्युच्युअल एक्सक्लूझिव लॉक, रिड-रायट लॉक, सिग्नल, नॉटिफिकेशन आणि दोन प्रकारांच्या चॅनेल यांचे वर्जन आहे.

रनटाइममध्ये प्रत्येक OS थ्रेडला एक एक्सिक्युशन कोर स्वतःचा असतो; प्रिमिटिव्ह्स कधीही थ्रेडमधून शेअर केले जात नाहीत, म्हणून सर्व स्टेट साध्या सेल्सद्वारे सांभाळली जाते आणि हॉट पाथमध्ये अॅटमिक इन्स्ट्रक्शन्स नाहीत. म्युच्युअल एक्सक्लूझिव लॉक, रिड-रायट लॉक, सिग्नल, नॉटिफिकेशन आणि मल्टी-प्रोड्युसर चॅनेल यांचे वेटर्स नोड्स कॅलरच्या स्टॅकवर ठेवून इनलाइन लिस्टमध्ये जोडले जातात; सस्पेंड, वॉक आणि कॅन्सल यांमध्ये मेमोरी अलाओकेशन होत नाही. सिंगल-व्हॅल्यू चॅनेल फक्त एका शेअर्ड स्टेटसाठी `Rc` अलाओकेट करतो. रिसोर्सेस मुक्त करताना प्रॉपर्टी थेट क्यु-हेडवर दिली जाते; नॉन-थंडर अरांड होत नाही, नाही की वॉक गमावले जाते.

## डिझाइन मुद्दे

- कॅन्सल-सुरक्षित: `select` किंवा टाइमआउटमुळे वेटिंग फ्यूचर टाकल्यास अचूक नोड काढले जाते; ज्या वेटरकडे प्रॉपर्टी आधीच मिळाली आहे तो रिसोर्सेस परत करतो आणि पुढील वेटर्सना वॉक करतो.
- रायटर-प्रायोरिटी: रिड-रायट लॉकची क्यु एकादा रिक्त नसल्यास नवीन रीडर्स पुढे सरकीत नाहीत, यामुळे सतत चालणाऱ्या रीडर-फ्लोमुळे रायटर हंगर होत नाही.
- आंशिक भर: सिग्नलचा एक रिलीज क्यु-हेडवरील वेटरचा आंशिक व्हॉइस पूर्ण करू शकतो; उरलेले परमिट्स पुढील राऊंडसाठी ठेवले जातात, ऑर्डर आणि परमिट्स दोन्ही गमावले जात नाहीत.
- लव्ह-बफर: मल्टी-प्रोड्युसर सिंगल-कन्झ्युमर चॅनेलची बफर फक्त पहिल्या पाठवाताना अलाओकेट होते, मागितलेला कॅपॅसिटीपर्यंत वाढते, आणि दीर्घकाळ कमी वापरावर आपोआप सिक होते.

## फाइल रचना

| फाइल                    | मजकूर                                                                |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | पॅकेज-स्तराचा सारांश, सार्वजनिक एक्सपोर्ट्स आणि शेअर्ड वेटिंग नोड्स. |
| `src/error.rs`          | लॉक, परमिट आणि चॅनेलचे त्रुटी-टाइप.                                  |
| `src/mutex.rs`          | म्युच्युअल एक्सक्लूझिव लॉक, म्युच्युअल गार्ड आणि वेटिंग फ्यूचर.      |
| `src/rwlock.rs`         | रिड-रायट लॉक, रिड गार्ड, रायट गार्ड आणि दोन वेटिंग फ्यूचर्स.         |
| `src/sem.rs`            | काउंटिंग सिग्नल, परमिट लीज आणि वेटिंग फ्यूचर.                        |
| `src/notify.rs`         | सिंगल आणि ब्रॉडकॅस्ट नॉटिफिकेशन.                                     |
| `src/oneshot.rs`        | सिंगल-व्हॅल्यू चॅनेल.                                                |
| `src/mpsc.rs`           | बाउंडेड मल्टी-प्रोड्युसर सिंगल-कन्झ्युमर चॅनेल.                      |
| `examples/sync_core.rs` | एक-कोर कॉन्टेक्स्टवर सर्व सहा प्रिमिटिव्ह चालवणारा डेमो.             |

## वापर आणि इंटरफेस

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

डेमो निर्धारित एक-कोरवर चालतो; आउटपुट `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` आहे.

## इंटरफेस

### म्युच्युअल एक्सक्लूझिव लॉक

`Mutex<T>` मध्ये `new`, `try_lock`, `lock`, `is_locked`, `get_mut` आणि `into_inner` उपलब्ध आहेत. `lock` `MutexLockFut` परत करतो; वेटर्स FIFO क्रमाने क्यूमध्ये राहतात. `MutexGuard` `Deref` आणि `DerefMut` अॅप्लायमंट करतो; डेस्ट्रक्ट टाईमला लॉक क्यु-हेडवर दिला जातो. `Mutex` तसेच `Default`, `From<T>` आणि `Debug` अॅप्लायमंट करतो.

### रिड-रायट लॉक

`RwLock<T>` मध्ये `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` आणि `into_inner` उपलब्ध आहेत. `RwLockReadFut` आणि `RwLockWriteFut` अनुक्रमे `RwLockReadGuard` आणि `RwLockWriteGuard` निर्माण करतात. क्यु रिक्त नसताना नवीन रीडर्स पुढे सरकत नाहीत; रायट लॉक रिलीज झाल्यास क्यु-हेडवरील सलग रीडर्स एका वेळी सोडले जातात.

### सिग्नल

`Semaphore::new` सिग्नल तयार करतो; परमिट-मर्यादा `MAX_PERMIT` आहे. `acquire(n)` `AcquireFut` परत करतो; वेटर्स FIFO क्रमाने परमिट मिळवतात. `try_acquire(n)` लगेच `SemaphorePermit` किंवा `TryAcquireError` परत करतो. `add_permit`, `forget_permit`, `available_permit`, `is_closed` आणि `close` परमिट-संख्या व क्लोज्ड-स्टेटेजमधील व्यवस्थापन करतात. `SemaphorePermit` मध्ये `cnt`, `forget`, `split` आणि `merge` उपलब्ध आहेत; डेस्ट्रक्ट टाईमला परमिट आपोआप परतवला जातो.

### नॉटिफिकेशन

`Notify` मध्ये `new`, `notified`, `notify_one` आणि `notify_waiter_li` उपलब्ध आहेत. `notify_one` क्यु-हेडवरील वेटरला वॉक करतो; वेटर नसल्यास पुढील परमिट साठवला जातो. `notify_waiter_li` कॉल टाईमला आधीच क्यूमध्ये असलेल्या वेटर्सना ब्रॉडकॅस्ट करून वॉक करते. `Notified` `Future<Output = ()>` अॅप्लायमंट करतो; `enable` वॉकर फरव्याने पुरव्याशिवाय पुनः नोंद घेऊ शकतो.

### सिंगल-व्हॅल्यू चॅनेल

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` परत करतो. `Sender::send` स्वतः वापरून एकमेव व्हॅल्यू लिहितो; `is_closed` आणि `closed` रिसीव्हर-साइड क्लोज्डपणीची पहातात किंवा वेट करतात. `Receiver` स्वतः `Future<Output = Result<T, RecvError>>` आहे; `try_recv` आणि `close` सिंक पाथ तयार करतात.

### मल्टी-प्रोड्युसर सिंगल-कन्झ्युमर चॅनेल

`mpsc::channel::<T>(cap)` क्लोन-योग्य `Sender<T>` आणि एकमेव `Receiver<T>` परत करतो; `cap` शून्यापेक्षा मोठा असला पाहिजे.

`Sender` मध्ये `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` आणि `max_capacity` उपलब्ध आहेत. बफर फक्त पहिल्या पाठवातानाच अलाओकेट होते आणि गरजेनुसार `cap` पर्यंत वाढते; स्लॉट्स संपल्यास `send` `SendFut` परत करतो आणि सेंडरना FIFO क्रमाने सस्पेंड केले जातात.

`Receiver` मध्ये `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` आणि `max_capacity` उपलब्ध आहेत. `recv_many(out, limit)` एकादा जास्तीत जास्त `limit` व्हॅल्यूमोहरे स्थानांतरित करतो आणि संख्या परत करतो; `0` परतल्यास चॅनेल क्लोज्ड आणि रिकामी आहे किंवा `limit` स्वतः शून्य आहे. `close` नवीन व्हॅल्यू घेणे थांबवतो आणि ब्लॉक केलेल्या सेंडरना `SendError` ने वॉक करतो.

### त्रुटी

`TryLockError::WouldBlock` नॉन-ब्लॉकिंग लॉक-फेल्ह्युर दर्शवतो. `TryAcquireError` `Closed` आणि `NoPermit` यात फरक करतो; `ClosedError` सिग्नल क्लोज्ड आहे हे दर्शवतो. `TryRecvError` `Empty` आणि `Closed` यात फरक करतो; `RecvError` सिंगल-व्हॅल्यू चॅनेल क्लोज्ड आहे हे दर्शवतो. `SendError<T>` आणि `TrySendError<T>` पाठवता आलेली नसलेली व्हॅल्यू ठेवतात; मध्यम `Full` आणि `Closed` यात फरक करतो आणि `into_inner` उपलब्ध करतो.
