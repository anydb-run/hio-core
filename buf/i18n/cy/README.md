# hio_buf

Haen bufor sylfaenol rhedeg hio; yn darparu storio alinedig, golygion cywasgiedig, berchenwyr lleol an-atomig, pŵl bloci tudalennau alinedig, a chyfunyddion darllen/ysgrifennu heb blwca, ar gyfer cylch digwyddiadau un craidd.

Galwadau darllen/ysgrifennu mewn arddull gorffeni: tra bod y craidd yn dal y bfr, ni all cofod defnyddiwr adael pwyntyb unigryw; ar ôl dychwelyd, rhaid dychwelyd y bfr yn gyfan. Mae `hio_buf` yn sefydlu'r terfydd hyn fel mathau: mae cyfeiriadau'n sefydlog o fewn yr oesfa, mae berchnidiaeth yn cael ei goroesi'n gyfan yna ei ailadeiladu, a ni all na methiant na chanslo gollyngu dosbarthiadau.

## Gwerthusiad Perfformiad

${ ./bench.md }

## Nodweddau craidd

- Dim enwad sydd yn aros wrth drosglwyddo: mae'r tocyn yn dal perchedigaeth y bloc cyfan, heb gyfeiriant digyfarwedd tra bod y craidd yn defnyddio.
- Cyfeiriad sefydlog: mae llwyth mewnol yn cael ei gynnal i bloc rhannol cyn ei gyflwyno i'r craidd, ac nid yw symud y tocyn yn gorfod y pwyntyddau i farw.
- Golygiadau cryno: mae gwrthdrawodiadau yn cael eu cadw mewn `u32`, felly nid oes oruchymri ar gyfer hollti pellach.
- Cyfrif heb atomeg: ar un craidd, defnyddir cyfanrif cyffredin i gadw nifer y berchnidion, gan arbed ymgorfennu atomig.
- Perchenydd newidiol cywasgiedig: mae `LocalBufMut` yn defnyddio `Backing` tagu i wasgu "dosbarthiad nua" a "pen cyffredin" i fuan 32 o byth; nid oes angen meysr cyfeiriad sylfaen ar wahân ar ailgadu'r ffin blaen bellach.
- Rhewi dosbarthiad sengl: mae `LocalBufMut::with_shared_cap` yn dosbarthu pen a llwyth yn uniongyrchol; yna mae `freeze` yn goroesi'r pen presenol yn unig, gan arbed yr ail ddosbarthiad.
- Ystadegau bloci gweithredol: mae `BufPool::total_live_block_cnt` yn crynhoi nifer y bloci mewn defnydd ar draws pump dosbarth maint.
- Pwllio sero-copïo: mae rhewi dim ond yn trosglwyddo perchnogaeth; mae'r bloc yn cael ei adfer pan fydd y golwg olaf yn cael ei ryddhau, mae'r pen yn cael ei gachu a'i aildefnyddio o fewn y pwll, ac nid oes neilltuo mewn rhewi sefydlog.
- Darnau pwllio cydlyn: mae `PooledBuf` a `ManagedBuf` yn sefydlog ar 24 bait; mae'r hyd, y lefel a'r nodiwr slot wedi'u gwasgu i un `u32`.
- Aildalod yn wag: yn seiliedig ar y lefel uchaf gweithredol, penderfynir a dadfaro mapio neu adael tudalennau presen ar y lle.
- Maint tudalen unedig: mae `page_byte` yn darllen tudalen sylfaenol y broses; mae `io_align` yn cymryd y mwyaf o'r tudalen sylfaenol a `ALIGN_4K`; mae `page_round_up` / `page_round_down` ar gyfer mapio bloci tudalennau a spaniau dychwelyd; ni chynhwysir tudalennau 16 KiB Apple Silicon fel 4 KiB.
- Dim collwng byffer ar wall: mae'r cymhyrwr yn dychwelyd y gwall a'r byffer at ei gilydd.
- Rhagosodiad `no_std` + `alloc`: cynhyddir targedau heb OS; mae `std` yn ychwanegu trawsnewidiadau gwall y llyfrgell safonol yn unig.

## Trefn ffeiliau

