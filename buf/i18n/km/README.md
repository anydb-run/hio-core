# hio_buf

កម្រិតមូលដ្ឋាន buffer របស់ hio runtime ផ្តល់ aligned storage ទិដ្ឋភាពកំបៀត local ownership មិន-អាតូមិច page-aligned page block pool និង read/write combiner ដោយមិនត្រូវការ boxing សម្រាប់ single-core event loop។

ការwołaniaអាន/សរសេរប្រភេទ completion ពេល kernel កាន់ buffer ស្ថានភាព user-space មិនអាចទុក exclusive pointer ទេ ពេលត្រឡប់មកវិញ buffer ត្រូវតែត្រឡប់វិញដដែល។ `hio_buf` ចាក់ constraints ទាំងនេះជា type ដោយផ្ទាល់៖ អាសយដ្ឋានស្ថិរក្នុង lifetime ownership ត្រូវបានដកចេញទាំងមូលរួច build ឡើងវិញ ការបរាជ័យ ឬ cancellation មិនបង្ក allocation leak ទេ។

## វាយតម្លៃសមត្ថភាព

${ ./bench.md }

## មុខសម្បត្តិស្នូល

- ប្រទេសមិនទុកសំណព្យាយាម៖ ទូកែនកាន់កាប់ម្ចាស់ភាពក្រុមទាំងមូល ខណៈខនប្រើប្រាស់គ្មានសំណព្យាយាមរលោងទេ។
- អាសយដ្ឋានថេរ៖ ទិន្នន័យឯកសេរីត្រូវបានលើកឡើងទៅជាក្រុមចែករំលែកមុនពេលប្រទេសទៅខន ការផ្ទេរទូកែនមិនធ្វើឱ្យផ្ទាំងអសក្រិយាទេ។
- ទិដ្ឋភាពក្រឡង់៖ ការបម្រាស់រក្សាជា `u32` ការកាត់ចម្លងម្តងម្ដងមិនបំណែងរាល់ម្ដងទៀតទេ។
- ការរាប់មិនអាតូម៖ ក្នុងមួយកូរប្រើចំនួនគ្របគង់រក្សាចំនួនម្ចាស់ ខ្វះបញ្ជាអាតូម។
- ម្ចាស់ mutable កំបៀត៖ `LocalBufMut` ប្រើ `Backing` ដែលមាន tag ដាក់ "raw allocation" និង "shared header" ទៅក្នុង 32 bytes ការ reclamation ព្រេងមុខមិនត្រូវការ base address field ដាច់ដោយឡែកទេ។
- ការ freeze ដោយ allocation មួយដង៖ `LocalBufMut::with_shared_cap` ដាក់ allocation header និង payload ត្រង់ បន្ទាប់មក `freeze` គ្រាន់តែ transfer header ដែលមានរួចហើយ បង្ក់ការ allocation លើកទីពីរ។
- ការរៀបរាប់ block កម្លាំង៖ `BufPool::total_live_block_cnt` បូកសរុបចំនួន block កំពុងប្រើទាំង 5 size class។
- ការបូលកម្មគ្មានការចម្លង៖ ការផ្អាកគ្រាន់តែផ្ទេរកម្មសិទ្ធិ ដោយប្លុកនឹងត្រូវបានប្រគល់វិញនៅពេលទិដ្ឋភាពចុងក្រោយបំផុតត្រូវបានដោះលែង ក្បាលត្រូវបានរក្សាទុកក្នុងកាស្សែរបូលដើម្បីប្រើឡើងវិញ ហើយក្នុងស្ថានភាពធម្មតា ការផ្អាកមិនបង្កើតការចែកចាយទំហំថ្មីទេ។
- ដៃគ្រប់បូលកម្មប្រកបដោយភាពរួមបញ្ចូល៖ `PooledBuf` និង `ManagedBuf` មានទំហំថេរ 24 បៃ ដោយប្រវែង កម្រិត និងស្លាកស្លុតត្រូវបានសង្កត់ទៅក្នុង `u32` មួយ។
- ការទាញមកវិញពេលស្ងាត់៖ តាមទឹកខ្ពស់បំផុតដំណើរការ ចែងតើដោះសោយដំណាក់កាលឬបោះបង់ទំព័រនៅស្ថិតក្នុងកន្លែង។
- ការបង្កើតភាពស្តង់ដារ page size៖ `page_byte` អាន base page របស់ process `io_align` យកតម្លៃធំជាងក្នុងចំណោម base page និង `ALIGN_4K` `page_round_up` / `page_round_down` សម្រាប់ page block mapping និង reclaim span; page 16 KiB របស់ Apple Silicon មិនត្រូវបានគេចាត់ទុកជា 4 KiB ទេ។
- បរាជ័យមិនបាត់បង់ប៊្លងក្នុង៖ កូមបីណេអ័រប្រទេសកំហុសជាមួយប៊្លងក្នុងជាមួយគ្នា។
- តាមលក្ខណៈ default `no_std` + `alloc` អាច compile បានលើ target ដែលមិនមាន OS ផងដែរ `std` គ្រាន់តែបន្ថែម error conversion របស់ std library។

## រចនាសម្ព័ន្ធគ្រងឯកសារ

