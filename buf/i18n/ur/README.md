# hio_buf

hio runtime کے بفر کی بنیادی تہہ، جو سنگل-کور ایونٹ لوپ کے لیے متعین شدہ اسٹوریج، مختصر ویوز، غیر اٹومک لوکل مالکان، پیج-متعین پیج بلاک پول، اور بکسنگ سے پاک ریڈ/لکھ کمبائنرز فراہم کرتی ہے۔

مکمل-طریقے والے ریڈ/لکھ کالز میں، جب کورنل بفر کے پاس رکھتا ہے تو یوزر اسپیس میں ایکسکلوسو پوائنٹر چھوڑنا جائز نہیں؛ واپسی کے بعد بفر کو جیسا ہے واپس دینا پڑتا ہے۔ `hio_buf` ان پابندیوں کو ٹائپس میں حتمی شکل دیتا ہے: ایڈریس لائف ٹائم کے دوران مستحکم رہتا ہے، مالکیت مکمل طور پر منتقل کر کے پھر تعمیر کی جاتی ہے، ناکامی یا منسوخ دونوں میں مختصات کا زیاں نہیں ہوتا۔

## کارکردگی کا تجزیہ

${ ./bench.md }

## بنیادی خصوصیات

- منتقلی پر کوئی ایلیس نہیں چھوڑا جاتا: ٹوکن مکمل بلاک کی اوونرشپ رکھتا ہے، کورن استعمال کے دوران کوئی فالٹن ریفرنس نہیں ہوتا۔
- ایڈریس مستحکم: ان لائن لوڈ کورن کو دینے سے پہلے شیئرد بلاک میں پراموٹ ہو جاتا ہے، ٹوکن منتقل کرنے سے پوائنٹرز انورلڈ نہیں ہوتے۔
- کمپیکٹ ویوز: آف سیٹس `u32` میں محفوظ، بار بار سلپنگ پر مزید ایلوکیشن نہیں ہوتی۔
- نان ایٹامک کاؤنٹنگ: سنگل کوئر کے اندر عام انٹیجرز سے اوونرشپ کاؤنٹ برقرار، ایٹامک انسٹرکشنز کا ازالہ۔
- مختصر قابلِ ترمیم مالک: `LocalBufMut` ٹیگڈ `Backing` کی مدد سے "ننگی مختصات" اور "شیئرڈ ہیڈر" دونوں کو 32 بائٹس میں سمیٹ لیتا ہے، فرنٹ آئرِ ری کلیمشن کے لیے الگ بیس ایڈریس فیلڈ کی ضرورت نہیں رہتی۔
- ایک مختصاتی فریز: `LocalBufMut::with_shared_cap` براہِ راست ہیڈر اور پی لوڈ مختص کرتا ہے، اس کے بعد `freeze` صرف موجودہ ہیڈر منتقل کرتا ہے، دوسری مختصات سے بچاؤ ہوتا ہے۔
- فعال بلاک شمار: `BufPool::total_live_block_cnt` پانچ سائز کلاسز میں زیرِ استعمال بلاکوں کی کل تعداد جمع کرتا ہے۔
- پُولائزیشن زیرو کاپی: منجمد حالت میں صرف ملکیت منتقل کی جاتی ہے؛ بلاک آخری ویو کے آزاد ہونے پر واپس کیا جاتا ہے، جبکہ ہیڈ پُول میں کیش ہو کر دوبارہ استعمال ہوتا ہے۔ مستقل حالت میں منجمد کرنے پر کوئی الاٹمنٹ نہیں ہوتا۔
- کمپیکٹ پُولائزڈ ہینڈل: `PooledBuf` اور `ManagedBuf` کا حجم مقررہ طور پر 24 بائٹس ہے؛ لمبائی، لیول اور سلاٹ کے نشانے ایک ہی `u32` میں دھکیلے جاتے ہیں۔
- آئیڈل ری کلم: ایکٹیو ہائی واٹر مارک کے مطابق فیصلہ کیا جاتا ہے کہ ان میپ کرنا ہے یا ریزائڈنٹ پیجز کو جگہ پر چھوڑنا۔
- پیج سائز یکجا: `page_byte` پروسیس کا بیس پیگ پڑھتا ہے، `io_align` بیس پیگ اور `ALIGN_4K` میں سے بڑا لیتا ہے، `page_round_up` / `page_round_down` پیج بلاک میپنگ اور ری کلیمشن اسپین کے لیے استعمال ہوتے ہیں؛ Apple Silicon کے 16 KiB پیجز کو 4 KiB نہیں سمجھا جائے گا۔
- ناکامی پر بافر کھو نہیں جاتا: کمبینیٹرز ایرور اور بافر دونوں کو ساتھ واپس دیتے ہیں۔
- ڈیفالٹ `no_std` + `alloc`: بے OS ٹارگٹس پر بھی کمپائل ہو سکتا ہے، `std` صرف اسٹینڈرڈ لائبریری ایرر کنورژنز شامل کرتا ہے۔

## فائل لوئوٹ

