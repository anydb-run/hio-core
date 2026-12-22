# hio_buf

Temeljna plastična plasti hio poganjalnika – zagotavlja poravnano shranjevanje, stisnjene pogoste, neatomarne lokalne lastnike, stranično poravnanih straničnih blokov in kombinatorje za branje/zapisovanje brez pakiranja za enojnojedrnog dogodkovnega kroga.

Pri dokončujočih klicih za branje/zapisovanje medtem, ko jedro drži platično, uporabniško stanje ne sme puščati izključnih kazalcev; po vrnitvi se platično vrne v prvotnem stanju. `hio_buf` te omejitve utrdi v tip: naslov je stabilen v celotni življenjski dobi, lastnost se celotno predajo in znova gradijo, ob neuspehu ali preklicu ne pride do utekanja razporedb.

## Preizkušanje zmogljivosti

${ ./bench.md }

## Ključne lastnosti

- Predaja brez aliasanja: žeton drži lastništvo celotnega bloka, med uporabo v jedru ni visečih referenc.
- Stabilen naslov: vgrajeno naložbo se pred predajo jedru dvigne v skupni blok, premik žetona ne neveljavi kazalca.
- Kompaktni pogled: odmiki se shranijo v `u32`, ponovno rezanje ne dodeljuje več.
- Neatomska števcija: v enojedru se število lastnikov vzdržuje s navadnimi celimi števili, brez atomskih ukazov.
- Stisnjeno spremenljiv lastnik: `LocalBufMut` z označenim `Backing` stisne »golo razporeb« in »skupno glavo« v 32 bajta; ponovna uporaba sprednjega roba več ne zahteva ločenega polja za osnovni naslov.
- Zamrzovanje z eno samo razporeb: `LocalBufMut::with_shared_cap` neposredno razporedi glavo in obremenitev, nato `freeze` samo prenese že obstoječo glavo, kar izogne drugi razporebi.
- Statistika aktivnih blokov: `BufPool::total_live_block_cnt` sešteje število v uporabi blokov po petih vrstah velikosti.
- Bazenski zero-copy: zamrznitev zgolj prenese lastništvo, blok se vrne, ko se sprosti zadnji pogled, glava pa se ponovno uporabi iz predpomnilnika v bazenu; v stabilnem stanju zamrznitev ne zahteva alokacije.
- Kompaktni bazenski ročaji: `PooledBuf` in `ManagedBuf` imata fiksno 24 bajtov, dolžina ter oznaki stopnje in režnja pa sta stisnjeni v en `u32`.
- Počistitev neaktivnega: po aktivni vrhunski oznaki se odloči, ali se sprostí preslikava ali na mestu odpade rezidentna stran.
- Poenotenje velikosti strani: `page_byte` prebere osnovo stranjo procesa, `io_align` vzame večjo vrednost med osnovo stranjo in `ALIGN_4K`, `page_round_up` / `page_round_down` se uporabljata za mapiranje straničnih blokov in razpon ponovne uporabe; 16 KiB strani Apple Silicon ne bo napačno obravnavana kot 4 KiB.
- Napaka ne izgubi medpomnilnika: kombinator vrne napako in medpomnilnik skupaj.
- Privzeto `no_std` + `alloc`: prevodi se tudi na cilje brez operacijskega sistema, `std` doda samo pretvorbe napak knjižnice.

## Razporeditev datotek

