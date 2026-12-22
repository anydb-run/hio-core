# hio_buf

hio darbības laika buferu pamatne, kas viendkodola notikumu ciklam nodrošina izlīdzinātu uzglabāšanu, kompaktus skatus, neatomārus lokālus īpašniekus, lappušu izlīdzinātu lappušu bloku rezervuāru un no iepakojšanas atbrīvotus lasīšanas-rakstīšanas kombinētājus.

Pabeigta veida lasīšanas-rakstīšanas izsaukumos, kamēr kodols tur buferi, lietotāja režīmā nedrīkst palikt ekskluzīvi rādītāji, un pēc atgriešanas buferis jāatgriež nemainīgā veidā. `hio_buf` fiksē šos ierobežojumus kā tipus: adrese dzīves ciklā ir stabila, īpašumtiesības tiek pilnībā pārsniegtas un atjaunotas, neizdošanās vai atcelšana neizraisa atlaižu noplūdi.

## Veiktspējas novērtējums

${ ./bench.md }

## Galvenās īpašības

- Pārdošana neatstāj aliasus: žetons tur visa bloka īpašumu, kodola lietošanas laikā nav karajošu atsaucešu.
- Stabila adrese: iekļautā slodze pirms nodošanas kodolam tiek pacelta kopīgā blokā, žetona pārvietošana neiznīcina rādinātāju.
- Kompakts skats: nobīdes tiek saglabātas `u32`, atkārtota sadalīšana neprasa piešķiršanu.
- Neatomāri skaitītāji: viendatā ar parastiem veseliem skaitļiem tiek uzturēts īpašnieku skaits, izvairoties no atomārām komandām.
- Kompakts maināms īpašnieks: `LocalBufMut` ar marķētu `Backing` ieliek "kailu atlaide" un "koplietošo galvuku" 32 baitu ietvarā; priekšējās robežas atpakaļņemšana vairs neprasa atsevišķu pamatadreses lauku.
- Vienas atlaides saspraudes: `LocalBufMut::with_shared_cap` tieši atlaista galvuku un slodzi, pēc tam `freeze` tikai pārsniedz esošo galvuku, izlaižot otro atlaide.
- Aktīvo bloku statistika: `BufPool::total_live_block_cnt` apkopo piecu izmēra klašu aktīvo bloku skaitu.
- Pūļa nulles kopēšanas režīms: iesaldēšana vienīgi pārvieto īpašumtiesības; bloks tiek atgriezts, kad tiek atbrīvots pēdējais skats, galviņa tiek kešota pūlī un atkārtoti izmantota; stabilā režīmā iesaldēšana neizraisa atmiņas piešķiršanu.
- Kompakti pūļa rokturi: `PooledBuf` un `ManagedBuf` aizņem fiksēti 24 baitus; garums, līmenis un slota marķieris tiek iepakoti vienā `u32`.
- Brīvo atgūšana: saskaņā ar aktīvo augsto līmeni tiek lemts, vai atcelt attēlojumu, vai uz vietas izmest mērāmo lappusi.
- Lappušu izmēra vienādāšana: `page_byte` lasa procesa pamatlappušu, `io_align` ņem lielāko no pamatlappušu un `ALIGN_4K`, `page_round_up` / `page_round_down` izmanto lappušu bloku kartēšanai un atpakaļņemšanas pārsniedzumam; Apple Silicon 16 KiB lappušu netiek uzskatītas par 4 KiB.
- Kļūda nezaudē buferi: kombinētājs atdod kļūdu kopā ar buferi.
- Pēc nokludināšanas `no_std` + `alloc`: kompilējam pat bez operētājsistēmas mērķa, `std` tikai pievieno standarta bibliotēkas kļūdu pārrakstīšanu.

## Failu izkārtojums

