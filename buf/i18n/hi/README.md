# hio_buf

hio runtime का बफर बेस लेयर, जो सिंगल-कोर इवेंट लूप के लिए एलाइनमेंटेड स्टोरेज, कॉम्पैक्ट व्यू, नॉन-एटॉमिक लोकल ऑनरशिप, पेज-एलाइनमेंटेड पेज ब्लॉक पूल, और बॉक्सिंग-मुक्त read/write कॉम्पोज़र प्रदान करता है।

कंप्लीशन-बेस्ड read/write कॉल के दौरान, जब कर्नेल बफर पर होल्ड रखता है, यूजर स्पेस में एक्सक्लूसिव पॉइंटर नहीं छोड़ना चाहिए; रिटर्न के बाद बफर को वैसे ही लौटाना होता है। `hio_buf` इन रestraints को टाइप लेवल पर फिक्स कर देता है: एड्रेस पूरे लाइफसाइकिल में स्टेबल रहता है, ऑनरशिप को पूरा हस्तांतरित करके फिर रीकॉन्स्ट्रक्ट किया जाता है, fail या cancel होने पर भी allocation leak नहीं होता।

## प्रदर्शन मूल्यांकन

${ ./bench.md }

## मुख्य विशेषताएँ

- हैंडओवर में कोई एलियस नहीं: टोकन पूरे ब्लॉक का ऑनर पकड़ता है, कर्नल इस्तेमाल के दौरान कोई डेंडिंग रेफ़रेंस नहीं रहता।
- एड्रेस स्टेबल: इनलाइन पेलोड को कर्नल को सौंपने से पहले शेर्ड ब्लॉक में प्रमोट किया जाता है; टोकन हटाने से पॉइंटर इनवालिड नहीं होता।
- कॉम्पैक्ट व्यू: ऑफ़सेट `u32` में सेव होते हैं, पुनः कटिंग पर कोई एलोकेशन नहीं।
- नॉन-एटमिक काउंट: सिंगल कोर में साधारण इंट से ऑनर काउंट चलाया जाता है, एटमिक इंस्ट्रक्शन बचती हैं।
- कॉम्पैक्ट म्युटेबल ऑनरशिप: `LocalBufMut` टैग्ड `Backing` के ज़रिए "न्यू आलाकेशन" और "शेयर्ड हेड" को 32 बाइट में दबा देता है, फ्रंटियर रिक्लेमेशन के लिए अब अलग बेस एड्रेस फील्ड की ज़रूरत नहीं।
- सिंगल आलाकेशन फ्रीज: `LocalBufMut::with_shared_cap` हेड और पेलोड दोनों एक ही आलाकेशन में लेता है, उसके बाद `freeze` केवल मौजूदा हेड transfer करता है, दूसरी आलाकेशन से बचाता है।
- एक्टिव ब्लॉक सांख्यिकी: `BufPool::total_live_block_cnt` पाँच साइज़ क्लास के live blocks की संख्या का समानांतर मिलाता है।
- पूलिंग ज़ीरो-कॉपी: फ़्रीज़ केवल स्वामित्व हस्तांतरित करता है; ब्लॉक तब पूल में वापस आता है जब अंतिम व्यू रिलीज़ होता है; हेडर पूल में कैश करके पुनः उपयोग किया जाता है; स्थिर अवस्था में फ़्रीज़िंग पर कोई मेमोरी आवंटन नहीं होता।
- कॉम्पैक्ट पूलिंग हैंडल: `PooledBuf` और `ManagedBuf` का आकार स्थिर रूप से 24 बाइट है; लंबाई, लेवल और स्लॉट मार्कर को एक `u32` में पैक किया जाता है।
- आइडल रिक्लेमेशन: एक्टिव हाई-वॉटरमार्क के आधार पर निर्णय होता है कि मैपिंग हटाएँ या रेज़िडेंट पेज इन-प्लेस ड्रॉप करें।
- पेज साइज यूनिफिकेशन: `page_byte` प्रोसेस का बेस पेज पढ़ता है, `io_align` बेस पेज और `ALIGN_4K` में से बड़ा लेता है, `page_round_up` / `page_round_down` पेज ब्लॉक मैपिंग और रिक्लेमेशन स्पैन के लिए उपयोग होते हैं; Apple Silicon का 16 KiB पेज 4 KiB के रूप में नहीं लिया जाता।
- फेल पर बफ़र नहीं खोता: कम्बिनेटर एरर और बफ़र दोनों वापस सौंपता है।
- डिफॉल्ट `no_std` + `alloc`: बिना OS target के भी compile होता है, `std` केवल stdlib error conversion जोड़ता है।

