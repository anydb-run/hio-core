# hio_buf

Die bufferfundamentlaag van die hio-runtime; verskaf gelykgestelde opberging, kompakte weerspieëls, nie-atomiese plaaslike eienaars, blaggelyk bladblokswemme en sonder-inblikking lees-skrystelers aan die enkelkern-gebeurtenisloop.

Gevolgde lees-skryf-oproepes: terwyl die kern die buffer hou, mag die gebruikersmod nie 'n eksklusiewe wyser agterlaat nie, en die buffer moet na terugkeer soos dit is oorhandig word. `hio_buf` fiks hierdie beperkings in tipes: adresse bly stabiel oor die hele lewensiklus, eienaarskap word heel oorhandig en dan herbou, en swak of kansellasie lek nie toewysings nie.

## Prestasie-evaluasie

${ ./bench.md }

## Kernkenmerke

- Oorgawes laat geen aliase nie: die teken hou die volledige blokeienaarskap, en daar is geen sweefverwysings nie terwyl die kern dit gebruik.
- Adresstabiliteit: inlyn-laades word voor oorgawe aan die kern opgewaart na 'n gedeelde blok, en die verwydering van die teken laat die wysers nie ongeldig word nie.
- Kompakte aansigte: afstande word in `u32` gestoor, herhaaldelike snye allokeer nie meer nie.
- Nie-atoomrekeninge: 'n enkele kern gebruik gewone heelgetalle om die eienaarsaantal te onderhou, en bespaar so atomêre instruksies.
- Kompakte veranderbare eienaar: `LocalBufMut` gebruik 'n gemerkte `Backing` om 'n "skaal toewysing" en 'n "gedeelde kop" binne 32 byte in te druk; die voorste-rand herwinning hoef nie meer 'n aparte basisveld nie.
- Enkel-toewysing bevries: `LocalBufMut::with_shared_cap` wys die kop en belasting direk toe; `freeze` dra slegs die bestaande kop oor en spaar die tweede toewysing.
- Aktiewe blokstatistiek: `BufPool::total_live_block_cnt` som die aantal in-gebruik blokke oor vyf grootteklasse op.
- Gepoolde nul-kopie: vries draai slegs eienaarskap oor; die blok word teruggegee wanneer die laaste vertoning vrygestel word; die kop word binne die poel gebuffer en hergebruik; stabiele-vriesing verrig geen toewysing nie.
- Kompakte gepoolde handvatsels: `PooledBuf` en `ManagedBuf` is vas op 24 grepe; lengte, vlak en gleufmerker word in een `u32` ingedruk.
- Vrye herwinning: beslis op grond van die aktiewe hoogwatermerk of onkoppeling of op-plek verworping van permanente blaaie.
- Blaggrootte-unifisering: `page_byte` lees die proses se basisblad, `io_align` neem die groter van die basisblad en `ALIGN_4K`; `page_round_up` / `page_round_down` dien vir bladblok-kaart en herwinningsreek; Apple Silicon se 16 KiB blaae word nie as 4 KiB behandel nie.
- Mislukking verloor nie buffers nie: die komponer gee die fout saam met die buffer terug.
- Standaard `no_std` + `alloc`: kan ook vir sonder-bestuurstelsel-doelwitte gekompilêr word; `std` voeg slegs standaardbibliotek-foutomskrywings by.

## Lêeindeling

- `src/lib.rs`: module-eksport, alle openbare tipes word van die crate-wortel geïmporteer.
- `src/error.rs`: `BufError` en die omskakeling na `io::Error`.
- `src/sys.rs`: privaat stelseloproepes en blaggrootte-cache, grootbla-aanjag, bladblok-kaart en vrylating, permanente blaa-onttre.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` en `AlignedBuf`.
- `src/slice.rs`: `Slice` en die sny-uitbreidingskenmerke vir lees- en skryfkant `IoBufExt` en `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` en tokens `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` en `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` en `ManagedBuf`, vir hergebruik van bestuurd ontvankbuffer by netwerkagters; `new` ontleed `buf_len` na 'n grootteklas en cache dit by konstruksie; `acquire` leen direk 'n blok op daardie vlak, en meld onondersteuning wanneer die maksimum vlak oortref word.
- `src/comb.rs`: vier komponeringskenmerke, asook `copy_managed` en `copy_managed_pooled`.
- `examples/buf_basic.rs`: volledige uitvoerbare voorbeeld.

## Gebruik en koppelvlak

```rust
//! Doochdeur die kern van `hio_buf`: gelykgestelde opberging en kompakte weerspieëls, nie-atomiese plaaslike eienaars,
//! 'n blaggelyk bladblokswem en 'n leenskemasemblaar,
//! alles gedryf deur 'n eenvoudige enkel-lêerrunner oor versplinterde gesimuleerde oordragte.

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

