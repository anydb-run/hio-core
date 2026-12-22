# hio_mesh

La superkerna komunikada tavolo de la hio-funkcia-medio, celita al kompartitmemoraj multkernaj kaj fadeno-fiksaj funkciaj medioj. Ĝi por ĉiu kerna paro mantenas unu direktan unu-produkanta-unu-konsumanta kanalon, por ĉiu kerno mantenas enirkeston, en kiun eksteraj produktantoj povas konkurente skribi, kaj per dorma rando kordigas superkervan vekon.

Super la kanaloj kaj ricevskatoloj troviĝas tri subsistemoj: `SockDispatcher` distribuas la nealigitajn soketojn ricevitajn ĉe la aŭskulta flanko laŭ ŝarĝo inter la kernoj; `SpawnHub` starigas ricevskatolojn laŭ kerno kaj dividas ilin en laboristojn kaj klientojn, dum `SpawnClient::spawn_on` liveras `!Send`-ajn estontecojn al specigita kerno por plenumo; `Sharded<T>` tenas por ĉiu kerno ekzemplon de `!Send`-servo sur aparta fadeno kaj provizas enirejojn por interkernaj alvokoj. `Sharded` rekte uzas la internan `SpawnInbox` kaj vekiĝan fendon `WakeSlot` de ĉiu fragmento, sen trapasi `SpawnHub` aŭ `WakeMatrix`. �

## Kernaj trajtoj

