# hio_mesh

Haen gyfathrebu rhwng-gro amod rhedeg hio, ar gyfer amodau rhedeg lluosg-chn storfledd rhannol a llinynnau rhwymeiddiedig. Ar gyfer pob pâr o gro mae'n cynnal sianel unrychiol un-gynhyrchydd-un-defnyddiwr; ar gyfer pob craidd mae'n cynnal mewnblên lle gall cynhyrchwyr allanol ysgrifennu'n gyfnewidol; ac mae'n defnyddio ymyl gwedd i gysoni gadael rhwng-gro.

Ar ben y sianel a'r blwch derbyn, darperir tri is-system: mae `SockDispatcher` yn dosbarthu socedau heb eu rhwymo a dderbynnir ar yr ochr wrando i'r craiddau yn ôl y llwyth; mae `SpawnHub` yn creu blwch derbyn ar gyfer pob craidd ac yn ei rannu'n weithwyr a chleientiaid, ac mae `SpawnClient::spawn_on` yn anfon dyfodol `!Send` i'w weithredu ar y craidd penodol; mae `Sharded<T>` yn dal enghraifft o wasanaeth `!Send` ar gyfer pob craidd ar edau bwrpasol, ac yn darparu man cychwyn ar gyfer galwadau traws-graidd. Mae `Sharded` yn defnyddio'n uniongyrchol `SpawnInbox` a'r slot deffro `WakeSlot` o fewn pob darn, heb fynd drwy `SpawnHub` na `WakeMatrix`. Nid yw'r llwybrau hyn ond yn trosglwyddo perchnogaeth, heb rannu cyflwr y tasgau.

## Pwnciau craidd

