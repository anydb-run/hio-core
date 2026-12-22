# hio_buf

hio റട്ടൈമിന്റെ ബഫർ അടിസ്ഥലം; സിംഗിൾ-കോർ ഇവന്റ് ലൂപ്പിന് ആലിൻമെൻ്റ് ചെയ്ത സ്റ്റോറേജ്, സംക്രിഷ്ട വ്യൂകൾ, അറ്റോമിക്-അല്ലാത്ത ലോകൽ ഉടമകൾ, പേജ്-ആലിൻമെൻ്റ് പേജ്-ബ്ലോക്ക് പൂൾ, ബോക്സിംഗ്-രഹിത റീഡ്/റൈറ്റ് കോംബിനേറ്ററുകൾ എന്നിവ നൽകുന്നു.

പൂർത്തീകരണ-പ്രകാരത്തിലുള്ള റീഡ്/റൈറ്റ് വിളികൾ കേർണൽ ബഫർ പിടിച്ചിരിക്കുന്ന കാലയളവിൽ, യൂസർ സ്പേസിൽ എക്സക്ലുസീവ് പോയ്ന്ററുകൾ ഉണ്ടാകാൻ പാടില്ല; തിരികെ വരുമ്പോൾ ബഫർ അപ്പാതപ്പടി മടക്കി നൽകണം. `hio_buf` ഈ പരിമിതികൾ ടൈപ്പ്‌കളായി ഉറപ്പിക്കുന്നു: ലൈഫ്‌സൈക്കിളിൽ ആദ്രസ്സ് സ്ഥിരം, ഉടമസ്ഥാവൽ മുഴുവൻ ഒറ്റയ്ക്ക് കൈമാറി പിന്നീട് പുനർനിർമ്മിക്കുന്നു, പരാജയമോ റദ്ദാക്കലോ ആകെ അലോക്കേഷൻ ലീക്കല്ല.

## പ്രകടന വിലയിരുത്തൽ

${ ./bench.md }

## പ്രധാന സവിശേഷതകൾ

- Handoff-ൽ alias ഉണ്ടാകില്ല: token മുഴുവൻ ownership ഉൾക്കൊള്ളുന്നു, kernel അത് ഉപയോഗിക്കുന്ന കാലത്ത് dangling reference ഉണ്ടില്ല.
- Address സ്ഥിരം: inline payload kernel-ലേക്ക് തിരിച്ചു കൊടുക്കുന്നതിനുമുമ്പ് shared block-ൽ promote ചെയ്യുന്നു; token നീക്കം ചെയ്താൽ പോലും pointer invalidate ആകില്ല.
- Compact views: offsets `u32`-ൽ സൂക്ഷിക്കുന്നു; പവ്വട്ടം split ചെയ്താലും allocation ഉണ്ടാകില്ല.
- Non-atomic counting: single-core-ൽ സാധാരണ integer ഉപയോഗിച്ച് owner count നിലനിർത്തുന്നു, atomic instructions ഒഴിവാക്കുന്നു.
- സംക്രിഷ്ട മ്യൂട്ടബിൾ ഉടമ: `LocalBufMut` ടാഗ്ഡ് `Backing` ഉപയോഗിച്ച് "റേ അലോക്കേഷൻ" ഉം "ഷെയർഡ് ഹെഡ്" ഉം 32 ബൈറ്റിനുള്ളിൽ സിംപർസ് ചെയ്യുന്നു; ഫ്രണ്ട്-എൻഡ് റീക്കോലിം ഇനി ഏകാലേയഡ് ബേസ് അഡ്രസ്സ് ഫീൽഡ് വേണ്ട.
- ഏക-അലോക്കേഷൻ ഫ്രീസ്: `LocalBufMut::with_shared_cap` ഹെഡും പേലോഡും നേരിട്ട് അലോക്കേഷൻ ചെയ്യുന്നു; തുടർന്ന് `freeze` മുമ്പിൽ ഉള്ള ഹെഡ് മാത്രം കൈമാറുന്നു, രണ്ടാമത്തെ അലോക്കേഷൻ ഒഴിവാക്കുന്നു.
- സാക്ടിവ് ബ്ലോക്ക് സ്ഥിതിവിവരങ്ങൾ: `BufPool::total_live_block_cnt` അഞ്ച് സൈസ് ക്ലാസുകളിലെ ഉപയോഗത്തിലുള്ള ബ്ലോക്കുകളുടെ ആകെ എണ്ണം കൂട്ടിച്ചേർക്കുന്നു.
- പൂൾഡ് സീറോ-കോപ്പി: ഫ്രീസ് ചെയ്യുമ്പോൾ ഉടമസ്ഥത മാത്രം കൈമാറും; അവസാനത്തെ വ്യൂ പുറത്താക്കുമ്പോൾ ബ്ലോക്ക് തിരികെ നൽകും; ഹെഡർ പൂളിൽ കാഷ് ചെയ്ത് പുനഃപ്രയോജനപ്പെടുത്തുന്നു; സ്ഥിരാവസ്ഥയിലെ ഫ്രീസിങ്ങിന് വിഭവങ്ങൾ അലോകേറ്റ് ചെയ്യേണ്ടതില്ല.
- കോംപാക്ട് പൂൾഡ് ഹാൻഡിലുകൾ: `PooledBuf`, `ManagedBuf` എന്നിവ സ്ഥിരമായി 24 ബൈറ്റാണ്; ദൈർഘ്യവും ഡിഗ്രിയും സ്ലോട്ട് ടാഗും ഒരു `u32`-ലേക്ക് പാക്ക് ചെയ്യുന്നു.
- Idle reclamation: active high-watermark-ന്റെ അടിസ്ഥാനത്തിൽ unmapping ചെയ്യണോ resident pages in-place discard ചെയ്യണോ എന്നത് തീരുമാനിക്കുന്നു.
- പേജ് സൈസ് ഏകീകരണം: `page_byte` പ്രോസസിന്റെ ബേസ് പേജ് ഓതിക്കുന്നു, `io_align` ബേസ് പേജും `ALIGN_4K`-ഉം തമ്മിലെ വലിയത് എടുക്കുന്നു, `page_round_up` / `page_round_down` പേജ്-ബ്ലോക്ക് മാപ്പിംഗിനും റീക്കോലിം സ്‌പാൻ‌ക്കും ഉപയോഗിക്കുന്നു; Apple Silicon-ന്റെ 16 KiB പേജുകൾ 4 KiB ആയി പരിഗണിക്കില്ല.
- Failure-ൽ ബഫർ നഷ്ടപ്പെടില്ല: combinator error-ഉടെ ബഫറും കൂടി തിരികെ നൽകുന്നു.
- ഡിഫോൾട്ട് `no_std` + `alloc`: ഓപ്പറേറ്റിംഗ് സിസ്റ്റം ലക്ഷ്യമില്ലാതെ കംപൈൽ ചെയ്യാം, `std` സ്റ്റാൻഡേർഡ് ലൈബ്രറി എറർ കൺവേർഷനുകൾ മാത്രം ചേർക്കുന്നു.

## ഫയൽ ഘടന

