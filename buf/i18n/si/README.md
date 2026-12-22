# hio_buf

hio runtime හි බෆර මූලික සඳිලය; single-core event loop ට aligned storage, compact views, non-atomic local ownership, page-aligned page block pool, සහ boxing රහිත read/write combiners ආදිය සපයයි.

Completion-style read/write calls kernel buffer එක රඳින කාලයට, user-space වල exclusive pointer එකක් නොතිරී තිබිය යුතු අතර, call එකින් පසු buffer එක මුල් තත්ත්වයෙන් නැවත ආපසු ලබා දිය යුතුය. `hio_buf` මෙම සීමාවන් types ලෙස සඟවා ගනී: address එක ජීවිතකාලය තුළ ස්ථාවර, ownership wholesale transfer කර නැවත construct කරන අතර, failure හෝ cancellation යි allocation leak විය නොහැක.

## ප්‍රතිදාන ඇගයීම

${ ./bench.md }

## ප්‍රධාන ලක්ෂණ

- භාරදීමෙන් අපර නාම ඉතිරි නොවේ: ටෝකනය සම්පූර්ණ කොටසේ හිමිකාරීත්වය දරන බැවින්, කර්නලය භාවිත කරන අතර එල්ලී ඇති යොමු නොමැත。
- ලිපිනය ස්ථාවරයි: ඉන්ලයින් පූරණය කර්නලයට භාර දීමට පෙර බෙදාගත් කොටසකට උසස් කරනු ලැබේ, ටෝකනය ගෙන යාමෙන් දර්ශකය අවලංගු නොවේ。
- සංයුක්ත දර්ශන: ඕෆ්සෙට් `u32` තුළ ගබඩා කරනු ලැබේ, නැවත නැවත කැපීමේදී නව වෙන් කිරීම් සිදු නොවේ。
- පරමාණුක නොවන ගණිනය: තනි හරසක් තුළ සාමාන්‍ය පූර්ණ සංඛ්‍යා භාවිතයෙන් හිමිකරුවන්ගේ සංඛ්‍යාව පවත්වාගෙන යන බැවින් පරමාණුක උපදෙස් අවශ්‍ය නොවේ。
- Compact mutable ownership: `LocalBufMut` tagged `Backing` භාවිතයෙන් "raw allocation" සහ "shared head" 32 bytes තුළට සීමා කරයි, front reclaim වලට වෙන් වූ base address field එකක් අවශ්‍ය නොවේ.
- Single-allocation freeze: `LocalBufMut::with_shared_cap` head සහ payload විනාප්පටම allocate කරයි, ඊට පසු `freeze` මතම existing head එක handover කරන අතර, දෙවන allocation ඉවත් කරයි.
- Active block statistics: `BufPool::total_live_block_cnt` size class 5ක active block ගණන summarize කරයි.
- පූල්-කළ ශූන්‍ය-පිටපත්කරණය: ශීතල කිරීමෙන් හිමිකම පමණක් භාර දෙනු ලැබේ; අවසන් දර්ශනය නිදහස් වූ විට බ්ලොක් ආපසු ලැබෙන අතර, හෙඩරය පූල් තුළ කැෂ් කර නැවත භාවිත කෙරේ; ස්ථාවර තත්ත්වයේ ශීතල කිරීමේදී කිසිදු වෙන් කිරීමක් සිදු නොවේ.
- සංයුක්ත පූල් හැන්ඩ්ලර්: `PooledBuf` සහ `ManagedBuf` ස්ථිරව බයිට් 24ක් වන අතර, දිග, ශ්‍රේණිය සහ ස්ලොට් සංඥා එකම `u32` එකකට තද කර ඇත.
- නිදහස් ප්‍රතිසාධනය: සක්‍රීය උච්ච මට්ටම අනුව සිතියම්ගත කිරීම ඉවත් කිරීමද නැතහොත් පදිංචි පිටු ස්ථානයේම බැහැර කිරීමද යන්න තීරණය කරයි。
- Page size unification: `page_byte` process base page එක කියවයි, `io_align` base page සහ `ALIGN_4K` වලින් විශාලතම අගය ගනී, `page_round_up` / `page_round_down` page block mapping සහ reclaim span වලට භාවිතා වේ; Apple Silicon හි 16 KiB pages 4 KiB ලෙස සැලකේ නොමැත.
- අසාර්ථක වීමෙන් බෆර්ය නැති නොවේ: සංයෝජකය දෝෂය බෆර්ය සමඟම ආපසු භාර දෙයි。
- Default `no_std` + `alloc`: OS-free targets වල දී compile විය හැක, `std` ම standard library error conversions එකතු කරයි.

## ගොනු පිරිසැලසුම