- Matrics SPSC cyfeiriadol â dosbarthiad oedi: `MeshSpscMatrix::new(core_cnt, ring_cap)` dim ond yn dosbarthu `core_cnt²` pennau `CachePad<LazySpscRing<T>>`, ac mae'r arae safleddau'n cael ei ddatblygu ar y gynta ysgrifeniad. Nid yw pâr cyfeiriedig heb gyfathëbu na'r diagoel heb ei ddefnyddio'n cymryd cofnod safleddau. Mae `CachePad` wedi'i alinio i 128 beit ar x86_64 a aarch64, felly nid yw pâr cyfeiriedig cyfagos yn gystadleuo am liniau cach. Mae'r matrics yn `!Sync`; mae `split` yn torri `CoreEndpoint` unigol ar gyfer pob craidd. Mae'r pennod yn `Send` ond `!Sync`, gan sicrhau bod un ffyn cynhyrchu a un ffyn ddefnyddio ar bob cylch.
- Blwch derbyn MPSC wedi'i segmentu heb flwch: mae `MpscInbox<T>` yn cadw gwerthoedd yn uniongyrchol gyda `hio_queue::MpscSeg<T>`, heb neilltuo cyn y tro cyntaf i'r garfan; o dan lif sefydlog, mae'n ail-ddefnyddio blociau 64 slot ac yn cadw dau floc sbâr, ac nid yw'n pecynnu pob neges ar wahân mwyach. Wrth ychwanegu at y garfan, mae'n gyntaf `pending_cnt.fetch_add(1, Release)` ac yna'n ysgrifennu'r gwerth; ni fydd ail-archwiliad ar ymyl cysgu yn methu ag elfennau sy'n cael eu cyhoeddi; ar ôl i `try_pop` dynnu allan, mae'n `fetch_sub(1, Release)`; pan ddaw o hyd i elfen wedi'i chadw heb ei chyhoeddi, mae'n cilio'n ôl yn hytrach na throelli'n wag; gall `trim_spare` ddychwelyd blociau sbâr. Mae'r deilweddau cynhyrchydd `MpscPush<'_, T>` ac `InboxTx<T>` yn gweithredu `Sync` i gefnogi ysgrifennu a rennir gan luosog o gynhyrchwyr; mae `InboxRx<T>` a `MpscInbox` yn darparu `recv_async` a `drain_async` heb arolwg drwy slot deffro un-baith heb glo `InboxWaker`.
- Gadael ymyl gwedd: mae `CoreWakeGate<R>` yn cysoni'r ddwy ochr drwy bedwar cyfluniad: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; mae'r peiriant cyfluniad yn ailddefnyddio `hio_queue::SleepGate`, gan achlos ymyl Dekker yr un fath â'r gweithredydd a chydrannau hio eraill. Mae cynhyrchwyr yn gyntaf yn cyhoeddi neges, yn gwirio'r cyfluniad ar ôl `light_barrier`; dim ond yr ymyl cul `CORE_SLEEPING -> CORE_PENDING` sy'n galw `RemoteWake` i fewn i'r cern, ac mae `CORE_NOTIFIED` yn cael ei osod ar ôl i'r cefndir gael ei dderbyn. Mae cynhyrchwyr sy'n cwrwd â `CORE_PENDING` yn aros am y hawliad hwnnw i sefydlu, heb drin hawliad heb ei gyrraedd fel cyfarwyddiad; os mae gadael yn methu, mae'r ymyl yn cael ei ddychwelyd i `CORE_SLEEPING`, ac mae'r cynhyrchydd nesaf (neu ailgymeriad gan y galwr) yn adgyrchu'r gadael. Mae defnyddiwr `prepare_sleep` yn cyntaf yn mynd i gyfluniad gwedd (mae'r gweithred hon yn cynnwys adnewyddu bwerfwr ysgrifennu proses lawn), yna yn ailgwirio'r ci, ac dim ond pan nad oes gwaith mewn gwirionedd y gellir cynnal; ar ôl dychwelyd o'r cynnal, mae `finish_sleep` yn cael ei alw. Mae `WakeMatrix<R>` yn cadw porth ar wahân ar gyfer pob craidd, wedi'i alinio â llinell bwerfwr, a gellir ei sefydlu'n annibynnol drwy `new`, neu rhannu `CoreState` y gweithredydd drwy `new_with_state`.
- Gweithredu dyfodol `!Send` o bell: cyfyngiadau `SpawnClient::spawn_on` yw `F: AsyncFnOnce() -> T + Send + 'static` a `T: Send + 'static`; mae angen i amgylchedd a allbwn y clo groesi edafedd, a gall y dyfodol a adeiladir gan y clo o fewn y craidd targed fod yn `!Send`, gan ddal `Rc`, `Cell`, `RefCell`. Ar ôl i edau fynd i mewn i `CoreContext`, mae'r craidd targed yn gweithredu'r clo ac yn trefnu'r dyfodol â `try_spawn_local`; caiff panic ei ddal a'i drawsnewid yn `MeshError::TaskPanicked`. Dychwelir y canlyniad drwy `RemoteJoinHandle<T>`, sydd yn seiliedig ar sianel un gwerth heb glo `hio_queue::Oneshot`; nid yw'r craidd targed yn cymryd clo wrth gyhoeddi'r canlyniad, a gellir aros ar y craidd gwreiddiol, ar drydydd craidd neu mewn gweithredydd allanol; nid yw gollwng y deilwedd ond yn datgysylltu'r aros, nid yw'n canslo'r dasg. Caiff y dasg ei rhoi yn y garfan yn gyntaf ac yna ei deffro, felly mae `spawn_on` yn dychwelyd `(RemoteJoinHandle<T>, Result<()>)`: dim ond nad yw'r dasg wedi'i rhoi yn y garfan y mae'r haen allanol yn ei nodi, tra bo'r haen fewnol yn adrodd canlyniad deffro'r dasg a roddwyd yn y garfan. Os methir y deffro, dychwelir `MeshError::WakeFailed`; mae'r dasg yn dal yn y blwch derbyn ac mae'r deilwedd yn dal yn ddilys; ar ôl i'r galwr ailgeisio'r deffro gyda `SpawnClient::notify`, gall aros ar y deilwedd fel arfer i gael y canlyniad, heb angen ei hanfon eto, ac ni fydd y canlyniad yn cael ei golli.
- Cynhwysydd darnau cymesur: mae `Sharded<T>` yn adeiladu enghraifft o wasanaeth `!Send` ar gyfer pob craidd ar edau bwrpasol; mae `invoke_on` / `invoke_on_all` / `map_reduce` yn galw ar draws craiddau ac yn casglu canlyniadau, tra bo `stop` yn gwagio'r tasgau yn gyntaf ac yna'n adfer pob un yn ei dro. Dim ond un deffroad y mae `invoke_on` yn ei anfon: ar ôl i'r dasg gael ei hysgrifennu i `SpawnInbox` y darn hwnnw, mae ysgogwr gwraidd y darn ei hun yn nodi'r Future targed ac yn deffro'r ddolen ar yr un pryd; mae dolen y darn a'r signal stopio yn rhannu'r un slot deffro mewnol heb glo `WakeSlot`; wrth ddisodli'r hen ysgogwr, dim ond hongian yr hen flwch ar y rhestr ymddeol y mae'n ei wneud, gan aros nes i'r slot gael ei ddinistrio cyn rhyddhau. Mae'r man cychwyn ar dair lefel: mae `start_with` yn cychwyn gyda pharamedr uned, mae `start_with_arg` yn derbyn paramedrau pob craidd, ac mae `start_with_enter` yn gosod gwyliwr mynediad ar ôl i'r gyriant gael ei sefydlu, sy'n para gyda'r edau gwaith hyd at ymadael, gan gwmpasu `init` a'r holl alwadau; mae `start_with_enter_tick` yn gwneud i weithredydd y darn ddefnyddio graddfa amser y galwr. Mae `core_cnt`, `stop` a `stop_blocking` yn holi nifer y darnau a'r cau async neu sync yn y drefn honno.
- Dosbarthu socedau: mae `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` yn pennu nifer y craiddau, capasiti'r cylch, y matrics deffro a'r polisi dewis; mae `split` yn rhoi `SockCorePort` ar gyfer pob craidd, ynghyd ag `Arc<CoreLoadTable>` a `Arc<WakeMatrix<R>>` a rennir. Mae `CoreLoadTable` yn cynnwys `AtomicU32` wedi'i alinio i linell storfa ar gyfer pob craidd; nid yw `SelectPolicy::PowerOfTwo` ond yn gwneud dau ddarlleniad llac ac yn dewis y targed mewn amser cyson; mae `RoundRobin` yn defnyddio cyrchwr preifat y porth; mae `LeastLoaded` yn sganio'n llinol; y ffynhonnell hap yw `fastrand::Rng`, a'r had a roddir gan y galwr. Ar bob dosbarthiad, mae `OwnedConnGuard::acquire` yn meddiannu slot llwyth y targed yn gyntaf; pan fo'r cylch yn llawn, pan gansloir neu pan gaiff ei gau, mae'n cael ei adfer yn awtomatig wrth i'r amlen gael ei dinistrio. Mae'r craidd targed yn cael `AdoptedSock<S>` drwy `try_recv_from` neu `drain_inbox`; mae'r cyfrif llwyth yn parhau tra bo'r soced yn fyw, ac ar ôl i'r gwyliwr gael ei ryddhau, mae'n tynnu un o gyfrif y craidd hwnnw, gan ddychwelyd i sero pan nad oes cysylltiadau eraill. Mae `dispatch_to` yn anfon yn uniongyrchol i'r craidd penodol; mae `try_recv_envelope_from` yn adfer `SockEnvelope<S>` gyda'i wyliwr; mae `new_from_remote_li` yn adeiladu dosbarthwr yn uniongyrchol gyda deilwedd deffro pob craidd, tra bo `load_table` / `wake_gate` / `has_pending` ar gael i edafedd gwaith holi.

