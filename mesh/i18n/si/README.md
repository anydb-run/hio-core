# hio_mesh

hio ජාලිකාවේ ඉරිමූලිකා අතර සන්නිවේදන ස්ථරයයි, භාජනීක ශරීර බහු ඉරිමූලිකා හා තෛරික් සම්බන්ධක ජාලිකා සඳහා අරමුණු කර ඇත. එය ඉරිමූලිකා සෑම යුගලයක් සඳහා දිශානිශ්චිත ඒක-ජනක-ඒක-පාරිභෝගික පාර්ශවයක් පවත්වා ගනී, සෑම ඉරිමූලිකාවක් සඳහා බාහිර ජනකයෝ සමාන්තර ලිපිකරණය කළ හැකි ආගාමී ලැයිස්තුවක් පවත්වා ගනී, සුතන ඉරිමූලිකා බොදවීම් සැකසීම සඳහා නින්දා ආශ්ථා සමාලෝචනය කරයි.

channel සහ inbox මත උපපද්ධති තුනක් සපයයි: `SockDispatcher` මගින් listening පැත්තේ ලැබෙන unbound sockets load අනුව cores වෙත බෙදාහරියි; `SpawnHub` එක් එක් core එකට inbox සාදා worker සහ client ලෙස වෙන් කරයි, `SpawnClient::spawn_on` මගින් `!Send` future එකක් නිශ්චිත core එකේ ක්‍රියාත්මක කිරීමට යොමු කරයි; `Sharded<T>` මගින් සෑම core එකකටම කැපවූ thread එකක් මත `!Send` service instance එකක් තබා ගනිමින් cross-core invocation entry එකක් සපයයි. `Sharded` සෘජුවම එක් එක් shard තුළ ඇති `SpawnInbox` සහ wake slot `WakeSlot` භාවිත කරයි, `SpawnHub` හෝ `WakeMatrix` හරහා නොයයි. මෙම මාර්ග සියල්ලම අයිතිය පමණක් ගෙනයයි, task state බෙදා නොගනී.

## Core Features

