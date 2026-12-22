# hio_buf

Baska tufila tavolo de la hio-ekzekvdosio, kiu provizas alĝustigitan stokadon, kompaktan vidon, ne-atoman lokean posedanton, paĝalĝustigitan paĝblokpulon kaj sen-ŝaklajn leg-skrib-kombinatorojn por unukla eventa ciklo.

Dum kompletigo-stilaj leg-skrib-vokadoj, ĉar la kerno tenas la bufrilon, la uzospaco ne rajtas lasi ekskluzivan montraĵon; post reveno la bufrilo devas esti resendita sen ŝanĝo. `hio_buf` fiksas tiujn limigojn en tipojn: la adreso restas stabila dum la tuta daŭro, la propreco estas tute eldonata kaj poste rekonstruita, kaj nek malsukceso nek nuligo kaŭzas memorperdon.

## Presta-provo

${ ./bench.md }

## Centraj trajtoj

- Transdono ne lasas aliajn: la tokeno posedas la tutan blokon, dum uzo de la kerno ne ekzistas penda referenco.
- Stabila adreso: enlinia ŝarĝo estas antaŭtigita al komuna bloko antaŭ ol oni transdonas ĝin al la kerno; forigo de la tokeno ne malfunkciecas la pointeron.
- Kompakta viduo: deviĝoj estas konservitaj per `u32`, ripeta tranĉado ne aligas plu.
- Ne-atomaj nombroj: ene de unu tero, ordinaraj entieroj regas la posedanton; atomaj instrukcioj estas evititaj。
- Kompakta mutebla posedanto: `LocalBufMut` uzas markitan `Backing`-on por enpremi „nur-allokigon" kaj „komunan kapon" en 32 bajtojn; fronta rekuperado plu ne bezonas aparte bazan adresan kampo.
- Ununura allokigo por frostigo: `LocalBufMut::with_shared_cap` rekte allokigas kapon kaj ŝargon, poste `freeze` nur transdonas la ekzistantan kapon, ŝparante la duan allokigon.
- Aktivaj blokaj statistiko: `BufPool::total_live_block_cnt` sumigas la uzatan blokan nombron tra kvin grandoklasoj.
- Poleta nul-kopiero: frostigo nur transdonas posedon; blokoj redoniĝas kiam la lasta vido estas liberigita; kapoj kaŝmemiĝas kaj reuziĝas ene de la poleta; frostado en stabila stato ne allokas.
- Kompaktaj poleta teniloj: `PooledBuf` kaj `ManagedBuf` estas fikse 24 bajtoj; longo kaj nivelo, slotaj markoj ŝtuitaj en unu `u32`.
- Liberigo de liberaj: laŭ la aktiva alta akvoŝtelo oni decidu ĉu demapiigi aŭ forĵeti la loĝantajn paĝojn surloke.
- Unueca paĝgrandeco: `page_byte` legas la procezan bazpaĝon, `io_align` prenas la pli grandan inter la bazpaĝo kaj `ALIGN_4K`; `page_round_up` / `page_round_down` servas por paĝbloka mapado kaj rekupera amplekso; 16-KiB paĝoj de Apple Silicon ne estas traktataj kiel 4-KiB.
- Malsukceso ne perdas la buferon: la kombinatoro redonas eraron kaj buferon kune.
- Defaŭlte `no_std` + `alloc`: eblas kompili eĉ sur sen-OS-celoj; `std` aldonas nur standardan-bibliotekan eraro-transformon.

## Dosier-aranĝo

- `src/lib.rs`: modul-eksporto, ĉiuj publikaj tipoj importataj de la crate-rizo.
- `src/error.rs`: `BufError` kaj konvertado al `io::Error`.
- `src/sys.rs`: privataj sistemo-vokoj kaj paĝgrandeca kaŝmemoro, grandpaĝaj indikoj, paĝbloka mapado kaj liberigo, rezidenta paĝa forĵetado.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` kaj `AlignedBuf`.
- `src/slice.rs`: `Slice` kaj tranĉaj etendoj por leg- kaj skribflanko, `IoBufExt` kaj `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` kaj la ĵetonoj `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` kaj `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` kaj `ManagedBuf`, por prizorgataj ricevaj bufriloj de la reta fono; `new` analizas `buf_len` en grandoklason kaj kaŝas ĝin dum konstruo, `acquire` rekte pruntas blokon de tiu grado, kaj raporti nesubtenitecon se super la maksimuma grado.
- `src/comb.rs`: kvaraj kombinatoraj trajtoj, kaj `copy_managed` kaj `copy_managed_pooled`.
- `examples/buf_basic.rs`: plena executebla demonstrado.

## Uzado kaj interfacoj

```rust
//! Pasejo tra la kerno de `hio_buf`: alĝustigita stokado kaj kompakta vido, ne-atoma lokea posedanto,
//! paĝalĝustigita paĝblokpulo, kaj presta flu-kombinatoro,
//! ĉio pilotata de simpla unu-dosiera ekzektilo sur fragmentita simuladita transdono.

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

