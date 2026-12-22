# hio_buf

hio exekutatzailearen bufer oinarrizko gerua; nukleo bakoko gertaera-zikloarentzat berretasun-datuak, ikuspegi tolestuak, leku-besatzaile lokal ez-atomikoak, orrialde-berretasuneko orrialde-tximeletako tenpolaka, eta kaxatze gabe irakurki-idatzi konbinatzaileak ematen dituen.

Osatu-iraikun irakurki-idatzi deietan, nukleok buferak edukitzen dituen bitartean, erabiltzaile-egoeran ezin dira zerotzaile esklusiboak utzi, itzulketan buferak jatorrizko egoeran itzuli behar dira. `hio_buf`-k murrizketa horiek motetan sendotu egiten ditu: helbidea bizitza-zikloan egonkorra da, jabetza osorik ematera berreskuratzen da, akatsak edo bertaketak ezin dute banaketa isurtu.

## Prestazio-balorazioa

${ ./bench.md }

## Ezaugarri nagusiak

- Eskualdaketan ez da aliasik uzten: tokenak bloke osoaren jabea dauka, eta kernelak erabiltzen duen bitartean ez dago erreferentzia zintzilik.
- Helbidea egonkorra: inline karga kernelari eman aurretik bloke partekatura igotzen da; tokena mugitzeak ez du erakuslea baliogabetzen.
- Bista trinkoa: desplazamenduak `u32`-n gordetzen dira; behin eta berriz zatitzeak ez du esleipen gehiagorik egiten.
- Zenbaketa ez-atomikoa: nukleo bakarrean zenbaki arruntekin mantentzen da jabe-kopurua, instrukzio atomikoak saihestuz.
- Bulatzaile lokal tolestu aldaagarria: `LocalBufMut`-k etiketadun `Backing` erabiliz, 'banaketa zurburu' eta 'buru partekatua' 32 bideroetan konprimatzen ditu, aurrealdea berreskuratzeko ez da oinarri-helbide eremu banatua gehiago behar.
- Banaketa bakarreko izozketa: `LocalBufMut::with_shared_cap`-k zuzenean banatzen ditu burua eta karga, gero `freeze`-k besterik gabe izango den buruaren jabetza pasatzen du, bigarren banaketa kenduz.
- Bloke aktiben estatistika: `BufPool::total_live_block_cnt`-k dimentsio klase bosteko bloke aktiboak laburpen egiten du.
- Poolatze zeru-kopia: izozteak jabetza soilik transferitzen du; blokea azken ikuspegia askatzean itzultzen da, eta burua poolaren barruan biltegiratuta berrerabiltzen da. Egoera egonkorrean, izozteak ez du esleipenik egiten.
- Poolatutako euskarri trinkoak: `PooledBuf` eta `ManagedBuf` 24 bytekoak dira finkoki; luzera, maila eta atal-marka `u32` bakar batean konprimitzen dira.
- Aisialdi-berreskurapena: aktiboen ur-marka altuaren arabera erabakitzen da mapatzea kentzea edo residente orrialdeak tokian bertan botatzea.
- Orrialde-tamainaren unifikazioa: `page_byte`-k prozesuaren oinarri-orrialdea irakurten du, `io_align`-ek oinarri-orrialde eta `ALIGN_4K`-ren arteko handiena hartzen du, `page_round_up` / `page_round_down` orrialde-tximelen mapaketa eta berreskuratze-eremurako dira; Apple Silicon-en 16 KiB orrialdea ez da 4 KiB-akotzat hartuko.
- Hutsegiteak ez du bufferra galtzen: konbinatzaileak errorea eta bufferra batera itzultzen ditu.
- `no_std` + `alloc` lehenetsia: sistema eragiketaile gabe helburuak ere konpilatu egiten dira, `std`-k liburu estandarraren akats-errezionak gehitu besterik ez du.

## Fitxategi-egitura

