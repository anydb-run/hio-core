# hio_buf

Osnovni sloj za međuspremnike u hio runtime-u: osigurava poravnano pohranjivanje, kompaktni pregledi, neatomske lokalne vlasnike, poravnane bloke stranica te čitačko-pisani kompozitori bez pakiranja, za jednojezgrenu petlju događaja.

Kod završnih čitačkih/pisanih poziva, dok jezgra drži međuspremnik, korisnički sloj ne smije zadržavati isključivu pokazivač; nakon povratka međuspremnik se vraća nepromijenjen. `hio_buf` ta ograničenja utjelovljuje u tipovima: adresa je stabilna tijekom životnog ciklusa, vlasništvo se u cjelini predaje pa ponovno izgrađuje, a ni neuspjeh ni otkaživanje ne curi alokacije.

## Procjena performansi

${ ./bench.md }

## Glavne značajke

- Prenos bez aliaseva: token drži vlasništvo nad cijelom blokom; tijekom korištenja u kernelu ne postoje viseće reference.
- Stabilna adresa: ugrađena opterećenja podižu se u dijeljeni blok prije predaje kernelu; oduzimanje tokena ne invalidira pokazivač.
- Kompaktan pogled: pomaci se čuvaju kao `u32`; ponovno dijeljenje ne zahtijeva novu alokaciju.
- Neatomsko brojanje: unutar jedne jezgre broj vlasnika održava se običnim cjelobrojnim brojem, bez atomskih naredbi.
- Kompaktni mutabilni vlasnik: `LocalBufMut` uz pomoć označenog `Backing` stišće "sirovu alokaciju" i "podijeljeno zaglavlje" u 32 bajta, čime oporavak na granici više ne zahtijeva zasebno polje za početnu adresu.
- Zamrzavanje s jednom alociranjem: `LocalBufMut::with_shared_cap` izravno alokira zaglavlje i opterećenje, nakon čega `freeze` samo predaje već postojeće zaglavlje, uštedjevši drugu alokaciju.
- Statistika aktivnih blokova: `BufPool::total_live_block_cnt` zbraja broj blokova u upotrebi po pet razreda veličina.
- Pooled zero-copy: zamrzavanje samo prenosi vlasništvo, blok se vraća pri oslobađanju posljednjeg prikaza, zaglavlje se u spremniku pohranjuje za ponovnu uporabu, stabilno zamrzavanje ne zahtijeva dodjelu.
- Kompaktni pooled handleovi: `PooledBuf` i `ManagedBuf` zauzimaju fiksnih 24 bajta; duljina, razina i oznaka utora stlačeni su u jedan `u32`.
- Reklamacija praznog: prema aktivnom vrhunskom razredu određuje se hoće li se poništiti mapiranje ili na licu mjesta odbaciti rezidentne stranice.
- Ujednačavanje veličine stranice: `page_byte` čita osnovnu stranicu procesa, `io_align` uzima veći od osnovne stranice i `ALIGN_4K`, `page_round_up` / `page_round_down` služe za mapiranje i raspon oporavka blokova stranica; 16 KiB stranice na Apple Siliconu ne tretiraju se kao 4 KiB.
- Neuspjeh ne gubi međuspremnik: kombinator vraća pogrešku zajedno s međuspremnikom.
- Zadano `no_std` + `alloc`: može se kompilirati i na ciljevima bez operativnog sustava; `std` samo dodaje pretvorbe pogrešaka standardne biblioteke.

## Raspored datoteka

- `src/lib.rs`: izvoz modula; svi javni tipovi uvođeni iz korijena cratea.
- `src/error.rs`: `BufError` i pretvorba u `io::Error`.
- `src/sys.rs`: privatni sustavski pozivi i predmemorija veličine stranice, nagovještaji velikih stranica, mapiranje i oslobađanje blokova stranica, odbacivanje rezidentnih stranica.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` i `AlignedBuf`.
- `src/slice.rs`: `Slice` i proširena značajka za dijeljenje na čitaonoj i pisaonoj strani – `IoBufExt` i `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` i žetoni `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` i `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` i `ManagedBuf` za ponovnu upotrebu upravljanog primaćeg međuspremika u mrežnim pozadinskim slojevima; `new` pri izgradnji razluči `buf_len` u razred veličine i predmemorira ga, `acquire` izravno posuđuje blok te razine, a pri prelasku najveće razine javlja nepodržanost.
- `src/comb.rs`: četiri značajke kombinatora, te `copy_managed` i `copy_managed_pooled`.
- `examples/buf_basic.rs`: potpuna pokretljiva demonstracija.

## Korištenje i sučelja

```rust
//! Pregled jezgre `hio_buf`: poravnano pohranjivanje i kompaktni pregledi, neatomske lokalne vlasnike,
//! poravnane bloke stranica te posudbeni kompozitor strujanja,
//! sve pokreće jednostavni jednodatotečni izvođač na temelju simuliranog fragmentiranog prijenosa.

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

