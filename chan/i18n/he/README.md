# hio_chan

ספריית הערוצים של hio: גרעין תור אחד ללא נעילה מספק יחד קצוות חוסמים וקצוות אסינכרוניים.

סוג הערוץ נקבע בשלב יצירתו; הקצוות ניתנים להחלפת כיוון בהעתקה אפסית. צומות המתנה לחניה ולעירור קבועות על העתידיות או על מסגרת המחצן של הקורא; מעבר קבוע של שליחה וקליטה אינו מסמיך זיכרון שבורר.

## בדיקת ביצועים

${ ./bench.md }

## תכונות מרכזיות

- צומת המתנה על המחצן: `SingleWait` מוטמע בגרעין הערוץ, `WaitNode` משמש שדה ישיר של `RecvFut` ו-`SendFut`, עצירה אסינכרונית ועצירה חוסמת שותפות באותו אוסף מצבים, ומסלול המתנה אינו מעטף (ללא אריזה).
- סוג סטטי: `spsc`, `mpsc`, `mpmc` נבחרים בעת הקידוד – מבנה התור, בסיס ייצור-צריכה וטבלת רישום המתנה; `Single` ו-`Multi` מסמנים האם היחידה ניתנת לשכפול ולשיתוף בין-חוטים.
- קצוות חוסמים ואסינכרוניים מתחלפים: ארבעת שילובי הבנייה מכסים שליחה-קליטה חוסמת, אסינכרונית ומעורבת; `into_async` ו-`into_blocking` מעבירות בעלות על הגרעין ישירות, ללא העתקה.
- ערוץ חד-פעמי בפעולת קריאה-כתיבה אטומית יחידה: `oneshot` קובע את שייכות הגרעין באמצעות דגלי יציאה נפרדים של השולח והקולט; במעגל שהושלם, אין פעולה אטומית בצד הקולט; `OneshotPool` משחזר את הגרעין כדי למנוע התקצוב חוזר.
- הפצת סגירה: `NullQueue` אינו מעביר הודעות, אלא מפצה רק על סגירת כל השולחים; `CloseHandle` ניתן לשכפול, וקצה הקליטה מתעורר כאשר היחידה האחרונה מוחרגת או בפועל סגירה מפורש של `close`.
- קבוצת המתנה צפופה: `WaitGroup` מצרף סיבית המתנה, מספר השמירה ומונה הבעלים לאותו מילה אטומית ב-64 סיביות; `guard` והרסת השמירה כל אחד מבצע עדכון אטומי יחיד; `InlineWaitGroup` ניתן להטמעה ישירה.
- פרימיטיב בחירת מסלול: `Select` רשם במפת בתים אירועי הגעה של עד 64 ערוצים, ומעבר לכך מחבר מילות יתרה לפי דרישה, ותומך בהמתנה בלוקית ואסינכרונית; כאשר הסלטים הפעילים מאותו סוג, סריקת הסבב המלא מתבצעת בתוך פונקציה מונומורפית בודדת. `TypedSelect` קובע את סוג הקולט בסיגנטורה, וברמת הרצה עושה שימוש באותו מסלול סיבובי של `Select` – משתמש בפאראמטר סוג רק כדי לדחות קולטים מסוג שונה בשלב הקומפילציה; `Multiplex` מרוקן ערוצים איזומורפיים לפי משקל לכל ערוץ.
- ערוץ אותו חוט: `*_local_async` מחזיר קצוות `!Send`; הקומפילר מבטיח ששני הקצוות נשארים באותו חוט, ולכן הגרעין מכבה את כל הגדרות העירור בין-ליבות.
- בחירת פרוטוקול עורר לפי פלטפורמה וקיבולת: בעת בניית קצה חוצה־שרשוריים, הפרוטוקול נקבע לפי `barrier::light_barrier_free()` והקיבולת. ב־Linux נרשם `membarrier` מואץ; ב־Windows קצוות בקיבולת גדולה או בלתי מוגבלת משתמשים בפרוטוקול אסימטרי של „נתיב חם ללא גדר חומרה + רענון אחד ברמת תהליך בצד הנמצא בתרדמה”; קיבולת קטנה (`cap <= ASYNC_SC_MAX_BOUND`, 256) ופלטפורמות אחרות שומרות על SC סימטרי, ראו `shared::async_sc_bounded`.
- אינטגרציה ריצה-זמן אופציונלית: לאחר הפעלת `rt`, עירור על-ליבה מתבצע במכונת LIFO ללא פעולות אטומיות, תארים משחזרים את חוג השעות בגודל 4KB, וגרביים בתדירות 1Hz אוספים בלוקים פנויים מתור החתול.

