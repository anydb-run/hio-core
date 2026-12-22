# hio_buf

Tabaka la msingi la kumbukumbu za hio, likitoa hifadhi iliyolinganishwa, mandhari iliyosongamana, mwenyeji wa ndani asio atomiki, mpoe wa kundi la ukurasa uliollinganiwa, na muunganishaji wa kusoma na kuandika bila kubandikiza, kwa mzunguko wa matukio ya kiini kimoja.

Vipita vya kukamilika vya kusoma na kuandika, wakati kichwa kinaiba kumbukumbu, hali ya mtumiaji haiwezi kuachilia kielelezo cha pekee, na baada ya kurudishwa kumbukumbu lazima irudishwe kama ilivyokuwa. `hio_buf` huisha vigelezo hivi kama aina: mwanjani unabaki thabiti wakati wa maisha yake, umiliki hupelekwa kikamilifu na kujengwa upya, kushindikana au kughairi halitupuri makusanyo.

## Kipimo cha Utendaji

${ ./bench.md }

## Sifa kuu

- Uhamisho haiachwi alias: token ina haki ya umiliki ya block nzima; wakati kiume kinatumia hakuna marejeleo yaliyokatika.
- Anwani imara: mzigo wa ndani unapandishwa block ya pamoja kabla ya kumpatia kiume; kuhamishwa token halifanyai kielelezi.
- Maono mafupi: offset inahifadhiwa kwa `u32`; kukata mara kwa mara haitajibu ajira tena.
- Hesabu isiyotumia atomiki: ndani ya kiini kimoja, idadi ya wenyeji inasimamiwa kwa nambari ya kawaida; inakataa amri za atomiki.
- Mwenyeji anayebadilika iliyosongamana: `LocalBufMut` hutumia `Backing` iliyoandikwa alama kushikilia "makusanyo ya mstari" na "kichwa cha pamoja" ndani ya baibiti 32, usajili wa mbele sasa hauhitaji sehemu tofauti ya mwanjani msingi.
- Kujikinga kwa makusanyo mmoja: `LocalBufMut::with_shared_cap` hujenga kichwa na mzigo moja kwa moja, baadhi `freeze` huhamisha kichwa kinachopo tu, ikiondoa makusanyo ya pili.
- Idadisho ya kundi hai: `BufPool::total_live_block_cnt` hujumlisha idadi ya kundi zinazotumika katika aina tano za ukubwa.
- Ufungashaji wa zero-copy: Kufungia huhamisha tu haki za umiliki; blaki hurudishwa mwonekano wa mwisho unapopanguliwa; kichwa hifadhiwa na kutumiwa tena ndani ya bwawa; katika hali thabiti hakuna ugawaji unapofungwa.
- Mikanda ya bwawa iliyopakana: `PooledBuf` na `ManagedBuf` zina ukubwa thabiti wa baiti 24; urefu na kiwango, alama ya sloti huingizwa ndani ya `u32` moja.
- Udhibiti wa upotevu: mazingira ya kazi ya kiwango cha juu yanatumika kutambua kufuta muungano au kuachana na kurasa yanayobaki mahali.
- Ulinganisho wa ukubwa wa ukurasa: `page_byte` husoma ukurasa wa msingi wa mchakato, `io_align` huchukua ukubwa zaidi kati ya ukurasa wa msingi na `ALIGN_4K`, `page_round_up` / `page_round_down` hutumiwa kwa usajili na mpanga wa usajili wa kundi la ukurasa; ukurasa wa KiB 16 wa Apple Silicon hautachukuliwa kuwa KiB 4.
- Kushindwa haitakati buffa: mchanganyiko unarudisha kosa na buffa pamoja.
- Chaguo-msingi `no_std` + `alloc`: inaweza kujengwa hata bila lengo la mfumo wa uendeshaji, `std` huongeza tu mabadiliko ya makosa ya kitabua cha msingi.

## Mpangilio wa faili

