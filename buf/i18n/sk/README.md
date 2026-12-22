# hio_buf

Základná vrstva bufforov pre runtime hio – poskytuje zarovnané úložisko, kompaktné zobrazenia, neatomické lokálne vlastníctvo, stránkovo zarovnané pooly stránkových blokov a kombinátory čítania a zapisovania bez boxovania pre jednojadrový udalostný cyklus.

Dokončené volania čítania a zapisovania – kým jadro drží buffor, používateľský priestor nemôže ponechať exkluzívny ukazovateľ; po návrate sa buffor musí vrátiť v nezmenenom stave. `hio_buf` tieto obmedzenia spevňuje do typov: adresa zostáva stabilná počas celého životného cyklu, vlastníctvo sa odovzdáva ako celok a potom sa prebuduje, pri zlyhaní aj zrušení nedochádza k úniku alokácie.

## Testovanie výkonnosti

${ ./bench.md }

## Hlavné vlastnosti

- Prepis bez aliasov: token drží celé vlastníctvo bloku, počas použitia jadrom neexistujú visuté referencie.
- Stabilné adresy: vložené záťaže sa pred odovzdaním jadru presunú do zdieľaného bloku, odobratie tokenu ukazovateľ neplatí.
- Kompaktné pohľady: offsety sa ukladajú v `u32`, opakované krátenie nealokuje.
- Neatomárne počítanie: na jednom jadre sa počet vlastníkov udržiava bežnými celými číslami, šetria sa atomárne inštrukcie.
- Kompaktné mutovateľné vlastníctvo: `LocalBufMut` pomocou označovaného `Backing` stláča »holú alokáciu« a »zdieľanú hlavičku« do 32 bajtov; reklamacia z predného okraja už nevyžaduje samostatné pole pre základnú adresu.
- Mrazenie jednou alokáciou: `LocalBufMut::with_shared_cap` priamo alokuje hlavičku aj payload; následné `freeze` iba prenesie existujúcu hlavičku, čím sa vynechá druhá alokácia.
- Štatistika aktívnych blokov: `BufPool::total_live_block_cnt` sčíta počet použitých blokov naprieč piatimi veľkostnými triedami.
- Poolovaná technika bez prenosu: zmrazenie iba odovzdáva vlastníctvo; blok sa vráti pri uvoľnení posledného zobrazenia, hlavička sa v puli ukladá do vyrovnávacej pamäte a opätovne používa; pri stabilnom zmrazení sa nealokuje.
- Kompaktné identifikátory puli: `PooledBuf` a `ManagedBuf` majú pevne 24 bajtov; dĺžka, úroveň a označenie slotu sa komprimujú do jedného `u32`.
- Uvoľňovanie voľných: podľa aktívnej vysokovej hladiny sa rozhodne, či sa odmapuje alebo sa rezidentné stránky zahodia na mieste.
- Zjednotenie veľkosti stránky: `page_byte` číta základnú stránku procesu, `io_align` berie väčšiu hodnotu zo základnej stránky a `ALIGN_4K`, `page_round_up` / `page_round_down` slúžia na mapovanie stránkových blokov a rozsahy reklamacie; 16 KiB stránky Apple Silicon sa neberú za 4 KiB.
- Zlyhanie nestráca buffer: kombajn vracia chybu spolu s bufferom.
- Predvolané `no_std` + `alloc`: kompiluje sa aj bez cieľa operačného systému; `std` iba doplní konverzie chýb štandardnej knižnice.

## Ukladanie súborov

