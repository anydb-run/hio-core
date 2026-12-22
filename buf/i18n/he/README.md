# hio_buf

שכבת תשתית הביפרים של hio, המספקת למחזור אירועים ליחיד אחסון משוחזג, תצוגות צפופות, בעלות מקומית לא־אטומית, בריכת בלוקים משוחזגה לעמודות, ומכפילי קריאה־כתיבה ללא אריזה.

קריאות וקתיבות מבוססות השלמה: בזמן שהגרעין מחזיק בביפר, במרחב המשתמש אין להשאיר מרות בלעדיות; עם החזרה יש להחזיר את הביפר כמות שהוא. `hio_buf` מקודד אילוצים אלה בסוגים: כתובות יציבות לאורך אורך־החיים, הבעלות מועברת כולה ונבנית מחדש, וכישלון או ביטול אינם מזהמים הקצאות.

## הערכת ביצועים

${ ./bench.md }

## מאפיינים מרכזיים

- העברה ללא אלביות: הטוקן מחזיק את הבעלות המלאה, ואין רפרנציות תלואות בזמן שימוש הגרעין.
- יציבות כתובות: תכולה מוטמעת מועלה לבלוק משותף לפני המסירה לגרעין, והסרת הטוקן אינה מבטלת את המצביין.
- תצוגה צפופה: הסטות נשמרות ב־`u32`, ופירוק חוזר אינו מבצע הקצאה נוספת.
- מונה לא־אטומי: בליבה בודדת, מספר הבעלים נשמר במספר שלם רגיל, לחיסכון בפקודות אטומיות.
- בעל־זכות מרובה צפוף: `LocalBufMut` משתמש ב־`Backing` מתוגג כדי לחבוט את "ההקצאה הגסה" ואת "הכותרת המשותפת" לתוך 32 בתים; אסיפת קדמת אינה דורשת עוד שדה כתובת־בסיס נפרד.
- הקפאה בהקצאה יחידה: `LocalBufMut::with_shared_cap` מקצה כותרת ותכולה בכדי אחד; `freeze` המאוחר עובר רק בכותרת הקיימת, ומבטל הקצאה שנייה.
- סטטיסטיקת בלוקים פעילים: `BufPool::total_live_block_cnt` מסכם את מספר הבלוקים בשימוש בחמישה מחלקי גודל.
- ריכוזית ללא העתקה: הקפיאה מעבירה בעלות בלבד; הבלוק מוחזר בעת השמדת התצוגה האחרונה; הכותרת נשמרת במטמון הבריכה לשימוש חוזר; הקפיאה במצב יציב אינה מבצעת הקצאה.
- ידית ריכוזית דחוסה: `PooledBuf` ו-`ManagedBuf` בגודל קבוע של 24 בתים; האורך, המדרג וסימן התא נדחסים ל-`u32` אחד.
- אסיפה של דפים פנויים: ההחלטה בין ביטול מיפוי לשטף דפים מתמידים נעשית בהתאם לרמת־שיא פעילה.
- אחידות גודל עמודה: `page_byte` קוראת את עמודת הבסיס של התהליך, `io_align` נוטל את הגדול מבין עמודת הבסיס ו־`ALIGN_4K`, `page_round_up` / `page_round_down` משרתים מיפוי בלוקי עמודה וטווחי אסיפה; עמודות 16 KiB של Apple Silicon לא יטופלו כ־4 KiB.
- כשל אינו מאבד מטמון: הקומבינטור מחזיר את השגיאה יחד עם המטמון.
- ברירת־המחדל `no_std` + `alloc`: מתורגם גם ליעדים ללא מערכת הפעלה; `std` מוסיף רק המרות שגיאה מספרייה התקנית.

## פריסת הקבצים

