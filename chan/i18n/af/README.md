# hio_chan

hio se kanaalbiblioteek: dieselfde stel ongesperde kwouekerns verskaf tegelyk blokkeer- en asinchronie-eindes.

Statische soorte word by kanaalopbou vasgestel; eindes kan sonder kopiëer omrig word. Gesuspendeerde en wakker word wagknoppies vas in futures of roeperse stakraam vasgepen; normale stuur/ontvang het geen hoop-geheue-allokasie nie.

## Prestasie-evaluering

${ ./bench.md }

## Kernkenmerke

- Stakraam-vas wagknoppies: `SingleWait` word in die kanaalkern ingeëntegreer; `WaitNode` is direk 'n veld van `RecvFut` en `SendFut`; asinchronie-suspendering en blokkeer-suspendering deel dieselfde stietmasien; wagpaaie word nie verpak nie.
- Statische soorte: `spsc`, `mpsc`, `mpmc` kies op kompileertyd die kwouekimplementasie, produksie- en verbruik-basis en die wagregister; `Single` en `Multi` merk of handvatsels gekloon en oor draade gedeel kan word.
- Blokkeer- en asinchronie-eindes deurdring mekaar: vier opboukombinasies dek blokkeer stuur/ontvang, asinchronie stuur/ontvang en gemengde stuur/ontvang; `into_async` en `into_blocking` verskaf direk kernbesit sonder datakopies.
- Eenmalige kanaal met 'n enkele atoom lees/skryf-hervat: `oneshot` gebruik stuur- en ontvangkante se eie uitmerke om kernbesit vas te stel; 'n voltooide ronde het geen atoomoperasies op die ontvangkant nie; `OneshotPool` hergebruik kernes om herhaalde allokasie te vermy.
- Sluit-broadcasting: `NullQueue` dra nie boodskappe nie; dit broadcast slegs dat alle stuurders gesluit het. `CloseHandle` is kloonbaar; die laaste handvatvrylating of uitdruklike `close` wek die ontvangkant.
- Kompakte waggruppe: `WaitGroup` pak wagbit, wagtergetal en eienaarsgetal in 'n enkele 64-bit atoom-woord; `guard` en wagterontbinding voer elkeen een atoom-opdatering uit; `InlineWaitGroup` kan direk ingebed word.
- Verkeersprimitiewe: `Select` registreer aankomstevenemente vir tot 64 kanale met 'n bitkaart en heg oorloopwoorde aan soos nodig; ondersteun blokkerende en asinkrone wagte; wanneer aktiewe slotte gelyktipe is, word die volledige ronde-skandering in 'n monomorfiese funksie voltooi. `TypedSelect` fikseer die ontvanger-tipe in die handtekening en loop tydens uitvoering dieselfde ronde-roetekaalsel as `Select` en gebruik slegs tipeparameters om onpassende ontvangers te verwerp by die kompilasietyd; `Multiplex` leeg gelykvormige kanale volgens per-kanal geweegte.
- Gelyk-draad kanale: `*_local_async` keer `!Send` eindes terug; die kompilieraar verseker dat beide eindes op dieselfde draad bly, en die kern sluit dus alle inter-kern wakker-hindernisse af.
- Kies die ontwaakprotokol volgens platform en kapasiteit: by konstruksie van eindpunte oor draadjies word die protokol bepaal deur `barrier::light_barrier_free()` en die kapasiteit. Linux registreer versnelde `membarrier`; op Windows gebruik grootkapasiteit- en onbeperkte eindpunte die asimmetriese protokol "nul hardwarerelings op die warmpad + een prosesvlakververversing aan die stilstaansy", terwyl klein kapasiteit (`cap <= ASYNC_SC_MAX_BOUND`, 256) en die oorblywende platforms simmetriese SC behou; sien `shared::async_sc_bounded`.
- Opsionele uitvoertyd-integrasie: nadat `rt` geaktiveer is, word gelyk-kern wakker met 0 atoom LIFO in die reeks ingesorteer; timeout hergebruik 'n 4KB getyd-wiel; 'n 1Hz haak herwin vrye blokke in segmenteerde kwoue.

## Kenmerk-pore