- `src/lib.rs`: modulu-esportazioak; tipo publiko guztiak cratearen errotik inportatzen dira.
- `src/error.rs`: `BufError` eta `io::Error`-rako bihurketa.
- `src/sys.rs`: deitu-sistema pribatuak eta orrialde-tamaina cachea, orrialde handiak iragartzea, orrialde-tximelen mapaketa eta askapena, orrialde iraunkorrak baztertzea.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` eta `AlignedBuf`.
- `src/slice.rs`: `Slice`, eta irakurketa/idazketa aldeetako zatiketa luzapen-traitak `IoBufExt` eta `IoBufMutExt`.
- `src/local/`:`LocalBuf`, `LocalBufMut` eta `LocalRaw`, `LocalMutRaw` tokenak.
- `src/pool/`:`BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` eta `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` eta `ManagedBuf`, sare-atzealdearen jabetza-harman buferak bererabiltzeko; `new`-k eraikitzean `buf_len` dimentsio klasean deskodetzen du eta cachean gordetzen du, `acquire`-k zuzenean maila horretako bloke bat mailegatzen du, muga maximoa gainditzean ez duela eusten jakarazi.
- `src/comb.rs`: lau konbinatzaile-trait, eta `copy_managed` eta `copy_managed_pooled`.
- `examples/buf_basic.rs`: demo oso exekutagarria.

## Erabilera eta interfazea

```rust
//! `hio_buf`-ren nukleoa aztertzen: berretasun-datuak eta ikuspegi tolestuak, leku-besatzaile lokal ez-atomikoak,
//! orrialde-berretasuneko orrialde-tximeletako tenpolaka, eta mailegu-estilo fluxu konbinatzaileak,
//! dena txantxa-simulazio transferentziak oinarritutako fitxategi bakoko exekutatzaile sinple batek gidatzen du.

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

/// `fut` kate unekoan osoraino gidatu.
///
/// Beheko simulatutako transferentzia bakoitzak ez du esnatzeko itxaroten, zikilo bolatzaile bat nahikoa da.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Txantxa-iturra: `read` baketa gehienez `frag` bideo ematen ditu.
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
    // SEGURTASUNA: honako kopia honek zehazki `0..take` tartea hasieratzen du, eta `set_len` funtzioak tartea bera argitaratzen du.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SEGURUA: kargan `pos`-tik `take` bideo irakurgarri daude,
    // helburu-buferak `buf_cap()` bideo idazgarri ditu.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SEGURUA: goiko kopiatzailek zehazki lehen `take` bideoak hasieratu ditu.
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

/// Txantxa-helburua: `write` baketa gehienez `frag` bideo jasoten ditu.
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
      // SEGURUA: zatitzearen ondoren, bufer jabetza bakoitzak eremua baliagarri batekiko egiten du,
      // `take` irakur daitekeen tartea barruan mantentzen da.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SEGURUA: `raw` deitu horretan ez da itzuli den tokar baketsua da.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Jabetza-iturra: `fill_buf`-k gehienez `frag` bideroko leiho bat mailegatzen du.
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
  // Berretasun-datuak eta ikuspegi tolestuak. `slice_mut`-k idazteko leiho bat irekitzen du,
  // `read_exact`-k bete du, `into_inner`-k jabetza itzultzen du, ondoren `slice`-
  // hasieratutako aurrealdea irakurten du, ez du bigarren banaketa egiten.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Bufer jabetza bi batzen dira banatze-elderru bikoian, deitu baketerako erabiltzeko.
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

  // Lokal-jabea. Izoztutako aurrealdea eta izoztutako amaiera banaketa berean partekatzen dute,
  // zatikiak ez du kopia sortzen, blokea jabetza baketsu bihurtzen denean berreskuratzen da.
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

  // Orrialde-tximela tenpolaka. Maila aproposik txikiena hartu, txantza irakurketarekin beteta eta kopia gabe izoztu;
  // ikuspegi izoztua desegitean blokea itzultzen da, tximela orrialde txoko hutsak hurrengo mozketa mapaketa kendu egiten du.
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

  // Mailegu-estilo konbinatzailea. `read_exact`-k txantxa-iturra beten du, `write_all`-k txantxa-helburua hutsartzen du,
  // `copy_managed_pooled`-k jabetza-irakurzailearen leihoa tenpolaka beren bloke baten bidez pasatzen du.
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

