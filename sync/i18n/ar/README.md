[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

أصناف التزامترة أحادية النواة في hio، تغطي القفل الحصري وقفل القراءة والكتابة والإشارات المنطقية والإشعارات ونوعين من القنوات.

في بيئة التشغيل يستأثر كل خيط نظام تشغيل بنواة تنفيذ حصرية، ولا تُشارَك الأصناف بين الخيوط أبدًا، لذا تُدار جميع الحالات عبر خلايا عادية وتخلو المسارات الساخنة من أيّ تعليمات ذرّية. يضع منتظِرو القفل الحصري وقفل القراءة والكتابة والإشارات المنطقية والإشعارات وقناة المنتج المتعدّد عُقدَهم على مكدس المستدعي ضمن قوائم مرتبطة غائرة، ولا تطلب عمليات الإيقاف المؤقت أو الاستيقاظ أو الإلغاء أيّ تخصيص ذاكرة؛ أما قناة القيمة المفردة فتخصّص `Rc` واحدًا فقط لحالة مشتركة. عند تحرير الموارد يُسلَّم حقّ الملكية مباشرةً إلى العُقدة الأمامية، فلا يحدث ازدحام ولا يُفقد أيّ استيقاظ.

## نقاط التصميم

- سلامة الإلغاء: عند ترك Future متوقّف عند استدعاء `select` أو انتهاء المهلة، تُزال العقدة من القائمة بدقة؛ ويُعيد المنتظِر الذي حاز الملكية الموردَ ثمّ يستمرّ في إيقاظ المنتظرين التاليين.
- أولوية الكاتِب: ما دام طابور قفل القراءة والكتابة غير فارغ، لا يُدرك القارئ الجديد أولويةً، حتى لا يُحرم الكاتِب من الوصول بسبب تدفّق القراء المتواصل.
- التعبئة الجزئية: قد تُلبّي إصدار واحد من إشارة منطقية جزءًا من طلب المنتظِر الأول في الطابور أولًا، وتُترك الصلاحيات المتبقية للجولة التالية، دون فقدان الترتيب أو الصلاحيات.
- التخزين المؤجَّل: لا تُخصَّص قناة المنتج المتعدّد والمستهلك المفرد إلا عند الإرسال الأول، وتنمو عند الطلب حتى السعة المطلوبة، وتنكمش تلقائيًا بعد فترة طويلة من الاستخدام المنخفض.

## تخطيط الملفات

| الملف                   | المحتوى                                                              |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | نظرة عامة على مستوى الحزمة، والتصدير العام، وعقدة الانتظار المشتركة. |
| `src/error.rs`          | أنواع أخطاء القفل والصلاحيات والقنوات.                               |
| `src/mutex.rs`          | القفل الحصري، حارس القفل، وFuture الانتظار.                          |
| `src/rwlock.rs`         | قفل القراءة والكتابة، حارس القراءة، حارس الكتابة، ومستقبلا الانتظار. |
| `src/sem.rs`            | إشارة منطقية عدّية، إيجار صلاحية، وFuture الانتظار.                  |
| `src/notify.rs`         | إشعار لمرة واحدة وإشعار مُذاع.                                       |
| `src/oneshot.rs`        | قناة قيمة مفردة.                                                     |
| `src/mpsc.rs`           | قناة محدودة السعة لمنتجين متعددين ومستهلك مفرد.                      |
| `examples/sync_core.rs` | عرض يُشغّل الأصناف الستة في سياق أحادي النواة.                       |

## الاستخدام والواجهة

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

يُنفَّذ العرض على نواة حتمية مفردة؛ المخرج هو `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## الواجهات

### القفل الحصري

يقدّم `Mutex<T>` الدوالّ `new` و`try_lock` و`lock` و`is_locked` و`get_mut` و`into_inner`. تُعيد `lock` قيمةً من نوع `MutexLockFut`، ويتراصف المنتظرون بنظام FIFO؛ ينفّذ `MutexGuard` سِمات `Deref` و`DerefMut`، وعند التدمير يُسلّم القفل إلى المنتظِر الأول في الطابور. كما ينفّذ `Mutex` سِمات `Default` و`From<T>` و`Debug`.

### قفل القراءة والكتابة

يقدّم `RwLock<T>` الدوالّ `new` و`try_read` و`try_write` و`read` و`write` و`get_mut` و`into_inner`. تُنتج `RwLockReadFut` و`RwLockWriteFut` على التوالي `RwLockReadGuard` و`RwLockWriteGuard`. ما دام الطابور غير فارغ لا يُدرك القارئ الجديد أولويةً؛ وعند تحرير قفل الكتابة يُمنح القُرّاء المتوالون في الطابور وصولًا دفعةً واحدة.

### الإشارة المنطقية

تُنشئ `Semaphore::new` إشارةً منطقية بسقف صلاحيات مقداره `MAX_PERMIT`. تُعيد `acquire(n)` قيمةً من نوع `AcquireFut`، وينال المنتظرون الصلاحيات بنظام FIFO؛ وتُعيد `try_acquire(n)` فورًا `SemaphorePermit` أو `TryAcquireError`. تُدير `add_permit` و`forget_permit` و`available_permit` و`is_closed` و`close` عدد الصلاحيات وحالة الإغلاق. يقدّم `SemaphorePermit` الدوالّ `cnt` و`forget` و`split` و`merge`، ويُعيد الصلاحيات تلقائيًا عند التدمير.

### الإشعار

يقدّم `Notify` الدوالّ `new` و`notified` و`notify_one` و`notify_waiter_li`. تُوقظ `notify_one` المنتظِر الأول في الطابور؛ وعند غياب المنتظرين تُخزّن صلاحيةً تالية. تُذيع `notify_waiter_li` الاستيقاظ إلى جميع المنتظرين المُتراصِفين في لحظة الاستدعاء. ينفّذ `Notified` سِمَة `Future<Output = ()>`، ويمكن لـ`enable` التسجيل مسبقًا دون مُوقِظ.

### قناة القيمة المفردة

تُعيد `oneshot::channel::<T>()` زوجًا `(Sender<T>, Receiver<T>)`. تستهلك `Sender::send` ذاتها وتكتب القيمة المفردة؛ وتستعلم `is_closed` و`closed` أو تنتظر إغلاق المستقبل. `Receiver` هو نفسه `Future<Output = Result<T, RecvError>>`، وتُشكّل `try_recv` و`close` المسار المتزامن.

### قناة المنتج المتعدّد والمستهلك المفرد

تُعيد `mpsc::channel::<T>(cap)` مُرسِلًا `Sender<T>` قابلًا للنسخ ومستقبلًا `Receiver<T>` فريدًا؛ ويجب أن يكون `cap` أكبر من صفر.

يقدّم `Sender` الدوالّ `send` و`try_send` و`is_closed` و`len` و`is_empty` و`capacity` و`max_capacity`. لا يُخصَّص المخزن المؤقّت إلا عند الإرسال الأول، وينمو عند الطلب حتى `cap`؛ وعند نفاد الخانات تُعيد `send` قيمةً من نوع `SendFut` وتُوقِف المرسِلين بنظام FIFO.

يقدّم `Receiver` الدوالّ `recv` و`recv_many` و`try_recv` و`close` و`is_closed` و`len` و`is_empty` و`capacity` و`max_capacity`. تُنقِل `recv_many(out, limit)` ما لا يتجاوز `limit` من القيم دفعةً واحدة وتُعيد العدد؛ وإرجاع `0` يعني أن القناة أُغلِقت وأُفرِغت، أو أن `limit` نفسه صفر. تُوقِف `close` استقبال القيم الجديدة وتُوقظ المرسِلين المُتعطّلين بـ`SendError`.

### الأخطاء

تُشير `TryLockError::WouldBlock` إلى فشل محاولة القفل غير المُتوقِّفة. تُميّز `TryAcquireError` بين `Closed` و`NoPermit`؛ وتُشير `ClosedError` إلى إغلاق الإشارة المنطقية. تُميّز `TryRecvError` بين `Empty` و`Closed`؛ وتُشير `RecvError` إلى إغلاق قناة القيمة المفردة. تحتفظ `SendError<T>` و`TrySendError<T>` بالقيمة غير المُرسَلة، وتُميّز الأخيرة بين `Full` و`Closed` وتُقدّم `into_inner`.