- `src/lib.rs`: مॉڈیول ایکسپورٹس، تمام پبلک ٹائپس crate روٹ سے امپورٹ۔
- `src/error.rs`: `BufError` اور `io::Error` میں کنورژن۔
- `src/sys.rs`: نجی سسٹم کالز اور پیج سائز کیخ، بڑے پیج ہنٹس، پیج بلاک میپنگ اور اجازت، رہائشی پیج اخراج۔
- `src/raw.rs` میں: `IoPair`۔
- `src/aligned.rs`: `ALIGN_4K` اور `AlignedBuf`۔
- `src/slice.rs`: `Slice` اور ریڈ/لائٹے دونوں جانب کی سلپنگ ایکسٹینشن ٹریٹس `IoBufExt`، `IoBufMutExt`۔
- `src/local/`: `LocalBuf`، `LocalBufMut` اور ٹوکنز `LocalRaw`، `LocalMutRaw`۔
- `src/pool/`: `BufPool`، `PoolCfg`، `PooledBuf`، `PooledRaw`، `SizeClass` اور `CLASS_CNT`۔
- `src/managed.rs`: `ManagedBufPool` اور `ManagedBuf`، نیٹ ورک بیک اینڈ کی منجور ریسیو بفر ری یوز کے لیے؛ `new` تعمیر پر `buf_len` کو سائز کلاس میں حل کر کے کیخ کرتا ہے، `acquire` براہِ راست اسی درجے سے بلاک ادھار لیتا ہے، زیادہ سے زیادہ درجے سے اُترنے پر غیر سپورٹڈ رپورٹ کرتا ہے۔
- `src/comb.rs`: چار کمبینیٹر ٹریٹس، اور `copy_managed` اور `copy_managed_pooled`۔
- `examples/buf_basic.rs`: مکمل چلتا ہوا ڈیمو۔

## استعمال اور انٹرفیس

```rust
//! `hio_buf` کے مرکز کا جائزہ: متعین اسٹوریج اور مختصر ویوز، غیر اٹومک لوکل مالکان،
//! پیج-متعین پیج بلاک پول، اور اجارے کی بنیاد پر فالو کمبائنرز،
//! سب کچھ فیگمنٹڈ سمول ٹرانسفر پر ایک سادہ سنگل-فائل ایکسیکیٹر سے چلاتا ہے۔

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

/// موجودہ تھریڈ پر `fut` کو مکمل ہونے تک چلاتا ہے۔
///
/// نیچے ہر سمول ٹرانسفر جھڑکے بغیر ختم ہو جاتا ہے، ایک بس لوپ کافی ہے۔
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// فیگمنٹ ماخذ: ایک `read` کال زیادہ سے زیادہ `frag` بائٹس دیتی ہے۔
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
    // SAFETY: درج ذیل نقل بالکل `0..take` کو انیشلائز کرتی ہے، اور `set_len` اسی رینج کو پُوش کرتا ہے۔
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: لوڈ کے اندر `pos` سے `take` قابلِ مطالعہ بائٹس موجود ہیں،
    // منزل بفر `buf_cap()` قابلِ تحریر بائٹس رکھتا ہے۔
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: اوپر والا کاپی بالکل پہلے `take` بائٹس کو ابتدائی شکل دیتا ہے۔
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

/// فیگمنٹ منزل: ایک `write` کال زیادہ سے زیادہ `frag` بائٹس وصول کرتی ہے۔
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
      // SAFETY: تقسیم کے بعد ہر خود مختصر بفر ایک درست اندازے سے مطابقت رکھتا ہے،
      // `take` اب بھی اس قابلِ مطالعہ وقفے کے اندر رہتا ہے۔
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` اس کال میں واحد غیر بحال شدہ ٹوکن ہے۔
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// منجور ماخذ: `fill_buf` زیادہ سے زیادہ `frag` بائٹس کا ونڈو ادھار دیتا ہے۔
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
  // متعین اسٹوریج اور مختصر ویوز۔ `slice_mut` قابلِ تحریر ونڈو کھولتا ہے،
  // `read_exact` اس میں بھرتی کرتا ہے، `into_inner` مالک واپس دیتا ہے، پھر `slice`
  // ابتدائی شکل دیا گیا پیش آفیس پڑھتا ہے، دوبارہ مختصات نہیں ہوتی۔
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // دو خود مختصر بفرز کو ایک اسٹیٹرڈ گتھر ویکٹر میں ضم کیا جاتا ہے، ایک ہی کال کے استعمال کے لیے۔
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

  // لوکل مالک۔ فریز شدہ پیش آفیس اور فریز شدہ پیچھا اسی ایک مختصات کو شیئر کرتے ہیں،
  // سلائسنگ سے کاپی نہیں بنتی، بلاک اس وقت واپس لیا جاتا ہے جب وہ واحد مالک بن جائے۔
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

  // پیج بلاک پول۔ چھوٹے سے چھوٹے موزہ درجے کا ایک بلاک لیا جاتا ہے، فیگمنٹ ریڈ سے بھرا جاتا ہے اور بغیر کاپی فریز کیا جاتا ہے؛
  // فریز ویو کی تحلیل پر بلاک واپس جاتا ہے، بے کار پیج بلاک علاقہ اگلے تراش پر غیر متعین ہو جاتا ہے۔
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

  // اجارے والا کمبینر۔ `read_exact` فیگمنٹ ماخذ کو بھرتا ہے، `write_all` فیگمنٹ منزل کو خالی کرتا ہے،
  // `copy_managed_pooled` منجور ریڈر کا ونڈو اسی پولڈ بلاک سے گزار دیتا ہے۔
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

