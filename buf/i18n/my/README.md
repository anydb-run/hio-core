# hio_buf

hio runtime ၏ buffer အခြေခံ layer ဖြစ်ပြီး single-core event loop အတွက် aligned storage, compact view, non-atomic local owner, page-aligned page block pool, နှင့် boxing လွတ်သော read/write combinator များကို supply လုပ်သည်။

completion-based read/write call များတွင် kernel က buffer ကို hold နေစဉ် user-space မှာ exclusive pointer ကို မချန်ထားရပါ။ ပြန်ရောက်ပြီးနောက် buffer ကို မူလအတိုင်း ပြန်လှပ်ရသည်။ `hio_buf` သည် ဤ constraints များကို type များတွင် encode လုပ်ထားသည် - address သည် lifecycle အတွင်း stable ဖြစ်ပြီး ownership ကို တစ်ကြိမ်တည်း handover လုပ်ပြီး ပြန် build လုပ်သည်၊ failure သို့မဟုတ် cancellation ဖြစ်လျှင် allocation leak မဖြစ်စေပါ။

## စွမ်းဆောင်ရည် စမ်းသပ်ခြင်း

${ ./bench.md }

## အဓိက features

- handoff ၌ alias များမကျန်ရှိ - token သည် block တစ်ခုလုံး၏ ownership ကို hold လျက်ရှိပြီး၊ kernel သုံးချိန်အတွင်း dangling reference များမရှိ။
- address stable - inline payload ကို kernel သို့ hand over ခံမခင် shared block သို့ promote လုပ်ပြီး၊ token ကို move out လျှင် pointer မ invalidate ချေ။
- compact views - offsets များကို `u32` ဖြင့် store လုပ်ပြီး၊ slicing ထပ်လုပ်လျှင် allocate မလုပ်တော့။
- non-atomic counting - single core အတွင်း plain integer များဖြင့် owner count မaintain လုပ်ပြီး၊ atomic instruction များကို save လုပ်သည်။
- compact mutable owner - `LocalBufMut` သည် tagged `Backing` ကိုသုံး၍ "raw allocation" နှင့် "shared header" ကို 32 byte အတွင်း သိပ်သည်းစွာ ထည့်သွင်းထားပြီး front reclaim အတွက် base address field သီးသန့် မလိုတော့ပါ။
- single allocation freeze - `LocalBufMut::with_shared_cap` သည် header နှင့် payload ကို တစ်ကြိမ်တည်း allocation လုပ်ပြီး `freeze` တွင် header မူလအတိုင်း handover လုပ်သည့်အတွက် allocation ၂ကြိမ်မြောက် မလိုတော့ပါ။
- active block statistics - `BufPool::total_live_block_cnt` သည် size class ၅ မျိုး၏ in-use block အရေအတွက်ကို စုစည်းတင်ပြသည်။
- Pooled zero-copy: ဖရီးဇ်လုပ်ခြင်းသည် ပိုင်ဆိုင်မှုကိုသာ လွှဲပြောင်းပေးပြီး၊ ဘလောက်ကို နောက်ဆုံး view တွင် release လုပ်သည့်အခါ ပြန်အမ်းပေးသည်။ Header ကို pool ထဲတွင် cache လုပ်၍ ပြန်လည်အသုံးပြုသဖြင့် steady-state ဖရီးဇ်လုပ်ခြင်းအတွက် allocation မလုပ်ပေ။
- Compact pooled handle: `PooledBuf` နှင့် `ManagedBuf` တို့သည် 24 byte အတိုင်းအတာသတ်မှတ်ထားပြီး၊ length နှင့် tier၊ slot marker တို့ကို `u32` တစ်ခုတည်းအတွင်း ထည့်သွင်းထားသည်။
- idle reclamation - active high-water mark အပေါ် မူတည်၍ unmap လုပ်ရမလဲ resident pages များကို in-place discard လုပ်ရမလဲ ဆုံးဖြတ်သည်။
- page size တစ်တန်းတည်း - `page_byte` သည် process base page ကို ဖတ်မိတ်ပြီး၊ `io_align` သည် base page နှင့် `ALIGN_4K` ကြားတွင် နှိုင်းရအကြီးကို ယူသည်၊ `page_round_up` / `page_round_down` များသည် page block mapping နှင့် reclaim span အတွက် သုံးသည်။ Apple Silicon ၏ 16 KiB page များကို 4 KiB ဟု မတွက်ပါ။
- failure ၌ buffer မလျစ်မလပ် - combiner သည် error နှင့် buffer ကို one ဖြင့် hand back လုပ်သည်။
- default သည် `no_std` + `alloc` - OS target မရှိလည်း compile လုပ်နိုင်ပြီး၊ `std` သည် standard library error conversion များကို ပေါင်းထည့်သည်။

## File layout