- `src/lib.rs`: allanfa modwlau, pob math cyhoeddus yn cael ei fewnosod o gwreiddyn y crate.
- `src/error.rs`: `BufError` a throsi i `io::Error`.
- `src/sys.rs`: galwadau system preifat a chysgynnulliad maint tudalen, awgrymiadau tudalennau mawr, mapio a rhyddhau bloci tudalennau, gwaredu tudalennau presenol.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` a `AlignedBuf`.
- `src/slice.rs`: `Slice` a phrofiadau ehangu hollti ar y ddwy ochr darllen/ysgrifennu, `IoBufExt` a `IoBufMutExt`.
- `src/local/`：`LocalBuf`, `LocalBufMut` a'r tokenau `LocalRaw`, `LocalMutRaw`.
- `src/pool/`：`BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` a `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` a `ManagedBuf`, ar gyfer ailddefnydd bufor derbyn rhwystredig gan gefndiroedd rhwydwaith; mae `new` yn datrys `buf_len` i dosbarth maint ar adeiladu ac yn ei chysgynnulltu; mae `acquire` yn bori bloc ar y dosbarth hwnnw'n uniongyrchol, ac yn adrodd anghydnawsedd pan fo'n basio'r dosbarth mwyaf.
- `src/comb.rs`: pedwar profiad cymhyrwr, a `copy_managed` a `copy_managed_pooled`.
- `examples/buf_basic.rs`: dangoswedd lawn weithredol.

## Defnydd a rhyngwyneb

```rust
//! Gwarchraidd craidd `hio_buf`: storio alinedig a golygion cywasgiedig, berchenwyr lleol an-atomig,
//! pŵl bloci tudalennau alinedig, a chyfunyddion llifo amgyrchol,
//! pob un wedi'i gyfarwyo gan gyflawniwr un ffeil syml ar ddefnyddiad segmentol.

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

/// Cyfarwyo `fut` i orffen ar y gwrthrych cyfredol.
///
/// Mae pob defnyddiad segmentol isod yn gorffeni heb aros am wawr; mae un cylch bws yn ddigonol.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Ffynhonnell segmentau: mae darllen unig yn goroesi hyd at `frag` o byth.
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
    // DIOSGELWCH: mae'r copi isod yn cychwynnu'n union `0..take`, ac mae `set_len` yn cyhoeddi'r un ystod.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // DIOGELWCH: o `pos` y tu mewn i'r rhwydd, mae `take` o byth yn darllenadwy,
    // mae'r bfffer targed yn dal `buf_cap()` o byth yn ysgrifennadwy.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // DIOGELWCH: mae'r copi uchod wedi deilwra'r `take` cyntaf o byth yn union.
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

/// Trefn segmentau: mae ysgrifennu unig yn derbyn hyd at `frag` o byth.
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
      // DIOGELWCH: ar ôl hollta, mae pob bfffer ei hun mewnol yn cyfateb i ffrwyth dilys,
      // mae `take` eto yn disgyn o fewn y cyfnod darllenadwy hwnnw.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // DIOGELWCH: mae `raw` yn unig aelod heb ei ailgyfeirio yn y galwad hon.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Ffynhonnell rhwystredig: mae `fill_buf` yn bori ffenestr o hyd at `frag` o byth.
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
  // Storio alinedig a golygion cywasgiedig. Mae `slice_mut` yn agor ffenestr ysgrifennadwy,
  // mae `read_exact` yn ei lenwi, mae `into_inner` yn dychwelyd y berchen, yna mae `slice`
  // yn darllen yr arwyneb deilwredig, heb ail ddosbarthiad.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Mae dau bfffer ei hun mewnol yn cael eu cyfuno i fector gwasgariad unig, ar gyfer galwad unigol.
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

  // Berchen lleol. Mae'r arwyneb rhewedig a'r hyd yn ol rhewedig yn rhannu'r un dosbarthiad,
  // nid yw sleis yn creu copi; mae'r bloc yn cael ei adal yn y digwydd iddod yn berchen unigol.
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

  // Pŵl bloci tudalennau. Cod y bloc lleiaf addas, lenwi drwy darllen segmentol a rhewi heb gopi;
  // pan fo'r golygfa rhewedig yn cael ei dinistrio, mae'r bloc yn cael ei dychwelyd; bydd y gylch bloci tudalennau gwag yn cael ei ddatfamio ar y tritiad nesaf.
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

  // Cyfunydd amgyrchol. Mae `read_exact` yn llenwi'r ffynhonnell segmentol, mae `write_all` yn gwacth y trefn segmentol,
  // mae `copy_managed_pooled` yn caniatáu i ffenestr y darllenydd rhwystredig llifo drwy'r un bloc pŵli.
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

Gweler [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) am ddangosiad cyflawn a ellir ei redeg.

## Rhyngwyneb

### Storio cysonnedig

