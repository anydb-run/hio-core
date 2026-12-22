# hio_buf

hio laiko tarpsnio buferio pagrindinis sluoksnis, vieno branduolio įvykių ratui teikiantis išlygtą saugyklą, kompaktiškus vaizdus, neatominius vietinius savininkus, puslapio išlygtus puslapio blokų baseiną ir be pakuotės skaitymo-rašymo kombinatorių.

Baigiamieji skaitymo-rašymo kvietimai, kol branduolys laiko buferį, naudotojo režime negali palikti išskirtinių rodyklių, o sugrįždami buferį reikia atiduoti nepakeistą. `hio_buf` šiuos apribojimus įtvirtina tipuose: adresas gyvavimo ciklo metu stabilus, savininkas visą dalį perduodamas ir vėl atstatomas, klaida ar atšaukimas neatleidžia priskirtos atminties.

## Našumo vertinimas

${ ./bench.md }

## Pagrindinės savybės

- Perdavimas be aliasių: žetonas laiko visą bloko savininko teises, branduoliui naudojant nėra paklusios nuorodos.
- Adresų stabilumas: įterti pakrovos prieš perduodant branduoliui pakeliamos į bendrą bloką, žetono perkėlimas neatšaukia rodiklių.
- Kompaktiški vaizdai: poslinkiai saugomi `u32` formatu, pakartotinai skardant nebededa priskyrimo.
- Neatominis skaičiavimas: viename procesoriaus branduolyje savininkų skaičius palaikomas paprastais sveikaisiais, taupant atomines instrukcijas.
- Kompaktiškas keistinas savininkas: `LocalBufMut` žymekliuotuoju `Backing` „gryną priskyrimą" ir „bendrinamą galvutę" sugludina į 32 baitus, galūnės kirimas nebejau reikalauja atskiro bazinio adreso lauko.
- Vieno priskyrimo užšalimas: `LocalBufMut::with_shared_cap` tiesiogiai priskiria galvutę ir naudingąją apkrovą, vėliau `freeze` perduoda tik jau esančią galvutę, taupant antrąjį priskyrimą.
- Aktyvių blokų statistika: `BufPool::total_live_block_cnt` suverčia visų penkių dydžio klasių naudojamų blokų skaičių.
- Buferizuotas nulio kopijavimas: sulaužimas tik perduoda nuosavybę; blokas grąžinamas išleidus paskutinį vaizdą, antraštė kešinėma ir iš naujo naudojama base, stabilios būsenos sulaužymas nepriskiria atminties.
- Kompaktūs buferizuoti rankenos: `PooledBuf` ir `ManagedBuf` fiksuotai 24 baitai; ilgis, lygis ir lizdo žymekliai sutalpinti vieną `u32`.
- Laisvų išteklių atstatymas: pagal aktyvaus aukščiausio lygio žymeklį sprendžiama, ar atsiimti žemėlapį, ar vietoje numesti reziduojančius puslapius.
- Puslapio dydžio vienodinimas: `page_byte` skaito proceso bazinį puslapį, `io_align` imo didesnįjį iš bazinio puslapio ir `ALIGN_4K`, `page_round_up` / `page_round_down` naudojami puslapio blokų žemėlapiams ir atkūrimo apimčiai; Apple Silicon 16 KiB puslapys nelaikomas 4 KiB.
- Nesėkmė nenaikina buferio: kombinatorius klaidą ir buferį grąžina kartu.
- Numatyta `no_std` + `alloc`: kompiliuojama ir be operacinės sistemos tikslams, `std` tik prideda standartinės bibliotekos klaidų konversijas.

## Failų išdėstymas

- `src/lib.rs`: modulių eksportai, visi vieši tipai importuojami iš crate šaknies.
- `src/error.rs`: `BufError` ir konversija į `io::Error`.
- `src/sys.rs`: privatieji sistemos kvietimai ir puslapio dydžio talpykla, didelių puslapių žymėjimas, puslapio blokų žemėlapiai ir atleidimas, reziduojančių puslapių šalinimas.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` ir `AlignedBuf`.
- `src/slice.rs`: `Slice` ir skaidymo plėtros savybės skaitymo bei rašymo pusėms `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` ir žetonai `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ir `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` ir `ManagedBuf`, skirti tinklo galinių valdomų priėmimo buferių panaudojimui; `new` konstravimo metu `buf_len` interpretuoja į dydžio klasę ir talpina, `acquire` tiesiogiai pasiskolina bloką iš to žingsnio, viršijus didžiausią žingsnį praneša, kad nepalaikoma.
- `src/comb.rs`: keturios kombinatorių savybės, taip pat `copy_managed` ir `copy_managed_pooled`.
- `examples/buf_basic.rs`: pilnas įvykdomas demonstracinis pavyzdys.

