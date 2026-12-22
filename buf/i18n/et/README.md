# hio_buf

hio runtime'i puhverite põhisammas, mis pakub ühtumandri sündmustsüklile joondatud salvestust, kompaktseid vaateid, mitteaatomikaarseid kohalikke omanikke, lehejoondatud leheblokkide pooli ning karbistamisvabu lugemiskirjutuse koostureid.

Lõpplikud lugemiskirjutuse kõned, kui tuum hoiab puhverit, ei tohi kasutajasammas jätta ainuomaseid näitajaid; tagasi tulles tuleb puhver tagasi anda samas olekus. `hio_buf` kinnitab need piirangud tüüpideks: aadress on eluea vältel stabiilne, omandus antakse tervikuna edasi ja taastatakse, ebaõnnestumine või tühistamine ei leki määramist.

## Jõudluse hindamine

${ ./bench.md }

## Põhimõttelised tunnused

- Üleminek ei jäta aliaseid: sümbol hoiab kogu eralduse omanikuna, tuuma kasutamise ajal ei ole rippuvaid viideteid.
- Aadress on stabiilne: sisekoormus tõstetakse jagatud blokki enne tuulele üleandmist, sümboli eemaldamine ei kehtita näitajat.
- Kompaktne vaade: nihked salvestatakse `u32`-kauduna, korduv lõikamine ei eralda enam.
- Mittestauatomiline loendamine: ühel tuulal hoitakse omanikke arvu tavalise arvina, säästes auatomilisi juhiseid.
- Kompaktne muudetav omanik: `LocalBufMut` mahutab märgiga `Backing`-i abil „paljase määramise" ja „jagatud pea" 32 bitti sisse; esiosa vabastamiseks ei ole eraldi baasaadressi väljal vaja.
- Ühekordne määramine ja külmumine: `LocalBufMut::with_shared_cap` määrab otseselt pea ja koormuse, seejärel `freeze` edastab juba olemasoleva pea, vältides teist määramist.
- Aktiivsete blokkide statistika: `BufPool::total_live_block_cnt` kokku arvestab viie suurusklassi kasutusel olevate blokkide arvu.
- Puhverdamine null-kopeerimisega: külmutamine üleandab ainult omandiõiguse, plokk tagastatakse puhvrisse viimase vaate vabastamisel, päis puhverdatakse puhvris taaskasutamiseks, stabiilses olekus külmutamisel eraldisi ei tehta.
- Kompaktne puhverdatud käepide: `PooledBuf` ja `ManagedBuf` on fikseeritud 24-baidi pikkused; pikkus, aste ja pesa märk surutakse ühte `u32`-sse.
- Vabaoleku taastamine: aktiivse kõrgeima taseme põhjal otsustatakse, kas lehekülgede maping tühistatakse või residentseid lehekülgi visatakse ära kohapeal.
- Lehe suuruse ühtsustamine: `page_byte` loeb protsessi põhilehe, `io_align` võtab põhilehe ja `ALIGN_4K` vahel suurema, `page_round_up` / `page_round_down` teenindavad leheblokkide kaardistamist ja taastamise ulatust; Apple Siliconi 16 KiB lehti ei peeta 4 KiB lehtedeks.
- Ebaõnnestumisel ei kaota puhvrit: kombinator tagastab vea koos puhveriga.
- Vaikimisi `no_std` + `alloc`: ka operatiivssüsteemita sihitud ehitus töötab; `std` lihtsalt lisab standardraamistiku vea teisenduse.

## Failide asukoht

- `src/lib.rs`: moodulite eksport, kõik avalikud tüübid imporditakse crate juurest.
- `src/error.rs`: `BufError` ja konversioon `io::Error`-iks.
- `src/sys.rs`: privaadid süsteemikõned ja lehe suuruse vahemälu, suured lehekujundused, leheblokkide kaardistamine ja vabastamine, püsivate lehtede loobumine.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` ja `AlignedBuf`.
- `src/slice.rs`: `Slice` ning lugemis- ja kirjutuspoole lõikamise laiendusomadused `IoBufExt` ja `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` ja tokenid `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ja `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` ja `ManagedBuf`, võrgu tagakinnituse haldatavate vastuvõtupuhverite taaskasutamiseks; `new` parsib konstrueerimisel `buf_len` suurusklassiks ja salvestab vahemällu, `acquire` laenutab otse selle klassi blokki, ületades suurima klassi teatatakse toetamata olekut.
- `src/comb.rs`: neli kombinatri omadust ning `copy_managed` ja `copy_managed_pooled`.
- `examples/buf_basic.rs`: täielik, töötav demo.