- `src/lib.rs`: මොඩියුල අපනයනයන් වන අතර, සියලු පොදු වර්ග ක්‍රේට් මූලයෙන් ආයාත කෙරේ。
- `src/error.rs`: `BufError` සහ `io::Error` වෙත පරිවර්තනය。
- `src/sys.rs`: private syscalls සහ page size cache, large page hints, page block mapping සහ release, resident page discard.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` සහ `AlignedBuf`。
- `src/slice.rs`: `Slice` සහ කියවීමේ හා ලිවීමේ දෙපැත්ත සඳහා කැපීමේ පුළුල් කිරීමේ ට්‍රේට් වන `IoBufExt`, `IoBufMutExt`。
- `src/local/`：`LocalBuf`、`LocalBufMut` සහ ටෝකන `LocalRaw`、`LocalMutRaw`。
- `src/pool/`：`BufPool`、`PoolCfg`、`PooledBuf`、`PooledRaw`、`SizeClass` සහ `CLASS_CNT`。
- `src/managed.rs`: `ManagedBufPool` සහ `ManagedBuf`, network backend හි managed receive buffer reuse වලට; `new` construct විට `buf_len` size class එකක් ලෙස resolve කර cache කරයි, `acquire` එම tier වලින් block එකක් directly borrow කරන අතර, maximum tier ඉක්මවූ විට unsupported ලෙස report කරයි.
- `src/comb.rs`: සංයෝජක ට්‍රේට් හතර සහ `copy_managed` හා `copy_managed_pooled`。
- `examples/buf_basic.rs`: සම්පූර්ණ, ධාවනය කළ හැකි නිරූපණයකි。

## භාවිතය සහ අතුරුමුහුණත්

```rust
//! `hio_buf` ඔයාගේ මූලික: aligned storage සහ compact views, non-atomic local ownership,
//! page-aligned page block pool, සහ lease-style stream combiners,
//! ඔයාගේ භාවිතා වන shard-simulated transfer වල simple single-file executor මගින් ධාවනය වේ.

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

/// Current thread වල `fut` එක completion වෙත drive කරයි.
///
/// එක එක simulated transfer එක wakeup එකට බලා නොසිටි, busy loop එකක් ප්‍රමාණවත්.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Shard source: single `read` එකෙන් `frag` bytes වන දක්ෂතම deliver වේ.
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
    // SAFETY: පහත පිටපත් කිරීම `0..take` හරියටම ආරම්භ කරන අතර, `set_len` මඟින් එම පරාසයම ප්‍රකාශයට පත් කරයි.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: payload within `pos` සිට `take` readable bytes ඇත,
    // target buffer `buf_cap()` writable bytes retain කරයි.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: ඉහත copy එක ඉවසටම මුල් `take` bytes initialize කරයි.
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

/// Shard destination: single `write` එකට `frag` bytes වන දක්ෂතම accept කරයි.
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
      // SAFETY: split පසු එක එක owned buffer valid entry එකක් ට correspond වේ,
      // `take` තවමත් readable range තුළ පවතී.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` මෙම call වල එකම unreleased token.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: `fill_buf` `frag` bytes ට දක්ෂතම window එකක් borrow කරයි.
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
  // Aligned storage සහ compact views. `slice_mut` writable window එකක් open කරයි,
  // `read_exact` එය fill කරයි, `into_inner` ownership ආපසු දෙයි, ඊට පසු `slice`
  // initialized prefix එක කියවයි, දෙවන allocation නොකරයි.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Owned buffers 2ක් single scatter-gather vector එකක් ලෙස merge කරයි, single call සඳහා.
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

  // Local ownership. Frozen prefix සහ frozen tail same allocation එකම share කරයි,
  // slicing copy එකක් නොප්‍රේරිත වේ, block එක sole owner බවට පත්වූ විට reclaim වේ.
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

  // Page block pool. Minimum suitable tier වල block එකක් ගනී, shard reads මගින් fill කර no-copy freeze කරයි;
  // frozen view drop වූ විට block ආපසු දෙන අතර, idle page block areas ඊළඟ trim විට unmapped වේ.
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

  // Lease-style combiner. `read_exact` shard source fill කරයි, `write_all` shard destination drain කරයි,
  // `copy_managed_pooled` managed reader window එක same pooled block ඔස්සේ flow වීමට enable කරයි.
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

සම්පූර්ණයෙන් ක්‍රියාත්මක කළ හැකි ප්‍රදර්ශනය [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) හි දැක්වේ.

## අතුරුමුහුණත්

### පෙළගැසූ ගබඩාව

`AlignedBuf` හි ආරම්භක ලිපිනය `ALIGN_4K` (බයිට 4096) අනුව පෙළගැසී ඇති අතර, ව්‍යුහය බයිට 24ක් ගෙන සෘජු කියවීම්/ලිවීම් සඳහා භාවිත කෙරේ; එය සම්පූර්ණ වෙන් කිරීමටම සුවිශේෂී හිමිකාරීත්වයක් දරයි, නූල් අතර ගෙන යා හැකි නමුත් ලිවිය හැකි බයිට බෙදා නොගනී。

