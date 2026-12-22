# hio_buf

Ang pundasyonal na buffer layer ng hio runtime, naglalaan ng aligned storage, compact views, non-atomic local ownership, page-aligned page block pool, at boxing-free na read/write combinator para sa single-core event loop.

Sa completion-style na read/write calls, habang hawak ng kernel ang buffer, hindi maaaring mag-iwan ng exclusive pointer sa user space; pagkatapos ng return, ang buffer ay dapat ibalik sa kanyang katayuan. Iniiyak ng `hio_buf` ang mga constraint na ito sa mga type: ang address ay estabili sa buong lifetime, ang ownership ay ibinibigat bilang isang buo pagkatapos muling itayo, at sa pagkabigo o pagkansela ay walang naglalaglag na allocation.

## Pagsusuri ng Pagganap

${ ./bench.md }

## Pangunahing Katangian

- Walang alias sa handover: ang token ay humahawak ng buong ownership, walang dangling reference habang ginagamit ng kernel.
- Stability ng address: ang inline payload ay na-a-promote sa shared block bago ipasa sa kernel, ang paglalabas ng token ay hindi nagpapatay sa pointer.
- Compact view: ang offset ay itinatago sa `u32`, ang paulit-ulit na paghahati ay hindi nangangailangan ng karagdagang allocation.
- Non-atomic counting: sa loob ng single-core, ang bilang ng owner ay sinusagawa gamit ang ordinaryong integer, naiiwasan ang atomic instructions.
- Compact mutable owner: ginagamit ng `LocalBufMut` ang may-tag na `Backing` upang i-embed ang "raw allocation" at "shared head" sa loob ng 32 bytes; hindi na kailangan ng hiwalay na base address field para sa frontier reclamation.
- Single-allocation freeze: ina-alloc direkta ng `LocalBufMut::with_shared_cap` ang head at payload; ang `freeze` ay inihahanda lamang ang umiiral na head, natitipid ang ikalawang allocation.
- Active block statistics: inuuri ng `BufPool::total_live_block_cnt` ang bilang ng mga block na ginagamit sa limang size class.
- Zero-copy pooling: ang pag-freeze ay naglilipat lamang ng pagmamay-ari; ang block ay ibinabalik kapag pinalaya na ang huling view, ang header ay na-cache at muling ginagamit sa loob ng pool, at walang allocation sa steady-state freezing.
- Compact pooled handles: ang `PooledBuf` at `ManagedBuf` ay takdang 24 bytes; ang haba, tier, at slot marker ay naka-pack sa isang `u32`.
- Idle reclamation: ayon sa active high-water mark, desisyonin kung ii-unmap o tatangkilin ang resident page sa kanyang lugar.
- Page size unification: binabasa ng `page_byte` ang base page ng proseso, tinatanggap ng `io_align` ang mas malaki sa base page at `ALIGN_4K`, ginagamit ang `page_round_up` / `page_round_down` para sa page block mapping at reclamation span; ang 16 KiB page ng Apple Silicon ay hindi ititinig na 4 KiB.
- Hindi nawawala ang buffer sa pagkabigo: ang combinator ay ibinabalik ang error kasama ang buffer.
- Default na `no_std` + `alloc`: maaaring i-compile kahit walang operating system target; ang `std` ay nagdadagdag lamang ng standard library error conversion.

## Layout ng Mga File

- `src/lib.rs`: module exports, lahat ng public type ay import mula sa root ng crate.
- `src/error.rs`: `BufError` at conversion papunta sa `io::Error`.
- `src/sys.rs`: private na system call at page size cache, huge page hints, page block mapping at pag-aalis, pagtatapon ng resident page.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` at `AlignedBuf`.
- `src/slice.rs`: `Slice` at slice extension traits sa parehong panig ng read at write: `IoBufExt`, `IoBufMutExt`.
- `src/local/`：`LocalBuf`、`LocalBufMut` at mga token na `LocalRaw`、`LocalMutRaw`。
- `src/pool/`：`BufPool`、`PoolCfg`、`PooledBuf`、`PooledRaw`、`SizeClass` at `CLASS_CNT`。
- `src/managed.rs`: `ManagedBufPool` at `ManagedBuf`, para sa managed receive buffer reuse sa network backend; ang `new` ay nagse-resolve ng `buf_len` sa size class sa pagkakabuo at nag-cache nito, ang `acquire` ay direktang humihiram ng block sa tier na iyon, kapag lumampas sa maximum tier ay naiuulat na hindi suportado.
- `src/comb.rs`: apat na combinator traits, pati na rin `copy_managed` at `copy_managed_pooled`.
- `examples/buf_basic.rs`: kumpletong executable na demo.

## Paggamit at Interface

```rust
//! Trace sa core ng `hio_buf`: aligned storage at compact views, non-atomic local ownership,
//! page-aligned page block pool, at lease-based stream combinator,
//! lahat ay pinapagalaw ng simple na single-file executor sa fragmented simulated transport.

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