- `src/lib.rs`៖ ការចម្អែកម៉ូឌុល កម្មវិធីចំហទាំងអស់ត្រូវបាននាំចូលពីឫស crate។
- `src/error.rs`៖ `BufError` និងការបំប្លែងទៅ `io::Error`។
- `src/sys.rs`៖ ការwołania system ឯកជន និង cache page size ការស្នើ large page mapping និង release របស់ page block និងការបោះបង់ resident page។
- `src/raw.rs`៖ `IoPair`។
- `src/aligned.rs`៖ `ALIGN_4K` និង `AlignedBuf`។
- `src/slice.rs`៖ `Slice` និងលក្ខណៈពង្រីកការកាត់ចម្លងសម្រាប់អាន/សរសេរ `IoBufExt` ជាមួយ `IoBufMutExt`។
- `src/local/`៖ `LocalBuf`, `LocalBufMut` និងតូកែន `LocalRaw`, `LocalMutRaw`។
- `src/pool/`៖ `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` និង `CLASS_CNT`។
- `src/managed.rs`៖ `ManagedBufPool` និង `ManagedBuf` សម្រាប់ប្រើវិញគម្លាតប៊័ផ្សារស្វ័យប្រវត្តការទទួលរបស់បក់សាហ្វវ័របណ្តាញ; `new` នៅពេលរៀបចំបកស្រាយ `buf_len` ទៅជាជានិក្ខទំហំហើយរក្សាទុក, `acquire` កាន់ប្លុកពីជានិក្ខនោះដោយផ្ទាល់, ហើយនៅពេលលើសពីជានិក្ខអតិបរមាវារាយការណ៍មិនគាំទ្រ។
- `src/comb.rs`៖ លក្ខណៈកូមបីណេអ័រ 4 ជាមួយ `copy_managed` និង `copy_managed_pooled`។
- `examples/buf_basic.rs`៖ ការបង្ហាញពេញលេញដែលអាចដំណើរការបាន។

## ការប្រើប្រាស់ និង ប្រអប់ស្ក្រី

```rust
//! ស្វែងរកមូលដ្ឋានរបស់ `hio_buf`៖ aligned storage និង compact view non-atomic local ownership
//! page-aligned page block pool និង rental-based stream combiner
//! ទាំងអស់ត្រូវបាន drive ដោយ simple single-file executor នៅលើ simulated transfer បែប fragment-based។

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

/// បញ្ជា `fut` រហូតដល់ស្រេចលើ thread បច្ចុប្បន្ន។
///
/// រាល់ simulated transfer ខាងក្រោមសុទ្ធតែបញ្ចប់ដោយមិនចាំបាច់ដក់ wake-up មួយ busy loop គ្រប់គ្រាន់។
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// ប្រភព fragment៖ `read` ម្តង ចេញត្រឹម `frag` bytes ប៉ុណ្ណោះ។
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
    // SAFETY: ការចម្លងខាងក្រោមបង្កើត `0..take` ឱ្យបានត្រឹមត្រូវ ហើយ `set_len` បង្ហាញដែនដូចគ្នា។
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: ចាប់ពី `pos` នៅក្នុង payload មាន `take` bytes អាចអានបាន
    // target buffer មាន `buf_cap()` bytes អាចសរសេរបាន។
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: ការ copy ខាងលើ initialize ត្រឹម `take` bytes ខាងមុខត្រឹមត្រូវ។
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

/// ទិសដៅ fragment៖ `write` ម្តង ទទួលត្រឹម `frag` bytes ប៉ុណ្ណោះ។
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
      // SAFETY: បន្ទាប់ពី split រាល់ owned buffer ត្រូវនឹង entry មួយ
      // `take` នៅតែស្ថិតក្នុង readable range នោះ។
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` ជា token តែមួយដែលមិនទាន់ត្រឡប់មកវិញក្នុងការwołaniaនេះ។
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// ប្រភព managed៖ `fill_buf` វិល window ត្រឹម `frag` bytes។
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
  // Aligned storage និង compact view។ `slice_mut` បើក write window
  // `read_exact` បំពេញវា `into_inner` ត្រឡប់ម្ចាស់ បន្ទាប់មក `slice`
  // អាន initialized prefix មិនដាក់ allocation ម្តងទៀតទេ។
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Owned buffer ពីរ រួបរួមជា scatter-gather vector មួយ សម្រាប់ការwołaniaតែម្តង។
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

  // Local ownership។ Frozen prefix និង frozen tail ចែករំដង allocation តែមួយ
  // slicing មិនបង្កការ copy ទេ block ត្រូវបាន reclaim ពេលវាទៅជា sole owner។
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

  // Page block pool។ យក block តូចបំផុតដែលសមស្រប បំពេញដោយ fragment read រួច freeze ដោយមិន copy
  // ពេល frozen view ត្រូវបាន drop block ត្រូវបានត្រឡប់ idle page block region ត្រូវបាន unmap នៅពេល trim ដងបន្ទាប់។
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

  // Rental-based combiner។ `read_exact` បំពេញ fragment source `write_all` លុបអស់ fragment sink
  // `copy_managed_pooled` ធ្វើឱ្យ window របស់ managed reader ឆ្លងកាត់ pooled block ដដែល។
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

សម្រាប់ការបង្ហាញពេញលេញដែលអាចដំណើរការបាន សូមមើល [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs)។

## ប្រអប់ស្ក្រី

### ការរក្សាទុករៀបចំតាមរន

