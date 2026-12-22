# hio_buf

`hio` runtime को buffer foundational layer हो, जसले single-core event loop का लागि aligned storage, compact view, non-atomic local ownership, page-aligned page block pool, र boxing-free read/write combinator प्रदान गर्छ।

Completion-style read/write call मा kernel ले buffer राख्ने अवधिमा user-space ले exclusive pointer छोड्न पाउँदैन, call फर्केपछि buffer लाई उही रूपमा फिर्ता गर्नुपर्छ।`hio_buf` ले यी constraints लाई type मा fixed गर्छ: address ले lifecycle भित्र stable रहन्छ, ownership पूरा गरी hand over गरेर rebuild हुन्छ, failure वा cancellation दुवैमा allocation leak हुँदैन।

## प्रदर्शन मूल्याङ्कन

${ ./bench.md }

## मुख्य विशेषताहरू

- हस्तान्तरणमा एल्ययास नछाड्ने: टोकनले सम्पूर्ण ब्लक ओनरसुधे राख्छ, इनरन प्रयोग कालावधिमा ड्याङ्गल रेफरेन्स हुँदैन।
- एड्रेस स्थिरता: इनलाइन पेइलोडलाई इनरनमा दिनुअगावै शेयर्ड ब्लकमा प्लस गरिन्छ, टोकन सारिए पनि पोइन्टर ब्याड हुँदैन।
- कम्प्याक्ट व्यू: अफसेट `u32` मा राखिन्छ, दोहोरो खण्डनमा पुनः एलोकसन हुँदैन।
- गैर-एटमिक काउन्ट: सिंगल कोरभित्र साधारण इन्टिजर्सले ओनर संख्या राख्छ, एटमिक इन्स्ट्रक्सन चाहिँदैन।
- Compact mutable owner: `LocalBufMut` ले tagged `Backing` को प्रयोग गरेर "raw allocation" र "shared header" लाई 32 byte भित्र compress गर्छ, front reclaim को लागि अलग base address field आवश्यक पर्दैन।
- Single allocation freeze: `LocalBufMut::with_shared_cap` ले header र payload सिधा allocation गर्छ, त्यसपछि `freeze` ले बनेको header मात्र hand over गर्छ, दोस्रो allocation बाँछिन्छ।
- Active block statistics: `BufPool::total_live_block_cnt` ले पँच size class का in-use block संख्या aggregate गर्छ।
- पुलिङ ज़ीरो-कपी: फ्रिज गर्दा केवल स्वामित्व हस्तान्तरण हुन्छ, ब्लक अन्तिम भ्यु नष्ट हुँदा फिर्ता हुन्छ, हेडर पूलभित्र क्यास गरेर पुनःप्रयोग गरिन्छ, र स्थिर अवस्थामा फ्रिज गर्दा कुनै आवंटन हुँदैन।
- कम्प्याक्ट पूलिङ ह्यान्डल: `PooledBuf` र `ManagedBuf` स्थिर 24 बाइटका हुन्छन्, जसमा लम्बाइ, डिस्ट्रिब्युसन स्तर र स्लट चिह्नलाई एउटै `u32` भित्र राखिन्छ।
- आइडल रिकभर: सक्रिय हाई-वाटरमार्कले अनम्याप गर्न वा रेसिडन्ट पेज इन-प्लेसमा खाली गर्न निर्णय गर्छ।
- Page size uniformity: `page_byte` ले process base page पढ्छ, `io_align` ले base page र `ALIGN_4K` को larger मान लिन्छ, `page_round_up` / `page_round_down` page block mapping र reclaim span का लागि प्रयोग हुन्छ; Apple Silicon का 16 KiB page लाई 4 KiB भनिन्छैन।
- असफलतामा बफर नगुमाउने: कम्बाइनरले त्रुटि र बफर दुवै फिर्ता गर्छ।
- Default `no_std` + `alloc`: OS-less target मा पनि compile हुन्छ, `std` ले standard library error conversion मात्र append गर्छ।

## फाइल लेआउट