## फ़ाइल लेआउट

- `src/lib.rs`: मॉड्यूल एक्सपोर्ट, सारे पब्लिक टाइप क्रेट रूट से इम्पोर्ट।
- `src/error.rs`: `BufError` और `io::Error` में कन्वर्ज़न।
- `src/sys.rs`: प्राइवेट सिस्टम कॉल और पेज साइज कैश, बड़ी पेज हिंट, पेज ब्लॉक मैपिंग व रिलीज़, रेसिडेंट पेज डिस्कार्ड।
- `src/raw.rs`: `IoPair`।
- `src/aligned.rs`: `ALIGN_4K` और `AlignedBuf`।
- `src/slice.rs`: `Slice` और रीड/राइट दोनों पक्ष की कटिंग एक्सटेंशन ट्रेट `IoBufExt`, `IoBufMutExt`।
- `src/local/`: `LocalBuf`, `LocalBufMut` और टोकन `LocalRaw`, `LocalMutRaw`।
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` और `CLASS_CNT`।
- `src/managed.rs`: `ManagedBufPool` व `ManagedBuf`, नेटवर्क बैकएंड के मैनेज्ड रिसीव बफर रीयूज़ के लिए; `new` कंस्ट्रक्शन पर `buf_len` को साइज़ क्लास में पार्स करके कैश कर देता है, `acquire` सीधे उस टियर से ब्लॉक loan करता है, मैक्सिमम टियर से beyond होने पर unsupported report करता है।
- `src/comb.rs`: चार कम्बिनेटर ट्रेट, और `copy_managed` तथा `copy_managed_pooled`।
- `examples/buf_basic.rs`: पूर्ण रननेबल डेमो।

## उपयोग और इंटरफ़ेस

```rust
//! `hio_buf` का कोर walk-through: एलाइनमेंटेड स्टोरेज व कॉम्पैक्ट व्यू, नॉन-एटॉमिक लोकल ऑनरशिप,
//! पेज-एलाइनमेंटेड पेज ब्लॉक पूल, और लोन-बेस्ड स्ट्रीम कॉम्पोज़र,
//! सब कुछ फ्रैगमेंटेड सिमुलेटेड ट्रांसफर पर एक सिंगल-फाइल इग्ज़ीक्यूटर द्वारा drive होता है।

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

/// वर्तमान thread में `fut` को completion तक drive करता है।
///
/// नीचे हर सिमुलेटेड ट्रांसफर wake के इंतज़ार किए बिना खत्म हो जाता है, एक busy loop काफी है।
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// फ्रैगमेंट स्रोत: एक `read` call अधिकतम `frag` बाइट hand-over करती है।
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
    // SAFETY: नीचे की कॉपी केवल `0..take` को इनिशियलाइज़ करती है, और `set_len` उसी रेंज को पब्लिश करता है।
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: पेलोड में `pos` से शुरू करके `take` readable बाइट उपलब्ध हैं,
    // टार्गेट बफर में `buf_cap()` writable बाइट हैं।
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: उपरोक्त copy ने बिल्कुल पहले `take` बाइट initialize किए हैं।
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

