# hio_queue

רכיבי תורים ללא נעילה וזיכרון משותף בין-תהליכים בזמן הרצה של hio. מספק טבעת מוגבלת, מסירה בנפח 1, תור מקוטע ללא גבול, וכן טבעת ו-slab מדורג על מיפוי זיכרון משותף. צד ההעירה מספק דגל תלת-מצבי, התחמקות תלוית טופולוגיה, המתנה לפי כתובת בתוך תהליך, וכן מנועי futex ו-wait-on-address בין-תהליכים.

התורים עצמם משתמשים רק בפעולות אטומיות; עצירה והעירה מתבצעות דרך קריאות מערכת של הפלטפורמה, ומערכות ללא פרימיטיב המתנה לפי כתובת חוזרות לטבלת כדים של משתנים תנאיים בתוך התהליך. טבעות, תורים חד-חריצים ותורים מקוטעים בתוך התהליך כולם מתממשים דרך ממשק `RawQueue`, ולוועד המתנה וההיגיון אין צורך להבחין בין סוגי תורים.

## הערכות ביצועים

${ ./bench.md }

## מאפיינים מרכזיים

- בידוד שורות מטמון: `CachePad` יושב בהתאם לגודל שורת המטמון של הארכיטקטורה היעד (x86_64, aarch64, arm64ec, powerpc64 - 128 בתים); סמני (cursors) המייצר והצרכן נמצאים בשורות שונות, כדי למנוע שיתוף כוזב (false sharing).
- טבעות מוגבלות: מصفוי הטיפות (slots) של `SpscRing`, `MpscRing`, `MpmcRing` מסודרים לפי הקיבולת הלוגית; מספרי הכרטיסים (tickets) מדלגים על המיקומים הלא-מנוצלים בסוף כל סיבוב; המייצר בנתיב המהיר אינו קורא את סמן הצרכן. `SpscRing` ו-`LazySpscRing` תומכים בדחיפה והוצאה בצוותים (batch), `MpscRing` תומך בהוצאה בצוותים; `LazySpscRing` אינו מסיים זיכרון לטיפות לפני הכתיבה הראשונה.
- העברה בטיפה בודדת: `OneSpsc` משתמש בטיפה בודדת ובמיל מצב אטומי, `OneMpsc` ו-`OneMpmc` משתמשים בשיש טיפות ובמספרי כרטיס; הקיבולת הלוגית קבועה ב-1, האחסון מוטמע (inline) ואינו מסיים זיכרון מהגבעה (heap).
- תורים מקוטעים: ל-`SpscSeg`, `MpscSeg` ו-`MpmcSeg` אין גבול עליון לנפח. המסרים מאורגנים בבלוקים, בלוקים שנצרכו נכנסים למאגר שמורות, ובמצב יציב לא מתבצעות קריאות חוזרות למקצה המשאבים.

  כל חריץ בבלוק נושא מצב של `WRITE`, `READ` או `DESTROY`, והקורא האחרון מחזיר את הבלוק כולו למחזור.

  המפיקים משתמשים ב-CAS כדי להקצות לעצמם מספר כרטיס; המפיק שמתקין את החריץ הפנוי האחרון בבלוק מריץ את הבלוק הבא לפני כתיבת הערך, כך שהצרכן אינו עובר על בלוק שכבר הוחזר בעת חיפוש הבלוק הבא.

  הצרכנים של `MpscSeg` קוראים רק חריצים שפורסמו; הצרכנים של `MpmcSeg` מקצים תחילה מספר כרטיס ואז מחכים שהמפיק המתאים יכתוב את הערך.

  ל-MPMC ללא גבול יש גם את `MpmcShardSeg`, המחולק לפי חוטי מפיק: כל נתיב הוא תור מקוטע עצמאי הנושא את פרוטוקול ההחזרה המלא. המפיקים והצרכנים אינם מתחרים עוד על שורת מספרי הכרטיסים, והצרכנים סורקים רק נתיבים ששימשו לפי מפת הביטים `used`.

  נתיבים מותקנים לפי צורך, וכל נתיב ממחה רק מספר קטן של בלוקי שמורות; נתיבים שלא נעשה בהם שימוש אינם מקצים בלוקי מסרים.