- Lazy-allocated directed SPSC matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)` `core_cnt²` `CachePad<LazySpscRing<T>>` headers පමණක් allocate කරනවා, slot arrays first write එකේදී allocate වෙනවා. Uncommunicated directed pairs සහ unused diagonals slot memory නොයෙන්නේ. `CachePad` x86_64 සහ aarch64 වල 128-byte alignment එකක් maintain කරනවා, adjacent directed pairs cache line contention කරන්නේ නැහැ. Matrix එක `!Sync` වෙනවා, `split` core එකකට unique `CoreEndpoint` එකක් cut out කරනවා; endpoint එක `Send` නමුත් `!Sync`, ring එකකට producer thread එකක් සහ consumer thread එකක් පමණක් තිබෙන බලගත වෙනවා.
- Segmented boxless MPSC inbox: `MpscInbox<T>` අගයන් සෘජුවම `hio_queue::MpscSeg<T>` ලෙස ගබඩා කරයි, පළමු enqueue එකට පෙර allocate නොකරයි, ස්ථාවර traffic 64-slot blocks ලෙස නැවත භාවිත කර spare blocks දෙකක් රඳවා ගනී, තවදුරටත් සෑම message එකකටම boxing නොකරයි. Enqueue කිරීමේදී පළමුව `pending_cnt.fetch_add(1, Release)` කර පසුව අගය ලියයි, sleep edge එකේ නැවත පරීක්ෂා කිරීමේදී publish වෙමින් පවතින elements මග හැරෙන්නේ නැත; `try_pop` මගින් ගත් පසු `fetch_sub(1, Release)` කරයි, ස්ථානය ගෙනගෙන නමුත් publish නොකළ element එකක් හමුවූ විට spin නොකර backoff කරයි, `trim_spare` මගින් spare blocks ආපසු ලබා දිය හැක. Producer handle `MpscPush<'_, T>` සහ `InboxTx<T>` `Sync` implement කර බහු producer shared writes සඳහා සහාය දක්වයි, `InboxRx<T>` සහ `MpscInbox` single-byte lock-free wake slot `InboxWaker` හරහා zero-polling `recv_async` සහ `drain_async` සපයයි.
- නින්දා ආශ්ථා බොදවීම: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` අවස්ථා හතරෙන් දෙපාර්ශවයක් සමාලෝචනය කරයි, අවස්ථා යන්ත්‍රය `hio_queue::SleepGate` ඔස්සේ භාවිතා කර, ජාලිකා හා අනෙක් hio ආදාර සමඟ එකම Dekker ආශ්ථා එකම දෙසට අවසන් කරයි. ජනකය ප්‍රථමයෙන් තොරතුර ප්‍රකාශනය කර, `light_barrier` අනුග්‍රහය කර, අවස්ථාව කියවයි; `CORE_SLEEPING -> CORE_PENDING` සිහින් ආශ්ථා මිතය පමණක් `RemoteWake` පද්ධතියට ඇතුළු වීමට උරා ගනී, පසුපැති පිළිගැනීමෙන් පසු `CORE_NOTIFIED` සැකසේ. `CORE_PENDING` සමඟ ගැටෙන ජනකය මෙම පිළිගැනීම අවසන් වන තාක්කු රැඳී සිටී, ලැබුණු පිළිගැනීම දැනුම් දී සිටින බව පවත්වන්නේ නැත; බොදවීම අසාර්ථක වූ විට ආශ්ථාව `CORE_SLEEPING` දෙසට ආපසු ගනී, ඊළඟ ජනකය (හෝ අභයාත්මකය පුනරාවර්තනය) බොදවීම නැවත අරඹයි. පාරිභෝගිකය `prepare_sleep` ප්‍රථමයෙන් නින්දා අවස්ථාවට පිවිසෙයි (මෙම ක්‍රියාව සම්පූර්ණ ක්‍රියාත්මක වර්තන ලිපිකරණ බෆර් අයදුම ස්වාභාවිකව ආවරණය කරයි), පසුව ලැයිස්තුව නැවත පරීක්ෂා කරයි, තාත්වික වශයෙන් කාර්යයක් නොමැති විට පමණක් රැඳවීම ඉඩ දෙයි; රැඳවීමෙන් පසු `finish_sleep` කැඳවයි. `WakeMatrix<R>` සෑම ඉරිමූලිකාවක් සඳහා ස්වාධීන කැෂ්-රේඛා-සමාලෝචිත දොරක් සුරකින අතර, `new` ඔස්සේ ස්වාධීනව ගොඩනගා ගත හැක, `new_with_state` ඔස්සේ ජාලිකාවේ `CoreState` බෙදාහරවිය හැක.
- දුරස්ථව `!Send` future ක්‍රියාත්මක කිරීම: `SpawnClient::spawn_on` හි සීමාවන් වන්නේ `F: AsyncFnOnce() -> T + Send + 'static` සහ `T: Send + 'static` ය; closure පරිසරය සහ ප්‍රතිදානය thread හරහා යා යුතුය, closure එක target core තුළ ගොඩනඟන future එක `!Send` විය හැක, `Rc`, `Cell`, `RefCell` දරාගත හැක. Target core එක thread එක `CoreContext` වෙත පිවිසීමෙන් පසු closure එක ක්‍රියාත්මක කරයි, සහ future එක `try_spawn_local` මගින් schedule කරයි; panic එක අල්ලාගෙන `MeshError::TaskPanicked` බවට පරිවර්තනය කරයි. ප්‍රතිඵලය `RemoteJoinHandle<T>` හරහා ආපසු ලැබේ, එම handle එක `hio_queue::Oneshot` lock-free single-value channel මත පදනම් වේ, target core එක ප්‍රතිඵලය publish කරන විට lock නොකරයි, මුල් core, තෙවන core හෝ බාහිර executor තුළ await කළ හැක; handle එක ඉවත දැමීමෙන් ඇති වන්නේ awaiting එක ඉවත් වීම පමණි, task එක cancel නොවේ. Task එක පළමුව enqueue කර පසුව wake කරයි, එබැවින් `spawn_on` මගින් `(RemoteJoinHandle<T>, Result<()>)` ආපසු දෙයි: පිටතින් ඇති එක පෙන්නුම් කරන්නේ enqueue නොවීම පමණි, ඇතුළත ඇති එක enqueue වූ task එකේ wake ප්‍රතිඵලය වාර්තා කරයි. Wake අසාර්ථක වූ විට `MeshError::WakeFailed` ආපසු දෙයි, task එක තවමත් inbox තුළ ඇත, handle එක තවමත් වලංගුය, ඇමතුම්කරු `SpawnClient::notify` මගින් wake නැවත උත්සාහ කර පසුව සාමාන්‍ය ලෙස handle එක await කර ප්‍රතිඵලය ලබා ගනී, නැවත යොමු කිරීම අවශ්‍ය නැත, ප්‍රතිඵලයද නැති නොවේ.
- සමමිතික ඛන්ඩ කන්ටේනරය: `Sharded<T>` සෑම කේරුවක් සඳහාම විශේෂිත ඥාලයක් මත `!Send` සේවා ඔදාහරණයක් නිර්මාණය කරයි; `invoke_on` / `invoke_on_all` / `map_reduce` හරහා කේරු අතර කැඳවීම් සිදු කර ප්‍රතිඵල ඒකාග්‍රකරණය කරයි; `stop` මුලින්ම කාර්ය ඉවත් කිරීමෙන් පසුව එකින් එක නැවත ලබා ගනී. `invoke_on` උද්දීපනයක් එක් වරක් පමණක් නිකුත් කරයි: කාර්යය එම ඛන්ඩයේ `SpawnInbox` ට ලියැවුණු පසු, ඛන්ඩයේම මූල උද්දීපකය ඉලක්ක Future එක ලකුණු කර චක්‍රය උද්දීපනය කරයි; ඛන්ඩ චක්‍රය සහ නවත්වන සංඛ්‍යාතනය එකම අභ්‍යන්තර රාක්ෂ රහිත උද්දීපන ස්ථානය `WakeSlot` බෙදාගනී, පරණ උද්දීපකය ප්‍රතිස්ථාපනය කරන විට පරණ පෙට්ටිය විශ්‍රාම දාමයට අතැන් කර ඇත, ස්ථානය විග්‍රහණය වන තුරට රැකී. ආරම්භක ඇතුල්වීම් තුන් මට්ටමකට බෙදේ: `start_with` ඒකක පරාමිතියකින් ආරම්භ කරයි, `start_with_arg` සෑම කේරුවකටම පරාමිතියක් ලබා ගනී, `start_with_enter` ධාවකය ස්ථාපිත වූ පසුව, කාර්ය ඥාලය සමඟ ඉවත් වන තුරට ජීවත් වන ප්‍රවේශ ආරක්ෂකයක් ස්ථාපනය කර `init` සහ සියලුම කැඳවීම් ආවරණය කරයි; `start_with_enter_tick` ඛන්ඩ චලකයට කැඳවුම්කරු runtime හි ස්ථායිකරණ මිනුම අනුගමනය කරයි. `core_cnt`, `stop` සහ `stop_blocking` ඛන්ඩ ගණන සහ අසංක්‍රීය හෝ සංක්‍රීය වසා දැමීම පිතාරනය කරයි.
- සොකට් බෙදාහැරීම: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` හර සංඛ්‍යාව, රිං ධාරිතාව, අවදි කිරීමේ න්‍යාසය සහ තේරීමේ ප්‍රතිපත්තිය ස්ථිර කරන අතර, `split` මඟින් හරයකට එක `SockCorePort` බැගින්ද, බෙදාගත් `Arc<CoreLoadTable>` හා `Arc<WakeMatrix<R>>` ද ලබා දේ. `CoreLoadTable` හි හරයකට cache line එකකට පෙළගැසූ `AtomicU32` එකක් ඇත; `SelectPolicy::PowerOfTwo` relaxed කියවීම් දෙකක් පමණක් සිදු කර නියත කාලය තුළ ඉලක්කය තෝරා ගන්නා අතර, `RoundRobin` වරායට පුද්ගලික cursor එකක් භාවිත කරයි, `LeastLoaded` රේඛීයව ස්කැන් කරයි; අහඹු මූලාශ්‍රය `fastrand::Rng` වන අතර, බීජය ඇමතුම්කරු විසින් ලබා දේ. සෑම බෙදාහැරීමකදීම පළමුව `OwnedConnGuard::acquire` මඟින් ඉලක්කගත පැටවුම් ස්ථානය අත්පත් කර ගනු ලබන අතර, රිං එක පිරී ඇති විට, අවලංගු කිරීමේදී හෝ වසා දැමීමේදී, envelope එක විනාශ වීමත් සමඟ එය ස්වයංක්‍රීයව පෙර තත්ත්වයට හරවනු ලැබේ. ඉලක්කගත හරය `try_recv_from` හෝ `drain_inbox` හරහා `AdoptedSock<S>` ලබා ගන්නා අතර, සොකට්ටුව ජීවමාන තුරු පැටවුම් ගණන පවතී. guard එක නිදහස් කළ පසු එම හරයේ ගණන එකකින් අඩු වන අතර, වෙනත් සම්බන්ධතා නොමැති විට එය ශුන්‍ය වේ. `dispatch_to` නියමිත හරයට සෘජුවම යවන අතර, `try_recv_envelope_from` guard එකක් සහිත `SockEnvelope<S>` නැවත ලබා ගනී; `new_from_remote_li` හරයකට wake handle බැගින් භාවිත කරමින් dispatcher එකක් සෘජුවම සාදන අතර, `load_table` / `wake_gate` / `has_pending` කම්කරු නූල්වලට විමසීම සඳහා සැපයේ.