## Kasutamine ja liidesed

```rust
//! Läbivaatame `hio_buf` tuuma: joondatud salvestus ja kompaktsed vaated, mitteaatomikaarsed kohalikud omanikud,
//! lehejoondatud leheblokkide pool ning laenutamise voolu koostur,
//! kõik juhitud lihtsa ühefaili käitaja poolt fragmendiga imitatsiooniülekande peal.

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

/// Liigutab `fut`-i selles lõimes lõpuni.
///
/// Allpool iga imitatsiooniülekanne lõpeb ilma ärakasutamata ootamata – üks tegevirn piisab.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmendi allikas: üks `read` annab edasi maksimaalselt `frag` bitti.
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
    // OHUTUS: allpool olev kopeerimine alustab täpselt vahemiku `0..take` ja `set_len` avaldab sama vahemikku.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // TURVALISUS: koormuse sees `pos` algusest on `take` loetavat bitti,
    // sihtpuhver hoiab `buf_cap()` kirjutatavat bitti.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // TURVALISUS: ülalmainitud koopia initializeerib täpselt esimesed `take` biti.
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

/// Fragmendi siht: üks `write` vastuvätab maksimaalselt `frag` bitti.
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
      // TURVALISUS: jagamise järel iga omamärgistatud puhver vastab ühele kehtivale kirjesele,
      // `take` jääb endiselt selle loetavasse vahemikku.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // TURVALISUS: `raw` on selles kõnes ainuke taastamata token.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Haldatud allikas: `fill_buf` laenutab kuni `frag` bitti aken.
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
  // Joondatud salvestus ja kompaktsed vaated. `slice_mut` avab kirjutatava akna,
  // `read_exact` täidab selle, `into_inner` tagastab omaniku, seejärel `slice`
  // loeb initializeeritud prefiksi, ilma teise määramiseta.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Kaks omamärgistatud puhverit ühendatakse üheks hajutud-agregeerituks vektoriks ühe kõne jaoks.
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

  // Kohalik omanik. Külmunud prefiks ja külmunud saba jagavad sama määramist,
  // viilud ei tekita koopiaid, blokk vabastatakse, kui see saab ainukeseks omanikuks.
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

  // Leheblokkide pool. Võetakse minimaalne sobiva klassi blokk, täidetakse fragmendi lugemisega ja külmatakse koopiateeta;
  // külmunud vaate destrueerimisel blokk vabastatakse, vaba leheblokkude ala kaardistatakse lahti järgmisel viimistlemisel.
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

  // Laenutamise koostur. `read_exact` täidab fragmendi allika, `write_all` tühjendab fragmendi sihu,
  // `copy_managed_pooled` lastab haldatud lugija akna voolata sama pooli blokki kaudu.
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

Täielik töötav demo on [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Liidesed

### Jonestatud salvestus

`AlignedBuf` algusaadress on joonestatud `ALIGN_4K` (4096 baiti) järgi, struktuur hoiab 24 baiti, ette nähtud otse lugemiseks ja kirjutamiseks; see omab eksklusiivselt kogu eralduse, saab liikuda läbi voodete, kuid ei jaga kirjutatavaid baidi.

- `try_with_cap` / `with_cap`: eraldab `cap` baiti, nähtav pikkus on null; kui paigutus ei suuda seda esitada, tagastab esine `BufError::CapOverflow` ja teine paneb kohe paanikasse.
- `with_zeroed`: eraldab `cap` baiti ja initsialiseerib nullidega, nähtav pikkus võrdub mahtuvusega.
- `from_slice`: eraldab ja kopeerib `src`, nähtav pikkus võrdub viilu pikkusega.
- `cap` / `len` / `is_empty`: mahtuvus, nähtav pikkus ja tühjuse kontroll.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: esimese baidi aadress ja nähtav prefiks.
- `clear` / `truncate` / `set_len`: peidab kõik baidid, kärpib, kohandab nähtavat pikkust; `set_len` on `unsafe`, kutsume peab tagama, et uus pikkus ei ületa mahutavust.

Tühiväärtus kasutab rippuvat näitajat aadressiga `ALIGN_4K`, null pikkusega viil on siiski kehtiv; `Deref`, `AsRef` ja `AsMut` viitavad kõik nähtavale prefiksile. `IoBuf` sümbol on aadress, mahtuvus ja pikkus, `IoBufMut` annab lisaks kogu mahtvuse tuulele.

### Kompaktne vaade

`Slice<B>` hoiab almpuhveri peal `start..end`-i, kaks nihet pakitakse `u32`-ks; `Slice<Vec<u8>>` on 64-bitsi sihikul täpselt 32 bitti ja 32-bitsi sihikul 20 bitti; uuesti viilutamisel ei teki määramist.

- `Slice::new` / `new_mut`: kontrollivad vahemikku vastavalt initsialiseeritud prefiksile ja kirjutatavale mahtuvusele; piiride ületamisel tagastatakse `BufError::SliceOutOfBound`, kui lõppnihe ei mahu `u32`-le, tagastatakse `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: võtavad tagasi või laenuvad omaniku, viimased kaks väljuvad vaatest.
- `start` / `end` / `range`: vaate absoluutsed nihked aluspuhvris.
- `flatten`: ühendab kaks vaatekihi üheks, nihed on suhtes kõige välimase puhveriga.
- `IoBufExt::try_slice` / `slice`: lõikavad iga lugemispuhvrist vaate, `slice` paneb piiride ületamisel paanikasse.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: lõikavad iga kirjutuspuhvrist kirjutatava vaate.