/// Dryf `fut` op die huidige draad tot voltooiing.
///
/// Elke gesimuleerde oordrag hieronder eindig sonder om 'n wakkeroproep te wag; een besige lus is genoeg.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmentbronne: 'n enkele `read` lewer hoogstens `frag` byte uit.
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
    // VEILIGHEID: Die kopie hieronder initialiseer presies `0..take`, en `set_len` publiseer dieselfde reeks.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // VEILIGHEID: van `pos` in die belasting af is daar `take` leesbare byte,
    // die teikenbuffer hou `buf_cap()` skryfbare byte.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // VEILIGHEID: Die kopie hierbo het presies die eerste `take` byte geïnisieer.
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

/// Fragmentbestemmings: 'n enkele `write` ontvang hoogstens `frag` byte.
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
      // VEILIGHEID: Na die opbreking het elke eienaarsbuffer 'n geldige inskrywing,
      // `take` val steeds binne daardie leesbare reeks.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // VEILIGHEID: `raw` is die enigste onomgekerde token in hierdie oproep.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Bestuurd bronne: `fill_buf` leen 'n venster van hoogstens `frag` byte uit.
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
  // Gelykgestelde opberging en kompakte weerspieëls. `slice_mut` opening 'n skryfvenster,
  // `read_exact` vul dit, `into_inner` gee die eienaar terug, en dan lees `slice`
  // die geïnisieerde voorwoorde sonder 'n tweede toewysing.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Twee eienaarsbuffer word saamgesmelt tot een verstrooi-samestel-vektor vir 'n enkele oproep.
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

  // Plaaslike eienaars. Die bevriesde voorwoorde en bevriesde stert deel dieselfde toewysing,
  // skandering veroorsaak geen kopie nie; blokke word teruggevat wanneer hulle die enigste eienaar word.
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

  // Bladblokswem. Neem die kleinste toereikende vlak se blok, vul met fragmentlees en bevries sonder kopie;
  // wanneer die bevriesde weerspieël onttrek word, word die blok teruggegee; die leë bladblokreeks word die volgende snoei ontkaart.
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

  // Lenskemasemblaar. `read_exact` vul die fragmentbron, `write_all` leeg die fragmentbestemming,
  // `copy_managed_pooled` laat die bestuurd leser se venster deur dieselfde gepoolde blok vloei.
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