អាសយដ្ឋានដើម `AlignedBuf` បានរៀបចំតាមរន `ALIGN_4K` (4096 បៃ) ស្ថាប័នកាន់ 24 បៃ សម្រាប់អាន/សរសេរដោយផ្ទាល់ វាកាន់កាប់ការបំណែងទាំងមូលដោយឯករាជ្យ អាចផ្ទេរឆ្លងកាត់ធូរ ប៉ុន្តែមិនចែករំលែកបៃដែលអាចសរសេរបានទេ។

- `try_with_cap` / `with_cap`៖ បំណែង `cap` បៃ ប្រវែងដែលមើលឃើញស្មើសូន្យ នៅពេលលក្ខណៈមិនអាចបំប្រើបាន អ្នកមុនត្រឡប់ `BufError::CapOverflow` អ្នកក្រោយភ្លាមៗខក។
- `with_zeroed`៖ បំណែង `cap` បៃ និងបំលែងសូន្យ ប្រវែងដែលមើលឃើញស្មើសមត្ថភាព។
- `from_slice`៖ បំណែងនិងចម្លង `src` ប្រវែងដែលមើលឃើញស្មើប្រវែងកិរ៉ាក់។
- `cap` / `len` / `is_empty`៖ សមត្ថភាព ប្រវែងដែលមើលឃើញ និងការពិនិត្យទទេ។
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`៖ អាសយដ្ឋានបៃដើម និងមុខដែលមើលឃើញ។
- `clear` / `truncate` / `set_len`៖ លាក់បៃទាំងអស់ កាត់ប្រវែង និងកែសម្រួលប្រវែងដែលអាចមើលឃើញ; `set_len` ជា `unsafe` ដូច្នេះភាគីហៅប្រើត្រូវធានាថាប្រវែងថ្មីមិនលើសទំហំសមត្ថភាពទេ។

តម្លៃទទេប្រើផ្ទាំងរលោងមានអាសយដ្ឋាន `ALIGN_4K` កិរ៉ាក់ប្រវែងសូន្យនៅតែត្រឹមត្រូវ `Deref` `AsRef` និង `AsMut` ទាំងអស់ទាក់ទងទៅមុខដែលមើលឃើញ។ ទូកែន `IoBuf` គឺជាអាសយដ្ឋាន សមត្ថភាព និងប្រវែង `IoBufMut` បន្ថែមប្រទេសសមត្ថភាពទាំងមូលទៅខន។

### ទិដ្ឋភាពក្រឡង់

`Slice<B>` រក្សា `start..end` លើ buffer កម្រិតខាងក្រោម offsets ទាំងពីរត្រូវបានសង្កត់ជា `u32` `Slice<Vec<u8>>` លើ 64-bit target គឺ 32 bytes ឈ្លះ លើ 32-bit target គឺ 20 bytes ការ slice ឡើងវិញមិនដាក់ allocation ទេ។

- `Slice::new` / `new_mut`៖ ពិនិត្យជួរដាច់ដោយមុខដែលបានបំលែង និងសមត្ថភាពសរសេរដាច់ដោយឡែក ក្រៅជួរត្រឡប់ `BufError::SliceOutOfBound` ការបម្រាស់ចុងដែលរត់ចូល `u32` មិនបានត្រឡប់ `CapOverflow`។
- `into_inner` / `as_inner` / `as_inner_mut`៖ ទាញមកវិញ ឬខ្ចីម្ចាស់ភាព អ្នកក្រោយប្រឡងចេញពីទិដ្ឋភាព។
- `start` / `end` / `range`៖ ការបម្រាស់ដាច់ដោយមិនអាស្រ័យលើប៊្លងក្នុងក្រោម។
- `flatten`៖ រួបរួម view ពីររយៈទៅរយៈតែមួយ offsets ស្រាប់តាម outer buffer បំផុត។
- `IoBufExt::try_slice` / `slice`៖ កាត់ចម្លងទិដ្ឋភាពសម្រាប់ប៊្លងក្នុងអានដាច់ដោយឡែក `slice` ខកពេលក្រៅជួរ។
- `IoBufMutExt::try_slice_mut` / `slice_mut`៖ កាត់ចម្លងទិដ្ឋភាពសរសេរបានសម្រាប់ប៊្លងក្នុងសរសេរបានដាច់ដោយឡែក។

`Slice` បំពាក់ `IoBuf` `IoBufMut` និង `SetLen`៖ នៅពេលបំបែក ផ្ទេរអាសយដ្ឋានក្រោមទៅមុខដែលមើលឃើញ ទូកែនកាន់កាប់ការបំណែងទាំងមូល ពេលស្របមកវិញកសាងទិដ្ឋភាពដូចគ្នាតាមទូកែន។

### វ៉ិចត័រពីរផ្នែក

`IoPair<A, B>` គឺជាជុំពីរប៊្លងក្នុង វាលប្រាសាទ កិច្ចសន្យាមួយដងអាចប្រកាសផ្នែកពីរ។

- `new` / `into_inner`៖ ក្រុះក្រាំ និងទាញមកវិញម្ចាស់ភាពទាំងពីរ។
- `IoVecBuf`៖ `vec_len` តែង 2 `total_len` ជាផលបូកប្រវែងបំលែងទាំងពីរ `into_raw_vec` សរសេរច្រើនបំផុត 2 តារាង។
- `IoVecBufMut`៖ `total_cap` ជាផលបូកសមត្ថភាពទាំងពីរ `into_raw_mut_vec` សរសេរច្រើនបំផុត 2 តារាងសរសេរបាន `set_vec_len` បំពេញផ្នែកទីមុនជាមុនសិន បន្ទាប់មកបំណែងផ្នែកទីពីរ។

បន្ទាប់ពីបំបែកប៊្លងក្នុងទីមួយ ការពារកាន់កាប់ទូកែនជាមុនសិន ពេលបំបែកទីពីរខក ការពារស្របទីមួយមកវិញ មិនរំលាយក៏មិនបំភ្លេញពីរដងទេ។

### ម្ចាស់ភាពក្នុងក្រុម

`LocalBuf` និង `LocalBufMut` ជាម្ចាស់ភាពមួយកូរតែមួយ ចំនួនសំណព្យាយាមរក្សាទុកក្នុង `Cell<u32>` កម្មវិធីសម្គាល់ថាមិន `Send` ក៏មិន `Sync` ដែរ។

`LocalBuf` មានវិធីស្តុកទុក 3 ប្រភេទ៖ ទម្ងន់ដែលមិនលើស `INLINE_CAP` (23 បៃ) ដាក់ក្នុងតម្លៃ; ទម្ងន់ស្តាទិកមកវាយ `&'static [u8]`; ទម្ងន់ធំជាងនេះដាក់ក្នុងប្លុកចែករំលែក. ប្លុកចែករំលែកមានក្បាល 2 ប្រភេទ៖ ប្លុកធម្មតាដាក់ `RcShared` 16 បៃ និងទម្ងន់នៅក្នុងការចែករាយដេរតែមួយ, ក្បាលបំបែក `DetachedShared` ចែករាយដេរដាច់ដោយឡែក បង្ហាញទៅប្លុកខាសដែលមានទំហំត្រឹមត្រូវ. តែមាន `LocalBuf` ដែល implement `Clone` ប៉ុណ្ណោះ៖ ទម្ងន់ inline ចម្លាង byte ម្នាក់ៗ, ទម្ងន់ស្តាទិកចែករំលែក, ប្លុកចែករំលែកបន្ថែម 1.

