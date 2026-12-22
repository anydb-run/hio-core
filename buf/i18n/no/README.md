# hio_buf

hio-kjernets buffergrunnlagslag – gir enkeltkjernetetløkken justert lagring, kompakte visninger, ikke-atomært lokalt eierskap, sidejusterte sideblokkpuljer og boks-frie lese-/skrivekombinatorer.

Ved fullføringsbaserte lese-/skrivekall kan ikke brukerrummet beholde en eksklusiv peker mens kjernen holder bufferen; etter retur skal bufferen leveres tilbake som den var. `hio_buf` koder disse begrensningene fast i typene: adressen er stabil gjennom levetiden, eierskapet overleveres som helhet og gjenopprettes, verken feil eller avbryting lekker allokeringer.

## Ytelsesevaluering

${ ./bench.md }

## Kjerneegenskaper

- Overlevering uten alijasing: tokenet holder eierskap til hele blokken, og det finnes ingen hengende referanser mens kjernen bruker den.
- Adresser stabile: innebygd last oppgraderes til en delt blokk før overlevering til kjernen; å fjerne tokenet gjører ikke pekeren ugyldig.
- Kompakte visninger: forskyvinger lagres som `u32`, gjentatt inndeling allokerer ikke på nytt.
- Ikke-atomær telling: vanlig heltal vedlikeholder eierantall innenfor en enkelt kjern, og sparer atomære instruksjoner.
- Kompakt mutabel eier: `LocalBufMut` bruker en tagget `Backing` til å presse «rå allokering» og «delt head» inn i 32 byte; frontgjenvinning krever ikke lenger et separat basisadressefelt.
- Én allokering for frysing: `LocalBufMut::with_shared_cap` allokerer head og payload i ett slag; `freeze` overfører deretter kun den eksisterende headen og sparer en andre allokering.
- Antall aktive blokker: `BufPool::total_live_block_cnt` summerer antallet blokker i bruk over de fem størrelsesklassene.
- Pooling av nullkopiering: Ved frysing overføres kun eierskapet; blokken returneres når den siste visningen frigis, hodene lagres i poolens cache for gjenbruk, og ved stabil drift forekommer ingen allokasjon ved frysing.
- Kompakte poolede håndtak: `PooledBuf` og `ManagedBuf` har en fast størrelse på 24 byte; lengde, nivå og spormarkør pakkes inn i én `u32`.
- Inaktiv gjenvinning: avgjør ut fra aktiv høyvann om sideene skal demappes eller om tilstedeværende sider skal kastes på plass.
- Entydig sidestørrelse: `page_byte` leser prosessens basisside; `io_align` velger den største av basissiden og `ALIGN_4K`; `page_round_up` / `page_round_down` brukes til sideblokkmapping og gjenvinningsspenn; Apples Silicons 16 KiB-sider behandles ikke som 4 KiB.
- Feil mister ikke bufferen: kompositoren returnerer feilen og bufferen sammen.
- Standard `no_std` + `alloc`: kompilerer også for OS-løse mål; `std` legger kun til standardbibliotek-feilomvandlinger.

## Filstruktur

- `src/lib.rs`: modul-eksporter, alle offentlige typer importeres fra rotet av crate.
- `src/error.rs`: `BufError` og konvertering til `io::Error`.
- `src/sys.rs`: private systemkall og cache for sidestørrelse, storsidehints, sideblokkmapping og frigjøring, forkasting av velletsider.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` og `AlignedBuf`.
- `src/slice.rs`: `Slice` og inndelingsutvidringstrøk for les- og skriv-siden `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` og tokenene `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` og `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` og `ManagedBuf` for administrert mottaksbuffergjenbruk i nettverksbaken; `new` oversetter `buf_len` til en størrelsesklasse ved konstruksjon og melder den; `acquire` låner en blokk direkte fra den klassen og rapporterer at det ikke støttes ved overskridelse av den største klassen.
- `src/comb.rs`: fire kompositor-trøk, samt `copy_managed` og `copy_managed_pooled`.
- `examples/buf_basic.rs`: full kjørbar demo.

## Bruk og grensesnitt

```rust
//! Gå gjennom kjernen i `hio_buf`: justert lagring og kompakte visninger, ikke-atomært lokalt eierskap,
//! sidejustert sideblokkpulje, og utleid-baserte strømkombinatorer,
//! alt drevet av en enkel en-fil-exekverer over delte simulerte transport.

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