- `try_with_cap` / `with_cap`: බයිට `cap` සංඛ්‍යාවක් වෙන් කරන අතර දෘශ්‍ය දිග ශුන්‍ය වේ; පිරිසැලසුම නිරූපණය කළ නොහැකි විට පළමුවැන්න `BufError::CapOverflow` ආපසු දෙන අතර දෙවැන්න කෙලින්ම පැනික් වේ。
- `with_zeroed`: බයිට `cap` සංඛ්‍යාවක් වෙන් කර ශුන්‍යයෙන් ආරම්භ කරන අතර, දෘශ්‍ය දිග ධාරිතාවට සමාන වේ。
- `from_slice`: වෙන් කර `src` පිටපත් කරන අතර, දෘශ්‍ය දිග පෙළෙහි දිගට සමාන වේ。
- `cap` / `len` / `is_empty`: ධාරිතාව, දෘශ්‍ය දිග සහ හිස් දැයි පරීක්ෂා කිරීම。
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: පළමු බයිටයේ ලිපිනය සහ දෘශ්‍ය පෙර සරිය。
- `clear` / `truncate` / `set_len`: සියලු බයිට් අඳුරට දැමීම, කපා දැමීම, දෘශ්‍යමාන දිග සකසාගැනීම; `set_len` `unsafe` බැවින්, කැඳවන පාර්ශ්වය නව දිග ධාරිතාව ඉක්මවන්නේ නැති බව සහතික කළ යුතුය.

හිස් අගයක් ලිපිනය `ALIGN_4K` වන එල්ලෙන දර්ශකයක් භාවිත කරන අතර, ශුන්‍ය-දිග පෙළක් තවමත් නීත්‍යානුකූලයි; `Deref`, `AsRef` සහ `AsMut` සියල්ල දෘශ්‍ය පෙර සරියට යොමු වේ。`IoBuf` ටෝකනය ලිපිනය, ධාරිතාව සහ දිග වන අතර, `IoBufMut` ඊට අමතරව සම්පූර්ණ ධාරිතාව කර්නලයට භාර දෙයි。

### සංයුක්ත දර්ශන

`Slice<B>` underlying buffer එක ඉහළින් `start..end` maintain කරයි, offsets 2 `u32` ලෙස compress වේ, `Slice<Vec<u8>>` 64-bit targets වල 32 bytes, 32-bit targets වල 20 bytes, re-slicing allocation නොකරයි.

- `Slice::new` / `new_mut`: පිළිවෙලින් ආරම්භ කළ පෙර සරිය සහ ලිවිය හැකි ධාරිතාව අනුව පරාසය පරීක්ෂා කරයි; සීමාව ඉක්මවන්නේ නම් `BufError::SliceOutOfBound` ආපසු දෙන අතර, අවසන් ඕෆ්සෙටය `u32` තුළ රැඳවිය නොහැකි නම් `CapOverflow` ආපසු දෙයි。
- `into_inner` / `as_inner` / `as_inner_mut`: හිමිකරු නැවත ලබා ගැනීම හෝ ණයට ගැනීම; පසුව සඳහන් දෙක දර්ශනය මඟහරවයි。
- `start` / `end` / `range`: යටි බෆර්ය තුළ දර්ශනයේ නිරපේක්ෂ ඕෆ්සෙට්。
- `flatten`: two-level views එකක් ලෙස merge කරයි, offsets outermost buffer ට සාපේක්ෂව.
- `IoBufExt::try_slice` / `slice`: සෑම කියවීමට-පමණක් බෆර්යකින්ම දර්ශනයක් කපා ගන්නා අතර, `slice` සීමාව ඉක්මවන්නේ නම් පැනික් වේ。
- `IoBufMutExt::try_slice_mut` / `slice_mut`: සෑම ලිවිය හැකි බෆර්යකින්ම ලිවිය හැකි දර්ශනයක් කපා ගනී。

`Slice` විසින් `IoBuf`, `IoBufMut` සහ `SetLen` ක්‍රියාත්මක කෙරේ: වෙන් කරන විට යටි ලිපිනය දෘශ්‍ය ආරම්භය දක්වා ඉදිරියට ගෙන යන අතර, ටෝකනය සම්පූර්ණ වෙන් කිරීම දරයි, ප්‍රතිස්ථාපනය කරන විට ටෝකනය අනුව එම දර්ශනයම නැවත ගොඩනගයි。

### ද්වි-කොටස් දෛශිකය

`IoPair<A, B>` යනු බෆර් දෙකක යුගලයක් වන අතර, ක්ෂේත්‍ර පොදු වේ, එක් ඇමතුමකින් කොටස් දෙකම ඉදිරිපත් කළ හැක。

- `new` / `into_inner`: හිමිකරුවන් දෙදෙනා ආවරණය කිරීම සහ නැවත ලබා ගැනීම。
- `IoVecBuf`: `vec_len` සැමවිටම 2 වන අතර, `total_len` ආරම්භ කළ දිග දෙකේ එකතුව වේ, `into_raw_vec` වැඩි වශයෙන් සටහන් දෙකක් ලියයි。
- `IoVecBufMut`: `total_cap` ධාරිතා දෙකේ එකතුව වන අතර, `into_raw_mut_vec` වැඩි වශයෙන් ලිවිය හැකි සටහන් දෙකක් ලියයි, `set_vec_len` පළමු කොටස පුරවා පසුව දෙවන කොටසට ලබා දෙයි。

පළමු බෆර්ය වෙන් කළ පසු ටෝකනය මුලින්ම ආරක්ෂකයා විසින් දරනු ලැබේ; දෙවැන්න වෙන් කිරීමේදී පැනික් වුවහොත් ආරක්ෂකයා පළමුවැන්න ප්‍රතිස්ථාපනය කරන බැවින් කාන්දු වීමක් හෝ දෙවරක් මුදා හැරීමක් සිදු නොවේ。

