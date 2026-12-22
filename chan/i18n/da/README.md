# hio_chan

hios kanalbibliotek: Én og samme låsfrie kø-kern understøtter både blokærende og asynkrone endepunkter.

Kanalerne fastlægger statisk variant ved oprettelse; endepunkter kan skifte retning uden kopi. Ventenoder for suspendering og opvågning er fastgjort i en future eller kallerens stackramme; almindelig send/modtag-allokation allokere ingen heap-hukommelse.

## Ydeevnemåling

${ ./bench.md }

## Kerneegenskaber

- Stack-fastnævede ventenoder: `SingleWait` er indlejret i kanal-kernen, `WaitNode` er direkte felt i `RecvFut` og `SendFut`; asynkron og blokærende suspendering deler samme tilstandsmaskine; ventestien allokere ingen boksning.
- Statisk variant: `spsc`, `mpsc`, `mpmc` vælges ved kompilering for køimplementering, producenters og forbrugets kardinalitet samt venteregister; `Single` og `Multi` markerer om håndtaget kan kloneres og deles tværgående tråde.
- Blokærende og asynkrone endepunkter interopererer: fire konstruktionskombinationer dækker blokærende, asynkrone og blandede send/modtage; `into_async`, `into_blocking` overfører kerneejerskab direkte uden at kopiere data.
- Én atomar læs-skriv-opdatering engangs-kanal: `oneshot` bruger senderens og modtagerens respektive afslutningstegn til at bestemme kerneejerskab; en færdig runde indeholder ingen atomare operationer hos modtageren; `OneshotPool` genanvender kerner for at undgå gentagne allokeringer.
- Luk-broadcast: `NullQueue` bærer ikke beskeder, kun broadcast af at alle sendere er lukket; `CloseHandle` kan kloneres, det sidste håndtags frigivelse eller eksplicit `close` våger modtageren.
- Kompakt ventegruppe: `WaitGroup` pakker ventebit, vagttal og ejer-tal ind i ét 64-bit atomar ord; `guard` og vagt-dekonstruktion udfører hver én atomar opdatering; `InlineWaitGroup` kan indlejres direkte.
- Ruteringsprimitiv: `Select` registrerer ankomstbegivenheder for op til 64 kanaler via en bitmap og vedhænger overflow-ord efter behov ved overskridelse. Understøtter både blokerende og asynkron ventetid; når aktive slot er af samme type, gennemføres den fulde rundeskanering inden for en monomorf funktion. `TypedSelect` fastgør modtagertype i signaturen og følger ved kørselstid den samme rundrobin-ruteringsvej som `Select` – typeparametrene bruges kun til at afvise inkompatibele modtagere ved kompiltid; `Multiplex` tømrer isomorfe kanaler efter vægt pr. kanal.
- Samme-tråd-kanaler: `*_local_async` returnerer `!Send`-endepunkter; kompilleren sikrer at begge ender forbliver i samme tråd, kernen deaktiverer derved alle tværcore-opvågningssperre.
- Vælg wake-up-protokol efter platform og kapacitet: Ved konstruktion af tværdtråds-endpoints bestemmes protokolen ud fra `barrier::light_barrier_free()` og kapaciteten; Linux registrerer den accelererede `membarrier`, mens Windows for store kapaciteter og ubegrænsede endpoints anvender den asymmetriske protokol 「hot path zero hardware fence + én procesniveau-opdatering på opholdssiden」, små kapaciteter (`cap <= ASYNC_SC_MAX_BOUND`, 256) og øvrige platforme fastholder symmetrisk SC, se `shared::async_sc_bounded`.
- Valgfri køretidsintegration: Med `rt` aktiveret, same-core opvågning queue'er LIFO med 0 atomare operationer, timeout genanvender 4KB tidsrunding, og 1Hz-hook rekvirer inaktive blokke fra segmenterede køer.

## Feature-gating