/// Pokreće `fut` do dovršetka u trenutnoj nitki.
///
/// Svaki od sljedećih simuliranih prijenosa završava bez čekanja buđenja; jedna vrteća petlja je dovoljna.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Izvor fragmenata: pojedinačni `read` predaje najviše `frag` bajtova.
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
    // SIGURNOST: Sljedeće kopiranje točno inicijalizira `0..take`, a `set_len` objavljuje isti raspon.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: Od `pos` unutar opterećenja dostupno je `take` čitljivih bajtova,
    // ciljni međuspremnik drži `buf_cap()` upisabilih bajtova.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: Gornje kopiranje točno je inicijaliziralo prva `take` bajta.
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

/// Odredište fragmenata: pojedinačni `write` prima najviše `frag` bajtova.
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
      // SAFETY: Nakon razdvajanja svaki vlastiti međuspremnik odgovara jednom ispravnom stavku,
      // `take` i dalje leži unutar tog čitljivog raspona.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` je jedini žeton koji se u ovom pozivu nije vratio.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Upravljeni izvor: `fill_buf` posuđuje prozor od najviše `frag` bajtova.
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
  // Poravnano pohranjivanje i kompaktni pregled. `slice_mut` otvara upisabilu prozor,
  // `read_exact` ga popunjava, `into_inner` vraća vlasnika, zatim `slice`
  // čita inicijaliziranu prefiksu, bez ponovne alokacije.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Dva vlastita međuspremika spajaju se u jedan raspodijeljeno-agregirani vektor za upotrebu u jednom pozivu.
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

  // Lokalni vlasnik. Zamrznuta prefiks i zamrznuta repa dijele istu alokaciju,
  // rezanje ne stvara kopiju, blok se oporavlja čim postane jedini vlasnik.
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

  // Blok stranica. Uzmi se najmanji prikladni razred, popuni se fragmentiranim čitanjem i zamrzne bez kopiranja;
  // kod destrukcije zamrznutog pregleda blok se vraća, a slobodni blokovi stranica uklanjaju se iz mapiranja pri sljedećem orezivanju.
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

  // Posudbeni kompozitor. `read_exact` popunjava izvor fragmenata, `write_all` ispraznjava odredište fragmenata,
  // `copy_managed_pooled` omogućuje da prozor upravljanog čitača teče kroz isti grupirani blok.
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