`LocalBuf` implement `Deref<Target = [u8]>` និង `AsRef<[u8]>`, `LocalBufMut` បន្ថែម `DerefMut` និង `AsMut<[u8]>`.

- `INLINE_CAP`៖ ដែនកំណត់អតិបរមាទម្ងន់ inline, ថេរ 23.
- `new` / `from_static`៖ តម្លៃទទេមិនបំណែងទេ ទិន្នន័យស្តាទិកមិនចម្លងទេ។
- `copy_from_slice`៖ ចម្លងបរិមាណទិន្នន័យចូលក្នុងតម្លៃ inline ឬប្លុករួមធម្មតា។
- `from_vec`៖ បរិមាណទិន្នន័យមិនលើស `INLINE_CAP` ចម្លង inline បរិមាណទិន្នន័យធំជាងនេះទទួលជំនួសការចែកចាយ heap របស់ `Vec` ដោយផ្ទាល់ មិនចម្លង មិនចែកចាយឡើងវិញ vector ទទេមាត់ត្រូវប្រើដូចការចម្លងធម្មតា ហើយ free ដោយខ្លួនឯង។
- `len` / `is_empty` / `as_slice`៖ បៃដែលមើលឃើញ។
- `slice`៖ ទិន្នន័យឯកសេរីចម្លងទៅជាតម្លៃឯកសេរីថ្មី ទិន្នន័យស្តាទិក និងក្រុមចែករំលែកចែករំលែកដោយមិនចម្លង ក្រុមចែករំលែកបូកមុនពេលផ្ទេរផ្ទាំង។
- `split_to` / `split_off`៖ បំបែកបៃដែលមើលឃើញជាពីរនៅទីតាំងកំណត់ ក្រុមចែករំលែកកាន់តែបូកសំណព្យាយាម និងផ្ទេរផ្ទាំង ទិន្នន័យឯកសេរីចម្លងក្នុងកន្លែង។
- `try_into_mut`៖ ជោគជ័យគ្រាន់តែពេលបរិមាណទិន្នន័យជាប្លុករួមធម្មតា ឬក្បាលដាច់ ហើយ `ref_cnt == 1` បរិមាណទិន្នន័យ inline ស្តាទិច នៅមានម្ចាស់ផ្សេងទៀត ព្រមទាំងប្លុក pooled ទាំងអស់ត្រឡប់ដូចដើម។ ក្បាលដាច់ដាច់ក្បាលដោយខ្លួនឯង ត្រឡប់ទៅជា buffer raw ដែលអាចសរសេរបានដោយ base address និង capacity ដើម។ ពេលជោគជ័យ `len > 0` ពី `ptr` ដល់ទីបញ្ចប់ប្លុកអាចសរសេរបាន `len == 0` ទទួលយក prefix ដោយផ្ទាល់។

`IoBuf::into_raw` របស់ `LocalBuf` លើកទុកទិន្នន័យផ្នត់ដែលមិនទទេទៅប្លុកចែករំលែកជាមុន, ការដឹកតូកែនចេញមិនធ្វើឱ្យអាសយដ្ឋានដែលបានឱ្យគ្រនិចបាត់បង់ឡើយ; ទិន្នន័យផ្នត់ទទេផ្តល់ត្រឡប់អាសយដ្ឋានក្លាហានដែលមានប្រវែងសូន្យ។ តូកែន `LocalRaw` ទទួលតម្លៃដើមពេញលេញ, `from_raw` យកវិញដោយផ្ទាល់។