- `src/lib.rs`: मोड्युल एक्सपोर्ट, सबै सब्लिक टाइपहरू crate root बाट इम्पोर्ट गरिन्छ।
- `src/error.rs`: `BufError` र `io::Error` मा कन्भर्सन।
- `src/sys.rs`: private syscall र page size cache, large page hint, page block mapping र release, resident page discard।
- `src/raw.rs`: `IoPair`।
- `src/aligned.rs`: `ALIGN_4K` र `AlignedBuf`।
- `src/slice.rs`: `Slice` र रिड/राइट दुवै तर्फको खण्डन एक्सटension ट्रेट `IoBufExt`, `IoBufMutExt`।
- `src/local/`:`LocalBuf`, `LocalBufMut` तथा टोकन `LocalRaw`, `LocalMutRaw`।
- `src/pool/`:`BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` तथा `CLASS_CNT`।
- `src/managed.rs`: `ManagedBufPool` र `ManagedBuf`, network backend का managed receive buffer reuse का लागि; `new` ले construct गर्दा `buf_len` लाई size class मा resolve गरी cache गर्छ, `acquire` ले त्यो tier बाट सिधा block borrow गर्छ, maximum tier भन्दा माथि जाँदा unsupported report गर्छ।
- `src/comb.rs`: चार कम्बाइनर ट्रेट, र `copy_managed` र `copy_managed_pooled`।
- `examples/buf_basic.rs`: पूरा चलाउन सकिने देमो।

## प्रयोग र इन्टरफेस

```rust
//! `hio_buf` को core walk-through: aligned storage र compact view, non-atomic local ownership,
//! page-aligned page block pool, र rental-style stream combinator,
//! सबै fragmented simulated transmission मा simple single-file executor ले driven।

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

/// Current thread मा `fut` लाई completion पसि drive गर्छ।
///
/// तलका simulated transmission मध्ये एउटैपनि wakeup wait गरेर ending हुँदैन, एउटा busy loop पर्याप्त।
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragment source: single `read` ले अधिकतम `frag` byte hand over गर्छ।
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
    // SAFETY: तलको प्रतिलिपिले ठ्याक्कै `0..take` लाई इनिसियलाइज गर्छ, र `set_len` ले त्यही दायरालाई पब्लिस गर्छ।
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: Payload भित्र `pos` बाट सुरु गरी `take` readable bytes छ,
    // target buffer ले `buf_cap()` writable bytes राख्छ।
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: माथिको copy ले पहिलो `take` byte exact initialize गर्छ।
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

/// Fragment destination: single `write` ले अधिकतम `frag` byte receive गर्छ।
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
      // SAFETY: Split पश्चात each owned buffer ले valid entry सँग correspond गर्छ,
      // `take` अझै readable range भित्र रहन्छ।
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` यो call मा unique unrestored token हो।
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: `fill_buf` ले अधिकतम `frag` byte को window lend गर्छ।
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
  // Aligned storage र compact view। `slice_mut` ले writable window open गर्छ,
  // `read_exact` ले fill गर्छ, `into_inner` ले ownership return गर्छ, त्यसपछि `slice`
  // initialized prefix पढ्छ, दोस्रो allocation हुँदैन।
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // दुई owned buffer लाई एउटा scatter-gather vector मा merge गरिन्छ, single call का लागि।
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

  // Local ownership। Frozen prefix र frozen tail ले same allocation share गर्छ,
  // slice ले copy उत्पन्न गर्दैन, block unique owner बन्योपछि reclaim हुन्छ।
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

  // Page block pool। Minimum suitable tier को एउटा block लिन्छ, fragment read ले fill गरी copy-free freeze;
  // frozen view drop हुँदा block return हुन्छ, idle page block area next trim मा unmap हुन्छ।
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

  // Rental-style combinator। `read_exact` ले fragment source fill गर्छ, `write_all` ले fragment destination drain गर्छ,
  // `copy_managed_pooled` ले managed reader को window ले same pooled block मा flow गर्छ।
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

पूर्ण रूपमा चल्ने प्रदर्शनका लागि [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) हेर्नुहोस्।

## इन्टरफेस

### एलाइन स्टोरेज

`AlignedBuf` को सुरुवाती एड्रेस `ALIGN_4K` (4096 बाइट) मा एलाइन हुन्छ, स्ट्रकचर 24 बाइट घुन्छ, सिधा रिड/राइटका लागि उपयुक्त; यसले सम्पूर्ण एलोकसन एक्स्क्लुसिभ राख्छ, थ्रेड-क्रस मोभ गर्न सकिन्छ, तर रेडेबल बाइट शेयर हुँदैन।

