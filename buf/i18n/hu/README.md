# hio_buf

Az hio futtatórendszer puffer-alaprétege, amely az egy magos eseménykört illesztett tárolással, tömör nézetekkel, nem atomi helyi tulajdonosokkal, oldal-illesztett oldalkötet-pool-lal és dobozolásmentes olvasó-író komponensszal látja el.

A bejelelt olvasó-író hívásoknál, amíg a mag a pufert tartja, a felhasználói szint nem hagyhat exkluzív mutatókat; a visszatérés után a pufert eredeti állapotában vissza kell adni. Az `hio_buf` ezeket a kényszereket típusokban rögzíti: a cím az élettartam alatt stabil, a tulajdonjogot egyben átadják majd újraépítik, hiba vagy visszamozgatás esetén sem keletkezik szivárgó elhelyezés.

## Teljesítményértékelés

${ ./bench.md }

## Főbb jellemzők

- Az átadás nem hagy álelnevet: a token a teljes blokk tulajdonjogát tartja, a kernel használata során nincs lebegő hivatkozás.
- Stabil cím: a beágyazott terhelést mielőtt a kernelnek adnák, közös blokkba emelik, a token eltávolítása nem teszi érvénytelené a mutatót.
- Tömör nézet: az eltolásokat `u32`-ben tárolják, az ismételt felvágás nem új elválasztást igényel.
- Nem atomi számlálás: egyszálas környezetben szokásos egész számmal tartják nyilván a tulajdonosok számát, elkerülve az atomi utasításokat.
- Tömör változtatható tulajdonos: a `LocalBufMut` jelölt `Backing`-gel 32 bájton belül összenyomja a „csupasz elhelyezést" és a „megosztott fejet", így az előrehaladó visszaszerzéshez már nem kell külön báziscím-mező.
- Egyetlen elhelyezésű befagyasztás: a `LocalBufMut::with_shared_cap` közvetlenül elhelyezi a fejet és a terhet, majd a `freeze` csak a meglévő fejet adja át, elkerülve a második elhelyezést.
- Aktív kötetcik-szám: a `BufPool::total_live_block_cnt` az öt méretpolcs használatban lévő kötetcik-számát összesíti.
- Pufferpool zero-copy: a fagyasztás csak a tulajdonjogot adja át; a blokkot az utolsó nézet felszabadításakor adják vissza, a fejlécet a pufferpoolban gyorsítótárazva újrahasznosítják, stabil állapotban a fagyasztás nem foglal memóriát.
- Kompakt pufferpool-kezelők: a `PooledBuf` és a `ManagedBuf` mérete rögzített, 24 bájtnál; a hossz és a szint- illetve résszámjelölő egyetlen `u32`-be sűrítt.
- Üresállapotú visszaigénylés: az aktív magasvízszint alapján dönt, hogy feloldja-e a leképezést, vagy helyben eldobja az állandó lapokat.
- Oldalméret-egységesítés: a `page_byte` a folyamat alapollo-méretét olvassa ki, az `io_align` az alapollo és az `ALIGN_4K` nagyobbikát veszi, a `page_round_up` / `page_round_down` az oldalkötet-mappázásra és a visszaszerzési tartományra szolgál; az Apple Silicon 16 KiB-os oldala nem 4 KiB-ként kezeletti.
- Hiba esetén nem vesszük el a puffer-t: a kombinator a hibát és a puffer-t együtt adja vissza.
- Alapértelmezett `no_std` + `alloc`: operációs rendszert nélkülöző célokon is fordítható, a `std` csak a szabványos könyvtár hibaváltását szűcseli.

## Fájl-elrendezés

- `src/lib.rs`: modulok exportálása, minden nyilvános típust a crate gyökéréből importál.
- `src/error.rs`: `BufError` és a `io::Error`-be való konverzió.
- `src/sys.rs`: privát rendszerszolgáltatások és oldalméret-gyorsítótár, nagyoldal-jelzés, oldalkötet-mappázás és felszabadítás, tartós oldal eldobása.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` és `AlignedBuf`.
- `src/slice.rs`: `Slice`, valamint az olvasási és írásoldali felvágási bővítő jegyek: `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut`, valamint a `LocalRaw` és `LocalMutRaw` tokenek.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` és `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` és `ManagedBuf`, a hálózati háttérrendszer felügyelt fogadó pufferének újrahasznosításához; a `new` a konstrukció során a `buf_len`-t méretpolcsra bontja és gyorsítótárazza, az `acquire` közvetlenül ezt a polcsot használja a kötetcikhez, a legnagyobb polcs túllépésekor nem támogatottnak jelzi.
- `src/comb.rs`: négy kombinator jegy, valamint a `copy_managed` és a `copy_managed_pooled`.
- `examples/buf_basic.rs`: teljes futtatható demonstráció.

