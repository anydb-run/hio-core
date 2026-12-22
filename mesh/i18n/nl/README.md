# hio_mesh

De inter-core communicatielaag van de hio-runtime, gericht op shared-memory multicore- en threadgebonden runtimes. Het onderhoudt voor elk corespaar een gericht single-producer single-consumer-kanaal, voor elke core een inbox waarnaar externe producers concurrent kunnen schrijven, en gebruikt sleep edges om inter-core wake-ups te coördineren.

Boven de kanalen en inboxen worden drie subsystemen aangeboden: `SockDispatcher` verdeelt de niet-gebonden sockets die aan de luisterkant worden ontvangen over de cores op basis van belasting; `SpawnHub` richt per core een inbox in en splitst deze op in worker en client, terwijl `SpawnClient::spawn_on` `!Send`-futures naar een opgegeven core stuurt voor uitvoering; `Sharded<T>` beheert voor elke core een eigen instantie van een `!Send`-service op een toegewijde thread en biedt toegangspunten voor cross-core-aanroepen. `Sharded` maakt rechtstreeks gebruik van de interne `SpawnInbox` en de wake-up-slot `WakeSlot` van elke shard, zonder via `SpawnHub` of `WakeMatrix` te gaan. Deze paden dragen enkel eigendom over en delen geen taakstatus.

## Belangrijkste kenmerken