## Naudojimas ir sąsaja

```rust
//! `hio_buf` branduolys: išlygta saugykla ir kompaktiški vaizdai, neatominiai vietiniai savininkai,
//! puslapio išlygtas puslapio blokų baseinas, bei nuominis srauto kombinatorius,
//! viską vairuoja paprastas vienfailio vykdytojas per fragmentuotą simuliacinį perdavimą.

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

/// Dabartiniame gredelyje `fut` vykdoma iki pabaigos.
///
/// Kiekvienas žemiau esantis simuliacinis perdavimas baigiasi be prabudimo, vienas aktyvus ciklas pakanka.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmentų šaltinis: vienas `read` atiduoda ne daugiau nei `frag` baitų.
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
    // SAFETY: žemiau esanti kopija tiksliai inicializuoja `0..take`, o `set_len` paskelbia tą patį diapazoną.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAUGUMAS: nuo `pos` naudingoje apkrovoje yra `take` skaitomi baitai,
    // tikslinis buferis laiko `buf_cap()` rašomų baitų.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAUGUMAS: aukščiau kopijavimas tiksliai inicializavo pirmuosius `take` baitus.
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

/// Fragmentų paskirtis: vienas `write` priima ne daugiau nei `frag` baitų.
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
      // SAUGUMAS: skaidant kiekvienas savarankiškas buferis atitinka vieną galiojantį įrašą,
      // `take` vis tiek krenta į tą skaitymo intervalą.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAUGUMAS: `raw` yra vienintelis šioje kviete neatstatytas žetonas.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Valdomas šaltinis: `fill_buf` pasiskolina langą su ne daugiau nei `frag` baitų.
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
  // Išlygta saugykla ir kompaktiškas vaizdas. `slice_mut` atidaro rašomąjį langą,
  // `read_exact` jį užpildo, `into_inner` grąžina savininką, vėliau `slice`
  // skaito inicializuotą prefiksą, be antrkartinio priskyrimo.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Du savarankiški buferiai sujungiami į vieną išsklaidyto-surinkto vektorius, vienkartiniam kvietimui.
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

  // Vietinis savininkas. Užšaldytas prefiksas ir užšaldyta pabaiga dalijasi tuo pačiu priskyrimu,
  // segmentavimas nesukelia kopijavimo, blokas tampa vienu savininku ir atimamas.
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

  // Puslapio blokų baseinas. Paimamas mažiausias tinkamas žingsnio blokas, fragmentais užpildomas ir užšaliamas be kopijavimo;
  // užšaldyto vaizdo atmetimas grąžina bloką, laisva puslapio blokų sritis atleidžiama sekančiame kirime.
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

  // Nuominis kombinatorius. `read_exact` užpildo fragmentų šaltinį, `write_all` ištuština fragmentų paskirtį,
  // `copy_managed_pooled` leidžia valdomo skaitytuvo langą tekti per tą patį baseino bloką.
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

Pilnas veikiančio demo žiūrėkite [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Sąsaja

### Atviesta saugykla

`AlignedBuf` pradinis adresas atviestas pagal `ALIGN_4K` (4096 baigtys), struktūra užima 24 baigtys, skirta tiesiam skaitymui ir rašymui; ji eksklūzviai valdo visą bloko priskyrimą, gali būti perkeliama tarp gijų, bet nesidalina rašomosiomis baitymis.

- `try_with_cap` / `with_cap`: priskiria `cap` baigčių, matomas ilgis lygus nuliui; jei išdėstymas to negali atvaizduoti, pirmasis grąžina `BufError::CapOverflow`, antrasis tiesiog panikuoja.
- `with_zeroed`: priskiria `cap` baigčių ir suinitializuoja nuliais, matomas ilgis lygus talpai.
- `from_slice`: priskiria ir kopijuoja `src`, matomas ilgis lygus skardės ilgiui.
- `cap` / `len` / `is_empty`: talpa, matomas ilgis ir tuštumo tikrinimas.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: pirmos baitys adresas ir matomas prefiksas.
- `clear` / `truncate` / `set_len`: paslėpti visus baitus, nutarpti, pakeisti matomą ilgį; `set_len` yra `unsafe`, kviestysis privalo užtikrinti, kad naujas ilgis neviršytų talpos.

Tuščios reikšmės naudoja paklusią rodiklį adresu `ALIGN_4K`, nulio ilgio skardės vis tiek teisėtos; `Deref`, `AsRef` ir `AsMut` visos rodo į matomą prefiksą. `IoBuf` žetonas yra adresas, talpa ir ilgis, `IoBufMut` be to visą talpą perduoda branduoliui.

### Kompaktiški vaizdai

`Slice<B>` viršutinio buferio pagrindu saugo `start..end`, du poslinkiai sutrumpinami iki `u32`, `Slice<Vec<u8>>` 64-bitėms tikslams tiksliai 32 baitai, 32-bitėms 20 baitų, pakartojamas segmentavimas nepriskiria.

- `Slice::new` / `new_mut`: atitinkamai pagal suinitializuotą prefiksą ir rašomąją talpą tikrina diapazoną; viršijant ribas grąžina `BufError::SliceOutOfBound`, kai pabaigos poslinkis netelpa į `u32`, grąžina `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: atsiima arba paskolina savininką, pastarosios dvi išeina iš vaizdo.
- `start` / `end` / `range`: absoliutūs vaizdo poslinkiai pagrindiniame buferiuje.
- `flatten`: du vaizdų sluoksnius sujungia į vieną, poslinkiai skaičiuojami nuo išorinio buferio.
- `IoBufExt::try_slice` / `slice`: kiekvienam tik skaitymo buferiui iškarpia vaizdą, `slice` viršijant ribas panikuoja.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: kiekvienam rašomam buferiui iškarpia rašomąjį vaizdą.

