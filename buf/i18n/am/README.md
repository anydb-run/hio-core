# hio_buf

hio ግብሪያዊ ጊዜ የመቀመሪያ መሠረታዊ ሥርጭት፣ ለአንድ-ኑክላር ኤቫንት ሉፕ ውህደት ክምችት፣ አሳሳብ አሻሽት፣ ያልሆነ አቶሚክ ላክላል አባል፣ ገጽ-ውህደት ገጽ-ክፍያ ጉምረት፣ እና ያለ አጽናት የማነበብ/ጽሕፈት አባባሪ ያቀርባል።

የማጠቃለያ ሥርዓት የማነበብ/ጽሕፈት ጥረቶች ኬርነል መቀመሪያን ገዢ ሳለ፣ የተጠቃሚ ሁኔታ ዘገና አባል አያቆይም፣ ተመልሶ መቀመሪያው ተመሳሳይ ሁኔታ ይመላሳል። `hio_buf` እነዚህን ግድቆች ወደ አይነት ይቀይራል፦ አድራሻ በኑግጠራት ውስጥ ዘወትር ይሆናል፣ ግብይት ሙሉ በሙሉ ይሰጣል እንዲሁም ይታባል፣ አልፋት ወይም ማሰራዝም አቅራኚ አያጣም።

## የሞግታ ግምት

${ ./bench.md }

## ዋና ለሳሪያዎች

- ማስተዋወቅ ምንም አገናዝብ (alias) አይጠቀስም፤ ቶከን ሙሉ ቁጥብ ባለቀበላ ይይዛል፣ ኪኔል እያጠቀመበት ጊዜ ማንኛውም የተዘጋ ጠቋሚ ላይ አይቆይም።
- አድራሻ ዋጋ፤ የተካፈለ ክምችት ለኪኔል ከመስጠት በፊት ወደ የጋራ ቁጥብ ይቀጥላል፣ ቶከን ሲያቀየር ጠቋሚው ወደ ማንኛውም አይገባም።
- ትክክል ቅርጽ፤ ውጥ-ጊዜ በ `u32` ይቀመጣል፣ ድጋፍ ያለው ክፍጣት እንደገና አይከፍልም።
- ያልሆነ አቶሚክ ሲጋጭ፤ በአንድ ኒውክሊየስ ውስጥ ቀላል ቁጥር ይጠቀማል፣ አቶሚክ መመሪያዎችን ይቆጥባል።
- አሳሳብ ተለዋዋጭ አባል፦ `LocalBufMut` የጠቆምቶ `Backing` በመጠቀም "የቅጂ አቅራኚ" እና "የማከፋፈሊያ ራስ" በ 32 ባይት ውስጥ ይጥጋል፣ ቀደምት ምላሽ ሳለ በየቻል የመሠረት አድራሻ መስኬት አያስፈልግም።
- አንድ ጊዜ አቅራኚ ማጠቃጠብ፦ `LocalBufMut::with_shared_cap` ራስ እና ክፍል በቀጥታ ይጫወታል፣ ከዚያ `freeze` ያለው ራስን ብቻ ይሰጣል፣ ሁለተኛ አቅራኚን ያስወግዳል።
- ጥራት ያላቸው ክፍያዎች ስታቲስቲክስ፦ `BufPool::total_live_block_cnt` ሁሉንም ሁራዊ መጠን ተከታታይ በጠቀሙ ክፍያዎችን ይጠቅሳል።
- የፑል ዜሮ-ኮፒ፦ ማቆም የባለቤትነትን ማስተላለፍ ብቻ ነው፤ ብሎኩ በመጨረሻው ተመልካች ሲለቀቅ ይመለሳል፣ ራሱ ደግሞ በፑል ውስጥ ተቀምጦ እንደገና ይጠቀማል፤ በተረጋጋ ሁኔታ ሲቆም ምንም አይመደብም።
- የታጠነ የፑል ሃንድል፦ `PooledBuf` እና `ManagedBuf` በቋሚ 24 ባይቶች ሲሆኑ፣ ርዝመቱ፣ ደረጃው እና የስሎት ምልክቱ በአንድ `u32` ውስጥ ይጫናሉ።
- ነፃ ጭማሪ፤ በንቁ ከፍተኛ ሙጫ መገጃጅ ያለው ገጽ-ገጻጅ ቅረጽ ወይም ደረት ገጽ ጭማሪ ይወስናል።
- ገጽ መጠን አንድነት፦ `page_byte` ሂደት መሠረት ገጽን ያነባል፣ `io_align` መሠረት ገጽ እና `ALIGN_4K` ዋናውን ይወስዳል፣ `page_round_up` / `page_round_down` ለገጽ ክፍያ ማገናኛ እና ምላሽ ግፊት ይጠቀማሉ፤ Apple Silicon 16 KiB ገጾች እንደ 4 KiB አይቆጠሩም።
- በመከላከል ባፈር አይጠፋም፤ ስብሰባው ስህተቱንና ባፈሩን በሉጉ ይመልሳል።
- በራሱ `no_std` + `alloc`፦ ሳወን በኦፕሬቲንግ ሲስተም ተርገት እንኳን ይገመታል፣ `std` የመደበኛ ሰንጠረዥ ስሌታዎችን ብቻ ይጨምራል።

## ፋይል አወሳሰድ