## שער תכונות

- בניית ברירת מחדל (ללא תכונות): ערוצים, קצוות חוסמים ואסינכרוניים, בחירת נתיב, קבוצות המתנה, ערוצים חד־פעמיים ושידור סגירה
- `rt` (לא ברירת מחדל): מכניס את [hio_exec](https://docs.rs/hio_exec); מוסיף לקצוות אסינכרוניים את `send_timeout`, `recv_timeout`, וכן את `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` ושער העורר של ה־UI
- `spin-stats` (לא ברירת מחדל): מוני בוחר מקומיים לתרד (``spin_stat::Stats``, `take` ו־`record_*`) ומעביר הלאה את `hio_queue/spin-stats`; הבוחר מתעד לפי תרד את מספר הבדיקות של חריצים; כאשר כבוי כברירת מחדל, עלות הספירה היא אפס

מודול `rt` עצמו הוא `pub(crate)` ואינו חשוף החוצה; לאחר הפעלה, נייצא דרך שורש ה-crate רק את `TrimSpare`, ושער ההערתה של ה-UI מונצא דרך מודול `ui_wake` ו-`ChanUiGate`.

קצוות אסינכרוניים אינם תלויים ב-`rt`: `send`, `recv` יוצרים עתידיים ללא אריזה, ו-`send_with_timer`, `recv_with_timer` מקבלים כל עתידי מונה.

## פריסת קבצים

- `src/lib.rs`: הצהרת מודולים, ייצוא מחדש של קצוות וסוגי שגיאה, וכן ממשקי `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` מאוחדים.
- `src/error.rs`: סוגי שגיאה למבצעי ערוץ ולתארים.
- `src/block_tx.rs`: קצוות שליחה חוסמים – `Tx`, `MTx` ו-`WeakTx`.
- `src/block_rx.rs`: קצוות קליטה חוסמים – `Rx`, `MRx`, `WeakRx` ותצוגת מצביעים.
- `src/async_tx.rs`: קצוות שליחה אסינכרוניים – `AsyncTx`, `MAsyncTx` ועתידית שליחה ללא אריזה `SendFut`.
- `src/async_rx.rs`: קצוות קליטה אסינכרוניים – `AsyncRx`, `MAsyncRx` ועתידית קליטה ללא אריזה `RecvFut`.
- `src/local.rs`: קצוות אותו חוט – `LocalTx`, `LocalRx` ועתידיות `!Send`: `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: בוני יחיד-מייצר יחיד-צורך, וכן כינויי סוג `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: בונה של מרובה־מפיקים ויחיד־צרכן, וכן כינויי סוג `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/mpmc.rs`: בונה של מרובה־מפיקים ומרובה־צרכנים, וכן כינויי סוג `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/flavor.rs`: הגדרות סוג סטטי – `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: גרעין `ChanShared` המבודד את התור ואת מונה היחוסים הקרודים בשורת מטמון של 128 בתים.
- `src/wait/`: רישום ההמתנה `WaitReg`, צומת חסימת `BlockNode`, צומת אסינכרונית `WaitNode` שאפשר לאגור לתאריך עתידי, ו-`SingleWait` מוטמע.
- `src/wait_multi.rs`: טבלת רישום רב-מתנאים `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` ו-`SelectRx`, כולל כניסה אסינכרונית וביצוע תאים.
- `src/typed.rs`: קליפת סוגים `TypedSelect` ו-`TypedToken` – גרסת `Select` המשתמשת בפאראמטר סוג כדי לקבוע את סוג הקולט בשלב הקומפילציה.
- `src/sel_state.rs`: מפת סיביות הגעה ללא נעילה ומצבי המתנה משותפים ל-`Select` ול-`Multiplex`.
- `src/mux.rs`: `Multiplex`, `Mux` ו-`DEFAULT_WEIGHT` לריקון שיעורי משקל.
- `src/oneshot.rs`: ערוץ חד-פעמי – `OneshotTx`, `OneshotRx` ומסנן גרעינים `OneshotPool`.
- `src/null.rs`: תור הפצת סגירה ללא מטמון – `NullQueue` ו-`CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` ו-`WaitGuard`.
- `src/stream.rs`: עזרי תחרות מונה ומצבי סריקה חוזרים של `AsyncStream` ו-`AsyncSink`.
- `src/rt.rs`: מודול פרטי תחת התכונה `rt`, מספק את `TrimSpare` וקוורטייה לאיסוף בלוקים פנויים; מונצא דרך שורש ה-crate רק את `TrimSpare`.
- `src/ui_wake.rs`: שער התעודה חד-גלי של הממשק `ChanUiGate` תחת תכונת `rt`, המבוסס על `SleepGate` מ-[hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: מודול ספירת בוחר מקומי לתרד תחת תכונת `spin-stats` (`Stats`, `take` ו־`record_*`).
- `examples/basic.rs`: הדגמה מלאה של רימוט חוסם והמרה מחוסם לאסינכרוני.
- `examples/typed_select.rs`: הדגמת רימוט חוסם בערוצים בעלי סוג זהה – `TypedSelect`.
- `examples/mem_audit.rs`: ספירת הזכרות קבועות של ערוץ פנוי; דוחה שלושה אירועי התקצוב: אחרי בנייה, אחרי שליחת הודעה יחידה, ואחרי ריקון.

## שימוש וממשק

הדוגמה המלאה הבאה תואמת את `examples/basic.rs`:

```rust
//! הדגמה של hio_chan מעורב חוסם-אסינכרוני, רימוט Select ותארי rt.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. רימוט חוסם MPSC ובין-חוטי מערכת הפעלה – Select רב-ערוצים.
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. מייצר חוסם -> צד קליטה אסינכרוני של hio_exec, עם תארי חוג שעות 4KB.
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

תוצאת ההדגמה כוללת שתי שורות: `blocking select received: ["alpha", "beta"]` (הסדר תלוי בסדר שני חוטי המייצרים) ו-`hybrid async value: 42`. החלק השני דורש הפעלת תכונת `rt`.

### בונים

`hio_chan::spsc`, `mpsc`, `mpmc` כל אחד מייצא את הפונקציות הבאות:

- `bounded_block(cap)`: תופה בעלת גבול, קצוות חוסמים לשליחה ולקליטה.
- `bounded_async(cap)`: תופה בעלת גבול, קצוות אסינכרוניים לשליחה ולקליטה.
- `bounded_block_async(cap)`: תופה בעלת גבול, קצה שליחה חוסם וקצה קליטה אסינכרוני.
- `bounded_async_block(cap)`: תופה בעלת גבול, קצה שליחה אסינכרוני וקצה קליטה חוסם.
- `one_block()`, `one_async()`: תור מסירה בתכולה 1.
- `unbounded_block()`, `unbounded_async()`: תור חתול ללא גבול.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: סעיף FIFO גלובלי של תור חתול ללא גבול (`SegFifo`); סדר קליטה מובטח לכל המייצרים וליחידות הקצה גם לאחר העברה בין חוטים, במחיר שורת תדריגה משותפת לכל המייצרים. זמין גם ב-`mpmc` וגם ב-`mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: ערוצי אותו חוט של `spsc` ו-`mpsc`, מחזירים `LocalTx` ו-`LocalRx`.
- `mpsc` ו-`mpmc` מציעים גם `null_block()`, `null_async()`: ערוצי הפצת סגירה, מחזירים `CloseHandle` וקצה קליטה.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` ו-`new::<F, S, R>()`: בניית אנדפוינטים מ-`Flavor` מותאם אישית; `build_sc` מטיל את פרוטוקול ההערתה על שני הצדדים.

פונקציות הבנייה מחזירות כינוי זוג אנדפוינטים: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` ו-`AsyncBlockPair<F>`; ל-`spsc` ו-`mpsc` יש גם `LocalPair<F>` לאותו thread.

`Seg` ב-`mpsc::unbounded_block()`, `mpsc::unbounded_async()` ו-`mpsc::unbounded_local_async()` הוא תור ללא גבול מחולק לפי חוט המייצר: שליחות באותו חוט מייצר הן FIFO קפדניות, אך בין מייצרים שונים אין הבטחת סדר. ההפרדה מבוססת על חוט ועל יחידת קצה, ולכן העברת יחידת `MTx` או `MAsyncTx` לחוט אחר עלולה לגרום להודעות שקדמו באותה יחידה להיתקבל לאחר הודעות שנשלחו מהחוט החדש. כדי לשמור על סדר יחידה אחת גם לאחר העברה בין חוטים, יש לקבע את היחידה בחוט אחד, או לסנכרן ידנית את השליחה.

כאשר דורשים סדר גלובלי, יש להשתמש ב-`mpsc::unbounded_block_fifo()` או `mpsc::unbounded_async_fifo()` (`SegFifo`): שומר על שרשרת תדריגה יחידה, צד הקליטה רואה את כל הודעות המייצרים בסדר השליחה, גם אם היחידות מועברות בין חוטים; המחיר הוא תחרות על שורת מטמון תדריגה אחת לכל יחידת שליחה, והתפוקה יורדת ככל שיש יותר מייצרים. אם התפוקה קריטית והסדר נדרש רק בתוך חוט יחיד, יש להשתמש ב-`Seg` כברירת מחדל.

`Seg` ב-`mpmc::unbounded_block()`, `mpmc::unbounded_async()` מחולק גם כן לפי חוט המייצר: 16 מסלולי `MpmcSeg` נפרדים מטפלים במספר מייצרים וצורכים, והצרכנים סורקים את המסלולים בסיבוב. בתוך חוט מייצר יחיד ה-FIFO נשמר, אך בין מייצרים שונים אין סדר; השפעת העברה בין חוטים זהה ל-`mpsc`. אם נדרש סדר יחידה אחת בין חוטים או סדר תדריגה גלובלי, יש להשתמש ב-`mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), החוזר לשרשרת `tail`/`head` יחידה, במחיר של תחרות כל החוטים על שורת תדריגה אחת.