## ඛණ්ඩකාරි ඉතිහාසය

- `src/lib.rs`: module declarations, crate root re-exports, crate-level docs සහ global lint constraints.
- `src/error.rs`: `MeshError` failure branches සහ `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` සහ core-wise endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` සහ producer handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` හතර-අවස්ථා ආශ්ථා හා `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` හා `hio_queue::Oneshot` පදනම් `RemoteJoinHandle`.
- `src/sharded/`：`Sharded<T>` සමමිති ඛන්ඩකාරී වාහකය, සෑම ඛන්ඩයකම ඇතුල්වීම් පෙට්ටිය, අවදි කිරීමේ ස්ලොට්, ආරම්භ අත්තේල්ය, නවත්වන සංඥාව සහ කාර්ය ත්‍රේඩය ජීවන චක්‍රය ඇතුළත්; කාර්ය ත්‍රේඩය ස්ටැක් අවම මට්ටම රන්ටයිම් සමඟ සමානයි.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` සහ `SelectPolicy`.
- `examples/spawn_dispatch.rs`: remote `!Send` future execution සහ core-wise socket dispatch complete demo.

## භාවිතය හා අතුරු මුහුණත

පහත complete runnable example එක `examples/spawn_dispatch.rs` ට correspond වෙනවා:

```rust
//! ව්‍යාපාරික ඉරිමූලිකාවක `!Send` අනාගතයක් ක්‍රියාත්මක කර, mesh ඉරිමූලිකා අතර සොකට් බෙදාහරවයි.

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

