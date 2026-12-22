# hio_buf

An t-sreath bhunaiteach bhuafar aig ùine-obrach hio, a' toirt seachad stòras co-thaobhach, seallaidhean teann, eumail ionadail neo-atomach, linn blocaichean-duilleig co-thaobhach ri duilleag, agus co-thasgladairean leugh/sgrìobh gun bhogsa, do lùb-thachair aon-chrois.

Ann an gairm leugh/sgrìobh crìochnaichte, fad 's a tha an niùclas a' cumail air a' bhufair, chan fhaigh an àite-cleachdaiche comharraich eumail air fàgail; nuair a thilleas, feumar am bufar a chur air ais mar a bha e. Tha `hio_buf` a' cruadhachd nan cumhaichean sin ann an seòrsan: tha seòladhean seasmhach thar na beatha, tha an eumail air a thomail gu lèir agus air ath-thogail; chan eil sgaradh a' dìleachadh air fàilligeadh no cur-ghoirid.

## Deuchainn Feumaireachd

${ ./bench.md }

## Na prìomh fheartan

- Chan eil co-theip air fhàgail ann an eadar-theachd: tha an comharra a' cumail eileanachd a' bhloc gu lèir, chan eil iomradh anail fad 's a bheil an niùclás a' cleachdadh.
- Seòladh seasmhach: tha an tasgadh ceadach air a thogail gu bloca co-roinnte mus tèid a chur chun niùclais; chan eil a' gluasad a' chomharra a' cur às don chomharra.
- Sealladh teann: sgaoileadh air a shàbhaladh ann an `u32`, chan eil gearradh eile a' roinn.
- Àireamh neo-atomach: a-staigh aon chèit, tha àireamhan àbhaisteach a' cumail àireamh nan eileanach, gan sàbhaladh bho àireamhan atomach.
- Eumail atharraichte teann: Tha `LocalBufMut` a' cleachdadh `Backing` le comharra gus "sgaradh gàn" is "cinn cho-roinn" a phacadh ann an 32 bheid; chan eil thuairteam roimhe feumach air raon seòlaidh bhunaiteach fa leth tuilleadh.
- Geasaigh le aon sgaradh: Tha `LocalBufMut::with_shared_cap` a' sgaradh a' chin is a' chlàir ann an aon ghearradh; nì `freeze` dìreach a' tomhas an t-sìn a tha ann mu thràth, a' sàbhaileadh an dàrna sgaraidh.
- Staitistig blocaichean-beò: Tha `BufPool::total_live_block_cnt` a' cruinneachd àireamhan nan blocaichean ann an còig clasaichean-mheud.
- Poileadh gun leth-bhreac: chan eil reothadh ach a' gluasad an t-ùghdarrais; thèid am bloca a thilleadh nuair a chaidh an sealladh mu dheireadh a sgaoileadh, thèid a' cheann a chleachdadh a-rithist bho stòras na poile, gun suidheachadh ann an reothadh ann an staid sheasmhach.
- Làimhseachairean poile teann: tha `PooledBuf` agus `ManagedBuf` stèidhichte aig 24 bait; thèid fad agus ìre, comharra sloca a phacadh ann an `u32` aon.
- Ais-ghabhail falamh: air bunait an àrd-uisge ghnìomhaich, dearbhadh a bheil dì-mheòrachadh no caochlaidh nan duilleag còmhnaigich san àite.
- Mearachd aon-ghnè duilleig: Tha `page_byte` a' leughadh duilleag bhunaiteach a' phròiseis; tha `io_align` a' gabhail an co-mheas eadar an duilleag bhunaiteach is `ALIGN_4K`; tha `page_round_up` / `page_round_down` airson mapa a' bhloc-duilleig is sgaoileadh thuairt; chan eil duilleagan 16 KiB Apple Silicon air an gabhail mar 4 KiB.
- Chan eil meach a' call a' bhufradh: tha na co-thagadairean a' cur an mhearachd is a' bhufradh air adhart còmhla.
- `no_std` + `alloc` mar àbhaist: faodar a thogail air targaidan gun OPS; chan eil `std` ach a' cur a-steach tionndadh mearachdan a' bhun-stòir-eidhilteach.

## Cuir a-mach nan faidhealan