## Használat és interfész

```rust
//! Áttekintés az `hio_buf` magjáról: illesztett tárolás és tömör nézetek, nem atomi helyi tulajdonos,
//! oldal-illesztett oldalkötet-pool, valamint bérelt folyamkomponens,
//! mindezt egyetlen fájlra korlátozott egyszerű futtató hajtja darabos szimulált átvitelen.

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

/// A `fut`-ot az aktuális szálban befejezésig hajtja végre.
///
/// Az alábbi szimulált átvitelek egyik sem vár felébresztésre, egy pörgő ciklus elegendő.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Darabos forrás: egyetlen `read` legfeljebb `frag` bájtot ad le.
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
    // BIZTONSÁG: az alábbi másolás pontosan a `0..take` tartományt inicializálja, amelyet a `set_len` ugyanezen tartomány közzétesz.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: A teherben `pos`-tól `take` darab olvasható bájt van,
    // a célpuffer `buf_cap()` darab írható bájtot tart.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: A fenti másolás pontosan az első `take` bájtot inicializálta.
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

/// Darabos cél: egyetlen `write` legfeljebb `frag` bájtot fogad.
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
      // SAFETY: A felosztás után minden saját puffer egy érvényes elemhez tartozik,
      // `take` továbbra is ebbe az olvasható tartományba esik.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: a `raw` a jelenlegi hívás egyetlen nem visszatérített jele.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Felügyelt forrás: a `fill_buf` legfeljebb `frag` bájtnyi ablakot bérli ki.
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
  // Illesztett tárolás és tömör nézetek. A `slice_mut` írható ablakot nyit,
  // a `read_exact` feltölti, az `into_inner` visszahelyezi a tulajdonost, majd a `slice`
  // a inicializált elöttagot olvassa, további elhelyezés nélkül.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Két saját puffer egyetlen szórt-gyűjtött vektora, egyetlen hívás számára.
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

  // Helyi tulajdonos. A befagyott elöttag és a befagyott farok ugyanarra az elhelyezésre támaszkodik,
  // a szeletelés nem kopírozi, a kötetciket egyetlen tulajdonosként visszaszedi.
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

  // Oldalkötet-pool. A legalacsonyabb megfelelő polcsot veszi, darabos olvasással feltölti és másolás nélkül befagyasztja;
  // a befagyott nézet szétbontásakor a kötetcik visszatér, az üres oldalkötettartományt a következő metszés mappátoldja.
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

  // Bérelt komponens. A `read_exact` a darabos forrást feltölti, a `write_all` a darabos célt leüríti,
  // a `copy_managed_pooled` a felügyelt olvasó ablakát ugyanarra a pool-kötetcikre tereli.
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

A teljes, futtatható bemutató itt található: [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Interfész

### Rendezett tárhely

Az `AlignedBuf` kezdőcíme `ALIGN_4K` (4096 bájt) szerint rendezett, a szerkezet 24 bájtot foglal el, közvetlen olvasásra-írásra alkalmas; kizárólagosan birtokolja a teljes elválasztást, szálak között mozog, de nem osztja meg az írható bájtokat.

- `try_with_cap` / `with_cap`: `cap` bájtot válik le, a látható hossz nulla; ha a elrendezés nem fejezhető ki, az előbbi `BufError::CapOverflow`-t ad vissza, az utóbbi pedig panikol.
- `with_zeroed`: `cap` bájtot válik le és nullázva inicializál, a látható hossz a kapacitásnak felel meg.
- `from_slice`: elválaszt és lemásolja az `src`-t, a látható hossz a vágat hosszának felel meg.
- `cap` / `len` / `is_empty`: kapacitás, látható hossz és ürességellenőrzés.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: első bájtcím és látható prefixus.
- `clear` / `truncate` / `set_len`: az összes bájtot elrejti, levágja vagy módosítja a látható hosszúságot; a `set_len` `unsafe`, a hívónak garantálnia kell, hogy az új hossz ne haladja meg a kapacitást.

Az ürtérték egy `ALIGN_4K` címmel rendelkező lebegő mutató, a null hosszú vágat érvényes marad; a `Deref`, `AsRef` és `AsMut` mind a látható prefixusra mutat. Az `IoBuf` token cím, kapacitás és hossz; az `IoBufMut` emellett a teljes kapacitást is a kernelnek adja.

### Tömör nézet

A `Slice<B>` az alfejezet pufferen `start..end`-et tárol, a két eltolás `u32`-be préselődik; a `Slice<Vec<u8>>` 64 bites célon pontosan 32 bájt, 32 bites célon 20 bájt, újrafeldarabolás elhelyezés nélkül.

- `Slice::new` / `new_mut`: az inicializált prefixus illetve az írható kapacitás szerint ellenőrzi a tartományt; határ túllépésnél `BufError::SliceOutOfBound`-t ad vissza, ha a vég-eltolás nem fér bele `u32`-be, akkor `CapOverflow`-t.
- `into_inner` / `as_inner` / `as_inner_mut`: a tulajdonos visszaszerzése vagy kölcsönzése; az utolsó kettő kilép a nézetből.
- `start` / `end` / `range`: a nézet abszolút eltolásai az alapbufferen belül.
- a `flatten`: a két szintű nézetet eggyé fűzi, az eltolás a legkülső pufferhez viszonyít.
- `IoBufExt::try_slice` / `slice`: minden csak-olvasás pufferből nézetet vág, a `slice` határ túllépésnél panikol.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: minden írható pufferből írható nézetet vág.

A `Slice` implementálja az `IoBuf`, `IoBufMut` és `SetLen` jegyet: szétbontáskor az alapszintű címet a látható kezdőpontra tolja, a token a teljes elválasztást tartja, helyreállításkor a token alapján ugyanazt a nézetet építi újra.

### Két szakaszú vektor

Az `IoPair<A, B>` két puffer párosa, a mezők nyilvánosak, egyetlen hívással mindkét szakasz benyújtható.

- `new` / `into_inner`: a két tulajdonos becsomagolása és visszaszerzése.
- `IoVecBuf`: a `vec_len` mindig 2, a `total_len` a két inicializált hossz összege, az `into_raw_vec` legfeljebb két táblázati bejegyzést ír.
- `IoVecBufMut`: a `total_cap` a két kapacitás összege, az `into_raw_mut_vec` legfeljebb két írható táblázati bejegyzést ír, a `set_vec_len` először az első szakaszt tölti meg, aztán a másodikat.

Az első puffer szétbontása után egy őrjárat tartja a tokent; ha a második szétbontás panikol, az őrjárat visszaállítja az elsőt, így sem szivárgás, sem kettős felszabadítás nem történik.

### Helyi tulajdonos

A `LocalBuf` és a `LocalBufMut` egyetlen maghoz tartozik, a referencia-számlálás `Cell<u32>`-ben van, a típus mind `Send`, mind `Sync` jegy nélkül rendelkezik.

A `LocalBuf` három tárolási móddal rendelkezik: az `INLINE_CAP` (23 bájt) határát nem haladó adat az értékben tárolódik; a statikus adatot `&'static [u8]`-ból kölcsönzik; a nagyobb adatot közös blokkba helyezi. A közös blokknak két fejléctípusa van: a szokványos blokkban a 16 bájtos `RcShared` és az adat ugyanabba a memóriafoglalásba kerül, az elválasztott `DetachedShared` fejlécet külön foglalják, egy pontosan méretezett nyers blokkra mutatva. Kizárólag a `LocalBuf` implementálja a `Clone`-t: az inline adatot bájtonta másolják, a statikus adatot megosztják, a közös blokk referenciaszámát pedig eggyel növelik.