- `src/lib.rs`፤ ሞዱል መዋጥ፣ ሁሉም ብሄር አይነቶች ከክሬት ሥር ይገባሉ።
- `src/error.rs`፤ `BufError` እና ወደ `io::Error` ሽግግር።
- `src/sys.rs`፦ የገደብ ስርዓት ጥረቶች እና ገጽ መጠን ካሽ፣ ትላልቅ ገጽ ግንዛቤ፣ ገጽ ክፍያ ማገናኛ እና ልቀት፣ ቋሚ ገጽ ማጥፋት።
- `src/raw.rs`፦ `IoPair`።
- `src/aligned.rs`፤ `ALIGN_4K` እና `AlignedBuf`።
- `src/slice.rs`፤ `Slice` እና የማንበብ/የጽሕ ሁለት-ወገን ክፍጣት ስፋት መረጃ `IoBufExt`፣ `IoBufMutExt`።
- `src/local/`：`LocalBuf`、`LocalBufMut` እና ቶከኖች `LocalRaw`、`LocalMutRaw`。
- `src/pool/`：`BufPool`、`PoolCfg`、`PooledBuf`、`PooledRaw`、`SizeClass` እና `CLASS_CNT`。
- `src/managed.rs`፦ `ManagedBufPool` እና `ManagedBuf`፣ ለአውታራዊ ሁለተኛ የግባቢ መቀመሪያ ጥቅም ያገኛል፤ `new` በፍጠር ላይ `buf_len` ወደ መጠን ተከታታይ ይገልጻል እና ይከፍላል፣ `acquire` በቀጥታ እንደዚያን ደረጃ ክፍያ ይበዛል፣ ከፍተኛ ደረጃን ሲገፋ አይቻልም ይገልጻል።
- `src/comb.rs`፤ አራት ስብሰባ መረጃ፣ እና `copy_managed` እና `copy_managed_pooled`።
- `examples/buf_basic.rs`፤ ሙሉ የሚሠራ መጋለጫ።

## ጥቅም እና መገጣጠም

```rust
//! ለ `hio_buf` ዋና ሕብሪት ማሳያ፦ ውህደት ክምችት እና አሳሳብ አሻሽት፣ ያልሆነ አቶሚክ ላክላል አባል፣
//! ገጽ-ውህደት ገጽ-ክፍያ ጉምረት፣ እና የተበዙ ሥርዓት አባባሪ፣
//! ሁሉም በፍራግመንት ሞዴል አስተላላፊ ላይ ቀላል አንድ-ፋይል ገናታ ይነቅሳል።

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

/// በአሁኑ ገናታ `fut` ወደ ማጠቃለያ ይነቅሳል።
///
/// ከዚህ በታች ያለው ሁሉም ሞዴል አስተላላፊ ያለ ማብራት ይጨርቃል፣ አንድ ጭማሪ ሉፕ በቂ ነው።
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// ፍራግመንት ምንጭ፦ አንድ `read` ከ `frag` ባይት በላይ አይሰጥም።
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
    // SAFETY፦ ከዚህ በታች ያለው ማቅዶ `0..take`ን በትክክል ያስጀምራል፣ `set_len`ም ያንኑ ክልል ይለቃል።
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // ተጠያቂነት፦ ከክፍል ውስጥ `pos` ጀምሮ `take` ባይቶች ሊነበቡ ይችላሉ፣
    // መዳረሻ መቀመሪያ `buf_cap()` ጽሕፈት ባይቶች ይይዛል።
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // ተጠያቂነት፦ ከላይ ያለው ቅዳራ ቀደም `take` ባይቶችን ተጠናቅቆታል።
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

/// ፍራግመንት መዳረሻ፦ አንድ `write` ከ `frag` ባይት በላይ አይቀበልም።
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
      // ተጠያቂነት፦ ከፍለጋ በኋላ ሁሉም ግብረ-ስሪታዊ መቀመሪያ አንድ ትክክለኛ መዝገብ ክፍል ላይ ይዛመዳል፣
      // `take` በዚያ ማነብ ወሰን ውስጥ ይቀጥላል።
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // ተጠያቂነት፦ `raw` በዚህ ጥረት ውስጥ ያልተመለሰ ብቸኛው ጠቆሚ ነው።
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// የማከፋፈሊያ ምንጭ፦ `fill_buf` ከ `frag` ባይት ያነሰ ማስታረቅ ይበዛል።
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
  // ውህደት ክምችት እና አሳሳብ አሻሽት። `slice_mut` ጽሕፈት ማስታረቅ ያክፍታል፣
  // `read_exact` ይሙላል፣ `into_inner` አባልነት ይመልሳል፣ ከዚያ `slice`
  // ተጠናቅቆቻል መጀመሪያን ያነባል፣ ወደ ሁለተኛ አቅራኚ አይመለስም።
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // ሁለት ግብረ-ስሪታዊ መቀመሪያዎች ወደ አንድ ወርቀኝ-መገልብሽ ቬክተር ይቀራረባሉ፣ ለአንድ ጥረት ይጠቀማሉ።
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

  // ላክላል አባል። ተጠቃቅሟል መጀመሪያ እና ተጠቃቅሟል መጨረሻ ተመሳሳይ አቅራኚ ይካፈላሉ፣
  // ቅርጫት ቅዳራ አያመጣም፣ ክፍያ ብቸኛ አባል ሲሆን ይወሰዳል።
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

  // ገጽ ክፍያ ጉምረት። ትንሹ ተገቢ ደረጃ ክፍያን ይፈልጋል፣ በፍራግመንት ማነብ ይሙላል እና ያለ ቅዳራ ይጠቃቅማል፤
  // ተጠቃቅሟል አሻሽት ሲፈርስ ክፍያ ይመለሳል፣ ነፃ ገጽ ክፍያ ወሰን በቀጣይ ማጣጣጥ ጊዜ ያገለግላል።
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

  // የተበዙ አባባሪ። `read_exact` ፍራግመንት ምንጭን ይሙላል፣ `write_all` ፍራግመንት መዳረሻን ያጸጋግላል፣
  // `copy_managed_pooled` የማከፋፈሊያ ማንቤያ ማስታረቅ በተመሳሳይ ጉምረት ክፍያ ይያዛል።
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

ሙሉ በሙሉ ሊሠራ የሚችል ድርሽት [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) ላይ ይመልከቱ።

## መገጣጠም

### የማመጣጠን ክምችት

`AlignedBuf` መጀመሪያ አድራሻ በ `ALIGN_4K` (4096 ባይት) ይመጣጠናል፣ መዋቅሩ 24 ባይት ይይዛል፣ ለቀጥተኛ ማንበብ/ጽሕ ይጠቅማል፤ ሙሉ ቁጥብን በፍላጅ ይይዛል፣ በተጣሪ መካከል ሊቀየር ይችላል፣ ይልግ፡ ጽሕ-አስችላ የጋራ ባይት አያካፍልም።

- `try_with_cap` / `with_cap`፤ `cap` ባይቶችን ይያዛል፣ ታይቶ-ረዝም ዜሮ ነው፤ አወሳሰዱ ሊገልጽ የማይችልበት ጊዜ የመጀመሪያው `BufError::CapOverflow` ይመልሳል፣ ሁለተኛው በቀጥታ ይጋጭል።
- `with_zeroed`፤ `cap` ባይቶችን ያስይዛል እና ዜሮ ይጀምራል፣ ታይቶ-ረዝም ከአቅም ጋር ማድላዋል።
- `from_slice`፤ `src` ይያዛል እና ይቅጠፋል፣ ታይቶ-ረዝም ከፍታው ረዝም ጋር ማድላዋል።
- `cap` / `len` / `is_empty`፤ አቅም፣ ታይቶ-ረዝም እና ክፉ-ምጥ።
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`፤ የመጀመሪያ ባይት አድራሻ እና ታይቶ-ቅድመ-ፍታ።
- `clear` / `truncate` / `set_len`፦ ሁሉንም ባይቶች ይደብቃሉ፣ ይቁረጣሉ