Vir ’n volledige uitvoerbare demonstrasie, sien [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Koppelvlak

### Gealigneerde stoor

Die beginadres van `AlignedBuf` is gealigneer volgens `ALIGN_4K` (4096 byte), die struktuur beslaan 24 byte, vir direkte lees/skryf; dit het eksklusiewe eienaarskap oor die volledige toewysing, kan oor draadjes beweeg word, maar deel nie skryfbare byte nie.

- `try_with_cap` / `with_cap`: wys `cap` byte toe, sigbare lengte is nul; as die uitleg nie verteenwoordig kan word nie, gee die eerste een `BufError::CapOverflow` terug, die tweede panikeer direk.
- `with_zeroed`: wys `cap` byte toe en nul-initialiseer hulle, sigbare lengte gelyk aan kapasiteit.
- `from_slice`: wys toe en kopieer `src`, sigbare lengte gelyk aan snylengte.
- `cap` / `len` / `is_empty`: kapasiteit, sigbare lengte en leegheidstoets.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adres van die eerste byte en sigbare voorvoeësel.
- `clear` / `truncate` / `set_len`: verberg alle grepe, kap af, pas sigbare lengte aan; `set_len` is `unsafe`; die aanroeper moet verseker dat die nuwe lengte die kapasiteit nie oorskry nie.

Leë waardes gebruik 'n sweefwyser met adres `ALIGN_4K`, nul-lengte snye is steeds geldig; `Deref`, `AsRef` en `AsMut` wys almal na die sigbare voorvoeësel. `IoBuf` se teken is adres, kapasiteit en lengte, `IoBufMut` gee ook die volledige kapasiteit aan die kern oor.

### Kompakte aansigte

`Slice<B>` stoor `start..end` bo die onderliggende buffer; twee verskuiwings word in `u32` geper, `Slice<Vec<u8>>` is op 64-bit-doelwitte presies 32 byte, op 32-bit-doelwitte 20 byte, en her-skandering wys nie toe nie.

- `Slice::new` / `new_mut`: toets bereik teenoor gepaste voorvoeësel skryfbare kapasiteit; buite bereik gee `BufError::SliceOutOfBound` terug, as die einde-afstand in `u32` nie inpas nie, gee `CapOverflow` terug.
- `into_inner` / `as_inner` / `as_inner_mut`: haal of leen die eienaar, die laaste twee stap uit die aansig.
- `start` / `end` / `range`: absolute afstande in die onderliggende buffer.
- `flatten`: Smelt twee weerspieël-lae in een; verskuiwings is relatief aan die buitenste buffer.
- `IoBufExt::try_slice` / `slice`: sny 'n aansig vir elke slegs-lees buffer, `slice` panikeer by buite-bereik.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: sny 'n skryfbare aansig vir elke skryfbare buffer.

`Slice` implementeer `IoBuf`, `IoBufMut` en `SetLen`: by ontbinding word die onderliggende adres na die sigbare begin opgeskuif, die teken hou die volledige toewysing, en by herstel word dieselfde aansig volgens die teken heropgebou.

### Tweesegment-vektor

`IoPair<A, B>` is 'n paar van twee buffers, velders is openlik, en een aanroep dien beide segmente in.

- `new` / `into_inner`: verpak en haal die twee eienaars terug.
- `IoVecBuf`: `vec_len` is altyd 2, `total_len` is die som van die twee geïnisialiseerde lengtes, `into_raw_vec` skryf hoogstens twee items.
- `IoVecBufMut`: `total_cap` is die som van twee kapasiteite, `into_raw_mut_vec` skryf hoogstens twee skryfbare items, `set_vec_len` vul eers die eerste segment vol en skakel dan die tweede toe.

Na die eerste buffer se ontbinding hou die wagter eers die teken, as die tweede ontbinding panikeer, herstel die wagter die eerste een, nog geen lekkasie nie en nog geen dubbelvrystelling nie.

### Plaaslike eienaars

`LocalBuf` en `LocalBufMut` behoor slegs tot een kern, verwysingsrekening is in `Cell<u32>`, die tipe is as nog `Send` ook `Sync` gemerk.

`LocalBuf` het drie stoormaniere: lasse wat nie `INLINE_CAP` (23 bytes) oorskry nie, word in die waarde self gestoor; statiese lasse lei `&'static [u8]`; groter lasse word in 'n gedeelde blok geplaas. Gedeelde blokke het twee koppe: 'n gewone blok plaas die 16-byt `RcShared` en die las in dieselfde toewysing, terwyl die loskop `DetachedShared` aparte toewysing het en na 'n naakte blok van presiese grootte wys. Slegs `LocalBuf` implementeer `Clone`: inlyn-lasse word byt vir byt gekopies, statiese lasse word gedeel, en gedeelde blokke kry een by.

`LocalBuf` implementeer `Deref<Target = [u8]>` en `AsRef<[u8]>`, en `LocalBufMut` voeg `DerefMut` en `AsMut<[u8]>` by.

- `INLINE_CAP`: binnelimit vir inlyn-lasse, konstante 23.
- `new` / `from_static`: leë waardes allokeer nie, statiese laades word nie gekopieer nie.
- `copy_from_slice`: kopieer die payload na 'n inline waarde of 'n gewone gedeelde blok.
- `from_vec`: payloads van nie meer as `INLINE_CAP` word inline gekopieer; groter payloads neem direk die `Vec` se hoop-toewysing oor, sonder kopieer of hertoewysing; 'n leë vektor word as 'n gewone kopieer behandel en self vrygestel.
- `len` / `is_empty` / `as_slice`: sigbare byte.
- `slice`: inlyn-laades word na 'n nuwe inlyn-waarde gekopieer; statiese en gedeelde blokke word null-kopie gedeel, gedeelde blokke word eers met een verhoog voordat die wyser opgeskuif word.
- `split_to` / `split_off`: verdeel sigbare byte by die aangedui posisie in twee, gedeelde blokke voeg slegs verwysings by en skuif die wyser, inlyn-laades word op-plek gekopieer.
- `try_into_mut`: slaag slegs wanneer die payload 'n gewone gedeelde blok of 'n losgekop blok is en `ref_cnt == 1`; inline, staties, nog ander eienaars, en gepoold blokke word ongewysig teruggegee. 'n Losgekop blok los die kop gelyktydig en word volgens die oorspronklike basisadres en kapasiteit herstel na 'n koplose skryfbare buffer. Op sukses is `len > 0` van `ptr` tot die blok-einde skryfbaar, en `len == 0` herwin die voorstuk direk.

`LocalBuf` se `IoBuf::into_raw` skuif nie-leë inlyn-laades eers op na 'n gedeelde blok, die verwydering van die teken laat die aan die kern oorgegee adres nie ongeldig word nie; leë inlyn gee 'n nul-lengte sweefadres terug. Teiken `LocalRaw` hou die oorspronklike waarde volledig, `from_raw` haal dit direk terug.

`LocalBufMut` het geen inline pad nie en implementeer ook nie `Clone` nie: `with_cap` toewys direk presies `cap` byte van 'n koplose bloot blok wanneer `cap > 0`, sonder enige kop, sodat 'n 4 KiB-versoeek presies die toewisser se 4 KiB-grootteklas tref; `cap == 0` toewys nie, soos `new` nie. Uitsluitlike ontmanteling stel die bloot blok direk vry.

- `new` / `with_cap` / `with_shared_cap`: skep 'n leë waarde, wys 'n naakte blok van presies `cap` bytes, of wys in een slag 'n gedeelde kop saam met die las, sodat 'n latere `freeze` dit direk kan oorhandig.
- `len` / `cap` / `is_empty` / `remaining_mut`: sigbare lengte, kapasiteit, leegheidstoets en oorblywende skryfbaarheid.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: lees/skryf van sigbare byte en lengte-aanpassing, `set_len` is `unsafe`.
- `clear`: verberg alle bytes en tel die voorstuk wat aan die blok se kop gevry is terug in die kapasiteit wanneer dit die enigste eienaar is; 'n losgekop blok los die kop gelyktydig en herstel na 'n koplose toestand.
- `reserve`: toewys nie wanneer oorblywende kapasiteit toereikend is nie; wanneer dit die enigste eienaar is en die hele blok toereikend is, word die voorstuk terug na die blok se kop geskuif en die voorstuk herwin; anders word 'n nuwe bloot blok toegewys met kapasiteit as die maksimum van `len + additional`, `GROW_MIN` (64) en twee keer die ou kapasiteit, en dan word die voorstuk gekopieer.
- `put_slice` / `put_u8`: verseker eers spasie voordat bygevoeg word.
- `split_to_frozen` / `freeze`: bevries die eerste `at` byte of die hele segment na 'n slegs-leesbare `LocalBuf`, wat dieselfde blok met die veranderbare waarde deel sonder oorvleueling; 'n koplose blok kry by die eerste gedeeld 'n losgekop, en `freeze` vir payloads van nie meer as `INLINE_CAP` skakel na 'n inline kopieer en stel die bloot blok vry.

`LocalMutRaw` is die teken wat aan die kern oorgegee word; `LocalBufMut` se `into_raw` gee die sigbare voorvoeësel oor, `into_raw_mut` gee die volledige kapasiteit oor.

### Blaggrootte en gelykmaking

`ALIGN_4K` (4096) is slegs die minimum gelykmaking vir direkte I/O, nie die kernbasisblad nie: Apple Silicon se basisblad is 16 KiB, sommige arm64 Linux is 64 KiB. `PageArena` se kaartlengte, `discard_range` se herwinningsreek en agterskant se `F_NOCACHE`/direk-enskryf-verskuiwings moet almal op die basisblad bereken word.

- `page_byte`: Die huidige proses se basisblad, op Unix ontleed deur `sysconf(_SC_PAGESIZE)`; met `feature = "std"` word `OnceLock` gebruik om dit een keer te cache; `no_std + alloc` bouings query dit elke keer, sonder `OnceLock`; Windows, Miri en kaal masien val terug op `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; direkte I/O en deskriptor-vlak sonder-cache-oordrag gebruik almal hierdie korrelgroote.
- `page_round_up` / `page_round_down`: Rond lengtes op/af na hele basisblaae; oorloop by op-afronding verstad tot `usize::MAX`, en word steeds deur uitlegkontroles geweier as toewysing benodig word.
- `PageArena`: `try_new` rond die kapasiteit op na 'n hele basisblad, `len` is altyd 'n hele veelvoud van die basisblad; `discard_range` trek slegs na binne toe 'n hele basisblad, en kruis-blad reekse skoon die lewendige subblad-data nie.

### Bla-blokpoel

`SizeClass` is vyf blokgrootte-vlakke, `CLASS_CNT` is 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` is onderskeidelik 1, 2, 4, 16 en 64 KB.
- `block_per_arena`: die eerste drie vlakke het 64 blokke per blaaiblok-arena, `K16` het 32 blokke, `K64` het 16 blokke.
- `arena_byte_len`: blokgrootte vermenigvuldig blokgetal, altyd 'n heelgetalveelvoud van 4KB.
- `for_size`: die kleinste vlak wat die maat kan akkommodeer, nul of meer as 64 KB gee `None` terug.

`PoolCfg` beskryf die herwinningstrategie, `new` hou standaard geen blaaiblok-arena's nie, herwinnings slegs na twee opeenvolgende vrye tikke.

- `with_min_keep_arena` / `min_keep_arena`: die minimum aantal blaaiblok-arena's om per vlak te hou wanneer dit vry is.
- `with_idle_tick_min` / `idle_tick_min`: hoeveel opeenvolgende vrye tikke voordat herwinning toegelaat word.

`BufPool` hou binne 'n enkele kern vyf vlakke van bloukblokke; elke bloukblok word direk van die kern ingebêlt en blok-toestand word in 'n `u64`-bitkaart verdig: die beskikbare bits vir die eerste 64 bloukblokke is ingebou in die houer, terwyl meer in 'n aanvullende bitkaart geplaas word. Toewysing en terugkeer is ingeboude warm paaie; by terugkeer word beskikbare bits slegs geskryf wanneer 'n bloukblok van vol na beskikbaar verander, in ander gevalle word die bitkaart nie aangerak nie. Houer-toestand word in `UnsafeCell` gehou, en elke operasie neem slegs een eksklusiewe leening binne dieselfde aanroep en eindig dit dadelik, sodat geen leenkonflik ontstaan en geen `RefCell`-tydloop-toetse betaal word nie; `handle_cnt` staan as die struktuur se eerste veld en deel die eerste cache-lyntjie met die `Rc`-telling en die eerste houer se warm velde; die terugkeerpad lees dit eers en besluit dan of beskikbare toestand aangeraak word.

- `new` / `with_cfg` / `cfg`: skep die poel en lees of stel die strategie.
- `alloc` / `alloc_for`: leen 'n blok van 'n aangedui vlak of die kleinste akkommoderende maat, die laaste gee `None` vir nul en oormatige maten terug.
- `trim_idle_rss`: aanvaar monotoon-nanosekonde-lees, skat die hoë waterstand via ’n heelgetal-eksponensiële geweegde bewegende gemiddelde, ontkoppel onbenutte bladselblok-reekse of gooi permanente blaaie ter plekke weg, stel terselfdertyd die gebufferde gevriesde koppe vry en gee die aantal herwinde eenhede terug.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: een of alle aktiewe blokke, gemapte blaaiblokarene en gemapte byte-aantale.
- Kloning verhoog slegs die handvatsel-telling; wanneer die laaste handvatsel vrygestel word, word volledig vrye blaaiblok-arena's onmiddellik ontkoppel, besige blaaiblok-arena's word vrygestel wanneer die laaste blok teruggee word.
- `PoolInner` implementeer `ReclaimHook`; `BufPool` se `on_reclaim` word doorgestuur na `trim_idle_rss`; die kriteria vir `has_reclaim` stem ooreen met die stataat-reserve van `trim_idle_rss`; bladsieblokgebiede wat in die stataat behou word en waarin verwerpte inheemse bladsies voorkom, tel nie as herwinbaar nie; die onaktiewe lus kan lank slaap.
- `reclaim_weak`: Gee 'n `Weak<dyn ReclaimHook>` terug wat aan die gedeelde poolstoel toekoppel. Die haak leef saam met die bladblokreeks; die bestuurder hoef nie 'n ekstra `Rc<BufPool>` te behou wat slegs vir `Weak` bestaan nie.

`PooledBuf` is 'n geleende skryfbare blok, ontmanteling, bevriesing of teken-vrystelling gee die blok almal terug na die blaaiblok-arena.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: sigbare lengte, blokgrootte, vlak en lengte-aanpassing.
- `as_slice` / `as_mut_slice` / `set_len`: sigbare byte en `unsafe` lengte-aanpassing.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: ongeïnisialiseerde vertonings van die volledige blok en die adres van die eerste greep, nie deur `len` afgekort nie; aanroeppers wat headroom/tailroom behou kan selfs wanneer `len` nul is enige verskuiwing direk adresseer sonder om self die basisadres te buffer. `as_uninit_mut` is ’n `unsafe`-metode; die aanroeper moet die sigbare voorvoegsel geïnisialiseerd hou.
- `open_mut`: brei die sigbare lengte soos nodig tot `offset + need` uit en gee ’n skryfbare skyfie terug, en slaan herhaalde nulstelling van blokke wat reeds as heel blok geïnisialiseer is, oor; vul die ongeskrewe stertarea slegs soos nodig met nulle wanneer die heelbloksemantiek voorheen deur skryfwerk via ’n ongeïnisialiseerde aansig beskadig is.
- `freeze`: vries sigbare grepe tot ’n `LocalBuf` en vervang die kop met ’n blokkop wat ’n pasgemaakte vrystellings-kalleraak bevat; die kop word uit die poel se buffer geneem en by dekonstruksie van die laaste vertoning teruggegee en weer gebuffer; stabiele vriesing en vrystelling verrig geen toewysing nie. Selfs al word alle poelhandvatsels vrygestel, word die blok steeds na die korrekte bladselblok-reeks teruggegee; leë waardes word direk teruggegee.
- Implementeer `IoBuf`, `IoBufMut` en `SetLen`; teiken `PooledRaw` hou die volledige blok.

### Komponer

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` en `WriteAtRentExt` word outomaties vir alle ooreenkomen strome geïmplementeer, gee inheemse `impl Future` terug, sonder verpaking.

- `read_exact`: vul `0..buf_cap()` op; die eerste paskie gee die buffer direk aan die stroom sonder 'n `Slice`-pakket, en terugkeer sodra dit vol is; slegs 'n gedeeltelike lees of `Interrupted` betree die hervattingslus; 'n nul-kapasiteit slaag direk, en meer as `u32::MAX` word voor indiening geweier; 'n bron wat vroeër eindig gee `UnexpectedEof`, en 'n stroom wat die buffer kleiner maak gee `InvalidData`.
- `write_all`: skryf die hele gearbeide voorstuk uit; die eerste paskie gee die buffer ook direk oor en terugkeer nadat dit in een keer geskryf is; as die ontvanger nie 'n enkele byte aanvaar nie, word `WriteZero` gerapporteer.
- `write_vec_all`: Skryf die hele vektor volgens `total_len`; na gedeelde skryfing verborg die interne wyser die geaanepte byte en die volgende ronde begin by die regte posisie; gee `(uitslag, geaanepte byte, oorspronklike vektor)` terug; by swak word ook die geskrewe voorwoorde gegee, sodat die aanroper kan bepaal of 'n volledige herhulp moontlik is.
- `write_pair_all`: dien twee buffertegels in een keer in via `IoPair`; indien die oordraglaag geen bytes aanvaar en verspreide-opperuik-skryf met `Unsupported` verwerp, tree dit outomaties terug na twee opeenvolgende `write_all`-aanroepe en gee beide buffers ongewysig terug.
- `read_exact_at`: lees aaneenlopende geposisioneerde lees vanaf `off` met `&self`, die afstand skuif saam met vordering; afstand-optelling wat oor `u64` skuif gee `BufError::OffsetOverflow`.
- `write_all_at`: skryf die volledige geïnisialiseerde voorstek met `&self` as verwyssing, en maak parallelle skryf in nie-oorvleuelende segmente op dieselfde handvatsel moontlik.

By fout in enige metode word die buffer saam met die fout teruggegee.

### Geraamde kopie

`copy_managed` en `copy_managed_pooled` skryf die geraamde leser se elke geleende venster na die skryfkant, die venster word eers na 'n buffer gekopieer, dan `consume` om dit af te skaf, en dan word dit na die skryfkant oorhandig, dus leen die skryfkant nie die leser se ringbuffer nie.

- Beide deel dieselfde lus: die tydelike kapasiteit word slegs hervat wanneer dit vir die huidige venster onvoldoende is, anders word dit hergebruik; die venster word eers rou-gekopieer in die tydelike en `set_len` gedoen, dan `consume` om te onttrek.
- `copy_managed`: Eerste ronde wys 'n vaste 64 KB kop-vrye `LocalBufMut` tydelike op.
- `copy_managed_pooled`: die eerste siklus neem die kleinste akkommoderende blok van die poel volgens venstermaat, vensters wat groter word styg tot by `K64`, oor alle vlakke gee `InvalidInput`; die bufferblok kom uit die poel, by mislukking of kansellasie word dit direk teruggegee.
- Beide gee die totale aantal byte wat deur die skryfkant aanvaar is terug, telling wat oor `u64` skuif gee `InvalidData`.

Die enigste verskil tussen die twee is die bufferbron: die eerste een skep eie hoopblokke, die tweede hergebruik poelblokke.

### Eienskappe en kompilasiepoorte

`std` word standaard geaktiveer; nadat dit afgeskakel word, word dit met `#![no_std]` + `alloc` gekompilêr, beskikbaar vir sonder-bestuurstelsel-doelwitte soos `aarch64-unknown-none`, `x86_64-unknown-none`.

- `default = ["std"]`: Behou die gasheer-gedrag ongewysig.
- `std`: voeg slegs die omskakeling na `std::io::Error` by, en gee `hio_trait/std` en `thiserror/std` ongewysig deur.
- Unix se `libc`-afhanklikheid het sy standaard-eienskappe afgeskakel; die `--no-default-features` `#![no_std]` bouing is dus beskikbaar.

Son `std` kan `BufError` steeds na `hio_trait::IoError` omskryf word; slegs die `std::io::Error`-omskrywing is poortgekontroleer. Kaal-masien-doelwitte se bladbloktoewysing gebruik die globale toewyser se `alloc_zeroed`, vrylating gebruik `dealloc`, en `discard_chunk` gee `false` terug.

### Foute

`BufError` het drie variante: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` en `OffsetOverflow { off, delta }`. Met `std` aktiveer word die omskrywing na `io::Error` uniform na `InvalidInput` gekaart; onder enige eienskapkombinasie kan dit na `hio_trait::IoError` omskryf word.

## Prestasie-evaluasiedetail

${ ./bench/detail.md }