- `src/lib.rs`: module exports; എല്ലാ public types-ഉം crate root-ൽ നിന്ന് import ചെയ്യുന്നു.
- `src/error.rs`: `BufError` ഉം `io::Error`-ലേക്കുള്ള conversion.
- `src/sys.rs`: പ്രൈവേറ്റ് സിസ്റ്റ് കോളുകളും പേജ് സൈസ് കാഷും, ലാർജ് പേജ് ഹിന്റുകൾ, പേജ്-ബ്ലോക്ക് മാപ്പിംഗും റിലീസും, പിൻഡ് പേജ് ഡിസ്കാർഡ്.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` ഉം `AlignedBuf`-ഉം.
- `src/slice.rs`: `Slice` ഉം read/write ഇരുവശങ്ങളിലുമുള്ള slicing extension traits `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` എന്നിവയും ടോക്കനുകൾ `LocalRaw`, `LocalMutRaw` എന്നിവയും.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` എന്നിവയും `CLASS_CNT` എന്നും.
- `src/managed.rs`: `ManagedBufPool` ഉം `ManagedBuf`, നെറ്റ്‌വർക്ക് ബാക്കെൻഡുകളുടെ മാനേജ്ഡ് റിസീവ് ബഫറുകൾക്ക് റീ-യൂസ് നൽകുന്നു; `new` കൺസ്ട്രക്ഷനിൽ `buf_len`-നെ സൈസ് ക്ലാസ്സായി പാർസ് ചെയ്ത് കാഷ് ചെയ്യുന്നു, `acquire` ആ സൈസ് ഗ്രേഡിൽ നേരിട്ട് ബ്ലോക്ക് ബോർട് ചെയ്യുന്നു, ഏറ്റവും വലിയ ഗ്രേഡിന് മുകളിൽ സപ്പോർട്ട് ചെയ്യാത്തതായി റിപ്പോർട്ട് ചെയ്യുന്നു.
- `src/comb.rs`: നാല് combinator traits, `copy_managed` ഉം `copy_managed_pooled`-ഉം.
- `examples/buf_basic.rs`: പൂർണ്ണമായ runtime-ൽ റൺ ചെയ്യാവുന്ന demo.

## ഉപയോഗവും interfaces-ഉം

```rust
//! `hio_buf`-ന്റെ കോർ ഘടകങ്ങൾ: ആലിൻമെൻ്റ് സ്റ്റോറേജും സംക്രിഷ്ട വ്യൂ, അറ്റോമിക്-അല്ലാത്ത ലോകൽ ഉടമ,
//! പേജ്-ആലിൻമെൻ്റ് പേജ്-ബ്ലോക്ക് പൂളും, ലോൺ-ബേസ്ഡ് ഫ്ലൂ കോംബിനേറ്ററും,
//! എല്ലാം ഫ്രാഗ്മെന്റഡ് സിമുലേറ്റ് ട്രാൻസ്ഫറിലെ ലളിതം സിംഗിൾ-ഫയൽ എക്സിക്യൂട്ടർ വഴി ഡ്രൈവ് ചെയ്യുന്നു.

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

/// നിലവിലെ ത്രെഡിൽ `fut`-നെ പൂർത്തീകരണത്തിലേക്ക് ഡ്രൈവ് ചെയ്യുന്നു.
///
/// താഴെയുള്ള ഓരോ സിമുലേറ്റ് ട്രാൻസ്ഫറും വേക്കൺ്റ്റ് നേരില്ലാതെ അവസാനിക്കുന്നു; ഒരൊറ്റ ബസ്റ്റ് ലൂപ്പ് മതി.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// ഫ്രാഗ്മെന്റ് ഉറവിടം: ഒറ്റ `read` വിളിയിൽ കസ്റ്റമിൽ `frag` ബൈറ്റുകൾ മാത്രം കൈമാറാം.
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
    // SAFETY: താഴെയുള്ള പകർപ്പ് `0..take` പരിധി കൃത്യമായി ഇനിഷ്യലൈസ് ചെയ്യുകയും `set_len` അതേ പരിധി പബ്ലിഷ് ചെയ്യുകയും ചെയ്യുന്നു.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: പേലോഡിൽ `pos`-ൽ നിന്ന് `take` ബൈറ്റുകൾ റിഡബിൾ,
    // ലക്ഷ്യ ബഫർ `buf_cap()` ബൈറ്റുകൾ വൈറ്റബിൾ.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: മുകളിലെ കോപ്പി മുൻപ് `take` ബൈറ്റുകൾ ഇനിഷ്യലൈസ് ചെയ്തു.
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

/// ഫ്രാഗ്മെന്റ് ലക്ഷ്യം: ഒറ്റ `write` വിളിയിൽ കസ്റ്റമിൽ `frag` ബൈറ്റുകൾ മാത്രം ലഭിക്കാം.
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
      // SAFETY: സ്പ്ലിറ്റ് ശേഷം ഓരോ ഓണർഡ് ബഫറും ഒരു വാലിഡ് എൻട്രിക്കോട് ബന്ധപ്പെടുന്നു,
      // `take` അവിദ്യ റിഡബിൾ റീജ്യണിൽ തന്നെ.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` ഈ വിളിയിൽ മടക്കി ലഭിക്കാത്ത ഒരൊറ്റ ടോക്കൻ.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// മാനേജ്ഡ് ഉറവിടം: `fill_buf` വിളിയിൽ `frag` ബൈറ്റുകളോളം വിൻഡോ ബോർട് ചെയ്യുന്നു.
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
  // ആലിൻമെൻ്റ് സ്റ്റോറേജും സംക്രിഷ്ട വ്യൂ. `slice_mut` വൈറ്റ്ബിൾ വിൻഡോ തുറക്കുന്നു,
  // `read_exact` അത് നിറയ്ക്കുന്നു, `into_inner` ഉടമ മടക്കം നൽകുന്നു, പിന്നീട് `slice`
  // ഇനിഷ്യലൈസ് ചെയ്ത പ്രീഫക്സ് ഓതിക്കുന്നു, രണ്ടാമത്തെ അലോക്കേഷൻ വേണ്ട.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // രണ്ട് ഓണർഡ് ബഫറുകൾ ഒരു scatter-gather വെക്ടറായി സംയോജിപ്പിച്ച് ഒറ്റ വിളിക്കും.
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

  // ലോകൽ ഉടമ. ഫ്രീസ് ചെയ്ത പ്രീഫക്സും ഫ്രീസ് ചെയ്ത ടെയ്ലും ഒരേ അലോക്കേഷൻ ഷെയർ ചെയ്യുന്നു,
  // സ്ലൈസ് കോപ്പി സൃഷ്ടിക്കില്ല, ബ്ലോക്ക് യൂണിക് ഉടമയാകുമ്പോൾ റീക്കോൾ ചെയ്യുന്നു.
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

  // പേജ്-ബ്ലോക്ക് പൂൾ. ആവശ്യത്തിന് ഏറ്റവും ചെറിയ ഗ്രേഡിലെ ഒരു ബ്ലോക്ക് എടുക്കുന്നു, ഫ്രാഗ്മെന്റ് റീഡ് വഴി നിറച്ച് കോപ്പി-മുക്തമായി ഫ്രീസ് ചെയ്യുന്നു;
  // ഫ്രീസ് ചെയ്ത വ്യൂയുടെ ഡിസ്‌ട്രക്ഷൻ സമയത്ത് ബ്ലോക്ക് മടക്കം, ഇഡില പേജ്-ബ്ലോക്ക് റീജ്യൻ അടുത്ത ട്രിം സമയത്ത് യൺമാപ്പ്.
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

  // ലോൺ-ബേസ്ഡ് കോംബിനേറ്റർ. `read_exact` ഫ്രാഗ്മെന്റ് ഉറവിടം നിറയ്ക്കുന്നു, `write_all` ഫ്രാഗ്മെന്റ് ലക്ഷ്യം ഡ്രെയ്ൻ ചെയ്യുന്നു,
  // `copy_managed_pooled` മാനേജ്ഡ് റീഡറുടെ വിൻഡോ ഒരേ പൂൾഡ് ബ്ലോക്ക് വഴി നീങ്ങുന്നു.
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

