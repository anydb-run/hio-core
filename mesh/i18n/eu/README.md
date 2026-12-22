# hio_mesh

hio exekuzio-uneko nukleoen arteko komunikazio-gerua, memoria partekatuko aniz-nukleoa eta hari lotutako exekuzio-unentzat. Nukleo bikote bakoitzeko SPSC (produkore uniko – kontsumitzaile uniko) norabidetsu kanal bat mantentzen du, nukleo bakoitzeko kanpoko produktoreek konkorrentziazki idatz ditzaketen sarrera-sarrera bat mantentzen du, eta lo-ertziaren bidez nukleoen arteko eztabaida-koordinazioa egiten du.

Kanalen eta sarrera-ontzien gainean hiru azpisistema eskaintzen dira: `SockDispatcher`-ek entzute-aldean jasotako lotu gabeko socketak kargaren arabera nukleoetan banatzen ditu; `SpawnHub`-ek nukleo bakoitzeko sarrera-ontzia sortu eta worker eta client gisa banatzen du, `SpawnClient::spawn_on`-ek `!Send` future bat nukleo zehatz batean exekutatzera bidaltzen du; `Sharded<T>`-k nukleo bakoitzeko `!Send` zerbitzu-instantzia bat mantentzen du hari esklusiboan, eta nukleoen arteko dei-sarrera eskaintzen du. `Sharded`-ek zuzenean erabiltzen ditu zati bakoitzaren barruko `SpawnInbox` eta `WakeSlot` esnatze-tokia, `SpawnHub` edo `WakeMatrix`-tik pasa gabe. Bide hauek jabetza baino ez dute pasatzen, ez dute zeregin-egoera partekatzen.

## Ezaugarri nagusiak