/// Pilotas `fut` ĝis kompleto sur la nuna fadenospeco.
///
/// Ĉiu sekvanta simuladita transdono finiĝas sen atendi vekadon; unu okula ciklo sufiĉas.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmenta fonto: unuopa `read` donas maksimume `frag` bajtojn.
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
    // SEKURECO: La suba kopio eksakte initializas `0..take`, kaj `set_len` publikigas la saman gamon.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SEKA: de `pos` en la ŝarĝo estas `take` legeblaj bajtoj,
    // la celo-bufrilo enhavas `buf_cap()` skribeblajn bajtojn.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SEKA: la supra kopio ekzakte inicializis la unuaj `take` bajtoj.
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

/// Fragmenta celo: unuopa `write` ricevas maksimume `frag` bajtojn.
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
      // SEKA: post dividigo, ĉiu propra bufrilo korespondas al valida enigo,
      // `take` plu falas ene de tiu legebla intervalo.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SEKA: `raw` estas la sola nenulita tokeno en tiu voko.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Prizorgata fonto: `fill_buf` pruntas fenestron de maksimume `frag` bajtoj.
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
  // Alĝustigita stokado kaj kompakta vido. `slice_mut` malfermas skribean fenestron,
  // `read_exact` plenigas ĝin, `into_inner` resendas la posedanton, poste `slice`
  // legas la inicializitan antaŭparton, sen duopa allokigo.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Du propraj bufriloj kunmetiĝas en unu disigita-kunigita vektoron por unuopa voko.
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

  // Lokea posedanto. La frostigita antaŭparto kaj frostigita fino komparas samalokan allokigon,
  // tranĉo ne produktas kopion; la bloko estas rekuperita kiam ĝi iĝas sola posedanto.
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

  // Paĝblokpulo. Prenas unu blokon de la plej malgranda taŭga grado, plenigas per fragmenta legado kaj frostigas sen kopio;
  // ĉe distinko de la frostigita vido la bloko estas reesendita; la maluzata paĝbloka areo estas demapita ĉe la sekva tranĉo.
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

  // Presta kombinatoro. `read_exact` plenigas la fragmentan fonton, `write_all` elmalplenigas la fragmentan celon,
  // `copy_managed_pooled` lasas la fenestron de la prizorgata legilo deflui tra la sama pulita bloko.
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

