# hio_buf

طبقة الأساس للمخزّنات المؤقّتة في وقت تشغيل hio، توفّر لحلقة الأحداث أحادية النواة تخزينًا مُحاذاً، ومُشاهدات مُدمجة، ومُلّاكًا محليًّا غير ذرّيّ، ومُجمّع كتل صفحات مُحاذاة للصفحة، فضلاً عن مُجمّعات قراءة وكتابة خالية من التغليف.

مكالمات القراءة والكتابة التامّة أثناء احتفاظ النواة بالمخزّن المؤقّت لا يجوز أن تترك حالة المستخدم مؤشّرًا حصرًا، وبعد الإرجاع يجب إعادة المخزّن المؤقّت كما هو. يُثبّت `hio_buf` هذه القيود كأصناف: العنوان ثابت طوال دورة الحياة، والملكية تُسلَّم كاملة ثم تُعاد بناؤها، ولا تسرّب أيّ تخصيص عند الفشل أو الإلغاء.

## تقييم الأداء

${ ./bench.md }

## الميزات الأساسية

- التسليم لا يُبقي على تَكَلُيف: الرمز يحمل ملكية الكتلة كاملةً، ولا توجد مراجع معلقة خلال استخدام النواة.
- ثبات العنوان: تُرفَع الأحمال المضمَّنة إلى كتلة مشتركة قبل تسليمها للنواة، ونقل الرمز لا يُبطل المؤشر.
- عرض مضغوط: تُحفَظ الإزاحات بـ `u32`، والتقطيع المتكرر لا يستدعي تخصيصاً جديداً。
- عدّادات غير ذرّية: داخل النواة الواحدة تُدار أعداد المُلّاك بأعداد صحيحة عادية، ما يتجنّب الأوامر الذرّية.
- مِلّاك مُدمَج قابل للتغيير: `LocalBufMut` يستخدم `Backing` مُوسَّمًا لضغط «الخصّيص الخام» و«الترويسة المُشارَكة» في 32 بايت، فلم يعد استرداد الحدّ الأمامي يتطلّب حقل عنوان أساس منفصلًا.
- تجميد بخصيص واحد: `LocalBufMut::with_shared_cap` يخصص الترويسة والحمولة مباشرة، ثم `freeze` يُورّد الترويسة القائمة فقط، مما يُوفّر تخصيصًا ثانيًا.
- إحصاء الكتل النشيطة: `BufPool::total_live_block_cnt` يُجمّع عدد الكتل المستخدمة عبر فئات الأحجام الخمس.
- تجميع صفري للنسخ: التجميد ينقل الملكية فقط، وتُستعاد الكتل عند تحرير آخر عرض لها، وتُخزَّن الرؤوس في المجمع المؤقت لإعادة الاستخدام، ولا يُخصَّص شيء في حالة التجميد المستقرة.
- مقابض مُجمَّعة مدمجة: يشغل كل من `PooledBuf` و`ManagedBuf` 24 بايت ثابتة، حيث يُدمَج الطول ومستوى الفئة وعلامة الخانة في قيمة `u32` واحدة.
- استرجاع الخامل: يُحدَّد بناءً على الحدّ الأعلى النشط، إمّا فكّ إسناد كتل الصفحات الخاملة أو التخلّص من الصفحات المقيَمة في مكانها。
- توحيد حجم الصفحة: `page_byte` يقرأ صفحة الأساس للعمليّة، و`io_align` يأخذ الأكبر من صفحة الأساس و`ALIGN_4K`، بينما `page_round_up` / `page_round_down` تُستخدَم في تخطيط كتل الصفحات ونطاقات الاسترداد؛ فلا تُعدّ صفحات Apple Silicon ذات 16 KiB صفحات 4 KiB.
- لا فُقدان للذاكرة عند الفشل: المُجمِّعات تُرجع الخطأ مع الذاكرة معاً。
- الافتراضي `no_std` + `alloc`: يُترجم حتى بدون أهداف نظام تشغيل، و`std` تضيف فقط تحويل أخطاء المكتبة القياسية.

## تخطيط الملفات