പൂർണമായി പ്രവർത്തിക്കുന്ന ഡെമോയ്ക്ക് [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) കാണുക.

## Interfaces

### Aligned Storage

`AlignedBuf`-ന്റെ start address `ALIGN_4K` (4096 bytes) അനുസരിച്ച് align ചെയ്തതാണ്; struct 24 bytes; direct read/write-ന് ഉപയോഗിക്കാം; ഇത് മുഴുവൻ allocation-ന്റെ exclusive owner ആണ്, thread-ക്കു വേറെ move ചെയ്യാം, എന്നാൽ writable bytes share ചെയ്യില്ല.

- `try_with_cap` / `with_cap`: `cap` bytes allocate ചെയ്യുന്നു, visible length പൂജ്യം; layout represent ചെയ്യാൻ കഴിയാത്തപ്പോൾ ആദ്യത്തെത് `BufError::CapOverflow` return ചെയ്യുന്നു, രണ്ടാമത്തെത് panic ചെയ്യുന്നു.
- `with_zeroed`: `cap` bytes allocate ചെയ്ത് zero-initialize ചെയ്യുന്നു, visible length capacity-ന് തുല്യം.
- `from_slice`: `src` allocate ചെയ്ത് copy ചെയ്യുന്നു, visible length slice-ന്റെ length-ന് തുല്യം.
- `cap` / `len` / `is_empty`：യോജനപ്പരിധി, ദൃശ്യ നീളവും ശൂന്യത പരിശോധനയും.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: ആദ്യ byte-ന്റെ address ഉം visible prefix-ഉം.
- `clear` / `truncate` / `set_len`: എല്ലാ ബൈറ്റുകളും മറയ്ക്കുക, ട്രങ്കേറ്റ് ചെയ്യുക, കാണാവുന്ന ദൈർഘ്യം ക്രമീകരിക്കുക; `set_len` ഒരു `unsafe` മെഥഡാണ്; പുതിയ ദൈർഘ്യം കപ്പാസിറ്റിയെ മറികടക്കില്ലെന്ന് കോൾ ചെയ്യുന്നവർ ഉറപ്പാക്കണം.

Empty value `ALIGN_4K` address-ലുള്ള dangling pointer ഉപയോഗിക്കുന്നു, zero-length slice legal തന്നെ; `Deref`, `AsRef`, `AsMut` എല്ലാം visible prefix-ൽ pointing ചെയ്യുന്നു. `IoBuf` token address, capacity, length ഉൾക്കൊള്ളുന്നു; `IoBufMut` മുഴുവൻ capacity-ഉം kernel-ലേക്ക് handover ചെയ്യുന്നു.

### Compact Views

`Slice<B>` അണ്ടർലൈംഗ് ബഫറിന് മുകളിൽ `start..end` സംരക്ഷിക്കുന്നു, രണ്ട് ഓഫ്സെറ്റുകൾ `u32`-ലേക്ക് പ്രഷ് ചെയ്യുന്നു, `Slice<Vec<u8>>` 64-ബിറ്റ് ടാർഗെറ്റിൽ കൃത്യം 32 ബൈറ്റ്, 32-ബിറ്റ് ടാർഗെറ്റിൽ 20 ബൈറ്റ്, പിന്നീടുള്ള സ്ലൈസിംഗ് അലോക്കേഷൻ വേണ്ട.

- `Slice::new` / `new_mut`: respectively initialized prefix-ഉടെ writable capacity അനുസരിച്ച് range check ചെയ്യുന്നു; out-of-bounds `BufError::SliceOutOfBound` return ചെയ്യുന്നു, end offset `u32`-ൽ fit ചെയ്യാത്തപ്പോൾ `CapOverflow` return ചെയ്യുന്നു.
- `into_inner` / `as_inner` / `as_inner_mut`: owner take back അല്ലെങ്കിൽ borrow; അവസാന രണ്ട് view-ൽ നിന്ന് out ചെയ്യുന്നു.
- `start` / `end` / `range`: underlying buffer-ൽ view-ന്റെ absolute offsets.
- `flatten`: രണ്ട് തലവിലുള്ള വ്യൂകൾ ഒരേ തലത്തിലേക്ക് തിരിക്കുന്നു, ഓഫ്സെറ്റുകൾ ഏറ്റം പുറം ബഫറുമായി ആപേക്ഷികം.
- `IoBufExt::try_slice` / `slice`: foreach read-only buffer-ന് view cut out; `slice` out-of-bounds ആയാൽ panic ചെയ്യുന്നു.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: foreach writable buffer-ന് writable view cut out.

`Slice` `IoBuf`, `IoBufMut`, `SetLen` implement ചെയ്യുന്നു: deconstruct ചെയ്യുമ്പോൾ underlying address visible start-ലേക്ക് advance ചെയ്യുന്നു; token മുഴുവൻ allocation hold ചെയ്യുന്നു; reconstruct ചെയ്യുമ്പോൾ token അനുസരിച്ച് അതേ view rebuild ചെയ്യുന്നു.

### Two-segment Vector

`IoPair<A, B>` രണ്ട് buffers-ന്റെ pair; fields public; ഒരു call-ൽ രണ്ട് segments submit ചെയ്യാം.

- `new` / `into_inner`: രണ്ട് owners-ഉം wrap & take back.
- `IoVecBuf`: `vec_len` always 2; `total_len` രണ്ട് initialized lengths-ന്റെ sum; `into_raw_vec` പരമാവധി രണ്ട് entries എഴുതുന്നു.
- `IoVecBufMut`: `total_cap` രണ്ട് capacities-ന്റെ sum; `into_raw_mut_vec` പരമാവധി രണ്ട് writable entries; `set_vec_len` ആദ്യത്തെ segment മുഴുവൻ fill ചെയ്ത് അതിനു ശേഷം രണ്ടാമത്തെത് allocate ചെയ്യുന്നു.