Mae dechrau `AlignedBuf` yn cysonnedig i `ALIGN_4K` (4096 beit), mae'r strwythur yn cymryd 24 beit, ac mae ar gael ar gyfer darllen/ysgrifennu uniongyrchol; mae'n dal y bloc cyfan ar ei ben ei hun, gall symud rhwng hwyliên, ond nid yn rhannu beiciau gyswifr.

- `try_with_cap` / `with_cap`: oruchymri `cap` beit, mae hyd gweladwy yn sero; pan na all y drefn ei gynrychioli, mae'r cyntaf yn dychwelyd `BufError::CapOverflow` ac mae'r ail yn panig yn uniongyrchol.
- `with_zeroed`: oruchymri `cap` beit a'u huno i sero, mae hyd gweladwy yn hafal i'r gylchedigaeth.
- `from_slice`: oruchymri a chopi `src`, mae hyd gweladwy yn hafal i hyd y gloyw.
- `cap` / `len` / `is_empty`: gylchedigaeth, hyd gweladwy a prawf wag.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: cyfeiriad y bet gyntaf a'r flaen-ffrwyth gweladwy.
- `clear` / `truncate` / `set_len`: cuddio pob bait, torri i lawr, addasu'r hyd a welir; mae `set_len` yn `unsafe`, ac rhaid i'r galwr sicrhau nad yw'r hyd newydd yn fwy na'r capasiti.

Mae gwerthoedd wag yn defnyddio pwyntydd digyfarwedd gyda chyfeiriad `ALIGN_4K`, mae gloyw hyd-sero yn dal yn gyfreithlon; mae `Deref`, `AsRef` a `AsMut` i gyd yn pwyntio at y flaen-ffrwyth gweladwy. Mae tocyn `IoBuf` yn gyfeiriad, gylchedigaeth ac hyd, mae `IoBufMut` hefyd yn rhoi'r gylchedigaeth lawn i'r craidd.

### Golygiadau cryno

Mae `Slice<B>` yn cadw `start..end` ar y bfffer gwaelodol; mae dau osgiliad wedi'u wasgu i `u32`; mae `Slice<Vec<u8>>` yn union 32 o byth ar dargedi 64-bit a 20 o byth ar dargedi 32-bit; nid yw ail sleicio yn dosbarthu.

- `Slice::new` / `new_mut`: gwerthfawrogi yn ôl y flaen-ffrwyth wedi'i huno a gylchedigaeth gyswifr; gwrthdrawod sy'n eithio yn dychwelyd `BufError::SliceOutOfBound`, ac os nad yw'r gwrthdrawod terfynol yn ffitio mewn `u32` mae'n dychwelyd `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: dachos neu fentho perchedigaeth, mae'r ddau olaf yn gadael y golygiant.
- `start` / `end` / `range`: gwrthdrawodiadau absoliwt y golygiant yn y byffer sylfaenol.
- `flatten`: cyfuno ddwy haen o golygfa i un haen; mae osgiliadau'n perthyn i'r bfffer allanolaf.
- `IoBufExt::try_slice` / `slice`: creu golygiant ar gyfer pob byffer darllen yn unig, mae `slice` yn panig os yw'n eithrio.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: creu golygiant gyswifr ar gyfer pob byffer gyswifr.

Mae `Slice` yn gweithredu `IoBuf`, `IoBufMut` a `SetLen`: wrth ddad-drefnu, mae'r cyfeiriad sylfaenol yn cael ei symud ymlaen at y dechrau gweladwy, mae'r tocyn yn dal y bloc cyfan, ac wrth ailgympellu mae'r un golygiant yn cael ei ailgympellu yn ôl y tocyn.

### Fector dau ran

Mae `IoPair<A, B>` yn bar o ddwy byffer, mae'r meiddo'n gyhoeddus, ac mae'n bosil cyflwyno dau ran mewn un galwad.

- `new` / `into_inner`: gwrthoddi a dachos y ddau berchen.
- `IoVecBuf`: mae `vec_len` bob amser yn 2, mae `total_len` yn swm y ddau hyd wedi eu huno, mae `into_raw_vec` yn ysgrifennu at amlaf dau eitem tabl.
- `IoVecBufMut`: mae `total_cap` yn swm y ddau gylchedigaeth, mae `into_raw_mut_vec` yn ysgrifennu at amlaf dau eitem gyswifr, mae `set_vec_len` yn llawnhau'r ran gyntaf yn gyntaf yna yn oruchymri'r ail ran.

Ar ôl dad-drefnu'r byffer cyntaf, mae'r gwarchodwr yn dal y tocyn; pan fo'r ail ddad-drefnu yn panig, mae'r gwarchodwr yn adfer y cyntaf, heb golli na rhyddhau dwbl.

### Berchnidion lleol

Mae `LocalBuf` a `LocalBufMut` yn perthyn i un craidd yn unig, mae cyfrif cyfeirio mewn `Cell<u32>`, a'r math wedi'i farcio fel naill ai `Send` na `Sync`.

Mae tair dull storio ar `LocalBuf`: rhoddir llwytho sydd yn llai na `INLINE_CAP` (23 byth) yn y gwerth; mae llwyth statig yn bwypo `&'static [u8]`; a rhoddir llwytho mwy mewn bloc rhannol. Mae dwy ben ar blociau rhannol: mae bloc arferol yn rhoi 16 byth o `RcShared` a'r llwyth yn yr un atynnu; mae pen gwahanedig `DetachedShared` yn cael ei atynnu'n unig, yn pwyntio at ardal craidd o faint manwl gywir. Dim ond `LocalBuf` sy'n gweithredu `Clone`: mae llwyth mewnol yn cael ei gopïo fesul byth, mae llwyth statig yn cael ei rannu, ac mae cyfrifnydd y bloc rhannol yn cael ei gynyddu un.