- `src/lib.rs`: export modulov, všetky verejné typy sa importujú z koreňa crate.
- `src/error.rs`: `BufError` a konverzia na `io::Error`.
- `src/sys.rs`: súkromné systémové volania a cachovaná veľkosť stránky, nápovedy pre veľké stránky, mapovanie a uvoľnenie stránkových blokov, zahodenie rezidentných stránok.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` a `AlignedBuf`.
- `src/slice.rs`: `Slice` a rozšírené črty krátenia pre obe strany čítania a zapisovania `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` a tokeny `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` a `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` a `ManagedBuf` pre opätovné použitie správnych prijímacích bufforov v sieťových backendoch; `new` pri konštrukcii rozbalí `buf_len` na veľkostnú triedu a ukladá do cache, `acquire` priamo požičia blok danej triedy, pri prekročení najvyššej triedy hlási nepodporovanie.
- `src/comb.rs`: štyri kombajn črty, ako aj `copy_managed` a `copy_managed_pooled`.
- `examples/buf_basic.rs`: kompletná spustiteľná ukážka.

## Použitie a rozhranie

```rust
//! Prehľad jadra `hio_buf`: zarovnané úložisko a kompaktné zobrazenia, neatomické lokálne vlastníctvo,
//! stránkovo zarovnaný pool stránkových blokov a požičiavací prúdový kombinátor,
//! celé poháňa jednoduchý jedn súborový spúšťač na fragmentovanom simulovanom prenose.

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

/// V aktuálnom vlákne doviedie `fut` do dokončenia.
///
/// Každý simulovaný prenos nižšie sa skončí bez čakania na prebudenie; stačí jeden zaneprázdnený cyklus.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Zdroj fragmentov: jednotlivé `read` odovzdajú najviac `frag` bajtov.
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
    // BEZPEČNOSŤ: Nasledujúce kopírovanie presne inicializuje `0..take` a `set_len` uvoľní rovnaký rozsah.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: od `pos` v payloade je čitateľných `take` bajtov,
    // cieľový buffor má `buf_cap()` zapisovateľných bajtov.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: vyššie kópie presne inicializovali prvé `take` bajty.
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

/// Cieľ fragmentov: jednotlivé `write` prijme najviac `frag` bajtov.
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
      // SAFETY: po rozdelení každý vlastný buffor zodpovedá platnej položke,
      // `take` stále leží v danom čitateľnom rozsahu.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` je jediný token v tomto volaní, ktorý sa neobnoví.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Správny zdroj: `fill_buf` požičia okno s najviac `frag` bajtmi.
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
  // Zarovnané úložisko a kompaktné zobrazenia. `slice_mut` otvorí zapisovateľné okno,
  // `read_exact` ho vyplní, `into_inner` vráti vlastníctvo, potom `slice`
  // prečíta inicializovanú prednú časť bez ďalšej alokácie.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Dva vlastné buffory sa zlúčia do jedného rozptýleno-zoskupeného vektora pre jedno volanie.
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

  // Lokálne vlastníctvo. Zamrznutá predná časť a zamrznutý chvost zdieľajú jednu alokáciu,
  // rezy nevytvárajú kópie; blok sa uvoľní, keď sa stane exkluzívnym vlastníkom.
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

  // Pool stránkových blokov. Vezme jeden blok najmenšej vhodnej triedy, fragmentovaným čítaním ho vyplní a zamrazí bez kópie;
  // zrušením zamrznutého zobrazenia sa blok vráti, voľné stránky stránkového poolu sa pri ďalšom strihaní odmapujú.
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

  // Požičiavací kombinátor. `read_exact` vyplní zdroj fragmentov, `write_all` vyprázdni cieľ fragmentov,
  // `copy_managed_pooled` nechá okno správneho čítača prejsť cez ten istý poolovaný blok.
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