- `try_with_cap` / `with_cap`: `cap` बाइट एलोक, देखिने लम्बाई शून्य; लेआउट रिप्रेजेन्ट गर्न नसक्दा पहिलो `BufError::CapOverflow` फर्काउँछ, दोस्रो सिधै प्यानिक गर्छ।
- `with_zeroed`: `cap` बाइट एलोक र ज़ेरो-इनिशियलाइज, देखिने लम्बाई क्षमता बराबर।
- `from_slice`: एलोक र `src` कपी, देखिने लम्बाई स्लाइस लम्बाई बराबर।
- `cap` / `len` / `is_empty`: क्षमता, देखिने लम्बाई र खाली परीक्षण।
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: पहिलो बाइट एड्रेस र देखिने प्रिफिक्स।
- `clear` / `truncate` / `set_len`: सबै बाइटहरू लुकाउने, ट्रङ्केट गर्ने र दृश्यमान लम्बाइ समायोजन गर्ने; `set_len` `unsafe` हो, त्यसैले कलरले नयाँ लम्बाइ क्षमताभन्दा बढी नहुने सुनिश्चित गर्नुपर्छ।

खाली मानले `ALIGN_4K` एड्रेस भएको ड्याङ्गल पोइन्टर प्रयोग गर्छ, ज़ेरो-लम्बाई स्लाइस ब्युलीक हुन्छ; `Deref`, `AsRef` र `AsMut` सबै देखिने प्रिफिक्सतिर संकेत गर्छन्। `IoBuf` टोकन एड्रेस, क्षमता र लम्बाई हो, `IoBufMut`ले पूरा क्षमता इनरनमा दिन्छ।

### कम्प्याक्ट व्यू

`Slice<B>` ले underlying buffer माथि `start..end` राख्छ, दुई offset `u32` मा compress गरिन्छ, `Slice<Vec<u8>>` 64-bit target मा exact 32 byte, 32-bit target मा 20 byte, re-slicing मा allocation हुँदैन।

- `Slice::new` / `new_mut`: क्रमशः इनिसियलाइज प्रिफिक्स र रेडेबल क्षमता अनुसार रेन्ज जाँच; बाहिर `BufError::SliceOutOfBound` फर्काउँछ, अन्तिम अफसेट `u32` मा फिट नभए `CapOverflow`।
- `into_inner` / `as_inner` / `as_inner_mut`: ओनर लिने वा बोर गर्ने, पछिका दुईले व्यू बाहिर फर्काउँछन्।
- `start` / `end` / `range`: व्यूको आधार बफरमा भन्येकल्युट अफसेट।
- `flatten`: दुई layer view लाई एउटा layer मा merge गर्छ, offset outermost buffer सँग relative।
- `IoBufExt::try_slice` / `slice`: हरेक रिड-ओनली बफरबाट व्यू काट्ने, `slice` बाहिर जाँदा प्यानिक गर्छ।
- `IoBufMutExt::try_slice_mut` / `slice_mut`: हरेक रेडेबल बफरबाट रेडेबल व्यू काट्ने।

`Slice`ले `IoBuf`, `IoBufMut` र `SetLen` सम्पादन गर्छ: डिस्ट्रक्ट गर्दा आधार एड्रेसलाई देखिने सुरुभिर फार्वार्ड गर्छ, टोकनले सम्पूर्ण एलोकसन राख्छ, रिकभर गर्दा टोकनबाट समान व्यू पुनर्निर्माण हुन्छ।

### डुअल-सेगमेन्ट भेक्टर

`IoPair<A, B>` दुई बफरको टुपल हो, फिल्ड सब्लिक, एउटो कलले दुई सेगमेन्ट कम्मिट गर्न सकिन्छ।

- `new` / `into_inner`: दुई ओनर र्याप र फिर्ता लिने।
- `IoVecBuf`: `vec_len` सधैं 2, `total_len` दुई इनिसियलाइज लम्बाईको योग, `into_raw_vec` बढीमा दुई एन्ट्री लेख्छ।
- `IoVecBufMut`: `total_cap` दुई क्षमताको योग, `into_raw_mut_vec` बढीमा दुई रेडेबल एन्ट्री लेख्छ, `set_vec_len` पहिलो सेगमेन्ट भरएर दोस्रोमा एलोक गर्छ।

पहिलो बफर डिस्ट्रक्ट गर्दा पहिले गार्डले टोकन राख्छ, दोस्रो डिस्ट्रक्ट प्यानिक गर्दा गार्डले पहिलो रिस्टोर गर्छ, लीक र डुपलिकेट फ्री दुवै हुँदैन।

### लोकल ओनर

`LocalBuf` र `LocalBufMut` एउटा कोरकै हुन्छन्, रेफरेन्स काउन्ट `Cell<u32>` मा राखिन्छ, टाइप `Send` र `Sync` दुवै होइन।