`LocalBufMut` គ្មានផ្លូវ inline ហើយមិនបម្រើ `Clone`៖ `with_cap` ពេល `cap > 0` ចែកចាយប្លុក raw ដាច់ដោយឡែកដែលមាន `cap` ប៊ាយផ្ទាល់ មិនបន្ថែម header ទេ ដូច្នេះការស្នើសុំ 4 KiB ជ្រួញទៅ size class 4 KiB របស់ allocator ឱ្យត្រឹមត្រូវ `cap == 0` ដូច `new` មិនចែកចាយ។ Drop ដោយឯកទេស free ប្លុក raw ដោយផ្ទាល់។

- `new` / `with_cap` / `with_shared_cap`៖ បង្កើតតម្លៃទទេ, ចែករាយដេរប្លុកខាសដែលមាន `cap` បៃត្រឹមត្រូវ, ឬចែករាយដេរក្បាលចែករំលែក និងទម្ងន់ក្នុងពេលតែមួយ សម្រាប់ `freeze` ក្រោយមកផ្ទេរតាមដោយផ្ទាល់.
- `len` / `cap` / `is_empty` / `remaining_mut`៖ ប្រវែងដែលមើលឃើញ សមត្ថភាព ពិនិត្យទទេ និងកម្រិតសរសេរបាននៅសល់។
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`៖ អាន/សរសេរបៃដែលមើលឃើញ និងកែប្រែប្រវែង `set_len` គឺ `unsafe`។
- `clear`៖ លាក់ byte ទាំងអស់ ហើយពេលជាម្ចាស់តែមួយ គណនា prefix ទទេនៅដើមប្លុកត្រឡប់ទៅ capacity ក្បាលដាច់ដាច់ក្បាលដោយខ្លួនឯង ត្រឡប់ទៅស្ថានភាពគ្មានក្បាល។
- `reserve`៖ ពេល capacity ដែលនៅសល់គ្រប់គ្រាន់ មិនចែកចាយ ពេលជាម្ចាស់តែមួយ ហើយប្លុកទាំងមូលគ្រប់គ្រាន់ ផ្ទេរ prefix ត្រឡប់ទៅដើមប្លុក ហើយទទួលយក prefix មិនដូច្នេះចែកចាយប្លុក raw ថ្មី capacity យកតម្លៃធំបំផុតជាអនុភាព `len + additional` `GROW_MIN` (64) ជាមួយ capacity ចាស់ដងពីរ រួចចម្លង prefix។
- `put_slice` / `put_u8`៖ ធានាទីបំផែតជាមុនសិន បន្ទាប់មកបន្ថែម។
- `split_to_frozen` / `freeze`៖ កកសម្រេច byte ទាំង `at` ទាំងមុខ ឬទាំងអស់ទៅជា `LocalBuf` ដែលអានបានតែ រួមប្លុកតែមួយជាមួយតម្លៃ mutable ហើយ interval មិនតាន់គ៓ា ប្លុកគ្មានក្បាលពេលរួមដំបូង បន្ថែមក្បាលដាច់ `freeze` បរិមាណទិន្នន័យមិនលើស `INLINE_CAP` ផ្លាស់ទៅចម្លង inline ហើយ free ប្លុក raw។

`LocalMutRaw` ជាទូកែនប្រគមទៅខន `into_raw` របស់ `LocalBufMut` ប្រគមមុខដែលមើលឃើញ `into_raw_mut` ប្រគមសមត្ថភាពទាំងមូល។

### ទំហំ page និង alignment

`ALIGN_4K` (4096) គឺជា minimum alignment សម្រាប់ direct I/O ប៉ុណ្ណោះ មិនស្មើនឹង kernel base page៖ base page របស់ Apple Silicon គឺ 16 KiB arm64 Linux ខ្លះគឺ 64 KiB។ Mapping length នៃ `PageArena` reclaim span នៃ `discard_range` និង `F_NOCACHE`/direct-write offsets របស់ backend ត្រូវតែគណនាតាម base page។

- `page_byte`៖ base page របស់ process បច្ចុប្បន្ន លើ Unix ត្រូវបាន resolve ដោយ `sysconf(_SC_PAGESIZE)`; ពេល `feature = "std"` ប្រើ `OnceLock` cache តែម្តង ការ build `no_std + alloc` query រៀងរាល់ដង មិនប្រើ `OnceLock`; Windows, Miri និង bare-metal fallback ទៅ `ALIGN_4K`។
- `io_align`៖ `ALIGN_4K.max(page_byte())` direct I/O និង descriptor-level non-cached transfer ប្រើ granularity នេះស្របគ្នា។
- `page_round_up` / `page_round_down`៖ កំណត់ length ឡើង/ចុះទៅ whole base page; ពេល round up overflow ឈប់នៅ `usize::MAX` ពេលត្រូវការ allocation នៅតែត្រូវបាន reject ដោយ layout check។
- `PageArena`៖ `try_new` round up capacity ទៅ whole base page `len` តែងតែជា multiple ពេញលេញនៃ base page; `discard_range` គ្រាន់តែ shrink ចូលក្នុង whole base page កន្លែង cross-page មិនខ្ចាត់ data នៃ sub-page ដែលនៅសរីរាង្គ។

### អាងក្រុមទំព័រ

`SizeClass` ជាកម្រិតទំហំក្រុម 5 កម្រិត `CLASS_CNT` គឺ 5។

- `K1` / `K2` / `K4` / `K16` / `K64`៖ `block_size` គឺ 1 2 4 16 និង 64 KB ដាច់ដោយឡែក។
- `block_per_arena`៖ កម្រិត 3 ក្រោមជាងនេះ តំបន់ក្រុមទំព័រមួយមាន 64 ក្រុម `K16` មាន 32 ក្រុម `K64` មាន 16 ក្រុម។
- `arena_byte_len`៖ ទំហំក្រុមគុណចំនួនក្រុម តែងជាដង់ចំនួនគត់នៃ 4KB។
- `for_size`៖ កម្រិតតូចបំផុតដែលអាចទទួលទំហំនេះបាន ទម្ងន់សូន្យ ឬលើស 64 KB ត្រឡប់ `None`។

`PoolCfg` ពិពណ៌នាគោលការណ៍ទាញមកវិញ `new` ដោយលំនាំដើមមិនរក្សាតំបន់ក្រុមទំព័រទេ ទាញមកវិញត្រឹមតែពេលមានជំហានស្ងាត់ជាប់គ្នា 2 ដង។

- `with_min_keep_arena` / `min_keep_arena`៖ ចំនួនតំបន់ក្រុមទំព័រដែលរក្សាទុកយ៉ាងតិចនៅពេលស្ងាត់ក្នុងកម្រិតនីមួយៗ។
- `with_idle_tick_min` / `idle_tick_min`៖ ចំនួនជំហានស្ងាត់ជាប់គ្នាបង់អោយទាញមកវិញ។

`BufPool` រក្សាតំណាងប្លុក page 5 ថ្នាក់ក្នុង core តែមួយ តំណាងប្លុក page រាល់ថ្នាក់ map ពី kernel ដោយផ្ទាល់ ស្ថានភាពប្លុកសង់ក្នុង `u64` bitmap៖ bits អាចប្រើរបស់តំណាងប្លុក page 64 ដំបូង inline នៅក្នុង bucket លើសពីនេះដាក់ក្នុង bitmap បន្ថែម។ ការចែកចាយ និងទទួលវិញជាផ្លូវ hot inline ពេលទទួលវិញគ្រាន់តែតំណាងប្លុក page ប្តូរពីពេញទាំងអស់ទៅមានប្លុកទទេទេ ទើបសរសេរ bits អាចប្រើ ករណីផ្សេងមិនប៉ះ bitmap ទេ។ ស្ថានភាព bucket ដាក់ក្នុង `UnsafeCell` រាល់ព្រឹត្តិការណ៍យក exclusive borrow តែម្តងក្នុងការហៅតែមួយហើយបញ្ចប់ភ្លាម មិនមាន borrow conflict ក៏មិនបង់ runtime check របស់ `RefCell` ដែរ `handle_cnt` ដាក់នៅ field ដំបូងនៃ struct រួម cache line ដំបូងជាមួយ count របស់ `Rc` ហើយ field ដំបូងរបស់ bucket ដំបូង ផ្លូវទទួលវិញអានវាមុន រួចសម្រេចថាត្រូវប៉ះស្ថានភាពទទេទេ។

- `new` / `with_cfg` / `cfg`៖ បង្កើតអាង និងអាន ឬកំណត់គោលការណ៍។
- `alloc` / `alloc_for`៖ ខ្ចីក្រុមកម្រិតកំណត់ ឬកម្រិតតូចបំផុតដែលទទួលទំហំបាន អ្នកក្រោយត្រឡប់ `None` សម្រាប់ទម្ងន់សូន្យ និងទំហំធំពេក。
- `trim_idle_rss`៖ ទទួលតម្លៃណាណូវិនាទីម៉ូណូតូនិក ហើយប៉ាន់ប្រមាណកម្រិតខ្ពស់ដោយប្រើមធ្យមចលិតទម្ងន់អិចស្ប៉ូណង់ស្យែលលើតម្លៃចំនួនពញ្ញគណិត ដោះលែងការផ្គូផ្គងតំបន់ប្លុកទំនេរ ឬបោះបង់ទំព័រដែលនៅតែស្ថិតក្នុងម៉ាស៊ីននៅនឹងកន្លែង ព្រមទាំងដោះលែងក្បាលដែលត្រូវបានផ្អាកក្នុងកាស្សែ ហើយបង្ហាញចំនួនដែលបានស្ដារឡើងវិញ។
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`៖ ប្លុកសកម្មមួយកម្រិត ឬទាំងអស់, តំបន់ប្លុកទំព័រ mapping និងចំនួនបៃ mapping.
- ការចម្លងក្រុះក្រាំតែប្រែចំនួនស្ករ ពេលស្ករចុងក្រោយត្រូវបានបំភ្លេញ តំបន់ក្រុមទំព័រស្ងាត់ទាំងស្រុងដោះដាក់ភ្លាម តំបន់ក្រុមទំព័ររវាងបំភ្លេញខ្លួនឯងនៅពេលក្រុមចុងក្រោយត្រូវបានប្រទេសវិញ។
- `PoolInner` អនុវត្ត `ReclaimHook` ដោយ `on_reclaim` របស់ `BufPool` បញ្ជូនទៅ `trim_idle_rss`; លក្ខណៈវិនិច្ឆ័យរបស់ `has_reclaim` ស្របគ្នានឹងកម្រិតសល់នៅស្ថានភាពស្ថិររបស់ `trim_idle_rss` ដោយតំបន់ប្លុកទំព័រដែលរក្សាទុកនៅស្ថានភាពស្ថិរ និងបានបោះបង់ទំព័រស្ថិតរួចរាល់ មិនត្រូវបានរាប់ជាអាចយកមកប្រើឡើងវិញ ហើយវដ្តស្វ័យប្រវត្តិសម្រាប់ទំព័រទំនេរអាចស្ងប់ស្ងាត់បានយូរ។
- `reclaim_weak`៖ ត្រឡប់ `Weak<dyn ReclaimHook>` ដែល bind នឹង shared pool state។ កង់ follow page block region មិនចាំបាច់ hold `Rc<BufPool>` ដែលមានចំណេតងសម្រាប់ `Weak` នៅពេល driver កត់ត្រា reclaim hook។

