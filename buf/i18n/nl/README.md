# hio_buf

De bufferfundamentlaag van de hio-runtime biedt een single-core event loop: uitgelijnde opslag, compacte weergaven, niet-atomaire lokale eigenaren, een pagina-uitgelijnde paginablokpool en verpakkingsvrije lees/schrijfcombinatoren.

Bij voltooiingsgestuurde lees/schrijfacties mag de user-space tijdens de periode dat de kernel de buffer houdt geen exclusieve pointers achterlaten; na terugkeer wordt de buffer ongewijzigd teruggegeven. `hio_buf` verankert deze beperkingen in types: het adres is stabiel binnen de levenscyclus, eigendom wordt als geheel overgedragen en hernomen, en noch een mislukking noch een annulering lekt een allocatie.

## Prestatie-evaluatie

${ ./bench.md }

## Kernkenmerken

- Geen aliasing bij overdracht: de token bezit het volledige blok en er zijn geen losse referenties tijdens het gebruik door de kernel.
- Stabiele adressen: een inline belading wordt vóór overdracht aan de kernel naar een gedeeld blok verhoogd; verplaatsen van de token maakt de pointer niet ongeldig.
- Compacte weergaven: offsets worden als `u32` opgeslagen; herhaald opsplitsen doneert geen allocatie.
- Niet-atomair tellen: binnen één kernel wordt het aantal eigenaren bijgehouden met een gewoon getal, zonder atomaire instructies.
- Compacte mutabele eigenaar: `LocalBufMut` comprimeert met een getagde `Backing` een "naakte allocatie" en een "gedeeld kop" binnen 32 bytes; recycling aan de voorkant vereist geen apart basisadresveld meer.
- Eénmalige allocatie bevriezen: `LocalBufMut::with_shared_cap` allocateert kop en payload direct; `freeze` overdraagt daarna alleen de bestaande kop, waardoor de tweede allocatie valt.
- Actieve blokstatiestiek: `BufPool::total_live_block_cnt` telt het aantal gebruikte blokken over vijf grootteklassen.
- Gecached zero-copy: bevriezen geeft alleen het eigendom over; het blok wordt teruggegeven wanneer de laatste view wordt vrijgegeven, de header wordt in de pool gecached en hergebruikt, en in stationaire toestand wordt bij bevriezen niet gealloceerd.
- Compacte pool-handles: `PooledBuf` en `ManagedBuf` zijn vast 24 bytes; lengte, niveau en slotmarkering worden in één `u32` gepakt.
- Recyclage bij inactiviteit: op basis van het actieve hoogwatermark wordt bepaald of inactieve paginablokken ontmapt of resideerbare pagina's op de plek worden verbroken.
- Vereenigde paginagrootte: `page_byte` leest de basispagina van het proces; `io_align` neemt de grotere van de basispagina en `ALIGN_4K`; `page_round_up` / `page_round_down` dienen voor paginablok-mapping en recyclingbreedte; een 16 KiB-pagina op Apple Silicon wordt niet als 4 KiB behandeld.
- Geen bufferverlies bij fout: de combinator returned de fout en de buffer tegelijk.
- Standaard `no_std` + `alloc`: compileert ook op targets zonder operating system; `std` voegt alleen stdlib-foutconversies toe.

## Bestandsindeling

- `src/lib.rs`: module-exporten; alle publieke types zijn importeerbaar vanuit de crate-wortel.
- `src/error.rs`: `BufError` en de conversie naar `io::Error`.
- `src/sys.rs`: private systemcalls en paginagrootte-cache, hinting van grote pagina's, paginablok-mapping en vrijgave, en het verwerpen van residente pagina's.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` en `AlignedBuf`.
- `src/slice.rs`: `Slice` en de opsplitsingsextensietraats `IoBufExt` en `IoBufMutExt` voor respectievelijk lees- en schrijfzijde.
- `src/local/`: `LocalBuf`, `LocalBufMut` en de token `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` en `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` en `ManagedBuf` voor hergebruik van beheerde ontvangstbuffers door netwerkbackends; `new` lost `buf_len` bij constructie op naar een grootteklasse en cache die; `acquire` leent direct een blok uit die klasse en rapporteert "niet ondersteund" bij overschrijding van de maximale klasse.
- `src/comb.rs`: de vier combinator-eigenschappen, plus `copy_managed` en `copy_managed_pooled`.
- `examples/buf_basic.rs`: volledig uitvoerbaar demo.

## Gebruik en interface

```rust
//! Doorwerking van de kern van `hio_buf`: uitgelijnde opslag en compacte weergaven, niet-atomaire lokale eigenaren,
//! een pagina-uitgelijnde paginablokpool en een huur-gebaseerde stroomcombinator,
//! allemaal aangedreven door een eenvoudige single-file executor op een gefragmenteerde gesimuleerde transfer.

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