- `src/lib.rs`: usafirishaji wa moduli; aya zote zilizopo kutoka kizizi cha crate.
- `src/error.rs`: `BufError` na ubadilishaji hadi `io::Error`.
- `src/sys.rs`: vitufe vya mfumo vya faraja na kumbukumbu ya ukubwa wa ukurasa, ishara za kurasa kubwa, usajili na kutoa kundi la ukurasa, ukandamizaji wa kurasa zinazosimbwa.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` na `AlignedBuf`.
- `src/slice.rs`: `Slice` na sifa za upanuzi wa kukata kwa pande za kusoma na kuandika `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` na vitambulisho `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` na `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` na `ManagedBuf`, kwa marejeo tena ya kumbukumbu za kupokea zilizodhibitiwa kwa kifaa cha mtandao; `new` wakati wa ujenzi huchambua `buf_len` kuwa daraja la ukubwa na kuliweka hifadhi, `acquire` huchukua kundi kwenye daraja hilo moja kwa moja, ikiwa zaidi ya daraja kubwa inaripoti kuwa haiwezi kusaidiwa.
- `src/comb.rs`: sifa nne za mchanganyiko, pamoja na `copy_managed` na `copy_managed_pooled`.
- `examples/buf_basic.rs`: onyesho kamili linalochanika.

## Matumizi na Mwingiliano

```rust
//! Kufuatilia kiini cha `hio_buf`: hifadhi iliyolinganishwa na mandhari iliyosongamana, mwenyeji wa ndani asio atomiki,
//! mpoe wa kundi la ukurasa uliollinganiwa, na muunganishaji wa mtiririko wa uada,
//! zote zimeanzishwa na kichakata cha faili moja rahisi inayoelea uhamisho uliogawanywa kwa sehemu.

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

/// Kulea `fut` hadi kukamilika kwenye mshale huu.
///
/// Kila uhamisho wa mada hapa chini unakwisha bila kusubiri kusamawishwa, mzunguko mmoja wa shughuli unatosha.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Chanzo cha ugaani: `read` moja hutoa kwa kiwango cha juu baibiti za `frag`.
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
    // USALAMA: Uigaji ufuatao huanzisha hasa `0..take`, na `set_len` hufichua wazi eneo hilo hilo.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: kuanzia `pos` ndani ya mzigo kuna baibiti za `take` zinazowezewa kusomwa,
    // kumbukumbu ya lengo lina baibiti za `buf_cap()` zinazowezewa kuandikwa.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: nakala ya juu imeanzisha kwa usahihi baibiti za mbele za `take`.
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

/// Mwelekeo wa ugaani: `write` moja huchukua kwa kiwango cha juu baibiti za `frag`.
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
      // SAFETY: baada ya kugawanywa kila kumbukumbu inayomiliki kina sehemu ya orodha iliyo sawa,
      // `take` bado iko ndani ya kiasi cha kusoma hicho.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` ni kiashiria kimoja tu chasi-rujusiwa kwenye kuita hii.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Chanzo cha matungo: `fill_buf` hutoa dirisha la baibiti za `frag` kwa uada.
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
  // Hifadhi iliyolinganishwa na mandhari iliyosongamana. `slice_mut` huvuja dirisha la kuandika,
  // `read_exact` huikaza, `into_inner` hurudisha mwenyeji, kisha `slice`
  // husoma kichwa kilichoanzishwa, hakuna makusanyo ya pili.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Kumbukumbu mbili zinazomiliki zimeungana kuwa vektoru moja ya mtandao kwa kuita moja.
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

  // Mwenyeji wa ndani. Kichwa kilichoking'aa na mwisho uliojing'aa zinasiri makusanyo yalele,
  // ugaani hauzali nakala, kundi hushinduliwa unapokuwa mwenyeji peke yake.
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

  // Mpokea wa kundi la ukurasa. Chukua kundi dogo zaidi lilo sawa, kaza kwa kusoma kwa ugaani na kuing'aa bila nakala;
  // unapopotea mandhari iliyojing'aa kundi hurudishwa, eneo la kundi la ukurasa lisilo tumika hutolewa kwenye usajili katika kupa kwa baadae.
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

  // Muunganishaji wa uada. `read_exact` hujaza chanzo cha ugaani, `write_all` huharibu mwelekeo wa ugaani,
  // `copy_managed_pooled` inaruhusu dirisha la msomaji wa matungo kuruka kwenye kundi moja la mpoe.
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