Erakustaldi funtzional osoa [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) fitxategian ikus daiteke.

## Interfazea

### Biltegiratze lerrokatua

`AlignedBuf`-en hasierako helbidea `ALIGN_4K`-ren arabera lerrokatuta dago (4096 byte); egiturak 24 byte hartzen ditu eta zuzenean irakurtzeko/idazteko erabiltzen da. Esleipen osoa esklusiboki dauka; harien artean mugi daiteke, baina ez ditu byte idazgarririk partekatzen.

- `try_with_cap` / `with_cap`: `cap` byte esleitzen ditu; ikusgai den luzera zero da. Layoutak ezin duenean adierazi, lehenak `BufError::CapOverflow` itzultzen du, eta bigarrenak zuzenean paniko egiten du.
- `with_zeroed`: `cap` byte esleitu eta zeroz hasieratzen ditu; ikusgai den luzera kapazitatearen berdina da.
- `from_slice`: `src` esleitu eta kopiatzen du; ikusgai den luzera slicearen luzeraren berdina da.
- `cap` / `len` / `is_empty`: kapazitatea, ikusgai den luzera eta hutsik dagoen egiaztatzea.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: lehen bytearen helbidea eta ikusgai den aurrizkia.
- `clear` / `truncate` / `set_len`: byte guztiak ezkutatzen ditu, moztu egiten du edo ikusgarriko luzera egokitzen du; `set_len` `unsafe` da, eta deitzaileak bermatu behar du luzera berria edukiera baino ez dela handiagoa.

Balio hutsak `ALIGN_4K` helbidea duen erakusle zintzilik erabiltzen du; zero luzerako sliceak oraindik baliozkoak dira. `Deref`, `AsRef` eta `AsMut` ikusgai den aurrizkira seinalatzen dute. `IoBuf` tokena helbidea, kapazitatea eta luzera da; `IoBufMut`-ek, gainera, kapazitate osoa ematen dio kernelari.

### Bista trinkoa

`Slice<B>`-k bufer azpikoan `start..end` gordetzen du, bi posizioak `u32`-an konprimatuta; `Slice<Vec<u8>>` 64 bit helburuetan zehazki 32 bidero da, 32 bit helburuetan 20 bidero, berriro zatitzen denean ez du banaketa egiten.

- `Slice::new` / `new_mut`: hasieratutako aurrizkiaren eta idazteko kapazitatearen arabera egiaztatzen dute barrutia hurrenez hurren; barrutitik kanpo bada `BufError::SliceOutOfBound` itzultzen dute, eta amaierako desplazamendua `u32`-n sartzen ez bada `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: jabea berreskuratu edo maileguan hartu; azken biak bistatik ateratzen dira.
- `start` / `end` / `range`: bistaren desplazamendu absolutuak azpiko bufferran.
- `flatten`: bi mailako ikuspegiak maila baketsu batan batu, posizioak kanpoalduko buferaren aurka kalkulatuta.
- `IoBufExt::try_slice` / `slice`: buffer irakurtzeko soilik bakoitzeko bista bat mozten dute; `slice` barrutitik kanpo bada paniko egiten du.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: idazteko buffer bakoitzeko bista idazgarri bat mozten dute.

`Slice`-k `IoBuf`, `IoBufMut` eta `SetLen` inplementatzen ditu: desmuntatzean azpiko helbidea ikusgai den hasierara aurreratzen du; tokenak esleipen osoa dauka; berreraikitzean, tokenaren arabera bista bera berreraikitzen du.

### Bi segmentuko bektorea

`IoPair<A, B>` bi bufferen bikotea da; eremuak publikoak dira, eta dei bakar batean bi segmentuak bidal daitezke.

- `new` / `into_inner`: bi jabeak bildu eta berreskuratu.
- `IoVecBuf`: `vec_len` beti 2 da; `total_len` bi luzera hasieratuen batura da; `into_raw_vec`-ek gehienez bi sarrera idazten ditu.
- `IoVecBufMut`: `total_cap` bi kapazitateen batura da; `into_raw_mut_vec`-ek gehienez bi sarrera idazgarri idazten ditu; `set_vec_len`-ek lehen segmentua betetzen du lehenik eta gero bigarrena esleitzen du.

Lehen bufferra desmuntatu ondoren, guardak tokena edukitzen du lehenik; bigarrena desmuntatzean paniko egiten badu, guardak lehena berrezartzen du; ez du memoriarik ihesarazten eta ez du bikoiztuta askatzen.

### Jabe lokala

`LocalBuf` eta `LocalBufMut` nukleo bakar bati soilik dagozkio; erreferentzia-kontagailua `Cell<u32>`-n dago; mota ez `Send` eta ez `Sync` gisa markatuta dago.

`LocalBuf`-k gordetze modu hiru ditu: `INLINE_CAP` (23 byte) gainditzen ez duten kargak balioan bertan gordetzen dira; karga estatikoek `&'static [u8]` mailegura erabiltzen dute; handiagoak kargak bloke partekatuetan sartzen dira. Bloke partekatuek bi buru-mota dituzte: bloke arronek 16 byteko `RcShared` eta karga banaketa berean jartzen ditu, buru bereiztua (`DetachedShared`) banaketa bereizian dago, tamaina zehatzeko bloke zurrun batera erreferentzia egiten duena. `LocalBuf`-k soilik `Clone` betetzen du: karga inlineak bytez byte kopiatzen dira, karga estatikoak partekatuta egoten dira, bloke partekatuen zenbakia bat igotzen da.