ክፉ ዋጋ በአድራሻው `ALIGN_4K` ሆኖ የተዘጋ ጠቋሚ ይጠቀማል፣ ዜሮ-ረዝም ፍታ ተቀባይነት ይኖረዋል፤ `Deref`፣ `AsRef` እና `AsMut` ሁሉም ወደ ታይቶ-ቅድመ-ፍታ ይመልሳሉ። `IoBuf` ቶከን አድራሻ፣ አቅም እና ረዝም ነው፣ `IoBufMut` ሙሉውን አቅም ለኪኔል ይሰጣል።

### ትክክል ቅርጽ

`Slice<B>` በንሥር መቀመሪያ ላይ `start..end` ይቀምጣል፣ ሁለቱ ልዩነቶች ወደ `u32` ይጭገ፣ `Slice<Vec<u8>>` በ 64 ቢት ተርግት ትክክሉ 32 ባይት፣ በ 32 ቢት ተርግት 20 ባይት፣ ዳግም መቅረጭ አቅራኚ አያስፈልግም።

- `Slice::new` / `new_mut`፤ በመጀመሪያ ታይቶ-ቅድመ-ፍታና ጽሕ-አስችላ አቅም ጋር ክልል ይጠይቃል፤ ከክልል ውጭ `BufError::SliceOutOfBound` ይመልሳል፣ መጨረሻ ውጥ-ጊዜ በ `u32` ለማስገባት ከሚችልበት ጊዜ `CapOverflow` ይመልሳል።
- `into_inner` / `as_inner` / `as_inner_mut`፤ ባለቀበላን መውሰን ወይም መጠቀም፣ በመጨረሻ ሁለቱ ከቅርጹ ውጭ ይወጣሉ።
- `start` / `end` / `range`፤ ቅርጹ በታችኛው ባፈር ውስጥ ያለው አስተጓጎሊ ውጥ-ጊዜ።
- `flatten`፦ ሁለት ደረጃ አሻሽቶችን ወደ አንድ ደረጃ ያጣምራል፣ ልዩነቶች ከውጭኛው መቀመሪያ ጋር ግንኙነት አላቸው።
- `IoBufExt::try_slice` / `slice`፤ ሁሉንም ተጠቃሚ-ማንበብ ባፈር ቅርጽ መቀንጠር፣ `slice` ከክልል ውጭ ሲሆን ይጋጭል።
- `IoBufMutExt::try_slice_mut` / `slice_mut`፤ ሁሉንም ጽሕ-አስችላ ባፈር ጽሕ-አስችላ ቅርጽ መቀንጠር።

`Slice` `IoBuf`፣ `IoBufMut` እና `SetLen` ያዳርጋል፤ ሲቀዘፍ በታችኛውን አድራሻ ወደ ታይቶ-መጀመሪያ ያቀድሳል፣ ቶከን ሙሉውን ክፍያ ይይዛል፣ ሲመለስ በቶከን ከዚያ ቅርጽ ይገነባል።

### ሁለት-ገንብ መተላለፊያ

`IoPair<A, B>` ሁለት ባፈሮችን ጋር-ጋር (pair) ነው፣ መስኮች ብሄር ናቸው፣ በአንድ ይዞ ሁለቱን ገንቦች መላክ ይቻላል።

- `new` / `into_inner`፤ ሁለቱንም ባለቀበላዎች መስጠጥ እና መውሰን።
- `IoVecBuf`፤ `vec_len` ሁልጊዜ 2 ነው፣ `total_len` ሁለቱ ታይቶ-ረዝሞች ድምር ነው፣ `into_raw_vec` ከፍተኛ በኩል ሁለት ርዕስ-መስኮች ይጽራል።
- `IoVecBufMut`፤ `total_cap` ሁለቱ አቅሞች ድምር ነው፣ `into_raw_mut_vec` ከፍተኛ በኩል ሁለት ጽሕ-አስችላ ርዕስ-መስኮች ይጽራል፣ `set_vec_len` በመጀመሪያ የመጀመሪያ ገንብን ሙሉ በሙሉ ይሞላል ከዚያ ሁለተኛውን ይከፍላል።

