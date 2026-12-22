# hio_buf

Sreang bhonn buafar an riththíme hio: soláthraíonn sí gáistear comhchuingithe, amharcraí dlúithe, úinéaracht áitiúil neamhadamach, poolad blocanna comhchuingithe le leathanach, agus comhcheanglaitheoiranna léimh/scríobh saor ó ghábhal do lúibimphionsú aon-dháileog.

Glaonna léimh/scríobh críochnaithe: fadtí a bheidh an croí ag coinneáil an bhuaicrú, ní féidir leis an spás úsáideora comhadóga deimhinneacha a fhágáil; tar éis an tuairim, caithfear an buafar a chur ar ais gan athrú. Déanann `hio_buf` na srianuithe seo soladú i ngnéithe: fanann seoltaí cobhsaí tríd an saolré, tugtar úinéaracht uileas amach agus athchóirítear í, agus ní scaoileann teip ná cur in áirit gábhal ar bith.

## Measúnú Feidhmíochta

${ ./bench.md }

## Príomhthréithe

- Ní fhágann an seoladh aon ailiús: gleacaíonn an leictreon an t-ualach iomlán, agus ní bhíonn tagairt chluasach ann le linn úsáid an núicléas.
- Seoltachan cobhsaí: ardaítear ualaigh inmheánacha go bloc roinnte sular seolann iad don núicléas; ní dhéanann bogadh an leictreona an pointeoir neamhbhailí.
- Radharc tiodhánach: stórtar éagthartaí i `u32`; ní dhéanann roinnt aonair aon socrú.
- Comhairle neamh-adamach: ar chatar amháin, coinnítear líon inallaithe le slán-uimhir, gan ordún adamach.
- Úinéir athshamhailte dlúite: úsáideann `LocalBufMut` `Backing` marcáilte chun "gábhal amh" agus "cearnach roinnte" a chomhphraimiú laistigh de 32 bheart; níl níos mó réimse seoltaí bhunaithe ar leith ag teastáil don bhailiú tosaigh.
- Conaí ghabhála amháin: glacann `LocalBufMut::with_shared_cap` cearnach agus iolra go díreach, ansin aistríonn `freeze` an chearnach atá ann cheana, ag sábháil an dara ghabháil.
- Staitisticí blocanna beo: comhshuimeann `BufPool::total_live_block_cnt` líon na mbloic in úsáid trasna cúig rang méide.
- Comhtháthú gan chóipeáil: ní aistrítear ach úinéireacht ag reo; aisíochtair an bloc nuair a scaoiltear an radharc deireanach; caomhnaítear na ceannchuda sa phúl le hathúsáid; ní dhéanann reo sa staid sheasta aon leithdháileadh.
- Uirlisí comhtháite dlútha: tá `PooledBuf` agus `ManagedBuf` 24 bhaitéad i gcónaí; brúitear an fhad, an leibhéal, agus comhartha an tsioláin isteach in `u32` amháin.
- Athfheidhmiú saor in oileáin: cinnitear díléaráid nó éirí as in-áit ar leithéid ghníomhach ard.
- Aontacht mhéid leathanaigh: léann `page_byte` leathanach bonn an phróisis, glacann `io_align` an ceann is mó eatarthu agus `ALIGN_4K`, cuirtear `page_round_up` / `page_round_down` chun leas a bhaint as le léarscáileáil blocanna leathanaigh agus anail bhailithe; ní chuirfear leathanaigh 16 KiB Apple Silicon in áireamh mar 4 KiB.
- Ní chailleann an bufairís ar éagóir: seolann an comhdhéantóir an earráid agus an bufairís le chéile ar ais.
- Réamhshoc `no_std` + `alloc`: is féidir é a chomhcheangal ar thairgthe gan chóras oibriúcháin, ní chuireann `std` ach tionchar earráide na leabharlann chaighniúla leis.

## Leagan comhaid