- `src/lib.rs`: eadar-dhèanadh nam moduilean, gach seòrach foillseachail air a lorg o chòrn a' chràite.
- `src/error.rs`: `BufError` is tionndadh gu `io::Error`.
- `src/sys.rs`: gairmean siostaim phrìobhaideach is còg duilleag bhunaiteach; comhairlean duilleig mhòir, mapa is fuasgladh bloca duilleig, fuasgladh duilleig chòmhlaich.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` is `AlignedBuf`.
- `src/slice.rs`: `Slice` is feartan leudachaidh gearraidh don taobh leugh is sgrìobh, `IoBufExt` is `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` agus na comharran `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` agus `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` is `ManagedBuf` airson ath-chleachdadh buafaichean fàgail stiùirte airson cùl-bhallaichean lìonra; nì `new` `buf_len` a mhìneachadh mar chlas-mheud aig àm togail agus a chògadh; bheir `acquire` bloc bhon chlas sin gu dìreach, is "gun taic" a nì e nuair a dh'fhuasglas an clas as motha.
- `src/comb.rs`: ceithir fheartan co-thagaire, is `copy_managed` is `copy_managed_pooled`.
- `examples/buf_basic.rs`: taisbeanadh coileanta a ghabhas ruith.

## Cleachdadh is eadar-aghaidh

```rust
//! Siubhal tro chridhe `hio_buf`: stòras co-thaobhach is seallaidhean teann, eumail ionadail neo-atomach,
//! linn blocaichean-duilleig co-thaobhach, is co-thasglach sruth còiseachd,
//! uile air an treòrachadh le cur-seachadaire aon-fhaidh simplidh air gluasad sìm eadar targaidean.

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

/// Thraing `fut` gu crìochnachd air an snàithlean làithreach.
///
/// Chan eil gach gluasad sìm gu h-ìosal a' feitheamh air èirigh; lùb-bòsta gu leòr.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Tùs targaidean: bheir `read` aon-ùine co-dhiù `frag` bheid.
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
    // SÀBHAILTEACHD: chan eil an leth-bhreac gu h-ìosal ach a' tòiseachadh `0..take`, agus tha `set_len` a' foillseachadh an raoin chèile.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAIFDEAS: tha `take` bheid leughail bho `pos` sa chlàr,
    // is tha `buf_cap()` bheid sgrìobhail aig am bufair targaid.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAIFDEAS: dh'fhuasg e an còp ach na `take` bheid chiad.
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

/// Tùs targaidean: gabhaidh `write` aon-ùine co-dhiù `frag` bheid.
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
      // SAIFDEAS: às dèidh an sgaraidh, tha gach bufair-eumail a' freagairt ri aon ionad dligheach san abhladh,
      // is tha `take` fhathast sa raon leughail sin.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAIFDEAS: `raw` is aon dhual nach deach a thilleadh sa ghairm seo.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Tùs stiùirte: bheir `fill_buf` uinneag cho-dhiù `frag` bheid.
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
  // Stòras co-thaobhach is seallaidhean teann. Bheir `slice_mut` uinneag sgrìobhail,
  // nì `read_exact` a lìonadh, thillear `into_inner` an eumail, is bheir `slice`
  // an roinn mhion-ghinealaichte leughail, gun an dàrna sgaradh.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Dà bhufair-eumail air an cur ri chèile ann an abhladh sgaoil-tharraing aon-ghairm.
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

  // Eumail ionadail. Tha a' mhion-ghinealaichte reubte is an t-seann reubte a' roinn an aon sgaradh;
  // chan eil slicing a' dèanamh còpan; thèid am bloc a fhuasgladh nuair a thèid e gu bhith na eumail shingilte.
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

  // Linn bloca-duilleig. Gabh aon bhloc den chlas as lugha a tha freagarrach, lìon e le leughadh targaidean is geasaich gun chòp;
  // nuair a thèid sealladh reubte a dhìteadh, thillear am bloc; tèid slighean bloca-duilleig còmhla a mhapa-chur a-mach aig an ath-ghàirne.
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

  // Co-thasglach còiseachd. Nì `read_exact` tùs targaidean a lìonadh, nì `write_all` tìr targaidean a fhalamhachadh,
  // nì `copy_managed_pooled` uinneag an leughadair stiùirte a ruith tron aon bhloc-stiùirte.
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

Faic [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) airson taisbeanadh iomlan a ghabhas ruith.

## Eadar-aghaidh

### Stòradh cothromach

