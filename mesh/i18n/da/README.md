# hio_mesh

hio-runtimeets intercorekommunikationslag, rettet mod delt-hukommelses multicore og trådbundne runtime. Det vedligeholder en rettet enkelt-producent-enkelt-forbruger-kanal for hvert core-par, en indkassboks for hver core som eksterne producenter kan skrive koncurrent til, og bruger søvnkanter til at koordinere intercore-opsvingning.

Over kanaler og indbakker tilbydes tre delsystemer: `SockDispatcher` fordeler de ubundne sokler, der modtages på lyttesiden, ud på de enkelte kerner baseret på belastning; `SpawnHub` opretter indbakker pr. kerne og opdeler dem i worker- og client-del, hvor `SpawnClient::spawn_on` sender en `!Send`-future til den angivne kerne for udførelse; `Sharded<T>` bevarer en `!Send`-serviceinstans for hver kerne på en dedikeret tråd og tilbyder indgange til kald på tværs af kerner. `Sharded` anvender direkte `SpawnInbox`- og `WakeSlot`-elementerne i hvert segment uden at gå via `SpawnHub` eller `WakeMatrix`. Alle disse stier overfører udelukkende ejerskab og deler ikke taskstatus.

## Kernefunktioner

- Lazy allokeret retningsbestemt SPSC-matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokere kun `core_cnt²` `CachePad<LazySpscRing<T>>`-hoveder; slot-arrays allokere først ved første skrivning. Direkterede par, der ikke kommunikerer, og ubrugte diagonalpar optager ikke slot-hukommelse. `CachePad` er 128 byte-justeret på både x86_64 og aarch64, så nabopar ikke konkurrerer om cache-linjer. Matrixen er `!Sync`, `split` udskærer en unik `CoreEndpoint` pr. kerne; endepunktet er `Send` men `!Sync`, hvilket sikrer at hver ring kun har én producerende tråd og én forbrugertråd.
- Segmenteret låsefri MPSC-indbakke: `MpscInbox<T>` gemmer værdier direkte i `hio_queue::MpscSeg<T>`. Før den første tilføjelse til køen allokeres der intet; ved stabil trafik genbruges blokke på 64 pladser, mens to blokke holdes som reserve, så hver meddelelse ikke længere indpakkes. Ved tilføjelse øges `pending_cnt` først med `fetch_add(1, Release)`, hvorefter værdien skrives; gentaget kontrol ved sovegrænsen overser ikke elementer, der er ved at blive offentliggjort. Når `try_pop` henter et element, reduceres tællingen med `fetch_sub(1, Release)`. Støder den på et reserveret, men endnu ikke offentliggjort element, trækker den sig tilbage i stedet for at spinne, og `trim_spare` kan returnere reserveblokkene. Producenthåndtagene `MpscPush<'_, T>` og `InboxTx<T>` implementerer `Sync`, så flere producenter kan dele skrivningen, mens `InboxRx<T>` og `MpscInbox` tilbyder `recv_async` og `drain_async` uden polling via den enkeltbyte-baserede, låsefrie `InboxWaker`.
- Søvnkant-opsvingning: `CoreWakeGate<R>` koordinerer begge sider med fire tilstande: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`, tilstandsmaskinen genbruger `hio_queue::SleepGate` og lukker den samme Dekker-kanter som executor og andre hio-komponenter. Producent publicerer besked først, udfører `light_barrier` og læser tilstand; kun den smalle kant `CORE_SLEEPING -> CORE_PENDING` kalder `RemoteWake` ind i kerneren, og sætter `CORE_NOTIFIED` efter at backend har accepteret. En producent der støder ind i `CORE_PENDING` venter på at dette krav forankres, og betragter ikke et ikke-leveret krav som notiferet; ved opsvingningsskabelig tilbagesvendes kanten til `CORE_SLEEPING`, og den næste producent (eller kalder forsøger igen) geninitierer opsvingningen. Forbruger `prepare_sleep` går først i sovetilstand (operationen inkluderer fuld proces-skrivbuffertømning), genundersøger køen, og tillader suspension kun når der faktisk intet arbejde; efter suspensionsretur kalder man `finish_sleep`. `WakeMatrix<R>` opbevarer en uafhængig cache-line-aligned gate pr. core, kan oprettes uafhængigt med `new`, eller dele executors `CoreState` med `new_with_state`.
- Fjernudførelse af `!Send`-futures: Betingelserne for `SpawnClient::spawn_on` er `F: AsyncFnOnce() -> T + Send + 'static` og `T: Send + 'static`. Både lukkemiljøet og outputtet skal kunne overføres mellem tråde; en future, som lukken konstruerer på målkerne, må godt være `!Send` og kan indeholde `Rc`, `Cell` eller `RefCell`. Når målkerne-tråden træder ind i `CoreContext`, udføres lukken, og futuren planlægges med `try_spawn_local`; panics fanges og konverteres til `MeshError::TaskPanicked`. Resultatet returneres via `RemoteJoinHandle<T>`, som bygger på `hio_queue::Oneshot` og er en låsefri kanal med én værdi. Når målkerne offentliggør resultatet, foretages der ingen låsning, og ventningen kan ske på den oprindelige kerne, en tredje kerne eller en ekstern executor. Kasserer man håndtaget, afbrydes kun ventningen, tasken annulleres ikke. Tasken føjes først til køen og vækkes derefter. Derfor returnerer `spawn_on` en `(RemoteJoinHandle<T>, Result<()>)`: det ydre angiver blot, om tasken endnu ikke er køet, mens det indre rapporterer resultatet af vækning af en allerede køet task. Hvis vækningen mislykkes, returneres `MeshError::WakeFailed`. Tasken befinder sig stadig i indbakken, og håndtaget er fortsat gyldigt. Kaldende kode bruger `SpawnClient::notify` til at forsøge vækningen igen og kan derefter `await`-e håndtaget som normalt for at få resultatet uden at sende tasken på ny; resultatet går ikke tabt.
- Symmetrisk segmenteret container: `Sharded<T>` konstruerer en `!Send`-serviceinstans for hver kerne på en dedikeret tråd. `invoke_on` / `invoke_on_all` / `map_reduce` udfører kald på tværs af kerner og samler resultaterne, mens `stop` først tømmer køerne og derefter geninddrager instanserne én efter én. `invoke_on` sender kun én vækning: når tasken skrives til den pågældende segments `SpawnInbox`, markerer segmentets egen rodvækker samtidigt den mål-future og vækker løkken. Segmentløkken og stopsignalet deler den samme interne, låsefrie `WakeSlot`. Når en gammel vækker erstattes, føjes den gamle boks blot til en henstillingskø og frigives først, når slottet destrueres. Startindgangene er opdelt i tre niveauer: `start_with` starter med en enhedsparameter, `start_with_arg` tager en parameter for hver kerne, og `start_with_enter` installerer efter oprettelsen af driveren en entry-guard, der lever så længe arbejdstråden og overskriver `init` samt alle kald. `start_with_enter_tick` lader segment-executoren anvende den samme tidsmålestok som den kaldende kodes runtime. `core_cnt`, `stop` og `stop_blocking` returnerer henholdsvis antallet af segmenter samt asynkron eller synkron afslutning.
- Sokelfordeling: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fastlægger antallet af kerner, ringens kapacitet, vækningsmatricen og vælgestrategien. `split` giver hver kerne en `SockCorePort` samt en delt `Arc<CoreLoadTable>` og `Arc<WakeMatrix<R>>`. `CoreLoadTable` består af en cache-linjejusteret `AtomicU32` for hver kerne. `SelectPolicy::PowerOfTwo` udfører blot to svage læsninger og vælger målet inden for konstant tid, mens `RoundRobin` bruger en portspecifik cursor og `LeastLoaded` foretager en lineær gennemsøgning. Tilfældighedsdatakilden er `fastrand::Rng`, og seedet angives af den kaldende kode. Ved hver fordeling reserveres målets belastningsplads først med `OwnedConnGuard::acquire`. Hvis ringen er fuld, operationen annulleres eller dispatcheren lukkes, rulles reservationen automatisk tilbage, når konvolutten destrueres. Målkerne henter en `AdoptedSock<S>` via `try_recv_from` eller `drain_inbox`. Belastningstællingen bevares, så længe soklen eksisterer; når guarden frigives, reduceres tællingen for den pågældende kerne med ét, og den nulstilles, hvis der ikke er andre forbindelser. `dispatch_to` sender direkte til den angivne kerne, mens `try_recv_envelope_from` henter en `SockEnvelope<S>` med tilhørende guard. `new_from_remote_li` opretter direkte en dispatcher ved hjælp af vækninghåndtag for hver kerne, og `load_table` / `wake_gate` / `has_pending` kan anvendes af arbejdstrådene til at aflæse status.

## Filopsætning

- `src/lib.rs`: moduldeklaringer, crate-rod re-eksport, crate-niveau dokumentation og globale lint-begrænsninger.
- `src/error.rs`: de forskellige fejlgrenene for `MeshError` og `Result<T>`-alias.
- `src/spsc.rs`: `MeshSpscMatrix` og pr. kerne endepunkt `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` og producenterhåndtag `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` fire-tilstand-kant og `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` og `RemoteJoinHandle` baseret på `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>`, en symmetrisk segmenteret container, der omfatter indbakker, vækningsslots, start-håndslag, stopsignaler og arbejdstrådenes livscyklus for hvert segment. Den nederste grænse for arbejdstrådens stak er identisk med den, der anvendes af runtime.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` og `SelectPolicy`.
- `examples/spawn_dispatch.rs`: fuldstændig demonstration af fjernudførelse af `!Send` futures og pr. kerne socket-distribution.