ആദ്യത്തെ buffer deconstruct ചെയ്ത ശേഷം guard token hold ചെയ്യുന്നു; രണ്ടാമത്തെത് deconstruct panic ചെയ്താൽ guard ആദ്യത്തെത് restore ചെയ്യുന്നു; leak ഇല്ല, double-free ഇല്ല.

### Local Owners

`LocalBuf` ഉം `LocalBufMut`-ഉം ഒരു core-ക്ക് മാത്രം; reference count `Cell<u32>`-ൽ; type-ൽ `Send`-ഉം `Sync`-ഉം marker ഇല്ല.

`LocalBuf`-ന് മൂന്ന് സൂക്ഷണ രീതികളുണ്ട്: `INLINE_CAP` (23 ബൈറ്റുകൾ) കവിയാത്ത പേയ്‌ലോഡുകൾ മൂല്യത്തിനുള്ളിൽ സൂക്ഷിക്കുന്നു; സ്ഥിര പേയ്‌ലോഡുകൾ `&'static [u8]` റഫറൻസ് ചെയ്യുന്നു; കൂടാതെ വലിയ പേയ്‌ലോഡുകൾ പങ്കിട്ട ബ്ലോക്കുകളിലേക്ക് മാറ്റുന്നു. പങ്കിട്ട ബ്ലോക്കുകൾക്ക് രണ്ട് ഹെഡർ തരങ്ങളുണ്ട്: സാധാരണ ബ്ലോക്ക് 16 ബൈറ്റു `RcShared`-ഉം പേയ്‌ലോഡും ഒരേ അലോക്കേഷനിൽ വെക്കുന്നു; വിച്ഛേദിത ഹെഡർ `DetachedShared` വേറേ അലോക്കേഷനിൽ നിന്ന്, കൃത്യമായ വലിപ്പമുള്ള ഒരു റോ ബ്ലോക്കിനെ സൂചിപ്പിക്കുന്നു. `LocalBuf`-ന് മാത്രമേ `Clone` നടപ്പാക്കുന്നുള്ളൂ: ഇൻലൈൻ പേയ്‌ലോഡുകൾ ബൈറ്റ്-വൈ-ബൈറ്റ് പകർത്തുന്നു, സ്ഥിര പേയ്‌ലോഡുകൾ പങ്കിടുന്നു, പങ്കിട്ട ബ്ലോക്കുകളുടെ കൗണ്ട് ഒന്ന് വർദ്ധിക്കുന്നു.

`LocalBuf` `Deref<Target = [u8]>` ഉം `AsRef<[u8]>` ഉം നടപ്പാക്കുന്നു; `LocalBufMut`-ന് `DerefMut` ഉം `AsMut<[u8]>` ഉം കൂടെ അനുവർത്ഥിച്ചിരിക്കുന്നു.

- `INLINE_CAP`: ഇൻലൈൻ പേയ്‌ലോഡിന്റെ പരമാവധി പരിധി, സ്ഥിരാങ്കം 23.
- `new` / `from_static`: empty value-ന് allocation ഇല്ല; static payload copy ചെയ്യില്ല.
- `copy_from_slice`: പേലോഡ് ഇൻലൈൻ മൂല്യത്തിലോ സാധാരണ പങ്കിട്ട ബ്ലോക്കിലോ കോപ്പി ചെയ്യുന്നു.
- `from_vec`: `INLINE_CAP` വരെയുള്ള പേലോഡ് ഇൻലൈൻ കോപ്പി; കൂടുതലുള്ള പേലോഡ് `Vec`-ന്റെ ഹീപ്പ് ഏലോക്കേഷൻ നേരിട്ട് ഏറ്റെടുക്കുന്നു, കോപ്പിയോ റീ-ഏലോക്കേഷനും ഇല്ല; ഖാലി വെക്ടർ സാധാരണ കോപ്പിയിൽ കൈലേക്കുന്നു, സ്വയം ഫ്രീ.
- `len` / `is_empty` / `as_slice`: visible bytes.
- `slice`: inline payload പുതിയ inline value-യിൽ copy; static & shared block zero-copy share; shared block-ൽ ആദ്യം +1 ചെയ്ത് pointer advance.
- `split_to` / `split_off`: നിർദ്ദിഷ്ട position-ൽ visible bytes രണ്ടാക്കി split; shared block reference +1 & pointer move; inline payload in-place copy.
- `try_into_mut`: പേലോഡ് സാധാരണ പങ്കിട്ട ബ്ലോക്കോ ഡിറ്റാച്ച്ഡ് ഹെഡർ ബ്ലോക്കോ ആയി `ref_cnt == 1` ആയിരിക്കുമ്പോഴേ സഫലമാകുന്നത്; ഇൻലൈൻ, സ്ഥിരം, മറ്റ് ഓണറർമാർ ഇപ്പോഴും ഉള്ളതും, പൂൾഡ് ബ്ലോക്കുകളും അതേപടി തിരികെ. ഡിറ്റാച്ച്ഡ് ഹെഡർ ബ്ലോക്ക് ഹെഡറും വിടുന്നു, പ്രദേശ ഫോർവ്വേഡ്-വും കപ്പാസിറ്റിയും ഉപയോഗിച്ച് ഹെഡർ-മുക്ത എഴുതാവുന്ന ബഫർ ആയി തിരികെ. സഫലതയിൽ `len > 0` ആണെങ്കിൽ `ptr` മുതൽ ബ്ലോക്കിന്റെ അന്ത്യം വരെ എഴുതാം, `len == 0` ആണെങ്കിൽ പ്രിവ് ഫോർവ് റൈറ്റ്-വേ നേരിട്ട് റീക്ലേം.

`LocalBuf`-ന്റെ `IoBuf::into_raw` non-empty inline payload-നെ shared block-ൽ promote ചെയ്യുന്നു; token നീക്കം ചെയ്താൽ kernel-ലേക്ക് handed over address invalidate ആകില്ല; empty inline-ന് zero-length dangling address return. Token `LocalRaw` original value-ന്റെ full hold; `from_raw` direct take back.

`LocalBufMut`-ന് ഇൻലൈൻ പാത്ത് ഇല്ല, `Clone` നടപ്പാക്കുന്നില്ല: `cap > 0` ആയിരിക്കുമ്പോൾ `with_cap` കൃത്യം `cap` ബൈറ്റുകളുടെ ഹെഡർ-മുക്ത റോ ബ്ലോക്ക് നേരിട്ട് ഏലോക്കേറ്, ഏതെങ്കിലും ഹെഡറും കൂട്ടിച്ചേർക്കാതെ, അതിനാൽ 4 KiB റിക്കോർഡ് അലോക്കേറ്ററുടെ 4 KiB സൈസ് ക്ലാസ്-ൽ കൃത്യമായി പതിയുന്നു; `cap == 0` `new`- പോലെ ഏലോക്കേഷൻ ഇല്ല. പ്രത്യേക ഡിസ്ട്രക്ടർ റോ ബ്ലോക്ക് നേരിട്ട് ഫ്രീ ചെയ്യുന്നു.

