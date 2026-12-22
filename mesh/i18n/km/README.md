# hio_mesh

ជានិរតីទំនាក់ទំនងរវាង core នៅក្នុង hio runtime ដែលរចនាសម្រាប់ shared-memory ច្រើន core និង thread-bound runtime។ វាបង្កើត channel ទិសតែមួយ single-producer single-consumer មួយសម្រាប់គ្រប់គូ core រក្សា inbox ដែល external producer អាច concurrent write បានសម្រាប់គ្រប់ core ហើយប្រើ sleep edge ដើម្បី coordinate cross-core wake-up។

នៅលើ channel និង inbox ផ្តល់ប្រព័ន្ធរងចំនួនបី៖ `SockDispatcher` បែងចែក socket មិនបាន bind ដែលទទួលបានពី listening side ទៅ core ផ្សេងៗតាម load; `SpawnHub` បង្កើត inbox តាម core ហើយបំបែកជា worker និង client ដោយ `SpawnClient::spawn_on` ផ្ញើ `!Send` future ទៅ core កំណត់ដើម្បី execute; `Sharded<T>` រក្សាមួយឯកតា `!Send` សេវានៅលើ dedicated thread សម្រាប់ core នីមួយៗ ហើយផ្តល់ cross-core ចំណុចចូល។ `Sharded` ប្រើ `SpawnInbox` និង wake slot `WakeSlot` នៅក្នុង shard នីមួយៗផ្ទាល់ មិនឆ្លងកាត់ `SpawnHub` ឬ `WakeMatrix` ទេ។ ផ្លូវទាំងនេះគ្រាន់តែ transfer ownership មិន share ស្ថានភាព task ទេ។

## លក្ខណៈសំខាន់

