# hio_mesh

Capa de comunicació entre nuclis del runtime hio, orientada a runtime multinucleus amb memòria compartida i amb fil units a nuclis. Mantié un canal direccional uniprodent-consumidor únic per a cada parell de nuclis, una bústia per a cada nucli on productors externs hi poden escriure en concurrent, i utilitza els flancs de son per coordinar l'activació entre nuclis.

Per sobre dels canals i les safates d'entrada s'ofereixen tres subsistemes: `SockDispatcher` distribueix els sòcols no vinculats rebuts pel costat d'escolta entre els diferents nuclis segons la càrrega; `SpawnHub` crea una safata d'entrada per nucli i la divideix en worker i client, i `SpawnClient::spawn_on` envia futures `!Send` al nucli especificat perquè s'hi executin; `Sharded<T>` manté una instància de servei `!Send` per a cada nucli en un fil exclusiu i proporciona punts d'entrada per a crides entre nuclis. `Sharded` utilitza directament el `SpawnInbox` i el ressaltador `WakeSlot` interns de cada partició, sense passar per `SpawnHub` ni `WakeMatrix`. Totes aquestes vies només transmeten la propietat i no comparteixen l'estat de les tasques.

## Característiques principals

- Matriu SPSC direccional amb assignació diferida: `MeshSpscMatrix::new(core_cnt, ring_cap)` només assigna `core_cnt²` capçals `CachePad<LazySpscRing<T>>`; els arrays de llocs s'assignen en la primera escriptura. Els parells direccionals sense comunicació i les diagonals no utilitzades no ocupen memòria de llocs. `CachePad` s'alinea a 128 bytes en x86_64 i aarch64; els parells direccionals adjacents no es disputen línies de cau entre ells. La matriu és `!Sync`; `split` extreu un `CoreEndpoint` únic per nucli; els punts finals són `Send` però `!Sync`, garantint que cada anell té un sol fil de productor i un sol fil de consumidor.
- Safata d'entrada MPSC segmentada i sense capses: `MpscInbox<T>` emmagatzema els valors directament mitjançant `hio_queue::MpscSeg<T>`. Abans de la primera inserció no s'assigna memòria; en un flux estable, reutilitza blocs de 64 ranures i conserva dos blocs de recanvi, sense tornar a embolicar cada missatge. Per inserir, primer s'executa `pending_cnt.fetch_add(1, Release)` i després s'escriu el valor; la reconsulta en el marge de sonom no es perdrà cap element en procés de publicació. `try_pop` en extreure executa `fetch_sub(1, Release)`; si troba un element reservat però no publicat, retrocedeix en lloc de girar en buit, i `trim_spare` pot retornar els blocs de recanvi. Els manills de productor `MpscPush<'_, T>` i `InboxTx<T>` implementen `Sync` per suportar escriptura compartida per diversos productors; `InboxRx<T>` i `MpscInbox` ofereixen `recv_async` i `drain_async` sense sondeig mitjançant la ranura d'activació sense bloqueig d'un sol byte `InboxWaker`.
- Activació per flanc de son: `CoreWakeGate<R>` coordina els dos costats amb quatre estats: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING` i `CORE_NOTIFIED`. La màquina d'estats reutilitza `hio_queue::SleepGate`, tancant el mateix flanc de Dekker amb l'executor i altres components hio. El productor publica primer el missatge, executa `light_barrier` i llegeix l'estat; només el flanc estret `CORE_SLEEPING -> CORE_PENDING` crida `RemoteWake` per entrar al nucli, i el darrere només posa `CORE_NOTIFIED` un cop accepta. El productor que troba `CORE_PENDING` espera que aquesta sol·licitud es resolgui, i no considera que una sol·licitud no lliurada ja hagi estat notificada; si l'activació falla, el flanc retrocedeix a `CORE_SLEEPING` i el proper productor (o un nou intent del cridant) reinicia l'activació. El consumidor `prepare_sleep` entra primer a l'estat de son (l'operació inclou una actualització de totes les caches d'escriptura del procés), llavors recomprova la cua, i només es permet suspendre si realment no hi ha treball; un cop la suspensió retorna, crida `finish_sleep`. `WakeMatrix<R>` desa una porta alineada a línia de cau independent per nucli; es pot construir de forma independent amb `new`, o compartir el `CoreState` de l'executor amb `new_with_state`.
- Execució remota de futures `!Send`: les restriccions de `SpawnClient::spawn_on` són `F: AsyncFnOnce() -> T + Send + 'static` i `T: Send + 'static`; l'entorn del tancament i la sortida han de poder travessar fils, mentre que el future construït pel tancament dins del nucli de destinació pot ser `!Send` i contenir `Rc`, `Cell` o `RefCell`. El nucli de destinació executa el tancament un cop el fil ha entrat a `CoreContext` i programa el future mitjançant `try_spawn_local`; els panics es capturen i es converteixen en `MeshError::TaskPanicked`. El resultat es retorna a través de `RemoteJoinHandle<T>`, un canal sense bloqueig i d'un únic valor basat en `hio_queue::Oneshot`; quan el nucli de destinació publica el resultat no s'aplica cap bloqueig, de manera que es pot esperar des del nucli original, des d'un tercer nucli o des d'un executor extern. Descartar el manipulador només allibera l'espera, no cancel·la la tasca. La tasca s'agrega primer a la cua i després es desperta; per això `spawn_on` retorna `(RemoteJoinHandle<T>, Result<()>)`: el resultat extern només indica que no s'ha agregat a la cua, mentre que l'intern informa del resultat del desvetllament de la tasca ja agregada. Si el desvetllament falla, es retorna `MeshError::WakeFailed`; la tasca continua a la safata d'entrada i el manipulador continua sent vàlid. El cridador pot tornar a intentar el desvetllament amb `SpawnClient::notify` i després esperar com a habitual el manipulador per obtenir el resultat, sense necessitat de tornar a lliurar-lo ni amb risc de perdre'l.
- Contenedor de fragmentació simètrica: `Sharded<T>` construeix, per a cada nucli i en el seu fil exclusiu, una instància de servei `!Send`; `invoke_on` / `invoke_on_all` / `map_reduce` realitzen crides entre nuclis i apleguen els resultats, i `stop` buida primer les tasques i després les recupera una per una. `invoke_on` només envia un desvetllament: després que la tasca s'escriu a la `SpawnInbox` de la seva partició, el desvetllador arrel propi de la partició marca simultàniament el Future de destinació i desperta el bucle. El bucle de la partició i el senyal d'aturada comparteixen el mateix espai intern de desvetllament sense bloqueig, `WakeSlot`; en substituir el desvetllador antic només s'encadena la caixa antiga a una llista d'elements retirats i s'allibera quan el slot es destrueix. L'inici es divideix en tres nivells: `start_with` s'inicia amb un paràmetre unitari, `start_with_arg` rep paràmetres per a cada nucli, i `start_with_enter` instal·la, un cop establert el controlador, un guardià d'entrada que sobreviu al fil de treball fins a la sortida i cobreix `init` i totes les crides; `start_with_enter_tick` fa que l'executor de la partició reutilitzi l'escala temporitzadora del temps d'execució del cridador. `core_cnt`, `stop` i `stop_blocking` consulten, respectivament, el nombre de particions i permeten tancar de manera asíncrona o síncrona.
- Distribució de sòcols: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixa el nombre de nuclis, la capacitat del bucle, la matriu de desvetllament i l'algoritme de selecció; `split` proporciona a cada nucli un `SockCorePort`, un `Arc<CoreLoadTable>` compartit i un `Arc<WakeMatrix<R>>`. `CoreLoadTable` conté per a cada nucli un `AtomicU32` alineat a una línia de memòria cau; `SelectPolicy::PowerOfTwo` només fa dues lectures relaxades i selecciona la destinació en temps constant, `RoundRobin` utilitza un cursor privat per port i `LeastLoaded` fa una exploració lineal. La font aleatòria és `fastrand::Rng` i la llavor la proporciona el cridador. En cada distribució, `OwnedConnGuard::acquire` ocupa primer la ranura de càrrega de destinació; si el bucle és ple, si l'operació es cancel·la o si el sistema es tanca, la desocupació es revoca automàticament quan es destrueix el sobre. El nucli de destinació obté un `AdoptedSock<S>` mitjançant `try_recv_from` o `drain_inbox`; durant la vida del sòcol el recompte de càrrega es manté, i quan el guardià s'allibera, el recompte d'aquell nucli disminueix en un i arriba a zero si no hi ha altres connexions. `dispatch_to` lliura directament al nucli especificat, mentre que `try_recv_envelope_from` recupera un `SockEnvelope<S>` amb el seu guardià; `new_from_remote_li` crea directament un distribuïdor mitjançant els manipuladors de desvetllament de cada nucli, i `load_table` / `wake_gate` / `has_pending` permeten als fils de treball consultar l'estat.

## Disposició de fitxers

- `src/lib.rs`: declaracions de mòduls, reexportacions a l'arrel del crate, documentació a nivell de crate i restriccions de lint globals.
- `src/error.rs`: les branques de fallada de `MeshError` i l'aliàs `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` i el punt final per nucli `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` i el mànec de productor `MpscPush`.
- `src/wake.rs`: flanc de quatre estats de `CoreWakeGate` i `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` i `RemoteJoinHandle` basat en `hio_queue::Oneshot`.
- `src/sharded/`: contenedor de fragmentació simètrica `Sharded<T>`, que inclou la safata d'entrada de cada partició, el slot de desvetllament, el protocol d'inici, el senyal d'aturada i el cicle de vida dels fils de treball; el límit inferior de la pila dels fils de treball coincideix amb el del temps d'execució.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` i `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demostració completa d'execució remota de futures `!Send` i distribució de socquets per nucli.

## Ús i interfície

L'example executable complet següent correspon a `examples/spawn_dispatch.rs`:

```rust
//! Executa un future `!Send` en un nucli de treball i distribueix sockets entre els nuclis del mesh.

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