`Slice` įgyvendina `IoBuf`, `IoBufMut` ir `SetLen`: skaidant pagrindinis adresas perkeltas į matomą pradžią, žetonas laiko visą bloko priskyrimą, atkuriant pagal žetoną atstatomas tas pats vaizdas.

### Dvipadė vektorius

`IoPair<A, B>` yra dviejų buferių pora, laukai vieši, vienu kvietimu galima pateikti abu segmentus.

- `new` / `into_inner`: apvalkymą ir dviejų savininkų atsiėmimą.
- `IoVecBuf`: `vec_len` visada 2, `total_len` – dviejų suinitializuotų ilgių suma, `into_raw_vec` parašo daugiausiai du įrašus.
- `IoVecBufMut`: `total_cap` – dviejų talpų suma, `into_raw_mut_vec` parašo daugiausiai du rašomuosius įrašus, `set_vec_len` pirmiausia užpildo pirmąjį segmentą, tada priskiria antrąjį.

Išskaidžius pirmąjį buferį, žetoną pirmiausia laiko sargas; kai antrasis skaidymas panikuotų, sargas atkurtų pirmąjį – nei nededint, nei dvigubai nenaikinant.

### Vietinis savininkas

`LocalBuf` ir `LocalBufMut` priklauso tik vienam procesoriaus branduoliui, nuorodų skaitiklis – `Cell<u32>` struktūroje, tipas ženklinamas kaip nei `Send`, nei `Sync`.

`LocalBuf` turi tris saugojimo būdus: apkrovos, neviršijančios `INLINE_CAP` (23 baitų), dedamos į reikšmės vidų; statinės apkrovos skolinamos iš `&'static [u8]`; didesnės apkrovos dedamos į bendrinamus blokus. Bendrinami blokai turi du antraščius: įprastame bloke 16 baitų `RcShared` ir apkrova talpinami vienoje alokacijoje, o atskirtas antraštis `DetachedShared` alokuojama atskirai ir nurodo tikslaus dydžio žalią bloką. Tik `LocalBuf` įgyvendina `Clone`: įterstos apkrovos kopijuojamos po baitą, statinės apkrovos bendrinamos, bendrinamo bloko skaitiklis didinamas.

`LocalBuf` įgyvendina `Deref<Target = [u8]>` ir `AsRef<[u8]>`, o `LocalBufMut` papildomai – `DerefMut` ir `AsMut<[u8]>`.

