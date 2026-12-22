# hio_chan

hio sin kanal-bibliotek: den samme låsfrie kø-kjernen tilbyr både blokkerende og asynkrone endepunkter.

Statisk variant fastsettes ved kanalleng; endepunkter kan skifte retning uten kopiering. Venteroder for suspensjon og vekking forankres i en fremtid eller i kallerens stakkramme; vanlig send/mottak allokerer ikke høymemori.

## Ytelsesvurdering

${ ./bench.md }

## Kjerneegenskaper

- Stakkforankrete ventenoder: `SingleWait` er innebygd i kanalkjernen, `WaitNode` fungerer direkte som felt i `RecvFut` og `SendFut`; asynkron suspensjon og blokkerende suspensjon deler samme statisk maskin, og ventestien inneholder ingen boxing.
- Statisk variant: `spsc`, `mpsc`, `mpmc` velger køimplementering, produksjons- og forbruksaritet samt venteregister ved kompileringsfase; `Single` og `Multi` markerer om handler kan klones og deles tværtråds.
- Blokkerende og asynkrone endepunkter er interoperable: fire konstruksjonskombinasjoner dekker blokkerende send/mottak, asynkron send/mottak og blandet send/mottak; `into_async` og `into_blocking` overfører kjernens eierskap direkte uten å kopiere data.
- En-gang-kanaler med enkelt atomar lese-skriv: `oneshot` bruker senderens og mottakerens egne utgangsflagg for å fastslå kjernens eierskap; en fullført runde inneholder ingen atomare operasjoner hos mottakeren; `OneshotPool` gjenbruker kjerner for å unngå gjentatt allokering.
- Lukke-broadcast: `NullQueue` bærer ikke meldinger, den broadcastet kun at alle sendere er lukket; `CloseHandle` kan klones, og når den siste handler frigittes eller eksplisitt `close` utføres, vekkes mottakeren.
- Kompakt ventegruppe: `WaitGroup` pakker venterbit, vagt-antall og eierteller inn i et enkelt 64-biters atomar ord; `guard` og vagtdestruksjon utfører hver én atomar oppdatering; `InlineWaitGroup` kan bygges inn direkte.
- Rutingsprimitivet: `Select` registrerer ankomsthendelser for opptil 64 kanaler i et bitkart og kobler ved behov på overflow-ord når dette overskrides; det støtter blokkerende og asynkron venting. Når aktive slotter er av samme type, utføres hele skannerunden i en monomorf funksjon. `TypedSelect` fester mottakertypen i signaturen, bruker samme round-robin-utvelgelse som `Select` under kjøring og bruker bare typeparametere til å avvise mottakere av ulik type ved kompilering; `Multiplex` tømmer homogene kanaler etter vekten for hver kanal.
- Samme-tråd-kanaler: `*_local_async` returnerer `!Send`-endepunkter; kompilleren garanterer at begge ender forblir i samme tråd, og kjernen skruer da av alle tværkjernedemmerbarrierer for vekking.
- Velg oppvåkingsprotokoll etter plattform og kapasitet: Når trådoverskridende endepunkter konstrueres, bestemmes protokollen ut fra `barrier::light_barrier_free()` og kapasiteten. Linux registrerer den akselererte `membarrier`, mens Windows bruker en asymmetrisk protokoll med «varmsti-null-maskinvaregjerde + én prosessnivåoppdatering ved opphold» for endepunkter med stor kapasitet og ubegrenset kapasitet. For små kapasiteter (`cap <= ASYNC_SC_MAX_BOUND`, 256) og andre plattformer beholdes symmetrisk SC; se `shared::async_sc_bounded`.
- Valgfri runtime-integrering: med `rt` aktivert parkes vekking på samme kjerne i LIFO-kø med 0 atomare operasjoner, tidstøming gjenbruker 4 KB timer-hjul, og en 1 Hz-krok gjenopptar tomme blokker i segmenterte køer.

## Funksjonsport