- `src/lib.rs` - module exports၊ public type များအားလုံးကို crate root မှ import လုပ်သည်။
- `src/error.rs` - `BufError` နှင့် `io::Error` သို့ conversion။
- `src/sys.rs` - private system call များနှင့် page size cache, large page hint, page block mapping နှင့် release, resident page discard။
- `src/raw.rs` - `IoPair`။
- `src/aligned.rs` - `ALIGN_4K` နှင့် `AlignedBuf`။
- `src/slice.rs` - `Slice` နှင့် read/write နှစ်ဘက်လုံးအတွက် slicing extension traits `IoBufExt`၊ `IoBufMutExt`။
- `src/local/`：`LocalBuf`、`LocalBufMut` နှင့် တိုကင် `LocalRaw`、`LocalMutRaw`။
- `src/pool/`：`BufPool`、`PoolCfg`、`PooledBuf`、`PooledRaw`、`SizeClass` နှင့် `CLASS_CNT`။
- `src/managed.rs` - `ManagedBufPool` နှင့် `ManagedBuf`, network backend ၏ managed receive buffer reuse အတွက်။ `new` တွင် `buf_len` ကို size class အဖြစ် parse လုပ်ပြီး cache ထားသည်၊ `acquire` တွင် ထို tier ထဲမှ block ကို တိုက်ရိုက် borrow လုပ်သည်၊ max tier ကို ဖြတ်လွန်လျှင် unsupported ဟု report လုပ်သည်။
- `src/comb.rs` - combiner traits ၄ခု၊ `copy_managed` နှင့် `copy_managed_pooled`။
- `examples/buf_basic.rs`：ပြည့်စုံပြီး လည်ပတ်နိုင်သော မှေးယော။

## Usage နှင့် Interface

```rust
//! `hio_buf` ၏ core များကို walkthrough - aligned storage နှင့် compact view, non-atomic local owner,
//! page-aligned page block pool, နှင့် borrowing-based stream combinator,
//! မူလအားလုံးကို fragmented simulated transfer ပေါ်တွင် simple single-file executor ဖြင့် drive လုပ်သည်။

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

/// current thread ပေါ်တွင် `fut` ကို completion အထိ drive လုပ်သည်။
///
/// အောက်ပါ simulated transfer များစနစ်စီသည် wake မစောင့်ဘဲ ပြီးဆုံးပြီး၊ busy loop တစ်ခုလုံလောက်သည်။
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// fragment source - `read` တစ်ကြိမ်အတွက် `frag` byte အထိ handover လုပ်နိုင်သည်။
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
    // SAFETY: အောက်ပါ copy လုပ်ခြင်းသည် `0..take` ကို တိတိကျကျ init လုပ်ပေးပြီး၊ `set_len` မှလည်း အတူတူ range ကို publish လုပ်သည်။
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: payload ထဲမှ `pos` စတင်သည့်နေရာတွင် `take` byte အရေအတွက် readable ဖြစ်သည်၊
    // target buffer တွင် `buf_cap()` byte အရေအတွက် writable ဖြစ်သည်။
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: အပေါင်းက copy သည် ပထမ `take` byte များကို စတင် init လုပ်သွားသည်။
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

/// fragment destination - `write` တစ်ကြိမ်အတွက် `frag` byte အထိ receive လုပ်နိုင်သည်။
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
      // SAFETY: split ပြီးနောက် self-owned buffer တစ်ခုချင်းစီသည် valid entry တစ်ခုနှင့် တိုက်ဆိုင်ပြီး၊
      // `take` သည် ထို readable range အတွင်း ဆက်မတည်း နေမည်။
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` သည် ဤ call တွင် restore မလုပ်သော token တစ်ခုတည်းဖြစ်သည်။
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// managed source - `fill_buf` သည် `frag` byte အထိ window ကို borrow လုပ်သည်။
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
  // aligned storage နှင့် compact view။ `slice_mut` သည် writable window ကို ဖွင့်ပြီး၊
  // `read_exact` သည် fill လုပ်သည်၊ `into_inner` သည် owner ကို ပြန်လှပ်ပြီး၊ ပြီးနောက် `slice`
  // တွင် init ပြီးသော prefix ကို ဖတ်မိတ်ပြီး allocation ၂ကြိမ်မြောက် မလိုတော့ပါ။
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // self-owned buffer ၂ ခုကို scatter-gather vector တစ်ခုအဖြစ် merge လုပ်ပြီး call တစ်ကြိမ်အတွက် သုံးသည်။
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

  // local owner။ frozen prefix နှင့် frozen tail သည် allocation တစ်ကြိမ်တည်းကို share လုပ်ပြီး၊
  // slice မည်သို့မျှ copy မဖြစ်စေ၊ block သည် unique owner ဖြစ်သောအခါ reclaim လုပ်သည်။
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

  // page block pool။ tier အငယ်ဆုံးသင့်တော်သော block တစ်ခုကို ယူပြီး fragmented read ဖြင့် fill လုပ်ကာ copy မရှိဘဲ freeze ၎
  // frozen view drop လုပ်သောအခါ block ကို ပြန်လှပ်ပြီး idle page block region သည် အလွတ် trim လုပ်ပြီးနောက် mapping ကို unmap လုပ်သည်။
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

  // borrowing-based combinator။ `read_exact` ဖြင့် fragment source ကို fill ပြီး၊ `write_all` ဖြင့် fragment destination ကို drain၊
  // `copy_managed_pooled` ဖြင့် managed reader ၏ window ကို pooled block တစ်ခုတည်းမှ ဖြတ်သန်းစီးဆင်းစေသည်။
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

ပြည့်စုံပြီး run လုပ်နိုင်သည့် demo ကို [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) တွင် ကြည့်ပါ။

## Interface

### Aligned Storage

`AlignedBuf` ၏ start address သည် `ALIGN_4K` (4096 bytes) ဖြင့် aligned ဖြစ်ပြီး၊ struct သည် 24 bytes သာရုံ၊ direct read/write အတွက် သုံးစွဲနိုင်သည်။ allocation တစ်ခုလုံးကို exclusive hold လျက်ရှိပြီး၊ cross-thread move လုပ်နိုင်သော်လည်း writable bytes များကို share မလုပ်။