`Slice` implementeerib `IoBuf`, `IoBufMut` ja `SetLen`: kokku paneades nihutatakse alus-aadress nähtava alguspunkti juurde, sümbol hoiab kogu eralduse, taastamisel taastatakse sama vaade sümbooli põhjal.

### Kahe segmendi vektor

`IoPair<A, B>` on kahe puhvri paar, väljad on avalikud, ühe väljakutsiga saab esitada kaks segmenti.

- `new` / `into_inner`: pakivad ja võtavad tagasi kaks omanikku.
- `IoVecBuf`: `vec_len` on alati 2, `total_len` on kahe initsialiseeritud pikkuse summa, `into_raw_vec` kirjutab maksimaalselt kaks esimest.
- `IoVecBufMut`: `total_cap` on kahe mahtvuse summa, `into_raw_mut_vec` kirjutab maksimaalselt kaks kirjutatavat esimest, `set_vec_len` täidab esmalt esimese segmendi ja seejärel eraldab teise.

Esimese puhvri kokku panekust peab esmalt kaitsja hoidma sümbooli, kui teise kokku panek paneb paanikasse, taastab kaitsja esimese, ei leki ega vabasta korduvat.

### Lokaalne omanik

`LocalBuf` ja `LocalBufMut` kuuluvad ainult ühele tuulele, viideteluge salvestatakse `Cell<u32>`-s, tüüp on märgitud nii `Send`-i kui `Sync`-i mittetoeta.

`LocalBuf` kolm salvestusviisi: koormus, mis ei ületa `INLINE_CAP` (23 baiti), hoiustatakse väärtuse sees; staatiline koormus laenutakse `&'static [u8]` kaudu; suurem koormus pannakse jagatudkotti. Jagatudkottidel on kaks pealiiki: tavaline kott hoiab 16 baity `RcShared` ja koormust samas eralduses, eraldatud pea `DetachedShared` eraldatakse eraldi ning viitab täpselt vastava suurusega naaskotile. Ainult `LocalBuf` toetab `Clone`: inline-koormust kopeeritakse baity kaupa, staatilist koormust jagatakse, jagatudkoti viidetelisas lisatakse ühe võrral.

`LocalBuf` toetab `Deref<Target = [u8]>` ja `AsRef<[u8]>`, `LocalBufMut` lisaks veel `DerefMut` ja `AsMut<[u8]>`.