## Trefn ffeiliau

- `src/lib.rs`: cyhoeddiadau modwlau, ail-ecseniadau safbwynt cronfa, dogfennaeth lefel cronfa a chydlynniant lint byd-eang.
- `src/error.rs`: gweithrediadau methiant `MeshError` a alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` a phennod craidd `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` a llwybr cynhyrchu `MpscPush`.
- `src/wake.rs`: ymyl pedwar-chyfluniad `CoreWakeGate` a `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` a `RemoteJoinHandle` a seiliodd ar `hio_queue::Oneshot`.
- `src/sharded/`: cynhwysydd darnau cymesur `Sharded<T>`, sy'n cynnwys blwch derbyn, slot deffro, cydlawenhad cychwyn, signal stopio a chylchred bywyd edau gwaith ar gyfer pob darn; mae isafswm stac edau gwaith yn gyson â'r amser rhedeg.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` a `SelectPolicy`.
- `examples/spawn_dispatch.rs`: dangoswll llawn o weithredu `!Send` future ar y pellter a dosbarthu sietiau yn ôl craidd.

## Defnydd a rhyngwyneb

Mae'r enghraifft gyflawn a weithredol isod yn cyfateb i `examples/spawn_dispatch.rs`:

```rust
//! Gweithredu dyfodol `!Send` ar gro gwaith, a dosbarthu sôcietau rhwng cro mesh.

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

/// Derbyn craidd gwaith a enillwyd ar bell.
const SPAWN_CORE: usize = 0;

/// Nifer y sôcietau a roddir i'r dosbarthydd.
const CONN_CNT: usize = 16;

/// Nifer y cro a gorchuddir gan y dosbarthydd.
const CORE_CNT: usize = 3;

/// Gwerth y gylch: gall pob sôcet a ddosbarthir gael ei gwneud, heb ddadwediad oherwydd ci llawn.
const RING_CAP: usize = CONN_CNT;

/// Buddsoddiad gwaith a dasgau a brosesir gan y llinyn gwaith yn bob cylch.
const BUDGET: usize = 32;

/// Sôcet llinol simwlach: nid `Copy`, felly mae'n symud fel disgrifwyr go iawn wrth ddisbarthu.
struct MockUnboundSock {
  /// Nodyn unigol yn lle disgrifwyr ffeil.
  fd_id: usize,
}

/// Cyfeiriad pen-par gytuno sy'n deillio o nodyn y sôcet.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Llawes gadael a gynhwysir gan sianel di-rhain.
///
/// Bydd gadael a anfon rhwng ailchwilio gwedd a chynnal yn aros yn y ci, felly
/// nid yw'r llinyn gwaith yn aros ar hysbysiad sydd eisoes wedi digwydd.
#[derive(Clone)]
struct ParkWake {
  /// Gadael llinyn gwaith sydd eisoes wedi'i chynnal.
  tx: Sender<()>,
}

impl ParkWake {
  /// Creu'r diwedd derbyn a'i lawes gyfatebol a dalir gan y llinyn gwaith.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Creu lawes ar gyfer craidd nad yw byth yn cynnal.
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

/// Gwyddog gadael tasg leol i ddadgysylltu llinyn sy'n aros yn cael ei chynnal.
struct ThreadWake {
  /// Llinyn wedi'i achos yn `block_on`.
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

/// Gyrru `fut` ar y llinyn galw hyd at orffen.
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

/// Caledu gweithiau a dasgau lleol a enillwyd ar gyfer un craidd, hyd nes bod `stop` wedi'i osod.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // Mae `run_step` yn gyntaf yn gweithredu gweithiau wedi'u trefnu, yna yn ailchwilio
    // y mewnblên a'r ci lleol o dan rwstr lawn y porth gwedd, ac yna dim ond yna yn caniatáu cynnal.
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

/// Gweithredu dyfodol `!Send` ar `SPAWN_CORE` a chael aros at y canlyniad.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Mae'r canlyniad mewnol yn adrodd canlyniad deffro'r dasg a roddwyd yn y garfan; hyd yn oed os oes angen ailgeisio'r deffro, mae'r deilwedd yn dal yn ddilys.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Mae dwy newidyn lleol `Rc<Cell>` yn gwneud y dyfodol hwn yn `!Send`; nid ydynt
      // yn cael eu creu na'u defnyddio ond ar gro gwaith, byth ar y llinyn galw.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Rhyddhau'r llinyn gwaith a gynhalir, gan ganiatáu i'w gylch weld baner stop.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dosbarthu sôcietau simwlach trwy ddewis arhap degsau, ac archwilio rhyddhau llwyth.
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

  // Mae craidd 0 yn gwasanaethu fel derbynydd: mae pob sôcet wedi'i ddewis gan
  // stratedeg arhap degsau, ac yn cael ei symud drwy gylch unrychiol y craidd targed.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Mae pob borthwr yn caledu sôcietau a anfonir at ei gro ei hun.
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

  // Mae gadael sôcietau a dderimwyd yn rhyddhau pob gwarchodder ac yn niferu'r tabl llwyth i sero.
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

## Cefndir dylunio

Mae dwy dull cyffredin o gyfathrebu rhwng-gro: rhannu ci cyffredinol unig, neu sefydlu sianel annibynnol ar gyfer pob pâr o gro. Mae ci rhannol yn gofyn am gysona cyffredinol, ac mae mwy o gro yn golygu mwy o gwrthdalo; mae sianell annibynnol yn cyfyngu gwrthdalo rhwng pâr o gro, ond efallai fod atgof llech `core_cnt²` o gilch yn llawer mwy na'r cyfathrebu go iawn. Mae `hio_mesh` yn cadw natur heb lws sianell annibynnol, tra'n oedi dosbarthu llech hyd at yr ysgrifennu cyntaf: mae cost sefydlog dim ond `core_cnt²` pen gylch a `core_cnt` porth gadael, ac mae'r cost go iawn yn cynyddu gyda phâr unrychiol gweithredol. Nid yw pâr cro gwag yn dosbarthu llech na'n creu gwrthdalo llinell bwerfwr.

Mae dyluniad ymyl gwedd wedi'i dargedu at anghydraddoldeb cost rhwng y ddwy ochr. Ar bob neges, nid yw cynhyrchwyr ond yn gweithredu `light_barrier` unwaith a darlleniad cyfluniad unwaith; nid yw targed `CORE_RUNNING` neu `CORE_NOTIFIED` yn achosi galw system; ar bob cynnal, nid yw defnyddiwr ond yn gweithredu `heavy_barrier` unwaith, gan ddefnyddio ailchwilio ci ar ôl myned i gyfluniad gwedd i gysuro'r ffenestr gadael collwg. Dim ond cynhyrchwyr sy'n hawlio o `CORE_SLEEPING` i `CORE_PENDING` sy'n galw gadael cefndir; dim ond ar ôl i'r cefndir gael ei dderbyn y caiff `CORE_NOTIFIED` ei gyhoeddi; os mae yn methu, mae'n dychwelyd i `CORE_SLEEPING`, a bydd hysbysoedd cynhyrchwyr nesaf yn adgyrchu'r gadael hwn. Mae cynhyrchwyr sy'n cwrwd â hawliad ar y ffordd `CORE_PENDING` yn aros amdano i sefydlu cyn penderfynu, fel na fydd ymyl «hawliedig ond byth wedi ei gyrraedd» yn cael ei drin fel cyfarwyddiad. Mae porthiadau'n llenwi llinellau bwerfwr yn annibynnol yn ôl craidd; nid yw hysbysiad gan gynhyrchydd yn gwneud cyfluniad gwedd craidd cyfagos yn annilysus.

Mae gosod sietiau yn defnyddio dewis hafaldrin ail-radd: ar bob tro, dim ond cyfrifon ymlusig dau craidd sy'n cael eu darlliw ac yn dewis y mwyaf ysgafn, heb loch byd-eang na pherthun atomig o bob craidd. Mae cyfrifwyr `CoreLoadTable` yn annibynnol, a canlyniad y dewis yw awgrym gosod yn unig, nid bwynt cydlyniad; mae'r cywirdeb go iawn yn cael ei gysylltu gan `OwnedConnGuard`, gan wneud cylch llawn, canslo a chau i bwrthdroi un cymryd yn union wrth i'r tawellfa ddaddeillio. Mae sefyllfa'r dewisydd yn aros gyda'r port ar y craidd lleol; mae `PowerOfTwo` a `RoundRobin` yn amser cyson, a `LeastLoaded` yn siarad llinol.