- `INLINE_CAP`: įterstos apkrovos riba, konstanta 23.
- `new` / `from_static`: tuščios reikšmės nepriskiria, statiniai pakrovai nekopijuoja.
- `copy_from_slice`: apkrovą kopijuoja į įterptą reikšmę arba į paprastą bendrinį bloką.
- `from_vec`: iki `INLINE_CAP` apkrovą kopijuoja įterptai; didesnę apkrovą tiesiog perima `Vec` krūvinį priskyrimą, nekopijuoja ir neperiskiria; tuščią vektorių tvarko kaip paprastą kopijavimą ir pats atlaisvina.
- `len` / `is_empty` / `as_slice`: matomos baitys.
- `slice`: įterti pakrovos kopijojamos į naują įtertią reikšmę; statiniai ir bendri blokai dalinami be kopijavimo, bendras blokas pirmiausia didinamas, tada rodiklis perkeliamas.
- `split_to` / `split_off`: nurodytoje vietoje matomos baitys suskaidomos į dvi dalis, bendri blokai tik didina nuorodas ir perkelia rodiklius, įterti pakrovai kopijojami vietoje.
- `try_into_mut`: sėkminga tik tada, kai apkrova yra paprastas bendrinis blokas arba atskirta antraštė blokas ir `ref_cnt == 1`; įterpta, statinė, dar turinti kitų savininkų bei poolizuoti blokai grąžinami nepakeisti. Atskirta antraštė blokas tuo pačiu atskiria antraštę, pagal pradinį bazinį adresą ir talpą atkuriamas be antraštės rašomas buferis. Sėkmės atveju `len > 0` nuo `ptr` iki bloko pabaigos yra rašoma, `len == 0` tiesiog atgaivinamas prefiksas.

`LocalBuf` `IoBuf::into_raw` pirmiausia ne tuščią įtertią pakrovą pakelia į bendrą bloką, žetono perkėlimas neatšaukia branduoliui perduoto adreso; tuščias įtertas grąžina nulio ilgio paklusią adresą. Žetonas `LocalRaw` visiškai laiko originalią reikšmę, `from_raw` ją tiesiogiai atsiima.

`LocalBufMut` neturi įtertojo kelio, taip pat neįgyvendina `Clone`: `with_cap`, kai `cap > 0`, tiesiogiai priskiria tiksliai `cap` baitynų be antraštės žalią bloką, be jokios antraštės, todėl 4 KiB prašymas tiksliai atitinka priskyrimo 4 KiB dydžio klasę; `cap == 0` ir `new` taip pat nepriskiria. Išimtinė destrukcija tiesiog atlaisvina žalią bloką.

- `new` / `with_cap` / `with_shared_cap`: sukuria tuščią reikšmę, alokuoja žalią bloką tiksliai `cap` baitų arba vienu metu alokuoja bendrinamą antraštę ir apkrovą, kad vėlesniam `freeze` būtų tiesiog perduota.
- `len` / `cap` / `is_empty` / `remaining_mut`: matomas ilgis, talpa, tuštumo tikrinimas ir likę rašomi.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: matomų baigčių skaitymas, rašymas ir ilgio koregavimas, `set_len` yra `unsafe`.
- `clear`: paslepia visus baitus ir, kai yra vienintelis savininkas, bloko pradą tuštį prefiksą priskaišto talpai; atskirta antraštė blokas tuo pačiu atskiria antraštę, atkuriamas be antraštės būsena.
- `reserve`: likusi talpa pakankama – nepriskiria; vienintelis savininkas ir visas blokas tinka – prefiksą perkelia į bloko pradą ir atgaivina; kitaip priskiria naują žalią bloką, talpa – didžiausia iš `len + additional`, `GROW_MIN` (64) ir senos talpos dvigubo, tada kopijuoja prefiksą.
- `put_slice` / `put_u8`: pirmiausia užtikrinamas vietas, tada pridedama.
- `split_to_frozen` / `freeze`: pirmuosius `at` baitus arba visą segmentą užšalina į skaitomą tik `LocalBuf`, bendrinant tą patį bloką su keičiamąja reikšme ir nesikertančiu diapazonu; be antraštės blokas pirmą kartą bendrinant prideda atskirtą antraštę, `freeze` iki `INLINE_CAP` apkrovai pakeičia įterptu kopijavimu ir atlaisvina žalią bloką.