16 המסלולים ברירת-המחדל של `Seg` מותקנים לפי דרישה ומסלול אחד שומר על 1/2 בלוקי גיבוי; ערוץ פנוי תופס כ-1.2 KB (MPSC) או 0.9 KB (MPMC), ומסלול יחיד `SegFifo` תופס כ-2.0 KB או 1.4 KB (עם תעבורת `u64`). מסלולים שלא בשימוש לא מתקצבים בלוקי הודעות; כל מסלול מייצר מתקצר במעטפת ובלוק ראשון רק בפעולת השליחה הראשונה (בתעבורת `u64`: מעטפת 512 בתים, בלוק 2072 / 1024 בתים). הצרכנים סורקים לפי מפת ה-`used` – מייצר יחיד במסלול גבוה בודק רק מסלול אחד. כשהערוצים רבים וחוקי השליחה מעטים, מעדיפים `Ring` או `SegFifo`.

### קצוות חוסמים

`Tx` ו-`MTx` מספקות `try_send`, `send`, `send_timeout`, `send_batch` ו-`send_batch_vec`; `Rx` ו-`MRx` מספקות `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

לשני הקצוות יש `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` לבדיקת סטטוס, ו-`into_async` להמרה לקצוות אסינכרוניים. `downgrade` של `MTx` או `MRx` יוצר `WeakTx` או `WeakRx`; יחידות חלשות אינן מאריכות את חיי הערוץ.

### קצוות אסינכרוניים

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` מספקות `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, וכן `send_with_timer`, `recv_with_timer`. לאחר הפעלת `rt` נוספות `send_timeout`, `recv_timeout`, `bind_ui_wake` ו-`register_reclaim`. `downgrade` ב-`MAsyncTx` ו-`MAsyncRx` מחזיר `WeakAsyncTx` ו-`WeakAsyncRx`; יד חלשה לא מאריכה את אורך החיים של הערוץ.

`AsyncTx` ו-`AsyncRx` משתמשים ברשומת חריצי המתנה יחידה; `send`, `recv` וגרסאותיהם המתוזמנות לוקחות באופן בלעדי `&mut self`, ולכן באותו קצה יכול להתקיים `future` תלוי אחד בלבד; `MAsyncTx` ו-`MAsyncRx` משתמשים ברשומת מחכים מרובים ועדיין עובדים עם `&self`, ולכן ניתן לחכות במקביל.

`AsyncStream` ו-`AsyncSink` לוקחים בזמן היצירה באופן בלעדי את `AsyncRx` ו-`AsyncTx` בהתאמה (`new(&mut rx)`, `new(&mut tx)`), שומרים את מצב ה-`future` בין גלי שליפה, ומאפשרים ללולאת `select` לשלוף שוב ושוב שליחה וקבלה.

### ערוץ אותו חוט

כאשר שני הקצוות משמשים באותו חוט, הגדרות נוהל העירור הן עלות מיותרת. בונים כמו `spsc::bounded_local_async`, `mpsc::bounded_local_async` מחזירים `LocalTx`, `LocalRx`, ש-`PhantomData<Rc<()>>` בהופך את הקצוות ואת העתידיים שנוצרים ע"י `send` ו-`recv` ל-`!Send`; הקומפילר דוחה העברה בין חוטים, והגרעין מדלג על `sc_fence`, `light_barrier` והגדרות גבול חנייה.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// באותו חוט אפשר לשלוח ולקלוט ללא חסימה; בסיבוב חלופי לעולם לא מתרחשת חנייה.
tx.try_send(1).expect("יש מקום פנוי");
assert_eq!(rx.try_recv().expect("נרשם לרשימה"), 1);

// כאשר התופה מלאה, עתיידת send מרשמת עירור וממתינה לצד השני באותו חוט.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` מציע `try_send`, `send`, `try_send_batch` ובדיקות סטטוס; `LocalRx` מציע `try_recv`, `recv`, `try_recv_batch` ובדיקות סטטוס. `LocalTx` של `mpsc` ניתן ל-`clone` באותו חוט; `spsc` אינו ניתן לשכפול.