የመጀመሪያውን ባፈር ሲቀዘፍ ቶከን በጥበቃ ይይዛል፣ ሁለተኛው ሲቀዘፍ ሲጋጭ ጥበቃው የመጀመሪያውን ይመልሳል፣ ምንም ክፍያ የለም እና ሁለት-ጊዜ ጭማሪም የለም።

### የቦቅ ባለቀበላ

`LocalBuf` እና `LocalBufMut` ለአንድ ኒውክሊየስ ብቻ ናቸው፣ የፍጉር-ግጥሞት ሲጋጭ በ `Cell<u32>` ውስጥ ይቆጥባል፣ ዓይነቱ እንደ `Send` እንደ `Sync` አይደለም።

`LocalBuf` ሶስት የማከማቻ መንገዶች አሉት፡ ከ `INLINE_CAP` (23 ባይት) ገደብ በሚበታ ማግኖክ በቅርጫት ውስጥ ይቆራል፤ ስታቲክ ማግኖክ `&'static [u8]` ይጥቀማል፤ ይልቅ ትልቅ ማግኖክ ወደ ላቀ በቆፍ ይገባል። ላቀ በቆፎች ሁለት ዓይነት ራስ አሏቸው፡ ህዝብ በቆፍ 16 ባይት `RcShared` ከማግኖክ ጋር በአንድ ኤሌክሽን ውስጥ ይቆራል፣ ተለጣፊ ራስ `DetachedShared` በራሱ ኤሌክሽን ይገኛል፣ ወደ ምላጅ መጠን ነጻ በቆፍ ይመራል። `LocalBuf` ብቻ `Clone` ያረጋጋል፡ ኢንላይን ማግኖክ ባይት በባይት ይቻታል፣ ስታቲክ ማግኖክ ይካፈላል፣ ላቀ በቆፍ ይጨምራል።

`LocalBuf` `Deref<Target = [u8]>` ከ `AsRef<[u8]>` ያረጋጋል፣ `LocalBufMut` ደግሞ `DerefMut` ከ `AsMut<[u8]>` ያክላል።

- `INLINE_CAP`፡ ኢንላይን ማግኖክ ገደብ፣ ጋብታ 23።
- `new` / `from_static`፤ ክፉ ዋጋ አይከፍልም፣ ለጊዜ-ጠጠር ክፋይ አይቅጠፍም።
- `copy_from_slice`፡ ጭነቱን ወደ ግባሽ ዋጋ ወይም ተራ የሚካፈል ቁጥር ይቻላል።
- `from_vec`፡ ከ`INLINE_CAP` ያልበሰተ ጭነት በግባሽ ይቻላል፤ ከዚያ በላይ ያሉ ጭነቶች የ`Vec` ሄፕ አከማቻን በቀጥታ ይቀበላሉ፣ በማቅረብም በመዳመጥም አይታከድም፤ ነፍስ ወከፍ ቬክተር በተራ ማቅረብ ይታከዳል እና በራሱ ይከፈሳል።
- `len` / `is_empty` / `as_slice`፤ ታይቶ ባይቶች።
- `slice`፤ ባይገባ ክፋይ ወደ አዲስ ባይገባ እረፍጥ ይቅጠፋል፤ ለጊዜ-ጠጠርና ጋራ ቁጥብ ያለ-ግዕዝ ዝውውር ጋራ ይሆናል፣ ጋራ ቁጥብ ለመጀመሪያ ይጨምራል ከዚያ ጠቋሚው ይቀድሳል።
- `split_to` / `split_off`፤ በተሰጠ ቦታ ታይቶ ባይቶችን ወደ ሁለት ይካፈላል፣ ጋራ ቁጥብ ፍጉር-ግጥሞትን ብቻ ይጨምራል እና ጠቋሚውን ይንቀሳቀሳል፣ ባይገባ ክፋይ በቦታው ይቅጠፋል።
- `try_into_mut`፡ ጭነቱ ተራ የሚካፈል ቁጥር ወይም ገለልተኛ ራስ ቁጥር ሲሆን እና `ref_cnt == 1` ሲሆን ብቻ ይሳካል፤ ግባሽ፣ ስታቲክ፣ እስከሚሆን ድረስ ሌላ ባለቤት ያላቸው፣ እንዲሁም የፕሉ ቁጥሮች ሁሉ እንደሆኑ ይመለሳሉ። ገለልተኛ ራስ ቁጥር በአንድ ጊዜ ራሱን ያስታል፣ በመጀመሪያው መሰረት እና አቅም ወደ ያለራስ ተለግፎ ቁጥር ይመለሳል። ሲሳካ `len > 0` ከ`ptr` እስከ ቁጥር መጨረሻ ድረስ ተለግፎ ሊጻፍ ይችላል፣ `len == 0` ከዚያም ቀዳሚው ቀጣይ ይበዛል።

`LocalBuf` `IoBuf::into_raw` ክፉ-ሳይሆን ባይገባ ክፋይ ወደ ጋራ ቁጥብ ይቀጥላል፣ ቶከን ሲያቀየር ለኪኔል የተሰጠው አድራሻ ወደ ማንኛውም አይገባም፤ ክፉ ባይገባ ዜሮ-ረዝም የተዘጋ አድራሻ ይመልሳል። ቶከን `LocalRaw` የመጀመሪያውን እረፍጥ በሙሉ ይይዛል፣ `from_raw` በቀጥታ ይመልሳል።