### දේශීය හිමිකරු

`LocalBuf` සහ `LocalBufMut` අයිති වන්නේ එක් හරසකට පමණක් වන අතර, යොමු ගණන `Cell<u32>` තුළ තබා ඇත, වර්ග `Send` හෝ `Sync` නොවන ලෙස සලකුණු කර ඇත。

`LocalBuf` වලට ගබඩා කිරීමේ ක්‍රම තුනක් ඇත: `INLINE_CAP` (බයිට් 23) ඉක්මවා නොයන payload එක value එක තුළ තබා ඇත; ස්ථාවර payload `&'static [u8]` borrow කරයි; විශාල payload shared block එකකට යොමු කරයි. Shared block වලට header වර්ග දෙකක් ඇත: සාමාන්‍ය block එකේ 16-බයිට් `RcShared` සහ payload එක එකම allocation එකේ තබා ඇති අතර, `DetachedShared` detached header වෙනම allocation කර නිශ්චිත ප්‍රමාණයේ raw block එකකට pointer දක්වයි. `LocalBuf` පමණක් `Clone` implement කරයි: inline payload byte-by-byte කිණි, ස්ථාවර payload share කරයි, shared block එකකට increment එකක් එකතු කරයි.

`LocalBuf` `Deref<Target = [u8]>` සහ `AsRef<[u8]>` implement කරන අතර, `LocalBufMut` වෙනුවෙන් `DerefMut` සහ `AsMut<[u8]>` අමතර කර ඇත.

- `INLINE_CAP`: inline payload උපරිමය, constant 23.
- `new` / `from_static`: හිස් අගය සඳහා වෙන් කිරීමක් නොමැති අතර, ස්ථාවර පූරණය පිටපත් නොකෙරේ。
- `copy_from_slice`: payload අභ්‍යන්තර අගයට හෝ සාමාන්‍ය සහගත block එකට පිටපත් කරයි.
- `from_vec`: `INLINE_CAP` ඉක්මවා නොයන payload අභ්‍යන්තරයට පිටපත් කරයි; විශාල payload `Vec` හි heap allocation එක හිමක් ගනී, පිටපත් නොකර නැවත allocation නොකරයි; හිස් vector සාමාන්‍ය පිටපත් ලෙස සලකා ඉතා මුද්දා දයි.
- `len` / `is_empty` / `as_slice`: දෘශ්‍ය බයිට。
- `slice`: ඉන්ලයින් පූරණය නව ඉන්ලයින් අගයක් ලෙස පිටපත් කෙරේ; ස්ථාවර හා බෙදාගත් කොටස් ශුන්‍ය-පිටපත ලෙස බෙදාගැනේ, බෙදාගත් කොටසේ ගණන මුලින් එකකින් වැඩි කර පසුව දර්ශකය ඉදිරියට ගෙන යයි。
- `split_to` / `split_off`: නිශ්චිත ස්ථානයකදී දෘශ්‍ය බයිට දෙකට බෙදයි; බෙදාගත් කොටසක යොමුවක් පමණක් එක් කර දර්ශකය ගෙන යන අතර, ඉන්ලයින් පූරණය ස්ථානයේම පිටපත් කෙරේ。
- `try_into_mut`: payload සාමාන්‍ය සහගත block හෝ වෙන් header block වන අතර `ref_cnt == 1` වූ විට පමණක් සාර්ථක වේ; අභ්‍යන්තර, ස්ථාවර, අනෙක් හිමිකරුන් ඇති, සහ pool block නම් වෙනස් නොවී ආපසු ලබා දේ. වෙන් header block header එකත් ඉවත් කර, මුල් base address සහ capacity අනුව header-රහිත writable buffer ලෙස ප්‍රතිස්ථාපනය කරයි. සාර්ථක වූ විට `len > 0` නම් `ptr` සිට block අගයට ලියන ගත, `len == 0` නම් prefix සෘජුවම නිදහස් කරයි.

`LocalBuf` හි `IoBuf::into_raw` හිස් නොවන ඉන්ලයින් පූරණය මුලින් බෙදාගත් කොටසකට උසස් කරන බැවින්, ටෝකනය ගෙන යාමෙන් කර්නලයට භාර දුන් ලිපිනය අවලංගු නොවේ; හිස් ඉන්ලයින් අගය දිග ශුන්‍ය වන එල්ලෙන ලිපිනයක් ආපසු දෙයි。`LocalRaw` ටෝකනය මුල් අගය සම්පූර්ණයෙන් දරන අතර, `from_raw` එය කෙලින්ම නැවත ලබා ගනී。

`LocalBufMut` සඳහා අභ්‍යන්තර මාර්ගයක් නොමැති අතර `Clone` ක්‍රියාත්මක නොකරයි: `with_cap` සඳහා `cap > 0` විට `cap` බයිටවලට හිමි header-රහිත raw block එකක් වෙන් කරයි, header එකක් නොඑකතු කරයි, එබැවින් 4 KiB ඉල්ලීම allocation එකේ 4 KiB size class එකට හිම්බැවින්; `cap == 0` විට `new` හා සමානව allocation නොකරයි. අභ්‍යන්තර විනාශකරණය raw block එක ඉතා මුද්දා දයි.