- `new` / `with_cap` / `with_shared_cap`: ശൂന്യ മൂല്യം സൃഷ്ടിക്കുക, കൃത്യം `cap` ബൈറ്റുകളുടെ റോ ബ്ലോക്ക് അലോക്കേഷൻ ചെയ്യുക, അല്ലെങ്കിൽ പങ്കിട്ട ഹെഡറും പേയ്‌ലോഡും ഒരേസമയം അലോക്കേഷൻ ചെയ്യുക — പിന്നീടുള്ള `freeze`-ന് നേരിട്ട് ഏൽപ്പിക്കാനുള്ളതായി.
- `len` / `cap` / `is_empty` / `remaining_mut`：ദൃശ്യ നീളം, യോജനപ്പരിധി, ശൂന്യത പരിശോധനയും ബാക്കി എഴുതാവുന്ന ഭാഗവും.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`：ദൃശ്യ ബൈറ്റുകളുടെ വായന-എഴുത്തും നീളം ക്രമീകരണവും, `set_len` എന്നത് `unsafe` ആണ്.
- `clear`: എല്ലാ ബൈറ്റുകളും ഒളിക്കുന്നു, ഒരൊറ്റ ഓണറർ ആയിരിക്കുമ്പോൾ ബ്ലോക്കിന്റെ തുടക്കത്തിലെ സ്വതന്ത്ര പ്രിവ് ഫോർവ് റൈറ്റ്-വേ കപ്പാസിറ്റിയിലേക്ക് തിരികെ കണക്കാക്കുന്നു; ഡിറ്റാച്ച്ഡ് ഹെഡർ ബ്ലോക്ക് ഹെഡർ വിടുന്നു, ഹെഡർ-മുക്ത അവസ്ഥയിലേക്ക് തിരികെ.
- `reserve`: ബാക്കി കപ്പാസിറ്റി മതിയാണെങ്കിൽ ഏലോക്കേഷൻ ഇല്ല; ഒരൊറ്റ ഓണറർ ആയിരിക്കും എല്ലാ ബ്ലോക്കും മതിയാണെങ്കിൽ പ്രിവ് ഫോർവ് റൈറ്റ്-വേ ബ്ലോക്കിന്റെ തുടക്കത്തിലേക്ക് മാറ്റി റീക്ലേം ചെയ്യുന്നു; അല്ലെങ്കിൽ പുതിയ റോ ബ്ലോക്ക് ഏലോക്കേറ്, കപ്പാസിറ്റി `len + additional`, `GROW_MIN` (64), പഴയ കപ്പാസിറ്റിയിന്റെ രണ്ടിന്റെ മൂന്നും തമ്മിലെ ഏറ്റവും വലുതെടുക്കുന്നു, പിന്നെ പ്രിവ് ഫോർവ് റൈറ്റ്-വേ കോപ്പി ചെയ്യുന്നു.
- `put_slice` / `put_u8`: ആദ്യം space ensure ചെയ്ത് append.
- `split_to_frozen` / `freeze`: ആദ്യത്തെ `at` ബൈറ്റുകളോ മുഴുവൻ വേർ-വേറായോ റീഡ്-ഓൺലി `LocalBuf`- ആയി ഫ്രീസ് ചെയ്യുന്നു, മിറ്റബിൾ മൂല്യവുമായി ഒരേ ബ്ലോക്ക് പങ്കിടുന്നു സ്കോപ്പുകൾ ഒന്നിക്കുന്നില്ല; ഹെഡർ-മുക്ത ബ്ലോക്ക് ആദ്യമായുള്ള പങ്കിടൽ ഡിറ്റാച്ച്ഡ് ഹെഡർ കൂട്ടിച്ചേർക്കുന്നു, `freeze` `INLINE_CAP` വരെയുള്ള പേലോഡ് ഇൻലൈൻ കോപ്പിയിലേക്ക് മാറ്റി റോ ബ്ലോക്ക് ഫ്രീ ചെയ്യുന്നു.

`LocalMutRaw` kernel-ലേക്കുള്ള token; `LocalBufMut`-ന്റെ `into_raw` visible prefix handover; `into_raw_mut` മുഴുവൻ capacity handover.

### പേജ് സൈസും ആലിൻമെൻ്റും

`ALIGN_4K` (4096) ഡയറക്ട് I/O-യുടെ ഏറ്റവും ചെറിയ ആലിൻമെൻ്റ് മാത്രം, കേർണൽ ബേസ് പേജിന് തുല്യമല്ല: Apple Silicon-ന്റെ ബേസ് പേജ് 16 KiB, ചില arm64 Linux-കൾ 64 KiB. `PageArena`-ന്റെ മാപ്പിംഗ് ലെങ്ത്, `discard_range`-ന്റെ റീക്കോലിം സ്‌പാൻ, ബാക്കെൻഡിന്റെ `F_NOCACHE`/ഡയറക്റ്റ്-റൈറ്റ് ഓഫ്സെറ്റുകൾ എന്നിവ എല്ലാം ബേസ് പേജ് അടിസ്ഥാനമാക്കി കണക്കാക്കണം.

- `page_byte`: നിലവിലെ പ്രോസസിന്റെ ബേസ് പേജ്; Unix-ൽ `sysconf(_SC_PAGESIZE)` വഴി പാർസ് ചെയ്യുന്നു; `feature = "std"` ഉപയോഗിക്കുമ്പോൾ `OnceLock` വഴി ഒരു തവണ മാത്രം കാഷ്, `no_std + alloc` ബിൽഡുകളിൽ ഓരോ ചോദിച്ചാലും ഓതിക്കുന്നു, `OnceLock` ഉപയോഗിക്കുന്നില്ല; Windows, Miri, ബെയറി മെറ്റാൽ ടാർഗെറ്റുകളിൽ `ALIGN_4K`-ലേക്ക് ഫോൾബാക്ക്.
- `io_align`: `ALIGN_4K.max(page_byte())`, ഡയറക്ട് I/O-യും ഡെസ്ക്രിപ്റ്റർ-ലെവൽ നോ-കാഷ് ട്രാൻസ്മിഷനുകളും ഈ ഗ്രെയുലാരിറ്റി ഉപയോഗിക്കുന്നു.
- `page_round_up` / `page_round_down`: ലെംഗ്ത് അപ്പ്/ഡൗൺ വ്യാഖ്യാനം ബേസ് പേജിലേക്ക്; അപ്പ്-റൗണ്ടിംഗ് ഓവർഫ്ലോ സമയത്ത് `usize::MAX`-ൽ സാച്ചറേറ്റ്, അലോക്കേഷൻ വേണ്ടി ലേഔട്ട് ചെക്ക് ഇപ്പോഴും റിജക്റ്റ് ചെയ്യുന്നു.
- `PageArena`: `try_new` ക്യാപാസിറ്റി അപ്പ്-റൗണ്ടിംഗ് ചെയ്യുന്നു ബേസ് പേജിലേക്ക്, `len` എപ്പോഴും ബേസ് പേജിന്റെ ഗുണിതം; `discard_range` അകത്തുനിന്ന് ബേസ് പേജിലേക്ക് മാത്രം ചുരുങ്ങുന്നു, പേജ്-ക്രോസിംഗ് റേഞ്ച് ജീവിക്കുന്ന സബ്-പേജ് ഡാറ്റ നശിപ്പിക്കില്ല.

### Page Block Pool

`SizeClass` എന്നത് അഞ്ച് തലങ്ങളുള്ള ബ്ലോക്ക് വലുപ്പമാണ്, `CLASS_CNT` 5 ആണ്.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` respectively 1, 2, 4, 16, 64 KB.
- `block_per_arena`: ആദ്യ മൂന്ന് tiers-ന് per page block arena 64 blocks; `K16`-ന് 32; `K64`-ന് 16.
- `arena_byte_len`: block size × block count; always 4KB-ന്റെ integer multiple.
- `for_size`: ആ സൈസ് fit ചെയ്യാൻ ചെറിയത് tier; zero അല്ലെങ്കിൽ 64 KB-ക്കു മുകളിൽ `None` return.