`LocalBufMut` ግባሽ መንገድ የላሉት፣ `Clone`ም አይሥሩም፡ `with_cap` `cap > 0` ሲሆን ትክክሎም `cap` ፓይት ያለራስ ቁጥር ይገባል፣ ምንም ራስ አይጨምርም፣ ስለዚህ 4 KiB ጥያቄ በጥበብ አከፋፋሪዎ 4 KiB መጠን ክፍል ላይ ያደርሳል፤ `cap == 0` ከ`new` ሲሆን አይገባም። ዘርፊ ቅጣት በቀጥታ ያለራስ ቁጥር ይከፈሳል።

- `new` / `with_cap` / `with_shared_cap`፡ ባዶ ቅርጫት መፍጠር፣ ትክክል `cap` ባይት ነጻ በቆፍ መከፋፈል፣ ወይም ላቀ ራስ ከማግኖክ ጋር በአንድ ጊዜ መከፋፈል፣ ወደ `freeze` ለቀጥታ ማስተላለፊያ።
- `len` / `cap` / `is_empty` / `remaining_mut`፤ ታይቶ-ረዝም፣ አቅም፣ ክፉ-ምጥ እና ቀሪ ጽሕ-አስችላ።
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`፤ ታይቶ ባይቶች ማንበብ/ጽሕ እና ረዝም ማስተካከል፣ `set_len` `unsafe` ነው።
- `clear`፡ ሁሉንም ፓይቶች ያስደባል፣ እና አንድኛው ባለቤት ሲሆን ቁጥር መጀመሪያ ላይ ያለው ቀዳሚ ቀጣይን ወደ አቅም ይቆጣጠራል፤ ገለልተኛ ራስ ቁጥር በአንድ ጊዜ ራሱን ያስታል፣ ወደ ያለራስ ሁኔታ ይመለሳል።
- `reserve`፡ የቀሪ አቅም በቂ ሲሆን አይገባም፤ አንድኛው ባለቤት ሲሆን እና ሙሉ ቁጥር በቂ ሲሆን ቀዳሚውን ወደ ቁጥር መጀመሪያ ያንቀሳቀሳል እና ቀዳሚውን ይበዛል፤ በሌላ ጊዜ አዲስ ያለራስ ቁጥር ይገባል፣ አቅም `len + additional`፣ `GROW_MIN` (64) እና ጥቁር አቅም ሁለት እጥፊት የሶስቱ ዋናነት ይይዛል፣ ከዚያም ቀዳሚው ይቻላል።
- `put_slice` / `put_u8`፤ ቦታ ያዘጋጃል ከዚያ ይጨምራል።
- `split_to_frozen` / `freeze`፡ ቀዳሚው `at` ፓይቶችን ወይም ሙሉ ግሎብን ወደ ታቀጥቶ `LocalBuf` ያስቆማል፣ ከተለግፎ ዋጋ ጋር ተመሳሳይ ቁጥር ይካፈላል እና ክልሎቹ አይገፋፉም፤ ያለራስ ቁጥር በመጀመሪያ ጊዜ ሲካፈል ገለልተኛ ራስ ይጨምራል፣ `freeze` ከ`INLINE_CAP` ያልበሰተ ጭነት ወደ ግባሽ ማቅረብ ይቀይራል እና ያለራስ ቁጥር ይከፈሳል።

`LocalMutRaw` ለኪኔል የሚሰጠው ቶከን ነው፤ `LocalBufMut` `into_raw` ታይቶ ቅድመ-ፍታውን ይሰጣል፣ `into_raw_mut` ሙሉውን አቅም ይሰጣል።

### ገጽ መጠን እና ውህደት

`ALIGN_4K` (4096) ቀጥተኛ I/O ያነሰ ውህደት ብቻ ነው፣ ከኬርነል መሠረት ገጽ ጋር እኩል አይደለም፦ Apple Silicon መሠረት ገጽ 16 KiB ነው፣ አንዳንድ arm64 Linux 64 KiB ነው። `PageArena` ማገናኛ ርዝሚያ፣ `discard_range` ምላሽ ግፊት እና ሁለተኛ ኦፊት `F_NOCACHE`/ቀጥታ ጽሕፈት ማስተካከያ በመሠረት ገጽ መሠረት መስራት አለባቸው።

- `page_byte`፦ የአሁን ሂደት መሠረት ገጽ፣ በUnix ላይ `sysconf(_SC_PAGESIZE)` ይገልጻል፤ `feature = "std"` ሲጠቀም `OnceLock` በአንድ ጊዜ ብቻ ይከፍላል፣ `no_std + alloc` ግንባታ በእያንዳንዱ ፍለጋ ይጠይቃል፣ `OnceLock` አይጠቀምም፤ Windows፣ Miri እና ብላብ ማሽን ወደ `ALIGN_4K` ይመለሳሉ።
- `io_align`፦ `ALIGN_4K.max(page_byte())`፣ ቀጥተኛ I/O እና መግለጫ ደረጃ ያለ-ካሽ ንብረት ይህን ደረጃ ይጠቀማሉ።
- `page_round_up` / `page_round_down`፦ ርዝሚያን ወደ ሙል መሠረት ገጽ ወደ ላይ/ታች ያጠጋጋል፤ ወደ ላይ ያልፋት ወደ `usize::MAX` ይሰጋል፣ አቅራኚ ሲያስፈልግ ከገጽታ ማረጋገጫ ይወዳጃል።
- `PageArena`፦ `try_new` ችሎታን ወደ ሙል መሠረት ገጽ ይጠጋጋል፣ `len` ሁልጊዜ መሠረት ገጽ ኢንቲጀር እጥፊት ነው፤ `discard_range` ወደ ውስጥ ወደ ሙል መሠረት ገጽ ብቻ ይቀነሳል፣ በገጾች ላይ ያለ ልዩነት ቡርሻ ገጽ ውሂብ አይጎዳም።

### ገጽ-ቁጥብ ፖል

`SizeClass` አምስት-ደረጃ ቁጥብ መጠን ነው፣ `CLASS_CNT` 5 ነው።

- `K1` / `K2` / `K4` / `K16` / `K64`፤ `block_size` በቅደም ተከተል 1፣ 2፣ 4፣ 16 እና 64 KB ናቸው።
- `block_per_arena`፤ ጠቅላይ ሶስት ደረጃዎች በአንድ ገጽ-ቁጥብ ክልል 64 ቁጥቦች፣ `K16` 32 ቁጥቦች፣ `K64` 16 ቁጥቦች።
- `arena_byte_len`፤ ቁጥብ መጠን በቁጥር ቁጥር ይባዛል፣ ሁልጊዜ 4KB ሙሉ ብዜት ነው።
- `for_size`፤ ይህንን መጠን የሚያጠቃቅም አነስተኛ ደረጃ፣ ዜሮ ወይም ከ64 KB በላይ `None` ይመልሳል።

`PoolCfg` የጭማሪ ስትራቴጂን ይገልጻል፣ `new` በቅድመ-ግምት ገጽ-ቁጥብ ክልሎችን አያስቀምጥም፣ ሁለት ቀጣይ ነፃ-አጋማሽዎች ከከፈቱ ከሆነ ጭማሪ ይደረጋል።

- `with_min_keep_arena` / `min_keep_arena`፤ በእያንዳንዱ ደረጃ ነፃ ሲሆን ለመጀመሪያ ይቀረበታል የሚቻለው ገጽ-ቁጥብ ክልሎች ቁጥር።
- `with_idle_tick_min` / `idle_tick_min`፤ ለጭማሪ ምንጭ እንደሚፈቃድ ያለው ቀጣይ ነፃ-አጋማሽ ጊዜ።

`BufPool` በአንድ ማእከል ውስጥ አምስት ደረጃ የገጽ-ቁጥር ዞኖች ይይዛል፣ ሁሉም ዘፈን-ቁጥር ዞኖች ከማስተላለፊያ በቀጥታ ይመጣሉ፣ የቁጥር ሁኔታ በ`u64` ቢት ማፍለቂያ ውስጥ ይጫዋታል፡ ከ64 ያነሰ ዘፈን-ቁጥር ዞኖች የመጠቀም ቦታ በታራ ውስጥ ይገባል፣ ከዚያ በላይ ያሉ ወደ ተጨማሪ ቢት ማፍለቂያ ይገባሉ። ማከፋፈል እና መመለስ የፍጥነት መንገድ ናቸው፤ ሲመለስ ዘፈን-ቁጥር ዞኑ ሙሉ ሆኖ ከጥቁር ወደ ባዶ ሲቀየር ብቻ የመጠቀም ቦታ ይጻፋል፣ ሌሎች ጊዜዎች ቢት ማፍለቂያ አይነካም። የታራ ሁኔታ በ`UnsafeCell` ውስጥ ይቆያል፣ ሁሉም ስራ በአንድ መጠየቅ ውስጥ አንድ ጊዜ ብቻ ዘርፊ ጥያቄ ይወስዳል እና በድግቢ ያበቃል፣ የጥያቄ ግጭት አይፈጥርም እና `RefCell` የጊዜ-ቅይጣት ምርጫ ውዴታ አይከፍልም፤ `handle_cnt` በመዋቅር መጀመሪያ መስክ ላይ ይቆያል፣ ከ`Rc` ሒሳብ እና ከመጀመሪያ ታራ የፍጥነት መስኮች ጋር መጀመሪያ ኬሽ ሥፋት ይካፈላል፣ የመመለሻ መንገድ በመጀመሪያ ይነበባል፣ ከዚያም ወደ ባዶ ሁኔታ መነካት ወይም አለመነካት ይወስናል።

- `new` / `with_cfg` / `cfg`፤ ፖል መገንባት እና ስትራቴጂን መነበብ/ማስተካከል።
- `alloc` / `alloc_for`፤ ተወሰነ ደረጃ ወይም ያንን መጠን የሚያጠቃቅም ያነሰ ቁጥብን ማስገባት፣ የሁለተኛው ወደ ዜሮ እና ትልቅ-ጊዜ መጠኖች `None` ይመልሳል።
- `trim_idle_rss`፦ ሞኖቶኒካዊ ናኖሰከንድ ክፍያዎችን ይቀበላል፣ በሙያዊ ኢንዴክስ የተዘነበለ የሚንቀሳቀስ አማካይ በመጠቀም የከፍተኛ መሙያ ደረጃ ይገመታል፣ የባዶ የገጽ ቁጥቋ ስፈቶችን ማገናኛ ያስወግዳል ወይም ቋሚ ገጾችን በቦታው ይጥላል፣ በተጨማሪም የካሽ ያሉትን ጠጥሯል ራሶችን ይለቃል፣ የተመለሰውን መጠን ይመልሳል።
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`፡ አንድ ደረጃ ወይም ሁሉም ሕይወት ላይ በቆፎች፣ የመገናኛ ገጽ በቆፍ ዞሮች ከመገናኛ ባይቶች ቁጥር።
- መቀጠፍ ሳጥን-ቁጥርን ብቻ ይጨምራል፤ የመጨረሻ ሳጥን ሲፈታ፣ ሙሉ በሙሉ ነፃ ገጽ-ቁጥብ ክልሎች በድንገት ይፈታሉ፣ ሲሞሉት ገጽ-ቁጥብ ክልሎች በመጨረሻ ቁጥቡ ሲመለስ በእራሱ ይፈታል።
- `PoolInner` `ReclaimHook`ን ይፈጸማል፣ `BufPool` ላይ ያለው `on_reclaim` ወደ `trim_idle_rss` ያስተላልፋል፤ `has_reclaim` መወከሻ ከ `trim_idle_rss` ሀረግፈኛ ሁኔታ ግብዝ ጋር ተጣጥሟል፣ በሀረግፈኛ ሁኔታ የተጠበቀውና ዋና ገጾችን ሰብረዋል የሚባሉ ገጽ ክፍሎች እንደ ተመልሶ የሚሰበሩ አይቆጠሩም፣ ባዶ ሂደቶች ረጅም ጠብታ ይተኙሉ።
- `reclaim_weak`፦ ከፋፋሪ ጉምረት ሁኔታ ጋር የተያያዘ `Weak<dyn ReclaimHook>` ይመልሳል። ጌብ በገጽ ክፍያ ወሰን ጋር ይጸናል፣ ግራቪተር ማስተዳደሪ የግዣ ጌብ ሲያስጀምር ለ `Weak` ብቻ የሚገኘ `Rc<BufPool>` መጠበቅ አያስፈልግም።