`LocalBuf` मा भण्डारणका तीनवटा तरिका छन्: `INLINE_CAP` (23 बाइट) भन्दा बढी नहुने पेलोड मानभित्रै राखिन्छ; स्थिर पेलोडले `&'static [u8]` उधारो लिन्छ; ठूला पेलोड साझा ब्लकमा राखिन्छन्। साझा ब्लकका हेडर दुई प्रकारका हुन्छन्: सामान्य ब्लकले 16 बाइटको `RcShared` र पेलोडलाई एउटै आवंटनमा राख्छ, जबकि अलग हेडर `DetachedShared` छुट्टै आवंटन गरिन्छ र ठीक आकारको कच्चा ब्लकतर्फ इङ्गित गर्छ। `Clone` केवल `LocalBuf` ले मात्र कार्यान्वयन गर्छ: इनलाइन पेलोडको बाइट-बाइट प्रतिलिपि गरिन्छ, स्थिर पेलोड साझा गरिन्छ, र साझा ब्लकको सन्दर्भ गणना एकले बढाइन्छ।

`LocalBuf` ले `Deref<Target = [u8]>` र `AsRef<[u8]>` कार्यान्वयन गर्छ, जबकि `LocalBufMut` ले यसमा थप `DerefMut` र `AsMut<[u8]>` पनि कार्यान्वयन गर्छ।

- `INLINE_CAP`: इनलाइन पेलोडको अधिकतम सीमा, स्थिराङ्क मान 23।
- `new` / `from_static`: खाली मानले एलोक गर्दैन, स्टेटिक पेइलोड कपी गर्दैन।
- `copy_from_slice`：पेभार्ड इनलाइन मानमा वा सामान्य साझा ब्लकमा प्रतिलिपि गर्छ।
- `from_vec`：`INLINE_CAP` सम्मको पेभार्ड इनलाइन प्रतिलिपि गरिन्छ; ठूला पेभार्डले `Vec` को हियड एलोकेशन सिधै लिन्छ, न प्रतिलिपि हुन्छ न पुनर्-एलोकेशन; खाली भेक्टर सामान्य प्रतिलिपि जस्तै व्यवहार गरी आफैँ रिजिज गर्छ।
- `len` / `is_empty` / `as_slice`: देखिने बाइटहरू।
- `slice`: इनलाइन पेइलोड नयाँ इनलाइन भालुमा कपी; स्टेटिक र शेयर्ड ब्लक ज़ेरो-कोपी शेयर, शेयर्ड ब्लक पहिले बढाएर पोइन्टर फार्वार्ड गर्छ।
- `split_to` / `split_off`: निर्धारित स्थानमा देखिने बाइट दुईमा विभाजन, शेयर्ड ब्लकमा रेफरेन्स बढाएर पोइन्टर सार्छ, इनलाइन पेइलोड इन-प्लेस कपी गर्छ।
- `try_into_mut`：केवल तब सफल हुन्छ जब पेभार्ड सामान्य साझा ब्लक वा छुट्याइएको हेड ब्लक हो र `ref_cnt == 1` हो; इनलाइन, स्थिर, अरू स्वामिकारी भएका, र पूल्ड ब्लक सबै जस्तैै फर्केर आउँछन्। छुट्याइएको हेड ब्लकले हेडलाई पनि छुट्याउँछ र मूल बेस र क्यापिसिटी अनुसार हेडलेस लेखनयोग्य बफरमा परिवर्तन गर्छ। सफल भएमा `len > 0` मा `ptr` बाट ब्लक-अन्त्यसम्म लेखनयोग्य हुन्छ, `len == 0` मा प्रिफिक्स सिधै रिजिज गरिन्छ।

`LocalBuf` को `IoBuf::into_raw` गैर-खाली इनलाइन पेइलोडलाई पहिले शेयर्ड ब्लकमा प्लस गर्छ, टोकन सारिए पनि इनरनमा दिइएको एड्रेस ब्याड हुँदैन; खाली इनलाइनले लम्बाई शून्यको ड्याङ्गल एड्रेस फर्काउँछ। टोकन `LocalRaw`ले मूल भालु पूरा राख्छ, `from_raw` सिधै फिर्ता लिन्छ।

`LocalBufMut` मा इनलाइन पथ छैन, र `Clone` पनि कार्यान्वयन गर्दैनः `with_cap` मा `cap > 0` हुँदा ठ्याक्कै `cap` बाइटको हेडलेस बेयर ब्लक सिधै एलोकेट गर्छ, कुनै हेड थप्दैन, त्यसैले ४ KiB अनुरोधले एलोकेटरको ४ KiB साइज-क्लास ठ्याक्कै हिट गर्छ; `cap == 0` मा `new` जस्तै केही एलोकेट गर्दैन। एक्स्कलुसिभ डिस्ट्रक्टरले बेयर ब्लक सिधै रिजिज गर्छ।