- Lazy-gealloceerde gerichte SPSC-matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)` alloceert slechts `core_cnt²` `CachePad<LazySpscRing<T>>`-koppen; de slot-arrays worden pas bij de eerste schrijf gealloceerd. Niet-communicerende gerichte paren en ongebruikte diagonalen verbruiken geen slotgeheugen. `CachePad` is op x86_64 en aarch64 uitgelijnd op 128 byte, zodat aangrenzende gerichte paren geen cachelines met elkaar in strijd krijgen. De matrix is `!Sync`; `split` snijdt per kern een unieke `CoreEndpoint` uit; het eindpunt is `Send` maar `!Sync`, waardoor elke ring exact één producentthread en één consumentthread heeft.
- Gefragmenteerde MPSC-inbox zonder boxen: `MpscInbox<T>` slaat waarden rechtstreeks op met `hio_queue::MpscSeg<T>`. Vóór de eerste enqueue wordt geen geheugen toegewezen; bij stabiele belasting worden blokken van 64 slots hergebruikt, waarbij twee reserveblokken worden aangehouden, zodat niet elke boodschap meer in een box wordt verpakt. Bij het enqueuen wordt eerst `pending_cnt.fetch_add(1, Release)` uitgevoerd en daarna de waarde geschreven, zodat de hercontrole aan de slaaprand geen elementen mist die net worden gepubliceerd. `try_pop` verlaagt na het ophalen de telling met `fetch_sub(1, Release)`; wanneer een reeds gereserveerd maar nog niet gepubliceerd element wordt aangetroffen, trekt de operatie zich terug in plaats van leeg te draaien. `trim_spare` kan de reserveblokken teruggeven. De producer-handles `MpscPush<'_, T>` en `InboxTx<T>` implementeren `Sync` zodat meerdere producers gezamenlijk kunnen schrijven. `InboxRx<T>` en `MpscInbox` bieden via de op één byte gebaseerde lock-free wake-up-slot `InboxWaker` `recv_async` en `drain_async` zonder polling.
- Wake-up via sleep edge: `CoreWakeGate<R>` coördineert beide zijden met de vier statussen `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING` en `CORE_NOTIFIED`; de statemachine hergebruikt `hio_queue::SleepGate` en sluit dezelfde Dekker-edge als de executor en andere hio-componenten af. De producer publiceert eerst het bericht, voert `light_barrier` uit en leest daarna de status; alleen de smalle overgang `CORE_SLEEPING -> CORE_PENDING` roept `RemoteWake` aan in de kernel en pas nadat de backend dit accepteert wordt `CORE_NOTIFIED` gezet. Een producer die op `CORE_PENDING` botst, wacht tot deze claim is afgerond en behandelt een niet-bezorgde claim niet als genotificeerd; mislukt de wake-up, dan wordt de edge teruggezet naar `CORE_SLEEPING` en start de volgende producer (of een herhaalpoging van de aanroeper) de wake-up opnieuw. De consument roept `prepare_sleep` aan, die eerst de sleepstatus invoert (met daarin opgenomen een proceswijd schrijfbuiflush), daarna de wachtrij hercheckt; pas bij werkelijk geen werk wordt suspensie toegestaan. Na terugkeer uit suspensie wordt `finish_sleep` aangeroepen. `WakeMatrix<R>` bewaart per core een onafhankelijke, cache-line-gealigneerde gate; deze kan onafhankelijk worden aangemaakt via `new` of de `CoreState` van de executor delen via `new_with_state`.
- Externe uitvoering van `!Send`-futures: De beperkingen voor `SpawnClient::spawn_on` zijn `F: AsyncFnOnce() -> T + Send + 'static` en `T: Send + 'static`. De closure-context en de output moeten over threads heen beschikbaar zijn; de future die de closure op de doelcore construeert, mag `!Send` zijn en mag `Rc`, `Cell` of `RefCell` bevatten. Nadat de thread de `CoreContext` is binnengegaan, voert de doelcore de closure uit en plant de future met `try_spawn_local`. Panics worden onderschept en omgezet in `MeshError::TaskPanicked`. Het resultaat wordt via een `RemoteJoinHandle<T>` geretourneerd. Deze handle is gebaseerd op een lock-free single-value-kanaal van `hio_queue::Oneshot`; wanneer de doelcore het resultaat publiceert, wordt geen lock gebruikt. Er kan worden gewacht op de oorspronkelijke core, een derde core of een externe executor; het weggooien van de handle heft alleen de wachtoperatie op, niet de taak. De taak wordt eerst in de wachtrij geplaatst en daarna gewekt; daarom retourneert `spawn_on` een tuple `(RemoteJoinHandle<T>, Result<()>)`: de buitenste waarde geeft enkel een niet-in-wachtrij-plaatsing aan, terwijl de binnenste waarde het resultaat rapporteert van het wekken van een reeds geplaatste taak. Als het wekken mislukt, wordt `MeshError::WakeFailed` geretourneerd. De taak blijft in de inbox en de handle blijft geldig. De aanroeper kan het wekken met `SpawnClient::notify` opnieuw proberen en vervolgens de handle gewoon `await`en om het resultaat te verkrijgen, zonder de taak opnieuw te hoeven verzenden; ook het resultaat gaat niet verloren.
- Symmetrische shard-container: `Sharded<T>` construeert voor elke core een eigen instantie van een `!Send`-service op een toegewijde thread. `invoke_on` / `invoke_on_all` / `map_reduce` voeren cross-core-aanroepen uit en verzamelen de resultaten, terwijl `stop` eerst de taken leegstroomt en vervolgens de instanties één voor één vrijgeeft. `invoke_on` stuurt slechts één wake-up: nadat de taak in de `SpawnInbox` van de betreffende shard is geschreven, markeert de eigen root-waker van de shard tegelijkertijd de doel-future en wekt de lus. De shard-lus en het stopsignaal delen dezelfde interne, lock-free wake-up-slot `WakeSlot`. Bij het vervangen van een oude waker wordt de oude box alleen aan een retirement-linked list toegevoegd en pas bij de destructie van de slot vrijgegeven. De opstarttoegang kent drie niveaus: `start_with` start met een unit-parameter, `start_with_arg` accepteert per-core-parameters, en `start_with_enter` installeert na de opzet van de driver een entry-guard die samen met de werknemerstread tot de exit blijft leven en `init` en alle aanroepen omvat; `start_with_enter_tick` laat de shard-executor de timertick van de runtime van de aanroeper overnemen. `core_cnt`, `stop` en `stop_blocking` vragen respectievelijk het aantal shards en de asynchrone of synchrone afsluiting op.
- Socketverdeling: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` legt het aantal cores, de ringcapaciteit, de wake-up-matrix en het selectiebeleid vast. `split` levert voor elke core een `SockCorePort`, een gedeelde `Arc<CoreLoadTable>` en een `Arc<WakeMatrix<R>>`. `CoreLoadTable` bestaat voor elke core uit een cache-line-uitgelijnde `AtomicU32`. `SelectPolicy::PowerOfTwo` voert slechts twee relaxed reads uit en selecteert binnen constante tijd de doelcore; `RoundRobin` gebruikt een per-poort cursor; `LeastLoaded` voert een lineaire scan uit. De willekeurige bron is `fastrand::Rng`, waarvan de seed door de aanroeper wordt opgegeven. Bij elke verdeling wordt eerst door `OwnedConnGuard::acquire` de belastingsslot van het doel ingenomen; bij een volle ring, annulering of afsluiting wordt de reservering automatisch teruggedraaid wanneer de envelope wordt vernietigd. De doelcore verkrijgt een `AdoptedSock<S>` via `try_recv_from` of `drain_inbox`. Zolang de socket leeft, blijft de belastingstelling behouden; nadat de guard is vrijgegeven, wordt de telling van die core met één verlaagd en op nul gezet wanneer er geen andere verbindingen zijn. `dispatch_to` levert de socket rechtstreeks aan de opgegeven core, terwijl `try_recv_envelope_from` de `SockEnvelope<S>` inclusief guard ophaalt. `new_from_remote_li` bouwt rechtstreeks een dispatcher met per-core wake-up handles; `load_table` / `wake_gate` / `has_pending` kunnen door werknemersthreads worden geraadpleegd.

## Bestandsindeling

- `src/lib.rs`: modulesverklaringen, her-exporten op crate-rootniveau, cratedocumentatie en globale lint-constraints.
- `src/error.rs`: de verschillende mislukkingstakken van `MeshError` en de `Result<T>`-alias.
- `src/spsc.rs`: `MeshSpscMatrix` en de per-kern eindpunten `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` en de producenthandle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` vierstaats-edge en `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` en op `hio_queue::Oneshot` gebaseerde `RemoteJoinHandle`.
- `src/sharded/`: `Sharded<T>`, een symmetrische shard-container, bevat voor elke shard een inbox, een wake-up-slot, opstarthandshaking, stopsignalen en de levenscyclus van werknemersthreads; de ondergrens van de stack van de werknemerstread is gelijk aan die van de runtime.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` en `SelectPolicy`.
- `examples/spawn_dispatch.rs`: volledige demonstratie van het op afstand executeren van `!Send`-futures en per-kern socket-dispatch.

## Gebruik en interface

Het volgende volledig draaibare voorbeeld komt overeen met `examples/spawn_dispatch.rs`:

```rust
//! Voert een `!Send`-future uit op een werkcore en distribueert sockets over de cores van het mesh.