Mae `LocalBuf` yn gweithredu `Deref<Target = [u8]>` a `AsRef<[u8]>`, a `LocalBufMut` yn ychwanegu `DerefMut` a `AsMut<[u8]>` hefyd.

- `INLINE_CAP`: terfyn uchaf llwyth mewnol, cysonyn 23.
- `new` / `from_static`: dim oruchymri ar gyfer gwerthoedd wag, dim copïo ar gyfer llwyth statig.
- Mae `copy_from_slice` yn copïo'r llwyth i werth mewnlin neu floc a rennir cyffredin.
- Ar gyfer llwyth nad yw'n fwy na `INLINE_CAP`, mae `from_vec` yn ei gopïo i mewn i'r gwerth; mae llwyth mwy yn cymryd meddiant o dyraniad pentwr y `Vec` yn uniongyrchol, heb ei gopïo na'i ailddyramu; caiff fector gwag ei drin trwy gopïo cyffredin a'i ryddhau.
- `len` / `is_empty` / `as_slice`: beiciau gweladwy.
- `slice`: copi llwyth mewnol i werth mewnol newydd; llwyth statig a bloc rhannol wedi'u rhannu heb gopi, mae bloc rhannol yn cynyddu yn gyntaf yna yn symud y pwyntydd.
- `split_to` / `split_off`: rhannu'r beiciau gweladwy yn ddau ym meid y penodiad, mae bloc rhannol yn cynyddu cyfeiriad ac yn symud y pwyntydd, mae llwyth mewnol yn cael ei gopi ar y lle.
- Mae `try_into_mut` yn llwyddo dim ond pan fo'r llwyth yn floc a rennir cyffredin neu'n floc â phennawd ar wahân a `ref_cnt == 1`; dychwelir llwythi mewnlin a statig, llwythi sydd â pherchnogion eraill o hyd, a blociau wedi'u pyolio yn ddinewid. Mae bloc â phennawd ar wahân hefyd yn datgysylltu o'i bennawd, gan ei adfer yn byffer ysgrifenadwy heb bennawd yn ôl y cyfeiriad sylfaen a'r capasiti gwreiddiol. Pan fydd yn llwyddo a `len > 0`, mae popeth o `ptr` hyd at ddiwedd y bloc yn ysgrifenadwy; pan fo `len == 0`, caiff y rhagddodiad ei adennill yn syth.

Mae `IoBuf::into_raw` ar `LocalBuf` yn codi llwyth mewnol nid-waith i bloc cyffredin yn gyntaf, ni fydd symud y tocyn yn didymu'r cyfeiriad a roddwyd i'r craidd; mae mewnol gwag yn dychwelyd cyfeiriad dŵl o hyd sero. Mae'r tocyn `LocalRaw` yn dal y gwerth gwreiddiol yn llawn, ac mae `from_raw` yn ei ailgymeru'n uniongyrchol.

Nid oes gan `LocalBufMut` lwybr mewnlin, ac nid yw'n gweithredu `Clone` chwaith: pan fo `cap > 0`, mae `with_cap` yn dyrannu bloc amrwd heb bennawd o union `cap` beint yn uniongyrchol, heb ychwanegu unrhyw bennawd, felly mae cais 4 KiB yn taro dosbarth maint 4 KiB y dyrannydd yn union; pan fo `cap == 0`, nid yw'n dyrannu, yr un fath â `new`. Pan fydd meddiant unigryw arno, mae'r distrywidydd yn rhyddhau'r bloc amrwd yn uniongyrchol.

