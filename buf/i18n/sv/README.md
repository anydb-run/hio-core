# hio_buf

hio-runtidets buffertgrundläggande lager som för en enkärnig eventloop tillhandahåller justerad lagring, kompakta vyer, icke-atomära lokala ägare, sidjusterade sidblockpooler samt bokslutsfria läs/skriv-kombinatorer.

Kompletteringsbaserade läs-/skrivanrop: medan kärnan håller bufferten får användarläget inte låta kvarstå en exklusiv pekar, och efter återkomst måste bufferten lämnas tillbaka i oförändrat skick. `hio_buf` inbackar dessa begränsningar i typer: adressen är stabil under hela livscykeln, ägarskapet överlämnas helhäftigt och återskapas därefter, och varken fel eller avbrott läcker allokeringar.

## Prestandaevaluering

${ ./bench.md }

## Centrala egenskaper

- Överlämning lämnar inga alias: tokenen innehar äganderätten till hela blocket, inga hangande referenser under kärnans användning.
- Stabila adresser: inlinade payloads lyfts till delade block före överlämning till kärnan; att flytta tokenen ogiltigförklarar inte pekarna.
- Kompakta vyer: offsetter lagras som `u32`, upprepade segmenteringar tilldelar inte.
- Icke-atomära räknare: inom en kärna underhålls antalet ägare med vanliga heltal, utan atomära instruktioner.
- Kompakt muterbar ägare: `LocalBufMut` packar "rå allokering" och "delad head" i en markerad `Backing` inom 32 byte, så att freemarker-återvinning inte längre behöver ett separat basadressfält.
- Enkelallokeringsfräsing: `LocalBufMut::with_shared_cap` allokerar head och last i ett svep, och `freeze` överlämnar därefter bara den befintliga headen, vilket sparar en andra allokering.
- Aktiva blockstatistik: `BufPool::total_live_block_cnt` summerar antalet block i bruk över de fem storleksklasserna.
- Poolad nollkopiering: frysning överför endast äganderätten, blocket återlämnas när den sista vyn förstörs, huvudet cachas och återanvänds i poolen, och i stabilt läge allokeras inget vid frysning.
- Kompakt poolade handtag: `PooledBuf` och `ManagedBuf` är fasta på 24 byte; längd, nivå och fackmarkör packas i en `u32`.
- Återvinning vid inaktivitet: baserat på aktiv högskovattinnivå bestäms om mappning ska tas bort eller residenta sidor slängs på plats.
- Enhetlig sidstorlek: `page_byte` läser in processens bas sida, `io_align` tar det största av bas sidan och `ALIGN_4K`, medan `page_round_up` / `page_round_down` används för sidblocksmappning och återvinningsutsträckning; Apple Silicons 16 KiB-sidor behandlas inte som 4 KiB.
- Ingen buffertförlust vid fel: kombinatorerna lämnar tillbaka felet tillsammans med bufferten.
- Standard `no_std` + `alloc`: kan kompileras även för OS-fria mål; `std` lägger bara till standardbibliotekets felkonverteringar.

## Filstruktur

- `src/lib.rs`: modulexporter, alla publika typer importerade från crate-roten.
- `src/error.rs`: `BufError` och konvertering till `io::Error`.
- `src/sys.rs`: privata systemsamtal och sidstorlekscachet, storsidstips, sidblocksmappning och frigörande samt dumpning av residenta sidor.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` och `AlignedBuf`.
- `src/slice.rs`: `Slice` samt läs- respektive skrivsegmenteringsutökningstrait:ar `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` och token `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` och `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` och `ManagedBuf` för återanvändning av förvaltade mottagningsbuffertar i nätverksbakslutet; `new` löser upp `buf_len` till en storleksklass vid konstruktion och cachar den, medan `acquire` lånar direkt från den nivån och rapporterar otillräcklighet om den maximala nivån överskrids.
- `src/comb.rs`: fyra kombinator-traits samt `copy_managed` och `copy_managed_pooled`.
- `examples/buf_basic.rs`: fullt körbart demo.

## Användning och gränssnitt

```rust
//! Genomgång av `hio_buf`-kärnan: justerad lagring och kompakta vyer, icke-atomära lokala ägare,
//! sidjusterade sidblockpooler samt lån-baserade strömkombinatorer,
//! allt drivet av en enkel enfils-exekutor på en simulerad fragmenterad överföring.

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

