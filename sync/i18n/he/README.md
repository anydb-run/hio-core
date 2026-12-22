[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

פרימיטיבי סינכרון לליבה יחידה ב־hio, המכסים מֻקְסָ, נול קריאה־כתיבה, סימפור, התראה ושני סוגי ערוצים.

בזמן הרצה כל אצבע של מערכת ההפעלה תופסת ליבת ביצוע ייחודית; הפרימיטיבים לעולם אינם משותפים בין אצבעות, ולכן כל המצב נישא על ידי תאים רגילים — למסלול החם אין הוראות אטומיות. המתנים של המֻקְסָ, נול הקריאה־כתיבה, הסימפור, ההתראה וערוץ היצרנים־הרבים מניחים את הצומת על מדף הקורא ומשפכים אותה ברשימה חדורה; הישפכות, היקצה וביטול אינם מַפַּרקִים זיכרון; הערוץ לערך־יחיד מַפַּרק `Rc` אחד בלבד למצב משותף. בשיחרור משאבים, המלכות נמסרת ישירות לראש התור — ללא זרם־המון וללא אובדן היקצה.

## נקודות תכנון

- ביטול בטוח: כאשר `select` או תם־הזמן משליכים Future המתין, הסרה מדויקת מהרשמה; המתין שכבר קיבל את המלכות מחזיר את המשאבים וממשיך להעיר את המתנים הבאים.
- קדימה לכתיבה: ברגע שהתור של נול הקריאה־כתיבה אינו ריק, קורא חדש אינו מצליף, כדי למנוע מגעון כותב מטורף קוראים רציף.
- מילוי חלקי: שחרור בודד של הסימפור יכול תחילה לענות על חלק מ요־השביעה של המתין בראש התור; הרישיונות הנותרים שורדים לסבב הבא — גם הסדר וגם הרישיונות אינם אובדים.
- זיכרון נחוין: בערוץ יצרנים־רבים־צרכן־אחד, ההַפַּרקה מתבצעת רק במשלוח הראשון, גדל עד לתפוסה המבוקשת, ומצטמצם אוטומטית לאחר זמן ארוך של תפוסה נמוכה.

## פריסת הקבצים

| קובץ                    | תוכן                                                         |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | סקירה ברמת החבילה, יצואים ציבוריים וצומת המתנה משותפת.       |
| `src/error.rs`          | סוגי שגיאות של נעילה, רישיונות וערוצים.                      |
| `src/mutex.rs`          | מֻקְסָ, משמרת מֻקְסָ ו־Future המתנה.                         |
| `src/rwlock.rs`         | נול קריאה־כתיבה, משמרת קריאה, משמרת כתיבה ושני Future המתנה. |
| `src/sem.rs`            | סימפור מונה, חזקה על רישיון ו־Future המתנה.                  |
| `src/notify.rs`         | התראה חד־פעמית והתראה שידורית.                               |
| `src/oneshot.rs`        | ערוץ ערך־יחיד.                                               |
| `src/mpsc.rs`           | ערוץ יצרנים־רבים־צרכן־אחד בעל גבול.                          |
| `examples/sync_core.rs` | הדגמה הרצה את ששת הפרימיטיבים בהקשר ליבה־יחידה.              |

## שימוש וממשקים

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

ההדגמה נרצה על ליבה יחידה דטרמיניסטית; הפלט הוא `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## ממשקים

### מֻקְסָ

`Mutex<T>` מספק `new`, `try_lock`, `lock`, `is_locked`, `get_mut` ו־`into_inner`. `lock` מחזיר `MutexLockFut`; המתנים מתורנים ב־FIFO. `MutexGuard` ממש `Deref` ו־`DerefMut`, ובפיסגון מעביר את הנול לראש התור. `Mutex` ממש גם `Default`, `From<T>` ו־`Debug`.

### נול קריאה־כתיבה

`RwLock<T>` מספק `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` ו־`into_inner`. `RwLockReadFut` ו־`RwLockWriteFut` מייצרים בהתאמה `RwLockReadGuard` ו־`RwLockWriteGuard`. כשהתור אינו ריק, קורא חדש אינו מצליף; בשיחרור נול הכתיבה, קוראים רצופים בראש התור שוחררים בבת־אחת.

### סימפור

`Semaphore::new` יוצר סימפור; הגבול העליון לרישיונות הוא `MAX_PERMIT`. `acquire(n)` מחזיר `AcquireFut`; המתנים מקבלים ב־FIFO. `try_acquire(n)` מחזיר מיידית `SemaphorePermit` או `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` ו־`close` מנהלים את כמות הרישיונות ומצב הסגירה. `SemaphorePermit` מספק `cnt`, `forget`, `split` ו־`merge`; בפיסגון הרישיון מוחזר אוטומטית.

### התראה

`Notify` מספק `new`, `notified`, `notify_one` ו־`notify_waiter_li`. `notify_one` מעיר את המתין בראש התור; כאשר אין מתנים, מאוחסן רישיון להפעלה הבאה. `notify_waiter_li` שידור מעיר את כל המתנים שכבר בתור באותה הקריאה. `Notified` ממש `Future<Output = ()>`; `enable` מאפשר הרשמה מראש ללא צורך במעירן.

### ערוץ ערך־יחיד

`oneshot::channel::<T>()` מחזיר `(Sender<T>, Receiver<T>)`. `Sender::send` צורך את עצמו וכותב את הערך היחיד; `is_closed` ו־`closed` בודקים או ממתינים לסגירה בצד הקליטה. `Receiver` הוא עצמו `Future<Output = Result<T, RecvError>>`; `try_recv` ו־`close` מהווים מסלול סינכרוני.

### ערוץ יצרנים־רבים־צרכן־אחד

`mpsc::channel::<T>(cap)` מחזיר `Sender<T>` ניתן להעתקה ו־`Receiver<T>` יחיד; `cap` חייב להיות גדול מאפס.

`Sender` מספק `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` ו־`max_capacity`. הבפ־רזרבר מתוקצב רק במשלוח הראשון וגדל לפי הצורך עד `cap`; כאשר התאים אזלו, `send` מחזיר `SendFut` ומשפך את השולח ב־FIFO.

`Receiver` מספק `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` ו־`max_capacity`. `recv_many(out, limit)` מעביר בכף־יד אחת עד `limit` ערכים ומחזיר את המספר; החזרת `0` מצביעה שהערוץ נסגר ונטהר, או ש־`limit` עצמו אפס. `close` עוצר קליטת ערכים חדשים ומעיר שולחים חסומים באמצעות `SendError`.

### שגיאות

`TryLockError::WouldBlock` מצוין שניסיון נעילה לא־חסום נכשל. `TryAcquireError` מבדל בין `Closed` ל־`NoPermit`; `ClosedError` מצוין שהסימפור נסגר. `TryRecvError` מבדל בין `Empty` ל־`Closed`; `RecvError` מצוין שערוץ הערך־יחיד נסגר. `SendError<T>` ו־`TrySendError<T>` שומרים את הערך שלא הועבר; השני מבדל בין `Full` ל־`Closed` ומספק `into_inner`.