- `new` / `with_cap` / `with_shared_cap`: creu gwerth gwag, symleiddio bloc craidd o `cap` byth yn union, neu symleiddio pen cyffredin a llwyth mewn un cam, i ganiatáu i `freeze` dilynol eu trosglwyddo'n uniongyrchol.
- `len` / `cap` / `is_empty` / `remaining_mut`: hyd gweladwy, cynhwys, prawf wag a gwedd gyswifr.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: darllen/ysgrifennu beiciau gweladwy a addasu hyd, mae `set_len` yn `unsafe`.
- Mae `clear` yn cuddio'r holl feintiau, a phan mai dyma'r unig berchennog, mae'n cyfrif y rhagddodiad a ryddhawyd ar ddechrau'r bloc yn ôl i mewn i'r capasiti; mae bloc â phennawd ar wahân hefyd yn datgysylltu o'r penawd ar yr un pryd, ac yn dychwelyd i gyflwr heb bennawd.
- Nid yw `reserve` yn dyrannu os oes digon o gapasiti yn weddill; os mai dyma'r unig berchennog a bod y bloc cyfan yn ddigon mawr, mae'n symud y rhagddodiad yn ôl i ddechrau'r bloc ac yn ei adennill; fel arall, mae'n dyrannu bloc amrwd newydd, gyda chapasiti yn hafal i'r mwyaf o `len + additional`, `GROW_MIN` (64) a dwywaith yr hen gapasiti, ac yna'n copïo'r rhagddodiad.
- `put_slice` / `put_u8`: sicrhau gofod yn gyntaf yna ychwanegu.
- Mae `split_to_frozen` / `freeze` yn rhewi'r `at` beint cyntaf neu'r segment cyfan yn `LocalBuf` darllen yn unig, sy'n rhannu'r un bloc â'r gwerth newidiadwy heb orgyffwrdd rhwng eu hystodau; pan rannir bloc heb bennawd am y tro cyntaf, ychwanegir penawd ar wahân, ac ar gyfer llwyth nad yw'n fwy na `INLINE_CAP`, mae `freeze` yn ei gopïo i mewn i'r gwerth yn lle hynny ac yn rhyddhau'r bloc amrwd.

Mae `LocalMutRaw` yn y tocyn a roddir i'r craidd; mae `into_raw` ar `LocalBufMut` yn gyflwyno ei flaen-ffrwyth gweladwy, mae `into_raw_mut` yn gyflwyno'r cynhwys cyfan.

### Maint tudalennau a halining

Mae `ALIGN_4K` (4096) yn alining leiaf I/O uniongyrchol dim ond, nid yw'n union yr un maint â thudalen sylfaenol y craidd: mae tudalen sylfaenol Apple Silicon yn 16 KiB, a phob un o arweini arm64 Linux yn 64 KiB. Mae hyd mapio `PageArena`, span dychwelyd `discard_range`, ac osgiliad `F_NOCACHE`/ysgrifennu uniongyrchol y cefndir i gyd yn cael eu cyfrifo yn ôl y tudalen sylfaenol.

- `page_byte`: tudalen sylfaenol y broses gyfredol; ar Unix, wedi'i ddatrys gan `sysconf(_SC_PAGESIZE)`; gyda `feature = "std"`, mae `OnceLock` yn cysylltu unwaith yn unig; ar adeiladu `no_std + alloc`, mae pob ymchwilio'n cael ei gyfrifo ar wahân, heb ddefnyddio `OnceLock`; mae Windows, Miri a metel nua'n dychwelyd `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`, mae I/O uniongyrchol a thransfers heb gysylltiad ar lefel disgrifiwr yn defnyddio'r grained hwnnw'n unedig.
- `page_round_up` / `page_round_down`: cyfrifo hyd i fyny/i lawr i tudalen sylfaenol gyfan; pan fo gorgwylio ar gyfrifo'n uchel, mae'n symud i `usize::MAX`; os oes angen dosbarthiad, mae'r arholiad layout yn gwrthod eto.
- `PageArena`: mae `try_new` yn cyfrifo'r cynhwysiant i fyny i tudalen sylfaenol gyfan; mae `len` bob amser yn luosrif o'r tudalen sylfaenol; mae `discard_range` yn gwanedu i mewn i tudalen sylfaenol gyfan dim ond; nid yw spaniau sy'n croesdroi tudalennau yn gwaredu data dan-gyfnod presenol yn ddarostyngedig.

### Pŵl bloci tudalen

