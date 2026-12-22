# hio_buf

hio-kørertidets buffergrundlag, der leverer aligneret lagring, kompakte visninger, ikke-atomare lokale ejere, sidealigneret sidebrik-pool samt uboksede læse/skriv-kompositører for en-kernet hændelsessløjfe.

Ved afslutningsbaserede læse/skriv-opkald må brugerlevel ikke efterlade en eksklusiv peger, mens kerneholder bufferen; når opkaldet returneres, skal bufferen afleveres ubehandlet. `hio_buf` indkapsler disse begrænsninger som typer: adressen er stabil i hele levetiden, ejerskabet afleveres helhedsvist og genoprettes herefter, og hverken fejl eller annullering lækker allokeringer.

## Ydeevneevaluering

${ ./bench.md }

## Kernemæssige egenskaber

- Overdragelse uden aliase: token holder hele ejerskabet, ingen dængende referencer mens kernelen bruger det.
- Stabil adresse: inline-payload løftes til fælles blok før overdragelse til kernelen; at flytte token giver ikke ugyldig peger.
- Kompakt visning: offset lagres som `u32`, gentagne opdelinger allokere ikke.
- Ikke-atomær tæller: enkeltkernen vedholder ejertal med almindelige heltal, uden atomare instruktioner.
- Kompakt mutabel ejer: `LocalBufMut` bruger en markeret `Backing` til at presse "rå allokering" og "fælles header" ind på 32 byte; fremside-genoptagelse kræver ikke længere et separat baseadressefelt.
- Enkel allokering med frosen: `LocalBufMut::with_shared_cap` allokere direkte header og last, hvorefter `freeze` kun overlader den eksisterende header og undgår en anden allokering.
- Aktiv blok-statistik: `BufPool::total_live_block_cnt` summer antallet af aktive blokke i de fem størrelsesklasser.
- Puljebaseret nul-kopi: frysning overfører kun ejerskabet; blokken returneres, når den sidste visning frigives; hovedet cachelagres og genbruges inden i puljen; under stabile forhold allokere frysning intet.
- Kompakte puljes håndtering: `PooledBuf` og `ManagedBuf` er fastsat til 24 byte; længde, niveau og slotmarkør pakkes ind i én `u32`.
- Inaktiv genvindelse: baseret på aktivt højvande afgøres det, om mappering forlates eller permanente sider kasseres på plads.
- Enhedlig sidesstørrelse: `page_byte` læser processens baseside, `io_align` tager det største af baseside og `ALIGN_4K`, mens `page_round_up` / `page_round_down` bruges til sidebrik-mapping og genvindingsspan; Apple Silicons 16 KiB-sider behandles ikke som 4 KiB.
- Fejl taber ikke bufferen: kompositorer returnerer fejl og buffer sammen.
- Standard `no_std` + `alloc`: kan også kompileres uden operativsystem-mål; `std` tilføjer kun standardbiblioteksfejl-konversioner.

## Filstruktur

- `src/lib.rs`: Modul-eksport, alle offentlige typer importeres fra crate-roden.
- `src/error.rs`: `BufError` og konvertering til `io::Error`.
- `src/sys.rs`: Private systemopkald og sides-størrelse-cache, store-side-hint, sidebrik-mapping og frigivelse samt bortkastning af permanente sider.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` og `AlignedBuf`.
- `src/slice.rs`: `Slice` og læse/skrive-sides opdelings-træk `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` og tokenene `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` og `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` og `ManagedBuf` til genbrug af managede modtagebuffere i netværksendepunkter; `new` fortolker `buf_len` som størrelsesklasse og cacher ved konstruktion, `acquire` udlåner direkte fra den pågældende klasse, og rapporterer "ikke understøttet" ved overskridelse af den største klasse.
- `src/comb.rs`: Fire kompositor-træk, samt `copy_managed` og `copy_managed_pooled`.
- `examples/buf_basic.rs`: Fuldt kørbart demonstration.

## Brug og interface

```rust
//! Gennemgang af `hio_buf`'s kerne: aligneret lagring og kompakte visninger, ikke-atomare lokale ejere,
//! sidealigneret sidebrik-pool samt udlejningsbaserede strømkompositører,
//! alt drevet af en simpel enkeltfils-eksekverer over fragmenterede simulerede overførsler.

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