- Banaketa inertsiazko zuzendutako SPSC matrixea: `MeshSpscMatrix::new(core_cnt, ring_cap)` `core_cnt²` `CachePad<LazySpscRing<T>>` buru baino ez ditu banatzen, slot-matrizak lehen idazterakoan banatzen dira. Komunikatzen ez duten zuzendutako bikoteak eta erabili gabe dauden diagonalen ez du slot-memoria erabiltzen. `CachePad` x86_64 eta aarch64 ark 128 byteko alineamenduan dago, ondo dauden zuzendutako bikoteek ez dute cache-lerua elkarrekik erasotzen. Matrixea `!Sync` da, `split` nukleu bakoitzerako bakarreko `CoreEndpoint` ateratzen du; muturra `Send` da baina `!Sync`, ziurtatuz erlo bakoitzak ekoizle-hileta bakarra eta kontsumotzaile-hileta bakarra duela.
- Segmentatutako kutxarik gabeko MPSC sarrera-ontzia: `MpscInbox<T>`-k zuzenean `hio_queue::MpscSeg<T>` gisa gordetzen ditu balioak, lehen kola-sarrera baino lehen ez du esleitzen, trafiko egonkorrak 64 zirrikituko blokeak berrerabiltzen ditu eta bi bloke erreserban mantentzen, eta jada ez du mezu bakoitza kaxan sartzen. Kola-sarreran lehenik `pending_cnt.fetch_add(1, Release)` egiten da eta gero balioa idazten; lozorro-ertzeko berrikusketak ez ditu argitaratzen ari diren elementuak galtzen; `try_pop`-ek atera ondoren `fetch_sub(1, Release)` egiten du, dagoeneko postua hartu baina argitaratu gabeko elementua aurkitzean atzeratu egiten da hutsean ibili beharrean, eta `trim_spare`-k erreserba-blokeak itzul ditzake. `MpscPush<'_, T>` eta `InboxTx<T>` ekoizle-kudeatzaileek `Sync` inplementatzen dute ekoizle anitzek idazketa parteka dezaten, eta `InboxRx<T>`-ek eta `MpscInbox`-ek `InboxWaker` byte bakarreko esnatze-toki blokeorik gabearen bidez `recv_async` eta `drain_async` zero inkestakoak eskaintzen dituzte.
- Lo-ertzia eztabaidatzea: `CoreWakeGate<R>`-k `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` lau egoerarekin bi aldeak koordintzen ditu, egoera-makina `hio_queue::SleepGate` berrabiltzen du, exekutatzailea eta hio osagai besteak berdin Dekker ertzia ixten du. Produktoreak lehen mezua argitaratzen du, `light_barrier` exekutatzen du eta gero egoera irakurten du; soilik `CORE_SLEEPING -> CORE_PENDING` ertz estuek `RemoteWake` deituen du nukleara sartzeko, atzealdeak onartu ondoren `CORE_NOTIFIED` jartzen du. `CORE_PENDING`-en aurkaten produktorea eskaera hori finkatzeko itxaroten du, heldu gabeko eskaera kideratua ez da kide gisa tratatzen; eztabaida-hutsa bada ertzia `CORE_SLEEPING`-ra itzultzen da, hurrengo produktoreak (edo deitzailearen berrizsaiak) eztabaida berrabiltzen du. Kontsumitzaileak `prepare_sleep` lehen lo-egoteran sartzen du (prozesu osoaren idazte-buferraren freskatzea automatikoa du), eta gero ilara berrikusten du, benetan lanik ez dagoenean soilik suspentsioa baimentzen da; suspentsiotik itzulita `finish_sleep` deitzen du. `WakeMatrix<R>`-k nukleo bakoitzeko kate-lerro batzeari lotutako ertz independentzia bat gordetzen du, `new`-rekin egoera independentzia sor daiteke, edo `new_with_state`-rekin exekutatzailearen `CoreState` partekatu dezake.
- `!Send` future baten urruneko exekuzioa: `SpawnClient::spawn_on`-en murrizketak hauek dira: `F: AsyncFnOnce() -> T + Send + 'static` eta `T: Send + 'static`; itxituraren inguruneak eta irteerak harien artekoak izan behar dute, itxurak nukleo helburuan eraikitzen duen futurea `!Send` izan daiteke, eta `Rc`, `Cell`, `RefCell` eduki ditzake. Nukleo helburuak `CoreContext`-en sartu ondoren exekutatzen du itxitura, eta `try_spawn_local` erabiliz planifikatzen du futurea; panic-a harrapatu eta `MeshError::TaskPanicked` bihurtzen da. Emaitza `RemoteJoinHandle<T>` bidez itzultzen da; kudeatzaile hori `hio_queue::Oneshot` balio bakarreko kanal blokeorik gabean oinarritzen da, nukleo helburuak emaitza argitaratzean ez du blokeorik erabiltzen, eta jatorrizko nukleoan, hirugarren nukleo batean edo kanpoko exekutatzaile batean itxaron daiteke; kudeatzailea botatzeak itxarotea soilik kentzen du, ez du zeregina bertan behera uzten. Zeregina lehenik kolan sartzen da eta gero esnatzen; beraz `spawn_on`-ek `(RemoteJoinHandle<T>, Result<()>)` itzultzen du: kanpokoak koloratu ez dela adierazten du soilik, barrukoak kolan sartutako zereginaren esnatze-emaitza ematen du. Esnatzeak huts egiten badu `MeshError::WakeFailed` itzultzen da, zeregina oraindik sarrera-ontzian dago eta kudeatzailea baliozkoa da; deitzaileak `SpawnClient::notify` erabiliz esnatzea berriro saiatu ondoren ohiko moduan await egin dezake kudeatzailea emaitza lortzeko, ez da bidalketa errepikatu behar, eta emaitza ez da galtzen.
- Zati simetrikoen edukiontzia: `Sharded<T>`-k nukleo bakoitzeko `!Send` zerbitzu-instantzia bat eraikitzen du hari esklusiboan; `invoke_on` / `invoke_on_all` / `map_reduce` nukleoen arteko deiak egiten dituzte eta emaitzak biltzen; `stop`-ek lehenik zereginak husten ditu eta gero banan-banan berreskuratzen. `invoke_on`-ek esnatze bakarra bidaltzen du: zeregina zatiaren `SpawnInbox`-ean idatzi ondoren, zatiaren erro-esnatzaileak aldi berean markatzen du Future helburua eta esnatzen du begizta; zatiaren begiztak eta gelditze-seinaleak `WakeSlot` barneko esnatze-toki blokeorik gabe bera partekatzen dute, esnatzaile zaharra ordezkatzean kutxa zaharra erretiro-zerrendan zintzilikatzen da soilik, eta tokia suntsitzean askatzen da. Abiarazte-sarrerak hiru maila ditu: `start_with` unitate-parametroarekin abiarazten da, `start_with_arg`-ek nukleo bakoitzeko parametroa hartzen du, `start_with_enter`-ek gidatzailea eraiki ondoren sarrera-zaindari bat instalatzen du, lan-hariarekin batera irtete arte bizitzen dena eta `init` eta dei guztiak estaltzen dituena; `start_with_enter_tick`-ek zati-exekutatzaileak deitzailearen runtime-aren timer-tick-a erabiltzea ahalbidetzen du. `core_cnt`-ek, `stop`-ek eta `stop_blocking`-ek zati-kopurua eta itxiera asinkronoa edo sinkronoa kontsultatzen dituzte hurrenez hurren.
- Socketen banaketa: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)`-k nukleo-kopurua, eraztun-ahalmena, esnatze-matrizea eta hautatze-politika finkatzen ditu; `split`-ek nukleo bakoitzeko `SockCorePort` bat, partekatutako `Arc<CoreLoadTable>` bat eta `Arc<WakeMatrix<R>>` bat ematen ditu. `CoreLoadTable`-k nukleo bakoitzeko cache-lerroarekin lerrokatutako `AtomicU32` bat du; `SelectPolicy::PowerOfTwo`-k bi irakurketa lasai baino ez ditu egiten eta denbora konstantean hautatzen du helburua, `RoundRobin`-ek ataka pribatuko kurtsorea erabiltzen du, `LeastLoaded`-ek eskaneatze lineala egiten du; ausazko iturria `fastrand::Rng` da, eta hazia deitzaileak ematen du. Banaketa bakoitzean lehenik `OwnedConnGuard::acquire`-k helburuko karga-tokia hartzen du; eraztuna beteta, ezeztatuta edo itxita dagoenean, gutun-azala suntsitzean automatikoki atzeratzen da. Nukleo helburuak `try_recv_from` edo `drain_inbox` bidez lortzen du `AdoptedSock<S>`; socket-a bizirik dagoen bitartean karga-kontagailua mantentzen da, zaindaria askatzean nukleo horren kontagailua bat jaisten da, eta beste konexiorik ez badago zerora iristen da. `dispatch_to`-k zuzenean nukleo zehatzera bidaltzen du, `try_recv_envelope_from`-ek zaindaria duen `SockEnvelope<S>` berreskuratzen du; `new_from_remote_li`-k nukleo bakoitzeko esnatze-kudeatzailearekin zuzenean sortzen du banatzailea, eta `load_table` / `wake_gate` / `has_pending` lan-hariek kontsultatzeko daude.

## Fitxategi-antolaketa

- `src/lib.rs`: moduluen adierazpenak, crate-erradiz berriro esportatzea, crate-mailako dokumentazioa eta global lint murrizketak.
- `src/error.rs`: `MeshError` hutsaren adar guztiak eta `Result<T>` aliasak.
- `src/spsc.rs`: `MeshSpscMatrix` eta nukleu bakoitzerako muturra `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` eta ekoizlearen eskuragai `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` lau-egoerako ertzia eta `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` eta `hio_queue::Oneshot`-en oinarritutako `RemoteJoinHandle`.
- `src/sharded/`: `Sharded<T>` zati simetrikoen edukiontzia, zati bakoitzeko sarrera-ontzia, esnatze-tokia, abiarazte-heltze-keinua, gelditze-seinalea eta lan-hariaren bizi-zikloa barne hartzen ditu; lan-hariaren pila-muga runtime-aren berdina da.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` eta `SelectPolicy`.
- `examples/spawn_dispatch.rs`: urruneko `!Send` etorkizuen exekuzioa eta nukleu-ka socketen banaketaren adibide osoa.