- `try_with_cap` / `with_cap` - `cap` bytes ကို allocate လုပ်ပြီး visible length သည် zero ဖြစ်သည်။ layout မှော်လင့်နိုင်ခြင်းမရှိလျှင် အရင် function သည် `BufError::CapOverflow` ကို return လုပ်ပြီး၊ နောက် function သည် panic လုပ်သည်။
- `with_zeroed` - `cap` bytes ကို allocate လုပ်ပြီး zero initialize လုပ်သည်၊ visible length သည် capacity နှင့် ညီသည်။
- `from_slice` - `src` ကို allocate လုပ်ပြီး copy လုပ်သည်၊ visible length သည် slice length နှင့် ညီသည်။
- `cap` / `len` / `is_empty` - capacity၊ visible length နှင့် empty check။
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice` - first byte address နှင့် visible prefix။
- `clear` / `truncate` / `set_len` - byte အားလုံးကို ဖျောက်ထုတ်ခြင်း၊ truncate လုပ်ခြင်း၊ visible length ကို ချိန်ညှိခြင်းတို့ဖြစ်သည်။ `set_len` သည် `unsafe` ဖြစ်သဖြင့် caller က new length သည် capacity ထက် မကျော်လွန်ကြောင်း သေချာစေရမည်။

empty value သည် `ALIGN_4K` address ၌သော dangling pointer ကို သုံးပြီး၊ zero-length slice သည် valid ဖြစ်နေတုန်းပင်။ `Deref`၊ `AsRef` နှင့် `AsMut` များအားလုံးသည် visible prefix သို့ point လုပ်သည်။ `IoBuf` token သည် address၊ capacity နှင့် length ဖြစ်ပြီး၊ `IoBufMut` သည် capacity တစ်ခုလုံးကို kernel သို့ hand over လုပ်သည်။

### Compact Views

`Slice<B>` သည် underlying buffer နှင့်တစ်ပါတမ်းတွင် `start..end` ကို သိမ်းထားပြီး၊ offset ၂ ခုကို `u32` အဖြစ် သိပ်သည်းစွာ ပေါင်းစည်းထားသည်၊ `Slice<Vec<u8>>` သည် 64-bit target တွင် 32 byte ဖြစ်ပြီး 32-bit target တွင် 20 byte ဖြစ်ကာ၊ ပြန်လည် slice ချလျှင် allocation မဖြစ်ပါ။

- `Slice::new` / `new_mut` - initialized prefix နှင့် writable capacity အပေါ် မူတည်၍ range ကို check လုပ်သည်။ out-of-bound ဖြစ်လျှင် `BufError::SliceOutOfBound` ကို return လုပ်ပြီး၊ tail offset ကို `u32` မှာ ဝင်သွားမည်မဟုတ်လျှင် `CapOverflow` ကို return လုပ်သည်။
- `into_inner` / `as_inner` / `as_inner_mut` - owner ကို take back သို့မဟုတ် borrow လုပ်သည်။ နောက် ၂ခုသည် view အပြင် ကူးပြောင်းသည်။
- `start` / `end` / `range` - view ၏ underlying buffer အတွင်း absolute offset များ။
- `flatten` - view ၂ထပ်ကို ၁ထပ်အဖြစ် merge လုပ်ပြီး၊ offset များသည် outermost buffer အတွက် relative ဖြစ်သည်။
- `IoBufExt::try_slice` / `slice` - read-only buffer တိုင်းအတွက် view ကို slice လုပ်သည်။ `slice` သည် out-of-bound ဖြစ်လျှင် panic လုပ်သည်။
- `IoBufMutExt::try_slice_mut` / `slice_mut` - writable buffer တိုင်းအတွက် writable view ကို slice လုပ်သည်။

`Slice` သည် `IoBuf`၊ `IoBufMut` နှင့် `SetLen` ကို implement လုပ်သည်။ decompose လျှင် underlying address ကို visible start သို့ forward move လုပ်ပြီး၊ token သည် allocation တစ်ခုလုံးကို hold လျက်ရှိကာ၊ reconstruct လျှင် token အတိုင်း view เดิมကို rebuild လုပ်သည်။

### Two-Segment Vector

`IoPair<A, B>` သည် buffer ၂ခု၏ tuple ဖြစ်ပြီး၊ fields များ public ဖြစ်သည်။ call တစ်ကြိမ်ဖြင့် segments ၂ခုကို submit လုပ်နိုင်သည်။

- `new` / `into_inner` - owners ၂ခုကို wrap လုပ်ပြီး take back လုပ်သည်။
- `IoVecBuf`：`vec_len` သည် မြဲမြံစွာ ၂ ဖြစ်ပြီး၊ `total_len` သည် မိတ္တပ်နှစ်ခု၏ ရှေ့ဆက်အရှည် စုပေါင်းတန်ဖိုးဖြစ်ပြီး၊ `into_raw_vec` သည် entry နှစ်ခုအထိသာရေးသားနိုင်သည်။
- `IoVecBufMut` - `total_cap` သည် capacity ၂ခုပေါင်းလဒ်ဖြစ်ပြီး၊ `into_raw_mut_vec` သည် writable entries ၂ခုထိသာ write လုပ်ကာ၊ `set_vec_len` သည် ပထမ segment ကို ဖည်းပြီးမှ ဒုတိယ segment ကို allocate လုပ်သည်။

ပထမ buffer ကို decompose ပြီးနောက် guard က token ကို မှာယူပြီး၊ ဒုတိယ decompose တွင် panic ဖြစ်ပါက guard က ပထမ buffer ကို restore လုပ်သည် - leak မဖြစ်ဘဲ double-free လည်းမဖြစ်။

### Local Owners

`LocalBuf` နှင့် `LocalBufMut` သည် core တစ်ခုတည်းကိုပဲ သက်ဆိုင်ပြီး၊ reference count ကို `Cell<u32>` မှာ ထားကာ၊ type ကို `Send` နှင့် `Sync` နှစ်ခုလုံးမဟုတ်ကြောင်း သွေ့ကြားထားသည်။

`LocalBuf` တွင် သိမ်းဆည်းနည်း ၃ မျိုးရှိသည်- `INLINE_CAP` (ဘိုင် ၂၃) မကျော်လွန်သော payload များကို တန်ဖိုးအတွင်း ထားရှိသည်၊ static payload များကို `&'static [u8]` မှ loan ယူသည်၊ ပိုကြီးသော payload များကို shared block တွင်းသို့ ထည့်သိမ်းသည်။ Shared block တွင် header ၂ မျိုးရှိသည်- ပုံမှန် block သည် ဘိုင် ၁၆ ရှိသော `RcShared` နှင့် payload ကို allocation တစ်ခုတည်းတွင် ထားရှိသည်၊ သီးသန့် header `DetachedShared` သည် အခြား allocation တစ်ခုတွင် ထားရှိပြီး အတိအကျအရွယ်ရှိသော raw block တစ်ခုသို့ ညွှန်ပြသည်။ `LocalBuf` သာ `Clone` ကို implement လုပ်သည်- inline payload များကို ဘိုင်အလိုက် ပွက်လိုက်သည်၊ static payload များကို shared လုပ်သည်၊ shared block များ၏ ref count ကို ၁ ဖင့် တင်သည်။