/// फ्रैगमेंट गंतव्य: एक `write` call अधिकतम `frag` बाइट ग्रहण करती है।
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
      // SAFETY: split के बाद हर owned बफर एक वैलिड एंट्री से correspond करता है,
      // `take` अभी भी उस readable इंटर्वल के भीतर रहता है।
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` इस call का एकमात्र un-released टोकन है।
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// मैनेज्ड स्रोत: `fill_buf` अधिकतम `frag` बाइट का विंडो loan करता है।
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
  // एलाइनमेंटेड स्टोरेज व कॉम्पैक्ट व्यू। `slice_mut` लिखने योग्य विंडो खोलता है,
  // `read_exact` उसे भरता है, `into_inner` ऑनरशिप लौटाना, फिर `slice`
  // initialize हुए प्रीफिक्स को पढ़ता है, दूसरी आलाकेशन नहीं होती।
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // दो owned बफर एक scatter-gather vector में मिलकर एक call के लिए use होते हैं।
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

  // लोकल ऑनरशिप। फ्रीज़ हुआ प्रीफिक्स व फ्रीज़ टेल एक ही आलाकेशन share करते हैं,
  // slice से copy नहीं बनती, ब्लॉक unique ऑनर बनने पर reclaim होता है।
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

  // पेज ब्लॉक पूल। सबसे छोटे उपयुक्त टियर का एक ब्लॉक लेता है, फ्रैगमेंटेड read से भरकर copy-मुक्त फ्रीज करता है;
  // फ्रीज़ व्यू के drop पर ब्लॉक लौटता है, idle पेज ब्लॉक क्षेत्र अगली trim पर unmap होता है।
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

  // लोन-बेस्ड कॉम्पोज़र। `read_exact` फ्रैगमेंट स्रोत भरता है, `write_all` फ्रैगमेंट गंतव्य खाली करता है,
  // `copy_managed_pooled` मैनेज्ड रीडर का विंडो उसी पूल्ड ब्लॉक से pass करता है।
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

पूर्ण और चलने योग्य डेमो [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) में देखें।

## इंटरफ़ेस

### एलाइन्ड स्टोरेज

`AlignedBuf` का स्टार्ट एड्रेस `ALIGN_4K` (4096 बाइट) के अनुसार एलाइन्ड होता है, स्ट्रक्चर 24 बाइट का है, सीधी रीड/राइट के लिए; ये पूरा एलोकेशन एक्सक्लूसिवल्ये पकड़ता है, थ्रेड-क्रॉस मूव हो सकता है, लेकिन राइटेबल बाइट शेयर नहीं करता।

- `try_with_cap` / `with_cap`: `cap` बाइट एलोकेट, विज़िबल लेंथ ज़ीरो; लेआउट रिप्रिज़ेंट न हो सके तो पहले वाला `BufError::CapOverflow` रिटर्न करता है, दूसरा सीधे पैनिक करता है।
- `with_zeroed`: `cap` बाइट एलोकेट कर ज़ीरो-इनिशियलाइज़, विज़िबल लेंथ कैपेसिटी के बराबर।
- `from_slice`: एलोकेट कर `src` कॉपी, विज़िबल लेंथ स्लाइस लेंथ के बराबर।
- `cap` / `len` / `is_empty`: कैपेसिटी, विज़िबल लेंथ, एम्प्टी चेक।
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: फ़र्स्ट बाइट एड्रेस और विज़िबल प्रिफ़िक्स।
- `clear` / `truncate` / `set_len`: सभी बाइट्स छिपाना, ट्रंकेट करना, दृश्यमान लंबाई समायोजित करना; `set_len` `unsafe` है, कॉलर को यह सुनिश्चित करना आवश्यक है कि नई लंबाई क्षमता से अधिक न हो।

एम्प्टी वैल्यू `ALIGN_4K` एड्रेस वाला डेंडिंग पॉइंटर होता है, ज़ीरो-लेंथ स्लाइस फिर भी वैलिड; `Deref`, `AsRef`, `AsMut` तीनों विज़िबल प्रिफ़िक्स की तरफ़ इंग करती हैं। `IoBuf` टोकन एड्रेस, कैपेसिटी, लेंथ है; `IoBufMut` पूरी कैपेसिटी कर्नल को सौंपता है।

### कॉम्पैक्ट व्यू

`Slice<B>` बेस बफर पर `start..end` store करता है, दोनों offset को `u32` में दबाकर, `Slice<Vec<u8>>` 64-बिट टार्गेट पर ठीक 32 बाइट, 32-बिट टार्गेट पर 20 बाइट, पुनः slice करने पर आलाकेशन नहीं होती।

- `Slice::new` / `new_mut`: रीस्पेक्टिवली इनिशियलाइज़ेड प्रिफ़िक्स और राइटेबल कैपेसिटी के हिसाब से रेंज चेक; आउट-ऑफ़-बाउंड पर `BufError::SliceOutOfBound`, एंड ऑफ़सेट `u32` में फ़िट न हो तो `CapOverflow`。
- `into_inner` / `as_inner` / `as_inner_mut`: ऑनर वापस ले या बरो; आख़िरी दोनों व्यू से बाहर निकालते हैं।
- `start` / `end` / `range`: व्यू का बेस बफ़र में एब्सोल्यूट ऑफ़सेट।
- `flatten`: दो-तरफ़ा व्यू को एक-तरफ़ा में merge करता है, offset सबसे बाहरी बफर के सापेक्ष।
- `IoBufExt::try_slice` / `slice`: हर रीड-ओनली बफ़र के लिए व्यू कटाओ, `slice` आउट-ऑफ-बाउंड पर पैनिक।
- `IoBufMutExt::try_slice_mut` / `slice_mut`: हर राइटेबल बफ़र के लिए राइटेबल व्यू कटाओ।

`Slice` में `IoBuf`, `IoBufMut`, `SetLen` इम्प्लीमेंटेड; डिस्मॉंटाइल में बेस एड्रेस को विज़िबल स्टार्ट तक आगे बढ़ाया जाता है, टोकन पूरा एलोकेशन पकड़ता है, रीबिल्ड में टोकन से वही व्यू रीस्टोर।

### डुअल-सेगमेंट वेक्टर

`IoPair<A, B>` दो बफ़र का पेर है, फ़ील्ड पब्लिक, एक कॉल में दोनों सेगमेंट सबमिट।

- `new` / `into_inner`: दो ऑनर रैप और वापस लेना।
- `IoVecBuf`: `vec_len` हमेशा 2, `total_len` दोनों इनिशियलाइज़ेड लेंथ का टोटल, `into_raw_vec` ज़्यादातन दो एंट्री लिखता है।
- `IoVecBufMut`: `total_cap` दोनों कैपेसिटी का टोटल, `into_raw_mut_vec` ज़्यादातन दो राइटेबल एंट्री, `set_vec_len` पहले सेगमेंट भरकर दूसरे को एलोकेट।

पहला बफ़र डिस्मॉंटाइल के बाद गार्ड टोकन पकड़ता है, दूसरा डिस्मॉंटाइल पैनिक होने पर गार्ड पहले को रीस्टोर करता है — न लीक, न डुबल-फ़्री।

### लोकल ऑनर

`LocalBuf` और `LocalBufMut` सिर्फ़ एक कोर के; रेफ़रेंस काउंट `Cell<u32>` में, टाइप न `Send` न `Sync`।

`LocalBuf` में भंडारण के तीन तरीके हैं: `INLINE_CAP` (23 बाइट) से अधिक न होने वाला पेलोड मान के भीतर रखा जाता है; स्थिर पेलोड `&'static [u8]` उधार लेता है; इससे बड़ा पेलोड साझा ब्लॉक में रखा जाता है। साझा ब्लॉक के दो प्रकार के हेडर होते हैं: सामान्य ब्लॉक 16 बाइट `RcShared` और पेलोड को एक ही आवंटन में रखता है, पृथक हेडर `DetachedShared` अलग से आवंटित होता है, जो एक सटीक आकार के रॉ ब्लॉक की ओर इंगित करता है। केवल `LocalBuf` ही `Clone` लागू करता है: इनलाइन पेलोड बाइट-दर-बाइट कॉपी होता है, स्थिर पेलोड साझा होता है, साझा ब्लॉक का संदर्भ काउंट एक से बढ़ जाता है।