Tha seòladh toiseach `AlignedBuf` cothromach ri `ALIGN_4K` (4096 byte); tha an structair a' gabhail 24 byte, airson leugh is sgrìobh dìreach; tha e a' cumail a' bhloc gu lèir gu sònraichte, faodaidh e gluais eadar snàithnean, ach chan eil e a' co-roinn byte sgrìobhail.

- `try_with_cap` / `with_cap`: roinn `cap` byte, fad so-leabhair nialasach; nuair nach urrainn airson an cuir a-mach a chruthachadh, a' chiad fhear a' cur air ais `BufError::CapOverflow`, an dàrna a' pancaig gu dìreach.
- `with_zeroed`: roinn `cap` byte is an toiseach gu nialas, fad so-leabhair co-ionann ris an choimas.
- `from_slice`: roinn is còip `src`, fad so-leabhair co-ionann ri fhad a' ghearraidh.
- `cap` / `len` / `is_empty`: comas, fad so-leabhair is dearbhadh falamh.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: seòladh a' chiad byte is ro-cheann so-leabhair.
- `clear` / `truncate` / `set_len`: falach a h-uile bait, gearradh, atharrachadh an fhaid ri fhaicinn; tha `set_len` `unsafe`, feumaidh an neach-gairm dèanamh cinnteach nach eil an fhad ùr nas motha na comas.

Tha luach falamh a' cleachdadh comharra anail aig seòladh `ALIGN_4K`; tha gearradh fad nialasach laghail fhathast; `Deref`, `AsRef` is `AsMut` uile a' buntainn ris an ro-cheann so-leabhair. Is e seòladh, comas is fad a th' ann an comharra `IoBuf`; `IoBufMut` a' cur a' choimas gu lèir chun niùclais cuideachd.

### Seallaidhean teann

Tha `Slice<B>` a' cumail `start..end` os cionn a' bhufair bhunaiteach; dà oifse air am pasgadh ann an `u32`; tha `Slice<Vec<u8>>` dìreach 32 bheid air targaid 64-bit, 20 bheid air targaid 32-bit; chan eil sgaradh a-rithist nuair a nì thu slice a-rithist.

- `Slice::new` / `new_mut`: sgrùdadh na raon stèidhichte air an ro-cheann tùsach is comas sgrìobhail; thar chrìochan a' cur air ais `BufError::SliceOutOfBound`, ma tha an sgaoileadh deireannach a' falbh `u32`, a' cur air ais `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: gabh air ais no iarr eileanachd; an dithis mu dheireadh a' falbh bhon shealladh.
- `start` / `end` / `range`: sgaoileadh absalo an seallaidh sa bhufradh bunait.
- `flatten`: cur dà shreath seallaidh ri chèile ann an aon; oifsean coimeasach ris a' bhufair as àirde a-muigh.
- `IoBufExt::try_slice` / `slice`: gearr sealladh bho gach bufradh leugh-a-mhàin; `slice` a' pancaig ma thèid thar crìochan.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: gearr sealladh sgrìobhail bho gach bufradh sgrìobhail.

Tha `Slice` a' cur an `IoBuf`, `IoBufMut` is `SetLen` an gnìomh: nuair a dh'bruthas e, a' putadh an seòladh bunait air adhart chun t-òir so-leabhair, tha an comharra a' cumail a' bhloc gu lèir, nuair a thilleas e, a' togail an aon sheallaidh a-rithist stèidhichte air a' chomharra.

### Beactar dà-phàirteach

Is e dà-phàirt de dhà bhufradh a th' ann an `IoPair<A, B>`, raointean fosgailte, aon ghairm a' seachdainean dà phàirt.

- `new` / `into_inner`: còmhdach is gabhail air ais dà eileanach.
- `IoVecBuf`: `vec_len` an-còmhla 2, `total_len` suim fhad dà phàirt tùsach, `into_raw_vec` a' sgrìobhadh gu farsaich dà ionad.
- `IoVecBufMut`: `total_cap` suim dà choimas, `into_raw_mut_vec` a' sgrìobhadh gu farsaich dà ionad sgrìobhail, `set_vec_len` a' lìonadh a' chiad phàirt an toiseach an uairs sin a' roinn an dàrna.

An dèidh a' chiad bhufradh a bhriseadh, tha an dìon a' cumail a' chomharra; ma phancaig an dàrna brisadh, dh'ath-thòisicheas an dìon an ciad fhear — chan eil sgur a' roinn ach chan eil sgur dà uair.

### Eileanachd ionadail