- `src/lib.rs`: aschur modúil; gach teip phoiblí á importáil ó bhun an crate.
- `src/error.rs`: `BufError` agus traschur go `io::Error`.
- `src/sys.rs`: glaoigh córais phríobáideacha agus gléas méide leathanaigh, comharthaí leathanach mór, léarscáileáil agus scaoileadh blocanna leathanaigh, dírigh leathanaigh áitrithe.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` agus `AlignedBuf`.
- `src/slice.rs`: `Slice` agus treiseacha roinnte `IoBufExt`, `IoBufMutExt` ar an dá thaobh léimha/scríobhtha.
- `src/local/`: `LocalBuf`, `LocalBufMut` agus comharthaí `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` agus `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` agus `ManagedBuf`, le buafair faighte bainistithe a athúsáid ag cúlaí comhgha network; déanann `new` `buf_len` a pharsáil go rang méide ag tógáil agus a ghléas, glacann `acquire` bloc ón gcéim sin go díreach, agus tuairisceodh nach gá nuair a sháraítear an chéim is airde.
- `src/comb.rs`: ceithre theip chomhdhéantóra, agus `copy_managed` agus `copy_managed_pooled`.
- `examples/buf_basic.rs`: taispeáint iomlán in-oibrithe.

## Úsáid agus comhéag

```rust
//! Réabhdhéantóireacht chúigí bhunaidh `hio_buf`: gáistear comhchuingithe agus amharcraí dlúithe, úinéaracht áitiúil neamhadamach,
//! poolad blocanna leathanaigh comhchuingithe le leathanach, agus comhcheanglaitheoir sreafa ar bhonn iarrta,
//! gach ceann díobh tiomnaithe ag feidmitheoir aonfhaidhse simplí trasna aistríochta roinnte shamhalta.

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

/// Iompraíonn `fut` go críochnú ar an snáithe reatha.
///
/// Críochnaíonn gach aistríocht shamhalta thíos gan fanacht le cur in áirit; lúib bheagach amháin go leor.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Foinse roinne: ar a mhéad `frag` bheart a thugann gach `read` amháin amach.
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
    // SLÁINE: Tionscnaíonn an cóipeáil thíos `0..take` go díreach, agus foilsíonn `set_len` an raon céanna.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: Ó `pos` laistigh den iolra, tá `take` bearta inlute,
    // agus tá `buf_cap()` bearta in-éirí ag an mbuafar sprioc.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: chomhlán an cóip thuas na chéad `take` bearta go cruinn.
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

/// Sprioc roinne: ar a mhéad `frag` bearta a ghlacann gach `write` amháin isteach.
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
      // SAFETY: tar éis an bhreacadh, tá tairseach bhailí ag gach buafar féin-úinéireachta,
      // agus fanann `take` laistigh den raon inluite sin.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: is é `raw` an ceo amháin neamh-athchóirithe sa ghlaonna seo.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Foinse bhainistithe: ar a mhéad `frag` bearta a iarrann `fill_buf` mar fhuinneog.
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
  // Gáistear comhchuingithe agus amharcraí dlúithe. Osclaíonn `slice_mut` fuinneog in-éirí,
  // líonann `read_exact` í, taisceann `into_inner` an t-úinéir, ansin léann `slice`
  // an réamhphíosa eangaithe, gan ghabhal eile.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Cuimsítear dhá bhuaifear féin-úinéireachta ina n-aon veictear scaipthe-agúir don ghlaoinne amháin.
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

  // Úinéaracht áitiúil. Conaíonn an réamhphíosa coinnithe agus an deireann coinnithe ar an gábhal céanna,
  // ní dhéanann gearradh cóip, agus bailítear an bloc nuair a bhíonn sí mar úinéir aonach.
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

  // Poolad blocanna leathanaigh. Glac tairseach ón gcéim is lú oiriúnach, líonann léamh roinne í agus a choinní gan chópú;
  // nuair a dhíothítear an t-amharc coinnithe, taisctear an bloc, agus díleictítear réigiún na mbloic leathanaigh inois ar an gcéad ghearradh eile.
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

  // Comhcheanglaitheoir ar bhonn iarrach. Líonann `read_exact` an fhoinse roinne, ceann `write_all` an sprioc roinne,
  // agus ligann `copy_managed_pooled` don fhuinneog an léamaire bhainistithe sreabhadh trí an bhloc phooláilte chéanna.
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