A `LocalBuf` implementálja a `Deref<Target = [u8]>`-t és az `AsRef<[u8]>`-t, a `LocalBufMut` emellett a `DerefMut`-ot és az `AsMut<[u8]>`-t is.

- `INLINE_CAP`: az inline adat maximális mérete, 23-as konstans.
- `new` / `from_static`: ürtérték esetén nincs elválasztás, statikus terhelés nem másolódik.
- `copy_from_slice`: a payload-ot beágyazott változóba vagy rendes közös blokkba másolja.
- `from_vec`: a `INLINE_CAP` alatt maradó payload beágyazva másolódik; a nagyobb payload közvetlenül átvesszi a `Vec` heap-foglalását, nem másol és nem foglal újra; az üres vektor rendes másolásként kezelődik és önállóan felszabadul.
- `len` / `is_empty` / `as_slice`: a látható bájtok.
- `slice`: beágyazott terhelés új beágyazott értékként másolódik; statikus és megosztott blokk nulla-másolású megosztás, a megosztott blokknál először a számláló nő egyel, aztán a mutató tolódik előre.
- `split_to` / `split_off`: a megadott pozíciónál a látható bájtok kettére bontása; a megosztott blokknál csak a referencia nő és a mutató mozog, a beágyazott terhelés helyben másolódik.
- `try_into_mut`: csak akkor sikerül, ha a payload rendes közös blokk vagy leválasztott fejléces blokk, és `ref_cnt == 1`; beágyazott, statikus, más tulajdonost is tartalmazó, valamint pool-ból származó blokkok változatlanul visszaadják. A leválasztott fejléces blokk egyben leválasztja a fejlécet, és az eredeti alapcím és kapacitás alapján visszaállítható a fejléctelen írható pufferré. Sikeres esetben `len > 0` esetén a `ptr`-tól a blokk végéig minden írható, `len == 0` esetén a prefixum közvetlenül visszatermelhető.