## Erabilera eta interfazea

Honek honako adibide osatu eta exekutzeko berrantzeko da `examples/spawn_dispatch.rs`:

```rust
//! Nukleo lantzailean `!Send` future-a exekutatu, eta socketak mesh nukleoetan banatu.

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

/// Urrunetik sortutako nukleo lantzailea hartu.
const SPAWN_CORE: usize = 0;

/// Banatzaileari emango diren socketen kopurua.
const CONN_CNT: usize = 16;

/// Banatzaileak estutzen dituen nukleoen kopurua.
const CORE_CNT: usize = 3;

/// Zirrindu-kapazitatea: banatutako socket bakoitza kontsidera dezake, ez da atzeratzen ilara betean.
const RING_CAP: usize = CONN_CNT;

/// Lankide hariko boronoko eginkizun eta zeregin aurrekontua.
const BUDGET: usize = 32;

/// Socket lineala simulatu: ez da `Copy`, beraz banatzean benetako deskribatzaile bezala mugitzen da.
struct MockUnboundSock {
  /// Fitxategi-deskribatzailearen ordezko identifikatzaile bakarra.
  fd_id: usize,
}

/// Socket-en identifikatzailean oinarritutako kide-helbide deterministikoa.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Muga gabeko kanalak eusteko eztabaida-eskuia.
///
/// Lo-berrikuspena eta suspentsioaren artean bidalitako eztabaida ilaran geratzen da, beraz
/// lankide haria ez da jada gertatu den jakinarazpenean blokeatzen.
#[derive(Clone)]
struct ParkWake {
  /// Suspentatutako lankide haria eztabaidatu.
  tx: Sender<()>,
}

impl ParkWake {
  /// Lankide hariak mantentzen dituen jaso aldea eta eskua dagokina sortu.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Inoiz suspentatu ez den nukleorako eskua sortu.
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

/// Itxaron-hariaren suspentsioa kenduzeko zeregin lokalaren eztabaidatzailea.
struct ThreadWake {
  /// `block_on`-en blokeatutako haria.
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

/// `fut` deitzailean harian gidatu osatu arte.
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

/// Nukleo bakar baterako, sortutako eginkizunak eta zeregin lokalak huts egin `stop` ezarri arte.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step`-k lehen ilaran dauden eginkizunak exekutatzen ditu, gero lo-atarraren hesi ospean
    // sarrera-sarreraa eta ilara lokala berrikusitzen ditu, eta ondoren suspentsioa baimentzen du.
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