- `src/lib.rs`: moduļu eksports, visi publiski tipi importēti no crate saknes.
- `src/error.rs`: `BufError` un pārvēršana uz `io::Error`.
- `src/sys.rs`: privātas sistēmas izsaukumi un lappušu izmēra kešatmiņa, lielā lappuša norāde, lappušu bloku kartēšana un atlaišana, pastāvīgo lappušu atmetšana.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` un `AlignedBuf`.
- `src/slice.rs`: `Slice` un lasīšanas/rakstīšanas puses sadalīšanas paplašinājuma īpašības `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` un tokeni `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` un `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` un `ManagedBuf`, tīkla aizmugres daļas pārvaldīto saņemšanas buferu atkārtota lietošana; `new` konstruējot analizē `buf_len` izmēra klasē un kešatmiņo, `acquire` tieši izmanto šo klasi, pārsniedzot maksimālo klasi, ziņo par neatbalstītu.
- `src/comb.rs`: četri kombinētāju īpašumi, kā arī `copy_managed` un `copy_managed_pooled`.
- `examples/buf_basic.rs`: pilns darbojošs demonstrējums.

## Lietošana un saskarne

```rust
//! `hio_buf` kodola apskate: izlīdzināta uzglabāšana un kompakti skati, neatomāri lokālie īpašnieki,
//! lappušu izlīdzināta lappušu bloku rezerve, kā arī aizdevuma tipa straumes kombinētāji,
//! viss apdzīvots ar vienkāršu vienfaila izpildītāju uz fragmentāciju simulētās pārsūtīšanas.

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

/// Pašreizējā šķēlenī novada `fut` līdz pabeigšanai.
///
/// Katrs apakšā esošais simulētais pārsūtījums beidzas negaidot pamodināšanu — viena aizsteigas cilpa ir pietiekama.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmenta avots: viena `read` izdod ne vairāk kā `frag` baitus.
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
    // DROŠĪBA: zemāk redzamā kopēšana precīzi inicializē diapazonu `0..take`, un `set_len` publicē to pašu diapazonu.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // Drošība: no slodzes `pos` ir `take` lasāmi baiti,
    // mērķa buferis satur `buf_cap()` rakstāmus baitus.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // Drošība: augstāk minētā kopija precīzi inicializēja pirmos `take` baitus.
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

/// Fragmenta galamērķis: viena `write` saņem ne vairāk kā `frag` baitus.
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
      // Drošība: sadalīšanai katrs paša buferis atbilst derīgam tabulas ierakstam,
      // `take` joprojām atrodas šajā lasāmajā intervālā.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // Drošība: `raw` ir vienīgais atzīme, kuru šajā izsaukumā neatjaunoja.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Pārvaldīto avotu: `fill_buf` aizdod logu ar ne vairāk kā `frag` baitiem.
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
  // Izlīdzināta uzglabāšana un kompakti skati. `slice_mut` atver rakstāmo logu,
  // `read_exact` to piepilda, `into_inner` atgriež īpašnieku, pēc tam `slice`
  // izlasa inicializēto priekšpusi bez atkārtotas atlaides.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Divi paša buferi tiek apvienoti vienā izkliedētās sakopas vektorā, ko izmanto vienā izsaukumā.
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

  // Lokāls īpašnieks. Sasprauda priekšpusa un sasprauds galss daļa kopā izmanto to pašu atlaide,
  // griežumi neizraisa kopēšanu, bloks tiek atgriezts, kļūstot par vienīgo īpašnieku.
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

  // Lappušu bloku rezervuārs. Paņem mazāko piemērotās klases bloku, piepilda ar fragmentu lasīšanu un saspraud bez kopēšanas;
  // sasprauda skata iznīcināšana atgriež bloku, brīvo lappušu bloku apgabalu nākamajā apgriezienā tiek atkartēts.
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

  // Aizdevuma tipa kombinētājs. `read_exact` piepilda fragmenta avotu, `write_all` iztukšo fragmenta galamērķi,
  // `copy_managed_pooled` ļauj pārvaldītā lasītāja logam plūst caur to pašu rezervēto bloku.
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