/// දුරස්ථව උත්පාදනය වූ ව්‍යාපාරික ඉරිමූලිකාවක් පිළිගනී.
const SPAWN_CORE: usize = 0;

/// බෙදාහැරීමේකරුට දෙන සොකට් සංඛ්‍යාව.
const CONN_CNT: usize = 16;

/// බෙදාහැරීමේකරය ආවරණය කරන ඉරිමූලිකා සංඛ්‍යාව.
const CORE_CNT: usize = 3;

/// වළල්ල ධාරිතාව: සෑම බෙදාහරවූ සොකට් එකක්ම ගත හැකි අතර, රැංචි ප්‍රමාණය නිසා ආපසු ගැනීමක් නොවේ.
const RING_CAP: usize = CONN_CNT;

/// සෑම චක්‍රයකටම ව්‍යාපාරික තෛරික් විසින් සැලසුම් කරන කාර්ය හා අනාගත ඉතිහාස.
const BUDGET: usize = 32;

/// රේඛීය සොකට් අනුකරණය: `Copy` නොවන අතර, බෙදාහැරීමේදී තාත්වික විස්තාරකයක් ලෙස ගෙන යනු ලැබේ.
struct MockUnboundSock {
  /// ගොඩනැගිලි විස්තාරකය වෙනුවට ඒකාකාර හැඳුනුම.
  fd_id: usize,
}