`LocalBuf`-k `Deref<Target = [u8]>` eta `AsRef<[u8]>` betetzen ditu, `LocalBufMut`-k, gainera, `DerefMut` eta `AsMut<[u8]>` ere.

- `INLINE_CAP`: karga inlinearen goi-muga, konstantea 23.
- `new` / `from_static`: balio hutsak ez du esleipenik egiten; karga estatikoak ez ditu kopiatzen.
- `copy_from_slice`: karga balio inlinerara edo bloke partekatu arrunera kopiatzen du.
- `from_vec`: `INLINE_CAP`-tik gora ez diren kargak inlinan kopiatzen dira; handiagoak `Vec`-en banaketa gorratza zuzenean hartzen du, ez kopiatu ez berriz alokatu; bektore hutsa kopia arrunt gisa tratatzen da eta bere buru askatzen du.
- `len` / `is_empty` / `as_slice`: ikusgai dauden byteak.
- `slice`: inline karga balio inline berri batera kopiatzen du; karga estatikoak eta bloke partekatuak zero-kopiaz partekatzen dira; bloke partekatuak erreferentzia bat gehitzen du lehenik eta gero erakuslea aurreratzen du.
- `split_to` / `split_off`: ikusgai dauden byteak posizio jakin batean bitan banatzen dituzte; bloke partekatuak erreferentzia soilik gehitzen du eta erakuslea mugitzen du; inline karga tokian bertan kopiatzen da.
- `try_into_mut`: bakarrik karga bloke partekatu arruna edo buru bereiztuko blokea denez gero eta `ref_cnt == 1` denean lortzen da; inlina, estatikoa, beste jabeak ere badituztenak eta bloke pooleratuek jatorriz itzultzen dute. Buru bereiztuko blokeak burua deskonektatzen du eta oinarriaren eta gaitasunaren jatorrizko balioekin bururik gabeko balio idazkaria berrezartzen du. Lortzen denean `len > 0` kasuan `ptr`-tik blokearen amaiera arte idazteko gaitasuna du; `len == 0` kasuan atsa zuzenean berreskuratzen da.

`LocalBuf`-en `IoBuf::into_raw`-ek karga inline ez-hutsa lehenengo bloke partekatura igotzen du; tokena mugitzeak ez du kernelari emandako helbidea baliogabetzen; inline hutsak zero luzerako helbide zintzilikatua itzultzen du. `LocalRaw` tokenak jatorrizko balioa osorik edukitzen du; `from_raw`-ek zuzenean berreskuratzen du.

