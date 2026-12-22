# hio_buf

Základní vrstva bufferů v runtime hio, poskytující zarovnané úložiště, kompaktní pohledy, neatomické lokální vlastnictví, stránkově zarovnaný pool stránkových bloků a kompozitory pro čtení/zápis bez balení.

Dokončovací čtení/zápis: po dobu, co jádro drží buffer, uživatelský režim nesmí ponechat exkluzivní ukazatel; po návratu se buffer vrátí v původním stavu. `hio_buf` zakotví tyto omezení do typů: adresa je stabilní v průběhu životního cyklu, vlastnictví se předává jako celek a poté obnoví, selhání ani zrušení neuvolní alokaci.

## Hodnocení výkonu

${ ./bench.md }

## Klíčové vlastnosti

- Předání bez aliasů: token drží celý blok vlastnictví, během používání jádrem neexistují visící odkazy.
- Stabilita adresy: vkladová data se před předáním jádru povýší do sdíleného bloku; přesun tokenu nezneplatní ukazatele.
- Kompaktní pohledy: posuny se ukládají jako `u32`, opakování rozkrájení nealokuje.
- Neatomární počítání: v rámci jednoho jádra se počet vlastníků udržuje obyčejnými celými čísly, bez atomárních instrukcí.
- Kompaktní mutabilní vlastnictví: `LocalBufMut` pomocí označeného `Backing` stlačuje „syrové alokování" i „sdílenou hlavičku" do 32 bajtů; recyklace na čele již nevyžaduje samostatné pole základní adresy.
- Zmrazení jedním alokováním: `LocalBufMut::with_shared_cap` přímo alokuje hlavičku i payload; následné `freeze` jen předá existující hlavičku a ušetří druhé alokování.
- Statistika aktivních bloků: `BufPool::total_live_block_cnt` shrnuje počet v provozu z pěti velikostních tříd.
- Nulový přenos při sdílení: zmrazením se pouze předává vlastnictví; blok se uvolní při zničení posledního zobrazení, hlavička se ukládá do vyrovnávací paměti poolu a znovu používá; za stabilního provozu při zmrazení nedochází k alokaci.
- Kompaktní sdílené rukojeti: `PooledBuf` a `ManagedBuf` mají pevnou velikost 24 bajtů; délka, úroveň a označení slotu jsou zabaleny do jednoho `u32`.
- Rekvizice volného místa: podle aktivní maximální úrovně se rozhoduje, zda se volné arény stránkových bloků odmapují, nebo se rezidentní stránky zahodí na místě.
- Unifikovaná velikost stránky: `page_byte` čte základní stránku procesu, `io_align` bere větší z základní stránky a `ALIGN_4K`, `page_round_up` / `page_round_down` slouží pro mapování stránkových bloků a rozsahy recyklace; stránky 16 KiB na Apple Silicon se nepovažují za 4 KiB.
- Selhání neztrácí buffer: kombinátory vrací chybu i buffer společně.
- Výchozí `no_std` + `alloc`: kompiluje se i pro cíle bez operačního systému; `std` přidává pouze převody chyb standardní knihovny.

## Rozvržení souborů

- `src/lib.rs`: exporty modulů, všechny veřejné typy se importují ze kořene kratu.
- `src/error.rs`: `BufError` a přeměna na `io::Error`.
- `src/sys.rs`: privátní systémová volání a cache velikosti stránky, nápovědy pro velké stránky, mapování a uvolňování stránkových bloků, zahazování trvale residentních stránek.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` a `AlignedBuf`.
- `src/slice.rs`: `Slice` a rozšířovací znaky pro rozkrájení na čtecí i zapisovací straně `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` a toky `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` a `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` a `ManagedBuf` pro opakované použití spravovaných přijímacích bufferů v sítových backendech; `new` při konstrukci rozloží `buf_len` na velikostní třídu a uloží do cache, `acquire` rovnou vypůjčí blok dané úrovně, při překročení maximální úrovně oznámí nepodporu.
- `src/comb.rs`: čtyři znaky kombinátorů, a `copy_managed` i `copy_managed_pooled`.
- `examples/buf_basic.rs`: kompletní spustitelná ukázka.

## Použití a rozhraní

```rust
//! Průchod jádrem `hio_buf`: zarovnané úložiště a kompaktní pohledy, neatomické lokální vlastnictví,
//! stránkově zarovnaný pool stránkových bloků a půjčovný tokový kompozitor,
//! vše řídí jednoduchý jednósouborový spouštěč na fragmentovaném simulovaném přenosu.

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