- Standardbygg (ingen funksjoner): Kanaler, blokkerende og asynkrone endepunkter, veivalg, ventegrupper, engangskanaler og lukkebroadcast
- `rt` (ikke standard): Innfører [hio_exec](https://docs.rs/hio_exec); legger til `send_timeout` og `recv_timeout` for asynkrone endepunkter, samt `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` og UI-oppvåkingsdøren
- `spin-stats` (ikke standard): Trådlokale tellere for velgeren (`spin_stat::Stats`, `take` og `record_*`) videresender også `hio_queue/spin-stats`; velgeren registrerer antallet slot-undersøkelser per tråd. Når funksjonen er deaktivert som standard, er regneoverheaden null

`rt`-modulen er per seg `pub(crate)` og eksponeres ikke eksternt; når aktivert eksporteres kun `TrimSpare` via rot i crate, mens UI-våkporten eksporteres via `ui_wake`-modulen og `ChanUiGate`.

Asynkrone endepunkter avhenger ikke av `rt`: `send` og `recv` genererer null-boxing futurer; `send_with_timer` og `recv_with_timer` aksepterer vilkårlige tidfuturer.

## Filledeling

- `src/lib.rs`: moduleksteringer, gjeneksportering av endepunkt- og feiltyper, samt `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` unifiserte trait.
- `src/error.rs`: feiltyper for kanaler og tidstøming.
- `src/block_tx.rs`: blokkerende sendere `Tx`, `MTx` og `WeakTx`.
- `src/block_rx.rs`: blokkerende mottakere `Rx`, `MRx`, `WeakRx` og iteratortilstander.
- `src/async_tx.rs`: asynkrone sendere `AsyncTx`, `MAsyncTx` og null-boxing sendefutur `SendFut`.
- `src/async_rx.rs`: asynkrone mottakere `AsyncRx`, `MAsyncRx` og null-boxing mottaksfutur `RecvFut`.
- `src/local.rs`: samme-tråd-endepunkter `LocalTx`, `LocalRx` og `!Send` futurer `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: enkel-produkter-enkelt-forbruker-konstruktør, samt `Ring`, `One`, `Seg` variantaliaser.
- `src/mpsc.rs`: Konstruktører for flere produsenter og én forbruker, samt aliaser for typene `Ring`, `One`, `Seg`, `SegFifo` og `Null`.
- `src/mpmc.rs`: Konstruktører for flere produsenter og flere forbrukere, samt aliaser for typene `Ring`, `One`, `Seg`, `SegFifo` og `Null`.
- `src/flavor.rs`: statisk variantdefinisjoner for `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: `ChanShared` kjernen, med 128 bytes cache-line isolasjon av kø og kalde referansetellere.
- `src/wait/`: ventingsregister `WaitReg`, blokkerende noder `BlockNode`, asynkrone noder som kan forankres i fremtiden `WaitNode` og inlinjet `SingleWait`.
- `src/wait_multi.rs`: flere-ventere-registert `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` og `SelectRx`, inkludert asynkron inngang og slot-implementering.
- `src/typed.rs`: `TypedSelect` og `TypedToken`, typeskall for `Select` der alle mottakere har samme type, med typeparametere som fester mottakertypen ved kompilering.
- `src/sel_state.rs`: delte låsfrie ankomstbitmapp og ventetilstand for `Select` og `Multiplex`.
- `src/mux.rs`: vektbasert bulk-tømme `Multiplex`, `Mux` og `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: en-gang-kanaler `OneshotTx`, `OneshotRx` og kjernepool `OneshotPool`.
- `src/null.rs`: null-buffet lukke-broadcast-kø `NullQueue` og `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` og `WaitGuard`.
- `src/stream.rs`: tidssprint-hjelpemiddel og gjenbrukbare `AsyncStream`, `AsyncSink` polling-tilstander.
- `src/rt.rs`: privat modul under `rt`-egenskapen; tilbyr `TrimSpare` og hake for gjenvinning av ubrukte blokker, eksporterer kun `TrimSpare` via rot i crate.
- `src/ui_wake.rs`: `ChanUiGate`, en ensidig UI-vekkelsesport under `rt`-egenskapen, gjenbruker `SleepGate` fra [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: Trådlokal tellermodul for velgeren under funksjonen `spin-stats` (`Stats`, `take` og `record_*`).
- `examples/basic.rs`: full demonstrasjon av blokkerende rutingsvalg og blokkerende-til-asynkron konvertering.
- `examples/typed_select.rs`: blokkerende rutingsvalgdemostrasjon for monotype kanaler med `TypedSelect`.
- `examples/mem_audit.rs`: teller idle-kanalers vedvarende minne og rapporterer allokeringshendelser i tre deler: etter konstruksjon, etter enkelt sending og etter tømme.

## Bruk og grensesnitt

Følgende fullstendige eksempel tilsvarer `examples/basic.rs`:

```rust
//! Demonstrerer hio_chan med blokkerende og asynkrone blandinger, Select rutingsvalg og rt tidstøming.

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
  // 1. Blokkerende MPSC og tværtråds flerkanal-Select over operativsystemtråder.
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

  // 2. Blokkerende produsent -> asynkron hio_exec mottaker, med 4KB timer-hjul tidstøming.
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

Demonstrasjon viser to linjer: `blocking select received: ["alpha", "beta"]` (rekkefølgen avhenger av de to produsenttrådenes tid) og `hybrid async value: 42`. Den andre delen krever `rt`-funksjonen.

### Konstruktører

`hio_chan::spsc`, `mpsc`, `mpmc` eksporterer hver følgende funksjoner:

- `bounded_block(cap)`: avgrenset ring, blokkerende sender og blokkerende mottaker.
- `bounded_async(cap)`: avgrenset ring, asynkron sender og asynkron mottaker.
- `bounded_block_async(cap)`: avgrenset ring, blokkerende sender og asynkron mottaker.
- `bounded_async_block(cap)`: avgrenset ring, asynkron sender og blokkerende mottaker.
- `one_block()`, `one_async()`: håndoverleveringskø med kapasitet 1.
- `unbounded_block()`, `unbounded_async()`: uavgrenset segmentert kø.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: globalt først-til-firste (FIFO)-variant for uavgrensde segmenterte køer (`SegFifo`); garanterer mottaksrekkefølge tværfor alle produsenter og også etter handler-movering tværtråds, med pris av delt billettpost for flere produsenter. Tilgjengelig for både `mpmc` og `mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: samme-tråd-kanaler for `spsc` og `mpsc`, returnerer `LocalTx` og `LocalRx`.
- `mpsc` og `mpmc` har i tillegg `null_block()`, `null_async()`: lukke-broadcast-kanaler som returnerer `CloseHandle` og mottaker.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` og `new::<F, S, R>()`: konstruerer endepunkter fra tilpasset `Flavor`; `build_sc` gjør vekkeprotokollen obligatorisk for begge ender.

Konstruktørene returnerer aliaser for endepunkt-par: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` og `AsyncBlockPair<F>`; `spsc` og `mpsc` har i tillegg trådbundne `LocalPair<F>`.

`Seg` for `mpsc::unbounded_block()`, `mpsc::unbounded_async()` og `mpsc::unbounded_local_async()` er en uavgrenset kø delt per produsenttråd: sending innenfor samme produsenttråd er strengt FIFO, mens det ikke er rekkefølgegjerde mellom ulike produsenter. Fordelingen baseres på tråd ikke sendingshandler, så når en `MTx` eller `MAsyncTx` handler flyttes til en annen tråd, kan tidligere meldinger fra handleren ha lavere mottaksrekkefølge enn meldinger sendt fra den nye tråden. For å opprettholde enkelt-hander-rekkefølge etter tværtråds flytting, la handleren sende fast fra én tråd eller synkroniser sending selv.

For global rekkefølge, bruk `mpsc::unbounded_block_fifo()` eller `mpsc::unbounded_async_fifo()` (`SegFifo`): den opprettholder en enkelt billettkjede, mottakeren ser meldinger fra alle produsenter i sendingsrekkefølge, og handler-movering tværtråds forstyrrer ikke rekkefølgen; prisen er at alle produsenter konkurrerer om samme billett-cachebane for hver melding, og gjennomstrømningen synker med antall produsenter. Bruk standard `Seg` når gjennomstrømning er prioritert og rekkefølge kun kreves innenfor én tråd.

`Seg` for `mpmc::unbounded_block()`, `mpmc::unbounded_async()` er også delt per produsenttråd: 16 uavhengige `MpmcSeg` baner håndterer hver flere produsenter og forbrukere, forbrukere roterer og scanner mellom baner. FIFO innenfor samme produsenttråd, ingen rekkefølge mellom ulike produsenter; effekten av handler-movering tværtråds er samme som for `mpsc`. For enkelt-hander tværtråds rekkefølge eller global billettsekvens, bruk `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), som går tilbake til enkelt `tail`/`head`-kjede; prisen er at alle tråder konkurrerer om samme billettlinje.