/// Driver `fut` til færdig i den aktuelle tråd.
///
/// Hver simulering herunder afslutter uden at vente på vågning; én busy-loop er tilstrækkelig.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmentkilde: et enkelt `read` afleverer højst `frag` byte.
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
    // SAFETY: Kopieringen nedenfor initialiserer præcis `0..take`, og samme interval offentliggøres af `set_len`.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: Der findes `take` læsbare byte fra `pos` i lasten,
    // målbufferen indeholder `buf_cap()` skrivebare byte.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: Kopieringen ovenfor initialiserede præcis de første `take` byte.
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

/// Fragmentdestination: et enkelt `write` modtager højst `frag` byte.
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
      // SAFETY: Efter opsplitning svarer hver ejet buffer til et gyldigt tabelindlæg,
      // `take` falder stadig inden for det pågældende læsbar interval.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` er den eneste token, der ikke er tilbageført i dette opkald.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed kilde: `fill_buf` udlåner et vindue med højst `frag` byte.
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
  // Aligneret lagring og kompakte visninger. `slice_mut` åbner et skrivbart vindue,
  // `read_exact` udfylder det, `into_inner` afleverer ejeren tilbage, og derefter `slice`
  // læser den initialiserede præfiks uden yderligere allokering.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // To ejede buffere slås sammen til én spred-samle-vektor til et enkelt opkald.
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

  // Lokal ejer. Den frosne præfiks og den frosne hale deler samme allokering,
  // skiver skaber ingen kopier, og blokken genvindes, når den bliver den eneste ejer.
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

  // Sidebrik-pool. Udtag den mindste passende blok, udfyld ved fragmentlæsning og fros uden kopiering;
  // Når den frosne visning destrueres, afleveres blokken; inaktive sidebrik-områder afmappes ved næste trimning.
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

  // Udlejningsbaseret kompositør. `read_exact` udfylder fragmentkilden, `write_all` dræner fragmentdestinationen,
  // `copy_managed_pooled` lader den managede læseres vindue passere gennem samme poodlede blok.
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