Féach [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) le haghaidh léirithe iomláine inbhainte.

## Comhéag

### Stóráil ailíneáilte

Tá seoladh tosaigh `AlignedBuf` ailínithe le `ALIGN_4K` (4096 bheart); is 24 bheart é an struchtúr, in-úsáid le haghaidh léamh/scríobh díreach; gleacaíonn sé allocation mionsonrúil iomlán, féadann sé a bheith á shiúil thar snáithintí, ach ní roinneann sé bearta in-éireach.

- `try_with_cap` / `with_cap`: socróidh `cap` bheart, fad in-éireach nialas; nuair nach féidir an leagan a léiriú, tabharann an ceann is mó `BufError::CapOverflow`, agus déanann an ceann eile panic.
- `with_zeroed`: socróidh `cap` bheart agus nialas, fad in-éireach cothrom leis an toillead.
- `from_slice`: socróidh agus cóipeálfaidh `src`, fad in-éireach cothrom le fad an ghearra.
- `cap` / `len` / `is_empty`: toillead, fad in-éireach agus breaithne.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: seoladh an chéad bheart agus réamh-theanga in-éireach.
- `clear` / `truncate` / `set_len`: chun gach baitéamh a choinneáladh, a ghearradh, agus an fhad infheicthe a choigeartú; tá `set_len` `unsafe`, agus caithfidh an t-úsáideoir a chinntiú nach sáraíonn an fhad nua an toilleadh.

Úsáideann fánaonn seoladh cluasach le `ALIGN_4K`; tá gearr nialas-faid léiteach fós bailí; tagann `Deref`, `AsRef` agus `AsMut` go léir chuig an réamh-theanga in-éireach. Is é `IoBuf` leictreon a sholáthraíonn seoladh, toillead agus fad; cuirtear `IoBufMut` an toillead iomlán chuig an núicléas ar a gcómh.

### Radharc tiodhánach

Tá `Slice<B>` ag glacadh `start..end` os cionn an bhuaicrú bhunúsach, dhá bhrathnú pacáilte ina `u32`; is 32 bheart é `Slice<Vec<u8>>` ar thairgthe 64- bit agus 20 bheart ar thairgthe 32- bit; ní dhéanann athghearradh gábhal ar bith.

- `Slice::new` / `new_mut`: seiceáil an raon de réir an réamh-theanga nialaithe agus an toillead in-éireach; má théann sé thar an teorainn, tabharann `BufError::SliceOutOfBound`; má theastaíonn éagthart deiridh ón `u32`, tabharann `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: faigh an t-ualach nó é a úsáid; déanann an dá cheann is mó an radharc a dhéantach.
- `start` / `end` / `range`: éagthartaí absalúite sa mbufairís bhunúsach.
- `flatten`: cuimsíonn dhá shraith amhairc ina aon, na brathnuithe i gcomparáid leis an buafar is ceannlúsa.
- `IoBufExt::try_slice` / `slice`: gearr radharc as gach bufairís léamh-amháin; déanann `slice` panic ar égthartú.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: gearr radharc in-éireach as gach bufairís in-éireach.

Cumasaíonn `Slice` `IoBuf`, `IoBufMut` agus `SetLen`: nuair a bhraistear, bogtar an seoladh bunúsach go dtí an tús in-éireach; gleacaíonn an leictreon an allocation iomlán; nuair a athbheartaítear, tóghtar an radharc céanna ón leictreon.

### Veictear dé-threoshneach

Is é `IoPair<A, B>` péire dhá bhufairís, réimse oscailte, a fhéadann dhá théacs a sheoladh i nglao amháin.

- `new` / `into_inner`: pacáil agus tógáil ar an dá ualú.
- `IoVecBuf`: is 2 an `vec_len` i gcónaí; is é suim dá fhad nialaithe an `total_len`; scriobhann `into_raw_vec` go hard an dá réimse.
- `IoVecBufMut`: is é suim dá thaillead an `total_cap`; scriobhann `into_raw_mut_vec` go hard an dá réimse in-éireach; líonann `set_vec_len` an chéad chuid ar dtús ansin socróidh an dara cuid.

Nuair a bhraistear an chéad bufairís, ghlacann an coscomh an leictreon; má panic an dara ceann, cuireann an coscomh an chéad cheann ar ais — ní shleachtaíonn, ní dhéantar athscorthú.

### Ualú áitiúil

Níl `LocalBuf` agus `LocalBufMut` ach ar chatar amháin; bíonn comhairle tagartha i `Cell<u32>`; sainithe gan `Send` ná `Sync`.

Tá trí dhóshábháil stórála ag `LocalBuf`: coinnítear thacsán atá níos lú ná `INLINE_CAP` (23 bpeit) sa luach féin; iarmharan thacsán statach ó `&'static [u8]`; cuirtear thacsán níos mó isteach i mbloc comhroinnte. Tá dhá cheann ag na bloic chomhroinnte: sa bhloc ghinearálta, coinnítear 16 bpeit `RcShared` agus an tacsán sa ranníocadh céanna; aictear an ceann scarthe `DetachedShared` ar leith, agus comharthaíonn sé bloc amh de mhéid beacht. Is é `LocalBuf` amháin a chuireann `Clone` i bhfeidhm: cópáiltear thacsán inlíne bpeit ar bpeit, roinntear thacsán statach, agus méadaítear bloic chomhroinnte.