- ម៉ាទ្រីស SPSC មានទិសដៅដែល lazy allocation៖ `MeshSpscMatrix::new(core_cnt, ring_cap)` ចែកចាយតែ header `core_cnt²` ទៅ `CachePad<LazySpscRing<T>>` ស្ថានទី (slot) array នឹងចែកចាយនៅពេលសរសេរដំបូងប៉ុណ្ណោះ។ គូដែលមានទិសដៅដែលមិនទាន់មានទំនាក់ទំនង និង diagonal ដែលមិនប្រើមិនចេញ slot memory ទេ។ `CachePad` align 128 bytes លើ x86_64 និង aarch64 គូដែលមានទិសដៅជិតគ្នាមិន contention cache line ទៅគ្នាទេ។ ម៉ាទ្រីសជា `!Sync`, `split` កាត់យក `CoreEndpoint` តែមួយតាម core; បញ្ចុរ `Send` ក្នុងពេល `!Sync` ធានាថា ring មួយមាន producer thread តែមួយ និង consumer thread តែមួយ។
- inbox MPSC បែងចែកដោយគ្មាន box៖ `MpscInbox<T>` រក្សាទុកតម្លៃដោយផ្ទាល់ជា `hio_queue::MpscSeg<T>` មិន allocate មុនពេល enqueue ដំបូង ពេល stable flow ប្រើ 64-slot block ម្តងរួច រក្សាទុក 2 block បម្រុង មិនបន្ត box តម្លៃសម្រាប់សាររាល់។ ពេល enqueue ធ្វើ `pending_cnt.fetch_add(1, Release)` មុន រួចទើបសរសេរតម្លៃ ការពិនិត្យម្តងទៀតនៅ sleep edge មិនខកចម្លង element កំពុង publish; `try_pop` ដកចេញ រួច `fetch_sub(1, Release)` ពេលជួប element ដែលបាន reserve មិនទាន់ publish នឹង back off ជាជាង busy-spin ហើយ `trim_spare` អាចសម្រេច spare block។ producer handle `MpscPush<'_, T>` និង `InboxTx<T>` អនុវត្ត `Sync` ដើម្បីគាំទ្រ multi-producer shared write ចំណែក `InboxRx<T>` និង `MpscInbox` តាមរយៈ single-byte lock-free wake slot `InboxWaker` ផ្តល់ zero-polling `recv_async` និង `drain_async`។
- Sleep-edge wake-up៖ `CoreWakeGate<R>` coordinate រវាង 2 ផ្នែកដោយប្រើ state 4 គឺ `CORE_RUNNING` `CORE_SLEEPING` `CORE_PENDING` `CORE_NOTIFIED` ។ state machine reuse `hio_queue::SleepGate` ។ close តាម Dekker edge តែមួយជាមួយ executor និង hio component ផ្សេង។ producer ដំបូង publish message ។ បន្ទាប់ពី `light_barrier` ទើយ read state ។ តែ edge រាវ `CORE_SLEEPING -> CORE_PENDING` ទើប invoke `RemoteWake` ចូល kernel ។ backend accept ទើយ set `CORE_NOTIFIED` ។ producer ដែល hit `CORE_PENDING` ត្រូវ wait ព្រោះ claim នេះត្រូវ settle មុន មិនមែន treat claim ដែលមិនទាន់ deliver ថាជា notified ទេ។ wake-up បរាជ័យ edge ត្រូវ roll back ទៅ `CORE_SLEEPING` ។ producer បន្ទាប់ (ឬ caller retry) នឹង initiate wake-up ម្តងទៀត។ consumer `prepare_sleep` ដំបូង enter sleep state (operational នេះ auto-flush process-wide write buffer) ។ បន្ទាប់ recheck queue ។ តែពិតជា idle ទើប allow suspend ។ បន្ទាប់ពី suspend return ឲ្យ `finish_sleep` ។ `WakeMatrix<R>` រក្សា cache-line-aligned gate ដាច់ដោយឡែកសម្រាប់គ្រប់ core ។ អាច build state ដាច់ដោយឡែកតាម `new` ឬ share executor របស់ `CoreState` តាម `new_with_state` ។
- execute `!Send` future ពីចម្ងាយ៖ កម្រិតរបស់ `SpawnClient::spawn_on` គឺ `F: AsyncFnOnce() -> T + Send + 'static` និង `T: Send + 'static` closure បរិវេស និង output ត្រូវ cross-thread ចំណែក future ដែល closure បង្កើតនៅក្នុង target core អាចជា `!Send` អាចរក្សា `Rc`, `Cell`, `RefCell`។ Target core ប្រតិបត្តិ closure ដោយ thread ចូល `CoreContext` រួចប្រើ `try_spawn_local` ដើម្បី schedule future; panic ត្រូវបាន catch ហើយ convert ជា `MeshError::TaskPanicked`។ លទ្ធផលត្រូវបាន return តាមរយៈ `RemoteJoinHandle<T>` ដោយ handle នេះដំណើរការលើ `hio_queue::Oneshot` lock-free single-value channel target core publish លទ្ធផលដោយមិន lock អាច await នៅ original core ឬ third core ឬ external executor; ការ drop handle គ្រាន់តែ release ការរង់ចាំ មិន cancel task ទេ។ Task ត្រូវបាន enqueue មុន រួចទើប wake ដូច្នេះ `spawn_on` ត្រូវបាន return `(RemoteJoinHandle<T>, Result<()>)`៖ ផ្នែកក្រៅគ្រាន់តែសម្គាល់ថាមិនបាន enqueue ផ្នែកក្នុងរាយការណ៌ wake result របស់ task ដែលបាន enqueue។ ពេល wake fail ត្រូវបាន return `MeshError::WakeFailed` task នៅ inbox handle នៅតែ valid caller ប្រើ `SpawnClient::notify` ដើម្បី retry wake រួច await handle ដូចធម្មតាដើម្បីទទួលលទ្ធផល មិនចាំបាច់ re-dispatch លទ្ធផលក៏មិនបាត់បង់ផងដែរ។
- ធនាគារបំបែកដោយស៊ីមេទ្រី៖ `Sharded<T>` បង្កើតក្បួនដោះស្រាយ `!Send` មួយសម្រាប់គ្រីបនីមួយៗ នៅលើថ្នេរផ្ទាល់ខ្លួន។ `invoke_on` / `invoke_on_all` / `map_reduce` ធ្វើការហៅឆ្លងគ្រី និងប្រមូលផ្តុំលទ្ធផល រីឯ `stop` បញ្ជូនភារកិច្ចចេញឱ្យអស់សិន រួចទើបបិទប្រមាណវិធីមួយៗ។ `invoke_on` ផ្ញើការក្រោកតែមួយដងប៉ុណ្ណោះ៖ បន្ទាប់ពីភារកិច្ចត្រូវបានសរសេរចូលក្នុង `SpawnInbox` របស់បំណែកនោះ ឧបករណ៍ក្រោកឫសរបស់បំណែកនោះនឹងសម្គាល់ Future គោលដៅ និងក្រោកវដ្តក្នុងពេលតែមួយ។ វដ្តបំណែក និងសញ្ញាបិទប្រើរួមគ្នានូវរន្ធក្រោកគ្មានច្រវាក់ខាងក្នុង `WakeSlot` មួយ។ នៅពេលជំនួសឧបករណ៍ក្រោកចាស់ វាគ្រាន់តែផ្គុំប្រអប់ចាស់ទៅក្នុងបញ្ជីបញ្ចប់ការងារ ហើយរង់ចាំរហូតដល់រន្ធនោះត្រូវបានបំផ្លាញទើបដោះស្រាយវា។ ចំណុចចាប់ផ្តើមមានបីកម្រិត៖ `start_with` ចាប់ផ្តើមដោយប្រើប៉ារ៉ាម៉ែត្រមួយឯកតា រីឯ `start_with_arg` ទទួលប៉ារ៉ាម៉ែត្រសម្រាប់គ្រីនីមួយៗ។ `start_with_enter` ដំឡើងអ្នកការពារចូលមួយ ដែលនៅរស់រហូតដល់ចេញពីថ្នេរការងារ បន្ទាប់ពីឌ្រាយវើត្រូវបានបង្កើត ហើយវាជំនួស `init` និងការហៅទាំងអស់។ `start_with_enter_tick` ធ្វើឱ្យអ្នកប្រតិបត្តិកររបស់បំណែកបន្តប្រើមាត្រដ្ឋានវេលាម៉ោងដូចគ្នានឹងពេលកំពុងហៅវា។ `core_cnt`、`stop` និង `stop_blocking` ត្រូវបានប្រើសម្រាប់ស្វែងរកចំនួនបំណែក ព្រមទាំងការបិទតាមបែបអស៊ីនគ្រោន ឬស៊ីនគ្រោន រៀងៗខ្លួន។
- ការបែងចែក socket៖ `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` កំណត់ចំនួន core, កម្រិត ring, ម៉ាត្រិច thứcក និងវិធានជ្រើសរើស, `split` ផ្តល់ `SockCorePort` មួយក្នុងមួយ core, `Arc<CoreLoadTable>` និង `Arc<WakeMatrix<R>>` ដែលចែករំវឹង។ `CoreLoadTable` ជា `AtomicU32` មួយក្នុងមួយ core ដែលតម្រូវ cache line alignment; `SelectPolicy::PowerOfTwo` ធ្វើការអានសម្របសម្រួលត្រឹមពីងហើយជ្រើសរើសគោលដៅក្នុងពេលវេលាថេរ, `RoundRobin` ប្រើ cursor ផ្ទាល់របស់ port, `LeastLoaded` ស្កេនរង; ប្រភពចៃដ៏គឺ `fastrand::Rng`, seed ត្រូវបានផ្តល់ដោយ caller។ រៀងរាល់ការបែងចែក ជាមុន `OwnedConnGuard::acquire` កាន់បន្ទប់ load គោលដៅ, ក្នុងករណី ring ពេញ, លុបចោល ឬបិទ វាត្រូវបាន rollback ដោយស្វ័យប្រវត្តិពេល destructor នៃ envelope។ Core គោលដៅទទួល `AdoptedSock<S>` តាមរយៈ `try_recv_from` ឬ `drain_inbox`, អំឡុងពេល socket រស់ ការរាប់ load នៅថេរ, បន្ទាប់ពី guard ដោះលែង ការរាប់ core នោះថយចុះមួយ, ទៅសូន្យបើគ្មាន connection ផ្សេងទៀត។ `dispatch_to` ផ្ញើផ្ទាល់ទៅ core កំណត់, `try_recv_envelope_from` ទទួល `SockEnvelope<S>` ជាមួយ guard; `new_from_remote_li` បង្កើត dispatcher ផ្ទាល់ដោយប្រើ wake handle ក្នុងមួយ core, `load_table` / `wake_gate` / `has_pending` សម្រាប់ worker thread សួរ។