- `src/lib.rs`: ייצוא מודולים; כל הסוגים הציבוריים נייבאים משורש ה־crate.
- `src/error.rs`: `BufError` והמרה ל־`io::Error`.
- `src/sys.rs`: שיטות מערכת פרטיות וזיכרון־מטמון גודל עמודה, רמזי עמודות ענק, מיפוי ושחרור בלוקי עמודה, וזריקת עמודות תושבות.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` ו־`AlignedBuf`.
- `src/slice.rs`: `Slice` ותכונות הרחבת פירוק משני צידי קריאה וכתיבה — `IoBufExt` ו־`IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` והטוקנים `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` וְ`CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` ו־`ManagedBuf`, לשימוש חוזר בביפרי קליטה מנוהלים בגבולות רשת; `new` פותר את `buf_len` למחלקת גודל בבנייה ומטמון אותה; `acquire` שואב בלוק במדרגה זו ישירות; חריגה מעבר למדרגה המקסימלית מדווחת "לא נתמך".
- `src/comb.rs`: ארבע תכונות קומבינטור, וכן `copy_managed` ו־`copy_managed_pooled`.
- `examples/buf_basic.rs`: הדגמה מלאה בר־ריצה.

## שימוש וממשות

```rust
//! סקירה של גרעין `hio_buf`: אחסון משוחזג עם תצוגות צפופות, בעלות מקומית לא־אטומית,
//! בריכת בלוקים משוחזגה לעמודות, ומכפיל זרמים בסגנון הלוואה,
//! הכול מונע על־ידי מהנהג קובץ־אחיד פשוט מעל העברות מדומות חתוכות לשברים.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// לנהל את `fut` להשלמה בשלוב הנוכחי.
///
/// כל העברה מדומה להלן מסתיימת ללא המתנה לריתום; לולאת עסקים מספיקה.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// מקור שברים: `read` בודד מגיש לכל המון `frag` בתים.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    // SAFETY: ההעתקה למטה מאתחת בדיוק את `0..take`, ו-`set_len` מפרסם את אותו טווח.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // בטיחות: מ־`pos` בתוך התכולה יש `take` בתים לקריאה,
    // הביפר היעד מחזיק `buf_cap()` בתים לכתיבה.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // בטיחות: ההעתקה שלמעלה אימתה בדיוק את `take` הבתים הראשונים.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// יעד שברים: `write` בודד מקבל לכל המון `frag` בתים.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // בטיחות: לאחר פיצול, כל ביפר בבעלות מקומית תואם לרשומה תקפה,
      // `take` עדיין נופל בתוך טווח הקריאה.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // בטיחות: `raw` הוא הטוקן היחיד שלא שוחזר בשיאה זו.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// מקור מנוהל: `fill_buf` מלווה חלון של לכל המון `frag` בתים.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // אחסון משוחזג ותצוגות צפופות. `slice_mut` פותח חלון כתיבה,
  // `read_exact` ממלא אותו, `into_inner` מחזיר את הבעל; ואז `slice`
  // קורא את הקידומת המאוונסת בללא הקצאה שנייה.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // שני ביפרים בבעלות מקומית נמזגים לווקטור פיזור־איסוף בודד לשיאה אחת.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, cnt, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(cnt, 12);
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // בעלות מקומית. קידומת מקופאת וזנב מקופה חולקים את אותה הקצאה,
  // פרוסה אינה מייצרת העתקה; הבלוק נאסף כשהופך לבעל יחיד.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // בריכת בלוקי עמודה. לוקח בלוק במדרגה מתאימה הקטנה ביותר, ממלא בקריאות שבריות ומקפיא ללא העתקה;
  // כשצופה המקופה נזרק, הבלוק מוחזר; אזורים ריקים של בלוקי עמודה מבוטלים במיפוי בפריצה הבאה.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // מכפיל בסגנון הלוואה. `read_exact` ממלא את מקור השברים, `write_all` מרוקן את יעד השברים,
  // `copy_managed_pooled` מנהיג את חלון הקורא המנוהל דרך בלוק הבריכה האותו.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