/// `SPAWN_CORE`-n `!Send` future-a exekutatu eta emaitzaren zain egon.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Barruko emaitzak kolan sartutako zereginaren esnatze-emaitza ematen du; esnatzea berriro saiatu behar bada ere, kudeatzaileak balio du.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Bi `Rc<Cell>` aldagai lokalek future hau `!Send` bihurtzen dute; biak soilik
      // nukleo lantzailean sortu eta erabiltzen dira, inoiz deitzeko harian ez.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Suspentatutako lankide haria askatu, bere zirkuluak stop banderak bereiz dezan.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Aukeraketa ausazko koadratilez socket simulatuak banatu, eta karga askapena egiaztatu.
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

  // Nukleo 0-ak onartzaile gisa aritzen da: socket bakoitza aukeraketa ausazko
  // politikak aukeratzen du, eta nukleo helburuaren zirrindu norabidetsuan mugitzen da.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Porto bakoitzak bere nukleo helbururako socketak huts egiten ditu.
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

  // Onartutako socket-a botatzean zaindari guztiak askatzen dira, eta karga taula zerotan jartzen da.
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

## Diseinu-historia

Nukleoen arteko komunikazioan bi bide ohikoak daude: ilara globala partekatzea, edo nukleo bikote bakoitzeko kanal independentziak ezartzea. Ilar partekatua sinkronizazio globala behar du, nukleoz gehiago konpetizio gogorragoa; kanal independenteek konpetizioa nukleo bikote batera mugatzen dute, baina `core_cnt²` zirriñen slot memoria benetako komunikazio bolumenaren gainetik igo liteke. `hio_mesh`-k kanal independenteen blokeo gabeko ezaugarria mantentzen du, slot banaketa lehen idazketarako atzeratuz: koste finkoa `core_cnt²` zirriñu-buruak eta `core_cnt` eztabaida-aterriak soilik, benetako kostea aktibo dauden norabidetsu bikoteek handitzen du. Inaktibo dauden nukleo bikoteek ez dute slot banatzen, ezta cache lerro konpetziorik eragiten.

Lo-ertzien diseinua bi aldeetako kostu asimetrikoari zuzenduta dago. Produktoreak mezu bakoitzeko `light_barrier` bat eta egoera irakurketa bat soilik exekutatzen ditu, `CORE_RUNNING` edo `CORE_NOTIFIED` helburuak ez du sistemaren deirik pizten; kontsumitzaileak suspentsio bakoitzeko `heavy_barrier` bat soilik exekutatzen du, eta lo-egoerara sartu ondorengo ilararen berrikuspenarekin izentzatze galduko leihoa ixten du. `CORE_SLEEPING`-tik `CORE_PENDING`-ra eskaera egiten duen produktorea soilik deitzen du atzealdearen izentzatzailea, atzealdeak onartu ondoren `CORE_NOTIFIED` argitaratzen du; hutsa bada, `CORE_SLEEPING`-ra itzultzen da, hurrengo produktoreen jakinarazpenek izentzatzea hau berriro abiarazten dute. `CORE_PENDING`-eko eskaera epean dagoena topatzen duen produktorea finkatzeko itxaroten du, gero erabakitzeko; beraz ez da gertatzen «eskaera egin baina inoiz ez da helarazi» ertzirik jakinarazita bezala tratatzea. Ateriak nukleo bakoitzeko cache-lerro independente batean beteta daude; produktore baten jakinarazpenak ez du nukleo adosmagoko lo-egoera baliogabetzen.

Socketen kokapenak bigarren-mailako aukerazpen ausardetsua erabiltzen du: aldiz bakoitzean nukleu bi baino ez dira irakurketa lausoak egiten eta arinena aukeratzen da, ez du global lock behar, ez nukleu guztien atomiko-snap behar ere. `CoreLoadTable` zenbailuak bakoitzak independentea dira, aukeratzeko emaitza kokapen-oharra baino ez da, ez sinkronizazio-puntua; zuzentasun benetakoa `OwnedConnGuard` ziurtatzen du, erlo betea, bertik bektua eta itxiera buztia desagerterakoan zehaztasunarekin itzultzen dira okupazioa. Aukeratzeko egoera portaren ondoan nukleu-lokalean geratzen da, `PowerOfTwo` eta `RoundRobin` uneko denbora dute, `LeastLoaded` lineal-ekoskera.
