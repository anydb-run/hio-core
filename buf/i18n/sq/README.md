# hio_buf

Shtresa bazë e buferit për kohëzgjatjen hio, ofron ruajtje të përputhur, pamje të ngjeshme, pronësi lokale jo-atomike, pish blloqesh faqeje të përputhur me faqe, si dhe kombinues leximi/shkrimi pa kutizim.

Thirrjet e leximit/shkrimit në stil përfundues, gjatë kohës kur bërthama mban buferin, gjendja e përdoruesit nuk mund të lëjë tregues të ekskluziv, dhe pas kthimit buferi duhet të dorëzohet natyralisht. `hio_buf` i ngriton këto kufizime në lloje: adresa mbetet e qëndrueshme gjatë ciklit të jetës, prania dorëzohet e tërë dhe rindërritet, dështimet ose anulimet nuk lëshojnë ndarje.

## Vlerësimi i performancës

${ ./bench.md }

## Veçori thelbësore

- Dorëzimi nuk lë alias: token-i mban pronësinë e tërë bllokit, gjatë përdorimit nga kerneli nuk ka referenca të varura (dangling).
- Adresa e qëndrueshme: ngarkesa inline ngritet në bllok të përbashkët para se të dorëzohet te kerneli; zhvendosja e token-it nuk e bën të pavlefshme treguesin.
- Pamje e ngjeshur: zhvendosjet ruhen me `u32`, prerjet e përsëritura nuk alokojnë më.
- Numërim jo-atomik: brenda bërthamës së vetme, numri i pronarëve mbanet me numër të zakonshëm, duke u kursyer urdhërat atomikë.
- Pronësi e ndryshueshme e ngjeshme: `LocalBufMut` përdor `Backing` me shenja për të vendosur "ndarje të lartë" dhe "kokë të përbashkët" brenda 32 bajteve, rikthimi i paravancuar nuk kërkon më fushë të veçuar të adresës bazë.
- Ndarje e vetme për ngrirje: `LocalBufMut::with_shared_cap` ndan direkt kokën dhe ngarkesën, pastaj `freeze` thjesht kalon kokën ekzistuese, duke i ruajtur ndarjen e dytë.
- Statistikat e blloqeve aktivë: `BufPool::total_live_block_cnt` përmblodh numrin e blloqeve në përdorim për pesë klasat e madhësisë.
- Zero-copy i pool-uarur: ngrirja vetëm transferon pronësinë; blloqet kthehen kur çlirohet pamja e fundit; kryet ruhen në keshë të pool-it për ripërdorim; ngrirja në gjendje stabile nuk ndan memorie.
- Manet kompakte të pool-uarura: `PooledBuf` dhe `ManagedBuf` janë fikse prej 24 bajtesh; gjatësia dhe niveli, shenja e slot-it shtypen brenda një `u32`.
- Rimëkthimi i hapur: bazuar në nivelin e lartë aktiv, vendoset nëse lirohet mapimi apo hedhen faqet rezidente aty ku janë.
- Unifikimi i madhësisë së faqes: `page_byte` lexon faqen bazë të procesit, `io_align` merr më të madhën midis faqes bazë dhe `ALIGN_4K`, `page_round_up` / `page_round_down` shërbejnë për hartimin e blloqeve faqeje dhe gjerësinë e rikthimit; faqet 16 KiB të Apple Silicon nuk trajtohen si 4 KiB.
- Dështimi nuk e humb buferin: kombinatorët kthejnë gabimin bashkë me buferin.
- Me parazgjedhje `no_std` + `alloc`: kompilon edhe objektat pa sistem operativ, `std` shton vetëm konvertimet e gabimeve të bibliotekës standarde.

## Vendosja e skedarëve