Tha `LocalBuf` is `LocalBufMut` a' buntainn ri aon chèit a-mhàin; tha àireamh iomraidh ann an `Cell<u32>`; tha an seòrach a' ciallachadh nach eil e na `Send` is nach eil e na `Sync`.

Tha trì dòighean-stòraidh aig `LocalBuf`: tha na targaid nach tèid thairis air `INLINE_CAP` (23 bheath) air an cur a-staigh san luach; bidh targaid stèidhichte a' cur bàrrachd air `&'static [u8]`; tha targaid nas motha air an cur ann am blocaichean co-roinnte. Tha dà sheòrsa cheann aig blocaichean co-roinnte: bidh blocaichean àbhaisteach a' cur 16 bheath `RcShared` 's a' thargaid ann an aon sgaoileadh; tha an ceann sgaraichte `DetachedShared` air a shgaoileadh gu h-eadar-dhealaichte, a' comharrachadh bloc amhaideach aig meud mionaideach. Chan eil ach `LocalBuf` a' cur an gnìomh `Clone`: bidh an targaid a-staigh air a copaidh bho bheath gu beath, bidh an targaid stèidhichte air a roinn, agus bidh an bloc co-roinnte a' cur aonad ris an àireamh.

Bidh `LocalBuf` a' cur an gnìomh `Deref<Target = [u8]>` 's `AsRef<[u8]>`, agus tha `DerefMut` 's `AsMut<[u8]>` aig `LocalBufMut` cuideachd.

- `INLINE_CAP`: crìoch a' thargaid a-staigh, luach cunbhalach 23.
- `new` / `from_static`: chan eil luach falamh a' roinn; chan eil tasgadh seasmhach a' còip.
- Tha `copy_from_slice` a' copaidh a' bhàraidh a-steach don luach sa luach no do bhloc roinnte àbhaisteach.
- Tha `from_vec` a' copaidh gu h-innse a-muigh bàraidean nach fheàrr ri `INLINE_CAP`; tha bàraidean nas motha a' gabhail thairis stèidh dhealaichte a' `Vec` gun chopaigeadh no ath-stèidheadh; tha beacaidh fhalamh air a làimhseachadh mar chopaigeadh àbhaisteach is a' leigeil ma th' air fhèin.
- `len` / `is_empty` / `as_slice`: byte so-leabhair.
- `slice`: tasgadh ceadach air a chòipeachadh gu luach ceadach ùr; tasgadh seasmhach is bloc co-roinnte co-roinnte gun chòip; bloca co-roinnte air a mheudachadh an toiseach an uairs a bheir e an comharra air adhart.
- `split_to` / `split_off`: na byte so-leabhair air an roinn ann an dà leaghan aig an àite sònraichte; bloca co-roinnte dìreach iomradh a' meudachadh is an comharra a ghluasad; tasgadh ceadach air a chòipeachadh san àite.
- Tha `try_into_mut` a' fàs soirbheachail a-mhàin nuair a tha am bàradh na bhloc roinnte àbhaisteach no na bhloc le cinn air falbh is `ref_cnt == 1`; thèid bàraidean sa luach, staitigeach, le ùidhrichean eile fhathast, is blocaichean àmhainn a thilgeil mar as àbhaist. Thèid cinn air falbh a dhìol às an t-suidheachadh aig an aon àm, a' toirt air ais mar bhùfar sgrìobhaidh gun chin aig an seòladh bun is an cumail as tùs. Nuair a bheir e soirbheachadh, ma `len > 0` tha sgrìobhadh comasach bho `ptr` gu deireadh a' bhloc, ma `len == 0` thèid a' phrìomh-phàirt a ghlanadh gu dìreach.

`IoBuf::into_raw` aig `LocalBuf` a' togail tasgadh ceadach nach eil falamh gu bloca co-roinnte an toiseach; chan eil a' gluasad a' chomharra a' cur às don sheòladh a chaidh a chur chun niùclais; ceadach falamh a' cur air ais seòladh anail fad nialasach. Tha an comharra `LocalRaw` a' cumail an luach tùsail gu lèir; `from_raw` a' gabhail air ais gu dìreach.

Chan eil slighe sa luach aig `LocalBufMut`, chan eil `Clone` a' cur an gnìomh: nuair `cap > 0`, thèid `with_cap` stèidh a dhèanamh de bhiot `cap` de bhloc amhaireach gun chin, gun chin sam bith air a chur ris, mar sin bidh iarrtas 4 KiB a' bualadh ri gèine 4 KiB aig an t-seòrsaichear gu mìn; chan eil `cap == 0` is `new` a' stèidheadh dad. Thèid an leaghadh sònraichte a leigeil ma th' sa bhiot amhaireach gu dìreach.

- `new` / `with_cap` / `with_shared_cap`: cruthaich luach falamh, sgaoil bloc amhaideach aig dìreach `cap` bheath, no sgaoil aon-ùine ceann co-roinnte 's an targaid, airson `freeze` a thaghasg gu dìreach an dèidh sin.
- `len` / `cap` / `is_empty` / `remaining_mut`: fad so-leabhair, comas, dearbhadh falamh is sgìr sgrìobhail a tha air fhaid.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: leugh is sgrìobh byte so-leabhair is fhad a dh'atharrachadh; `set_len` na `unsafe`.
- Tha `clear` a' falach gach bhiot, is ma 's e an t-ùidhrich a' aon e, a' cur a' phrìomh-phàirt aig toiseach a' bhloc air ais don chumail; thèid cinn air falbh a dhìol aig an aon àm, a' toirt air ais gu staid gun chin.
- Ma tha cumail le fànaidh gu leòr, cha mhìnichear dad; ma 's e an t-ùidhrich a' aon e is ma tha am bloc gu lèir gu leòr, thèid a' phrìomh-phàirt a ghluasad air ais gu toiseach a' bhloc is a' phrìomh-phàirt a ghlanadh; ma chan eil, thèid bloc amhaireach ùr a stèidheadh, le cumail mar as motha de `len + additional`, `GROW_MIN` (64), is dà uiread den chumail a bha ann roimhe, agus thèid a' phrìomh-phàirt a chopaigeadh.
- `put_slice` / `put_u8`: cinntich àite an toiseach an uairs cuir ris.
- Tha `split_to_frozen` / `freeze` a' gèil an t-suim a' chiad `at` bhiot no an t-suim gu lèir mar `LocalBuf` a' leughadh a-mhàin, a' roinn an aon bhloc ris an luach atharraichte gun a' raon a' bualadh; thèid cinn air falbh a chur ris nuair a roinneas bloc gun chin a' chiad uair, is thèid `freeze` a chopaigeadh gu h-innse a-muigh is a' leigeil ma th' am bloc amhaireach airson bàraidean nach fheàrr ri `INLINE_CAP`.

Is e `LocalMutRaw` an comharra a chaidh a chur chun niùclais; `into_raw` aig `LocalBufMut` a' cur a ro-cheann so-leabhair air adhart, `into_raw_mut` a' cur a' choimas gu lèir air adhart.

### Meud duilleig is co-thaobhachd

Tha `ALIGN_4K` (4096) dìreach an co-thaobhachd as lugha do I/O dìreach, chan eil e co-ionann ri duilleag bhunaiteach an niùclais: tha duilleag bhunaiteach Apple Silicon 16 KiB, is tha pàirt de Linux arm64 64 KiB. Feumar fad mapa `PageArena`, sgaoileadh fuasglaidh `discard_range`, is oifsean `F_NOCACHE`/dìreach-sgrìobh a' chùil air an àireamhachadh a-rèir na duilleige bhunaiteach.

- `page_byte`: duilleag bhunaiteach a' phròiseis làithreach, air Unix thèid a mhìneachadh le `sysconf(_SC_PAGESIZE)`; le `feature = "std"` chleachdar `OnceLock` airson a chògadh aon uair; air togalaichean `no_std + alloc` nì e iarrtas gach turas, gun `OnceLock`; Windows, Miri is aon-ghnè tana a' dol air ais gu `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; tha I/O dìreach is glacadh còiseachd-làraich gun chòg a' cleachdadh an graingeas seo gu coitcheann.
- `page_round_up` / `page_round_down`: fad a cheannach gu h-àrd no gu h-ìosal gu slàn-dhuilleag bhunaiteach; nuair a bhaibhsidh a' cheannach a-mach gu h-àrd, sàdaraidh e gu `usize::MAX`; ma tha sgaradh ri dhèanamh, càineas an sealladh-lèirsinne fhathast.
- `PageArena`: nì `try_new` an comas a cheannach gu slàn-dhuilleag bhunaiteach gu h-àrd; tha `len` an-còmhnaidh iomradh slàn air an duilleag bhunaiteach; chan eil `discard_range` ach a' cumhachd a-steach gu slàn-dhuilleag bhunaiteach; chan eil raon a' dol thar duilleig a' cunnartachadh dàta fo-dhuilleig a tha beò fhathast.