- Laze alokita direktita SPSC-matro: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokas nur `core_cnt²` kapojn de tipo `CachePad<LazySpscRing<T>>`; la slotaro allokas sin nur ĉe la unua skribo. Nedirektitaj paroj sen komunikado kaj nenuzita diagonalo ne okupas slotmemoron. `CachePad` estas 128-bajta alineita sur x86_64 kaj aarch64; najbaraj direktitaj paroj ne reciproke konkuras por kachlinioj. La matro estas `!Sync`; `split` eldonas unikan `CoreEndpoint`-on per kerno; la pinto estas `Send` sed `!Sync`, garantante ke ĉiu ringo havas nur unu produktantan fadeno kaj unu konsumantan fadeno.
- Segmenta sen-ĉasika MPSC enirejo: `MpscInbox<T>` rekte stokas valorojn per `hio_queue::MpscSeg<T>`, nenion alocas antaŭ la unua enmeto; stabila fluo reuzas blokojn de 64 slotetoj kaj konservas du rezervajn blokojn, ne plu ĉasikas ĉiun mesaĝon. Enmeto unue faras `pending_cnt.fetch_add(1, Release)` kaj poste skribas la valoron; la rekontrolado ĉe la dorma rando ne forpasas elementon, kiu estas publikigata. Post elprenado per `try_pop` venas `fetch_sub(1, Release)`; renkontante okupitan sed nepublikigitan elementon, ĝi retiriĝas anstataŭ vane ciklante, kaj `trim_spare` povas redoni rezervajn blokojn. Produktaj manĝiloj `MpscPush<'_, T>` kaj `InboxTx<T>` implementas `Sync` por ebligi plurajn produktantojn skribi komune; `InboxRx<T>` kaj `MpscInbox` per unu-bita senŝlosa veka sloteto `InboxWaker` provizas nul-rondan `recv_async` kaj `drain_async`.
- Dorma-ralda veko: `CoreWakeGate<R>` per kvar statoj `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` kordigas ambaŭ flankojn; la statomaŝino reuzas `hio_queue::SleepGate` kaj, kun la ekzeklerilo kaj aliaj hio-komponantoj, fermas la saman Dekker-randon. La produktanto unue publikigas la mesaĝon, post `light_barrier` legas la staton; nur la mallarga rando `CORE_SLEEPING -> CORE_PENDING` vokas `RemoteWake` por eniri la kernalon, kaj nur post fona akcepto oni metas `CORE_NOTIFIED`. Produktanto renkontanta `CORE_PENDING` atendas ke tiu akcepto fiksiĝu, ne konsideras nenavigitan akcepton jam sciigita; se veko fiaskas, la rando revenas al `CORE_SLEEPING` kaj la sekva produktanto (aŭ la vokanta flanko reprovante) rekomencomos la vekon. La konsumanto `prepare_sleep` unue eniras la dorman staton (tiu operacio mem inkluzivas plenan procezan skri-buferrapuron), poste rekontrolas la vikon; nur vere senlaboro permesas suspendiĝon; post resanigo de suspendiĝo oni vokas `finish_sleep`. `WakeMatrix<R>` por ĉiu kerno konservas unu sendependan kaŝmemorialine-aligitan porton; oni povas per `new` sendepende krei staton, aŭ per `new_with_state` kompartigi la `CoreState` de la ekzeklerilo.
- Rande ekziki `!Send`-futuron: la limoj de `SpawnClient::spawn_on` estas `F: AsyncFnOnce() -> T + Send + 'static` kaj `T: Send + 'static`; la ferma medio kaj la eligo bezonas transiri fadenojn, do la futuro, kion la fermo konstruas ene de la cel-nukleo, povas esti `!Send` kaj teni `Rc`, `Cell`, `RefCell`. La cel-nukleo ekzikas la fermon post kiam la fadeno eniras `CoreContext`, kaj disponigas la futurion per `try_spawn_local`; paniko estas kaptita kaj konvertita al `MeshError::TaskPanicked`. La rezulto estas redonata per `RemoteJoinHandle<T>`, ĉi-tiu manĝilo bazas sur senŝlosa unu-valora kanalo `hio_queue::Oneshot`; la cel-nukleo ne ŝlosas publikigante la rezulton, kaj oni povas atendi en la originala nukleo, tria nukleo aŭ ekstera ekzikerilo. Forigo de la manĝilo nur nuligas la atendon, sed ne anulas la taskon. La tasko unue eniras la vicin kaj poste vekas; `spawn_on` do redonas `(RemoteJoinHandle<T>, Result<()>)`: la eksta nur indikas ne-enmitecon, la interna raportas la vekrezulton de la jam enmita tasko. Ĉe veka fiasko redonas `MeshError::WakeFailed`; la tasko restas en la enirejo, la manĝilo restas valida — la vokanto per `SpawnClient::notify` provis veki kaj poste normale atendu la manĝilon por akiri la rezulton, ne bezonas redistribui, kaj la rezulto ne perdiĝos.
- Simetria fragmenta ujo: `Sharded<T>` por ĉiu nukleo konstruas `!Send` servistancon en sia propra fadeno; `invoke_on` / `invoke_on_all` / `map_reduce` vokas inter-nukle kaj kunfusas la rezultojn; `stop` unue malplenigas la taskojn kaj poste postordenas po unu. `invoke_on` sendas nur unu vekon: post kiam la tasko estas skribita en la `SpawnInbox` de tiu fragmento, la propra radvekaĵo de la fragmento samtempe markas la cel-Futuron kaj vekas la ciklon. La fragmenta ciklo kaj la haltosignalo dividan la saman internan senŝlosan vekan sloteton `WakeSlot`; ŝanĝante la malnovan vekaĵon, oni nur alligas la malnovan skatolon al la pensiiga ligita listo kaj liberas ĝin nur kiam la sloteto destruiĝas. La lanĉaj enirejoj dividiĝas en tri nivelojn: `start_with` lanĉas kun unuaĵa parametro, `start_with_arg` ricevas nukle-specifan parameteron, `start_with_enter` post la starigo de la movilo instalas enirgardiston, kiu vivas kun la laborfadenoj ĝis eliro, kovrante `init` kaj ĉiujn vokaliojn; `start_with_enter_tick` igas la fragmentan ekzikerilon daŭrigi la tempomerkuradon de la voka movilo. `core_cnt`, `stop` kaj `stop_blocking` respektive enqueres fragmentnombron kaj asinkronan aŭ sinkronan fermon.
- Soketa distribuo: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fiksas nuklojnombrom, ringkapaciton, vekan matricon kaj elekan strategion; `split` donas po unu `SockCorePort` por ĉiu nukleo, komunan `Arc<CoreLoadTable>` kaj `Arc<WakeMatrix<R>>`. `CoreLoadTable` enhavas po unu kaŝlinie alignitan `AtomicU32` por ĉiu nukleo; `SelectPolicy::PowerOfTwo` faras nur du molsveltajn legojn kaj en konstanta tempo elektas celon, `RoundRobin` uzas porta propran kursoron, `LeastLoaded` faras linean serĉon; la hazarda fonto estas `fastrand::Rng`, la semon donas la vokanto. Ĉe ĉiu distribuo, `OwnedConnGuard::acquire` unue okupas la celan ŝarĝsloteton; ĉe plena ringo, nuligo aŭ fermado, la envelopo destruiĝante aŭtomate reverterbas. La cel-nukleo per `try_recv_from` aŭ `drain_inbox` akiras `AdoptedSock<S>`; dum la soketo vivas, la ŝarĝkalkulo restas; post gardisto-liberigo la nukla kalkulo malpliiĝas unuon, al nul se neniu alia konekto. `dispatch_to` rekte liveras al specita nukleo; `try_recv_envelope_from` reprenas `SockEnvelope<S>` kun gardisto; `new_from_remote_li` per nukla veka manĝilo rekte konstruas distribuilon; `load_table` / `wake_gate` / `has_pending` servas al laborfadenoj por konsulti.

