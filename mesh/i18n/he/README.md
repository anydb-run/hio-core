# hio_mesh

שכבת התקשורת בין ליבות של זמן הריצה hio, המיועדת למערכות רב־ליבתיות עם זיכרון משותף ולזמני ריצה עם קשירת שרשורים. היא מנהלת ערוץ מכוון עם יצרן יחיד וצרכן יחיד לכל זוג ליבות, תיבת דואר נכנס לכל ליבה שאליה יצרנים חיצוניים יכולים לכתוב במקביל, ומתאמת התעוררויות בין ליבות באמצעות מעברי שינה.

מעל הערוצים ותיבות הדואר מספקים שלוש תת-מערכות: `SockDispatcher` מפזר את השקעים הלא-מקושרים שהתקבלו בצד המאזין בין הליבות לפי עומס; `SpawnHub` מקים תיבת דואר לכל ליבה ומפצל אותה ל-worker ול-client, ו-`SpawnClient::spawn_on` מפקיד future מסוג `!Send` לביצוע בליבה שצוינה; `Sharded<T>` מחזיק עבור כל ליבה עותק של שירות מסוג `!Send` בחוט ייעודי, ומספק נקודת כניסה לקריאה חוצת-ליבות. `Sharded` משתמש ישירות ב-`SpawnInbox` וב-WakeSlot הפנימיים של כל פרוסה, בלי לעבור דרך `SpawnHub` או `WakeMatrix`. כל הנתיבים האלה מעבירים בעלות בלבד ואינם חולקים מצב משימה.

## תכונות מרכזיות

