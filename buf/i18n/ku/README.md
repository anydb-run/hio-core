# hio_buf

Tabaqa bingehîn a buffer a runtime-a hio; ji bo xulka bûyeran bi hîle-yek ve hêlê hevwexşê, dîtina tûj, xwedî-cihî ne-atomî, hewza blokên rûpel-erastekirî, û kombînerên xwendin-şîrandinê bê-pakêkirinê peyda dike.

Dema xwendin-şîrandina tam-bûyî de, kernel bufferê xwe de digire, rewşa bikarhênerî nikare nîşanek serxwebir bîhêle; piştî vegerê buffer divê bi awayekî ne-guherandî were xestekirin. `hio_buf` van sînorkirinan di cûreyî de sabît dike: adresa di demjî de aram dimîne, xwedîcarî bi tevahî tê dayîn û careke din tê avakirin; ne serkeftinê ne jî bê-karhatin alokirinê winda dike.

## Nirxandina Performansê

${ ./bench.md }

## Taybetmendiyên bingehîn

- Danûstandin bê-alias: token xwedîyariya tevahî digire, dema kernek bikar tîne referansên lenger tune ne.
- Adresa aram: barkirina nêzîkî berî danîna bo kernekî li bloka parvekirî tête bilindkirin, veguhandina token adresa tune nake.
- Dîmena xurtkirî: offset bi `u32` tê hilanîn, veqetandina dubare bufferê nakeve.
- Hejmarandina ne-atomî: di nav tek-çekî de hejmarê xwedîyariyê bi intekî asayî tê parastin, fermanên atomî tên qutkirin.
- Xwedî-cihî guherbarî tûj: `LocalBufMut` bi `Backing`-ê bi-nîşanê ve "alokirina ne-avakirî" û "serê parvekirî" di nav 32 baytan de pêk tîne, baskirina pêngavê careke din nîşana adresa bingehîn hewz nake.
- Yek-alokirina qûpandinê: `LocalBufMut::with_shared_cap` ser û barê rasterast dialoke, piştre `freeze` tenê serê hebûyî dişopîne, alokirina duyemînê parastî dike.
- Îstatîstîkên blokên çalak: `BufPool::total_live_block_cnt` hejmara blokên di karê de ji bo pênc cûre-hezkan kom dike.
- Pêlîna bêkopî: Ji bo cemidandinê tenê xwedîtiyê radest dike; blok dema ku dîmena dawî tê berdan vedigere, serê blokê di nav pêlê de tê depokirin û ji nû ve tê bikaranîn, û di rewşa aram de ji bo cemidandinê tiştek nayê veqetandin.
- Destikên pêlî yên kompakt: `PooledBuf` û `ManagedBuf` her yek bi awayekî sabît 24 bayt in; dirêjahî, asta pîvanê û nîşana şûnê di nav yek `u32` de tên danîn.
- Vegerandina valakirî: li gorî asta jorîn a çalak tê bestandin ka naverokê ji hevû veqetînin an pelên mayî li cihê xwe binîn.
- Yekgirtina mezinahiya rûpelê: `page_byte` rûpel-bingehînê pêvajoyê dixwîne, `io_align` mezintirîn ji rûpel-bingehîn û `ALIGN_4K` digire, `page_round_up` / `page_round_down` ji bo nûvekirina blokên rûpelî û baskirina qadan tê bikaranîn; rûpelên 16 KiB ên Apple Silicon wekî 4 KiB nayên hesibandin.
- Serkeftin bufferê nakeve: kombûyer şêl û bufferê bi hev re vedigerîne.
- Bixweber `no_std` + `alloc`: ji bo armancên bê-sîstema xebatê jî kompîleyê dikare, `std` tenê veguherîna xebatên kîtê standardê zêde dike.

## Rêza dosyan

