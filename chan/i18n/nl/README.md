# hio_chan

De channel-bibliotheek van hio: één enkele lock-free queue-kern die zowel blokkerende als asynchrone eindpunten biedt.

Bij het aanmaken van een kanaal wordt het statische type vastgesteld; eindpunten kunnen met nul-kopie van richting wisselen. Wacht-nodes voor suspenderen en wakkeren zijn vastgelegd in een future of op de roepende stackframe, en normale verzendingen en ontvangsten alloceren geen heap-geheugen.

## Prestatiemeting

${ ./bench.md }

## Kenmerken

- Stack-vaste wacht-nodes: `SingleWait` is inline in de kanaalkern ingebed, `WaitNode` fungeert direct als veld van `RecvFut` en `SendFut`, asynchrone en blokkerende suspensie delen dezelfde toestatemachine, de wachtpaad boxt niet.
- Statische types: `spsc`, `mpsc`, `mpmc` selecteren op compileertijd de queue-implementatie, de productie- en consumptie-basistallen en de wachtregistratie; `Single` en `Multi` markeren of een handle gekloneerd en over threads gedeeld kan worden.
- Blokkerende en asynchrone eindpunten onderling: vier constructiecombinaties dekken blokkerende verzending/onvangst, asynchrone verzending/onvangst en gemengde verzending/onvangst; `into_async` en `into_blocking` verplaatsen direct de eigendom van de kern zonder dataduplicatie.
- Eenmalig kanaal met één atomaire read-modify-write: `oneshot` bepaalt via afzonderlijke exit-vlaggen van afzender en ontvanger aan wie de kern toebehoort; een voltooide ronde bevat geen atomaire operaties aan de ontvangerkant. `OneshotPool` hergebruikt kernen om herhaling van allocaties te vermijden.
- Sluit-broadcast: `NullQueue` draagt geen berichten, het breidt alleen uit dat alle afzenders zijn gesloten; `CloseHandle` is kloonbaar, bij vrijgave van de laatste handle of expliciet `close` worden de ontvangers gewekt.
- Compacte wachtronde: `WaitGroup` pakt wachtbits, guard-aantal en eigenaarteller in één atomaire 64-bits waarde; `guard` en guard-destructie voeren elk één atomaire update uit. `InlineWaitGroup` kan rechtstreeks worden ingebouwd.
- Routingprimitieven: `Select` registreert aankomstgebeurtenissen voor maximaal 64 kanalen via een bitmap; bij overschrijding worden overloopwoorden naar behoefte aangekoppeld, met ondersteuning voor zowel blokkerend als asynchroon wachten; wanneer actieve slots homogene zijn, wordt de volledige rondescan binnen een monomorfische functie voltooid. `TypedSelect` fixeert het ontvangertype in de signatuur en volgt op runtime dezelfde rondje-voor-rondje routing als `Select`; typeparameters dienen uitsluitend om heterogene ontvangers op compileertijd af te wijzen; `Multiplex` leegt homogene kanalen op basis van het gewicht per kanaal.
- Zelfde-thread kanalen: `*_local_async` retourneert `!Send` eindpunten; de compiler garandeert dat beide eindpunten op dezelfde thread blijven, waardoor de kern alle cross-core wake-up-fences uitschakelt.
- Kies het wake-upprotocol op basis van platform en capaciteit: bij het construeren van cross-thread endpoints wordt het protocol bepaald door `barrier::light_barrier_free()` en de capaciteit. Linux registreert de versnelde `membarrier`; op Windows volgen endpoints met grote capaciteit of een onbegrensde capaciteit het asymmetrische protocol "zero hardware barrier op de hot path + één proces-niveau refresh op de stallingsszijde". Voor kleine capaciteiten (`cap <= ASYNC_SC_MAX_BOUND`, 256) en overige platforms blijft het symmetrische SC behouden, zie `shared::async_sc_bounded`.
- Optionele runtime-integratie: met `rt` ingeschakeld worden zelfde-core wake-ups als atomaire LIFO met 0 atomaire operaties ingekweteerd, timeouts hergebruiken de 4KB timer-wiel, en een 1Hz hook herroept lege blokken van de segmentele queue.

## Feature-gating