### Lòn duilleag-bhloc

Is e `SizeClass` còig clàsan meud bhloc, `CLASS_CNT` = 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` = 1, 2, 4, 16 is 64 KB.
- `block_per_arena`: 64 bloca gach lòn duilleag-bhloc airson a' chiad trì, 32 bloca airson `K16`, 16 bloca airson `K64`.
- `arena_byte_len`: meud a' bhloc × àireamh bhloc, an-còmhla iomradh slàn de 4KB.
- `for_size`: an clàras as lugha a ghabh an meud sin; nialas no thar 64 KB a' cur air ais `None`.

Tha `PoolCfg` a' mìneachadh poileasais ais-ghabail; `new` gu dìleab chan eil e a' cumail lòn duilleag-bhloc; fad dà bheant falamh còmhla an uairs a thèid ais-ghabhail.

- `with_min_keep_arena` / `min_keep_arena`: àireamh lòn duilleag-bhloc as lugha a chan fhaodar a bhith nas lugha airson gach clàras nuair a thann a fhalamh.
- `with_idle_tick_min` / `idle_tick_min`: cia mheud beant falamh còmhla a dh'fheumar mus tèid ais-ghabhail a leigeil maith.

Tha `BufPool` a' cumail còig ìre de roinnean blocaichean-làir aig aon chrìochan, tha gach roinn a' mapadh gu dìreach bhon niùclais, tha staid nam blocaichean air a phasgadh ann am bitmap `u64`: tha bittichean fa leth den chiad 64 roinn-làir sa luach air an bhogsa, tha na h-àirdean a' dol a-steach do bhiotmapa a bharrachd. Tha stèidh is toirt air air ais nan slighean teinne sa luach; nuair a thèid a thoirt air ais, chan eil ach nuair a dh'fhuasglas roinn-làir bho làn gu fa leth a' sgrìobhadh bitt fa leth, ann an suimean eile chan eil an bitmap air a bhrùthadh. Tha staid a' bhogsa ann an `UnsafeCell`, bha gach gnìomh a' gabhail aon fhaighne sònraichte taobh a-staigh an gairme aon is a' crìochnachadh sa bhad, chan eil faighneachd a' bualadh, chan eil sealladh runtime `RefCell` air a phàigheadh; tha `handle_cnt` air a chur mar a' chiad raon den structar, a' roinn a' chiad shreath chumail ris an chunntas `Rc` is an raon teth den bhogsa a' chiad uair, leughas a' slighe toirt-air-ais e an toiseach, an uair sin thèid a dhearbhadh a bheil staid shìthichte air a bhrùthadh.

- `new` / `with_cfg` / `cfg`: cruthaich a' lòn is leugh no suidhich am poileasaidh.
- `alloc` / `alloc_for`: iarr bloca den chlàras sònraichte no den chlàras as lugha a ghabh an meud; an dàrna a' cur air ais `None` airson nialas is meudan ro mhòr.
- `trim_idle_rss`: gabh leughaidhean nananod monotonach, tomhas ìre àrd le cuibheas gluasadach cuideamachta easbonantail slàn-àireamhach, toir às mapaichean roinnean bloc-duilleag fuasgailte no cuir às do dhuilleagan maireannach air an àite, aig an aon àm saor cheann reòite a bha air an stòradh, till an àireamh a chaidh ath-thòiseachadh.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: blocaichean beotha aon no uile, raon beatha mappada 's àireamh nan beatha mappada.
- Clònochan dìreach a' meudachadh àireamh nan làimh; nuair a thèid an làmh mu dheireadh a sgur, lòn falamh gu tur air a dhi-mheòrachadh sa bhad; lòn trang air a sgur gu fèin-fhulachadh nuair a thilleas a' bhloc mu dheireadh.
- `PoolInner` a' cur `ReclaimHook` an gnìomh; tha `on_reclaim` aig `BufPool` a' cur air adhart gu `trim_idle_rss`; tha slat-tomhais `has_reclaim` co-ionann ris an iarmad staid-sheasmhach aig `trim_idle_rss` — chan eil raointean bhloighean duilleag aig a bheil iarmad staid-sheasmhach air a ghlèidheadh agus le duilleagan maireannach air an cur às air am meas mar ghabhail ath-ghlacadh; faodaidh an cearcall fosgailte cadal fada.
- `reclaim_weak`: a' tilleadh `Weak<dyn ReclaimHook>` ceangailte ris an linn cho-roinn. Tha an croig beò leis a' linn-bloca-duilleig; nuair a chleachdar croig thuairt, chan eil `Rc<BufPool>` fa leth airson `Weak` a chumail a dhìth.

Is e `PooledBuf` bloca sgrìobhail air a dh'fhaighinn; dì-dhèanta, stuth, no sgur a' chomharra — uile a' cur a' bhloc air ais don lòn duilleag-bhloc.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: fad so-leabhair, meud a' bhloc, clàras is fhad a dh'atharrachadh.
- `as_slice` / `as_mut_slice` / `set_len`: byte so-leabhair is fhad a dh'atharrachadh `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: sealladh neo-thòisichte den bhloc gu lèir agus seòladh a' chiad bhait, gun bhuaidh aig gearradh `len`; faodaidh neach-gairm a bhios a' cumail headroom/tailroom seòladh sgaoileadh sam bith gu dìreach eadhon nuair a tha `len` co-ionann ri neoni, gun fheum air seòladh bunaiteach a stòradh fhèin. Tha `as_uninit_mut` na dhòigh `unsafe`, feumaidh an neach-gairm an ro-ràith a tha ri fhaicinn a chumail tùsail.
- `open_mut`：Leudaich an fhad shealltainn gu `offset + need` an-dragh, agus thillear geàrradh sgrìobhach; seachn nìolachadh dùbailte nan blocaichean a chaidh a dhèanamh tùsail gu tur; chan ann ach nuair a chaidh seantachas a' bhuilg gu tur a bhriseadh le bhidio neo-thùsail roimhe, aon aon an roinn neo-sgrìobhte aig an deireadh an-dragh.
- `freeze`: reoth na baithean ri fhaicinn mar `LocalBuf`, cuir ceann-bhloc le sgaoileadh call-a-steach gnàthaichte an àite a' cheann; thèid a' cheann a ghabhail bho stòras na poile, thèid a thilleadh agus a stòradh nuair a chaidh an sealladh mu dheireadh a sgrios; gun suidheachadh ann an reothadh no call ann an staid sheasmhach. Fiù 's ma chaidh a h-uile làimhseachair poile a sgaoileadh, thèid am bloca fhathast a thilleadh don raon bloc-duilleag ceart; thèid luach falamh a thilleadh gu dìreach.
- A' cur `IoBuf`, `IoBufMut` is `SetLen` an gnìomh; tha an comharra `PooledRaw` a' cumail a' bhloc gu lèir.