קצוות אותו חוט אינם מציעים שליחה וקליטה חוסמת, `into_blocking`, יחידות חלשות, רישום `Select` או `register_reclaim`: ממשקים אלו מעבירים את הגרעין לחוט אחר או יוצרים גבול בין-חוטים, בסתירה להנחת ההיעדרות הגדרות.

### נוהל עירור

לקצות בין-שרדיים יש שני מסלולים לסגירת קצות דקר; בזמן היצירה בוחרים אחד משניים לפי הפלטפורמה והקיבולת (`shared::async_sc` / `shared::async_sc_bounded`; קצות חוסמים וקצות אסינכרוניים עוקבים אחרי אותה כלל, ורק יצירה מעורבת קובעת את הקצה החוסם בצד הלא-סימטרי):

- לא-סימטרי: בנתיב החם המייצר מבצע רק `light_barrier`; ב-Linux שרשום `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (או ב-Windows) מדובר ב-`compiler_fence`, כלומר אפס גדרות חומרה לכל הודעה; צד החניה משלם רענון תהליכי יחיד ברמת התהליך – `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- סימטרי SC: שני הקצוות מבצעים כל אחד `fence(SeqCst)` אחד בין פרסום לבדיקה, כ-7.5 ns לכל הודעה, אך החניה אינה דורשת רענון תהליכי.