- מטריצת SPSC חד-כיוונית בהקצאה עצלנית: `MeshSpscMatrix::new(core_cnt, ring_cap)` מקצה רק `core_cnt²` ראשים של `CachePad<LazySpscRing<T>>`, ומערך הצלעות מקווצה רק בכתיבה הראשונה. זוגות כיווניים ללא תקשורת ומאפים בלתי-מנוצלים אינם תופסים זיכרון צלעות. `CachePad` מיושר ל-128 בתים ב-x86_64 ו-aarch64, כך שזוגות כיווניים צמודים אינם מתחרים על שורות מטמון. המטריצה `!Sync`, `split` מנתק לכל ליבה `CoreEndpoint` יחיד; הקצוות `Send` אך `!Sync`, ודואג לכך שלכל טבעת יש יצרן חוט יחיד וצרכן חוט יחיד.
- תיבת דואר MPSC מפולחת ללא קופסאות: `MpscInbox<T>` שומר ערכים ישירות כ-`hio_queue::MpscSeg<T>`, אינו מקצה לפני ההכנסה הראשונה לתור, ובתעבורה יציבה עושה שימוש חוזר בבלוקים בני 64 חריצים ומחזיק שני בלוקים רזרביים, בלי לארוז כל הודעה בקופסה. בהכנסה לתור קודם `pending_cnt.fetch_add(1, Release)` ואז כתיבת הערך, כך שבדיקה חוזרת בקצה השינה לא תפספס אלמנטים שנמצאים בתהליך פרסום; `try_pop` מבצע `fetch_sub(1, Release)` לאחר השליפה, ובמפגש עם אלמנט שתפוס אך טרם פורסם נסוג במקום להסתובב סרק, ו-`trim_spare` יכול להחזיר בלוקים רזרביים. ידית המפיק `MpscPush<'_, T>` ו-`InboxTx<T>` מממשות `Sync` כדי לתמוך בכתיבה משותפת של מפיקים מרובים, ו-`InboxRx<T>` ו-`MpscInbox` מספקות `recv_async` ו-`drain_async` ללא סקר באמצעות חריץ הערה נטול-נעילה של בת אחד `InboxWaker`.
- התעוררות במעבר שינה: `CoreWakeGate<R>` מתאם בין שני הצדדים באמצעות ארבעת המצבים `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING` ו־`CORE_NOTIFIED`. מכונת המצבים עושה שימוש חוזר ב־`hio_queue::SleepGate` וסוגרת את אותו מעבר Dekker יחד עם המבצע ושאר רכיבי hio. היצרן מפרסם תחילה את ההודעה, מבצע `light_barrier` ורק אז קורא את המצב; רק המעבר הצר `CORE_SLEEPING -> CORE_PENDING` מפעיל את `RemoteWake` ונכנס לליבת מערכת ההפעלה, ורק לאחר שהקצה האחורי מאשר את הבקשה מוגדר `CORE_NOTIFIED`. יצרן שנתקל ב־`CORE_PENDING` ממתין להשלמת התפיסה הנוכחית ואינו מתייחס לתפיסה שטרם נמסרה כאל התראה שהתקבלה; אם ההתעוררות נכשלת, המעבר מוחזר ל־`CORE_SLEEPING`, והיצרן הבא (או ניסיון חוזר של הקורא) ייזם שוב את ההתעוררות. `prepare_sleep` של הצרכן נכנס תחילה למצב שינה (פעולה הכוללת ריקון של חוצצי הכתיבה של כל התהליך), בודק שוב את התור, ומאפשר השהיה רק אם אין באמת עבודה; לאחר החזרה מההשהיה הוא קורא ל־`finish_sleep`. `WakeMatrix<R>` שומר לכל ליבה שער עצמאי המיושר לשורת מטמון. אפשר ליצור מצב עצמאי באמצעות `new`, או לחלוק את `CoreState` של המבצע באמצעות `new_with_state`.
- הרצה מרחוק של future מסוג `!Send`: האילוצים של `SpawnClient::spawn_on` הם `F: AsyncFnOnce() -> T + Send + 'static` ו-`T: Send + 'static`, סביבת הסגור והפלט צריכים לעבור בין חוטים, וה-future שהסגור בונה בתוך ליבת היעד יכול להיות מסוג `!Send` ויכול להחזיק `Rc`, `Cell`, `RefCell`. ליבת היעד מריצה את הסגור לאחר שהחוט נכנס ל-`CoreContext`, ומתזמרת את ה-future באמצעות `try_spawn_local`; panic נתפס ומומר ל-`MeshError::TaskPanicked`. התוצאה מוחזרת דרך `RemoteJoinHandle<T>`, ידית המבוססת על ערוץ ערך יחיד נטול-נעילה `hio_queue::Oneshot`; ליבת היעד מפרסמת את התוצאה בלי נעילה, וניתן להמתין עליה בליבה המקורית, בליבה שלישית או במבצע חיצוני; השלכת הידית רק מפסיקה את ההמתנה ואינה מבטלת את המשימה. המשימה נכנסת לתור תחילה ואז מתבצעת הערה, ולכן `spawn_on` מחזיר `(RemoteJoinHandle<T>, Result<()>)`: השכבה החיצונית מציינת רק אי-הכנסה לתור, והפנימית מדווחת על תוצאת ההערה של המשימה שהוכנסה לתור. כאשר ההערה נכשלת מוחזר `MeshError::WakeFailed`, המשימה עדיין בתיבת הדואר והידית עדיין תקפה; המתקשר משתמש ב-`SpawnClient::notify` כדי לנסות שוב את ההערה, ולאחר מכן ממתין כרגיל לידית ומקבל את התוצאה, בלי צורך בהפקדה חוזרת, והתוצאה גם לא תאבד.
- מכל מפולח סימטרי: `Sharded<T>` בונה עבור כל ליבה עותק של שירות מסוג `!Send` בחוט ייעודי; `invoke_on` / `invoke_on_all` / `map_reduce` קוראים חוצות-ליבות ומרכזות תוצאות, ו-`stop` קודם מרוקן משימות ואז מחזיר אותן אחת לאחת. `invoke_on` שולח הערה אחת בלבד: לאחר שהמשימה נכתבת ל-`SpawnInbox` של הפרוסה, מעיר השורש של הפרוסה עצמה מסמן בו-זמנית את ה-Future המיועד ומעיר את הלולאה; לולאת הפרוסה ואות העצירה חולקים אותו חריץ הערה פנימי נטול-נעילה `WakeSlot`, ובהחלפת מעיר ישן רק תולים את הקופסה הישנה ברשימת הגמלאים ומשחררים אותה כשהחריץ נהרס. נקודות הכניסה להתנעה מתחלקות לשלוש דרגות: `start_with` מתניע עם פרמטר יחידה, `start_with_arg` מקבל פרמטר לכל ליבה, ו-`start_with_enter` מתקין לאחר הקמת הדרייבר שומר כניסה שחי עם חוט העבודה עד ליציאה ומכסה את `init` ואת כל הקריאות; `start_with_enter_tick` מאפשר למבצע הפרוסה להשתמש בטיק הטיימר של זמן הריצה של המתקשר. `core_cnt`, `stop` ו-`stop_blocking` שואלים בהתאמה את מספר הפרוסות ואת הסגירה האסינכרונית או הסינכרונית.
- פיזור שקעים: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` קובע את מספר הליבות, קיבולת הטבעת, מטריצת ההערה ומדיניות הבחירה, ו-`split` מחזיר לכל ליבה `SockCorePort` אחד, `Arc<CoreLoadTable>` משותף ו-`Arc<WakeMatrix<R>>`. `CoreLoadTable` מכיל לכל ליבה `AtomicU32` מיושר לשורת מטמון; `SelectPolicy::PowerOfTwo` מבצע רק שתי קריאות מרגיעות ובוחר את היעד בזמן קבוע, `RoundRobin` משתמש בסמן פרטי של היציאה, ו-`LeastLoaded` סורק לינארית; מקור האקראיות הוא `fastrand::Rng`, והזרע ניתן על ידי המתקשר. בכל פיזור, תחילה `OwnedConnGuard::acquire` תופס את חריץ העומס של היעד; כשהטבעת מלאה, בביטול או בסגירה, השחרור מתבצע אוטומטית עם הריסת המעטפה. ליבת היעד מקבלת `AdoptedSock<S>` דרך `try_recv_from` או `drain_inbox`; כל עוד השקע חי, ספירת העומס נשמרת, ולאחר שחרור השומר מפחיתים את ספירת הליבה הזו באחד, וכשאין חיבורים אחרים היא מתאפסת. `dispatch_to` מפקיד ישירות לליבה שצוינה, `try_recv_envelope_from` מחזיר `SockEnvelope<S>` עם שומר; `new_from_remote_li` בונה מפזר ישירות באמצעות ידית הערה לכל ליבה, ו-`load_table` / `wake_gate` / `has_pending` משמשים לשאילתות של חוטי העבודה.

## מבנה הקבצים

- `src/lib.rs`: הצהרות מודולים, ייצוא מחדש מרמת ה-crate, תיעוד ברמת ה-crate ואילוצי lint גלובליים.
- `src/error.rs`: ענפי הכישלון השונים של `MeshError` וציון הערך `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` וקצה לכל ליבה `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` וידית יצרן `MpscPush`.
- `src/wake.rs`: מעבר ארבעת המצבים של `CoreWakeGate` ו־`WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` ו־`RemoteJoinHandle` המבוסס על `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>` מכל מפולח סימטרי, הכולל תיבת דואר לכל פרוסה, חריץ הערה, לחיצת יד התנעה, אות עצירה ומחזור חיי חוט העבודה; גבול תחתון של מחסנית חוט העבודה תואם לזמן הריצה.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ו-`SelectPolicy`.
- `examples/spawn_dispatch.rs`: הדגמה מלאה של הרצה מרוחקת של future `!Send` ושל שיבוצ סקיזים לפי ליבה.

## שימוש וממשקים

להלן דוגמה מלאה וניתנת להרצה המתאימה ל-`examples/spawn_dispatch.rs`:

```rust
//! הרצת future מסוג `!Send` בליבות עובדות ופיזור שקעים בין ליבות ה־mesh.