/// V aktuálním vlákném dovést `fut` do dokončení.
///
/// Každý simulovaný přenos níže skončí bez čekání na probudování; stačí jedna živá smyčka.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Zdroj fragmentů: jediné `read` předá maximálně `frag` bajtů.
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
    // BEZPEČNOST: Následující kopírování přesně inicializuje `0..take` a `set_len` následně zveřejní stejný rozsah.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: od `pos` v payloadu je čitelných `take` bajtů,
    // cílový buffer drží `buf_cap()` zápisných bajtů.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: kopie výše inicializovala přesně prvních `take` bajtů.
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

/// Cíl fragmentů: jediné `write` přijme maximálně `frag` bajtů.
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
      // SAFETY: po rozdělení každý vlastní buffer odpovídá platnému záznamu,
      // `take` stále spadá do daného čitelného rozsahu.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` je jediný token, který se v tomto volání nevrátil.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Spravovaný zdroj: `fill_buf` vypůjčí okno o rozsahu maximálně `frag` bajtů.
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
  // Zarovnané úložiště a kompaktní pohledy. `slice_mut` otevře zápisné okno,
  // `read_exact` ho vyplní, `into_inner` vrátí vlastnictví, následně `slice`
  // přečte inicializovanou předložku bez dalšího alokování.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Dva vlastní buffery se sloučí do jednoho rozptyloshromádného vektoru pro jedno volání.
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

  // Lokální vlastnictví. Zamržená předložka a zamržená koncovka sdílí stejné alokování,
  // sekce neprovádí kopii; blok se zbere, jakmile se stane jediným vlastníkem.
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

  // Pool stránkových bloků. Vezme jeden blok z minimální vhodné úrovně, vyplní fragmentovým čtením a zamrazí bez kopírování;
  // při destrukci zamrazeného pohledu se blok vrátí, volná oblast stránkových bloků se odmapuje při dalším řezání.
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

  // Půjčovný kompozitor. `read_exact` vyplní zdroj fragmentů, `write_all` vyprázdní cíl fragmentů,
  // `copy_managed_pooled` vede okno spravovaného čteče skrze stejný poolovaný blok.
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