De to standard `Seg`-kanalenes 16 kjøreturer installeres etter behov; hver bufferer kun 1/2 reserveblokker. En tom kanal holder omtrent 1,2 KB (MPSC) og 0,9 KB (MPMC), mens en enkelt `SegFifo`-kjøretur holder omtrent 2,0 KB og 1,4 KB (med `u64`-last). Ubrukte kjøreturer allokerer ikke meldingsblokker. Hver producer-kjøretur installerer skjellet og allokerer den første blokken først ved den første sendingen (for `u64`: skjell 512 byte, blokk 2072/1024 byte). Forbrukere skanner med `used`-bitmønstret, og selv om en enkelt producer havner i en høgnummerert kjøretur, sjekkes det kun én. Ved mange kanaler og få sendertråder foretrekkes `Ring` eller `SegFifo`.

### Blokkerende endepunkter

`Tx` og `MTx` tilbyr `try_send`, `send`, `send_timeout`, `send_batch` og `send_batch_vec`; `Rx` og `MRx` tilbyr `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` og `iter`.

Begge ender har `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` tilstandsspørsmål; `into_async` konverterer til asynkront endepunkt. `downgrade` på `MTx`, `MRx` gir `WeakTx`, `WeakRx`; svake handlere forlenger ikke kanalens levetid.

