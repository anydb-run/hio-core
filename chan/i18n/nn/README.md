# hio_chan

Kanalbiblioteket til hio: same låselausa køkjerne gir både blokkerande og asynkrone endepunkt.

Statiske smakar fastsetjast ved oppretting av kanalar, og endepunkt kan vendsast med null-kopiering. Ventenodar for pausing og vekking er festesta på framtida eller på kallar-staksrammen, og vanleg sending og mottaking allokerer ikkje stakshuk.

## Ytremåling

${ ./bench.md }

## Kjerneegenskapar

- Staksfeste ventenodar: `SingleWait` er inline i kanalkjernen, `WaitNode` er direkte eit felt i `RecvFut` og `SendFut`, asynkron pausing og blokkerande pausing delar same tilstandsautomat, ventestigar inneheld ingen boxing.
- Statiske smakar: `spsc`, `mpsc`, `mpmc` fastsetjar køimplementasjon, produksjons- og konsumsjonsradialitet og venteregister ved kompileringsfase; `Single` og `Multi` markerer om handtak kan klonast og delast mellom trådar.
- Blokkerande og asynkrone endepunkt er kompatible: fire konstruksjonskombinasjonar dekkjer blokkerande send/mottak, asynkron send/mottak og blanda send/mottak; `into_async` og `into_blocking` overfører kjerne eigedomar direkte utan å kopiere data.
- Engangs-kanal med enkelt atomar les/skrive/endring: `oneshot` brukar utgangsmerkar frå både sender og mottakar for å fastsetje kjerne eigedomar; ei fullført runde inneber ingen atomar operasjonar på mottakar; `OneshotPool` gjenbrukar kjernar for å unngå gjenteken allokering.
- Lukke-broadcast: `NullQueue` bær ikkje meldingar, berre broadcast at alle senderar er lukka; `CloseHandle` kan klonast, og den siste handtak frigjer eller eksplisitt `close` vekkar mottakarane.
- Kompakt ventegruppe: `WaitGroup` pakkar ventebit, vaktarantall og eigarteljar i eitt 64-bitars atomar ord, `guard` og vaktardestruksjon kvar utfører eitt atomar oppdatering; `InlineWaitGroup` kan direkte innbyggas i strukturar.
- Rutingsprimitiver: `Select` nyttar eit bitmønster for å registrere ankomsthendelser for inntil 64 kanalar, ved overskjot hengjast overfloword på etter behov, støttar blokkerande og asynkron venting; når aktive plassar er av like type, fullføres heile rundeskanninga innanfor éin enstatisk funksjon. `TypedSelect` festar mottakar-typen i signaturen, ved kjøring brukar same rundeløys-ruting som `Select`, typeparametren avviser berre mottakarar av annan type ved kompilering; `Multiplex` tømjer kanalar av same type etter vekt per kanal.
- Same-tråd kanalar: `*_local_async` returnerer `!Send`-endepunkt, kompiaren sikrar at begge endar held seg i same tråd, kjernen stengjer derfor alle kryss-kjerne vekkingbarrierar.
- Vel oppvakningsprotokoll etter plattform og kapasitet: Når trådoverskridande endepunkt blir konstruerte, blir protokollen fastsett ut frå `barrier::light_barrier_free()` og kapasiteten. Linux registrerer den akselererte `membarrier`, medan stor kapasitet og endepunkt utan grense på Windows nyttar den asymmetriske protokollen «varmveg med null maskinvaregjerder + éin prosessomfattande oppdatering ved stasjonærside». For liten kapasitet (`cap <= ASYNC_SC_MAX_BOUND`, 256) og andre plattformer blir det halden symmetrisk SC; sjå `shared::async_sc_bounded`.
- Valfri runtime-integrasjon: Med `rt` aktivert, same-kjerne vekking set 0-atomar LIFO i kø, tidsutløp gjenbrukar 4KB-timerhjul, og med 1Hz-hooki gjenvinne friske blokkar i segmenterte køar.

## Egenskapssporr