`PooledBuf` ជាក្រុមសរសេរបានដែលខ្ចីមក ការបំផ្លាញ ការកកិត ឬការបំភ្លេញទូកែន ទាំងអស់នាំក្រុមត្រឡប់ទៅតំបន់ក្រុមទំព័រវិញ។

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`៖ ប្រវែងដែលមើលឃើញ ទំហំក្រុម កម្រិត និងការកែប្រែប្រវែង។
- `as_slice` / `as_mut_slice` / `set_len`៖ បៃដែលមើលឃើញ និងការកែប្រែប្រវែង `unsafe`។
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`៖ ទិដ្ឋភាពដែលមិនទាន់បង្កើតរបស់ប្លុកទាំងមូល និងអាសយដ្ឋានបៃដំបូង មិនរងឥទ្ធិពលពីការកាត់ប្រវែងដោយ `len`; ភាគីហៅប្រើដែលរក្សាទុក headroom/tailroom អាចចាប់អាសយដ្ឋានទៅកាន់អូហ្វសេតណាមួយដោយផ្ទាល់ នៅពេល `len` ស្មើសូន្យ ដោយមិនចាំបាច់រក្សាទុកអាសយដ្ឋានមូលដ្ឋានផ្ទាល់ខ្លួនទេ។ `as_uninit_mut` ជាវិធីសាស្ត្រ `unsafe` ដូច្នេះភាគីហៅប្រើត្រូវធានាថាផ្នែកមុខដែលអាចមើលឃើញនៅតែត្រូវបានបង្កើតរួច។
- `open_mut`៖ ពង្រីកប្រវែងដែលមើលឃើញដល់ `offset + need` តាមតម្ប៉ាង ហើយត្រឡប់ slice សរសេរបាន រំលងការសម្តារសូន្យឡើងវិញចំពោះប្លុកដែលបានធ្វើការចាប់ផ្តើមពេញរួចហើយ ត្រឹមតែនៅពេលដែលសេម៉ានទិកទាំងប្លុកត្រូវបានខូចពីការសរសេរតាមរយៈទិដ្ឋភាពដែលមិនទាន់បានធ្វើការចាប់ផ្តើម នោះទើបបំពេញសូន្យតំបន់ផ្នែកខាងក្រោយដែលមិនទាន់បានសរសេរតាមតម្ប៉ាង។
- `freeze`៖ ផ្អាកប
- បំពាក់ `IoBuf` `IoBufMut` និង `SetLen` ទូកែន `PooledRaw` កាន់កាប់ក្រុមទាំងមូល។