- Standaardbou (leë funksie): kanale, geblokkeerde en asynchrone eindpunte, routekiesing, waggroepering, eenmalige kanale en afsluituitsending
- `rt` (nie-standaard): voer [hio_exec](https://docs.rs/hio_exec) in; voeg `send_timeout` en `recv_timeout` vir asynchrone eindpunte by, asook `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` en die UI-ontwaakpoort
- `spin-stats` (nie-standaard): draadjie-lokale keusertellers (`spin_stat::Stats`, `take` en `record_*`) en stuur `hio_queue/spin-stats` deur; die roeteskepper registreer die aantal slotondersoeke per draadjie; wanneer dit standaard afgeskakel is, is die tellingsoorkoste nul

Die `rt`-module is self `pub(crate)` en word nie buite-aan blootgestel nie; nadat dit geaktiveer is, word slegs `TrimSpare` via die crate-wortel geëksporteer; die UI-opwekpoort word via die `ui_wake`-module en `ChanUiGate` geëksporteer.

Asinchronie-eindes is nie van `rt` afhanklik nie: `send` en `recv` genereer nul-verpakkende futures; `send_with_timer` en `recv_with_timer` aanvaar enige getyde future.

## Lê-uitleg

- `src/lib.rs`: modul-verklaring, einde- en fout-tipe her-eksport, asook `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` verenigde trait.
- `src/error.rs`: kanaaloperasie- en timeout-fout tipes.
- `src/block_tx.rs`: blokkeer-stureinde `Tx`, `MTx` en `WeakTx`.
- `src/block_rx.rs`: blokkeer-ontvang-eindes `Rx`, `MRx`, `WeakRx` en iteratorkwartiere.
- `src/async_tx.rs`: asinchronie-stureindes `AsyncTx`, `MAsyncTx` en nul-verpakkende stuur-future `SendFut`.
- `src/async_rx.rs`: asinchronie-ontvang-eindes `AsyncRx`, `MAsyncRx` en nul-verpakkende ontvang-future `RecvFut`.
- `src/local.rs`: gelyk-draad eindes `LocalTx`, `LocalRx` en `!Send` futures `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: enkel-produkter-enkels-verbruiker opbou, asook `Ring`, `One`, `Seg` soorte-aliasse.
- `src/mpsc.rs`: konstruktore vir meervoudige produsente en 'n enkele verbruiker, asook `Ring`, `One`, `Seg`, `SegFifo` en `Null` as tipealiasse.
- `src/mpmc.rs`: konstruktore vir meervoudige produsente en meervoudige verbruikers, asook `Ring`, `One`, `Seg`, `SegFifo` en `Null` as tipealiasse.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` statiese soorte-definisies.
- `src/shared.rs`: `ChanShared` kern, wat met 'n 128-bite kassery die kwou en koue verwysingsgetal isoleer.
- `src/wait/`: wagregistrasie `WaitReg`, blokkernode `BlockNode`, asinkroniese node wat in die toekoms vasgestel kan word `WaitNode` en inlyn `SingleWait`.
- `src/wait_multi.rs`: multi-wagter register `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` en `SelectRx`, met asinkroniese ingang en slot-implementasie.
- `src/typed.rs`: `Select` se gelyktipe-omhulsel `TypedSelect` en `TypedToken`, gebruik tipeparameters om die ontvanger by die kompilasietyd te fikseer.
- `src/sel_state.rs`: deelsel ongesperde aankoms-bitkaart en wagtoestand vir `Select` en `Multiplex`.
- `src/mux.rs`: geweegde bondel-onlaai `Multiplex`, `Mux` en `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: eenmalige kanaal `OneshotTx`, `OneshotRx` en kernpoel `OneshotPool`.
- `src/null.rs`: nul-buffer sluit-broadcast kwou `NullQueue` en `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` en `WaitGuard`.
- `src/stream.rs`: getyde wedloop-hulp en hergebruikbare `AsyncStream`, `AsyncSink` polstoestand.
- `src/rt.rs`: privaat module onder die `rt`-kenmerk; verskaf `TrimSpare` en 'n leë-blok-herwinningshok, en word slegs via die crate-wortel geëksporteer as `TrimSpare`.
- `src/ui_wake.rs`: `ChanUiGate`, die eenrigting UI-opwekkingspoort onder die `rt`-kenmerk, hergebruik `SleepGate` uit [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: die draadjie-lokale keusertellingsmodule onder die `spin-stats`-funksie (`Stats`, `take` en `record_*`).
- `examples/basic.rs`: volledige demonstrasie van blokkeer-rutering en blokkeer-na-asinchronie omskakeling.
- `examples/typed_select.rs`: blokkeer-rutering-demonstrasie van gelyksoortige kanaal `TypedSelect`.
- `examples/mem_audit.rs`: meet vrye kanaal se permanente geheue; verslaan allokasie-gebeure oor drie items: opbou, enkele stuur, en onlaai-nag.

## Gebruik en interfasie

Die volgende volledige voorbeeld kom ooreen met `examples/basic.rs`:

```rust
//! Demo van gemengde blokkeer en asinchronie hio_chan, Select-rutering en rt-timeout.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. Blokkeer MPSC en multi-kanaal Select oor stelseldraade.
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. Blokkeer produksie -> asinchronie hio_exec ontvang-einde, met 4KB getyd-wiel timeout.
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

Die demonstrasie-uitvoer toon twee reëls: `blocking select received: ["alpha", "beta"]` (volgorde hang af van die twee produksiedraade) en `hybrid async value: 42`. Die tweede afdeling vereis die `rt` kenmerk.

### Opbouers

`hio_chan::spsc`, `mpsc`, `mpmc` eksporteer elk die volgende funksies:

- `bounded_block(cap)`: begrensde ring, blokkeer-stureinde en blokkeer-ontvang-einde.
- `bounded_async(cap)`: begrensde ring, asinchronie-stureinde en asinchronie-ontvang-einde.
- `bounded_block_async(cap)`: begrensde ring, blokkeer-stureinde en asinchronie-ontvang-einde.
- `bounded_async_block(cap)`: begrensde ring, asinchronie-stureinde en blokkeer-ontvang-einde.
- `one_block()`, `one_async()`: oorgafkwou met kapasiteit 1.
- `unbounded_block()`, `unbounded_async()`: oneindige segmenteerde kwou.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: globale eerste-in-eerste-uit variant van die oneindige segmenteerde kwou (`SegFifo`); biljetnommers verseker ontvangsvolgorde oor alle produksiedraade, selfs nadat handvatsels oor draade verskuif is, met die koste dat multi-produksiedraade een biljetnommer-ry deel. `mpmc` en `mpsc` verskaf dit beide.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: gelyk-draad kanale vir `spsc` en `mpsc`; keer `LocalTx` en `LocalRx` terug.
- `mpsc` en `mpmc` het addisioneel `null_block()`, `null_async()`: sluit-broadcast kanale; keer `CloseHandle` en ontvang-einde terug.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` en `new::<F, S, R>()`: bou 'n eindpunt uit 'n aangepaasde `Flavor`; `build_sc` dwing die opwek-protokol aan beide kante af.

Konstrukteurs keer eindpuntpaar-bienames terug: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` en `AsyncBlockPair<F>`; `spsc` en `mpsc` het ook 'n dieselfde-draad `LocalPair<F>`.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` en `mpsc::unbounded_local_async()` se `Seg` is 'n oneindige kwou wat per produksiedraad in banings verdeel is: stuur binne dieselfde produksiedraad is streng eerste-in-eerste-uit; tussen verskillende produksiedraade is geen volgordegarantoe nie. Baning is per draad en nie per stuurhandvat nie, dus nadat 'n `MTx` of `MAsyncTx` handvat na 'n ander draad verskuif is, kan die handvat se vroeë boodskappe later ontvang word as dié wat die nuwe draad verstuur. Waar enkel-handvat volgorde na oor-draad-verskuiwing behou moet word, laat die handvat op een draad stuur of sink stuur self.

Waar globale volgorde nodig is, gebruik `mpsc::unbounded_block_fifo()` of `mpsc::unbounded_async_fifo()` (`SegFifo`): dit behou 'n enkele biljetketting, die ontvang-einde sien alle produsent se boodskappe in stuurvolgorde, en handvat-oor-draad-verskuiwing verwarrel nie die volgorde nie; die koste is dat multi-produkters vir elke boodskap om dieselfde biljetnommer-kassery stry, en deurgang daal met die aantal produksiedraade. Waar deurgang prioriteit het en slegs binne-draad-volgorde tel, gebruik die verstrokke `Seg`.

`mpmc::unbounded_block()` en `mpmc::unbounded_async()` se `Seg` is ook per produksiedraad gebaneer: 16 onafhanklike `MpmcSeg` banings hanteer elk multi-produkters en multi-verbruikers; verbruikers skandeer op rond-roer oor banings. Eerste-in-eerste-uit binne dieselfde produksiedraad; geen volgorde tussen verskillende produksiedraade nie; handvat-oor-draad-verskuiwing se effek is dieselfde as `mpsc`. Vir enkel-handvat oor-draad volgorde of globale biljetnommer-volgorde, gebruik `mpmc::unbounded_block_fifo()` en `mpmc::unbounded_async_fifo()` (`SegFifo`), wat terugkeer na 'n enkele `tail`/`head` ketting, met die koste dat alle draade om dieselfde biljetnommer-ry stry.

Die verstrokke `Seg` se 16 banings word na eis geïnstalleer; elkeen kassif slegs 1 / 2 reserveblokke. 'n Leë kanaal se permanente voetafdruk is ~1,2 KB (MPSC) en 0,9 KB (MPMC); enkel-baning `SegFifo` ~2,0 KB en 1,4 KB (`u64` las). Gebruik-ontbanings allokeer geen boodskapblokke nie; elke produksiedraad-baning installeer die omhulsel en allokeer die eerste blok eers by die eerste stuur (`u64`: omhulsel 512 biete, blok 2072 / 1024 biete). Verbruikers skandeer die `used` bitkaart; 'n enkele produkter op 'n hoë-baningsnommer word ook slegs een banklaai verkenn. By baie kanale maar min stuurdraade, verkies `Ring` of `SegFifo`.

### Blokkeer-eindes

`Tx` en `MTx` verskaf `try_send`, `send`, `send_timeout`, `send_batch` en `send_batch_vec`; `Rx` en `MRx` verskaf `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` en `iter`.

Beide eindes het `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` toestand-queries; `into_async` skakel oor na asinchronie-eindes. `MTx`, `MRx` se `downgrade` gee `WeakTx`, `WeakRx`; swak handvatsels verleng nie kanaallewensduur nie.

### Asinchronie-eindes

`AsyncTx`, `MAsyncTx`, `AsyncRx` en `MAsyncRx` verskaf `try_send`, `send`, `try_recv`, `recv`, `try_send_batch` en `try_recv_batch`, asook `send_with_timer` en `recv_with_timer`. Nadat `rt` geaktiveer is, is daar addisionele `send_timeout`, `recv_timeout`, `bind_ui_wake` en `register_reclaim`. Die `downgrade` van `MAsyncTx` en `MAsyncRx` gee `WeakAsyncTx` en `WeakAsyncRx`; swak handvatsels verleng die lewensduur van die kanaal nie.

`AsyncTx` en `AsyncRx` gebruik 'n registrasie met 'n enkele waggleuf; `send`, `recv` en hul tydigingsvariante leen `&mut self` eksklusief, sodat daar by dieselfde eindpunt dus slegs een opgeskorte future kan wees; `MAsyncTx` en `MAsyncRx` gebruik 'n registrasie met veelvoudige wagters, bly `&self` en staat gelyktydige wagging toe.

`AsyncStream` en `AsyncSink` leen onderskeidelik `AsyncRx` en `AsyncTx` eksklusief tydens konstruksie (`new(&mut rx)`, `new(&mut tx)`), bewaar future-toestand oor opvragings heen en laat die select-siklus toe om herhaaldelik te stuur en te ontvang.

### Gelyk-draad kanale

Waar beide eindes op dieselfde draad gebruik word, is wakkerprotokol se hindernisse slegs koste. `spsc::bounded_local_async`, `mpsc::bounded_local_async` en sulke opbouers keer `LocalTx`, `LocalRx` terug; hul `PhantomData<Rc<()>>` maak die eindes en die deur `send`, `recv` gegenereerde futures almal `!Send`; die kompilieraar verwerp oor-draad-verskuiwing, en die kern skuif dus `sc_fence`, `light_barrier` en stopkant-hindernisse oor.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Binne dieselfde draad kan direk nie-blokkeer stuur/ontvang plaasvind; by afwisseling suspendeer dit nooit.
tx.try_send(1).expect("het vrye ruimte");
assert_eq!(rx.try_recv().expect("ingestuur"), 1);

// By 'n vol ring registreer die send future 'n wakker en wag tot die gelyk-draad-tegenkant uitqueue.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` verskaf `try_send`, `send`, `try_send_batch` en toestand-queries; `LocalRx` verskaf `try_recv`, `recv`, `try_recv_batch` en toestand-queries. `mpsc` se `LocalTx` kan binne dieselfde draad gekloon word; `spsc` se is nie kloonbaar nie.

Gelyk-draad eindes verskaf nie blokkeer stuur/ontvang, `into_blocking`, swak handvatsels, `Select`-registrasie en `register_reclaim` nie: hierdie interfasies sou die kern aan 'n ander draad oorlewer of 'n oor-draad-verbond inbring, wat met die geen-hindernis-voorwaarde bots.

### Wakkerprotokole

Daar is twee roetes vir die geslote Dekker-kant tussen draad-eindpunte; tydens konstruksie word een van twee volgens platform en kapasiteit gekies (`shared::async_sc` / `shared::async_sc_bounded`; blokkerende en asynchrone eindpunte volg dieselfde reël, en slegs gemengde konstruksie fikseer die blokkerende eindpunt aan die asimmetriese kant):

- Asimetrie: op die warm pad doen produsiente slegs 'n `light_barrier`; waar Linux `MEMBARRIER_CMD_PRIVATE_EXPEDITED` registreer (of Windows), is dit 'n `compiler_fence`, d.w.s. nul hardeware-hindernisse per boodskap; die stopkant betaal een proses-vlak `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Simmetrie-se SC: beide eindes voer elkeen een `fence(SeqCst)` tussen publikasie en verkenning uit, ~7,5 ns per boodskap, maar stop vereis geen proses-vlak vernuwing nie.

Die asimmetriese skema bespaar twee skirme per boodskap; die koste geld slegs by werklike parkeer. By 'n lae parkeerkoeersit is dit vinniger (deputs-senario's −25% −44%), maar by digte parkeer is dit eerder 1,5–1,6 keer stadiger (ping-pong-vorm met kapasiteit 1). Daarom is die verstekwaarde vir begrensde eindpunte: `cap <= ASYNC_SC_MAX_BOUND` (256) gebruik SC, `cap > 256` en onbegrensde eindpunte gebruik die platform se verstek-asimmetries protokol; `Multiplex` kies 'n kant per stroom volgens sy eie kapasiteit. `chan/rt_*_park`-senario's het `_asym`-verwysingsrye, `chan/rt_*_b100`-senario's het `_sc`-verwysingsrye, en `./tool/benchGuard.js` gebruik hul mediaan-verhoudings om beide uiterstes van hierdie reël te bewaak.

### Rutering

`Select::new(mode)` skep 'n selektor; `add` gee `Result<usize, SelectError>` terug en dra by sukses die gleufnommer; `remove` kanselleer die registrasie, en `active_cnt` tel die geregistreerde kanale. Dieselfde ontvangende eindpunt mag hoogstens een gleuf in die selektor inneem; 'n ontvangende eindpunt met 'n enkele wagter (SPSC/MPSC) kan op enige gegewe oomblik slegs aan een selektor gekoppel word; oortreding van enige beperking lewer `SelectError::AlreadySelected` terug, terwyl die bestaande koppeling ongewysig bly. Ontvangende eindpunte met veelvoudige wagters (MPMC) kan deur verskeie selektors gedeel word. 'n Selektor registreer hoogstens `sel_state::SLOT_CAP` gleuwe; indien die limiet oorskry word, gee `add` `SelectError::Full` terug. 'n Afgeweerde `add` verander nie die gereedheidsbitkaart nie, en die registrasiekoste is onafhanklik van die aantal reeds geregistreerde kanale.

Blokkeerwag gebruik `try_select`, `select`, `select_timeout`; asinchroniewag gebruik `select_async`, `select_with_timer`; `select_timeout_async` hergebruik die getyd-wiel onder `rt`. `SelectMode` se `Rr`, `Rand`, `Bias` bepaal die skandeervolgorde wanneer multi-kanale gelyktydig gereed is.

`SelectToken::slot_idx` lees die slotnommer uit; `recv` haal die boodskap uit die ooreenstemsende ontvang-einde; as die token ongebruik ontleed word, word die vooraf-gereserve slot vrygestel.

`state` gee die `sel_state::SelState` terug wat die selektor met elke kanaal deel; ander drade kan dit gebruik om die wagtoestand waar te neem (`is_waiting_sc`), aangesien die selektor self nie tussen drade gedeel word nie.

Wanneer verskeie ontvanger se tipes identies is, kan `TypedSelect` gebruik word: dit vaslê die ontvanger se tipe in die handtekening en is tydens uitvoering bloot `Select` met `SelectMode::Rr`; sleuwe, bitkaarte, skandering van dieselfde tipe en die ontwaakprotokol bly heeltemal ooreenstemmend; die tipeparameter dien slegs om ontvangers van vreemde tipes op kompileringstyd te weier. Die koppelvlak is dieselfde soos `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; onder `rt` is daar ook `select_timeout_async`. `TypedToken::slot_idx` gee die sleuf, en `recv(&R)` haal die boodskap uit.

Die volgende demonstrasie kom ooreen met `examples/typed_select.rs`:

```rust
//! Toon die gebruik van 'n tipevaste `TypedSelect` op kanale van dieselfde soort.

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` skep 'n isomorfiese multi-stroom-multiplexer; `bounded_tx` en `bounded_tx_with_weight` skakel stureindes in en keer `MTx` terug. Blokkeer-onlaai gebruik `try_recv`, `recv`, `recv_timeout`; asinchronie-onlaai gebruik `recv_async`, `recv_with_timer`; `recv_timeout_async` hergebruik die getyd-wiel onder `rt`. Elke kanaal onlaai per ronde hoogstens gewet aantal boodskappe; `DEFAULT_WEIGHT` is 128.

### Eenmalige kanale

`oneshot::channel()` gee `(OneshotTx, OneshotRx)` terug. Die skeep se `send(self, val)` kan slegs een keer aangeroep word; die ontvangsy gebruik `try_recv`, `recv` en `recv_timeout` vir geblokkeerde lees, of kan direk as `Future` gebruik word of `recv_with_timer` aanroep om asinkron te wag; wanneer `rt` geaktiveer is, word `recv_timeout_async` en `bind_ui_wake` verskaf.

`OneshotPool::new(cap)` kassif hoogstens `cap` kernes; `channel()` haal een op en staan dit terug nadat voltooiing; navolgende versoekings hergebruik kas-kernes met voorkeur.

### Sluit-broadcasting

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` keer `CloseHandle` en ontvang-einde terug.

`CloseHandle` kan gekloneer word; `tx_cnt` gee die aantal oorblywende handvatsels terug, en `close` verbruik die huidige handvat eksplisiet; `is_closed` op die sendende handvat rapporteer of alle ontvangende eindpunte reeds afgesluit het. Wanneer die laaste handvat vrygestel word, gee `recv` op die ontvangende kant 'n sluitingsfout terug.

### Waggruppe

`WaitGroup::new`, `with_data` en `with_threshold` skep waggroepering; `guard` lei `WaitGuard` af, wat by dekonstruksie die teller met een verminder; `set_threshold` pas die ontwaakdrempel dinamies aan; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` en `wait_async` word vir navrae en wagting gebruik; wanneer `rt` geaktiveer is, is daar ook `bind_ui_wake`.

`InlineWaitGroup` gee 'n konstante generiese drempel en verskaf `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; dit kan self ingebed word in strukture.

### Geheuemeting

`examples/mem_audit.rs` installeer 'n tellende allokator en druk drie presiese hoop-allokasie-gebeure per kanaal: na opbou, na 'n enkele boodskap gestuur, en die reserveblokke wat na onlaai nog gehou word.

```sh
cargo run -p hio_chan --example mem_audit
```

Die inlig-deel word ook afsonderlik met `size_of` gedruk. Begrenste ringe en boodskapblokke is hoofsaaklik hoop-deel; handvatsels en banings-laanings-arrays is hoofsaaklik inlig-deel.

### Verenigde operasies en foute

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` laat generiese kode gelyke eindes op 'n eenvormige manier hanteer.

Foute word per operasie verskei: `TrySendErr` het `Full`, `Closed`; `SendErr` beteken alle ontvangeindes is gesluit; `SendTimeoutErr` het `Timeout`, `Closed`; `TryRecvErr` het `Empty`, `Closed`; `RecvErr` beteken alle stureindes is gesluit; `RecvTimeoutErr` het `Timeout`, `Closed`. Stuurmislukking-foute kan almal deur `into_inner` die boodskap terughaal.

## Prestasie-evaluasiedetails

${ ./bench/detail.md }