/// සොකට් හැඳුනුමෙන් උප්පන්නා නිශ්චිත ප්‍රතිපාර්ශව ලිපිගතිය.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// අසීමිත පාර්ශවයක් ඔස්සේ මූලික බොදවීම හැන්ඩ්ලය.
///
/// නින්දා නැවත පරීක්ෂාව හා රැඳවීම අතර යවන බොදවීම් ලැයිස්තුවේ රැඳී සිටී, එබැවින්
/// ව්‍යාපාරික තෛරික් දැනටමත් සිදු වූ දැනුම් දීමක අවහිර නොවේ.
#[derive(Clone)]
struct ParkWake {
  /// රැඳී සිටින ව්‍යාපාරික තෛරික් බොදවයි.
  tx: Sender<()>,
}

impl ParkWake {
  /// ව්‍යාපාරික තෛරික් දරන පිළිපිදීම සහ අනුරූප හැන්ඩ්ලය සාදයි.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// කිසි විටෙක රැඳුණු ඉරිමූලිකාවක් සඳහා හැන්ඩ්ලයක් සාදයි.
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

/// අපේක්තා තෛරික් රැඳී සිටීම ඉවත් කරන ස්ථානීය කාර්ය බොදවන්නා.
struct ThreadWake {
  /// `block_on` තුළ අවහිර වූ තෛරික්.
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

/// අභයාත්මක තෛරික් මත `fut` සම්පූර්ණ වන තෙක් චාලනය කරයි.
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

/// ඉරිමූලිකාවක් සඳහා උත්පාදිත කාර්ය හා ස්ථානීය කාර්ය හිස් කරයි, `stop` සැකසෙන තෙක්.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ප්‍රථමයෙන් ඛණ්ඩකාරී කාර්ය චාලනය කරයි, පසුව නින්දා දොරේ සම්පූර්ණ බාධකය යටතේ
    // ආගාමී ලැයිස්තුව හා ස්ථානීය පාර්ශවය නැවත පරීක්ෂා කරයි, පසුව රැඳවීමට ඉඩ දෙයි.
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

/// `SPAWN_CORE` මත `!Send` අනාගතයක් ක්‍රියාත්මක කර ප්‍රතිපාදනය රැඳී සිටී.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // අභ්‍යන්තර ප්‍රතිඵල වාර්තාව, දැනටමත් පෝලිමට ඇතුළත් කර ඇති කාර්යයේ අවදි කිරීමේ ප්‍රතිඵලය වාර්තා කරයි; අවදි කිරීම නැවත උත්සාහ කිරීමට සිදු වුවද, හැන්ඩ්ල් එක තවමත් වලංගු වේ.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // `Rc<Cell>` ස්ථානීය විචල්‍ය දෙකක් මෙම අනාගතය `!Send` කරයි; දෙකම
      // ව්‍යාපාරික ඉරිමූලිකාවේ පමණක් සාදා භාවිතා කරයි, අභයාත්මක තෛරික් නොවේ.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // රැඳී සිටින ව්‍යාපාරික තෛරික් මුදා දා, ඊට දූම් පිරිසැලසුම නවතුන් අවධානය නිරීක්ෂණය කරයි.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// වාර්ගික අහඹු තෝරාගැනීමෙන් සිම්පූල සොකට් බෙදාහරවයි, භාර ඉවත් කිරීම පරීක්ෂා කරයි.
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

  // ඉරිමූලිකා 0 ස්වීකාරකය ලෙස ක්‍රියා කරයි: සෑම සොකට් එකක්ම වාර්ගික අහඹු
  // ක්‍රමවේදයෙන් තෝරා, ඉලක්ක ඉරිමූලිකාවේ දිශානිශ්චිත වළල්ල මඟින් ගෙන යනු ලැබේ.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // සෑම භූමියක්ම ආපසු ඉරිමූලිකාවට යවන සොකට් හිස් කරයි.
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