`PoolCfg` reclamation policy detail; `new` default-ൽ page block arenas hold ചെയ്യില്ല; two consecutive idle ticks ശേഷം reclaim.

- `with_min_keep_arena` / `min_keep_arena`: foreach tier-ൽ idle-ൽ minimum page block arenas hold.
- `with_idle_tick_min` / `idle_tick_min`: consecutive idle ticks എത്ര കഴിഞ്ഞു ആയിക്കൊണ്ടിരിക്കണം reclaim permit.

`BufPool` ഒരു റിട്ടേഴ്-ലിൽ അഞ്ച് ഘട്ടം പേജ്-സ്ലബ് മേഖലകൾ പിടിച്ചുവെക്കുന്നു, ഓരോ പേജ്-സ്ലബ് മേഖലയും നേരിട്ട് ഹോസ്റ്റ്-ലേയർ-ൽ-മപ്പ് ചെയ്യുന്നു, ബ്ലോക്ക് സറ്റസ് `u64` ബിറ്റ്-മാപ്പിൽ പാക്ക് ചെയ്യുന്നു: ആദ്യ 64 പേജ്-സ്ലബ് മേഖലകളുടെ അധിവേൽപ്പിതാവിത ബിറ്റ് ബക്കറ്റിൽ ഇൻലൈൻ ചെയ്തിരിക്കുന്നു, കൂടുതലുള്ളവ സപ്ലിമെന്റി ബിറ്റ്-മാപ്പിൽ. അലോക്കേഷനും റിട്ടേണും ഇൻലൈൻ ഹോട്ട്-പാത്-മാണ്; റിട്ടേണിൽ പേജ്-സ്ലബ് മേഖല പൂർണ്ണമായി നിറഞ്ഞിരുന്നതൽ നിന്ന് അധിവേൽപ്പിതാവിത ബ്ലോക്ക് ഉണ്ടായി മാറുമ്പോൾ മാത്രം അധിവേൽപ്പിതാവിത ബിറ്റ് റൈറ്റ് ചെയ്യുന്നു, മറ്റുള്ള സാഹചരങ്ങളിൽ ബിറ്റ്-മാപ്പിനെ തൊടുന്നില്ല. ബക്കറ്റ് സറ്റസ് `UnsafeCell`-ൽ, ഓരോ ഓപ്പറേഷനും ഒരേ കോൾ-യ്ക്കുള്ളിൽ ഒരിക്കൽ മാത്രം എക്സ്ക്ലൂസീവ് ബോർ എടുത്ത് ഉടൻ അവസാനിപ്പിക്കുന്നു, ബോർ-കോൺഫ്ലിക്ടും ഉണ്ടാകുന്നില്ല, `RefCell`-ന്റെ റൺ-ടൈം ചെക്കും ഇല്ല; `handle_cnt` സ്ട്രക്ചറിന്റെ ആദ്യ ഫീൽഡിൽ വെക്കുന്നു, `Rc` കൗണ്ടും ആദ്യ ബക്കറ്റിന്റെ ഹോട്ട് ഫീൽഡും ആദ്യ കേച്ച്-ലൈൻ പങ്കിടുന്നു, റിട്ടേണ പാത് ആദ്യം അത് റിഡ് ചെയ്തതിനുശേഷം അധിവേൽപ്പിതാവിത സറ്റസ് തൊടണോ എന്ന് തീരുമാനിക്കുന്നു.

- `new` / `with_cfg` / `cfg`：പൂൾ സൃഷ്ടിക്കാനും നയം വായിക്കാനോ ക്രമീകരിക്കാനോ.
- `alloc` / `alloc_for`: നിർദ്ദിഷ്ട tier-ന്റെ അല്ലെങ്കിൽ minimum fit ചെയ്യാൻ സാധ്യതയുള്ള സൈസ്-ന്റെ block borrow; രണ്ടാമത്തെത് zero & oversized-ന് `None` return.
- `trim_idle_rss`: മോണോട്ടോണിക് നാനോസെക്കൻഡ് മൂല്യങ്ങൾ സ്വീകരിച്ച്, പൂർണസംഖ്യാ എക്സ്പോണൻഷ്യൽ വെയ്റ്റഡ് മൂവിംഗ് ഏവറേജ് ഉപയോഗിച്ച് ഉയർന്ന ജലനിരപ്പ് അനുമാനിക്കുന്നു; നിഷ്ക്രിയ പേജ് ബ്ലോക്ക് ഏരിയയുടെ മാപ്പ് നീക്കുകയോ റെസിഡന്റ് പേജുകൾ സ്ഥലത്തുതന്നെ ഉപേക്ഷിക്കുകയോ ചെയ്യുന്നു; കൂടാതെ കാഷ് ചെയ്ത ഫ്രീസ് ചെയ്ത ഹെഡറുകൾ പുറത്താക്കി, തിരികെ ലഭിച്ച വിഭവങ്ങളുടെ എണ്ണം നൽകുന്നു.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: ഒറ്റ ടിയർ അല്ലെങ്കിൽ എല്ലാ സജീവ ബ്ലോക്കുകളും, മാപ്പ് ചെയ്ത പേജ് ബ്ലോക്ക് ഏരിനകളും, മാപ്പ് ചെയ്ത ബൈറ്റുകളുടെ എണ്ണവും.
- Clone handle count +1 മാത്രം; last handle release ചെയ്യുമ്പോൾ, fully idle arenas instant unmap; busy arenas last block return ചെയ്യുമ്പോൾ self release.
- `PoolInner` `ReclaimHook` നടപ്പിലാക്കുന്നു; `BufPool`-ന്റെ `on_reclaim` `trim_idle_rss`-ലേക്ക് കൈമാറുന്നു; `has_reclaim`-ന്റെ നിർണയ മാനദണ്ഡം `trim_idle_rss`-ന്റെ സ്ഥിരാവസ്ഥാ അധികതയുമായി ഒത്തുചേരുന്നു—സ്ഥിരാവസ്ഥയിൽ സംരക്ഷിക്കുന്നതും മുൻപ് ഉപേക്ഷിച്ച നിവാസി പേജുകളും ഉൾപ്പെടുന്ന പേജ് ബ്ലോക്ക് പ്രദേശങ്ങൾ മോചനയോഗ്യമായി കണക്കാക്കുന്നില്ല; ഐഡിൾ ലൂപ്പ് ദീർഘനേരം ഉറങ്ങാം.
- `reclaim_weak`: ഷെയർഡ് പൂൾ സ്റ്റേറ്റുമായി ബൈൻഡ് ചെയ്ത `Weak<dyn ReclaimHook>` മടക്കി നൽകുന്നു. ഹൂക്ക് പേജ്-ബ്ലോക്ക് റീജണിന്റെ ജീവനുമായി നിൽക്കുന്നു, റീക്കോലിം ഹൂക്ക് റജിസ്റ്റർ ചെയ്യുമ്പോൾ `Weak`-ക്കായി മാത്രം ജീവിക്കുന്ന `Rc<BufPool>` ഉൾകൊള്ളേണ്ട വേണ്ട.