/// Pinapagalaw ang `fut` hanggan na kumpleto sa kasalukuyang thread.
///
/// Ang bawat simulated transport sa ibaba ay nagtatapos nang walang paghihintay ng wakeup; sapat na ang isang busy loop.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmented source: ang isang `read` ay pinakamataas na naglalaan ng `frag` bytes.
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
    // SAFETY: Ang kopya sa ibaba ay eksaktong nag-i-initialize sa `0..take`, at inilalabas ng `set_len` ang parehong saklaw.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: mula sa `pos` sa payload ay may `take` na mababasang bytes,
    // ang target buffer ay may `buf_cap()` na magsulat na bytes.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: ang kopiyang nasa itaas ay eksaktong nainisyate ang unang `take` bytes.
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

/// Fragmented sink: ang isang `write` ay pinakamataas na tumatanggap ng `frag` bytes.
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
      // SAFETY: pagkatapos mag-split, bawat owned buffer ay tumatama sa isang valid na entry,
      // ang `take` ay nanatili sa loob ng mababasang sakyanang iyon.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: ang `raw` ay ang tanging hindi paibalik na token sa call na ito.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: inuupahan ng `fill_buf` ang window na hangga't `frag` bytes.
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
  // Aligned storage at compact views. Binubuksan ng `slice_mut` ang writable window,
  // pinupunan ng `read_exact`, ibinalik ng `into_inner` ang ownership, pagkatapos ay ang `slice`
  // ay mambabarang ninalas na prefix, walang pangalawang allocation na.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Ang dalawang owned buffer ay pinagsama sa isang scatter-gather vector para sa isang call.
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

  // Local ownership. Ang frozen prefix at frozen tail ay nagbabahagi ng iisang allocation,
  // ang slicing ay hindi gumagawa ng copy, ang block ay tinatanggal pag naging single owner.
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

  // Page block pool. Kukuhanan ang pinakamaliit na sapat na tier, pinupunan gamit ang fragmented read at frozen nang walang copy;
  // pagka-drop ng frozen view ay binabalik ang block, ang idle page block region ay unmap sa susunod na trim.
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

  // Lease-based combinator. Pinupunan ng `read_exact` ang fragmented source, pinupapalub ng `write_all` ang fragmented sink,
  // nagpapaligid ng `copy_managed_pooled` ang window ng managed reader sa parehong pooled block.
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