/// Drev `fut` til fullbyrdelse på gjeldende tråd.
///
/// Hver simulert transport under fullfører uten å vente på vekking; en busy-loop er tilstrekkelig.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Delt kilde: ett `read`-kall leverer maks `frag` byte.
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
    // SIKKERHET: Kopieringen nedenfor initialiserer nøyaktig `0..take`, og `set_len` publiserer samme område.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: Det finnes `take` lesbare byte fra `pos` i lasten.
    // Mottakerbufferen holder `buf_cap()` skrivebare byte.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: Kopien ovenfor initialiserte nøyaktig de første `take` byte.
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

/// Delt mottaker: ett `write`-kall mottar maks `frag` byte.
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
      // SAFETY: Etter splitting samsvarer hver eiet buffer med en gyldig post.
      // `take` faller fortsatt innenfor det lesbare området.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` er den eneste ikke-gjenopprettede tokenen i dette kall.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Administrert kilde: `fill_buf` låner et vindu på maks `frag` byte.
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
  // Justert lagring og kompakte visninger. `slice_mut` åpner et skrivbart vindu,
  // `read_exact` fyller det, `into_inner` gir tilbake eierskapet; deretter leser `slice`
  // den initialiserte prefixen uten en andre allokering.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // To eide buffre slås sammen til én spre-/samlesettevektor for ett kall.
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

  // Lokalt eierskap. Den fryste prefix og fryste enden deler samme allokering,
  // skåres lager ingen kopier; blokken gjenvinnes når den blir den ene eieren.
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

  // Sideblokkpulje. Hent en blokk av minste passende klasse, fyll den med delte leser og fryse uten kopiering;
  // den fryste visningens drop returnerer blokken; inaktive sideblokkområder unmappes ved neste trim.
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

  // Utleid-basert kombinator. `read_exact` fyller delte kilde, `write_all` tømmer delte mottaker,
  // `copy_managed_pooled` lar administrerte leserens vindu gå gjennom samme puljerte blokk.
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

Se [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) for en fullstendig, kjørbar demonstrasjon.

## Grensesnitt

### Justert lagring

Startadressen til `AlignedBuf` er justert til `ALIGN_4K` (4096 byte), strukturen opptar 24 byte, og er tilgjengelig for direkte les/skriv; den holder eksklusive heile allocasjonen, kan flyttes mellom tråder, men deler ikke skrivable byte.

- `try_with_cap` / `with_cap`: allokerer `cap` byte, synlig lengde er null; hvis layouten ikke kan representere kapasiteten returnerer den første `BufError::CapOverflow`, den andre paniker.
- `with_zeroed`: allokerer `cap` byte og null-initialiserer, synlig lengde er lik kapasitet.
- `from_slice`: allokerer og kopierer `src`, synlig lengde er lik slicens lengde.
- `cap` / `len` / `is_empty`: kapasitet, synlig lengde og tom-sjekk.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adresse til første byte og synlig prefiks.
- `clear` / `truncate` / `set_len`: skjuler alle byte, beskjærer, justerer den synlige lengden; `set_len` er `unsafe`, og anropsmåten må sikre at den nye lengden ikke overstiger kapasiteten.

Tom verdi bruker en hengtende peker med adresse `ALIGN_4K`, null-lengde slice er fortsatt gyldig; `Deref`, `AsRef` og `AsMut` peker alle mot synlig prefiks. `IoBuf`-token er adresse, kapasitet og lengde, `IoBufMut` overfører i tillegg hele kapasiteten til kjernen.

### Kompakte visninger

`Slice<B>` lagrer `start..end` over den underliggende bufferen; to offsetter pakkes til `u32`, `Slice<Vec<u8>>` er nøyaktig 32 byte på 64-bits mål og 20 byte på 32-bits mål; ny skåring allokerer ikke.