### Asynkrone endepunkter

`AsyncTx`, `MAsyncTx`, `AsyncRx` og `MAsyncRx` tilbyr `try_send`, `send`, `try_recv`, `recv`, `try_send_batch` og `try_recv_batch`, samt `send_with_timer` og `recv_with_timer`. Når `rt` er aktivert finnes i tillegg `send_timeout`, `recv_timeout`, `bind_ui_wake` og `register_reclaim`. `downgrade` på `MAsyncTx` og `MAsyncRx` gir `WeakAsyncTx` og `WeakAsyncRx`; svake håndtak forlenger ikke levetiden til kanalen.

`AsyncTx` og `AsyncRx` bruker en registerordning med én venteplass; `send`, `recv` og deres tidsstyrte varianter låner eksklusivt `&mut self`, slik at den samme endepunktet bare kan ha én fremtidig i ventestatus. `MAsyncTx` og `MAsyncRx` bruker en registerordning med flere ventere, men benytter fortsatt `&self`, og tillater samtidig venting.

`AsyncStream` og `AsyncSink` låner eksklusivt henholdsvis `AsyncRx` og `AsyncTx` ved konstruksjon (`new(&mut rx)` og `new(&mut tx)`), lagrer fremtidens tilstand mellom rundene slik at select-sløyfen kan pollle in- og utsendelse gjentatte ganger.

### Samme-tråd-kanaler

Når begge ender brukes i samme tråd, er demmerbarrierer i vekkingprotokollen kun en kostnad. Konstruktører som `spsc::bounded_local_async`, `mpsc::bounded_local_async` returnerer `LocalTx`, `LocalRx`, der `PhantomData<Rc<()>>` gjør endepunktene og futurer generert av `send`, `recv` til `!Send`; kompilleren nekter tværtråds flytting, og kjernen hopper over `sc_fence`, `light_barrier` og park-kant demmerbarrierer.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Samme tråd: direkte ikke-blokkerende send/mottak, skiftevis utført suspenderer aldri.
tx.try_send(1).expect("har plass");
assert_eq!(rx.try_recv().expect("er i kø"), 1);