`LocalBuf` သည် `Deref<Target = [u8]>` နှင့် `AsRef<[u8]>` ကို implement လုပ်ပြီး၊ `LocalBufMut` သည် ထပ်မံ `DerefMut` နှင့် `AsMut<[u8]>` ကို implement လုပ်သည်။

- `INLINE_CAP`- inline payload အများဆုံး၊ ကိန်းသေ ၂၃။
- `new` / `from_static` - empty value သည် allocate မလုပ်၊ static payload သည် copy မလုပ်။
- `copy_from_slice` - payload ကို inline value သို့ ordinary shared block ထဲသို့ copy လုပ်သည်။
- `from_vec` - `INLINE_CAP` မှမလွန်သော payload ကို inline copy လုပ်သည်; ပိုမိုကြီးသော payload များကို `Vec` ၏ heap allocation ကို တိုက်ရိုက် take over လုပ်ပြီး copy မလုပ်၊ realloc မလုပ်; empty vector ကို ordinary copy အဖြစ် handle လုပ်ပြီး ကိုယ်တိုင် release လုပ်သည်။
- `len` / `is_empty` / `as_slice` - visible bytes။
- `slice` - inline payload ကို နောက် inline value အဖြစ် copy၊ static နှင့် shared block များကို zero-copy share လုပ်သည်၊ shared block ကို အရင် +1 လုပ်ပြီးမှ pointer ကို forward move လုပ်သည်။
- `split_to` / `split_off` - သတ်မှတ် position တွင် visible bytes ကို နှစ်ပိုင်းခွဲသည်။ shared block သည် reference +1 လုပ်ပြီး pointer move လုပ်ခြင်းသာ၊ inline payload ကို in-place copy လုပ်သည်။
- `try_into_mut` - payload သည် ordinary shared block သို့မဟုတ် detached header block ဖြစ်ပြီး `ref_cnt == 1` သာလျှင် အောင်မြင်သည်; inline, static, အခြား owner များရှိသေးသော block များ၊ pool-ified block များအားလုံး မူရင်းအတိုင်း return လုပ်သည်။ Detached header block သည် header ကိုပါ detach လုပ်ပြီး original base address နှင့် capacity အတိုင်း header မပါသော writable buffer အဖြစ် ပြန်လည်ရရှိသည်။ အောင်မြင်ပါက `len > 0` ဖြစ်လျှင် `ptr` မှ block နောက်ဖတ်အထိ writable ဖြစ်ပြီး၊ `len == 0` ဖြစ်လျှင် prefix ကို တိုက်ရိုက် reclaim လုပ်သည်။

`LocalBuf` ၏ `IoBuf::into_raw` သည် non-empty inline payload ကို shared block တွင် promote လုပ်ပြီးမှ၊ token ကို move out လျှင် kernel သို့ hand over ချက် address မinvalidate ချေ။ empty inline သည် length zero ဖြစ်သော dangling address ကို return လုပ်သည်။ token `LocalRaw` သည် original value ကို full ဖြင့် hold လျက်ရှိပြီး၊ `from_raw` ကို တိုက်ရိုက် take back လုပ်သည်။

`LocalBufMut` တွင် inline path မရှိ၊ `Clone` ကို implement မလုပ်ဘူး: `with_cap` သည် `cap > 0` ဖြစ်လျှင် `cap` byte တိတိရအတွက် header မပါသော raw block ကို တိုက်ရိုက် allocate လုပ်ပြီး header တစ်မျိုးမှ မထည့်သွင်းရသဖြင့် byte 4 KiB request သည် allocator ၏ byte 4 KiB size class ကို တိတိရ hit လုပ်သည်; `cap == 0` ဖြစ်လျှင် `new` အတိုင်း allocation မပြုလုပ်။ Exclusive destructor သည် raw block ကို တိုက်ရိုက် release လုပ်သည်။