  // පිළිගත් සොකට් ඉවත් කිරීම සියලු ආවරණ මුදා දා, භාර මාත්‍රිකාව ශූන්‍ය කරයි.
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

## Design Background

ඉරිමූලිකා අතර සන්නිවේදනය සඳහා සාමාන්‍ය ක්‍රමවේද දෙකක්: ගෝලීය පාර්ශවයක් එකම බෙදාහරවීම, හෝ ඉරිමූලිකා සෑම යුගලයක් සඳහා ස්වාධීන පාර්ශවයක් ගොඩනගා ගැනීම. ගෝලීය පාර්ශවයකට ගෝලීය සමාලෝචනය අවශ්‍ය වන අතර, ඉරිමූලිකා වැඩි වන තරමට තරඟය දැඩි වේ; ස්වාධීන පාර්ශවයන් තරඟය ඉරිමූලිකා යුගලයකට සීමා කරයි, නමුත් `core_cnt²` වළල්ලු ආසන මතකය උක්තින් සන්නිවේදන ප්‍රමාණය ටිකටි ඉක්මවා යයි. `hio_mesh` ස්වාධීන පාර්ශවයේ උපද්‍රෝෂ-රහිත ස්වභාවය පවත්වා ගනී, ආසන පරිනිෂ්පාදනය ප්‍රථම ලිපිකරණය දක්වා ප්‍රමාද කරයි: නිර්දිෂ්ට පිරිවැ `core_cnt²` වළල්ලු ශිර්ෂ හා `core_cnt` බොදවීම දොර පමණක් වන අතර, තාත්වික පිරිවැ සක්‍රීය දිශානිශ්චිත යුගල වර්ධනයත් සමඟ වර්ධනය වේ. නිෂ්ක්‍රිය ඉරිමූලිකා යුගලය ආසන පරිනිෂ්පාදනයක් නොකරයි, කැෂ් රේඛා තරඟයකටත් මුල නොදේ.

නින්දා ආශ්ථා සැලසුම දෙපාර්ශවයේ පිරිවැ අසමමිතියට ගොඩනැගිලි ය. ජනකය සෑම තොරතුරක් සඳහාම `light_barrier` එකක් හා අවස්ථා කියවීමක් පමණක් කරයි, `CORE_RUNNING` හෝ `CORE_NOTIFIED` ඉලක්ක පද්ධති කථනයක් අනුග්‍රහය නොකරයි; පාරිභෝගිකය සෑම රැඳවීමක් සඳහාම `heavy_barrier` එකක් පමණක් කරයි, නින්දා අවස්ථාවට ඇතුළු වූ පසු ලැයිස්තුව නැවත පරීක්ෂා කර බොදවීම් උදාසීන ඡන්දා ආවරණය කරයි. `CORE_SLEEPING` සිට `CORE_PENDING` දක්වා පිළිගැනීම කරන ජනකය පමණක් පසුපැති බොදවීම උරා ගනී, පසුපැති පිළිගැනීමෙන් පසු `CORE_NOTIFIED` ප්‍රකාශනය කරයි; අසාර්ථක වූ විට ආශ්ථාව `CORE_SLEEPING` දෙසට ආපසු ගනී, පසුපස ජනකයන්ගේ දැනුම් දීම මෙම බොදවීම නැවත අරඹයි. `CORE_PENDING` මාර්ගයේ පිළිගැනීම සමඟ ගැටෙන ජනකය එය අවසන් වන තාක්කු රැඳී සිටී, එබැවින් "පිළිගත් නමුත් කිසි විටෙක ලැබුණු" ආශ්ථාව දැනුම් දී සිටින බවට සැලකීමක් සිදු නොවේ. දොර ඉරිමූලිකාවක් සඳහා ස්වාධීන කැෂ් රේඛාවකට පුරවන අතර, එක් ජනකයක දැනුම් දීම ආසන්න ඉරිමූලිකාවේ නින්දා අවස්ථාව අපාදාන නොකරයි.

Socket placement quadratic random selection භාවිතා කරනවා: time එකකට core දෙකක relaxed counts read කරලා lighter one select කරනවා, global lock අවශ්‍ය නැහැ, all cores atomic snapshot අවශ්‍ය නැහැ. `CoreLoadTable` counters independent, selection result placement hint පමණක්, synchronization point නැහැ; true correctness `OwnedConnGuard` guarantee කරනවා, ring full, cancel, close envelope drop එකේදී occupancy එක precise rollback කරනවා. Selector state port එකෙන් local core එකේ remain කරනවා, `PowerOfTwo` සහ `RoundRobin` constant time, `LeastLoaded` linear scan.