`LocalBuf` `Deref<Target = [u8]>` और `AsRef<[u8]>` लागू करता है, `LocalBufMut` अतिरिक्त रूप से `DerefMut` और `AsMut<[u8]>` लागू करता है।

- `INLINE_CAP`: इनलाइन पेलोड की ऊपरी सीमा, स्थिरांक 23।
- `new` / `from_static`: एम्प्टी वैल्यू कोई एलोकेशन नहीं, स्टैटिक पेलोड कॉपी नहीं।
- `copy_from_slice`: पेलोड को इनलाइन मान या सामान्य साझा ब्लॉक में कॉपी करता है।
- `from_vec`: `INLINE_CAP` से अधिक न होने वाले पेलोड इनलाइन कॉपी किए जाते हैं; बड़े पेलोड `Vec` का हीप आवंटन सीधे सौंप लेते हैं, न कॉपी होता है न पुनः आवंटन; खाली वेक्टर सामान्य कॉपी की तरह संभाला जाता है और स्वयं मुक्त कर दिया जाता है।
- `len` / `is_empty` / `as_slice`: विज़िबल बाइट।
- `slice`: इनलाइन पेलोड नए इनलाइन वैल्यू में कॉपी; स्टैटिक और शेर्ड ब्लॉक ज़ीरो-कॉपी शेयर, शेर्ड ब्लॉक में पहले काउंट बढ़ा फिर पॉइंटर आगे।
- `split_to` / `split_off`: दिए पोज़िशन पर विज़िबल बाइट दो भागों में; शेर्ड ब्लॉक में सिर्फ़ रेफ़रेंस बढ़ा और पॉइंटर मूव, इनलाइन पेलोड इन-प्लेस कॉपी।
- `try_into_mut`: तभी सफल होता है जब पेलोड सामान्य साझा ब्लॉक या अलग-हेड ब्लॉक हो और `ref_cnt == 1` हो; इनलाइन, स्थिर, अन्य मालिकों वाले, तथा पूल्ड ब्लॉक वैसा ही लौटते हैं। अलग-हेड ब्लॉक साथ में हेड से भी अलग हो जाता है, मूल बेस पॉइंट और क्षमता से हेड-रहित लिखने-योग्य बफर में बहाल होता है। सफलता पर `len > 0` में `ptr` से ब्लॉक के अंत तक लिखने-योग्य होता है, `len == 0` में प्रीफ़िक्स सीधे पुनर्प्राप्त होता है।

