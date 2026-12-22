# hio_buf

Grunnlagstæra fyrir búffur í hio-keyrslumótinu, veitir samstillta geymslu, þéttar sérsýnir, óatómískar staðbundnar eigurskipulög, síðusamstillta síðublokkpotta og pakklausar les-/skrifasamhverfingu.

Fullbunaðir les-/skrifaköll krefjast þess að kerfisþátturinn skili ekki einkasýni eftir sig meðan kjarninn heldur á búffunni, og búffan skal skilað í sömu stöðu eftir endurgjörð. `hio_buf` festir þessi takmarkanir í tegundir: slóð er stöðug í allan líftíma, eigur er skiluð heild en endurbyggð, hvorki mistök né hættir leka úthlutun.

## Aflmeting

${ ./bench.md }

## Grunneiginleikar

- Engin vörpun skiluð við skiptingu: letturinn heldur heilum eigendumátt, engin ógild vörpun á meðan kjarninn notar.
- Heimilisstaður stöðugur: innfelldur greinargagn hækkaður í sameigða blokk áður en skilað er til kjarna, flutt letturinn gildir ekki vísi.
- Þétt útsýni: frávíkur geymdar í `u32`, endurtekin skurðsla án nýrrar úthlutunar.
- Óatómsk tala: á einum kjarna er algengt tala notuð til eigandatala, án atómskra skipanir.
- Þétt breytileg eigurskipulög: `LocalBufMut` notar merkt `Backing` til að pakka „þurra úthlutun" og „deilda hönd" inn í 32 bít, forvinda endurúthlutun krefst ekki lengur sérstaks grunnslóðarviðurs.
- Eina úthlutun frost: `LocalBufMut::with_shared_cap` úthlutar hönd og gagna beint, síðan flytur `freeze` aðeins til gagnandi hönd, sparað annarri úthlutun.
- Virkum blokkum: `BufPool::total_live_block_cnt` sameinar fjölda í notkun í fimm stærðflókka.
- Safnuð pöslun án afritunar: frjóslun flyttil aðeins eignarrétt; blokk er skiluð þegar síðasta sýnið er losað; hausar eru geymdir og endurnýttir í safninu; frjóslun í stöðugu ástandi framkvæmir enga úthlutun.
- Þjappaðir safnhandföng: `PooledBuf` og `ManagedBuf` eru fastir 24 baitar; lengd, stig og rásamerki eru þjappað í einn `u32`.
- Auðskráð endurnýting: ákvarðanir um að fjarlægja kortun eða fella inniþjálfandi síður byggðar á virkri hámarkslínu.
- Einlita síðastærð: `page_byte` les grunnsíðu ferlisins, `io_align` tekur stærri af grunnsíðu og `ALIGN_4K`, `page_round_up` / `page_round_down` notaðir fyrir síðublokkvinnslu og endurúthlutunarsvið; 16 KiB síður Apple Silicon eru ekki taldar 4 KiB.
- Villur losa ekki buffer: samstillar skila villu og buffer samstundis.
- Sjálfgefið `no_std` + `alloc`: keyrslur án stýrikerfis markmið er mögulegt, `std` bætir aðeins staðlaðar rafmismunaraðgerðir.

## Skrársetning

- `src/lib.rs`: kaflaútflutningur, allir almennt til þegar gerðir innborgaðir frá rót krófs.
- `src/error.rs`: `BufError` og umbreyting í `io::Error`.
- `src/sys.rs`: Einkaleyfi kerfiskall og síðastærð geymsla, stórsíðu vísbendingar, síðublokkvinnslu og úthlutun, fasta síðuhúsku.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` og `AlignedBuf`.
- `src/slice.rs`: `Slice` og skurðframingar fyrir les- og skriftahlið: `IoBufExt` og `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` og eyðiklin `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` og `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` og `ManagedBuf`, fyrir stýrðar viðtekningarbúffur í netbakenda; `new` skiptir `buf_len` í stærðflókka við myndun og geymir, `acquire` notar beint þann flókk, við yfirskref frá hámarki er óuppsett tilkynnt.
- `src/comb.rs`: fjórir samstilla-eiginleikar, auk `copy_managed` og `copy_managed_pooled`.
- `examples/buf_basic.rs`: fullkomin keyranleg dæmi.

## Notkun og gómi

```rust
//! Gera yfirsýn yfir kjarnann í `hio_buf`: samstillt geymsla og þéttar sérsýnir, óatómískar staðbundnar eigurskipulög,
//! síðusamstillt síðublokkpotta, og lánsfjalla straum samhverfingu,
//! allt drifið af einföldum einskramskeyrslu á þeljum í samstilltum flutningi.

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