## ការរៀបចំ file

- `src/lib.rs`: ការប្រកាស module, re-export ពី root នៃ crate, ឯកសារកម្រិត crate និង lint constraint សរុប។
- `src/error.rs`: ផ្នែក failure នីមួយៗរបស់ `MeshError` និង alias របស់ `Result<T>`។
- `src/spsc.rs`: `MeshSpscMatrix` និង `CoreEndpoint` សម្រាប់គ្រប់ core។
- `src/mpsc.rs`: `MpscInbox` និង producer handle `MpscPush`។
- `src/wake.rs`៖ `CoreWakeGate` 4-state edge និង `WakeMatrix` ។
- `src/spawn.rs`៖ `SpawnHub` ។ `SpawnClient` ។ `SpawnWorker` ។ និង `RemoteJoinHandle` ដែល base នៅលើ `hio_queue::Oneshot` ។
- `src/sharded/`：`Sharded<T>` ជាកុងតឺន័របំបែកជាបំណែកស៊ីមេទ្រី រួមមានប្រអប់សារចូលសម្រាប់បំណែកនីមួយៗ ស្លតភ្ញាក់ ការចាប់ដៃពេលចាប់ផ្តើម សញ្ញាឈប់ និងវដ្តជីវិតនៃខ្សែស្រឡាយការងារ；ដែនកំណត់ក្រោមនៃស្តាករបស់ខ្សែស្រឡាយការងារ ត្រូវគ្នានឹង runtime។
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` និង `SelectPolicy`។
- `examples/spawn_dispatch.rs`: ការបង្ហាញពេញលេញនៃ execute `!Send` future ពីចម្បាត់ និង socket dispatch តាម core។

## ការប្រើ និង interface

ឧទាហរណ៍ពេញលេញដែលអាច execute បានខាងក្រោមត្រូវនឹង `examples/spawn_dispatch.rs`៖

```rust
//! ដំណើរការ `!Send` future នៅ worker core ហើយ dispatch socket រវាង core នីមួយៗនៅ mesh ។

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