Cuireann `LocalBuf` `Deref<Target = [u8]>` agus `AsRef<[u8]>` i bhfeidhm, agus caitheann `LocalBufMut` `DerefMut` agus `AsMut<[u8]>` ina theannta sin.

- `INLINE_CAP`: teorainn thacsáin inlíne, tairiseach 23.
- `new` / `from_static`: ní dhéanann fánaonn allocation; ní dhéanann ualaigh staitseacha cóipeáil.
- `copy_from_slice`: copáiltear an t-ualach isteach sa luach inléin nó sa bhloc ghinearálta roinnte.
- `from_vec`: copáiltear ualaigh nach mbíonn níos mó ná `INLINE_CAP` go hinléin; glacann ualaigh níos mó le hathchuing `Vec` go díreach, gan aon chopaí agus gan aghnuíocht; déantar an chopaí ghinearálta ar veacal folamh agus scaoiltear a aghnuíocht féin.
- `len` / `is_empty` / `as_slice`: bearta in-éireach.
- `slice`: ualaigh inmheánacha → cóip nua inmheánach; ualaigh staitseacha agus bloic roinnte → gan chópáil, bloc roinnte +1 ar dtús ansin pointeoir ar aghaidh.
- `split_to` / `split_off`: ag pointe sonrach, roinn na bearta in-éireach ina dhá chuid; bloc roinnte → tagairt + agus pointeoir bog; ualaigh inmheánacha → cóip in-áit.
- `try_into_mut`: níl sé ríthiúnach ach amháin nuair atá an t-ualach ina bhloc ghinearálta roinnte nó ina bhloc cheann scartha agus `ref_cnt == 1`; fillear inléin, staiticiúil, nuair a bhfuil úinéirí eile fós ann, agus bloic poolaithe gan athrú. Scarann bloic cheann scartha an cheann freisin, agus déanann sí an comhráiteacht arís mar bhualán amha scríobhtha gan cheann, ag úsáid an áit chadhalacha agus an chumhachta bhunaidh. Nuair a n-éiríonn, má tá `len > 0`, tá gach rud ó `ptr` go deireadh na bloic scríofaíochtúla; má tá `len == 0`, scaoiltear an réigiún tosaigh go dírect.

`IoBuf::into_raw` do `LocalBuf`: ualaigh inmheánacha neamhnialas → ardaítear go bloc roinnte, ní dhéanann bogadh an leictreona an seoladh don núicléas neamhbhailí; fánaonn inmheánach → seoladh cluasach le fad nialas. Gníomhaíonn an leictreon `LocalRaw` an luach bunaidh iomlán; `from_raw` a fhilleann.

