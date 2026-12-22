# hio_buf

hio-runtimein puskureiden perustaso, joka tarjoaa yksiydys-tapahtulosilmukselle tasattua tallennusta, kompaattisia näkymiä, ei-atomisia paikallisia omistajia, sivualanustettua sivupalopoolia sekä laatimattomia luku- ja kirjoitusyhdistelmiä.

Kokonaisuuksellisissa luku- ja kirjoituskutsussa kernelin pidättäessä puskuria käyttötaso ei voi jättää yksinoikeuspitimiä, ja paluun jälkeen puskuri täytyy palauttaa ennallaan. `hio_buf` sulkee nämä rajoitukset tyyppitasolle: osoite pysyy vakaana koko elinkaaren ajan, omistus luovutetaan kokonaisuutena ja palautetaan, eikä epäonnistuminen tai peruutus vuoda varauksia.

## Suorituskyvyn arviointi

${ ./bench.md }

## Ydintoiminnallisuudet

- Vuorovaihto ei jätä aliaseja: tokeni omistaa koko kappaleen, ja ydinkäytön aikana ei ole roikkuvia viittauksia.
- Osoitevakaus: inline-kuorma nostetaan jaetun kappaleen päälle ennen ytimelle luovutusta, tokenin siirtäminen ei mitätöi osoitetta.
- Tiivis näkymä: siirtymät tallennetaan `u32`:llä, toistuvat leikkaukset eivät enää varaa muistia.
- Ei-atomiset laskurit: yksiydimeessä omistajamäärää ylläpidetään tavallisilla kokluvuilla, välttääkseen atomikomennot.
- Kompakti muuteva omistaja: `LocalBufMut` puristaa merkityllä `Backing`-kentällä "paljaan varauksen" ja "jaetun otsikon" 32 tavun sisään, jolloin eturintaman palautus ei vaadi erillistä perusosoitetta.
- Yhden varauksen jäähdytys: `LocalBufMut::with_shared_cap` varaa otsikon ja kuorman suorana, ja `freeze` siirtää sen jälkeen vain olemassa olevan otsikon, säästen toisen varauksen.
- Aktiivisten palojen tilastot: `BufPool::total_live_block_cnt` laskee yhteen viiden kokoluokan käytössä olevat palat.
- Poolattu zero-copy: jäädytys siirtää vain omistusoikeuden; palikka palautetaan, kun viimeinen näkymä vapautetaan, ja otsikko välimuistutetaan poolissa uudelleenkäyttöä varten. Vakio-olosuhteissa jäädytys ei varaa muistia.
- Kompakti poolattu handle: `PooledBuf` ja `ManagedBuf` ovat kiinteästi 24 tavua; pituus, taso ja lokero pakataan yhdelle `u32`:lle.
- Tyhjyyteen perustuva uudelleenkäyttö: aktiivinen korkein taso ratkaisee, mitätetäänkö kartoitus vai hylätäänkö pysyvät sivut paikoillaan.
- Sivukoon yhdenmukaistaminen: `page_byte` lukee prosessin perussivun, `io_align` ottaa perussivun ja `ALIGN_4K` välillä suuremman, `page_round_up` / `page_round_down` toimivat sivupalokartannan ja palautusvälien laskentaan; Apple Siliconin 16 KiB sivua ei tulkita 4 KiB sivuksi.
- Virhe ei menetä puskuria: kombinaattori palauttaa virheen ja puskurin yhdessä.
- Oletuksena `no_std` + `alloc`: kääntyy myös käyttöjärjestelmättömille kohteille, ja `std` lisää vain standardikirjaston virhekonversiot.

## Tiedorakenne