- `new` / `with_cap` / `with_shared_cap`: හිස් value එකක් සෑදීම, `cap` බයිට් තරම් raw block එකක් allocation කිරීම, හෝ shared header සහ payload එක වරකේ allocation කරීම, පසුව `freeze` ට අනිවාර්ත handoff සඳහා.
- `len` / `cap` / `is_empty` / `remaining_mut`: දෘශ්‍ය දිග, ධාරිතාව, හිස් දැයි පරීක්ෂා කිරීම සහ ලිවීමට ඉතිරි ධාරිතාව。
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: දෘශ්‍ය බයිට කියවීම/ලිවීම සහ දිග සකස් කිරීම, `set_len` `unsafe` වේ。
- `clear`: සියලු බයිට සැඟවන අතර, එය එකම හිමිකරු වන විට block මුල ඉවත් කළ prefix capability ආපසු ගණනය කරයි; වෙන් header block header එකත් ඉවත් කර header-රහිත තත්ත්වයට ප්‍රතිස්ථාපනය කරයි.
- `reserve`: rest capability ප්‍රමාණය තත්පර නොවී allocation නොකරයි; එකම හිමිකරු වන අතර සම්පූර්ණ block ප්‍රමාණය තත්පර නම් prefix block මුලට ගෙන ගොස් prefix නිදහස් කරයි; නැතහොත් නව raw block වෙන් කරයි, capability `len + additional`, `GROW_MIN` (64), සහ පරණ capability දෙගුණය යන තුනෙන් ඉහළම අගය ගනී, ඉතා prefix පිටපත් කරයි.
- `put_slice` / `put_u8`: මුලින් ඉඩ සහතික කර පසුව එක් කරයි。
- `split_to_frozen` / `freeze`: පළමු `at` බයිට හෝ සම්පූර්ණ කොටස read-only `LocalBuf` ලෙස නීර්දෙහි කරයි, mutable අගය සමඟ එකම block සහගත කර අනුරූප ව්‍යාප්තිය නොමැත; header-රහිත block ප්‍රථම සහගත කිරීමේදී වෙන් header එකතු කරයි, `freeze` සඳහා `INLINE_CAP` ඉක්මවා නොයන payload අභ්‍යන්තර පිටපත් කර raw block නිදහස් කරයි.

`LocalMutRaw` යනු කර්නලයට භාර දෙන ටෝකනයයි; `LocalBufMut` හි `into_raw` එහි දෘශ්‍ය පෙර සරිය භාර දෙන අතර, `into_raw_mut` සම්පූර්ණ ධාරිතාව භාර දෙයි。

### Page size සහ alignment

`ALIGN_4K` (4096) direct I/O minimum alignment පමණි, kernel base page එකට සමාන නොවේ: Apple Silicon base page 16 KiB, certain arm64 Linux 64 KiB. `PageArena` mapping length, `discard_range` reclaim span, සහ backend `F_NOCACHE`/direct-write offsets මුළුමනින්ම base page ට ගණනය කළ යුතුය.

- `page_byte`: current process base page, Unix වල `sysconf(_SC_PAGESIZE)` මගින් resolve; `feature = "std"` විට `OnceLock` වලින් cache කරයි, `no_std + alloc` build වලදී ගොඩාම query, `OnceLock` භාවිතා නොකරයි; Windows, Miri සහ bare-metal `ALIGN_4K` වලට fallback.
- `io_align`: `ALIGN_4K.max(page_byte())`, direct I/O සහ descriptor-level no-cache transfers මෙම granularity එක භාවිතා කරයි.
- `page_round_up` / `page_round_down`: length page ඉහළ/පහළට round කරයි; round-up overflow විට `usize::MAX` සතුව saturate කරන අතර, allocation අවශ්‍ය විට layout check මගින් reject වේ.
- `PageArena`: `try_new` capacity page ඉහළට round කරයි, `len` මුළුමනින්ම base page ගුණාකාරයකි; `discard_range` page ඉරි තුළ පමණක් shrink කරයි, cross-page ranges සජීවී sub-page data හානි නොකරයි.

### පිටු-කොටස් තටාකය