`PooledBuf` borrowed writable block; drop, freeze, അല്ലെങ്കിൽ token release - എല്ലാം block-നെ page block arena-യിൽ തിരികെ നൽകുന്നു.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`：ദൃശ്യ നീളം, ബ്ലോക്ക് വലുപ്പം, തലവും നീളം ക്രമീകരണവും.
- `as_slice` / `as_mut_slice` / `set_len`：ദൃശ്യ ബൈറ്റുകളും `unsafe` നീളം ക്രമീകരണവും.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: മുഴുവൻ ബ്ലോക്കിന്റെയും ഇനിഷ്യലൈസ് ചെയ്യാത്ത വ്യൂവും ആദ്യ ബൈറ്റിന്റെ അഡ്രസും; `len` ട്രങ്കേറ്റിന് വിധേയമാകില്ല. headroom/tailroom സംരക്ഷിക്കുന്ന കോൾ ചെയ്യുന്നവർക്ക് `len` ശൂന്യമായിരിക്കുമ്പോൾ പോലും ഏത് ഓഫ്സെറ്റിലേക്കും നേരിട്ട് അഡ്രസ് ചെയ്യാനാകും; അടിസ്ഥാന അഡ്രസ് സ്വയം കാഷ് ചെയ്യേണ്ടതില്ല. `as_uninit_mut` ഒരു `unsafe` മെഥഡാണ്; കാണാവുന്ന പ്രീഫിക്സ് ഇനിഷ്യലൈസ് ചെയ്ത നിലയിൽ നിലനിർത്തണമെന്ന് കോൾ ചെയ്യുന്നവർ ഉറപ്പാക്കണം.
- `open_mut`: ആവശ്യമുള്ളപ്പോൾ ദൃശ്യ നീളം `offset + need` വരെ വർദ്ധിപ്പിച്ച് എഴുത്തു സ്ലൈസ് തിരിച്ചു നൽകുന്നു; പൂർണ്ണമായി ബ്ലോക്ക്-ഘടനേതരമാക്കപ്പെട്ട ബ്ലോക്കുകളുടെ വീണ്ടും പൂജ്യമാക്കൽ ഒഴിവാക്കുന്നു; അപാരംഭിച്ച വ്യുഹത്തിലൂടെ എഴുതിയതിൽ മുഴുവൻ ബ്ലോക്ക് സെമന്തിക്സ് തകരാററ്റാക്കപ്പെട്ടിട്ടുണ്ടെങ്കിൽ മാത്രം, അവസാനത്തിലെ എഴുതാത്ത പ്രദേശം ആവശ്യമുള്ളപ്പോൾ പൂജ്യമാക്കുന്നു.
- `freeze`: കാണാവുന്ന ബൈറ്റുകൾ `LocalBuf` ആയി ഫ്രീസ് ചെയ്യുകയും ഹെഡറിനെ കസ്റ്റം റിലീസ് കോൾബാക്ക് ഉൾപ്പെടുന്ന ബ്ലോക്ക് ഹെഡറിലേക്ക് മാറ്റുകയും ചെയ്യുന്നു. ഹെഡർ പൂളിലെ കാഷിൽനിന്ന് എടുക്കുകയും അവസാനത്തെ വ്യൂ ഡീസ്ട്രക്ട് ചെയ്യുമ്പോൾ തിരികെ നൽകി വീണ്ടും കാഷ് ചെയ്യുകയും ചെയ്യുന്നു; സ്ഥിരാവസ്ഥയിലെ ഫ്രീസിങ്ങിനും റിലീസിങ്ങിനും വിഭവങ്ങൾ അലോകേറ്റ് ചെയ്യേണ്ടതില്ല. പൂൾ ഹാൻഡിലുകൾ എല്ലാം പുറത്താക്കിയാലും ബ്ലോക്ക് ശരിയായ പേജ് ബ്ലോക്ക് ഏരിയയിലേക്ക് തിരികെ നൽകപ്പെടും; ശൂന്യ മൂല്യങ്ങൾ നേരിട്ട് തിരികെ നൽകുന്നു.
- `IoBuf`, `IoBufMut`, `SetLen` implement; token `PooledRaw` മുഴുവൻ block hold.

### Combinators

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt`, `WriteAtRentExt` corresponding streams-ന് auto implement; native `impl Future` return; boxing ഇല്ല.

