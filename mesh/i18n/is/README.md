# hio_mesh

Tengslalag yfir kjarna í hio-kerfistíma, þýtt fyrir felldarminn fleirra-kjarna og þræðatengdum kerfistíma. Það viðheldur beinni einn-herma einn-neytandi renni fyrir hvern kjarna, viðheldur póstskáp fyrir hvern kjarna sem ytri hermendur geta skráð samtíma, og notar svefnhjón til að samræma vökun yfir kjarna.

Þrír undirkerfa framboð á ofan við kanalir og innskrifarskrár: `SockDispatcher` dreifir óbundnum samsögnum, fengnum á hlusthlið, út eftir hleðslu yfir kjörna; `SpawnHub` stofnar innskrifarskrá fyrir hvern kjarna og skiptir henni upp í worker og client, `SpawnClient::spawn_on` sendir `!Send` future í tiltekinn kjarna til útfærslu; `Sharded<T>` heldur eini `!Send` þjónustudæmi á eigin þræði fyrir hvern kjarna og veitir inngang fyrir köll milli kjarna. `Sharded` notar beint `SpawnInbox` og vökunarpól `WakeSlot` inni í hverri skefju, án þess að fara í gegnum `SpawnHub` eða `WakeMatrix`. Allar þessar leiðir senda einungis eigendom, deila ekki verkefnastöðu.

## Kjarnaeiginleikar

