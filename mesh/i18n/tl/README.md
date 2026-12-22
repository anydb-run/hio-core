# hio_mesh

Ang cross-core communication layer ng hio runtime, nakatuon sa shared-memory multi-core at thread-bound na runtimes. Inilaan nito ang isang directed single-producer single-consumer channel para sa bawat pares ng core, inilaan ang isang inbox para sa bawat core na maaaring magsulat nang sabay-sabay ng mga external producer, at ginagamit ang sleep edges upang i-coordinate ang cross-core na pagkabangon.

Sa ibabaw ng mga channel at inbox, may tatlong subsystem: ang `SockDispatcher` ay nagdidisistribute ng mga unbound socket na natanggap sa listening side sa mga core ayon sa load; ang `SpawnHub` ay bumubuo ng inbox bawat core at hinahati ito sa worker at client, at ang `SpawnClient::spawn_on` ay nagpapadala ng `!Send` future sa tinukoy na core para isagawa; ang `Sharded<T>` ay nagpapatupad ng isang `!Send` service instance para sa bawat core sa sarili nitong thread, at nagbibigay ng entry point para sa cross-core call. Ang `Sharded` ay direktang gumagamit ng `SpawnInbox` at wake slot `WakeSlot` na nasa loob ng bawat shard, nang hindi dumadaan sa `SpawnHub` o `WakeMatrix`. Ang lahat ng mga path na ito ay naglilipat lamang ng ownership at hindi nagbabahagi ng task state.

## Mga Pangunahing Tampok

