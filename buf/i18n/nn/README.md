# hio_buf

hio-kjernens buffertgrunnlegg – gjev enkjern-handteringssyklusen justert lagring, kompakte utsyn, ikkje-atoomiske lokale eigarar, sidejusterte sidebloekepoolar og les-/skriv-kombinatorar utan innpakking.

Fullføringsbaserte les-/skriv-tilkallingar: medan kjernen held bufferten, kan brukarmodusen ikkje halde ei eksklusiv peikar, og etter returnering skal bufferten overleverast att slik ho var. `hio_buf` kodar desse betingingane inn i typar: adressa er stabil i levetida, eigarskapen overleverast heil og blir gjenbygd, og verken feil eller avbrot gjev lekkasjar av allokeringar.

## Prestandavurdering

${ ./bench.md }

## Kjernefunksjonar

- Overlevering utan alias: tokenet held heile eigarskapet til blokka, og det finst ingen dinglande referansar medan kjernen brukar ho.
- Stabile adresser: inline-nyttelast blir fremja til delt blokk før ho blir gjeven til kjernen, og å flytte tokenet ugyldiggjer ikkje peikaren.
- Kompakt visning: offset blir lagra som `u32`, og gjenteke slicingar tildeler ikkje på nytt.
- Ikkje-atomisk teljing: på éin kjerne blir eigartalet halde med vanlege heiltal, slik at atominstruksjonar ikkje trengst.
- Kompakt mutabel eigar: `LocalBufMut` brukar ein merka `Backing` til å pakka saman «råallokering» og «delt hode» til innanfor 32 byte; framkantreklamasjon krev ikkje lenger eitt eige grunnadrefelt.
- Enkelallokering med frysing: `LocalBufMut::with_shared_cap` allokerer hode og last direkte; seinare `freeze` overleerer berre det allereie eksisterande hode og spar den andre allokeringa.
- Statistikk for aktive blokker: `BufPool::total_live_block_cnt` summerer talet på blokker i bruk over dei fem storleiksclassane.
- Pula-zero-copy: Frising overfører berre eigarskap, blokken blir returnert når den siste visinga blir frigjeve, hovudet blir kachet og gjenbrukt i pula; frising i jamnvektstilstand allokkerer ikkje.
- Kompakte pulaerte handlar: `PooledBuf` og `ManagedBuf` er fiksert 24 byte; lengd, størrelsesklasse og slot-merknad er pakka inn i éin `u32`.
- Gjenvinning ved ledig kapasitet: det aktive høgvassmerket avgjer om residente sider skal avmappast eller forkastast på staden.
- Same sidestorleik: `page_byte` les prosessens baseside, `io_align` tek den største av baseside og `ALIGN_4K`, `page_round_up` / `page_round_down` nyttast til sideblokk-mappe og reklamasjonsomspenn; 16 KiB-sidene på Apple Silicon blir ikkje behandla som 4 KiB.
- Bufferet går ikkje tapt ved feil: kombinatorane gjev feilen og bufferet tilbake saman.
- Standard `no_std` + `alloc`: kompilar utan operativsystem-destinasjon; `std` legg til berre standardbibliotek-feilomgangar.

## Filstruktur

- `src/lib.rs`: moduleksportar, alle offentlege typar blir importerte frå crate-rota.
- `src/error.rs`: `BufError` og konvertering til `io::Error`.
- `src/sys.rs`: private systemkallingar og sidestorleiksbuffert, storesidehint, sideblokk-mappe og frigiing, frigiing av permanente sider.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` og `AlignedBuf`.
- `src/slice.rs`: `Slice` og slice-utvidings-traitane `IoBufExt` og `IoBufMutExt` for høvesvis lesing og skriving.
- `src/local/`: `LocalBuf`, `LocalBufMut` og tokenar `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` og `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` og `ManagedBuf` for forvalta mottaksbuffertgjenbruk i nettverksbackend; `new` løyser `buf_len` til storleiksclass ved konstruksjon og buffrar den, `acquire` lån direkte frå det nivået, og rapporterer at det ikkje er støtta ved overskriding av det øvste nivået.
- `src/comb.rs`: dei fire kombinator-traitane, samt `copy_managed` og `copy_managed_pooled`.
- `examples/buf_basic.rs`: komplett køyrbar demo.

## Bruk og grensesnitt

```rust
//! Gjennomgang av kjernen i `hio_buf`: justert lagring og kompakte utsyn, ikkje-atoomiske lokale eigarar,
//! sidejusterte sidebloekepoolar og leasbaserte straumkombinatorar,
//! alle drivne av ein enkel éinfilskjører over fragmenterte simulerte overføringar.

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