Onyesho kamili linaloweza kutekelezwa lipo katika [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Mwingiliano

### Hifadhi ya Usawa

Anwani ya mwanzo ya `AlignedBuf` inasawazishwa kwa `ALIGN_4K` (baiti 4096); muundo unatumia baiti 24, kwa ajili ya kusoma na kuandika moja kwa moja; inahudumia block nzima ya ajira inayoweza kuhamishwa kati ya thread, lakini hushiriki baiti zinazoandikika.

- `try_with_cap` / `with_cap`: inajiri `cap` baiti, urefu unaoonekana ni sifuri; ikiwa mpangilio hauwezi kufafanuliwa, ya kwanza inarudisha `BufError::CapOverflow`, ya pili inahuzunika.
- `with_zeroed`: inajiri `cap` baiti na kuzindua sifuri; urefu unaoonekana sawa na uwezo.
- `from_slice`: inajiri na kunukia `src`; urefu unaoonekana sawa na urefu wa kipande.
- `cap` / `len` / `is_empty`: uwezo, urefu unaoonekana na kuamini utupu.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: anwani ya kwanza-baiti na mbele unaoonekana.
- `clear` / `truncate` / `set_len`: huficha baiti zote, hukata, hurekebisha urefu unaonekana; `set_len` ni `unsafe`, na mteuzi lazima ahakikishe urefu mpya haupitii uwezo.

Thamani tupu inatumia kielelezi lililoangamizwa lenye anwani ya `ALIGN_4K`; kipande kirefu bado ni sahihi; `Deref`, `AsRef` na `AsMut` zote zinashirikiana mbele unaoonekana. Token ya `IoBuf` ni anwani, uwezo na urefu; `IoBufMut` inapeleka uwezo mzima kwa kiume.

### Maono Mafupi

`Slice<B>` inahifadhi `start..end` juu ya kumbukumbu ya chini, mareferesho mawili yasomiwa kama `u32`, `Slice<Vec<u8>>` kwenye lengo la biti 64 ni baibiti 32 sawa, kwenye lengo la biti 32 ni baibiti 20, kugawanya tena haukasi makusanyo.

- `Slice::new` / `new_mut`: kinachokagua katika mbele iliyowekwa na uwezo wa kuandika; kupoteza mwanga inarudisha `BufError::SliceOutOfBound`, offset ya mwisho isiyowezeka kufika `u32` inarudisha `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: kunukuta au kumbuka mwenyeji; ya pili na ya tatu zinatoka mwono.
- `start` / `end` / `range`: offset za kimwili za mwono ndani ya buffa ya msingi.
- `flatten`: kuunganisha mandhari mbili kuwa moja, mareferesho dhidi ya kumbukumbu ya nje zaidi.
- `IoBufExt::try_slice` / `slice`: kutoa maono kwa kila buffa ya kusoma-pekee; `slice` inapozidi mwanga inahuzunika.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: kutoa maono ya kuandika kwa kila buffa ya kuandika.

`Slice` inatekeleza `IoBuf`, `IoBufMut` na `SetLen`: wakati wa kupanga, anwani ya chini hupandishwa hadi mwanzo unaoonekana; token inahudumia block nzima; wakati wa kurudi, mwono ule ule hufanywa upya kwa token.

### Vekta ya Sekta Mbili

`IoPair<A, B>` ni jozi ya buffa mbili; sehemu zipo wazi; simu moja inasubiri sekta mbili.

- `new` / `into_inner`: kuzingatisha na kunukuta wenyeji wawili.
- `IoVecBuf`: `vec_len` daima ni 2; `total_len` ni jumla ya urefu mbili zilizowekwa; `into_raw_vec` huiandika chini ya vitu viwili vya jedwali.
- `IoVecBufMut`: `total_cap` ni jumla ya uwezo mbili; `into_raw_mut_vec` huiandika chini ya vitu viwili vinavyoweza kuandikwa; `set_vec_len` kwanza inajaza sehemu ya kwanza kisha inagawanya sehemu ya pili.

Baada ya kupanga buffa ya kwanza, kizuizi kwanza kinashikilia token; ikiwa kupanga ya pili huhuzunika, kizuizi kinarudisha ya kwanza; haitakati au halazimishwi mara mbili.

### Mwenyeji wa Ndani

`LocalBuf` na `LocalBufMut` zinatoka kiini kimoja; hesabu ya rejeleo inapakwa kwenye `Cell<u32>`; aya imewekwa kuwa si `Send` wala `Sync`.

`LocalBuf` ina njia tatu za kuhifadhi: mzigo usiozidi `INLINE_CAP` (baiti 23) huwekwa ndani ya thamani; mzigo tuli hukopa `&'static [u8]`; mizigo mikubwa zaidi huwekwa katika kiziizi cha kushirikiwa. Viziizi vya kushirikiwa vina vichwa vya aina mbili: kiziizi cha kawaida huweka `RcShared` cha baiti 16 na mzigo katika ugawaji uleule; kichwa kilichotenganishwa `DetachedShared` hugawiwa kando, kikielekeza kiziizi ghafi chenye ukubwa kamili. Ni `LocalBuf` pekee inayotekeleza `Clone`: mzigo wa ndani hunakiliwa baiti kwa baiti, mzigo tuli hushirikiwa, na idadi ya marejeleo ya kiziizi cha kushirikiwa huongezwa kwa moja.

`LocalBuf` hutekeleza `Deref<Target = [u8]>` na `AsRef<[u8]>`, huku `LocalBufMut` ikiongeza pia `DerefMut` na `AsMut<[u8]>`.

- `INLINE_CAP`: kikomo cha juu cha mzigo wa ndani, thamani ya kudumu ni 23.
- `new` / `from_static`: thamani tupu haitajiri; mzigo thabiti haitanuki.
- `copy_from_slice`: inakamua mzigo kwenye thamani ya ndani au kwenye blok ya kawaida ya pamoja.
- `from_vec`: mzigo usio zaidi ya `INLINE_CAP` hukopiwa wa ndani; mzigo mkubwa zaidi hunakata ugawaji wa heap wa `Vec` moja kwa moja, haikopii wala haigawi upya; vektu tupu hutengenezwa kwa nukuu ya kawaida na kufutwa yenyewe.
- `len` / `is_empty` / `as_slice`: baiti zinazonekana.
- `slice`: mzigo wa ndani unanukuliwa thamani mpya ya ndani; mzigo thabiti na block ya pamoja wanashiriki bila kopii; block ya pamoja inapita kwa kuongeza kwanza kisha kuelekeza kielelezi.
- `split_to` / `split_off`: kutengeneza baiti zinazonekana kwenye sehemu mbili; block ya pamoja huongeza rejeleo tu na kuelekeza kielelezi; mzigo wa ndani unanukuliwa mahali.
- `try_into_mut`: hushinda tu wakati mzigo ni blok ya kawaida ya pamoja au kichwa kilichotengwa na `ref_cnt == 1`; wa ndani, wa thabiti, bado wamekuwa na mwenyeji mwingine, na blok za punzi zote zinarudishwa kama zilizokuwa. Kichwa kilichotengwa kinaondoka kichwa pia, kikirejeshe kwenye bafaa iliyoandika bila kichwa kwa misingi na uwezo wa awali. Inashinda wakati `len > 0`, kutoka `ptr` hadi mwisho wa blok inaweza kuandikwa; `len == 0` hurudisha mwongojo peke yake.

`IoBuf::into_raw` ya `LocalBuf` inapandisha mzigo wa ndani usiotupu block ya pamoja; kuhamishwa token halifanyai anwani iliyompatia kiume; mzigo wa ndani utupu unarudisha anwani uliloangamizwa yenye urefu sifuri. Token `LocalRaw` inahudumia thamani ya awali kamili; `from_raw` inainukuta moja kwa moja.

`LocalBufMut` haina njia ya ndani, wala haitimzi `Clone`: `with_cap` wakati `cap > 0` hugawia moja kwa moja blok chumvi bila kichwa ya baiti hasa `cap`, haijui kichwa chochote, kwa hiyo ombi la 4 KiB linapata kwa usahihi ukubwa wa 4 KiB wa mwalizaji; `cap == 0` kama `new` hayagawii. Kifo la peke yake hurudisha blok chumvi moja kwa moja.

- `new` / `with_cap` / `with_shared_cap`: kuunda thamani tupu, kugawa kiziizi ghafi chenye baiti `cap` hasa, au kugawa kichwa cha kushirikiwa na mzigo kwa ugawaji mmoja, ili `freeze` inayofuata iweze kukabidhi moja kwa moja.
- `len` / `cap` / `is_empty` / `remaining_mut`: urefu unaoonekana, uwezo, kuamini utupu na zilizobaki zinazoweza kuandikwa.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: kusoma na kuandika baiti zinazonekana na kurekebisha urefu; `set_len` ni `unsafe`.
- `clear`: inaficha baiti zote, na wakati ni mwenyeji pekee inarudisha mwongojo uliokwama mwanzo kwenye uwezo; kichwa kilichotengwa kinaondoka kichwa pia, kikirejeshe kwenye hali ya bila kichwa.
- `reserve`: uwezo uliobaki uthiti haiugawii; ni mwenyeji pekee na blok nzima inatosha, inasogea mwongojo kwenye mwanzo wa blok na kurudisha mwongojo; vinginevyo hugawia blok chumvi mpya, uwezo ni thamani ya juu zaidi kati ya `len + additional`, `GROW_MIN` (64) na mara mbili ya uwezo wa zamani, kisha hukamua mwongojo.
- `put_slice` / `put_u8`: kwanza inahakikisha nafasi kisha inongeza.
- `split_to_frozen` / `freeze`: huamuru baiti za kwanza `at` au awamu nzima kwenye `LocalBuf` ya kusoma tu, ikishiriana blok hiyo hiyo na kiwango kisicholingana na thamani inayobadilika; blok bila kichwa ya kwanza kushiriki inapata kichwa kilichotengwa, `freeze` kwa mzigo usio zaidi ya `INLINE_CAP` hubadilisha kukamua wa ndani na kufuta blok chumvi.

`LocalMutRaw` ni token inayopatwa kiume; `into_raw` ya `LocalBufMut` inapeleka mbele unaoonekana; `into_raw_mut` inapeleka uwezo mzima.

### Ukubwa wa kurasa na uandikishaji

`ALIGN_4K` (4096) ni uandikishaji dogo tu wa I/O moja kwa moja, si sawa na ukurasa wa msingi wa kichwa: ukurasa wa msingi wa Apple Silicon ni KiB 16, baadhi ya Linux ya arm64 ni KiB 64. Urefu wa usajili wa `PageArena`, mpanga wa usajili wa `discard_range`, na mareferesho ya `F_NOCACHE`/andika moja kwa moja ya kifaa chenyewe lazima kufafanuliwa kwa ukurasa wa msingi.

- `page_byte`: ukurasa wa msingi wa mchakato uliopo, kwenye Unix unachambuliwa na `sysconf(_SC_PAGESIZE)`; wakati wa `feature = "std"` hutumia `OnceLock` kuhifadhi mara moja tu, jenga la `no_std + alloc` linauliza kila mara, halitumii `OnceLock`; Windows, Miri, na mstari wa chini hutegemea kwenye `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`, I/O moja kwa moja na uhamisho wa kiwango cha maelezo bila kumbukumbu hutumia kipimo hiki moja.
- `page_round_up` / `page_round_down`: kupeleka urefu juu/chini hadi ukurasa kamili wa msingi; ukimelika wa kupanda huangukia kwenye `usize::MAX`, wakati wa makusanyo yanavyohitajika, uchunguzi wa mpanga unakatalia.
- `PageArena`: `try_new` hupanda uwezo hadi ukurasa kamili wa msingi, `len` daima ni zidisha kamili ya ukurasa wa msingi; `discard_range` inasuka ndani tu hadi ukurasa kamili wa msingi, kiasi cha kurasa kulinganishi haitajibu data ya kurasa ndogo zisizofifia bado ziko hai.

### Kundi la Mablock ya Kurasa

`SizeClass` ni daraja tano la ukubwa wa block; `CLASS_CNT` ni 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` kwa mstari ni 1, 2, 4, 16 na 64 KB.
- `block_per_arena`: daraja tatu ya kwanza kila eneo la kurasa block 64; `K16` block 32; `K64` block 16.
- `arena_byte_len`: ukubwa wa block kwa idadi ya block; daima ni kiasi cha 4KB.
- `for_size`: daraja ndogo linachoshika ukubwa huo; sifuri au juu ya 64 KB inarudisha `None`.

`PoolCfg` inaeleza mbinu za kudhibiti upotevu; `new` kwa sasa haitunza eneo la kurasa block; inaruhusiwa baada ya hatua mbili zote za kupumzika.

- `with_min_keep_arena` / `min_keep_arena`: idadi ya eneo la kurasa block iliyobaki wakati wa kupumzika kwa kila daraja.
- `with_idle_tick_min` / `idle_tick_min`: idadi ya hatua za kupumzika kabla ya kuruhusu udhibiti wa upotevu.

`BufPool` inashika matangi matano ya blok za ukurasa kwenye kiini kimoja, kila tangi la blok za ukurasa linatoka moja kwa moja kutoka kwenye kerneli, hali ya blok inapachikwa kwenye ramani ya biti ya `u64`: biti za upatikanaji za blok 64 za kwanza za ukurasa zinaonekana kwenye tangi, nyingi ziniwekwa kwenye ramani ya biti ya ziada. Ugawaji na ukurujishaji ni njia moto za ndani; wakati wa ukurujishaji, tu tangi la blok za ukurasa linalobadilika kutoka kwa jumla kuwa na nafasi tupu ndilo linalandika biti ya upatikanaji, hali nyingine hazigumbuki ramani ya biti. Hali ya tangi inawekwa kwenye `UnsafeCell`, kila vitendo vinauketi kwa mamlaka pekee mara moja ndani ya wito mmoja na kumaliza mara moja, halitengenezi mgongano wa ukutia wala hakulipi ukaguzi wa wakati wa utendaji wa `RefCell`; `handle_cnt` inawekwa kwenye uga wa kwanza wa muundo, inashiriana mstari wa kumbukumbu wa kwanza na hesabu ya `Rc` na uga moto wa tangi la kwanza, njia ya ukurujishaji huchukua mara moja kwanza, kisha inahitimu ikiwa inagusa hali ya nafasi tupu.

- `new` / `with_cfg` / `cfg`: kutengeneza kundi na kusoma au kurekebisha mbinu.
- `alloc` / `alloc_for`: kupa block ya daraja linaloanishwa au daraja ndogo linaloshika ukubwa; ya pili inapata sifuri na ukubwa wa nje inarudisha `None`.
- `trim_idle_rss`: Hupokea makadirio ya nanosekundi yanayoendelea mbele, hukadiria kiwango cha juu kwa wastani unaoendelea ulio uzaniwa kwa eksponenti ya nambari kamili, huaondoa ramani ya maeneo ya blaki za ukurasa zisizotumika au huzitupa ukurasa wa kudumisha palepale, huku pia ikitoa vichwa vilivyofungwa vilivyohifadhiwa; hurudisha idadi ya zilizorejeshwa.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: idadi ya viziizi hai vya daraja moja au madaraja yote, idadi ya maeneo ya viziizi ya kurasa yaliyowekwa kwenye ramani, na idadi ya baiti zilizowekwa kwenye ramani.
- Kunukuta huongeza hesabu ya mtaji tu; wakati mtaji wa mwisho unalazimishwa, eneo la kurasa block linalopumzika kombe hufuta muungano moja kwa moja; eneo linalofanya kazi linarudishwa mara block ya mwisho inarudi.
- `PoolInner` inatekeleza `ReclaimHook`, na `on_reclaim` ya `BufPool` huutumia kazi hadi `trim_idle_rss`; kigezo cha `has_reclaim` kinalingana na akiba ya hali thabiti ya `trim_idle_rss`. Sehemu za kipande cha ukumbi zilizohifadhiwa katika hali thabiti na ambazo vipande vya kudumu vimeondolewa hazihesabiki kuwa zinavyoweza kurejeshwa; mzunguko wa mapumziko unaweza kulala kwa muda mrefu.
- `reclaim_weak`: inarudisha `Weak<dyn ReclaimHook>` iliyounganishwa na hali ya mpoe wa pamoja. Kiambishi huchepuka kwenye eneo la kundi la kurasa, wakati kichwa kinarejisitra kiambishi cha usajili hakuna haja ya kubaki na `Rc<BufPool>` ambayo imeundwa kwa ajili ya `Weak` pekee.

`PooledBuf` ni block inayoweza kuandika inayotolewa; kufuta, kufumisha au kutolewa token hurudisha block kwenye eneo la kurasa block.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: urefu unaoonekana, ukubwa wa block, daraja na kurekebisha urefu.
- `as_slice` / `as_mut_slice` / `set_len`: baiti zinazonekana na kurekebisha urefu kwa `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: Hutoa mwonekano usioanzishwa wa blaki nzima pamoja na anwani ya baiti ya kwanza, bila kuathiriwa na ukataji wa `len`; watumiaji wanaohifadhi nafasi ya ziada ya mbele/nyuma wanaweza kufikia moja kwa moja ofseti yoyote hata `len` iwe sifuri, bila kuhitaji kuhifadhi anwani ya msingi wenyewe. `as_uninit_mut` ni mbinu ya `unsafe`, na mteuzi lazima ahakikishe kifungu cha mbele kinachoonekana kimeanzishwa tayari.
- `open_mut`: kunusurisha urefu unaonekana hadi `offset + need` na kurudisha sehemu inayoweza kuandikwa, kukwepa kufuta kwa sifuri kwa upate katika visakani vilivyojikaza kikamilifu; kufuta kwa sifuri eneo la mwisho lisiloandikwa kwa mahitaji tu ikiwa mantiki ya kishakani kamili imedhulishwa kupitia onyesho lisilojikaza.
- `freeze`: Hufunga baiti zinazoonekana na kuzigeuza kuwa `LocalBuf`, huku kichwa kikibadilishwa kuwa kichwa cha blaki chenye kaiti binafsi ya kutoa; kichwa huchukuliwa kutoka kwenye hifadhi ya bwawa, hurudishwa na kuhifadhiwa tena mwonekano wa mwisho unapopanguliwa, na katika hali thabiti hakuna ugawaji unapofungwa wala kutoa. Hata kama mikanda yote ya bwawa imepanguliwa, blaki bado hurudishwa katika eneo sahihi la blaki za ukurasa; thamani tupu hurudishwa moja kwa moja.
- Inatekeleza `IoBuf`, `IoBufMut` na `SetLen`; token `PooledRaw` inahudumia block nzima.

### Mchanganyiko

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` na `WriteAtRentExt` haziutekelezwa kwa hali zote zinazolingana; huzungusha `impl Future` iliyo asili; haidhibiti.

- `read_exact`: inajaza `0..buf_cap()`; ziara ya kwanza inampa bafaa moja kwa moja kwa mtiririko, haina kutumia `Slice`, imejaza inarudi, ni sehemu tu au `Interrupted` inayoingia kwenye mzunguko wa kuendelea; uwezo wa sifuri hushinda moja kwa moja, kupita `u32::MAX` hurujishwa kabla ya kutoa; chanzo linakhatma mapema inaripoti `UnexpectedEof`, mtiririko unapunguza bafaa inaripoti `InvalidData`.
- `write_all`: hutoa awamu nzima iliyoandikwa; ziara ya kwanza pia inatoa bafaa moja kwa moja, imeandika mara moja inarudi; mpokeaji haijubi kilele cha baiti inaripoti `WriteZero`.
- `write_vec_all`: kuandika vektoru yote kulingana na `total_len`, baada ya kuandika sehemu kichwa cha ndani huficha baibiti zilizokubaliwa, mzunguko unaifuatia anasimama mahali sahihi; inarudisha `(matokeo, idadi ya baibiti zilizokubaliwa, vektoru ya awali)`, kushindwani pia hutoa kichwa kilichoundwa, waandaaji anaamua kulinganisha kuzungusha sehemu yote.
- `write_pair_all`: hutuma vipande viwili vya ukumbi kwa mara moja kupitia `IoPair`; ikiwa tabaka la usafirishaji halijapokea baiti yoyote na linakataa kuandika kwa kutawanyisha na kuunganisha kwa `Unsupported`, hutarudisha kiotomatiki kwa `write_all` mbili za mfululizo na kurudisha vipande hivyo viwili vya ukumbi kama ilivyo.
- `read_exact_at`: kwa `&self` kusoma mstari kutoka `off`; offset inasonga kwa maendeleo; kupata offset zaidi ya `u64` inarudisha `BufError::OffsetOverflow`.
- `write_all_at`: huandika sehemu yote ya mwanzo iliyoanzishwa katika nafasi iliyobainishwa kwa kutumia `&self`, na kuruhusu uandikaji sambamba wa sehemu zisizokatana kwenye kishikilio kilekile.

Kila mbinu inapokosa, buffa inarudishwa na kosa.

### Kunukia Msimamizi

`copy_managed` na `copy_managed_pooled` zinaandika kila dirisha kinachotolewa na msomizi wa usimamizi kwenye mzunguko wa kuandika; dirisha kwanza kunukiwa kwenye hifadhi ya muda, kisha `consume` hufuta; kisha inampa mzunguko wa kuandika; hivyo kuandika haimtumii hifadhi ya mzunguko wa msomizi.

- Zote mbili zinasiri mzunguko mmoja: mahali ya muda hujikita tena wakati uwezo haujitoa kwa dirisha la sasa, vinginevine hutumiwa tena; dirisha hawekwa mwanza kwenye mahali ya muda kama asili na `set_len`, kisha `consume` hutoa.
- `copy_managed`: mzunguko wa kwanza hujenga mahali ya muda la `LocalBufMut` bila kichwa cha KB 64 iliyo imara.
- `copy_managed_pooled`: zamu ya kwanza inapata block ndogo zaidi zinazoshika ukubwa wa dirisha kutoka kundi; dirija linapongezeka hufika hadi `K64`; zaidi ya daraja zote inarudisha `InvalidInput`; block ya hifadhi kutoka kundi; kushindwa au kufutisha inarudishwa moja kwa moja.
- Zote zinarudisha jumla ya baiti mzunguko wa kuandika ulizokubali; ukubwa unapozidi `u64` inarudisha `InvalidData`.

Tofauti zao ni kwenye chanzo cha hifadhi: ya kwanza inatengeneza block ya heap; ya pili inatumia block ya kundi.

### Sifa na milango ya kukusanya

Chaguo-msingi huwasha `std`; kwa kuizuiliwa, hujengwa kwa `#![no_std]` + `alloc`, inaweza kutumika kwenye lengo la bila mfumo wa uendeshaji kama `aarch64-unknown-none`, `x86_64-unknown-none` n.k.

- `default = ["std"]`: huhifadhi tabia ya mwenyewe bila mabadiliko.
- `std`: Hiongeza tu ubadilishaji wa `std::io::Error`, pamoja na kuipitisha moja kwa moja `hio_trait/std` na `thiserror/std`.
- Utegenzi wa `libc` ya Unix huzima sifa za chaguo-msingi, kwa hivyo jenga la `#![no_std]` la `--no-default-features` linaweza kutumika.

Bila `std`, `BufError` bado inaweza kubadilishwa kuwa `hio_trait::IoError`, ni mabadiliko ya `std::io::Error` pekee yaliyo daimwa. Makusanyo ya kundi la kurasa kwa lengo la mstari wa chini hupita `alloc_zeroed` ya mkusanyaji wa jumla, kutoa hupita `dealloc`, `discard_chunk` inarudisha `false`.

### Makosa

`BufError` ina mabadili mitatu: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }`, na `OffsetOverflow { off, delta }`. Wakati wa `std` kuwa imewashwa, mabadiliko ya `io::Error` husambazwa kwa usawa kwenye `InvalidInput`; kwenye mchanganyiko wowote wa sifa inaweza kubadilishwa kuwa `hio_trait::IoError`.

## Maelezo ya Tathmini ya Utendaji

${ ./bench/detail.md }