- דגל העשרה: `AwakeFlag` שומר על שלוש מצבים: `IDLE`, `NOTIFIED`, `AWAKE`; `mark_notified` מחזיר במיידת כשהיעד כבר ער, אם מצא שההעשרה של אחר עוד בדרך - ממתין לתפיסה להשלים, אם נסגה - תופס מחדש ומפעיל קריאת מערכת; `reset_to_idle` מחזיר את ההעשרה המתחרה עם השינה, כדי למנוע אובדן העשרה.
- שער שינה מאוחד: `SleepGate` אוסף יחד את מצב השער, מילוי שורת מטמון, וצירופי `light_barrier` / `heavy_barrier` - זמינים למבוחר, ליבת זמנית ההפעלה ולמבולבול ה-UI. המצבים: `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: לאחר תפיסה עוצר במצב `PENDING`, רק בהצלחת העשרה עובר ל-`SIGNALED`, כישלון חוזר ל-`ARMED`; לכן הצד שרואה תפיסה בדרך ממתין שהיא תושלם, ולא טוען שההעשרה שלא הועברה היא כבר הודעה. `AwakeFlag` מסיר את הביט של `NOTIFIED` כשההעשרה נכשלת, כך שניסיון חוזר לא ייחסם על ידי סימון קודם משלו.
- מסירה חד-פעמית: `oneshot` משתמש בפעולה יחידה של `fetch_or` לפרסום ערך והערה; צד המקבל מוציא אותו בקריאה יחידה. ה-waker האסינכרוני מאוחסן inline, פולינג חוזר אינו משכיל אותו שוב, ותומך בפולינג אסינכרוני, קבלה לא-חסומה, ביטול בצד המקבל וסגירה מבוססת drop.
- איטי והשעה: `Backoff` ו-`BackoffCfg` מתקדמים לפי סדרי תקציב של סיבוב (spin) ו-yield; הערכים כברירת-מחדל נבחרים לפי הארכיטקטורה ומספר עורכי ה-CPU הזמינים; `set_cfg` מאפשר לחפות על הגדרה גלובלית. מודול `park` מספק בתוך התהליך: `wait`, `wait_timeout`, `wake_one`, `wake_all`, וכן `Doorbell` עם מחסום לא-סימטרי מצורף.
- ממשק תור גלוי: `RawQueue` מאחד דחיפה, הוצאה, ואילתת אורך וקיבולת; `RawSelectQueue` משתמש ב-`try_select` לקיחת טוקן, `read_token` להזזת אלמנט; יישום MPMC תופס טיפה בשלב select.
- טביעת האצבע של פריסת כותרת הזיכרון השותף מחושבת על-ידי FNV-1a מקומי; טבעות וסלב שותפים אינם משתמשים בספריית השה; `ihash` משמש רק למסך טבלת המתנה של סינמטולוגים בשמות ב-Windows.
- המתנה בין-תהליכים: `OsSharedPark` מיישם את `SharedPark` של [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs). ב-macOS משתמשים ב-`os_sync_wait_on_address`, וב-Linux ב-`FUTEX_WAIT_BITSET` עם מועד פקיעה של שעון מונוטוני. `ShmParkTable` ו-`ShmParkCtx` מציבים את טבלת ספירת ההמתנות במיפוי משותף ומחשבים הסתות לפי כתובת הבסיס של המיפוי.
- טבעות וסלב בזיכרון שותף: `ShmSpscRing` ו-`ShmMpscRing` מציינים סומות פנימיות כהזזה במילים יחסית לכתובת-הבסיס של המיפוי; ניתן לצרף לתהליכים שונים בעגמ"מ שונים; `ShmPagedSlab` מספק קריאת תמונה (snapshot) באמצעות עמודות קבועים, תרשים בטים ו-seqlock דורי.

## שער אפיונים (feature gates)

- `default`: מפעיל בו-זמנית את `std` ואת `shm`.
- `std`: מפעיל גם את `hio_trait/std`, `thiserror?/std`, `libc` ו-`ihash` (מטרות Windows בלבד). נוספו המתנה לפי כתובת בתוך תהליך ופעמון (`park`, `Doorbell`, `OsSharedPark`), מסירה חד-פעמית של `oneshot`, המרת `ShmError` ל-`std::io::Error`, והגדרת התחמקות מבוססת סריקת מספר ליבות; טבלת המתנה של סימפורים מנומקים ב-Windows משתמשת ב-`ihash`.
- `shm`: מוסיף את `thiserror`. נוספו `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` וכן `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: מפעיל גם את `std`. נוספו סופרי התחמקות וקריאה inflight מקומיים לחוט (`spin_stat::Stats`, `take` ו-`record_*`), המאפשרים לכלי מדידה לייחס המתנות לחוטים; סופרי הווידאו נמצאים ב-`hio_chan::spin_stat`. כבוי ברירת מחדל; לאחר הפעלה נוספות כמה הוראות בכל שלב התחמקות.