## Brug og grænseflade

Følgende fuldt kørbart eksempel svarer til `examples/spawn_dispatch.rs`:

```rust
//! Eksekverer `!Send`-futurer på arbejds-core og distribuerer sockets intercore i mesh'et.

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

/// Modtager en fjern-spawnet arbejds-core.
const SPAWN_CORE: usize = 0;

/// Antal sockets der gives til distribution.
const CONN_CNT: usize = 16;

/// Antal cores der dækkes af distributionen.
const CORE_CNT: usize = 3;

/// Ring-kapacitet: plads til hver distribueret socket, ingen rollback ved fuld kø.
const RING_CAP: usize = CONN_CNT;

/// Budget for jobs og opgaver pr. arbejds-tråd-rundgang.
const BUDGET: usize = 32;

/// Simuleret lineær socket: ikke `Copy`, flyttes ved distribution som en rigtig descriptor.
struct MockUnboundSock {
  /// Unikt ID der erstatter fil-descriptor.
  fd_id: usize,
}

/// Deterministisk modpart-adresse udledt af socket-ID.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Opsvingningshåndtag understøttet af en ubegrænset kanal.
///
/// Opsvingninger udsent mellem søvn-genundersøgelse og suspension forbliver i køen, derfor
/// blokerer arbejds-tråden ikke på allerede forefaldne notifikationer.
#[derive(Clone)]
struct ParkWake {
  /// Vækker en suspenderet arbejds-tråd.
  tx: Sender<()>,
}

impl ParkWake {
  /// Opretter modtager-enden som arbejds-tråden holder samt det tilsvarende håndtag.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Opretter håndtag for en core der aldrig suspenderes.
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

/// Lokal opgave-opsvinger der løser ventende tråds suspension.
struct ThreadWake {
  /// Tråd blokeret i `block_on`.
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

/// Driver `fut` på kalder-tråden indtil færdiggjort.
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

/// Tømrer spawmede jobs og lokale opgaver for en enkelt core indtil `stop` sættes.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` eksekverer først ventende jobs, derefter under søvn-gatens fuld barriere
    // genundersøges indkassboks og lokal kø, før suspension tillades.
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