/// ទទួល worker core ដែល spawn ពី remote ។
const SPAWN_CORE: usize = 0;

/// ចំនួន socket ដែលផ្តល់ទៅ dispatcher ។
const CONN_CNT: usize = 16;

/// ចំនួន core ដែល dispatcher cover ។
const CORE_CNT: usize = 3;

/// អតិថិជន ring៖ អាច accommodate socket រាល់ផ្នែក មិន rollback ព្រោះ queue full ទេ។
const RING_CAP: usize = CONN_CNT;

/// ថវិកា job និង task ដែល worker thread ដំណើរការក្នុង រាវ 1 ។
const BUDGET: usize = 32;

/// Simulate linear socket៖ មិន `Copy` ដូច្នេះពេល dispatch ត្រូវ move ដូច real descriptor ។
struct MockUnboundSock {
  /// Unique identifier ជំនួស file descriptor ។
  fd_id: usize,
}

/// Peer address ដែល deterministic ពី socket identifier ។
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wake handle ដែល support ដោយ unbounded channel ។
///
/// ការ wake-up ដែល emit នៅរវាង sleep recheck និង suspend នឹង remain នៅក្នុង queue ដូច្នេះ
/// worker thread នឹងមិន block នៅលើ notification ដែលបាន happen រួចហើយទេ។
#[derive(Clone)]
struct ParkWake {
  /// ដំណើរការ worker thread ដែល suspended រួចហើយ។
  tx: Sender<()>,
}

impl ParkWake {
  /// Create receiver ដែល worker thread hold រួមទាំង handle ដែលត្រូវគ្នា។
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Create handle សម្រាប់ core ដែលមិន suspend ឡើយ។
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

/// Local task waker ដើម្បី release waiting thread ពី suspend ។
struct ThreadWake {
  /// Thread ដែល block នៅ `block_on` ។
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

/// Drive `fut` រហូតដល់ complete នៅ caller thread ។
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

/// Drain spawned job និង local task សម្រាប់ core តែមួយ រហូតដល់ `stop` ត្រូវ set ។
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ដំបូង execute queued job បន្ទាប់ recheck inbox និង local queue ក្រោម full barrier នៃ sleep gate
    // ហើយទើយ allow suspend ។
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

/// ដំណើរការ `!Send` future នៅ `SPAWN_CORE` ហើយ wait result ។
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // លទ្ធផលខាងក្នុង រាយការណ៍លទ្ធផលនៃការភ្ញាក់របស់ភារកិច្ចដែលបានដាក់ចូលជួរ；ទោះបីត្រូវព្យាយាមភ្ញាក់ម្តងទៀតក៏ដោយ ហាន់ឌ៍លនៅតែមានសុពលភាព។
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // 2 `Rc<Cell>` local variable ធ្វើឲ្យ future នេះជា `!Send` ទាំងពីរត្រូវ create និង use តែនៅ
      // worker core មិនមែននៅ caller thread ទេ។
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Release suspended worker thread ឲ្យ loop របស់វា observe stop flag ។
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispatch simulate socket ដោយ power-of-two random selection ហើយ check load release ។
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