- `Slice::new` / `new_mut`: sjekker intervall mot henholdsvis initialisert prefiks og skrivbar kapasitet; utenfor grensen returneres `BufError::SliceOutOfBound`, ved ende-forskyving som ikke går inn i `u32` returneres `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: henter eller låner eieren, de to siste forlater visningen.
- `start` / `end` / `range`: absolutte forskyvninger i underliggende buffer.
- `flatten`: Slår to visningsnivåer sammen til ett, offsetter relative til den ytterste bufferen.
- `IoBufExt::try_slice` / `slice`: kutter ut visninger for hver skrivebeskyttet buffer, `slice` paniker ved overskredelse.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: kutter ut skrivbare visninger for hver skrivbar buffer.

`Slice` implementerer `IoBuf`, `IoBufMut` og `SetLen`: ved oppretting flyttes underliggende adresse frem til synlig start, tokenet holder hele allocasjonen, og ved gjenoppretting rekonstrueres samme visning fra tokenet.

### To-seksjons vektor

`IoPair<A, B>` er et par av to buffere, feltene er offentlige, en enkelt kall kan levere to segmenter.

- `new` / `into_inner`: pakker og henter tilbake to eiere.
- `IoVecBuf`: `vec_len` er alltid 2, `total_len` er summen av to initialiserte lengder, `into_raw_vec` skriver i det høyst to poster.
- `IoVecBufMut`: `total_cap` er summen av to kapasiteter, `into_raw_mut_vec` skriver i det høyst to skrivbare poster, `set_vec_len` fyller først første segment og allokerer deretter andre.

Etter at første buffer er opprettet holder vokteren tokenet; hvis den andre opprettingen paniker, gjenopprettet vokteren den første, uten å leake eller frigjøre to ganger.

### Lokale eiere

`LocalBuf` og `LocalBufMut` tilhører bare én kjern, referansetelling lages i `Cell<u32>`, typen er merket som verken `Send` eller `Sync`.

`LocalBuf` har tre lagringsformer: nyttelast som ikke overskrider `INLINE_CAP` (23 byte) ligger inne i verdien; statisk nyttelast låner `&'static [u8]`; større nyttelast legges i delte blokker. Delte blokker har to typer hoder: vanlige blokker legger den 16 byte store `RcShared` og nyttelasten i samme allokering, mens det separate hodet `DetachedShared` allokeres for seg selv og peker på en råblokk med nøyaktig størrelse. Bare `LocalBuf` implementerer `Clone`: innebygd nyttelast kopieres byte for byte, statisk nyttelast deles, delte blokker økes med én.

`LocalBuf` implementerer `Deref<Target = [u8]>` og `AsRef<[u8]>`, og `LocalBufMut` har i tillegg `DerefMut` og `AsMut<[u8]>`.

- `INLINE_CAP`: øvre grense for innebygd nyttelast, konstanten 23.
- `new` / `from_static`: tom verdi allokerer ikke, statisk last kopieres ikke.
- `copy_from_slice`: kopierer lasten inn i en innlinjet verdi eller en vanlig delt blokk.
- `from_vec`: last på `INLINE_CAP` eller mindre kopieres innlinjet; større last overtar `Vec`-ens heap-allokering direkte, uten kopi eller reallokering; tom vektor behandles som vanlig kopi og frigis selvstendig.
- `len` / `is_empty` / `as_slice`: synlige byte.
- `slice`: innebygd last kopieres til ny innebygd verdi; statisk og delt blokk deles uten kopiering, delt blokk økes først med én før pekeren flyttes frem.
- `split_to` / `split_off`: deler synlige byte i to ved gitt posisjon, delt blokk bare øker referanse og flytter peker, innebygd last kopieres på plass.
- `try_into_mut`: lykkes kun når lasten er en vanlig delt blokk eller en adskilt hodeblokk og `ref_cnt == 1`; innlinjet, statisk, fortsatt andre eiere samt poolerte blokker returneres uendret. En adskilt hodeblokk frigjøres samtidig fra hodet og gjenopprettes som en hodløs skrivbar buffer med opprinnelig baseadresse og kapasitet. Ved suksess er alt fra `ptr` til blokkens slutt skrivbart når `len > 0`, mens `len == 0` reiser prefiksen direkte.

`LocalBuf` sitt `IoBuf::into_raw` oppgraderer ikke-tomme innebygde last til delt blokk først, å fjerne tokenet gjører ikke adressen gitt til kjernen ugyldig; tom innebygd returnerer hengtende adresse med lengde null. Tokenet `LocalRaw` holder hele den opprinnelige verdien, `from_raw` henter direkte tilbake.

`LocalBufMut` har ingen innlinjet vei og implementerer ikke `Clone`: `with_cap` allokerer direkte en nøyaktig `cap` byte stor hodløs rå blokk når `cap > 0`, uten noe hode, slik at en 4 KiB-forespørsling treffer allokatorens 4 KiB-størrelsesklasse presist; `cap == 0` allokerer ikke, på lik linje med `new`. Eksklusiv destruksjon frigjør råblokken direkte.