## Dosiera agordaro

- `src/lib.rs`: modulaj deklaroj, crate-radiaj reeksportoj, crate-nivela dokumentado kaj globalaj lint-limoj.
- `src/error.rs`: la fiaskbranĉoj de `MeshError` kaj la alinomo `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` kaj la por-kerna pinto `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` kaj la produktanta manĝilo `MpscPush`.
- `src/wake.rs`: la kvarstata rando de `CoreWakeGate` kaj `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` kaj `RemoteJoinHandle` bazita sur `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>` simetria fragmenta ujo, enhavante enirejon por ĉiu fragmento, vekan sloteton, lanĉan manlibron, haltonsignalon kaj la vivdaŭron de laborfadenoj; la malkapiteto de la laborfadenoj kongruas kun tiu de la movilo.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` kaj `SelectPolicy`.
- `examples/spawn_dispatch.rs`: kompleta demonstrado de distanca ekzesto de `!Send` future-oj kaj per-kerna soĉeta dissendo.

## Uzado kaj interfaco

La sekva kompleta, elstarigebla ekzemplo korespondas al `examples/spawn_dispatch.rs`:

```rust
//! Ekzuti `!Send` future-n ĉe laborista kerno, kaj distribui soketojn inter la kernoj de la mesh.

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

/// Rici la malproksime derivitan laboristan kernon.
const SPAWN_CORE: usize = 0;

/// Nombro de soketoj donitaj al la distribuujo.
const CONN_CNT: usize = 16;

/// Nombro de kernoj kovritaj de la distribuujo.
const CORE_CNT: usize = 3;

/// Ringa kapacito: ĉiu distribuita soketo povas esti kapacita, ne revenos pro plena viko.
const RING_CAP: usize = CONN_CNT;

/// Budĝeto de laboroj kaj taskoj traktataj de la laborista fadeno per rondo.
const BUDGET: usize = 32;

/// Simula lineara soketo: ne `Copy`, do ĉe distribuo moviĝas kiel vera priskribilo.
struct MockUnboundSock {
  /// Unika identigilo anstataŭanta dosieran priskribilon.
  fd_id: usize,
}

/// Determina kontraŭflanka adreso derivita de la soketa identigilo.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Vekpoŝo subtenita de senlima kanalo.
///
/// Vekoj senditaj inter dorma rekontrolo kaj suspendiĝo restas en la viko, do
/// la laborista fadeno ne blokiĝos sur jam okazinta sciigo.
#[derive(Clone)]
struct ParkWake {
  /// Veki suspenditan laboristan fadenojn.
  tx: Sender<()>,
}