Úplnú spustiteľnú ukážku nájdete v [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Rozhranie

### Zarovnané úložisko

Počiatočná adresa `AlignedBuf` je zarovnaná podľa `ALIGN_4K` (4096 bajtov), štruktúra zaberá 24 bajtov a slúži na priame čítanie a zapisovanie; exkluzívne vlastní celú alokáciu, dá sa presúvať medzi vláknami, ale nezdieľa zapisovateľné bajty.

- `try_with_cap` / `with_cap`: alokujú `cap` bajtov, viditeľná dĺžka je nulová; ak sa rozloženie nedá reprezentovať, prvý vráti `BufError::CapOverflow`, druhý okamžite spadne.
- `with_zeroed`: alokuje `cap` bajtov a inicializuje nulou, viditeľná dĺžka sa rovná kapacite.
- `from_slice`: alokuje a skopíruje `src`, viditeľná dĺžka sa rovná dĺžke rezu.
- `cap` / `len` / `is_empty`: kapacita, viditeľná dĺžka a test prázdnosti.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adresa prvého bajtu a viditeľná predpona.
- `clear` / `truncate` / `set_len`: skryjú všetky bajty, orežú obsah alebo upravia viditeľnú dĺžku; `set_len` je `unsafe` a volajúci musí zabezpečiť, aby nová dĺžka neprekročila kapacitu.

Prázdna hodnota používa visujúci ukazovateľ s adresou `ALIGN_4K`, rez nulovej dĺžky zostáva platný; `Deref`, `AsRef` aj `AsMut` ukazujú na viditeľnú predponu. Token `IoBuf` je adresa, kapacita a dĺžka, `IoBufMut` navyše odovzdá celú kapacitu jadru.

### Kompaktné pohľady

`Slice<B>` nad základným bufforom udržiava `start..end`; dva offsety sú stlačené do `u32`. `Slice<Vec<u8>>` má na 64-bitovom cieli presne 32 bajtov, na 32-bitovom 20 bajtov; opätovné rezenie nealokuje.

- `Slice::new` / `new_mut`: kontrolujú rozsah podľa inicializovanej predpony resp. zapisovateľnej kapacity; prekroenie hraníc vráti `BufError::SliceOutOfBound`, ak koncový offset nezmestí do `u32`, vráti `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: vrátia alebo požičajú vlastníka, posledné dva opustia pohľad.
- `start` / `end` / `range`: absolútne offsety pohľadu v podkladovom bufere.
- `flatten`: spojí dve vrstvy zobrazení na jednu; offsety sú relatívne voči najvonkajšiemu bufforu.
- `IoBufExt::try_slice` / `slice`: vytvoria pohľad pre každý len-na-čítanie buffer, `slice` pri prekročení hraníc spadne.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: vytvoria zapisovateľný pohľad pre každý zapisovateľný buffer.

`Slice` implementuje `IoBuf`, `IoBufMut` a `SetLen`: pri rozklade sa podkladová adresa posunie na viditeľný začiatok, token drží celú alokáciu, pri obnovení sa podľa tokenu prestreduje ten istý pohľad.

### Dvojsegmentový vektor

`IoPair<A, B>` je dvojica dvoch bufferov, polia sú verejné, jedným volaním sa odovzdajú obe segmenty.

- `new` / `into_inner`: zabalenie a vrátenie dvoch vlastníkov.
- `IoVecBuf`: `vec_len` je vždy 2, `total_len` je súčet dvoch inicializovaných dĺžok, `into_raw_vec` zapíše najviac dva položky.
- `IoVecBufMut`: `total_cap` je súčet dvoch kapacít, `into_raw_mut_vec` zapíše najviac dva zapisovateľné položky, `set_vec_len` najprv zaplní prvý segment a potom priradí druhý.

Po rozklade prvého bufferu najprv strážca drží token; ak druhý rozklad spadne, strážca obnoví prvý – nijaký únik ani dvojité uvoľnenie.

### Lokálny vlastník

`LocalBuf` aj `LocalBufMut` patria len na jedno jadro, referenčné počítanie je v `Cell<u32>`, typy nesplňajú ani `Send` ani `Sync`.

`LocalBuf` má tri spôsoby ukladania: záťaže nepresahujúce `INLINE_CAP` (23 bajtov) sa umiestnia do hodnoty; statické záťaže požičiavajú `&'static [u8]`; väčšie záťaže sa umiestnia do zdieľaných blokov. Zdieľané bloky majú dva typy hlavičiek: bežný blok umiestni 16-bajtový `RcShared` aj záťaž do toho istého pridelenia, odpojená hlavička `DetachedShared` sa prideli samostatne a odkazuje na surový blok presnej veľkosti. Iba `LocalBuf` implementuje `Clone`: inline záťaže sa kopírujú bajt po baje, statické záťaže sa zdieľajú, referenčné číslo zdieľaného bloku sa zvýši o jedna.

`LocalBuf` implementuje `Deref<Target = [u8]>` a `AsRef<[u8]>`, `LocalBufMut` navyše implementuje `DerefMut` a `AsMut<[u8]>`.

- `INLINE_CAP`: horná hranica inline záťaže, konštanta 23.
- `new` / `from_static`: prázdna hodnota nealokuje, statická záťaž sa nekopíruje.
- `copy_from_slice`: skopíruje záťaž do inline hodnoty alebo do bežného zdieľaného bloku.
- `from_vec`: záťaže nepresahujúce `INLINE_CAP` sa kopírujú inline; väčšie záťaže priamo prevzímajú heapovú alokáciu `Vec` bez kopírovania ani realokácie; prázdny vektor sa spracuje ako bežná kópia a uvoľní sa sám.
- `len` / `is_empty` / `as_slice`: viditeľné bajty.
- `slice`: vložená záťaž sa skopíruje do novej vloženej hodnoty; statický aj zdieľaný blok sa zdieľa bez kopírovania, u zdieľaného bloku sa najprv zvýši počet a potom sa posunie ukazovateľ.
- `split_to` / `split_off`: na zadanej pozícii rozdelia viditeľné bajty na dve časti, zdieľaný blok len zvýši referenciu a posunie ukazovateľ, vložená záťaž sa kopíruje na mieste.
- `try_into_mut`: úspešné iba vtedy, ak je záťaž bežný zdieľaný blok alebo blok s odpojenou hlavou a `ref_cnt == 1`; inline, statické, stále s iným vlastníkom a poolované bloky sa vrátia bez zmeny. Blok s odpojenou hlavou sa zároveň odpojí od hlavy a obnoví sa na bezhlavý zápisný buffer s pôvodnou základnou adresou a kapacitou. Pri úspechu `len > 0` – všetko od `ptr` po koniec bloku je zápisné, `len == 0` – prefix sa okamžite uvoľní.

`IoBuf::into_raw` v `LocalBuf` najprv presunie nenulovú vloženú záťaž do zdieľaného bloku, odobratie tokenu adresu odovzdávanú jadru neplatí; prázdna vložená vráti visujúcu adresu s nulovou dĺžkou. Token `LocalRaw` celkom drží pôvodnú hodnotu, `from_raw` ju priamo vráti.

`LocalBufMut` nemá inline cestu a neimplementuje `Clone`: `with_cap` pri `cap > 0` priamo alokuje presne `cap`-bajtový bezhlavý holý blok bez akejkoľvek hlavy, takže požiadavka 4 KiB presne zasiahne 4 KiB veľkostnú triedu alokátora; `cap == 0` sa spracuje rovnako ako `new` – nealokuje sa. Exkluzívny deštruktory priamo uvoľní holý blok.

- `new` / `with_cap` / `with_shared_cap`: vytvoria prázdnu hodnotu, pridelia surový blok presne `cap` bajtov, alebo jednorazovo pridelia zdieľanú hlavičku aj záťaž pre následné priame prevzatie pomocou `freeze`.
- `len` / `cap` / `is_empty` / `remaining_mut`: viditeľná dĺžka, kapacita, test prázdnosti a zostávajúci zapisovateľný priestor.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: čítanie a zapisovanie viditeľných bajtov a úprava dĺžky, `set_len` je `unsafe`.
- `clear`: skryje všetky bajty a ak je jediný vlastník, vráti voľný prefix na začiatku bloku do kapacity; blok s odpojenou hlavou sa zároveň odpojí od hlavy a obnoví sa do bezhlavého stavu.
- `reserve`: ak zvyšná kapacita stačí, nealokuje sa; ak je jediný vlastník a celý blok postačí, presunie prefix späť na začiatok bloku a uvoľní ho; inak alokuje nový holý blok s kapacitou ako maximum z `len + additional`, `GROW_MIN` (64) a dvojnásobku starej kapacity a skopíruje prefix.
- `put_slice` / `put_u8`: najprv zabezpečia priestor a potom doplnia.
- `split_to_frozen` / `freeze`: zamrazí prvých `at` bajtov alebo celý úsek do read-only `LocalBuf`, zdieľa ten istý blok s mutabilnou hodnotou a rozsahy sa neprekrývajú; bezhlavý blok pri prvom zdieľaní doplní odpojenú hlavu, `freeze` pre záťaže nepresahujúce `INLINE_CAP` prejde na inline kópiu a uvoľní holý blok.

`LocalMutRaw` je token odovzdávaný jadru; `into_raw` v `LocalBufMut` odovzdá jeho viditeľnú predponu, `into_raw_mut` odovzdá celú kapacitu.

### Veľkosť stránok a zarovnanie

`ALIGN_4K` (4096) je len minimálne zarovnanie pre priamy I/O, nie je to to isté ako základná stránka jadra: základná stránka Apple Silicon je 16 KiB, u niektorých arm64 Linux je 64 KiB. Dĺžka mapovania `PageArena`, rozsah reklamacie `discard_range` aj offsety `F_NOCACHE`/priameho písania v backendoch musia byť vypočítané podľa základnej stránky.

- `page_byte`: základná stránka bežiacieho procesu; na Unixe sa určí cez `sysconf(_SC_PAGESIZE)`; pri `feature = "std"` sa ukladá do cache raz cez `OnceLock`, v zostavení `no_std + alloc` sa pri každom dotaze opýta bez `OnceLock`; na Windows, Miri a bare-metal sa vykoná fallback na `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; priamy I/O aj transfer bez cache na úrovni deskriptora zdieľajú túto granularitu.
- `page_round_up` / `page_round_down`: zaokrúhli dĺžku nahor/nadol na celočíselné základné stránky; pri pretečení zaokrúhľovania nahor sa saturačne nastaví `usize::MAX`, pri požiadavke na alokáciu ju stále zamietne kontrola rozloženia.
- `PageArena`: `try_new` zaokrúhli kapacitu nahor na celočíselné základné stránky, `len` je vždy násobkom základnej stránky; `discard_range` sa sťahuje dovnútra len na celočíselné základné stránky – rozsahy prekračujúce stránky nepoškodia stále živé podstránkové údaje.

### Pool stránkového bloku

`SizeClass` je päť tried veľkosti bloku, `CLASS_CNT` je 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` je 1, 2, 4, 16 a 64 KB.
- `block_per_arena`: prvé tri triedy majú 64 blokov na stránkovú oblasť, `K16` má 32 blokov, `K64` má 16 blokov.
- `arena_byte_len`: veľkosť bloku krát počet blokov, vždy celočíselný násobok 4 KB.
- `for_size`: najmenšia trieda, ktorá danú veľkosť pojme; nula alebo viac ako 64 KB vráti `None`.

`PoolCfg` opisuje stratégiu uvoľňovania, `new` predvolene neponecháva stránkovú oblasť, uvoľnenie nastane až po dvoch po sebe idúcich voľných tepoch.

- `with_min_keep_arena` / `min_keep_arena`: minimálny počet stránkových oblastí ponechaných pri voľnosti každej triedy.
- `with_idle_tick_min` / `idle_tick_min`: po koľkých po sebe idúcich voľných tepoch je uvoľnenie povolené.

`BufPool` v jednojadri drží päť stránkových blokových zón, každá zóna je mapovaná priamo z jadra, stav blokov je stlačený do `u64` bitmapy: dostupné bity prvých 64 stránkových zón sú inline v kôšiku, ďalšie sa dajú do doplňujúcej bitmapy. Alokácia a vrátenie sú inline horúce cesty; pri vrátení sa dostupný bit napíše len ak stránková zóna prejde z plne obsadeného na má voľné bloky, v ostatných prípadoch sa bitmapa nedotkne. Stav kôšika je v `UnsafeCell`, každá operácia berí exkluzívnu požičávku len raz v tom istom volaní a okamžite ju ukončí – nespôsobí konflikt požičania ani neplatí za runtime kontrolu `RefCell`; `handle_cnt` je v prvom poli štruktúry, zdieľa prvú cache líniu s `Rc` počítadlom a horúcim poľom prvého kôšika, cesta vrátenia najprv prečíta a potom rozhodne, či sa má dotknúť voľného stavu.

- `new` / `with_cfg` / `cfg`: vytvorenie poolu a čítanie alebo nastavenie stratégie.
- `alloc` / `alloc_for`: požičanie bloku zadanej triedy resp. najmenšej triedy, ktorá danú veľkosť pojme; druhé pre nulu a prevelkú veľkosť vráti `None`.
- `trim_idle_rss`: prijme monotónny čas v nanosekundách a pomocou celočíselného exponenciálneho kĺzavého priemeru odhadne vysokú úroveň využitia; odpojí mapovanie oblastí nečinných stránkových blokov alebo priamo zahodí rezidentné stránky, pričom uvoľní aj uložené zmrazené hlavičky a vráti počet obnovených jednotiek.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: počet aktívnych blokov, mappovaných blokových oblastí a mappovaných bajtov – pre jeden stupeň alebo pre všetky.
- Klonovanie len zvýši počet úchytiek; keď sa uvoľní posledná úchytky, úplne voľné stránkové oblasti sa okamžite odmapujú, zaneprázdnené stránkové oblasti sa uvoľnia, keď sa vráti posledný blok.
- `PoolInner` implementuje `ReclaimHook`, `on_reclaim` v `BufPool` sa preposýla do `trim_idle_rss`; kritérium pre `has_reclaim` zodpovedá stabilnej marži v `trim_idle_rss`, bloky strán, ktoré sú zachované v stabilnom stave a majú už zahodené rezidentné stránky, sa nepovažujú za rekuperoateľné, neaktívny cyklus môže dlho spávať.
- `reclaim_weak`: vráti `Weak<dyn ReclaimHook>` viazaný na stav zdieľaného poolu. Hook prežíva s poolom stránkových blokov; pri registrácii reklamačného hooku nie je potrebné držať `Rc<BufPool>` len pre ten `Weak`.

`PooledBuf` je požičaný zapisovateľný blok, deštrukcia, zamrznutie alebo uvoľnenie tokenu vrátia blok do stránkovej oblasti.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: viditeľná dĺžka, veľkosť bloku, trieda a úprava dĺžky.
- `as_slice` / `as_mut_slice` / `set_len`: viditeľné bajty a `unsafe` úprava dĺžky.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: neinitializované zobrazenie celého bloku a adresa prvého bajtu, bez ohľadu na orezanie pomocou `len`; volajúci, ktorý zachováva headroom/tailroom, môže aj pri `len` rovnajúcom sa nule priamo adresovať ľubovoľný posun bez toho, aby si musel sám ukladať základnú adresu. `as_uninit_mut` je metóda `unsafe` a volajúci musí zabezpečiť, aby zostal viditeľný prefix inicializovaný.
- `open_mut`: Na požiadanie rozšíri viditeľnú dĺžku do `offset + need` a vráti zapíšteľný rez, pričom preskočí opakované nulovanie plne inicializovaných blokov; nulové doplnenie nezapisaného koncového úseku sa vykoná na požiadanie len vtedy, keď sémantika celých blokov bola predtým narušená zápisom cez neinitializovaný pohľad.
- `freeze`: zmrazí viditeľné bajty ako `LocalBuf` a nahradí hlavičku hlavičkou bloku s vlastnou spätnou voľbou uvoľnenia; hlavička sa vezme z vyrovnávacej pamäte puli, pri zničení posledného zobrazenia sa vráti a znovu uloží, takže pri stabilnom zmrazení ani uvoľnení sa nealokuje. Aj keď sa všetky identifikátory puli uvoľnia, blok sa stále vráti do správnej oblasti stránkových blokov; nulová hodnota sa vráti priamo.
- Implementuje `IoBuf`, `IoBufMut` a `SetLen`; token `PooledRaw` drží celý blok.

### Kombajn

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` aj `WriteAtRentExt` sa automaticky implementujú pre všetky príslušné prúdy, vráťajú natívne `impl Future` bez boxovania.

- `read_exact`: naplní `0..buf_cap()`; prvá prechodka odovzdá buffer prúdu priamo bez obalu v `Slice`, naplnený sa vráti, len pri čiastočnom čítaní alebo `Interrupted` sa prejdí do obnovkového slučky; kapacita nula sa vráti ako úspech, presahovanie `u32::MAX` sa odmietne pred odovzdaním; skoré ukončenie zdroja hlási `UnexpectedEof`, ak prúd zmenší buffer, hlási `InvalidData`.
- `write_all`: napíše celý inicializovaný prefix; prvá prechodka tiež priamo odovzdá buffer, ak sa napíše naraz, vráti sa; ak príjemca neprijme ani jeden bajt, hlási `WriteZero`.
- `write_vec_all`: zapíše celý vektor podľa `total_len`; po čiastočnom zápise vnútorný kurzor skryje prijaté bajty a ďalšie kolo pokračuje z správnej pozície; vráti `(výsledok, počet prijatých bajtov, pôvodný vektor)`, pri zlyhaní tiež poskytne zapísanú prednú časť, podľa ktorej volajúci rozhodne, či je možné celý segment prehrať znova.
- `write_pair_all`: cez `IoPair` odovzdá naraz dve buffere; ak prenosová vrstva nepreberie žiadne bajty a s chybou `Unsupported` odmietne rozptýlené-zberové zapisovanie, automaticky prejde na dve po sebe nasledujúce volania `write_all` a vráti obe buffery bez zmeny.
- `read_exact_at`: s `&self` vykonáva postupné umiestnené čítanie od `off`, offset sa s postupom posúva; sčítanie offsetov prekročiace `u64` hlási `BufError::OffsetOverflow`.
- `write_all_at`: pomocou `&self` zapíše celý inicializovaný prefix na zadané miesto, čím umožňuje súbežné písanie do navzájom sa nekrížiacich úsekov na tom istom úchytu.

Pri chybe ktoréhokoľvek metódy sa buffer vráti spolu s chybou.

### Spravované kopírovanie

`copy_managed` a `copy_managed_pooled` napíšu okno požičané spravovaným čítačom do zapisovacieho konca; okno sa najprv skopíruje do dočasného priestoru, potom sa `consume` vyradi, až potom sa odovzdá na zápis, takže zapisovanie nepožičiava cirkulárny buffer čítača.

- Oba zdieľajú ten istý cyklus: dočasné úložisko sa opätovne získa len ak jeho kapacita nestačí na aktuálne okno, inak sa opäť použije; okno sa najprv hrubokopíruje do dočasného úložiska a `set_len`, potom `consume` ho vyrazuje.
- `copy_managed`: prvé kolo priradí fixných 64 KB bezhlavičkový `LocalBufMut` dočasné úložisko.
- `copy_managed_pooled`: prvý koliesko z poolu vezme najmenší blok, ktorý okno pojme, pri zväčšovaní okna maximálne do `K64`, presahovanie všetkých tried hlási `InvalidInput`; dočasný blok pochádza z poolu, pri zlyhaní alebo zrušení sa odovzdá priamo.
- Obe vráťajú celkový počet bajtov prijatých zapisovacím koncom, prekročenie počítania `u64` hlási `InvalidData`.

Rozdiel je len v zdroji dočasného priestoru: prvý si vytvára vlastný kóskový blok, druhý opätovne používa pool block.

### Vlastnosti a kompilačné bránenie

Štandardne zapnuté `std`; po vypnutí sa kompiluje s `#![no_std]` + `alloc`, použiteľné na cieľoch bez operačného systému ako `aarch64-unknown-none`, `x86_64-unknown-none` a pod.

- `default = ["std"]`: zachováva správanie hostiteľa.
- `std`: pridáva iba konverziu na `std::io::Error` a transparentne prenáša `hio_trait/std` a `thiserror/std`.
- Závislosť `libc` na Unixe má vypnuté predvolané vlastnosti, takže zostavenie `#![no_std]` s `--no-default-features` je možné.

Bez `std` sa `BufError` stále dá konvertovať do `hio_trait::IoError`; len konverzia na `std::io::Error` je obránená. Alokácia stránkových blokov na bare-metal cieľoch prebieha cez `alloc_zeroed` globálneho alokátora, uvoľnenie cez `dealloc`, `discard_chunk` vráti `false`.

### Chyby

`BufError` má tri varianty: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` a `OffsetOverflow { off, delta }`. Pri zapnutom `std` sa konverzia na `io::Error` jednotne mapuje na `InvalidInput`; v ľubovoľnej kombinácii vlastností sa dá konvertovať do `hio_trait::IoError`.

## Podrobnosti vyhodnotenia výkonu

${ ./bench/detail.md }