/// Driver `fut` till slutförande på aktuella tråden.
///
/// Varje simulerad överföring nedan avslutas utan att vänta på väckning; en busy loop räcker.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmentkälla: en enskild `read` lämnar ut högst `frag` byte.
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
    // SAFETY: Kopieringen nedan initierar exakt `0..take` och `set_len` publicerar samma intervall.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: Från `pos` i lasten finns `take` läsbara byte,
    // målbufferten innehåller `buf_cap()` skrivbara byte.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: Kopieringen ovan initialiserade exakt de första `take` byten.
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

/// Fragmentmål: en enskild `write` tar emot högst `frag` byte.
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
      // SAFETY: Efter uppdelning motsvarar varje ägda buffert ett giltigt postfält,
      // `take` faller fortfarande inom detta läsliga intervall.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` är den enda token som inte återställts i detta anrop.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Förvalta källa: `fill_buf` lånar ut ett fönster med högst `frag` byte.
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
  // Justerad lagring och kompakta vyer. `slice_mut` öppnar ett skrivbart fönster,
  // `read_exact` fyller det, `into_inner` lämnar tillbaka ägaren, och därefter `slice`
  // läser den initialiserade prefixen utan ytterligare allokering.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Två ägda buffertar slås ihop till en spridd/samlad vektor för ett enskilt anrop.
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

  // Lokal ägare. Fräserad prefix och fräserad svans delar samma allokering,
  // skivning skapar inga kopior, och blocket återvinns när det blir ende ägare.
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

  // Sidblockspool. Plocka den minsta tillräckliga nivån, fyll med fragmentläsning och fräs utan kopiering;
  // vid destruktions av den fräserade vyn lämnas blocket tillbaka, och lediga sidblocksområden avmappas vid nästa trimning.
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

  // Lån-baserad kombinator. `read_exact` fyller fragmentkällan, `write_all` tömmer fragmentmålet,
  // `copy_managed_pooled` låter den förvaltade läsarens fönster flöda genom samma poolade block.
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

Se [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) för en komplett körbar demonstration.

## Gränssnitt

### Justerad minneslagring

`AlignedBuf` startadress är justerad till `ALIGN_4K` (4096 byte), strukturen upptar 24 byte för direkt läsning och skrivning; den innehar hela tilldelningen exklusivt, kan flyttas mellan trådar men delar aldrig skrivbara byte.

- `try_with_cap` / `with_cap`: tilldelar `cap` byte med synlig längd noll; vid orepresentabel layout returnerar förra `BufError::CapOverflow`, senare panikerar direkt.
- `with_zeroed`: tilldelar `cap` byte och nollinitierar, synlig längd lika med kapacitet.
- `from_slice`: tilldelar och kopierar `src`, synlig längd lika med skivans längd.
- `cap` / `len` / `is_empty`: kapacitet, synlig längd och tomhetskontroll.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adress för första byte och synligt prefix.
- `clear` / `truncate` / `set_len`: döljer alla byte, trunkerar respektive justerar den synliga längden; `set_len` är `unsafe` och anroparen måste garantera att den nya längden inte överskrider kapaciteten.

Tomt värde använder en hangande pekar med adressen `ALIGN_4K`, noll-längdskiva är fortfarande laglig; `Deref`, `AsRef` och `AsMut` pekar alla mot synligt prefix. `IoBuf`-token är adress, kapacitet och längd; `IoBufMut` lämnar dessutom hela kapaciteten till kärnan.

### Kompakta vyer

`Slice<B>` sparar `start..end` ovanpå den underliggande bufferten; de två offseterna packas till `u32`. `Slice<Vec<u8>>` är exakt 32 byte på 64-bitarsmål respektive 20 byte på 32-bitarsmål, och ytterligare skivning allokerar inte.