/// Eksekverer `!Send`-future på `SPAWN_CORE` og venter på resultat.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Det indre resultat rapporterer vækningen af en allerede køet task; selv hvis vækningen må forsøges igen, forbliver håndtaget gyldigt.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // To `Rc<Cell>`-lokalvariable gør futureren til `!Send`; begge oprettes og bruges kun
      // på arbejds-coren, aldrig på kalder-tråden.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Frigiver suspenderet arbejds-tråd så dens loop kan observere stop-flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribuerer simulerede sockets med kvadratisk tilfældig udvælgelse og tjekker belastnings-frigivelse.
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

  // Core 0 fungerer som acceptor: hver socket udvælges af kvadratisk tilfældig
  // strategi og flyttes via mål-corens rettede ring.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Hver port tømrer sockets rettet mod sin egen core.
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

  // At smide accepterede sockets frigiver alle guards og nulstiller belastningstabellen.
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

## Designbaggrund

Intercorekommunikation har to almindelige tilgange: at dele en global kø eller at oprette uafhængige kanaler for hvert core-par. En delt kø kræver global synkronisering, jo flere cores jo hårdere contention; uafhængige kanaler begrænser contention til ét core-par, men `core_cnt²` rings' slot-hukommelse kan overskride den faktiske kommunikationsmængde langt. `hio_mesh` bevarer de uafhængige kanalers låsfri egenskab, men udskyder slot-allokering til første skrivning: den faste kost er kun `core_cnt²` ring-headers og `core_cnt` opsvingningsgates, den faktiske kost vokser med aktive rettede par. Inaktive core-par allokere hverken slots eller genererer cache-line-contention.

Søvnkantsdesignet er rettet mod omkostningsasymmetri på begge sider. Producent udfører kun én `light_barrier` og én tilstandslæsning pr. besked; et mål med `CORE_RUNNING` eller `CORE_NOTIFIED` udløser ikke systemkald. Forbruger udfører kun én `heavy_barrier` pr. suspension, og genundersøgelse af køen efter indtræden i sovetilstand lukker vinduet for tabt opsvingning. Kun en producent der claimer fra `CORE_SLEEPING` til `CORE_PENDING` kalder backend-opsvingning, og publicerer `CORE_NOTIFIED` efter backendens accept; ved fejl tilbagesvendes kanten til `CORE_SLEEPING`, og en efterfølgende producents notifikation geninitierer denne opsvingning. En producent der støder ind i en in-flight `CORE_PENDING`-claim venter på at den forankres, før den beslutter, så der aldrig opstår en kant hvor "claimet men aldrig leveret" betragtes som notiferet. Gates udfyldes pr. core med uafhængige cache-lines; en producents notifikation invaliderer ikke en nabocores sovetilstand.

Socket-placering bruger et power-of-two-valg: hver gang læses kun to kernes slappede tællere, og den lettere vælges – uden global lås og uden atomære snapshots af alle kerner. `CoreLoadTable`'s tællere er hver især uafhængige; valgresultatet er kun en placeringshint, ikke et synkronisationspunkt; den egentlige korrektheit garanteres af `OwnedConnGuard`, som sikrer at ringfuld, afbrydelse og lukning ruller præcis én reservation tilbage ved konvoluttets destruktion. Selector-tilstanden forbliver på den lokale kerne sammen med porten; `PowerOfTwo` og `RoundRobin` kører i konstant tid, `LeastLoaded` scanner lineært.