`LocalBufMut` ez du bide inlinerik, eta ez du `Clone` inplementatzen: `with_cap`-ek `cap > 0` denean zehazki `cap` byte-ko bururik gabeko bloke gurrutsua alokatzen du, bururik gabe, beraz 4 KiB-ko eskakizunak banatzailearen 4 KiB tamaina-taldea zuzenean jaso egiten du; `cap == 0` denean `new`-ren antzera ez da ezer allokatzen. Deskonexio bakandua bloke gurrutsua zuzenean askatzen du.

- `new` / `with_cap` / `with_shared_cap`: balio hutsa sortu, zehazki `cap` byteko bloke zurrun bat banatu, edo behin-behinean buru partekatua eta karga banatu, geroagoko `freeze`-k zuzenean transferitzeko.
- `len` / `cap` / `is_empty` / `remaining_mut`: ikusgai den luzera, kapazitatea, hutsik dagoen egiaztatzea eta geratzen den idazgunea.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: ikusgai dauden byteak irakurtzea/idaztea eta luzera doitzea; `set_len` `unsafe` da.
- `clear`: byte guztiak ezkutatzen ditu, eta jabe bakarra denean blokearen hasieran utzitako atsa gaitasunari berriro erantszten dio; buru bereiztuko blokeak burua deskonektatzen du eta bururik gabeko egoerara itzultzen da.
- `reserve`: gaitasun geratza nahikorik denean ez da ezer alokatzen; jabe bakarra da eta bloke osoa nahikorik denean atsa blokearen hasierara eraman eta atsa berreskuratzen du; bestela bloke gurrutsu berria alokatzen du, gaitasuna `len + additional`, `GROW_MIN` (64) eta gaitasun zaharren bikoizketa hiru balioen arteko maximoa izanik, gero atsa kopiatuz.
- `put_slice` / `put_u8`: lehenengo espazioa ziurtatzen dute eta gero erantsi.
- `split_to_frozen` / `freeze`: lehen `at` byteak edo atal osoa irakurtzeko soilik `LocalBuf`-ra izozten du, balio aldagarriarekin bloke bera partekatuz eta tartea ez gainjartuz; bururik gabeko blokek lehen partekatzean buru bereiztua gehitzen dute; `freeze`-k `INLINE_CAP`-tik gora ez diren kargak inlinan kopiatu eta bloke gurrutsua askatzen du.

`LocalMutRaw` kernelari ematen zaion tokena da; `LocalBufMut`-en `into_raw`-ek ikusgai den aurrizkia ematen du, eta `into_raw_mut`-ek kapazitate osoa.

### Orrialde-tamaina eta berretasuna

`ALIGN_4K` (4096) zuzeneko I/O-ren gutxieneko berretasuna da, ez da nukleoko oinarri-orrialdearen berdina: Apple Silicon-en oinarri-orrialdea 16 KiB da, arm64 Linuxen batzuk 64 KiB. `PageArena`-ren mapaketa-luzera, `discard_range`-ren berreskuratze-eremua eta atzealdearen `F_NOCACHE`/zuzeneko-idatzi posizioak oinarri-orrialdearen arabera kalkulatu behar dira.

- `page_byte`: prozesu unekoaren oinarri-orrialdea, Unixen `sysconf(_SC_PAGESIZE)` bidez deskodetzen da; `feature = "std"`-rekin `OnceLock`-k behin bakarretan cacheatzen du, `no_std + alloc` eraikuntzetan inongo cache gabe, eskaera bakoitzean; Windows, Miri eta zuzeneko-etaldeak `ALIGN_4K`-ra deskiratu egiten dira.
- `io_align`: `ALIGN_4K.max(page_byte())`, zuzeneko I/O eta deskribatzaile-mailako cache-gabe transferentziak granularitate berera erabiltzen dute.
- `page_round_up` / `page_round_down`: luzeera gorabehera/behera oinarri-orrialde osoraino birauztea; gorabehera birauztea gainjartzean `usize::MAX`-era saturatzen da, banaketa beharrezkoa denean layout egiaztaketak ezarri behar du.
- `PageArena`: `try_new`-k gaitasuna gorabehera oinarri-orrialde osoraino birauzten du, `len` beti oinarri-orrialdearen biderkatze zenbakiak dira; `discard_range`-k barnera oinarri-orrialde osoraino besterik ez murrizten du, orrialdeetara zehar tartea ez du bizirik dauden azpi-orrialde datuak kaltetuko.