- `new` / `with_cap` / `with_shared_cap`: खाली मान सिर्जना गर्छन्, ठीक `cap` बाइटको कच्चा ब्लक आवंटन गर्छन्, वा साझा हेडर र पेलोड एकैपटक आवंटन गर्छन्, ताकि पछिको `freeze` ले तिनलाई सीधै हस्तान्तरण गर्न सकोस्।
- `len` / `cap` / `is_empty` / `remaining_mut`: देखिने लम्बाई, क्षमता, खाली परीक्षण र बाँकी रेडेबल।
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: देखिने बाइटको रिड/राइट र लम्बाई समायोजन, `set_len` `unsafe` हो।
- `clear`：सबै बाइट छुपाउँछ, र यो एकमात्र स्वामी भएमा ब्लकको सुरुमा खाली भएको प्रिफिक्स क्षमतामा जोडिन्छ; छुट्याइएको हेड ब्लकले हेड पनि छुट्याउँछ, हेडलेस अवस्थामा फर्काउँछ।
- `reserve`：बाँकी क्षमता पर्याप्त भए एलोकेशन हुँदैन; एकमात्र स्वामी हो र पूरा ब्लक पुग्छ भने प्रिफिक्स ब्लकको सुरुमा सार्छ र प्रिफिक्स रिजिज गर्छ; अन्यथा नयाँ बेयर ब्लक एलोकेट गर्छ, क्षमता `len + additional`, `GROW_MIN`（६४）र पुरानो क्षमताको दुई गुण्य — यी तीनमध्ये अधिकतम लिन्छ, र प्रिफिक्स प्रतिलिपि गरिन्छ।
- `put_slice` / `put_u8`: पहिले ठाउँ सुनिश्चित गरेर थप्छ।
- `split_to_frozen` / `freeze`：पहिलो `at` बाइट वा पूरा सेगमेट रो-रिड `LocalBuf` मा फ्रिज गरिन्छ, म्युटेबल मानसँग एउटै ब्लक साझा गर्छ र रञ्ज ओभरल्याप हुँदैन; हेडलेस ब्लक पहिलो साझा गर्दा छुट्याइएको हेड थप्प हुन्छ, `freeze` ले `INLINE_CAP` भन्दा कम पेभार्डलाई इनलाइन प्रतिलिपिमार्फत बेयर ब्लक रिजिज गर्छ।

`LocalMutRaw` इनरनमा दिइने टोकन हो; `LocalBufMut` को `into_raw` ले देखिने प्रिफिक्स दिन्छ, `into_raw_mut` ले सम्पूर्ण क्षमता दिन्छ।

### Page size र alignment

`ALIGN_4K` (4096) direct I/O को minimum alignment मात्र हो, kernel base page सँग equal छैन: Apple Silicon को base page 16 KiB, केही arm64 Linux मा 64 KiB।`PageArena` को mapping length, `discard_range` को reclaim span र backend को `F_NOCACHE`/direct-write offset सबै base page मा base गरी calculate गर्नुपर्छ।

- `page_byte`: current process को base page, Unix मा `sysconf(_SC_PAGESIZE)` ले resolve गर्छ; `feature = "std"` मा `OnceLock` ले एकपटक मात्र cache गर्छ, `no_std + alloc` build मा प्रत्येक query गर्छ र `OnceLock` प्रयोग गर्दैन; Windows, Miri र bare-metal ले `ALIGN_4K` मा fallback गर्छ।
- `io_align`: `ALIGN_4K.max(page_byte())`, direct I/O र descriptor-level cache-free transfer दुवैले unified यो granularity प्रयोग गर्छ।
- `page_round_up` / `page_round_down`: length लाई full base page मा round up/down गर्छ; round up overflow मा `usize::MAX` मा saturate हुन्छ, allocation आवश्यक भए layout check ले reject गर्छ।
- `PageArena`: `try_new` ले capacity लाई full base page मा round up गर्छ, `len` सधैँ base page को integer multiple हुन्छ; `discard_range` ले inward मात्र full base page मा shrink गर्छ, cross-page range ले surviving sub-page data मा misfire हुँदैन।

### पेज ब्लक पूल