// Når ringen er full, registrer send-futur vekking, venter på samme tråds motpart å motta.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` tilbyr `try_send`, `send`, `try_send_batch` og tilstandsspørsmål; `LocalRx` tilbyr `try_recv`, `recv`, `try_recv_batch` og tilstandsspørsmål. `LocalTx` for `mpsc` kan klones innenfor samme tråd; `spsc` sin kan ikke.

Samme-tråd-endepunkter tilbyr ikke blokkerende send/mottak, `into_blocking`, svake handlere, `Select`-registrering eller `register_reclaim`: disse grensesnittene overfører kjernen til andre tråder eller introducerer tværtråds grenser, i konflikt med demmerbarriefri forutsetning.

### Vekkingprotokoll

For endepunkter på tvers av tråder finnes det to ruter for lukkede Dekker-kanter. Ved konstruksjon velges én av to basert på plattform og kapasitet (`shared::async_sc` / `shared::async_sc_bounded`; blokkerende endepunkter og asynkrone endepunkter følger samme regel, og bare ved blandet konstruksjon festes det blokkerende endepunktet til den asymmetriske varianten):

- Asymmetrisk: varmpath bruker kun `light_barrier`; der Linux har registrert `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (eller Windows) er det en `compiler_fence`, dvs. null hardvarebarrierer per melding; park-siden bærer én prosessnivå `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Symmetrisk SC: begge ender utfører én `fence(SeqCst)` mellom publisering og deteksjon, omtrent 7,5 ns per melding, men park krever ikke prosessnivå opprydding.

Den asymmetriske løsningen sparer to barrierer per melding; kostnaden rammer kun ved faktisk parkering. Ved lav parkeringsrate er den raskere (gjenomstrømningsscenarier −25 %–44 %), men ved tett parkering taper den med en faktor på 1,5–1,6 (ping-pong-form med kapasitet 1). Standardverdien for bundede endepunkter er derfor: `cap <= ASYNC_SC_MAX_BOUND` (256) bruker SC, `cap > 256` og ubundede endepunkter bruker plattformens standard asymmetriske protokoll; `Multiplex` velger side for hver strøm basert på sin egen kapasitet. `chan/rt_*_park`-scenarier inneholder `_asym`-sammenligningsrader, `chan/rt_*_b100`-scenarier inneholder `_sc`-sammenligningsrader, og `./tool/benchGuard.js` bruker medianen av forholdstallene for å verne begge ender av denne regelen.

### Rutingsvalg

`Select::new(mode)` oppretter en velger; `add` returnerer `Result<usize, SelectError>`, og ved suksess medfølger spornummeret. `remove` sletter registreringen, mens `active_cnt` teller de registrerte kanalene. Samme mottakerendepunkt kan ha maksimalt ett spor i velgeren, og mottakerendepunkter med én venter (SPSC/MPSC) kan bare være knyttet til én velger samtidig. Brudd på noen av disse begrensningene returnerer `SelectError::AlreadySelected`, og den eksisterende tilknytningen beholdes. Mottakerendepunkter med flere ventere (MPMC) kan deles mellom flere velgere. Velgeren kan registrere høyst `sel_state::SLOT_CAP` spor; ved overskridelse returnerer `add` `SelectError::Full`. En avvist `add` endrer ikke ferdighetsbitkartet, og kostnaden for registrering er uavhengig av antallet allerede registrerte kanaler.

Blokkerende venting bruker `try_select`, `select`, `select_timeout`; asynkron venting bruker `select_async`, `select_with_timer`, `select_timeout_async` gjenbruker timer-hjul under `rt`. `SelectMode` sine `Rr`, `Rand`, `Bias` bestemmer scanrekkefølge når flere kanaler er klar samtidig.

`SelectToken::slot_idx` leser ut slottsindeks, `recv` henter melding fra tilsvarende mottaker; token som destrueres uoppbrukt frigir forbeholdt slott.

`state` returnerer `sel_state::SelState`, som velgeren deler med kanalene; andre tråder kan bruke den til å observere ventetilstanden (`is_waiting_sc`), siden velgeren i seg selv ikke deles mellom tråder.