- `src/lib.rs`: تصدير الوحدات؛ جميع الأنواع العلنية مُستورَدة من جذر الحزمة。
- `src/error.rs`: `BufError` والتحويل إلى `io::Error`。
- `src/sys.rs`: استدعاءات نظام خاصة وتخزين مؤقت لحجم الصفحة، تلميح الصفحات الكبيرة، تخطيط كتل الصفحات وتحريرها، والتخلّص من الصفحات المقيمة.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` و `AlignedBuf`。
- `src/slice.rs`: `Slice` وسمات التوسيع للتقطيع في جانبي القراءة والكتابة `IoBufExt` و `IoBufMutExt`。
- `src/local/`：`LocalBuf`، `LocalBufMut` والرموز `LocalRaw`، `LocalMutRaw`.
- `src/pool/`：`BufPool`، `PoolCfg`، `PooledBuf`، `PooledRaw`، `SizeClass` و`CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` و`ManagedBuf`، لإعادة استخدام المخزّنات المؤقّتة المستلَمَة المُدارة في الخوادم الشبكيّة؛ `new` يحلّ `buf_len` إلى فئة حجم عند الإنشاء ويخزّنه مؤقتًا، و`acquire` تستدعي الكتلة مباشرة من تلك الفئة، وتُبلّغ عن عدم الدعم عند تجاوز الفئة القصوى.
- `src/comb.rs`: أربع سمات مُجمِّعات، بالإضافة إلى `copy_managed` و `copy_managed_pooled`。
- `examples/buf_basic.rs`: عرض كامل قابل للتشغيل。

## الاستخدام والواجهة

```rust
//! تجسيد `hio_buf` الأساسي: تخزين مُحاذاة ومُشاهدات مُدمجة،
//! مِلّاك محلي غير ذرّي، مُجمّع كتل صفحات مُحاذاة للصفحة،
//! بالإضافة إلى مُجمّع تدفّق بنظام الاستعارة، كلّه يقيده مُنفّذ ملفّ واحد بسيط على محاكاة نقل مُجزّأ.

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

/// يقود `fut` إلى الاكتمال على الخيط الحالي.
///
/// كل نقل محاكى أدناه ينتهي دون انتظار استيقاظ، حلقة عمل نشطة واحدة تكفي.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// مصدر التجزئة: قراءة واحدة تُسلّم على الأكثر `frag` بايت.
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
    // SAFETY: النسخ أدناه يهيّئ بالضبط النطاق `0..take`، ثم يُنشِر `set_len` النطاق نفسه.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: من الموضع `pos` في الحمولة هناك `take` بايت قابل للقراءة،
    // والمخزّن الهدف يستوعب `buf_cap()` بايت قابلًا للكتابة.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: النسخ أعلاه حقّنت بالضبط `take` بايت الأولى.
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

/// وجهة التجزئة: كتابة واحدة تستقبل على الأكثر `frag` بايت.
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
      // SAFETY: بعد التقسيم كل مخزّن ذاتي يقابل بندًا صالحًا في الجدول،
      // ولا يزال `take` يقع ضمن نطاق القراءة القابل.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` هو الرمز الوحيد غير المُستعاد في هذه الاستدعاءة.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// مصدر مُدار: `fill_buf` تستعر نافذة تصل إلى `frag` بايت.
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
  // تخزين مُحاذاة ومُشاهدات مُدمجة. `slice_mut` تفتح نافذة كتابة،
  // `read_exact` تملؤها، `into_inner` تعيد الملكية، ثم `slice`
  // تقرأ بادئة مهيّأة دون تخصيص ثانٍ.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // دمج مخزّنين ذاتيين في متجه تشتّت-تجميع واحد لاستدعاء واحد.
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

  // ملكية محليّة. بادئة مُجمّدة وذيل مُجمّد يشاركان التخصيص نفسه،
  // المقاطع لا تُنتج نسخًا، والكتلة تُستردّ عندما تصبح ملّكًا وحيدًا.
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

  // مُجمّع كتل الصفحات. استخراج كتلة من أصغر فئة مناسبة، ملؤها بقراءة مُجزّأة وتجميدها دون نسخ؛
  // عند تخريب المُشاهدة المُجمّدة تُعاد الكتلة، ومنطقة الكتل الخاملة تُفكّ تخطيطها عند التقليم التالي.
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

  // مُجمّع بنظام الاستعارة. `read_exact` تملأ مصدر التجزئة، `write_all` تصفّي وجهة التجزئة،
  // `copy_managed_pooled` تدع نافذة القارئ المُدار تمرّ عبر الكتلة المُجمّعة نفسها.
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