- `INLINE_CAP`: inline-koormuse ülempiir, konstant 23.
- `new` / `from_static`: tühiväärtus ei eralda, staatiline koormus ei kopeerita.
- `copy_from_slice`: kopiereerib koormuse sisseehitatud väärtusse või tavalisse jagatud blokki.
- `from_vec`: mitte-rohkem kui `INLINE_CAP` koormus kopeeritakse sisseehitatult; suurem koormus võtab `Vec`i mälueraldise otse üle, ei kopeeri ega uuesti eralda; tühi vektor käsitletakse tavalise kopeerimisena ja vabastatakse iseeneslikult.
- `len` / `is_empty` / `as_slice`: nähtavad baidid.
- `slice`: sisekoormus kopeeritakse uude sisendväärtusse; staatiline ja jagatud blokk jagatakse nullkopeerimise kaudu, jagatud blokki loendur suureneb enne näitaja nihutamist.
- `split_to` / `split_off`: jagab nähtavad baidid kaheks määratud kohas, jagatud blokk lihtsalt suurendab viidet ja nihutab näitajat, sisekoormus kopeeritakse kohapeal.
- `try_into_mut`: õnnestub ainult siis, kui koormus on tavaline jagatud blokk või eraldatud peaga blokk ja `ref_cnt == 1`; sisseehitatud, staatiline, teiste omanikega ning poolidega blokid tagastatakse muutmata. Eraldatud peaga blokilt eemaldatakse ka pea, taastades algse baasaadressi ja võimsusega peata kirjutatava puhvri. Edukal juhul kui `len > 0` on kirjutatav `ptr`-st bloki lõpuni, `len == 0` korral taastatakse prefiks.

`LocalBuf` `IoBuf::into_raw` tõstab mittetühja sisekoormuse esmalt jagatud blokki, sümboli eemaldamine ei kehtita tuulele antud aadressi; tühi sisekoormus tagastab nullpikkusega rippuva aadressi. Sümbol `LocalRaw` hoiab täielikult algset väärtust, `from_raw` võtab selle otse tagasi.

`LocalBufMut`-il puudub sisseehitatud tee ja ta ei rakenda `Clone`-i: `with_cap` eraldab `cap > 0` korral otse täpselt `cap` baidi peata raambloki ilma ühegi peata, seega 4 KiB taotlus tabab täpselt eraldaja 4 KiB suurusklassi; `cap == 0` ei eralda midagi sarnaselt `new`-iga. Eksklusiivne lammutamine vabastab raambloki otse.

- `new` / `with_cap` / `with_shared_cap`: loob tühja väärtuse, eraldab naaskoti täpselt `cap` baity või ühes eralduses jagatud pea ja koormuse, et hiljem `freeze` saaks selle otse üle anda.
- `len` / `cap` / `is_empty` / `remaining_mut`: nähtav pikkus, mahtuvus, tühjuse kontroll ja allesjäänud kirjutatav.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: nähtavate baitide lugemine/kirjutamine ja pikkuse reguleerimine, `set_len` on `unsafe`.
- `clear`: peidab kõik baasid ja ainuke omanikuna arvestab bloki alguses vabanenud prefiksi uuesti võimsusega; eraldatud peaga blokilt eemaldatakse ka pea, taastades peata oleku.
- `reserve`: kui järelejäänud võimsus piisab, ei eralda; ainuke omanik ja kogu blokk piisab, eemaldatakse prefiks bloki algusesse ja vabastatakse; muidu eraldatakse uus raamblokk, võimsus määratakse `len + additional`, `GROW_MIN` (64) ja vanade võimsuse kahekordistuse maksimaalina, seejärel kopeeritakse prefiks.
- `put_slice` / `put_u8`: tagab esmalt ruumi, seejärel liidab.
- `split_to_frozen` / `freeze`: jäatab esimesed `at` baiti või kogu vahemiku lugemisemistele `LocalBuf`-iks, jagades muudatava väärtusega sama blokki ilma katkemata vahemikuta; peata blokk täidab eraldatud pea esimesel jagamisel, `freeze` muudab mitte-rohkem kui `INLINE_CAP` koormuse sisseehitatud kopeerimiseks ja vabastab raambloki.