- `new` / `with_cap` / `with_shared_cap`- ပြေထဲသော တန်ဖိုး ဖွဲ့စည်းသည်၊ `cap` ဘိုင်အတိအကျရှိသော raw block ကို ခွဲဝေပေးသည်၊ သို့မဟုတ် shared header နှင့် payload ကို မြှင်တစ်ကြိမ် allocation လုပ်သည်- ပြီးလျှင် `freeze` ဖင့် တိုက်ရိုက် handover ပေးနိုင်ရန်။
- `len` / `cap` / `is_empty` / `remaining_mut` - visible length၊ capacity၊ empty check နှင့် remaining writable။
- `as_slice` / `as_mut_slice` / `truncate` / `set_len` - visible bytes များ၏ read/write နှင့် length adjustment၊ `set_len` သည် `unsafe` ဖြစ်သည်။
- `clear` - byte အားလုံးကို hide လုပ်ပြီး၊ သာမက owner တစ်ဦးတည်းဖြစ်လျှင် block ရှေ့ဖတ်တွင် ကွက်နေသော prefix ကို capacity ပြန်ထည့်သည်; detached header block သည် header ကိုပါ detach လုပ်ပြီး header မပါသော အခြေအနေသို့ ပြန်လည်ရရှိသည်။
- `reserve` - residual capacity မှန်ကန်ပါက allocation မပြုလုပ်; သာမက owner တစ်ဦးတည်းဖြစ်ပြီး block တစ်ခုလုံး လုံလောက်ပါက prefix ကို block ရှေ့ဖတ်သို့ move လုပ်ပြီး prefix ကို reclaim လုပ်; မဟုတ်လျှင် သစ်သော raw block ကို allocate လုပ်ပြီး capacity ကို `len + additional`၊ `GROW_MIN` (64) နှင့် old capacity ၏ double တို့ထဲမှ အကြီးဆုံးကို ယူကာ prefix ကို copy လုပ်သည်။
- `put_slice` / `put_u8` - အရင် space ကို ensure လုပ်ပြီးမှ append လုပ်သည်။
- `split_to_frozen` / `freeze` - prefix (၁) bytes သို့ block တစ်ခုလုံးကို readonly `LocalBuf` အဖြစ် freeze လုပ်သည်၊ mutable value နှင့် block တစ်ခုတည်းကို share လုပ်ပြီး range များ overlap မရှိ; header မပါသော block ကို ပထမအကြိမ် share လုပ်သည့်အခါ detached header ထည့်ပေးသည်၊ `freeze` သည် `INLINE_CAP` မှမလွန်သော payload အတွက် inline copy ပြုလုပ်ကာ raw block ကို release လုပ်သည်။

`LocalMutRaw` သည် kernel သို့ hand over လုပ်ရန် token ဖြစ်သည်။ `LocalBufMut` ၏ `into_raw` သည် visible prefix ကို hand over လုပ်ပြီး၊ `into_raw_mut` သည် capacity လုံးလျှားကို hand over လုပ်သည်။

### Page Size နှင့် Alignment

`ALIGN_4K` (4096) သည် direct I/O ၏ minimum alignment တစ်ခုတည်းသာဖြစ်ပြီး kernel base page နှင့်တူ မဟုတ်ပါ - Apple Silicon ၏ base page သည် 16 KiB ဖြစ်ပြီး arm64 Linux အချို့တွင် 64 KiB ဖြစ်သည်။ `PageArena` ၏ mapping length, `discard_range` ၏ reclaim span, နှင့် backend ၏ `F_NOCACHE` / direct write offset များသည် base page ဖြင့် တွက်ချက်ရပါမည်။

- `page_byte` - current process ၏ base page, Unix တွင် `sysconf(_SC_PAGESIZE)` ဖြင့် resolve လုပ်သည်။ `feature = "std"` တွင် `OnceLock` သုံး၍ တစ်ကြိမ်တည်း cache လုပ်ပြီး၊ `no_std + alloc` build တွင် ကြိမ်စီ query လုပ်ကာ `OnceLock` မသုံးပါ။ Windows, Miri, နှင့် bare metal တွင် `ALIGN_4K` သို့ fallback လုပ်သည်။
- `io_align` - `ALIGN_4K.max(page_byte())`, direct I/O နှင့် descriptor-level no-cache transfer များအားလုံး ၎ granularity ကို သုံးသည်။
- `page_round_up` / `page_round_down` - length ကို base page အပြည့်အလုံသို့ အပေါ်သို့/အောက်သို့ round လုပ်သည်။ အပေါ်သို့ round လုပ်ရာ overflow ဖြစ်လျှင် `usize::MAX` သို့ saturate လုပ်ပြီး၊ allocation လိုအပ်လျှင် layout check ဖြင့် မပြစ်တော့ပါ။
- `PageArena` - `try_new` သည် capacity ကို base page အပြည့်အလုံသို့ အပေါ်သို့ round လုပ်ပြီး၊ `len` သည် အမြဲ base page ၏ multiple ဖြစ်သည်။ `discard_range` သည် အတွင်းဘက်သို့ base page အပြည့်အလုံအထိသာ shrink လုပ်ပြီး၊ cross-page range များသည် မသေဆုံးသေးသော sub-page data ကို မပျက်စေပါ။

### Page Block Pool

`SizeClass` သည် block size tiers ၅ခုရှိပြီး၊ `CLASS_CNT` သည် 5 ဖြစ်သည်။

- `K1` / `K2` / `K4` / `K16` / `K64` - `block_size` များသည် 1၊ 2၊ 4၊ 16 နှင့် 64 KB ကာ အရိုအသားဖြစ်သည်။
- `block_per_arena` - ပထမ ၃ tiers တွင် page block arena တစ်ခုလျှင် 64 blocks၊ `K16` တွင် 32 blocks၊ `K64` တွင် 16 blocks။
- `arena_byte_len` - block size မှ block count မှာ မြှောက်ပြီး၊ 4KB ၏ integer multiple အမြဲဖြစ်သည်။
- `for_size` - ထို size ကို accommodate လုပ်နိုင်သော အငယ်ဆုံး tier၊ zero သို့မဟုတ် 64 KB ကျော်လွန်လျှင် `None` ကို return လုပ်သည်။