הפתרון הלא־סימטרי חוסך שני מחסומים לכל הודעה; עלותו נראית רק בעת חניה ממשית. כשיעור החניה נמוך, הוא מהיר יותר (בתרחיפי תפוקה: −25% עד −44%), אך כשהחניה צפופה, הוא מפסיד בפועל פי 1.5–1.6 (בצורת פינג־פונג עם תכולה 1). לכן ערכי המבר־מחדל לקצוות המוגבלים הם: `cap <= ASYNC_SC_MAX_BOUND` (256) מפעיל SC, `cap > 256` וקצוות ללא גבול מפעילים את הפרוטוקול הלא־סימטרי ברירת־המחדל של הפלטפורמה; `Multiplex` בוחר צד לכל זרם בהתאם לתכולתו. תרחיפי `chan/rt_*_park` כוללים שורות שווי־השוואה עם תורם `_asym`, תרחיפי `chan/rt_*_b100` כוללים שורות שווי־השוואה עם תורם `_sc`, ו־`./tool/benchGuard.js` משתמש ביחס החציון שלהם כדי לשמור על שני קצוות הכלל הזה.

### רימוט

`Select::new(mode)` יוצר סלקטור; `add` מחזיר `Result<usize, SelectError>`, ובמקרה של הצלחה כולל את מספר החריץ; `remove` מבטל רישום, ו-`active_cnt` סופר את הערוצים הרשומים. אותו קצה קבלה תופס לכל היותר חריץ אחד בסלקטור; קצה קבלה בעל מחכה יחיד (SPSC/MPSC) יכול להיות קשור לסלקטור אחד בלבד בכל רגע; הפרת מגבלה מחזירה `SelectError::AlreadySelected`, והקישור הקיים נשמר. קצה קבלה בעל מחכים מרובים (MPMC) יכול להיות משותף לعدة סלקטורים. הסלקטור רשום לכל היותר `sel_state::SLOT_CAP` חריצים; עקיפת הגבול גורמת ל-`add` להחזיר `SelectError::Full`; `add` שנדחה אינו משנה את מפת הביטים של המוכנים, ועלות הרישום אינה תלויה במספר הערוצים שכבר נרשמו.