`LocalMutRaw` on tuulele antav sümbol; `LocalBufMut` `into_raw` annab nähtava prefiksi, `into_raw_mut` annab kogu mahtvuse.

### Lehe suurus ja joondus

`ALIGN_4K` (4096) on ainult otse I/O minimaalne joondus, see ei ole võrdne tuuma põhilehega: Apple Siliconi põhileht on 16 KiB, mõne arm64 Linuxi puhul 64 KiB. `PageArena` kaardistamiska, `discard_range` taastamisulatuse ja tagakinnituse `F_NOCACHE`/otsekirjutuse nihed tuleb alati arvutada põhilehe järgi.

- `page_byte`: praeguse protsessi põhileht, Unixis määratakse `sysconf(_SC_PAGESIZE)`-iga; `feature = "std"` korral kasutatakse `OnceLock`-i ühekordseks vahemäluks, `no_std + alloc` ehitusel interogeeritakse iga kord ilma `OnceLock`-ita; Windows, Miri ja paljasmaa taanduvad `ALIGN_4K`-le.
- `io_align`: `ALIGN_4K.max(page_byte())`, otse I/O ja kirjelusandlitasemel cache-vaba ülekandmine kasutavad seda ühtset graanulit.
- `page_round_up` / `page_round_down`: ümardab pikkuse ülemist/allumist täispõhilehe tervikuni; ülemise ümarduse ületamisel küllatub `usize::MAX`-ini, määramise vajadusel keelab endiselt paigutuse kontroll.
- `PageArena`: `try_new` ümardab mahutavuse ülemist täispõhilehe tervikuni, `len` on alati põhilehe kordne; `discard_range` tõmbab sisemist täispõhilehe tervikuni, lehtede ületav vahemik ei kahjusta endiselt elavaid alumiste lehtede andmeid.

### Leheküljeblokkide püüd