`PoolCfg` သည် reclamation strategy ကို ဖော်ပြသည်။ `new` သည် default တွင် page block arena များကို retain မလုပ်ဘဲ၊ consecutive idle ticks ၂ခုမှပြီးမှ reclaim လုပ်သည်။

- `with_min_keep_arena` / `min_keep_arena` - တစ် tier လျှင် idle ဖြစ်နေချိန်တွင် အနည်းဆုံး retain လုပ်ရမည့် page block arena အရေအတွက်။
- `with_idle_tick_min` / `idle_tick_min` - consecutive idle ticks မည်မျှသို့မဟုတ်မှ reclaim လုပ်ရန် allow လုပ်သည်။

`BufPool` သည် single core တွင် page block region (၅) tier ကို ကိုင်တွယ်သည်၊ ခွဲခြားသော page block region တိုင်းကို kernel မှ တိုက်ရိုက် map လုပ်ပြီး၊ block status ကို `u64` bitmap ထဲသို့ pack လုပ်သည် - page block region (၆၄) ခုအောက်တွင် available bits ကို bucket ထဲတွင် inline ထားပြီး၊ ပိုမိုများသော အစိတ်အပိုင်းများကို supplementary bitmap ထဲသို့ ထည့်သည်။ Allocation နှင့် return သည် inline hot path ဖြစ်သည်; return လုပ်သည့်အခါ page block region ကို full မှ partially available သို့ ပြောင်းလဲသွားခြင်းသာ available bit ကို write လုပ်ပြီး၊ အခြားအခြေအနေများတွင် bitmap ကို မထိရှေ့။ Bucket status ကို `UnsafeCell` ထဲတွင် ထားပြီး၊ တစ်ကြိမ်တိုင်း တစ်သော့ operation တွင် တစ်ကြိမ်သာ exclusive borrow ယူပြီး ချက်ချင်း release လုပ်သဖြင့် borrow conflict မဖြစ်စေဘဲ `RefCell` ၏ runtime check ကို မပေးရဘူး; `handle_cnt` ကို struct ၏ first field အဖြစ်ထားပြီး၊ `Rc` count နှင့် first bucket ၏ hot field များနှင့် first cache line ကို share လုပ်ကာ၊ return path ကို ပထမဆုံး `handle_cnt` ကို ဖတ်ပြီး၊ free state ကို ထိမထိ ဆုံးဖြတ်သည်။

