# hio_mesh

Tebeqeya ragihandina nav-navokî ya demxaneya hio, ji bo pircarokên bîra hevpar û demxaneya girêdayî têlan. Ew ji bo her cotek navokan kanaleke arastekirî ya yek-hilberîner-yek-xerîkar diparêze, ji bo her navokê qutiyeke têketinê ya ku hilberînerên derveyî dikarin bi hevdemî tê de binivîsin diparêze, û bi qiraxa xewê hişyarkirina nav-navokî hevrêz dike.

Li ser kanal û inboxan sê pergalên jêrîn tên pêşkêşkirin: `SockDispatcher` soketên ne-vegirêdayî yên ji aliyê guhdarîkirinê ve tên wergirtin, li gorî barkirinê di navbera hemû corean de belav dike; `SpawnHub` li gorî her coreyê inboxek ava dike û wê dabeşî worker û client dike, `SpawnClient::spawn_on` jî futureên `!Send` dişîne coreyeke diyarkirî da ku bê pêkanîn; `Sharded<T>` ji bo her coreyê di threada xwe ya taybet de nimûneyeke xizmeta `!Send` diparêze û rêya bangkirina di navbera corean de pêşkêş dike. `Sharded` rasterast `SpawnInbox` û WakeSlot-a di hundirê her parçeyê de bi kar tîne, bêyî ku ji `SpawnHub` an `WakeMatrix` re derbas bibe. Hemû van rêyan tenê xwedîtiyê derbas dikin û rewşa taskan parve nakin.

## Taybetmendiyên sereke