`SizeClass` पाँच ब्लक साइज टियर हो, `CLASS_CNT` 5 हुन्छ।

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` क्रमशः 1, 2, 4, 16 र 64 KB।
- `block_per_arena`: पहिलो तीन टियरमा हरेक पेज ब्लक एरिनामा 64 ब्लक, `K16` मा 32 ब्लक, `K64` मा 16 ब्लक।
- `arena_byte_len`: ब्लक साइज × ब्लक संख्या, सधैं 4KB को पूर्णांक गुणक।
- `for_size`: त्यो साइज राख्न सक्ने न्यूनतम टियर, शून्य वा 64 KB भन्दा माथि `None` फर्काउँछ।

`PoolCfg` रिकभरि स्ट्रटेजी वर्णन गर्छ, `new` ले डिफोल्ट रूपमा पेज ब्लक एरिना राख्दैन, दुई सन्तत् आइडल टिक पछि मात्र रिकभर गर्छ।

- `with_min_keep_arena` / `min_keep_arena`: हरेक टियर आइडल हुँदा कम्तीमा कति पेज ब्लक एरिना राख्ने।
- `with_idle_tick_min` / `idle_tick_min`: कति सन्तत् आइडल टिक पछि रिकभर अनुमति दिने।

`BufPool` एकल कोरमा पाँच-स्तरीको पेज-ब्लक क्षेत्र राख्छ, प्रत्येक पेज-ब्लक क्षेत्र सिधै केर्नेलबाट मैप गरिन्छ, ब्लक अवस्था `u64` बिटम्यापमा सिकिन्छः पहिलका ६४ पेज-ब्लक क्षेत्रको उपलब्ध बिट बकेटमा इनलाइन हुन्छ, थप बिटम्यापमा राखिन्छ। एलोकेशन र रिजर्न इनलाइन हट-पथ हुन्; रिजर्नमा केवल पेज-ब्लक क्षेत्र पूरा-भरेकोबाट खाली ब्लक भएमा मात्र उपलब्ध बिट लेखिन्छ, अन्य अवस्थामा बिटम्याप छुएँदैन। बकेट अवस्था `UnsafeCell` मा राखिन्छ, प्रत्येक अपरेस्यनमा एउटै कल भित्र मात्र एक पटक एक्स्कलुसिभ बोर्रो लिन्छ र तुरुन्तै समाप्त हुन्छ, त्यसैले बोर्रो-कन्फ्लिक्ट हुँदैन, न `RefCell` को रनटाइम जाँचको खर्च हुन्छ; `handle_cnt` संरचनाको पहिलो फिल्डमा राखिन्छ, `Rc` गणना र पहिलो बकेटको हट फिल्डसँग पहिलो क्यास-लाइन साझा गर्छ, रिजर्न पथले पहिले यो पढ्छ, अनि खाली अवस्था छुनुपर्ने निर्णय गर्छ।

- `new` / `with_cfg` / `cfg`: पूल बनाउने र स्ट्रटेजी पढ्ने/सेट गर्ने।
- `alloc` / `alloc_for`: निर्धारित टियर वा न्यूनतम फिट साइजको ब्लक जोड्ने, दोस्रोले शून्य र अति-ठूलो साइजका लागि `None` फर्काउँछ।
- `trim_idle_rss`: मोनोटोनिक न्यानोसेकन्ड मापन प्राप्त गरेर पूर्णाङ्क घाताङ्कीय भारित चल औसतका आधारमा उच्च जलस्तर अनुमान गर्छ, निष्क्रिय पेज ब्लक क्षेत्रको म्यापिङ हटाउँछ वा स्थायी पेजहरूलाई त्यहीँ त्याग्छ, साथै क्यास गरिएका फ्रिज गरिएका हेडरहरू रिलिज गर्छ र पुनःप्राप्त मात्रा फिर्ता गर्छ।
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: एक आकार-श्रेणीका वा सबै सक्रिय ब्लक, म्याप गरिएका पृष्ठ-ब्लक एरिना र म्याप गरिएका बाइटहरूको सङ्ख्या।
- क्लोनले सिधे काउन्ट मात्र बढाउँछ; अन्तिम सिधे बहिष्कृत हुँदा, पूरा आइडल एरिना तत्काल अनम्याप हुन्छ, बिज्यासि एरिना अन्तिम ब्लक फिर्ता हुँदा आफै फ्री हुन्छ।
- `PoolInner` ले `ReclaimHook` लागू गर्छ, `BufPool` को `on_reclaim` लाई `trim_idle_rss` मा फरवार्ड गर्छ; `has_reclaim` को निर्णय-मापदण्ड `trim_idle_rss` को स्थिर-अवस्थाको बाँकी सीमासँग मेल खान्छ, स्थिर-अवस्थामा जोगाइएका र पहिले नै त्यागिएका स्थायी पृष्ठ भएका पृष्ठ-ब्लक क्षेत्रहरू पुनःप्राप्तयोग्य मानिँदैनन्, खाली लूप लामो समयसम्म निदाएर बस्न सक्छ।
- `reclaim_weak`: shared pool state सँग bind गरिएको `Weak<dyn ReclaimHook>` return गर्छ।Hook page block arena सँग alive रहन्छ, driver ले reclaim hook register गर्दा `Weak` को लागि मात्र exists गर्नुपर्ने `Rc<BufPool>` राख्न आवश्यक पर्दैन।

`PooledBuf` जोडिएको रेडेबल ब्लक हो, डिस्ट्रक्ट, फ्रोज वा टोकन बहिष्करणले ब्लक एरिनामा फिर्ता गर्छ।

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: देखिने लम्बाई, ब्लक साइज, टियर र लम्बाई समायोजन।
- `as_slice` / `as_mut_slice` / `set_len`: देखिने बाइट र `unsafe` लम्बाई समायोजन।
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: सम्पूर्ण ब्लकका अनइनिसियलाइज्ड भ्यु र पहिलो बाइटको ठेगाना, जुन `len` द्वारा ट्रङ्केट हुँदैनन्; headroom/tailroom कायम राख्ने कलरले `len` शून्य हुँदा पनि आधार ठेगाना आफैँ क्यास नगरी कुनै पनि अफसेटमा सिधै एड्रेस गर्न सक्छन्। `as_uninit_mut` एउटा `unsafe` मेथड हो, त्यसैले कलरले दृश्यमान उपसर्गलाई इनिसियलाइज्ड अवस्थामा राख्नुपर्छ।
- `open_mut`: आवश्यकतानुसार दृश्य लम्बाइलाई `offset + need` सम्म विस्तार गर्छ र लेखन-योग्य स्लाइस फर्काउँछ; पहिले नै पूर्ण रूपमा इनिशियलाइज भइसकेका ब्लकहरूको दोहोरिने शून्यीकरणबाट बच्छ; केवल अनिनिशियलाइज भ्यू मार्फत ब्लकको अर्थ खराब भइसकेको अवस्थामा मात्र, अन्त्यमा लेखन नभएको क्षेत्रलाई आवश्यकतानुसार शून्य भर्छ।
- `freeze`: दृश्यमान बाइटहरूलाई `LocalBuf` मा फ्रिज गर्छ र हेडरलाई कस्टम रिलिज कलब्याक भएको ब्लक हेडरले प्रतिस्थापन गर्छ; हेडर पूलको क्यासबाट लिइन्छ, अन्तिम भ्यु नष्ट हुँदा फिर्ता गरेर पुनः क्यास गरिन्छ, र स्थिर अवस्थामा फ्रिज वा रिलिज गर्दा कुनै आवंटन हुँदैन। पूलका सबै ह्यान्डल रिलिज भए पनि ब्लक सही पेज ब्लक क्षेत्रमा फिर्ता हुन्छ, र खाली मान सिधै फिर्ता गरिन्छ।
- `IoBuf`, `IoBufMut` र `SetLen` सम्पादन गर्छ; टोकन `PooledRaw`ले सम्पूर्ण ब्लक राख्छ।

### कम्बाइनर

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` र `WriteAtRentExt` सबै सम्बन्धित स्ट्रिमका लागि आटो-सम्पादन गर्छन्, नेटिभ `impl Future` फर्काउँछन्, बक्स गर्दैनन्।