/// Drijft `fut` tot voltooiing in de huidige thread.
///
/// Elke gesimuleerde transfer hieronder eindigt zonder te wachten op een wakeup; één busy-loop is voldoende.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmentbron: een enkele `read` levert ten hoogste `frag` bytes op.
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
    // SAFETY: De onderstaande kopie initialiseert precies `0..take` en publiceert hetzelfde bereik via `set_len`.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: vanaf `pos` in de payload zijn er `take` leesbare bytes,
    // de doelbuffer bevat `buf_cap()` schrijfbare bytes.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: de bovenstaande kopie initialiseert precies de eerste `take` bytes.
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

/// Fragmentbestemming: een enkele `write` ontvangt ten hoogste `frag` bytes.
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
      // SAFETY: na de splitsing komt elk eigen buffer overeen met een geldig item,
      // `take` valt nog binnen dat leesbare interval.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` is de enige token die in deze aanroep niet is hersteld.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Beheerde bron: `fill_buf` leent een venster van ten hoogste `frag` bytes.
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
  // Uitgelijnde opslag en compacte weergave. `slice_mut` opent een schrijfvenster,
  // `read_exact` vult het, `into_inner` geeft de eigenaar terug, daarna `slice`
  // leest het geïnitialiseerde voorvoegsel zonder een tweede allocatie.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Twee eigen buffers worden samengevoegd tot één scatter-gather vector voor gebruik in een enkele aanroep.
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

  // Lokale eigenaar. Het bevroren voorvoegsel en de bevroren staart delen dezelfde allocatie,
  // slicing veroorzaakt geen kopie; het blok wordt ingetrokken zodra het de enige eigenaar is.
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

  // Paginablokpool. Neem het kleinste geschikte blok, vul het met fragmentlezingen en bevries zonder kopie;
  // bij destructie van de bevroren weergave wordt het blok teruggegeven; het inactieve paginablokgedeelte wordt bij de volgende trimming unmapped.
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

  // Huurcombinator. `read_exact` vult de fragmentbron, `write_all` leegt de fragmentbestemming,
  // `copy_managed_pooled` laat het venster van de beheerde lezer door hetzelfde gepoolde blok stromen.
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