A `LocalBuf` `IoBuf::into_raw` metódusa a nem-üres beágyazott terhelést először megosztott blokkba emeli, a token eltávolítása nem teszi érvénytelené a kernelnek adott címet; üres beágyazott terhelés esetén nulla hosszú lebegő címet ad vissza. A `LocalRaw` token az eredeti értéket teljes egészében tartja, a `from_raw` közvetlenül visszaveszi.

A `LocalBufMut`-nak nincs beágyazott útja, és nem implementálja a `Clone`-t: a `with_cap` a `cap > 0` esetén közvetlenül pontosan `cap` bájt méretű, fejléctelen nyers blokkot foglal, nem ad hozzá fejlécet, így a 4 KiB kérés pontosan az allocator 4 KiB méretosztályába esik; `cap == 0` esetén a `new`-hez hasonlóan nem foglal. A kizárólagos destructor közvetlenül felszabadítja a nyers blokkot.

- `new` / `with_cap` / `with_shared_cap`: üres érték létrehozása, pontosan `cap` bájt méretű nyers blokk foglalása, vagy a közös fejléc és az adat egyidejű, egyetlen foglalása, amelyet a későbbi `freeze` közvetlenül átvéve használhat.
- `len` / `cap` / `is_empty` / `remaining_mut`: látható hossz, kapacitás, ürességellenőrzés és maradék írható.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: a látható bájtok olvasása-írása és hosszbeállítás, a `set_len` `unsafe`.
- `clear`: elrejti az összes bájtot, és ha egyedüli tulajdonos, a blokk elején felszabadult prefixumot visszatermeli a kapacitásba; a leválasztott fejléces blokk egyben leválasztja a fejlécet, visszaáll a fejléctelen állapotba.
- `reserve`: ha a megmaradt kapacitás elegendő, nem foglal; ha egyedüli tulajdonos és a teljes blokk elég, a prefixumot visszaköltözteti a blokk elejére és visszatermeli; egyébként új nyers blokkot foglal, a kapacitás a `len + additional`, a `GROW_MIN` (64) és a régi kapacitás kétszerese közül a legnagyobbik, majd másolja a prefixumot.
- `put_slice` / `put_u8`: először biztosítja a helyet, aztán hozzáfügg.
- `split_to_frozen` / `freeze`: az első `at` bájtot vagy a teljes szakaszt csak olvasható `LocalBuf`-fá fagyasztja, a módosítható értékkel közös blokkon, nem-átfedő tartományban; a fejléctelen blokk első megosztásakor leválasztott fejlécet kap, a `freeze` a `INLINE_CAP` alatti payload-ot beágyazott másolattá alakítja és felszabadítja a nyers blokkot.

A `LocalMutRaw` a kernelnek átadott token; a `LocalBufMut` `into_raw` a látható prefixust adja, az `into_raw_mut` pedig a teljes kapacitást.

### Oldalméret és illesztés