Mae `SizeClass` yn bum dosbarth o faint bloc, mae `CLASS_CNT` yn 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: mae `block_size` yn 1, 2, 4, 16 a 64 KB yn eu holl gyfan.
- `block_per_arena`: mae'r tair dosbarth cyntaf yn cael 64 bloc fesul bloc tudalen, mae `K16` yn 32 bloc, mae `K64` yn 16 bloc.
- `arena_byte_len`: maint bloc wedi'i luosogi â nifer bloci, bob amser luosrif o 4KB.
- `for_size`: y dosbarth lleiaf sy'n gallu cynnwys y maint hwnnw, sero neu hebed 64 KB yn dychwelyd `None`.

Mae `PoolCfg` yn disgrifio strategaeth aildalod, nid yw `new` yn cadw bloci tudalen yn ddiofyn, dim ond ar ôl dau ddiwn wrthi yn olynol mae'n aildalod.

- `with_min_keep_arena` / `min_keep_arena`: y nifer lleiaf o floci tudalen i'w cadw pan fo'n wrthi fesul dosbarth.
- `with_idle_tick_min` / `idle_tick_min`: faint o ddiwni wrthi yn olynol cyn caniatáu aildalod.

Mae `BufPool` yn cadw pum dosbarth o ardaloedd blociau tudalen ar un craidd, ac mae pob ardal blociau tudalen yn cael ei mapio'n uniongyrchol o'r cernel; caiff cyflwr y blociau ei bacio'n bitmap `u64`: mae bitiau argaeledd y 64 ardal blociau tudalen gyntaf wedi'u mewnlinellu yn y bwced, ac mae'r rhai pellach yn mynd mewn bitmap atodol. Mae dyrannu a dychwelyd yn llwybrau poeth wedi'u mewnlinellu; wrth ddychwelyd, dim ond pan fydd ardal blociau tudalen yn newid o fod yn hollol lawn i gael blociau rhydd y caiff y did argaeledd ei ysgrifennu, ac ni chaiff y bitmap ei gyffwrdd mewn unrhyw achos arall. Caiff cyflwr y bwced ei roi mewn `UnsafeCell`, ac mae pob gweithrediad yn cymryd benthyg unigol unwaith yn unig o fewn yr un galwad ac yn ei ddod i ben ar unwaith, heb achosi gwrthdaro benthyg na thalu cost gwiriadau amser-rhedeg `RefCell`; mae `handle_cnt` wedi'i leoli fel maes cyntaf y strwythur, gan rannu'r llinell storfa gyntaf â chyfrif `Rc` a meysydd poeth y bwced cyntaf, ac mae'r llwybr dychwelyd yn ei ddarllen yn gyntaf cyn penderfynu a yw'n cyffwrdd â chyflwr rhydd.

- `new` / `with_cfg` / `cfg`: creu'r pŵl a darllen neu osod y strategaeth.
- `alloc` / `alloc_for`: benthyci bloc o drosbarth penodol neu'r maint lleiaf sy'n cynnwys, mae'r olaf yn dychwelyd `None` am sero a maint gormawr.
- `trim_idle_rss`: mae'n derbyn darlleniad nanoddeiliad monotonig, ac yn amcangyfrif y lefel uchel gyda chymedr symudol wedi'i bwysoli'n esbonyddol yn seiliedig ar rif cyfan; mae'n datgysylltu rhanbarthau blociau tudalennau aros neu'n taflu tudalennau presennol ar y safle, gan ryddhau penau rhewi wedi'u cachu ar yr un pryd, ac yn dychwelyd nifer yr adferiadau.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: blociau gweithredol ar un lefel neu'n gyfan, meithrin arena tudalennau wedi'u mapio a nifer y bythod wedi'u mapio.
- Mae clone yn cynyddu cyfrif llawlen yn unig; wrth i'r llawlen olaf gael ei rhyddhau, mae bloci tudalen yn llawn wrthi yn cael eu dadfarwo ar unwaith, mae bloci tudalen digyll yn rhyddhau eu hunain wrth i'r bloc olaf gael ei dychwelyd.
- Mae `PoolInner` yn cyflawni `ReclaimHook`, mae `on_reclaim` ar `BufPool` yn anfon at `trim_idle_rss`; mae'r terfyn ar gyfer `has_reclaim` yn gyson â swm gweddill cyson `trim_idle_rss`, mae cadw cyson ac ardaloedd blociau tudalen sydd wedi gwrthu tudalennau presennol yn anghyffredin at adfer, gall yr olwyn wag gysgu am gyfnod hir.
- `reclaim_weak`: yn dychwelyd `Weak<dyn ReclaimHook>` sydd wedi'i gysylltu i sefyllfa pŵl cyffredin. Mae'r hwc yn parhau â'r ardal bloci tudalennau; pan fo cyfarwyddo hwc dychwelyd, nid oes angen cadw `Rc<BufPool>` sy'n bodoli ar gyfer `Weak` dim ond.