- Standardkonstruktion (ingen funktioner): Kanaler, blokerende og asynkrona endpoints, rutevalg, ventegrupper, engangs-kanaler og lukke-broadcast
- `rt` (ikke standard): Indfører [hio_exec](https://docs.rs/hio_exec); tilføjer `send_timeout` og `recv_timeout` til asynkrona endpoints samt `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` og UI-wake-up-porte
- `spin-stats` (ikke standard): Trådlokale tællere for vælgere (`spin_stat::Stats`, `take` og `record_*`) samt videresendelse af `hio_queue/spin-stats`; ruten registrerer antallet af slot-undersøgelser pr. tråd; når standardafslukket, er omkostningen ved tælling nul

Selve `rt`-modulet er `pub(crate)` og eksponeres ikke eksternt; når det er aktiveret, eksporteres kun `TrimSpare` via crate-roden, mens gaten til UI-opvågning eksporteres via `ui_wake`-modulet og `ChanUiGate`.

Asynkrone endepunkter afhænger ikke af `rt`: `send`, `recv` genererer nul-boksning futures; `send_with_timer`, `recv_with_timer` accepterer vilkårlige timer-futures.

## Filstruktur

- `src/lib.rs`: Moduledeklarationer, geneksport af endepunkter og fejltyper samt `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` fælles trait.
- `src/error.rs`: Fejltyper for kanaloperationer og timeout.
- `src/block_tx.rs`: Blokærende sendere `Tx`, `MTx` og `WeakTx`.
- `src/block_rx.rs`: Blokærende modtagere `Rx`, `MRx`, `WeakRx` og iterator-view.
- `src/async_tx.rs`: Asynkrone sendere `AsyncTx`, `MAsyncTx` og nul-boksning afsendelse-future `SendFut`.
- `src/async_rx.rs`: Asynkrone modtagere `AsyncRx`, `MAsyncRx` og nul-boksning modtagelse-future `RecvFut`.
- `src/local.rs`: Samme-tråd-endepunkter `LocalTx`, `LocalRx` og `!Send` futures `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: Én- producent-én-forbruger konstruktører samt `Ring`, `One`, `Seg` variant-alias.
- `src/mpsc.rs`: Konstruktorer til multi-producer-single-consumer samt aliaser for typerne `Ring`, `One`, `Seg`, `SegFifo` og `Null`.
- `src/mpmc.rs`: Konstruktorer til multi-producer-multi-consumer samt aliaser for typerne `Ring`, `One`, `Seg`, `SegFifo` og `Null`.
- `src/flavor.rs`: Statisk variant-definitioner `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: `ChanShared` kerne, 128-byte cache-linje isolerer kø og cold reference-tal.
- `src/wait/`: venteregistret `WaitReg`, den blokerende node `BlockNode`, den asynkrone node `WaitNode`, der kan pinnes i en future, samt `SingleWait` til inline-brug.
- `src/wait_multi.rs`: Multi-venter register `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` og `SelectRx`, med asynkront indgangspunkt og slot-implementering.
- `src/typed.rs`: `Select`s type shell af samme type `TypedSelect` og `TypedToken`, som fastgør modtageren ved kompiltid med typeparametre.
- `src/sel_state.rs`: Låsfri ankomst-bitmaske og ventetilstand deltes af `Select` og `Multiplex`.
- `src/mux.rs`: Vægtet batch-dræning `Multiplex`, `Mux` og `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: Engangs-kanal `OneshotTx`, `OneshotRx` og kernepool `OneshotPool`.
- `src/null.rs`: Nul-buffer luk-broadcast kø `NullQueue` og `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` og `WaitGuard`.
- `src/stream.rs`: Timer-race-hjælp samt genanvendelig `AsyncStream`, `AsyncSink` polling-tilstand.
- `src/rt.rs`: privat modul under `rt`-featuren, der tilbyder `TrimSpare` og en hook til at frigive ledige blokke; kun `TrimSpare` eksporteres via crate-roden.
- `src/ui_wake.rs`: `ChanUiGate`, en ensidet UI-wakeup-port under `rt`-featuret, som genbruger `SleepGate` fra [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: Trådlokal tællermodul for vælgere under `spin-stats`-funktionen (`Stats`, `take` og `record_*`).
- `examples/basic.rs`: Fulldemonstration af blokærende routing og blokærende-til-asynkron konvertering.
- `examples/typed_select.rs`: Blokærende routing-demonstration af samtyperede kanaler med `TypedSelect`.
- `examples/mem_audit.rs`: Tæller inaktive kanalers resident hukommelse, rapporterer allokationsbegivenheder i tre kategorier: konstruktion, enkelt afsendelse og efter dræning.

## Brug og grænseflade

Følgende fulde eksempel svarer til `examples/basic.rs`:

```rust
//! Demonstration af hio_chan med blandet blokærende og asynkron, Select-routing samt rt-timeout.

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
  // 1. Blokærende MPSC og multi-kanal Select tværgående OS-tråde.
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

  // 2. Blokærende producent -> asynkron hio_exec-modtager med 4KB tidsrunding-timeout.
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

Demonstrationen udskriver to linjer: `blocking select received: ["alpha", "beta"]` (rækkefølgen afhænger af de to producent-trådes rækkefølge) og `hybrid async value: 42`. Den anden del kræver aktivering af `rt`-feature.

### Konstruktører

`hio_chan::spsc`, `mpsc`, `mpmc` eksporterer hver følgende funktioner:

- `bounded_block(cap)`: Begrænset ring, blokærende sender og blokærende modtager.
- `bounded_async(cap)`: Begrænset ring, asynkron sender og asynkron modtager.
- `bounded_block_async(cap)`: Begrænset ring, blokærende sender og asynkron modtager.
- `bounded_async_block(cap)`: Begrænset ring, asynkron sender og blokærende modtager.
- `one_block()`, `one_async()`: Overleveringskø med kapacitet 1.
- `unbounded_block()`, `unbounded_async()`: Ubegrænset segmenteret kø.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: Ubegrænset segmenteret køs globalt FIFO-variant (`SegFifo`), billetnummer sikrer modtagerækkefølge tværgående alle producenter og efter håndtags flytning tværgående tråde; prisen er at mange producenter deler én billets cache-linje. Tilgængelig for både `mpmc` og `mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: Samme-tråd-kanaler for `spsc` og `mpsc`, returnerer `LocalTx` og `LocalRx`.
- `mpsc` og `mpmc` har desuden `null_block()`, `null_async()`: Luk-broadcast-kanal, returnerer `CloseHandle` og modtager.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` og `new::<F, S, R>()`: konstruerer endepunkter ud fra en brugerdefineret `Flavor`; `build_sc` håndhæver opvågningsprotokollen på begge ender.

Konstruktørerne returnerer aliaser for endepunktspar: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` og `AsyncBlockPair<F>`; `spsc` og `mpsc` har desuden `LocalPair<F>` til brug inden for samme tråd.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` og `mpsc::unbounded_local_async()`'s `Seg` er en ubegrænset kø opdelt pr. producent-tråd: afsendelser inden for samme producent-tråd er strengt FIFO, ingen sekvensgaranti mellem forskellige producenter. Opdeling baseres på tråd ikke afsendingshåndtag, så når et `MTx` eller `MAsyncTx`-håndtag flyttes til en anden tråd, kan håndtagets egne tidligere beskeder ankomme senere end beskeder fra den nye tråd. For at bevare enkelt-håndtags sekvens efter tværgående tråd-flytning, bind håndtaget til én tråd for afsendelse eller synkronisér afsendelse selv.

Vil du have global sekvens, brug i stedet `mpsc::unbounded_block_fifo()` eller `mpsc::unbounded_async_fifo()` (`SegFifo`): den bevarer enkelt billetkæde, modtageren ser alle producenters beskeder i afsendelsesrækkefølge, håndtags tværgående tråd-flytning forårsager ikke forstyrrelse; prisen er at mange producenter contention'er på samme billets cache-linje pr. besked, throughput falder med antallet af producenter. Foretræk `Seg` (default) når throughput er prioritet og sekvens kun kræves inden for én tråd.

`mpmc::unbounded_block()` og `mpmc::unbounded_async()`'s `Seg` er ligeså opdelt pr. producent-tråd: 16 uafhængige `MpmcSeg`-baner, hvor hver bane håndterer flere producenter og forbrugere, forbrugere scannes round-robin mellem baner. FIFO inden for samme producent-tråd, ingen sekvensgaranti mellem producenter; håndtags tværgående tråd-flytning har samme effekt som for `mpsc`. Kræves enkelt-håndtags tværgående tråd-sekvens eller globalt billetnummer-sekvens, brug `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), der vender tilbage til enkelt `tail`/`head`-kæde; prisen er at alle tråde contention'er på samme billets cache-linje.

De to default `Seg`'s 16 baner installeres efter behov, hver bane cacherer kun 1/2 reserveblokke; tom kanals resident hukommelse er ca. 1,2 KB (MPSC) og 0,9 KB (MPMC), enkelt-bane `SegFifo` ca. 2,0 KB og 1,4 KB (`u64`-payload). Uanvendte baner allokere ingen beskedblokke; hver producer-bane installerer skal og allokere første blok først ved første afsendelse (ved `u64`: skal 512 byte, blok 2072/1024 byte); forbrugere scanner via `used`-bitmaske, enkelt producent der falder i højnummereret bane undersøgtes kun én. Foretræk `Ring` eller `SegFifo` når der er mange kanaler og få afsendings-tråde.

### Blokærende endepunkter

`Tx` og `MTx` tilbyder `try_send`, `send`, `send_timeout`, `send_batch` og `send_batch_vec`; `Rx` og `MRx` tilbyder `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` og `iter`.

Begge ender har `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` tilstandsspørgninger, `into_async` konverterer til asynkront endepunkt. `MTx`'s og `MRx`'s `downgrade` giver `WeakTx`, `WeakRx`; svage håndtag forlænger ikke kanalens levetid.

### Asynkrone endepunkter

`AsyncTx`, `MAsyncTx`, `AsyncRx` og `MAsyncRx` tilbyder `try_send`, `send`, `try_recv`, `recv`, `try_send_batch` og `try_recv_batch` samt `send_with_timer` og `recv_with_timer`. Når `rt` er aktiveret, tilbydes desuden `send_timeout`, `recv_timeout`, `bind_ui_wake` og `register_reclaim`. `downgrade` på `MAsyncTx` og `MAsyncRx` giver henholdsvis `WeakAsyncTx` og `WeakAsyncRx`; svage håndtag forlænger ikke kanalens levetid.

`AsyncTx` og `AsyncRx` bruger et register med ét venteslot; `send`, `recv` og deres timerede varianter låner eksklusivt `&mut self`, så der kun kan være ét suspenderet future pr. endpoint; `MAsyncTx` og `MAsyncRx` bruger et register med flere ventere og bruger fortsat `&self`, så ventning kan foregå koncurrent.

`AsyncStream` og `AsyncSink` låner henholdsvis eksklusivt `AsyncRx` og `AsyncTx` ved konstruktion (`new(&mut rx)`, `new(&mut tx)`), gemmer future-tilstanden på tværs af pollingrunder og gør den tilgængelig for gentagen polling af send/modtag i select-løkken.

### Samme-tråd-kanaler

Når begge ender bruges i samme tråd, er opvågning protokol fence blot en omkostning. Konstruktører som `spsc::bounded_local_async`, `mpsc::bounded_local_async` returnerer `LocalTx`, `LocalRx`; deres `PhantomData<Rc<()>>` gør at endepunkter og futures genereret af `send`, `recv` er `!Send`; kompilleren afviser tværgående tråd-flytning, kernen springer derved over `sc_fence`, `light_barrier` og parkeret-kant fence.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// I samme tråd kan direkte non-blokærende send/modtag, ved skiftevis suspenderes aldrig.
tx.try_send(1).expect("Plads tilgængelig");
assert_eq!(rx.try_recv().expect("Queue-op"), 1);

// Når ring er fuld, registrerer send future opvågning og venter på modparts udqueue i samme tråd.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` tilbyder `try_send`, `send`, `try_send_batch` og tilstandsspørgning; `LocalRx` tilbyder `try_recv`, `recv`, `try_recv_batch` og tilstandsspørgning. `mpsc`'s `LocalTx` kan kloneres inden for samme tråd, `spsc`'s kan ikke.

Samme-tråd-endepunkter tilbyder ikke blokærende send/modtag, `into_blocking`, svage håndtag, `Select`-registrering eller `register_reclaim`: disse grænseflader overdrager kernen til anden tråd eller introducerer tværgående tråd-grænse, hvilket modstrider fence-fri forudsætning.

### Opvågning protokoller

Endpoints på tværs af tråde har to ruter med lukkede Dekker-kanter; ved konstruktion vælges én af to baseret på platform og kapacitet (`shared::async_sc` / `shared::async_sc_bounded`; blokerende og asynkrona endpoints følger den samme regel, og kun blandet konstruktion fastgør det blokerende endpoint til den asymmetriske rute):

- Asymmetrisk: På varm sti udfører producent kun `light_barrier`; når Linux har registreret `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (eller Windows) er det en `compiler_fence`, dvs. nul hardware-fence pr. besked; parkeret side betaler én procesniveau `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Symmetrisk SC: Begge ender udfører hver én `fence(SeqCst)` mellem udgivelse og sonde; ca. 7,5 ns pr. besked, men parkering kræver ikke procesniveau opfriskning.

Den asymmetriske tilgang sparer to barrierer pr. besked; omkostningen opstår kun ved faktisk parkering. Ved lav parkeringsrate er den hurtigere (gennemstrømnings scenarier −25 % til −44 %), men ved tæt parkering er den derimod 1,5–1,6 gange langsommere (ping-pong-form med kapacitet 1). De begrænsede endepunkters standardværdi er derfor: `cap <= ASYNC_SC_MAX_BOUND` (256) bruger SC, `cap > 256` samt ubegrænsede endepunkter bruger platformens asymmetriske standardprotokol; `Multiplex` vælger side for hver strøm ud fra sin egen kapacitet. `chan/rt_*_park`-scenarierne har `_asym`-sammenligningslinjer, `chan/rt_*_b100`-scenarierne har `_sc`-sammenligningslinjer, og `./tool/benchGuard.js` bruger deres medianforhold til at opretholde reglerens to ender.

### Routing

`Select::new(mode)` opretter en selektor; `add` returnerer `Result<usize, SelectError>` med slotnummer ved succes; `remove` annullerer registreringen, og `active_cnt` tæller de registrerede kanaler. Samme modtagerendpoint optager højst ét slot i selektoren, og modtagerendpoints med én venter (SPSC/MPSC) kan kun være bundet til én selektor ad gangen; overtrædelse af nogen af begrænsningerne returnerer `SelectError::AlreadySelected`, mens den eksisterende binding forbliver uændret. Modtagerendpoints med flere ventere (MPMC) kan deles mellem flere selektorer. En selektor kan højst registrere `sel_state::SLOT_CAP` slots; overskrides grænsen, returnerer `add` `SelectError::Full`; en afvist `add` ændrer ikke readiness-bitvektoren, og registreringsomkostningen er uafhængig af antallet af allerede registrerede kanaler.

Blokærende vent bruger `try_select`, `select`, `select_timeout`; asynkron vent bruger `select_async`, `select_with_timer`, `select_timeout_async` genanvender tidsrunding under `rt`. `SelectMode`'s `Rr`, `Rand`, `Bias` bestemmer scanning-rækkefølgen når flere kanaler er klar samtidigt.

`SelectToken::slot_idx` læser slot-nummer ud, `recv` henter besked fra tilsvarende modtager; hvis token dekonstrueres uden at blive forbruge, frigøres den reserverede slot.

`state` returnerer den `sel_state::SelState`, som selektoren deler med kanalerne; andre tråde kan bruge den til at observere ventetilstanden (`is_waiting_sc`), da selektoren i sig selv ikke deles mellem tråde.

Når flere modtagertyper er identiske, kan `TypedSelect` anvendes: Den fastlægger modtagerens type i signaturen, men kører i runtime som en `Select` med `SelectMode::Rr`; slots, bitmaps, scanning af identiske typer og wake-up-protokoller er fuldstændig ens; typeparameteren forhindrer alene modtagere af andre typer ved kompilering. Grænsefladen er identisk med `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; med `rt` tilføjes desuden `select_timeout_async`. `TypedToken::slot_idx` angiver slottet, og `recv(&R)` henter meddelelsen.

Følgende demonstration svarer til `examples/typed_select.rs`:

```rust
//! Eksempel på brug af den typefaste `TypedSelect` på kanaler af samme type.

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

`Multiplex::new()` opretter isomorf multi-stream-multiplexer; `bounded_tx`, `bounded_tx_with_weight` tilknytter sender og returnerer `MTx`. Blokærende dræning bruger `try_recv`, `recv`, `recv_timeout`; asynkron dræning bruger `recv_async`, `recv_with_timer`, `recv_timeout_async` genanvender tidsrunding under `rt`. Hver kanal dræner maksimalt vægt beskeder pr. runde; `DEFAULT_WEIGHT` er 128.

### Engangs-kanaler

`oneshot::channel()` returnerer `(OneshotTx, OneshotRx)`. Senderen `send(self, val)` må kun kaldes én gang; modtageren blokerer ved læsning med `try_recv`, `recv` og `recv_timeout` eller kan anvendes direkte som en `Future` eller kalde `recv_with_timer` til asynkron afventning; når `rt` er aktiveret, tilbydes desuden `recv_timeout_async` og `bind_ui_wake`.

`OneshotPool::new(cap)` cacherer op til `cap` kerner; `channel()` henter og returnerer efter færdiggørelse, efterfølgende anmodninger foretrækker genanvendelse af cacherede kerner.

### Luk-broadcast

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` returnerer `CloseHandle` og modtager.

`CloseHandle` kan klones; `tx_cnt` returnerer antallet af resterende handles, og `close` forbruger eksplicit den aktuelle handle; `is_closed` på sendehanden rapporterer, om alle modtagerendpoints er afsluttet. Når den sidste handle frigives, returnerer modtagerendpoints `recv` en lukket-fejl.

### Ventegrupper

`WaitGroup::new`, `with_data` og `with_threshold` opretter ventegrupper; `guard` afleder `WaitGuard`, som reducerer tælleren ved destruktion; `set_threshold` justerer dynamisk wake-up-tærsklen; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` og `wait_async` anvendes til forespørgsel og venten; med `rt` aktiveret tilbydes desuden `bind_ui_wake`.

`InlineWaitGroup` med konstant generisk angivet grænse; tilbyder `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; kan indlejres i struktur.

### Hukommelsesmåling

`examples/mem_audit.rs` installerer tællende allocator, udskrifter for hver kanaltype tre præcise heap-allokationsbegivenheder: efter konstruktion, efter enkelt besked, og reserveblokke stadig holdte efter dræning.

```sh
cargo run -p hio_chan --example mem_audit
```

Indlejrede dele udskrives separat med `size_of`. Begrænsede rings og beskedblokke er primært heap; håndtag og banedelte bane-array er primært indlejret.

### Fælles operationer og fejl

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` tillader generisk kode at uniformt håndtere samme-type endepunkter.

Fejl differentierer efter operation: `TrySendErr` har `Full`, `Closed`; `SendErr` indikerer at alle modtagere er lukket; `SendTimeoutErr` har `Timeout`, `Closed`; `TryRecvErr` har `Empty`, `Closed`; `RecvErr` indikerer at alle sendere er lukket; `RecvTimeoutErr` har `Timeout`, `Closed`. Afsendelsesfejl kan alle hente besked tilbage via `into_inner`.

## Detaljer om ydelsesevaluering

${ ./bench/detail.md }