- `Slice::new` / `new_mut`: kontrollerar omfånget mot respektive initialiserat prefix och skrivbar kapacitet; utanför gränsen returnerar `BufError::SliceOutOfBound`, sista offsett som inte ryms i `u32` returnerar `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: hämta eller låna ägaren, de två sista hoppar ur vyn.
- `start` / `end` / `range`: absolut offset i den underliggande bufferten.
- `flatten`: slå ihop två vyerskikt till ett, med offset relativt den yttersta bufferten.
- `IoBufExt::try_slice` / `slice`: segmentera en vy ur varje skrivskyddad buffert, `slice` panikerar vid översteg.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: segmentera en skrivbar vy ur varje skrivbar buffert.

`Slice` implementerar `IoBuf`, `IoBufMut` och `SetLen`: vid nedbrytning flyttas den underliggande adressen fram till synlig början, tokenen innehar hela tilldelningen, vid återställning reconstrueras samma vy från tokenen.

### Tvåsegmentvektorer

`IoPair<A, B>` är en tupel av två buffertar med publika fält, två segment kan skickas i ett anrop.

- `new` / `into_inner`: kapsla in och hämta tillbaka de två ägarerna.
- `IoVecBuf`: `vec_len` är alltid 2, `total_len` är summan av de två initialiserade längderna, `into_raw_vec` skriver högst två poster.
- `IoBufMut`: `total_cap` är summan av de två kapaciteterna, `into_raw_mut_vec` skriver högst två skrivbara poster, `set_vec_len` fyller först första segmentet sedan tilldelar det andra.

Efter nedbrytning av den första bufferten innehas tokenen av en vakt; om den andra nedbrytningen panikerar återställer vakten den första, utan läcka eller dubbel frigörelse.

### Lokala ägare

`LocalBuf` och `LocalBufMut` tillhör enbart en kärna, referensräkningen ligger i en `Cell<u32>`, typen är markerad som varken `Send` eller `Sync`.

`LocalBuf` har tre lagringssätt: nyttolaster som inte överstiger `INLINE_CAP` (23 byte) lagras i värdet; statiska nyttolaster lånar `&'static [u8]`; större nyttolaster läggs i ett delat block. Delade block har två typer av huvuden: vanliga block placerar 16-byte `RcShared` och nyttolasten i samma allokering, medan det separata huvudet `DetachedShared` allokeras separat och pekar på ett råblock med exakt storlek. Endast `LocalBuf` implementerar `Clone`: inline-nyttolaster kopieras byte för byte, statiska nyttolaster delas, och delade block ökar med ett.

`LocalBuf` implementerar `Deref<Target = [u8]>` och `AsRef<[u8]>`, `LocalBufMut` lägger dessutom till `DerefMut` och `AsMut<[u8]>`.

- `INLINE_CAP`: övre gräns för inline-nyttolast, konstanten 23.
- `new` / `from_static`: tomt värde tilldelar inte, statiska payloads kopieras inte.
- `copy_from_slice`: kopierar payload i ett inline-värde eller ett vanligt delat block.
- `from_vec`: payload som inte överstiger `INLINE_CAP` kopieras inline; större payload tar direkt över `Vec`-strukturens heap-tilldelning utan kopiering eller omfördelning; tomma vektorer hanteras som vanliga kopieringar och frigörs själva.
- `len` / `is_empty` / `as_slice`: synliga byte.
- `slice`: inlinade payloads kopieras till nytt inline-värde; statiska och delade block delas med noll-kopiering, delade block inkrementeras först sedan flyttas pekaren.
- `split_to` / `split_off`: dela synliga byte i två vid angiven position, delade block inkrementerar bara referens och flyttar pekare, inlinade payloads kopieras på plats.
- `try_into_mut`: lyckas endast när payload är ett vanligt delat block eller ett block med åtskild rubrik och `ref_cnt == 1`; inline, statisk, kvarvarande andra ägare samt poolade block returneras oförändrade. Ett block med åtskild rubrik åtskiljer samtidigt rubriken och återställs till ett skrivbart buffert utan rubrik vid den ursprungliga basadressen och kapaciteten. Vid framgång, `len > 0`, är allt från `ptr` till blockets slut skrivbart; `len == 0` återvinner prefixet direkt.

`LocalBuf` `IoBuf::into_raw` lyfter icke-tomma inlinade payloads till delat block först, att flytta tokenen ogiltigförklarar inte adressen som överlämnas till kärnan; tomt inline-värde returnerar en hangande adress med noll längd. Tokenen `LocalRaw` innehar det ursprungliga värdet i sin helhet, `from_raw` hämtar det tillbaka direkt.