- `read_exact`：`0..buf_cap()` पुरानोसम्म भर्छ; पहिलो पाला बफर सिधै स्ट्रिममा दिन्छ, `Slice` म्याप गर्दैन, भर्नमा सफल भए फर्छ, केवल आंशिक पढाइ वा `Interrupted` भएमा रिज्यूम लूपमा जान्छ; क्षमता शून्य भए सिधै सफल, `u32::MAX` भन्दा बढी भने दिनुअघि अस्वीकार; स्रोत अघि सकिनेमा `UnexpectedEof`, स्ट्रिमले बफर सानो बनाउनेमा `InvalidData`।
- `write_all`：सुरुभएको पूरा प्रिफिक्स लेख्छ; पहिलो पाला पनि बफर सिधै दिन्छ, एकपटकमा लेखिनेमा फर्छ; ग्राही एउटा बाइट पनि नलिँदा `WriteZero`।
- `write_vec_all`: `total_len` अनुरूप full vector write गर्छ, partial write पश्चात internal cursor ले accepted bytes hide गर्छ, next round correct position बाट continue गर्छ; `(result, accepted byte count, original vector)` return गर्छ, failure मा पनि written prefix दिन्छ, caller ले full segment replay गर्न सकिन्छ भनी judge गर्छ।
- `write_pair_all`: `IoPair` मार्फत एकैपटक दुई बफर खण्ड सबमिट गर्छ; यदि ट्रान्समिसन तहले कुनै बाइट स्वीकार नगरी `Unsupported` मार्फत विखण्डित-एकत्रित लेखन अस्वीकार गर्छ भने, स्वतः दुई क्रमिक `write_all` मा फर्किन्छ र दुवै बफर खण्ड जस्ताको तस्तै फिर्ता गर्छ।
- `read_exact_at`: `&self` ले `off` बाट कन्टिन्यूअस लोकेटेड रिड गर्छ, अफसेट प्रगति अनुसार फार्वार्ड हुन्छ; अफसेट योग `u64` भन्दा बढीमा `BufError::OffsetOverflow`।
- `write_all_at`: `&self` प्रयोग गरी निर्दिष्ट स्थानमा सम्पूर्ण इनिसियलाइज गरिएको प्रिफिक्स लेख्छ, र एउटै ह्यान्डलमा परस्पर नओभरल्याप हुने खण्डहरूमा समवर्ती लेखाइको अनुमति दिन्छ।