/// Driver `fut` til fullføring i den gjeldande tråden.
///
/// Ingen av dei simulerte overføringane nedanfor ventar på vekking før slutt, ein busy-loop er nok.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmentkjelde: éin `read` overleverer som mest `frag` byte.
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
    // SAFETY: Kopieringa nedanfor initiserer nøyaktig `0..take`, og `set_len` publiserer same område.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: Frå `pos` i lasten finst `take` lesbare byte,
    // målbufetten inneheld `buf_cap()` skrivbare byte.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: Kopia ovan initiaserte nøyaktig dei fyrste `take` bytea.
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

/// Fragmentdestinasjon: éin `write` tek imot som mest `frag` byte.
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
      // SAFETY: Etter delinga svarar kvell eiga buffert til ei gyldig post,
      // `take` fell framleis innanfor det lesbare intervallet.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` er den einaste ikkje-gjenstilte tokenen i denne kallinga.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Forvalta kjelde: `fill_buf` lånar ein vinda som mest `frag` byte.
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
  // Justert lagring og kompakt utsyn. `slice_mut` opnar ein skrivbar vinda,
  // `read_exact` fyller han, `into_inner` gjev att eigarskapen, så
  // `slice` les det initialiserte prefikset utan ny allokering.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // To eiga buffertar slått saman i éin scatter-gather-vekt for éin kalling.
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

  // Lokal eigar. Det fryste prefikset og fryste halen delar den same allokeringa,
  // utsnitt gir ikkje kopiar, blokken vert henta attende når ho vart den einaste eigaren.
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

  // Sidebloekepool. Henta den minste eigna klassen, fylla ved fragmentlesing og fryst utan kopiering;
  // ved destruerjing av det fryste utsnittet vert blokken gjeven attende, inaktive sidebloekeområde vert avmappe ved neste riking.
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

  // Leasbasert kombinator. `read_exact` fyller fragmentkjelda, `write_all` tømmer fragmentdestinasjonen,
  // `copy_managed_pooled` lèt forvalta lesarvinda streyma gjennom same poolede blokk.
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