Cjelovit radni primjer vidljiv je u [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Sučelje

### Poravnano skladištenje

Početna adresa `AlignedBuf` poravnana je prema `ALIGN_4K` (4096 bajtova); struktura zauzima 24 bajta i služi za direktno čitanje i pisanje; izlučuje cijelu alokaciju, može se pomicati preko nitki, ali ne dijeli upisive bajtove.

- `try_with_cap` / `with_cap`: dodjeljuje `cap` bajtova, vidljiva duljina je nula; ako raspored ne može prikazati, prvi vraća `BufError::CapOverflow`, drugi panikira.
- `with_zeroed`: dodjeljuje `cap` bajtova i inicijalizira nulama; vidljiva duljina jednaka je kapacitetu.
- `from_slice`: dodjeljuje i kopira `src`; vidljiva duljina jednaka je duljini isječka.
- `cap` / `len` / `is_empty`: kapacitet, vidljiva duljina i provjera praznine.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adresa prvog bajta i vidljivi prefiks.
- `clear` / `truncate` / `set_len`: skrivanje svih bajtova, skraćivanje, prilagodba vidljive duljine; `set_len` je `unsafe`, pozivatelj mora zajamčiti da nova duljina ne premašuje kapacitet.

Prazna vrijednost koristi viseći pokazivač s adresom `ALIGN_4K`; isječak duljine nula i dalje je valjan. `Deref`, `AsRef` i `AsMut` svi pokazuju na vidljivi prefiks. `IoBuf` token je adresa, kapacitet i duljina; `IoBufMut` dodatno predaje cijeli kapacitet kernelu.

### Kompaktan pogled

`Slice<B>` čuva `start..end` iznad osnovnog međuspremika, dvije odmakuće vrijednosti stisnute su u `u32`; `Slice<Vec<u8>>` na 64-bitnim ciljevima zauzima točno 32 bajta, na 32-bitnim 20 bajtova; ponovno rezanje ne alokira.

- `Slice::new` / `new_mut`: provjerava raspon prema inicijaliziranom prefiksu, odnosno upisivom kapacitetu; izvan granica vraća `BufError::SliceOutOfBound`; ako krajnji pomak ne stane u `u32` vraća `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: preuzima ili pozajmljuje vlasnika; zadnja dva izlaze iz pogleda.
- `start` / `end` / `range`: apsolutni pomaci pogleda u donjem međuspremniku.
- `flatten`: spaja dva sloja pregleda u jedan, odmaci su relativni prema najvanjskom međuspremniku.
- `IoBufExt::try_slice` / `slice`: za svaki samo-zčitani međuspremnik izdvaja pogled; `slice` panikira kod izlaska iz granica.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: za svaki upisiv međuspremnik izdvaja upisiv pogled.

`Slice` implementira `IoBuf`, `IoBufMut` i `SetLen`: pri raskopavanju donja adresa pomakne se do vidljive početne točke; token drži cijelu alokaciju; pri obnovi se iz tokena ponovno uspostavlja isti pogled.

### Dvostruki vektor

`IoPair<A, B>` je uređeni par dva međuspremika; polja su javna; jednim pozivom predaju se dva segmenta.

- `new` / `into_inner`: omotavanje i preuzimanje dva vlasnika.
- `IoVecBuf`: `vec_len` je uvijek 2; `total_len` je zbroj dva inicijalizirana duljina; `into_raw_vec` piše najviše dva elementa.
- `IoVecBufMut`: `total_cap` je zbroj dva kapaciteta; `into_raw_mut_vec` piše najviše dva upisiva elementa; `set_vec_len` prvo ispunjava prvi segment pa dodjeljuje drugi.

Nakon raskopavanja prvog međuspremika čuvar prvo drži token; ako raskopavanje drugog panikira, čuvar vraća prvi – bez curenja ni dvostrukog oslobađanja.

### Lokalni vlasnik

`LocalBuf` i `LocalBufMut` pripadaju samo jednoj jezgri; referentno brojanje u `Cell<u32>`; tipi označeni ni `Send` ni `Sync`.

`LocalBuf` ima tri načina pohrane: sadržaj koji ne premašuje `INLINE_CAP` (23 bajta) pohranjuje se unutar same vrijednosti; statički sadržaj posuđuje `&'static [u8]`; veći sadržaj smješta se u dijeljeni blok. Dijeljeni blokovi imaju dvije vrste zaglavlja: obični blok smješta 16-bajtni `RcShared` zajedno sa sadržajem u istu alokaciju, a odvojeno zaglavlje `DetachedShared` alocira se zasebno i pokazuje na sirovi blok točne veličine. Samo `LocalBuf` implementira `Clone`: inline sadržaj kopira se bajt po bajt, statički sadržaj dijeli se, a brojač referenci dijeljenog bloka povećava se za jedan.

`LocalBuf` implementira `Deref<Target = [u8]>` i `AsRef<[u8]>`, a `LocalBufMut` dodatno implementira `DerefMut` i `AsMut<[u8]>`.

- `INLINE_CAP`: gornja granica inline sadržaja, konstanta 23.
- `new` / `from_static`: prazna vrijednost ne alokira; statičko opterećenje ne kopira.
- `copy_from_slice`: kopira korisne podatke u ugrađenu vrijednost ili obični zajednički blok.
- `from_vec`: korisni podaci koji ne premašuju `INLINE_CAP` kopiraju se u ugrađenu vrijednost; za veće korisne podatke izravno preuzima alokaciju `Vec`-a na gomili, bez kopiranja i ponovne alokacije; prazan vektor obrađuje se postupkom običnog kopiranja i sam se oslobađa.
- `len` / `is_empty` / `as_slice`: vidljivi bajtovi.
- `slice`: ugrađeno opterećenje kopira se u novu ugrađenu vrijednost; statička i dijeljena bloka dijele se bez kopiranja – dijeljeni blok prvo se inkrementira pa se pokazivač pomakne naprijed.
- `split_to` / `split_off`: na zadanom mjestu dijeli vidljive bajtove na dva; dijeljeni blok samo dodaje referencu i pomakne pokazivač; ugrađeno opterećenje kopira se na licu mjesta.
- `try_into_mut`: uspijeva samo ako su korisni podaci u običnom zajedničkom bloku ili bloku s odvojenim zaglavljem i ako je `ref_cnt == 1`; ugrađeni i statički korisni podaci, blokovi koji još imaju druge vlasnike te blokovi iz poola vraćaju se neizmijenjeni. Blok s odvojenim zaglavljem istodobno se odvaja od zaglavlja i, na temelju izvorne bazne adrese i kapaciteta, obnavlja kao zapisivi međuspremnik bez zaglavlja. U slučaju uspjeha, ako je `len > 0`, cijelo područje od `ptr` do kraja bloka zapisivo je, a ako je `len == 0`, prefiks se izravno oslobađa.

`IoBuf::into_raw` na `LocalBuf` prvo diže neprazno ugrađeno opterećenje u dijeljeni blok; uklanjanje tokena ne invalidira adresu predanu kernelu; prazno ugrađeno vraća viseću adresu duljine nula. Token `LocalRaw` u potpunosti drži izvornu vrijednost; `from_raw` ju neposredno preuzima.

`LocalBufMut` nema putanju za ugrađenu pohranu i ne implementira `Clone`: `with_cap` za `cap > 0` izravno alocira sirovi blok bez zaglavlja od točno `cap` bajtova i ne dodaje nikakvo zaglavlje, pa zahtjev od 4 KiB točno odgovara klasi veličine alokatora od 4 KiB; za `cap == 0`, kao i `new`, ne alocira ništa. U slučaju isključivog vlasništva destruktor izravno oslobađa sirovi blok.

- `new` / `with_cap` / `with_shared_cap`: stvaraju praznu vrijednost, alociraju sirovi blok od točno `cap` bajtova ili u jednoj alokaciji stvaraju dijeljeno zaglavlje i sadržaj, za izravnu predaju naknadnom `freeze`.
- `len` / `cap` / `is_empty` / `remaining_mut`: vidljiva duljina, kapacitet, provjera praznine i preostali upisivi.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: čitanje i pisanje vidljivih bajtova te podešavanje duljine; `set_len` je `unsafe`.
- `clear`: skriva sve bajtove i, ako je jedini vlasnik, oslobođeni prefiks na početku bloka ponovno uračunava u kapacitet; blok s odvojenim zaglavljem istodobno se odvaja od zaglavlja i vraća u stanje bez zaglavlja.
- `reserve`: ne alocira ako je preostali kapacitet dovoljan; ako je jedini vlasnik i cijeli blok dovoljno velik, prefiks premješta natrag na početak bloka i oslobađa prefiks; inače alocira novi sirovi blok čiji je kapacitet maksimum vrijednosti `len + additional`, `GROW_MIN` (64) i dvostrukog starog kapaciteta, a zatim kopira prefiks.
- `put_slice` / `put_u8`: prvo osigurava prostor pa dodaje.
- `split_to_frozen` / `freeze`: zamrzavaju prvih `at` bajtova ili cijeli segment u `LocalBuf` samo za čitanje, koji s promjenjivom vrijednošću dijeli isti blok, a rasponi se ne preklapaju; bloku bez zaglavlja pri prvom dijeljenju dodaje se odvojeno zaglavlje, a `freeze` za korisne podatke koji ne premašuju `INLINE_CAP` umjesto toga kopira ih u ugrađenu vrijednost i oslobađa sirovi blok.

`LocalMutRaw` je token predan kernelu; `into_raw` na `LocalBufMut` predaje vidljivi prefiks; `into_raw_mut` predaje cijeli kapacitet.

### Veličina stranice i poravnanje

`ALIGN_4K` (4096) je samo najmanje poravnanje za izravan I/O, nije jednako osnovnoj stranici jezgre: osnovna stranica Apple Silicona iznosi 16 KiB, na nekim arm64 Linux distribucijama 64 KiB. Duljina mapiranja u `PageArena`, raspon oporavka u `discard_range` te odmaci za `F_NOCACHE`/izravno pisanje u pozadinskom sloju moraju se računati prema osnovnoj stranici.

- `page_byte`: osnovna stranica trenutnog procesa, na Unixu riješena preko `sysconf(_SC_PAGESIZE)`; uz `feature = "std"` koristi se `OnceLock` za jednokratno predmemoriranje, `no_std + alloc` gradnje upituju svaki put bez `OnceLock`; na Windowsu, Miriju i bare-metal ciljevima vraća se na `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; izravan I/O i prenosi bez predmemoriranja na razini deskriptora jedinstveno koriste tu zrnatost.
- `page_round_up` / `page_round_down`: zaokružuje duljinu prema gore/dolje na cijelu osnovnu stranicu; pri prepadu zaokruživanja prema gore vrijednost se zasićuje na `usize::MAX`, a kada je potrebna alokacija, provjera rasporeda i dalje odbija.
- `PageArena`: `try_new` zaokružuje kapacitet prema gore na cijelu osnovnu stranicu, `len` je uvijek višekratnik osnovne stranice; `discard_range` skuplja se samo prema unutra do cijele osnovne stranice, rasponi preko stranica neće oštetiti podatke na još živim podstranicama.

### Bazen blokov stranica

`SizeClass` ima pet razreda veličina bloka; `CLASS_CNT` iznosi 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` redom 1, 2, 4, 16 i 64 KB.
- `block_per_arena`: za prva tri razreda 64 bloka po zoni stranice; za `K16` 32 bloka; za `K64` 16 bloka.
- `arena_byte_len`: veličina bloka pomnožena s brojem blokova; uvijek višekratnik od 4 KB.
- `for_size`: najmanji razred koji može primiti tu veličinu; nula ili iznad 64 KB vraća `None`.

`PoolCfg` opisuje strategiju oporavka; `new` po osnutku ne zadržava zone stranica; oporavak tek nakon dva uzastopna prazna tika.

- `with_min_keep_arena` / `min_keep_arena`: najmanji broj zona stranica koje se po razredu zadržavaju u praznom stanju.
- `with_idle_tick_min` / `idle_tick_min`: koliko uzastopnih praznih tikova prije dopuštenog oporavka.

`BufPool` unutar jedne procesorske jezgre drži pet klasa regija blokova stranica, a svaka se regija izravno mapira iz jezgre operacijskog sustava; stanja blokova zbijena su u `u64` bitmapu: bitovi dostupnosti prvih 64 regija blokova stranica ugrađeni su u sam spremnik, a bitovi za daljnje regije smještaju se u dodatnu bitmapu. Alokacija i vraćanje ugrađene su vruće putanje; pri vraćanju bit dostupnosti zapisuje se samo kada regija blokova stranica prijeđe iz potpuno popunjenog stanja u stanje sa slobodnim blokovima, a u ostalim slučajevima bitmapa se ne dira. Stanje spremnika nalazi se u `UnsafeCell`; svaka operacija samo jednom, unutar istog poziva, uzima isključivu posudbu i odmah je završava, pa ne može doći do sukoba posudbi niti se plaća trošak provjera `RefCell`-a tijekom izvođenja; `handle_cnt` smješten je u prvo polje strukture i prvu cache liniju dijeli s brojačem `Rc` i vrućim poljima prvog spremnika, a putanja vraćanja najprije ga čita, pa tek onda odlučuje hoće li dirati stanje slobodnih blokova.

- `new` / `with_cfg` / `cfg`: stvaranje bazena te čitanje ili postavljanje strategije.
- `alloc` / `alloc_for`: posudba bloka zadane razreda ili minimalno odgovarajuće veličine; za nulu i prevelike veličine vraća `None`.
- `trim_idle_rss`: prima monotona očitavanja u nanosekundama i pomoću cjelobrojnog eksponencijalno ponderiranog pomičnog prosjeka procjenjuje visoku razinu; uklanja preslikavanje praznih područja stranicama ili izravno odbacuje stalno prisutne stranice, pri čemu oslobađa pohranjena zamrznuta zaglavlja te vraća broj recikliranih jedinica.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: broj aktivnih blokova u jednom razredu veličine ili u svima, broj arena mapiranih straničnih blokova te broj mapiranih bajtova.
- Kloniranje samo povećava broj ručka; pri oslobađanju zadnjeg ručka potpuno prazne zone stranica odmah poništavaju mapiranje; zauzete zone oslobađaju se same kad se vrati zadnji blok.
- `PoolInner` implementira `ReclaimHook`, `on_reclaim` u `BufPoolu` usmjerava se na `trim_idle_rss`; kriterij za `has_reclaim` uskladen je sa stacionarnom maržom `trim_idle_rss`, područja bločev stranica u stacionarnom stanju s već odbačenim rezidentnim stranicama ne računaju se kao oporavljiva, petlja u praznom hodu može dugo spavati.
- `reclaim_weak`: vraća `Weak<dyn ReclaimHook>` vezan uz stanje zajedničkog spremišta. Spona živi zajedno s blokom stranica; pri registraciji oporavne sponde u pogonu nije potrebno zadržavati `Rc<BufPool>` koji postoji isključivo zbog `Weak`.

`PooledBuf` je posuđeni upisiv blok; destruktura, zamrzavanje ili oslobađanje tokena vraćaju blok u zonu stranica.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: vidljiva duljina, veličina bloka, razred i podešavanje duljine.
- `as_slice` / `as_mut_slice` / `set_len`: vidljivi bajtovi i `unsafe` podešavanje duljine.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: neinicijalizirani prikaz cijelog bloka i adresa prvog bajta, neovisno o skraćivanju putem `len`; pozivatelji koji čuvaju headroom/tailroom mogu i kada je `len` nula izravno adresirati bilo koji pomak bez vlastitog pohranjivanja osnovne adrese. `as_uninit_mut` je `unsafe` metoda; pozivatelj mora osigurati da vidljivi prefiks ostane inicijaliziran.
- `open_mut`: Po potrebi proširuje vidljivu duljinu do `offset + need` te vraća upisni rez, pri čemu se preskače višestruko postavljanje na nulu za već potpuno inicijalizirane blokove; tek ako je semantika cijelog bloka prethodno oštećena pisanjem kroz neinicijalizirani pogled, neupisani repni dio po potrebi se postavlja na nulu.
- `freeze`: zamrzava vidljive bajtove u `LocalBuf` i zamjenjuje zaglavlje zaglavljem bloka s prilagodljivim povratnim pozivom za oslobađanje; zaglavlje se preuzima iz spremnika, a vraća i pohranjuje pri uništavanju posljednjeg prikaza – stabilno zamrzavanje i oslobađanje ne zahtijevaju dodjelu. Čak i kada se svi handleovi spremnika oslobode, blok se i dalje vraća u ispravno područje stranicama; prazna vrijednost vraća se izravno.
- Implementira `IoBuf`, `IoBufMut` i `SetLen`; token `PooledRaw` drži cijeli blok.

### Kombinatori

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` i `WriteAtRentExt` automatski su implementirani za sve odgovarajuće tokove; vraćaju nativni `impl Future`, bez boxinga.

- `read_exact`: popunjava raspon `0..buf_cap()`; u prvom prolazu međuspremnik predaje izravno toku, bez omotavanja u `Slice`, i vraća se čim se napuni, dok samo djelomično čitanje ili `Interrupted` ulazi u petlju nastavka prijenosa; kod nultog kapaciteta odmah uspješno završava, a kapacitet veći od `u32::MAX` odbija se prije predaje; ako izvor završi prerano, prijavljuje `UnexpectedEof`, a ako tok smanji međuspremnik, prijavljuje `InvalidData`.
- `write_all`: zapisuje cijeli inicijalizirani prefiks; i u prvom prolazu međuspremnik predaje izravno te se vraća ako se sve zapiše jednim zapisivanjem; ako primatelj ne prihvati niti jedan bajt, prijavljuje `WriteZero`.
- `write_vec_all`: upisuje cijeli vektor prema `total_len`; nakon djelomičnog upisa interni kursor skriva prihvaćene bajtove, sljedeći krug nastavlja s točnog položaja; vraća `(rezultat, broj prihvaćenih bajtova, izvorni vektor)`, pri neuspjehu također daje upisanu prefiksu, pozivatelj na njoj procjenjuje može li se cijeli segment ponovno pokrenuti.
- `write_pair_all`: putem `IoPair`a u jednoj predaji šalje dva segmenta međuspremnika; ako sloj za prijenos odbije raspršeno-sastavljanje pisa s `Unsupported` bez prihvaćanja ijednog bajta, automatski se povlači na dva uzastopna `write_all` poziva i vraća obje međuspravnike nepromijenjene.
- `read_exact_at`: s `&self` kontinuirano čita na zadanoj poziciji od `off`; pomak se pomakne prema naprijed s napretkom; ako se zbroj pomaka izloži `u64` vraća `BufError::OffsetOverflow`.
- `write_all_at`: pomoću `&self` pozicionirano upisuje cijeli inicijalizirani prefiks, omogućujući istodobne upise u međusobno nepreklapajuće segmente na istoj ručki.

Pri pogrešci svake metode međuspremnik se vraća zajedno s pogreškom.

### Upravljano kopiranje

`copy_managed` i `copy_managed_pooled` upisuju u izlazni kraj svaki prozor koji upravljani čitač posudi; prozor se prvo kopira u međuspremnik za pripremu, zatim se `consume` povuče, tek onda se predaje za upis – pa izlazni ne posuđuje prstenasti međuspremnik čitača.

- Oba dijele istu petlju: ponovno se stječe tek kad međuspohrana nije dovoljna za trenutni prozor, u suprotnom se ponovno koristi; prozor se prvo sirovski kopira u međuspohranu pa `set_len`, zatim `consume` povlači iz upotrebe.
- `copy_managed`: u prvom krugu alokira fiksnu 64 KB međuspohranu `LocalBufMut` bez zaglavlja.
- `copy_managed_pooled`: prva rundna iz bazena uzima najmanji blok koji može primiti prozor; kad prozor raste, najviše do `K64`; iznad svih razreda vraća `InvalidInput`; međuspremnik za pripremu dolazi iz bazena, pri neuspjehu ili poništavanju odmah se vraća.
- Oba vraćaju ukupan broj bajtova koje izlazni kraj prihvaća; ako se brojanje izloži `u64` vraća `InvalidData`.

Razlika je samo u izvoru međuspremka za pripremu: prvi samostalno gradi blok na gomili; drugi ponovno koristi blok iz bazena.

### Značajke i kompilacijska ograničenja

Zadano je uključena značajka `std`; nakon isključivanja kompilira se s `#![no_std]` + `alloc`, dostupno na ciljevima bez operativnog sustava poput `aarch64-unknown-none`, `x86_64-unknown-none` itd.

- `default = ["std"]`: zadržava ponašanje domaćina nepromijenjeno.
- `std`: dodaje se samo pretvorba u `std::io::Error` te prosljeđivanje `hio_trait/std` i `thiserror/std`.
- Ovisnost o `libc` na Unixu isključuje zadane značajke, pa je `#![no_std]` gradnja s `--no-default-features` time omogućena.

Bez `std`, `BufError` i dalje se može pretvoriti u `hio_trait::IoError`; ograničena je samo pretvorba u `std::io::Error`. Na bare-metal ciljevima alokacija blokova stranica ide preko `alloc_zeroed` globalnog alocatora, oslobađanje kroz `dealloc`, a `discard_chunk` vraća `false`.

### Pogreške

`BufError` ima tri varijante: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` i `OffsetOverflow { off, delta }`. Pri uključenoj značajci `std` pretvorba u `io::Error` jedinstveno se mapira na `InvalidInput`; pod bilo kojom kombinacijom značajki može se pretvoriti u `hio_trait::IoError`.

## Detalji evaluacije performansi

${ ./bench/detail.md }