- Matriksa SPSC ya yekreşî ya xwezê-destnîşankirî: `MeshSpscMatrix::new(core_cnt, ring_cap)` tenê `core_cnt²` serekan `CachePad<LazySpscRing<T>>` destnîşan dike, rêza cihan tenê dema nivîsana yekem destnîşan dibe. Cotên yekreşî yên ne-wehêşandî û şûnîyên ne-bikaranî cihê bîranînê nagirin. `CachePad` li ser x86_64 û aarch64 li gorî 128 bayt rêz dibe, cotên yekreşî yên nêzîk hev ji rêza kachê re raket nakin. Matriks `!Sync` e, `split` ji bo her coreê `CoreEndpoint`ekê yekta vedike; dawiyê rêyê `Send` e lê `!Sync` e, û garantî dike ku her heringe tenê yek threada hêberê û yek threada xwendarê hebe.
- Inboxa MPSC ya parçebandî û bê-quti: `MpscInbox<T>` nirxan rasterast bi `hio_queue::MpscSeg<T>` diparêze; berî ku cara yekem bikeve queueyê, ti veqetandin çênabe. Di bin herikîna stabîl de, blokkên 64 slotan ji nû ve tên bikaranîn û du blokkên rezervkirî tên parastin, ji ber vê yekê êdî ji bo her peyamekê quti nayê çêkirin. Dema ketina queueyê, pêşî `pending_cnt.fetch_add(1, Release)` tê kirin û paşê nirx tê nivîsandin; ji ber vê yekê, kontrolkirina dubare ya li ser sînorê xewê hêmanên ku niha tên belavkirin ji bîr nake. Piştî ku `try_pop` nirx derdixe, `fetch_sub(1, Release)` tê kirin; dema hêmanek ku cihê wê hatiye girtin lê hîn nehatiye belavkirin tê dîtin, paşve diçe û li şûna vala dizivire. `trim_spare` dikare blokkên rezervkirî vegerîne. Destên hilberîner `MpscPush<'_, T>` û `InboxTx<T>` `Sync` pêk tînin da ku gelek hilberîner bi hev re binivîsin; `InboxRx<T>` û `MpscInbox` bi rêya WakeSlot-a yek-byteyî û bêqefl `InboxWaker`, `recv_async` û `drain_async`-a bê-pollê pêşkêş dikin.
- Hişyarkirina qiraxa xewê: `CoreWakeGate<R>` bi çar rejîmên `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` her du aliyan hevrêz dike, makîneya rejîmê `hio_queue::SleepGate` ji nû ve bikar tîne, û bi cîbicîker û pêkhateyên din ên hio re heman qiraxa Dekker digire. Hilberîner pêşî peyamê weşan dike, piştî pêkanîna `light_barrier` rejîmê dixwîne; tenê ev qiraxa teng a `CORE_SLEEPING -> CORE_PENDING` `RemoteWake` gazî dike da ku bikeve nav kernel, piştî qebûla paşve `CORE_NOTIFIED` tê danîn. Hilberînerê ku rastî `CORE_PENDING` tê li benda qerara vê destnîşanê disekine, daxwaza negotî wek agahdarkirî nayê hesibandin; heke hişyarkirin têk çû qirax tê vegerandin `CORE_SLEEPING`, hilberînerê paşê (an jî bangehê dîsa diceribîne) wê ji nû ve hişyarkirinê dest pê dike. Xerîkar `prepare_sleep` pêşî dikeve rewşa xewê (ev erk bi xwe nûvekirina tampona nivîsê ya tevahiya prosesê tîne), paşê rêzê ji nû ve saxt dike, tenê dema bi rastî kar tune destûrê rawestanê dide; piştî vegera rawestanê `finish_sleep` gazî dike. `WakeMatrix<R>` ji bo her navokê dergeheke serbixwe ya hevrêzkirî bi xeta kaşê diparêze, dikare bi `new` rewşa serbixwe ava bike, an jî bi `new_with_state` `CoreState` ya cîbicîker parve bike.
- Pêkanîna dûr a futureên `!Send`: Şertên `SpawnClient::spawn_on` ew in ku `F: AsyncFnOnce() -> T + Send + 'static` û `T: Send + 'static` bin; hawîrdora closureê û derketina wê divê di navbera threadan de derbas bibin. Futurea ku closure li ser coreya hedefê ava dike dikare `!Send` be û `Rc`, `Cell` an `RefCell` bi xwe re hilgire. Piştî ku threada hedefê dikeve `CoreContext`ê, closure tê pêkanîn û future bi `try_spawn_local` tê plankirin; panic tê girtin û vediguhere `MeshError::TaskPanicked`. Encam bi `RemoteJoinHandle<T>` tê vegerandin. Ev handle li ser kanala yek-nirxî ya bêqefl `hio_queue::Oneshot` ava bûye: dema coreya hedefê encam belav dike, qefl nakeve; li coreya orîjînal, coreya sêyem an jî di executeurê derveyî de tê bendewarîkirin. Avêtina handleyê tenê bendewariyê betal dike, ne ku taskê betal bike. Task pêşî dikeve queueyê û paşê tê hişyarkirin; ji ber vê yekê `spawn_on` `(RemoteJoinHandle<T>, Result<()>)` vedigerîne: qata derve tenê nîşan dide ku task hîn neketiye queueyê, lê qata hundir encama hişyarkirina taska ku ketiye queueyê radigihîne. Dema hişyarkirin têk diçe, `MeshError::WakeFailed` tê vegerandin; task hîn jî di inboxê de dimîne û handle hîn jî derbasdar e. Alîyê bangker dikare bi `SpawnClient::notify` hişyarkirinê ji nû ve biceribîne û paşê handleyê wekî asayî await bike da ku encam bistîne; ne hewce ye ku task ji nû ve were şandin û encam jî winda nabe.
- Konteynira parçebandî ya sîmetrîk: `Sharded<T>` ji bo her coreyê di threada xwe ya taybet de nimûneyeke xizmeta `!Send` ava dike. `invoke_on` / `invoke_on_all` / `map_reduce` bangkirinên di navbera corean de pêk tînin û encaman kom dikin; `stop` pêşî taskan vala dike û paşê wan yek bi yek vedigire. `invoke_on` tenê carekê hişyarkirinê dişîne: piştî ku task dikeve `SpawnInbox`-a wê parçeyê, hişyarkerê sereke yê parçeyê di heman demê de Future-a hedefê nîşan dike û loopê hişyark dike. Loopa parçeyê û nîşana rawestandinê heman WakeSlot-a hundirîn a bêqefl parve dikin; dema hişyarkerê kevn tê guhertin, tenê qutiya kevn tê daliqandin li lîsteya betlaneyan û piştî ku slot tê xilas kirin tê berdan. Rêya destpêkê sê astan heye: `start_with` bi parametreya yekîneyê dest pê dike, `start_with_arg` parametreyên her coreyê wergire, û `start_with_enter` piştî ku driver ava bû, parêzgerekî ketinê saz dike ku heta derketinê bi threada kar re dimîne û `init` û hemû bangkirinan digire xwe de; `start_with_enter_tick` dihêle executeurê parçeyê pîvana demjimêrê ya dema pêkanîna bangker bi kar bîne. `core_cnt`, `stop` û `stop_blocking` bi rêzê hejmara parçeyan û girtina asînkron an senkron dipirsin.
- Belavkirina soketan: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` hejmara corean, kapasîteya ringê, matrîsa hişyarkirinê û stratejiya hilbijartinê sabît dike. `split` ji bo her coreyê `SockCorePort`ek, `Arc<CoreLoadTable>`eke parvekirî û `Arc<WakeMatrix<R>>`ek dide. `CoreLoadTable` ji bo her coreyê `AtomicU32`eke li ser xeta cacheyê hevdengkirî dihewîne; `SelectPolicy::PowerOfTwo` tenê du xwendinên relaxed dike û di dema sabît de hedef hilbijêre, `RoundRobin` counterên taybet ên portan bi kar tîne, û `LeastLoaded` bi awayê xêzî vedikole. Çavkaniya tesadufî `fastrand::Rng` e û tomarkirina wê ji aliyê bangker ve tê dayîn. Di her belavkirinê de pêşî `OwnedConnGuard::acquire` cihê barkirinê yê hedefê dagire; dema ring tijî be, kar bêbandor bibe an jî were girtin, ev dagirîn bi xilasbûna envelopê xweber tê vegerandin. Coreya hedefê bi `try_recv_from` an `drain_inbox` `AdoptedSock<S>` distîne. Dema soket heye, jimartina barkirinê tê parastin; piştî ku parêzger tê berdan, jimartina wê coreyê bi yek kêm dibe û heke tu girêdanên din nemînin, dibe sifir. `dispatch_to` rasterast li coreyeke diyarkirî dişîne, `try_recv_envelope_from` jî `SockEnvelope<S>`-a bi parêzger re vedigire; `new_from_remote_li` bi destên hişyarkirinê yên her coreyê rasterast dispatcherek ava dike, û `load_table` / `wake_gate` / `has_pending` ji bo threadên kar rêya pirsînê pêşkêş dikin.

## Sazkirina pelan

- `src/lib.rs`: daxwazên modulan, derxistin-dubareya kokê crateê, belgekirina asta crateê û sînorkirinên lint-a giştî.
- `src/error.rs`: her şûbeke mecbûrê `MeshError` û navguyînê `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` û dawiyê rêyê ya her coreê `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` û destxweşa hêberê `MpscPush`.
- `src/wake.rs`: qiraxa çar-rejîm a `CoreWakeGate` û `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` û `RemoteJoinHandle` a li ser bingehê `hio_queue::Oneshot`.
- `src/sharded/`: Konteynira parçebandî ya sîmetrîk `Sharded<T>`; di hundirê wê de inboxa her parçeyê, WakeSlot, handshake-a destpêkê, nîşana rawestandinê û jiyana threadên kar hene. Sînorê jêrîn ê stacka threada kar bi ya dema pêkanînê re yek e.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` û `SelectPolicy`.
- `examples/spawn_dispatch.rs`: nîşandana tevahî ya serkirina futurên `!Send` yên dûr û belavkirina soketan li gorî corean.