`LocalBufMut` har ingen inline-sökväg och implementerar inte `Clone`: `with_cap` tilldelar direkt ett råblock utan rubrik på exakt `cap` byte när `cap > 0`, utan någon rubrik, så en 4 KiB-begäran träffar exakt allokerarens 4 KiB-storleksklass; `cap == 0` tilldelar inget, samma som `new`. Exklusiv destruktor frigör råblocket direkt.

- `new` / `with_cap` / `with_shared_cap`: skapar ett tomt värde, allokerar ett råblock med exakt `cap` byte, eller allokerar ett delat huvud och nyttolast i ett svep, redo att direkt överlämnas till ett efterföljande `freeze`.
- `len` / `cap` / `is_empty` / `remaining_mut`: synlig längd, kapacitet, tomhetskontroll och återstående skrivbart.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: läsning och skrivning av synliga byte samt längdansättning, `set_len` är `unsafe`.
- `clear`: döljer alla byte och när det är den enda ägaren beräknas prefixet som frigjorts vid blockets huvud tillbaka i kapaciteten; block med åtskild rubrik åtskiljer samtidigt rubriken och återställs till ett rubriklöst tillstånd.
- `reserve`: tilldelar inget när återstående kapacitet räcker; när det är den enda ägaren och hela blocket räcker flyttas prefixet tillbaka till blockets huvud och prefixet återvinns; annars tilldelas ett nytt råblock där kapaciteten är maksimum av `len + additional`, `GROW_MIN` (64) och det dubbla av den gamla kapaciteten, och prefixet kopieras sedan.
- `put_slice` / `put_u8`: säkerställ först utrymme och lägg sedan till.
- `split_to_frozen` / `freeze`: fryser de första `at` bytea eller hela segmentet till ett skumläsläs `LocalBuf`, delar samma block med det mutabla värdet med icke-överlappande intervall; rubrikläsa block får en åtskild rubrik vid första delningen, och `freeze` för payload som inte överstiger `INLINE_CAP` byter till inline-kopiering och frigör råblocket.

`LocalMutRaw` är tokenen som överlämnas till kärnan; `LocalBufMut` `into_raw` överlämnar synligt prefix, `into_raw_mut` överlämnar hela kapaciteten.

### Sidstorlek och justering

`ALIGN_4K` (4096) är bara den minsta justeringen för direkt I/O och motsvarar inte kärnans bas sida: på Apple Silicon är bas sidan 16 KiB och viss arm64-Linux 64 KiB. `PageArena`-s mappningslängd, `discard_range`-s återvinningsutsträckning samt bakslutets `F_NOCACHE`/skrivgenom-offset måste alla beräknas utifrån bas sidan.

- `page_byte`: den aktuella processens bas sida, löst ut med `sysconf(_SC_PAGESIZE)` på Unix; med `feature = "std"` cachas den en gång via `OnceLock`, medan `no_std + alloc`-byggen frågar vid varje tillfälle utan `OnceLock`; Windows, Miri och barmaskin faller tillbaka till `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; direkt I/O och deskriptor-nivåns cache-fria överföringar använder gemensamt detta steg.
- `page_round_up` / `page_round_down`: avrundar längden uppåt/nedåt till hela bas sidor; vid överskridning vid uppåtavrundning mättas värdet till `usize::MAX`, och vid behov av allokering avvisas det ändå av layoutkontrollen.
- `PageArena`: `try_new` avrundar kapaciteten uppåt till hela bas sidor, och `len` är alltid en heltalsmultipel av bas sidan; `discard_range` krymper endast inåt till hela bas sidor, och sidtvägande intervall påverkar inte överlevande undersiddata.

### Sideblockpool

`SizeClass` är fem blockstorleksklasser, `CLASS_CNT` är 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` är respektive 1, 2, 4, 16 och 64 KB.
- `block_per_arena`: de första tre klasserna har 64 block per sideblocksområde, `K16` har 32, `K64` har 16.
- `arena_byte_len`: blockstorlek gå antalet block, alltid ett multipel av 4 KB.
- `for_size`: minsta klass som rymmer storleken, noll eller över 64 KB returnerar `None`.

`PoolCfg` beskriver återvinningsstrategin, `new` bevarar som standard inga sideblocksområden, återvinning kräver två påföljande inaktiva takt.

- `with_min_keep_arena` / `min_keep_arena`: minimi antal sideblocksområden som bevaras per klass vid inaktivitet.
- `with_idle_tick_min` / `idle_tick_min`: antal påföljande inaktiva takt som krävs innan återvinning tillåts.