- `src/lib.rs`: moduulivienti, kaikki juliset tyypit tuodaan cratteen juuresta.
- `src/error.rs`: `BufError` ja sen muuntaminen `io::Error`:ksi.
- `src/sys.rs`: yksityiset järjestelmäaukeamiset ja sivukoon välimuisti, suursivun vihjeet, sivupalokartanta ja -vapautus sekä pysyvien sivujen hylkäys.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` ja `AlignedBuf`.
- `src/slice.rs`: `Slice` sekä luku- ja kirjoitussivujen leikkauslaajennustunnukset `IoBufExt` ja `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` sekä tunnukset `LocalRaw` ja `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ja `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` ja `ManagedBuf` verkkojen takapääiden hallittuja vastaanotuspuskureita varten; `new` ratkaisee `buf_len` kokoluokaksi ja sijoittaa sen väliin rakennettaessa, `acquire` lainaa kyseistä luokkaa suoraan ja ilmoittaa tuen puutteesta, jos se ylittää suurimman luokan.
- `src/comb.rs`: neljä kombinaattoritunnusta sekä `copy_managed` ja `copy_managed_pooled`.
- `examples/buf_basic.rs`: täydellinen ajettava esitelmä.

## Käyttö ja rajapinnat

```rust
//! `hio_buf`-ydyn läpikäynti: tasattu tallennus ja kompaattiset näkymät, ei-atomiset paikalliset omistajat,
//! sivualanustettu sivupalopooli sekä lainattavat virtayhdistelmät,
//! kaiken ajaa fragmentoitujen simuloitujen siirtojen yksitiedostoinen suoritin.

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

/// Ajaa `fut` loppuun asti nykyisessä säieessä.
///
/// Alla olevat simuloitu siirrot päättyvät ilman herätystä, yksi kiirelooppi riittää.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmentin lähde: yksi `read` luovuttaa enintään `frag` tavua.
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
    // SAFETY: Seuraava kopio alkaa juuri alueen `0..take` ja julkaisee saman alueen `set_len`-kutsun kautta.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: kuorman `pos`-kohdasta lähtien on `take` luettavaa tavua,
    // kohdepuskurissa on `buf_cap()` kirjoitettavaa tavua.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: yllä oleva kopiointi alusti tasan ensimmäiset `take` tavua.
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

/// Fragmentin määränpää: yksi `write` vastaanottaa enintään `frag` tavua.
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
      // SAFETY: jakamisen jälkeen jokainen omistettu puskuri vastaa yhtä kelvollista taulukkoa,
      // `take` jää silti luetun välille.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` on ainoa tämän kutsun aikana palauttamaton tokeni.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Hallittu lähde: `fill_buf` lainaa enintään `frag` tavun ikkunan.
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
  // Tasattu tallennus ja kompaattinen näkymä. `slice_mut` avaa kirjoitettavan ikkunan,
  // `read_exact` täyttää sen, `into_inner` palauttaa omistajan, minkä jälkeen `slice`
  // lukee alustetun etuliitteen ilman uudelleenvarausta.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Kaksi omistettua puskuria yhdistetään yhteen hajautus- ja keräysvektoriin yhtä kutsua varten.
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

  // Paikallinen omistaja. Jäähdytetty etuliite ja jäähdytetty peräpää jakavat saman varauksen,
  // viivaleikkaukset eivät kopioi, pala peruttu kun omistus on yksinomainen.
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

  // Sivupalopooli. Valitaan pienin sopivan tason pala, täytetään fragmentoiduilla lukuilla ja jäähdytetään ilman kopiointia;
  // jäähdytetyn näkymän purkautuessa pala palautetaan, ja varattomien sivupalojen alueen kartanta puretaan seuraavassa karsinnassa.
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

  // Lainattava yhdistelmä. `read_exact` täyttää fragmentin lähteen, `write_all` tyhjentää fragmentin määränpään,
  // `copy_managed_pooled` ohjaa hallitun lukejan ikkunaa saman palopoolin palan läpi.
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