- Standaardbuild (geen features): kanalen, blokkerende en asynchrone endpoints, routing, wachtgroepen, one-shot-kanalen en sluiting-broadcast
- `rt` (niet standaard): introduceert [hio_exec](https://docs.rs/hio_exec); voegt voor asynchrone endpoints `send_timeout`, `recv_timeout` toe, alsook `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` en de UI-wake-uppoort
- `spin-stats` (niet standaard): thread-lokale selectortellers (`spin_stat::Stats`, `take` en `record_*`) en doorsturing van `hio_queue/spin-stats`; de router registreert per thread het aantal slotdetecties; wanneer de feature standaard uit staat, zijn de tellingskosten nul

Het `rt`-module is zelf `pub(crate)` en wordt niet naar buiten blootgesteld; nadat het is ingeschakeld, wordt alleen `TrimSpare` via de crate-root geëxporteerd; de UI-wek-poort wordt geëxporteerd via het `ui_wake`-module en `ChanUiGate`.

Asynchrone eindpunten zijn niet afhankelijk van `rt`: `send` en `recv` genereren nul-boxing futures; `send_with_timer` en `recv_with_timer` accepteren willekeurige timer-futures.

## Bestandsindeling

- `src/lib.rs`: moduleverklaringen, herexport van eindpunten en fouttypes, alsook de uniforme traits `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: fouttypes voor kanaaloperaties en timeouts.
- `src/block_tx.rs`: blokkerende zendzijden `Tx`, `MTx` en `WeakTx`.
- `src/block_rx.rs`: blokkerende ontvangstzijden `Rx`, `MRx`, `WeakRx` en iterator-weergaven.
- `src/async_tx.rs`: asynchrone zendzijden `AsyncTx`, `MAsyncTx` en nul-boxing send-future `SendFut`.
- `src/async_rx.rs`: asynchrone ontvangstzijden `AsyncRx`, `MAsyncRx` en nul-boxing recv-future `RecvFut`.
- `src/local.rs`: zelfde-thread eindpunten `LocalTx`, `LocalRx` en `!Send` futures `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: single-producer single-consumer constructoren, alsook `Ring`, `One`, `Seg` type-aliassen.
- `src/mpsc.rs`: multi-producer-single-consumer-constructor, alsook aliassen voor de typen `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/mpmc.rs`: multi-producer-multi-consumer-constructor, alsook aliassen voor de typen `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/flavor.rs`: definities van de statische types `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: de `ChanShared`-kern, die de queue en de koude referentieteller isoleert in een 128-byte cache line.
- `src/wait/`: wachttabel `WaitReg`, blokkerende node `BlockNode`, asynchrone node die in een future kan worden gepind `WaitNode` en inline `SingleWait`.
- `src/wait_multi.rs`: multi-wachter registratie `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` en `SelectRx`, met asynchrone ingang en slotimplementatie.
- `src/typed.rs`: het homogene typeschil `TypedSelect` en `TypedToken` van `Select`, waarbij typeparameters het ontvangertype op compileertijd fixeren.
- `src/sel_state.rs`: lock-free aankomst-bitmap en wachtoestand die door `Select` en `Multiplex` worden gedeeld.
- `src/mux.rs`: gewogen batch-drainage `Multiplex`, `Mux` en `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: eenmalige kanalen `OneshotTx`, `OneshotRx` en kern-pool `OneshotPool`.
- `src/null.rs`: nul-buffer sluit-broadcast queue `NullQueue` en `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` en `WaitGuard`.
- `src/stream.rs`: timer-race hulpfuncties en herbruikbare poll-toestanden van `AsyncStream` en `AsyncSink`.
- `src/rt.rs`: privaat module onder de `rt`-feature; biedt `TrimSpare` en een hook voor het terughalen van idle-blokken; alleen `TrimSpare` wordt via de crate-root geëxporteerd.
- `src/ui_wake.rs`: onder het `rt`-kenmerk een eenzijdige UI-wakkeringspoort `ChanUiGate`, die de `SleepGate` uit [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) hergebruikt.
- `src/spin_stat.rs`: module voor thread-lokale selectortellers onder de `spin-stats`-feature (`Stats`, `take` en `record_*`).
- `examples/basic.rs`: volledige demonstratie van blokkerende routing en omzetting van blokkerend naar asynchroon.
- `examples/typed_select.rs`: blokkerende routing-demonstratie van `TypedSelect` voor homogene kanalen.
- `examples/mem_audit.rs`: meet het permanente geheugengebruik van lege kanalen, rapporteert allocatiegebeurtenissen in drie fasen: na constructie, na één verzending en na drainage.

## Gebruik en interface

De volgende volledige voorbeeld komt overeen met `examples/basic.rs`:

```rust
//! Demonstreert hio_chan met gemengde blokkerende en asynchrone eindpunten, Select-routing en rt-timeouts.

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
  // 1. Blokkerend MPSC en multi-kanaal Select over besturingssysteemthreads.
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

  // 2. Blokkerende producent -> asynchrone hio_exec-ontvangstzijde, met 4KB timer-wiel timeout.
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

De demo produceert twee regels: `blocking select received: ["alpha", "beta"]` (de volgorde hangt af van het tijdstip van de twee producerende threads) en `hybrid async value: 42`. Het tweede deel vereist dat het `rt`-feature is ingeschakeld.

### Constructoren

`hio_chan::spsc`, `mpsc`, `mpmc` exporteren elk de volgende functies:

- `bounded_block(cap)`: begrensde ring, blokkerende zendzijde en blokkerende ontvangstzijde.
- `bounded_async(cap)`: begrensde ring, asynchrone zendzijde en asynchrone ontvangstzijde.
- `bounded_block_async(cap)`: begrensde ring, blokkerende zendzijde en asynchrone ontvangstzijde.
- `bounded_async_block(cap)`: begrensde ring, asynchrone zendzijde en blokkerende ontvangstzijde.
- `one_block()`, `one_async()`: handoff-queue met capaciteit 1.
- `unbounded_block()`, `unbounded_async()`: onbeperkte segmentele queue.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: wereldwijde FIFO-variant (`SegFifo`) van de onbeperkte segmentele queue; de ticketvolgorde garandeert ontvangstroord voor alle producers én na het verplaatsen van een handle over threads, tegen de prijs dat meerdere producers één ticket-cache-line delen. Beide `mpmc` en `mpsc` bieden dit.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: zelfde-thread kanalen van `spsc` en `mpsc`, retourneert `LocalTx` en `LocalRx`.
- `mpsc` en `mpmc` hebben tevens `null_block()`, `null_async()`: sluit-broadcast kanalen, retourneert `CloseHandle` en de ontvangstzijde.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` en `new::<F, S, R>()`: een endpoint construeren uit een aangepaste `Flavor`; `build_sc` dwingt het wekprotocol af aan beide uiteinden.

Constructoren retourneren aliasn voor endpoint-paren: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` en `AsyncBlockPair<F>`; `spsc` en `mpsc` hebben bovendien een `LocalPair<F>` voor dezelfde thread.

De `Seg` van `mpsc::unbounded_block()`, `mpsc::unbounded_async()` en `mpsc::unbounded_local_async()` is een onbeperkte queue met per-producer-thread banen: verzending binnen dezelfde producerende thread is strikt FIFO, tussen verschillende producers is geen volgorde gegarandeerd. De baneindeling is op thread gebaseerd, niet op de zendhandle; als een `MTx`- of `MAsyncTx`-handle naar een andere thread wordt verplaatst, kunnen eerdere berichten van die handle later binnenkomen dan berichten van de nieuwe thread. Wanneer per-handle volgorde na een cross-thread-verplaatsing moet gehandhaafd blijven, vast de handle aan één thread voor verzending of synchroniseer de verzendingen zelf.

Voor wereldwijde volgorde gebruik `mpsc::unbounded_block_fifo()` of `mpsc::unbounded_async_fifo()` (`SegFifo`): dit behoudt een enkele ticket-lijn, de ontvangstzijde ziet berichten van alle producers in verzendvolgorde, handle-verplaatsing over threads veroorzaakt geen wanorde; de prijs is dat meerdere producers per bericht concurreren om dezelfde ticket-cache-line, en de doorputs daalt met het aantal producers. Bij doorputs prioriteit en afhankelijkheid alleen van per-thread volgorde, gebruik de standaard `Seg`.

De `Seg` van `mpmc::unbounded_block()` en `mpmc::unbounded_async()` is eveneens per producerende thread gebaneerd: 16 onafhankelijke `MpmcSeg`-banen verwerken elk meerdere producers en consumenten, consumenten scannen rondom tussen de banen. Binnen dezelfde producerende thread is het FIFO, tussen verschillende producers is er geen volgorde; het effect van handle-verplaatsing over threads is identiek aan `mpsc`. Voor per-handle cross-thread volgorde of wereldwijd ticketvolgorde, gebruik `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`); dit keert terug naar een enkele `tail`/`head`-keten, tegen de prijs dat alle threads concurreren om dezelfde ticket-lijn.

De 16 banen van de standaard `Seg` worden op afroep geïnstalleerd, elke cache alleen 1 of 2 reserveblokken; een leeg kanaal beslaat circa 1,2 KB (MPSC) en 0,9 KB (MPMC), een enkel-baan `SegFifo` circa 2,0 KB en 1,4 KB (u64-payload). Ongebruikte banen alloceren geen berichtblokken; de producerende baan installeert bij de eerste verzending de huls en allokert het eerste blok (u64: huls 512 bytes, blok 2072 / 1024 bytes); consumenten scannen via de `used`-bitmap, een enkele producer op een hoge banenummer wordt slechts één keer gedetecteerd. Bij veel kanalen en weinig verzendthreads, prefer `Ring` of `SegFifo`.

### Blokkerende eindpunten

`Tx` en `MTx` bieden `try_send`, `send`, `send_timeout`, `send_batch` en `send_batch_vec`; `Rx` en `MRx` bieden `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` en `iter`.

Beide eindpunten bieden `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` statusqueries; `into_async` convert naar asynchrone eindpunten. `downgrade` van `MTx` en `MRx` levert `WeakTx` en `WeakRx`, zwakke handles verlengen de levensduur van het kanaal niet.

### Asynchrone eindpunten

`AsyncTx`, `MAsyncTx`, `AsyncRx` en `MAsyncRx` bieden `try_send`, `send`, `try_recv`, `recv`, `try_send_batch` en `try_recv_batch`, alsmede `send_with_timer` en `recv_with_timer`. Nadat `rt` is ingeschakeld, zijn er tevens `send_timeout`, `recv_timeout`, `bind_ui_wake` en `register_reclaim`. `downgrade` van `MAsyncTx` en `MAsyncRx` levert `WeakAsyncTx` respectievelijk `WeakAsyncRx` op; zwakke handvatten verlengen de levensduur van de kanaal niet.

`AsyncTx` en `AsyncRx` gebruiken een registratie met één wachtruuimte; `send`, `recv` en hun getimede varianten lenen exclusief `&mut self`, waardoor per endpoint slechts één gepauzeerde future mogelijk is. `MAsyncTx` en `MAsyncRx` gebruiken een registratie met meerdere wachtenden en blijven `&self`, zodat gelijktijdig gewacht kan worden.

`AsyncStream` en `AsyncSink` lenen bij de aanmaak respectievelijk exclusief `AsyncRx` en `AsyncTx` (`new(&mut rx)` en `new(&mut tx)`), bewaren de future-status over pollingrondes heen, zodat de select-lus herhaaldelijk kan polsen voor verzenden en ontvangen.

### Zelfde-thread kanalen

Wanneer beide eindpunten op dezelfde thread worden gebruikt, zijn de fences van het wake-up-protocol puur overhead. Constructoren zoals `spsc::bounded_local_async` en `mpsc::bounded_local_async` retourneren `LocalTx` en `LocalRx`, waarvan `PhantomData<Rc<()>>` zorgt dat de eindpunten en de door `send`/`recv` gegenereerde futures allen `!Send` zijn; de compiler weigert cross-thread-verplaatsing en de kern slaat daarop `sc_fence`, `light_barrier` en parkzijde-fences over.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Binnen dezelfde thread kunnen direct niet-blokkerend verzonden en ontvangen worden; bij afwisselend gebruik wordt nooit gesuspendeerd.
tx.try_send(1).expect("ruimte beschikbaar");
assert_eq!(rx.try_recv().expect("ingequeueerd"), 1);

// Bij een volle ring registreert de send-future een wake-up en wacht tot de tegenpartij in dezelfde thread een bericht opneemt.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` biedt `try_send`, `send`, `try_send_batch` en statusqueries; `LocalRx` biedt `try_recv`, `recv`, `try_recv_batch` en statusqueries. De `LocalTx` van `mpsc` kan binnen dezelfde thread worden gekloond, die van `spsc` niet.

Zelfde-thread eindpunten bieden geen blokkerende verzending/onvangst, `into_blocking`, zwakke handles, `Select`-registratie noch `register_reclaim`: deze interfaces zouden de kern aan een andere thread overdragen of een cross-thread grens introduceren, wat strookt met de premise van fence-vrijheid.

### Wake-up-protocol

Voor endpoints tussen threads zijn er twee routes met een gesloten Dekker-kant; bij de aanmaak wordt op basis van platform en capaciteit een van de twee gekozen (`shared::async_sc` / `shared::async_sc_bounded`; blokkerende en asynchrone endpoints volgen dezelfde regel, alleen bij een gemengde aanmaak wordt het blokkerende endpoint vastgelegd als de asymmetrische kant):

- Asymmetrisch: op de hot path doet de producer alleen een `light_barrier`; op Linux met `MEMBARRIER_CMD_PRIVATE_EXPEDITED` geregistreerd (of op Windows) is dit een `compiler_fence`, dus nul hardware-fences per bericht; aan de parkzijde wordt één process-niveau `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`) uitgevoerd.
- Symmetrisch SC: beide eindpunten voeren tussen publicatie en detectie elk één `fence(SeqCst)` uit, circa 7,5 ns per bericht, maar parken vereist geen process-niveau refresh.