`BufPool` håller fem nivåer av sidblockspooler i en kärna, var och en sidblockspool mappas direkt från kärnan, blocktillstånd packas in i en `u64`-bitmäss: tillgänglighetsbitarna för de första 64 sidblockspoolerna ligger inline i bucketen, fler placeras i en kompletterande bitmäss. Tilldelning och återläggning är inline-heta sökvägar; vid återläggning skrivs en tillgänglighetsbit endast när en sidblockspool går från helt full till att ha lediga platser, i övriga fall rörs inte bitmässen. Buckettillståndet ligger i en `UnsafeCell`, varje operation tar ett exklusivt lån endast inom samma anrop och avslutar det omedelbart, vilket varken ger låankonflikter eller kräver `RefCell`-körtidskontroller; `handle_cnt` placeras som strukturens första fält och delar första cachraden med `Rc`-räknaren och den första bucketens heta fält, återläggningsvägen läser det först innan den avgör om ledigt tillstånd behöver röras.

- `new` / `with_cfg` / `cfg`: skapa poolen och läsa eller sätta strategin.
- `alloc` / `alloc_for`: låna ut block i angiven klass eller minsta klass som rymer storleken, senare returnerar `None` för noll och överdimensioner.
- `trim_idle_rss`: tar emot en monoton nanosekundavläsning och uppskattar hög vattennivå med ett heltalsbaserat exponentiellt viktat glidande medelvärde; avbinder mappningen av lediga sidblockområden eller slänger residenta sidor på plats, frigör samtidigt cachade frysta huvuden och returnerar antalet återvunna enheter.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: antal aktiva block i en enskild nivå eller totalt, mappade sidblockområden och antal mappade byte.
- Kloning inkrementerar endast handtagsräknaren; när sista handtaget frigörs mappas helt inaktiva sideblocksområden bort omedelbart, aktiva områden frigörs av sig själva när sista blocket återlämnas.
- `PoolInner` implementerar `ReclaimHook`, medan `BufPool`-metoden `on_reclaim` vidarebefordras till `trim_idle_rss`; kriteriet för `has_reclaim` är i linje med den stabila reservmängden i `trim_idle_rss` – sidblocksområden som behålls i stabilt läge och som redan släppt sina permanenta sidor räknas inte som återvinningsbara, så den lediga loopen kan sova länge.
- `reclaim_weak`: returnerar en `Weak<dyn ReclaimHook>` kopplad till det delade pooltillståndet. Höken lever i sidblocksområdets livslängd, så vid registrerings av återvinningshöken behöver ingen `Rc<BufPool>` hållas enbart för `Weak`-ens skull.

`PooledBuf` är ett lånat skrivbart block, destruktoring, frysning eller tokenfrigörelse lämnar alltid tillbaka blocket till sideblocksområdet.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: synlig längd, blockstorlek, klass och längdansättning.
- `as_slice` / `as_mut_slice` / `set_len`: synliga byte och `unsafe` längdansättning.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: oinitierade vyer över hela blocket samt adressen till första byten, oberoende av `len`-trunkering; anropare som bevarar headroom/tailroom kan även när `len` är noll direkt adressera vilken offset som helst utan att själva behöva cacha basadressen. `as_uninit_mut` är en `unsafe`-metod och anroparen måste se till att det synliga prefixet förblir initierat.
- `open_mut`: Expanderar den synliga längden till `offset + need` efter behov och returnerar en skrivbar slice, hoppar över onödig nollställning av redan helt initialiserade block; nollställer endast den avslutande oskrivna regionen efter behov om helblockssemantiken har brutits genom skriving via en ej initialiserad vy.
- `freeze`: fryser de synliga bytena till en `LocalBuf` och byter ut huvudet mot ett blockhuvud med anpassad frigöringscallback; huvudet hämtas från poolens cache och återlämnas samt cachas när den sista vyn förstörs, i stabilt läge allokeras inget varken vid frysning eller frigöring. Även om alla poolhandtag frigörs återlämnas blocket fortfarande till rätt sidblockområde, och nullvärden återlämnas direkt.
- Implementerar `IoBuf`, `IoBufMut` och `SetLen`; tokenen `PooledRaw` innehar hela blocket.