כישבת `std` (`--no-default-features`) כל החבילה מתורגמת עם `#![no_std]` + `alloc`: טבעות בתוך תהליך, תורים חד-חריצים, תורים מקוטעים, `Backoff`, `AwakeFlag` ו-`ShmParkTable`/`ShmParkCtx` עדיין זמינים. שלב ויתור ההמתנה בהתחמקות מופשט ל-`core::hint::spin_loop()`, והמחסום משתמש ב-`fence` חומרה בלבד; `park`, `Doorbell`, `OsSharedPark` והמרת `std::io::Error` מוסרים. כישבת `shm` מוסרת גם את טבעות הזיכרון המשותף, slab הזיכרון המשותף, `ShmError` והתלות ב-`thiserror`; עץ התלות כבר אינו כולל `std`, `libc` או `windows-sys`.

## פריסת קבצים

רק מימושים המופנים מבחוץ לפי נתיב שומרים על `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); שאר המודולים פרטיים, והפריטים הציבוריים מיוצאים משטח משורש ה-crate.

- `src/lib.rs`: הצהרת מודולים, גייטינג אפיונים וייצואים גלויים.
- `src/raw.rs`: טריטים `RawQueue` ו-`RawSelectQueue`.
- `src/pad.rs`: מעטפת יישור שורת מטמון `CachePad`.
- `src/lap.rs`: פעולות מספרי כרטיס ומיפוי טיפות לטבעות מוגבלות.
- `src/heap.rs`: הצמצמת batch של מחזור זיכרון ב-glibc, כדי להימנע מ-`malloc_trim` בכל שחרור.
- `src/shm_util.rs`: עזרים להתאמת alignment, חישוב layout ובדיקת גבולות של אזור משותף.
- `src/spsc_ring.rs`: טבעות SPSC מוגבלות וצורה של ייחור עצל.
- `src/mpsc_ring.rs`: טבעות MPSC מוגבלות.
- `src/mpmc_ring.rs`: טבעות MPMC מוגבלות.
- `src/turn_ring.rs`: טבעת מספרי כרטיסים משותפת ל-`MpscRing` ו-`MpmcRing`; סוג פנימי, לא מיוצא החוצה.
- `src/seg_spare.rs`: מאגר בלוקי שמורות `SparePool` ופרוטוקול בלוקים `SpareBlock` של תורים מקוטעים; סוגים פנימיים.
- `src/one.rs`: תורים SPSC, MPSC, MPMC בקיבולת 1.
- `src/seg_spsc.rs`: תורי חלקים SPSC ללא גבול.
- `src/seg_mpsc.rs`: תורי חלקים MPSC ללא גבול, שרשרת כרטיסים בודדת, FIFO גלובלי בין מייצרים.
- `src/seg_shard.rs`: מנגנון נתיבים משותף לתורי MPSC ו-MPMC מחולקים: cache של נתיבי חוטים, טבלת התקנה עצלנית, תחרות על ההתקנה הראשונה, החזרת בלוקי שמורות, סריקת מפה ופירוק (תכונת `std`).
- `src/seg_mpsc_shard.rs`: וריאנט MPSC ללא גבול המחולק לפי חוטי מפיק; כל נתיב מכיל `MpscSeg` עצמאי, FIFO בתוך חוט אחד, ללא סדר בין חוטים (תכונת `std`).
- `src/seg_mpmc.rs`: תורי חלקים MPMC ללא גבול, שרשרת כרטיסים בודדת, FIFO גלובלי בין מייצרים.
- `src/seg_mpmc_shard.rs`: וריאנט MPMC ללא גבול המחולק לפי חוטי מפיק; כל נתיב מכיל `MpmcSeg` עצמאי, צרכנים סורקים את כל הנתיבים; FIFO בתוך חוט אחד, ללא סדר בין חוטים (תכונת `std`).
- `src/awake.rs`: דגל העשרה במצב משולש.
- `src/sleep_gate.rs`: שער שינה `SleepGate`, כולל מצב תפיסה בדרך `PENDING`.
- `src/oneshot.rs`: העברה חד-פעמית של ערך בודד `OneshotTx`, `OneshotRx` ו-`oneshot` (`std` feature).
- `src/backoff.rs`: איטי של סיבוב (spin) ו-yield.
- `src/park.rs`: המתנה לכתובת, העשרה ומבשר בתוך תהליך (`std` feature).
- `src/barrier.rs`: מחסומי זיכרון לגבולות הערה, מחולקים לארבע קבוצות.
  - זיווג לא־סימטרי: `light_barrier`, `heavy_barrier`, `light_barrier_free`. כאשר Linux רושמת membarier מזורז, מסלול החום אינו משתמש במחסומי חומרה כלל; Windows משתמשת ב־`compiler_fence` ובמסלול הקר `FlushProcessWriteBuffers`; `light_barrier_free` מדווחת אם המחסום החצי־קל המקומי אינו דורש מחסום חומרה, כדי שהקורא יוכל לבחור בין שני הפרוטוקולים.
  - SC סימטרי: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - עזרי בדיקה לאחר RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - מחסום חניה: `park_fence`.
- `src/park_shared.rs`: דרייב `SharedPark` בין תהליכים (`std` feature) וטבלת המתנה שותפת ללא `std`.
- `src/shm_ring.rs`: טבעות SPSC ו-MPSC בזיכרון שותף (`shm` feature).
- `src/shm_slab.rs`: סלב מדורג בזיכרון שותף (`shm` feature).
- `src/spin_stat.rs`: נסיגה מקומית לשרת וסופר קריאות של פעולות מתבצעות (תכונת `spin-stats`).
- `src/error.rs`: `ShmError` (`shm` feature).

## שימוש וממשקים

טבעות, תורים חד־חריגיים ותורים מקוטעים בתוך התהליך מיישמים כולם את `hio_queue::RawQueue`. שיטות הקצה להוספה ולהסרה הן כולן `unsafe`: על הקורא להבטיח שלכל תור יש רק את מספר היצרנים והצרכנים המותר — SPSC יצרן אחד וצרכן אחד, MPSC יצרנים רבים וצרכן אחד, MPMC מספר שרירותי. `len`, `cap`, `is_empty` ו־`is_full` הן נקודות צפייה לקריאה בלבד וניתן לשתף אותן בבטחה. התוויות `MultiProducer` ו־`MultiConsumer` מציינות שהתור מאפשר יצרנים או צרכנים רבים; ערוצים ברמה גבוהה משתמשים בכך כדי להגביל שיבוט של ידיות קצה. `LazySpscRing` מיישמת רק את `RawQueue`; שאר הטבעות המוגבלות, התורים חד־חריגיים והתורים המקוטעים מיישמים גם את `RawSelectQueue`, כדי לאפשר למבחר לבצע קבלת נתונים בשני שלבים.

### טבעות מוגבלות

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: בדוגמה זו יש יצרן וצרכן יחידים בלבד.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

הגרסה המלאה והפעילה מופיעה ב־`examples/queue_basic.rs` (מדגימה גם העברה חד־חריגית וגם תורים מקוטעים).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` - יצירת תור בקיבולת לוגית של `cap`.