- `new` / `with_cfg` / `cfg` - pool ကို create လုပ်ပြီး strategy ကို read သို့မဟုတ် set လုပ်သည်။
- `alloc` / `alloc_for` - သတ်မှတ် tier သို့မဟုတ် အငယ်ဆုံး accommodate ပိုင်နက် size ၏ block ကို lend out လုပ်သည်။ နောက် function သည် zero နှင့် oversized size များအတွက် `None` ကို return လုပ်သည်။
- `trim_idle_rss` - monotonic nanosecond reading ကို လက်ခံပြီး၊ integer exponential weighted moving average ဖြင့် high-water mark ကို ခန့်မှန်းသည်။ Idle page block region များ၏ mapping ကို ဖြုတ်ချခြင်း သို့မဟုတ် resident page များကို နေရာတင်ပယ်ဖျက်ခြင်း၊ ထို့အပြင် cache လုပ်ထားသော frozen header များကို release လုပ်ပြီး ပြန်လည်ရရှိသည့် quantity ကို ပြန်ပေးသည်။
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`- တစ်ခုတည်း သို့မဟုတ် အားလုံးသော active block၊ mapped page arena block နှင့် mapped byte နံပါတ်။
- Clone လုပ်လျှင် handle count +1 သာဖြစ်သည်။ last handle ကို release လျှင် fully idle ဖြစ်သော page block arena များကို immediately unmap လုပ်ပြီး၊ busy ဖြစ်သော page block arena များသည် last block ကို return လုပ်ချိန်တွင် self-release လုပ်သည်။
- `PoolInner` သည် `ReclaimHook` ကို မိတ်ဆက်တင်စား၊ `BufPool` ၏ `on_reclaim` သည် `trim_idle_rss` သို့ ပြန်လည်တင်ပြ၊ `has_reclaim` ၏ ဆုံးဖြတ်စံသည် `trim_idle_rss` ၏ တည်ငြိမ်အခြေအနေ ကျန်ရှိမှုနှင့် ကိုက်ညီကာ၊ တည်ငြိမ်အခြေအနေတွင် ချန်ထားပြီး ကျန်ရှိစာမျက်နှာများကို လွှတ်ပစ်ပြီးသား စာမျက်နှာ ဧရိယာများကို ပြန်လည်ရယူနိုင်သည်ဟု မတွက်ယူ၊ အလွတ်လမ်းကြောင်း loop အရှည်လျား ရပ်တန့်နိုင်သည်။
- `reclaim_weak` - shared pool state နှင့် ချိတ်ဆက်ထားသော `Weak<dyn ReclaimHook>` ကို return လုပ်သည်。hook သည် page block arena နှင့်တစ်ပါတည်း ပြင်ဆင်ပြီး၊ driver က reclaim hook ကို register လုပ်ရာတွင် `Weak` အတွက်သာ ဖြစ်သည့် `Rc<BufPool>` ကို ထပ်မံသိမ်းရန် မလိုတော့ပါ。

`PooledBuf` သည် lend out ချက် writable block ဖြစ်ပြီး၊ destructor၊ freeze သို့မဟုတ် token release ၏ ဘယ်တစ်ခုဖြစ်မှ block ကို page block arena သို့ return လုပ်သည်။

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate` - visible length၊ block size၊ tier နှင့် length adjustments။
- `as_slice` / `as_mut_slice` / `set_len` - visible bytes နှင့် `unsafe` length adjustment။
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr` - ဘလောက်တစ်ခုလုံး၏ uninit view နှင့် first byte address တို့ဖြစ်ပြီး `len` ဖြင့် truncate လုပ်ခြင်း၏ သက်ရောက်မှုမရှိပေ။ headroom/tailroom ကို ထိန်းသိမ်းထားသည့် caller များသည် `len` သည် 0 ဖြစ်နေစဉ်တွင်ပင် မည်သည့် offset ကိုမဆို တိုက်ရိုက် address လုပ်နိုင်ပြီး base address ကို ကိုယ်တိုင် cache လုပ်ထားစရာ မလိုအပ်ပေ။ `as_uninit_mut` သည် `unsafe` method ဖြစ်သဖြင့် caller က visible prefix ကို initialized အဖြစ် ထိန်းသိမ်းထားရမည်။
- `open_mut`：လိုအပ်သလို တွေ့နိုင်သော အလျားကို `offset + need` အထိ ချဲ့ထွင်ပြီး ရေးသားနိုင်သော slice ကို ပြန်ဆောင်ပါ၊ တစ်ခုလုံး ဖန်တီးပြီးသား block များအတွက် ပြန်လည် သုတ်သုံးခြင်းကို မလုပ်ပါ။ မပြောင်းလဲသေးသော မျက်နှာဖြင့် တစ်ခုလုံး၏ အဓိပ္ပာယ်ဖွဲ့ချက်ကို ပျက်စီးစေခဲ့မှသာလျှင် လိုအပ်သလို နောက်ဆုံး မရေးသားသေးသော နေရာများကို သုတ်သုံးပါ။
- `freeze` - visible byte များကို `LocalBuf` အဖြစ် ဖရီးဇ်လုပ်ပြီး header ကို custom release callback ပါသည့် block header ဖြင့် အစားထိုးသည်။ Header ကို pool ၏ cache ထဲမှ ရယူပြီး နောက်ဆုံး view ကို destruct လုပ်သည့်အခါ ပြန်အမ်းကာ cache လုပ်ထားသည်။ Steady-state ဖရီးဇ်လုပ်ခြင်းနှင့် release လုပ်ခြင်းတို့အတွက် allocation မလုပ်ပေ။ Pool handle အားလုံးကို release လုပ်ပြီးနောက်တွင်ပင် ဘလောက်သည် မှန်ကန်သော page block region သို့ ပြန်အမ်းသွားမည်ဖြစ်ပြီး null value ကိုတော့ တိုက်ရိုက်ပြန်အမ်းပေးသည်။
- `IoBuf`၊ `IoBufMut` နှင့် `SetLen` ကို implement လုပ်သည်။ token `PooledRaw` သည် block တစ်ခုလုံးကို hold လျက်ရှိသည်။

### Combinators

`ReadRentExt`၊ `WriteRentExt`၊ `ReadAtRentExt` နှင့် `WriteAtRentExt` များသည် corresponding streams အားလုံးအတွက် auto-implement လုပ်ပြီး၊ native `impl Future` ကို return လုပ်ကာ box မထည့်ပါ။

- `read_exact` - `0..buf_cap()` ကို ပြည့်အောင် ဖြည့်သည်; ပထမ pass တွင် buffer ကို တိုက်ရိုက် stream သို့ pass လုပ်ပြီး `Slice` မထည့်၊ ပြည့်သွားပါက return လုပ်၊ partial read သို့ `Interrupted` ဖြစ်သည့်အခါသာ continuation loop သို့ ပြောင်းသည်; capacity ကို zero ဖြစ်ပါက success တိုက်ရိုက် return လုပ်၊ `u32::MAX` ကို ဖျက်ဖြတ်ပါက pass လုပ်မည့်အခါမှ ပယ်ဖျက်သည်; source ကို အစောပိုင်းတွင် ပြီးဆုံးပါက `UnexpectedEof` report လုပ်၊ stream ကို buffer ကို သေးသွားပါက `InvalidData` report လုပ်သည်။
- `write_all` - initialized prefix တစ်ခုလုံးကို write လုပ်သည်; ပထမ pass တွင် buffer ကို တိုက်ရိုက် pass လုပ်၊ တစ်ကြိမ်တည်းတွင် ပြီးပါက return လုပ်; receiver က ဟပ်သော်လည်း byte (၁) မခံစားပါက `WriteZero` report လုပ်သည်။
- `write_vec_all` - `total_len` ဖြင့် vector တစ်ခုလုံးကို ဖတ်မိတ်ပြီး၊ partial write ဖြစ်လျှင် internal cursor က accepted byte များကို မြှောက်ဖုံးသည်၊ နောက် round တွင် မှန်ကန်သော position ထဲမှ ဆက်လုပ်သည်။ return မှ `(result, accepted byte count, original vector)` ကို ပေးသွင်းပြီး၊ failure ဖြစ်လျှင်လည်း written prefix ကို ပေးသွင်းကာ caller သည် full replay လုပ်နိုင်မည့်အမဟု ဆုံးဖြတ်နိုင်သည်။
- `write_pair_all`၊ `IoPair` မှတစ်ဆင့် buffer နှစ်ပိုင်းကို တစ်ကြိမ်တည်း တင်ပြ၊ ပို့ဆောင်မှု အဆင့်တွင် ဘယ်လို byte မဆို လက်ခံထားမျှမဟုတ်ဘဲ `Unsupported` ဖြင့် ချဲ့ထွင်စုစည်း write ကို ငြင်းပယ်ပါက၊ အလိုအလျောက် စီစဉ်ထားသော `write_all` နှစ်ကြိမ်သို့ ပြန်လည်သွားပြီး buffer နှစ်ပိုင်းကို မူလအတိုင်း ပြန်လွှတ်သည်။
- `read_exact_at` - `&self` ဖြင့် `off` မှစတင်၍ sequential positioned read လုပ်ပြီး၊ offset သည် progress အတိုင်း forward move လုပ်သည်။ offset addition သည် `u64` ကျော်လွန်လျှင် `BufError::OffsetOverflow` ကို report လုပ်သည်။
- `write_all_at`- `&self` ဖင့် initialized prefix အတစ်ခုလုံးကို ရှာဖွေရေးဖတ်၍ ရေးသားသည်၊ တူညီသော handle တစ်ခုပေါ်တွင် မပြန်ဆုံသော segment များအပေါ် concurrent write ကို ခွင့်ပြုသည်။

method များအားလုံးတွင် error ဖြစ်လျှင် buffer ကို error နှင့်အတူ return လုပ်သည်။

### Managed Copy

`copy_managed` နှင့် `copy_managed_pooled` သည် managed reader ကို တစ်ကြိမ်လျှင် lend out ချက် window ကို writer သို့ write လုပ်သည်။ window ကို အရင် staging သို့ copy လုပ်ပြီးမှ `consume` ဖြင့် retire လုပ်ကာ၊ ပြီးမှ write ကို submit လုပ်သည်။ ထို့ကြောင့် writer သည် reader ၏ ring buffer ကို borrow မလုပ်ပါ။

- နှစ်ခုလုံးသည် loop တစ်ခုတည်းကို share လုပ်သည် - staging capacity သည် current window အတွက် မလုံလောက်ချိန်တွင်သာ ပြန် acquisition လုပ်ပြီး၊ မဟုတ်လျှင် reuse လုပ်သည်။ window သည် ပထမဦးစွာ raw copy ဖြင့် staging ထဲသို့ ပို့ပြီး `set_len` လုပ်ကာ၊ ပြီးနောက် `consume` ဖြင့် retire လုပ်သည်။
- `copy_managed` - round ပထမတွင် fixed 64 KB ၏ header-မရှိသော `LocalBufMut` staging ကို allocation လုပ်သည်။
- `copy_managed_pooled` - ပထမ round တွင် window size အတိုင်း pool မှ အငယ်ဆုံး accommodate ပိုင်နက် block ကို take လုပ်သည်။ window ကြီးလာလျှင် `K64` အထိ နှင့်ရ။ အားလုံး tier များကျော်လွန်လျှင် `InvalidInput` ကို report လုပ်သည်။ staging block သည် pool မှလာပြီး၊ failure သို့မဟုတ် cancellation တွင် တိုက်ရိုက် return လုပ်သည်။
- နှစ်ခုလုံးသည် writer ကို accepted bytes စုစုပေါင်းကို return လုပ်ပြီး၊ count သည် `u64` ကျော်လွန်လျှင် `InvalidData` ကို report လုပ်သည်။

နှစ်ခု၏ ကွာခြားချက်သည် staging source တစ်ခုတည်းသာရှိသည် - ပထမ function သည် self-allocated heap block ကို သုံးပြီး၊ နောက် function သည် pool block ကို reuse လုပ်သည်။

### Features နှင့် Compile Gating

default တွင် `std` ကို enable လုပ်ထားပြီး၊ disable လုပ်လျှင် `#![no_std]` + `alloc` ဖြင့် compile လုပ်ကာ `aarch64-unknown-none`, `x86_64-unknown-none` စသည့် OS-မရှိသော target များတွင် သုံးနိုင်သည်။