Níl bealach inléin ag `LocalBufMut`, agus ní chuireann sé `Clone` i bhfeidhm: aghnaíonn `with_cap` bloic amha gan cheann de mhéid cruinn `cap` baidrián nuair `cap > 0`, gan aon cheann a chur leis, mar sin téann iarratas 4 KiB go dírect isteach i gclás méide 4 KiB den ghiniúinín; ní dhéanann `cap == 0` aghnuíocht ar bith, mar an gcéanna le `new`. Scaoileann dí-ghníomhachtú aonairíoch an bloic amha go dírect.

- `new` / `with_cap` / `with_shared_cap`: cruthaíonn siad luach folamh, aicteann siad bloc amh díreach `cap` bpeit, nó aicteann siad an ceann comhroinnte agus an tacsán i rith amháin, ionas gur féidir le `freeze` ina dhiaidh sin iad a ghabháil go díreach.
- `len` / `cap` / `is_empty` / `remaining_mut`: fad in-éireach, toillead, breaithne, agus in-éireach fágtha.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: léamh/scríobh agus cothromú ar bhearta in-éireach; `set_len` is `unsafe`.
- `clear`: falaíonn gach baidrián, agus nuair gur é an t-únúinéir é, cuirtear an réigiún tosaigh saor ar an mbloc ar ais don chumhacht; scarann bloic cheann scartha an cheann freisin, agus déanann sí an comhráiteacht arís mar staid gan cheann.
- `reserve`: má tá an chumhacht fhágtha leor, ní aghnaítear; má é an t-únúinéir é agus tá an bhloc iomlán ináis, iompraítear an réigiún tosaigh ar ais go dtí tús na bloic agus scaoiltear é; ar a mhadh, aghnaítear bloic nua amha, tugtar an luach is mó as `len + additional`, `GROW_MIN` (64), agus faoi dhá an chumhacht seo chionn, agus copáiltear an réigiún tosaigh.
- `put_slice` / `put_u8`: cinntigh spás ar dtús, ansin cuir ar an gcéim.
- `split_to_frozen` / `freeze`: ghealaítear na chéad `at` baidrián nó an t-eangach iomlán i `LocalBuf` inléithe, agus ronnann sé an t-ábhar céanna leis an luach athraitheach gan aon chomhthartú; cuirtear ceann scartha le bloic gan cheann ag an gcéad uair a roinnítear, agus athraíonn `freeze` ualaigh nach mbíonn níos mó ná `INLINE_CAP` chun copáil inléin agus scaoileann an bloic amha.

Is é `LocalMutRaw` an leictreon don núicléas; `into_raw` do `LocalBufMut` seolann a réamh-theanga in-éireach; `into_raw_mut` seolann an toillead iomlán.

### Méid leathanaigh agus comhchuingiú

Níl `ALIGN_4K` (4096) ach comhchuingiú íocht I/O dhíreach, neamh-ionann le leathanach bonn an chroí: is é 16 KiB leathanach bonn Apple Silicon, agus 64 KiB i roinn de arm64 Linux. Caithfear fad léarscáile `PageArena`, anail bhailithe `discard_range`, agus brathnuithe `F_NOCACHE`/scríobh díreach na gcúlraí a ríomh de réir an leathanaigh bhoinn.

- `page_byte`: leathanach bonn an phróisis reatha, réitithe tríd `sysconf(_SC_PAGESIZE)` ar Unix; le `feature = "std"` glasáiltear é uair amháin trí `OnceLock`; i gcompruithe `no_std + alloc`, fiosraíonn sé gach uaire gan `OnceLock`; titeann Windows, Miri, agus míre gan OS ar `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`, gránúil aontaithe do I/O dhíreach agus aistrithe neamhghlasáilte ar leibhéal na ndearcadóraí.
- `page_round_up` / `page_round_down`: cruithigh fadanna suas/íocht go leathanaigh bhoinn iomlána; nuair a ascláraíonn an chruithigh suas, sáithítear go `usize::MAX`; deimhneacht a ghabháil fágtha ag seiceálacha leagan.
- `PageArena`: cruithigh `try_new` an ábhaltas suas go leathanaigh bhoinn iomlána; tá `len` i gcónaí iolair iomlán den leathanach bonn; ní laghdaíonn `discard_range` isteach ach go leathanaigh bhoinn iomlána; ní scriosfaidh raonta tras-leathanaigh sonra fo-leathanaigh fós-beo.