En komplet, kørebar demonstration findes i [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Interface

### Aligneret opbevaring

`AlignedBuf`'s startadresse er aligneret på `ALIGN_4K` (4096 bytes), strukturet optager 24 bytes, beregnet til direkte læs/skriv; det ejer hele allokeringen, kan flyttes tværs tråde, men deler ikke skrivebytes.

- `try_with_cap` / `with_cap`: Allokerer `cap` bytes, synlig længde er nul; hvis layout ikke kan repræsenteres, returnerer den første `BufError::CapOverflow`, den anden paniker.
- `with_zeroed`: Allokerer `cap` bytes og nul-initierer, synlig længde er lig med kapacitet.
- `from_slice`: Allokerer og kopierer `src`, synlig længde er lig med slice-længde.
- `cap` / `len` / `is_empty`: Kapacitet, synlig længde og tomhedstest.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: Første byte-adresse og synligt präfiks.
- `clear` / `truncate` / `set_len`: skjuler alle bytes, afkorter eller justerer den synlige længde; `set_len` er `unsafe`, og kaldende kode skal sikre, at den nye længde ikke overstiger kapaciteten.

Tom værdi bruger dængende peger med adresse `ALIGN_4K`, nul-længde slice er stadig gyldig; `Deref`, `AsRef` og `AsMut` peger alle på det synlige präfiks. `IoBuf` token er adresse, kapacitet og længde; `IoBufMut` giver desuden hele kapaciteten til kernelen.

### Kompakt visning

`Slice<B>` opbevarer `start..end` over den underliggende buffer; de to offset presser ind som `u32`. `Slice<Vec<u8>>` er på 64-bits-mål præcis 32 byte, på 32-bits-mål 20 byte; yderligere skift skaber ingen allokering.

- `Slice::new` / `new_mut`: Tjekker respektive initialiseret präfiks og skrivebar kapacitet for range; ud for grænsen returneres `BufError::SliceOutOfBound`, hvis ende-offset ikke passer i `u32` returneres `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: Hent eller lån ejeren; de sidste to forlader visningen.
- `start` / `end` / `range`: Absolutte offset i den underliggende buffer.
- `flatten`: Slår to visningslag sammen til ét; offset er relative til den yderste buffer.
- `IoBufExt::try_slice` / `slice`: For hvert read-only buffer oprettes en visning; `slice` paniker ud for grænsen.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: For hver skrivebar buffer oprettes en skrivebar visning.

`Slice` implementerer `IoBuf`, `IoBufMut` og `SetLen`: ved dekonstruktion flyttes den underliggende adresse frem til det synlige startpunkt, token holder hele allokeringen, ved genoprettelse genoprettes samme visning fra token.

### To-segments vektor

`IoPair<A, B>` er et par af to buffere, felterne er offentlige, ét kald afleverer to segments.

- `new` / `into_inner`: Wrapper og henting af de to ejere.
- `IoVecBuf`: `vec_len` er konstant 2, `total_len` er summen af de to initialiserede længder, `into_raw_vec` skriver højst to poster.
- `IoVecBufMut`: `total_cap` er summen af de to kapaciteter, `into_raw_mut_vec` skriver højst to skrivebare poster, `set_vec_len` fylder først det første segment og tildeler så det andet.

Ved dekonstruktion af den første buffer holder guard token; hvis anden dekonstruktion paniker, gendanner guard den første, ingen lækage eller dobbeltfrigivelse.

### Lokal ejer

`LocalBuf` og `LocalBufMut` tilhører kun en kerne, referencetællingen er i `Cell<u32>`, typerne er markeret som hverken `Send` eller `Sync`.

`LocalBuf` har tre lagringsmåder: nyttelast på højst `INLINE_CAP` (23 byte) ligger i værdien; statisk nyttelast låner `&'static [u8]`; større nyttelast lægges i en delt blok. Delte blokke har to slags headers: en almindelig blok placerer 16-byte `RcShared` og nyttelasten i samme allokering, mens den adskilte header `DetachedShared` allokeres separat og peger på en rå blok af præcis størrelse. Kun `LocalBuf` implementerer `Clone`: inline-nyttelast kopieres byte for byte, statisk nyttelast deles, og delt blok tælles op med én.

`LocalBuf` implementerer `Deref<Target = [u8]>` og `AsRef<[u8]>`, og `LocalBufMut` tilføjer desuden `DerefMut` og `AsMut<[u8]>`.

- `INLINE_CAP`: øvre grænse for inline-nyttelast, konstant 23.
- `new` / `from_static`: Tom værdi allokerer ikke, statisk payload kopieres ikke.
- `copy_from_slice`: Kopiér payloadet til en indlinværdi eller en almindelig delt blok.
- `from_vec`: Payload på op til `INLINE_CAP` kopieres indlin; større payload overtager direkte `Vec`'s heap-allokering uden at kopiere eller allokerer om; tom vektor behandles som almindelig kopiering og frigøres selv.
- `len` / `is_empty` / `as_slice`: Synlige bytes.
- `slice`: Inline payload kopieres til ny inline-værdi; statisk og delte blokke deles zero-copy, delte blokke inkrementeres først og pointer flyttes derefter.
- `split_to` / `split_off`: Del synlige bytes i to ved angivet position; delte blokke inkrementerer kun referencer og flytter pointer, inline payload kopieres på plads.
- `try_into_mut`: Sukcer kun når payload er en almindelig delt blok eller adskilt head-blok og `ref_cnt == 1`; indlinet, statisk, stadig andre ejere samt poolerede blokke returneres uændret. Adskilt head-blok frigives fra head og gendannes til en skrivebar buffer uden head ved den oprindelige baseadresse og kapacitet. Ved succes kan `len > 0` skrive fra `ptr` til blokkens ende, `len == 0` genoptager prefixen direkte.

`LocalBuf`'s `IoBuf::into_raw` løfter ikke-tom inline payload til delt blok; at flytte token gør ikke den adresse, der afleveres til kernelen, ugyldig; tom inline returnerer dængende adresse med længde nul. Token `LocalRaw` holder hele den oprindelige værdi, `from_raw` henter den direkte.

`LocalBufMut` har ingen indlinsti og implementerer ikke `Clone`: `with_cap` allokerer ved `cap > 0` direkte en råblok på præcis `cap` byte uden head, så en 4 KiB-forespørgelse rammer allokatorens 4 KiB-størrelsesklasse præcist; `cap == 0` allokerer ikke, ligesom `new`. Eksklusiv destruktion frigør råblokken direkte.

- `new` / `with_cap` / `with_shared_cap`: opretter en tom værdi, allokerer en rå blok på præcis `cap` byte, eller allokerer delt header og nyttelast på én gang, så en efterfølgende `freeze` direkte kan overtage den.
- `len` / `cap` / `is_empty` / `remaining_mut`: Synlig længde, kapacitet, tomhedstest og resterende skrivebar.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: Læs/skriv synlige bytes og justér længde, `set_len` er `unsafe`.
- `clear`: Skjuler alle byte, og hvis det er den eneste ejer, tilskrives den fremliggede prefix i blokstarten tilbage til kapaciteten; adskilt head-blok frigives fra head og gendannes til head-løs tilstand.
- `reserve`: Allokeres ikke hvis den tilbageværende kapacitet er tilstrækkelig; hvis den er den eneste ejer og hele blokken er tilstrækkelig, flyttes prefixen tilbage til blokstarten og genoptages; ellers allokeres en ny råblok, hvor kapaciteten er maksimum af `len + additional`, `GROW_MIN` (64) og dobbelt den gamle kapacitet, hvorefter prefixen kopieres.
- `put_slice` / `put_u8`: Sikre plads først, så tilføj.
- `split_to_frozen` / `freeze`: De første `at` byte eller hele segmentet frys til read-only `LocalBuf`, deler den samme blok med den mutable værdi uden overlap; head-løs blok får en adskilt head tilføjet ved første deling, `freeze` for payload på op til `INLINE_CAP` skifter til at kopiere indlin og frigør råblokken.

`LocalMutRaw` er tokenen der afleveres til kernelen; `LocalBufMut`'s `into_raw` afleverer dens synlige präfiks, `into_raw_mut` afleverer hele kapaciteten.

### Sides størrelse og alignering

`ALIGN_4K` (4096) er kun den minimale alignering for direkte I/O og svarer ikke til kernens baseside: Apple Silicons baseside er 16 KiB, og visse arm64 Linux-systemer har 64 KiB. `PageArena`'s mappingslængde, `discard_range`'s genvindingsspan samt backendens `F_NOCACHE`/skrivgennem-offset skal alle beregnes ud fra basesiden.

- `page_byte`: Den aktuelle proces' baseside; på Unix fortolkes den via `sysconf(_SC_PAGESIZE)`. Med `feature = "std"` cacher `OnceLock` værdien én gang; `no_std + alloc`-bygger spørger hver gang og bruger ikke `OnceLock`; Windows, Miri og baremetal falder tilbage til `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())` – både direkte I/O og deskriptorniveaus cachefri overførsel bruger denne fælles kornstørrelse.
- `page_round_up` / `page_round_down`: Afrunder længden op/til ned til hele basesider; ved overflow ved opad-afrounding mættes værdien til `usize::MAX`, og allokeringer afvises stadig af layoutkontrol.
- `PageArena`: `try_new` afrunder kapaciteten op til hele basesider; `len` er altid et heltals-multiplum af basesiden. `discard_range` trækker kun indad til hele basesider, så et sidekrydsende interval ikke skader overlevende undersidedata.

### Sideblok-pulje

`SizeClass` er fem blok-størrelser, `CLASS_CNT` er 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` er henholdsvis 1, 2, 4, 16 og 64 KB.
- `block_per_arena`: De første tre har 64 blokke pr. sideblok-område, `K16` har 32, `K64` har 16.
- `arena_byte_len`: Blok-størrelse gange antal blokke, altid et multiplum af 4KB.
- `for_size`: Mindste klasse der kan rumme den angivne størrelse; nul eller over 64 KB returnerer `None`.

`PoolCfg` beskriver genvindelsesstrategi; `new` holder som standard ingen sideblok-områder, genvindelse først efter to på hinanden følgende inaktive ticks.

- `with_min_keep_arena` / `min_keep_arena`: Minimum sideblok-områder pr. klasse der holdes inaktive.
- `with_idle_tick_min` / `idle_tick_min`: Hvor mange på hinanden følgende inaktive ticks før genvindelse tillades.

`BufPool` holder fem niveauer af sidesblokområder per core, hvor hvert sidesblokområde mapperes direkte fra OS-kernen, og blokstatus komprimeres i et `u64`-bitmæle: de første 64 sidesblokområders ledige bits indliner i spanden, flere placeres i et supplementært bitmæle. Allokering og returnering er en indlin varm sti; ved returnering skrives det ledige bit kun når sidesblokområdet skifter fra fuldt til har frie blokke, ellers røres bitmælet ikke. Spandstatus gemmes i `UnsafeCell`, hver operation tager kun ét eksklusivt lån inden for samme kald og afslutter straks, så der opstår ingen lånekollisioner, og man undgår `RefCell`'s runtime-tjek; `handle_cnt` placeres som det første felt i strukturen, deler den første cache-række med `Rc`-tælleren og det første spands varme felt, returneringsstien læser det først, før den afgør om ledig status skal røres.

- `new` / `with_cfg` / `cfg`: Opret pulje og læs/sæt strategi.
- `alloc` / `alloc_for`: Lån blok i angivet klasse eller mindste rumsende størrelse; sidstnævnte returnerer `None` for nul og overskridende størrelser.
- `trim_idle_rss`: modtager en monoton nanosekundmåling, estimerer højvandet med et heltalseksponentielt vægtet glidende gennemsnit, ophæver kortlægningen af inaktive sideblokke-områder eller kasserer residente sider på stedet, frigiver desuden cachelagrede frosne hoveder og returnerer genindvundet mængde.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: antal aktive blokke i én størrelsesklasse eller alle, mappede sideblokområder og antal mappede byte.
- Clone inkrementerer kun handle-tælleren; når den sidste handle frigives, afmappes fuldt inaktive sideblok-områder med det samme, aktive sideblok-områder frigives når den sidste blok returneres.
- `PoolInner` implementerer `ReclaimHook`, og `BufPool`'s `on_reclaim` videresender til `trim_idle_rss`; kriteriet for `has_reclaim` stemmer overens med `trim_idle_rss`'s stabile margin, sideblokamråder hvor stabile sider er reserveret og permanente sider er kasseret regnes ikke som genindvindelige, og den inaktive cyklus kan sove ubestemt.
- `reclaim_weak`: Returnerer en `Weak<dyn ReclaimHook>` bundet til den fælles pools tilstand. Krogen lever i sidebrik-området, så driveren ved registrering af genvindingskrogen ikke behøver at beholde en `Rc<BufPool>`, der kun eksisterer for `Weak`'s skyld.

`PooledBuf` er en lånt skrivebar blok; destruktør, frysning eller token-fragivelse returnerer blokken til sideblok-området.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: Synlig længde, blok-størrelse, klasse og længdejustering.
- `as_slice` / `as_mut_slice` / `set_len`: Synlige bytes og `unsafe` længdejustering.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: uinitialiseret visning af hele blokken samt adresse til den første byte, uafhængigt af afkortning via `len`; kaldende kode, der bevarer headroom/tailroom, kan ved `len` lig nul direkte adressere ethvert offset uden selv at skulle cachelagre basisadressen. `as_uninit_mut` er en `unsafe`-metode, og kaldende kode skal sikre, at det synlige præfiks forbliver initialiseret.
- `open_mut`: Udvider den synlige længde til `offset + need` efter behov og returnerer en skrivbar slice, og springer over gentaget nulstilling af fuldt initialiserede blokke; kun når helbloksemantikken er blevet beskadiget via en uinitialiseret visning, nulstilles den uskrevne hale efter behov.
- `freeze`: fryser de synlige bytes til en `LocalBuf` og udskifter hovedet med et blokhead med brugerdefineret frigivelsescallback; hovedet hentes fra puljens cache og returneres (og cachelagres) igen, når den sidste visning destrueres; under stabile forhold allokere hverken frysning eller frigivelse. Selv når alle puljes håndtering er frigivet, returneres blokken stadig til den korrekte sideblokke-område; null-værdier returneres direkte.
- Implementerer `IoBuf`, `IoBufMut` og `SetLen`; token `PooledRaw` holder hele blokken.

### Kompositorer

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` og `WriteAtRentExt` implementeres automatisk for alle tilsvarende strøme, returnerer native `impl Future`, uboksede.

- `read_exact`: Udfyld `0..buf_cap()`; første gang overgives bufferen direkte til streamen uden at wrap i `Slice`, ved fuldt fyldt returneres, kun ved delvis læsning eller `Interrupted` gås ind i genoptagningsloop; nul kapacitet returneres direkte som succes, over `u32::MAX` afvises før overgivelse; hvis kilde slutter for tidligt rapporteres `UnexpectedEof`, hvis stream formindrer bufferen rapporteres `InvalidData`.
- `write_all`: Skriv hele den initialiserede prefix; første gang overgives bufferen ligeledes direkte, ved fuldt skrevet returneres; hvis modtager ikke accepterer et eneste byte rapporteres `WriteZero`.
- `write_vec_all`: Skriver hele vektoren ifølge `total_len`; efter en delvis skrivning skjuler en intern cursor de modtagne byte, og næste runde fortsætter fra den korrekte position. Returnerer `(resultat, antal modtagne byte, oprindelig vektor)`; ved fejl gives den skrevne præfiks ligeså, så kalleren kan vurdere om hele segmentet kan spilles igen.
- `write_pair_all`: Afleverer to buffere på én gang via `IoPair`; hvis transportlaget ikke har accepteret nogen bytes og afviser spredte og samlede skriv med `Unsupported`, sker der automatisk fallback til to sekventielle `write_all`-kald, og de to buffere returneres uændrede.
- `read_exact_at`: Med `&self` fra `off` continuous positioneret læsning, offset flyttes med fremskridt; hvis offset-addition overskrider `u64` giver `BufError::OffsetOverflow`.
- `write_all_at`: positioneret skrivning af hele det initialiserede præfiks med `&self`, hvilket muliggør samtidige skrivninger til ikke-overlappende områder på samme håndtag.

Alle metoder returnerer bufferen sammen med fejl ved fejl.

### Forvaltet kopiering

`copy_managed` og `copy_managed_pooled` skriver hvert vindue lånt af forvalte læser til skrive-enden; vinduet kopieres først til buffer, derefter `consume` tilbagetrækker, og først derefter afleveres til skrive, så skrive låner ikke læserens ringbuffer.

- Begge deler samme loop: den buferede kapacitet henteres kun, når den er for lille til det aktuelle vindue, ellers genbruges den; vinduet kopieres rå ind i bufferen og `set_len` påsættes, hvorefter `consume` trækker det tilbage.
- `copy_managed`: Første runde allokerer en fast 64 KB head-løs `LocalBufMut`-buffer.
- `copy_managed_pooled`: Første runde tager mindste rumsende blok fra pulje ifølge vinduestørrelse; når vinduet vokser, stiger højst til `K64`, over alle klasser giver `InvalidInput`; bufferen kommer fra puljen, ved fejl eller afbrydelse returneres den direkte.
- Begge returnerer det totale antal bytes skrive-enden accepterede; tælling over `u64` giver `InvalidData`.

Forskellen mellem de to er kun buffer-kilden: den første opretter sin egen heap-blok, den anden genbruger pulje-blok.

### Features og kompileringsgates

`std` er aktiveret som standard; deaktiveres den, kompileres med `#![no_std]` + `alloc`, så den kan bruges på operativsystem-frie mål som `aarch64-unknown-none`, `x86_64-unknown-none` m.fl.

- `default = ["std"]`: Bevarer værtens adfærd uændret.
- `std`: tilføjer kun konvertering til `std::io::Error` samt gennemsigtig formidling af `hio_trait/std` og `thiserror/std`.
- Unix' `libc`-afhængighed har sine standardfeatures deaktiveret, hvilket gør `--no-default-features` `#![no_std]`-bygger mulige.

Uden `std` kan `BufError` stadig konverteres til `hio_trait::IoError`; kun konverteringen til `std::io::Error` er gate-baseret. På baremetal-mål forhandles sidebrik-allokering gennem den globale allokators `alloc_zeroed`, frigivelse gennem `dealloc`, og `discard_chunk` returnerer `false`.

### Fejl

`BufError` har tre varianter: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` og `OffsetOverflow { off, delta }`. Ved aktiveret `std` mapper konverteringen til `io::Error` ensrettet til `InvalidInput`; uanset feature-kombination kan den konverteres til `hio_trait::IoError`.

## Detaljeret ydeevnetsvurdering

${ ./bench/detail.md }