- `src/lib.rs`: izvoz modula, vse javne tipe se uvozi iz korena crate.
- `src/error.rs`: `BufError` in pretvorba v `io::Error`.
- `src/sys.rs`: zasebni klici sistema in predpomnilnik velikosti strani, namigi za velike strani, mapiranje in sproščanje straničnih blokov, zavrnitev trajnih strani.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` in `AlignedBuf`.
- `src/slice.rs`: `Slice` ter razširitveni lastnosti za rezanje na obeh straneh branja in pisanja `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` in žetoni `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` in `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` in `ManagedBuf`, za ponovno uporabo upravljanega prejema platice mrežnega zadnjega konca; `new` ob gradnji razčisti `buf_len` v vrsto velikosti in predpomni, `acquire` neposredno izposodi blok te vrste, ob presežku največje vrste poroča, da ni podprto.
- `src/comb.rs`: štiri kombinatorske lastnosti ter `copy_managed` in `copy_managed_pooled`.
- `examples/buf_basic.rs`: popoln izvedljiv demo.

## Uporaba in vmesnik

```rust
//! Pregled jedra `hio_buf`: poravnano shranjevanje in stisnjene pogoste, neatomarni lokalni lastniki,
//! stranično poravnanih straničnih blokov ter izposojalni tokovni kombinatorji,
//! vse poganja preprost enodatotečni izvajalec na simulanem prenosu z odlomki.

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

/// V tekočem niti poganja `fut` do konca.
///
/// Vsak od spodnjih simuliranih prenosov konča brez čakanja na prebuditev – zadošča ena sama vrteča se zanka.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Vir odlomkov: en sam `read` izda največ `frag` bajtov.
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
    // VARNOST: Spodnje kopiranje natančno inicializira `0..take`, `set_len` pa objavi isti obseg.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // VARNOST: od `pos` v obremenitvi je na voljo `take` berljivih bajtov,
    // ciljna platična drži `buf_cap()` pisljivih bajtov.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // VARNOST: zgoraj opisano kopiranje natanko inicializira prvih `take` bajtov.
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

/// Cilj odlomkov: en sam `write` sprejme največ `frag` bajtov.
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
      // VARNOST: po razcepu vsaka lastna platična ustreza veljavni postavki,
      // `take` še vedno pade v tisti berljiv razpon.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // VARNOST: `raw` je edini žeton, ki ga ta klic ni vrnil v prvotno stanje.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Upravljanje vira: `fill_buf` izposodi okno do največ `frag` bajtov.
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
  // Poravnano shranjevanje in stisnjene pogoste. `slice_mut` odpre pisljivo okno,
  // `read_exact` ga napolni, `into_inner` vrne lastnika, nato `slice`
  // prebere inicializirano prednost in ne razporedi drugič.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Dve lastni platici združita v en sam razpršen zbirni vektor za en klic.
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

  // Lokalni lastnik. Zamrznjena prednost in zamrznjeno rep delita isto razporeb,
  // rezanje ne povzroči kopiranja, blok se prevzame, ko postane edini lastnik.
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

  // Stranični blok. Vzemi najmanjšo primerno vrsto, napolni z branjem odlomkov in zamrzni brez kopiranja;
  // ob uničenju zamrznjene pogoste se blok vrne, prazne stranične bloke pa se odmapirajo ob naslednjem rezanju.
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

  // Izposojalni kombinatorji. `read_exact` napolni vir odlomkov, `write_all` izprazni cilj odlomkov,
  // `copy_managed_pooled` omogoči oknu upravljanega bralnika, da poteka skozi isti bazenski blok.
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