#![expect(
  clippy::disallowed_methods,
  reason = "the example dispatches with real threads and a std mpsc channel"
)]
use std::{
  cell::Cell,
  error::Error,
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::{IoResult, RemoteWake};

/// Ontvangt een remote-gegenereerde werkcore.
const SPAWN_CORE: usize = 0;

/// Aantal sockets dat aan de dispatcher wordt toegevoegd.
const CONN_CNT: usize = 16;

/// Aantal cores dat door de dispatcher wordt gedekt.
const CORE_CNT: usize = 3;

/// Ring-capaciteit: elke gedistribueerde socket past, geen rollback door een volle wachtrij.
const RING_CAP: usize = CONN_CNT;

/// Budget aan jobs en taken dat per ronde door de werkthread wordt verwerkt.
const BUDGET: usize = 32;

/// Simuleert lineaire sockets: niet `Copy`, dus bij distributie verplaatst zoals echte descriptoren.
struct MockUnboundSock {
  /// Unieke identifier ter vervanging van een bestandsdescriptor.
  fd_id: usize,
}

/// Deterministieke peer-afleiding op basis van de socket-identificatie.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wake-up-handle ondersteund door een onbegrensd kanaal.
///
/// Een wake-up die tussen de sleep-hercheck en de suspensie wordt afgevuurd, blijft in de wachtrij, dus
/// de werkthread blokkeert niet op een reeds afgevuurde notificatie.
#[derive(Clone)]
struct ParkWake {
  /// Wekt de in suspensie verkerende werkthread op.
  tx: Sender<()>,
}

impl ParkWake {
  /// Maakt de ontvanger en de bijbehorende hande aan dat de werkthread vasthoudt.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Maakt een hande aan voor cores die nooit in suspensie gaan.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Lokale taak-waker die de suspensie van de wachtende thread opheft.
struct ThreadWake {
  /// Thread die blokkeert in `block_on`.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Stuurt `fut` aan op de aanroepthread tot voltooiing.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Leegt voor een enkele core de gegenereerde jobs en lokale taken tot `stop` is gezet.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` voert eerst de in de rij staande jobs uit en hercheckt daarna onder de volledige barrier van de sleep-gate
    // de inbox en de lokale wachtrij, en pas dan is suspensie toegestaan.
    let may_park = worker.run_step(BUDGET, || ctx.has_queued());
    ctx.drive_budget(BUDGET);
    if may_park {
      if !ctx.has_queued() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep();
    }
  }
}

/// Voert een `!Send`-future uit op `SPAWN_CORE` en wacht op het resultaat.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Het binnenste resultaat rapporteert het resultaat van het wekken van een reeds in de wachtrij geplaatste taak; zelfs wanneer het wekken opnieuw moet worden geprobeerd, blijft de handle geldig.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Twee `Rc<Cell>`-lokaalvariabelen maken de future `!Send`; beide bestaan alleen
      // op de werkcore en worden daar gebruikt, nooit op de aanroepthread.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Vrijgemaakt de in suspensie verkerende werkthread zodat de lus het stopvlag kan waarnemen.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribueert gesimuleerde sockets via tweevoudige willekeurige selectie en controleert belastingvrijgave.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Core 0 fungeert als ontvanger: elke socket wordt door tweevoudig
  // willekeurige strategie geselecteerd en via de gerichte ring van de doelcore verplaatst.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Elke poort leegt de sockets bestemd voor de eigen core.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Het weggooien van de aanvaarde sockets vrijgeeft alle guards en zet de belastingtelling op nul.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Ontwerpachtgrond

Voor inter-core communicatie zijn twee veelvoorkomende aanpakken: een gedeelde globale wachtrij, of onafhankelijke kanalen voor elk corespaar. Een gedeelde wachtrij vereist globale synchronisatie; hoe meer cores, hoe groter de concurrentie. Onafhankelijke kanalen beperken de concurrentie tot één corespaar, maar de slot-geheugen van `core_cnt²` ringen kan de daadwerkelijke communicatiemarge ver overstijgen. `hio_mesh` behoudt de slotvrije aard van onafhankelijke kanalen en verschuift de slottoewijzing tot de eerste schrijf: de vaste kosten bestaan uitsluitend uit `core_cnt²` ringkoppen en `core_cnt` wake-up-gates, en de daadwerkelijke kosten groeien met het aantal actieve gerichte paren. Inactieve coresparen wijzen geen slots toe en veroorzaken geen cache-line-concurrentie.

Het ontwerp van de sleep edge is gericht op de asymmetrische kosten aan beide zijden. De producer voert per bericht slechts één `light_barrier` en één statuslezing uit; een doelcore in `CORE_RUNNING` of `CORE_NOTIFIED` triggert geen systemcall. De consument voert per suspensie slechts één `heavy_barrier` uit en dekt het verloren-wake-up-venster met een wachtrijhercheck nadat de sleepstatus is ingevoerd. Alleen een producer die de overgang van `CORE_SLEEPING` naar `CORE_PENDING` claimt, roept de backend-wake-up aan; pas nadat de backend dit accepteert wordt `CORE_NOTIFIED` gepubliceerd. Bij een mislukking keert de edge terug naar `CORE_SLEEPING` en herinitieert een latere producer (of de aanroeper) de wake-up. Een producer die op een in-de-makende `CORE_PENDING`-claim botst, wacht tot deze is afgerond vóórdat deze een beslissing neemt, zodat er geen edge ontstaat waarbij een «geclaimd maar nooit bezorgd»-notificatie als genotificeerd wordt behandeld. De gates vullen per core een onafhankelijke cache-line; een notificatie van de ene producer invalideert de sleepstatus van de buurcore niet.

Socket-placement gebruikt quadratic random choice: per keer worden slechts twee kernen relaxed gelezen en de lichtste gekozen — geen globale lock, geen atomair snapshot van alle kernen vereist. De tellers in `CoreLoadTable` zijn onafhankelijk van elkaar; het selectieresultaat is slechts een placementhint, geen synchronisatiepunt. De daadwerkelijke correctheid wordt gewaarborgd door `OwnedConnGuard`: een volle ring, annulering of sluiting rolt precies één bezetting terug bij de destructie van de envelop. De selectorstatus blijft met de port op de lokale kern; `PowerOfTwo` en `RoundRobin` zijn constantetijd, `LeastLoaded` is een lineaire scan.