مکمل قابلِ اجرا نمونہ [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) میں دیکھیں۔

## انٹرفیس

### متعین اسٹوریج

`AlignedBuf` کی ابتدائی ایڈریس `ALIGN_4K` (4096 بائٹس) پر متعین، سٹرکچر 24 بائٹس کا، براہ راست ریڈ/لائٹے کے لیے؛ یہ مکمل بلاک ایلوکیشن پر ایکسوٹو رہتا ہے، کراس تھریڈ منتقل ہو سکتا ہے، لیکن رائیٹ ایبل بائٹس شیئر نہیں کرتا۔

- `try_with_cap` / `with_cap`: `cap` بائٹس ایلوکیٹ، قابلِ دید لمبائی صفر؛ لوئوٹ نمبر نہیں کر سکا تو پہلا `BufError::CapOverflow` واپس دیتا ہے، دوسرا براہ راست پانک کرتا ہے۔
- `with_zeroed`: `cap` بائٹس ایلوکیٹ کر کے زیرو انیشلائز، قابلِ دید لمبائی کپاسٹی کے برابر۔
- `from_slice`: `src` ایلوکیٹ اور کاپی، قابلِ دید لمبائی سلکشن کی لمبائی کے برابر۔
- `cap` / `len` / `is_empty`: کپاسٹی، قابلِ دید لمبائی اور خالی تشخیص۔
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: پہلا بائٹ ایڈریس اور قابلِ دید پریفکس۔
- `clear` / `truncate` / `set_len`: تمام بائٹس چھپاتے ہیں، مختصر کرتے ہیں، یا قابلِ مشاہدہ لمبائی تبدیل کرتے ہیں؛ `set_len` `unsafe` ہے، اس لیے کال کرنے والے کو یقینی بنانا ہوگا کہ نئی لمبائی گنجائش سے تجاوز نہ کرے۔

خالی ویلیو `ALIGN_4K` ایڈریس والا فالٹن پوائنٹر استعمال کرتا ہے، زیرو لمبائی سلکشن پھر بھی ورثک ہے؛ `Deref`، `AsRef` اور `AsMut` سب قابلِ دید پریفکس کی طرف اشارہ کرتے ہیں۔ `IoBuf` ٹوکن ایڈریس، کپاسٹی اور لمبائی ہے، `IoBufMut` مکمل کپاسٹی کو کورن کو بھی دیتا ہے۔

### کمپیکٹ ویوز

`Slice<B>` بنیادی بفر پر `start..end` محفوظ کرتا ہے، دونوں آفسیٹس `u32` میں سمیٹی جاتی ہیں، `Slice<Vec<u8>>` 64-بٹ ٹارگٹ پر بالکل 32 بائٹس اور 32-بٹ ٹارگٹ پر 20 بائٹس ہوتے ہیں، دوبارہ سلائسنگ سے مختصات نہیں ہوتی۔

- `Slice::new` / `new_mut`: بالترتیب انیشلائزڈ پریفکس اور رائیٹ ایبل کپاسٹی کے مطابق رینج چیک؛ باؤنڈری سے آگے `BufError::SliceOutOfBound` واپس، آخری آف سیٹ `u32` میں نہ اٹھے تو `CapOverflow`۔
- `into_inner` / `as_inner` / `as_inner_mut`: اوونر واپس لینا یا بِور، آخری دونوں ویو سے باہر نکالتے ہیں۔
- `start` / `end` / `range`: ویو کی بنیادی بافر میں مطلق آف سیٹس۔
- `flatten`: دو تہوں کے ویوز کو ایک تہے میں ضم کرتا ہے، آفسیٹس سب سے باہری بفر کے نسبت ہوتی ہیں۔
- `IoBufExt::try_slice` / `slice`: ہر ریڈ اونلی بافر کے لیے ویو سلپ، `slice` باؤنڈری سے آگے جائے تو پانک۔
- `IoBufMutExt::try_slice_mut` / `slice_mut`: ہر رائیٹ ایبل بافر کے لیے رائیٹ ایبل ویو سلپ۔

`Slice` `IoBuf`، `IoBufMut` اور `SetLen` ایمپلیمنٹ کرتا ہے: ڈی کمپوزیشن پر بنیادی ایڈریس کو قابلِ دید شروع تک آگے بڑھاتا ہے، ٹوکن مکمل بلاک ایلوکیشن رکھتا ہے، ری اسٹرکشن پر ٹوکن کے مطابق وہی ویو دوبارہ بناتا ہے۔

### دو حصوں والا ویکٹر

`IoPair<A, B>` دو بافرز کا پیر ہے، فیلڈز پبلک، ایک کال میں دونوں حصے سبمٹ۔

- `new` / `into_inner`: دونوں اوونرز کو وپر اور واپس لینا۔
- `IoVecBuf`: `vec_len` ہمیشہ 2، `total_len` دونوں انیشلائزڈ لمبائیوں کا مجموعہ، `into_raw_vec` زیادہ سے زیادہ دو ایٹرز لکھتا ہے۔
- `IoVecBufMut`: `total_cap` دونوں کپاسٹیوں کا مجموعہ، `into_raw_mut_vec` زیادہ سے زیادہ دو رائیٹ ایبل ایٹرز، `set_vec_len` پہلا حصہ پورا کر کے دوسرے کی ایلوکیشن کرتا ہے۔