### Iomparach bloc-leathán

Is cúig theaghrann mhéide `SizeClass`; `CLASS_CNT` = 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` = 1, 2, 4, 16, 64 KB.
- `block_per_arena`: 64 bloc in aghaidh an iompairaigh leatháin do na trí theaghrán is mó; 32 do `K16`; 16 do `K64`.
- `arena_byte_len`: méid bloc × líon, i gcónaí iolraí de 4KB.
- `for_size`: an teaghrán is lú a bhfuil an méid ann; nialas nó > 64 KB → `None`.

`PoolCfg` a mhíníonn polasaí athfheidhmithe; `new` gan iomparacha leatháin a choinneáil mar réamhghnéis; athfheidhmiú tar éis dhá bheart saor in oileáin as a chéile.

- `with_min_keep_arena` / `min_keep_arena`: líon is lú iomparach leathán in aghaidh an theagranna le coinní mar shaor in oileáin.
- `with_idle_tick_min` / `idle_tick_min`: líon beart saor in oileáin as a chéile sular cheadófar athfheidhmiú.

Coimhdeann `BufPool` cúig áit bhloic phéige laistigh den núicléas amháin; maipálaidh gach áit bhloic phéige go dírect ón gcóras oibriúcháin, agus brúitear staid na m-bloic isteach i mbeirphictéir `u64`: beirpictéir inléin ar an mbacainn don chéad 64 áit bhloic phéige, agus an chuid eile i mbeirphictéir chomhlánaithe. Is cosáin te inléin iad an aghnuíocht agus an sábháil; ag sábháil, níl beirpictéir inléin a scríobhtar ach nuair a athraíonn áit bhloic phéige ó iomlán go folamh, agus ní thagann aon chás eile ar an mbeirphictéir. Coinnítear staid na m-bacainní i `UnsafeCell`, agus ní ghlactar aon úsáid ar leor ach uair amháin san iarratas céanna agus scoirithear láithreach, mar sin ní tharlóidh coinbhliú úsáide, agus ní bhailítear costais seiceála rith-ama `RefCell`; tá `handle_cnt` sa chéad réimse den struchtúr, agus comhroinneann sé an chéad chaighin líne le comhaireamh `Rc` agus réimse te den chéad bhacainn; ar an bhealach sábhálaithe, lúithear é ar dtús, ansin cinnteofar an sraigh siar staid fhólamh.

- `new` / `with_cfg` / `cfg`: cruthaigh an t-iomparach agus faigh nó socraigh an pholasaí.
- `alloc` / `alloc_for`: glacadh bloc san teaghrán sainaitithe nó san teaghrán is lú a fhreagraíonn don mhéid; an dara ceann → `None` do nialas agus méid sárthar.
- `trim_idle_rss`: ghlacann sé léamh nananóiméad monatonach, meastann sé an leibhéal ard trí mheán gluaisithe meáite easponantúil slánuimhreacha, dímhapaíonn sé limistéir bhlócanna leathanaigh atá fágtha gan úsáid nó díbríonn sé leathanaigh sheasta in áit, agus scaolaíonn sé na ceannchuda reoite atá caomhsaithe ag an am céanna; tugann sé ar líon na n-aisíoc.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: bloic ghiniúnacha i ngrád amháin nó iomlán, réigiúin mhapáilte leathanach-bhloc, agus líon bpéite mhapáilte.
- Clóin → comhairle +1; nuair a scaoiltear an cuingeach deiridh, díléaráíonn iomparacha gan aon ghníomh láithreach; scaolfaidh iomparacha gníomhacha nuair a seolann an chéad bhloc deiridh.
- `PoolInner` cur síos a dhéanamh ar `ReclaimHook`; aistríonn `on_reclaim` de `BufPool` chuig `trim_idle_rss`; tá critéar `has_reclaim` comhsheasmhach le fóidíocht staide `trim_idle_rss` — ní áirítear limistéir bloic a choinníonn fóidíocht staide agus a bhfuil leatháin sheasta scriosta acu mar in-aisghabháilte, agus féadfaidh an timthriall saor codladh fada a dhéanamh.
- `reclaim_weak`: faannann sé `Weak<dyn ReclaimHook>` ceangailte le staid phhooláilte roinnte. Beo leis an réigiún blocanna leathanaigh an chrochlach; ní gá don chlistín a chlaonadh crochlacha bailithe coinní `Rc<BufPool>` atá ann ach as `Weak`.

Is é `PooledBuf` an bloc in-éireach a ghlacadh; díréimíonn, frithghníomhann nó scaoiltear an leictreon → seoladh ar ais don iomparach.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: fad in-éireach, méid bloic, teaghrán, agus cothromú.
- `as_slice` / `as_mut_slice` / `set_len`: bearta in-éireach agus cothromú `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: radharc neamhthionscnaithe ar an mbloc iomlán agus seolta an chéad bhaitéim, nach bhfuil faoi réir gearrthóige `len`; is féidir le t-úsáideoir a bhfuil headroom/tailroom aige seolta aon oibrithe a aimsiú go díreach fiú nuair atá `len` nialasach, gan gá bunseolta a choinneáil féin. Tá `as_uninit_mut` modh `unsafe`, agus caithfidh an t-úsáideoir a chinntiú go maiseann an réamhshlabhra infheicthe tionscnaithe.
- `open_mut`: Leathnaítear an fad léirithe go dtí `offset + need` de réir is gá agus slise scríofe a thabhairt ar ais; caithtear a tharaidh an nialú athchúrsamhach ar bhloic atá bailithe go hiomlán; ní nialaítear réigiúin neamhscríofa an choda deireannaigh de réir is gá ach amháin nuair a mhairtear semintic na bloic iomláine roimhe seo trí shraith neamhthábhaithe a scríobh.
- `freeze`: reoitear na baitéim infheicthe ina `LocalBuf`, agus athraítear an cheannchuid go ceannchuid blóic a bhfuil glaoch ar ais saincheaptha léi; tugtar an che
- Cumasaíonn `IoBuf`, `IoBufMut` agus `SetLen`; leictreon `PooledRaw` a ghlacann an t-ualach iomlán.