`SpscRing` ו־`LazySpscRing` מספקות `unsafe push_batch` ו־`unsafe pop_batch`; `MpscRing` מספקת `unsafe pop_batch` (על הקורא להיות הצרכן היחיד). `unsafe pop_batch_mapped` ב־SPSC ממשיכה לקדם את נקודת הצפייה של הצרכן גם אם סגירת המיפוי זורקת panic; החריגים שכבר נלקחו לא ייקראו שוב. סגירת המיפוי אינה רשאית לקרוא שוב לאותה טבעת. `LazySpscRing` אינה מקצה מערך חריגים לפני הכתיבה הראשונה, ו־`is_allocated` מדווחת על המצב הזה.

`MpscRing` ו־`MpmcRing` משתמשות בטבעת מספרי טיקט פנימית `TurnRing` כדי לאתר חריגים לפי המספר. הן משתמשות בחותמת `Release` כדי לפרסם אלמנטים, עם מחסומים לא־סימטריים (מחסום קל בצד היצרן ומחסום כבד בצד הצרכן החונה), המתאימים לבדיקת תור ריק של המבחר; צד הצריכה של `MpscRing` כותב רק למעטפת המטמון שלו ואינו מבצע CAS.

### העברת טיפה בודדת ותורי חלקים

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: בדוגמה זו יש יצרן וצרכן יחידים בלבד.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` - אינם מקבלים קיבולת; הקיבולת הלוגית קבועה ב-1, מצב וטיפה מוטמעים במבנה.

`SpscSeg::new()`, `MpscSeg::new()` ו־`MpmcSeg::new()` יוצרות תורים בלתי מוגבלים. `push` אינה מחזירה שגיאה אך היא `unsafe`; על הקורא להיות היצרן היחיד. `try_pop` דורשת אף היא צרכן יחיד. `trim_spare` משחררת בלוקים ממאגר העודף ומחזירה את מספרם.

### העשרה, איטי והשעה

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// צד השולח: מחזיר true כשהיעד כבר ער, ללא קריאת מערכת; אם העשרה בדרך טרם הושלמה - מפעיל בעצמו קריאת מערכת
let already_awake = flag.mark_notified();
// לולאת היעד: מפרסם IDLE, מחזיר האם קיימת העשרה מתחרה
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

הגרסה המלאה והפעילה מופיעה ב־`examples/wake_backoff.rs`.

`new` של `AwakeFlag` מחזיר מצב `AWAKE`; `set_awake` מנקה הודעות ממתינות, `reset_to_idle` מפרסם `IDLE` לפני שינה. `mark_notified` רושם את ההעשרה ומדווח האם נדרשת קריאת מערכת כעת: כשהיעד ער - מחזיר true; רק ביט `NOTIFIED` משמעו שקריאה של שולח אחר עוד בדרך - קודם spin גבולי עם yield עד שתסתיים; אם היעד עבר ל-`AWAKE` - נחשב שהועבר, אם התפיסה נסגה - תופס מחדש ומחזיר false, הקורא מפעיל קריאת מערכת.

`BackoffCfg::new(spin_limit, yield_limit)` מגדיר תקציב; `Backoff::new` משתמש בהגדרה הגלובלית הנוכחית, `with_cfg` משתמש בהגדרה מפורשת, `with_profile` מקבל עומק סיבוב ו-yield שמורגשים מ-`HardwareProfile`, `for_selector_wait` מיועד להמתנה בלוקית של המבוחר. `spin`, `snooze`, `yield_now` מזיזים את הרצף, `is_done` מדווח על אי-ספיקת תקציב, `reset` מחדש. `set_cfg` מחפות על הגדרה ברמת התהליך, `active_cfg` מחזיר את ההגדרה הפעילה.

`wait`, `wait_timeout`, `wake_one`, `wake_all` במודול `hio_queue::park` פועלים על `AtomicU32`. `Doorbell` מספק `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` ו-`park_until`.

### ממשק תור גלוי

`RawQueue` מגדיר `Item` ו-`IS_BOUNDED`, ומספק את המתודים הבאים:

- `unsafe try_push_ptr`: מזיז אלמנט מסימן (pointer); בהצלחה, הרשות עוברת אל התור.
- `unsafe try_push` ו־`unsafe try_push_one`: מוסיפות ערך לפי ערך; במקרה של כישלון מחזירות את הערך המקורי. על הקורא להיות יצרן מורשה של התור. `try_push_one` בודקת פעם אחת בלבד: אם הטבעת מלאה — כישלון מיידי, ללא הרצה של ספיני תקופת הסלחנות עבור שולח חסום; מיועדת לשליחה אסינכרונית ול־`try_send` המנהלים בעצמם את תקציב הניסיונות החוזרים.
- `unsafe try_pop` ו־`unsafe try_pop_final`: מסירות אלמנט. על הקורא להיות צרכן מורשה של התור; הגרסה השנייה מיועדת לבדיקה חוזרת במסלולי המתנה והבחירה.
- `len`, `cap`, `is_empty`, `is_full`: שאילתת אורך וקיבולת; `cap` של תור ללא גבול מחזירה `None`.

`RawSelectQueue` מוסיף `Token` ו-`CLAIM_ON_SELECT`, ומספק:

- `unsafe try_select`: מנסה לבחור את האלמנט הקריא הבא ולהחזיר טוקן; כאשר `CLAIM_ON_SELECT` הוא true — תופסת גם את החריג.
- `unsafe read_token`: מוציא אלמנט לפי הטוקן.
- `unsafe drop_token`: זורק טוקן תופס-טיפה שלא נקרא; נדרש כש-`CLAIM_ON_SELECT` true.

`CLAIM_ON_SELECT` הוא true עבור `MpmcRing`, `OneMpmc`, `MpmcSeg` ו־`MpmcShardSeg`; בשאר היישומים הוא false.

`CachePad<T>` מיישרת את הערך לפי קו מטמון; `CachePad::new` יוצרת אותו; השדה הציבורי נושא ישירות את הערך הפנימי.

### המתנה בין תהליכים

`OsSharedPark` מיישמת את `wait_u32`, `wake_one` ו־`wake_all` של `hio_trait::SharedPark`. macOS מנתחת את `os_sync_wait_on_address` באמצעות `dlsym`; Linux משתמשת ב־`FUTEX_WAIT_BITSET` ובמועד פג תוקף של שעון מונוטוני; Miri משתמשת בטבלה בתוך התהליך. במערכות אחרות מוחזר `Unsupported`. הטבלה בתוך התהליך מחלקת את הכיובצים לפי האש של הכתובת; `wake_one` מעוררת את כל הכיובץ, והמתמנים האחרים בכיובץ בודקים שוב את הערכים שלהם וחוזרים לחניה. כתובות המתנגשות אינן מאבדות את העוררות.

`ShmParkTable<BUCKET>` היא טבלת ספירת המתנה הממוקמת בראש האזור המשותף. היא כוללת `magic`, `region_hash` ו־`wait_cnt_li`; `init_in_place(region_hash)` משלימה את ההתחלה. במילה של כל כיובץ, 16 הביטים העליונים נושאים את עידן הסבב ו־16 הביטים התחתונים נושאים את ספירת ההמתנה בעידן הנוכחי. בהמתנה בין־תהליכית ב־Windows, 16 סימנים מנומשים מסתובבים לפי `epoch & 15`; כתובות שונות באותו כיובץ אינן גונבות זו את העוררות של זו.

`ShmParkCtx::new(table, base_addr)` קושרת את טבלת ההמתנה לכתובת הבסיס הממופה של התהליך הנוכחי; `rel_offset` ממירה את הכתובת האטומית להיסט בתוך המפה. ב־Windows, ההקשר הזה מחזיק בידיות של סימנים מנומשים שנפתחו להמתנה בין־תהליכית; בעת השחרור של ההקשר נסגרות כולן באמצעות `CloseHandle`. אין עוד מטמון קבוע ברמת התהליך.

### טבעות זיכרון שותף ופריסת עמודות

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

הגרסה המלאה והפעילה מופיעה ב־`examples/shm_ring.rs`.

בסיס אזור השיתוף של `ShmSpscRing` ו־`ShmMpscRing` מיושר לפחות ל־128 בתים, ו־`ShmRingHdr`, `ShmProducerLine` ו־`ShmConsumerLine` ממוקמים בהיסטים 0, 128 ו־256 בהתאמה. סוג האיבר בשתי הטבעות דורש `Copy`; `ShmPagedSlab` דורש `ShmPlain` — סוג `Copy` ללא padding, ללא מצביעים, שבו כל תבנית ביטים היא תקינה, וסקאלרים ומסות כבר מושגו. `usize` ו־`isize` נעשה בהם שימוש ברוחב מילה זהה משני הצדדים, ובשיתוף בין־ארכיטקטורות יש לעבור לסוגים ברוחב קבוע.

structs מותאמים אישית עם `#[repr(C)]` יכולים ליישם את ה־trait בעצמם כאשר לשדות אין padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: השדות ארוזים צמוד, ללא padding, וכל תבניות הביטים של מספרים שלמים הן תקינות.
unsafe impl ShmPlain for Row {}
```

בנייה והצמדה:

- `required_byte_len(cap)` מחזיר את מספר הבתים המדויק.
- `init_in_slice` מאזם בתוך פרוסה (slice) נכתב.
- `unsafe init_raw` מאזם על סימן מיפוי גלוי.
- `unsafe attach_raw` ו-`unsafe attach_shm` מצמידים למיפוי שכבר אוזם; `attach_shm` מקבל `hio_trait::ShmRegion`.

`ShmSpscRing` מספק `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` מספק `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