#![expect(
  clippy::disallowed_methods,
  reason = "the example dispatches with real threads and a std mpsc channel"
)]
use std::{
  cell::Cell,
  error::Error,
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::{IoResult, RemoteWake};

/// ליבה עובדת המקבלת משימות שהופעלו מרחוק.
const SPAWN_CORE: usize = 0;

/// מספר השקעים המועברים למפזר.
const CONN_CNT: usize = 16;

/// מספר הליבות שהמפזר מכסה.
const CORE_CNT: usize = 3;

/// קיבולת הטבעת: יש מקום לכל שקע שמפוזר, ולכן לא מתבצעת החזרה לאחור עקב תור מלא.
const RING_CAP: usize = CONN_CNT;

/// תקציב העבודות והמשימות ששרשור העובד מעבד בכל סיבוב.
const BUDGET: usize = 32;

/// שקע ליניארי מדומה: אינו `Copy`, ולכן הוא מועבר בפיזור באותו אופן שבו מועבר מתאר קובץ אמיתי.
struct MockUnboundSock {
  /// מזהה ייחודי המשמש במקום מתאר קובץ.
  fd_id: usize,
}

/// כתובת צד עמית דטרמיניסטית הנגזרת ממזהה השקע.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// ידית התעוררות המגובה בערוץ בלתי חסום.
///
/// התעוררות הנשלחת בין הבדיקה החוזרת לפני שינה לבין ההשהיה נשארת בתור, ולכן
/// שרשור העובד לא ייחסם לאחר שהתראה כבר התרחשה.
#[derive(Clone)]
struct ParkWake {
  /// העברת שרשור עובד מושהה למצב פעיל.
  tx: Sender<()>,
}

impl ParkWake {
  /// יצירת קצה הקליטה שמוחזק בשרשור העובד והידית המתאימה לו.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// יצירת ידית עבור ליבה שלא נכנסת להשהיה לעולם.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// waker של משימה מקומית המוציא מהשהיה את השרשור הממתין.
struct ThreadWake {
  /// השרשור החסום בתוך `block_on`.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// הפעלת `fut` בשרשור הקורא עד להשלמתו.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// ריקון עבודות שהופעלו ומשימות מקומיות עבור ליבה אחת, עד שהדגל `stop` מוגדר.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` מריץ תחילה עבודות שממתינות בתור, ולאחר מכן, תחת המחסום המלא של שער השינה,
    // בודק שוב את תיבת הדואר הנכנס ואת התורים המקומיים, ורק אז מאפשר השהיה.
    let may_park = worker.run_step(BUDGET, || ctx.has_queued());
    ctx.drive_budget(BUDGET);
    if may_park {
      if !ctx.has_queued() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep();
    }
  }
}

/// הרצת future מסוג `!Send` ב־`SPAWN_CORE` והמתנה לתוצאה.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // התוצאה הפנימית מדווחת על תוצאת ההערה של המשימה שהוכנסה לתור; גם אם יש צורך לנסות שוב את ההערה, הידית עדיין תקפה.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // שני משתנים מקומיים מסוג `Rc<Cell>` הופכים את ה־future הזה ל־`!Send`; שניהם נוצרים
      // ומשמשים רק בליבה העובדת, ולעולם לא בשרשור הקורא.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // שחרור שרשור העובד המושהה כדי שהלולאה שלו תזהה את דגל העצירה.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// פיזור שקעים מדומים באמצעות בחירה אקראית של שתי אפשרויות ובדיקת שחרור העומס.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // ליבה 0 משמשת כמקבלת: כל שקע נבחר על ידי מדיניות הבחירה האקראית
  // משתי האפשרויות ומועבר דרך הטבעת המכוונת של ליבת היעד.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // כל יציאה מרוקנת את השקעים שנשלחו לליבה שלה.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // השמטת השקעים שהתקבלו משחררת את כל השומרים ומאפסת את טבלת העומסים.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## רקע תכנוני

ישנן שתי גישות נפוצות לתקשורת בין ליבות: שיתוף תור גלובלי אחד, או הקמת ערוץ עצמאי לכל זוג ליבות. תור משותף דורש סנכרון גלובלי, והתחרות עליו גוברת ככל שמספר הליבות עולה; ערוצים עצמאיים מגבילים את התחרות לזוג ליבות אחד, אך זיכרון המשבצות של `core_cnt²` טבעות עשוי לעלות בהרבה על נפח התקשורת בפועל. `hio_mesh` שומר על אופיים נטול הנעילות של הערוצים העצמאיים, ובמקביל דוחה את הקצאת המשבצות לכתיבה הראשונה: העלות הקבועה היא רק `core_cnt²` ראשי טבעות ו־`core_cnt` שערי התעוררות, והעלות בפועל גדלה עם מספר הזוגות המכוונים הפעילים. זוגות ליבות פנויים לא מקצים משבצות ולא יוצרים תחרות על שורות מטמון.

תכנון מעבר השינה מביא בחשבון את אי־הסימטריה בעלויות של שני הצדדים. היצרן מבצע עבור כל הודעה `light_barrier` אחד וקריאת מצב אחת בלבד; יעד הנמצא ב־`CORE_RUNNING` או ב־`CORE_NOTIFIED` אינו מפעיל קריאת מערכת. הצרכן מבצע `heavy_barrier` אחד בלבד בכל השהיה, וסוגר את חלון אובדן ההתעוררויות באמצעות בדיקה חוזרת של התור לאחר הכניסה למצב שינה. רק יצרן שתופס את המעבר מ־`CORE_SLEEPING` ל־`CORE_PENDING` קורא להתעוררות של הקצה האחורי, ו־`CORE_NOTIFIED` מתפרסם רק לאחר שהקצה האחורי מאשר; במקרה של כשל המצב חוזר ל־`CORE_SLEEPING`, והתראה מיצרן מאוחר יותר תיזום מחדש את ההתעוררות. יצרן הנתקל בתפיסה בתהליך במצב `CORE_PENDING` ממתין להשלמתה לפני שהוא מחליט, ולכן לא ייתכן מעבר שבו מצב של «נתפס אך מעולם לא נמסר» נחשב בטעות להתראה שהתקבלה. השערים של כל ליבה מרופדים בנפרד לשורות מטמון, כך שהתראה של יצרן אחד לא תפסל במטמון את מצב השינה של ליבות סמוכות.

המיקום של סקיזים משתמש בבחירה אקראית דו-ערכית: בכל פעם קוראים רק את ספירות הרפוי של שתי ליבות ובוחרים בקלה מהן, ללא נעיל גלובלי וללא צורך בצילום אטומי של כל הליבות. המצבירים ב-`CoreLoadTable` עצמאיים זה מזה, ותוצאת הבחירה היא רק רמז מיקום ולא נקודת סינכרון; הנכונות האמיתית מובטחת על-ידי `OwnedConnGuard`, שביטבעת מלאה, ביטול או סגירה מבצע הפחתה מדויקה של תפוסה בפירוק המעטפת. מצב הבוחר נשאר עם המתק בליבה המקומית, `PowerOfTwo` ו-`RoundRobin` בזמן קבוע, `LeastLoaded` בסריקה ליניארית.