- Óvænt úthlögð stýrð SPSC-matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)` úthlutar aðeins `core_cnt²` stk. af `CachePad<LazySpscRing<T>>` höfuðum; slóðagrunnurinn er úthlögur við fyrstu skrifa. Stýrð pör án samskipta og ónotuð þvermál nota ekki slóðminni. `CachePad` er jafnað að 128 báta á x86_64 og aarch64, nágrannastýrð pör keppa ekki um geymslulínur. Matrix er `!Sync`, `split` skilar einstökum `CoreEndpoint` fyrir hvern kjarna; endpoint er `Send` en `!Sync`, sem tryggir að hver hringur sé með einn framleiðandareglu og einn notandareglu.
- Skefjað án-box MPSC innskrifarskrá: `MpscInbox<T>` geymir gildi beint í `hio_queue::MpscSeg<T>`, skilar ekki út fyrir fyrstu skráingu, endurnýtir 64-slóðarskefjur við stöðugan straum og heldur tveimur vara-skefjum, og pakkast ekki lengur í box fyrir hverja skilaboð. Skráing fer fyrst í `pending_cnt.fetch_add(1, Release)` og síðan skrif gildisins; endurkannanir við svefnaskil tapar ekki þeim sem eru í útgáfu; `try_pop` notar `fetch_sub(1, Release)` eftir útvinning og frávikur í stað tóms hringingar þegar slóð er fyrirhinn en ekki útgáfu; `trim_spare` getur frjálst vara-skefjum. Framleiðsluhönd `MpscPush<'_, T>` og `InboxTx<T>` uppfylla `Sync` til að styðja skipta rita frá mörgum framleiðendum; `InboxRx<T>` og `MpscInbox` veita núll-vaktunar `recv_async` og `drain_async` með einbyltjar án-lás vökunarpól `InboxWaker`.
- Svefnhjón vökun: `CoreWakeGate<R>` samræmir báðum megin með fjórum stöðum: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; stöðumálinn endurnýtir `hio_queue::SleepGate` og lýsir sama Dekker-hjóni og framkvæmdari og aðrir hio hlutir. Hermar gefur út skilaboð fyrst, les stöðu eftir `light_barrier`; aðeins þrengi hjónið `CORE_SLEEPING -> CORE_PENDING` kallar `RemoteWake` inn í kjarna, bakendi setur `CORE_NOTIFIED` aðeins eftir samþykkt. Hermar sem stöðvast á `CORE_PENDING` bíða eftir að upptakan ljúki, telja ekki ómóttaka upptöku vera tilkynnta; mistök í vökun fela hjónið aftur í `CORE_SLEEPING`, næsti hermar (eða endurprófun kallarans) setur vökunina aftur á. Neytandi `prepare_sleep` fer fyrst í svefnstöðu (aðgerðin inniheldur endurhlið á ritunarbúrfæri heildar kerfis), endurskoðar hleðslu, leyfir endurstöðvun aðeins þegar engin vinnubirðir er til staðar; eftir endurstöðvun er kallað `finish_sleep`. `WakeMatrix<R>` geymir óháðan geymsluvöru-gegnum hjón fyrir hvern kjarna, má stofna sjálfstæð með `new` eða deila `CoreState` framkvæmdara með `new_with_state`.
- Fjarútfærsla `!Send` future: takmarkanir `SpawnClient::spawn_on` eru `F: AsyncFnOnce() -> T + Send + 'static` og `T: Send + 'static`; lokaumhverf og úttak þurfa að fara yfir þræði, en future sem er myndað innan loka í tilteknum kjarna getur verið `!Send` og getur haldið `Rc`, `Cell`, `RefCell`. Tiltekinn kjarni útfærir lokið eftir að þráðurinn kemur inn í `CoreContext` og notar `try_spawn_local` til að skipuleggja future; panic er tekin og umbreytt í `MeshError::TaskPanicked`. Niðurstaða kemur sem `RemoteJoinHandle<T>`, höndunum byggðum á `hio_queue::Oneshot` án-lás eitt-gildi kanal; tiltekinn kjarni útgefur niðurstöðu án lása og má bíða í upphafskjarna, þriðja kjarna eða ytri útfærara. Skil höndunum hleypir aðeins frá bíðunni, hleypur ekki verkfalli. Verk er fyrst skráð og þá vaknað, þannig `spawn_on` skilar `(RemoteJoinHandle<T>, Result<()>)`: ytri sýnir aðeins óskráð, innri skilgreinir vökun niðurstöðu fyrir skráð verk. Við vökunarvilla skilast `MeshError::WakeFailed`, verkið er enn í innskrifarskrá, höndin enn gild; boðandi endurtekur vökun með `SpawnClient::notify` og bíður svo höndinum eins og venjan er til að fá niðurstöðu, engin endurtakning skráningar, niðurstaða tapast ekki.
- Samhverf skefjuleið: `Sharded<T>` stofnar einu `!Send` þjónustudæmi á eigin þræði fyrir hvern kjarna; `invoke_on` / `invoke_on_all` / `map_reduce` gera köll milli kjarna og safna niðurstöðum; `stop` tømir fyrst verkefni og ber svo inn hverju fyrir sig. `invoke_on` sendir aðeins einu vökun: eftir að verk er skráð í `SpawnInbox` skefjuna, merkir rót-vaknari skefjunnar sjálfur markmið-Future og vekur lykilinn í einu; skefjulykil og stoppskilaboð deila sama innra án-lás vökunarpól `WakeSlot`, við skiptingu gamals vaknara er gamalt box sent á framtíðardalskaut og sleppt aðeins við afvinnslu pólssins. Rafvélarátningar eru þrír stigræðar: `start_with` ræsir með einingasgildi, `start_with_arg` tekur við kjarnaparametrum, `start_with_enter` setur innskrúfverðið eftir að dreifing er stofnuð sem lifir með starfsþráði þar til útfærslu og nær yfir `init` og öll köll; `start_with_enter_tick` leyfir skefjuútfærara að halda áfram með ákallandans tímatikku. `core_cnt`, `stop` og `stop_blocking` skilgreina aðeins skefjufjölda og eða núll-samskipti eða samstillt loka.
- Samsögnadreifing: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fastar kjarna fjölda, hringþol, vökunarfræði og valaðgerð; `split` gefur eina `SockCorePort` fyrir hvern kjarna, deilda `Arc<CoreLoadTable>` og `Arc<WakeMatrix<R>>`. `CoreLoadTable` er ein `AtomicU32` samstillt við búínaröð fyrir hvern kjarna; `SelectPolicy::PowerOfTwo` gerir aðeins tvær lausar lestur og velur markmið í fastri tíma, `RoundRobin` notar eigin kalla fyrir hvern port, `LeastLoaded` fer í gegnum línulega leit; tilviljunargjarnið er `fastrand::Rng` og korn er gefið af boðanda. Hver drifing fer fyrst í `OwnedConnGuard::acquire` til að ná markmiðshleðslupóli; við hringjull, afbrot eða loka er framið gerð ef framiðin er slegin. Tiltekinn kjarni tekur `AdoptedSock<S>` með `try_recv_from` eða `drain_inbox`; hleðslutalsgildið helst óskilið meðan samsögn lifir, varðarlausun minnir talninguna fyrir þann kjarna og gerir hana núll ef engin önnur tengingar eru. `dispatch_to` sendir beint í tiltekinn kjarna, `try_recv_envelope_from` tekur `SockEnvelope<S>` með varðara; `new_from_remote_li` notar vökunarhönd fyrir hvern kjarna til að stofna dreifara beint, `load_table` / `wake_gate` / `has_pending` veita starfsþræði skýra skýrslu.