טבעת SPSC מבודדת את מצב המייצר והצרכן, מתאימה לכל תהליך עבודה (PID) עם טבעת בודדת. טבעת MPSC מניחה אמון בין המייצרים: אם מייצר מתרסק לאחר תפיסת `tail` ולפני פרסום `slot.turn`, הצרכן יעצור בטיפה הלא-השלמה.

`ShmPagedSlab<T: ShmPlain>` מַבְצֵעַ הקצאת תאים באזור ייפוי־מראש קבוע, ומספק: `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` ו־`for_each_live`.

כשה־closure של `update` נכשל ב־panic, התא חוזר למצב ה־`TAG_LIVE` שלפני ה־update; ה־payload לא שונתה וה־handle הישנה נשארת תקינה. תא שהוקצה מתקן את סיב־ה־bitmap שה־`free` המאוחר ניקה בטעות.

קריסה של הצד־הכותב באמצע `alloc` או `update` תשאיר את התא במצב כתיבה לצמיתות: `free`, `update` ו־`try_read_snapshot` ייכשלו כלפיו ללא יוצא מן הכלל, והתא לא יוקצה שוב. גבולות הקריסה בצד הטבעה מתועדים בתיעוד המודול של `src/shm_ring.rs`; בצד ה־slab, התיאור מופיע בפסקה זו.

מצב התא מסומן ב־`TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` ו־`TAG_RETIRED`; עם הגיע הדור ל־`SHM_GEN_MAX` הוא מפויס לצמיתות. `ShmHandle` מארז את מספר הדף, מספר התא והדור, ומספק `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` ו־`from_u64`.

`ShmError` כולל את: `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` ו־`SlabFull`. `ShmSlabHdr` הוא סטרקט ראש ה־slab המיוצא; סטרקט התא אינו מיוצא החוצה.

## פרטי הערכות ביצועים

${ ./bench/detail.md }