### Co-thagadairean

Tha `ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` is `WriteAtRentExt` air an cur an gnìomh gu fèin-ghluasadach air gach sruth fhreagarrach; a' cur air ais `impl Future` tùsail, gun chiste.

- Tha `read_exact` a' lìonadh `0..buf_cap()`; anns a' chiad chuairt thèid am bùfar a thairgheadh gu dìreach don sruth gun `Slice`, nuair a thèid e a lìonadh thèid a thilgeadh, chan eil ach leughadh pàirteach no `Interrupted` a' dol a-steach don chuairleachd leantainn; ma tha cumail neoni, soirbheachas sa bhad, ma tha e os cionn `u32::MAX` thèid a dhiùltadh mus tèid e a chur; ma thèid an tùs air ais ro thric thèid `UnexpectedEof` a chur, ma thèid an sruth a' bùfar a dh'fhaidiceadh thèid `InvalidData` a chur.
- Tha `write_all` a' sgrìobhadh a' phrìomh-phàirt air a chur ann gu lèir; anns a' chiad chuairt thèid am bùfar a thairgheadh gu dìreach, nuair a sgrìobhas e aon uair thèid a thilgeadh; ma gheibh an t-òrach aon bhiot gu b' fheàrr thèid `WriteZero` a chur.
- `write_vec_all`: sgrìobh an abhladh gu lèir a-rèir `total_len`; às dèidh sgrìobh pàirteach, tha cuursar in-imrich a' falach na bheid a ghabhad; bheir e air adhart bhon àite ceart; a' tilleadh `(toradh, bheid ghabhail, am bhall tùsail)`; air fàilligeadh, a' toirt seachad a' phrìomh roinn sgrìobhte cuideachd, gus am faic an cur-tarraidh anail a dh'fhaodras iomadh ath-ghluasad.
- `write_pair_all`: a' cur dà bhufair a-steach aig an aon àm tro `IoPair`; mura h-eil an t-sreath-ghluasaid air geir sam bith a ghabhail agus ma dhiùltaidh e sgrìobhaidhean sgapte is co-aonichte le `Unsupported`, tionndaidhidh e gu fèin-obrachail air ais gu dà `write_all` an dèidh a chèile agus thillidh e an dà bhufair mar a bha iad.
- `read_exact_at`: le `&self`, leugh leantainneach stèidhichte air `off`, sgaoileadh a' gluasad le adhartas; ma thèid suim sgaoileadh thar `u64`, `BufError::OffsetOverflow`.
- `write_all_at`: le `&self`, lorg 's sgrìobh an roinn tùsail air a shuidheachadh gu lèir, a' leigeil le sgrìobhadh co-thaisg air earrainn nach eadar-chruinnich air an aon làmh.