Para sa kumpletong gumaganang demo, tingnan ang [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Interface

### Aligned Storage

Ang starting address ng `AlignedBuf` ay aligned sa `ALIGN_4K` (4096 byte), ang struct ay 24 byte, para sa direktang read/write; eksklusibong may-ari ng buong allocation, maipapasa sa ibang thread, ngunit hindi iniaabot ang writable bytes.

- `try_with_cap` / `with_cap`: nag-a-allocate ng `cap` byte, visible length ay zero; kung hindi maaaring i-represent ng layout, ang unang tawag ay nagbabalik ng `BufError::CapOverflow`, ang pangalawa ay nagpapa-panic.
- `with_zeroed`: nag-a-allocate ng `cap` byte at zero-initialize, visible length ay katumbas ng capacity.
- `from_slice`: nag-a-allocate at kopyahin ang `src`, visible length ay katumbas ng slice length.
- `cap` / `len` / `is_empty`: capacity, visible length, at pagtukoy kung walang laman.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: address ng unang byte at visible prefix.
- `clear` / `truncate` / `set_len`: Itinatago ang lahat ng byte, pinuputol ang data, at ina-adjust ang nakikitang haba; `unsafe` ang `set_len`, kaya dapat tiyakin ng tumatawag na hindi lalampas sa kapasidad ang bagong haba.

Ang empty value ay gumagamit ng dangling pointer na may address na `ALIGN_4K`, ang zero-length slice ay valid pa rin; ang `Deref`, `AsRef`, at `AsMut` ay lahat tumuturo sa visible prefix. Ang `IoBuf` token ay address, capacity, at length; ang `IoBufMut` ay dagdag pa ibinibigay ang buong capacity sa kernel.

### Compact View

`Slice<B>` ay nag-i-store ng `start..end` sa itaas ng underlying buffer, ang dalawang offset ay naka-pack sa `u32`, ang `Slice<Vec<u8>>` ay eksaktong 32 bytes sa 64-bit target at 20 bytes sa 32-bit target; ang re-slicing ay hindi nag-a-allocate.

- `Slice::new` / `new_mut`: sinusuri ang range ayon sa initialized prefix at writable capacity, pag-out-of-bounds ay nagbabalik ng `BufError::SliceOutOfBound`, kung hindi na-akomoda ng `u32` ang tail offset ay nagbabalik ng `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: pagkuha o pagpupula ng owner, ang pangalawa at pangatlo ay lumalabas sa view.
- `start` / `end` / `range`: absolute offset ng view sa underlying buffer.
- `flatten`: pinagsasama ang dalawang layer ng view sa iisang layer, ang offset ay relative sa pinakaganap na buffer.
- `IoBufExt::try_slice` / `slice`: ginagawa ang view para sa bawat read-only buffer, ang `slice` ay nagpapa-panic kung out-of-bounds.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: ginagawa ang writable view para sa bawat writable buffer.

Ang `Slice` ay nagl-limplement ng `IoBuf`, `IoBufMut`, at `SetLen`: kapag na-dismantle, ang underlying address ay inililipat sa visible start, ang token ay humahawak ng buong allocation, pag-reconstruct ay ginagamit ang token para ibangon ang parehong view.

### Dual-Segment Vector

Ang `IoPair<A, B>` ay pair ng dalawang buffer, ang mga field ay public, isang tawag lamang para mag-submit ng dalawang segment.

- `new` / `into_inner`: pag-wrap at pagkuha ng dalawang owner.
- `IoVecBuf`: ang `vec_len` ay laging 2, ang `total_len` ay kabuuan ng dalawang initialized length, ang `into_raw_vec` ay magsusulat ng hindi higit sa dalawang entry.
- `IoVecBufMut`: ang `total_cap` ay kabuuan ng dalawang capacity, ang `into_raw_mut_vec` ay magsusulat ng hindi higit sa dalawang writable entry, ang `set_vec_len` ay unang pipuno ng unang segment bago ang ikalawang segment.

Pag-disassemble ng unang buffer, ang guard ang muna sa paghawak ng token; kapag nag-panic ang pangalawang pag-disassemble, ang guard ay nagbabawi ng unang buffer, walang leak at walang double-free.

### Local Ownership

Ang `LocalBuf` at `LocalBufMut` ay para sa isang core lamang, ang reference count ay nasa `Cell<u32>`, ang mga type ay hindi `Send` ni `Sync`.

May tatlong paraan ng pag-iimbak ang `LocalBuf`: ang payload na hindi hihigit sa `INLINE_CAP` (23 byte) ay inilalagay mismo sa loob ng value; ang statikong payload ay humihiram ng `&'static [u8]`; ang mas malalaking payload naman ay inilalagay sa shared block. May dalawang uri ng header ang shared block: sa karaniwang block, ang 16-byte na `RcShared` at ang payload ay nasa iisang allocation; ang hiwalay na header na `DetachedShared` naman ay hiwalay na ina-allocate at tumuturo sa isang raw block na eksaktong laki. Tanging ang `LocalBuf` lamang ang nag-iimplement ng `Clone`: ang inline payload ay kinokopya nang byte por byte, ang statikong payload ay ibinabahagi, at ang reference count ng shared block naman ay dinadagdagan ng isa.

Nag-iimplement ang `LocalBuf` ng `Deref<Target = [u8]>` at `AsRef<[u8]>`, habang ang `LocalBufMut` ay may karagdagang `DerefMut` at `AsMut<[u8]>`.

- `INLINE_CAP`: ang hangganan ng inline payload, na constant na 23.
- `new` / `from_static`: ang empty value ay walang allocation, ang static payload ay hindi kinokopya.
- `copy_from_slice`: kinokopya ang payload sa isang inline value o karaniwang shared block.
- `from_vec`: ang payload na hindi lumalampas sa `INLINE_CAP` ay kinokopya nang inline; ang mas malaking payload ay direktang tinatanggap ang heap allocation ng `Vec` nang walang kopya at walang re-allocation; ang empty vector ay tinitra na ordinaryong kopya at sinasadyang pinapalaya.
- `len` / `is_empty` / `as_slice`: visible bytes.
- `slice`: ang inline payload ay kinokopya sa bagong inline value; ang static at shared block ay zero-copy na shared, ang shared block ay una dagdagan ng isa bago ilipat ang pointer.
- `split_to` / `split_off`: hinahati ang visible bytes sa tinukoy na posisyon, ang shared block ay naidadagdag lamang ang reference at inililipat ang pointer, ang inline payload ay kinokopya in-situ.
- `try_into_mut`: nagtatagumpay lamang kapag ang payload ay karaniwang shared block o detached header block na may `ref_cnt == 1`; ang inline, static, may iba pang owner pa, at pooled block ay lahat ay naibabalik na ganito. Ang detached header block ay sabay na dinidiskonektahan ang header, naibubalik sa header-free na writable buffer sa orihinal na base address at capacity. Kung `len > 0`, mula sa `ptr` hanggang dulo ng block ay maaaring isulat; kung `len == 0`, directong in-dealloc ang prefix.

Ang `IoBuf::into_raw` ng `LocalBuf` ay una na-a-promote ang non-empty inline payload sa shared block, ang paglalabas ng token ay hindi nagpapatay sa address na ipinasa sa kernel; ang empty inline ay nagbabalik ng dangling address na may zero length. Ang token `LocalRaw` ay buo ang paghawak ng orihinal na value, ang `from_raw` ay diretso ang pagkuha.

Walang inline path ang `LocalBufMut`, at hindi nagpapatupad ng `Clone`: ang `with_cap`, kung `cap > 0`, directong naa-allocate ang isang raw block ng eksaktong `cap` byte na walang header, walang sinumaning header, kaya ang 4 KiB request ay eksaktong tumatama sa 4 KiB size class ng allocator; ang `cap == 0` ay hindi nag-a-allocate, katulad ng `new`. Ang exclusive destructor ay directong pinapalaya ang raw block.

- `new` / `with_cap` / `with_shared_cap`: pagbuo ng blang value, pag-alloc ng eksaktong `cap` byte na raw block, o isang beses na pag-alloc ng shared header at payload, upang direktang maipasa ng susunod na `freeze`.
- `len` / `cap` / `is_empty` / `remaining_mut`: visible length, capacity, pagtukoy kung walang laman, at remaining writable.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: pag-read at write ng visible bytes at pagsasa-adjust ng length, ang `set_len` ay `unsafe`.
- `clear`: nililihim ang lahat ng byte, at kapag ito ay ang tanging owner, ang prefix na naka-vacate sa ulo ng block ay ibinalik sa capacity; ang detached header block ay sabay na dinidiskonektahan ang header, naibubalik sa header-free na estado.
- `reserve`: kung sapat ang natitirang capacity, walang allocation; kapag tanging owner at sapat ang buong block, inililipat ang prefix pauwi sa ulo ng block at in-dealloc ang prefix; kung hindi, naa-allocate ang bagong raw block, ang capacity ay pinakamataas ng `len + additional`, `GROW_MIN` (64), at dalawang beses ng dating capacity, pagkatapos kinokopya ang prefix.
- `put_slice` / `put_u8`: una tiyakin ang espasyo bago mag-append.
- `split_to_frozen` / `freeze`: inifreeze ang unang `at` bytes o buong segment sa read-only `LocalBuf`, kasabay ng mutable value sa iisang block at hindi mag-overlap na range; ang header-free block ay pinagdaragdag ng detached header sa unang pag-share, ang `freeze`, kung ang payload ay hindi lumalampas sa `INLINE_CAP`, ginagawang inline copy at pinapalaya ang raw block.

Ang `LocalMutRaw` ang token na ipinasa sa kernel; ang `into_raw` ng `LocalBufMut` ay ibinibigay ang visible prefix, ang `into_raw_mut` ay ibinibigay ang buong capacity.

### Page size at alignment

`ALIGN_4K` (4096) ay minimum alignment lamang para sa direct I/O, hindi pareho sa kernel base page: ang base page ng Apple Silicon ay 16 KiB, ang ilang arm64 Linux ay 64 KiB. Ang mapping length ng `PageArena`, ang reclamation span ng `discard_range`, at ang `F_NOCACHE`/direct-write offsets ng backend ay dapat kalkulahin ayon sa base page.

- `page_byte`: ang base page ng kasalukuyang proseso, nare-resolve gamit ang `sysconf(_SC_PAGESIZE)` sa Unix; gamit ang `feature = "std"` ay ginagamit ang `OnceLock` para i-cache na lang isang beses, sa `no_std + alloc` builds ay tinatanong tuwing beses, hindi ginagamit ang `OnceLock`; ang Windows, Miri, at bare-metal ay bumabalik sa `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`, ang direct I/O at descriptor-level na uncached transfer ay nang nangangailangan ng parehong granularity.
- `page_round_up` / `page_round_down`: binubuo ang length pataas/pababa sa buong base page; sa up-rounding overflow ay nasa `usize::MAX`, kapag kailangan ng allocation ay tinutangkilik pa rin ng layout check.
- `PageArena`: ang `try_new` ay pataas ang capacity sa buong base page, ang `len` ay palaging integer multiple ng base page; ang `discard_range` ay pababa lamang sa buong base page, ang cross-page range ay hindi masasaktan ang buhay pa ring sub-page data.

### Page Block Pool

Ang `SizeClass` ay limang antas ng block size, ang `CLASS_CNT` ay 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: ang `block_size` ay 1, 2, 4, 16, at 64 KB, ayon sa pagkakasunod.
- `block_per_arena`: ang unang tatlong antas ay 64 block bawat page block region, `K16` ay 32 block, `K64` ay 16 block.
- `arena_byte_len`: block size ay binigyan ng bilang ng block, laging integer multiple ng 4KB.
- `for_size`: pinakamaliit na antas na kayang saklatin ang sukat na iyon, zero o higit sa 64 KB ay nagbabalik ng `None`.

Ang `PoolCfg` ay naglalarawan ng reclaim strategy, ang `new` ay default na hindi nagpapanatili ng page block region, pagkatapos ng dalawang sunod-sunod na idle tick bago mag-reclaim.

- `with_min_keep_arena` / `min_keep_arena`: minimum na bilang ng page block region na papanatiliin habang idle bawat antas.
- `with_idle_tick_min` / `idle_tick_min`: bilang ng sunod-sunod na idle tick bago ma-allow ang reclamation.

May limang tier ng page block arena ang `BufPool` sa loob ng iisang core, ang bawat page block arena ay direktang na-mmap mula sa kernel, ang status ng block ay ipinapadikit sa `u64` bitmap: ang availability bits ng unang 64 page block arena ay inline sa bucket, ang higit pa ay nasa supplementary bitmap. Ang allocation at deallocation ay inline hot paths; sa pag-deallocate, ang availability bits ay isinusulat lamang kapag ang page block arena ay nagpalit mula full sa may libre na block, sa iba pang kaso ay hindi tinutulak ang bitmap. Ang estado ng bucket ay nasa `UnsafeCell`, bawat operasyon ay isang exclusive borrow lamang sa loob ng iisang tawag at agad na natatapos, walang borrow conflict at walang runtime check ng `RefCell`; ang `handle_cnt` ay nasa unang field ng struct, kasabay ng `Rc` count at unang bucket na hot field, nakabahagi sa unang cache line, ang deallocation path ay unang binabasa ito bago patungkol kung tatawagin ang free state.

- `new` / `with_cfg` / `cfg`: paglikha ng pool at pagbasa o pagtakda ng strategy.
- `alloc` / `alloc_for`: pag-lease ng block sa tinukoy na antas o sa pinakamaliit na antas na kayang saklatin ang sukat, ang pangalawa ay nagbabalik ng `None` para sa zero at over-size.
- `trim_idle_rss`: Tumatanggap ng monotonic na reading sa nanosecond, tinatantiya ang high-water mark gamit ang integer exponential weighted moving average, inaabangan ang mapping ng mga idle na page block o direktang tinatapon ang mga resident page, at kasabay nito ay pinapalaya ang na-cache na frozen header; ibinabalik nito ang bilang ng mga narecover na resource.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: isang level o lahat ng active blocks, mga mapped page arena, at bilang ng mapped bytes.
- Ang pag-clone ay nagdadaagdag lamang ng handle count; kapag na-release ang huling handle, ang kompletong idle na page block region ay agad na ii-unmap, ang busy na page block region ay nagre-release kapag ibinalik ang huling block.
- `PoolInner` inilarawan ang `ReclaimHook`; ang `on_reclaim` ng `BufPool` ay nakadiretso sa `trim_idle_rss`; ang pamantayan ng `has_reclaim` ay pagsasara sa steady-state na sobra ng `trim_idle_rss`; ang mga rehiyon ng pahingahanang bloke na pinanatili sa steady-state at kung saan ang mga resident na pahina ay tinanggal ay hindi binibilang na naiaabot; ang idle loop ay maaaring matulog nang mahaba.
- `reclaim_weak`: binubuo ang `Weak<dyn ReclaimHook>` na nakabind sa shared pool state. Ang hook ay nabubuhay kasama ang page block region, kaya't kapag nag-register ang driver ng reclaim hook, hindi na kailangan ng karagdagang `Rc<BufPool>` na umiiral lamang para sa `Weak`.

Ang `PooledBuf` ay na-lease na writable block, ang pag-destructor, pag-freeze, o pag-release ng token ay ibinabalik ang block sa page block region.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: visible length, block size, antas, at pagsasa-adjust ng length.
- `as_slice` / `as_mut_slice` / `set_len`: visible bytes at `unsafe` na pagsasa-adjust ng length.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: Nagbibigay ng uninit view ng buong block at ng address ng unang byte, na hindi apektado ng pagputol ng `len`; kahit na zero ang `len`, maa-address ng tumatawag na may headroom/tailroom ang anumang offset nang hindi kailangang mag-cache ng base address. `unsafe` ang `as_uninit_mut`, kaya dapat tiyakin ng tumatawag na nananatiling initialized ang nakikitang prefix.
- `open_mut`: Ayon sa pangangailangan, pinapalawak ang nakikiting haba hanggang sa `offset + need` at binabalik ang isang writable slice; iniwasan ang paulit-ulit na pagpapa-zero ng mga bloke na ganap na ini-initialize sa antas ng bloke; lamang kung dati na sa pamamagitan ng hindi pa ini-initialize na view ay naaksahan ang semantika ng buong bloke, ay ayon sa pangangailangan papadadala ang hindi pa isinulat na sakling dulo ng zero.
- `freeze`: I-fi-freeze ang mga nakikitang byte bilang `LocalBuf`, at papalitan ang header ng block header na may custom release callback; kukunin ang header mula sa cache ng pool, at kapag nag-destruct ang huling view, ibabalik at i-cache ang header, at walang allocation sa steady-state freezing at release. Kahit na mapalaya na ang lahat ng pool handle, maibabalik pa rin ang block sa tamang page block; ang null value ay direktang ibinabalik.
- Nagl-limplement ng `IoBuf`, `IoBufMut`, at `SetLen`; ang token `PooledRaw` ay humahawak ng buong block.

### Mga Combinator

Ang `ReadRentExt`, `WriteRentExt`, `ReadAtRentExt`, at `WriteAtRentExt` ay awtomatikong na-implement para sa lahat ng corresponding streams, bumabalik ng native `impl Future`, walang boxing.

- `read_exact`: pinupuno ang `0..buf_cap()`; sa unang pass, direktang ipinaghatid ang buffer sa stream nang walang `Slice` wrapper, naibabalik kapag puno na, kung partial read o `Interrupted` lamang ang pumasok sa continuation loop; ang zero capacity ay direktang tagumpay, ang lampas sa `u32::MAX` ay tinanggihan bago ipaghatid; ang source na nagtapos nang maaga ay may `UnexpectedEof`, ang stream na lumiliit ang buffer ay may `InvalidData`.
- `write_all`: isinusulat ang buong initialized prefix; sa unang pass, direktang ipinaghatid ang buffer, naibabalik kapag ganap na ang pagsulat; kung ang receiver ay isang byte man ay hindi tanggapin, may `WriteZero`.
- `write_vec_all`: sinusulat ang buong vector ayon sa `total_len`, pagkatapos ng partial write ang internal cursor ay nagtatago ng tinanggap na bytes, ang susunod na round ay nagpapatuloy sa tamang posisyon; nababalik ang `(result, tinanggap na bytes, orihinal na vector)`, sa pagkabigo ay binibigyan din ang sinulat na prefix, ang caller ay nakaka-decide kung maaaring i-replay ang buong segment.
- `write_pair_all`: sa pamamagitan ng `IoPair`, isang beses na ipinasok ang dalawang buffer; kung hindi tinanggap ng transport layer ang anumang byte at tinanggihan ang scatter-gather na pagsulat gamit ang `Unsupported`, awtomatikong bumabalik sa dalawang sequential na `write_all` at ibinalik ang dalawang buffer sa orihinal na anyo.
- `read_exact_at`: gamit ang `&self`, continuous positioned read mula sa `off`, ang offset ay lumilikas habang yumakap; pag-overflow ng `u64` sa pagbuo ng offset ay `BufError::OffsetOverflow`.
- `write_all_at`: gamit ang `&self`, na-locate at na-write ang buong initialized prefix, na pumapayagan ng concurrent writing sa mga hindi nagkakaiba-iba na seksyon sa parehong handle.

Sa pagkabigo ng bawat method, ang buffer ay kasama ang error na ibinabalik.

### Managed Copy

Ang `copy_managed` at `copy_managed_pooled` ay kumokopya ng bawat na-lease na window ng managed reader papunta sa write end, ang window ay una kinukuha sa staging, tapos na-`consume` upang ma-retire, bago pa sa pagsusulat, kaya hindi ginagamit ng pagsulat ang ring buffer ng reader.

- Parehong loop ang ginagamit ng dalawa: re-acquire lamang kapag hindi sapat ang staging capacity para sa kasalukuyang window, kung hindi ay ginagamit; ang window ay unang raw-copy sa staging at `set_len`, pagkatapos ay `consume` na i-retire.
- `copy_managed`: sa unang round ay ina-allocate ang fixed 64 KB headless `LocalBufMut` staging.
- `copy_managed_pooled`: sa unang cycle, hihayagan ang pinakamaliit na block mula sa pool na kayang saklatin ang window size, kapag lumalaki ang window ay hanggang `K64` ang pinaka-angat, kung lumampas sa lahat ng antas ay `InvalidInput`; ang staging block ay galing sa pool, sa pagkabigo o pagkansel ay diretso ibinabalik.
- Parehong bumabalik ang kabuuang bilang ng tinanggap na bytes ng write end, pag-overflow ng `u64` sa count ay `InvalidData`.

Ang pagkakaiba ng dalawa ay nasa source ng staging lamang: ang una ay gumagawa ng sariling heap block, ang pangalawa ay gumagamit ng pool block.

### Features at compile gating

Default na naka-enable ang `std`; pag isara, inii-compile gamit ang `#![no_std]` + `alloc`, maaaring gamitin sa `aarch64-unknown-none`, `x86_64-unknown-none` at iba pang bare-metal target.

- `default = ["std"]`: pananatili ng host behavior na walang pagbabago.
- `std`: Nagdaragdag lamang ng conversion para sa `std::io::Error`, at nagpapasa ng `hio_trait/std` at `thiserror/std`.
- Ang Unix `libc` dependency ay nagsara ng default features, kaya't maaaring gamitin ang `--no-default-features` na `#![no_std]` builds.

Walang `std`, ang `BufError` ay maaari pang i-convert sa `hio_trait::IoError`, naka-gate lamang ang `std::io::Error` conversion. Sa bare-metal target, ang page block allocation ay tumatagos sa global allocator na `alloc_zeroed`, ang release ay tumatagos sa `dealloc`, ang `discard_chunk` ay nagsasabing `false`.

### Mga Error

May tatlong variant ang `BufError`: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` at `OffsetOverflow { off, delta }`. Kapag naka-enable ang `std`, ang conversion sa `io::Error` ay nanghihiwalay sa `InvalidInput`; sa anumang feature combination, maaaring i-convert sa `hio_trait::IoError`.

## Mga Detalye ng Pagsusuri ng Performance

${ ./bench/detail.md }