### Kombinatorer

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` och `WriteAtRentExt` implementeras automatiskt för alla motsvarande flöden, returnerar nativ `impl Future` utan boxning.

- `read_exact`: fyller ut `0..buf_cap()`; i första passet lämnas buffertet direkt till strömmen utan att kapsla i `Slice`, returnerar när det är fyllt, endast partiella läsningar eller `Interrupted` går in i uppföljningsloopen; noll kapacitet lyckas direkt, över `u32::MAX` avvisas före överlämning; om källan slutar i förtid rapporteras `UnexpectedEof`, om strömmen krymper buffertet rapporteras `InvalidData`.
- `write_all`: skriver ut hela det initialiserade prefixet; i första passet lämnas buffertet direkt, returneras när allt är skrivet på en gång; om mottagaren inte accepterar ett enda byte rapporteras `WriteZero`.
- `write_vec_all`: skriver ut hela vektorn enligt `total_len`; efter delvis skrivande gömmer en intern pekar de accepterade byten och nästa runda fortsätter från korrekt position. Returnerar `(resultat, accepterade byte, ursprungsvektorn)`; vid fel meddelas även den skrivna prefixen, så anroparen kan avgöra om hela stycket kan spelas upp.
- `write_pair_all`: skickar in två buffertsegment i ett och samma anrop via `IoPair`; om transportlagret inte har tagit emot några bytes och avvisar spridda/samlade skrivningar med `Unsupported`, faller den automatiskt tillbaka på två sekventiella `write_all`-anrop och returnerar de två buffertarna oförändrade.
- `read_exact_at`: med `&self` läser positionerat sekventiellt från `off`, offsetten flyttas fram med förloppet; offsettsummra som överskrider `u64` ger `BufError::OffsetOverflow`.
- `write_all_at`: utför en positionerad skrivning av hela det initierade prefixet med `&self`, och tillåter samtidiga skrivningar till disjunkta intervall på samma handtag.

Vid fel i respektive metod returneras bufferten tillsammans med felet.

### Hanterad kopiering

`copy_managed` och `copy_managed_pooled` skriver det hanterade läsarans utlånade fönstret till skrivänden, fönstret kopieras först till en buffert, `consume` retireras därefter, först sedan skickas skriften in; därmed låner skriven inte läserans ringbuffert.

- Båda delar samma loop: om stagingkapaciteten är otillräcklig för det aktuella fönsteret hämtas ny, annars återanvänds; fönsteret kopieras först råt in i staging och `set_len`-as, därefter `consume`-as det ut.
- `copy_managed`: första rundan allokerar en fast 64 KB head-lös `LocalBufMut`-staging.
- `copy_managed_pooled`: första rundan tar minsta rymmande block ur poolen efter fönstorlek, vid större fönster höjs max till `K64`, över alla klasser ger `InvalidInput`; buffertblocket kommer från poolen, vid fel eller avbrott återlämnas det direkt.
- Båda returnerar totalt antal accepterade byte av skrivänden, räknare som överskrider `u64` ger `InvalidData`.

Skillnaden ligger enbart i buffertkällan: förra bygger eget heapblock, senare återanvänder poolblock.

### Features och kompileringsportar

`std` är aktiverat som standard; när den är avstängd kompileras med `#![no_std]` + `alloc`, vilket gör att OS-fria mål som `aarch64-unknown-none` och `x86_64-unknown-none` fungerar.

- `default = ["std"]`: bevarar värdens beteende.
- `std`: lägger endast till konvertering till `std::io::Error` samt vidarebefordrar `hio_trait/std` och `thiserror/std`.
- Unix-beroendet av `libc` har sina default-features avstängda, vilket gör att `#![no_std]`-byggen med `--no-default-features` är tillgängliga.

Utan `std` kan `BufError` fortfarande konverteras till `hio_trait::IoError`; endast konverteringen till `std::io::Error` är portad. På barmaskinsmål går sidblocksallokering genom globala allokatorns `alloc_zeroed`, frigörning genom `dealloc`, och `discard_chunk` returnerar `false`.

### Fel

`BufError` har tre varianter: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` och `OffsetOverflow { off, delta }`. Med `std` aktivt konverteras till `io::Error` med enhetlig mappning till `InvalidInput`; under vilken kombination som helst kan den konverteras till `hio_trait::IoError`.

## Detaljerad prestandaevaluering

${ ./bench/detail.md }