Nuair a thachras mearachd airson gin de na dòighean, a' bhufradh air a chur air ais còmhla ris a' mhhearachd.

### Còipeadh riaghlaidh

Tha `copy_managed` is `copy_managed_pooled` a' sgrìobhadh an uinneig a bheir an leughadair riaghlaichte a-mach gach turas don t-sgrìobhadair; an uinneig air a còipeachadh don chruach-tùis an toiseach, an uair sin `consume` air a cheangal, an uair sin a sheachdain don sgrìobhadair; mar sin chan eil an sgrìobhadair a' toirt iarrt air bhufradh fàinne an leughadair.

- Tha iad a' roinn an aon lùb: ma tha comas-stìorachd gu leòir airson an uinneig làithreach, ath-chleachd; ma nì e sgaradh a-rithist; nì an uinneag còp amharach dhan stòr-stèir is `set_len`, an uair sin `consume` a dhìteadh.
- `copy_managed`: sa chiad chuair, sgaradh `LocalBufMut` gun cheann 64 KB stèidhichte.
- `copy_managed_pooled`: an turas ciad, gabh a' bhloc as lugha a ghabh meud an uinneig bhon lòn; nuair a mhòthaicheas an uinneig, suas gu `K64`; thar a h-uile clàras, `InvalidInput`; is e bloca on lòn a th' anns a' chruach-tùis, air meach no cur às air a chur air ais gu dìreach.
- Tha iad uile a' cur air ais suim nan byte a ghabh an sgrìobhadair; ma thèid an àireamh thar `u64`, `InvalidData`.