- Directed SPSC matrix na may lazy allocation: ang `MeshSpscMatrix::new(core_cnt, ring_cap)` ay naglalaan lamang ng `core_cnt²` na mga `CachePad<LazySpscRing<T>>` na header, ang array ng slot ay ilalaan lamang sa unang pagsusulat. Ang mga directed pair na hindi nakikipag-ugnayan at ang mga hindi ginagamit na diagonal ay hindi sumasakop sa memorya ng slot. Ang `CachePad` ay naka-align sa 128 byte sa x86_64 at aarch64, ang mga kalapit na directed pair ay hindi mag-uunahan sa mga cache line. Ang matrix ay `!Sync`, ang `split` ay naghahati ng natatanging `CoreEndpoint` bawat core; ang endpoint ay `Send` ngunit `!Sync`, na tinitiyak na ang bawat ring ay may isang producer thread at isang consumer thread lamang.
- Segmented, box-free na MPSC inbox: direktang iniimbak ng `MpscInbox<T>` ang mga value gamit ang `hio_queue::MpscSeg<T>`. Hindi ito nag-a-allocate bago ang unang enqueue; sa ilalim ng stable na traffic, muling ginagamit nito ang mga 64-slot block at pinapanatili ang dalawang spare block, kaya hindi na kailangang mag-box bawat mensahe. Sa enqueue, una itong nag-`pending_cnt.fetch_add(1, Release)` bago isulat ang value, kaya ang re-check sa sleep edge ay hindi makakaligtaan ng elementong kasalukuyang ipinapadala; pagkatapos kunin ng `try_pop`, nag-`fetch_sub(1, Release)` ito. Kapag nakatagpo ng elementong naka-reserve na pero hindi pa na-publish, yumuyuko ito sa halip na mag-spin, at ang `trim_spare` ay maaaring isauli ang mga spare block. Ang mga producer handle na `MpscPush<'_, T>` at `InboxTx<T>` ay nagpapatupad ng `Sync` para suportahan ang shared writing ng maraming producer, at ang `InboxRx<T>` at `MpscInbox` ay nagbibigay ng zero-poll `recv_async` at `drain_async` sa pamamagitan ng single-byte, lock-free na wake slot na `InboxWaker`.
- Pagkabangon gamit ang sleep edge: ang `CoreWakeGate<R>` ay nag-co-coordinate ng magkabilang panig gamit ang apat na estado: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; ang state machine ay inuulit gamit ang `hio_queue::SleepGate`, pinupupasan ang parehong Dekker edge ng executor at ibang hio component. Ang producer ay muna ang ipapabalot ang message, ginagawa ang `light_barrier` bago magbasa ng estado; lamang ang malapit na edge mula `CORE_SLEEPING -> CORE_PENDING` ang tumatawag sa `RemoteWake` upang pumasok sa kernel, pagkatanggap ng backend ay itinatak sa `CORE_NOTIFIED`. Ang producer na dumating sa `CORE_PENDING` ay maghihintay na tumaas ang claim, hindi gagawing notified ang hindi pa delibredong claim; pagkabigo ng pagkabangon ay ibinabalik ang edge sa `CORE_SLEEPING`, ang susunod na producer (o retry ng caller) ay mag-uulit ng pagkabangon. Ang `prepare_sleep` ng consumer ay muna pumasok sa sleep state (ang operasyong ito ay may buong-process na write buffer flush), bago re-check ang queue, lamang kung tunay na walang trabaho ay payagan ang suspend; pagkatapos ang suspend na bumalik, tumawag sa `finish_sleep`. Ang `WakeMatrix<R>` ay may isang independent na cache-line-aligned gate bawat core, maaaring mag-build gamit ang `new`, o mag-share ng `CoreState` ng executor gamit ang `new_with_state`.
- Remote execution ng `!Send` future: ang mga constraint ng `SpawnClient::spawn_on` ay `F: AsyncFnOnce() -> T + Send + 'static` at `T: Send + 'static`. Kailangang maipasa sa pagitan ng mga thread ang closure environment at output. Ang future na binuo ng closure sa loob ng target core ay maaaring `!Send`, at maaaring humawak ng `Rc`, `Cell`, o `RefCell`. Pagkataposumasok ng thread sa `CoreContext`, isinasagawa ng target core ang closure at ini-schedule ang future gamit ang `try_spawn_local`; kung mag-panic, kinukuha ito at ginagawang `MeshError::TaskPanicked`. Ibabalik ang resulta sa pamamagitan ng `RemoteJoinHandle<T>`, na nakabatay sa lock-free, single-value channel ng `hio_queue::Oneshot`. Kapag ipinadala ng target core ang resulta, hindi ito nagla-lock, kaya maaaring maghintay ang original core, isang third core, o isang external executor. Ang pagtanggal sa handle ay nag-aalis lamang ng paghihintay at hindi kinakansela ang task. Ine-enqueue muna ang task bago i-wake, kaya ang `spawn_on` ay nagbabalik ng `(RemoteJoinHandle<T>, Result<()>)`: ang outer ay nagsasabi lamang kung hindi pa na-enqueue, habang ang inner ay nag-uulat sa resulta ng pag-wake ng task na na-enqueue na. Kapag nabigo ang pag-wake, ibabalik ang `MeshError::WakeFailed`. Nananatili pa rin ang task sa inbox at valid pa rin ang handle. Maaaring subukan ng caller ang pag-wake muli gamit ang `SpawnClient::notify` at i-await pa rin ang handle para makuha ang resulta nang hindi na kailangang maghatid ulit, at hindi rin mawawala ang resulta.
- Symmetric sharded container: bumubuo ang `Sharded<T>` ng isang `!Send` service instance para sa bawat core sa sarili nitong thread. Ang `invoke_on` / `invoke_on_all` / `map_reduce` ay nagsasagawa ng cross-core call at nagsasama-sama ng mga resulta, habang ang `stop` ay unang nag-a-empty ng mga task bago isa-isang i-recycle. Isang beses lang nagpapadala ng wake ang `invoke_on`: pagkatapos isulat ng task sa `SpawnInbox` ng shard na iyon, sabay na mamarkahan ng root waker ng shard ang target Future at i-wake ang loop. Pinagsasama ng shard loop at stop signal ang iisang internal, lock-free na `WakeSlot`. Kapag pinalitan ang lumang waker, isasabit lamang nito ang lumang box sa retirement linked list at pakakawalan ito kapag na-destruct na ang slot. May tatlong antas ang entry point para sa pagsisimula: sinisimulan ng `start_with` ang serbisyo gamit ang unit parameter; tumatanggap ang `start_with_arg` ng per-core parameter; at pagkatapos maitatag ang driver, ini-install ng `start_with_enter` ang isang enter guard na mananatili kasama ng worker thread hanggang sa pag-exit, na saklaw ang `init` at lahat ng call. Pinapanatili naman ng `start_with_enter_tick` ang timer tick ng runtime ng caller sa sharded executor. Ang `core_cnt`, `stop`, at `stop_blocking` ay nagsasayabang, ayon sa pagkakasunod, sa bilang ng mga shard at sa asynchronous o synchronous shutdown.
- Sock dispatch: itinakda ng `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ang bilang ng core, ring capacity, wake matrix, at selection policy. Ang `split` ay nagbibigay sa bawat core ng isang `SockCorePort`, isang shared `Arc<CoreLoadTable>`, at isang `Arc<WakeMatrix<R>>`. Ang `CoreLoadTable` ay may isang cache-line-aligned `AtomicU32` para sa bawat core. Ang `SelectPolicy::PowerOfTwo` ay nagpapatupad lamang ng dalawang relaxed read at pinipili ang target sa constant time; gumagamit ang `RoundRobin` ng per-port cursor; at nagsasagawa ng linear scan ang `LeastLoaded`. Ang random source ay `fastrand::Rng`, at ang seed ay ibinibigay ng caller. Sa bawat dispatch, una itong kumukuha ng target load slot gamit ang `OwnedConnGuard::acquire`. Kapag puno na ang ring, kinansela, o isinara na, awtomatiko itong nire-rollback kapag na-destruct na ang envelope. Kinukuha ng target core ang `AdoptedSock<S>` sa pamamagitan ng `try_recv_from` o `drain_inbox`. Habang buhay ang socket, nananatili ang load count; pagkatapos ipakawli ng guard, binabawasan nito ng isa ang count ng core na iyon, at nagiging zero ito kung wala nang ibang koneksyon. Direktang inihahatid ng `dispatch_to` ang socket sa tinukoy na core, at kinukuha ng `try_recv_envelope_from` ang `SockEnvelope<S>` kasama ang guard. Gamit ang per-core wake handle, direktang gumagawa ang `new_from_remote_li` ng dispatcher; magagamit naman ng mga worker thread ang `load_table` / `wake_gate` / `has_pending` para magtanong.

## File layout

- `src/lib.rs`: mga deklarasyon ng module, mga crate root re-export, crate-level na dokumentasyon, at mga global lint constraint.
- `src/error.rs`: ang mga failure branch ng `MeshError` at ang `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` at ang `CoreEndpoint` bawat core.
- `src/mpsc.rs`: `MpscInbox` at ang producer handle na `MpscPush`.
- `src/wake.rs`: Apat-estado na edge ng `CoreWakeGate` at `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` at ang `RemoteJoinHandle` na batay sa `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>`, isang symmetric sharded container na may inbox, wake slot, startup handshake, stop signal, at worker-thread lifecycle para sa bawat shard; ang lower bound ng worker-thread stack ay pareho sa runtime.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector`, at `SelectPolicy`.
- `examples/spawn_dispatch.rs`: isang buong demo ng remote execution ng `!Send` future at distribusyon ng socket bawat core.