### Orrialde-blokeen pool-a

`SizeClass` bost bloke-tamaina maila ditu; `CLASS_CNT` 5 da.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` hurrenez hurren 1, 2, 4, 16 eta 64 KB dira.
- `block_per_arena`: lehen hiru mailetan orrialde-blokeen arena bakoitzeko 64 bloke daude; `K16`-ren kasuan 32; `K64`-ren kasuan 16.
- `arena_byte_len`: bloke-tamaina bider bloke-kopurua; beti da 4 KB-ren multiploa.
- `for_size`: tamaina hori sar dezakeen mailarik txikiena; zero bada edo 64 KB gainditzen badu `None` itzultzen du.

`PoolCfg`-ek berreskurapen-politika deskribatzen du; `new`-ek lehenespenez ez ditu arena-ak atxikitzen; bi tick alfer jarraitu ondoren soilik berreskuratzen da.

- `with_min_keep_arena` / `min_keep_arena`: klase bakoitzeko aisialdian gutxienez atxikitzen diren arena kopurua.
- `with_idle_tick_min` / `idle_tick_min`: berreskurapena baimendu aurretik behar diren tick alfer jarraituen kopurua.

`BufPool`-k nukle bakarrean bost mailako orrialde-bloke guneak ditu; gune bakoitza kernelaren mapeo zuzeneko da, eta bloke-egoera `u64` bit-mapetan zapaltzen dira: lehenengo 64 orrialde-bloke gunen eskuragarritasun-bitak sotoko inlinatuta daude, gehiagora bit-map osagarrietan sartzen dira. Banaketa eta itzulera bide bero inlinatuak dira; itzuleroan, orrialde-bloke gunea betetik huts-bloke bat izatera aldatzen denean soilik idazten da eskuragarritasun-bitak, beste kasuetan bit-mapa ukitu gabe. Soto-egoera `UnsafeCell`-ean gordetzen da; eragiketa bakoitzean deialdi berean maileu bakarraren hartzera bakerra egiten da eta berehala amaitzen da, ez maileu-izkiren sortzen, ezta `RefCell`-en denbora-exekuzioko egiaztapenak ez dira ordaintzen; `handle_cnt` egituraren lehen eremuan jartzen da, `Rc`-en kontagailuarekin eta lehen sotoaren eremu beroekin lehen cache-lerroa partekatuz; itzulera-bideak lehen irakurtzen du, eta gero erabakitzen du huts-egoera ukituko duen.

- `new` / `with_cfg` / `cfg`: pool-a sortu eta politika irakurri edo ezarri.
- `alloc` / `alloc_for`: zehaztutako mailako edo tamaina sar dezakeen gutxieneko bloke bat maileguan ematen dute; bigarrenak `None` itzultzen du zero eta tamaina handiegi kasuetan.
- `trim_idle_rss`: segundoetako irakurketa monotonoa jasotzen du, eta batezbesteko mugikorra kalkulatzen du zenbaki osoen bidezko pisu esponentzialarekin maila altua estimatzeko; atalasean geratzen diren orri-blokeetako mapaketak kentzen ditu edo bertan bota egiten ditu orri iraunkorrak, aldi berean biltegiratutako buru izoztuak askatzen ditu, eta berreskuratutako kopurua itzultzen du.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: solako edo guztien aktibo diren blokeak, orrialde mapeatuetako bloke-arena-k, eta mapeatutako byte kopurua.
- Clonak soilik helduleku-kontagailua handitzen du; azken heldulekua askatzean, erabat alfer dauden arenak berehala mapatik kentzen dira; arena lanpetuak azken blokea itzultzean askatzen dira bere kabuz.
- `PoolInner`-ek `ReclaimHook` implementatzen du, eta `BufPool`-en `on_reclaim`-k `trim_idle_rss`-ra aurreratu egiten du; `has_reclaim`-ren irizpina `trim_idle_rss`-ren ore-egoerako marjinarekin bat dator: ore-egoeran mantendutako eta aurretik orri erresiduen bazterketa egin dituzten orri-bloko eremuak ez dira berreskuragarritzat hartzen, eta huts-eko zikloak luze lo egin dezake.
- `reclaim_weak`: tenpolaka partekatuen egoerari lotutako `Weak<dyn ReclaimHook>`-a itzultzen du. Hotsak orrialde-tximela eremuekin bizitzen dira, gidagailuak berreskuratze-ooksak izendatzean ez du `Weak`-rako soilik dauden `Rc<BufPool>` bat gehiago gordetzen.

`PooledBuf` mailegatutako bloke idazgarria da; destruktoreak, izozteak edo tokena askatzeak blokea orrialde-blokeen arlora itzultzen du.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: ikusgai den luzera, bloke-tamaina, klasea eta luzeraren doikuntza.
- `as_slice` / `as_mut_slice` / `set_len`: ikusgai dauden byteak eta `unsafe` luzera-doikuntza.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: bloke osoaren hasieratu gabeko ikuspegia eta lehen bytearen helbidea eskaintzen dute, `len`-ek egindako mozketaren mende jarri gabe; headrooma eta tailrooma mantentzen dituzten deitzaileek, `len` zero denean ere, edozein desplazamenduri zuzenean helbideratu ahal izaten diote, oinarri-helbidea beren kabuz biltegiratu beharrik gabe. `as_uninit_mut` metodo `unsafe` bat da, eta deitzaileak bermatu behar du ikusgarriko aurrenekoa hasieratuta dagoela.
- `open_mut`: beharrean hedatzen du ikusgai den luzera `offset + need`-ra, eta idazteko esleia itzultzen du; saltatzen ditu osorik hasieratutako blokeetako zerotze bikoiztuak; soilik hasieratu gabeko ikuspegitik bloke osoko semantika kaltetua izan bada, beharrean zero betetzen du amaierako idazten gabeko eremua.
- `freeze`: ikusgarri dauden byteak `LocalBuf` batean izozten ditu, eta burua askapen-kontingentzia pertsonalizatua duen bloke-buru batez ordezkatzen du; burua poolaren biltegiratutako kaxatik hartzen da, eta azken ikuspegiaren deskonstrakzioan itzuli eta berriro biltegiratzen da. Egoera egonkorrean, izozteak eta askatzeak ez dute esleipenik egiten. Poolaren euskarri guztiak askatuta ere, blokeak orri-bloke egokia itzuliko du; balio hutsak zuzenean itzultzen dira.
- `IoBuf`, `IoBufMut` eta `SetLen` inplementatzen ditu; `PooledRaw` tokenak bloke osoa edukitzen du.

### Konbinatzaileak

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` eta `WriteAtRentExt` automatikoki inplementatzen dira dagozkien korronte guztietarako; `impl Futurelok` natiboa itzultzen dute, boxingik gabe.