'S e tùs a' chruach-tùis an eadar-dhealachadh eatarra: bidh an ciad fhear a' cruthachadh bloca cruach fhèin; bidh an dàrna a' cleachdadh blocaichean lùin a-rithist.

### Feartan is geataichean togail

Tha `std` air a chur an gnìomh gu àbhaisteach; nuair a dh'fhaodar a dhùnadh, thèid a thogail le `#![no_std]` + `alloc`, ri fhaighinn air targaidan gun OPS mar `aarch64-unknown-none`, `x86_64-unknown-none` msaa.

- `default = ["std"]`: a' cumail eagarachd an t-sèid mar a bha i.
- `std`: chan eil ach a' cur ris tionndadh airson `std::io::Error`, agus a' cur seachad `hio_trait/std` agus `thiserror/std`.
- Tha an eis-bun `libc` Unix a' dùnadh feartan àbhaisteach, gus an tèid togal `#![no_std]` le `--no-default-features` a chleachdadh.

Gun `std`, faodaidh `BufError` fhathast tionndadh gu `hio_trait::IoError`; chan eil ach tionndadh `std::io::Error` air a shealbhachadh. Air targaid aon-ghnè, tha sgaradh bloc-duilleig a' dol tro `alloc_zeroed` an t-sgaradair cruinneil, is `dealloc` airson fuasgladh; `discard_chunk` a' tilleadh `false`.

### Mearachdan

Tha trì eadar-dhealachaidhean aig `BufError`: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` is `OffsetOverflow { off, delta }`. Nuair a tha `std` air a chur an gnìomh, tha tionndadh gu `io::Error` a' mapadh gu `InvalidInput` gu coitcheann; fo gach co-mheas feart, faodaidh e tionndadh gu `hio_trait::IoError`.

## Mion-fhiosrachadh air measadh coileanaidh

${ ./bench/detail.md }