/// Keyra `fut` til lokunar í núverandi þráð.
///
/// Hver flutningur hér að neðan lokar án vekjar, einn virkur hringur er nægilegur.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Þelupprunaleg: ein `read` afhendir mest `frag` bítum.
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
    // ÖRYGGI: Afritunin hér að neðan stofnar einmitt `0..take` og `set_len` birtir sama svið.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // ÖRYGGI: frá `pos` í hleðslunni eru `take` lesanlegir bítar,
    // markmiðsbúffan hefur `buf_cap()` ritanlega bíta.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // ÖRYGGI: afritið hér að ofan uppfærði nákvæmlega fyrstu `take` bítana.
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

/// Þelmarkmið: ein `write` tekur við mest `frag` bítum.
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
      // ÖRYGGI: eftir sundrun er hver eigin búffa í samsvari við gildan reit,
      // `take` fellur enn innan þess lesanlega bils.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // ÖRYGGI: `raw` er eina einkaleyfið sem ekki er endurheimt í þessari köllun.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Stýrð upprunaleg: `fill_buf` lánaði glugga upp að `frag` bítum.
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
  // Samstillt geymsla og þétt sérsýn. `slice_mut` opnar ritanleg glugga,
  // `read_exact` fyllir hann, `into_inner` skilur eigandann, síðan `slice`
  // les uppfærð frumleiðingu, engin önnur úthlutun.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Tvær eigin búffur sameinaðar í einn dreifa-samloka vektora, fyrir eina köllun.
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

  // Staðbundinn eigandi. Frostið frumleið og frostrað mót skipta sömu úthlutun,
  // sneið skapar ekki afrit, blokk er endurheimt þegar hún verður eini eigandinn.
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

  // Síðublokkpotti. Tekið líkast minnst stig, fyllt með þellum og frostað án afritar;
  // þegar frosta sérsýn niðurbrotið er, blokk skiluð; hlutlaus síðublokk svæði afvunnt við næstu skurðslu.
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

  // Lánssamhverfing. `read_exact` fyllir þelupprunalega, `write_all` tæmir þelmarkmið,
  // `copy_managed_pooled` leyfir stýrðum lesara glugga að fara í gegnum sama pottablokk.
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