- `src/lib.rs`: eksportimi i moduleve, të gjitha llojet publike importohen nga rrënia e crate-it.
- `src/error.rs`: `BufError` dhe konvertimi në `io::Error`.
- `src/sys.rs`: thirrje sistemike private dhe keshëzim i madhësisë së faqes, tregime faqesh të mëdha, hartim dhe çliqim i blloqeve faqeje, heqje faqesh rezidente.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` dhe `AlignedBuf`.
- `src/slice.rs`: `Slice` dhe vetitë (traits) të zgjerimit për prerje në dy anët e leximit/shkrimit: `IoBufExt`, `IoBufMutExt`.
- `src/local/`：`LocalBuf`, `LocalBufMut` dhe tokët `LocalRaw`, `LocalMutRaw`.
- `src/pool/`：`BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` dhe `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` dhe `ManagedBuf`, për ripërdorim të buferëve të menaxhuar marrjeje nga pasagjat rrjetore; `new` gjatë ndërtimit shqipon `buf_len` në klasë madhësie dhe e keshëzon, `acquire` merr direkt një bllok nga ajo kategoria, dhe raporton mosmbështetje kur kalohet niveli maksimal.
- `src/comb.rs`: katër veti kombinatori, si dhe `copy_managed` dhe `copy_managed_pooled`.
- `examples/buf_basic.rs`: demonstrim i plotë ekzekutueshëm.

## Përdorimi dhe ndërfaqja

```rust
//! Shqilje e thellë e `hio_buf`: ruajtje e përputhur dhe pamje të ngjeshme, pronësi lokale jo-atomike,
//! pish blloqesh faqeje të përputhur me faqe, si dhe kombinues rrjedhësh në mënyrë huazimi,
//! të gjitha drejtuar nga një ekzekutor i thjeshtë me skedar të vetëm mbi transmetim të simuluar me frakta.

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

/// Drejton `fut` deri në përfundim në gërshërinë aktuale.
///
/// Çdo transmetim i simuluar poshtë përfundon pa pritur zgjim, një cikël i zënë mjafton.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Burim fraktash: një `read` i vetëm dorëzon deri në `frag` bajte.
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
    // SIGURIA: Kopjimi në vijë inicializon saktësisht `0..take`, dhe `set_len` publikon të njëjtën interval.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SIGURIA: Që nga `pos` brenda ngarkesës ka `take` bajte të lexueshme,
    // buferi synim mban `buf_cap()` bajte të shkruajshme.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SIGURIA: Kopjimi i mësipërm inicializoi saktësisht `take` bajtet e para.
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

/// Destinacion fraktash: një `write` i vetëm merr deri në `frag` bajte.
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
      // SIGURIA: Pas ndarjes, çdo bufer i vetëmbajtur korrespondon me një hyrje të vlefshme,
      // `take` bie ende brenda intervalit të lexueshëm.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SIGURIA: `raw` është e vetmja token e pambyetur në këtë thirrje.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Burim i menaxhuar: `fill_buf` huazon dritare deri në `frag` bajte.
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
  // Ruajtje e përputhur dhe pamje e ngjeshme. `slice_mut` hap dritare të shkruajshme,
  // `read_exact` e plotëson, `into_inner` kthen pronësinë, pastaj `slice`
  // lexon prefiksin e inicializuar, pa ndarje të dytë.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Dy bufere të vetëmbajtura bashkohen në një vektor shpërndarje-mbledhjeje, për thirrje të vetme.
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

  // Pronësi lokale. Prefiksi i ngrirë dhe fundi i ngrirë ndajnë të njëjtën ndarje,
  // prera s'prodhon kopje, blloku tërhiqet kur bëhet pronar i vetëm.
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

  // Pish blloqesh faqeje. Merret një bllok nga niveli më i vogël i përshtatshëm, plotësohet me lexim fraktash dhe ngrihet pa kopje;
  // te zbërthimi i pamjes së ngrirë blloku kthehet, zonat e lira të blloqeve faqeje zhkartëzohen në rrëzimin e ardhshëm.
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

  // Kombinues në huazim. `read_exact` plotëson burimin e fraktash, `write_all` zbraz destinacionin e fraktash,
  // `copy_managed_pooled` lejon që dritara e lexuesit të menaxhuar të rrjedhëpërpjet blloku të njëjtë të pishuar.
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