Når flere mottakere er av samme type, kan `TypedSelect` brukes: Den fikserer mottakertypen i signaturer, men kjører i praksis en `Select` med `SelectMode::Rr`. Slot, bitkart, skanning innen samme type og oppvåkingsprotokoll er helt identiske; typeparameteren hindrer bare mottakere av ulike typer ved kompilering. Grensesnittet er det samme som for `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`. Med `rt` er det dessuten `select_timeout_async`. `TypedToken::slot_idx` oppgir slottet, og `recv(&R)` henter meldingen.

Følgende demonstrasjon tilsvarer `examples/typed_select.rs`:

```rust
//! Demonstrerer bruk av `TypedSelect` med fast type på kanaler av samme slag.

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

`Multiplex::new()` oppretter isomorfe fløt-gjenbruker, `bounded_tx` og `bounded_tx_with_weight` kobler til sendere og returnerer `MTx`. Blokkerende tømme bruker `try_recv`, `recv`, `recv_timeout`; asynkron tømme bruker `recv_async`, `recv_with_timer`, `recv_timeout_async` gjenbruker timer-hjul under `rt`. Hver kanal tømmer maks vektopp meldinger per runde; `DEFAULT_WEIGHT` er 128.

### En-gang-kanaler

`oneshot::channel()` returnerer `(OneshotTx, OneshotRx)`. Avsenderens `send(self, val)` kan bare kalles én gang. Mottakeren bruker `try_recv`, `recv` og `recv_timeout` til blokkerende lesing, eller kan behandles direkte som en `Future` eller vente asynkront med `recv_with_timer`. Når `rt` er aktivert, tilbys også `recv_timeout_async` og `bind_ui_wake`.

`OneshotPool::new(cap)` bufferer opptil `cap` kjerner. `channel()` henter en kjerne og leverer den tilbake ved fullføring; etterfølgende forespørsler gjenbruker prioritert bufferede kjerner.

### Lukke-broadcast

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` returnerer `CloseHandle` og mottaker.

`CloseHandle` kan klones; `tx_cnt` returnerer antallet gjenværende håndtak, og `close` forbruker eksplisitt det aktuelle håndtaket. `is_closed` for sendehåndtaket angir om alle mottakerendepunkter har avsluttet. Når det siste håndtaket frigis, returnerer `recv` på mottakerendepunktet en lukkingsfeil.

### Ventegrupper

`WaitGroup::new`, `with_data` og `with_threshold` oppretter ventegrupper; `guard` avleder `WaitGuard`, som reduserer telleren når den destrueres; `set_threshold` justerer oppvåkningsterselen dynamisk; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` og `wait_async` brukes til å undersøke status og vente. Når `rt` er aktivert, tilbys dessuten `bind_ui_wake`.

`InlineWaitGroup` spesifiserer terskel via konstantgenerisk, tilbyr `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; kan bygges inn i strukturer.

### Minnemåling

`examples/mem_audit.rs` installerer tellerallokator, skriver ut tre nøyaktige høyallokeringhendelser per kanaltype: etter konstruksjon, etter enkelt meldingsending, og reservede blokker beholdt etter tømme.

```sh
cargo run -p hio_chan --example mem_audit
```

Innebygd del skrives separat via `size_of`. Avgrensde ring og meldingsblokker er hovedsakelig hødelen; handlere og bane-arrays er hovedsakelig innebygd del.

### Unifiserte operasjoner og feil

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` lar generisk kode håndtere samme type endepunkter enhetlig.

Feil skiller seg per operasjon: `TrySendErr` har `Full`, `Closed`; `SendErr` indikerer alle mottakere lukket; `SendTimeoutErr` har `Timeout`, `Closed`; `TryRecvErr` har `Empty`, `Closed`; `RecvErr` indikerer alle sendere lukket; `RecvTimeoutErr` har `Timeout`, `Closed`. Feil ved mislyktes sending kan alle hente tilbake meldingen via `into_inner`.

## Detaljer om ytelsesvurdering

${ ./bench/detail.md }