מתנה חוסמת משתמשת ב-`try_select`, `select`, `select_timeout`; מתנה אסינכרונית משתמשת ב-`select_async`, `select_with_timer`, ו-`select_timeout_async` משחזר את חוג השעות תחת `rt`. `Rr`, `Rand`, `Bias` של `SelectMode` קובעים את סדר הסיבוב כאשר מספר ערוצים מוכנים בו-זמנית.

`SelectToken::slot_idx` קורא את מספר התא, `recv` שולף את ההודעה מהקצה המתאים; כאשר ה-token נהרס ללא צריכה, התא המוקדש שוחרר.

`state` מחזיר את `sel_state::SelState` המשותף לסלקטור ולערוצים; שרד אחר יכול להשתמש בו כדי לתצפת על מצב ההמתנה (`is_waiting_sc`), שכן הסלקטור עצמו אינו חוצה שרדים.

כאשר סוגי כמה קצוות קולטים זהים ניתן להשתמש ב־`TypedSelect`: הוא קובע את סוג הקולט בחתימה, ובזמן ריצה הוא למעשה `Select` שפועל עם `SelectMode::Rr`, והחריצים, מפת הביטים, הסריקה של אותם סוגים ופרוטוקול העורר זהים לחלוטין; פרמטר הסוג אחראי רק לדחות בזמן קומפילציה קולטים מסוגים שונים. הממשק זהה ל־`Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`, ותחת `rt` קיים גם `select_timeout_async`. `TypedToken::slot_idx` מחזיר את החריץ, ו־`recv(&R)` שולף את ההודעה.