Full køyrbar demonstrasjon: sjå [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Grensesnitt

### Justert lagring

`AlignedBuf` har startadressa justert etter `ALIGN_4K` (4096 byte), strukturen er på 24 byte og er meint for direkte lesing og skriving; han eig heile tildelinga åleine, kan flyttast mellom trådar, men deler ikkje skrivbare byte.

- `try_with_cap` / `with_cap`: tildeler `cap` byte med synleg lengd null; når layouten ikkje kan representerast, returnerer den første `BufError::CapOverflow`, medan den siste panikkerer direkte.
- `with_zeroed`: tildeler `cap` byte og nullinitialiserer dei; synleg lengd er lik kapasiteten.
- `from_slice`: tildeler og kopierer `src`; synleg lengd er lik lengda på slicen.
- `cap` / `len` / `is_empty`: kapasitet, synleg lengd og sjekk av om bufferet er tomt.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adressa til første byte og det synlege prefikset.
- `clear` / `truncate` / `set_len`: skjule alle byte, kutte, justere synleg lengd; `set_len` er `unsafe`, kallar må garantere at ny lengd ikkje overstiger kapasiteten.

Ein tom verdi brukar ein dinglande peikar med adresse `ALIGN_4K`, og slicar med null lengd er framleis gyldige; `Deref`, `AsRef` og `AsMut` peikar alle på det synlege prefikset. Eit `IoBuf`-token er adresse, kapasitet og lengd, medan `IoBufMut` i tillegg gjev heile kapasiteten til kjernen.

### Kompakte visningar

`Slice<B>` lagrar `start..end` over den underliggjande bufferten, to offsetar pakka i `u32`; `Slice<Vec<u8>>` er nøyaktig 32 byte på 64-bit-destinasjonar og 20 byte på 32-bit; vidare kutting allokerer ikkje.

- `Slice::new` / `new_mut`: kontrollerer området høvesvis mot det initialiserte prefikset og den skrivbare kapasiteten; utanfor grensene gir `BufError::SliceOutOfBound`, og når slutt-offsetet ikkje får plass i `u32`, blir `CapOverflow` returnert.
- `into_inner` / `as_inner` / `as_inner_mut`: hentar tilbake eller lånar eigaren; dei to siste går ut or visninga.
- `start` / `end` / `range`: dei absolutte offseta til visninga i det underliggjande bufferet.
- `flatten`: slå to utsynslager saman til éin, offsetar relativt til den ymste bufferten.
- `IoBufExt::try_slice` / `slice`: lag ei visning for kvart skrivebeskytta buffer; `slice` panikkerer når området er utanfor grensene.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: lag ei skrivbar visning for kvart skrivbare buffer.

`Slice` implementerer `IoBuf`, `IoBufMut` og `SetLen`: ved nedbryting blir den underliggjande adressa flytt fram til synleg start, tokenet held heile tildelinga, og ved gjenoppretting blir same visninga bygd opp att etter tokenet.

### Todelt vektor

`IoPair<A, B>` er eit par med to buffer, felta er offentlege, og begge segmenta kan sendast inn i eitt kall.

- `new` / `into_inner`: pakkar inn og hentar tilbake dei to eigarane.
- `IoVecBuf`: `vec_len` er alltid 2, `total_len` er summen av dei to initialiserte lengdene, og `into_raw_vec` skriv høgst to oppføringar.
- `IoVecBufMut`: `total_cap` er summen av dei to kapasitetane, `into_raw_mut_vec` skriv høgst to skrivbare oppføringar, og `set_vec_len` fyller først det første segmentet før det andre blir tildelt.

Etter at det første bufferet er brote ned, held ein guard på tokenet; om nedbrytinga av det andre panikkerer, byggjer guarden det første opp att, slik at det verken lekk eller blir dobbelt frigjeve.

### Lokale eigarar

`LocalBuf` og `LocalBufMut` høyrer berre til éin kjerne, referanseteljinga ligg i `Cell<u32>`, og typane er markerte som verken `Send` eller `Sync`.

`LocalBuf` har tre lagringsmåtar: last som ikkje overstig `INLINE_CAP` (23 byte) vert lagra i verdien; statisk last lener på `&'static [u8]`; større last vert lagra i delte blokkar. Delte blokkar har to typar hoder: vanlege blokkar legg 16 byte `RcShared` og last i same allokering, medan det fraskilte hodet `DetachedShared` vert allokert for seg sjølv og peikar på ei naken blokk av nøyaktig storleik. Berre `LocalBuf` implementerer `Clone`: innleggslast kopierast byte for byte, statisk last er delt, referanseatla i delte blokkar aukar med éin.

`LocalBuf` implementerer `Deref<Target = [u8]>` og `AsRef<[u8]>`, medan `LocalBufMut` i tillegg har `DerefMut` og `AsMut<[u8]>`.

- `INLINE_CAP`: øvre grense for innleggslast, konstant 23.
- `new` / `from_static`: tomme verdiar tildeler ikkje, og statisk nyttelast blir ikkje kopiert.
- `copy_from_slice`: kopierer lasta inn i inlinverdi eller vanleg delt blokk.
- `from_vec`: last på inntil `INLINE_CAP` kopierast inlinest; større lastar tek direkte eigarskap over `Vec` si heap-allokering, kopierer ikkje og allokerer ikkje på nytt; tom vektor blir hanelt som vanleg kopiering og frigitt sjølv.
- `len` / `is_empty` / `as_slice`: synlege byte.
- `slice`: inline-nyttelast blir kopiert til ein ny inline-verdi; statisk nyttelast og delte blokker blir delte utan kopiering, og for delt blokk blir teljaren auka med éin før peikaren flyttast fram.
- `split_to` / `split_off`: deler dei synlege byta i to på den oppgjevne posisjonen; delte blokker aukar berre referansen og flyttar peikaren, medan inline-nyttelast blir kopiert på staden.
- `try_into_mut`: vellykkast berre når lasta er ein vanleg delt blokk eller ein separert-hovud-blokk og `ref_cnt == 1`; inlin, statisk, med andre eigarar, og poola blokkar blir returnert som dei er. Ein separert-hovud-blokk blir også separert frå hovudet og gjenoppregt som hovudlaus skrivebar buffert ved opphavleg base og kapasitet. Ved suksess: `len > 0` gjer alt frå `ptr` til blokkeinde skrivebart; `len == 0` henter prefikset direkte tilbake.

`IoBuf::into_raw` for `LocalBuf` fremjar først ikkje-tom inline-nyttelast til delt blokk, slik at å flytte tokenet ikkje ugyldiggjer adressa som er gjeven til kjernen; tom inline returnerer ei dinglande adresse med lengd null. Tokenet `LocalRaw` held heile den opphavelege verdien, og `from_raw` hentar han direkte tilbake.

`LocalBufMut` har ingen inlin-sti, og implementerer ikkje `Clone`: `with_cap` allokerer direkte nøyaktig `cap` byte som ein hovudlaus råblokk når `cap > 0`, utan noko hovud, slik at ein 4 KiB-forespurnad treffer nøyaktig 4 KiB-størrelsklassen hos allokeraren; `cap == 0` allokerer ikkje, på same måte som `new`. Einaukastig destruksjon frir råblokka direkte.

- `new` / `with_cap` / `with_shared_cap`: opprett ein tom verdi, alloker ei naken blokk med nøyaktig `cap` byte, eller alloker delte hode og last i éin gong, slik at ein seinare `freeze` kan overta direkte.
- `len` / `cap` / `is_empty` / `remaining_mut`: synleg lengd, kapasitet, sjekk av tomme og attverande skrivbar kapasitet.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: lesing og skriving av synlege byte samt lengdejustering; `set_len` er `unsafe`.
- `clear`: skjuler alle byte, og når objektet er den einaste eigaren, tel den tomme prefikset ved blokkstarta tilbake i kapasiteten; ein separert-hovud-blokk blir også separert frå hovudet og gjenoppregt i hovudlaus tilstand.
- `reserve`: når gjenværande kapasitet er nok, allokerer ikkje; er objektet den einaste eigaren og heile blokka er stor nok, flyttar prefikset tilbake til blokkstarta og henter prefikset tilbake; annars allokerer ein ny råblokk, med kapasitet som maksimum av `len + additional`, `GROW_MIN` (64) og det doble av den gamle kapasiteten, og kopierer deretter prefikset.
- `put_slice` / `put_u8`: sikrar plass først og legg deretter til.
- `split_to_frozen` / `freeze`: fryser de `at` første byte eller heile segmentet til ein berre-les `LocalBuf`, del same blokk som den variabelle verdien, og områda overlappar ikkje; ein hovudlaus blokk får ein separert hovud ved første deling; `freeze` for last på inntil `INLINE_CAP` kopierer inlinest og frir råblokka.

`LocalMutRaw` er tokenet som blir gjeve til kjernen; `into_raw` for `LocalBufMut` gjev frå seg det synlege prefikset, medan `into_raw_mut` gjev frå seg heile kapasiteten.

### Sidestorleik og justering

`ALIGN_4K` (4096) er berre den minimale justeringa for direkte I/O, ikkje lik kjernens baseside: Apple Silicons baseside er 16 KiB, nokre arm64 Linux er 64 KiB. Mappelegtheita i `PageArena`, reklamasjonsomspennet i `discard_range` og backendar sine `F_NOCACHE`/direkte-skriv-offsetar må alle reknast ut frå basesiden.

- `page_byte`: prosessens baseside; på Unix løyst via `sysconf(_SC_PAGESIZE)`; med `feature = "std"` buffert ein gong med `OnceLock`, `no_std + alloc`-bygge spørjast kvar gang utan `OnceLock`; Windows, Miri og bar-maskin fellar tilbake til `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; direkte I/O og deskriptorbasert uncached-overføring brukar denne granuleringa samla.
- `page_round_up` / `page_round_down`: rund lengda opp/ned til heile basesider; ved oppgard-overflow metting til `usize::MAX`, allokering krevst framleis avslått ved layoutkontroll.
- `PageArena`: `try_new` rundar kapasiteten opp til heile basesider, `len` er alltid eit heiltal multiplum av basesiden; `discard_range` krympar berre innover til heile basesider, over-sidintervall skadar ikkje framleis levande undersidedata.

### Sideblokkpool

`SizeClass` er fem blokkstorleiksklassar, og `CLASS_CNT` er 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` er høvesvis 1, 2, 4, 16 og 64 KB.
- `block_per_arena`: dei tre første klassane har 64 blokker per arena, `K16` har 32 blokker og `K64` har 16 blokker.
- `arena_byte_len`: blokkstorleik gonga med tal blokker, alltid eit heiltalsmultiplum av 4 KB.
- `for_size`: den minste klassen som har plass til storleiken; null eller over 64 KB gir `None`.

`PoolCfg` beskriv gjenvinningsstrategien; `new` held som standard ikkje på nokon arena, og gjenvinn først etter to ledige tikkar på rad.

- `with_min_keep_arena` / `min_keep_arena`: minste talet arenaer som skal haldast per klasse når ho er ledig.
- `with_idle_tick_min` / `idle_tick_min`: kor mange ledige tikkar på rad som må gå før gjenvinning er tillate.

`BufPool` held fem nivå med sideblokk-område innan éin kjerne; kvart sideblokk-område blir direkte kartlagt frå kjernen, og blokkstatus pressast inn i ein `u64`-bitmaske: dei første 64 sideblokk-områda sine tilgjengelege bitar er inline i haket, medan fleire går inn i ein supplementær bitmaske. Allokering og returnering er inlin varmløypar; ved returnering skriv berre sideblokk-området ein tilgjengeleg bit når det går frå fullt til å ha ledige blokkar, annars rører ein ikkje bitmasken. Haketstatus ligg i `UnsafeCell`; kvar operasjon tek berre eitt eksklusive lånes i same kallet og sluttar det straks, slik at det oppstår ingen lånekollisjonar og ein betaler ikkje `RefCell` sine runtime-sjekkar; `handle_cnt` er plassert som første felt i strukturen, og del første cache-line med `Rc`-teljar og det varme feltet i det første haket; returneringsløypa les den først, og avgjer deretter om å røre ledigstatusen.

- `new` / `with_cfg` / `cfg`: opprettar poolen og les eller set strategien.
- `alloc` / `alloc_for`: låner ut ei blokk i oppgjeven klasse eller den minste blokka som har plass til storleiken; den siste returnerer `None` for null og for store storleikar.
- `trim_idle_rss`: tek imot monotone nanosekund-målingar, estimerer høgaste vassmerke med heiltalet eksponentiell vektet glidande gjennomsnitt, opphevar mapping av inaktive sideblokkområde eller forkastar residente sider på staden, samstundes som den frigjer kachete frøsa hovud, og returnerer mengda av gjenvunne ressursar.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktive blokkar i éin eller alle arenaar, arenaar med kartlagde sider og antal kartlagde byte.
- Kloning aukar berre handtaksteljaren; når det siste handtaket blir frigjeve, blir heilt ledige arenaer avmappa med det same, medan opptekne arenaer frigjer seg sjølve når den siste blokka kjem tilbake.
- `PoolInner` implementerer `ReclaimHook`; `on_reclaim` i `BufPool` videresender til `trim_idle_rss`; kriteriet for `has_reclaim` samsvarer med restmarginen i stabiltilstand for `trim_idle_rss`; blokkområde som er beholdne i stabiltilstand og der faste sider allereie er kasta, tel ikkje som gjenvinnbare, og den inaktive syklusen kan sove lenge.
- `reclaim_weak`: gjev att `Weak<dyn ReclaimHook>` bunde til delt poolstate. Haken lev med sideblokkarenaen; ved registrerjing av reikningshake krevst ikkje eit ekstra `Rc<BufPool>` halde berre for `Weak`-si skuld.

`PooledBuf` er ei utlånt skrivbar blokk; destruksjon, frysing eller frigjering av tokenet gjev alle blokka tilbake til arenaen.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: synleg lengd, blokkstorleik, klasse og lengdejustering.
- `as_slice` / `as_mut_slice` / `set_len`: synlege byte og `unsafe` lengdejustering.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: ikkje-initiserte visingar av heile blokken og adresse til første byte, ikkje kutt av `len`; kallar som held headroom/tailroom kan direkte adressere vilkårleg offset når `len` er null, utan å sjølv kache grunnadresse. `as_uninit_mut` er ein `unsafe`-metode; kallar må halde synlege prefiks initialisert.
- `open_mut`: Utvidar den synlege lengda til `offset + need` etter behov og returnerer ei skriveleg skive, hoppar over overflødig nullsetjing av fullt initialiserte blokkar; set berre null i den uskrevne sluta etter behov dersom semantikk for heile blokkar er øyrrlegd gjennom skrift via ein ueinitialisert visning.
- `freeze`: frøsa synlege byte til `LocalBuf`, hovudet blir bytt ut med blokkhovud med eige frigjeving-kallbake; hovudet blir henta frå pula-kache og returnert og kachet når siste vising destruerast, frising og frigjeving i jamnvektstilstand allokkerer ikkje. Sjølv om alle pula-handlar er frigjeve, blir blokken enno returnert til rette sideblokkområde; tomme verdiar blir returnert direkte.
- Implementerer `IoBuf`, `IoBufMut` og `SetLen`; tokenet `PooledRaw` held heile blokka.

### Kombinatorar

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` og `WriteAtRentExt` blir automatisk implementerte for alle tilsvarande straumar og returnerer `impl Future` direkte, utan boksing.

- `read_exact`: fyller `0..buf_cap()`; første runde leverer buffertet direkte til straumen utan `Slice`, og returnerer når det er fullt; berre delvis lesing eller `Interrupted` går inn i fortsetjingssløypa; kapasitet null vellykkast direkte, over `u32::MAX` avvisast før levering; at kjelda sluttar tidleg gir `UnexpectedEof`, og at straumen krympar buffertet gir `InvalidData`.
- `write_all`: skriv heile det initialiserte prefikset; første runde leverer buffertet direkte og returnerer når det er fullt skrive; mottaker som ikkje accepterer eitt einaste byte gir `WriteZero`.
- `write_vec_all`: skriv heile vekten til `total_len`, delvis skriving skuler accepterte byte ved ein indre kurser, neste runde held fram frå rett posisjon; gjev att `(resultat, accepterte byte, opphavleg vekt)`, ved feil gjevst også den skrivne prefiksen slik at kallar kan avgjera om heil omgrein er mogleg.
- `write_pair_all`: sender to buffersegment i éin operasjon via `IoPair`; dersom overføringslaget ikkje har teke imot nokon byte og avslår spredde og samla skriving med `Unsupported`, går det automatisk tilbake til to påfølgjande `write_all`-kall og leverer begge buffera tilbake uendra.
- `read_exact_at`: med `&self` blir det lese posisjonert frå `off` i ein samanhengande sekvens, og offsetet flyttast fram med framdrifta; når summen av offset overstig `u64`, blir `BufError::OffsetOverflow` rapportert.
- `write_all_at`: skriv heile den initialiserte forstykket ved hjelp av `&self`, og gjer det mogleg å skrive samstundes til disjunkte delar på same handtering.

Når ein metode feilar, blir bufferet returnert saman med feilen.

### Handsama kopiering

`copy_managed` og `copy_managed_pooled` skriv kvart vindauge som den handsama lesaren låner ut, inn i skriveenden; vindauget blir først kopiert til mellomlagring og deretter avslutta med `consume`, før skrivinga blir sendt inn, slik at skrivinga ikkje lånar ringbufferet til lesaren.

- Dei delar same sløyfe: mellomlagringskapasitet henta att berre når ho er for liten for gjeldande vinda, elles gjenbrukt; vindan vert fyrst råkopiert inn i mellomlagring og `set_len`, så `consume` pensjonerer han.
- `copy_managed`: fyrste runde allokerer fast 64 KB hodeslaus `LocalBufMut`-mellomlagring.
- `copy_managed_pooled`: i første runde blir den minste blokka som har plass til vindaugsstorleiken henta frå poolen; når vindauget veks, stig det høgst til `K64`, og større enn alle klassar gir `InvalidInput`; mellomlagerblokka kjem frå poolen og blir returnert direkte ved feil eller avbrot.
- Begge returnerer totalt tal byte som skriveenden har teke imot, og om teljaren overstig `u64`, blir `InvalidData` rapportert.

Skilnaden ligg berre i kjelda til mellomlagringa: den første lagar sin eigen heap-blokk, den siste gjenbruker pool-blokker.

### Eigarar og kompileringsgating

Standard slår på `std`; slått av kompilar med `#![no_std]` + `alloc`, kan nyttast på `aarch64-unknown-none`, `x86_64-unknown-none` og andre bar-destinasjonar.

- `default = ["std"]`: behald vertshus oppførsel.
- `std`: legg berre til konvertering til `std::io::Error`, og passgjer `hio_trait/std` og `thiserror/std`.
- Unix `libc`-avhengigheit har standard-eigarar slått av, slik at `--no-default-features` `#![no_std]`-bygge fungerer.

Utan `std` kan `BufError` framleis omgangast til `hio_trait::IoError`, berre `std::io::Error`-omgangen er gata. Sidebloekeallokering på bar-maskin-destinasjonar gøymer via global allokator sine `alloc_zeroed`, frigiing via `dealloc`, `discard_chunk` gjev `false`.

### Feil

`BufError` har tre variantar: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` og `OffsetOverflow { off, delta }`. Med `std` slått on, omgang til `io::Error` mapper samla til `InvalidInput`; under kva som helst eigarkombinasjon kan omgangast til `hio_trait::IoError`.

## Ytreutprøving – detaljar

${ ./bench/detail.md }