- `read_exact`: `0..buf_cap()` betetzen du; lehen pasadan buferra zuzenean korriari ematen dio, `Slice`-rik gabe, betean itzultzen da, irakurketa partziala edo `Interrupted` denean soilik jarraipen-zikloran sartzen da; gaitasuna zero denean zuzenean lortzen da, `u32::MAX`-tik gora denean oraindik ematean erabatzen da; iturria aurretik amaitzen bada `UnexpectedEof`-a ematen da, korriak buferra txikitzen badu `InvalidData`-a ematen da.
- `write_all`: hasieratutako atsa osoa idazten du; lehen pasadan buferra zuzenean ematen da, behin idazita itzultzen da; jasoak ez du byte bakarra ere onartzen `WriteZero` ematen da.
- `write_vec_all`: `total_len`-aren arabera bektore osoa idatzi, idatzi partzialean barneko kursorrak onartutako bideoak ezkutatzen ditu, hurrengo itzulera posizio zuzenetik jarraitzen du; `(emaitza, onartutako bidero kopurua, bektore jatorria)` itzultzen du, akatsak ere idatzitako aurrealdea ematen du, deitzailek zehazten duen arabera osoa berrantolatu dezakeen.
- `write_pair_all`：`IoPair` bidez bufeteen bi segmentu batzitzat bidaltzen dira; transportak ez badu byte bat ere onartu eta `Unsupported`-rekin sakabanatze-pilketako idazketa ukatu badu, automatikoki `write_all` jarraitu bi aldiz itzul daiteke, eta bufete bi bere jatorrizko egoeran itzultzen dira.
- `read_exact_at`: `&self` erabiliz, `off`-tik hasita posizio bidezko irakurketa jarraitua egiten du; desplazamendua aurrerapenarekin batera aurreratzen da; desplazamenduen batura `u64`-tik kanpo geratzen bada `BufError::OffsetOverflow` ematen du.
- `write_all_at`: `&self`-rekin hasierako aurrez-zeheztaturiko atala osoa idatzi, eskuaren berera segmentu bananduak idazteko aukera ematen duena.