`PooledBuf` የተጠቀመ ጽሕ-አስችላ ቁጥብ ነው፣ መስራት፣ መገለል ወይም ቶከን መፍታት ቁጥቡን ወደ ገጽ-ቁጥብ ክልል ይመልሳል።

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`፤ ታይቶ-ረዝም፣ ቁጥብ መጠን፣ ደረጃ እና ረዝም ማስተካከል።
- `as_slice` / `as_mut_slice` / `set_len`፤ ታይቶ ባይቶች እና `unsafe` ረዝም ማስተካከል።
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`፦ የመላውን ቁጥቋ ያልተጀመረ ምስልና የመጀመሪያ ባይት አድራሻ ይሰጣሉ፤ በ`len` አይቆራጩም። headroom/tailroomን ጠብቀው የሚጠቀሙ ጥሪ አድራጊዎች `len` ዜሮ ሲሆንም ማንኛውንም ማዛወር በቀጥታ ማድረስ ይችላሉ፣ መሠረታዊ አድራሻን በራሳቸው ማከፋፈል አያስፈልጋቸውም። `as_uninit_mut` የ`unsafe` ዘዴ ሲሆን፣ ጥሪ አድራጊው የሚታየውን ቅድመ ክፍል የተጀመረ ሆኖ ማቆየት አለበት።
- `open_mut`፡ በሚፈለግበት ማሳየት የሚቻለውን ርዝመት እስከ `offset + need` ማሳደግና ጽሁፍ ማድረስ የሚችለውን ቅጽ መመልስ፣ ሙሉ በሙሉ ዜሮ የተሞሉ ቦታዎችን ደግሞ ዜሮ ማጭዘን ማለፍ፤ በያለበት ቅጽ ሙሉ ቦታ ስጋት ከጠበቀ፣ የኋላውን ያልጻፈ ቅጽ በሚፈለግበት ዜሮ መሙላት።
- `freeze`፦ የሚታዩትን ባይቶች ወደ `LocalBuf` ያሳደደላል፤ ራሱንም በተገለጸ የፍቃት የመለቀቅ ጥሪ ካለው የቁጥቋ ራስ ይቀይረዋል። ራሱ ከፕሉፍ ካሽ ይወሰዳል፤ የመጨረሻው ምስል ሲጠፋ ወደ ፕሉፍ ይመለሳልና በካሽ ይገባል፤ በተረጋጋ ሁኔታ ማስጠለልም ሆነ ማላቂያ ምንም አይመድብም። የፕሉፍ ማጣቀሻዎች ሁሉ ቢለቀቁም፣ ቁጥቋው ትክክለኛውን የገጽ ቁጥቋ ስፈት ይመልሳል፤ ባዶ እሴቶችም በቀጥታ ይመለሳሉ።
- `IoBuf`፣ `IoBufMut` እና `SetLen` ያዳርጋል፤ ቶከን `PooledRaw` ሙሉ ቁጥብ ይይዛል።