`LocalBuf` का `IoBuf::into_raw` नॉन-इम्प्टी इनलाइन पेलोड को पहले शेर्ड ब्लॉक में प्रमोट करता है, टोकन हटाने से कर्नल को दिया एड्रेस इनवालिड नहीं होता; इम्प्टी इनलाइन ज़ीरो-लेंथ डेंडिंग एड्रेस देता है। टोकन `LocalRaw` मूल वैल्यू को पूरा पकड़ता है, `from_raw` सीधे वापस लेता है।

`LocalBufMut` में इनलाइन पथ नहीं होता, और यह `Clone` भी नहीं कारित करता: `with_cap` में `cap > 0` पर बिल्कुल `cap` बाइटों का हेड-रहित बेयर ब्लॉक आवंटित होता है, कोई हेड नहीं जोड़ा जाता, इसलिये 4 KiB अनुरोध ठीक से आवंटक के 4 KiB आकार-वर्ग में पड़ता है; `cap == 0` में `new` की तरह कुछ आवंटित नहीं होता। एकल मालिक विनाशक बेयर ब्लॉक को सीधे मुक्त करता है।

- `new` / `with_cap` / `with_shared_cap`: खाली मान बनाना, ठीक `cap` बाइट का रॉ ब्लॉक आवंटित करना, या एक बार में साझा हेडर और पेलोड आवंटित करना, ताकि बाद में `freeze` सीधे स्थानांतरित कर सके।
- `len` / `cap` / `is_empty` / `remaining_mut`: विज़िबल लेंथ, कैपेसिटी, एम्प्टी चेक, रेमैनिंग राइटेबल।
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: विज़िबल बाइट की रीड/राइट और लेंथ एडजस्ट, `set_len` `unsafe`।
- `clear`: सभी बाइट छुपाए, और यदि यह एकल मालिक हो तो ब्लॉक के प्रारंभ पर खाली हुए प्रीफ़िक्स को क्षमता में वापस गिना; अलग-हेड ब्लॉक साथ में हेड से अलग होकर हेड-रहित अवस्था में बहाल होता है।
- `reserve`: शेष क्षमता पर्याप्त होने पर आवंटन नहीं होता; एकल मालिक हो और पूरा ब्लॉक पर्याप्त हो तो प्रीफ़िक्स को ब्लॉक के प्रारंभ पर वापस ले जाया जाता है और प्रीफ़िक्स पुनर्प्राप्त होता है; अन्यथा नया बेयर ब्लॉक आवंटित होता है, क्षमता `len + additional`, `GROW_MIN` (64) और पुरानी क्षमता का दोगुना — तीनों में से अधिकतम — ली जाती है, फिर प्रीफ़िक्स कॉपी किया जाता है।
- `put_slice` / `put_u8`: पहले स्पेस ensure फिर एपेंड।
- `split_to_frozen` / `freeze`: पहले `at` बाइट या पूरा सेगमेंट पठन-मत्र `LocalBuf` में जमा देता है, चरम मान के साथ एक ही ब्लॉक साझा होता है और दायरा असमापक होता है; हेड-रहित ब्लॉक पहली बार साझा होने पर अलग हेड जोड़ा जाता है, `freeze` में `INLINE_CAP` से अधिक न होने वाले पेलोड के लिए इनलाइन कॉपी किया जाता है और बेयर ब्लॉक मुक्त कर दिया जाता है।

`LocalMutRaw` कर्नल को दिया टोकन है; `LocalBufMut` का `into_raw` विज़िबल प्रिफ़िक्स सौंपता है, `into_raw_mut` पूरी कैपेसिटी।

### पेज साइज व एलाइनमेंट

`ALIGN_4K` (4096) केवल direct I/O का मिनिमम एलाइनमेंट है, कर्नेल के बेस पेज के बराबर नहीं: Apple Silicon का बेस पेज 16 KiB है, कुछ arm64 Linux में 64 KiB है। `PageArena` की मैपिंग लेंथ, `discard_range` का रिक्लेमेशन स्पैन और बैकएंड के `F_NOCACHE`/डायरेक्ट-राइट ऑफसेट सब बेस पेज के हिसाब से compute होने चाहिए।