پہلی بافر ڈی کمپوزیشن کے بعد گارڈ ٹوکن رکھتا ہے، دوسری ڈی کمپوزیشن پانک ہو تو گارڈ پہلی کو ری اسٹرکٹ کرتا ہے، نہ لیکیج اور نہ ڈبل ریلیز۔

### لوکل اوونرشپ

`LocalBuf` اور `LocalBufMut` صرف ایک کوئر سے تعلق رکھتے ہیں، ریفرنس کاؤنٹ `Cell<u32>` میں، ٹائپ نہ `Send` ہے نہ `Sync`۔

`LocalBuf` میں ذخیرہ کرنے کے تین طریقے ہیں: `INLINE_CAP` (23 بائٹس) سے تجاوز نہ کرنے والا پے لوڈ قدر کے اندر رکھا جاتا ہے؛ جامد پے لوڈ `&'static [u8]` سے قرض لیا جاتا ہے؛ اور بڑا پے لوڈ مشترکہ بلاک میں رکھا جاتا ہے۔ مشترکہ بلاک کے دو ہیڈر ہوتے ہیں: عام بلاک 16 بائٹ کے `RcShared` اور پے لوڈ کو ایک ہی الاٹمنٹ میں رکھتا ہے، جبکہ الگ ہیڈر `DetachedShared` الگ سے مختص کیا جاتا ہے اور بالکل درست سائز کے ایک خام بلاک کی طرف اشارہ کرتا ہے۔ صرف `LocalBuf` `Clone` نافذ کرتا ہے: ان لائن پے لوڈ بائٹ بہ بائٹ نقل کیا جاتا ہے، جامد پے لوڈ مشترکہ کیا جاتا ہے، اور مشترکہ بلاک کا کاؤنٹ ایک بڑھایا جاتا ہے۔

`LocalBuf` `Deref<Target = [u8]>` اور `AsRef<[u8]>` نافذ کرتا ہے، جبکہ `LocalBufMut` مزید `DerefMut` اور `AsMut<[u8]>` بھی نافذ کرتا ہے۔

- `INLINE_CAP`: ان لائن پے لوڈ کی بالائی حد، مستقل قدر 23۔
- `new` / `from_static`: خالی ویلیو کوئی ایلوکیشن نہیں، سٹیٹک لوڈ کاپی نہیں ہوتا۔
- `copy_from_slice` لوڈ کو ان لائن قدر یا عام شیئرڈ بلاک میں کاپی کرتا ہے۔
- `from_vec` میں `INLINE_CAP` سے کم یا برابر لوڈ ان لائن کاپی کیا جاتا ہے؛ بڑے لوڈ براہِ راست `Vec` کی ہیپ اَلاکیشن سنبھال لیتے ہیں، نہ کاپی ہوتا ہے نہ دوبارہ اَلاکیشن ہوتی ہے؛ خالی ویکٹر عام کاپی کی طرح سلجھایا جاتا ہے اور خود آزاد کیا جاتا ہے۔
- `len` / `is_empty` / `as_slice`: قابلِ دید بائٹس۔
- `slice`: ان لائن لوڈ نئے ان لائن ویلیو میں کاپی؛ سٹیٹک اور شیئرد بلاک زیرو کاپی شیئر، شیئرد بلاک پہلے +1 پھر پوائنٹر ایڈوانس۔
- `split_to` / `split_off`: دی گئی پوزیشن پر قابلِ دید بائٹس دو حصوں میں؛ شیئرد بلاک صرف ریفرنس +1 اور پوائنٹر مُوو، ان لائن لوڈ ان سیو کاپی۔
- `try_into_mut` صرف اُس وقت کامیاب ہوتا ہے جب لوڈ عام شیئرڈ بلاک یا علیحدہ ہیڈر بلاک ہو اور `ref_cnt == 1` ہو؛ ان لائن، اسٹیٹک، جب دیگر مالکان موجود ہوں، اور پولڈ بلاکس سب کو جیسا ہے واپس کیا جاتا ہے۔ علیحدہ ہیڈر بلاک ہیڈر سے بھی الگ ہوتا ہے اور اصل بیس ایڈریس اور کاپاسیٹی پر ہیڈرلیس لکھنے والا بفر بحال کیا جاتا ہے۔ کامیابی پر `len > 0` ہونے پر `ptr` سے بلاک کے آخر تک سب لکھا جا سکتا ہے، `len == 0` پر پریفکس براہِ راست بحال کیا جاتا ہے۔

`LocalBuf` کا `IoBuf::into_raw` غیر خالی ان لائن لوڈ کو پہلے شیئرد بلاک میں پراموٹ کرتا ہے، ٹوکن منتقل کرنے سے کورن کو دیا گیا ایڈریس انورلڈ نہیں ہوتا؛ خالی ان لائن لمبائی صفر والا فالٹن ایڈریس واپس دیتا ہے۔ ٹوکن `LocalRaw` اصل ویلیو مکمل رکھتا ہے، `from_raw` براہ راست واپس لیتا ہے۔