Úplný funkční příklad najdete v [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Rozhraní

### Zarovnané úložiště

Začáteční adresa `AlignedBuf` je zarovnána na `ALIGN_4K` (4096 bajtů), struktura zaujímá 24 bajtů a slouží k přímému čtení a zapisu; má výhradní vlastnictví celé alokace, lze ji přesunout mezi vlákny, ale nesdílí zapisovatelné bajty.

- `try_with_cap` / `with_cap`: alokují `cap` bajtů, viditelná délka je nula; pokud se rozložení nedá vyjádřit, první vrací `BufError::CapOverflow`, druhé okamžitě panikuje.
- `with_zeroed`: alokuje `cap` bajtů a nuluje, viditelná délka se rovná kapacitě.
- `from_slice`: alokuje a zkopíruje `src`, viditelná délka se rovná délce úseku.
- `cap` / `len` / `is_empty`: kapacita, viditelná délka a kontrola prázdnosti.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adresa prvního bajtu a viditelný prefix.
- `clear` / `truncate` / `set_len`: skryjí všechny bajty, oříznou data nebo upraví viditelnou délku; `set_len` je `unsafe` a volající musí zajistit, aby nová délka nepřekročila kapacitu.

Prázdná hodnota používá visící ukazatel s adresou `ALIGN_4K`, úsek o nulové délce zůstává platný; `Deref`, `AsRef` i `AsMut` ukazují na viditelný prefix. Token `IoBuf` je adresa, kapacita a délka, `IoBufMut` navíc předává celou kapacitu jádru.

### Kompaktní pohledy

`Slice<B>` uchovává `start..end` nad spodním bufferem; oba offsety jsou stlačené do `u32`. `Slice<Vec<u8>>` má na 64bitovém cíli přesně 32 bajtů, na 32bitovém 20 bajtů; opětovné řezání nealokuje.

- `Slice::new` / `new_mut`: zkontrolují rozsah podle inicializovaného prefixu resp. zapisovatelné kapacity; mimo meze vrátí `BufError::SliceOutOfBound`, když koncový posun nevejde do `u32`, vrátí `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: vrátí nebo vypůjčí vlastníka, poslední dva vystupují z pohledu.
- `start` / `end` / `range`: absolutní posuny pohledu v podkladovém bufferu.
- `flatten`: sloučí dva úrovně pohledů do jedné; offsety jsou relativní k nejpřevnějšímu bufferu.
- `IoBufExt::try_slice` / `slice`: vykrájí pohled z každého čtecího bufferu, `slice` panikuje při přesáhnutí mezí.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: vykrájí zapisovatelný pohled z každého zapisovatelného bufferu.

`Slice` implementuje `IoBuf`, `IoBufMut` a `SetLen`: při rozboru posune podkladovou adresu na viditelný začátek, token drží celou alokaci, při obnovení podle tokenu postaví stejný pohled.

### Dvousekcový vektor

`IoPair<A, B>` je dvojice dvou bufferů, pole jsou veřejná, jediné volání odešle dvě sekce.

- `new` / `into_inner`: obalení a vrácení obou vlastníků.
- `IoVecBuf`: `vec_len` je vždy 2, `total_len` je součet dvou inicializovaných délek, `into_raw_vec` zapíše maximálně dva záznamy.
- `IoVecBufMut`: `total_cap` je součet dvou kapacit, `into_raw_mut_vec` zapíše maximálně dva zapisovatelné záznamy, `set_vec_len` nejdřív naplní první sekci a teprve pak alokuje druhou.

Po rozboru prvního bufferu strážce nejdřív přijme token; pokud druhý rozbor panikuje, strážce prvního obnoví, aniž by unikla alokace nebo došlo ke dvojnásobnému uvolnění.

### Lokální vlastnictví

`LocalBuf` i `LocalBufMut` patří pouze jednomu jádru, referenční počet je v `Cell<u32>`, typ je označen jako ani `Send` ani `Sync`.

`LocalBuf` má tři způsoby ukládání: datová část nepřesahující `INLINE_CAP` (23 bajtů) je uložena přímo v hodnotě; statická datová část je vypůjčena jako `&'static [u8]`; větší datové části jsou umístěny do sdíleného bloku. Sdílené bloky mají dva druhy hlaviček: běžný blok umisťuje 16bajtový `RcShared` a datovou část do stejné alokace, zatímco oddělená hlavička `DetachedShared` se alokuje samostatně a ukazuje na surový blok přesné velikosti. Pouze `LocalBuf` implementuje `Clone`: datová část uložená inline se kopíruje bajt po bajtu, statická datová část se sdílí a u sdíleného bloku se zvýší počítadlo o jedna.

`LocalBuf` implementuje `Deref<Target = [u8]>` a `AsRef<[u8]>`, `LocalBufMut` navíc implementuje `DerefMut` a `AsMut<[u8]>`.

- `INLINE_CAP`: maximální velikost datové části uložené inline, konstanta 23.
- `new` / `from_static`: prázdná hodnota nealokuje, statická data se nekopírují.
- `copy_from_slice`: zkopíruje payload do vložené hodnoty nebo do běžného sdíleného bloku.
- `from_vec`: payload nepřekračující `INLINE_CAP` se zkopíruje do vložené formy; větší payload přímo převezme hromadnou alokaci `Vec` – nekopíruje se ani znovualokuje; prázdný vektor se zpracuje jako běžná kopie a sám se uvolní.
- `len` / `is_empty` / `as_slice`: viditelné bajty.
- `slice`: vkladová data se zkopírují do nové vkladové hodnoty; statická a sdílená bloky se sdílejí bez kopie, sdílený blok se nejdřív inkrementuje a teprve pak se posune ukazatel.
- `split_to` / `split_off`: rozdělí viditelné bajty na zadané pozici na dvě části, sdílený blok pouze inkrementuje odkaz a posune ukazatel, vkladová data se kopírují na místě.
- `try_into_mut`: uspějete pouze tehdy, je-li payload běžný sdílený blok nebo odpojená hlavička a `ref_cnt == 1`; vložený, statický, stále sdílený s dalšími vlastníky i blok z poolu se vrátí nezměněn. Odpojený blok se odpojí od hlavičky a obnoví se jako zápisný buffer bez hlavičky se původní základní adresou a kapacitou. Při úspěchu je pro `len > 0` zápisatelný celý rozsah od `ptr` do konce bloku, pro `len == 0` se prefix okamžitě uvolní.

`IoBuf::into_raw` u `LocalBuf` nejprve povýší neprázdná vkladová data do sdíleného bloku, přesun tokenu nezneplatní adresu předanou jádru; prázdná vkladová data vrátí visící adresu o nulové délce. Token `LocalRaw` plně drží původní hodnotu, `from_raw` ji vrací přímo.

`LocalBufMut` nemá vloženou cestu a neimplementuje `Clone`: `with_cap` při `cap > 0` přímo alokuje přímý blok přesně o velikosti `cap` bajtů bez jakékoli hlavičky, takže požadavek 4 KiB přesně trefí alokační třídu 4 KiB; `cap == 0` se chová stejně jako `new` – nic nealokuje. Vlastní destruktor přímo uvolní přímý blok.

- `new` / `with_cap` / `with_shared_cap`: vytvoří prázdnou hodnotu, alokuje surový blok o velikosti přesně `cap` bajtů, nebo najednou alokuje sdílenou hlavičku a datovou část, které následné `freeze` přímo převezme.
- `len` / `cap` / `is_empty` / `remaining_mut`: viditelná délka, kapacita, kontrola prázdnosti a zbývající zapisovatelnost.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: čtení a zápis viditelných bajtů a úprava délky, `set_len` je `unsafe`.
- `clear`: skryje všechny bajty a pokud je jediným vlastníkem, započte uvolněný prefix na začátku bloku zpět do kapacity; odpojený blok se zároveň odpojí od hlavičky a obnoví se do stavu bez hlavičky.
- `reserve`: pokud zbytková kapacita stačí, nealokuje; je-li jediný vlastník a celý blok stačí, přesune prefix zpět na začátek bloku a uvolní ho; jinak alokuje nový přímý blok, jeho kapacita je maximem ze `len + additional`, `GROW_MIN` (64) a dvojnásobku staré kapacity, poté se zkopíruje prefix.
- `put_slice` / `put_u8`: nejdřív zajistí prostor a pak připojí.
- `split_to_frozen` / `freeze`: zmrzne prvních `at` bajtů nebo celý rozsah do jen pro čtení `LocalBuf`, sdílí se s mutabilní hodnotou stejný blok a rozsahy se nepřekrývají; přímý blok při prvním sdílení dostane odpojenou hlavičku, `freeze` pro payload nepřekračující `INLINE_CAP` přepíše na vložnou kopii a uvolní přímý blok.

`LocalMutRaw` je token předaný jádru; `into_raw` u `LocalBufMut` předá viditelný prefix, `into_raw_mut` předá celou kapacitu.

### Velikost stránky a zarovnání

`ALIGN_4K` (4096) je pouze minimální zarovnání pro přímý I/O, nelze ho zaměnit se základní stronkou jádra: základní stránka na Apple Silicon je 16 KiB, na některých arm64 Linux 64 KiB. Délka mapování v `PageArena`, rozsah recyklace v `discard_range` i offsety `F_NOCACHE` / přímého zápisu v backendech musí být počítány podle základní stránky.

- `page_byte`: základní stránka aktuálního procesu, na Unixu se zjišťuje pomocí `sysconf(_SC_PAGESIZE)`; při `feature = "std"` se pomocí `OnceLock` cachuje pouze jednou, buildy s `no_std + alloc` ji zjišťují při každém dotazu a `OnceLock` nepoužívají; Windows, Miri a holý kov se vracejí k `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; přímý I/O i deskriptorový úroveň non-cache přenos jednotně používají tuto granularitu.
- `page_round_up` / `page_round_down`: zaokrouhlí délku nahoru/dolů na celočíselný násobek základní stránky; při přetečení zaokrouhlení nahoru se saturuje na `usize::MAX`, při nutnosti alokace layout kontrolu stále zamítne.
- `PageArena`: `try_new` zaokrouhlí kapacitu nahoru na celočíselný násobek základní stránky, `len` je vždy celočíselný násobek základní stránky; `discard_range` smrští jen dovnitř na celočíselnou stránku, rozsah přes stránku nepoškodí stále živé podstránkové data。

### Pool stránkových bloků

`SizeClass` je pět úrovní velikosti bloku, `CLASS_CNT` je 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` jsou 1, 2, 4, 16 a 64 KB.
- `block_per_arena`: prvních tři úrovně mají 64 bloků na arénu, `K16` má 32, `K64` má 16.
- `arena_byte_len`: velikost bloku krát počet bloků, vždy násobek 4 KB.
- `for_size`: nejnižší úroveň, která danou velikost pojme, nula nebo přes 64 KB vrátí `None`.

`PoolCfg` popisuje politiku rekvizice, `new` výchozí hodnoty neudržuje arény stránkových bloků, rekvizice až po dvou po sobě jdoucích volných tickách.

- `with_min_keep_arena` / `min_keep_arena`: minimální počet arén stránkových bloků, které se mají pro každou úroveň ponechat při nečinnosti.
- `with_idle_tick_min` / `idle_tick_min`: kolik po sobě jdoucích volných ticků musí uplynout, než se rekvizice dovolí.

`BufPool` na jednom jádru drží pět úrovní stránkových oblastí, každá stránková oblast je přímo mapovaná z jádra, stav bloků je stlačen do bitmapy `u64`: dostupné bity prvních 64 stránkových oblastí jsou inline na koši, další se umisťují do doplněné bitmapy. Alokování a vracení jsou inline horké cesty; při vracení se dostupný bit zapíše pouze tehdy, když stránková oblast přejde z plného stavu do stavu s volnými bloky, v ostatních případech se bitmapa nedotkne. Stav koše je v `UnsafeCell`, každá operace bere v rámci jednoho volání exkluzivní půjčku jednou a ihned ji ukončí – nevznikne konflikt půjček a neplatí se cena runtime kontrol `RefCell`; `handle_cnt` je umístěn jako první pole struktury a sdílí první řádku cache s počítadlem `Rc` a horkým polem prvního koše, cesta vracení ho nejprve přečte a pak rozhodne, zda se má dotknout stavu volných míst.

- `new` / `with_cfg` / `cfg`: vytvoří pool a čte nebo nastavuje politiku.
- `alloc` / `alloc_for`: vypůjčí blok zadané úrovne nebo nejnižší, která danou velikost pojme, druhý vrací `None` pro nulu a přemaxované velikosti.
- `trim_idle_rss`: přijímá monotónní čas v nanosekundách a pomocí celočíselného exponenciálně váženého klouzavého průměru odhaduje vysokou úroveň vytížení; odmapuje nebo přímo zahodí nečinné oblasti stránkových bloků a uvolní také uložené zmrazené hlavičky; vrátí počet získaných prostředků.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: počet aktivních bloků v jedné velikostní třídě nebo celkový počet aktivních bloků, počet arén bloků mapovaných stránek a počet mapovaných bajtů.
- Klonování pouze inkrementuje počet úchytů; když se uvolní poslední úchyt, úplně volné arény stránkových bloků se okamžitě odmapují, zaběhované se samy uvolní při vrácení posledního bloku.
- `PoolInner` implementuje `ReclaimHook`; callback `on_reclaim` u `BufPool` přeposílá do `trim_idle_rss`. Kritérium pro `has_reclaim` odpovídá stabilní rezervě v `trim_idle_rss` – oblasti bloků stránek, které jsou ve stabilním stavu a obsahují zahozené rezidentní stránky, se nepovažují za obnovitelné, takže cyklus uvolňování může dlouhodobě spát.
- `reclaim_weak`: vrací `Weak<dyn ReclaimHook>` vázané na sdílený stav poolu. Hook žije spolu s oblastí stránkových bloků; driver registrující recyklační hook nemusí držet `Rc<BufPool>` existující jen pro `Weak`.

`PooledBuf` je vypůjčený zapisovatelný blok, destrukce, zamrznutí i uvolnění tokenu vracejí blok zpět do arény.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: viditelná délka, velikost bloku, úroveň a úprava délky.
- `as_slice` / `as_mut_slice` / `set_len`: viditelné bajty a `unsafe` úprava délky.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: poskytují neinitializované zobrazení celého bloku a adresu prvního bajtu, nezávisle na oříznutí pomocí `len`; volající, kteří zachovávají headroom/tailroom, mohou při nulové hodnotě `len` přímo adresovat libovolný posun, aniž by museli sami ukládat základní adresu. `as_uninit_mut` je metoda `unsafe` a volající musí zajistit, aby viditelný prefix zůstal inicializovaný.
- `open_mut`: Na požadavek rozšíří viditelnou délku na `offset + need` a vrátí zapsatelný rez, přeskakuje přitom opakové nulování plně inicializovaných bloků; koncovou nezapsanou oblast doplní nulou na požadavek pouze tehdy, pokud byla celobloková sémantika narušena zápisem přes neinicializovaný pohled.
- `freeze`: zmrazí viditelné bajty jako `LocalBuf` a nahradí hlavičku hlavičkou bloku s vlastním zpětným voláním pro uvolnění; hlavička se vezme z vyrovnávací paměti poolu, při zničení posledního zobrazení se vrátí a znovu uloží; za stabilního provozu nedochází k alokaci ani při zmrazení, ani při uvolňování. I když se uvolní všechny rukojeti poolu, blok se stále vrátí do správné oblasti stránkových bloků; nulová hodnota se vrátí přímo.
- Implementuje `IoBuf`, `IoBufMut` a `SetLen`; token `PooledRaw` drží celý blok.

### Kombinátory

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` i `WriteAtRentExt` se automaticky implementují pro všechny odpovídající proudy, vrací nativní `impl Future`, bez krabicového balení.

- `read_exact`: vyplní `0..buf_cap()`; v prvním průchodu se buffer předá přímo proudu bez obalení do `Slice`, při vyplnění se rovnou vrátí, do cyklu pokračování se vstoupí jen při částečném čtení nebo `Interrupted`; nulová kapacita se uspěšně vrátí, přes `u32::MAX` se odmítne ještě před odevzdáním; předčasné ukončení zdroje hlásí `UnexpectedEof`, zmenšení bufferu proudem hlásí `InvalidData`.
- `write_all`: zapíše celý inicializovaný prefix; v prvním průchodu se buffer opět předává přímo, při úplném zapsání se rovnou vrátí; příjemce, který neakceptuje žádný bajt, hlásí `WriteZero`.
- `write_vec_all`: dokončí zápis celého vektoru podle `total_len`; po částečném zápisu interní kurzor skryje přijaté bajty a další kolo pokračuje od správné pozice; vrací `(výsledek, počet přijatých bajtů, původní vektor)` – i při selhání vrací zapsanou předložku, podle které volající určí, zda lze celý úsek přehrát.
- `write_pair_all`: prostřednictvím `IoPair` odešle najednou dvě oblasti vyrovnávací paměti; pokud transportní vrstva nepřijme žádný bajt a odmítne scatter-gather zápisy jako `Unsupported`, automaticky přejde na dva sekvenční zápisy `write_all` a obě vyrovnávací paměti vrátí beze změn.
- `read_exact_at`: s `&self` provádí po sobě jdoucí pozicované čtení od `off`, posun se posouvá s pokrokem; sčítání posunů přesahující `u64` hlásí `BufError::OffsetOverflow`.
- `write_all_at`: přes `&self` zapíše celý inicializovaný prefix na zadanou pozici a umožňuje souběžně zapisovat do nepřekrývajících se úseků přes stejný popisovač.

Při chybě každé metody se buffer vrací spolu s chybou.

### Správné kopírování

`copy_managed` a `copy_managed_pooled` zapisují každé okno vypůjčené správným čtečem do zapisovatele, okno se nejdřív zkopíruje do přechodového bufferu, pak `consume` ho vyřadí, a teprve pak se zápis odešle, takže zápis nevyužívá kruhový buffer čteče.

- Oba sdílí stejný cyklus: staging se znovu získá jen, pokud jeho kapacita nestačí pro aktuální okno, jinak se opakově použije; okno se nejprve syrově zkopíruje do staging a provede `set_len`, pak `consume` deaktivuje.
- `copy_managed`: první kolo alokuje fixní 64 KB bezhlavový `LocalBufMut` jako staging.
- `copy_managed_pooled`: první kolo vezme z poolu nejnižší blok, který okno pojme, při zvětšování okna maximálně do `K64`, přesah všech úrovní hlásí `InvalidInput`; přechodový blok pochází z poolu, při selhání nebo zrušení se vrací přímo.
- Oba vrací celkový počet bajtů přijatých zapisovatelem, překročení `u64` hlásí `InvalidData`.

Jediný rozdíl mezi oběma je původ přechodového bufferu: první si vytváří vlastní heapový blok, druhý znovu využívá bloky z poolu.

### Funkce a kompilační gate

Výchozí povolený `std`; po vypnutí se kompiluje jako `#![no_std]` + `alloc`, použitelný na cílech bez OS jako `aarch64-unknown-none`, `x86_64-unknown-none` atd.

- `default = ["std"]`: zachová chování hostitele beze změny.
- `std`: přidává pouze převod na `std::io::Error` a transparentně předává `hio_trait/std` a `thiserror/std`.
- Závislost `libc` pro Unix vypíná výchozí feature, build `#![no_std]` s `--no-default-features` je tedy použitelný.

Bez `std` lze `BufError` i nadále převést na `hio_trait::IoError`; jen převod na `std::io::Error` je gate-ovaný. Alokace stránkových bloků na bare-metal cíli jde přes globální alokátor `alloc_zeroed`, uvolnění přes `dealloc`, `discard_chunk` vrací `false`.

### Chyby

`BufError` má tři varianty: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` a `OffsetOverflow { off, delta }`. Při povoleném `std` se převod na `io::Error` jednotně mapuje na `InvalidInput`; v jakékoli kombinaci feature lze převést na `hio_trait::IoError`.

## Podrobnosti výkonových testů

${ ./bench/detail.md }