## Bikaranîn û navrû

Mînakê jêrîn yê tevahî û pêkanîn-dibê li `examples/spawn_dispatch.rs` tê veqetandin:

```rust
//! Di navoka kar de pêşeroja `!Send` bimeşîne, û soketan di nav navokên mesh de belav bike.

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

/// Navoka kar a ku wedestê dûr werdigire.
const SPAWN_CORE: usize = 0;

/// Hejmara soketan ku ji belavker re têne dayîn.
const CONN_CNT: usize = 16;

/// Hejmara navokên ku belavker dihewîne.
const CORE_CNT: usize = 3;

/// Kapasîteya xelekê: her soketek belavkirî dikare were hilanîn, ji ber dagirtina rêzê venagere.
const RING_CAP: usize = CONN_CNT;

/// Budceya kar û peywiran ji bo her dora têla kar.
const BUDGET: usize = 32;

/// Soketa xêzkî ya simulasyonê: ne `Copy` ye, ji ber vê yekê dema belavkirinê wek danasînera rastîn tê guhastin.
struct MockUnboundSock {
  /// Nasnameya yekta ya ku cihê danasînera pelê digire.
  fd_id: usize,
}

/// Navnîşana beramber a diyarkirî ya ku ji nasnameya soketê hatiye dîtin.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Destpêka hişyarkirinê ya ku bi kanala bêsînor ve tê piştgirîkirin.
///
/// Hişyarkirina ku di navbera ji nû ve lêhûrbûna xewê û rawestanê de tê berdan di rêzê de dimîne, ji ber vê yekê
/// têla kar li ser agahdariya ku berê çêbûye asteng nabe.
#[derive(Clone)]
struct ParkWake {
  /// Têla kar a rawestî hişyar dike.
  tx: Sender<()>,
}

impl ParkWake {
  /// Dawiya wergirtinê ya ku têla kar dihêle û destpêka têkildar çêdike.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Ji bo navokên ku qet ranewestin destpêkan çêdike.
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

/// Hişyarkerê peywira herêmî ya ku rawestana têla bendewar radike.
struct ThreadWake {
  /// Têla ku di `block_on` de asteng maye.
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

/// `fut` li ser têla bangan heta temamê bibe meşîne.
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

/// Ji bo navokekê karên dervberber û peywirên herêmî vala dike, heta `stop` were danîn.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` pêşî karên di rêzê de bimeşîne, paşê di bin mankera tevahî ya dergehê xewê de
    // qutiya têketinê û rêza herêmî ji nû ve lêbihûre, paşê tenê destûrê rawestanê bide.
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