Az `ALIGN_4K` (4096) csak a közvetlen I/O minimális illesztése, nem egyenlő a mag alapollojával: az Apple Silicon alapolloja 16 KiB, egyes arm64 Linuxoké 64 KiB. A `PageArena` mappahossza, a `discard_range` visszaszerzési tartománya, valamint a háttérrendszer `F_NOCACHE`/közvetlen írási eltolásai mind az alapollo alapján számolhatók.

- a `page_byte`: a folyamat aktuális alapolloja, Unixon a `sysconf(_SC_PAGESIZE)` határozza meg; `feature = "std"` esetén `OnceLock`-kal egyszer gyorsítótáraz, `no_std + alloc` builden minden lekérdezésnél újraszámol, `OnceLock` nélkül; Windows, Miri és csupasz hardver esetén `ALIGN_4K`-ra esik vissza.
- az `io_align`: `ALIGN_4K.max(page_byte())`, a közvetlen I/O és a leírószintű cache-mentes átvitel is ezt a szemcsézettséget használja.
- a `page_round_up` / `page_round_down`: a hosszt felfelé/lefelé egész alpolloig kerekíti; felfelé kerekítéskor túllépéskor `usize::MAX`-ra telít, elhelyezés szükségletét a rendezési ellenőrzés továbbra is elutasítja.
- a `PageArena`: a `try_new` a kapacitást felfelé egész alpolloig kerekíti, a `len` mindig az alapollo egész szorzosa; a `discard_range` csak befelé egész alpolloig húzódik be, az oldalon átívelő tartomány nem sérti meg a megmaradó altartalmat.

### Lapblokk-pusztító

A `SizeClass` öt blokkméret-szintet jelent, `CLASS_CNT` értéke 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: a `block_size` értékei rendre 1, 2, 4, 16 és 64 KB.
- `block_per_arena`: az első három szinten lapblokk-területenként 64 blokk, `K16`-nál 32, `K64`-nél 16 blokk.
- `arena_byte_len`: a blokkméret szorozva a blokkok számával, mindig 4 KB egész többszöröse.
- `for_size`: a méret elhelyezésére alkalmas legalacsonyabb szint; nulla vagy 64 KB felett `None`-t ad vissza.

A `PoolCfg` a visszavétel stratégiáját írja le; a `new` alapértelmezetten nem tart meg lapblokk-területeket, csak két egymást követő üres ütem után szabadít fel.

- `with_min_keep_arena` / `min_keep_arena`: szintenként legalább ennyi lapblokk-terület marad üres állapotban is.
- `with_idle_tick_min` / `idle_tick_min`: hány egymást követő üres ütem után engedélyezett a visszavétel.

A `BufPool` magonként öt szintű lapblokk-területet kezel, minden lapblokk-terület közvetlenül a mag memóriájából leképezve; a blokk-állapotok `u64`-es bitkönyvbe tömörítve: az első 64 lapblokk-terület elérhető bitjei a vödörön belül beágyazottak, a továbbiak kiegészítő bitkönyvbe kerülnek. A foglalás és visszaadás beágyazott forróút; visszaadásnál csak akkor ír a bitkönyvbe, ha egy lapblokk-terület teltségről elérhető blokkos állapotba kerül, egyébként nem érinti. A vödör-állapot `UnsafeCell`-ben tárolódik, minden művelet ugyanazon hívás keretében egyetlen kizárólagos kölcsönzést vesz, azonnal befejezve, így nincs kölcsönzési ütközés, és `RefCell` futásidőbeli ellenőrzés sincs; a `handle_cnt` a szerkezet első mezője, az `Rc`-számlálóval és az első vödör forró mezőivel megosztja az első gyorsítótároló-sort, a visszaadási út előbb ezt olvassa, majd dönt el, hogy érinti-e a szabad állapotot.