Por la plena funkcianta demonstrado, vidu [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Interfacoj

### Alignita stoko

La komencadreso de `AlignedBuf` estas alignita laŭ `ALIGN_4K` (4096 bajtoj), la strukturo okupas 24 bajtoj, por direkta lego-skribo; ĝi ekzkluzive posedas la tutan aligon, moveblas trans fadenoj, sed ne dividatas skribeblaj bajtoj.

- `try_with_cap` / `with_cap`: aligi `cap` bajtojn, videbla longeco estas nulo; se la dispoziĝo ne estas reprezentata, la unua revenas `BufError::CapOverflow`, la dua panicas rekte.
- `with_zeroed`: aligi `cap` bajtojn kaj nuliĝi-iniciigi, videbla longeco eguala al kapacito.
- `from_slice`: aligi kaj kopii `src`, videbla longeco eguala al la tranĉaĵ-longo.
- `cap` / `len` / `is_empty`: kapacito, videbla longeco kaj malplenaĝo-ekzamenado.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: unua-bajta adreso kaj videbla antaŭparto.
- `clear` / `truncate` / `set_len`: kaŝi ĉiujn bajtojn, tranĉi, regi videblan longon; `set_len` estas `unsafe`, la vokanto devas garanti, ke la nova longo ne superas la kapaciton.

Nula valoro uzas penden pointeron kun adreso `ALIGN_4K`; nula-longa tranĉaĵo restas valida; `Deref`, `AsRef` kaj `AsMut` ĉiuj celas la videblan antaŭparton. La `IoBuf`-tokeno estas adreso, kapacito kaj longeco; `IoBufMut` aldone transdonas la tutan kapaciton al la kerno.

### Kompakta viduo

`Slice<B>` konservas `start..end` super la suba bufrilo; du depliroj estas enpremitaj en `u32`; `Slice<Vec<u8>>` estas ĝuste 32 bajtoj sur 64-bitaj celoj, 20 bajtoj sur 32-bitaj, kaj plu tranĉado ne allokigas.

- `Slice::new` / `new_mut`: respektive kontrolu la gamon laŭ la iniciita antaŭparto kaj la skribebla kapacito; fortrafo revenas `BufError::SliceOutOfBound`, fin-fofseto ne eniras `u32` tiam revenas `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: reprenu aŭ pruntu la posedanton; la du lastaj foriras el la viduo.
- `start` / `end` / `range`: absolutaj deviĝoj de la viduo en la subaĵa bufero.
- `flatten`: kunmetas du vidajn nivelojn en unu; depliroj estas relative al la plej ekstera bufrilo.
- `IoBufExt::try_slice` / `slice`: tranĉu viduon por ĉiu nur-lega bufero; `slice` panicas je fortrafo.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: tranĉu skribeblan viduon por ĉiu skribebla bufero。

`Slice` realigas `IoBuf`, `IoBufMut` kaj `SetLen`: ĉe maldisenigo la subaĵa adreso estas antaŭmilita al la videbla komenco; la tokeno tenas la tutan aligon; ĉe rekonstruo la sama viduo estas rebuildita laŭ la tokeno.

### Dua-sekcia vektoro

`IoPair<A, B>` estas duopaĵo de du buferoj; kampoj estas publikaj; unu voko sufiĉas por submeti du sekciojn.

- `new` / `into_inner`: ĉirkaŭu kaj repu du posedantojn.
- `IoVecBuf`: `vec_len` estas ĉiam 2; `total_len` estas la sumo de du iniciitaj longecoj; `into_raw_vec` skribas plej multe du erojn.
- `IoVecBufMut`: `total_cap` estas la sumo de du kapacitoj; `into_raw_mut_vec` skribas plej multe du skribeblajn erojn; `set_vec_len` unue plenigu la unuan sekcion, poste aligu la duan.

Post maldisenigo de la unua bufero, gardisto unue tenas la tokenon; ĉe paniko de la dua maldisenigo la gardisto rekonstruas la unuan — nek fuĝiĝo nek duobla liberigo.

### Loka posedanto

`LocalBuf` kaj `LocalBufMut` apartenas nur al unu tero; referenca nombro estas en `Cell<u32>`; tipoj estas markitaj nek `Send` nek `Sync`.

`LocalBuf` havas tri stokmanierojn: ŝarĝaĵoj ne superantaj `INLINE_CAP` (23 bajtoj) estas metataj ene de la valoro; statikaj ŝarĝaĵoj pruntas `&'static [u8]`; pli grandaj ŝarĝaĵoj estas metataj en komunajn blokojn. Komunaj blokoj havas du ĉefojn: normala bloko metas 16 bajtojn da `RcShared` kaj la ŝarĝaĵon en la sama alokigo; apartigita ĉefo `DetachedShared` estas alokata aparte, indikante barem blokon de egza grando. Nur `LocalBuf` implementas `Clone`: intaj ŝarĝaĵoj estas kopiataj bajto post bajto, statikaj ŝarĝaĵoj estas komunataj, komuna bloko: referencumaro +1.

`LocalBuf` implementas `Deref<Target = [u8]>` kaj `AsRef<[u8]>`; `LocalBufMut` aldonas `DerefMut` kaj `AsMut<[u8]>`.

- `INLINE_CAP`: limo de intaj ŝarĝaĵoj, konstanto 23.
- `new` / `from_static`: nula valoro ne aligas; statika ŝarĝo ne kopias.
- `copy_from_slice`: kopias la ŝarĝon en la enlinan valoron aŭ en normalan komunan blokon.
- `from_vec`: ŝarĝoj ne super `INLINE_CAP` estas kopitaj enline; pli grandaj ŝarĝoj rekte prenas la heap-allokaĵon de `Vec`, sen kopiado kaj sen re-alokado; malplena vektoro estas traktata kiel normala kopiado kaj mem liberita.
- `len` / `is_empty` / `as_slice`: videblaj bajtoj。
- `slice`: enlinia ŝarĝo kopias al nova enlinia valoro; statikaj kaj komunaĵaj blokoj komuniĝas sen kopio; komuna bloko pliiĝas antaŭ ol pointeron antaŭmiliti.
- `split_to` / `split_off`: en indikita pozicio dividu la videblajn bajtojn en du; komuna bloko nur aldonas referencon kaj movas pointeron; enlinia ŝarĝo kopias surloke.
- `try_into_mut`: sukcesas nur kiam la ŝarĝo estas normala komuna bloko aŭ separita kapo bloko kaj `ref_cnt == 1`; enlinaj, statikaj, tiuj kun aliaj posedantoj, kaj puitaj blokoj estas reitaj nepaltaj. Separita kapo bloko samtempe forigas la kapon kaj restarigas laŭ la originala bazo kaj kapaco kiel skribeblan buferon sen kapo. Ĉe sukceso `len > 0` de `ptr` ĝis la bloka fino estas skribebla; `len == 0` rekte reciklas la antaŭsufiĝon.

La `IoBuf::into_raw` de `LocalBuf` unue antaŭtigas ne-vakan enlinian ŝarĝon al komuna bloko; forigo de la tokeno ne malfunkciecas la adreson transdonitan al la kerno; vaka enlinia revenas pendan adreson kun nula longeco. La tokeno `LocalRaw` kompleze tenas la originan valoron; `from_raw` rekte repu ĝin.

`LocalBufMut` ne havas enlinan vojejon kaj ne implementas `Clone`: `with_cap` kiam `cap > 0` rekte allokas precize `cap` bajtojn de nuda bloko sen kapo, aldonante neniun kapon, do 4 KiB peto precize atingas la 4 KiB grandeklason de la alocilo; `cap == 0` kaj `new` ne allokas. Unika detruo rekte liberias la nudan blokon.

- `new` / `with_cap` / `with_shared_cap`: krei malplenan valoron, alokigi barem blokon de precize `cap` bajtoj, aŭ unufoje alokigi komunajn ĉefon kaj ŝarĝaĵon, por ke la posta `freeze` povu ilin rekte preni.
- `len` / `cap` / `is_empty` / `remaining_mut`: videbla longeco, kapacito, malplenaĝo-ekzamenado kaj restanta skribebleco。
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: leg-skribo de videblaj bajtoj kaj longeco-ajustado; `set_len` estas `unsafe`.
- `clear`: kaŝas ĉiujn bajtojn, kaj kiam ĝi estas la sola posedanto, la antaŭsufiĝo kiu nuliĝis ĉe la bloka komenco estas rekalkulata en la kapaciton; separita kapo bloko samtempe forigas la kapon kaj restarigas en senkapan staton.
- `reserve`: kiam la restanta kapaco sufiĝas, ne allokas; kiam estas la sola posedanto kaj la tuta bloko sufiĝas, transloĝigas la antaŭsufiĝon reen al la bloka komenco kaj reciklas la antaŭsufiĝon; alie allokas novan nudan blokon, kun kapaco egala al la maksimumo de `len + additional`, `GROW_MIN` (64) kaj duoblo de la malnova kapaco, poste kopias la antaŭsufiĝon.
- `put_slice` / `put_u8`: unue certigu spacon, poste aldonu.
- `split_to_frozen` / `freeze`: falas la unuaj `at` bajtoj aŭ la tutaĵon en neŝanĝeblan `LocalBuf`, kun la ŝanĝebla valoro komunaŭzante la saman blokon kaj ne-overlapeblaj intervaloĵoj; nuda bloko kiam unufoje komunaŭzita ricevas separitan kapon; `freeze` por ŝarĝoj ne super `INLINE_CAP` ŝanĝas al enlinan kopiadon kaj liberias la nudan blokon.

`LocalMutRaw` estas la tokeno transdonata al la kerno; `into_raw` de `LocalBufMut` transdonas ĝian videblan antaŭparton; `into_raw_mut` transdonas la tutan kapaciton.

### Paĝgrandeco kaj alĝustigo

`ALIGN_4K` (4096) estas nur la minimuma alĝustigo por rekta E/S, ne egale al la kerna bazpaĝo: la bazpaĝo de Apple Silicon estas 16 KiB, parto de arm64 Linux estas 64 KiB. La mapolongo de `PageArena`, la rekupera amplekso de `discard_range` kaj la `F_NOCACHE`/rektaskriba depliro de la fono ĉiuj devas esti kalkulataj laŭ la bazpaĝo.

- `page_byte`: la bazpaĝo de la nuna proceo; sur Unix solvita per `sysconf(_SC_PAGESIZE)`; kun `feature = "std"`, kaŝita unufoje per `OnceLock`; en `no_std + alloc`-konstruo, enkurita ĉiufoje sen `OnceLock`; sur Windows, Miri kaj nuda maĝinaro, malpliiĝas al `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; rekta E/S kaj priskribilo-nivela sen-kaŝa transdono ambaŭ uzas tiun gronduleton.
- `page_round_up` / `page_round_down`: rondigas la longon supren/suben al plenaj bazpaĝoj; ĉe superrado de la superrondigo, saturiĝas al `usize::MAX`; se allokigo bezonas, la etoso- kontro ankaŭ rifuzas.
- `PageArena`: `try_new` rondigas la kapaciton supren al plenaj bazpaĝoj; `len` ĉiam estas plentopa daŭro de bazpaĝoj; `discard_range` nur ŝrumpas ene al plenaj bazpaĝoj; transpaĝa intervalo ne miskaptas ankoraŭ vivantajn subpaĝajn datumojn.

### Paĝbloka puto

`SizeClass` estas kvin niveloj de blok-grandeco; `CLASS_CNT` estas 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` estas respektive 1, 2, 4, 16 kaj 64 KB.
- `block_per_arena`: la unuaj tri niveloj havas 64 blokojn por ĉiu paĝblos-areo; `K16` havas 32 blokojn; `K64` havas 16 blokojn.
- `arena_byte_len`: blok-grandeco multplikita per blok-nombro; ĉiam tuta multipliklo de 4KB.
- `for_size`: la plej malgranda nivelo kapabla akcepti tiun grandon; nulo aŭ pli ol 64 KB revenas `None`.

`PoolCfg` priskribas la recuper-strategion; `new` defaŭlte ne konservas paĝblos-areojn; recuperi nur post du sinsekvaj liberaj taktatoj.

- `with_min_keep_arena` / `min_keep_arena`: la minimuma nombro de paĝblos-areoj daŭre konservataj por ĉiu nivelo kiam libera.
- `with_idle_tick_min` / `idle_tick_min`: kiom da sinsekvaj liberaj taktatoj antaŭ ol recuperi estas permesita.

`BufPool` en unu nuklo tenas kvin gradaĵojn de paĝblokokomercojn, ĉiu paĝblokokomerco rekte mapas de la kerno; blokostatoj estas premataj en `u64` bitan mapon: la unuaj 64 paĝblokokomercoj havas siajn uzeblajn bitojn enlinigitajn en la kego, pli grandaj estas metataj en suplemajn bitan mapon. Aloko kaj reveno estas enlinaj varmetoj; revenante nur kiam paĝblokokomerco ŝanĝas de tute plena al havanta libera bloko skribas uzeblan biton, en aliaj situoj la bita mapo ne estas tuŝita. Kego statoj estas metitaj en `UnsafeCell`, ĉiu operaco prenas ekskluzivan prunton nur unufoje ene de la sama alvoko kaj tuj finas, do neniuj prunta konfuzoj ekas kaj la runtime-ĉekoj de `RefCell` ne estas pagataj; `handle_cnt` estas metita kiel la unua kampo de la strukturo, kun la `Rc` nombro kaj la varmeta kampo de la unua kego komunan unuan kaŝilserion; la revena vojo unue legas ĝin, poste decidas ĉu tuŝi la liberan staton.

- `new` / `with_cfg` / `cfg`: kreu puto kaj legu aŭ definu strategion.
- `alloc` / `alloc_for`: pruntu blokon de specita nivelo aŭ de la plej malgranda akceptebla grandeco; la dua revenas `None` por nulo kaj super-grandeco.
- `trim_idle_rss`: ricevas monotona nanosekundajn mezurojn, taksas la altan limon per enta-eksponenta peza glitanta mezvaloro, malmapigas senokupajn paĝeblokojn aŭ ĉu-loke forĵetas rezidajn paĝojn, samtempe liberigas kaŝmemitajn frostitajn kapojn, kaj rezultas la rekuperitan kvanton.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: unuopa aŭ ĉiuj aktivaj blokoj, mapitaj paĝ-blokojaroj kaj mapitaj bajtoj.
- Klado nur pliiĝas la manĝilo-komputilon; kiam la lasta manĝilo estas liberigita, tute libera paĝblos-areo estas rekte demapiigita; okupata paĝblos-areo sinliberiĝas kiam la lasta bloko estas redonita.
- `PoolInner` implementas `ReclaimHook`; la `on_reclaim` de `BufPool` transdonas al `trim_idle_rss`; la kriterio de `has_reclaim` kongruas kun la stabila marĝeno de `trim_idle_rss`: paĝblokzonoj, kiujn oni konservas en stabila stato kaj kiuj jam forĵetis konstantajn paĝojn, ne estas reakireblaj; la libera ciklo povas longe dormi.
- `reclaim_weak`: donas `Weak<dyn ReclaimHook>`-on ligitan al la komuna pulo-stato. La hakilo vivas kun la paĝbloka areo; dum registri rekuperejan hakilon, ne plu bezonas teni `Rc<BufPool>`-on, kiu ekzistas nur por `Weak`.

`PooledBuf` estas pruntita skribebla bloko; disfaro, frostigo aŭ tokeno-liberigo redonas la blokon al la paĝblos-areo.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: videbla longeco, blok-grandeco, nivelo kaj longeco-ajustado.
- `as_slice` / `as_mut_slice` / `set_len`: videblaj bajtoj kaj `unsafe` longeco-ajustado。
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: neinitializita vido de la tuta bloko kaj la adreso de la unua bajto, ne tranĉata de `len`; vokantoj, kiuj konservas antaŭan marĝon kaj falan marĝon, eĉ kun `len` egala nulo, povas direktadrese ajnan ofseton sen mem kaŝmemi bazadreson. `as_uninit_mut` estas `unsafe` metodo; la vokanto devas lasi la videblan antaŭparton resti initializita.
- `open_mut`：Laŭbezone etendi la videblan longon al `offset + need` kaj revenigi skribeblan tranĉon, preterirante la redundan nuligon de jam tute inicializitaj blokoj; nur kiam la tut-bloka semantiko estis antaŭe detruita per neinicializita vido, la ne-skribita fina regiono estas laŭbezone nulita.
- `freeze`: frostigas la videblajn bajtojn en `LocalBuf`, anstataŭas la kapon per bloka kapo kun memora liberiga revoko; la kapo preniĝas el la poleta kaŝmemo kaj redoniĝas kaj kaŝmemiĝas kiam la lasta vido estas dismetita; frostado kaj liberigo en stabila stato ne allokas. Eĉ se ĉiuj poleta teniloj estas liberigitaj, la bloko redoniĝos al la ĝusta paĝebloka regiono; nula valoro redoniĝas rekte.
- Realigi `IoBuf`, `IoBufMut` kaj `SetLen`; la tokeno `PooledRaw` tenas la tutan blokon.

### Kombinatoroj

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` kaj `WriteAtRentExt` estas aŭtomate realigitaj por ĉiuj respondantaj fluoj; ili revenas nativan `impl Future`, sen ksigado.

- `read_exact`: plenigas `0..buf_cap()`; la unua tramo rekte donas la buferon al la fluo, sen enkapsuli per `Slice`, plenigante tuj reite; nur parta lego aŭ `Interrupted` enigas en la daŭriga ciklo; nula kapaco rekte sukcesas, super `u32::MAX` estas rifuzata antaŭ la donado; fonto antaŭtempe finanta raportas `UnexpectedEof`, fluo malgrandiganta la buferon raportas `InvalidData`.
- `write_all`: skribas la tutan initacitan antaŭsufiĝon; la unua tramo samtempe rekte donas la buferon, skribante en unu fojo tuj reite; ricevinto ne akceptanta iun ajn bajton raportas `WriteZero`.
- `write_vec_all`: skribas la tutan vektoron laŭ `total_len`; post parta skribo, la interna kursoro kaŝas la akceptitajn bajtojn, la sekva raŭndo daŭras de la ĝusta pozicio; donas `(rezulto, akceptitaj bajtoj, origina vektoro)`; eĉ ĉe malsukceso donas la skribitan antaŭparton, por ke la vokanto povu juĝi ĉu tuta repliko eblas.
- `write_pair_all`: per `IoPair` unufoje submetas du buferojn; se la transmeta tavolo ne akceptis iujn ajn bajtojn kaj per `Unsupported` rifuzas disigitan-kunigitan skribadon, ĝi aŭtomate revenas al du sinsekvaj `write_all` kaj senŝanĝe redonas ambaŭ buferojn.
- `read_exact_at`: per `&self`, daŭra lokiza legado komenciĝante de `off`; la ofseto antaŭmilitas laŭ progreso; ofseta sumo super `u64` donas `BufError::OffsetOverflow`.
- `write_all_at`: per `&self` skribi la tutan inicializitan antaŭfikson, permesante konkurencajn skribojn al ne-intersekciantaj sekcioj sur la sama manĝilo.

Kiam iu metodo eraras, la bufero revenas kun la eraro.

### Managita kopio

`copy_managed` kaj `copy_managed_pooled` skribu ĉiun pruntitan fenestron de la managita legilo en la skribflanko; la fenestro unue estas kopita en provizora stokejon, poste `consume` retiras ĝin, kaj tiamaniere la skribo estas submetita; tiel la skribo ne pruntas la ĉirkaŭ-bufon de la legilo.

- Ambaŭ komparas la saman cirkaŭiron: re-akiri nur kiam la provizora kapablo ne sufiĉas por la nuna fenestro, else reuzi; la fenestro unue krude kopiata en la provizoron kaj `set_len`, poste `consume` retiriĝas.
- `copy_managed`: la unua raŭndo allokigas fiksitan 64-KB-senkan `LocalBufMut`-on kiel provizoron.
- `copy_managed_pooled`: la unua raŭndo prenas de la puto la plej malgrandan blok-gron akcepteblan laŭ la fenestra grandeco; kiam la fenestro kreskas, ĝi supras ĝis `K64` plej; super ĉiuj niveloj donas `InvalidInput`; la stokeja bloko venas de la puto; ĉe malsukceso aŭ nuligo ĝi estas rekte redonita.
- Ambaŭ revenas la totalan nombron de bajtoj akceptitaj de la skribflanko; nombro super `u64` donas `InvalidData`.

La diferenco inter ambaŭ estas nur la fonto de la stokejo: la unua kreas propran taljun-blokon; la dua reuzas put-blokojn.

### Travidoj kaj kompila portaloj

`std` estas defaŭlte ebligita; post malŝalto, kompilita kiel `#![no_std]` + `alloc`, uzebla sur sen-OS-celoj kiel `aarch64-unknown-none`, `x86_64-unknown-none` k.a.

- `default = ["std"]`: konservas gastan-OS konduton nesanĝe.
- `std`: aldonas nur konverton de `std::io::Error`, kaj transdonas `hio_trait/std` kaj `thiserror/std`.
- La Unix `libc`-dependeco havas siajn defaŭtajn travidojn malŝaltitajn; `#![no_std]`-konstruo per `--no-default-features` do estas uzebla.

Sen `std`, `BufError` ankoraŭ povas transformiĝi al `hio_trait::IoError`; nur la `std::io::Error`-transformo estas portalita. Sur nuda-OS-celoj, paĝbloka allokigo iras per la ĝenerala allokiganto `alloc_zeroed`, liberigo per `dealloc`, kaj `discard_chunk` donas `false`.

### Eraroj

`BufError` havas tri variantojn: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` kaj `OffsetOverflow { off, delta }`. Kun `std` ebligita, la transformo al `io::Error` unuece mapas al `InvalidInput`; sub ajna travida kombino, eblas transformi al `hio_trait::IoError`.

## Detaloj de la Rendimenttaksado

${ ./bench/detail.md }