Celoten delujoč prikaz je na voljo v [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Vmesnik

### Poravnano shranjevanje

Začetni naslov `AlignedBuf` je poravnan po `ALIGN_4K` (4096 bajtov), struktura zaseda 24 bajtov in služi za neposredno branje in pisanje; izključno lasti celotno dodelitev, se lahko premika med nitmi, a ne deli zapisljivih bajtov.

- `try_with_cap` / `with_cap`: dodelita `cap` bajtov, vidna dolžina je nič; če postavitev ne more biti predstavljena, prvi vrne `BufError::CapOverflow`, drugi pa povzroči paniko.
- `with_zeroed`: dodeli `cap` bajtov in jih ničelno inicializira, vidna dolžina je enaka kapaciteti.
- `from_slice`: dodeli in kopira `src`, vidna dolžina je enaka dolžini seka.
- `cap` / `len` / `is_empty`: kapaciteta, vidna dolžina in preverjanje praznosti.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: naslov prvega bajta in vidni prefiks.
- `clear` / `truncate` / `set_len`: skrije vse bite, skrajša in prilagodi vidno dolžino; `set_len` je `unsafe`, zato mora klicatelj zagotoviti, da nova dolžina ne preseže kapacitete.

Prazna vrednost uporablja viseči kazalec z naslovom `ALIGN_4K`, sek ničelne dolžine je še vedno veljaven; `Deref`, `AsRef` in `AsMut` kažejo na vidni prefiks. Žeton `IoBuf` je naslov, kapaciteta in dolžina, `IoBufMut` pa dodatno vroči celotno kapaciteto jedru.

### Kompaktni pogled

`Slice<B>` nad osnovno platlico shrani `start..end`, oba zamika stisnjena v `u32`; `Slice<Vec<u8>>` na 64-bitnem cilju natanko 32 bajta, na 32-bitnem cilju 20 bajtov; ponovno razrez ne razporedi.

- `Slice::new` / `new_mut`: območje preverita glede na inicializiran prefiks oziroma zapisljivo kapaciteto; izven meja vrne `BufError::SliceOutOfBound`, če končni odmik ne stane v `u32`, pa `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: vzamete ali pobotate lastnika, zadnja dva prekineta pogled.
- `start` / `end` / `range`: absolutna odma v osnovnem medpomnilniku.
- `flatten`: združi dve plasti pogoste v eno, zamiki so relativni zunanji platici.
- `IoBufExt::try_slice` / `slice`: za vsak medpomnilnik samo za branje izreže pogled, `slice` povzroči paniko ob izpadu iz meja.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: za vsak zapisljiv medpomnilnik izreže zapisljiv pogled.

`Slice` implementira `IoBuf`, `IoBufMut` in `SetLen`: pri razredu se osnovni naslov premakne na začetek vidnega dela, žeton drži celotno dodelitev, ob obnovi pa se iz žetona ponovno sestavi isti pogled.

### Dvojni vektor

`IoPair<A, B>` je dvojec dveh medpomnikov, polja so javna, en klic omogoči oddajo dveh odsekov.

- `new` / `into_inner`: ovoji oziroma povrni dva lastnika.
- `IoVecBuf`: `vec_len` je vedno 2, `total_len` je vsota dveh inicializiranih dolžin, `into_raw_vec` zapiše največ dve stavki.
- `IoVecBufMut`: `total_cap` je vsota dveh kapacitet, `into_raw_mut_vec` zapiše največ dve zapisljivi stavki, `set_vec_len` najprej napolni prvi odsek, nato pa dodeli drugi.

Po razredu prvega medpomnika žeton najprej drži stražar, če panika razredu drugega, stražar prvi povrne v prvotno stanje – ne razpluta in ne sprosti dvakrat.

### Lokalno lastništvo

`LocalBuf` in `LocalBufMut` pripadajo samo enemu jedru, števec referenc je v `Cell<u32>`, tip pa je označen kot niti `Send` niti `Sync`.

`LocalBuf` ima tri načine shranjevanja: obremenitve, ki ne presegajo `INLINE_CAP` (23 bajtov), se shranijo neposredno v vrednost; statične obremenitve posodbi `&'static [u8]`; večje obremenitve se dajo v skupne bloke. Skupni bloki imajo dve vrsti glave: običajni blok postavi 16 bajtov `RcShared` in obremenitev v isto dodelitev; ločena glava `DetachedShared` je ločeno dodeljena in kaže na surov blok točne velikosti. Samo `LocalBuf` implementira `Clone`: vgrajene obremenitve se kopirajo bajt za bajtom, statične obremenitve so skupne, referenčno število skupnega bloka pa se poveča za eno.

`LocalBuf` implementira `Deref<Target = [u8]>` in `AsRef<[u8]>`; `LocalBufMut` pa doda še `DerefMut` in `AsMut<[u8]>`.

- `INLINE_CAP`: zgornja meja vgrajene obremenitve, konstanta 23.
- `new` / `from_static`: prazna vrednost ne dodeljuje, statična naložba se ne kopira.
- `copy_from_slice`: kopira obremenitev v vgrajeno vrednost ali v navadni skupni blok.
- `from_vec`: obremenitve, ki ne presegajo `INLINE_CAP`, se kopirajo vgrajeno; večje obremenitve pa neposredno prevzamejo podpisno alokacijo `Vec` brez kopičenja in brez ponovne alokacije; prazen vektor se obravnava kot navadno kopičenje in se samostojno sprosti.
- `len` / `is_empty` / `as_slice`: vidni bite.
- `slice`: vgrajena naložba se kopira v novo vgrajeno vrednost; statična in skupni blok se delita brez kopiranja, skupnemu bloku se najprej poveča števec, nato pa se kazalec premakne naprej.
- `split_to` / `split_off`: na določeni točki razdeli vidne bite na dva dela, skupni blok samo poveča referenco in premakne kazalec, vgrajena naložba se kopira na mestu.
- `try_into_mut`: uspešna le, ko je obremenitev v navadnem skupnem bloku ali v bloku z ločeno glavo in `ref_cnt == 1`; vgrajene, statične, obremenitve, ki imajo še druge lastnike, ter bazenski bloki se vrnejo nespremenjene. Bloki z ločeno glavo hkrati odtrgajo glavo in se po izvirnem baznem naslovu in kapaciteti obnovijo kot zapisljivi brezglavi pufer. Ob uspehu je ob `len > 0` celoten obseg od `ptr` do konca bloka zapisljiv, ob `len == 0` pa se glavi del neposredno sprosti.

`IoBuf::into_raw` za `LocalBuf` nespremenjeno vgrajeno naložbo najprej dvigne v skupni blok, premik žetona ne neveljavi naslova, ki se vroči jedru; prazna vgrajena naložba vrne viseči naslov z ničelno dolžino. Žeton `LocalRaw` v celoti drži izvirno vrednost, `from_raw` pa jo neposredno vrne.

`LocalBufMut` nima vgrajenega poteka in ne implementira `Clone`: `with_cap` ob `cap > 0` neposredno alokira točno `cap` bajtov gola brezglava blok, brez kakršnekoli glave, zato zahteva 4 KiB točno zadane velikostni razred alokatorja 4 KiB; `cap == 0` enako kot `new` ničesar ne alokira. Ekskluzivni destruktor gola blok neposredno sprosti.

- `new` / `with_cap` / `with_shared_cap`: ustvari prazno vrednost, dodeli surov blok točno `cap` bajtov ali pa v eni dodelitvi skupno glavo in obremenitev, da naslednji `freeze` neposredno prevzame.
- `len` / `cap` / `is_empty` / `remaining_mut`: vidna dolžina, kapaciteta, preverjanje praznosti in preostanek zapisljivega.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: branje in pisanje vidnih bajtov ter prilagajanje dolžine, `set_len` je `unsafe`.
- `clear`: skrije vse bajte in, če je edini lastnik, vrne glavi del bloka nazaj v kapaciteto; bloki z ločeno glavo hkrati odtrgajo glavo in se obnovijo v brezglavo stanje.
- `reserve`: kadar je preostala kapaciteta zadostna, se ničesar ne alokira; če je edini lastnik in celoten blok zadošča, se glavi del premakne nazaj na začetek bloka in se sprosti; sicer se alokira nov gola blok, kapaciteta pa je največja vrednost med `len + additional`, `GROW_MIN` (64) in podvojitvijo stare kapacitete, nato se kopira glavi del.
- `put_slice` / `put_u8`: najprej zagotovi prostor, nato doda.
- `split_to_frozen` / `freeze`: prve `at` bajte ali celotno območje zamrznje v le-lastniški `LocalBuf`, ki z mutabilno vrednostjo deli isti blok z neprekrivajočim se obsegom; brezglavi bloki pri prvem deljenju dobijo ločeno glavo, `freeze` pa za obremenitve, ki ne presegajo `INLINE_CAP`, preklopi na vgrajeno kopičenje in sprosto gola blok.

`LocalMutRaw` je žeton, ki se vroči jedru; `into_raw` za `LocalBufMut` vroči vidni prefiks, `into_raw_mut` pa celotno kapaciteto.

### Velikost strani in poravnavanje

`ALIGN_4K` (4096) je le najmanjše poravnavanje za neposredni I/O in ni enako osnovni strani jedra: osnova strani Apple Silicon je 16 KiB, na nekaterih arm64 Linux sistemih 64 KiB. Dolžina mapiranja v `PageArena`, razpon ponovne uporabe v `discard_range` in zamiki `F_NOCACHE`/neposrednega pisanja na zadnjem koncu morajo biti izračunani glede na osnovo strani.

- `page_byte`: osnova tekočega procesa, na Unixu določena s `sysconf(_SC_PAGESIZE)`; z `feature = "std"` se s `OnceLock` predpomni le enkrat, v gradnji `no_std + alloc` se vsakič vpraša brez `OnceLock`; za Windows, Miri in golo strojno opremo se povrne `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`, za neposredni I/O in prenos na ravni deskriptorja brez predpomnjenja se uporablja enotna ta zrnatost.
- `page_round_up` / `page_round_down`: dolžino zaokrogli navzgor/navzdol na celo osnovo strani; pri preteku pri zaokroglem navzgor se nasiči na `usize::MAX`, ob potrebi po razporebi pa ga zavrže preverjanje postavka.
- `PageArena`: `try_new` zmogost zaokrogli navzgor na celo osnovo strani, `len` je vedno celoštevilni večkratnik osnove strani; `discard_range` se samo skrči navznoter na celo osnovo strani, razpon, ki presega stran, ne poškoduje še živih podstranskih podatkov.

### Pool blokov strani

`SizeClass` je pet razredov velikosti blokov, `CLASS_CNT` znaša 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` znaša 1, 2, 4, 16 oziroma 64 KB.
- `block_per_arena`: prve tri razredi imajo po 64 blokov na predel, `K16` 32 blokov, `K64` pa 16 blokov.
- `arena_byte_len`: velikost bloka pomnožena s številom blokov, vedno celostni večkratnik 4 KB.
- `for_size`: najmanjši razred, ki lahko vsebova to velikost, nič ali nad 64 KB vrne `None`.

`PoolCfg` opisuje strategijo počiščenja, `new` privzeto ne zadrži predelov, sprostitev pa se zgodi šele po dveh zaporednih neaktivnih taktnih.

- `with_min_keep_arena` / `min_keep_arena`: najmanjše število predelov, ki se za vsak razred zadrži ob neaktivnosti.
- `with_idle_tick_min` / `idle_tick_min`: koliko zaporednih neaktivnih taktnih je preden je sprostitev dovoljena.

`BufPool` v eni jedri hrani pet razredov slabov, vsak slab se neposredno presliči iz jedra; stanje blokov se stisne v `u64` bitmapo: razpoložljive biti prvih 64 slabov so vgrajene v vedru, preostale pa v dopolnilni bitmapi. Razdeljevanje in vračanje sta vgrajene vroče poti; ob vračanju se razpoložljivi biti zapišejo le, ko slab preide iz popolnoma zapolnjenega v stanje s prostim blokom, sicer se bitmapi ne dotika. Stanje vedra je v `UnsafeCell`, vsaka operacija ga v isti klici enkrat vzame ekskluzivno in takoj konča, s čimer se izognemo konfliktom posodb in plačilu `RefCell`-ovih runtime preverjanj; `handle_cnt` je v prvem polju strukture, skupaj s `Rc`-ovim števcem in vročimi polji prvega vedra deli prvo predpomnilniško vrstico, pot vračanja ga najprej prebere in šele potem odloči, ali se dotakne prostih stanj.

- `new` / `with_cfg` / `cfg`: ustvari pool in prebere oziroma nastavi strategijo.
- `alloc` / `alloc_for`: izposodi blok določenega razreda oziroma najmanjšega razreda, ki vsebova dan velikost, slednji za nič in preveliko velikost vrne `None`.
- `trim_idle_rss`: sprejme monotono odčitano vrednost v ns in z celoštevilsko eksponentno uteženo premikajočo se povprečnico oceni visoko raven; razveže preslikave praznih območij strani ali lokalno zavrže stalne strani, obenem sprosti predpomnjene zamrznjene glave in vrne število obnovljenih enot.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: število aktivnih blokov ene ali vseh ravni, dodeljena polja za strani in število dodeljenih bajtov.
- Kloniranje samo poveča število ročnic; ob sprostitvi zadnje ročnice se povsem neaktivni predeli takoj sprostijo iz preslikave, zasedeni predeli pa se sprostijo ob vrnitvi zadnjega bloka.
- `PoolInner` implementira `ReclaimHook`, `on_reclaim` v `BufPool` posreduje klic v `trim_idle_rss`; kriterij za `has_reclaim` se ujema s statično rezervo `trim_idle_rss` – statično zadržani in že odvrženi rezidentni bloki strani se ne štejejo za povrnljive, zato prosti krog lahko dolgo spi.
- `reclaim_weak`: vrne `Weak<dyn ReclaimHook>`, vezanega na skupno stanje bazena. Kljukica živi skupaj s straničnim blokom, pri registraciji kljuke za prevzem v gonilniku ni treba ohranjati `Rc<BufPool>` le zato, da bi podprl `Weak`.

`PooledBuf` je izposojen zapisljiv blok, uničenje, zamrznitev ali sprostitev žetona vrne blok v predel.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: vidna dolžina, velikost bloka, razred in prilagajanje dolžine.
- `as_slice` / `as_mut_slice` / `set_len`: vidni bite in `unsafe` prilagajanje dolžine.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: neinicializiran pogled na cel blok ter naslov prvega bajta, ne glede na `len`; klicatelji, ki ohranjajo headroom/tailroom, lahko tudi pri `len` = 0 neposredno naslovijo poljubni pomik, ne da bi morali sami predpomniti osnovni naslov. `as_uninit_mut` je metoda `unsafe`, zato mora klicatelj zagotoviti, da ostane vidna prednja oznaka inicializirana.
- `open_mut`: Po potrebi razširi vidno dolžino do `offset + need` in vrne spremenljivni rez, preskoči podvojeno ničljenje blokov, ki so že v celoti inicializirani; samo če je bila semantika celotnega bloka prej uničena prek neinicializiranega pogleda, po potrebi dopolni z ničlami koncno nezapisano območje.
- `freeze`: zamrzne vidne bite v `LocalBuf` in glavo zamenja z glavo bloka s poljubno povratno funkcijo za sproščanje; glava se vzame iz predpomnilnika bazena, ob uničenju zadnjega pogleda pa se vrne in znova predpomni — v stabilnem stanju zamrznitev in sproščanje ne zahtevata alokacije. Tudi če se sprostijo vsi bazenski ročaji, se blok vrne v pravilno območje strani; prazna vrednost se vrne neposredno.
- Implementira `IoBuf`, `IoBufMut` in `SetLen`; žeton `PooledRaw` drži celoten blok.

### Kombinaterji

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` in `WriteAtRentExt` so samodejno implementirani za vse ustrezne tokove, vrnejo izvirni `impl Future`, brez pakiranja.

- `read_exact`: napolni obseg `0..buf_cap()`; v prvi začetni krog neposredno preda pufer toku, brez ovija `Slice`, napolnjenega se takoj vrne, le delno branje ali `Interrupted` vstopi v krog nadaljevanja; kapaciteta nič se takoj uspešno vrne, nad `u32::MAX` pa se zavrže pred predajo; če vir predčasno konča, se vrne `UnexpectedEof`, če tok pufer zmanjša, pa `InvalidData`.
- `write_all`: izpiše celoten inicializiran glavi del; v prvi začetni krog se pufer prav tako neposredno preda, enkratno zapisovanje se takoj vrne; če prejemnik ne sprejme nobenega bajta, se vrne `WriteZero`.
- `write_vec_all`: zapiše celoten vektor po `total_len`, po delnem zapisu notranji kazalec skrije sprejete bajte, naslednji krog se nadaljuje s pravilne točke; vrne `(rezultat, število sprejetih bajtov, izvirni vektor)`, ob neuspehu prav tako vrne že napisano prednost, klicatelj pa na podlagi tega odloči, ali je mogoče ponoviti celoten odsek.
- `write_pair_all`: prek `IoPair` v eni operaciji odda dva odseka medpomnilnika; če transportni sloj ni sprejel nobenih bytov in zavrne razpršeno-zbirno pisanje z `Unsupported`, se samodejno preide na dva zaporedna klica `write_all`, obe medpomnilniški plošči pa se vrneta nespremenjeni.
- `read_exact_at`: s `&self` neprekinjeno branje na določeni lokaciji od `off`, odmik se s postopkom pomika naprej; če seštevek odmikov preseže `u64`, poroča `BufError::OffsetOverflow`.
- `write_all_at`: s `&self` zapiše celotno inicializirano predpono na določenem položaju; omogoča hkratno pisanje v odseke, ki se med seboj ne prekrivajo, na istem kazalniki.

Ob napaki se medpomnilnik v vsaki metodi vrne skupaj z napako.

### Upravljano kopiranje

`copy_managed` in `copy_managed_pooled` zapišeta okno, ki ga voden beralec vsakokrat izposodi, v izstopni tok; okno se najprej kopira v medpomnik, nato se `consume` umakne, šele nato se odda pisanje, zato izstopni tok ne posoja obročnega medpomnika bralcu.

- Oba delita isto zanko: ponovno pridobivanje začasnega skladišča šele, ko njegova zmogost ne zadošča tekočemu oknu, sicer se ponovno uporabi; okno se najprej neposredno skopira v začasno skladišče in `set_len`, nato `consume` umakne.
- `copy_managed`: prvi krog razporedi fiksno 64 KB `LocalBufMut` brez glave kot začasno skladišče.
- `copy_managed_pooled`: prva zanka iz poola izbere najmanjši blok, ki vsebova velikost okna, ko okno raste, najvišji do `K64`, nad vse razrede pa poroča `InvalidInput`; medpomnilni blok prihaja iz poola, ob napaki ali preklicu se neposredno vrne.
- Oba vrneta skupno število bajtov, ki jih je sprejel izstopni tok, če seštevek preseže `u64`, poroča `InvalidData`.

Razlika med njima je samo v viru medpomnika: prvi sam dodeli skladiščni blok, drugi ponovno uporabi blok iz poola.

### Lastnosti in kontrola prevoda

Privzeto je vključen `std`; po izklopu se prevaja z `#![no_std]` + `alloc`, kar omogoča uporabo na ciljih brez operacijskega sistema, npr. `aarch64-unknown-none`, `x86_64-unknown-none` itd.

- `default = ["std"]`: ohrani vedenje gostitelja nespremenjeno.
- `std`: doda zgolj pretvorbo v `std::io::Error` ter prosojno prenaša `hio_trait/std` in `thiserror/std`.
- Odvisnost `libc` na Unixu ima izklopljene privzete lastnosti, zato je gradnja `#![no_std]` z `--no-default-features` razpoložljiva.

Brez `std` se `BufError` še vedno pretvori v `hio_trait::IoError`, krmiljena je samo pretvorba v `std::io::Error`. Razporeba straničnih blokov na golih strojih poteka skozi `alloc_zeroed` globalnega razporebnika, sproščanje skozi `dealloc`, `discard_chunk` pa vrne `false`.

### Napake

`BufError` ima tri variante: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` in `OffsetOverflow { off, delta }`. Ko je omogočen `std`, se pretvorba v `io::Error` enotno preslika na `InvalidInput`; v poljubni kombinaciji lastnosti se lahko pretvori v `hio_trait::IoError`.

## Podrobnosti ocenjevanja zmogljivosti

${ ./bench/detail.md }