`SizeClass` viie taseme blokki suuruse, `CLASS_CNT` on 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` on vastavalt 1, 2, 4, 16 ja 64 KB.
- `block_per_arena`: esimesed kolm taset iga leheküljebloki ala jaoks 64 blokki, `K16` 32 blokki, `K64` 16 blokki.
- `arena_byte_len`: bloki suurus korrutatud blokkide arvuga, alati 4 KB täisarvuline kordne.
- `for_size`: väikimaim tase, mis mahutab selle suuruse, null või üle 64 KB juures tagastatakse `None`.

`PoolCfg` kirjeldab taastustrateegiat, `new` vaikimisi ei säilita leheküljeblokke, taastamine toimub pärast kahte järjestikust vaba takti.

- `with_min_keep_arena` / `min_keep_arena`: iga taseme vabaoleku minimaalselt säilitatavate leheküljeblokkide arv.
- `with_idle_tick_min` / `idle_tick_min`: mitu järjestikust vaba takti peab mööduma enne taastamist.

`BufPool` hoiab ühel tuumal viie taseme lehtriblokke, iga lehtriblokk kaardistatakse otse tuumast, blokkide olek pressitakse `u64` bittkaardile: esimeste 64 lehtriblokki kasutussaadavused on sisseehitatud kausis, suurem hulk käib täiendava bittkaardi sisse. Eraldamine ja tagastamine on sisseehitatud kuumad teed; tagastamisel kirjutatakse kasutussaadavus ainult siis, kui lehtriblokk muutub täielt osaselt vabaks, muudel juhtudel bittkaarti ei puuduta. Kaus olek hoitakse `UnsafeCell`-is, iga operatsioon võtab sama kutse sees korra eksklusiivse laenu ja lõpetab kohe, ei tekita laenu konflikti ega maksa `RefCell`-i ajasõnade kontrolli; `handle_cnt` asub struktuuri esimeses väljas, jagab esimest vahemälu rida `Rc` loendajaga ja esimese kausi kuumade väljadega, tagastamistee loeb seda esmalt, enne kui otsustab, kas puudutada vabaolekut.

- `new` / `with_cfg` / `cfg`: loob püüdi ning loeb või määrab strateegia.
- `alloc` / `alloc_for`: laenab määratud taseme või väikimaima mahutava suurusega blokki, teine tagastab nulli ja üle 64 KB juures `None`.
- `trim_idle_rss`: võtab vastu monotoonse nanosekundite lugemise, hindab täisarvulise eksponentsiaalse kaalutud liikuva keskmisega kõrget taset, eemaldab tühjade lehtplokkide piirkondade kaardistuse või viskab püsivad lehed kohapeal ära, vabastades samal ajal puhvritud külmutatud päise, tagastab taaskasutusse võetud hulga.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: üksik või kõik aktiivsed kotid, kaardestatud lehekoti alad ja kaardestatud baitude arv.
- Kloonimine suurendab ainult käepide loendurit; viimase käepide vabastamisel tühistatakse täielikult vaba leheküljeblokkide maping koheselt, hõivatud leheküljeblokid vabastavad ise viimase bloki tagastamisel.
- `PoolInner` rakendab `ReclaimHook`-i, `BufPool`-i `on_reclaim` suunab edasi `trim_idle_rss`-ile; `has_reclaim`-i kriteerium vastab `trim_idle_rss`-i stabiilse oleku varule, leheplokkide alad, mis on stabiilses olekus säilitatud ja millest on püsilehked juba ära heidetud, ei loeta taastuvaks, tühjenduslats võib pikka aega puhata.
- `reclaim_weak`: tagastab jagatud pooli olekule seotud `Weak<dyn ReclaimHook>`-i. Konks elab leheblokkude alaga; draiveri registreerides taastamiskonksi ei pea hoidma `Rc<BufPool>`-i, mis eksisteerib ainult `Weak`-i jaoks.

`PooledBuf` on laenatud kirjutatav blokk, hävitamine, külmumine või sümboli vabastamine annavad bloki tagasi leheküljeblokkide püüdi.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: nähtav pikkus, bloki suurus, tase ja pikkuse reguleerimine.
- `as_slice` / `as_mut_slice` / `set_len`: nähtavad baidid ja `unsafe` pikkuse reguleerimine.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: kogu ploki alustamata vaade ja esimese baidi aadress, mida `len` ei kärbi; headroomi/tailroomi säilitavad kutsumised saavad nullpikkuse korral otse aadressida mis tahes nihet ilma baasadressi ise puhvris hoidma. `as_uninit_mut` on `unsafe` meetod, kutsume peab tagama, et nähtav eesliide jääb alustatuks.
- `open_mut`: vajadusel nähtava pikkuse laiendamine `offset + need`-ini ja kirjutatava viilu tagastamine; täielikult inicialiseeritud blokkide korduva nullimise vältimine; kirjutamata lõppala vajadusel nullimine ainult siis, kui varem on mittainicialiseeritud vaate kaudu kirjutamine rikkunud kogu bloki semantiikat.
- `freeze`: külmutab nähtavad baidid `LocalBuf`-iks, asendab päise kohandatud vabastuskutsega ploki päisega; päis võetakse puhvri sisekassettist, viimase vaate hävitamisel tagastatakse ja puhverdatakse uuesti, stabiilses olekus külmutamisel ega vabastamisel eraldisi ei tehta. Isegi kui kõik puhvri käepidemed vabastatakse, tagastatakse plokk ikkagi õigesse lehtplokkide piirkonda; nullväärtus tagastatakse otse.
- Implementeerib `IoBuf`, `IoBufMut` ja `SetLen`; sümbol `PooledRaw` hoiab kogu blokki.

### Kombinatrood

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ja `WriteAtRentExt` implementeeritakse automaatselt kõigi vastavate voogude jaoks, tagastavad natiivse `impl Future`-i, kasti kasutamata.

- `read_exact`: täidab `0..buf_cap()`; esimesel käigul antakse puhver otse voogule ilma `Slice` ümbritsemata, täitmisel naabetakse, ainult osaline lugemine või `Interrupted` viib jätkuringlusse; võimsuse null naasab edukalt, `u32::MAX`-i ületamine keeldetakse enne esitamist; allika vara lõppu annab `UnexpectedEof`, voo poolt väiksemaks muutmine annab `InvalidData`.
- `write_all`: kirjutab kogu alguseiniitialiseeritud prefiksi; esimesel käigul antakse puhver otse, ühel kirjutamisel naabetakse; vastuvõtja ei poogu ühtegi baiti, annab `WriteZero`.
- `write_vec_all`: kirjutab `total_len` järgi kogu vektori, osalise kirjutise järel peidab sisemine kursor aktsepteeritud bidad, järgmine voor jätkab õigest kohast; tagastab `(tulemus, aktsepteeritud bidad, originaalvektor)`, ebaõnnestumisel annab samuti kirjutatud prefiksi, kutsumis saab selle alusel otsustada, kas kogu lõiku saab uuesti taastada.
- `write_pair_all`: saadab `IoPair` kaudu korraga kaks puhvripiirkonda; kui ülekandekiht ei ole vastu võtnud ühtegi baiti ja lükkab hajusandekirjutuse tagasi veakoodiga `Unsupported`, tehakse automaatselt kaks järjestikust `write_all`-d ning mõlemad puhvrid tagastatakse muutumatuna.
- `read_exact_at`: `&self` kaudu `off`-ist algav jättevaba lukitud lugemine, nihed nihkuvad edasiminekuga; nihkude summa `u64`-st ületades annab `BufError::OffsetOverflow`.
- `write_all_at`: `&self` abil kirjutab kogu initialiseeritud eesliidese, lubades samal käitsel paralleelselt mitte kattuvaid segmente kirjutada.

Kõigi meetodite vea puhul tagastatakse puhver koos veaga.

### Haldatav kopeerimine

`copy_managed` ja `copy_managed_pooled` kirjutavad haldatava lugija iga laenu aken kirjutuspõhjale, aken kopeeritakse esmalt vahetusmällu, seejärel `consume`-ga tagasi, alles siis esitatakse kirjutamine, seega kirjutamine ei laenu lugija ringpuhvrit.

- Mõlemad kasutavad ühist tsükkli: vahelehe mahutavus ei piisa praeguse akna jaoks, siis taaskirjutatakse, muul juhul taaskasutatakse; aken kopeeritakse esmalt taandatud kujul vahelehele ja `set_len`-iga, seejärel `consume`-iga taandatakse.
- `copy_managed`: esimese vooru määramisena fikseeritud 64 KB peata `LocalBufMut` vahelehe.
- `copy_managed_pooled`: esimeses voorus valitakse püüdilt aken suurusega väikimaim mahutav blokk, aken suurenedes kuni `K64`-ni, kõigi tasemete ületamisel `InvalidInput`; vahetusblokk pärineb püüdilt, ebaõnnestumisel või tüttumisel antakse kohe tagasi.
- Mõlemad tagastavad kirjutuslõpu aktsepteeritud baitide koguarvu, loenduse `u64` ületamisel `InvalidData`.

Kahe vaheline erinevus on ainult vahetusmäluka: esimene loob oma kopaerakende, teine taaskasutab püüdi blokke.

### Tunnused ja kompileerimise juhtimine

Vaikimisi `std` on lubatud; puhtutamisel kompileeritakse `#![no_std]` + `alloc`-iga, võimaldades kasutamist `aarch64-unknown-none`-il, `x86_64-unknown-none`-il ja muudel operatiivssüsteemita sihitud ehitustel.

- `default = ["std"]`: hoiab hosti käitumise samamoodi.
- `std`: lisab ainult `std::io::Error` konverteerimise ning edastab läbi `hio_trait/std` ja `thiserror/std`.
- Unixi `libc` sõltuvus lülitab vaikimisi tunnused välja, mistõttu on `--no-default-features` `#![no_std]` ehitus kasutatav.

`std`-i puudumisel saab `BufError` endiselt teisendada `hio_trait::IoError`-iks; ainult `std::io::Error` teisendus on juhitav. Paljasmaa sihitud ehitustel leheblokkide määramine läheb globaalse määramise `alloc_zeroed`-i, vabastamine `dealloc`-i, `discard_chunk` tagastab `false`.

### Vead

`BufError` kolm varianti: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ja `OffsetOverflow { off, delta }`. `std` lubamisel teisendatakse `io::Error`-iks ühtselt `InvalidInput`-ile; mistahes tunnuste kombinatsioonil saab teisendada `hio_trait::IoError`-iks.

## Jõudluse hindamise üksikasjad

${ ./bench/detail.md }