हरेक मेथोड त्रुटिमा बफर त्रुटिसँगै फिर्ता हुन्छ।

### म्यानेज्ड कपी

`copy_managed` र `copy_managed_pooled` ले म्यानेज्ड रिडरले हरेक पटक जोड्ने विन्डोलाई राइट एन्डमा लेख्छन्, विन्डो पहिले टेम्पोररीमा कपी, त्यसपछि `consume` रिटाइर, अनन्तर राइट सटर्न, त्यसैले राइटले रिडरको रिंग बफर बोर गर्दैन।

- दुवैले same loop share गर्छ: staging capacity current window भन्दा कम भए मात्र re-acquire, अन्यथा reuse; window first raw copy staging मा गरिन्छ र `set_len` हुन्छ, त्यसपछि `consume` ले retire गर्छ।
- `copy_managed`: first round मा fixed 64 KB headless `LocalBufMut` staging allocation गर्छ।
- `copy_managed_pooled`: पहिलो राउंडमा विन्डो साइज अनुसार पूलबाट न्यूनतम फिट ब्लक लिन्छ, विन्डो ठूलो भए बढीमा `K64` मा सक्किन्छ, सबै टियर भन्दा ठूलो `InvalidInput`; टेम्प ब्लक पूलबाट आउँछ, असफलता वा क्यानसलमा सिधै फिर्ता हुन्छ।
- दुवैले राइट एन्डले स्वीकृत कुल बाइट संख्या फर्काउँछन्, काउन्ट `u64` भन्दा बढीमा `InvalidData`।

दुवैको फरक केवल टेम्प स्रोतमा छ: पहिलोले आफ्नै हप ब्लक बनाउँछ, दोस्रोले पूल ब्लक पुनःप्रयोग गर्छ।

### Features र compilation gating

Default `std` enable; off गर्यो भने `#![no_std]` + `alloc` मा compile हुन्छ, `aarch64-unknown-none`, `x86_64-unknown-none` जस्ता OS-less target मा प्रयोग गर्न सकिन्छ।

- `default = ["std"]`: host behavior unchanged राख्छ।
- `std`: केवल `std::io::Error` को रूपान्तरण थपिन्छ, साथै `hio_trait/std` र `thiserror/std` लाई पारदर्शी रूपमा पास गरिन्छ।
- Unix को `libc` dependency ले default features off राख्छ, `--no-default-features` को `#![no_std]` build त्यसैले usable।

`std` छैन भने `BufError` ले `hio_trait::IoError` मा convert हुन सक्छ, मात्र `std::io::Error` को conversion gated छ।Bare-metal target को page block allocation global allocator को `alloc_zeroed` मा जान्छ, release `dealloc` मा जान्छ, `discard_chunk` ले `false` return गर्छ।

### त्रुटि

`BufError` मा `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` र `OffsetOverflow { off, delta }` तीन variants छन्।`std` enable गर्दा `io::Error` मा conversion unified `InvalidInput` मा map गर्छ; any feature combination मा `hio_trait::IoError` मा convert गर्न सकिन्छ।

## प्रदर्शन परीक्षण विवरण

${ ./bench/detail.md }