### Comhdhéantóirí

Cumasaíonn `ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` agus `WriteAtRentExt` do gach sruth oiriúnach go huathoibríneach; filleann `impl Future` naidiúnta, gan pacáistiú.

- `read_exact`: líonn sé an raon `0..buf_cap()`; sa chéad chuairt, tugtar an t-árasán go dírect don sruth, gan `Slice` air, agus nuair a bhíonn sé líonta, fillear; ní thagann sé isteach sa timpeallacht leanúnta ach nuair a bhíonn léamh páirteach ann nó `Interrupted`; má tá an chumhacht nialas, ríthiúnach go dírect; má théann sé thar `u32::MAX`, diúltaítear sula gcuirtear chuig an sruth; má chríochnaíonn an fhoins go luath, tugtar `UnexpectedEof`; má laghdaíonn an sruth an t-árasán, tugtar `InvalidData`.
- `write_all`: scríobhtar an réigiún tosaigh uilithe; sa chéad chuairt, tugtar an t-árasán go dírect freisin, agus nuair a scríobhtar go léir ag an am céanna, fillear; má nglacann an glacadóir gan aon baidrián, tugtar `WriteZero`.
- `write_vec_all`: scríobhann an veictear iomlán de réir `total_len`; tar éis scríobh páirteach, chealaíonn an cúrsaí inmharne na bearta glacta agus leanann an chéad chuar eile ón suíomh ceart; faannann sé `(torthaí, líon na mbearr glacta, an veictear bunaidh)`, agus ar teip, faannann an réamhphíosa scríofa chomh maith ionas a mheasann an glaoighéir an féidir athchur iomlán a dhéanamh.
- `write_pair_all`: trí `IoPair` a úsáid chun dhá bhafar a sheoladh in aon iarracht amháin; mura nglacann an ciseal tarchurtha aon bhiteanna agus má dhiúltaíonn sé do scríbhneoireacht scaipthe agus comhcheangailte le `Unsupported`, déantar aisghlao go huathoibríoch go dhá `write_all` seicheamhacha agus aistrítear an dá bhafar ar ais in ord bunaidh.
- `read_exact_at`: le `&self`, léamh áitiúil leanúnach ó `off`; bogann an éagthart de réir dul chun cinn; má théann suim éagthartha thar `u64` → `BufError::OffsetOverflow`.
- `write_all_at`: sgríobhann sé an réad tosaithe iomlán le `&self`, agus ligeann sé scríobh comhghreomhach ar sheicseanna scartha ar an lámhshéal céanna.