/// Nucli de treball rebut des d'una arrencada remota.
const SPAWN_CORE: usize = 0;

/// Nombre de sockets que es lliuren al distribuïdor.
const CONN_CNT: usize = 16;

/// Nombre de nuclis que abasta el distribuïdor.
const CORE_CNT: usize = 3;

/// Capacitat de l'anell: prou per allotjar cada socket distribuït, sense retrocés per cua plena.
const RING_CAP: usize = CONN_CNT;

/// Pressupost de feines i tasques que el fil de treball processa per tornada.
const BUDGET: usize = 32;

/// Socket lineal simulat: no és `Copy`, per tant es mou com un descriptor real en distribuir-lo.
struct MockUnboundSock {
  /// Identificador únic que substitueix el descriptor de fitxer.
  fd_id: usize,
}

/// Adreça del costat oposat determinista derivada de la identitat del socket.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Mànec d'activació suportat per un canal il·limitat.
///
/// Les activacions emeses entre la recomprovació de son i la suspensió queden a la cua, per tant
/// el fil de treball no s'atura en una notificació que ja ha passat.
#[derive(Clone)]
struct ParkWake {
  /// Desperta un fil de treball suspès.
  tx: Sender<()>,
}

impl ParkWake {
  /// Crea el receptor que manté el fil de treball i el mànec corresponent.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Crea un mànec per a un nucli que mai no se suspèn.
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

/// Activador de tasca local que allibera un fil en espera suspès.
struct ThreadWake {
  /// Fil bloquejat a `block_on`.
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

/// Impulsa `fut` al fil cridant fins a la seva finalització.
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

/// Buida les feines derivades i les tasques locals d'un nucli, fins que `stop` es posi.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` executa primer les feines en cua, després sota la barrera completa de la porta de son
    // recomprova la bústia i la cua local, i llavors permet la suspensió.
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

/// Executa un future `!Send` a `SPAWN_CORE` i espera el resultat.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // El resultat intern informa del desvetllament de la tasca ja agregada; encara que calgui tornar a intentar el desvetllament, el manipulador continua sent vàlid.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // dues variables locals `Rc<Cell>` fan que aquest future sigui `!Send`; ambdues només es
      // creen i utilitzen al nucli de treball, mai al fil cridant.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Allibera el fil de treball suspès perquè el seu bucle observi el senyal d'aturada.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribueix sockets simulats amb selecció aleatòria de segon ordre i comprova l'alliberament de càrrega.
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