`LocalBufMut` کا کوئی ان لائن راستہ نہیں ہے اور `Clone` عملی بھی نہیں کرتا: `with_cap` جب `cap > 0` ہو تو براہِ راست بالکل `cap` بائٹس کا ہیڈرلیس ریو بلاک اَلاکیشن کرتا ہے، کوئی ہیڈر شامل نہیں ہوتا، لہٰذا 4 KiB کا درخواست اَلاکیٹر کے 4 KiB سائز کلاس پر بالکل پڑتا ہے؛ `cap == 0` اور `new` کی طرح اَلاکیشن نہیں ہوتا۔ منفرد ڈسٹرکٹر ریو بلاک کو براہِ راست آزاد کر دیتا ہے۔

- `new` / `with_cap` / `with_shared_cap`: خالی قدر بناتے ہیں، بالکل `cap` بائٹس کا خام بلاک مختص کرتے ہیں، یا مشترکہ ہیڈر اور پے لوڈ کو ایک ہی بار میں مختص کرتے ہیں، تاکہ اس کے بعد `freeze` انہیں براہِ راست منتقل کر سکے۔
- `len` / `cap` / `is_empty` / `remaining_mut`: قابلِ دید لمبائی، کپاسٹی، خالی تشخیص اور باقی رائیٹ ایبل۔
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: قابلِ دید بائٹس کا ریڈ/لائٹے اور لمبائی ایڈجسٹمنٹ، `set_len` `unsafe` ہے۔
- `clear` تمام بائٹس کو پوشیدہ کر دیتا ہے، اور جب یہ واحد مالک ہو تو بلاک کی سر پر خالی ہونے والا پریفکس کاپاسیٹی میں شامل کر لیتا ہے؛ علیحدہ ہیڈر بلاک ہیڈر سے بھی الگ ہوتا ہے اور ہیڈرلیس حالت میں بحال ہوتا ہے۔
- `reserve` میں اگر باقی کاپاسیٹی کافی ہو تو اَلاکیشن نہیں ہوتی؛ اگر یہ واحد مالک ہو اور پورا بلاک کافی ہو تو پریفکس کو بلاک کی سر پر واپس لایا جاتا ہے اور پریفکس بحال کیا جاتا ہے؛ ورنہ نیا ریو بلاک اَلاکیشن کیا جاتا ہے، کاپاسیٹی `len + additional`، `GROW_MIN` (64) اور پرانی کاپاسیٹی کے دگنے—تینوں میں سے سب سے بڑا—ہوتی ہے، پھر پریفکس کاپی کیا جاتا ہے۔
- `put_slice` / `put_u8`: پہلے جگہ یقینی بنائیں پھر ایپینڈ۔
- `split_to_frozen` / `freeze` پہلے `at` بائٹس یا پورا رینج کو ریڈ-اونلی `LocalBuf` میں جماد کر دیتا ہے، متغیر قدر کے ساتھ ایک ہی بلاک شیئر کرتا ہے اور رینجز پرسلپ نہیں ہوتے؛ ہیڈرلیس بلاک پہلی بار شیئر ہونے پر علیحدہ ہیڈر لگایا جاتا ہے، `freeze` `INLINE_CAP` سے کم یا برابر لوڈ کے لیے ان لائن کاپی پر تبدیل کر دیتا ہے اور ریو بلاک آزاد کر دیتا ہے۔

`LocalMutRaw` کورن کو دیا گیا ٹوکن ہے؛ `LocalBufMut` کا `into_raw` قابلِ دید پریفکس دیتا ہے، `into_raw_mut` مکمل کپاسٹی دیتا ہے۔

### پیج سائز اور متعین

`ALIGN_4K` (4096) صرف ڈائریکٹ I/O کی کم از کم متعین ہے، کورنل بیس پیگ کے برابر نہیں: Apple Silicon کا بیس پیگ 16 KiB ہے، کچھ arm64 Linux پر 64 KiB ہے۔ `PageArena` کی میپنگ لمبائی، `discard_range` کی ری کلیمشن اسپین، اور بیک اینڈ کے `F_NOCACHE`/ڈائریکٹ لکھ آفسیٹس سب بیس پیگ کے حساب سے نکلنی چاہئیں۔

- `page_byte`: موجودہ پروسیس کا بیس پیگ، Unix پر `sysconf(_SC_PAGESIZE)` سے حل ہوتا ہے؛ `feature = "std"` پر `OnceLock` سے ایک بار کیخ کیا جاتا ہے، `no_std + alloc` بلڈز ہر بار پوچھتے ہیں، `OnceLock` استعمال نہیں ہوتا؛ Windows، Miri اور بیئر میٹل `ALIGN_4K` پر واپس جاتے ہیں۔
- `io_align`: `ALIGN_4K.max(page_byte())`، ڈائریکٹ I/O اور ڈیسکرپٹر لول بے کیخ ٹرانسفرز دونوں یہی گرینولاریٹی استعمال کرتے ہیں۔
- `page_round_up` / `page_round_down`: لمبائی کو پورے بیس پیگ تک اوپر/نیچے گول کرتا ہے؛ اوپر گول کرنے میں آؤٹرفلو پر `usize::MAX` تک سچوریٹ ہوتا ہے، مختصات کی ضرورت پر بھی لے آؤٹ چیک مسترد کرتا ہے۔
- `PageArena`: `try_new` گنجائش کو پورے بیس پیگ تک اوپر گول کرتا ہے، `len` ہمیشہ بیس پیگ کا عددی ضرب ہوتا ہے؛ `discard_range` صرف اندر کی طرف پورے بیس پیگ تک سکڑتا ہے، پیج پار رینج زندہ ذیلی پیگ ڈیٹا کو نقصان نہیں پہنچاتی۔