  // Core 0 ជា acceptor៖ រាល់ socket ត្រូវ select ដោយ power-of-two random
  // policy ហើយ move តាម directed ring នៃ target core ។
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // រាល់ port drain socket ដែលផ្ញើទៅ core របស់ខ្លួន ។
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

  // Drop adopted socket release រាល់ guard ហើយ load table ត្រូវ zero ។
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

## បរិបទនៃការរចនា

ការទំនាក់ទំនងរវាង core មានវិធីឆ្លងរាល់ 2 របៀប៖ share global queue តែមួយ ឬ build ឯករាជ្យ channel សម្រាប់គ្រប់គូ core ។ global queue ត្រូវ global synchronization ។ ច្រើន core ច្រើន ការ contend ធ្ងាប់ជាង ។ ឯករាជ្យ channel កំណត់ contention ក្នុង 1 គូ core ប៉ុន្តែ slot memory នៃ `core_cnt²` ring អាច over-provision ជាង actual communication volume បាន។ `hio_mesh` រក្សា lock-free របស់ឯករាជ្យ channel ម៉ាស៊ីន ព្រមទាំង defer slot allocation ដល់ first write ។ fixed cost គ្រាន់តែ `core_cnt²` ring header និង `core_cnt` wake gate ។ actual cost កើនតាម active directed pairs ។ idle core pair មិន allocate slot ទេ ហើយមិន produce cache line contention ទេ។

sleep-edge រចនាសម្រាប់ cost asymmetry រវាង 2 ផ្នែក ។ producer នៅ រាល់ message តែ 1 `light_barrier` និង 1 state read ប៉ុណ្ណោះ។ target `CORE_RUNNING` ឬ `CORE_NOTIFIED` មិន trigger system call ទេ។ consumer នៅ រាល់ suspend តែ 1 `heavy_barrier` ប៉ុណ្ណោះ ហើយ recheck queue បន្ទាប់ពី enter sleep state ដើម្បី close lost-wake window ។ តែ producer ដែល claim ពី `CORE_SLEEPING` ទៅ `CORE_PENDING` ទើប invoke backend wake ។ backend accept ទើយ publish `CORE_NOTIFIED` ។ fail ទើយ roll back ទៅ `CORE_SLEEPING` ។ notification ពី producer បន្ទាប់ នឹង re-initiate wake-up នេះ ។ producer ដែល hit `CORE_PENDING` in-flight claim ត្រូវ wait រហូតដល់ settle ទើយ decide ដូច្នេះមិនមាន edge "claimed but never delivered" ដែលត្រូវ treat ជា notified ទេ។ gate មួយមួយ ត្រូវ fill cache line ដាច់ដោយឡែក per core ។ notification ពី producer មួយ មិន invalidate sleep state នៃ adjacent core ទេ។

Socket placement ប្រើ secondary random selection: រាល់ពេល read relaxed count របស់ core ត្រឹមពីរ ហើយជ្រើសនោះដែលស្រាលជាង មិនតម្រូវ global lock ទេ ក៏មិនតម្រូវ atomic snapshot នៃគ្រប់ core ទេ។ Counter នៃ `CoreLoadTable` រាល់គុណដាច់ដោយឡែក លទ្ធផលនៃការជ្រើសគ្រាន់ជា placement hint មិនមែន synchronization point ទេ; correctness ពិតប្រាកដត្រូវបានធានាដោយ `OwnedConnGuard` ring full, cancel និង close នឹង precise rollback ការ occupy ម្តងនៅពេល envelope destruct។ Selector state រក្សាពោះ port នៅ core ដើម `PowerOfTwo` និង `RoundRobin` ជា constant time `LeastLoaded` ជា linear scan។