Een volledige uitvoerbare demo staat in [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Interface

### Uitgelijnde opslag

Het startadres van `AlignedBuf` is uitgelijnd op `ALIGN_4K` (4096 bytes); de struct beslaat 24 bytes en is rechtstreeks lees-/schrijfbaar. Ze bezit de volledige allocatie exclusief, kan over threads heen verplaatst worden, deelt echter geen schrijfbaar byte.

- `try_with_cap` / `with_cap`: doneert `cap` bytes, zichtbare lengte is nul; bij een onvoorstellbare layout geeft de eerste `BufError::CapOverflow` terug en de tweede panict.
- `with_zeroed`: doneert `cap` bytes en initialiseert ze tot nul; zichtbare lengte is gelijk aan de capaciteit.
- `from_slice`: doneert en kopieert `src`; zichtbare lengte is gelijk aan de slice-lengte.
- `cap` / `len` / `is_empty`: capaciteit, zichtbare lengte en leegtecontrole.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adres van het eerste byte en het zichtbare prefix.
- `clear` / `truncate` / `set_len`: alle bytes verbergen, afkappen, zichtbare lengte aanpassen; `set_len` is `unsafe`, de aanroeper moet garanderen dat de nieuwe lengte de capaciteit niet overschrijdt.

Een lege waarde gebruikt een losse pointer met adres `ALIGN_4K`; een slice met lengte nul is nog steeds geldig. `Deref`, `AsRef` en `AsMut` wijzen allemaal naar het zichtbare prefix. De `IoBuf`-token bestaat uit adres, capaciteit en lengte; `IoBufMut` geeft daarnaast de volledige capaciteit aan de kernel.

### Compacte weergave

`Slice<B>` bewaart `start..end` bovenop de onderliggende buffer; de twee offsetten worden opgekneld tot `u32`. `Slice<Vec<u8>>` is exact 32 bytes op een 64-bits target en 20 bytes op een 32-bits target; opnieuw snijden allocateert niet.

- `Slice::new` / `new_mut`: controleert de reeksgrens respectievelijk op het geïnitieerde prefix en de schrijfbaar capaciteit; buiten de grenzen geeft `BufError::SliceOutOfBound` terug, en als de eind-offset niet in een `u32` past, `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: haalt de eigenaar terug of leent hem; de laatste twee stappen uit de weergave.
- `start` / `end` / `range`: absolute offsets van de weergave binnen de onderliggende buffer.
- `flatten`: voegt twee weergavelagen samen tot één; offsetten zijn relatief ten opzichte van de buitenste buffer.
- `IoBufExt::try_slice` / `slice`: snijdt voor elke alleen-lees-buffer een weergave uit; `slice` panict bij overschrijding.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: snijdt voor elke schrijfbaar buffer een schrijfbaar weergave uit.

`Slice` implementeert `IoBuf`, `IoBufMut` en `SetLen`: bij ontbinding wordt het onderliggende adres naar het zichtbare startpunt verplaatst, de token bezit de volledige allocatie en bij reconstructie wordt dezelfde weergave uit de token herbouwd.

### Twee-segmentvector

`IoPair<A, B>` is een tuple van twee buffers met publieke velden; één aanroep dient beide segmenten aan.

- `new` / `into_inner`: verpakt en haalt beide eigenaren terug.
- `IoVecBuf`: `vec_len` is altijd 2, `total_len` is de som van de twee geïnitieerde lengtes; `into_raw_vec` schrijft hoogstens twee items.
- `IoVecBufMut`: `total_cap` is de som van de twee capaciteiten; `into_raw_mut_vec` schrijft hoogstens twee schrijfbaar items; `set_vec_len` vult eerst het eerste segment en doneert daarna het tweede.

Nadat de eerste buffer is ontbonden, wordt de token eerst door de guard vastgehouden; als de tweede ontbinding panict, herstelt de guard de eerste: geen lek en geen dubbele vrijgave.

### Lokale eigenaar

`LocalBuf` en `LocalBufMut` behoren tot slechts één kernel; de referentie telling staat in een `Cell<u32>`; het type is noch `Send` noch `Sync`.

`LocalBuf` heeft drie opslagwijzen: een payload van niet meer dan `INLINE_CAP` (23 bytes) wordt in de waarde zelf opgeslagen; een statische payload leent een `&'static [u8]`; een grotere payload wordt in een gedeeld blok geplaatst. Gedeelde blokken hebben twee soorten headers: een gewoon blok plaatst een `RcShared` van 16 bytes en de payload in dezelfde allocatie; de afzonderlijke header `DetachedShared` wordt apart gealloceerd en wijst naar een raw blok van exact de juiste grootte. Alleen `LocalBuf` implementeert `Clone`: een inline payload wordt byte voor byte gekopieerd, een statische payload wordt gedeeld, en bij een gedeeld blok wordt de teller met één verhoogd.

`LocalBuf` implementeert `Deref<Target = [u8]>` en `AsRef<[u8]>`; `LocalBufMut` voegt daarnaast `DerefMut` en `AsMut<[u8]>` toe.

- `INLINE_CAP`: bovengrens voor inline payload, constante 23.
- `new` / `from_static`: een lege waarde doneert geen allocatie; een statische belading wordt niet gekopieerd.
- `copy_from_slice`: kopieert de payload naar een inline waarde of een gewoon gedeeld blok.
- `from_vec`: payloads van niet meer dan `INLINE_CAP` worden inline gekopieerd; grotere payloads nemen de heap-toewijzing van de `Vec` direct over, zonder te kopiëren of te herschikken; lege vectoren worden als gewone kopie behandeld en zelfstandig vrijgegeven.
- `len` / `is_empty` / `as_slice`: zichtbare bytes.
- `slice`: een inline belading wordt naar een nieuwe inline waarde gekopieerd; statische en gedeelde blokken worden zero-copy gedeeld, waarbij bij gedeelde blokken eerst de teller wordt verhoogd en dan de pointer wordt verplaatst.
- `split_to` / `split_off`: splitst de zichtbare bytes op de aangegeven positie; gedeelde blokken krijgen alleen een extra referentie en een verplaatste pointer, inline beladingen worden op de plek gekopieerd.
- `try_into_mut`: slaagt alleen als de payload een gewoon gedeeld blok of een losse kopblok is en `ref_cnt == 1`; inline, statisch, nog andere eigenaars en gepoelde blokken worden ongewijzigd teruggegeven. Een losse kopblok lost de kop tegelijk los en wordt hersteld tot een schrijfbaar koploos buffer met het oorspronkelijke basisadres en de capaciteit. Bij succes is het bereik van `ptr` tot het blok-einde schrijfbaar wanneer `len > 0`, en wordt het prefix direct herpakt wanneer `len == 0`.

`IoBuf::into_raw` van `LocalBuf` verhoogt een niet-lege inline belading eerst naar een gedeeld blok; het verwijderen van de token maakt het aan de kernel gedane adres niet ongeldig. Een lege inline waarde geeft een losse pointer met lengte nul terug. De token `LocalRaw` bezit de oorspronkelijke waarde integraal; `from_raw` haalt hem direct terug.

`LocalBufMut` heeft geen inline-pad en implementeert `Clone` niet: `with_cap` wijst bij `cap > 0` direct een naakt blok van exact `cap` bytes toe zonder enige kop, zodat een aanvraag van 4 KiB precies de 4-KiB-grootteklasse van de toewijzer raakt; `cap == 0` wijst, zoals `new`, niets toe. Bij exclusieve destructie wordt het naakte blok direct vrijgegeven.

- `new` / `with_cap` / `with_shared_cap`: maken een lege waarde, alloceren een raw blok van precies `cap` bytes, of alloceren in één keer een gedeelde header en payload, zodat een volgende `freeze` deze direct kan overdragen.
- `len` / `cap` / `is_empty` / `remaining_mut`: zichtbare lengte, capaciteit, leegtecontrole en restschrijfbaar.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: lezen/schrijven en aanpassen van de zichtbare bytes; `set_len` is `unsafe`.
- `clear`: verbergt alle bytes en rekent, wanneer het de enige eigenaar is, het vrije prefix aan het blok-voorfront terug bij de capaciteit; een losse kopblok lost de kop tegelijk los en keert terug naar een koploze toestand.
- `reserve`: bij voldoende resterende capaciteit wordt er niets toegewezen; als enige eigenaar en het volledige blok toereikt is, wordt het prefix naar het blok-voorfront verplaatst en herpakt; anders wordt een nieuw naakt blok toegewezen met capaciteit gelijk aan het maximum van `len + additional`, `GROW_MIN` (64) en het dubbele van de oude capaciteit, waarna het prefix wordt gekopieerd.
- `put_slice` / `put_u8`: zorgt eerst voor ruimte alvorens toe te voegen.
- `split_to_frozen` / `freeze`: bevriest de eerste `at` bytes of het volledige segment tot een read-only `LocalBuf`, die met de muterbare waarde hetzelfde blok deelt en geen overlappende bereiken heeft; een koploos blok krijgt bij het eerste delen een losse kop, en `freeze` kopieert payloads van niet meer dan `INLINE_CAP` inline en geeft het naakte blok vrij.

`LocalMutRaw` is de token aan de kernel; `into_raw` van `LocalBufMut` geeft het zichtbare prefix af, `into_raw_mut` de volledige capaciteit.

### Paginagrootte en uitlijning

`ALIGN_4K` (4096) is alleen de minimale uitlijning voor directe I/O en is niet gelijk aan de kernelbasispagina: de basispagina op Apple Silicon is 16 KiB, op sommige arm64 Linux-systemen 64 KiB. De mappinglengte van `PageArena`, de recyclingbreedte van `discard_range` en de `F_NOCACHE`/direct-write-offsets van de backend moeten allemaal op basispagina worden berekend.

- `page_byte`: de basispagina van het huidige proces; op Unix opgelost via `sysconf(_SC_PAGESIZE)`; met `feature = "std"` wordt via `OnceLock` eenmalig gecached; in `no_std + alloc`-builds wordt per query opgehaald zonder `OnceLock`; op Windows, Miri en bare metal valt terug op `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; directe I/O en descriptor-niveaus cachevrije transfers gebruiken dit gedeelde granulaat.
- `page_round_up` / `page_round_down`: afronden van lengtes naar hele basispagina's omhoog/naar beneden; bij overflow van het omhoog afronden wordt verzadigd tot `usize::MAX`; bij allocatie wordt dit nog steeds afgewezen door de layout-check.
- `PageArena`: `try_new` rondt capaciteit omhoog naar hele basispagina's; `len` is altijd een geheelvoudige factor van de basispagina; `discard_range` krimpt alleen naar binnen tot hele basispagina's, en een pagina-overspannend bereik raadt overlevende subpagina-data niet aan.

### Pagina-blokpool

`SizeClass` kent vijf groottenklassen; `CLASS_CNT` is 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` bedraagt respectievelijk 1, 2, 4, 16 en 64 KB.
- `block_per_arena`: de eerste drie klassen kennen 64 blokken per arena, `K16` heeft 32 en `K64` heeft 16.
- `arena_byte_len`: blokformaat maal aantal blokken, steeds een veelvoud van 4 KB.
- `for_size`: de kleinste klasse die de opgegeven grootte herbergt; nul of meer dan 64 KB geeft `None` terug.

`PoolCfg` beschrijft de recyclagestrategie; `new` bewaart standaard geen arena's en recycleert pas na twee opeenvolgende lege tics.

- `with_min_keep_arena` / `min_keep_arena`: minimaal aantal arena's per klasse dat in rust bewaard blijft.
- `with_idle_tick_min` / `idle_tick_min`: aantal opeenvolgende lege tics waarna recyclage mag plaatsvinden.

`BufPool` houdt op één kern vijf paginablokzones vast, waarbij elke paginablokzone direct uit de kernel is gemappt en de bloktoestand in een `u64`-bitmap is gecodeerd: de beschikbare bits van de eerste 64 paginablokzones staan inline in de bucket, de rest in een aanvullende bitmap. Toewijzen en teruggeven zijn de inline hot-path; bij teruggeven wordt alleen wanneer een paginablokzone van volledig naar gedeeltelijk gevuld gaat een beschikbare bit geschreven, in alle andere gevallen wordt de bitmap niet aangeraakt. De bucket-toestand staat in een `UnsafeCell`, en elke operatie neemt binnen dezelfde aanroep één exclusieve lening op en beëindigt deze onmiddellijk, wat geen leningsconflicten oplevert en geen runtime-checks van `RefCell` vereist; `handle_cnt` staat als eerste veld in de structuur, deelt de eerste cache-line met de `Rc`-teller en het hot-veld van de eerste bucket, en het teruggeven-pad leest dit eerst, voordat wordt bepaald of de vrije-toestand wordt aangeraakt.

- `new` / `with_cfg` / `cfg`: aanmaken van de pool en lezen of instellen van de strategie.
- `alloc` / `alloc_for`: leent een blok van de opgegeven klasse respectievelijk de kleinste passend klasse; de laatste geeft `None` terug voor nul of afmetingen die alle klassen overschrijden.
- `trim_idle_rss`: neemt een monotoon nanosecondes-reading als invoer, schat het hoge waterpeil met een integer-gebaseerd exponentieel gewogen voortschrijdend gemiddelde, heft de mapping van inactieve pageblock-gebieden op of gooit resident pages ter plekke weg, vrijgeeft tegelijkertijd de gecachte bevroren headers en retourneert het aantal teruggewonnen units.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: per niveau of in totaal het aantal actieve blokken, de gemapte paginablokgebieden en het aantal gemapte bytes.
- Klonen verhoogt alleen de handle-teller; wanneer de laatste handle vrijkomt, wordt een volledig inactieve arena direct ontmapt en vrij een bezige arena zelf bij het teruggeven van het laatste blok.
- `PoolInner` implementeert `ReclaimHook`; de `on_reclaim` van `BufPool` wordt doorgestuurd naar `trim_idle_rss`; het criterium voor `has_reclaim` is consistent met het stabiele restant van `trim_idle_rss`; paginablokken die in de stabiele toestand behouden blijven en waarvan de persistente pagina's al zijn vrijgegeven, worden niet als herwinbaar aangemerkt, zodat de idle-loop langdurig kan slapen.
- `reclaim_weak`: retourneert een `Weak<dyn ReclaimHook>` gekoppeld aan de gedeelde poolstatus. De hook leeft mee met het paginablokgedeelte; bij registratie van de recyclinghook door een driver is er geen `Rc<BufPool>` meer nodig die uitsluitend voor de `Weak` bestaat.

`PooledBuf` is een geleend schrijfbaar blok; destructie, bevriezing of tokenvrijgave sturen het blok terug naar de arena.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: zichtbare lengte, blokformaat, klasse en aanpassing van de lengte.
- `as_slice` / `as_mut_slice` / `set_len`: zichtbare bytes en `unsafe`-lengteaanpassing.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: een ongeïnitialiseerde view van het hele blok en het adres van de eerste byte, niet beïnvloed door `len`; aanroepers die headroom/tailroom behouden kunnen bij `len` = 0 elk offset direct adresseren zonder zelf de basis te hoeven cachen. `as_uninit_mut` is een `unsafe`-methode; de aanroeper moet het zichtbare prefix geïnitialiseerd houden.
- `open_mut`：Indien nodig de zichtbare lengte uitbreiden naar `offset + need` en een schrijfbaar slice retourneren, waarbij het herhaald op nul zetten van volledig geïnitialiseerde blokken wordt overgeslagen; de nog onbeschreven eindregio wordt slechts aanvullend op nul gezet indien de semantiek van het volledige blok eerder via een niet-geïnitialiseerde weergave is verstoord.
- `freeze`: bevriest de zichtbare bytes tot een `LocalBuf` en vervangt de header door een block-header met een aangepaste vrijgave-callback; de header wordt uit de pool-cache gehaald, bij destructie van de laatste view wordt deze teruggegeven en opnieuw gecached, en in stationaire toestand worden bij zowel bevriezen als vrijgeven geen allocaties uitgevoerd. Zelfs als alle pool-handles zijn vrijgegeven, wordt het blok nog steeds aan het juiste pageblock-gebied teruggegeven; een nulwaarde wordt direct teruggegeven.
- Implementeert `IoBuf`, `IoBufMut` en `SetLen`; de token `PooledRaw` bezit het volledige blok.

### Combinators

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` en `WriteAtRentExt` worden automatisch geïmplementeerd voor alle corresponderende streams en geven een native `impl Future` terug, zonder boxen.

- `read_exact`: vult `0..buf_cap()`; de eerste rit geeft het buffer rechtstreeks aan de stroom, zonder `Slice`-wrapper, en keert terug zodra het vol is; alleen bij een deel-lees of `Interrupted` wordt de vervolgloop ingegaan; nul capaciteit slaagt direct, meer dan `u32::MAX` wordt vóór indienen geweigerd; vroege einde van de bron rapporteert `UnexpectedEof`, een stroom die het buffer verkleint rapporteert `InvalidData`.
- `write_all`: schrijft de volledige geïnitiatiseerde prefix weg; de eerste rit geeft het buffer ook rechtstreeks, en keert terug zodra alles geschreven is; als de ontvanger geen enkel byte accepteert wordt `WriteZero` gerapporteerd.
- `write_vec_all`: schrijft de volledige vector volgens `total_len`; na een gedeeltelijke schrijving verbreekt een interne cursor de geaccepteerde bytes, de volgende iteratie hervat op de juiste positie; retourneert `(resultaat, aantal geaccepteerde bytes, originele vector)`; bij falen wordt eveneens het geschreven voorvoegsel opgegeven, zodat de caller kan bepalen of een volledige replay mogelijk is.
- `write_pair_all`: dient via `IoPair` in één keer twee buffers in; als de transportlaag geen enkele byte heeft aanvaard én de scatter-gather-schrijf met `Unsupported` afwijst, wordt automatisch teruggevallen op twee opeenvolgende `write_all`-aanroepen en worden beide buffers ongewijzigd geretourneerd.
- `read_exact_at`: leest met `&self` een continue gepositioneerde reeks vanaf `off`; de offset schuift mee met de voortgang; sommen van offsets die `u64` overschrijden, meldt `BufError::OffsetOverflow`.
- `write_all_at`: schrijft met `&self` de volledige geïnitialiseerde prefix op de opgegeven positie, en staat gelijktijdige schrijfacties naar niet-overlappende secties op dezelfde handle toe.

Bij een fout wordt de buffer samen met de fout teruggegeven.

### Beheerde kopie

`copy_managed` en `copy_managed_pooled` schrijven elk venster dat de beheerde lezer leent door naar de schrijfzijde: het venster wordt eerst naar de staging gekopieerd, dan via `consume` uit dienst genomen, en pas daarna ingediend, zodat de schrijfzijde de ringbuffer van de lezer niet leent.

- Beide delen dezelfde lus: een herallocatie vindt alleen plaats wanneer de stagingscapaciteit onvoldoende is voor het huidige venster, anders wordt hergebruikt; het venster wordt eerst ruw gekopieerd naar de staging en `set_len` aangeroepen, daarna `consume` voor het afstoten.
- `copy_managed`: de eerste ronde allocateert een vaste 64 KB kopeloze `LocalBufMut` als staging.
- `copy_managed_pooled`: de eerste ronde pakt uit de pool het kleinste passende blok voor de venstergrootte; als het venster groter wordt, stijgt het tot `K64`; groter dan alle klassen meldt `InvalidInput`; het staging-blok komt uit de pool en wordt bij falen of annuleren direct teruggegeven.
- Beide geven het totale aantal door de schrijfzijde geaccepteerde bytes terug; een telling die `u64` overschrijdt, meldt `InvalidData`.

Het enige verschil is de herkomst van de staging: de eerste bouwt een eigen heapblok, de tweede hergebruikt poolblokken.

### Features en compileergating

`std` is standaard ingeschakeld; bij uitschakelen wordt gecompileerd met `#![no_std]` + `alloc`, geschikt voor targets zonder OS zoals `aarch64-unknown-none` en `x86_64-unknown-none`.

- `default = ["std"]`: behoudt het hostgedrag ongewijzigd.
- `std`: voegt alleen de conversie naar `std::io::Error` toe, en doorgeeft `hio_trait/std` en `thiserror/std`.
- De Unix-`libc`-dependency heeft default features uitgeschakeld, waardoor een `#![no_std]`-build met `--no-default-features` mogelijk is.

Zonder `std` kan `BufError` nog steeds worden geconverteerd naar `hio_trait::IoError`; alleen de conversie naar `std::io::Error` is gated. Op bare-metal targets verloopt paginablok-allocatie via `alloc_zeroed` van de globale allocator, vrijgave via `dealloc`, en `discard_chunk` retourneert `false`.

### Fouten

`BufError` heeft drie varianten: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` en `OffsetOverflow { off, delta }`. Met `std` ingeschakeld wordt de conversie naar `io::Error` uniform gemappt naar `InvalidInput`; in elke feature-combinatie is conversie naar `hio_trait::IoError` mogelijk.

## Gedetailleerde prestatiemeting

${ ./bench/detail.md }