- `page_byte`: वर्तमान प्रोसेस का बेस पेज, Unix पर `sysconf(_SC_PAGESIZE)` से resolve; `feature = "std"` पर `OnceLock` से एक बार कैश, `no_std + alloc` build में हर query पर fresh, `OnceLock` नहीं; Windows, Miri और bare-metal fallback `ALIGN_4K` पर।
- `io_align`: `ALIGN_4K.max(page_byte())`, direct I/O व descriptor-level uncache transfers इसी ग्रेन्यूलैरिटी use करते हैं।
- `page_round_up` / `page_round_down`: लेंथ को ऊपर/नीचे पूरे बेस पेज पर round; ऊपर round की overflow पर `usize::MAX` तक saturate, allocation की ज़रूरत पर layout check फिर भी reject करता है।
- `PageArena`: `try_new` capacity को पूरे बेस पेज तक ऊपर round करता है, `len` हमेशा बेस पेज का multiple होता है; `discard_range` केवल पूरे बेस पेज तक shrink करता है, cross-page रेंज में live सब-पेज डेटा को गलती से touch नहीं करता।

### पेज ब्लॉक पूल

`SizeClass` पांच ब्लॉक-साइज़ क्लास है, `CLASS_CNT` = 5।

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` क्रमशः 1, 2, 4, 16, 64 KB।
- `block_per_arena`: पहले तीन क्लास में 64 ब्लॉक/पेज ब्लॉक एरीना, `K16` में 32, `K64` में 16।
- `arena_byte_len`: ब्लॉक-साइज़ × ब्लॉक-काउंट, हमेशा 4KB का मल्टिपल।
- `for_size`: वो सबसे छोटी क्लास जो उस साइज़ को फ़िट करे; ज़ीरो या 64 KB से ऊपर पर `None`।

`PoolCfg` रिक्लेमेशन स्ट्रेटेजी बताता है, `new` में डिफ़ॉल्ट एरीना रीटेंशन नहीं, दो कोंस्यूटिव आइडल टिक के बाद रिक्लेमेशन।

- `with_min_keep_arena` / `min_keep_arena`: हर क्लास में आइडल पर न्यूनतम रीटें एरीना काउंट।
- `with_idle_tick_min` / `idle_tick_min`: कितने कोंस्यूटिव आइडल टिक के बाद रिक्लेमेशन की अनुमति।

`BufPool` एकल कोर में पाँच श्रेणी के पेज-ब्लॉक क्षेत्र धारण करता है, प्रत्येक पेज-ब्लॉक क्षेत्र सीधे कर्नेल से मैप होता है, ब्लॉक स्थिति `u64` बिटमैप में दबाई जाती है: पहले 64 पेज-ब्लॉक क्षेत्रों के उपलब्ध बिट बाल्टी में इनलाइन रहते हैं, अधिक को पूरक बिटमैप में रखा जाता है। आवंटन और वापसी इनलाइन गरम पथ हैं; वापसी पर केवल तभी उपलब्ध बिट लिखा जाता है जब पेज-ब्लॉक क्षेत्र पूर्ण से खाली-ब्लॉक-युक्त अवस्था में आए, बाकी स्थितियों में बिटमैप को छुआ नहीं जाता। बाल्टी स्थिति `UnsafeCell` में रखी जाती है, प्रत्येक ऑपरेशन केवल उसी कॉल के भीतर एक बार एक्सक्लूसिव बोररो लेता है और तुरंत समाप्त कर देता है, न बोररो टकराव होता है न `RefCell` का चालू-समय निरीक्षण; `handle_cnt` संरचना के प्रथम फ़ील्ड में रखा जाता है, `Rc` गणना और प्रथम बाल्टी के गरम फ़ील्ड के साथ प्रथम कैश लाइन साझा करता है, वापसी पथ इसे पहले पढ़ता है, फिर निर्णय लेता है कि खाली स्थिति को छुएगा या नहीं।

- `new` / `with_cfg` / `cfg`: पूल बनाएँ और स्ट्रेटेजी पढ़ें/सेट करें।
- `alloc` / `alloc_for`: दी गई क्लास या न्यूनतम फ़िट-साइज़ का ब्लॉक लें; बड़ा साइज़/ज़ीरो पर `None`।
- `trim_idle_rss`: मोनोटोनिक नैनोसेकंड रीडिंग प्राप्त करता है, पूर्णांक-घातांक भारित चलता औसत से हाई-वॉटरमार्क का अनुमान लगाता है, निष्क्रिय पेज-ब्लॉक रीजन का मैपिंग हटाता है या रेजिडेंट पेजों को इन-प्लेस हटा देता है, साथ ही कैश किए गए फ़्रीज़ हेडर को रिलीज़ करता है, और रिकवर की गई मात्रा लौटाता है।
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: एकल स्तर या सभी सक्रिय ब्लॉकों की संख्या, मैप किए गए पेज ब्लॉक क्षेत्र और मैप किए गए बाइट्स की संख्या।
- क्लोन सिर्फ़ हैंडल काउंट बढ़ाता है; आख़िरी हैंडल रिलीज़ पर, पूरी तरह आइडल एरीना तुरंत अनमैप, बिज़ी एरीना आख़िरी ब्लॉक रिटर्न पर खुद फ़्री।
- `PoolInner` `ReclaimHook` को लागू करता है, `BufPool` का `on_reclaim` `trim_idle_rss` को फ़ॉरवर्ड करता है; `has_reclaim` का मानदंड `trim_idle_rss` की स्थिर-अवस्था आरक्षित मात्रा के संगत है — स्थिर-अवस्था में आरक्षित रहने वाले और पहले ही हटाए जा चुके स्थायी पेज वाले पेज-ब्लॉक क्षेत्र को पुनर्प्राप्य नहीं माना जाता, अतः निष्क्रिय लूप दीर्घकालिक निद्रा में जा सकता है।
- `reclaim_weak`: शेयर्ड पूल स्टेट से जुड़ा `Weak<dyn ReclaimHook>` return करता है। हुक पेज ब्लॉक पूल के साथ रहता है, रिक्लेमेशन हुक register करते समय सिर्फ `Weak` के लिए `Rc<BufPool>` keep नहीं करना पड़ता।

`PooledBuf` उधार लिया गया राइटेबल ब्लॉक है; डिस्ट्रक्ट, फ़्रीज़, या टोकन रिलीज़ — सब ब्लॉक वापस एरीना में भेजते हैं।

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: विज़िबल लेंथ, ब्लॉक-साइज़, क्लास, लेंथ एडजस्ट।
- `as_slice` / `as_mut_slice` / `set_len`: विज़िबल बाइट और `unsafe` लेंथ एडजस्ट।
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: पूरे ब्लॉक का अनइनिशियलाइज़्ड व्यू और पहले बाइट का पता, जो `len` ट्रंकेशन से प्रभावित नहीं होता; headroom/tailroom बनाए रखने वाले कॉलर `len` शून्य होने पर भी किसी भी ऑफ़सेट को सीधे एड्रेस कर सकते हैं, बिना बेस एड्रेस स्वयं कैश किए। `as_uninit_mut` एक `unsafe` मेथड है; कॉलर को सुनिश्चित करना होगा कि दृश्यमान उपसर्ग इनिशियलाइज़्ड रहे।
- `open_mut`: आवश्यकतानुसार दृश्य लंबाई को `offset + need` तक विस्तारित करें और एक लेखन-योग्य स्लाइस लौटाएँ, पूर्णतः प्रारंभित ब्लॉक का पुनरावृत्ति शून्यीकरण छोड़ दें; केवल तब जब अप्रारंभित व्यू के माध्यम से पूर्ण ब्लॉक-विन्यास को पहले खराब किया गया हो, तब आवश्यकतानुसार अंतिम अलेखित क्षेत्र में शून्य भरें।
- `freeze`: दृश्यमान बाइट्स को `LocalBuf` में फ़्रीज़ करता है, हेडर को कस्टम रिलीज़ कॉलबैक वाले ब्लॉक हेडर से बदलता है; हेडर पूल के कैश से लिया जाता है, अंतिम व्यू के डिस्ट्रक्ट होने पर वापस किया और कैश किया जाता है, स्थिर अवस्था में फ़्रीज़िंग और रिलीज़िंग दोनों पर कोई आवंटन नहीं होता। भले ही सभी पूल हैंडल रिलीज़ हो जाएँ, ब्लॉक सही पेज-ब्लॉक रीजन में वापस किया जाता है; खाली मान सीधे वापस दिए जाते हैं।
- `IoBuf`, `IoBufMut`, `SetLen` इम्प्लीमेंटेड; टोकन `PooledRaw` पूरा ब्लॉक पकड़ता है।

### कम्बिनेटर

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt`, `WriteAtRentExt` — सभी correspondिंग स्ट्रीम के लिए ऑटो-इम्प्लीमेंटेड, नेटिव `impl Future` रिटर्न, बॉक्सिंग नहीं।