- `new` / `with_cfg` / `cfg`: pusztító létrehozása, illetve a stratégia beolvasása vagy beállítása.
- `alloc` / `alloc_for`: meghatározott szintű vagy a mérethez minimálisan elegendő blokk kölcsönzése; az utóbbi nullára és túl nagy méretekre `None`-t ad vissza.
- `trim_idle_rss`: monoton növekvő nanoszekundumos méréseket fogad, egész számú exponenciális súlyozású mozgóátlaggal becsüli meg a magasvízállást, feloldja az inaktív oldalblokktartományok leképezését vagy helyben eldobja a tartósan betöltött oldalakat, egyben felszabadítja a gyorsítótárazott fagyasztott fejléceket, és a visszanyert darabszámot adja vissza.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: egyetlen vagy összes aktív blokk, mappolt oldalblokk-tartomány és mappolt bájt száma.
- A klónozás csak a fogantyú-számlálót növeli; az utolsó fogantyú felszabadításakor a teljesen üres lapblokk-területek azonnal leképezés-feloldást szenvednek, a foglaltak pedig az utolsó blokk visszatérítésekor szabadítják fel magukat.
- A `PoolInner` megvalósítja a `ReclaimHook`-ot, a `BufPool` `on_reclaim` módszere továbbítja a hívást a `trim_idle_rss`-szel; a `has_reclaim` értékelési kritériuma megegyezik a `trim_idle_rss` stacionárius tartalékértékével – a stacionárius állapotban fenntartott, illetve már eldobott állandó lapokat tartalmazó lapblokkterületek nem számítanak visszanyerhetőnek, így az üresjárat-ciklus hosszan szunnyadhat.
- a `reclaim_weak`: a megosztott pool-állapothoz köthető `Weak<dyn ReclaimHook>`-ot ad vissza. A hook az oldalkötettartománnyal együtt él, a meghajtó hook regisztrációja során nem kell külön `Rc<BufPool>`-t fenntartani, amely csak a `Weak`-ért létezik.

A `PooledBuf` egy kölcsönzött, írható blokk; a selejtezés, befagyasztás vagy a token felszabadítása mind visszatéríti a blokkot a lapblokk-területre.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: látható hossz, blokkméret, szint és hosszbeállítás.
- `as_slice` / `as_mut_slice` / `set_len`: látható bájtok és `unsafe` hosszbeállítás.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: a teljes blokk inicializálatlan nézete és az első bájt címe, amelyet a `len` levágása nem érint; a headroom/tailroom megőrzését vállaló hívók a `len` nulla értékekor is közvetlenül címezhetik tetszőleges eltolást, anélkül, hogy saját maguknak gyorsítótárazniuk kellene az alapkört. Az `as_uninit_mut` `unsafe` módszer, a hívónak biztosítania kell, hogy a látható előtag inicializálva maradjon.
- `open_mut`: szükség esetén kiterjeszti a látható hosszt `offset + need`-re, és visszaad egy írható szeletet; kihagyja a már teljesen inicializált blokkoknál a felesleges nullázást; csak akkor egészíti ki nullákkal a nem írt végzónát igény szerint, ha a nem inicializált nézeten keresztül történt írás megrongálta a teljes blokk szémantikáját.
- `freeze`: a látható bájtokat `LocalBuf`-ként fagyasztja be, a fejlécet egyéni felszabadítási visszahívással ellátott blokkfejlécre cseréli; a fejlécet a pufferpool gyorsítótárából veszi ki, az utolsó nézet destrukciója során visszaadja és újra gyorsítótárazza. Stabil állapotban sem a fagyasztás, sem a felszabadítás nem foglal memóriát. Még ha a pufferpool összes kezelője is felszabadul, a blokk továbbra is a megfelelő oldalblokktartományba kerül vissza; az üres értéket közvetlenül visszaadják.
- Implementálja az `IoBuf`, `IoBufMut` és `SetLen` jegyet; a `PooledRaw` token a teljes blokkot tartja.

### Kombinatorok

A `ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` és `WriteAtRentExt` minden megfelelő streamre automatikusan implementálva van, natív `impl Future`-t ad vissza, dobozolás nélkül.