### پیج بلاک پول

`SizeClass` پانچ درجے کی بلاک سائز ہے، `CLASS_CNT` = 5۔

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` بالترتیب 1، 2، 4، 16 اور 64 KB۔
- `block_per_arena`: پہلے تین درجوں میں ہر آرینا میں 64 بلاکس، `K16` میں 32، `K64` میں 16۔
- `arena_byte_len`: بلاک سائز × بلاکس کی تعداد، ہمیشہ 4KB کا انٹیجر ملٹیپل۔
- `for_size`: اس سائز کے لیے چھوٹے سے چھوٹا درجہ، صفر یا 64 KB سے زائد پر `None` واپس۔

`PoolCfg` ری کلم سٹرٹیجی بیان کرتا ہے، `new` ڈیفالٹ میں پیج بلاک آرینے نہیں رکھتا، دو مسلسل آئیڈل ٹکس کے بعد ری کلم۔

- `with_min_keep_arena` / `min_keep_arena`: ہر درجے کی آئیڈل حالت میں کم از کم آرینے۔
- `with_idle_tick_min` / `idle_tick_min`: کتنے مسلسل آئیڈل ٹکس کے بعد ری کلم کی اجازت۔

`BufPool` ایک کور میں پانچ درجوں کے پیج بلاک علاقے رکھتا ہے، ہر پیج بلاک علاقہ براہِ راست کینل سے نقشہ بنایا جاتا ہے، بلاک کی حالت `u64` بِٹ میپ میں دبا ہوئی ہے: پہلے 64 پیج بلاک علاقوں کے دستیاب بِٹس بالٹوں میں ان لائن ہیں، باقی سبپلیمنٹری بِٹ میپ میں جاتے ہیں۔ اَلاکیشن اور واپسی ان لائن ہات پاتھ ہیں؛ واپسی پر صرف اُس وقت دستیاب بِٹ لکھا جاتا ہے جب پیج بلاک علاقہ مکمل بھری سے خالی بلاک ہونے کی حالت میں بدلے، باقی صورتحال میں بِٹ میپ کو ہاتھا نہیں جاتا۔ بلٹ کی حالت `UnsafeCell` میں رکھی جاتی ہے، ہر آپریشن صرف اسی کال کے اندر ایک بار منفرد قرض لیتا ہے اور فوراً ختم کر دیتا ہے، نہ کوئی قرض تصادم ہوتا ہے اور نہ `RefCell` کے رن ٹائم چیکس کا خرچ ادا ہوتا ہے؛ `handle_cnt` سٹرکچر کے پہلے فیلڈ میں رکھا جاتا ہے، `Rc` کی گنتی اور پہلے بلٹ کے ہات فیلڈ کے ساتھ پہلی کیش لائن شیئر کرتا ہے، واپسی کا راستہ پہلے اسے پڑھتا ہے، پھر طے کرتا ہے کہ خالی حالت کو چھوئیں یا نہیں۔

- `new` / `with_cfg` / `cfg`: پول بنانا اور سٹرٹیجی پڑھنا یا سیٹ کرنا۔
- `alloc` / `alloc_for`: مخصوص درجے یا چھوٹے سے چھوٹے اُچھل سکنے والے سائز کا بلاک لینا، دوسرا صفر اور بہت بڑے سائز پر `None`۔
- `trim_idle_rss`: منفرد نانو سیکنڈ قدر وصول کرتا ہے، صحیح عددی اسّی وزن شدہ متحرک اوسط کے ذریعے اعلیٰ سطح کا تخمینہ لگاتا ہے، غیر سرگرم پیج بلاک زونز کا میپنگ ختم کرتا ہے یا مستقل پیجوں کو مقامی طور پر خارج کرتا ہے، نیز کیش شدہ منجمد ہیڈز آزاد کرتا ہے؛ بازیافت شدہ مقدار واپس کرتا ہے۔
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: کسی ایک درجے یا تمام فعال بلاکس کی تعداد، میپ کیے گئے پیج بلاک ایریناز، اور میپ کیے گئے بائٹس کی تعداد۔
- کلون صرف ہینڈل کاؤنٹ بڑھاتا ہے؛ آخری ہینڈل ریلیز پر بالکل آئیڈل آرینے فوراً ان میپ، مصروف آرینے آخری بلاک واپس آتے ہی خود ریلیز۔
- `PoolInner`، `ReclaimHook` کو نافذ کرتا ہے، `BufPool` کے `on_reclaim` کو `trim_idle_rss` پر منتقل کیا جاتا ہے؛ `has_reclaim` کا معیار `trim_idle_rss` کے مستحکم حالت کے اضافی ذخیرے سے ہم آہنگ ہے، مستحکم حالت میں محفوظ اور پہلے ہی خارج کیے گئے مستقل صفحات والے صفحہ بلاکس قابلِ بازیافت شمار نہیں ہوتے، اس لیے خالی دورانیہ طویل نیند اختیار کر سکتا ہے۔
- `reclaim_weak`: شیئرڈ پول اسٹیٹ سے منسلک `Weak<dyn ReclaimHook>` واپس دیتا ہے۔ ہک پیج بلاک ایریا کے ساتھ بقا رکھتا ہے، ڈرائیو کی طرف سے ری کلیمشن ہک رجسٹریشن پر صرف `Weak` کے لیے `Rc<BufPool>` برقرار رکھنے کی ضرورت نہیں رہتی۔

`PooledBuf` لیجھا گیا رائیٹ ایبل بلاک ہے، ڈسٹرکشن، فریز یا ٹوکن ریلیز سب بلاک کو آرینا میں واپس کرتے ہیں۔

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: قابلِ دید لمبائی، بلاک سائز، درجہ اور لمبائی ایڈجسٹمنٹ۔
- `as_slice` / `as_mut_slice` / `set_len`: قابلِ دید بائٹس اور `unsafe` لمبائی ایڈجسٹمنٹ۔
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: پورے بلاک کے غیر انیشلائزڈ ویوز اور پہلے بائٹ کے ایڈریس فراہم کرتے ہیں، جو `len` کی جانب سے مختصر کیے جانے سے متاثر نہیں ہوتے؛ headroom/tailroom برقرار رکھنے والے کال کرنے والے `len` کے صفر ہونے پر بھی کسی بھی آف سیٹ کو براہِ راست ایڈریس کر سکتے ہیں اور انہیں بنیادی ایڈریس خود کیش کرنے کی ضرورت نہیں۔ `as_uninit_mut` ایک `unsafe` میٹھڈ ہے؛ کال کرنے والے کو قابلِ مشاہدہ پیشگی حصے کو انیشلائز شدہ رکھنا ہوگا۔
- `open_mut`：نظر آنے والی لمبائی کو `offset + need` تک مطلوبہ کے مطابق وسیع کرتا ہے اور ایک لکھنے کے قابل سلائس واپس کرتا ہے، مکمل ابتدائی شدہ بلاکس کی دوبارہ صفر کرنے سے پرہیز کرتا ہے؛ صرف اس صورت میں جہاں غیر ابتدائی شدہ ویو کے ذریعے پورے بلاک کی معنویت خراب ہو گئی ہو، اسی وقت آخری غیر لکھے علاقے کو مطلوبہ کے مطابق صفر سے بھرا جاتا ہے۔
- `freeze`: قابلِ مشاہدہ بائٹس کو `LocalBuf` میں منجمد کرتا ہے، اور ہیڈ کو حسبِ ضرورت ریلیز کال بیک والے بلاک ہیڈ سے بدل دیتا ہے؛ ہیڈ پُول کے کیش سے لیا جاتا ہے، آخری ویو کے تباہ ہونے پر واپس کرکے دوبارہ کیش کیا جاتا ہے، اور مستقل حالت میں منجمد کرنے یا آزاد کرنے پر کوئی الاٹمنٹ نہیں ہوتا۔ پُول کے تمام ہینڈلز آزاد ہو جانے کے باوجود بلاک درست پیج بلاک زون میں واپس کیا جاتا ہے، جبکہ خالی قدر براہِ راست واپس ہو جاتی ہے۔
- `IoBuf`، `IoBufMut` اور `SetLen` ایمپلیمنٹ؛ ٹوکن `PooledRaw` مکمل بلاک رکھتا ہے۔

### کمبینیٹرز

`ReadRentExt`، `WriteRentExt`، `ReadAtRentExt` اور `WriteAtRentExt` تمام متعلقہ اسٹریمز کے لیے خودکار، نیٹیو `impl Future` واپس، کوئی بکسنگ نہیں۔

- `read_exact` `0..buf_cap()` کو بھر دیتا ہے؛ پہلا چکر براہِ راست بفر کو سٹریم کو سونپتا ہے، `Slice` سے گھیرا نہیں جاتا، بھر جانے پر واپس آ جاتا ہے، صرف جزوی ریڈ یا `Interrupted` پر تسلسل لوپ میں جاتا ہے؛ کاپاسیٹی صفر ہونے پر براہِ راست کامیابی، `u32::MAX` سے زیادہ ہونے پر سونپنے سے پہلے رد کر دیا جاتا ہے؛ ذرائع کا آگے ختم ہونا `UnexpectedEof` کی اطلاع دیتا ہے، سٹریم کا بفر چھوٹا کر دینا `InvalidData` کی اطلاع دیتا ہے۔
- `write_all` پورا ابتدائی پریفکس لکھتا ہے؛ پہلا چکر بھی براہِ راست بفر سونپتا ہے، ایک بار میں سب لکھ کر واپس آ جاتا ہے؛ وصول کنندہ کا ایک بھی بائٹ قبول نہ کرنے پر `WriteZero` کی اطلاع دیتی ہے۔
- `write_vec_all`: `total_len` کے مطابق پورا ویکٹر لکھتا ہے، جزوی لکھنے کے بعد اندرونی کورسر منظور بائٹس چھپا دیتا ہے، اگلے راؤنڈ درست جگہ سے آگے بڑھتا ہے؛ واپسی `(نتیجہ، منظور بائٹس، اصل ویکٹر)` ہے، ناکامی پر بھی لکھا گیا پیش آفیس دیا جاتا ہے، کالر اس پر پوری دھاری دوبارہ چلانے کی صلاحیت فیصلہ کرتا ہے۔
- `write_pair_all`: `IoPair` کے ذریعے ایک ہی بار میں دو بفر سیکشنز جمع کراتا ہے؛ اگر ٹرانسفر تہہ کسی بھی بائٹ کو قبول نہ کرے اور `Unsupported` کے ساتھ منتشر و مجتمع تحریر کو مسترد کر دے، تو خودکار طور پر دو متوالی `write_all` پر واپس آ جاتا ہے اور دونوں بفرز جیسے کے ویسے واپس کر دیتا ہے۔
- `read_exact_at`: `&self` سے `off` پر براہ راست پوزیشنل ریڈ، آف سیٹ پروگریس کے ساتھ ایڈوانس؛ آف سیٹ جمع `u64` سے آگے تو `BufError::OffsetOverflow`۔
- `write_all_at`: `&self` کے ساتھ پوزیشن کے لحاظ سے مکمل ابتدائی شدہ پری فکس لکھتا ہے، اور ایک ہی ہینڈل پر غیر متقاطع حصوں میں ہم وقتی لکھائی کی اجازت دیتا ہے۔

ہر میتھڈ ایرور پر بافر ایرور کے ساتھ واپس آتا ہے۔

### میجڈ کاپی

`copy_managed` اور `copy_managed_pooled` میجڈ ریڈر کا ہر بار لیجھا گیا ونڈو رائیٹ اینڈ پر لکھتے ہیں، ونڈو پہلے اسٹیج میں کاپی، پھر `consume` ریٹائر، پھر رائیٹ سبمٹ، اس لیے رائیٹ ریڈر کا رِنگ بافر بِور نہیں کرتا۔

- دونوں ایک ہی لوپ شیئر کرتے ہیں: وقتی گنجائش موجودہ ونڈو کے لیے ناکافی ہو تبھی دوبارہ حاصل کی جاتی ہے، ورنہ پھر استعمال ہوتی ہے؛ ونڈو پہلے خام کاپی کے ذریعے وقتی میں ڈالا جاتا ہے اور `set_len` لگایا جاتا ہے، پھر `consume` سے ریٹائرڈ کیا جاتا ہے۔
- `copy_managed`: پہلے راؤنڈ میں 64 KB کی مقررہ ہیڈ리스 `LocalBufMut` وقتی مختصات کی جاتی ہے۔
- `copy_managed_pooled`: پہلے راؤنڈ ونڈو سائز کے مطابق پول سے چھوٹا سے چھوٹا بلاک، ونڈو بڑھے تو زیادہ سے زیادہ `K64`، تمام درجوں سے آگے تو `InvalidInput`؛ اسٹیج بلاک پول سے، ناکامی یا منسوخ پر براہ راست واپس۔
- دونوں رائیٹ اینڈ کے منظور شدہ کل بائٹس واپس دیتے ہیں، کاؤنٹ `u64` سے آگے تو `InvalidData`۔

دونوں کا فرق صرف اسٹیج ذریعے میں: پہلا خود ہیپ بلاک، دوسرا پول بلاک ری یوز۔

### فیچرز اور کمپائل گیٹنگ

ڈیفالٹ میں `std` فعال ہوتا ہے؛ بند کرنے پر `#![no_std]` + `alloc` سے کمپائل ہوتا ہے، `aarch64-unknown-none`، `x86_64-unknown-none` جیسے بے OS ٹارگٹس پر استعمال ہو سکتا ہے۔