- `read_exact`: `0..buf_cap()` तक भर देता है; पहला दौर बफर को सीधे स्ट्रीम को सौंपता है, `Slice` नहीं लिपटा जाता, भरते ही लौट जाता है, केवल आंशिक पठन या `Interrupted` पर जारी-प्रवाह लूप में जाता है; क्षमता शून्य होने पर सीधे सफल, `u32::MAX` से अधिक होने पर सौंपने से पहले अस्वीकृत; स्रोत की शीघ्र समाप्ति पर `UnexpectedEof`, स्ट्रीम द्वारा बफर छोटा कर देने पर `InvalidData`।
- `write_all`: पूरा इनिशियलाइज़्ड प्रीफ़िक्स लिखता है; पहला दौर भी बफर को सीधे सौंपता है, एक बार पूरा लिख लेते ही लौट जाता है; प्राप्तकर्ता एक भी बाइट स्वीकार न करे तो `WriteZero`।
- `write_vec_all`: `total_len` के हिसाब से पूरा vector लिखता है, partial write के बाद internal cursor accepted बाइट छुपाता है, अगला round सही पोज़िशन से resume; `(result, accepted bytes, original vector)` return, fail पर भी लिखा हुआ प्रीफिक्स देता है, caller इससे decide कर सकता है कि पूरा segment replay कर सकता है या नहीं।
- `write_pair_all`：`IoPair` के ज़रिए एक ही बार में दो बफ़र खंडों को सबमिट किया जाता है; यदि ट्रांसफ़र लेयर ने एक भी बाइट स्वीकार नहीं किए और `Unsupported` के साथ विखंडित-एकत्रित लेखन को अस्वीकार कर दिया, तो स्वतः दो क्रमिक `write_all` पर लौट आया जाता है और दोनों बफ़र को ज्यों का त्यों वापस कर दिया जाता है।
- `read_exact_at`: `&self` से `off` से कोंटीन्यूअस लॉकेशनल रीड, ऑफ़सेट प्रोग्रेस के साथ आगे बढ़ता है; `u64` ओवरफ़्लो पर `BufError::OffsetOverflow`।
- `write_all_at`: `&self` के साथ स्थिति निर्धारित करके पूरे आरंभीकृत प्रीफ़िक्स को लिखता है, एक ही हैंडल पर असंयुक्त खंडों में समवर्ती लेखन की अनुमति देता है।