## Skráauppdráttur

- `src/lib.rs`: birgðayfirlýsingar, crate-rót endurgjörð, crate-stig skjalaskrá og algerð límmörk.
- `src/error.rs`: mismunandi mistök-geðingar `MeshError` og `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` og kjarna endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` og framleiðandi handfang `MpscPush`.
- `src/wake.rs`: fjögurra stiga svefnhjón `CoreWakeGate` og `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` og `RemoteJoinHandle` byggð á `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>` samhverf skefjuleið, með innskrifarskrá, vökunarpóli, ræsishöndum, stoppskilaboðum og lifaferli starfsþræða fyrir hvern skefju; stack lágmark starfsþræða samsvarar keyrslutíma.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` og `SelectPolicy`.
- `examples/spawn_dispatch.rs`: fullkomið dæmi um fjarlæg framkvæmd `!Send` framtíða og stökklauppaðfærslu samkvæmt kjarna.

## Notkun og inntak

Hér er fullkomið keyrft dæmi sem samsvarar `examples/spawn_dispatch.rs`:

```rust
//! Keyra `!Send` future á vinnukjarna og dreifa stendlum yfir kjarna í netinu.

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

/// Móttaka fjarvarpaðra vinnukjarna.
const SPAWN_CORE: usize = 0;

/// Fjöldi tengla sem er sendur til dreifara.
const CONN_CNT: usize = 16;

/// Fjöldi kjarna sem dreifari nær yfir.
const CORE_CNT: usize = 3;

/// Hringstyrkur: hver dreifður tengill passa inn, engin endurtekja vegna fullri hleðslu.
const RING_CAP: usize = CONN_CNT;

/// Vigslótt og verkefnabústaður sem starfsþræður með í hverri umferð.
const BUDGET: usize = 32;

/// Línulegur líkjahtengill: ekki `Copy`, færist því eins og raunverulegur lýskjarni við dreifingu.
struct MockUnboundSock {
  /// Einnstæður kennir sem stendur í stað skrárlýskjarna.
  fd_id: usize,
}

/// Ákveðin mótaðilja sem er dregin af tengilkennara.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Vökunahandfang sem er stytt af ótakmarkaðri renni.
///
/// Vökun sem send á milli svefnendurskoðunar og endurstöðvunar verður eftir í hleðslu,
/// starfsþræður munu því ekki stöðvast við tilkynningu sem hefur átt sér stað.
#[derive(Clone)]
struct ParkWake {
  /// Vakna starfsþræð sem hefur stöðvast.
  tx: Sender<()>,
}

impl ParkWake {
  /// Stofna móttökumót sem starfsþræðurinn heldur og samsvarandi handfang.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Stofna handfang fyrir kjarna sem heldur aldrei endurstöðvun.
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

/// Vökunar sem leysir stöðvun bíðandi þræða fyrir staðbundin verkefni.
struct ThreadWake {
  /// Þræður sem stöðvast í `block_on`.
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

/// Drifa `fut` á kallaðum þræði þar til það er lokið.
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

/// Hreinsa varpað vinnslótt og staðbundið verkefni fyrir einn kjarna þar til `stop` er stillt.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` keyrar fyrst biðandi vinnslótt, síðan í gegnum heildarbóklæki svefnhjóns
    // endurskoðar póstskáp og staðbundna hleðslu áður en endurstöðvun er leyfð.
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