הדוגמה הבאה תואמת את `examples/typed_select.rs`:

```rust
//! הדגמה של שימוש ב-`TypedSelect` בעל סוג קבוע על ערוצים מאותו סוג.

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` יוצר מרובה-זרמים הומוגניים; `bounded_tx`, `bounded_tx_with_weight` מחברים קצוות שליחה ומחזירים `MTx`. ריקון חוסם משתמש ב-`try_recv`, `recv`, `recv_timeout`; ריקון אסינכרוני משתמש ב-`recv_async`, `recv_with_timer`, ו-`recv_timeout_async` משחזר את חוג השעות תחת `rt`. כל ערוץ מרוקן בכל מבחן לכל היותר לפי המשקל שלו; `DEFAULT_WEIGHT` הוא 128.

### ערוץ חד-פעמי

`oneshot::channel()` מחזיר `(OneshotTx, OneshotRx)`. אצל השולח ניתן לקרוא ל־`send(self, val)` פעם אחת בלבד; הצד הקולט קורא בחסימה באמצעות `try_recv`, `recv`, `recv_timeout`, או יכול לשמש ישירות כ־`Future` או לקרוא ל־`recv_with_timer` כדי להמתין באופן אסינכרוני; לאחר הפעלת `rt` מסופקים `recv_timeout_async` ו־`bind_ui_wake`.

`OneshotPool::new(cap)` שומר מטמון של עד `cap` גרעינים; `channel()` לוקח ומחזיר לאחר סיום; בקשות נוספות משתמשות תחילה בגרעינים שמטמון.

### הפצת סגירה

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` מחזירים `CloseHandle` וקצה קליטה.

`CloseHandle` ניתן לשכפול; `tx_cnt` מחזיר את מספר הידיות הנותרות, ו-`close` צורך במפורש את הידית הנוכחית; `is_closed` של ידית השליחה מדווח האם כל קצות הקבלה כבר הסתיימו. כאשר הידית האחרונה משתחררת, `recv` בקצה הקבלה מחזיר שגיאת סגירה.

### קבוצות המתנה

`WaitGroup::new`, `with_data`, `with_threshold` יוצרים קבוצת המתנה; `guard` מפיק `WaitGuard`, וכאשר השומר מושמד הספירה פוחתת באחד; `set_threshold` מתאים באופן דינמי את סף העורר; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` משמשים לשאילתה ולהמתנה, ולאחר הפעלת `rt` קיים גם `bind_ui_wake`.

`InlineWaitGroup` מגדיר סף כגנרי קבוע ומציע `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; ניתן להטמעה במבנה.

### מדידת זיכרון

`examples/mem_audit.rs` מוסיף מתקצב ספירה ומדפס עבור כל סוג ערוץ שלושה אירועי התקצוב מדויקים: אחרי בנייה, אחרי שליחת הודעה יחידה, ובלוקי הגיבוי שנותרו אחרי ריקון.

```sh
cargo run -p hio_chan --example mem_audit
```

חלקים מוטמעים נדפסים נפרד ב-`size_of`. תופות בעלי גבול ובלוקי הודעות הם בעיקר זיכרון שבורר; יחידות ומסלולי ההפרדה הם בעיקר זיכרון מוטמע.

### פעולות ושגיאות מאוחדות

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` מאפשרים לקוד גנרי לטפל בקצוות מאותו סוג באופן אחיד.

השגיאות מופרדות לפי פעולה: `TrySendErr` כולל `Full` ו-`Closed`; `SendErr` מציין שכל קצוות הקליטה נסגרו; `SendTimeoutErr` כולל `Timeout` ו-`Closed`; `TryRecvErr` כולל `Empty` ו-`Closed`; `RecvErr` מציין שכל קצוות השליחה נסגרו; `RecvTimeoutErr` כולל `Timeout` ו-`Closed`. בכל שגיאת כישלון שליחה אפשר לשלוף את ההודעה באמצעות `into_inner`.

## פירוט הערכת הביצועים

${ ./bench/detail.md }