## Paggamit at interface

Ang sumusunod na buong gumaganang halimbawa ay tumutugma sa `examples/spawn_dispatch.rs`:

```rust
//! I-execute ang `!Send` future sa isang working core, at i-distribute ang mga socket sa bawat core ng mesh.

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

/// Tanggapin ang remote na na-derive na working core.
const SPAWN_CORE: usize = 0;

/// Bilang ng sockets na ipinapaabot sa dispatcher.
const CONN_CNT: usize = 16;

/// Bilang ng core na saklaw ng dispatcher.
const CORE_CNT: usize = 3;

/// Ring capacity: ang bawat na-dispatch na socket ay ma-akomod, walang rollback dahil sa queue full.
const RING_CAP: usize = CONN_CNT;

/// Budget ng jobs at tasks na tinatanggap ng worker thread bawat round.
const BUDGET: usize = 32;

/// Simula ng linear na socket: hindi `Copy`, kaya sa pag-dispatch ay ginagalaw tulad ng tunay na descriptor.
struct MockUnboundSock {
  /// Unique identifier na kapalit ng file descriptor.
  fd_id: usize,
}

/// Deterministic na peer address na galing sa socket identifier.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wakeup handle na supported ng unbounded channel.
///
/// Ang wakeup na naipadala sa pagitan ng sleep re-check at suspend ay mananatili sa queue, kaya
/// hindi mag-block ang worker thread sa na-occurring na notification.
#[derive(Clone)]
struct ParkWake {
  /// Galawin ang naka-suspend na worker thread.
  tx: Sender<()>,
}

impl ParkWake {
  /// Mag-create ng receiving end at corresponding handle na hawak ng worker thread.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Mag-create ng handle para sa core na laging hindi naka-suspend.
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

/// Local task waker na nagpapalaya ng naka-suspend na wait thread.
struct ThreadWake {
  /// Thread na naka-block sa `block_on`.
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

/// I-drive ang `fut` sa calling thread hanggang kumpleto.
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

/// Drain ang spawned jobs at local tasks para sa isang core, hanggang sa `stop` ay na-set.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // Ang `run_step` ay muna ang queued jobs, bago sa full barrier ng sleep gate
    // re-check ang inbox at local queue, bago payuhan ang suspend.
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

/// I-execute ang `!Send` future sa `SPAWN_CORE` at hintaying ang result.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Iniuulat ng inner value ang resulta ng pag-wake ng task na na-enqueue na; kahit na kailangan pang subukan muli ang pag-wake, valid pa rin ang handle.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Dalawang `Rc<Cell>` local variable ang ginagawa ang future na `!Send`; pareho ay sa
      // working core lamang ang paggawa at paggamit, hindi sa calling thread.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Palayas ang naka-suspend na worker thread, upang makita ng loop nito ang stop flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// I-distribute ang simulated na sockets gamit ang power-of-two random selection, at i-check ang load release.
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

  // Core 0 ang acceptor: bawat socket ay pinili ng power-of-two
  // policy, at idinadala sa target core gamit ang directed ring.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Bawat port ay nag-drain ng mga socket na diretso sa sarili nitong core.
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

  // Pag-drop ng adopted na socket, palayas ang lahat ng guards, at i-zero ang load table.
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

## Background ng Disenyo

May dalawang karaniwang paraan ng cross-core na communication: pagbahagi ng isang global queue, o pagtatayo ng independent na channel para sa bawat pares ng core. Ang shared queue ay nangangailangan ng global synchronization; mas maraming core ay mas mabigat ang contention. Ang independent na channel ay pinipigilan ang contention sa pagitan ng isang pares ng core, ngunit ang slot memory ng `core_cnt²` na rings ay maaaring lumampas sa actual na communication volume. Ang `hio_mesh` ay pinapanatili ang lock-free na katangian ng independent na channel, samantalang pinag-aaaral ang slot allocation hanggang sa unang write: ang fixed cost ay `core_cnt²` na ring heads at `core_cnt` na wakeup gates lamang; ang actual na cost ay lumalago kasama ang mga active na directed pairs. Ang mga idle na core pairs ay walang slot allocation, walang cache-line contention.

Ang disenyo ng sleep edge ay nakatuon sa asymmetric na cost sa magkabilang panig. Ang producer ay isang beses lamang ang `light_barrier` at isang state read bawat message; ang `CORE_RUNNING` o `CORE_NOTIFIED` na target ay hindi nag-trigger ng system call. Ang consumer ay isang beses lamang ang `heavy_barrier` bawat suspend, at ginagamit ang queue re-check pagkatapos pumasok sa sleep state upang isara ang lost wakeup window. Lamang ang producer na nag-claim mula `CORE_SLEEPING` tungo sa `CORE_PENDING` ang tumatawag ng backend wakeup; pagkatanggap ng backend ay ipinapalay ang `CORE_NOTIFIED`; pagkabigo ay ibinabalik sa `CORE_SLEEPING`, ang mga susunod na producer notification ay mag-uulit ng pagkabangon. Ang producer na dumating sa in-flight na `CORE_PENDING` claim ay maghihintay na tumaas bago magdesisyon, kaya walang edge na "naka-claim pero hindi pa delibred" na kinakaita ng notified. Ang gates ay may independent na cache-line padding bawat core; ang notification ng isang producer ay hindi nag-invalidate ng sleep state ng katabing core.

Ang paglalagay ng socket ay gumagamit ng quadratic random selection: sa bawat pagkakataon, dalawang core lamang ang binabasa ang relaxed count at pinipili ang mas magaan, hindi nangangailangan ng global lock, at hindi rin nangangailangan ng atomic snapshot ng lahat ng core. Ang mga counter ng `CoreLoadTable` ay hiwalay sa isa't isa, ang resulta ng pagpili ay isang placement hint lamang at hindi isang synchronization point; ang tunay na kawastuhan ay sinisiguro ng `OwnedConnGuard`, ang puno, na-cancel, at na-close na ring ay lahat ay eksaktong nagro-rollback ng isang occupancy sa panahon ng destruction ng envelope. Ang estado ng selector ay nananatili sa lokal na core kasama ng port, ang `PowerOfTwo` at `RoundRobin` ay nasa constant time, at ang `LeastLoaded` ay isang linear scan.