Pilnu darbojošos demonstrējumu skatiet [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Saskarne

### Izlīdzināta glabāšana

`AlignedBuf` sākuma adrese ir izlīdzināta pēc `ALIGN_4K` (4096 baitiem), struktūra aizņem 24 baitus, paredzēta tiešai lasīšanai/rakstīšanai; tā ekskluzīvi tur visu piešķirto bloku, to var pārvietot starp datu, bet rakstāmos baitus nedeļ.

- `try_with_cap` / `with_cap`: piešķir `cap` baitus, redzamais garums ir nulle; ja izkārtojums to nespēj izteikt, pirmā atgriež `BufError::CapOverflow`, otrā panikā.
- `with_zeroed`: piešķir `cap` baitus un nulles inicializē, redzamais garums ir vienāds ar kapacitāti.
- `from_slice`: piešķir un kopē `src`, redzamais garums ir vienāds ar sagriežuma garumu.
- `cap` / `len` / `is_empty`: kapacitāte, redzamais garums un tukšuma pārbaude.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: pirmā bāta adrese un redzamais prefikss.
- `clear` / `truncate` / `set_len`: slēpj visus baitus, apgriež garumu, pielāgo redzamo garumu; `set_len` ir `unsafe`, un izsaukējam jānodrošina, ka jaunais garums nepārsniedz ietilpību.

Tukša vērtība izmanto karajo rādinātāju ar adresi `ALIGN_4K`, nulle garuma sagriezums joprojām ir derīgs; `Deref`, `AsRef` un `AsMut` visi norāda uz redzamo prefiksu. `IoBuf` žetons ir adrese, kapacitāte un garums, `IoBufMut` kodolam nodo arī visu kapacitāti.

### Kompakts skats

`Slice<B>` saglabā `start..end` uz apakšējā bufera, divas nobīdes tiek saspiegtas `u32` formātā, `Slice<Vec<u8>>` 64 bitu mērķī ir tieši 32 baiti, 32 bitu mērķī 20 baiti, atkārtots griežums nenotiek.

- `Slice::new` / `new_mut`: atbilstoši inicializētajam prefiksam un rakstāmajai kapacitātei pārbauda diapazonu; ārpus robežām atgriež `BufError::SliceOutOfBound`, ja beigu nobīde neiet `u32`, atgriež `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: atgriezt vai aizizmantot īpašnieku, pēdējie divi iziet no skata.
- `start` / `end` / `range`: skata absolūtās nobīdes apakšējā bufērā.
- `flatten`: divu slāņu skati tiek apvienoti vienā, nobīdes ir attiecībā pret ārējo buferi.
- `IoBufExt::try_slice` / `slice`: katram lasāmajam buferim izveidot skatu, `slice` ārpus robežām panikā.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: katram rakstāmajam buferim izveidot rakstāmo skatu.

`Slice` īsteno `IoBuf`, `IoBufMut` un `SetLen`: sadalīšanas laikā apakšējā adrese tiek pārcelta uz redzamo sākumu, žetons tur visu piešķirto bloku, atjaunošanas laikā pēc žetona tiek atjaunots tas pats skats.

### Divu segmentu vektors

`IoPair<A, B>` ir divu buferu pāris, lauki ir publiski, viena izsaukumā var iesniegt divus segmentus.

- `new` / `into_inner`: apvalks un divu īpašnieku atgriešana.
- `IoVecBuf`: `vec_len` vienmēr ir 2, `total_len` ir divu inicializēto garumu summa, `into_raw_vec` raksta ne vairāk kā divas ierakstvienas.
- `IoVecBufMut`: `total_cap` ir divu kapacitāšu summa, `into_raw_mut_vec` raksta ne vairāk kā divas rakstāmas ierakstvienas, `set_vec_len` vispirms aizpilda pirmo segmentu, pēc tam sadala otro.

Sadalot pirmo buferi, sargs vispirms tur žetonu, ja otra sadalīšana panikā, sargs atjauno pirmo, neiznīcinot un neatbrīvojot divreiz.

### Lokāls īpašnieks

`LocalBuf` un `LocalBufMut` pieder tikai vienam datumam, atsauce skaitītājs glabāts `Cell<u32>`, tips marķēts kā ne `Send` un ne `Sync`.

`LocalBuf` ir trīs uzglabāšanas veidi: apjomi, kas nepārsniedz `INLINE_CAP` (23 baitus), tiek uzglabāti vērtības iekšpusē; statiskais apjoms izlieto `&'static [u8]`; lielāki apjomi tiek ievietoti kopīgajā blokā. Kopīgajam blokam ir divu veidu virsraksti: parastajā blokā 16 baitu `RcShared` un apjoms tiek ievietoti tajā pašā piešķīrumā, atdalītais virsraksts `DetachedShared` tiek piešķirts atsevišķi, norādot uz precīza izmēra neapstrādātu bloku. Tikai `LocalBuf` realizē `Clone`: iekšējais apjoms tiek kopēts bajts-pēc-baitas, statiskais apjoms tiek koplietots, kopīgajam blokam atsaču skaitlis pieaug par vienu.

`LocalBuf` realizē `Deref<Target = [u8]>` un `AsRef<[u8]>`, `LocalBufMut` papildus pievieno `DerefMut` un `AsMut<[u8]>`.

- `INLINE_CAP`: iekšējā apjoma augšējā robeža, konstante 23.
- `new` / `from_static`: tukša vērtība neprasa piešķiršanu, statiskā slodze netiek kopota.
- `copy_from_slice`: slodzi kopīo iebūvētajā vērtībā vai parstajā koplietošanas blokā.
- `from_vec`: slodzes, kas nepārsniedz `INLINE_CAP`, tiek kopīgas iebūvēti; lielākās slodzes tieši pārņem `Vec` kaudzes piešķīrumu — ne kopīo, ne pārsniedz; tukšais vektors tiek apstrādāts kā parasta kopīšana un pats atbrīvojas.
- `len` / `is_empty` / `as_slice`: redzamie baiti.
- `slice`: iekļautā slodze tiek kopota jaunā iekļautajā vērtībā; statiskā un kopīgā bloka slodze tiek dalīta bez kopēšanas, kopīgais bloks vispirms tiek pievienots, pēc tam pārcelts rādinātājs.
- `split_to` / `split_off`: norādītajā vietā sadalīt redzamos baitus divās daļās, kopīgais bloks tikai pievieno atsauces un pārvieto rādinātāju, iekļautā slodze tiek kopota uz vietas.
- `try_into_mut`: ir veiksmīgs tikai tad, ja slodze ir parstais koplietošanas bloks vai atdalītās galviņas bloks un `ref_cnt == 1`; iebūvētās, statiskās, tādas, kurām joprojām ir citi īpašnieki, kā arī puša bloki tiek atgriezti nemainīti. Atdalītās galviņas bloks vienlaikus atdalās no galviņas un tiek atjaunots kā galviņas bez rakstāmais buferis saskaņā ar sākotnējo bāzes adresi un kapacitāti. Veiksmīga gadījumā `len > 0` no `ptr` līdz bloka beigām ir rakstāms, `len == 0` tieši atgriež prefiksu.

`LocalBuf` `IoBuf::into_raw` pirms žetona pārvietošanas pacel nulle iekļauto slodzi kopīgajā blokā, rādinātājs, kas nodots kodolam, netiek iznīcināts; tukša iekļautā atgriež nulle garuma karajo adresi. Žetons `LocalRaw` pilnībā satur sākotnējo vērtību, `from_raw` tieši atgriež.

`LocalBufMut` nav iebūvēta ceļa un neimplementē `Clone`: `with_cap` pie `cap > 0` tieši piešķir precīzi `cap` baitu neapstrādātu bloku bez galviņas, nepiesakar nevienu galviņu, tādēļ 4 KiB pieprasījums precīzi trāpa piešķirēja 4 KiB izmēra klasē; `cap == 0` tāpat kā `new` nekas nepiešķir. Ekskluzīvā iznīcināšana tieši atbrīvo neapstrādāto bloku.

- `new` / `with_cap` / `with_shared_cap`: izveido tukšu vērtību, piešķir tieši `cap` baitu neapstrādātu bloku, vai vienreizēji piešķir kopīgo virsrakstu un apjomu, sekojošajam `freeze` tieši pārņemot.
- `len` / `cap` / `is_empty` / `remaining_mut`: redzamais garums, kapacitāte, tukšuma pārbaude un atlikušais rakstāmais.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: redzamo baitu lasīšana/rakstīšana un garuma korekcija, `set_len` ir `unsafe`.
- `clear`: noslēpj visus baitus un, ja tas ir vienīgais īpašnieks, tukšo prefiksu pie bloka sākuma atgriež kapacitātē; atdalītās galviņas bloks vienlaikus atdalās no galviņas un tiek atjaunots kā galviņas bez stāvoklis.
- `reserve`: ja atlikušā kapacitāte ir pietiekama, nekas nepiešķir; ja tas ir vienīgais īpašnieks un viss bloks ir pietiekams, prefiksu pārvieto pie bloka sākuma un atgriež prefiksu; citādi piešķir jaunu neapstrādātu bloku, kapacitāte ir maksimālā no `len + additional`, `GROW_MIN` (64) un divkāršās vecās kapacitātes, pēc tam kopīo prefiksu.
- `put_slice` / `put_u8`: vispirms nodrošina vietu, pēc tam pievieno.
- `split_to_frozen` / `freeze`: saslēdz pirmos `at` baitus vai visu segmentu kā nolasāmu `LocalBuf`, koplieto to pašu bloku ar mainīgo vērtību, un diapazoni nekļūst; neapstrādāts bloks pirmo reizi, kad tiek koplietots, papildina ar atdalīto galviņu, `freeze` slodzēm, kas nepārsniedz `INLINE_CAP`, pāriet uz iebūvēto kopīšanu un atbrīvo neapstrādāto bloku.

`LocalMutRaw` ir žetons, kas nodots kodolam; `LocalBufMut` `into_raw` nodo tā redzamo prefiksu, `into_raw_mut` nodo visu kapacitāti.

### Lappušu izmērs un izlīdzināšana

`ALIGN_4K` (4096) ir tikai tiešās I/O minimālā izlīdzināšana, kas nav vienāda ar kodola pamatlappušu: Apple Silicon pamatlappuse ir 16 KiB, daļēji arm64 Linux — 64 KiB. `PageArena` kartēšanas garumam, `discard_range` atpakaļņemšanas pārsniedzumam un aizmugres daļas `F_NOCACHE`/tiešās rakstīšanas nobīdei visiem jāaprēķina pēc pamatlappušu.

- `page_byte`: pašreizējā procesa pamatlappuse; Unix to nosaka `sysconf(_SC_PAGESIZE)`; ar `feature = "std"` izmanto `OnceLock`, lai kešatmiņotu tikai vienu reizi, `no_std + alloc` katra reizi vaicā, neizmantojot `OnceLock`; Windows, Miri un kailais mērķis atgriežas pie `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())` — tiešai I/O un aprakstītāja līmeņa kešatmiņas bez pārsūtījumiem vienoti izmanto šo graudu.
- `page_round_up` / `page_round_down`: garums tiek noapaļots uz augšu/uz leju pilnā pamatlappuse; uz augšu noapaļojot pārplūdu, piesātināšana līdz `usize::MAX`, atlaide joprojām tiek noraidīta ar izkārtojuma pārbaudi.
- `PageArena`: `try_new` kapacitāti noapaļo uz augšu pilnā pamatlappuse, `len` vienmēr ir pamatlappušu daudzkārtīgs; `discard_range` iekšā saraujas tikai pilnā pamatlappuse, lappušu pārsniedze nekļūdīgi neskar vēl dzīvo apakšlappušu datus.

### Lappuses bloku pulciņš

`SizeClass` ir piecu līmeņu bloku lielumi, `CLASS_CNT` ir 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` attiecīgi ir 1, 2, 4, 16 un 64 KB.
- `block_per_arena`: pirmie trīs līmeņi katrā arenas ir 64 bloki, `K16` ir 32 bloki, `K64` ir 16 bloki.
- `arena_byte_len`: bloka lielums reizināts ar bloku skaitu, vienmēr ir 4 KB veselais daudzkāršojums.
- `for_size`: mazākais līmenis, kas var saturēt šo izmēru, nulle vai vairāk par 64 KB atgriež `None`.

`PoolCfg` apraksta atgūšanas stratēģiju, `new` noklusējumā neatstāj arenas, atgūta tikai pēc diviem secīgi tukšiem takšiem.

- `with_min_keep_arena` / `min_keep_arena`: minimālais tukšo arenas skaits katrā līmenī.
- `with_idle_tick_min` / `idle_tick_min`: cik secīgi tukšie takši pirms atļaujamas atgūšanas.

`BufPool` vienā kodolī satur piecu līmeņu lapu bloku zonas, katru lapu bloku zonu tieši kartē no kodola, bloku stāvoklis tiek saspiests `u64` bitkartē: pirmo 64 lapu bloku zonu pieejamības biti ir iebūvēti kaudzē, pārējie tiek novietoti papildu bitkartē. Piešķiršana un atgriešana ir iebūvēti karstie ceļi; atgriešanas laikā pieejamības bits tiek rakstīts tikai tad, ja lapu bloku zona pāriet no pilnas uz tādu, kur ir tukši bloki, pārējās situācijās bitkarte netiek skarta. Kaudzes stāvoklis tiek uzglabāts `UnsafeCell`, katrā darbā vienā un tajā pašā izsaukumā tiek ņemts tikai viens ekskluzīvs aizguvis un tas tūliņ beidzas, ne rodas aizguvis konflikts, ne arī maksā par `RefCell` izpildes laika pārbaudēm; `handle_cnt` tiek novietots struktūras pirmajā laukā, koplieto pirmo kešrindu ar `Rc` skaitītāju un pirmās kaudzes karstajiem laukiem, atgriešanas ceļš vispirms to izlasa, pēc tam nosaka, vai skart tukšo stāvokli.

- `new` / `with_cfg` / `cfg`: izveidot pulciņu un lasīt vai iestatīt stratēģiju.
- `alloc` / `alloc_for`: izmantot norādīto līmeņa vai mazāko derīgā izmēra bloku, pēdējais nullei un pārāk lieliem izmēriem atgriež `None`.
- `trim_idle_rss`: saņem monotono nanosekunžu rādījumu un, izmantojot veselu skaitļu eksponenciāli svērtu kustīgo vidējo, novērtē augsto ūdens līmeni; atceļ tukšo lapu bloku apgabalu kartējumu vai lokāli izmet pastāvīgās lapas, vienlaikus atbrīvojot kešoto iesaldēto galviņu, un atgriež atgūto vienību skaitu.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktīvo bloku, kartēto lapu apgabalu un kartēto baitu skaits vienā līmenī vai kopumā.
- Klonēšana tikai pievieno roktāvu skaitītāju; pēdējā roktāva atbrīvošanas laikā pilnīgi tukšas arenas tiek nekavējoties attēlošanas atceltas, aizņemtās arenas tiek atbrīvotas, kad atgriež pēdējo bloku.
- `PoolInner` implementē `ReclaimHook`, `BufPool` `on_reclaim` pārsūta uz `trim_idle_rss`; `has_reclaim` kritērijs atbilst `trim_idle_rss` pastāvīgā režimā saglabātajam rezervē; pastāvīgajā režimā saglabātie un jau atceltie rezidento lapu bloku apgabali netiek uzskatīti par atgūstamiem, tukšgaitas cikls var ilgu laiku gulēt.
- `reclaim_weak`: atgriež koplietoša rezerves stāvoklim saistošu `Weak<dyn ReclaimHook>`. Hook pastāv līdz lappušu bloku apgabalam, reģistrējot atgūšanas hooku, nav nepieciešams turēt `Rc<BufPool>`, kas eksistē tikai `Weak` dēļ.

`PooledBuf` ir izmantots rakstāmais bloks, dekonstruēšana, sasaldēšana vai žetona atbrīvošana atgriež bloku atpakaļ arenā.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: redzamais garums, bloka lielums, līmenis un garuma korekcija.
- `as_slice` / `as_mut_slice` / `set_len`: redzamie baiti un `unsafe` garuma korekcija.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: visa bloka neinitializēts skats un pirmā baita adrese, kas nav pakļauts `len` apgriešanai; izsaukēji, kuri saglabā headroom/tailroom, pat tad, ja `len` ir nulle, var tieši adresēt jebkuru ofsetu, nevis pašiem kešot bāzes adresi. `as_uninit_mut` ir `unsafe` metode, un izsaukējam jānodrošina, ka redzamais prefikss paliek inicializēts.
- `open_mut`: pēc vajadzības paparina redzamo garumu līdz `offset + need` un atgriež rakstāmu šķēlienu, izlaižot atkārtotu nulļošanu pilnībā inicializētiem blokiem; pēc vajadzības nulleina nerakstīto reģiona galu tikai tad, ja iepriekš, rakstot caur neinitializētu skatu, tika bojāta visa bloka semantika.
- `freeze`: iesaldē redzamos baitus kā `LocalBuf`, nomainot galviņu pret bloka galviņu ar pielāgotu atbrīvošanas atgriezenisko saiti; galviņa tiek ņemta no pūļa keša, un, kad pēdējais skats tiek dekonstruēts, tā tiek atgriezta un atkal kešota; stabilā režīmā ne iesaldēšana, ne atbrīvošana neizraisa atmiņas piešķiršanu. Pat ja visi pūļa rokturi ir atbrīvoti, bloks joprojām tiek atgriezts pareizajā lapu bloku apgabalā, bet null vērtība tiek atgriezta tieši.
- Īsteno `IoBuf`, `IoBufMut` un `SetLen`; žetons `PooledRaw` tur visu bloku.

### Kombinētāji

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` un `WriteAtRentExt` automātiski īstenojami visām atbilstošām plūsmām, atgriežot natīvus `impl Future`, bez kastēšanas.

- `read_exact`: aizpilda `0..buf_cap()`; pirmajā kārā buferi tieši nodod plūksmai, neieviež `Slice`, pilnīgi aizpildītu gadījumā tieši atgriežas, tikai daļēja lasīšana vai `Interrupted` ieiet turpinājuma ciklā; kapacitāte nulle tieši ir veiksmīga, pārsniedzot `u32::MAX` tiek noraidīts pirms nodošanas; avota priekšlaicīga beiga ziņo `UnexpectedEof`, plūksma, kas samazina buferi, ziņo `InvalidData`.
- `write_all`: raksta visu inicializēto prefiksu; pirmajā kārā tāpat tieši nodod buferi, pilnībā uzrakstīts gadījumā tieši atgriežas; saņēmējs, kas neuzņem nevienu baitu, ziņo `WriteZero`.
- `write_vec_all`: pēc `total_len` uzraksta visu vektoru; daļējas rakstīšanas gadījumā iekšējais kursors slēp pieņemtos baitus, nākamajā ritā turpina no pareizās pozīcijas; atgriež `(rezultāts, pieņemto baitu skaits, oriģinālais vektors)`, kļūdu gadījumā dod rakstīto priekšpusi, izsaukējs ar to nosaka, vai var atkārtoti nospēlēt visu.
- `write_pair_all`: ar `IoPair` vienā reģistrā iesniedz divu bufera segmentu; ja pārraides kārta neuzņem nevienu bīti un ar `Unsupported` noraida izkliedēt-savākt rakstīšanu, automātiski pāriet uz divām secīgām `write_all`, un abas buferu atgriež nemainītas.
- `read_exact_at`: ar `&self` no `off` sekojoši adresēta lasīšana, nobīde pārvietojas ar progresu; nobīžu summa, kas pārsniedz `u64`, raksta `BufError::OffsetOverflow`.
- `write_all_at`: ar `&self` norādot pozīciju un rakstot visu inicializēto prefiksu, atļaujot paralēlu rakstīšanu nepārklājošos segmentos uz viena un tā paša roktura.

Katra metodes kļūdas gadījumā buferis tiek atgriezts kopā ar kļūdu.

### Pārvaldīta kopēšana

`copy_managed` un `copy_managed_pooled` kopēj pārvaldītā lasītāja katru izmantoto logu uz rakstītāju, logs vispirms tiek kopots uz starpproduktu, pēc tam `consume` atcelts, un tikai tad nodots rakstīšanai, tādējādi rakstīšana nelietoj lasītāja cikliskā buferi.

- Abi kopā izmanto to pašu ciklu: pagaidu bufera kapacitāte tiek pārcelti tikai jauna loga gadījumā, citā gadījumā tiek atkārtoti izmantots; logs vispirms tiek neizmainīti kopēts pagaidu bufērī ar `set_len`, pēc tam `consume` izslēdz.
- `copy_managed`: pirmajā ritā atlaista fiksēta 64 KB bez galviņa `LocalBufMut` pagaidu buferis.
- `copy_managed_pooled`: pirmajā kārtā no pulciņa ņem mazāko derīgo bloku logs izmēram, logs izaugot, līdz `K64`, visus līmeņus pārsniedzot raksta `InvalidInput`; starpprodukta bloks nāk no pulciņa, kļūdas vai atcelšanas gadījumā tiek atgriezts tieši.
- Abi atgriež kopējo rakstītāja pieņemto baitu skaitu, skaitīšanas pārsniegums `u64` raksta `InvalidData`.

Abu atšķirība ir tikai starpprodukta avots: pirmais pats izveido kļājs bloku, otrs lieto pulciņa bloku.

### Funkcijas un kompilācijas vadīšana

Pēc nokludināšanas ieslēgts `std`; izslēdzot, kompilē ar `#![no_std]` + `alloc`, izmantojams `aarch64-unknown-none`, `x86_64-unknown-none` un citos bez operētājsistēmas mērķos.

- `default = ["std"]`: saglabā saimnieka uzvedību nemainīgu.
- `std`: tiek pievienota tikai `std::io::Error` konvertēšana, kā arī `hio_trait/std` un `thiserror/std` caurlaides funkcionalitāte.
- Unix `libc` atkarība izslēdz nokludinātās funkcijas, `--no-default-features` `#![no_std]` būvs tādēļ ir pieejams.

Bez `std` `BufError` joprojām var pārrakstīt uz `hio_trait::IoError`, tikai `std::io::Error` pārrakstīšana tiek vadīta. Kailā mērķa lappušu bloku atlaide iet caur globālā atbrīvoja `alloc_zeroed`, atlaišana iet caur `dealloc`, `discard_chunk` atgriež `false`.

### Kļūdas

`BufError` trīs varianti: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` un `OffsetOverflow { off, delta }`. Ar `std` iespējots, pārrakstīšana uz `io::Error` vienoti atbilst `InvalidInput`; ar jebkuru funkciju kombināciju var pārrakstīt uz `hio_trait::IoError`.

## Snieguma izvērtēšanas sīkratījums

${ ./bench/detail.md }