Fullkomið keyrsluhæft dæmi finnst í [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Gómi

### Jafnað geymsla

Byrjunarheimilisstaður `AlignedBuf` er jafnaður að `ALIGN_4K` (4096 bæt), gerðin tekur 24 bæt, notuð í beina les- og skrift; hún er einkamál heillar úthlutunar, fært milli þráða, en skiptir ekki með skrifanlegum báta.

- `try_with_cap` / `with_cap`: úthlutar `cap` bætum, sýnileg lengd er núll; ef setningin getur ekki átt stað skilar fyrra `BufError::CapOverflow`, síðara hleypur af.
- `with_zeroed`: úthlutar `cap` bætum og núllupprunatíðir, sýnileg lengd jafngild burðargetu.
- `from_slice`: úthlutar og afritar `src`, sýnileg lengd jafngild skurðslulengd.
- `cap` / `len` / `is_empty`: burðargeta, sýnileg lengd og tómtaprófun.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: heimilisstaður fyrsta bæt og sýnileg forsetja.
- `clear` / `truncate` / `set_len`: fela alla baita, stytta eða aðlaga sýnilega lengd; `set_len` er `unsafe` og kallandinn verður að tryggja að ný lengd fari ekki yfir rúmmálið.

Tómvísir notast með ógildum vísi á heimilisstað `ALIGN_4K`, núll lengd skurðsla enn lögleg; `Deref`, `AsRef` og `AsMut` vísa all til sýnilegrar forsetju. `IoBuf` lettur er heimilisstaður, burðargeta og lengd, `IoBufMut` skilar aukið heila burðargetu til kjarna.

### Þétt útsýni

`Slice<B>` geymir `start..end` yfir neðri búffunni, tveir frávíkðir samþjappaðir í `u32`, `Slice<Vec<u8>>` er nákvæmlega 32 bítar á 64-bita markmiði, 20 bítar á 32-bita markmiði, endurkasa skapar ekki úthlutun.

- `Slice::new` / `new_mut`: sannprófa hvorki upprunatíða forsetju né skrifanlega burðargetu; of stefnir skilar `BufError::SliceOutOfBound`, ef lok-frávika fæst ekki í `u32` skilar `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: sækja eða lána eigandann, síðari tvær hlaupa út úr útsýni.
- `start` / `end` / `range`: algildar frávíkur útsýnis í grunn buffer.
- `flatten`: sameina tvennt sérsýn í eitt, frávikið relativt að ystu búffunni.
- `IoBufExt::try_slice` / `slice`: skera útsýni fyrir hvern lesbarinn buffer, `slice` hleypur af ef of stefnir.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: skera skrifanlegt útsýni fyrir hvern skrifanlegan buffer.

`Slice` uppfyllir `IoBuf`, `IoBufMut` og `SetLen`: við sundurteyging færa grunnheimilisstað yfir í sýnilegan upphafspunkt, letturinn heldur heilu úthlutunni, við endurgerð endurgurður sama útsýni eftir lettri.

### Tvíliði segull

`IoPair<A, B>` er tvíliði pör fyrir tvo buffer, reiknistaðir almennt, eitt kall skila bæði hlutum.

- `new` / `into_inner`: velding og endurheimt tveggja eiganda.
- `IoVecBuf`: `vec_len` alltaf 2, `total_len` er summa tveggja upprunatíðra lengdanna, `into_raw_vec` skrifar hámark tveir fletur.
- `IoVecBufMut`: `total_cap` er summa tveggja burðagetna, `into_raw_mut_vec` skrifar hámark tveir skrifanlegir fletur, `set_vec_len` fyllir fyrri hlutinn áður en næsti er úthlutaður.

Að sundurteygjast fyrri buffer heldur varnirin lettir, ef seinni sundurteygja hleypur af endurgerð varnirin fyrri, hvorki losi né endurupptaka.

### Staðbundinn eigandur

`LocalBuf` og `LocalBufMut` tilheyta einum kjarna, vísatala geymd í `Cell<u32>`, gerðin merkt sem hvorki `Send` né `Sync`.

`LocalBuf` hefur þrjár geymsluleiðir: farmur sem er ekki stærri en `INLINE_CAP` (23 bæti) er geymdur innan gildisins sjálfs; stöðugum farmi er lánað sem `&'static [u8]`; stærri farmur er settur í sameiginlega blokk. Sameiginlegar blokkir hafa tvo hausa: venjuleg blokk geymir 16-bæta `RcShared` og farminn í sömu úthlutun, en aðskildur hausinn `DetachedShared` er úthlutaður sérstaklega og vísar á blótta blokk af nákvæmlega réttri stærð. Aðeins `LocalBuf` útfærir `Clone`: innfelldur farmur er afritaður bæti fyrir bæti, stöðugum farmi er deilt og við sameiginlega blokk er bætt einum.

`LocalBuf` útfærir `Deref<Target = [u8]>` og `AsRef<[u8]>`, en `LocalBufMut` bætir þar að auki við `DerefMut` og `AsMut<[u8]>`.

- `INLINE_CAP`: hámark inngögnarlaða, fastinn 23.
- `new` / `from_static`: tómt gildi úthlutar ekki, stillt greinargagn afritaður ekki.
- `copy_from_slice`: Kopíar hlutaburðinn inn í innlínu gildi eða venjulegan sameigðan blokk.
- `from_vec`: Hlutaburðar sem eru 23 eða færri bágar (`INLINE_CAP`) eru kopíaðir innlín; stærri hlutaburðar taka beint dreifingu `Vec`-hlutans, hvorki kopíu hvorki endurdreifingu; tómur vektor er meðhöndlaður sem venjuleg kopíun og slepptur sjálfstætt.
- `len` / `is_empty` / `as_slice`: sýnilegir bætir.
- `slice`: innfelldur greinargagn afritaður í nýtt innfellt gildi; stillt og sameigð blokk deila zero-copy, sameigð blokk aukin um eitt áður en vísi fært fram.
- `split_to` / `split_off`: skipta sýnilega báta tveimur á tiltekinn stað, sameigð blokk aukin um eitt og vísi fært, innfelldur greinargagn afritaður í staðinn.
- `try_into_mut`: Tekst einungis þegar hlutaburðurinn er venjulegur sameigður blokkur eða aðskildur skálablokkur og `ref_cnt == 1`; innlín, statískir, með öðrum eigendum og pótlaðir blokkar eru snúnir aftur óbreyttir. Aðskildur skálablokkur losnar einnig frá skálnum og endurstellst sem skrifað buffer án skál við upphaflega upphafsvísun og rúmi. Þegar tekst, ef `len > 0` er allt frá `ptr` til enda blokknum skrifuð, ef `len == 0` er forseti endurbærður beint.

`IoBuf::into_raw` hjá `LocalBuf` hækka ótómannt innfellt greinargagn fyrst í sameigða blokk, flutt letturinn gildir ekki heimilisstaðnum sem skilað er til kjarna; tómt innfelldur skilar núll lengd ógildum heimilisstað. Lettur `LocalRaw` heldur fullkomlega upprunalega gildið, `from_raw` sækir það beint aftur.

`LocalBufMut` hefur enga innlínu lei og framkvæmir ekki `Clone`: `with_cap` dreifir nákvæmlega `cap` bága sem rauðan blokk án skál þegar `cap > 0`, svo 4 KiB beiðun berst nákvæmlega á 4 KiB stærðaflokk dreifersins; `cap == 0` og `new` dreifa ekki. Eingripið níting sleppir rauða blokknum beint.

- `new` / `with_cap` / `with_shared_cap`: býr til tómt gildi, úthlutar blóta blokk af nákvæmlega `cap` byrðum, eða úthlutar sameiginlegan haus og hlaðu að einu marki, svo næsta `freeze` geti tekið henni beint.
- `len` / `cap` / `is_empty` / `remaining_mut`: sýnileg lengd, burðargeta, tómtaprófun og afgangskrift.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: les- og skrift á sýnilega báta og lengdastilling, `set_len` er `unsafe`.
- `clear`: Fjarlægir alla bága og ef hann er eini eigandinn er tómi upphafsblokkur með forsetanum tekinn til rúms; aðskildur skálablokkur losnar einnig frá skálnum og endurstellst skálalaust.
- `reserve`: Ef eftirstandandi rými er nægilegt er ekki dreifð; ef eini eigandi og heill blokkur nægir er forseti fluttur aftur í upphaf blokknum og forseti endurbærður; annars er nýr rauður blokkur dreifður, rúmi tekið sem hámark `len + additional`, `GROW_MIN` (64) og tvöfaldun hins gamla rúms, og forseti kopíaður.
- `put_slice` / `put_u8`: trygga pláss fyrst og bæta svo við.
- `split_to_frozen` / `freeze`: Frýs fyrstu `at` bága eða heilan hlutaburðinn sem aðeins­lestur `LocalBuf`, deilir sama blokk og breytilegt gildi og svæðin xás skera ekki; skálalaur blokkur fær aðskilda skál við fyrstu sameigun, `freeze` breytir hlutaburðum sem eru undir `INLINE_CAP` í innlínu kopíu og sleppir rauða blokknum.

`LocalMutRaw` er lettur sem skilað er til kjarna; `into_raw` hjá `LocalBufMut` skilar sýnilega forsetju, `into_raw_mut` skilar heila burðargetuna.

### Síðastærð og samstilling

`ALIGN_4K` (4096) er aðeins lágmarks samstilling beinna I/O, ekki jafngildi kjarnagrunnsíðu: grunnsíða Apple Silicon er 16 KiB, sumir arm64 Linux 64 KiB. Vinnslulegn `PageArena`, endurúthlutunarsvið `discard_range` og bakenda `F_NOCACHE`/beinna skrif frávikið verða að reikna út frá grunnsíðu.

- `page_byte`: grunnsíða núverandi ferlis, á Unix lesið úr `sysconf(_SC_PAGESIZE)`; við `feature = "std"` er `OnceLock` notað til að geyma einu sinni, `no_std + alloc` byggir spyrja í hverjum tilfelli án `OnceLock`; Windows, Miri og hreint mál endurgera í `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`, bein I/O og lýsingaraðgerð án geymslu nota samkveðnar þessa stærð。
- `page_round_up` / `page_round_down`: námunda lengd að ofan/niður til heildargrunnsíðu; við ofanflæði í ofannámöndun er takmarkað í `usize::MAX`, þörf á úthlutun er samt hafnað af upplýsingaathugun.
- `PageArena`: `try_new` námundar rými að ofan til heildargrunnsíðu, `len` er alltaf heilt margfeldi grunnsíðu; `discard_range` sker einungis inn á heildargrunnsíðu, víðara svæði sem nær yfir síður skadar ekki lifandi undirsíðugögn.

### Síðublokkaþing

`SizeClass` er fimm stiga blokkstærðir, `CLASS_CNT` er 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` er 1, 2, 4, 16 og 64 KB.
- `block_per_arena`: fyrstu þrír stigum 64 blokkir á hverri síðublokkasvæði, `K16` er 32, `K64` er 16.
- `arena_byte_len`: blokkstærð sinnum fjöldi, alltaf heiltölumargfeldi af 4KB.
- `for_size`: lægsta stig sem rýmstærðin, núll eða meira en 64 KB skilar `None`.

`PoolCfg` lýsir endurnýtingarstefnu, `new` heldur ekki síðublokkasvæðum sjálfgefið, endurnýta eftir tvö samfelld auðskráð tímatak.

- `with_min_keep_arena` / `min_keep_arena`: lágmarki fjöldi síðublokkasvæða sem hvert stig heldur þegar auðið er.
- `with_idle_tick_min` / `idle_tick_min`: hversu mörg samfelld auðskráð tímatak áður en endurnýting er heimil.

`BufPool` heldur fimm flokka af síðublokkasvæðum á einum kjarna, hvort síðublokkasvæði er beint kortað frá kjarnanum, stöðu blokkanna er þjappað í `u64` bitamynstri: tilfæranlegir bitar fyrstu 64 síðublokkasvæða eru innlín í kubbann, fleiri fara í auka-bitamynstri. Dreifing og endurheimt eru innlínuðar hitalei; við endurheimt eru tilfæranlegir bitar skrifaðir einungis þegar síðublokkasvæði breytist úr fullu yfir í með tóman blokk, annars er ekki snúið við bitamynstri. Stöðu kubbanna liggur í `UnsafeCell`, hver atburður tekur einungis eitt eingripið lán innan sömu köllunar og lokar strax, hvorki lánstreyta á sér stað hvorki er keyrslutíma skref `RefCell` borgað; `handle_cnt` er settur í fyrsta reit ígildisins, deilir fyrsta góðslínunni með `Rc` teljara og hitadreitum fyrsta kubbans, endurheimtalei les það fyrst og ákveður hvort tóma stöðu skuli rætt.

- `new` / `with_cfg` / `cfg`: mynda þing og lesa eða stilla stefnu.
- `alloc` / `alloc_for`: lána blokk fyrir tiltekið stig eða lægsta stig sem rýmstærð, síðari skilar `None` fyrir núll og ofstórar stærðir.
- `trim_idle_rss`: tekur við einlægu nanósekúndumælingu, metur hámarksstöðu með heildartölusýkið vegaðri færandi meðaltali, losar kortlagningu tómra síðublokkasvæða eða fjarlægir staðbundnar síður á staðnum, losar einnig geymda frosna hausana og skilar fjölda endurheimtra.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: ein eða allir virkir blokkir, kortaðir blásýnusvæði og fjöldi kortaðra byrða.
- Klón skiptir einungis um handfangatala; þegar síðasti handfangi frjást, auðskráð svæði fjarlægjir kortun beint, upptekinn svæði frjást sjálfkraft þegar síðasta blokk skilað.
- `PoolInner` útfærir `ReclaimHook`; `on_reclaim` í `BufPool` miðlar til `trim_idle_rss`; skilyrðið fyrir `has_reclaim` er samræmt stöðugum afgangi `trim_idle_rss`, síðublokkasvæði sem haldast stöðugt og hafa fargað eiginleysis teljast ekki endurheimtanleg, frjáls hringrás getur sofið lengi.
- `reclaim_weak`: skilar `Weak<dyn ReclaimHook>` tengdum sameiginlegri pottastöðu. Hokin lifir með síðublokksvæði, stýrir skráningu endurúthlutunshokka krefst ekki að ganga á `Rc<BufPool>` sem er til einvörðungu fyrir `Weak`.

`PooledBuf` er lánin skrifanleg blokk, niðurbrot, frjósa eða lettur frjálsun skila blokk til baka í síðublokkasvæði.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: sýnileg lengd, blokkstærð, stig og lengdastilling.
- `as_slice` / `as_mut_slice` / `set_len`: sýnilegir bætir og `unsafe` lengdastilling.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: óstofnað sýni af allri blokkinni og adressa fyrsta baitans, ekki skert af `len`; kallendur sem varðveita headroom/tailroom geta beint aðgengist hvaða hliðrun sem er jafnvel þegar `len` er núll án þess að geyma grunnadressu sjálfir. `as_uninit_mut` er `unsafe` aðferð og kallandinn verður að halda sýnilegu forskeyti stofnuðu.
- `open_mut`：Útstækka sýnilega lengd upp í `offset + need` eftir þörfum og skila rithæfu skurði, sleppa endurteknri núllsetningu á stökum sem eru þegar í heildinni upphafsett; núllsetja aðeins óskrifað loka-svæði eftir þörfum ef heildarstök-gervirni var áður rakt með skrifu í óupphafsetta skoðun.
- `freeze`: frós sýnilegu baitana sem `LocalBuf` og skiptir hausnum út fyrir blokkarhaus með sérsniðinni losunaráróðri; hausurinn er tekinn úr geymslu safnsins og skilað til geymslu þegar síðasta sýnið er eytt; hvorki frjóslun né losun í stöðugu ástandi framkvæmir úthlutun. Jafnvel þótt öll safnhandföng séu losuð er blokkinni skilað til rétts síðublokkasvæðis; tóm gildi eru skiluð beint.
- Uppfyllir `IoBuf`, `IoBufMut` og `SetLen`; lettur `PooledRaw` heldur heila blokk.

### Samstillar

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` og `WriteAtRentExt` uppfyllt sjálfkrafa fyrir samsvarandi strauma, skilar upprunalega `impl Future`, án pakkninga.

- `read_exact`: Fyllir `0..buf_cap()`; fyrsta umferðin afhendir straumnum buffer beint án `Slice`, fullt þýðir skil, aðeils hlutalestur eða `Interrupted` fer í endurköllunarslúðu; rými sem er núll skilar beint, yfir `u32::MAX` er hikið undan áður en afhent; uppruni sem endar snemma skilar `UnexpectedEof`, straumur sem minnkar buffer skilar `InvalidData`.
- `write_all`: Skrifar heilan forseta; fyrsta umferðin afhendir buffer beint, ef alls er skrifuð í einu er skilað; ef móttakandi tekur ekki einn bága skilar `WriteZero`.
- `write_vec_all`: skrifa allan vektor þar til `total_len`, eftir hlutskrift fela innri vísir viðtekna bíta, næsti hringur heldur áfram frá réttri stöðu; skilar `(niðurstöður, viðtekna bita fjöldi, upprunalegur vektor)`, við mistak skilar líka skrifuðum frumleiðingu, kallar ákvarðar hvort allt sé endurtekið.
- `write_pair_all`: sendir tveimur búffuhlutum í gegnum `IoPair` í einu; ef flutningslagið tekur ekki við neinum bætum og hafnar dreifð-safnaðri skráningu með `Unsupported`, er sjálfkrafa farið aftur í tvær samfelldar `write_all`-skráningar og báðir búffahlutarnir skilaðir óbreyttir.
- `read_exact_at`: með `&self` frá `off` samfelld staðsetning les, frávika fer fram með árangri; frávika samsetning of `u64` skilar `BufError::OffsetOverflow`.
- `write_all_at`: skrifum allri upphafshlutann sem er kominn að, staðsett með `&self`, leyfir samstíga skrif á ómunandi svæði á sama handföng.

Aðferðir skila buffer með villu ef villur koma upp.

### Rekstri afritun

`copy_managed` og `copy_managed_pooled` skrifar hvert lánin glugga frá rekstri lesara til skrifenda, gluggi fyrst afritaður í tímabundna geymslu, svo `consume` niðurlægrar, og þá skilað til skrifta, þannig að skrif notar ekki lesara hringbuffer.

- Báð nota sama hring: endurheimta bráðabirgðaráfanga aðeins ef rými er ónógu fyrir núverandi glugga, annars endurnyta; gluggi fyrst beint afritaður í bráðabirgðir og `set_len`, síðan `consume` afritað.
- `copy_managed`: fyrsti hringur úthlutar fastan 64 KB höndulaust `LocalBufMut` bráðabirgðir.
- `copy_managed_pooled`: fyrsti hringur tekur smæsta blokk frá þingi sem rýmstærð, gluggi stækkar hámark upp í `K64`, of öll stigráð skilar `InvalidInput`; tímabundin blokk úr þingi, mistök eða afpásun skila beint.
- Bæði skila allra samtals móttaka báta á skrifendinum, tala of `u64` skilar `InvalidData`.

Munurinn er einungis upprunabú: fyrra byggir eigin hvolfblokk, seinni nýtir þingsblokk.

### Eiginleikar og komið afmörkun

`std` virkt sjálfgefið; þegar slökkuð er komið með `#![no_std]` + `alloc`, notar á `aarch64-unknown-none`, `x86_64-unknown-none` og aðrar stýrikerfislaus markmið.

- `default = ["std"]`: viðhalda ógærðu hegðun gæslunnar.
- `std`: bætur aðeins við umbreytingu fyrir `std::io::Error` og gegnflutningi á `hio_trait/std` og `thiserror/std`.
- `libc` ályktun Unix sleppir sjálfgefið eiginleikum, þannig að `--no-default-features` `#![no_std]` komið er í boði.

Án `std` getur `BufError` samt umskift í `hio_trait::IoError`, aðeins `std::io::Error` umskiptur eru afmarkað. Hreins markmið síðublokk úthlutun fer í gegnum alhliða úthluta `alloc_zeroed`, lausn í gegnum `dealloc`, `discard_chunk` skilar `false`.

### Villur

`BufError` hefur þrjá breytinga: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` og `OffsetOverflow { off, delta }`. Þegar `std` er virkt, umskipt í `io::Error` mappið einbeint til `InvalidInput`; í hvaða eiginleikablasmi sem er má umskipt í `hio_trait::IoError`.

## Smáatriði um framkomumat

${ ./bench/detail.md }