`LocalMutRaw` yra žetonas, perduodamas branduoliui; `LocalBufMut` `into_raw` perduoda jo matomą prefiksą, `into_raw_mut` – visą talpą.

### Puslapio dydis ir išlyga

`ALIGN_4K` (4096) tik mažiausias tiesiogaus I/O išlygimas, nelygu branduolio bazinis puslapis: Apple Silicon bazinis puslapis 16 KiB, kai kuriose arm64 Linux 64 KiB. `PageArena` žemėlapio ilgis, `discard_range` atkūrimo apimtis bei galinių `F_NOCACHE`/tiesiogaus rašymo poslinkiai turi būti skaičiuojami pagal bazinį puslapį.

- `page_byte`: dabartinio proceso bazinis puslapis, Unix sistemoje nustatomas per `sysconf(_SC_PAGESIZE)`; kai `feature = "std"` talpykla `OnceLock` talpinama tik kartą, `no_std + alloc` versijoje kiekvieno iškvietimo metu ieškoma, `OnceLock` nenaudojamas; Windows, Miri ir grynai metalinis atvejis grįžta į `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`, tiesiogus I/O ir aprašytojo lygio be talpyklos perdavimas vienaip naudoja šį grūdelį.
- `page_round_up` / `page_round_down`: ilgį suapvalina aukštyn/apačią iki pilno bazinio puslapio; viršijimas apvalinant aukštyn prisotina iki `usize::MAX`, kai reikalingas priskyrimas, vis tiek atmetama per išdėstymo patikrinimą.
- `PageArena`: `try_new` talpą apvalina aukštyn iki pilno bazinio puslapio, `len` visada pilno bazinio puslapio kartotinis skaičius; `discard_range` tik susiaurina iki pilno puslapio, puslapį apimančiai sričiai nepavojinga gyvoms subpuslapio duomenims.

### Puslapių blokų rezervaras