हर मेथड एरर पर बफ़र एरर के साथ लौटता है।

### मैनेज्ड कॉपी

`copy_managed` और `copy_managed_pooled` मैनेज्ड रीडर का हर बार उधार लिया विंडो राइट-साइड में लिखते हैं; विंडो पहले स्टैज में कॉपी, फिर `consume` कर रिटायर, तब राइट सबमिट — इसलिए राइट रीडर का रिंग-बफ़र शेयर नहीं करता।

- दोनों common loop share करते हैं: staging capacity current window के लिए कम होने पर ही re-acquire, वरना reuse; window पहले raw copy से staging में आता है व `set_len`, फिर `consume` से retire।
- `copy_managed`: पहली बार fixed 64 KB का हेड-बिना `LocalBufMut` staging allocate करता है।
- `copy_managed_pooled`: पहली राउंड में विंडो-साइज़ के हिसाब से पूल से न्यूनतम फ़िट ब्लॉक लें, विंडो बढ़ने पर ज़्यादातन `K64` तक; सारी क्लास से ऊपर `InvalidInput`; स्टैज ब्लॉक पूल से, फेल/कैंसल पर सीधे रिटर्न।
- दोनों राइट-साइड द्वारा एक्सेप्टेड टोटल बाइट रिटर्न, काउंट `u64` ओवरफ़्लो पर `InvalidData`।

दोनों का फ़र्क़ सिर्फ़ स्टैज स्रोत में: पहले वाला हिप ब्लॉक बनाता है, दूसरा पूल ब्लॉक रीयूज़ करता है।

### फीचर्स व कम्पाइल गेटिंग

डिफॉल्ट `std` enabled; band करने पर `#![no_std]` + `alloc` से compile, `aarch64-unknown-none`, `x86_64-unknown-none` जैसे बिना-OS टार्गेट पर use हो सकता है।

- `default = ["std"]`: host behavior unchanged रखता है।
- `std`: केवल `std::io::Error` का रूपांतरण जोड़ा गया है, साथ ही `hio_trait/std` और `thiserror/std` को पारदर्शी रूप से पास किया जाता है।
- Unix का `libc` dependency default features band, `--no-default-features` का `#![no_std]` build therefore use हो सकता है।

`std` बिना, `BufError` अभी भी `hio_trait::IoError` में convert हो सकता है, केवल `std::io::Error` की conversion gated है। Bare-metal टार्गेट पर पेज ब्लॉक आलाकेशन global allocator की `alloc_zeroed` से, release `dealloc` से, `discard_chunk` `false` return करता है।

### एरर

`BufError` में `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` व `OffsetOverflow { off, delta }` तीन variants हैं। `std` enabled पर `io::Error` में convert करने पर सब `InvalidInput` पर map; किसी भी feature combo में `hio_trait::IoError` में convert हो सकता है।

## प्रदर्शन मूल्यांकन विवरण

${ ./bench/detail.md }