/// Keyra `!Send` future á `SPAWN_CORE` og bíða eftir niðurstöðu.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Inni niðurstaða skilgreinir vökun niðurstöðu fyrir skráð verk; jafnvel þótt endurtekin vökun sé nauðsynleg, höndin er enn gild.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Tveir `Rc<Cell>` staðbundnir breytur gera future `!Send`; bæði eru
      // aðeins stofnaðir og notaðir á vinnukjarna, aldrei á kallaðum þræði.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Skila stöðvunum starfsþræði, láta hring hans sjá stöðunarmerkið.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dreifa líkjahtenglum með tvöfaldri tilviljun og skoða álagsauðklókn.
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

  // Kjarni 0 þjónar sem móttakandi: hver tengill er valdur með tvöfalda
  // stefnu og færist í gegnum beinn hring markkjarna.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Hver endastöð hreinsar tengla sem sendir á sínum kjarna.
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

  // Að skella viðteknum tenglum losar allar vörðir og núllar álagsborðið.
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

## Hönnunarbakgrunnur

Tengsl yfir kjarna eru venjulega gerð á tvo vegu: deila einni almenngildri hleðslu eða stofna óháðar rennur fyrir hvern kjarna. Almenn hleðsla krefst almenngerðar samhæfingar, fleiri kjarna fleiri álagsþrýsting; óháðar rennur takmarka álag á milli eins pörs, en gáttastofn `core_cnt²` hringja getur verið miklu meir en raunverulegur tengslafjölgun. `hio_mesh` heldur læsulausu eiginleika óhæfra renna en biður gáttastofn til fyrstu skráningu: fasti kostur er aðeins `core_cnt²` hringhöfuð og `core_cnt` vökunar, raunverulegur kostur veks með virkum stefna-pörum. Óvirk kjarna-par néttuð gátta néttuð geymsluvöru-þrýsting.

Svefnhjón hönnun er sniðin að ósamhverfri kosti á báðum megin. Hermar gerir aðeins eina `light_barrier` og eina stöðulesu fyrir hvert skilaboð, `CORE_RUNNING` eða `CORE_NOTIFIED` mark ekki örvar kerfiskall; neytandi gerir aðeins eina `heavy_barrier` við hverja endurstöðvun og notar endurskoðun hleðslu eftir svefnstöðu til að loka glataðri vökunartíma. Aðeins hermar sem tekur við úr `CORE_SLEEPING` í `CORE_PENDING` kallar bakenda vökun, bakendi gefur út `CORE_NOTIFIED` aðeins eftir samþykkt; mistök fela hjónið aftur í `CORE_SLEEPING`, síðari hermar tilkynningar munu endurnýja vökunina. Hermar sem stöðvast á `CORE_PENDING` biðandi upptöku munu bíða eftir úrslitum, því „upptaka en aldrei skilað" hjónið kemur ekki fram sem tilkynnt. Hjónum er eiginlegra geymsluvöru-fylltar fyrir hvern kjarna, tilkynning frá einum herma ólíkt ólík hliðar kjarna svefnstöðu.

Stökklauppsetning notar tvítíma slembival: hvert skipti les aðeins tvo slaka teljara og velur léttari, engin algerðarlás, engin atóm-snið allra kjarna. Teljarar `CoreLoadTable` eru sjálfstæðir, valniður er aðeins uppsetningarskipti ekki samstillingarpunktur; raunhæfri rétta er tryggð með `OwnedConnGuard`, hringur fullur, afstaða og loka hendir nákvæmlega einn kost við bréf aflýsingu. Veljandi stöðuhald með port á sínum kjarna, `PowerOfTwo` og `RoundRobin` eru fasta tíma, `LeastLoaded` línuleg leit.