`SizeClass` යනු කොටස් ප්‍රමාණ පංති පහක් වන අතර, `CLASS_CNT` 5 වේ。

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` පිළිවෙලින් 1, 2, 4, 16 සහ 64 KB වේ。
- `block_per_arena`: පළමු පංති තුනේ සෑම පිටු-කොටස් ප්‍රදේශයකටම කොටස් 64ක් වන අතර, `K16` සඳහා කොටස් 32ක් සහ `K64` සඳහා කොටස් 16ක් වේ。
- `arena_byte_len`: කොටස් ප්‍රමාණය කොටස් සංඛ්‍යාවෙන් ගුණ කළ අගය වන අතර, එය සැමවිටම 4KB හි පූර්ණ ගුණිතයකි。
- `for_size`: එම ප්‍රමාණය රඳවා ගත හැකි කුඩාම පංතිය වන අතර, ශුන්‍ය හෝ 64 KB ඉක්මවන ප්‍රමාණ සඳහා `None` ආපසු දෙයි。

`PoolCfg` ප්‍රතිසාධන ප්‍රතිපත්තිය විස්තර කරන අතර, `new` පෙරනිමියෙන් පිටු-කොටස් ප්‍රදේශ රඳවා නොගෙන අඛණ්ඩ නිෂ්ක්‍රීය ටික් දෙකකින් පසු ප්‍රතිසාධනය කරයි。

- `with_min_keep_arena` / `min_keep_arena`: සෑම පංතියකම නිදහස් අවස්ථාවේ අවම වශයෙන් රඳවා තබා ගත යුතු පිටු-කොටස් ප්‍රදේශ සංඛ්‍යාව。
- `with_idle_tick_min` / `idle_tick_min`: ප්‍රතිසාධනයට අවසර දීමට පෙර අඛණ්ඩව නිෂ්ක්‍රීය විය යුතු ටික් සංඛ්‍යාව。

`BufPool` single core තුල page block පන්‍ජු 5ක් ගෙන යයි, එක් එක් page block පන්‍ජු kernel සිට සෘජුවම mapping කරයි, block තත්ත්ව `u64` bitmap එකට compress කරයි: පළමු 64 page block පන්‍ජු free bits bucket එකේ අභ්‍යන්තරව, අඩිගත bitmap වලට යොදයි. allocation සහ return inline hot path වේ; return විට page block පන්‍ජු සම්පූර්ණයෙන් පිරී ඇති තත්ත්වයෙන් free block ඇති තත්ත්වයට වෙනස් වන විට පමණි free bit ලියන, අනෙක් තත්ත්ව වල bitmap ස්පර්ශ නොකරයි. bucket තත්ත්ව `UnsafeCell` එකේ තබන අතර, එක් එක් operation එක single call තුළ once exclusive borrow ගෙන ඉතා මම කරයි, borrow conflict නොවන අතර `RefCell` හි runtime check මිලක් ගනී නැත; `handle_cnt` structure එකේ පළමු field ලෙස තබන අතර, `Rc` count සහ පළමු bucket hot field සමඟ first cache line සහගත කරයි, return path එය පළමුව කියවා, ඉතා free status ස්පර්ශ කිරීම තීරණය කරයි.

- `new` / `with_cfg` / `cfg`: තටාකය සාදා ප්‍රතිපත්තිය කියවීම හෝ සැකසීම。
- `alloc` / `alloc_for`: නිශ්චිත පංතියේ හෝ ප්‍රමාණය රඳවා ගත හැකි කුඩාම කොටස ණයට දෙන අතර, දෙවැන්න ශුන්‍ය හෝ අතිවිශාල ප්‍රමාණ සඳහා `None` ආපසු දෙයි。
- `trim_idle_rss`: ඒකාකාර නැනෝතත්පර කියවීමක් ලබාගෙන, පූර්ණාංක ඝාතීය බර දුන් ගමන්කාරී සාමාන්‍යයක් මඟින් ඉහළ මට්ටම ඇස්තමේන්තු කරයි; නිෂ්ක්‍රිය පිටු-බ්ලොක් කලාපයේ මැපින් අවලංගු කිරීම හෝ ප්‍රවේශපත් පිටු තැනම අහෝසි කිරීම සිදු කරන අතර, කැෂ් කරන ලද ශීතල හෙඩර ද නිදහස් කර, නිදහස් කළ ප්‍රමාණය ලබා දෙයි.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: තනි හෝ සියලුම active block, mapped page block arena සහ mapped බයිට් ගණන.
- ක්ලෝන කිරීමෙන් වැඩි වන්නේ හැන්ඩල් ගණන පමණි; අවසන් හැන්ඩලය මුදා හරින විට සම්පූර්ණයෙන් නිදහස් පිටු-කොටස් ප්‍රදේශ වහාම සිතියම්ගත කිරීමෙන් ඉවත් කරන අතර, කාර්යබහුල ප්‍රදේශ අවසන් කොටස ආපසු එවන විට ස්වයංව මුදා හැරේ。
- `PoolInner` විසින් `ReclaimHook` ක්‍රියාත්මක කරන අතර, `BufPool` හි `on_reclaim` `trim_idle_rss` වෙත යොමු කරයි; `has_reclaim` හි නිර්ණායකය `trim_idle_rss` හි ස්ථාවර තත්ත්ව ඉතිරි ප්‍රමාණයට ගැළපේ. ස්ථාවර තත්ත්වයේදී රඳවා තබා ඇති, පදිංචි පිටු දැනටමත් ඉවතලා ඇති පිටු කොටස් ප්‍රදේශ ප්‍රතිසාධනය කළ හැකි ඒවා ලෙස සැලකෙන්නේ නැත; එබැවින් නිෂ්ක්‍රීය ලූපයට දිගු කලක් නිදාගත හැක.
- `reclaim_weak`: shared pool state ට bind වූ `Weak<dyn ReclaimHook>` ආපසු දෙයි. Hook page block area ට සමඟ survive වන අතර, driver reclaim hook register කරන විට `Weak` සඳහා පමණක් existing `Rc<BufPool>` එකක් ඉවත්ව නොදකි.

`PooledBuf` යනු ණයට දුන් ලිවිය හැකි කොටසක් වන අතර, විනාශකරණය, කැටි කිරීම හෝ ටෝකනය මුදා හැරීම මගින් කොටස පිටු-කොටස් ප්‍රදේශයට ආපසු එවනු ලැබේ。

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: දෘශ්‍ය දිග, කොටස් ප්‍රමාණය, පංතිය සහ දිග සකස් කිරීම。
- `as_slice` / `as_mut_slice` / `set_len`: දෘශ්‍ය බයිට සහ `unsafe` දිග සකස් කිරීම。
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: සම්පූර්ණ බ්ලොක්වල අනනුකූලිත දර්ශනය සහ පළමු බයිට් ලිපිනය; මේවා `len` මඟින් කපා දැමීමට ලක් නොවේ. headroom/tailroom පවත්වාගන්නා කැඳවන පාර්ශ්වයට `len` ශූන්‍ය වන විටත් කිසිදු ඉස්ථානයකට සෘජුව ලිපිනය කළ හැකි අතර, පාදක ලිපිනය තමන්ම කැෂ් කිරීමට අවශ්‍ය නැත. `as_uninit_mut` `unsafe` ක්‍රමයක් බැවින්, කැඳවන පාර්ශ්වය දෘශ්‍යමාන උපස්ත්‍රාම ආරම්භක වී ඇති බව සහතික කළ යුතුය.
- `open_mut`: ඉල්ලීමට අනුව දෘශ්‍ය දිග `offset + need` දක්වා වර්ධනය කර ලිවිය හැකි ඛණ්ඩයක් ආපසු ලබා දෙයි; සම්පූර්ණයෙන් අරඹයාණය සම්පූර්ණ වූ ඛණ්ඩවල නැවත ශුන්‍යකරණය අපේක්ෂා නොකරයි; අරඹයාණය රහිත දෘශ්‍යයක් හරහා ලිවීමෙන් පූර්ණ ඛණ්ඩ ව්‍යාකෘතිය බිඳ වැටුණු අවස්ථාවේදී පමණක් අවසානයේ ලිවීම නොවූ ආරෝපණය ඉල්ලීමට අනුව ශුන්‍ය පුරවයි.
- `freeze`: දෘශ්‍යමාන බයිට `LocalBuf` ලෙස ශීතල කර, හෙඩරය අභිරුචි නිදහස් කිරීමේ කැල්බැක් සහිත බ්ලොක් හෙඩරයකින් ප්‍රතිස්ථාපනය කරයි; හෙඩරය පූල් කැෂ් එකෙන් ගන්නා අතර, අවසන් දර්ශනය විනාශ වන විට ආපසු දී නැවත කැෂ් කෙරේ; ස්ථාවර තත්ත්වයේ ශීතල කිරීමේදී හෝ නිදහස් කිරීමේදී කිසිදු වෙන් කිරීමක් සිදු නොවේ. පූල් හැන්ඩ්ලර් සියල්ල නිදහස් කළත්, බ්ලොක් නිවැරදි පිටු-බ්ලොක් කලාපයට ආපසු ලැබෙන අතර, ශූන්‍ය අගයක් සෘජුවම ආපසු දෙනු ලැබේ.
- `IoBuf`, `IoBufMut` සහ `SetLen` ක්‍රියාත්මක කෙරේ; `PooledRaw` ටෝකනය සම්පූර්ණ කොටස දරයි。

### සංයෝජක

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` සහ `WriteAtRentExt` අදාළ සියලු ප්‍රවාහ සඳහා ස්වයංක්‍රීයව ක්‍රියාත්මක වන අතර, බොක්ස් නොකර ස්වදේශීය `impl Future` ආපසු දෙයි。