Mae `PooledBuf` yn bloc gyswifr a benychydig; mae diddarnu, rhewi neu ryddhau tocyn i gyd yn dychwelyd y bloc i'r bloc tudalen.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: hyd gweladwy, maint bloc, dosbarth a addasu hyd.
- `as_slice` / `as_mut_slice` / `set_len`: beiciau gweladwy a addasu hyd `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: golwg anghychwynnol ar y bloc cyfan a chyfeiriad y bait cyntaf, heb eu torri gan `len`; gall galwyr sy'n cadw headroom/tailroom fynd yn syth at unrhyw oset pan fo `len` yn sero, heb orfod storio'r cyfeiriad sylfaenol eu hunain. Mae `as_uninit_mut` yn ddull `unsafe`, ac rhaid i'r galwr sicrhau bod y rhagddodiad a welir wedi'i gychwynnu.
- `open_mut`：Ehangu'r hyd gweladwy hyd at `offset + need` ar hawl ac ad-dychanu gellyn newidiadwy, gan anwybyddu ail-zerio blociau sydd eisoes wedi'u deffro'n gyflawn; dim ond pan fydd cyd-ynhynas y bloc cyfan wedi'i dinistrio drwy ysgrifennu trwy olwg an-deffroedig y caiff y rhan olch an-ysgrifenedig ei llenwi â sero ar hawl.
- `freeze`: mae'n rhewi'r bythau a welir yn `LocalBuf`, gan ddisodli'r pen â phen bloc sydd â chludwr rhyddhau addas; mae'r pen yn cael ei dynnu o gachu'r pwll, ac yn cael ei adfer a'i gachu pan fydd y golwg olaf yn cael ei dinistrio; nid oes neilltuo mewn rhewi sefydlog na rhyddhau. Hyd yn oed os caiff pob darn y pwll ei ryddhau, bydd y bloc yn dal i gael ei adfer i'r rhanbarth blociau tudalennau cywir, a bydd gwerthoedd gwag yn cael eu hadfer yn syth.
- Gweithredu `IoBuf`, `IoBufMut` a `SetLen`; mae tocyn `PooledRaw` yn dal y bloc cyfan.

### Cymhyrwr

Mae `ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` a `WriteAtRentExt` wedi'u gweithredu'n awtomatig ar gyfer pob llyn cyfatebol, yn dychwelyd `impl Future` genedigol, heb sbwlio.

- Mae `read_exact` yn llenwi `0..buf_cap()`; ar y tro cyntaf, mae'n rhoi'r byffer yn uniongyrchol i'r ffrwd heb ei lapio mewn `Slice`, ac yn dychwelyd cyn gynted ag y mae'n llawn, a dim ond ar ôl darlleniad rhannol neu `Interrupted` y mae'n mynd i'r ddolen darllen pellach; mae capasiti sero yn llwyddo ar unwaith, a gwrthodir unrhyw gapasiti sy'n fwy na `u32::MAX` cyn ei gyflwyno; os daw'r ffynhonnell i ben yn gynnar, adroddir `UnexpectedEof`, ac os bydd y ffrwd yn gwneud y byffer yn llai, adroddir `InvalidData`.
- Mae `write_all` yn ysgrifennu'r rhagddodiad wedi'i gychwyn yn ei gyfanrwydd; ar y tro cyntaf hefyd, mae'n cyflwyno'r byffer yn uniongyrchol, ac yn dychwelyd os caiff ei ysgrifennu'n gyfan gwbl mewn un gweithrediad ysgrifennu; os nad yw'r derbynnydd yn derbyn hyd yn oed un beint, adroddir `WriteZero`.
- `write_vec_all`: ysgrifennu'r fector cyfan yn ôl `total_len`; ar ôl ysgrifennu rhannol, mae cyrchyn mewnol yn cuddio'r bythi a dderimyd; mae'r cylch nesaf yn parhau o'r safle cywir; yn dychwelyd `(canlyniad, nifer y bythi a dderimyd, y fector wreiddiol)`; ar fethiant, mae'r cyffredyn ysgrifenedig yn cael ei roi allan hefyd, gan ganiatáu i'r defnyddiwr benderfynnu a ellir ail-rhollta'r cyfan.
- `write_pair_all`: drwy `IoPair` cyflwynir ddau segment bufferydd mewn un gweithred; os nad yw'r haen trosglwyddo wedi derbyn unrhyw ddigau ac yn gwrthod ysgrifennu gwasg a gwrthdarod gyda `Unsupported`, mae'n taro'n ôl yn awtomatig i ddau `write_all` secwensiol ac yn dychwelyd y ddau bufferydd fel y maent.
- `read_exact_at`: gyda `&self` darllen yn olynol o `off` yn lleoliadol, mae'r gwrthdrawod yn symud ymlaen gydag ymlasiant; mae adio gwrthdrawod yn goror `u64` yn adrodd `BufError::OffsetOverflow`.
- `write_all_at`: defnyddio `&self` i leoli a ysgrifennu'r blaenffordd wedi'i ddechrau cyfan, gan ganiatáu ysgrifeniadu cydlynnol ar segmentau gwahanol ar yr un dewislawr.

Ar gwall mewn unrhyw ddull, mae'r byffer yn cael ei dychwelyd gyda'r gwall.

### Copïo arweiniol

Mae `copy_managed` a `copy_managed_pooled` yn ysgrifennu pob ffenestr a benychydig gan y darllenydd arweiniol i ben y ysgrifennu; mae'r ffenestr yn cael ei chopïo i storfa yn gyntaf, yna mae `consume` yn ei gollyng, yna mae'r ysgrifennu yn cael ei gyflwyno, felly nid yw'r ysgrifennu yn benthyci byffer cylchol y darllenydd.

- Mae'r ddau yn rhannu'r un cylch: dim ond pan fo cynhwysiant tymhorol yn llai na'r ffenestr gyfredol y caiff ei ailbori; ar naill ffordd, mae'n cael ei hailddefnyddio; mae'r ffenestr yn cael ei chopro'n wreiddiol i'r tymorol ac yn `set_len`, yna `consume` yn ei ynnïo.
- `copy_managed`: ar y cyrchyn cyntaf, dosbarth `LocalBufMut` heb ben o 64 KB.
- `copy_managed_pooled`: mae'r cylch cyntaf yn cymryd y bloc lleiaf sy'n cynnwys o'r pŵl yn ôl maint y ffenestr, pan fo'r ffenestr yn cynyddu gallwn gynyddu hyd at `K64`, goror pob dosbarth yn adrodd `InvalidInput`; mae'r bloc storfa o'r pŵl, gwall na chancello yn ei dychwelyd yn uniongyrchol.
- Mae'r ddau yn dychwelyd cyfanswm y beiciau a dderbyniwyd gan ben y ysgrifennu, cyfrif yn goror `u64` yn adrodd `InvalidData`.

Yr unig wahanoldeb yw ffynhonnell y storfa: mae'r cyntaf yn adeiladu bloc stwff ei hun, mae'r ail yn ailddefnyddio bloci pŵl.

### Nodweddion a phorthau cyfarwyddo

Mae `std` wedi'i galluogi ar y rhagosodiad; pan fo wedi'i dinistrio, yn cyfarwyddu fel `#![no_std]` + `alloc`, gweithredol ar dargedau heb OS fel `aarch64-unknown-none`, `x86_64-unknown-none` ac eraill.

- `default = ["std"]`: cadw gweithred y gwadd.
- `std`: dim ond trosi `std::io::Error` a threiddiad `hio_trait/std` a `thiserror/std` yn ychwanegol.
- Mae dibyndeb `libc` Unix yn dinistrio nodweddion rhagosodol, gan wneir adeiladu `--no-default-features` `#![no_std]` gweithredol.

Heb `std`, mae `BufError` yn dal yn gallu trawsnewid i `hio_trait::IoError`; dim ond trawsnewid `std::io::Error` sydd wedi'i bartho. Ar dargedi metel nua, mae dosbarthiad bloci tudalennau yn mynd trwy `alloc_zeroed` y dosblysydd byd-eang, a rhyddhau trwy `dealloc`; mae `discard_chunk` yn dychwelyd `false`.

### Gwallau

Mae tair amrywiaeth i `BufError`: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` a `OffsetOverflow { off, delta }`. Pan fo `std` wedi'i galluogi, mae trawsnewid i `io::Error` yn mapio i `InvalidInput` yn unedig; mae'n gallu trawsnewid i `hio_trait::IoError` o dan unrhyw gyfuniad nodweddion.

## Manyllion Gwerthusiad Perfformiad

${ ./bench/detail.md }