- `read_exact`: a `0..buf_cap()` tartományt tölti meg; az első körben közvetlenül a puffert adja át a streamnek, `Slice`-burkolat nélkül, teljesítéskor azonnal visszatér, csak részleges olvasás vagy `Interrupted` esetén lép tovább a folytatási ciklusba; nulla kapacitás esetén közvetlenül siker, `u32::MAX` túllépés esetén az átadás előtt elutasítás; forrás korai befejezése esetén `UnexpectedEof`, ha a stream csökkent a puffert, `InvalidData`.
- `write_all`: a teljes inicializált prefixumot írja ki; az első körben szintén közvetlenül a puffer adása, egyszerben felírva visszatér; ha a fogadó egyetlen bájtot sem fogad el, `WriteZero`-t jelzi.
- a `write_vec_all`: a `total_len` szerint a teljes vektort kiírja, részleges írás után a belső kurzor az elfogadott bájtokat rejt, a következő fordulat a helyes pozícióból folytatja; `(eredmény, elfogadott bájt, eredeti vektor)`-t ad vissza, hiba esetén szintén megadja az írt elöttagot, a hívó ebből dönti el, hogy egész szegmensre újrajátszhat.
- `write_pair_all`: az `IoPair` segítségével egyetlen műveletben ad be két pufferterületet; ha a transzportréteg egyetlen bájtot sem fogadott el, és `Unsupported` hibával elutasítja a scatter-gather írást, automatikusan visszalép két soros `write_all` hívásra, és eredeti állapotában visszaadja a két pufferterületet.
- `read_exact_at`: `&self` alapján az `off`-tól kezdve folyamatos pozícionált olvasás, az eltolás haladással előre tolódik; ha az eltolások összege meghaladja a `u64`-et, `BufError::OffsetOverflow`-t jelenti.
- `write_all_at`: a `&self` használatával pozíciósan írja be az egész inicializált előtagot, lehetővé téve a nem metszeti szegmenseken párhuzamos írást az ugyanazon kezelőn.

Minden metódus hiba esetén a pufferrel együtt adja vissza a hibát.

### Kezelés alá vett másolás

A `copy_managed` és a `copy_managed_pooled` a kezelt olvasó minden alkalommal kölcsönzött ablakát az író felé írja; az ablak először egy ideiglenes pufferbe másolódik, majd `consume`-mal nyugdíjazva, utána adódik át az írásnak, így az írás nem használja az olvasó gyűrűs pufferét.

- Mindkettő ugyanazt a ciklust használja: csak ha a buffer kapacitása nem elég az aktuális ablakhoz, szerez újit, egyébként újrahasznosítja; az ablakot először nyers másolással átkopírozza a bufferbe és `set_len`-t hív, majd `consume`-nal nyugdíjaz.
- a `copy_managed`: az első fordulatban rögzített 64 KB-es, fej nélküli `LocalBufMut` buffert rendel.
- `copy_managed_pooled`: az első körben az ablakméret szerint a pusztítóból a mérethez minimálisan elegendő blokk válik le, ha az ablak nő, legfeljebb `K64`-ig emelkedik, minden szint túllépésekor `InvalidInput`-ot ad; az ideiglenes blokk a pusztítóból származik, hiba vagy lefoglalás esetén közvetlenül visszaadja.
- Mindkettő az író által fogadott összes bájtszámot adja vissza; ha a számlálás meghaladja a `u64`-et, `InvalidData`-t jelenti.

A kettő közötti különbség csak az ideiglenes puffer forrásában: az előbbi saját heap-blokkot épít, az utóbbi pusztító-blokkot használ újra.

### Kapcsolók és fordítási kapuk

Alapértelmezett `std`; kikapcsolva `#![no_std]` + `alloc`-lal fordul, `aarch64-unknown-none`, `x86_64-unknown-none` és hasonló operációs rendszer nélküli célokon is használható.

- `default = ["std"]`: a hostviselkedés változatlan marad.
- `std`: kizárólag a `std::io::Error` konverzióját adja hozzá, valamint áttetszően továbbítja a `hio_trait/std` és a `thiserror/std` funkciókat.
- A Unix `libc` függőség alapértelmezett kapcsolói kikapcsolva, így a `--no-default-features` `#![no_std]` build is működik.

`std` nélkül a `BufError` továbbra is `hio_trait::IoError`-ra alakítható, csak a `std::io::Error`-ra való átalakítás kapuzott. Csupasz hardver célon az oldalkötet-elhelyezés a globális elosztó `alloc_zeroed`-jén megy, felszabadítás a `dealloc`-on, a `discard_chunk` `false`-t ad vissza.

### Hibák

A `BufError` három variánsa: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` és `OffsetOverflow { off, delta }`. `std` kapcsolása esetén az `io::Error`-ra való átalakítás egyetletesen `InvalidInput`-ra képezi; bármilyen kapcsoló kombinációban `hio_trait::IoError`-ra is alakítható.

## Teljesítmény-értékelés részletei

${ ./bench/detail.md }