Për demonstrim të plotë dhe të ekzekutueshëm, shihni [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Ndërfaqja

### Ruajje e aliguar

Adresa fillestare e `AlignedBuf` është e aliguar sipas `ALIGN_4K` (4096 bajta), struktura zë 24 bajta dhe mund të përdoret për lexim/shkrim të drejtpërdrejtë; ajo mban alokimin e tërë bllokit, mund të lëvizet midis skedave, por nuk ndan bajta të shkruajshme.

- `try_with_cap` / `with_cap`: alokon `cap` bajta, gjatësia e dukshme është zero; kur struktura nuk mund ta përfaqësojë, e para kthen `BufError::CapOverflow`, e dyta panikë.
- `with_zeroed`: alokon `cap` bajta dhe i initializon me zero, gjatësia e dukshme barazohet me kapacitetin.
- `from_slice`: alokon dhe kopjon `src`, gjatësia e dukshme barazohet me gjatësinë e fjetës (slice).
- `cap` / `len` / `is_empty`: kapaciteti, gjatësia e dukshme dhe kontrolli i zboshjes.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adresa e bajtit të parë dhe prefiksi i dukshëm.
- `clear` / `truncate` / `set_len`: fsheh të gjithë bajtët, shkurton, rregullon gjatësinë e dukshme; `set_len` është `unsafe` dhe thirrësi duhet të sigurohet që gjatësia e re të mos e tejkalojë kapacitetin.

Vlera bosh përdor tregues të varur (dangling) me adresë `ALIGN_4K`, slice me gjatësi zero mbetet i ligjshëm; `Deref`, `AsRef` dhe `AsMut` të gjitha tregojnë drejt prefiksit të dukshëm. Token-i `IoBuf` është adresa, kapaciteti dhe gjatësia, `IoBufMut` shto dorëzon tërë kapacitetin te kerneli.

### Pamje e ngjeshur

`Slice<B>` mban `start..end` mbi buferin nënligësor, dy anëzimet shtyhen në `u32`, `Slice<Vec<u8>>` në objekt 64-bit është saktësisht 32 bajte, në objekt 32-bit 20 bajte, prera tjetër s'ndan.

- `Slice::new` / `new_mut`: verifikohen kufijtë sipas prefiksit të inicializuar respektivisht sipas kapacitetit të shkruajshëm; jashtë kufijve kthen `BufError::SliceOutOfBound`, kur zhvendosja e fundit nuk vendoset në `u32` kthen `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: rikthehen ose merrhen me qirasë pronarët, dy të fundit dalin nga pamja.
- `start` / `end` / `range`: zhvendosjet absolute të pamjes në buferin bazë.
- `flatten`: bashkon dy nivele pamjesh në një nivel, anëzimet janë relativisht buferin më të jashtëm.
- `IoBufExt::try_slice` / `slice`: për çdo bufer vetëm-për-lexim pritet pamje, `slice` panikë kur del jashtë kufijve.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: për çdo bufer të shkruajshëm pritet pamje e shkruajshme.

`Slice` implementon `IoBuf`, `IoBufMut` dhe `SetLen`: gjatë zbërthimit, adresa bazë zhvendoset para fillimit të dukshëm, token-i mban alokimin e tërë bllokit, dhe kur rikthehet, e njëjta pamje rikonstruktuar sipas token-it.

### Vektor dyshegmenti

`IoPair<A, B>` është një çift i dy buferëve, fushat janë publike, një thirrje mjafton për të dorëzuar dy segmente.

- `new` / `into_inner`: mbështjellja dhe rikthimi i dy pronarëve.
- `IoVecBuf`: `vec_len` është gjithmonë 2, `total_len` është shuma e dy gjatësive të inicializuara, `into_raw_vec` shkruan deri në dy çarier.
- `IoVecBufMut`: `total_cap` është shuma e dy kapaciteteve, `into_raw_mut_vec` shkruan deri në dy çarier të shkruajshme, `set_vec_len` plotëson fillimisht segmentin e parë dhe pastaj alokon të dytin.

Pas zbërthimit të buferit të parë, guardi mban fillimisht token-in; kur zbërthimi i dytës panikë, guardi e rikthen të parën, as rrjedhje as lirimi i përsëritur.

### Pronësi lokale

`LocalBuf` dhe `LocalBufMut` i përkisnin vetëm një bërthame, numërimi i referencave ruhet në `Cell<u32>`, llojet janë të shënuara as `Send` as `Sync`.

`LocalBuf` ka tre mënyra ruajtjeje: ngarkesa që nuk tejkalojnë `INLINE_CAP` (23 bajte) vendosen brenda vlerës; ngarkesa statike i marrin huaj `&'static [u8]`; ngarkesat më të mëdha vendosen në blloqe të përbashkëta. Blloqet e përbashkëta kanë dy lloje kokash: blloku i zakonshëm vendos 16 bajte `RcShared` dhe ngarkesën në të njëjtin alokim, ndërsa koka e shkëputur `DetachedShared` alokohet veçmas dhe tregon drejt një blloku të zheshëm me madhësi të saktë. Vetëm `LocalBuf` zbaton `Clone`: ngarkesat e inkrujta kopjohen bajte-për-bajte, ngarkesat statike ndahen, ndërsa numri i referencave të blloqeve të përbashkëta rritet me një

`LocalBuf` zbaton `Deref<Target = [u8]>` dhe `AsRef<[u8]>`, ndërsa `LocalBufMut` shton edhe `DerefMut` dhe `AsMut<[u8]>`

- `INLINE_CAP`: kufiri i ngarkesës së inkruajt, konstanta 23
- `new` / `from_static`: vlera bosh nuk alokon, ngarkesa statike nuk kopjohet.
- `copy_from_slice`: kopjon ngarkesën në vlerën inline ose në bllokun e zakonshëm të përbashkët.
- `from_vec`: ngarkesat që nuk e kalojnë `INLINE_CAP` kopjohen inline; ngarkesat më të mëdha marrin drejtpërdrejt në pronësi alokimin e heap-it të `Vec`, pa kopjim dhe pa realokim; vektori bosh trajtohet me kopjim të zakonshëm dhe lirohet vetë.
- `len` / `is_empty` / `as_slice`: bajt të dukshëm.
- `slice`: ngarkesa inline kopjohet si vlerë inline e re; ngarkesa statike dhe blloku i përbashkët ndahen me zero-copy, blloku i përbashkët rritet me një para se treguesi të zhvendoset përpara.
- `split_to` / `split_off`: ndajë bajtat e dukshëm në dy pjesë në pozicionin e caktuar; blloku i përbashkët vetëm shton referencë dhe lëviz treguesin, ngarkesa inline kopjohen në vend.
- `try_into_mut`: ka sukses vetëm kur ngarkesa gjendet në një bllok të zakonshëm të përbashkët ose në një bllok me kokë të ndarë dhe `ref_cnt == 1`; në rastet inline, në ato statike, kur ka ende pronarë të tjerë dhe për blloqet e pool-it, vlera kthehet siç është. Blloku me kokë të ndarë shkëputet gjithashtu nga koka dhe rikthehet në një buffer të shkrueshëm pa kokë duke përdorur adresën bazë dhe kapacitetin origjinal. Në rast suksesi, kur `len > 0`, gjithë pjesa nga `ptr` deri në fund të bllokut është e shkrueshme; kur `len == 0`, prefiksi rikuperohet drejtpërdrejt.

`IoBuf::into_raw` i `LocalBuf` ngarkesën inline jo-zero e rrit fillimisht në bllok të përbashkët, zhvendosja e token-it nuk e bën të pavlefshme adresën e dorëzuar te kerneli; inline bosh kthen adresë të varur me gjatësi zero. Token-i `LocalRaw` mban plotësisht vlerën origjinale, `from_raw` e rikthen direkt.

`LocalBufMut` nuk ka shteg inline dhe nuk implementon `Clone`: `with_cap`, kur `cap > 0`, alokon drejtpërdrejt një bllok të papërpunuar pa kokë me saktësisht `cap` bajte, pa i shtuar asnjë kokë, kështu që një kërkesë prej 4 KiB bie saktësisht në klasën e madhësisë 4 KiB të alokatorit; `cap == 0` nuk alokon, ashtu si `new`. Kur vlera është në pronësi ekskluzive, destruktori liron drejtpërdrejt bllokun e papërpunuar.

- `new` / `with_cap` / `with_shared_cap`: krijojnë vlerë bosh, alokojnë një bllok të zheshëm me saktësisht `cap` bajte, ose alokojnë kokën e përbashkët me ngarkesën njëherësh, për t'u dorëzuar drejtpërdrejt nga `freeze` që ndodh më pas
- `len` / `cap` / `is_empty` / `remaining_mut`: gjatësia e dukshme, kapaciteti, kontrolli i zboshjes dhe mbetje e shkruajshme.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: lexim/shkrim i bajteve të dukshëm dhe rregullim gjatësie, `set_len` është `unsafe`.
- `clear`: i fsheh të gjithë bajtët dhe, kur është pronari i vetëm i bllokut, e shton përsëri në kapacitet prefiksin e liruar në fillim të bllokut; blloku me kokë të ndarë shkëputet njëkohësisht nga koka dhe rikthehet në gjendje pa kokë.
- `reserve`: nuk alokon kur kapaciteti i mbetur mjafton; kur është pronari i vetëm dhe i gjithë blloku ka hapësirë të mjaftueshme, e zhvendos prefiksin përsëri në fillim të bllokut dhe e rikuperon prefiksin; përndryshe alokon një bllok të ri të papërpunuar, kapaciteti i të cilit bëhet maksimumi midis `len + additional`, `GROW_MIN` (64) dhe dyfishit të kapacitetit të vjetër, dhe pastaj kopjon prefiksin.
- `put_slice` / `put_u8`: fillimisht sigurohet hapësira, pastaj shtohet.
- `split_to_frozen` / `freeze`: ngrijnë `at` bajtët e parë ose të gjithë segmentin në një `LocalBuf` vetëm për lexim, që ndan të njëjtin bllok me vlerën e mutueshme, por me intervale që nuk mbivendosen; kur një bllok pa kokë ndahet për herë të parë, i shtohet një kokë e ndarë, ndërsa `freeze`, për ngarkesat që nuk e kalojnë `INLINE_CAP`, zgjedh kopjimin inline dhe liron bllokun e papërpunuar.

`LocalMutRaw` është token-i që dorëzohet te kerneli; `into_raw` i `LocalBufMut` dorëzon prefiksin e dukshëm, `into_raw_mut` dorëzon tërë kapacitetin.

### Madhësia e faqes dhe përputhja

`ALIGN_4K` (4096) është thjesht përputhja minimale për I/O të drejtpërdrejtë, nuk është e barabartë me faqen bazë të bërthamës: faqja bazë e Apple Silicon është 16 KiB, disa arm64 Linux janë 64 KiB. Gjatesia e hartimit të `PageArena`, gjerësia e rikthimit të `discard_range` dhe ofsetet `F_NOCACHE`/shkrim i drejtpërdrejtë të pasagjat duhet të llogariten sipas faqes bazë.

- `page_byte`: faqja bazë e procesit aktual, në Unix shqipet me `sysconf(_SC_PAGESIZE)`; me `feature = "std"` përdoret `OnceLock` për keshëzim vetëm një herë, në ndërtimet `no_std + alloc` çdo pyetje lexohet pa `OnceLock`; Windows, Miri dhe baremetal bien te `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`, I/O i drejtpërdrejtë dhe transferimet pa keshëzim në nivel deskriptori përdoren me këtë granularitet.
- `page_round_up` / `page_round_down`: gjatësia rrumbullakohet lart/pas në faqe bazë të plota; në mbipopim të rrumbullakimit lart, ngrohët te `usize::MAX`, dhe kur kërkohet ndarje, verifikimi i vendosjes e refizon ende.
- `PageArena`: `try_new` rrumbullakon kapacitetin lart në faqe bazë të plota, `len` është gjithmonë shumëfish i numrit të faqes bazë; `discard_range` tërhiqet vetëm brenda në faqe bazë të plota, intervali i faqesh nuk dëmton të dhënat e nënfaqeve që mbijetojnë ende.

### Baza e bllokeve faqesh

`SizeClass` është pesë klasa madhesh bllokesh, `CLASS_CNT` është 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` është përkatësisht 1, 2, 4, 16 dhe 64 KB.
- `block_per_arena`: tre klasat e para kanë 64 blloka për arena faqe bllokesh, `K16` ka 32 blloka, `K64` ka 16 blloka.
- `arena_byte_len`: madhësia bllokut shumëzuar me numrin e bllokeve, gjithmonë shumëfish i 4KB.
- `for_size`: klasa minimale që e mban atë madhësi, zero ose më shumë se 64 KB kthen `None`.

`PoolCfg` përshkruan strategjinë e rimëkthimit, `new` me paraprike nuk mban arena faqe bllokesh, rimëkthimi ndodh vetëm pas dy tikesh hapur në vazhdimësi.

- `with_min_keep_arena` / `min_keep_arena`: numri minimal i arenavë faqe bllokesh që ruhen kur klasa është hapur (idle).
- `with_idle_tick_min` / `idle_tick_min`: sa tike hapur në vazhdimësi para se të lejojmë rimëkthimin.

`BufPool` mban brenda një bërthame të vetme pesë kategori zonash bllok-faqesh, ku çdo zonë bllok-faqesh mapohet drejtpërdrejt nga kerneli; gjendja e blloqeve ngjeshët në bitmap-e `u64`: bitët e disponueshmërisë për 64 zonat e para bllok-faqesh janë inline në bucket, ndërsa bitët për zonat e mëtejshme vendosen në bitmap-in plotësues. Alokimi dhe kthimi janë shtigje të nxehta inline; gjatë kthimit, biti i disponueshmërisë shkruhet vetëm kur një zonë bllok-faqesh kalon nga plotësisht e zënë në gjendje me blloqe të lira, ndërsa në rastet e tjera bitmap-i nuk preket. Gjendja e bucket-it vendoset në `UnsafeCell`; çdo operacion merr vetëm një herë një huazim ekskluziv brenda të njëjtës thirrje dhe e përfundon atë menjëherë, kështu që nuk lindin konflikte huazimi dhe nuk paguhet kostoja e kontrolleve në kohë ekzekutimi të `RefCell`; `handle_cnt` vendoset si fusha e parë e strukturës dhe ndan linjën e parë të cache-it me numëruesin e `Rc` dhe fushat e nxehta të bucket-it të parë, ndaj shtegu i kthimit e lexon atë së pari dhe pastaj vendos nëse do të prekë gjendjen e blloqeve të lira.

- `new` / `with_cfg` / `cfg`: krijohet baza dhe lexohet ose ceket strategjia.
- `alloc` / `alloc_for`: huazohet bllok nga klasa e caktuar ose klasa minimale që e mban madhësinë, e dyta kthen `None` për zero dhe madhësi të tejuara.
- `trim_idle_rss`: merr vlera monotone në nanosekonda, vlerëson nivelin e lartë me mesatare lëvizëse të peshuar me eksponentë të plotë, heq hartimin e zonave të faqeve të pastra ose i hedh në vend faqet e qëndrueshme, ndërkohë që çliron kryet e ngrira të keshëzuara; kthen numrin e rikuperuar.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: blloqe aktive në një nivel ose në të gjitha, rajonet e blloqeve të faqeve të mapuara dhe numri i bajteve të mapuara
- Klonimi vetëm rrit numrin e handle-eve; kur handle-i i fundit lirohet, arenat faqe bllokesh plotësisht hapur lirohen nga mapimi menjëherë, arenat e mbushura lirohen vetë kur blloku i fundit kthehet.
- `PoolInner` implementon `ReclaimHook`, `on_reclaim` i `BufPool` përcjell drejt `trim_idle_rss`; kriteri i `has_reclaim` përputhet me marzhin e qëndrueshmërisë së `trim_idle_rss`, zonat e blloqeve të faqeve që ruhen në gjendje të qëndrueshme dhe ku faqet e qëndrueshme janë hedhur nuk llogariten të rikuperueshme, cikli i lirë mund të fjetë gjatë.
- `reclaim_weak`: kthen `Weak<dyn ReclaimHook>` të lidhur me gjendjen e përbashkët të pishit. Kançi jeton me zonën e blloqeve faqeje, kur drejtuesi regjistron kançin e rikthimit nuk duhet ruajtur një `Rc<BufPool>` ekzistues vetëm për `Weak`.

`PooledBuf` është bllok i huazuar i shkruajshëm, destruktimi, ngeca ose lirimi i token-it e kthen bllokin te arena e faqeve bllokesh.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: gjatësia e dukshme, madhësia e bllokut, klasa dhe rregullim gjatësie.
- `as_slice` / `as_mut_slice` / `set_len`: bajt të dukshëm dhe rregullim i gjatësisë `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: pamje e pa-inicializuar e të gjithë bllokut dhe adresa e bajtit të parë, pa u ndikuar nga shkurtimi i `len`; thirrësit që ruajnë headroom/tailroom mund të adresojnë drejtpërdrejt çdo zhvendosje edhe kur `len` është zero, pa pasur nevojë të keshëzojnë vetë adresën bazë. `as_uninit_mut` është metodë `unsafe` dhe thirrësi duhet të sigurohet që prefiksi i dukshëm të mbetet i inicializuar.
- `open_mut`: zgjeron sipas nevojës gjatësinë e dukshme në `offset + need` dhe kthen një slice të shkruajtshëm, duke anashkaluar zerozimin e përsëritur të blloqeve që janë inicializuar tashmë si blloqe të plota; vetëm kur semantika e bllokut të plotë është prishur më parë përmes një pamjeje të painicializuar, plotëson sipas nevojës me zero zonën e pashkruar në fund.
- `freeze`: ngrin bajtët e dukshëm në një `LocalBuf` dhe zëvendëson kryen me një krye blloku që ka një kthim të personalizuar; kreu merret nga keshja e pool-it, kthehet dhe keshëzohet kur pamja e fundit çlirohet; as ngrirja as çlirimi në gjendje stabile nuk ndajnë memorie. Edhe nëse të gjitha manetë e pool-it çlirohen, blloku kthehet në zonën e duhur të faqeve; vlerat e lira kthehen drejtpërdrejt.
- Implementon `IoBuf`, `IoBufMut` dhe `SetLen`; token-i `PooledRaw` mban tërë bllokin.

### Kombinatorët

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` dhe `WriteAtRentExt` implementohen automatikisht për të gjitha rrjedhat përkatëse, kthejnë `impl Future` native, pa boxing.

- `read_exact`: mbush `0..buf_cap()`; në kalimin e parë ia dorëzon buffer-in drejtpërdrejt rrjedhës, pa e mbështjellë me `Slice`, dhe kthehet sapo të mbushet; vetëm një lexim i pjesshëm ose `Interrupted` e çon në ciklin e vazhdimit të leximit. Kapaciteti zero jep sukses drejtpërdrejt, ndërsa kapaciteti mbi `u32::MAX` refuzohet para dorëzimit; nëse burimi përfundon para kohe raportohet `UnexpectedEof`, ndërsa nëse rrjedha e zvogëlon buffer-in raportohet `InvalidData`.
- `write_all`: shkruan të gjithë prefiksin e inicializuar; edhe në kalimin e parë buffer-i dorëzohet drejtpërdrejt dhe, nëse shkruhet i gjithi me një herë, kthehet; nëse marrësi nuk pranon asnjë bajt, raportohet `WriteZero`.
- `write_vec_all`: shkruan tërë vektorin sipas `total_len`, pas shkruajt pjeshm, kursori i brendshëm fsheh bajtet e pranuar, raundi tjetër vazhdon nga pozicioni i duhur; kthen `(rezultati, numri i bajteve të pranuar, vektori origjinal)`, dështimi jep gjithashtu prefiksin e shkruar, thirrësi vlerëson nëse mund ta rishkruajë tërësinë.
- `write_pair_all`: përmes `IoPair` dorëzon njëherësh dy segmente tamponi; nëse shtresa e transmetimit nuk pranon asnjë bajt dhe refuzon shkrimin e shpërndarë–përqendrues me `Unsupported`, kthehet automatikisht në dy thirrje të njëpasnjëshme `write_all` dhe i kthen të paprekur të dyja tamponët.
- `read_exact_at`: lexim i vazhdueshëm me pozicion me `&self` që fillon nga `off`, zhvendosja zhvendoset me progresin; kur shuma e zhvendosjeve tejet `u64` raportohet `BufError::OffsetOverflow`.
- `write_all_at`: me `&self` lokalizon dhe shkruan të gjithë prefiksin e inicializuar, duke lejuar shkrime paralele në segmente të palëpruara mbi të njëjtën handle

Kur ndonjë metodë gabon, buferi kthehet bashkë me gabimin.

### Kopjim i administruar

`copy_managed` dhe `copy_managed_pooled` e shkruajnë çdo dritare të huazuar nga lexuesi i administruar te ana e shkrimit; dritara fillimisht kopjohet në hapësirën kalimtare, pastaj `consume` e pensionon, dhe vetëm atëherë dorëzohet shkrimi, prandaj shkrimi nuk e huazon buferin unazor të lexuesit.

- Të dyja përdorin të njëjtin cikël: mbajtja kalimtare rimerr vetëm kur kapaciteti s'mjafton për dritaren aktuale, përndryshe ripërdoret; dritara fillimisht kopjohet e papërpunuar te mbajtja dhe `set_len`, pastaj `consume` e pensionon.
- `copy_managed`: raundi i parë ndan 64 KB fiks `LocalBufMut` pa kokë si mbajtje kalimtare.
- `copy_managed_pooled`: radhi i parë merr nga baza bllokin minimal që e mban madhësinë e dritares, kur dritara zgjehet ngrihet deri te `K64`, tejet të gjitha klasat raportohet `InvalidInput`; blloku kalimtar vjen nga baza, dështim ose anulim kthehet direkt.
- Të dytë kthejnë numrin total të bajteve të pranuar nga ana e shkrimit, kur numërimi tejet `u64` raportohet `InvalidData`.

Dallimi mes tyre është vetëm burimi i hapësirës kalimtare: e para ndërton bllok heap vetë, e dyta ripërdor blloqe nga baza.

### Karakteristika dhe porta e kompilimit

Me parazgjedhje aktivizohet `std`; kur mbyllet, kompilon me `#![no_std]` + `alloc`, i përdorshëm për objekte pa sistem operativ si `aarch64-unknown-none`, `x86_64-unknown-none`.

- `default = ["std"]`: mban sjelljen e mikpritësit të pandryshuar.
- `std`: shton vetëm shndërrimin në `std::io::Error` dhe përcjelljen e `hio_trait/std` dhe `thiserror/std`.
- Varësia `libc` e Unix mbyll karakteristikat e parazgjedhjes, ndërtimi `#![no_std]` me `--no-default-features` është kështu i përdorshëm.

Pa `std`, `BufError` ende konvertohet te `hio_trait::IoError`, vetëm konvertimi te `std::io::Error` portohet. Ndarja e blloqeve faqeje për objekte baremetal kalon nga `alloc_zeroed` e ndarësit global, çliqimi kalon nga `dealloc`, `discard_chunk` kthen `false`.

### Gabimet

`BufError` ka tre variante: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` dhe `OffsetOverflow { off, delta }`. Kur `std` është aktivizuar, konvertimi te `io::Error` hartohet në `InvalidInput`; me çdo kombinim karakteristikash mund të konvertohet te `hio_trait::IoError`.

## Detajet e vlerësimit të performancës

${ ./bench/detail.md }