`SizeClass` – penkios blokų dydžių klasės, `CLASS_CNT` – 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` atitinkamai 1, 2, 4, 16 ir 64 KB.
- `block_per_arena`: pirmosios trys klasės turi po 64 blokus puslapio blokų zonoje, `K16` – 32 blokus, `K64` – 16 blokus.
- `arena_byte_len`: bloko dydis padaugintas iš blokų skaičiaus, visada 4 KB sveikasis daugiklis.
- `for_size`: mažiausia klasė, galinti talvinti nurodytą dydį, nuliui ar virš 64 KB grąžina `None`.

`PoolCfg` apibrėžia atstatymo politiką, `new` pagal nutylėjimą nelaiko puslapių blokų zonų, atstatoma tik po dviejų iš eilės laisvų takso.

- `with_min_keep_arena` / `min_keep_arena`: kiekvienai klasei laisvą būseną bent tiek puslapių blokų zonų turi išlaikyti.
- `with_idle_tick_min` / `idle_tick_min`: kiek iš eilės laisvų takso būtina, prieš leidžiant atstatymą.

`BufPool` viename branduolyje laiko penkių laiptų puslapio blokų zonas, kiekviena zona tiesiogiai atvaizduojama iš branduolio, bloko būsena suspausta į `u64` bitų žemėlapį: pirmųjų 64 zonų laisvumo bitai įterpti skaidytuvėje, likusios dedamos į papildomą bitų žemėlapį. Priskyrimas ir grąžinimas yra įterptas karštas takas; grąžinant tik tada rašomas laisvumo bitas, kai zona pereina iš pilnos į turinčią laisvų, kitais atvejais bitų žemėlapiu nesiliela. Skaidytuvės būsena laikoma `UnsafeCell`, kiekvienas veiksmas to pačiame kvietime tik kartą paima išimtinį skolinimą ir jį iškart baigia, neiškyla skolinimo konfliktų ir neįsiskaičiuojama `RefCell` vykdomojo laiko patikra; `handle_cnt` dedama pirmu struktūros lauku, bendrinant pirmąjį kešo eiluopdį su `Rc` skaitikliu ir pirmos skaidytuvės karštu lauku, grąžinimo takas pirmiausiai jį perskaito, tada nusprendžia, ar liesti laisvumo būseną.

- `new` / `with_cfg` / `cfg`: sukuria rezervarą ir skaito arba nustato politiką.
- `alloc` / `alloc_for`: paskolina nurodytos klasės arba mažiausio talpintojo dydžio bloką, pastarasis nuliui ir per dideliam dydžiui grąžina `None`.
- `trim_idle_rss`: priima monotonišką nanosekundes skaitymą, per visai skaitmeninį eksponentinį svorintą slenkamąjį vidurkį įvertina aukštąjį vandens lygį, atmapuoja laisvas puslapio blokų sritis arba vietoje meta rezidentinius puslapius, tuo pa metu atleidžia kešuotas sulaužtas antraštes, grąžina atgaivinimo kiekį.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: vieno ar visų lygių veikiantys blokai, ženklinami puslapių arenai bei ženklinamų baitų skaičius.
- Kopijavimas tik didina rankovių skaičių; atlaisvinus paskutinę rankovę, visiškai laisvos puslapių blokų zonos nedelsiant atžemėlapiojamos, užimtos zonos atlaisvinamos, kai grąžinamas paskutinis blokas.
- `PoolInner` implementuoja `ReclaimHook`, `BufPool` `on_reclaim` perveda į `trim_idle_rss`; `has_reclaim` kriterijus atitinka `trim_idle_rss` stabiliosios būsenos maržą, blokelio sritys, kuriose išlaikoma stabilioji būsena ir atmesti rezidentiniai lapai, nelaikomos atgaivinamomis, todėl laukiantis ciklas gali ilgai miegoti.
- `reclaim_weak`: grąžina su bendru baseino būseną susietą `Weak<dyn ReclaimHook>`. Kablys gyvuoja kartu su puslapio blokų sritimi, variklio atkūrimo kablio registravimui nereikia išlaikyti papildomo `Rc<BufPool>`, egzistuojančio vien dėl `Weak`.

`PooledBuf` yra paskolintas rašomas blokas, naikinimas, užšaldymas arba žetono atlaisvinimas bloką grąžina į puslapių blokų zoną.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: matomas ilgis, bloko dydis, klasė ir ilgio koregavimas.
- `as_slice` / `as_mut_slice` / `set_len`: matomos baitys ir `unsafe` ilgio koregavimas.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: viso bloko neinizializuotas vaizdas ir pirmojo baito adresas, nepaveiktas `len` nutraukimo; kviestysis, išsaugantis headroom/tailroom, kai `len` lygus nuliui, gali tiesiogiai adresuoti bet kokį poslinkį, be atskiro bazinio adreso kešavimo. `as_uninit_mut` yra `unsafe` metodas; kviestysis privalo išlaikyti matomą prefiksą inicializuotą.
- `open_mut`：poreikio atveju praplečia matomą ilgį iki `offset + need` ir grąžina keičiamą skirtinę, praleidžia dubliuotą nuliavimą jau pilnai inicializuotiems blokams; tik tuo atveju, kai visa bloko semantika buvo pažeista rašant per neinizializuotą rodmenį, poreikio atveju nulimi užpildo nerašytą galinį regioną.
- `freeze`: sulaužia matomus baitus į `LocalBuf`, antraštestę pakeičia bloko antraštestim, turinčiu custom atleidimo paskambinimą; antraštė išimama iš base kešo, grąžinama ir kešuojama išnaudojus paskutinį vaizdą; stabilios būsenos sulaužimas ir atleidimas nepriskiria atminties. Net kai visos base rankenos atleistos, blokas grąžinamas į tinkamą puslapio blokų sritį; tuščios vertės tiesiogiai grąžinamos.
- Įgyvendina `IoBuf`, `IoBufMut` ir `SetLen`; žetonas `PooledRaw` laiko visą bloką.

### Kombinatoriai

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ir `WriteAtRentExt` visiems atitinkamiems srautams automatiškai įgyvendinami, grąžina natūralų `impl Future`, neapakuota.

- `read_exact`: užpildo `0..buf_cap()`; pirmas takas tiesiogiai perduoda buferį sraui, be `Slice` apvartymo, užpildžius grąžina, tik dalinis skaitymas arba `Interrupted` eina į tęstinimo ciklą; nulinė talpa tiesiog sėkminga, didesnę nei `u32::MAX` atmetama prieš perduodant; jei šaltinis ankstesne pabaigoje – `UnexpectedEof`, srautas buferį sumažina – `InvalidData`.
- `write_all`: išrašo visą inicijuotą prefiksą; pirmas takas taip pat tiesiogiai perduoda buferį, vienu traukimu užrašius grąžina; gavėjas nei vieno baito nepriėmus – `WriteZero`.
- `write_vec_all`: pagal `total_len` užrašo visą vektorius, dalinį rašymą vidinis kursorius slėpia priimtus baitus, kitas ciklas tęsia nuo teisingos vietos; grąžina `(rezultatas, priimti baitai, pirminis vektorius)`, pralaimėjimo atveju taip pat pateikia parašytą prefiksą, kad kviečiantysis galėtų nuspręsti, ar galima visą atkarpką atlikti iš naujo.
- `write_pair_all`: per `IoPair` vienu metu pateikia du buferio segmentus; jei perdavimo sluoksnis nepriima nė vieno baito ir atmeta sklidinio-surinkimo rašymą `Unsupported`, automatiškai pereina prie dviejų seiklinių `write_all` ir abu buferius grąžina nepakitusius.
- `read_exact_at`: su `&self` sekliai skaityti nurodytoje `off` vietoje, poslinkis su progresu perkeliamas; poslinkių sumai, viršijusiai `u64`, – `BufError::OffsetOverflow`.
- `write_all_at`: su `&self` nurodo vietą ir parašo visą suinitializuotą prefiksą, leidžiant konkurencinį rašymą į nesikertančius segmentus toje pačioje rankenėje.

Kiekvienam metodui klaidos atveju buferis grąžinamas kartu su klaida.

### Valdoma kopija

`copy_managed` ir `copy_managed_pooled` valdomo skaitytojo kiekvieną paskolintą langą rašo į rašymo galą; langas pirmiausia kopijojamas į tarpinį buferį, tada `consume` jį nutraukia, ir tik tada pateikiamas rašymas, todėl rašymas nesinaudoja skaitytojo žiedo buferiu.

- Abu dalijasi tuo pačiu ciklu: laikinoji talpa gaunama iš naujo tik kai nesuteikia dabartiniam langui, kitaip panaudojama; langas pirmiausia žali kopijojamas į laikinąją ir `set_len`, paskui `consume` atleidžia.
- `copy_managed`: pirmajame rate priskiriama fiksuoto 64 KB be galvutės `LocalBufMut` laikinoji talpa.
- `copy_managed_pooled`: pirmajame ratui pagal lango dydį iš rezervaro paimamas mažiausias talpintis blokas, lango augant – daugiausiai iki `K64`, viršijant visas klases – `InvalidInput`; tarpinis blokas iš rezervaro, nesėkmei ar atšaukimui tiesiogiai grąžinamas.
- Abu grąžina rašymo galą priimtas baitys bendrą skaičių, skaičiavimui, viršijusiam `u64`, – `InvalidData`.

Skirtumas tik tarpinių šaltiniuose: pirmasis sukasi savo krūvos bloką, antrasis – naudoja rezervaro blokus.

### Savybės ir kompiliavimo vartai

Numatyta įjungta `std`; išjungus kompiliuojama `#![no_std]` + `alloc`, galima naudoti be operacinės sistemos tikslams, pvz., `aarch64-unknown-none`, `x86_64-unknown-none`.

- `default = ["std"]`: palaiko šeimininko elgseną nepakeistą.
- `std`: tik prideda `std::io::Error` konversiją bei skaidriai perduoda `hio_trait/std` ir `thiserror/std`.
- Unix `libc` priklausomybės numatytos savybės išjungtos, todėl `--no-default-features` `#![no_std]` versija naudojama.

Be `std`, `BufError` vis dar konvertuojamas į `hio_trait::IoError`, tik `std::io::Error` konversija vartinama. Grynai metaliniame tikslume puslapio blokų priskyrimas eina per globalaus priskyrėjo `alloc_zeroed`, atleidimas per `dealloc`, `discard_chunk` grąžina `false`.

### Klaidos

`BufError` turi tris variantus: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ir `OffsetOverflow { off, delta }`. Įjunkus `std` konversija į `io::Error` vienodai žemėlapiuojama į `InvalidInput`; bet kokiu savybių deriniu galima konvertuoti į `hio_trait::IoError`.

## Veikimo vertinimo detalės

${ ./bench/detail.md }