### ስብሰባ

`ReadRentExt`፣ `WriteRentExt`፣ `ReadAtRentExt` እና `WriteAtRentExt` ለሁሉም ተመጣጣኝ ማፍረጎች በራሳቸው ይሰራሉ፣ ተፈጥሯዊ `impl Future` ይመልሳሉ፣ በጥቅል አይገቡም።

- `read_exact`፡ `0..buf_cap()` የሚለውን ያሟላል፤ የመጀመሪያ ጊዜ ተመጣጣኝን በቀጥታ ለፍሰት ይሰጣል፣ `Slice` አይለበስም፣ ሲሟላ ይመለሳል፣ ማዕከላዊ ክፍል ወይም `Interrupted` ብቻ ወደ ቀጣይ ሳርክል ይገባል፤ አቅም ዜሮ ቢሆን በቀጥታ ይሳካል፣ ከ`u32::MAX` በላይ ቢሆን ከመግባት በፊት ይጠራጋላል፤ ምንጭ በፊት ቢያቪ ሲቀርፍ `UnexpectedEof`፣ ፍሰት ተመጣጣኝን ሲቀንስ `InvalidData` ይረዳል።
- `write_all`፡ ሙሉውን የተነሳ ቀዳሚ ጭነት ይጻፋል፤ የመጀመሪያ ጊዜ በተመሳሳይ ሁኔታ ተመጣጣኝን በቀጥታ ያስረካል፣ በአንድ ጊዜ ሲጻፍ ይመለሳል፤ ተቀባዩ አንድ ፓይት እስኪወስድም `WriteZero` ይረዳል።
- `write_vec_all`፦ በ `total_len` መሠረት ሙሉ ቬክተርን ይጻፍ፣ ከፊት ጽሕፈት በውስጣዊ ማረጋገጫ ተቀባይ ባይቶች ይጠብቃል፣ ቀጣይ ንግግር ከትክክለኛ ሥፋት ይቀጥላል፤ `(ውጤት, ተቀባይ ባይቶች, ዋና ቬክተር)` ይመልሳል፣ ሲወድቅ ተጻፈረ መጀመሪያን እንዲሁ ይሰጣል፣ ጠያቂ በዚህ ምክንያት ሙሉ ተደጋጋሚ ማድረስ ይቻላል ወይ አይቻልም ይወስናል።
- `write_pair_all`፦ በ `IoPair` በአንድ ጊዜ ሁለት ቅጽል ክፍሎችን ያስቀራውርላል፤ የግምገማ ሥር ስርዓት ማንኛውንም ጥግ አልተቀበለም እና ተከፋፈለ-ተሰብሰበ ጽሕፈታን በ `Unsupported` ስር ከጠበቀ፣ በራስ-ሰር በተከባበረ ሁኔታ ሁለት ተከብብ `write_all` ይመለሳል፣ ሁለቱንም ቅጽሎች ከፈጸሙ ያቆሙበት መንገድ ይመልሳል።
- `read_exact_at`፤ በ `&self` ከ `off` ጀምሮ ቀጣይ-ማሰብ ማንበብ፣ ውጥ-ጊዜው ከግጭጥሞ ጋር ይቀድሳል፤ ውጥ-ጊዜዎች ድምር ከ `u64` ሲሳፋፍ `BufError::OffsetOverflow` ይሰጣል።
- `write_all_at`፡ በ `&self` ሙሉ የተመሠነበረ መጀመሪያ ክፍልን በአቀማታ ይጻፋል፣ በአንድ መስታወት ላይ ግለሰባዊ ክፍሎች ለአብሮ መጻፍ ይፈቅዳል።