- `src/lib.rs`: derxistina modulan, hemû cureyên vekirî ji rêza crate têne birîn.
- `src/error.rs`: `BufError` û veguherandina bo `io::Error`.
- `src/sys.rs`: banga sîstemê veşartî û kaxe-mezinahiya rûpelê, îşaretên rûpelên mezin, nûvekirin û berdana blokên rûpelî, avakirina rûpelên mîhendî.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` û `AlignedBuf`.
- `src/slice.rs`: `Slice` û taybetmendiyên firehkirina veqetandinê li her du aliyên xwendin/vekirinê `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` û nîşanên `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` û `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` û `ManagedBuf`, ji bo ve-bikaranîna bufferên wergirtina birêveberkirî ya paş-aliyên torê; `new` dema avakirinê `buf_len`ê di cûre-hezê de çareser dike û bi kaxê ve dihêle, `acquire` bi wî rêzê ve blokê rasterast diparêze, dema ji rêza herî mezin derbas bibe nayê piştgirîkirin rapor dike.
- `src/comb.rs`: çar taybetmendiyên kombûyer, û `copy_managed` û `copy_managed_pooled`.
- `examples/buf_basic.rs`: nûşandina temam a çalak.

## Bikaranîn û rûwer

```rust
//! Navsera navendî ya `hio_buf`: hêlê hevwexşê û dîtina tûj, xwedî-cihî ne-atomî cihî,
//! hewza blokên rûpel-erastekirî, û kombînerên herêmi bi berdan-daxwaza berî,
//! hemû bi tekerê yek-bernameya hêsan a li ser simûlasyona veguhastina parçe-çêkirî têne ajotin.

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

/// Li ser hîla niha `fut`ê heta temamkirinê vedişevirê.
///
/// Her veguhastina simûlasyonî ya jêr bê-çavdêriya bexşandinê diqede, yek xulka girêdanê bes e.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Çavkaniya parçeyan: yek `read` herî zêde `frag` bayt didide dest.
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
    // Ewlekarî: Kopîkirina li jêr bi awayekî tam `0..take` destpê dike, û `set_len` heman navberê eşkere dike.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: ji `pos` di nav barê de `take` baytên xwendin-hebûnê hene,
    // buffera armancê `buf_cap()` baytên şîrandin-hebûnê digire.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: kopîkirina jorîn tenê `take` baytên pêşîn baş-kirî ne.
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

/// Derketoya parçeyan: yek `write` herî zêde `frag` bayt wergirtî ye.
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
      // SAFETY: piştî veqetandinê her buffera xweser yek bexsa derbasdar heye,
      // `take` hê di nav navbera xwendin-hebûnê de ye.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` yek tenê tokenê ya vê banga de ne-vegerandî ye.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Çavkaniya birêveberkirî: `fill_buf` deriyekî herî zêde `frag` bayt diparêze.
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
  // Hêlê hevwexşê û dîtina tûj. `slice_mut` deriyekî şîrandin-hebûnê vedibe,
  // `read_exact` wê diparse, `into_inner` xwedîcarî vedigerîne, piştre `slice`
  // pêş-başkirî dixwîne, careke din alokirinê nake.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Du bufferên xweser di nav vektorekî belav-komkirî de wekî yek têne hevbirîn, ji bo yek banga ve.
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

  // Xwedî-cihî cihî. Pêş-başkirî qûpkirî û paşî qûpkirî careke alokirina parvekirî dibin,
  // tîrkirin kopî nake, blok dema bûye xwedî-cihî tenê tê veguherandin.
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

  // Hewza blokên rûpelî. Yek ji rêza herî biçûk a guncawer digire, bi xwendina parçeyan wê diparse û bê-kopî qûp dike;
  // dema dîtina qûpkirî derket, blok vedigere, qada rûpelên vala yê dawiya baskirinê derve tê rakirin.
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

  // Kombînera berdan-daxwaza berî. `read_exact` çavkaniya parçeyan diparse, `write_all` derketoya parçeyan vala dike,
  // `copy_managed_pooled` dide xwedî-carbera birêveberkirî deriyekî wê yek hewzayî blok-erastekirî derbas bike.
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