- `new` / `with_cap` / `with_shared_cap`: oppretter en tom verdi, allokerer en råblokk på nøyaktig `cap` byte, eller allokerer delt hode og nyttelast i én operasjon, klar til direkte overlevering til den påfølgende `freeze`.
- `len` / `cap` / `is_empty` / `remaining_mut`: synlig lengde, kapasitet, tom-sjekk og gjenstående skrivbar.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: les/skriv av synlige byte og lengdejustering, `set_len` er `unsafe`.
- `clear`: skjuler alle byte, og når den er den eneste eieren, telles den frigjorte prefiksen ved blokkens forside tilbake i kapasiteten; en adskilt hodeblokk frigjøres samtidig fra hodet og gjenopprettes til hodløs tilstand.
- `reserve`: allokerer ikke når gjenværende kapasitet er tilstrekkelig; hvis den er den eneste eieren og hele blokken er tilstrekkelig, flyttes prefiksen tilbake til blokkens forside og reises; ellers allokeres en ny rå blokk, der kapasiteten settes til maksimum av `len + additional`, `GROW_MIN` (64) og det dobbelte av den gamle kapasiteten, hvorpå prefiksen kopieres.
- `put_slice` / `put_u8`: sikrer plass først før tillegging.
- `split_to_frozen` / `freeze`: fryser de første `at` byte eller hele segmentet til en skrivebeskyttet `LocalBuf`, som deler samme blokk som den mutable verdien uten at områdene overlapper; en hodløs blokk får adskilt hode ved første deling, mens `freeze` bytter til innlinjet kopi og frigjør råblokken for last på `INLINE_CAP` eller mindre.

`LocalMutRaw` er tokenet levert til kjernen; `LocalBufMut` sin `into_raw` overgir synlig prefiks, `into_raw_mut` overgir hele kapasiteten.

### Sidestørrelse og justering

`ALIGN_4K` (4096) er bare den minste justeringen for direkte I/O, ikke det samme som kjernens basisside: Apples Silicon har basisside på 16 KiB, delvis arm64 Linux har 64 KiB. `PageArena`s mappinglengde, `discard_range`-gjenvinningsspenn og bakens `F_NOCACHE`/direkte-skrive-offsetter må alle beregnes etter basissiden.

- `page_byte`: Prosessens basisside, utledet på Unix via `sysconf(_SC_PAGESIZE)`; med `feature = "std"` melder `OnceLock` bare én gang, `no_std + alloc`-bygginger spør hver gang og bruker ikke `OnceLock`; Windows, Miri og bar maskinvare faller tilbake til `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`, direkte I/O og deskriptornivåets cache-fri overføring bruker begge denne kornstørrelsen.
- `page_round_up` / `page_round_down`: Avrundes opp/ned til heile basissider; ved oppavrundingsoverflyt mættes det til `usize::MAX`, ved allokering avvises det likevel av layoutkontrollen.
- `PageArena`: `try_new` avrundet kapasiteten opp til heile basissider, `len` er alltid et multippel av basissiden; `discard_range` trekker seg kun innover til heile basissider, tverrgående sider vil ikke skade fortsatt levende datasider.

### Sideblokkpulje