Má earráíonn aon mhodh, filleann an bufairís leis an earráid.

### Cóipeáil áriúil

`copy_managed` agus `copy_managed_pooled`: cuirtear an fuinneog a ghlacann an léitheoir áriúil ar gach glacadh isteach sa scríobh-chúigi; cóipeálfar an fuinneog go stóras sealadach ar dtús, ansin `consume` scart, ansin cuirtear chuig an scríobh-chúigi — ní úsáideann an scríobh an bufairís fhéideach an léitheora.

- Roinnidh an dá cheann an lúib céanna: ní athghlacann an seachamh ach nuair nach leor a ábhaltas don fhinneog reatha, seachain sin athúsáidtear é; dhéanann an fhinneog chéad chóip amh isteach sa seachamh agus `set_len`, ansin `consume` chun é a dhíghrádaíochtú.
- `copy_managed`: sa chéad chuar, glacann sé seachamh `LocalBufMut` gan cheannachán, 64 KB shainaithe.
- `copy_managed_pooled`: ar dtús, glacann an fuinneog méid ón iomparach sa teaghrán is lú a fhreagraíonn; má mhéadaíonn an fuinneog, ar a lúig go dtí `K64`; má théann sé thar gach teaghrán → `InvalidInput`; tá an stóras sealadach as an iomparach; ar teip nó cealaigh, seoladh díreach.
- Filleann an dá cheann an líon iomlán bearta a ghlac an scríobh-chúigi; má théann an comhairle thar `u64` → `InvalidData`.

Níl an t-éagsúlachadh ach an fhoinse stórais sealadaigh: bloc stáisiúin féin sa cheann is mó, bloc iompairaigh sa cheann eile.

### Gnéithe agus geataíocht chomhcheangailte

Tá `std` ginearálta ar bhun; nuair a chuirtear as é, comhchódáiltear an codáil le `#![no_std]` + `alloc`, rud a cheadaíonn é a úsáid ar spriocpointí gan córas oibriúcháin mar `aarch64-unknown-none`, `x86_64-unknown-none`.

- `default = ["std"]`: fanann iompar an óstí gan athrú.
- `std`：Cuirtear amháin tiontú `std::io::Error` leis, agus tarchuirtear `hio_trait/std` agus `thiserror/std`.
- Deimhníonn an spleáchán `libc` Unix na gnéithe réamhshocaithe, mar sin tá comhchomhcheangal `#![no_std]` le `--no-default-features` inúsáidte.

Gan `std`, is féidir `BufError` fós a thionchar go `hio_trait::IoError`; níl ach tionchar `std::io::Error` geataithe. Ar thairgthe gan OS, téann gábhal blocanna leathanaigh tríd `alloc_zeroed` an ghabhálaigh ginearálta, téann scaoileadh tríd `dealloc`, agus faannann `discard_chunk` `false`.

### Earráidí

Tá trí athróg ag `BufError`: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` agus `OffsetOverflow { off, delta }`. Le `std` i ngníomh, máipíonn an tionchar go `io::Error` go `InvalidInput` go hiomlán; faoi chomhcheangal gnéithe ar bith, is féidir é a thionchar go `hio_trait::IoError`.

## Mionsonraí Mheasúnaithe Fheidhmiúlachta

${ ./bench/detail.md }