- Standardbygg (tomme funksjonar): Kanalar, blokkerande og asynkrone endepunkt, ruteseleksjon, ventegrupper, éinbrukkanalar og lukkingssending
- `rt` (ikkje standard): Innfører [hio_exec](https://docs.rs/hio_exec); legg til `send_timeout` og `recv_timeout` for asynkrone endepunkt, i tillegg til `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` og UI-oppvakningsportar
- `spin-stats` (ikkje standard): Trådlokale teljarar for selektorar (`spin_stat::Stats`, `take` og `record_*`) og videresendar `hio_queue/spin-stats`; ruteselektoren tel slotdeteksjonar per tråd. Når funksjonen er slått av som standard, er kostnaden for teljing null.

`rt`-modulet er sjølv `pub(crate)` og er ikkje eksponert utad; når aktivert, blir berre `TrimSpare` eksportert via roten i crate, medan UI-vakkarporten blir eksportert via `ui_wake`-modulet og `ChanUiGate`.

Asynkrone endepunkt avheng ikkje av `rt`: `send` og `recv` genererar boxing-fri futurar, `send_with_timer` og `recv_with_timer` akseptar vilkårlege timer-futurar.

## Filoppbygging

- `src/lib.rs`: modulsdeclarasjonar, gjeneksportering av endepunkt- og feiltypar, samt `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` som samla trait.
- `src/error.rs`: kanaloperasjon- og tidsutløpsfeiltypar.
- `src/block_tx.rs`: blokkerande sender `Tx`, `MTx` og `WeakTx`.
- `src/block_rx.rs`: blokkerande mottakar `Rx`, `MRx`, `WeakRx` og iterator-utsyn.
- `src/async_tx.rs`: asynkron sender `AsyncTx`, `MAsyncTx` og boxing-fri sending futur `SendFut`.
- `src/async_rx.rs`: asynkron mottakar `AsyncRx`, `MAsyncRx` og boxing-fri mottaksfutur `RecvFut`.
- `src/local.rs`: same-tråd endepunkt `LocalTx`, `LocalRx` og `!Send` futurar `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: ein-producer ein-forbrukar konstruktør, samt `Ring`, `One`, `Seg` smakealiasar.
- `src/mpsc.rs`: Konstruktørar for fleire produsentar og éin forbrukar, i tillegg til alias for typane `Ring`, `One`, `Seg`, `SegFifo` og `Null`.
- `src/mpmc.rs`: Konstruktørar for fleire produsentar og fleire forbrukarar, i tillegg til alias for typane `Ring`, `One`, `Seg`, `SegFifo` og `Null`.
- `src/flavor.rs`: statiske smakedefinisjonar `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: `ChanShared` kjernen, med 128-byte cache-linje isolasjon av kø og kalde referansetaljar.
- `src/wait/`: venteregisteret `WaitReg`, blokkerende noder `BlockNode`, asynkrone noder som kan festast i framtida `WaitNode` og inline `SingleWait`.
- `src/wait_multi.rs`: mange-ventande register `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` og `SelectRx`, med asynkrone inngangar og slot-implementasjonar.
- `src/typed.rs`: `Select` sin type-hylle for like type: `TypedSelect` og `TypedToken`, som festar mottakar-typen ved kompilering med typeparametrar.
- `src/sel_state.rs`: låselaus ankomstbitmønster og ventetilde delte mellom `Select` og `Multiplex`.
- `src/mux.rs`: vekta bulk-tømje `Multiplex`, `Mux` og `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: engangskanalar `OneshotTx`, `OneshotRx` og kjernepool `OneshotPool`.
- `src/null.rs`: null-buffert lukke-broadcast-kø `NullQueue` og `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` og `WaitGuard`.
- `src/stream.rs`: tidsmessige race-hjelpar og gjenbrukbar `AsyncStream`, `AsyncSink` polling-tilstand.
- `src/rt.rs`: privat modul under `rt`-trekket, som gir `TrimSpare` og hook for innsamling av ledige blokkar; berre `TrimSpare` er eksportert via roten i crate.
- `src/ui_wake.rs`: `ChanUiGate`, ein einvegsgjennomgang for UI-vekking under `rt`-funksjonaliteten, gjenbrukar `SleepGate` frå [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: Modul for trådlokale teljarar for selektorar under `spin-stats`-funksjonen (`Stats`, `take` og `record_*`).
- `examples/basic.rs`: fullstendig demonstrasjon av blokkerande val og blokkerande-til-asynkron overgang.
- `examples/typed_select.rs`: blokkerande val-demonstrasjon med samtyppige kanalar i `TypedSelect`.
- `examples/mem_audit.rs`: reknar inn frisk kanals permanent huk, rapporterer allokeringstilhendingar i tre kategoriar: konstruksjon, enkel sending og etter tømje.

## Bruk og grensesnitt

Følgjande fullstendige døme tilsvarer `examples/basic.rs`:

```rust
//! Demonstrerer blanda blokkerande og asynkron hio_chan, Select-val og rt-tidsutløp.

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
  // 1. Blokkerande MPSC og kryss-OS-tråd fleirkanals Select.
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

  // 2. Blokkerande produsent -> asynkron hio_exec mottaksslutt, med 4KB timerhjul-tidsutløp.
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

Demonstrasjonen skriv ut to linjer: `blocking select received: ["alpha", "beta"]` (rekkjefølgja avheng av kva produserande tråd som kjem først) og `hybrid async value: 42`. Den andre delen krev at `rt`-egenskapen er aktivert.

### Konstruktørar

`hio_chan::spsc`, `mpsc`, `mpmc` eksporterer kvar for seg følgjande funksjonar:

- `bounded_block(cap)`: bunden ring, blokkerande sender og blokkerande mottakar.
- `bounded_async(cap)`: bunden ring, asynkron sender og asynkron mottakar.
- `bounded_block_async(cap)`: bunden ring, blokkerande sender og asynkron mottakar.
- `bounded_async_block(cap)`: bunden ring, asynkron sender og blokkerande mottakar.
- `one_block()`, `one_async()`: overleveringskø med kapasitet 1.
- `unbounded_block()`, `unbounded_async()`: ubunden segmentert kø.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: globalt FIFO-variant for ubunden segmentert kø (`SegFifo`), sikrar mottaksrekkjefølgje over alle producerar og etter handtak-flytting mellom trådar, med pris av at mange producerar deler éin ticket-linje. Både `mpmc` og `mpsc` tilbyr dette.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: same-tråd kanalar for `spsc` og `mpsc`, returnerer `LocalTx` og `LocalRx`.
- `mpsc` og `mpmc` har i tillegg `null_block()`, `null_async()`: lukke-broadcast-kanal, returnerer `CloseHandle` og mottaksslutt.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` og `new::<F, S, R>()`: bygger endpointar frå eiga `Flavor`; `build_sc` tvingar vakkarprotokollen på begge sidene.

Konstruktørane returnerer kalla for endpoint-par: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` og `AsyncBlockPair<F>`; i tillegg har `spsc` og `mpsc` same-tråd `LocalPair<F>`.

I `mpsc::unbounded_block()`, `mpsc::unbounded_async()` og `mpsc::unbounded_local_async()` er `Seg` ein ubunden kø delagd per produserande tråd: sending i same produserande tråd er strengt FIFO, medan det ikkje finst rekkjefølgjesikring mellom ulike producerar. Delinga er basert på tråd og ikkje senderhandtak, så når ein `MTx` eller `MAsyncTx` handtak vert flytta til ein annan tråd, kan meldingar frå det handtaket før flyttinga bli mottake seinare enn meldingar frå den nye tråden. Treng ein å halde enkel-handtak rekkjefølgje etter kryss-tråd-flytting, bør handtaket fastliggjast i éin tråd for sending, eller ein synkroniserer sendinga sjølv.

Treng ein global rekkjefølgje, bruk i staden `mpsc::unbounded_block_fifo()` eller `mpsc::unbounded_async_fifo()` (`SegFifo`): dette bevart éin ticket-kjede, mottakarsida ser meldingar frå alle producerar i senderekkjefølgje, og handtak-flytting mellom trådar forstyrrar ikkje rekkjefølgja; prisen er at mange producerar må kjempje om same ticket-cache-linje for kvar melding, og gjennomslaget minkar med talet på producerar. Når gjennomslag er prioritert og berre enkeltråd-rekkjefølgje trengst, bruk standard `Seg`.

`Seg` i `mpmc::unbounded_block()` og `mpmc::unbounded_async()` er òg delagd per produserande tråd: 16 uavhengige `MpmcSeg`-banar behandlar kvar sine mange producerar og forbrukarar, og forbrukarar skannar i rotasjon mellom banane. FIFO innanfor same produserande tråd, ingen rekkjefølgje mellom ulike producerar; handtak-flytting mellom trådar har same effekt som i `mpsc`. Treng ein enkel-handtak kryss-tråd rekkjefølgje eller global ticket-rekkjefølgje, bruk i staden `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), som går tilbake til éin `tail`/`head`-kjeade, med pris av at alle trådar kjempar om same ticket-linje.

Dei to standard `Seg`-banane (16 banar) monterast etter behov, kvar med berre 1/2 reserveblokkar; ein tom kanal har permanent huk på om lag 1,2 KB (MPSC) og 0,9 KB (MPMC), medan éinbaned `SegFifo` er om lag 2,0 KB og 1,4 KB (`u64`-last). Ubrukte banar allokerer ikkje meldingsblokkar; kvar produserande ban monterer hylle og allokerar den første blokken berre ved første sending (med `u64` er hylle 512 byte, blokk 2072/1024 byte). Forbrukarar skannar etter `used`-bitmønster, ein enkelt produserande i ein høgnummerban er berre provokert éin gong. Med mange kanalar og fleire sendertrådar, foretrekkje `Ring` eller `SegFifo`.

### Blokkerande endepunkt

`Tx`, `MTx` gir `try_send`, `send`, `send_timeout`, `send_batch` og `send_batch_vec`; `Rx`, `MRx` gir `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

Begge endar har `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` for tilstandskvering, og `into_async` overfører til asynkron endepunkt. `downgrade` på `MTx` og `MRx` gir `WeakTx` og `WeakRx`, svake handtak forlengar ikkje kanalliv.

### Asynkrone endepunkt

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` gir `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` og `send_with_timer`, `recv_with_timer`. Når `rt` er aktivert, finst det i tillegg `send_timeout`, `recv_timeout`, `bind_ui_wake` og `register_reclaim`. `downgrade` på `MAsyncTx` og `MAsyncRx` gir `WeakAsyncTx` og `WeakAsyncRx`; svake handtak forlengjer ikkje levetida til kanalen.

`AsyncTx` og `AsyncRx` nyttar eit register med éin ventaeplass; `send`, `recv` og tidsvariane deira tek eksklusivt lånet `&mut self`, så same endepunkt kan berre ha éin ståande future. `MAsyncTx` og `MAsyncRx` nyttar eit register med fleire ventarar, men held fram med `&self`, slik at fleire kan vente samstundes.

`AsyncStream` og `AsyncSink` tek ved konstruksjon høvesvis eksklusivt lånet frå `AsyncRx` og `AsyncTx` (`new(&mut rx)`, `new(&mut tx)`), og lagrar future-tilstanden mellom rundar slik at select-slynga kan undersøkje sending og mottaking fleire gonger.

### Same-tråd kanalar

Når begge endar blir brukte i same tråd, er vekkingprotokollens barrierar berre kostnad. Konstruktørar som `spsc::bounded_local_async` og `mpsc::bounded_local_async` returnerer `LocalTx` og `LocalRx`, der `PhantomData<Rc<()>>` gjer at endepunkt og futurar frå `send` og `recv` alle er `!Send`, kompiaren avviser kryss-tråd flytting, og kjernen hoppar over `sc_fence`, `light_barrier` og parkeringbarrierar.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// I same tråd kan ein direkte sende/motta utan blokking; ved vekelslutt heng ikkje.
tx.try_send(1).expect("fri plass");
assert_eq!(rx.try_recv().expect("inn i kø"), 1);

// Når ringa er full, registrerer send-futur vekking og ventar på motpart i same tråd for å hente.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` tilbyr `try_send`, `send`, `try_send_batch` og tilstandskvering, `LocalRx` tilbyr `try_recv`, `recv`, `try_recv_batch` og tilstandskvering. `mpsc` sin `LocalTx` kan klonast i same tråd, medan `spsc` sin ikkje kan klonast.

Same-tråd endepunkt tilbyr ikkje blokkerande send/mottak, `into_blocking`, svake handtak, `Select`-registrering og `register_reclaim`: desse grensesnitta ville overlevere kjernen til andre trådar eller innføre kryss-tråd grenser, i strid med barrierfri forutsetning.

### Vekkingprotokoll

Endepunkt mellom trådar har to ruter med lukka Dekker-kantar. Ved konstruksjon vel ein éin av dei ut frå plattform og kapasitet (`shared::async_sc` / `shared::async_sc_bounded`; blokkerande og asynkrone endepunkt følgjer same regel, berre ved blanda konstruksjon er det blokkerande endepunktet fastlåst til den asymmetriske ruta):

- Asymmetrisk: På varm stige gjer produzentane berre `light_barrier`, på Linux med registrert `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (eller Windows) er dette `compiler_fence`, dvs null maskinvarebarrierar per melding; parkeringsida betaler éin prosessnivå `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Symmetrisk SC: Begge endar utfører kvar éin `fence(SeqCst)` mellom publisering og deteksjon, om lag 7,5 ns per melding, men parkering krev ikkje prosessnivå oppdatering.

Den asymmetriske løysing sparar to gjerdar per melding, og prisen betalar ein berre ved san parkering. Med låg parkeringsrate er den raskare (gjennomstrømingsscenarier −25 %–−44 %), men ved tett parkering er han i staden 1,5–1,6 gonger seinare (ping-pong-mønster med kapasitet 1). Dermed er standardverdien for avgrensa ende: `cap <= ASYNC_SC_MAX_BOUND` (256) brukar SC, medan `cap > 256` og uavgrensa ende brukar plattforms standard asymmetrisk protokoll; `Multiplex` vel side for kvar stream basert på eiga kapasitet. `chan/rt_*_park`-scenaria har `_asym`-samanlikningslinjer, `chan/rt_*_b100`-scenaria har `_sc`-samanlikningslinjer, og `./tool/benchGuard.js` brukar medianverdiene deira for å verne begge endar av denne regelen.

### Val

`Select::new(mode)` opprettar ein veljar, og `add` returnerer `Result<usize, SelectError>`. Ved lukkeleg resultat følgjer sloppnummeret med. `remove` slettar registreringa, medan `active_cnt` tel dei registrerte kanalane. Same mottakande endepunkt kan ha høgst éin slopplass i veljaren, og mottakande endepunkt med éin ventar (SPSC/MPSC) kan berre vere knytte til éin veljar om gongen. Brudd på nokon av desse avgrensingane gjev `SelectError::AlreadySelected`, medan den opphavlege koplinga blir stående. Mottakande endepunkt med fleire ventarar (MPMC) kan delast mellom fleire veljarar. Veljaren kan registrere høgst `sel_state::SLOT_CAP` slopplassar; ved overskriding returnerer `add` `SelectError::Full`. Ei avvist `add` endrar ikkje klarheitsbitkartet, og kostnaden ved registrering er uavhengig av talet på allereie registrerte kanalar.

Blokkerande venting bruker `try_select`, `select`, `select_timeout`; asynkron venting bruker `select_async`, `select_with_timer`, `select_timeout_async` gjenbrukar timerhjulet under `rt`. `SelectMode` si `Rr`, `Rand`, `Bias` bestemmer skannerrekkjefølgje når fleire kanalar er klare til same tid.

`SelectToken::slot_idx` les ut slotnummeret, `recv` hentar melding frå tilsvarande mottaksslutt; viss token destruerast utan konsumering, vert det reserverte slottet friløyst.

`state` returnerer `sel_state::SelState`, som veljaren deler med kanalane. Andre trådar kan bruke han til å undersøkje ventetilstanden (`is_waiting_sc`), sidan veljaren i seg sjølv ikkje går på tvers av trådar.

Når fleire mottakarar har same type, kan ein bruke `TypedSelect`: Han fester mottakartypen i signaturane, men køyrer ved køyring som ein `Select` med `SelectMode::Rr`; slot, bitkart, skanning av same type og oppvakningsprotokoll er heilt identiske. Typeparameteren hindrer berre mottakarar av ulik type under kompilering. Grensesnittet er det same som for `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; med `rt` er det òg `select_timeout_async`. `TypedToken::slot_idx` gjev slotet, og `recv(&R)` hentar meldinga.

Følgjande demonstrasjon tilsvarer `examples/typed_select.rs`:

```rust
//! Døme på bruk av den typefaste `TypedSelect` på kanalar av same type.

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

`Multiplex::new()` oppretter isomorf fløt-reusar, `bounded_tx` og `bounded_tx_with_weight` kople sender og returnerer `MTx`. Blokkerande tømje bruker `try_recv`, `recv`, `recv_timeout`, asynkron tømje bruker `recv_async`, `recv_with_timer`, `recv_timeout_async` gjenbrukar timerhjulet under `rt`. Kvar kanal tømmer maks vekt meldingar per runde, `DEFAULT_WEIGHT` er 128.

### Engangskanalar

`oneshot::channel()` returnerer `(OneshotTx, OneshotRx)`. Sendaren `send(self, val)` kan berre kallast éin gong. Mottakaren blokkerer for lesing med `try_recv`, `recv` og `recv_timeout`, eller kan brukast direkte som ein `Future` eller kalle `recv_with_timer` for asynkron venting. Når `rt` er aktivert, blir `recv_timeout_async` og `bind_ui_wake` òg tilgjengelege.

`OneshotPool::new(cap)` buffrar inntil `cap` kjernar, `channel()` hentar og gjenlever etter fullføring, etterfølgjande forespurningar gjenbrukar buffra kjernar i forkvist.

### Lukke-broadcast

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` returnerer `CloseHandle` og mottaksslutt.

`CloseHandle` kan klonast. `tx_cnt` returnerer talet på attverande handtak, medan `close` eksplisitt forbrukar det gjeldande handtaket. `is_closed` på handtaket til sendaren opplyser om alle mottakande endepunkt har avslutta. Når det siste handtaket blir frigjeve, returnerer `recv` på mottakarsida ein lukkefeil.

### Ventegrupper

`WaitGroup::new`, `with_data` og `with_threshold` opprettar ventegrupper; `guard` avlar ut ein `WaitGuard`, som reduserer teljaren når han blir destruert; `set_threshold` justerer oppvakningsterselen dynamisk; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` og `wait_async` spyr og ventar. Når `rt` er aktivert, er det òg `bind_ui_wake`.

`InlineWaitGroup` gjev terskel som konstant generisk, tilbyr `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`, og kan innbyggas direkte i strukturar.

### Hukmåling

`examples/mem_audit.rs` monterer ein teljar-alloker, og skriv ut tre nøyaktige stakshuk-allokeringshendingar for kvar kanaltype: etter konstruksjon, etter éin melding sendt, og reserveblokkar som framleis heldst etter tømje.

```sh
cargo run -p hio_chan --example mem_audit
```

Inline-delen skrivast ut separat med `size_of`. Bundne ringar og meldingsblokkar er hovudsakleg stakshuk, handtak og delte baner-arrays er hovudsakleg inline.

### Samla operasjonar og feil

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` gjer at generisk kod kan handtere like endepunkt samla.

Feil er delt etter operasjon: `TrySendErr` har `Full` og `Closed`, `SendErr` indikerer at alle mottakarar er lukka, `SendTimeoutErr` har `Timeout` og `Closed`, `TryRecvErr` har `Empty` og `Closed`, `RecvErr` indikerer at alle senderar er lukka, `RecvTimeoutErr` har `Timeout` og `Closed`. Alle feil ved mislykka sending kan hente melding med `into_inner`.

## Detaljar om ytingsvurdering

${ ./bench/detail.md }