### កូមបីណេអ័រ

`ReadRentExt` `WriteRentExt` `ReadAtRentExt` និង `WriteAtRentExt` បំពាក់ដោយស្វ័យប្រវត្តិសម្រាប់ស្តម្លាក់គ្រប់ប្រភេទ ត្រឡប់ `impl Future` ដើម មិនបិទកញ្ចប់ទេ។

- `read_exact`៖ ព្យាក `0..buf_cap()` ពេញ មុនក្រោយដំបូង hand buffer ទៅ stream ដោយផ្ទាល់ មិន wrap `Slice` ពេញហើយត្រឡប់ គ្រាន់តែ partial read ឬ `Interrupted` ទើបចូល loop បន្ត ពេល capacity ជូរចាន់ត្រឡប់ជោគជ័យ លើស `u32::MAX` បដិសេធដែលមុនពេល hand ទៅ source បញ្ចប់មុនពេល ឆ្លើយ `UnexpectedEof` stream បង្រួម buffer ឆ្លើយ `InvalidData`។
- `write_all`៖ សរសេរ prefix ដែល initialize រួចរាល់ទាំងអស់ មុនក្រោយដំបូងក៏ hand buffer ដោយផ្ទាល់ ដូចគ្នា សរសេរពេញម្តងទើបត្រឡប់ អ្នកទទួលមិន take byte មួយទេ ឆ្លើយ `WriteZero`។
- `write_vec_all`៖ សរសេរ vector ទាំងមូលតាម `total_len` បន្ទាប់ពី partial write cursor ខាងក្នុង hide accepted bytes រវិលបន្ទាប់ចាប់ផ្តើមពីទីតាំងត្រឹមត្រូវ; ត្រឡប់ `(result, ចំនួន bytes ដែលត្រូវបានទទួល, vector ដើម)` ពេលបរាជ័យ ឆ្នួលផ្តល់ written prefix ដូចគ្នា អ្នកwołaniaអាចវិនិច្ឆ័យថាអាច replay ទាំងមូលដែរឬទេ។
- `write_pair_all`៖ ប្រើ `IoPair` ដើម្បីបញ្ជូនប៊ូហ្វើរពីរផ្នែកក្នុងពេលតែមួយ; ប្រសិនបើស្រទាប់ផ្ទេរមិនទទួលអូក្តេតណាមួយ និងបដិសេធខ្ចប់សរសៃដោយ `Unsupported` វានឹងស្វ័យប្រវត្តិប្រែក្រោយទៅជា `write_all` ពីរដងតាមលំដាប់ ហើយប្រគល់ប៊ូហ្វើរទាំងពីរត្រឡប់មកដដែល។
- `read_exact_at`៖ ដោយ `&self` អានកំណត់ទីតាំងជាប់គ្នាចាប់ពី `off` ការបម្រាស់ផ្ទុកតាមចំណាប់ក្តី ការបូកការបម្រាស់លើស `u64` ឱ្យដឹង `BufError::OffsetOverflow`។
- `write_all_at`៖ ប្រើ `&self` កំណត់ទីតាំង សរសេរ prefix ដែលបាន initialize ទាំងមូល, អនុញ្ញាតឱ្យសរសេរ concurrent លើផ្នែកដែលមិនព្រួលគ្នាក្នុង handle តែមួយ.