Het asymmetrische schema bespaart per bericht twee fences; de kosten ontstaan pas bij daadwerkelijk parkeren. Bij een laag parkertempo is het sneller (doorputszenario's −25% tot −44%), maar bij intensief parkeren verliest het in plaats daarvan met 1,5–1,6× (pingpong-topologie met capaciteit 1). De standaardwaarde voor begrenste eindpunten is daarom: `cap <= ASYNC_SC_MAX_BOUND` (256) volgt SC, `cap > 256` en onbegrenste eindpunten volgen het standaard asymmetrische protocol van het platform; `Multiplex` kiest per stroom de kant op basis van de eigen capaciteit. `chan/rt_*_park`-scenario's hebben `_asym`-vergelijkingsregels, `chan/rt_*_b100`-scenario's hebben `_sc`-vergelijkingsregels; `./tool/benchGuard.js` bewaakt beide uiteinden van deze regel via de mediaanverhoudingen daarvan.

### Routing

`Select::new(mode)` creëert een selector. `add` geeft een `Result<usize, SelectError>` terug; bij succes bevat het resultaat het slotnummer. `remove` verwijdert de registratie, en `active_cnt` telt de geregistreerde kanalen. Elk ontvangstendpoint bezet maximaal één slot in de selector; ontvangstendpoints met één wachter (SPSC/MPSC) kunnen op hetzelfde moment slechts aan één selector gekoppeld zijn. Schending van een van beide beperkingen levert `SelectError::AlreadySelected` op, waarbij de bestaande koppeling ongewijzigd blijft. Ontvangstendpoints met meerdere wachtenden (MPMC) kunnen door meerdere selectors worden gedeeld. Een selector kan maximaal `sel_state::SLOT_CAP` slots registreren; bij overschrijding geeft `add` `SelectError::Full` terug. Een afgewezen `add` verandert het ready-bitmask niet, en de registratiekosten zijn onafhankelijk van het aantal reeds geregistreerde kanalen.

Blokkerend wachten gebruikt `try_select`, `select`, `select_timeout`; asynchroon wachten gebruikt `select_async`, `select_with_timer`, `select_timeout_async` hergebruikt onder `rt` het timer-wiel. `Rr`, `Rand`, `Bias` van `SelectMode` bepalen de scangunderzoeksorde wanneer meerdere kanalen tegelijk klaar zijn.

`SelectToken::slot_idx` leest het slotnummer uit; `recv` haalt het bericht uit de bijbehorende ontvangstzijde. Als de token niet wordt geconsumeerd en wordt gedestructeerd, wordt het gereserveerde slot vrijgegeven.

`state` geeft de `sel_state::SelState` terug die de selector met de verschillende kanalen deelt. Andere threads kunnen hiermee de wachttstatus observeren (`is_waiting_sc`), omdat de selector zelf niet over threads heen wordt gedeeld.

Wanneer meerdere ontvangerstypen identiek zijn, kan `TypedSelect` worden gebruikt: het fixeert het ontvangerstype in de signatuur en maakt op runtime gebruik van `Select` met `SelectMode::Rr`; slots, bitmaps, scanning binnen hetzelfde type en het wake-upprotocol blijven volledig identiek. Het typeparameter zorgt er enkel voor dat bij compilatie ontvangers van een ander type worden geweigerd. De interface is identiek aan `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; onder `rt` is er tevens `select_timeout_async`. `TypedToken::slot_idx` geeft het slot, en `recv(&R)` haalt het bericht op.

De volgende demonstratie komt overeen met `examples/typed_select.rs`:

```rust
//! Demonstreert het gebruik van een typevaste `TypedSelect` op kanalen van hetzelfde type.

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

`Multiplex::new()` creëert een homogene multi-stream multiplexer; `bounded_tx` en `bounded_tx_with_weight` koppelen zendzijden en retourneren `MTx`. Blokkerende drainage gebruikt `try_recv`, `recv`, `recv_timeout`; asynchrone drainage gebruikt `recv_async`, `recv_with_timer`, `recv_timeout_async` hergebruikt onder `rt` het timer-wiel. Per kanaal per ronde worden maximaal het gewicht aantal berichten gedraineerd, `DEFAULT_WEIGHT` is 128.

### Eenmalige kanalen

`oneshot::channel()` retourneert `(OneshotTx, OneshotRx)`. De verzender kan `send(self, val)` slechts één keer aanroepen; de ontvanger leest blokkerend via `try_recv`, `recv` of `recv_timeout`, of kan direct als `Future` worden gebruikt of `recv_with_timer` aanroepen voor asynchrone wachttijd; met `rt` ingeschakeld zijn `recv_timeout_async` en `bind_ui_wake` beschikbaar.

`OneshotPool::new(cap)` cacheert maximaal `cap` kernen; `channel()` haalt er één uit en geeft hem terug na voltooiing, latere verzoeken hergebruiken bij voorkeur gecachte kernen.

### Sluit-broadcast

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` retourneren `CloseHandle` en de ontvangstzijde.

`CloseHandle` kan worden gekloond. `tx_cnt` geeft het aantal resterende handles terug, en `close` verbruikt expliciet de huidige handle. `is_closed` op een verzendhandle geeft aan of alle ontvangstendpoints al zijn afgesloten. Wanneer de laatste handle wordt vrijgegeven, geeft `recv` op het ontvangstendpoint een afsluitingsfout terug.

### Wachtrondes

`WaitGroup::new`, `with_data` en `with_threshold` creëren een wachtgroep; `guard` levert een `WaitGuard` op die bij destructie de telling met één verlaagt; `set_threshold` past de wake-updrempel dynamisch aan; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` en `wait_async` dienen voor opvragen en wachten; met `rt` ingeschakeld is er tevens `bind_ui_wake`.

`InlineWaitGroup` specificeert de drempel via een const-generiek, biedt `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` en kan zelf in een struct worden ingebed.

### Geheugenmeting

`examples/mem_audit.rs` installeert een tellende allocator en print per kanaaltype drie exacte heap-allocatiegebeurtenissen: na constructie, na één bericht verzonden, en de reserveblokken die na drainage nog worden vastgehouden.

```sh
cargo run -p hio_chan --example mem_audit
```

De inline onderdelen worden apart via `size_of` gepresenteerd. Begrensde rings en berichtblokken zijn voornamelijk heap, handles en per-baan arrays zijn voornamelijk inline.

### Uniforme operaties en fouten

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` maken het mogelijk dat generieke code uniforme behandeling van eindpunten van hetzelfde type toepast.

Fouten worden per operatie onderscheiden: `TrySendErr` heeft `Full` en `Closed`, `SendErr` geeft aan dat alle ontvangstzijden zijn gesloten, `SendTimeoutErr` heeft `Timeout` en `Closed`, `TryRecvErr` heeft `Empty` en `Closed`, `RecvErr` geeft aan dat alle zendzijden zijn gesloten, `RecvTimeoutErr` heeft `Timeout` en `Closed`. Bij verzendfouten kan het bericht via `into_inner` worden teruggelichaamd.

## Gedetailleerde prestatie-evaluatie

${ ./bench/detail.md }