- `default = ["std"]` - host behavior ကို မပြောင်းလဲဘဲ ထိန်းသိမ်းသည်။
- `std` - `std::io::Error` ၏ conversion ကိုသာ ထပ်မံထည့်သွင်းထားပြီး `hio_trait/std` နှင့် `thiserror/std` တို့ကိုလည်း transparent pass-through ပေးသည်။
- Unix ၏ `libc` dependency တွင် default features များကို disable ထားသဖြင့် `--no-default-features` ၏ `#![no_std]` build များ သုံးနိုင်သည်။

`std` မရှိလျှင် `BufError` သည် `hio_trait::IoError` သို့ convert လုပ်နိုင်သေးပြီး၊ `std::io::Error` conversion တစ်ခုတည်းသာ gate ထဲတွင်ရှိသည်။ bare metal target တွင် page block allocation သည် global allocator ၏ `alloc_zeroed` ကိုသုံးပြီး၊ release သည် `dealloc` ကိုသုံးကာ၊ `discard_chunk` သည် `false` ကို return လုပ်သည်။

### Errors

`BufError` တွင် `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }`, `OffsetOverflow { off, delta }` ဆိုသည့် variant ၃ မျိုးရှိသည်。`std` enable လုပ်ထားလျှင် `io::Error` သို့ convert လုပ်ရာတွင် `InvalidInput` သို့ တစ်တန်းတည်း map လုပ်ပြီး၊ feature combination မည်မျှတွင်မဆို `hio_trait::IoError` သို့ convert လုပ်နိုင်သည်。

## စွမ်းရည် သုံးသပ်ချက် အသေးစိတ်

${ ./bench/detail.md }