វិធីសាស្ត្រនីមួយៗពេលមានកំហុស ប៊្លងក្នុងត្រឡប់មកវិញជាមួយកំហុស។

### ការចម្លងគ្រប់គ្រង

`copy_managed` និង `copy_managed_pooled` សរសេរបង្អួចដែលអ្នកអានគ្រប់គ្រងខ្ចីមករាល់ដងទៅម៉ាស៊ីនសរសេរ បង្អួចចម្លងចូលទំព័រទំនាក់ទំនងជាមុនសិន បន្ទាប់មក `consume` បិទ រួចទើបប្រគមសរសេរ ដូច្នេះការសរសេរមិនខ្ចីប៊្លងក្នុងរង្វង់របស់អ្នកអានទេ។

- ទាំងពីរប្រើ loop ដូចគ្នា៖ ពេល capacity នៃ staging មិនគ្រប់គ្រាន់សម្រាប់ window បច្ចុប្បន្ន ទើយទើប re-acquire មិនដូច្នោះ reuse; window ដំបូង raw copy ទៅ staging រួច `set_len` បន្ទាប់មក `consume` retire។
- `copy_managed`៖ វិលទីមួយដាក់ allocation `LocalBufMut` 64 KB ថេរ គ្មាន header សម្រាប់ staging។
- `copy_managed_pooled`៖ វដ្តដំបូងយកក្រុមតូចបំផុតដែលទទួលទំហំបង្អួចបានពីអាង ពេលបង្អួចធំឡើងត្រូវបានលើកច្រើនបំផុតដល់ `K64` លើសកម្រិតទាំងអស់ឱ្យដឹង `InvalidInput` ក្រុមទំព័រទំនាក់ទំនងមកពីអាង ពេលបរាជ័យ ឬបោះបង់ប្រទេសផ្ទាល់។
- ទាំងពីរត្រឡប់ចំនួនបៃសរុបដែលម៉ាស៊ីនសរសេរទទួល ចំនួនលើស `u64` ឱ្យដឹង `InvalidData`។

ភាពខុសគ្នារវាងទាំងពីរគឺតែប្រភពទំព័រទំនាក់ទំនង អ្នកមុនកសាងក្រុមធុំខ្លួនឯង អ្នកក្រោយប្រើវិញក្រុមអាង។

### លក្ខណៈ និង compile gate

បើក `std` តាមលក្ខណៈ default; បិទវា compile ដោយ `#![no_std]` + `alloc` អាចប្រើលើ target ដែលមិនមាន OS ដូចជា `aarch64-unknown-none`, `x86_64-unknown-none` ជាដើម។

- `default = ["std"]`៖ រក្សា conduct របស់ host ដូចដើម។
- `std`៖ បន្ថែមតែការបម្លែង `std::io::Error` ប៉ុណ្ណោះ ព្រមទាំងបញ្ជូនតាមដោយផ្ទាល់ `hio_trait/std` និង `thiserror/std`។
- អាសយ `libc` នៃ Unix បិទ default feature ការ build `#![no_std]` ជាមួយ `--no-default-features` ដូច្នេះអាចប្រើបាន។

ពេលគ្មាន `std` `BufError` នៅតែអាច convert ទៅ `hio_trait::IoError` មានតែ conversion ទៅ `std::io::Error` ត្រូវបាន gate។ Page block allocation លើ target bare-metal ឆ្លងកាត់ `alloc_zeroed` នៃ global allocator release តាម `dealloc` `discard_chunk` ត្រឡប់ `false`។

### កំហុស

`BufError` មាន variants បី គឺ `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` និង `OffsetOverflow { off, delta }`។ ពេលបើក `std` conversion ទៅ `io::Error` ត្រូវបាន map ទៅ `InvalidInput` តែមួយ; conversion ទៅ `hio_trait::IoError` អាចធ្វើបានក្នុង feature ការរួមបញ្ចូលគ្នាណាមួយ។

## លម្អិតការវាយតម្លៃប្រសាទភាព

${ ./bench/detail.md }