በእያንዳንዱ መተላለፊያ ስህተት ሲሆን ባፈሩ ከስህተቱ ጋር ይመለሳል።

### ጋራ ግዕዝ

`copy_managed` እና `copy_managed_pooled` ጋራ ተነባቢውን በእያንዳንዱ ክፍጣት ወጥፊ ይጽራሉ፤ ሥፋቱ ቅድመ-ማግባብሺ ይቅጠፋል፣ ከዚያ `consume` ሊዝ ይወስዳል፣ ከዚያ ጽሕ ይመላል፣ ስለዚህ ጽሕ ተነባቢውን የሞገድ-መካከል አይጠቀምም።

- ሁለቱም ተመሳሳይ ሉፕ ይካፈላሉ፦ የተያዘ ችሎታ ከአሁን ማስታረቅ ሲያነስ ዳግም ይፈላል፣ እንዲሁም ይጠቀማል፤ ማስታረቅ በመጀመሪያ ቅዳራ ወደ ጊዜያዊ ይግባና `set_len` ይሰራል፣ ከዚያ `consume` ይወዳጃል።
- `copy_managed`፦ የመጀመሪያ ንግግር ጠጣር 64 KB ያለ-ራስ `LocalBufMut` ጊዜያዊ ይጫወታል።
- `copy_managed_pooled`፤ የመጀመሪያ ዙር በሥፋት መጠን ከፖል ያነሰ መጠን ይሰጣል፣ ሥፋቱ ሲጨምስ ከፍተኛ በኩል ወደ `K64` ይወጣል፣ ከሁሉም ደረጃዎች በላይ ሲሆን `InvalidInput` ይሰጣል፤ ቅድመ-ማግባብሺው ከፖል ነው፣ ስህተት ወይም ማቆም ሲሆን በቀጥታ ይመለሳል።
- ሁለቱም ለጽሕ ወዳኛው የተቀበሉትን ባይቶች ጠቅላላ ቁጥር ይመልሳሉ፣ ሲጋጭ ከ `u64` ሲሳፋፍ `InvalidData` ይሰጣል።

ሁለቱ ይለያያሉ በቅድመ-ማግባብሺውን ምንጭ ብ

### ጥቅሶች እና ግንባታ ገብታ

በቅድመጠቃቅሻ `std` ተቆጣጠሯል፤ ቢጠጣ በ `#![no_std]` + `alloc` ጋር ይቀላጥፋል፣ እንደ `aarch64-unknown-none`፣ `x86_64-unknown-none` ያሉ የኦፔሬቲንግ ሲስተም የሌላቸው ግብቶች ላይ መጠቀም ይቻላል።

- `default = ["std"]`፦ የማዕከል ተግባር አይቀይርም።
- `std`፦ የ`std::io::Error` ቀሳቾችን ብቻ ይጨምራል፤ እንዲሁም `hio_trait/std` እና `thiserror/std`ን ያለ ለውጥ ያስተላልፋል።
- Unix `libc` ግባው በራሱ ጥቅሶችን ይጥፋል፣ `--no-default-features` `#![no_std]` ግንባታ ስለዚህ ይጠቀማል።

`std` ሳይኖር፣ `BufError` ወደ `hio_trait::IoError` ገና ሊቀየር ይችላል፣ `std::io::Error` ማስተካከያ ብቻ በገብታ ይቆጠባል። ብላብ ማሽን ተርግት ገጽ ክፍያ አቅራኚ ከጠቅላላ አቅራኚ `alloc_zeroed` ይገባል፣ ልቀት `dealloc` ይገባል፣ `discard_chunk` `false` ይመልሳል።

### ስህተቶች

`BufError` `CapOverflow { cap }`፣ `SliceOutOfBound { start, end, limit }` እና `OffsetOverflow { off, delta }` ሦስት ቅጥጥር አሉት። `std` ሲገፋ ወደ `io::Error` ማስተካከያ በአንድነት ወደ `InvalidInput` ይገናኛል፤ በማንኛውም ጥቅሳት ጥምረት ወደ `hio_trait::IoError` ሊቀየር ይችላል።

## የፍጥነት ምርመራ ዝርዝር

${ ./bench/detail.md }