Ji bo nîşandana temam a ku dikare were xebitandin, binêre [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Rûwer

### Qeydkirina erastkirî

`AlignedBuf` adresa xwe ya destpêkê bi `ALIGN_4K` (4096 byte) erast dike, struktura 24 byte digire, ji bo xwendin/vekirina rasterast; ew xwedîyariya tevahî ya bloka hildigire, dikare di nav navgiran de were veguhestin, lê byte-ên veqetandî neyê parvekirin.

- `try_with_cap` / `with_cap`: `cap` byte dialoq dike, dirêjahiya xuya sifir e; heke veavakirin naskirî neyê gotin, ya yekem `BufError::CapOverflow` vedigerîne, ya din rasterast ditirse.
- `with_zeroed`: `cap` byte dialoq dike û bi sifir destpêkek dike, dirêjahiya xuya wekî qebîl e.
- `from_slice`: dialoq dike û `src` kopî dike, dirêjahiya xuya wekî dirêjahiya perçê ye.
- `cap` / `len` / `is_empty`: qebîl, dirêjahiya xuya û kontrola valahiyê.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adresa byte-a yekem û pêşgirtina xuya.
- `clear` / `truncate` / `set_len`: hemû baytan veşêrin, qut bikin an dirêjahiya dîtbar biguherînin; `set_len` `unsafe` ye, û aliyê bangker divê piştrast bike ku dirêjahiya nû ji kapasîteyê zêdetir nabe.

Nirxa vala nîşandeke lenger a bi adresa `ALIGN_4K` bikar tîne, perça sifir-direjî hîn jî meş e; `Deref`, `AsRef` û `AsMut` hemû nîşana pêşgirtina xuya didin. Token-a `IoBuf` adresa, qebîl û direjî ye, `IoBufMut` tevahî qebîlê jî dide bo kernekî.

### Dîmena xurtkirî

`Slice<B>` li ser buffera binîn `start..end` dihêle, du jêder bi `u32` re têne şikandin, `Slice<Vec<u8>>` li armancên 64-bît 32 bayt, li armancên 32-bît 20 bayt e, tîrkirina careke din alokirinê nake.

- `Slice::new` / `new_mut`: li gorî pêşgirtina destpêkekirî û qebîla veqetandî rêzarê kontrol dike; derve rêzê `BufError::SliceOutOfBound` vedigerîne, dema offset-a dawî di nav `u32` de nediye `CapOverflow` vedigerîne.
- `into_inner` / `as_inner` / `as_inner_mut`: xwedîyariyê vedigire an bihîstina xwedîyariyê, du yên dawî ji dîmenê derdikevin.
- `start` / `end` / `range`: offsetên mutleq ên dîmenê di nav buffer-a bingehîn de.
- `flatten`: du dîtina hevûdu yek dike, jêder li gorî bufferê derve.
- `IoBufExt::try_slice` / `slice`: ji bo her buffer-a tenê-xwendinê dîmenekê veqetîne, `slice` dema derve rêzê ditirse.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: ji bo her buffer-a veqetandî dîmenekê veqetandinê veqetîne.

`Slice` `IoBuf`, `IoBufMut` û `SetLen` wate dike: dema jihevveqetinê adresa bingehîn ber bi destpêka xuya ve tê bilindkirin, token xwedîyariya tevahî digire, dema vegerandinê dîmena heman bi tokenê tê avakirin.

### Veqtora du-perçeyî

`IoPair<A, B>` cûpelê du bufferan e, qadên vekirî ne, bi yek bixweberî dikare du perçedan bike.

- `new` / `into_inner`: pakirina û vegerandina du xwedîyaran.
- `IoVecBuf`: `vec_len` hema hema 2 ye, `total_len` komî du dirêjahiyên destpêkekirî ye, `into_raw_vec` herî zêde du entirîn dinivîse.
- `IoVecBufMut`: `total_cap` komî du qebîlan e, `into_raw_mut_vec` herî zêde du entirîn veqetandî dinivîse, `set_vec_len` pêşî perçeya yekemê tijî dike paşê perçeya duyemînê dialoq dike.

Piştî jihevveqetandina buffer-a yekem tokenê pêşî li girtinê digire, dema jihevveqetandina duyemîn ditirse girtinê yekemê vedigerîne, ne bufêr nakeve û ne dîsa jêbirinê nake.

### Xwedîyariya herêmî

`LocalBuf` û `LocalBufMut` tenê ji bo yek çekê ne, hejmarandina referansê di nav `Cell<u32>` de ye, cure bi hem `Send` ne hem `Sync` tê nîşandan.

`LocalBuf` sê rêbazên hêlanê hene: barê ku ji `INLINE_CAP` (23 byte) zêdetir nabe, di nav deyînin de tê hêlan; barê statîk `&'static [u8]` bi cîhê xwe digire; barê mezintir di beşek parvekirî de tê hêlan. Du serûber hene ji bo beşên parvekirî: beşa asayî 16 byte `RcShared` û barê di heman belavkirinê de dixe, serûberî ji-vebirî `DetachedShared` bi veqandî tê belavkirin û nîşana beşek bêrûyê bi mezinahiya rastîn nîşan dide. Tenê `LocalBuf` `Clone` dimeşîne: barê nav-deyî byte-ji-byte tê kopyakirin, barê statîk tê parvekirin, hejmar a beşên parvekirî yek zêde dike.

`LocalBuf` `Deref<Target = [u8]>` û `AsRef<[u8]>` dimeşîne, `LocalBufMut` jî `DerefMut` û `AsMut<[u8]>` lê zêde dike.

- `INLINE_CAP`: sînora jorîn a barê nav-deyî, sabît 23.
- `new` / `from_static`: nirxa vala bufferê nake, barkirina statîk kopî nake.
- `copy_from_slice`: barê di nirxa navxweyî an birêka parvekirî ya normal de kopî dike.
- `from_vec`: barê ku ji `INLINE_CAP` zêdetir nabe navxweyî tê kopîkirin; barên mezintir rasterast belavkirina heap ya `Vec` digire, ne kopî ne jî nû-belavkirin; vektorê vala wekî kopîkirina normal tê hesibandin û xweber tê berdan.
- `len` / `is_empty` / `as_slice`: byte-ên xuya.
- `slice`: barkirina nêzîkî wekî nirxeke nêzîkî ya nû kopî dike; barkirina statîk û bloka parvekirî bê-kopyakirinê tê parvekirin, bloka parvekirî pêşî +1 dike paşê nîşanê ber bi pêş ve dike.
- `split_to` / `split_off`: li cihê diyarkirî byte-ên xuya dike du, bloka parvekirî tenê referansê +1 dike û nîşanê vediguherîne, barkirina nêzîkî li cihê xwe kopî dike.
- `try_into_mut`: tenê dema bar birêka parvekirî ya normal an birêka ji-cihkirî be û `ref_cnt == 1` be serkeftî ye; navxweyî, statîk, hîn xwediyên din, û birêkên pûlê wekî ne wekî xwe dîvêrten. Birêka ji-cihkirî hem ji serokê veqete û wekî buferê nivîsbarê bê-serokî li gorî bingeh û kapasîteya orjînal vedigere. Dema serkeftî `len > 0` ji `ptr` heta dawîya birêkê dikare were nivîsandin, `len == 0` rasterast pêşîya xwe deraşîne.

`IoBuf::into_raw` ya `LocalBuf` barkirina nêzîkî ya ne-vala pêşî li bloka parvekirî bilind dike, veguhandina token adresa ku bo kernekî hatiye dan tune nake; barkirina nêzîkî ya vala adresa lenger a dirêjahiya-sifir vedigerîne. Token-a `LocalRaw` nirxa orîjînal bi tevahî digire, `from_raw` rasterast vedigerîne.

`LocalBufMut` rêbaza navxweyî nîne, ne jî `Clone` dîsa: `with_cap` dema `cap > 0` rasterast birêkeke zûr a bê-serokî ya tam `cap` byte belav dike, tu serok lê zêde nake, lewra daxwaza 4 KiB tam li ser pîvana 4 KiB a belavkerê dixe; `cap == 0` wekî `new` tiştekî nabe. Nîşandana tena birêka zûr rader dibe.

- `new` / `with_cap` / `with_shared_cap`: nava xalî çêdike, beşek bêrûyê bi rast `cap` byte belav dike, an jî serûbera parvekirî û barê bi yek belavkirinê çêdike, ji bo ku paşê `freeze` bi rasterastî biguhezîne.
- `len` / `cap` / `is_empty` / `remaining_mut`: dirêjahiya xuya, qebîl, kontrola valahiyê û mayiya veqetandî.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: xwendin/vekirina byte-ên xuya û veguhertina dirêjahiya, `set_len` `unsafe` e.
- `clear`: hemû byte veşêre û dema ew xwediyê tena be, pêşîya ku ji serê birêkê vala bûye dîsa li kapasîteyê zêde dike; birêka ji-cihkirî hem ji serokê veqete û dîsa bê-serokî dibe.
- `reserve`: dema kapasîteya mayî bes be tiştekî nabe; dema xwediyê tena be û hemû birêkê bes be pêşîya dîsa serê birêkê dixe û pêşî berdidibe; berevajî birêkeke zûr nû belav dike, kapasîte wekî mezinahiya herî mezin a `len + additional`, `GROW_MIN` (64) û ducarîya kapasîteya kevn, paşê pêşî kopî dike.
- `put_slice` / `put_u8`: pêşî cihê diparêze paşê zêde dike.
- `split_to_frozen` / `freeze`: at byte pêşîn an hemû beşa xwe dibe `LocalBuf` a tena-xwendinê, û bi nirxa guherbar li heman birêkê beşdar nabe û qadên wan hev nabe; birêka bê-serokî dema yekem car parve dibe ji-cihkirî serok lê zêde dike, `freeze` barê ku ji `INLINE_CAP` zêdetir nabe kopî navxweyî dike û birêka zûr berdidibe.

`LocalMutRaw` token-a ku bo kernekî hatiye dan e; `into_raw` ya `LocalBufMut` pêşgirtina xuya dide, `into_raw_mut` tevahî qebîlê dide.

### Mezinahiya rûpelê û hevwexşî

`ALIGN_4K` (4096) tenê hevwexşiya herî biçûk a I/O ya rasterast e, wekî rûpel-bingehînê kernelê ne: rûpel-bingehînê Apple Silicon 16 KiB e, hin armancên arm64 Linux 64 KiB ne. Dirêjî nûvekirina `PageArena`, baskirina qadan `discard_range` û jêderên `F_NOCACHE`/şîrandina rasterast a paş-aliyê divê li gorî rûpel-bingehînê were hesabkirin.

- `page_byte`: rûpel-bingehînê pêvajoya niha, li Unix-ê ji `sysconf(_SC_PAGESIZE)` ve tê çareserkirin; dema `feature = "std"` bi `OnceLock` tenê careke kax dike, ava-bera `no_std + alloc` her carê dixwîne, `OnceLock` nabikare; Windows, Miri û ne-bê-sîstema xebatê berdana `ALIGN_4K` dike.
- `io_align`: `ALIGN_4K.max(page_byte())`, I/O ya rasterast û veguhastina bê-kaxe ya asta nîşankeran bi wî hûrkî ve yekgirtî ye.
- `page_round_up` / `page_round_down`: dirêjî bi rûpel-bingehînê temam ve ber bi jor/ber dewan; dema derbasbûna ber-jor de `usize::MAX`-ê dixe, dema alokirin hewz be hîn jî bi kontrola rêzkirinê tê redkirin.
- `PageArena`: `try_new` kapasîteyê ber bi jor ve bi rûpel-bingehînê temam dixe, `len` hêz-ber ji rûpel-bingehînê ye; `discard_range` tenê ber bi nav ve bi rûpel-bingehînê temam dike, qada di navbera rûpelan de ne dike ku daneyên rûpel-biçe ên hîn jî zindî bin birîndar bike.

### Hewza bloka-pelan

`SizeClass` pênc pileyên mezinahiya blokê ne, `CLASS_CNT` 5 e.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` bi rêz 1, 2, 4, 16 û 64 KB ne.
- `block_per_arena`: sê pileyên pêşîn ji her warê bloka-pelanê 64 blok ne, `K16` 32 blok e, `K64` 16 blok e.
- `arena_byte_len`: mezinahiya blokê carî hejmara blokan, her dem carê 4KB-ye.
- `for_size`: pileya herî biçûk ku wê mezinahiyê dihewîne, sifir an ji 64 KB mezintir `None` vedigerîne.

`PoolCfg` siyaseta vegerandinê rave dike, `new` bi domandî warê bloka-pelanê nagire, paşî du lîstikên valakirî yekserî vegerîne.

- `with_min_keep_arena` / `min_keep_arena`: hejmara herî kêm a warên bloka-pelanê ku di valahiyê de têne parastin, ji her pile.
- `with_idle_tick_min` / `idle_tick_min`: çend lîstikên valakirî yekserî paşî vegerandînê were destûrkirin.

`BufPool` di nav tena nukerê de beşên pîvajî bi pênc pîvan hildigire, her beşa pîvajî rasterast ji navkê tê nûveyînandin, rewşa blokê di nîşandara `u64` de tê pêktîkirin: 64 pîvajiyên yekem bitên karûbarî li ser tenê navxweyî ne, yên zêdetir di nîşandara zêde de tên danîn. Belavkirin û vegerandin rêyên germ ên navxweyî ne; dema vegerandinê tenê dema pîvajî ji her-tije ber bi valayî ve diçe bitên karûbarî tên nivîsandin, rewşên din nîşanderê nanêqîşînin. Rewşa tenê di `UnsafeCell` de ye, her operasyona tenê di heman bixwe de yek carê bişopîna serxwebûyî digire û rasterast dawî dibe, ne kolîşona bişopînê derdikeve, ne jî ceribandina `RefCell` a dema karkirinê; `handle_cnt` li serê saza yekem a sazê ye, bi hejandina `Rc` û saza germ a tenê yekem bi kera yekem a cache parve dike, rêya vegerandinê berî ku rewşa vala bigihîne wê dixwîne.

- `new` / `with_cfg` / `cfg`: hewza diaxize û siyasetê dixwîne an diyar dike.
- `alloc` / `alloc_for`: blokê ji pileya diyarkirî an mezinahiya herî biçûk a dihewîn vedide, ya duyemîn ji bo sifir û mezinahiya zêde `None` vedigerîne.
- `trim_idle_rss`: xwendineke nanosekondî ya monoton distîne û bi navgîniya tevgerî ya bi giraniya eksponansiyel a hejmarên tam asta bilind texmîn dike; nexşandina herêma blokên vala betal dike an jî pelên mayî li cihê xwe bavêje, di heman demê de serên cemidandî yên depokirî berdide û hejmara tiştên vegerandî vedigere.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: hejmara beşên çalak bi tena an ji hemû beşên çalak, qadên beşên rûnkirî û hejmara byteên rûnkirî.
- Klonekirin tenê hejmarandina destkêşiyê zêde dike; dema destkêşiya dawî tê azadkirin, warên bloka-pelanê yên bi tevahî valakirî rasterast ji naverkê veqetin, warên şûştî dema blok-a dawî tê vegerandin bi xwe têne azadkirin.
- `PoolInner` `ReclaimHook` pêk tîne; `on_reclaim` a `BufPool` daxûyanî dişîne `trim_idle_rss`; pîvana `has_reclaim` bi mîqdara mayî ya rewşa aram a `trim_idle_rss` re yek e; qadên rûpelan ku di rewşa aram de tên qewandîn û rûpelên domdar ji wan berê hatine avêtin wek vegerandinbar nayên hesibandin, çerxa valahiyê dikare bi dirêjî razê.
- `reclaim_weak`: `Weak<dyn ReclaimHook>` ya girêdayî rewşa hewza parvekirî vedigerîne. Hek li ser qada blokên rûpelî zindî dimîne, dema ajotinê heka baskirinê dikeve nav xebatê wateye li ber xebata `Weak`-ê tena `Rc<BufPool>` bihêlin ne.

`PooledBuf` bloka veqetandî ya veqetandî ye, çatkirin, donandin an azadkirina tokenê blokê dîsa vedigerîne li warê bloka-pelanê.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: dirêjahiya xuya, mezinahiya blokê, pile û veguhertina dirêjahiya.
- `as_slice` / `as_mut_slice` / `set_len`: byte-ên xuya û veguhertina dirêjahiya ya `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: dîmeneyên nehatine destpêkirin ên tevahiya blokê û navnîşana bayta pêşîn peyda dikin; ev ji qutkirina `len` bandor nake. Aliyên bangker ên ku headroom/tailroom diparêzin, dema `len` sifir e jî dikarin rasterast li her ofsetekî bigerin, bêyî ku hewce be navnîşana bingehîn bi xwe depokirin. `as_uninit_mut` rêbazeke `unsafe` ye, û aliyê bangker divê pêşgirê dîtbar wekî destpêkirî bihêle.
- `open_mut`：Bi awayê daxwazê dirêjahiya xuya heta `offset + need` fireh dike û qateke nivîsbar vegerîne; sifirkirina dubare ya blokên bi tevahî amadebûyî derbas dike; tenê dema ku berê bi nêrînek ne-amadekirî wateya blokên tevahî xirab bibe, beşa ne-nivîsbar a dawî bi sifirê tije dike.
- `freeze`: baytên dîtbar dike `LocalBuf` û serê blokê bi serê blokê yê xwedî fonksiyona paşvebirina taybet diguherîne; serê blokê ji depoya pêlê tê standin, dema ku dîmena dawî tê hilweşandin vedigere û ji nû ve tê depokirin. Di rewşa aram de, ne cemidandin û ne jî berdan tiştek veqetîne. Tevî ku hemû destikên pêlê bên berdan jî, blok dîsa vedigere herêma blokên rast; nirxên vala jî rasterast tên vegerandin.
- `IoBuf`, `IoBufMut` û `SetLen` wate dike; token-a `PooledRaw` bloka tevahî digire.

### Kombûyer

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` û `WriteAtRentExt` ji bo hemû çavkaniyên vegotî otomatîk têne watekirin, `impl Future` ya xwezayî vedigerîne, bê-korpilandinê.

- `read_exact`: `0..buf_cap()` diparê; bira yekem rasterast buferê dide berhevokê, bi `Slice` ve nake, piştî pûrbûnê dîvêrte, tenê dema xwendina qismî an `Interrupted` dikeve xelekî domandina; kapasîteya sifir rasterast serkeftî ye, zêdetirî `u32::MAX` berî destpêkirinê tê redkirin; çavkaniya berê dawîbûnê `UnexpectedEof` dide, dema berhevok buferê biçûk dike `InvalidData` dide.
- `write_all`: hemû pêşîya destpêkirî dinivîse; bira yekem wekî berê rasterast buferê dide ber hev, piştî nivîsandina yekcar dîvêrte; dema wergirtûyî tu byte nagire `WriteZero` dide.
- `write_vec_all`: li gorî `total_len` vektorê temam diqede, piştî şîrandina beşî ji hêla kursera navxweyî ve baytên qebûlkirî veşartî ne, gava ba ji cihê rastê dest pê dike; `(encame, hejmara baytên qebûlkirî, vektorê orjînal)` vedigerîne, dema serkeftinê jî pêş-şîrandinê dide, alîkar li gorî wî diyar dike ku çawa dikare bi tevahî careke din bişopîne.
- `write_pair_all`: bi `IoPair` her du parçeyên bafêrê di yek daxûyanî de pêşkêş dike; heke qata veguhastinê tu byte qebûl nekiribe û bi `Unsupported` nivîsandina belavî-komkirî red bike, bi xweber vedigere du `write_all`-ên li pey hev û her du bafêr bi heman awayî vedigerîne.
- `read_exact_at`: bi `&self` ji `off` ve xwendina rasterast dike, offset bi pêşveçûnê ve tê bilindkirin; komkirina offset-ê ji `u64` derke `BufError::OffsetOverflow` tê raporkirin.
- `write_all_at`: bi `&self` tevahî pêşbenda avakirî li cihê wê dinivîse, nivîsandina hevpar a parçeyên ji-veber li ser heman destikê dihêle.

Dema serkeftinê, buffer bi şêlê re bi hev re vedigerin.

### Kopîkirina serdest

`copy_managed` û `copy_managed_pooled` perçeyên ku xwendinê serdestê her carê veqetîne li derguhê dinivîsin, perçe pêşî li navberê kopî dike, paşê `consume` wê betal dike, paşê derguh tê dan, ji ber vê yekê derguh navbera xwendinê bi bufferê naperve dike.

- Her du xuleke heman bi hevpar: kapasîteya kaxê dema ji deriyekî niha biçûktir be careke din tê xwestin, neka bi hevpar tê bikaranîn; derî berî `set_len` rasterast bi kopî dike kaxê, piştre `consume` wê derdixe xebatê.
- `copy_managed`: gava yekem kaxekî `LocalBufMut` bê-ser a 64 KB bi-qat dialoke.
- `copy_managed_pooled`: lîstika yekem li gorî mezinahiya perçeyê ji hewzê blokê herî biçûk a dihewîn digire, dema perçe mezintir dibe herî zêde heta `K64` diçe, ji hemû pileyên derve `InvalidInput` tê raporkirin; blok-a navberê ji hewzê ye, serkeftin an betalbûn rasterast tê vegerandin.
- Her du hejmara tevahî ya byte-an ên ku derguh qebûl kirine vedigerîne, hejmar ji `u64` derve `InvalidData` tê raporkirin.

Cûdahiya her du tenê li çavkaniya navberê ye: ya yekem blokê heapê diaxize, ya duyemîn blokê hewzê dîsa bikar tîne.

### Taybetmendî û derxistina kompîleyê

Bixweber `std` çalak e; dema ku bigire bi `#![no_std]` + `alloc` tê kompîl kirin, li armancên bê-sîstema xebatê wekî `aarch64-unknown-none`, `x86_64-unknown-none` kar dike.

- `default = ["std"]`: tevgera hunernî wekî ye dihêle.
- `std`: tenê veguhertina ji `std::io::Error` zêde dike û `hio_trait/std` û `thiserror/std` bi awayekî rasterast derbas dike.
- Girêdayî `libc`-ê Unix-ê taybetmendiyên bixweber digire, ji ber vê yekê ava-bera `#![no_std]` ya `--no-default-features` kar dike.

Bê `std`, `BufError` hê dikare bibe `hio_trait::IoError`, tenê veguherîna `std::io::Error` derxistî ye. Alokirina blokên rûpelî li armancên ne-bê-sîstema xebatê bi `alloc_zeroed` ya alokerê global tê kirin, berdan bi `dealloc` ve tê, `discard_chunk` `false` vedigerîne.

### Şêl

`BufError` sê guhêr e: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` û `OffsetOverflow { off, delta }`. Dema `std` çalak be, veguherîna bo `io::Error` bi yek-çewra ve `InvalidInput` dixe; di her kombînasyona taybetmendî de dikare bibe `hio_trait::IoError`.

## Hûrgelên Nirxandina Performansê

${ ./bench/detail.md }