Täydellinen toimiva esittely on osoitteessa [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Rajapinnat

### Tasattu tallennustila

`AlignedBuf`n alkuosoite on tasattu `ALIGN_4K`-rajaan (4096 tavua), rakenne vie 24 tavua ja sitä voi lukea ja kirjoittaa suoraan; se omistaa koko varauksen yksinomaisesti, sen voi siirtää säieiden välillä, mutta kirjoitettavia tavuja ei jaeta.

- `try_with_cap` / `with_cap`: varaa `cap` tavua, näkyvä pituus on nolla; jos rakenne ei voi esittää kokoa, ensimmäinen palauttaa `BufError::CapOverflow`, toinen panikoi suoraan.
- `with_zeroed`: varaa `cap` tavua ja alustaa nollilla, näkyvä pituus on yhtä suuri kuin kapasiteetti.
- `from_slice`: varaa ja kopioi `src`:n, näkyvä pituus on yhtä suuri kuin leikkauksen pituus.
- `cap` / `len` / `is_empty`: kapasiteetti, näkyvä pituus ja tyhjyyden tarkistus.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: ensimmäisen tavun osoite ja näkyvä etuliite.
- `clear` / `truncate` / `set_len`: piilottaa kaikki tavut, lyhentää tietoa tai säätää näkyvää pituutta; `set_len` on `unsafe`, ja kutsujan on varmistettava, ettei uusi pituus ylitä kapasiteettia.

Tyhjyys käyttää roikkuvaa osoitetta osoitteella `ALIGN_4K`, nollapituiset leikkaukset ovat silti laillisia; `Deref`, `AsRef` ja `AsMut` osoittavat kaikki näkyvään etuliitteeseen. `IoBuf`-tokeni on osoite, kapasiteetti ja pituus, `IoBufMut` luovuttaa lisäksi koko kapasiteetin ytimelle.

### Tiivis näkymä

`Slice<B>` säilyttää alipuskurin päällä `start..end`-välillä, kaksi siirtoä puristetaan `u32`-muotoon; `Slice<Vec<u8>>` on 64-bittiselle kohteelle tasan 32 tavua ja 32-bittiselle 20 tavua, ja uudelleenleikkaus ei varaa.

- `Slice::new` / `new_mut`: tarkistaa alueen alustetun etuliitteen ja kirjoitettavan kapasiteetin mukaan; alueesta ulos palauttaa `BufError::SliceOutOfBound`, lopun siirtymä ei mahdu `u32`:iin palauttaa `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: ottaa omistajan takaisin tai lainaa sen, kaksi jälkimmäistä poikkeavat näkymästä.
- `start` / `end` / `range`: näkymän absoluuttiset siirtymät alimman puskurin päällä.
- `flatten`: sulauttaa kaksi näkymän tasoa yhteen, siirto suhteessa uloinpimpään puskuriin.
- `IoBufExt::try_slice` / `slice`: leikkaa näkymän jokaiselle lukuvaihtoehtoiselle puskurille, `slice` panikoi alueesta ulos.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: leikkaa kirjoitettavan näkymän jokaiselle kirjoitettavalle puskurille.

`Slice` toteuttaa `IoBuf`:n, `IoBufMut`:n ja `SetLen`:n: purkaminen siirtää alimman osoitteen näkyvän alkupisteen eteen, tokeni omistaa koko varauksen, ja palautus rakentaa samman näkymän tokenin mukaan.

### Kaksoisjakso

`IoPair<A, B>` on kahden puskurin kaksis, kentät julkiset, ja yhdellä kutsulla voi lähettää kaksi jaksoa.

- `new` / `into_inner`: kääre ja omistajoiden palautus.
- `IoVecBuf`: `vec_len` on aina 2, `total_len` on kahden alustetun pituuden summa, `into_raw_vec` kirjoittaa enintään kaksi kohtaa.
- `IoVecBufMut`: `total_cap` on kahden kapasiteetin summa, `into_raw_mut_vec` kirjoittaa enintään kaksi kirjoitettavaa kohtaa, `set_vec_len` täyttää ensin ensimmäisen jakson ja varaa sitten toisen.

Ensimmäisen puskurin purkamisen jälkeen tokeni on guardaation hallinnassa; toisen purkamisen panikoitaessa guards palauttaa ensimmäisen, ei vuoduta eikä vapauta kaksinkertaisesti.

### Paikallinen omistaja

`LocalBuf` ja `LocalBufMut` kuuluvat yhteen ydimeen, viittauslaskuri on `Cell<u32>`-sessiossa, tyyppi on merkitty eikään `Send` eikä `Sync`.

`LocalBuf` on kolme säilytysmuotoa: `INLINE_CAP`:n (23 tavua) ylittämätön payload sijoitetaan arvon sisään; staattinen payload lainaa `&'static [u8]`; suurempi payload sijoitetaan jaettuihin blokkeihin. Jaetuissa blokkeissa on kaksi otsaketta: tavallinen blokki sijoittaa 16 tavun `RcShared`n ja payloadin samaan allokaatioon, eristetty otsake `DetachedShared` allokoitaa erikseen ja osoittaa tarkkaan kokoonsa määritellyn paljaan lohkon. Vain `LocalBuf` toteuttaa `Clone`n: inline-payload kopioidaan tavu kerrallaan, staattinen payload jaetaan, ja jaettujen blokkien viitekuljetus kasvatetaan yhdellä.

`LocalBuf` toteuttaa `Deref<Target = [u8]>`n ja `AsRef<[u8]>`n, ja `LocalBufMut` toteuttaa lisäksi `DerefMut`n ja `AsMut<[u8]>`n.

- `INLINE_CAP`: inline-payloadin yläraja, vakio 23.
- `new` / `from_static`: tyhjyys ei varaa, staattinen kuroma ei kopioitu.
- `copy_from_slice`: kopioi kuorman inline-arvoon tai tavalliseen jakolohkoon.
- `from_vec`: enintään `INLINE_CAP` pitkä kuurma kopioituu inline; suuremmat kuormat ottavat suoraan haltuun `Vec`:n kerrosallokaation, ei kopioinnia eikä uudelleenallokaatiota; tyhjät vektorit käsitellään tavallisina kopioina ja vapautetaan.
- `len` / `is_empty` / `as_slice`: näkyvät tavut.
- `slice`: inline-kuroma kopioi uudeksi inline-arvoksi; staattinen ja jaettu kappale jaetaan nollakopiointina, jaetussa kappaleessa laskuri nostetaan ensin ja osoite siirretään.
- `split_to` / `split_off`: jakaa näkyvät tavut kahteen osaan annetussa paikassa, jaettu kappale vain lisää viittauksen ja siirtää osoitetta, inline-kuroma kopioi paikalleen.
- `try_into_mut`: onnistuu vain, kun kuurma on tavallinen jakolohko tai eriytetyllä otsakkeella varustettu lohko ja `ref_cnt == 1`; inline, staattinen, edelleen muiden omistamat ja poolatut lohkot palautetaan sellaisenaan. Eriytetyllä otsakkeella varustettu lohko eriyttää otsakkeen samalla ja palautetaan otsakkeettomaksi kirjoitettavaksi puferiksi alkuperäisellä alkuosoitteella ja kapasiteetilla. Onnistuessa `len > 0` julkaisee `ptr`:stä lohkopaatteen asti kirjoitettavaksi, `len == 0` poistaa etuliitteen suoraan.

`LocalBuf`:n `IoBuf::into_raw` nostaa tyhjää inline-kuroman ensin jaettuun kappaleeseen, tokenin siirto ei mitätöi ytimelle luovutettua osoitetta; tyhjä inline palauttaa nollapituisen roikuvan osoitteen. Tokeni `LocalRaw` omistaa alkuperäisarvon kokonaan, `from_raw` ottaa sen takaisin suoraan.

`LocalBufMut`:lla ei ole inline-polkua eikä se toteuta `Clone`:a: `with_cap` allokoittaa suoraan täsmälleen `cap` tavun otsakkeettoman raakalohkon, kun `cap > 0`, ilman otsaketta, joten 4 KiB:n pyyntö osuu allokaattorin 4 KiB:n kokoluokkaan täsmälleen; `cap == 0` ei allokoikaa kuten `new`. Yksinoikeudellinen tuhoaja vapauttaa raakalohkon suoraan.

- `new` / `with_cap` / `with_shared_cap`: luo tyhjän arvon, allokoitaa tarkalleen `cap` tavua paljaan lohkon, tai allokoitaa kerralla jaetun otsakeen ja payloadin, jotta myöhempi `freeze` voi siirtää suoraan.
- `len` / `cap` / `is_empty` / `remaining_mut`: näkyvä pituus, kapasiteetti, tyhjyys ja jäljellä oleva kirjoitettava.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: näkyvien tavyjen luku ja kirjoitus sekä pituuden säätö, `set_len` on `unsafe`.
- `clear`: piilottaa kaikki tavut ja, jos se on ainoa omistaja, laskee lohkossa alussa vapautuneen etuliitteen takaisin kapasiteettiin; eriytetyllä otsakkeella varustettu lohko eriyttää otsakkeen samalla ja palauttaa otsakkeettomaan tilaan.
- `reserve`: ei allokoia, jos jäljellä oleva kapasiteetti riittää; ainoana omistajana, jos koko lohko riittää, siirretään etuliite takaisin lohkon alkuun ja vapautetaan etuliite; muuten allokoituu uusi raakalohko, jonka kapasiteetti on `len + additional`:n, `GROW_MIN`:n (64) ja vanhan kapasiteetin tuplan maksimi, jonka jälkeen kopioitu etuliite.
- `put_slice` / `put_u8`: varmistaa tilan ensin ja lisää sitten.
- `split_to_frozen` / `freeze`: jäädyttää ensimmäiset `at` tavua tai koko välittämä vain lukuun `LocalBuf`iksi, jakaa saman lohkon muuttavan arvon kanssa eikä välillä ole päällekkäisyyttä; otsakkeeton lohko saa eriytetyn otsakkeen ensimmäisellä jakamisella, `freeze` muuttaa enintään `INLINE_CAP` tavun kuorman inline-kopioinniksi ja vapauttaa raakalohkon.

`LocalMutRaw` on ytimelle luovutettava tokeni; `LocalBufMut`:n `into_raw` luovuttaa sen näkyvän etuliitteen, `into_raw_mut` luovuttaa koko kapasiteetin.

### Sivukoko ja tasaus

`ALIGN_4K` (4096) on vain suoran I/O:n minimitalaus, se ei vastaa kernelin perussivua: Apple Siliconin perussivu on 16 KiB, osa arm64-Linuxista 64 KiB. `PageArena`:n kartantapituus, `discard_range`:n palautusväli ja takapään `F_NOCACHE`/suora kirjoitus siirto täytyy laskea perussivun mukaan.

- `page_byte`: prosessin perussivu, Unixissa ratkaistaan `sysconf(_SC_PAGESIZE)`:llä; `feature = "std"`-tilassa `OnceLock` välimuistii vain kerran, `no_std + alloc`-buildissä jokainen kysely suoritetaan ilman `OnceLockia`; Windows, Miri ja bare-metal palautetaan `ALIGN_4K`:tse.
- `io_align`: `ALIGN_4K.max(page_byte())`, suora I/O ja kuvauksen tason cachetta ei oleva siirto käyttää tätä granulaatioita.
- `page_round_up` / `page_round_down`: pyöristää pituus yläs/ala s perussivuun; yläs pyöristyksen ylityksessä tyydytetään `usize::MAX`:lle, varauksen tapauksessa layout tarkistus hylkää silti.
- `PageArena`: `try_new` pyöristää kapasiteetin yläs perussivuun, `len` on aina perussivun monikertaa; `discard_range` supistaa vain sisäänpäin perussivuihin, sivujen yli menevä väli ei vahingoita eläviä sivun sisäisiä tietoja.

### Sivukappalakertymä

`SizeClass` on viisi kappalekoon luokkaa, `CLASS_CNT` on 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` on 1, 2, 4, 16 ja 64 kB.
- `block_per_arena`: kolme ensimmäistä luokkaa 64 kappaletta per sivualue, `K16` 32 kappaletta, `K64` 16 kappaletta.
- `arena_byte_len`: kappalekoko kertaa kappaletta, aina 4 kB:n monikerta.
- `for_size`: pienin luokka, joka mahtaa kyseisen koon; nolla tai yli 64 kB palauttaa `None`.

`PoolCfg` kuvaa uudelleenkäyttöstrategiaa, `new` olettaa ettei sivualueita pidetä, uudelleenkäyttö vasta kahden peräkkäisen tyhjähetken jälkeen.

- `with_min_keep_arena` / `min_keep_arena`: jokaiselle luokalle tyhjään tilaan pidettävän sivualueiden minimimäärä.
- `with_idle_tick_min` / `idle_tick_min`: kuinka monta peräkkäistä tyhjähettelyä ennen kuin uudelleenkäyttö sallitaan.

`BufPool` pitää yhdessä ydintä viisi tasoa sivulohkovyöhykettä, jokainen sivulohkovyöhyke on suoraan ydinkartattu, lohkon tila pakataan `u64`-bittikarttoihin: ensimmäisen 64 sivulohkovyöhykkeen käytettävyytbittit ovat kaapelin sisällä, lisää on lisäbittikartoissa. Allokaatio ja palautus ovat inline-kuumat polut; palautuksessa vain, kun sivulohkovyöhyke siirtyy täydestä tilaan, jossa on vapaita lohkoja, kirjoitetaan käytettävyytbittit, muuten bittikarttoja ei kosketa. Kaapelitila on `UnsafeCell`:ssä, jokainen operaatio ottaa yksinoikeudellisen lainan kerran samassa kutsussa ja päättää välittömästi, ei lainausriitoja eikä `RefCell`:n ajonaikaisia tarkistuksia; `handle_cnt` on rakenteen ensimmäinen kenttä, jakaa ensimmäisen välimuistirivin `Rc`:n viittauslkmän ja ensimmäisen kaapelin kuuman kenttien kanssa, palautuspolku lukee sen ensin ja päättää sitten, kosketetaanko vapautusatilaa.

- `new` / `with_cfg` / `cfg`: luo kertymän ja lukee tai asettaa strategian.
- `alloc` / `alloc_for`: lainaa kappaleen määrätystä luokasta tai pienimmästä mahtuvasta koosta; jälkimmäinen palauttaa `None`:n nolulle ja liian suurille kokoille.
- `trim_idle_rss`: vastaanottaa monotonisen nanosekuntiarvon ja arvioi korkean käyttöasteen kokonaislukuun perustuvalla eksponentiaalisesti painotetulla liukuvalla keskiarvolla; poistaa vapaana olevien sivupalikka-alueiden kartoituksen tai hävittää pysyvät sivut paikan päällä sekä vapauttaa välimuistutetut jäädytetyt otsikot ja palauttaa talteenotetun määrän.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: yksittäisen tai kaikkien aktiivisten blokkien, kartoitetun sivun lohkoalueen ja kartoitettujen tavujen lukumäärä.
- Klonaus lisää vain kahvaslaskuria; viimeisen kahvajan vapautuessa kokonaan tyhjät sivualuet mitätetään heti, kiireiset sivualuet vapauttavat itsensä, kun viimeinen kappale palautetaan.
- `PoolInner` toteuttaa `ReclaimHook`-rajapinnan, ja `BufPool`-luokan `on_reclaim`-käsittelijä välittää kutsun `trim_idle_rss`-funktiolle; `has_reclaim`-funktion testikriteeri vastaa `trim_idle_rss`-funktion vakaatilan varausta, vakaassa tilassa säilytettyjä ja jo poistettuja pysyviä sivuja sisältäviä sivupalloalueita ei lasketa palautettaviksi, ja tyhjäkierto voi jäädä pitkäksi ajaksi levolle.
- `reclaim_weak`: palauttaa yhteisen poolitilan sitovan `Weak<dyn ReclaimHook>`. Hooki elää sivupalojen alueen kanssa, ja kun palautushooki rekisteröidään ei enää tarvitse pitämään erillistä `Rc<BufPool>`, joka on olemassa vain `Weak`ia varten.

`PooledBuf` on lainattu kirjoitettava kappale, tuhoaminen, jäädytys tai tokenin vapautus palauttaa kappaleen sivualueeseen.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: näkyvä pituus, kappalekoko, luokka ja pituuden säätö.
- `as_slice` / `as_mut_slice` / `set_len`: näkyvät tavut ja `unsafe`-pituuden säätö.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: antavat koko palikan alustamattoman näkymän ja ensimmäisen tavan osoitteen, ilman että `len`-lyhennys vaikuttaa; headroomia/tailroomia säilyttävien kutsujien on mahdollista osoittaa suoraan mihin tahansa siirtymään, kun `len` on nolla, ilman että perusosoitetta tarvitsee välimuistuttaa. `as_uninit_mut` on `unsafe`-metodi, ja kutsujan on pidettävä näkyvä etuliite alustettuna.
- `open_mut`: laajentaa tarpeen mukaan näkyvän pituuden arvoon `offset + need` ja palauttaa kirjoitettavan leikkauksen; ohittaa täysin alustettujen lohkujen toistuvan nollauksen; nollaa vain tarpeen mukaan kirjoittamaton loppuosa, jos aiempi kirjoitus alustamattoman näkymän kautta on rikkinut lohkotason eheyden.
- `freeze`: jäädyttää näkyvät tavut `LocalBuf`-muotoon ja korvaa otsikon mukautetulla vapautuskutsulla varustetulla palikka-otsikolla; otsikko otetaan poolin välimuistista ja palautetaan sekä välimuistutetaan viimeisen näkymän tuhoutumisen yhteydessä. Vakio-olosuhteissa sekä jäädytykseen että vapautukseen ei varata muistia. Vaikka kaikki pool-handles vapautuisivat, palikka palautetaan silti oikealle sivupalikka-alueelle, ja tyhjä arvo palautetaan suoraan.
- Toteuttaa `IoBuf`:n, `IoBufMut`:n ja `SetLen`:n; tokeni `PooledRaw` omistaa koko kappaleen.

### Kombinaattorit

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ja `WriteAtRentExt` toteutetaan automaattisesti kaikille vastaaville virtauksille, palauttaa natiivin `impl Future`:n, ei laatimatta.

- `read_exact`: täyttää `0..buf_cap()`; ensi kierroksella bufferi luovutetaan virtaan suoraan ilman `Slice`-kietoutusta, täyttyy ja palautetaan, vain osittainen luku tai `Interrupted` siirtyy jatkosilmukkaan; nollakapasiteetti onnistuu suoraan, `u32::MAX`:n ylitäminen hylätään luovutusta ennen; lähde päättyy ennenaikaisesti, ilmoitetaan `UnexpectedEof`, virta pienentää buffertä, ilmoitetaan `InvalidData`.
- `write_all`: kirjoittaa koko alustettu etuliite; ensi kierroksella luovutetaan bufferi suoraan, palautetaan yhden kirjoituksen jälkeen; jos vastaanottaja ei hyväksy yhtäkään tavua, ilmoitetaan `WriteZero`.
- `write_vec_all`: kirjoittaa koko vektorin `total_len` mukaan, osittaiskirjoituksen jälkeen sisäinen kursori piilottaa hyväksytyt tavut ja seuraava kierros jatkaa oikeasta kohdasta; palauttaa `(tulos, hyväksytyt tavut, alkuperäinen vektori)`, epäonnistumisen tapauksessa antaen kirjoitetun etuliitteen, josta kutsija voi päätellä voiiko koko palaa uudelleen toistaa.
- `write_pair_all`: lähettää kaksi puskuria yhdellä kertaa `IoPair`-rajapinnan kautta; jos siirtokerros ei ole vastaanottanut yhtäkään baittia ja hylkää hajautetun kirjoituksen `Unsupported`-virheellä, operaatio palautuu automaattisesti kahteen peräkkäiseen `write_all`-kutsuun, ja molemmat puskurit palautetaan ennallaan.
- `read_exact_at`: lukee `&self`:llä peräkkäin osoitetusta kohdasta `off` lähtien, siirtymä etenee edistymisen mukana; siirtymän summa ylittää `u64`:n ilmoittaa `BufError::OffsetOverflow`.
- `write_all_at`: `&self`-viitteen avulla kirjoitetaan koko alustettu etuliite, mikä mahdollistaa samassa kahvassa erillisten segmenttien samanaikaisen kirjoittamisen.

Kunkin menetelmän virheenä puskuri palautetaan virheen mukana.

### Hallittu kopiointi

`copy_managed` ja `copy_managed_pooled` kirjoittavat hallitun lukijan jokaisen lainaaman ikkunan kirjoittajalle: ikkuna kopiotetaan ensin väliaikaisuuteen, sitten `consume` eläkelee, vasta sitten luovutetaan kirjoitettavaksi, joten kirjoittaminen ei lainaa lukijan rengaspuhkurin tilaa.

- Molemmat jakavat saman silmukan: väliaikainen kapasiteetti riittää vain nykyiselle ikkunalle hankitaan uusi, muuten toistetaan; ikkuna ensin raakakopioitu väliaikaan ja `set_len`, sitten `consume` peruttu.
- `copy_managed`: ensimmäinen kierros varaa kiinteän 64 KB:n otsikkottoman `LocalBufMut`-väliaikaisen.
- `copy_managed_pooled`: ensimmäinen kierros ottaa kertymästä pienimmän ikkunaan mahtuvan kappaleen, ikkunan kasvaessa korkeintaan `K64`:iin, yli kaikkien luokkien ilmoittaa `InvalidInput`; väliaikainen kappale tulee kertymästä, virheessä tai peruutuksessa palautetaan suoraan.
- Molemmat palauttavat kirjoittajan hyväksymien tavyjen kokonaismäärän, lasku ylittää `u64`:n ilmoittaa `InvalidData`.

Molempien ainoa ero on väliaikaisen kappaleen lähde: ensimmäinen luo oman kumikappaleen, jälkimmäinen käyttää kertymän kappaleita uudelleen.

### Ominaisuudet ja käännöksen porttaus

Oletus: `std` päällä; suljettuessa käännetään `#![no_std]` + `alloc`:llä, toimii `aarch64-unknown-none`, `x86_64-unknown-none` yms. käyttöjärjestelmättömille kohteille.

- `default = ["std"]`: säilyttää isäntäkäyttäytymisen.
- `std`: lisää ainoastaan muunnoksen `std::io::Error`-tyypiksi sekä välittää `hio_trait/std`- ja `thiserror/std`-toiminnot.
- Unixin `libc`-riippuvuus suljetaan oletusominaisuuksineen, `--no-default-features` -`#![no_std]`-buildi käytettävissä.

Ilman `stdia`, `BufError` voidaan muuntaa edelleen `hio_trait::IoError`iksi, vain `std::io::Error`-konversiot ovat portattuina. Bare-metal kohteilla sivupalovaraus käyttää globaalin allokoijaan `alloc_zeroed`ia, vapautus `deallocia`, `discard_chunk` palauttaa `false`n.

### Virheet

`BufErrorllä` on kolme varianttia: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ja `OffsetOverflow { off, delta }`. Kun `std` on päällä, `io::Error`-muunnos karttautetaan `InvalidInput`:lle; millä tahansa ominaisuusyhdistelmällä muunnetaan `hio_trait::IoError`iksi.

## Suorituskykytestien erittely

${ ./bench/detail.md }