/// Li ser `SPAWN_CORE` pêşeroja `!Send` bimeşîne û li benda encamê bisekine.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Encama qata hundirîn encama hişyarkirina taska ku ketiye queueyê radigihîne; heke pêdivî bi dubarekirina hişyarkirinê jî hebe, handle hîn jî derbasdar e.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Du guherbarên herêmî yên `Rc<Cell>` dikin ku ev pêşeroj `!Send` be; herdsal jî tenê li
      // navoka kar tên afirandin û bikaranîn, qet ne li têla bangan.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Têla kar a rawestî berde da ku xeleka wê nîşana sekinînê bibîne.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Bi hilbijartina tesadufî ya ducarî soketên simulasyonê belav dike, û berdana barkêşiyê kontrol dike.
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

  // Navoka 0 wek wergir tevdigere: her soket bi ducarî ya tesadufî
  // stratejî hat hilbijartin, û bi xeleka arastekirî ya navoka armanc ve diçe.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Her port soketên ku ji bo navoka xwe têne şandin vala dike.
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

  // Soketên hatine wergirtin avêtin hemû parêzgehan serbest berdid e, û tabloya barkêşiyê tîne sifirê.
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

## Paşxaneya sêwirandinê

Ji bo ragihandina nav-navokî du awayên gelemperî hene: parvekirina yek rêza gerdûnî, an jî avakirina kanalên serbixwe ji bo her cotek navokan. Rêza parvekirî hevdengkirineke gerdûnî pêwîst dike, çiqas navok zêde bibin nakokî girtir dibe; kanalên serbixwe nakokiyê di nav cotek navokan de sînordar dikin, lê bîra xanî ya `core_cnt²` xelekan dibe ku zêdetirî qebareya ragihandina rastîn be. `hio_mesh` nermahiyên bê-kilit ên kanalên serbixwe diparêze, di heman demê de veqetandina xaniyan dixîne beriya nivîsîna yekem: lêçûna sabit tenê `core_cnt²` serîyên xelekê û `core_cnt` dergehên hişyarkirinê ne, lêçûna rastîn bi cotên çalak ên arastekirî re mezin dibe. Cotekên navokên vala ne cîh veqetînin û ne jî pêşbazîya xeta kaşê çêdikin.

Sêwirana qiraxa xewê li hember nelihevhatina lêçûna her du aliyan tê. Hilberîner li ser her peyamê tenê carekê `light_barrier` û carekê xwendina rejîmê pêk tîne, armancên `CORE_RUNNING` an `CORE_NOTIFIED` gazîkirina pergalê naçêlînin; xerîkar her cara rawestanê tenê carekê `heavy_barrier` pêk tîne, û bi ji nû ve saxtina rêzê piştî ketina rewşa xewê pencereya hişyarkirina windabûyî digire. Tenê hilberînerê ku ji `CORE_SLEEPING` derbasî `CORE_PENDING` dibe aliyê paşve gazî dike ku hişyar bike, piştî qebûla paşve `CORE_NOTIFIED` tê weşandin; dema têk çû, vedigere `CORE_SLEEPING`, agahdariya hilberînerên paşê vê hişyarkirinê ji nû ve dide dest pê kirin. Hilberînerê ku rastî danûstendina berdest a `CORE_PENDING` tê li benda qerara wê disekine, ji ber vê yekê qiraxa "hatiye hesibandin lê qet nehatiye gihandin" wek agahdarkirî nayê dîtin. Dergeh li gorî navokê serbixwe xeta kaşê tije dike, agahdariya yek hilberîner rewşa xewê ya navokên cîran betal nake.

Danîna soketan hilbijartina du-carî ya rasthatinî bikar tîne: her carî tenê hejmarên rawestî yên du corean dixwîne û yê sivûtir dihilbijêre, girtina navxweyî hewce nake, wêneya atomî ya hemû corean jî hewce nake. Hejmarên `CoreLoadTable` serbixwe ne, encama hilbijartinê tenê nîşandana danînê ye ne xala hevkirinîyê; rastîya rastîn ji alî `OwnedConnGuard` ve garantî tê, heringeya tije, betalkirin û girtin hemû dema tunebûna perçeyê yek dagirkirinê bi rastî bagerînin. Rewşa hilbijêrê bi perçeyê li ser vê coreê dimîne, `PowerOfTwo` û `RoundRobin` dema sabît in, `LeastLoaded` lêgerîna xêzikî ye.