`SizeClass` er fem nivåer av blokkstørrelse, `CLASS_CNT` er 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` er henholdsvis 1, 2, 4, 16 og 64 KB.
- `block_per_arena`: de første tre nivåene har 64 blokker per sideblokkarena, `K16` har 32 blokker, `K64` har 16 blokker.
- `arena_byte_len`: blokkstørrelse multiplisert med antall blokker, alltid et heltall av 4KB.
- `for_size`: det minste nivået som rommer størrelsen, null eller over 64 KB returnerer `None`.

`PoolCfg` beskriver gjenvinningstrategien, `new` beholder standardmessig ingen sideblokkarenaer, gjenvinning skjer etter to påfølgende inaktive takter.

- `with_min_keep_arena` / `min_keep_arena`: minimum antall sideblokkarenaer som beholdes per nivå ved inaktivitet.
- `with_idle_tick_min` / `idle_tick_min`: hvor mange påfølgende inaktive takter før gjenvinning er tillatt.

`BufPool` holder fem nivåer av sideblokkområder innenfor én kjerne, hvor hvert sideblokkområde kartes direkte fra kjernen, og blokktilstand kompressemes i et `u64`-bitmønster: de første 64 sideblokkområdenes tilgjengelighetsbits er innlinjet i bucketen, mens flere lagres i et supplementbitmønster. Allokering og tilbakelegging er innlinjete varme veier; ved tilbakelegging skrives tilgjengelighetsbiten kun når et sideblokkområde går fra fullt til å ha frie blokker, ellers røres ikke bitmønsteret. Bucket-tilstand lagres i `UnsafeCell`, hvor hver operasjon bare henter en eksklusiv lending én gang innen samme kall og avslutter den umiddelbart, slik at verken lending-konflikter oppstår eller kjøre­tidssjekk for `RefCell` utføres; `handle_cnt` plasseres som det første feltet i strukturen, deler den første kachelinjen med `Rc`-antallet og det varme feltet i den første bucketen, tilbakeleggingsveien leser denne først, og bestemmer deretter om å berøre ledig tilstand.

- `new` / `with_cfg` / `cfg`: oppretter pulje og leser eller setter strategi.
- `alloc` / `alloc_for`: låner ut blokk av gitt nivå eller minste størrelse som rommer, sistnevnte returnerer `None` for null og overskudd av størrelse.
- `trim_idle_rss`: Mottar monoton nanosekundlesing, estimerer høyt vannnivå ved hjelp av heltallsbasert eksponentielt vektet glidende gjennomsnitt, opphever kartleggingen av ledige sideblokkområder eller kasserer permanente sider på stedet, frigjør samtidig cachede frosne hoder og returnerer antallet gjeninnhentede enheter.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: antall aktive blokker i én klasse eller totalt, mappede sideblokkområder og antall mappede byte.
- Kloning øker bare håndterantall; når siste håndtering frigis, demappes helt inaktive sideblokkarenaer umiddelbart, travle sideblokkarenaer frigis automatisk når siste blokk returneres.
- `PoolInner` implementerer `ReclaimHook`, og `on_reclaim` i `BufPool` videresender til `trim_idle_rss`; kriteriet for `has_reclaim` samsvarer med den stabile reservemengden i `trim_idle_rss`. Siderområder som er beholdt i stabil tilstand og allerede har kastet permanente sider, regnes ikke som gjeninnvinnbare, og den ledige løkken kan derfor sove lenge.
- `reclaim_weak`: Returnerer et bundet delte puljestatustils `Weak<dyn ReclaimHook>`. Haken lever med sideblokkområdet; bakendene kan registrere gjenvinningshaker uten å beholde en `Rc<BufPool>` som kun finnes for `Weak`s skyld.

`PooledBuf` er en lånt ut skrivbar blokk, destruksjon, frysing eller token-frigivning returnerer blokken til sideblokkarenaen.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: synlig lengde, blokkstørrelse, nivå og lengdejustering.
- `as_slice` / `as_mut_slice` / `set_len`: synlige byte og `unsafe` lengdejustering.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: Gir en uinitialisert visning av hele blokken samt adressen til første byte, uavhengig av `len`. Anropsmåter som beholder headroom/tailroom kan direkte adressere ethvert forskyvning selv når `len` er null, uten å selv måtte bufre basisadressen. `as_uninit_mut` er en `unsafe`-metode, og anropsmåten må sørge for at den synlige prefiksen forblir initialisert.
- `open_mut`: Utvider synlig lengde etter behov til `offset + need` og returnerer en skrivebar slice, overhopper gjentatt nullstilling av allerede fullt initialiserte blokker; kun når helblokksemantikken har blitt ødelagt via en uinitialisert visning, nullstilles den uskrevne bakre delen etter behov.
- `freeze`: Fryser de synlige byteene til en `LocalBuf` og erstatter hodet med et blokkhode som bærer en tilpasset tilbakekallingsfunksjon for frigjøring. Hodet hentes fra poolens cache, og når den siste visningen destrueres, returneres det og lagres på nytt i cachen. Ved stabil drift forekommer ingen allokasjon verken ved frysing eller frigjøring. Selv om alle poolhåndtak frigis, returneres blokken fortsatt til riktig sideblokkområde; nullverdier returneres direkte.
- Implementerer `IoBuf`, `IoBufMut` og `SetLen`; tokenet `PooledRaw` holder hele blokken.

### Kompositorer

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` og `WriteAtRentExt` implementeres automatisk for alle tilsvarende strømmer, returnerer native `impl Future`, ikke pakket.