- `read_exact`: `0..buf_cap()` පිරවයි; පළමු pass buffer stream එකට සෘජුවම hand over කර `Slice` wrap නොකරයි, පිරුණු විට ආපසු දේ, partial read හෝ `Interrupted` විට පමණි resume loop වලට යයි; capability zero නම් සෘජුවම සාර්ථක, `u32::MAX` ඉක්මවූ විට handover අතරේ ප්‍රතික්ෂේප කරයි; source ඉතා අවසන් වී `UnexpectedEof` දක්වයි, stream buffer කුඩා කළ විට `InvalidData` දක්වයි.
- `write_all`: initialized prefix සම්පූර්ණය ලියයි; පළමු pass buffer සෘජුවම hand over කරයි, එකට ලියා අවසන් වූ විට ආපසු දේ; receiver එකක් පමණ බයිටවත් නොගත් විට `WriteZero` දක්වයි.
- `write_vec_all`: `total_len` අනුව full vector write කරයි, partial write පසු internal cursor accepted bytes mask කරයි, ඊළඟ round එක නිවැරදි position සිට ආරම්භ කරයි; `(result, accepted_bytes, original_vector)` ආපසු දෙයි, failure විට ද written prefix සපයන අතර, caller full replay කළ හැකි ද යන්න judge කරයි.
- `write_pair_all`: `IoPair` මගින් එකවර බෆර් අන්තර්වාල දෙකක් ඉදිරිපත් කරයි. ප්‍රවාහන ස්ථරය බයිට් එකක්වත් පිළිගැනීම නොවී `Unsupported` මගින් විසිරුණු-එකතු ලිඛනය ප්‍රතික්ෂේප කරන ආකාරයට, ස්වයංක්‍රීයව `write_all` අනුපිළිපෙළ දෙකක් බවට අපසුපිරි යනු ලැබේ සහ බෆර් දෙකම මුල් ආකාරයට ආපසු ලබා දේ.
- `read_exact_at`: `&self` භාවිතයෙන් `off` සිට අඛණ්ඩව පිහිටීමේ කියවීම් සිදු කරන අතර, ප්‍රගතිය සමඟ ඕෆ්සෙටය ඉදිරියට යයි; ඕෆ්සෙට් එකතු කිරීම `u64` ඉක්මවන්නේ නම් `BufError::OffsetOverflow` වාර්තා කරයි。
- `write_all_at`: `&self` ඔස්සේ initialized prefix සම්පූර්ණයෙන් ලිවීම, එකම handle එකක disjoint segment වලට සමාන්තර ලිවීම ඉඩ දෙයි.