impl ParkWake {
  /// Krei la ricevilon tenatan de la laborista fadeno kaj la korespondan poŝon.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Krei poŝon por kerno kiu neniam suspendiĝas.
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

/// Lokala taskovekilo kiu rezigas la atendanta fadenojn de suspendiĝo.
struct ThreadWake {
  /// Fadenon blokita en `block_on`.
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

/// Sur la vokanta fadeno gvidi `fut` ĝis finiĝo.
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

/// Por unuopa kerno malplenigi derivitajn laborojn kaj lokajn taskojn, ĝis `stop` metas.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` unue ekzumas vikitajn laborojn, poste sub la plena barilo de la dorma poŝo
    // rekontrolas enirkeston kaj lokan vikon, poste permesas suspendiĝon.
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

/// Sur `SPAWN_CORE` ekzuti `!Send` future-n kaj atendi la rezulton.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // La interna rezulto raportas la vekrezulton de jam enmitaj taskoj; eĉ se bezonas provi veki denove, la manĝilo restas valida.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Du `Rc<Cell>` lokaj variabloj faras la future-n `!Send`; ambaŭ nur
      // estas kreitaj kaj uzataj ĉe la laborista kerno, neniam ĉe la vokanta fadeno.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Liberigi suspenditan laboristan fadenojn, ke ĝiaj cikloj observu la stopsignalon.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Per duopa hazarda elekto distribui simulajn soketojn kaj kontroli ŝarĝliberigon.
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

  // Kerno 0 agas kiel ricevanto: ĉiu soketo per duopa hazarda
  // strategio elektita, kaj moviĝas per la direkta ringo de la celo-kerno.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Ĉiu poŝo malplenigas soketojn senditajn al sia kerno.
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

  // Forlasante akceptitajn soketojn, liberigi ĉiujn gardistojn kaj nuligi la ŝarĝtablon.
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

## Dezajna fono

Superkerna komunikado havas du komunajn manierojn: kompartigi unu globalan vikon, aŭ por ĉiu kerna paro establi sendependan kanalon. Kompartita viko bezas globalan sinkronigon; kiel pli da kernoj, tiel pli da konkuro; sendependa kanalo limigas konkuron al unu kerna paro, sed la loĝeja memoro de `core_cnt²` ringoj povas superi la realan komunikkvanton. `hio_mesh` konservas la senŝlosan proprecon de sendependaj kanaloj, samtempe postigas la loĝejallokacion ĝis la unua skribo: la fiksita kosto estas nur `core_cnt²` ringaj kapoj kaj `core_cnt` vekportoj; la reala kosto kreskas kun aktivaj direktitaj paroj. Inaktivaj kernaj paroj nek allokas loĝejon nek generas kaŝmemorialinean konkuron.

La dorma-ralda dizajno celas la duflankan kostneegalecon. La produktanto por ĉiu mesaĝo ekzumas nur unufoje `light_barrier` kaj unufoje statan legadon; celo en `CORE_RUNNING` aŭ `CORE_NOTIFIED` ne vekas sistemvokojn; la konsumanto ĉe ĉiu suspendiĝo ekzumas nur unufoje `heavy_barrier`, kaj per vikrekontrolo post eniro al dorma stato fermas la perdon de vekvinkelo. Nur produktanto kiu akceptas de `CORE_SLEEPING` al `CORE_PENDING` vokas la fonan vekon; post fona akcepto oni publikigas `CORE_NOTIFIED`; fiasko revenas al `CORE_SLEEPING` kaj poste produktantoj rekomencos tiun vekon. Produktanto kiu renkontas `CORE_PENDING` enprocezan akcepton atendas ĝian fiksiĝon antaŭ decido, do ne aperos rando kie «jam akceptita sed neniam navigita» estus konsiderata kiel jam sciigita. La portoj per kerno sendepende plenigas kaŝmemorialinojn; la sciigo de unu produktanto ne invalidigos la dorman staton de najbaraj kernoj.

Soĉeta lokigo uzas duoblan hazardan elekton: ĉafoje oni legas nur la molaĵajn nombriĝojn de du kernoj kaj elektas la pli malpezan; ne bezonas globalan lokon nek atoman snapŝoton de ĉiuj kernoj. La nombriĝiloj de `CoreLoadTable` estas ĉiuj sendependaj; la elekta rezulto estas nur lokiga indiko, ne sinkroniga punkto; la vera korektajo garantiiĝas de `OwnedConnGuard` – ringplenaĵo, nuligo kaj fermiĝo ĉiuj precize retroiras unufoje okupadon ĉe la detruo de la enverŝilo. La elektora stato restas en la propra kerno kun la pordo; `PowerOfTwo` kaj `RoundRobin` estas de konstanta tempo, `LeastLoaded` faras linean esploron.