- `read_exact`: `0..buf_cap()` നിറക്കുന്നവരെ വായിക്കുന്നു; ആദ്യ റൗഡിൽ ബഫർ നേരിട്ട് സ്ട്രീമിൽ നൽകുന്നു `Slice` റപ്പ് ഇല്ലാതെ, നിറഞ്ഞാൽ ഉടൻ തിരികെ, പാർഷ്യൽ റിഡ് അല്ലെങ്കിൽ `Interrupted` ആയിരിക്കുമ്പോൾ മാത്രം കണ്ടിനേഷൻ ലൂപ്പിൽ; കപ്പാസിറ്റി പൂജ്യമാണെങ്കിൽ നേരിട്ട് സഫലം, `u32::MAX` കവർന്നാൽ സമർപ്പണത്തിന് മുൻപ് നേരിട്ട് നിരസിക്കുന്നു; സോഴ്സ് മുൻപ് അവസാനിച്ചാൽ `UnexpectedEof`, സ്ട്രീം ബഫർ ചെറുതാക്കിയാൽ `InvalidData`.
- `write_all`: മുഴുവൻ ഇനീഷ്യലൈസ്ഡ് പ്രിവ് ഫോർവ് റൈറ്റ്-വേ എഴുതുന്നു; ആദ്യ റൗഡിൽ ഇതേപോലെ ബഫർ നേരിട്ട് സമർപ്പിക്കുന്നു, ഒറ്റ റൗണ്ടിൽ എഴുതാൻ കഴിഞ്ഞാൽ തിരികെ; റിസീവർ ഒരു ബൈറ്റ് പോലും ഏറ്റുവാങ്ങാതിങ്ങിയാൽ `WriteZero`.
- `write_vec_all`: `total_len` പ്രകാരം മുഴുവൻ വെക്ടർ റൈറ്റ് ചെയ്യുന്നു, പാർഷ്യൽ റൈറ്റ് ശേഷം ഇംനർ കർസർ അക്സാപ്റ്റ് ചെയ്ത ബൈറ്റുകൾ സ്വാര്യവൽക്കരിക്കുന്നു, അടുത്ത റൗണ്ട് ശരിയായ സ്ഥാനത്തുനിന്ന് തുടരുന്നു; `(res, accepted_bytes, original_vec)` മടക്കി നൽകുന്നു, പരാജയം സമയത്തും ലിഖിത പ്രീഫക്സ് നൽകുന്നു, കോളർ ഫുൾ-സെഗ്മെന്റ് റീപ്ലേ ചെയ്യാമോ എന്ന് നിർണയിക്കാൻ.
- `write_pair_all`: `IoPair` വഴി രണ്ട് ബഫർ ഭാഗങ്ങൾ ഒരൊതുകിൽ സമർപ്പിക്കുന്നു; ട്രാൻസ്പോർട്ട് പാളയ്ക്കും ഒരു ബൈറ്റും സ്വീകരിക്കാത്തതും സകാറ്റർ-ഗതദർ വ്രതത്തിനും `Unsupported` എന്നതിൽ നിരസിക്കപ്പെടുന്നതുമായ സന്ദർഭത്തിൽ, രണ്ട് ക്രമമായ `write_all` വിളികളിലേക്ക് സ്വയം മടങ്ങുകയും രണ്ട് ബഫറുകളും അതേപടി തിരിച്ച് നൽകുകയും ചെയ്യുന്നു.
- `read_exact_at`: `&self` ഉപയോഗിച്ച് `off` മുതൽ sequential positioned read; offset progress അനുസരിച്ച് advance; offset sum `u64`-ക്ക് മുകളിൽ `BufError::OffsetOverflow`.
- `write_all_at`: `&self` ഉപയോഗിച്ച് മുഴുവൻ ഇഷ്തിയരിചെയ്ത മുൻഭാഗവും എഴുതുന്നു; ഒരേ ഹാൻഡലിൽ പരസ്പരം ഛേദിക്കാത്ത ഖണ്ഡങ്ങളിലേക്ക് സമാന്തര എഴുത്തുകൾ അനുവദിക്കുന്നു.

foreach method-ൽ error വരുമ്പോൾ buffer error-മായി കൂടി return.

### Managed Copy

`copy_managed` ഉം `copy_managed_pooled`-ഉം managed reader-ന്റെ foreach borrowed window-നെ writer-ലേക്ക് write ചെയ്യുന്നു; window-നെ ആദ്യം staging-ലേക്ക് copy, ശേഷം `consume` retire, അതിനു ശേഷം write submit; അതുകൊണ്ട് writer reader-ന്റെ ring buffer borrow ചെയ്യില്ല.

- രണ്ടും ഒരേ ലൂപ്പ് പാർട്ട് ചെയ്യുന്നു: സ്റ്റേജ് ക്യാപാസിറ്റി നിലവിലെ വിൻഡോക്ക് മതിയാകാത്തപ്പോൾ മാത്രം പുനർ-അക്വയർ, അല്ലെങ്കിൽ റീ-യൂസ്; വിൻഡോ ആദ്യം റേ കോപ്പി ചെയ്ത് സ്റ്റേജിലേക്ക് `set_len` ചെയ്യുന്നു, പിന്നീട് `consume` വഴി റിട്ടയർ ചെയ്യുന്നു.
- `copy_managed`: ആദ്യ റൗണ്ട് കൃത്യം 64 KB ഹെഡ്-ലെസ് `LocalBufMut` സ്റ്റേജ് അലോക്കേഷൻ ചെയ്യുന്നു.
- `copy_managed_pooled`: ആദ്യ round-ൽ window size അനുസരിച്ച് pool-ൽ minimum fit ചെയ്യാൻ സാധ്യതയുള്ള block; window grow ചെയ്താൽ maximum `K64` വരെ; എല്ലാ tiers-ഉം beyond `InvalidInput`; staging block pool-ൽ നിന്ന്; failure അല്ലെങ്കിൽ cancellation-ൽ direct return.
- രണ്ടും writer accept ചെയ്ത total bytes count return; count `u64`-ക്ക് മുകളിൽ `InvalidData`.

രണ്ടും-യിൽ വ്യത്സരം staging source-ൽ മാത്രം: ആദ്യത്തെത് own heap block; രണ്ടാമത്തെത് pool block reuse.

### ഫീച്ചറുകളും കംപൈൽ ഗേറ്റിംഗും

ഡിഫോൾട്ടായി `std` എനബിൾ; ഓഫ് ചെയ്താൽ `#![no_std]` + `alloc`-ൽ കംപൈൽ, `aarch64-unknown-none`, `x86_64-unknown-none` തുടങ്ങിയ ഓഎസ്-ലെസ് ടാർഗെറ്റുകളിൽ ഉപയോഗിക്കാം.

- `default = ["std"]`: ഹോസ്റ്റ് പെർഫോമൻസ് മാറ്റമില്ലാതെ നിലനിർത്തുന്നു.
- `std`: `std::io::Error`-ലേക്കുള്ള കൺവേർഷൻ മാത്രം ചേർക്കുകയും `hio_trait/std`, `thiserror/std` എന്നിവ ട്രാൻസിറ്റ് ചെയ്യുകയും ചെയ്യുന്നു.
- Unix-ന്റെ `libc` ഡിപെൻഡൻസി അടിസ്ഥാന ഫീച്ചർ ഓഫ് ചെയ്തിരിക്കുന്നു, `--no-default-features`-ന്റെ `#![no_std]` ബിൽഡ് ഇപ്പോൾ ഉപയോഗിക്കാം.

`std` ഇല്ലാതെ, `BufError` ഇപ്പോഴും `hio_trait::IoError`-ലേക്ക് കൺവേർട്ട് ചെയ്യാം, `std::io::Error` കൺവേർഷൻ മാത്രം ഗേറ്റ് ചെയ്തിരിക്കുന്നു. ബെയറി മെറ്റാൽ ടാർഗെറ്റുകളിൽ പേജ്-ബ്ലോക്ക് അലോക്കേഷൻ ഗ്ലോബൽ അലോക്കേറ്ററിന്റെ `alloc_zeroed` വഴി, റിലീസ് `dealloc` വഴി, `discard_chunk` `false` മടക്കി നൽകുന്നു.

### Errors

`BufError`-ന് `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ഉം `OffsetOverflow { off, delta }` എന്ന മൂന്ന് വേരിയന്റുകളുണ്ട്. `std` എനബിൾ ആകെ `io::Error`-ലേക്കുള്ള കൺവേർഷൻ `InvalidInput`-ലേക്ക് യൂണിഫോം മാപ്പ് ചെയ്യുന്നു; ഏത് ഫീച്ചർ കോമ്പിനേഷനിലും `hio_trait::IoError`-ലേക്ക് കൺവേർട്ട് ചെയ്യാം.

## പ്രകർഷണ വിലയിരുത്തൽ വിശദാംശങ്ങൾ

${ ./bench/detail.md }