- `read_exact`: fyller ut `0..buf_cap()`; første runde overgir bufferen direkte til streamen uten å wrappe i `Slice`, og returneres umiddelbart ved fylling, kun delvis lesing eller `Interrupted` fører inn i gjenopptaksløkken; null kapasitet returneres som umiddelbar suksess, over `u32::MAX` avvises før overgivelse; kilde som slutter for tidlig rapporteres som `UnexpectedEof`, stream som reduserer bufferen rapporteres som `InvalidData`.
- `write_all`: skriver ut hele den initialiserte prefiksen; første runde overgir bufferen direkte på samme måte, og returneres ved én fullstendig skrift; mottaker som ikke aksepterer ett eneste byte rapporteres som `WriteZero`.
- `write_vec_all`: Skriver ut hele vektoren etter `total_len`; ved delvis skriving gjøler den indre cursoren de aksepterte byte, neste runde fortsetter fra rett posisjon; returnerer `(resultat, antall aksepterte byte, opprinnelig vektor)`; ved feil leveres også den skrevne prefixen, kalleren kan da vurdere om hel gjenreproduksjon er mulig.
- `write_pair_all`: Sender to buffertsegmenter i én operasjon via `IoPair`; dersom transportlaget ikke har mottatt noen bytes og avviser spredte og samlede skriveoperasjoner med `Unsupported`, tilbakestilles operasjonen automatisk til to påfølgende `write_all`-operasjoner, og begge buffertene returneres uendret.
- `read_exact_at`: kontinuerlig posisjonsbasert lesing med `&self` fra `off`, forskyvning flyttes frem med fremskritt; forskyvnings-sum over `u64` gir `BufError::OffsetOverflow`.
- `write_all_at`: skriver hele det initialiserte prefikset med posisjonering via `&self`, og tillater samtidig skriving til ikke-overlappende områder på samme håndtak.

Ved feil i metodene returneres bufferen sammen med feilen.

### Forvaltet kopiering

`copy_managed` og `copy_managed_pooled` skriver hvert lånt vindu fra forvaltet leser til skrivende ende, vinduet kopieres først til midlertidig lagring, deretter `consume` for å pensjonere, før skriving leveres, slik at skriving ikke låner leserens ringbuffer.

- Begge deler samme loop: forelegget hentes på nytt kun når kapasiteten er utilstrekkelig for det gjeldende vinduet, ellers gjenbrukes det; vinduet kopieres først rakt inn i forelegget og `set_len` settes, deretter pensjoneres det med `consume`.
- `copy_managed`: Første runde allokerer et fast 64 KB head-løs `LocalBufMut`-forelegg.
- `copy_managed_pooled`: første runde henter minste blokk som rommer vindusstørrelse fra puljen, vindu som vokser stiger maksimalt til `K64`, utover alle nivåer gir `InvalidInput`; midlertidig blokk kommer fra puljen, ved feil eller kansellering returneres direkte.
- Begge returnerer totalt antall byte akseptert av skrivende ende, telling over `u64` gir `InvalidData`.

Forskjellen er bare i kilde til midlertidig lagring: den første bygger egen hobblokk, den andre gjenbruker puljeblokker.

### Egenskaper og kompilinggating

`std` er aktiv som standard; når den slås av, kompileres med `#![no_std]` + `alloc`, kan brukes på OS-løse mål som `aarch64-unknown-none`, `x86_64-unknown-none` osv.

- `default = ["std"]`: Beholder vertsets adferd.
- `std`: Legger kun til konvertering til `std::io::Error`, samt videreføring av `hio_trait/std` og `thiserror/std`.
- Unix `libc`-avhengighet har standard-egenskaper slått av, så `--no-default-features` `#![no_std]`-bygginger kan brukes.

Uten `std` kan `BufError` fortsatt konverteres til `hio_trait::IoError`, bare `std::io::Error`-omvandlingen er gated. Bar maskinvare sideblokkallokering går gjennom global allokator sin `alloc_zeroed`, frigjøring går gjennom `dealloc`, `discard_chunk` returnerer `false`.

### Feil

`BufError` har tre varianter: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` og `OffsetOverflow { off, delta }`. Med `std` aktivert, konverteres til `io::Error` og avbildes enhetlig til `InvalidInput`; under alle egenskapkombinasjoner kan den konverteres til `hio_trait::IoError`.

## Detaljer om ytelsestest

${ ./bench/detail.md }