- `default = ["std"]`: میزبان برتاؤ کو برقرار رکھتا ہے۔
- `std`: صرف `std::io::Error` کی تبدیلی شامل کرتا ہے، نیز `hio_trait/std` اور `thiserror/std` کو شفاف طور پر پاس کرتا ہے۔
- Unix کی `libc` انحصار ڈیفالٹ فیچرز بند رکھتا ہے، اس لیے `--no-default-features` والا `#![no_std]` بلڈ دستیاب ہے۔

`std` نہ ہونے پر `BufError` ابھی بھی `hio_trait::IoError` میں بدل سکتا ہے، صرف `std::io::Error` کی کنورژن گیٹڈ ہے۔ بیئر میٹل ٹارگٹ پر پیج بلاک مختصات گلوبل الائیکٹر کے `alloc_zeroed` سے ہوتی ہے، اجازت `dealloc` سے، `discard_chunk` `false` واپس دیتا ہے۔

### ایررز

`BufError` کے تین ویرینٹس ہیں: `CapOverflow { cap }`، `SliceOutOfBound { start, end, limit }` اور `OffsetOverflow { off, delta }`۔ `std` فعال ہونے پر `io::Error` میں کنورژن یکجا طور پر `InvalidInput` پر ماپ ہوتی ہے؛ کسی بھی فیچر کمبو میں `hio_trait::IoError` میں کنورژن ممکن ہے۔

## کارکردگی کے جائزے کی تفصیل

${ ./bench/detail.md }