להדגמה מלאה וריצויה, עיין ב-[examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## ממשות

### אחסון מיושר

הכתובת הראשונה של `AlignedBuf` מיושרת לפי `ALIGN_4K` (4096 בתים); המבנה תופס 24 בתים ומשמש קריאה וקטיבה ישירות; הוא שולט בבלוק ההקצאה כולו, ניתן לעברת בין תהליים, אך אינו שותף בתים לכתיבה.

- `try_with_cap` / `with_cap`: הקצאת `cap` בתים באורך נראה אפס; כשהמבנה אינו יכול להציג את הערך — הראשון משיב `BufError::CapOverflow`, והשני גורם לפאניקה.
- `with_zeroed`: הקצאת `cap` בתים עם איפוס, האורך הנראה שווה לנפח.
- `from_slice`: הקצאה והעתקת `src`, האורך הנראה שווה לאורך הפרוסה.
- `cap` / `len` / `is_empty`: נפח, אורך נראה ובדיקת ריק.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: כתובת הבית הראשון והמקדים הנראה.
- `clear` / `truncate` / `set_len`: הסתרת כל הבתים, קיצור, התאמת האורך הנראה; `set_len` היא `unsafe`, ונקרא חייב להבטיח שהאורך החדש אינו עולה על הקיבולת.

ערך ריק משתמש במצביין תלוי עם כתובת `ALIGN_4K`; פרוסה באורך אפס עדיין חוקית; `Deref`, `AsRef` ו־`AsMut` מצביעים למקדים הנראה. טוקן `IoBuf` הוא כתובת, נפח ואורך; `IoBufMut` מוסר נוסף את כל הנפח לגרעין.

### תצוגה צפופה

`Slice<B>` שומר `start..end` מעל הביפר הבסיסי; שני הזווחות ארוזים ב־`u32`; `Slice<Vec<u8>>` הוא בדיוק 32 בתים ביעד 64־ביתי, 20 בתים ביעד 32־ביתי; חיתוך חוזר אינו מקצה.

- `Slice::new` / `new_mut`: בדיקת טווח לפי מקדים מאופס ולפי נפח כתיבה בהתאמה; חריגה מחזירה `BufError::SliceOutOfBound`, והסטת סוף שלא נכנסת ל־`u32` מחזירה `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: החזרה או שאלת הבעלים; שניים האחרונים יוצאים מחוץ לתצוגה.
- `start` / `end` / `range`: הסטות מוחלטות של התצוגה בתוך המטמון הבסיסי.
- `flatten`: משלב שתי שכבות תצוגה לשכבה אחת; הזווחות יחסיים לביפר החיצוני ביותר.
- `IoBufExt::try_slice` / `slice`: חיתוך תצוגה לכל מטמון קריאה־בלבד; `slice` גורם לפאניקה בחריגה.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: חיתוך תצוגה לכתיבה לכל מטמון כתיבה.

`Slice` ממישא `IoBuf`, `IoBufMut` ו־`SetLen`: בפירוק, הכתובת הבסיסית מקדימה לנקודת ההתחלה הנראית; הטוקן מחזיק את כל ההקצאה; באיפוס — בנייה מחדש של אותה תצוגה לפי הטוקן.

### וקטור דו־סגמנטי

`IoPair<A, B>` הוא צמוד של שני מטמונים, השדות פומביים, והגשה נעשית בחייל קריאה אחד.

- `new` / `into_inner`: עטיפה והחזרה של שני הבעלים.
- `IoVecBuf`: `vec_len` תמיד 2, `total_len` הוא סכום שתי האורכים המאופסים, ו־`into_raw_vec` כותב לכל היותר שני פריטים.
- `IoVecBufMut`: `total_cap` הוא סכום שני הנפחים, `into_raw_mut_vec` כותב לכל היותר שני פריטים לכתיבה, ו־`set_vec_len` ממלא תחילה את הסגמנט הראשון ואז מקצה את השני.

לאחר פירוק המטמון הראשון, השומר מחזיק את הטוקן; אם הפירוק השני גורם לפאניקה, השומר משחזר את הראשון — ללא דליפה וללא שחרור כפול.

### בעלות מקומית

`LocalBuf` ו־`LocalBufMut` שייכים לליבה בודדת בלבד; מספר הפניות שמור ב־`Cell<u32>`, והסוג מסומן כלא־`Send` ולא־`Sync`.

ל-`LocalBuf` יש שלוש דרכי אחסון: מטען שאינו עולה על `INLINE_CAP` (23 בתים) נשמר בתוך הערך; מטען סטטי שואל `&'static [u8]`; מטענים גדולים יותר מוכנסים לבלוק משותף. לבלוק המשותף שני סוגי כותרת: בלוק רגיל מציב `RcShared` בגודל 16 בתים ואת המטען באותה הקצאה, וכותרת מנותקת `DetachedShared` מוקצית בנפרד ומצביעה על בלוק גולמי בגודל מדויק. רק `LocalBuf` מממש `Clone`: מטען inline מועתק בייט-בייט, מטען סטטי משותף, והבלוק המשותף מגדיל את מונה האזכורים באחד.

`LocalBuf` מממש `Deref<Target = [u8]>` ו-`AsRef<[u8]>`, ו-`LocalBufMut` מוסיף `DerefMut` ו-`AsMut<[u8]>`.

- `INLINE_CAP`: תקרת מטען inline, קבוע 23.
- `new` / `from_static`: ערך ריק אינו מבצע הקצאה, ותכולה סטטית אינה נעשתה.
- `copy_from_slice`: העתקת הפלוד לערך מוטמע או לבלוק משותף רגיל.
- `from_vec`: פלודים עד `INLINE_CAP` מועתקים במוטמעת; פלודים גדולים יותר נוטלים ישירות את הזיכרון החיבתי של ה־`Vec` בלי העתקה ובלי שינוי גודל; וקטור ריק נטפל כהעתקה רגילה ונמחק.
- `len` / `is_empty` / `as_slice`: בתים נראים.
- `slice`: תכולה מוטמעת נעשתה לערך מוטמע חדש; תכולה סטטית ובלוק משותף נשתפים ללא העתקה; בבלוק משותף — קודם העלאה ב־1 ואז הזזת המצביין קדימה.
- `split_to` / `split_off`: פיצול הבתים הנראים לשניים בנקודה הנתונה; בבלוק משותף — רק חיזוק פנייה והזזת מצביין, ובתכולה מוטמעת — העתקה במיקום.
- `try_into_mut`: מצליחה רק כאשר הפלוד הוא בלוק משותף רגיל או בלוק כותרת מנותקת וגם `ref_cnt == 1`; פלוד מוטמע, סטטי, בעל בעלים נוספים, ובלוקים מאגור – חוזרים ללא שינוי. בלוק כותרת מנותקת נותק גם כותרתו וחוזר לבלוק חיבתי כתיבה ללא כותרת, בהתבסס על הכתובת הבסיסית והקיבולת המקוריות. בהצלחה: `len > 0` – ניתן לכתיבה מ־`ptr` ועד סוף הבלוק; `len == 0` – הקידומת מתפנה מיד.

`IoBuf::into_raw` של `LocalBuf` מעלה תכולה מוטמעת לא־ריקה לבלוק משותף; הסרת הטוקן אינה מבטלת את הכתובת שניתנה לגרעין; מוטמעת ריקה מחזירה כתובת תלוי באורך אפס. הטוקן `LocalRaw` מחזיק את הערך המקורי כולו, ו־`from_raw` שוחזר ישירות.

ל־`LocalBufMut` אין מסלול מוטמע, והוא אינו מממש `Clone`: `with_cap` כאשר `cap > 0` משאיגה יחידה חיבתית ללא כותרת בגודל `cap` בתים בדיוק, בלי שום כותרת, כך שדרישת 4 KiB נופלת בדיוק למעמד 4 KiB במשאיג; `cap == 0` אינו משאיג כמו `new`. משמיד יחידה משחררת את הבלוק החיבתי ישירות.

- `new` / `with_cap` / `with_shared_cap`: יצירת ערך ריק, הקצאת בלוק גולמי בגודל בדיוק `cap` בתים, או הקצאה חד-פעמית של כותרת משותפת ומטען, עבור `freeze` עוקב שיעביר ישירות.
- `len` / `cap` / `is_empty` / `remaining_mut`: אורך נראה, נפח, בדיקת ריק וכמות כתיבה פנויה.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: קריאה וכתיבה של בתים נראים והתאמת אורך; `set_len` היא `unsafe`.
- `clear`: מסווה את כל הבתים, וכאשר הוא הבעלים היחיד – מוסיפה חזרה לקיבולת את הקידומת הפנויה בראש הבלוק; בלוק כותרת מנותקת נותק גם כותרתו ומתחזר למצב ללא כותרת.
- `reserve`: אם הקיבולת הזמינה מספיקה – אין שינוי גודל; אם הוא הבעלים היחיד והבלוק כולו מספיק – הקידומת מועברת חזרה לראש הבלוק ומתפנה; אחרת משויג בלוק חיבתי חדש, הקיבולת היא המקסימום מתוך `len + additional`, `GROW_MIN` (64) ופי שניים מהקיבולת הישנה, ואז הקידומת מועתקת.
- `put_slice` / `put_u8`: קודם ודאות במקום ואז הצמדה.
- `split_to_frozen` / `freeze`: מקפיאה את `at` הבתים הראשונים או את כל הטווח ל־`LocalBuf` ר־קריאה בלבד, שותף את אותו הבלוק עם הערך המשתנה והטווחים אינם חופפים; בלוק ללא כותרת מקבל כותרת מנותקת בפעם הראשונה שהוא משותף; `freeze` לפלודים עד `INLINE_CAP` מעביר להעתקה מוטמעת ומשחררת את הבלוק החיבתי.

`LocalMutRaw` הוא הטוקן המומסר לגרעין; `into_raw` של `LocalBufMut` מוסר את המקדים הנראה, ו־`into_raw_mut` מוסר את כל הנפח.

### גודל עמודה ושחזור

`ALIGN_4K` (4096) הוא רק השחזור המינימלי ל־I/O ישיר, ולא שווה לעמודת הבסיס של הגרעין: עמודת הבסיס של Apple Silicon היא 16 KiB, בחלק מ־arm64 Linux היא 64 KiB. אורך המיפוי של `PageArena`, טווח האסיפה של `discard_range` והזווחות `F_NOCACHE`/כתיבה־ישירה בגבול האחורי חייבים להיחשב לפי עמודת הבסיס.

- `page_byte`: עמודת הבסיס של התהליך הנוכחי, נפתרת דרך `sysconf(_SC_PAGESIZE)` ב־Unix; עם `feature = "std"` משתמש `OnceLock` להטמנה חד־פעמית; בניית `no_std + alloc` בודקת בכל פנייה ללא `OnceLock`; Windows, Miri ורמה־גסה חוזרים ל־`ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; I/O ישיר והעברות בלי־מטמון ברמת המתאר משתמשים בחד־א־לילה זו.
- `page_round_up` / `page_round_down`: עיגול אורך כל־פי/מטה לעמודות בסיס שלמות; חילוף־מלאה בעיגול כל־פי מרווה ל־`usize::MAX`; כשהקצה נדרש, בדיקת פריסה דוחה עדיין.
- `PageArena`: `try_new` מעגל את הקיבולת כל־פי לעמודות בסיס שלמות; `len` תמיד כפולה שלמה של עמודת הבסיס; `discard_range` מצמצם רק כל־פי אל עמודות שלמות; טווחים חוצי־עמודות לא פוגעים בנתוני עמודת־תת חיים.

### בריכת בלוקי־דף

`SizeClass` הוא חמש מדרגות גודל בלוקים, `CLASS_CNT` שווה ל־5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` הוא 1, 2, 4, 16 ו־64 KB בהתאמה.
- `block_per_arena`: בשלוש המדרגות הראשונות — 64 בלוקים לכל ארנה; `K16` — 32; `K64` — 16.
- `arena_byte_len`: גודל בלוק כפול מספר בלוקים, תמיד multiple שלם של 4KB.
- `for_size`: המדרגה הקטנה ביותר המכילה את הגודל הנתון; אפס או מעל 64 KB מחזירים `None`.

`PoolCfg` מתאר את אסטרטגיית האסיפה; `new` כברירת מחדל אינו שומר ארנות, ואסיפה מתבצעת רק לאחר שתי פעימות בטל רצופות.

- `with_min_keep_arena` / `min_keep_arena`: מספר הארנות שיש לשמור לכל הפחות בכל מדרגה בפעימות בטל.
- `with_idle_tick_min` / `idle_tick_min`: כמה פעימות בטל רצופות דרושות לפני שאסיפה מותרת.

`BufPool` מחזיקה בליבה יחידה חמישה אזורי פג'ים, כל אזור ממופה ישירות מהליבה, ומצב הבלוקים ארוז ב־bitmap של `u64`: ב־64 אזורי הפג'ים הראשונים בתי הזמינות מוטמעים בדלי, והיתר בbitmap משלימה. שיגור והחזרה הם מסלולים חמים מוטמעים; בהחזרה רק כאשר אזור הפג'ים עובר מהיותו מלא ל־היהיו בו בלוקים פנויים נכתבת תא הזמינות, וכל השאר – אין נגיעה לbitmap. מצב הדלי מוחזק ב־`UnsafeCell`, כל פעולה לוקחת השאלה בלעדית פעם אחת באותה הקריאה ומסיימת מיד – אין סתירות השאלה ולא תשלום על בדיקות ריצה של `RefCell`; `handle_cnt` ממוקם כשדה הראשון במבנה, שותף את שורת הקאש הראשונה עם מונה ה־`Rc` ועם השדות החמים של הדלי הראשון, ומסלול ההחזרה קורא אותו תחילה ומכריע האם לגעת במצב הפנוי.

- `new` / `with_cfg` / `cfg`: יצירת בריכה וקריאה או הגדרת אסטרטגיה.
- `alloc` / `alloc_for`: מסירת בלוק במדרגה שמוגדרת או במדרגה הקטנה ביותר המכילה את הגודל; השני מחזיר `None` לאפס ולגודלים מעל־התפוסה.
- `trim_idle_rss`: מקבל קריאה מונוטונית בננושניות, מעריכה את רמת הגג באמצעות ממוצע נע משוקלל אקספוננציאלית שלם, מבטל מיפוי של אזורי בלוקי עמודות פנויות או זורק עמודות תושבות במקום, ומשחרר במקביל כותרות קפוא ממטמון; מחזיר את מספר היחידות שהושבו.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: מספר בלוקים פעילים לדרגה או בסך הכול, אזורי דפים ממופים ומספר בתים ממופים.
- העתקה (קלון) מגדילה רק את ספירת המבוארים; כשהמבואר האחרון משוחרר — ארנה בטלית לחלוטין נפתקת מיד, וארנה תפוסה משוחררת כשהבלוק האחרון חוזר.
- `PoolInner` מיישמת את `ReclaimHook`; `on_reclaim` של `BufPool` מעביר את הקריאה ל-`trim_idle_rss`. קריטריון `has_reclaim` תואם את מרווח היציב של `trim_idle_rss`; אזורי בלוקים השומרים על מצב יציב שכבר זרקו את העמודות הקבועות אינם נחשבים כניתנים לשחזור, ולכן מעגל הפנוי יכול להישאר ישן לאורך זמן.
- `reclaim_weak`: מחזיר `Weak<dyn ReclaimHook>` כשור לניסוך בריכה משותפת. השפיר חי עם אזור בלוקי העמודה; דרייברים המרשמים שפיר אסיפה אינם צריכים לשמור `Rc<BufPool>` המיועד אך ורק ל־`Weak`.

`PooledBuf` הוא בלוק לכתיבה שהוסר מהבריכה; שחרור, הקפאה או שחרור הטוקן — כולם מחזירים את הבלוק לארנה.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: אורך נראה, גודל בלוק, מדרגה והתאמת אורך.
- `as_slice` / `as_mut_slice` / `set_len`: בתים נראים והתאמת אורך `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: תצוגה לא-מאתחת של הבלוק כולו וכתובת הבית הראשון, אינן מושפעות מקיצור ע"י `len`; קוראים ששומרים headroom/tailroom יכולים לפנות ישירות לכל סטייה גם כאשר `len` אפס, ללא צורך בשמירת כתובת בסיס בעצמם. `as_uninit_mut` היא שיטת `unsafe`, ונקרא חייב לשמור על הקידומת הנראית במצב מאותחל.
- `open_mut`: מרחיבה את האורך הנראה עד `offset + need` לפי הצורך ומחזירה פרוסה ניתנת לכתיבה; מדלגת על אפסון מיותר של בלוקים המיוזגים במלואם; רק אם סמנטיקת הבלוק המלא נפגעה בעבר דרך תצוגה לא־מיוזגת, מאפסת לפי הצורך את האזורים הלא־נכתבים בסוף.
- `freeze`: מקפיא את הבתים הנראים ל-`LocalBuf`, ומחליף את הכותרת בכותרת בלוק עם קריאת חזרה לשחרור מותאמת אישית; הכותרת נלקחת ממטמון הבריכה, מוחזרת ונשמרת במטמון בעת הרס התצוגה האחרונה. הקפיאה והשחרור במצב יציב אינם מבצעים הקצאה. גם אם כל ידיות הבריכה משוחררות, הבלוק מוחזר לאזור בלוקי העמודות הנכון; ערכים ריקים מוחזרים ישירות.
- ממישא `IoBuf`, `IoBufMut` ו־`SetLen`; הטוקן `PooledRaw` מחזיק את כל הבלוק.

### קומבינטורים

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ו־`WriteAtRentExt` מומשים אוטומטית לכל זרימה מתאימה, וחוזרים `impl Future` טבעי — ללא אריזה.

- `read_exact`: ממלא את `0..buf_cap()`; במעבר הראשון הבלוק נמסר ישירות לזרם בלי עטיפה ב־`Slice`, כשנמלא – חזרה, רק קריאה חלקית או `Interrupted` מובילים ללולאת המשך; קיבולת אפס מצליחה מיד, מעבר ל־`u32::MAX` נדחה לפני המסירה; סיום מוקדם של המקור מדווח `UnexpectedEof`, וזרם שמצטמצם עם הבלוק מדווח `InvalidData`.
- `write_all`: כותבת את כל הקידומת המיוזגת; במעבר הראשון גם כאן הבלוק נמסר ישירות, כתיבה בודדת – חזרה; מקבל שלא קולט שום בת מדווח `WriteZero`.
- `write_vec_all`: כתיבת כל הווקטור עד `total_len`; אחרי כתיבות חלקיות סמן פנימי מסווה את הבתים שהתקבלו; סיבוב נוסף ממשיך מהמיקום הנכון; מחזיר `(תוצאה, מספר בתים שהתקבלו, הווקטור המקורי)`; גם בכישלון נמסרת הקידומת שנכתבה, כך שהקורא יכול להחליט האם ניתן להפעיל שנית את כל הפרגמנט.
- `write_pair_all`: מגיש שני ריבודים בבת אחת באמצעות `IoPair`; אם שכבת ההעברה לא קיבלה אף בת ודחתה כתיבה מפוזרת-מצטברת כ-`Unsupported`, המערכת חוזרת אוטומטית לשתי קריאות `write_all` רצופות ומחזירה את שני הריבודים ללא שינוי.
- `read_exact_at`: קריאת מיקום רציפה מ־`off` עם `&self`; ההסט נע קדימה עם ההתקדמות; אם סיכום הסטות חורג מ־`u64` — `BufError::OffsetOverflow`.
- `write_all_at`: כתיבה של כל הקידומת המאותחלת במיקום נתון עם `&self`, ומאפשר כתיבה מקבילה לקטעים לא חופפים באותה ידית.

בכל שיטה, בשגיאה — המטמון מוחזר יחד עם השגיאה.

### העתקה מנוהלת

`copy_managed` ו־`copy_managed_pooled` כותבים את החלון שמסור על־ידי הקורא המנוהל לתור הכתיבה; החלון נעשה תחילה למזנון, אחר כך `consume` משחרר אותו, ואז נשלח לכתיבה — כך שהכתיבה אינה משתמשת במטמון המעגלי של הקורא.

- שניהם משותפים באותה לולאה: רכישה חוזרת רק כשקיבולת הביפייה אינה מספיקה לחלון הנוכחי, אחרת מחזור; החלון קודם־כל מועתק גס לביפייה ו־`set_len`, ואז `consume` מנציח.
- `copy_managed`: בשלב הראשון מקצה ביפייה `LocalBufMut` בגודל קבוע של 64 KB ללא כותרת.
- `copy_managed_pooled`: בסבב הראשון לוקח מהבריכה את הבלוק הקטן ביותר המכיל את גודל החלון; כשהחלון גדל — עד `K64`; מעל כל המדרגות — `InvalidInput`; המזנון מגיע מהבריכה, וכשל או ביטול — החזרה מיד.
- שניהם מחזירים את סך הבתים שהתקבלו בצד הכתיבה; מנייה מעל `u64` — `InvalidData`.

ההבדל ביניהם הוא רק במקור המזנון: הראשון מקצה בלוק גישה עצמאי, השני משתמש בבלוק מהבריכה.

### תכונות ובקרת תרגום

`std` מופעל כברירת מחדל; לאחר כיבוי, מתורגם עם `#![no_std]` + `alloc`, זמין ליעדים ללא מערכת הפעלה כמו `aarch64-unknown-none`, `x86_64-unknown-none` ודומים.

- `default = ["std"]`: שומר על התנהגות המארח ללא שינוי.
- `std`: מוסיף רק המרה עבור `std::io::Error`, וכן העברה של `hio_trait/std` ו-`thiserror/std`.
- תלויות `libc` ב־Unix מטהות את תכונות ברירת־המחדל, ולכן בניית `--no-default-features` עם `#![no_std]` זמינה.

ללא `std`, `BufError` עדיין ניתנת להמרה ל־`hio_trait::IoError`; רק המרת `std::io::Error` מוגבלת. הקצאת בלוקי עמודה ביעד רמה־גסה עוברת דרך `alloc_zeroed` של המקצה הגלובלי, שחרור דרך `dealloc`, ו־`discard_chunk` משיב `false`.

### שגיאות

ל־`BufError` יש שלושה מתגים: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ו־`OffsetOverflow { off, delta }`. עם `std` מופעל, המרה ל־`io::Error` ממפה באופן אחיד ל־`InvalidInput`; בכל שילוב תכונות ניתן להמיר ל־`hio_trait::IoError`.

## פירוט בדיקת הביצועים

${ ./bench/detail.md }