للاطلاع على عرض تشغيلي كامل، راجع [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## الواجهة

### تخزين محاذاة

عنوان بداية `AlignedBuf` محاذاة إلى `ALIGN_4K` (4096 بايت)؛ البنية تشغل 24 بايتاً للكتابة والقراءة المباشرة؛ تملك التخصيص بالكامل حصرياً، يمكن نقلها بين الخيوط، لكنها لا تشارك بايتات قابلة للكتابة。

- `try_with_cap` / `with_cap`: تخصص `cap` بايتاً بالطول المرئي صفراً؛ عند تعذّر التمثيل بالبنية، يعيد الأول `BufError::CapOverflow` ويهبط الثاني مباشرةً。
- `with_zeroed`: تخصص `cap` بايتاً وتُصفِّر تهيئتها؛ الطول المرئي يساوي السعة。
- `from_slice`: تخصص وتُنسخ `src`؛ الطول المرئي يساوي طول المقتطع。
- `cap` / `len` / `is_empty`: السعة، الطول المرئي، والتحقق من الفراغ。
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: عنوان أول بايت والسُحْبة المرئية。
- `clear` / `truncate` / `set_len`: تُخفي جميع البايتات، أو تُقصّ البيانات، أو تعدّل الطول المرئي؛ وتُعدّ `set_len` غير آمنة (`unsafe`)، إذ يجب على المستدعي ضمان ألّا يتجاوز الطول الجديد السعة المتاحة.

القيمة الفارغة تستخدم مؤشراً معلقاً عند العنوان `ALIGN_4K`؛ مقتطع الطول صفراً ما زال صالحاً. `Deref` و `AsRef` و `AsMut` جميعها تُشير إلى السُحْبة المرئية. رمز `IoBuf` هو العنوان والسعة والطول، و `IoBufMut` يُسلّم النواة السعة الكاملة أيضاً。

### عرض مضغوط

`Slice<B>` يحفظ `start..end` فوق المخزّن الأساسي، والإزاحتان مضغوطتان في `u32`، و`Slice<Vec<u8>>` على أهداف 64 بايت يكون 32 بايت بالضبط، وعلى أهداف 32 بايت 20 بايت، والقطع المتكرر لا يخصص.

- `Slice::new` / `new_mut`: يفحص النطاق مقابل السُحْبة المُهيَّأة والسعة القابلة للكتابة على التوالي؛ تجاوز النطاق يعيد `BufError::SliceOutOfBound`، وعدم احتواء إزاحة النهاية في `u32` يعيد `CapOverflow`。
- `into_inner` / `as_inner` / `as_inner_mut`: استرجاع أو استعارة المُلّاك؛ الأخيران يُخرجان من العرض。
- `start` / `end` / `range`: الإزاحات المطلقة للعرض داخل الذاكرة المخزّنة الأساس。
- `flatten`: دمج طبقتين من المُشاهدات في طبقة واحدة، والإزاحة نسبةً إلى المخزّن الخارجي.
- `IoBufExt::try_slice` / `slice`: يُنتج عرضاً من كل ذاكرة مخزّنة للقراءة فقط؛ `slice` يهبط عند تجاوز النطاق。
- `IoBufMutExt::try_slice_mut` / `slice_mut`: يُنتج عرضاً قابلاً للكتابة من كل ذاكرة مخزّنة قابلة للكتابة。

`Slice` يتحقق `IoBuf` و `IoBufMut` و `SetLen`: عند التفكيك يُزاح العنوان الأساس إلى بداية الجزء المرئي، والرمز يحمل التخصيص كاملاً، وعند إعادة البناء يُستعاد العرض نفسه من الرمز。

### متجه مزدوج

`IoPair<A, B>` زوج من ذاكرتين مخزّنتين بحقول علنية؛ استدعاء واحد يُقدّم المقطعين معاً。

- `new` / `into_inner`: تغليف المُلّاكين واسترجاعهما。
- `IoVecBuf`: `vec_len` ثابت عند 2، و `total_len` مجموع الطولين المُهيَّئين، و `into_raw_vec` يكتب بحدّ أقصى خانتين。
- `IoVecBufMut`: `total_cap` مجموع سعتي المذاكرتين، و `into_raw_mut_vec` يكتب بحدّ أقصى خانيتين قابلتين للكتابة، و `set_vec_len` يملأ المقطع الأول قبل تخصيص الثاني。

بعد تفكيك الذاكرة الأولى، يحمل الحارس الرمز؛ لو هبط التفكيك الثاني، يُعيد الحارس الأول إلى حالته — لا تسريب ولا تحرير مكرر。

### ملكية محلية

`LocalBuf` و `LocalBufMut` تنتمي لنواة واحدة فقط؛ عدّاد المراجع في `Cell<u32>`، والأنواع موسَّمة كغير `Send` وغير `Sync`。

`LocalBuf` لها ثلاث طرق تخزين: الحمولات التي لا تتجاوز `INLINE_CAP` (23 بايت) تُخزَّن داخل القيمة؛ والحمولات الساكنة تستعير `&'static [u8]`؛ والحمولات الأكبر تُوضَع في كتلة مشتركة. للكتلة المشتركة رأسان: الرأس العادي يضع `RcShared` بحجم 16 بايت والحمولة في التخصيص نفسه، أما الرأس المنفصل `DetachedShared` فيُخصَّص منفردًا ويشير إلى كتلة خام بحجم مطابق تمامًا. `LocalBuf` وحدها تُنفِّذ `Clone`: تُنسَخ الحمولة المضمَّنة بايتًا بايتًا، وتُشارَك الحمولة الساكنة، وتُزاد الكتلة المشتركة بمقدار واحد.

`LocalBuf` تُنفِّذ `Deref<Target = [u8]>` و`AsRef<[u8]>`، بينما تضيف `LocalBufMut` كذلك `DerefMut` و`AsMut<[u8]>`.

- `INLINE_CAP`: الحد الأعلى للحمولة المضمَّنة، ثابت قيمته 23.
- `new` / `from_static`: القيمة الفارغة لا تخصص، والحمولة الثابتة لا تُنسخ。
- `copy_from_slice`: تنسخ الحمولة إلى قيمة مضمّنة أو كتلة مشتركة عادية.
- `from_vec`: تُنسخ الحمولة التي لا تتجاوز `INLINE_CAP` داخل القيمة؛ أما الحمولات الأكبر فتتولى مباشرةً تخصيص `Vec` في الكومة، دون نسخ أو إعادة تخصيص؛ ويُعالَج المتجه الفارغ بمسار النسخ العادي ويُحرَّر تلقائيًا.
- `len` / `is_empty` / `as_slice`: البايتات المرئية。
- `slice`: الحمولة المضمَّنة تُنسخ إلى قيمة مضمَّنة جديدة；الثابتة والمشاركة تُشارَك بنسخة صفرية، والمشاركة تزداد إحداً ثم يتقدّم المؤشر。
- `split_to` / `split_off`: تقسيم البايتات المرئية إلى قسمين عند المواضع المحددة؛ الكتلة المشتركة تزداد مراجعها ويتحرك المؤشر فقط، والحمولة المضمَّنة تُنسخ في مكانها。
- `try_into_mut`: لا ينجح إلا إذا كانت الحمولة كتلة مشتركة عادية أو كتلة ذات ترويسة منفصلة وكان `ref_cnt == 1`؛ أما الحمولة المضمّنة أو الثابتة، أو التي ما زال لها مالكون آخرون، والكتل المخصصة من المجمع، فتُعاد كما هي. وتنفصل الكتلة ذات الترويسة المنفصلة عن ترويستها أيضًا، وتُستعاد، استنادًا إلى العنوان الأساسي الأصلي وسعته، بوصفها مخزنًا مؤقتًا قابلًا للكتابة بلا ترويسة. وعند النجاح، إذا كان `len > 0`، تكون المنطقة الممتدة من `ptr` إلى نهاية الكتلة كلها قابلة للكتابة؛ وإذا كان `len == 0`، فتُسترد البادئة مباشرةً.

`IoBuf::into_raw` لـ `LocalBuf`: يرفع الحمولة المضمَّنة غير الفارغة إلى كتلة مشتركة أولاً؛ نقل الرمز لا يُبطل العنوان المسلَّم للنواة. المضمَّنة الفارغة تُعيد عنواناً معلقاً بطول صفري. الرمز `LocalRaw` يحمل القيمة الأصلية كاملةً، و `from_raw` يستعيدها مباشرةً。

`LocalBufMut` لا يوفّر مسارًا مضمّنًا، ولا يطبّق `Clone`: تخصّص `with_cap` عندما `cap > 0` كتلة خام بلا ترويسة حجمها `cap` بايت بالضبط مباشرةً، دون إضافة أي ترويسة، ولذلك يصيب طلب 4 KiB فئة الحجم 4 KiB في المخصّص بدقة؛ وعندما `cap == 0` لا تخصّص شيئًا مثل `new`. وعند إتلاف قيمة مملوكة انفراديًا، تُحرَّر الكتلة الخام مباشرةً.

- `new` / `with_cap` / `with_shared_cap`: إنشاء قيمة فارغة، أو تخصيص كتلة خام بحجم `cap` بايت بالضبط، أو تخصيص الرأس المشترك والحمولة دفعةً واحدة، لتسليمهما مباشرةً إلى `freeze` لاحقًا.
- `len` / `cap` / `is_empty` / `remaining_mut`: الطول المرئي، السعة، التحقق من الفراغ، والمتبقي القابل للكتابة。
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: قراءة وكتابة البايتات المرئية وتعديل الطول؛ `set_len` غير آمن。
- `clear`: تخفي جميع البايتات، وعندما تكون مملوكة لمالك وحيد تُعيد احتساب البادئة التي أصبحت خالية في بداية الكتلة ضمن السعة؛ أما الكتلة ذات الترويسة المنفصلة فتنفصل عن ترويستها أيضًا وتعود إلى حالة بلا ترويسة.
- `reserve`: لا تخصّص شيئًا إذا كانت السعة المتبقية كافية؛ وإذا كانت مملوكة لمالك وحيد وكانت الكتلة بأكملها تكفي، فتنقل البادئة إلى بداية الكتلة وتسترد البادئة؛ وإلا فتخصّص كتلة خام جديدة، وتجعل سعتها أكبر قيمة من بين `len + additional` و`GROW_MIN` (64) وضعف السعة القديمة، ثم تنسخ البادئة.
- `put_slice` / `put_u8`: تضمن المساحة أولاً ثم تُضيف。
- `split_to_frozen` / `freeze`: تُجمّدان أول `at` بايت أو المقطع بأكمله في `LocalBuf` للقراءة فقط، بحيث تتشاركان مع القيمة المتغيرة الكتلة نفسها دون تداخل النطاقين؛ وعند مشاركة كتلة بلا ترويسة لأول مرة، تُضاف إليها ترويسة منفصلة، أما `freeze` فتنسخ الحمولة التي لا تتجاوز `INLINE_CAP` داخل القيمة بدلًا من ذلك وتحرّر الكتلة الخام.

`LocalMutRaw` هو الرمز المسلَّم للنواة؛ `into_raw` لـ `LocalBufMut` يُسلّم البادئة المرئية، و `into_raw_mut` يُسلّم السعة الكاملة。

### حجم الصفحة والمحاذاة

`ALIGN_4K` (4096) ليس سوى أقل محاذاة لإدخال/إخراج مباشر، ولا يساوي صفحة الأساس في النواة: صفحة الأساس في Apple Silicon هي 16 KiB، وبعض Linux على arm64 هي 64 KiB. يجب حساب طول تخطيط `PageArena`، ونطاق الاسترداد في `discard_range`، وإزاحة `F_NOCACHE`/الكتابة المباشرة في الخوادم على أساس صفحة الأساس.

- `page_byte`: صفحة الأساس لعمليّة التشغيل الحالي، على Unix تُستنتج عبر `sysconf(_SC_PAGESIZE)`؛ عند `feature = "std"` يُخزَّن مؤقتًا مرة واحدة عبر `OnceLock`، وعند البناء `no_std + alloc` يُستعلم كل مرة دون استخدام `OnceLock`؛ وينحدر Windows وMiri والعمق العاري إلى `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`، تُستخدم هذه الحُبيبة الموحّدة لإدخال/إخراج مباشر ونقل غير مُخزّن مؤقتًا على مستوى المُصفِف.
- `page_round_up` / `page_round_down`: تقريب الطول لأعلى/أسفل إلى صفحات أساس كاملة؛ عند تجاوز التقريب لأعلى يُشبّع إلى `usize::MAX`، وعند الحاجة إلى تخصيص لا يزال فحص التخطيط يرفض.
- `PageArena`: `try_new` يُقرّب السعة لأعلى إلى صفحات أساس كاملة، و`len` دائمًا مضاعف كامل لصفحة الأساس؛ `discard_range` تنكمش داخليًا فقط إلى صفحات أساس كاملة، فلا يُخطئ النطاق المُتجاوز للصفحة على بيانات صفحات فرعيّة حيّة.

### حوض كتل الصفحات

`SizeClass` خمس فئات حجم كتل، و `CLASS_CNT` يساوي 5。

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` هي 1 و 2 و 4 و 16 و 64 ك.ب. على التوالي。
- `block_per_arena`: الفئات الثلاث الأولى لكل منطقة صفحات 64 كتلة، `K16` لها 32 كتلة، و `K64` لها 16 كتلة。
- `arena_byte_len`: حجم الكتلة × عدد الكتل، دائماً مضاعف صحيح من 4 ك.ب.
- `for_size`: أصغر فئة تستوعب الحجم المعطى؛ يعيد `None` للصفر أو ما يتجاوز 64 ك.ب.

`PoolCfg` يصف استراتيجية الاسترجاع؛ `new` افتراضياً لا يحتفظ بمناطق الصفحات، ولا يسترجع إلا بعد ضربتين خاليتين متتاليتين。

- `with_min_keep_arena` / `min_keep_arena`: الحدّ الأدنى لعدد مناطق الصفحات المُحتفاة بها لكل فئة عند الخمول。
- `with_idle_tick_min` / `idle_tick_min`: عدد الضربات الخالية المتتالية قبل السماح بالاسترجاع。

يحتفظ `BufPool` داخل النواة الواحدة بخمس فئات من مناطق كتل الصفحات، وتُربط كل منطقة مباشرةً بالنواة، وتُحزَم حالات الكتل في خرائط بتية من النوع `u64`: تُضمَّن بتات الإتاحة لأول 64 منطقة من مناطق كتل الصفحات في الحاوية، بينما توضع بتات المناطق الإضافية في خريطة بتية تكميلية. وتتبع عمليتا التخصيص والإرجاع مسارات ساخنة مضمّنة؛ وعند الإرجاع، لا يُكتب بت الإتاحة إلا إذا انتقلت منطقة كتل الصفحات من الامتلاء التام إلى احتواء كتلة حرة، ولا تُلمَس الخريطة البتية في بقية الحالات. توضع حالة الحاوية في `UnsafeCell`، ولا تحصل كل عملية على استعارة حصرية إلا مرة واحدة داخل الاستدعاء نفسه وتنهيها فورًا، وبذلك لا تنشأ تعارضات في الاستعارة، ولا تُتكبَّد كلفة فحوص `RefCell` أثناء التشغيل؛ ويوضع `handle_cnt` في أول حقول البنية، ويتشارك أول سطر لذاكرة التخزين المؤقت مع عدّاد `Rc` والحقول الساخنة للحاوية الأولى، ويقرأه مسار الإرجاع أولًا، ثم يقرر ما إذا كان سيلمس حالة الفراغ.

- `new` / `with_cfg` / `cfg`: إنشاء الحوض وقراءة أو ضبط الاستراتيجية。
- `alloc` / `alloc_for`: استدانة كتلة من الفئة المحددة أو أصغر فئة تستوعب الحجم؛ الثاني يعيد `None` للصفر أو الأحجام الضخمة。
- `trim_idle_rss`: تستقبل قراءات نانو ثانية متزايدة، وتقدّر المستوى المرتفع بمتوسط متحرّك مرجّح أُسيٍّ قائم على أعداد صحيحة؛ ثم تزيل تعيين مناطق كتل الصفحات الخاملة أو تتخلّص من الصفحات المقيمة في الموقع، مع تحرير الرؤوس المجمَّدة المخزَّنة مؤقتًا، وتُرجع عدد الموارد المستعادة.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: الكتل النشطة في طبقة واحدة أو في جميعها، ومنطقة كتل الصفحات المعيَّنة، وعدد البايتات المعيَّنة.
- النسخة تُزيد عدّاد المقبض فقط؛ عند تحرير آخر مقبض، مناطق الصفحات الخالية تماماً تُفكّ إسنادها فوراً، والمُتعبة تُحرَّر ذاتياً عند إرجاع آخر كتلة。
- `PoolInner` ينّفذ `ReclaimHook`، وتُمرَّر `on_reclaim` في `BufPool` إلى `trim_idle_rss`؛ ومعيار `has_reclaim` متّسق مع هامش الحالة المستقرة لـ `trim_idle_rss`، فلا تُحتسب كتل الصفحات في الحالة المستقرة التي أُخلِيَت منها الصفحات الدائمة قابلةً للاسترداد، ويمكن لدورة الخمول أن تنام لفترات طويلة.
- `reclaim_weak`: يُرجع `Weak<dyn ReclaimHook>` مرتبَطًا بحالة المُجمّع المُشارَكة. يبقى الخطّاف حيًّا مع منطقة كتل الصفحات، فلا حاجة عند تسجيل خطّاف الاسترداد أن يُحتفظ بـ`Rc<BufPool>` يوجد فقط من أجل `Weak`.

`PooledBuf` كتلة قابلة للكتابة مُستدانة؛ التحرير أو التجميد أو تحرير الرمز يُرجع الكتلة إلى منطقة الصفحات。

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: الطول المرئي، حجم الكتلة، الفئة، وتعديل الطول。
- `as_slice` / `as_mut_slice` / `set_len`: البايتات المرئية وتعديل الطول غير الآمن。
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: توفر عرضًا غير مهيّأ للكتلة بأكملها وعنوانَ البايت الأول، ولا تتأثر بقصر `len`؛ فالمستدعي الذي يحتفظ بمساحة headroom/tailroom يستطيع، حتى عندما يكون `len` صفرًا، الوصول مباشرةً إلى أي إزاحة من دون الحاجة إلى تخزين العنوان الأساسي مؤقتًا. وتُعدّ `as_uninit_mut` طريقة غير آمنة (`unsafe`)، إذ يجب على المستدعي ضمان بقاء البادئة المرئية مهيّأة.
- `open_mut`：توسيع الطول المرئي إلى `offset + need` عند الحاجة وإرجاع شريحة قابلة للكتابة، مع تخطي التصفير المتكرر للكتل المُهَيَّأة بالكامل مسبقًا؛ ولا يُملَأ صفرًا الجزء غير المكتوب في نهاية الترتيب عند الحاجة إلّا في حال تَلَفّ دلالة الكتلة الكاملة سابقًا عبر عرض غير مُهَيَّأ.
- `freeze`: تجمّد البايتات المرئية وتحوّلها إلى `LocalBuf`، مع استبدال الرأس برأس كتلة يتضمن دالة استرجاع مخصّصة للتحرير؛ ويُستخرج الرأس من ذاكرة المجمع المؤقتة، ثم يُعاد ويُخزَّن عند تدمير آخر عرض له؛ وفي الحالة المستقرة لا يُخصَّص شيء عند التجميد أو التحرير. وحتى لو أُحرِقت جميع مقابض المجمع، ستُعاد الكتل إلى مناطق كتل الصفحات الصحيحة، بينما تُعاد القيم الفارغة مباشرةً.
- يتحقق `IoBuf` و `IoBufMut` و `SetLen`؛ الرمز `PooledRaw` يحمل الكتلة كاملةً。

### المُجمِّعات

`ReadRentExt` و `WriteRentExt` و `ReadAtRentExt` و `WriteAtRentExt` تُنفَّذ تلقائياً لكل تدفقاتها المقابلة، تعيد `impl Future` أصلياً دون تَصَفُّير。

- `read_exact`: تملأ النطاق `0..buf_cap()` بالكامل؛ وفي الجولة الأولى تسلّم المخزن المؤقت إلى الدفق مباشرةً دون تغليفه بـ`Slice`، وتعود فور امتلائه، ولا تدخل حلقة المتابعة إلا عند حدوث قراءة جزئية أو `Interrupted`؛ وتنجح مباشرةً إذا كانت السعة صفرًا، وترفض قبل التسليم ما يتجاوز `u32::MAX`؛ وإذا انتهى المصدر قبل الأوان أبلغت عن `UnexpectedEof`، وإذا قلّص الدفق المخزن المؤقت أبلغت عن `InvalidData`.
- `write_all`: تكتب البادئة المهيأة بأكملها؛ وفي الجولة الأولى تسلّم المخزن المؤقت مباشرةً أيضًا، وتعود إذا كُتب دفعةً واحدة؛ وإذا لم يقبل المستلِم أي بايت، أبلغت عن `WriteZero`.
- `write_vec_all`: يكتب المتجه كاملًا حسب `total_len`، وبعد الكتابة الجزئية يُخفي المؤشّر الداخليّ البايتات المقبولة، والجولة التالية تستمرّ من الموضع الصحيح؛ تُرجع `(النتيجة، عدد البايتات المقبولة، المتجه الأصلي)`، وعند الفشل تُرجع البادئة المكتوبة أيضًا ليحكم المدعِي على إمكانية إعادة تشغيل المقطع كاملًا.
- `write_pair_all`: يُرسِل مقطعيَّ البيانات دفعةً واحدة عبر `IoPair`؛ فإن رفضت طبقة النقل أيَّ بايتات بـ `Unsupported` لعمليات الكتابة الانتشارية-التجميعية، انتقلت تلقائيًا إلى استدعائي `write_all` متسلسلين وأُعيدت المخازن المؤقتة الاثنتان كما هي.
- `read_exact_at`: بـ `&self`، قراءة موضعية متسلسلة من `off`؛ الإزاحة تتقدّم مع التقدم؛ جمع الإزاحات المتجاوز لـ `u64` يُبلّغ `BufError::OffsetOverflow`。
- `write_all_at`: كتابة موضعية للبادئة المُهيَّأة بالكامل باستخدام `&self`، مع السماح بكتابة متزامنة إلى مقاطع غير متقاطعة على المقبض نفسه.

عند خطأ في أيّ طريقة، تُرجع الذاكرة مع الخطأ。

### نسخ مُدار

`copy_managed` و `copy_managed_pooled` تكتب كل نافذة مُستدانة من القارئ المُدار إلى طرف الكتابة؛ النافذة تُنسخ أولاً في عتَبة مؤقتة، ثم `consume` يُقيّدها، ثم تُقدَّم الكتابة — فلا تستعرّ الكتابة المخزن الدائري للقارئ。

- كلاهما يشارك نفس الحلقة: لا يُعاد الاستحواذ إلا عند عدم كفاية سعة التخزين المؤقت للنافذة الحاليّة، وإلا يُعاد الاستخدام؛ النافذة أولًا تُنسخ خامًا إلى التخزين المؤقت وتُنفّذ `set_len`، ثم تُستبعد بـ`consume`.
- `copy_managed`: الجولة الأولى تخصّص تخزينًا مؤقتًا بحجم 64 KB ثابت بلا ترويسة `LocalBufMut`.
- `copy_managed_pooled`: الفترة الأولى تأخذ أصغر كتلة تستوعب حجم النافذة من الحوض؛ عند تضخم النافذة تصعد حتى `K64`، تجاوز كل الفئات يُبلّغ `InvalidInput`؛ كتلة العتبة من الحوض وتُرجع مباشرةً عند الفشل أو الإلغاء。
- كلاهما يعيد إجمالي البايتات المقبولة في طرف الكتابة؛ تجاوز العدّ لـ `u64` يُبلّغ `InvalidData`。

الفرق بينهما فقط في مصدر العتبة: الأول يبني كتلة تخصيمية ذاتية، والثاني يعيد استخدام كتل الحوض。

### الميزات والتحكم بالتجميع

`std` مُفعّلة افتراضيًا؛ عند تعطيلها يُجمّع بـ`#![no_std]` + `alloc`، ويصبح متاحًا على أهداف بلا نظام تشغيل مثل `aarch64-unknown-none` و`x86_64-unknown-none`.

- `default = ["std"]`: يحافظ على سلوك المُضيف دون تغيير.
- `std`: تضيف فقط التحويل إلى `std::io::Error`، مع تمرير `hio_trait/std` و`thiserror/std` كما هي.
- اعتماد `libc` على Unix يُعطّل ميزات افتراضية، فيصبح بناء `#![no_std]` بـ`--no-default-features` متاحًا.

بدون `std`، لا يزال `BufError` يمكن تحويله إلى `hio_trait::IoError`، فقط تحويل `std::io::Error` مُتحكَم به. تخصيص كتل الصفحات على الأهداف العارية عبر مُخصّص عام `alloc_zeroed`، والتحرير عبر `dealloc`، و`discard_chunk` تُرجع `false`.

### الأخطاء

لـ`BufError` ثلاثة متغيّرات: `CapOverflow { cap }` و`SliceOutOfBound { start, end, limit }` و`OffsetOverflow { off, delta }`. عند تفعيل `std` يُحوَّل إلى `io::Error` موحّدًا إلى `InvalidInput`؛ وفي أيّ تركيبة ميزات يمكن تحويله إلى `hio_trait::IoError`.

## تفاصيل تقييم الأداء

${ ./bench/detail.md }