Metodoek errorea ematen dutenean, bufferra errorearekin batera itzultzen da.

### Kudeatutako kopia

`copy_managed` eta `copy_managed_pooled` irakurgailu kudeatuak aldi bakoitzean mailegatutako leihoa idazgailura idazten dute; leihoa lehenik tarteko biltegira kopiatzen da, gero `consume`-rekin erretiratzen da, eta azkenik idazketa bidaltzen da; beraz, idazketak ez du irakurgailuaren eraztun-bufferrik maileguan hartzen.

- Biak zikilo berean partekatzen dute: uneko leihoarentzat denbora-beharkako gaitasuna ez bada nahikoa, berriro mailegatzen da, bestela berrera erabiltzen du; leihoa ziklo beren denbora-beharkakora kopiatzen da `set_len`-ekin, ondoren `consume`-k pentsiotzen du.
- `copy_managed`: lehen itzulera 64 KB burugabeen `LocalBufMut` denbora-beharkoa banatzen du.
- `copy_managed_pooled`: lehen txandan leihoaren tamainaren arabera pooltik sar dezakeen bloke txikiena hartzen du; leihoa handitzen denean gehienez `K64` arte igotzen da; klase guztiak gainditzen baditu `InvalidInput` ematen du; tarteko blokea pooletik dator eta huts egite edo ezeztapen kasuetan zuzenean itzultzen da.
- Biek idazgailuak onartutako byteen guztizko kopurua itzultzen dute; kontagailuak `u64` gainditzen badu `InvalidData` ematen du.

Bien arteko aldea tarteko biltegien jatorrian soilik dago: lehenak heap-blokea sortzen du, bigarrenak pool-blokea berrerabiltzen du.

### Ezaugarriak eta konpilazio-ateak

`std` lehenetsi aktibatuta; itzalean `#![no_std]` + `alloc` konpilatzen da, `aarch64-unknown-none`, `x86_64-unknown-none` etab. sistema eragiketaile gabe helburuetan erabiltzeko.

- `default = ["std"]`: ostalari jokabidea berean mantentzen du.
- `std`: `std::io::Error`-era bihurtzea soilik gehitzen du, eta `hio_trait/std` eta `thiserror/std` moduluak zeharkak transmititzen ditu.
- Unixen `libc` menpekotasunak lehenetsi ezaugarriak itzali ditu, beraz `--no-default-features`-ren `#![no_std]` eraikuntza erabilgarri da.

`std` gabe, `BufError`-k oraindik `hio_trait::IoError`-ra bikoitu dezake, soilik `std::io::Error`-en bikoizketa atepean dago. Zuzeneko-etalde orrialde-tximela banaketak global banatzailearen `alloc_zeroed` bidez doa, askapena `dealloc` bidez, `discard_chunk`-k `false` itzultzen du.

### Erroreak

`BufError`-rek hiru balio desberdin ditu: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` eta `OffsetOverflow { off, delta }`. `std` aktibatuta dagoenean, `io::Error`-ra bikoizketak `InvalidInput`-era batzen dute; edozein ezaugarri konbinazioan `hio_trait::IoError`-ra bikoitu daiteke.

## Gaitasun-ebalio xehemena

${ ./bench/detail.md }