  // El nucli 0 actua com a receptor: cada socket és triat per la selecció aleatòria
  // de segon ordre, i es mou mitjançant l'anell direccional del nucli objectiu.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Cada port buida els sockets dirigits al seu propi nucli.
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

  // Descartar els sockets acceptats allibera totes les guardes i fa tornar la taula de càrrega a zero.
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

## Context de disseny

Hi ha dos enfocaments habituals per a la comunicació entre nuclis: compartir una cua global, o crear canals independents per a cada parell de nuclis. La cua global requereix sincronització global, i com més nuclis hi ha, més contenció; els canals independents limiten la contenció a un parell de nuclis, però la memòria de ranures de `core_cnt²` anells pot superar de llarg el volum real de comunicació. `hio_mesh` conserva la naturalesa sense bloqueig dels canals independents i alhora dil·laga la reserva de ranures fins a la primera escriptura: el cost fix són només `core_cnt²` caps d'anell i `core_cnt` portes d'activació, i el cost real creix amb les parelles direccionals actives. Els parells de nuclis inactius ni reserven ranures ni generen contenció de línies de cau.

El disseny del flanc de son atén l'asimetria de cost entre els dos costats. El productor, per missatge, només executa un `light_barrier` i una lectura d'estat; un objectiu `CORE_RUNNING` o `CORE_NOTIFIED` no dispara cap crida de sistema; el consumidor, per suspensió, només executa un `heavy_barrier` i tanca la finestra d'activació perduda amb la recomprovació de la cua un cop entra a l'estat de son. Només el productor que reclama des de `CORE_SLEEPING` a `CORE_PENDING` crida l'activació del darrere, i el darrere només publica `CORE_NOTIFIED` un cop accepta; si falla, retrocedeix a `CORE_SLEEPING` i la notificació d'un productor posterior reinicia aquesta activació. El productor que troba una reclamació en trànsit a `CORE_PENDING` espera que es resolgui abans de decidir, de manera que no apareix cap flanc on «ja reclamat però mai lliurat» es prengui per notificat. Les portes s'omplen independentment per nucli en línies de cau, de manera que la notificació d'un productor no invalida l'estat de son d'un nucli veí.

La col·locació de socquets utilitza una selecció aleatòria de dues opcions: cada vegada només es llegeixen els comptadors relaxats de dos nuclis i es tria el menys carregat, sense necessitat de perrualla global ni de fotografia atòmica de tots els nuclis. Els comptadors de `CoreLoadTable` són independents; el resultat de la selecció és només un suggeriment de col·locació, no un punt de sincronització; la correcció real està garantida per `OwnedConnGuard`, i l'ompliment de l'anell, la cancel·lació i el tancament revés exactament una reserva en la destrucció del sobre. L'estat del selector roman al nucli local amb el port; `PowerOfTwo` i `RoundRobin` són de temps constant, i `LeastLoaded` és un recorregut lineal.