එක් එක් ක්‍රමය දෝෂයකට ලක් වූ විට බෆර්ය දෝෂය සමඟම ආපසු දෙනු ලැබේ。

### කළමනාකරණ පිටපත් කිරීම

`copy_managed` සහ `copy_managed_pooled` කළමනාකරණ කියවන යන්ත්‍රය සෑම අවස්ථාවකම ණයට දෙන කවුළුව ලිවීමේ අන්තයට ලියන අතර, කවුළුව මුලින් තාවකාලික ගබඩාවට පිටපත් කර, `consume` මගින් ඉවත් කර, ඉන්පසුව පමණක් ලිවීම ඉදිරිපත් කරයි; එබැවින් ලිවීම කියවන යන්ත්‍රයේ වළලු බෆර්ය ණයට නොගනී。

- Both same loop එකම share කරයි: staging capacity current window ට ප්‍රමාණවත් නොවූ විට නැවත acquire කරයි, නමුත් නම් reuse කරයි; window first raw copy staging වෙත `set_len` කරයි, ඊට පසු `consume` retire කරයි.
- `copy_managed`: first round 64 KB fixed headless `LocalBufMut` staging allocate කරයි.
- `copy_managed_pooled`: පළමු වටයේදී කවුළු ප්‍රමාණය අනුව තටාකයෙන් එය රඳවා ගත හැකි කුඩාම කොටස ගන්නා අතර, කවුළුව විශාල වූ විට උපරිමයෙන් `K64` දක්වා ඉහළ යයි, සියලු පංති ඉක්මවන්නේ නම් `InvalidInput` වාර්තා කරයි; තාවකාලික කොටස තටාකයෙන් ලැබෙන අතර, අසාර්ථක වීම හෝ අවලංගු කිරීම අවස්ථාවේ කෙලින්ම ආපසු දෙනු ලැබේ。
- දෙකම ලිවීමේ අන්තය පිළිගත් මුළු බයිට සංඛ්‍යාව ආපසු දෙන අතර, ගණන `u64` ඉක්මවන්නේ නම් `InvalidData` වාර්තා කරයි。

දෙක අතර වෙනස ඇත්තේ තාවකාලික ගබඩාවේ මූලාශ්‍රයේ පමණි: පළමුවැන්න තමන්ගේම හීප් කොටසක් සාදන අතර, දෙවැන්න තටාක කොටස් නැවත භාවිත කරයි。

### Features සහ compile gating

Default `std` enabled; disabled විට `#![no_std]` + `alloc` compile කරයි, `aarch64-unknown-none`, `x86_64-unknown-none` වගේ OS-free targets වල භාවිතා කළ හැක.

- `default = ["std"]`: host behavior maintain කරයි.
- `std`: `std::io::Error` වෙත පරිවර්තනය කිරීම සහ `hio_trait/std` හා `thiserror/std` පාරදෘශ්‍යව සම්ප්‍රේෂණය කිරීම පමණක් එකතු කරයි.
- Unix `libc` dependency default features off, `--no-default-features` `#![no_std]` build වල භාවිතා කළ හැක.

`std` නොමැති විට, `BufError` තවමත් `hio_trait::IoError` වෙත convert විය හැක, `std::io::Error` conversion පමණක් gated. Bare-metal target වල page block allocation global allocator `alloc_zeroed` භාවිතා කරයි, release `dealloc` මගින්, `discard_chunk` `false` ආපසු දෙයි.

### දෝෂ

`BufError` `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }`, `OffsetOverflow { off, delta }` variants 3ක් ඇත. `std` enabled විට `io::Error` conversion `InvalidInput` ට unified mapping; any feature combination වලදී `hio_trait::IoError` වෙත convert කළ හැක.

## කාර්ය සාධන මැනීමේ විස්තර

${ ./bench/detail.md }
