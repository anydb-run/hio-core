# hio_mesh

hio ৰাণ্টাইমৰ ক্ৰছ-কৰ কমিউনিকেচন লেয়াৰ, যি শেয়াৰ্ড মেমৰী মাল্টি-কৰ আৰু থ্ৰেড-বাইণ্ডেড ৰাণ্টাইমৰ বাবে। ই প্ৰতিটো কোৰ-যোৰৰ বাবে এটা দিশনিৰ্দেশিত এক-প্ৰ'ডিউছাৰ-এক-কনচিউমাৰ চেনেল ধৰি ৰাখে, প্ৰতিটো কোৰৰ বাবে একটা ইনবক্স ধৰি ৰাখে য'ত বাহ্যিক প্ৰ'ডিউছাৰবোৰে সমান্তৰালভাৱে লিখিব পাৰে, আৰু স্লিপ-এজৰে ক্ৰছ-কৰ ৱেকআপ সমন্বয় কৰে।

চেনেল আৰু ইনবক্সৰ ওপৰত তিনিটা উপ-ব্যৱস্থা প্ৰদান কৰা হয়: `SockDispatcher`-এ লিষেনিং পক্ষত পোৱা অনবাইণ্ড ছকেটসমূহ লোড অনুসৰি বিভিন্ন কোৰত বিতৰণ কৰে; `SpawnHub`-এ কোৰ অনুসৰি ইনবক্স স্থাপন কৰি সেইবোৰক worker আৰু client-লৈ বিভক্ত কৰে, `SpawnClient::spawn_on`-এ `!Send` future নিৰ্দিষ্ট কোৰত নিষ্পাদনৰ বাবে প্ৰেৰণ কৰে; `Sharded<T>`-এ প্ৰতিটো কোৰৰ বাবে স্বতন্ত্ৰ থ্ৰেডত `!Send` নহোৱা সেৱা ইনষ্টেন্সৰ এটা কপি ৰাখে আৰু কোৰ-অন্তৰ্গত কলৰ প্ৰৱেশপথো প্ৰদান কৰে। `Sharded`-এ প্ৰতিটো শাৰ্ডৰ ভিতৰৰ `SpawnInbox` আৰু জাগৰণ স্লট `WakeSlot` প্ৰত্যক্ষভাৱে ব্যৱহাৰ কৰে, `SpawnHub` বা `WakeMatrix`ৰ মাজেৰে নাযায়। এই পথসমূহে কেৱল মালিকানা স্থানান্তৰ কৰে, কাৰ্যৰ অৱস্থা শ্বেয়াৰ নকৰে।

## মৌলিক বৈশিষ্ট্য

- Lazy allocation কৰা directed SPSC matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)`-এ কেৱলৈ `core_cnt²` টা `CachePad<LazySpscRing<T>>` header allocation কৰে, slot array প্ৰথম লিখোঁটাৰ সময়তহে allocation কৰা হয়। অসংবাদিত directed pair আৰু অব্যৱহৃত diagonal-বোৰে slot memory অধিকাৰ নকৰে। `CachePad` x86_64 আৰু aarch64-ত 128 byte-ত align কৰা, আকাৰ পৰা directed pair-সমূহে cache line contention নকৰে। Matrix-টো `!Sync`, `split`-এ প্ৰতিটো core-ৰ বাবে unique `CoreEndpoint` আঁতৰায়; endpoint-বোৰ `Send` কিন্তু `!Sync`, যাৰ দ্বাৰা প্ৰতিটো ring-ত কেৱল এক producer thread আৰু এক consumer thread থাকে বুলি নিশ্চিতি দি।
- বিভাজিত, বক্সবিহীন MPSC ইনবক্স: `MpscInbox<T>`-এ প্ৰত্যক্ষভাৱে `hio_queue::MpscSeg<T>`-ৰ জৰিয়তে মানসমূহ সংৰক্ষণ কৰে; প্ৰথমবাৰ কিউত সংযোজনৰ আগতে কোনো বণ্টন নকৰে, স্থিৰ ট্ৰেফিকত 64টা স্লটৰ ব্লক পুনৰ ব্যৱহাৰ কৰি দুটা ব্যাকআপ ব্লক ৰাখে, আৰু প্ৰতিটো বাৰ্তাৰ বাবে আৰু বক্সিং নকৰে। কিউত সংযোজনৰ সময়ত প্ৰথমে `pending_cnt.fetch_add(1, Release)` কৰি তাৰ পিছত মান লিখে; নিদ্ৰা-সীমাৰ পুনৰ পৰীক্ষাই প্ৰকাশিত হৈ থকা উপাদানবোৰ বাদ নিদিয়ে। `try_pop`-এ উপাদান উলিয়াই লোৱাৰ পিছত `fetch_sub(1, Release)` কৰে; স্থান সংৰক্ষিত হৈও প্ৰকাশ নোহোৱা উপাদান পালে বৰং পিছুৱাই যায়, খালী চক্ৰ নকৰে, আৰু `trim_spare`-এ ব্যাকআপ ব্লকসমূহ ঘূৰাই দিব পাৰে। প্ৰযোজক হেণ্ডল `MpscPush<'_, T>` আৰু `InboxTx<T>`-এ `Sync` বাস্তৱায়ন কৰি একাধিক প্ৰযোজকে লিখা শ্বেয়াৰ কৰাটো সমৰ্থন কৰে; `InboxRx<T>` আৰু `MpscInbox`-এ একক-বাইটৰ লকবিহীন জাগৰণ স্লট `InboxWaker`ৰ জৰিয়তে শূন্য-প'লিং `recv_async` আৰু `drain_async` প্ৰদান কৰে।
- স্লিপ-এজ ৱেকআপ: `CoreWakeGate<R>`-এ `CORE_RUNNING`、`CORE_SLEEPING`、`CORE_PENDING`、`CORE_NOTIFIED` চাৰিটা অৱস্থাই দু পক্ষৰ সমন্বয় কৰে, ষ্টেট মেচিনে `hio_queue::SleepGate` পুনৰ্ব্যৱহাৰ কৰে, এক্সিকিউটৰ আৰু অন্যান্য hio উপাদানৰ সৈতে একেটাই Dekker এজ বন্ধ কৰে। প্ৰ'ডিউছাৰে প্ৰথমে বাৰ্তা প্ৰকাশ কৰে, `light_barrier` চলাই অৱস্থা পঢ়ে; মাত্ৰ `CORE_SLEEPING -> CORE_PENDING` এই সচল এজতে `RemoteWake` কল কৰি ক'ৰ্নেলে প্ৰৱেশ কৰে, ব্যাকএণ্ড গ্ৰহণ কৰাতকৈ `CORE_NOTIFIED` নিৰ্ধাৰিত কৰে। `CORE_PENDING`-ত পকা প্ৰ'ডিউছাৰে এই ক্লেইম সম্পূৰ্ণ হ'ললৈ অপেক্যা কৰে, নাপাওনী ক্লেইমক ন'টিফাইড বুলি গণি নকৰে; ৱেকআপ ব্যৰ্থ হ'লে এজ `CORE_SLEEPING`-ত ঘূৰাই দিয়ে, পৰৱৰ্তী প্ৰ'ডিউছাৰে (বা কলকাৰে ৰিট্ৰাই কৰি) ৱেকআপ পুনৰ আৰম্ভ কৰে। কনচিউমাৰে `prepare_sleep`-ত প্ৰথমে স্লিপ-স্টেটত প্ৰৱেশ কৰে (এই ক্ৰিয়াত সকলো-প্ৰচেছ ৰাইট বাফাৰ ফ্লাছ স্বয়ংক্ৰিয়), তাৰপিছত কিউৰ পুনঃপৰীক্ষা কৰে, বাৰকামে প্ৰকৃততে কাম নাই নহ'লে কেৱল তেতিয়াহে হেং কৰিব পাৰে; হেংৰ পিছত ঘূৰি আহিলে `finish_sleep` কল কৰে। `WakeMatrix<R>`-এ প্ৰতিটো কোৰৰ বাবে এটা স্বতন্ত্ৰ কেশ-লাইন-এলাইনেড গেট ৰাখে, `new`-এ স্বতন্ত্ৰ অৱস্থা সৃষ্টি কৰিব পাৰে, `new_with_state`-এ এক্সিকিউটৰৰ `CoreState` শেয়াৰ কৰিব পাৰে।
- দূৰৱৰ্তীভাৱে `!Send` future নিষ্পাদন: `SpawnClient::spawn_on`-ৰ বাধ্যতামূলক চৰ্তসমূহ হৈছে `F: AsyncFnOnce() -> T + Send + 'static` আৰু `T: Send + 'static`। ক্ল'জৰ পৰিৱেশ আৰু আউটপুটক থ্ৰেড-অন্তৰ্গত কৰিব লাগে; লক্ষ্য কোৰত নিৰ্মিত ক্ল'জৰ future-টো `!Send` হ'ব পাৰে আৰু ই `Rc`, `Cell` বা `RefCell` ধাৰণ কৰিব পাৰে। লক্ষ্য কোৰৰ থ্ৰেডটো `CoreContext`-ত প্ৰৱেশ কৰাৰ পিছত ক্ল'জটো নিষ্পাদন কৰি `try_spawn_local`ৰ জৰিয়তে future-টো শ্বেডিউল কৰে; panic ধৰি পেলাই `MeshError::TaskPanicked`-লৈ ৰূপান্তৰ কৰা হয়। ফলাফল `RemoteJoinHandle<T>`ৰ জৰিয়তে ঘূৰাই দিয়া হয়। এই হেণ্ডলটো `hio_queue::Oneshot`ৰ লকবিহীন একক-মান চেনেলৰ ওপৰত নিৰ্মিত; লক্ষ্য কোৰে ফলাফল প্ৰকাশ কৰাৰ সময়ত লক নকৰে, আৰু মূল কোৰ, তৃতীয় কোৰ বা বাহ্যিক এক্সিকিউটৰত ইয়াৰ অপেক্ষা কৰিব পাৰি। হেণ্ডলটো ফেলি দিলে কেৱল অপেক্ষা বাতিল হয়, কাৰ্যটো বাতিল নহয়। কাৰ্যটো প্ৰথমে কিউত সংযোজিত হৈ তাৰ পিছত জাগ্ৰিত হয়; সেয়েহে `spawn_on`-এ `(RemoteJoinHandle<T>, Result<()>)` ঘূৰাই দিয়ে—বাহ্যিক ৰেজাল্টে কেৱল কাৰ্যটো কিউত সংযোজিত নহয় বুলি জনায়, আৰু আভ্যন্তৰীণ ৰেজাল্টে কিউত সংযোজিত কাৰ্যৰ জাগৰণৰ ফলাফল প্ৰকাশ কৰে। জাগৰণ বিফল হ'লে `MeshError::WakeFailed` ঘূৰাই দিয়া হয়; কাৰ্যটো তেতিয়াও ইনবক্সত থাকে আৰু হেণ্ডলটো বৈধ হৈ থাকে। কলাৰ পক্ষে `SpawnClient::notify` ব্যৱহাৰ কৰি জাগৰণ পুনৰ চেষ্টা কৰাৰ পিছত সাধাৰণভাৱে হেণ্ডলটো await কৰি ফলাফল লাভ কৰিব পাৰে; পুনৰ প্ৰেৰণৰ প্ৰয়োজন নহয় আৰু ফলাফলো হেৰাই নাযায়।
- সমমিত শাৰ্ডেড কণ্টেইনাৰ: `Sharded<T>`-এ প্ৰতিটো ক'ৰৰ বাবে একান্ত থ্ৰেডত এটা `!Send` সেৱা ইনষ্টেন্স সৃষ্টি কৰে, `invoke_on` / `invoke_on_all` / `map_reduce`-এ ক'ৰসমূহৰ মাজত কল কৰি ফলাফল একত্ৰিত কৰে, `stop`-এ প্ৰথমে টাস্কসমূহ খালী কৰি তাৰ পিছত এটা এটাকৈ পুনৰুদ্ধাৰ কৰে। `invoke_on`-এ কেৱল এবাৰ জাগৰণ পঠায়: টাস্কটো সেই শাৰ্ডৰ `SpawnInbox`-ত লিখাৰ পিছত, শাৰ্ডৰ নিজৰ root waker-এ একে সময়তে target Future-টো চিহ্নিত কৰে আৰু লুপটো জাগায়; শাৰ্ড লুপ আৰু stop signal-এ একেই ভিতৰৰ lock-free wake slot `WakeSlot` ব্যৱহাৰ কৰে, পুৰণি waker সলনি কৰোঁতে কেৱল পুৰণি box-টো retirement linked list-ত ওলমাই ৰাখে, slot-টো destruct হোৱাৰ পিছতহে মুকলি কৰে। Startup entry তিনি স্তৰত: `start_with`-এ unit parameter-ৰে আৰম্ভ কৰে, `start_with_arg`-এ প্ৰতি ক'ৰৰ parameter লয়, `start_with_enter`-এ driver স্থাপন হোৱাৰ পিছত এটা entering guard ইনষ্টল কৰে যি worker thread-ৰ সৈতে exit পৰ্যন্ত জীয়াই থাকে, আৰু `init` আৰু সকলো call সামৰি লয়; `start_with_enter_tick`-এ shard executor-ক caller ৰ runtime-ৰ timer tick ব্যৱহাৰ কৰিব দিয়ে। `core_cnt`, `stop` আৰু `stop_blocking`-এ ক্ৰমে shard সংখ্যা আৰু asynchronous বা synchronous বন্ধৰ তথ্য লয়।
- ছকেট ডিসপেছ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)`-এ core সংখ্যা, ring capacity, wake matrix আৰু selection policy স্থিৰ কৰে, `split`-এ প্ৰতিটো core-ৰ বাবে এটা `SockCorePort`, শেয়াৰ কৰা `Arc<CoreLoadTable>` আৰু `Arc<WakeMatrix<R>>` দিয়ে। `CoreLoadTable`-এ প্ৰতিটো core-ৰ বাবে cache line aligned এটা `AtomicU32` থাকে; `SelectPolicy::PowerOfTwo`-এ কেৱল দুবাৰ relaxed read কৰি constant time-ত target বাছনি কৰে, `RoundRobin`-এ port-private cursor ব্যৱহাৰ কৰে, `LeastLoaded`-এ linear scan কৰে; random source হৈছে `fastrand::Rng`, seed caller-এ দিয়ে। প্ৰতিবাৰ dispatch কৰোঁতে প্ৰথমে `OwnedConnGuard::acquire`-এ target load slot দখল কৰে, ring full, cancel বা close হ'লে envelope destruct হোৱাৰ সৈতে স্বয়ংক্ৰিয়ভাৱে rollback হয়। Target core-এ `try_recv_from` বা `drain_inbox`-ৰ জৰিয়তে `AdoptedSock<S>` পায়, socket জীয়াই থকালৈকে load count থাকে, guard release হোৱাৰ পিছত সেই core-ৰ count এক কমাই দিয়ে, অন্য connection নথকা হ'লে শূন্য কৰে। `dispatch_to`-এ নিযুক্ত core-লৈ পোনপটীয়াকৈ প্ৰেৰণ কৰে, `try_recv_envelope_from`-এ guard-সহ `SockEnvelope<S>` ঘূৰাই আনে; `new_from_remote_li`-এ প্ৰতিটো core-ৰ wake handle ব্যৱহাৰ কৰি পোনপটীয়াকৈ dispatcher সৃষ্টি কৰে, `load_table` / `wake_gate` / `has_pending`-এ worker thread-লৈ queryৰ বাবে দিয়ে।

## ফাইল বিন্যাস

- `src/lib.rs`: module declaration, crate root re-export, crate-level doc আৰু global lint constraint।
- `src/error.rs`: `MeshError`-ৰ প্ৰতিটো failure branch আৰু `Result<T>` alias।
- `src/spsc.rs`: `MeshSpscMatrix` আৰু প্ৰতিটো core-ৰ endpoint `CoreEndpoint`।
- `src/mpsc.rs`: `MpscInbox` আৰু producer handle `MpscPush`।
- `src/wake.rs`: `CoreWakeGate` চাৰি-অৱস্থা এজ আৰু `WakeMatrix`।
- `src/spawn.rs`: `SpawnHub`、`SpawnClient`、`SpawnWorker` আৰু `hio_queue::Oneshot`-ৰ ওপৰত আধাৰিত `RemoteJoinHandle`।
- `src/sharded/`: `Sharded<T>` সমমিত শাৰ্ডেড কণ্টেইনাৰ, ইয়াত প্ৰতিটো শাৰ্ডৰ inbox, wake slot, startup handshake, stop signal আৰু worker thread lifecycle আছে; worker thread stack-ৰ নিম্ন সীমা runtime-ৰ সৈতে একে।
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` আৰু `SelectPolicy`।
- `examples/spawn_dispatch.rs`: remote-ত `!Send` future প্ৰক্ৰিয়া আৰু core অনুসৰি socket dispatch-ৰ complete demo।

## ব্যৱহাৰ আৰু ইণ্টাৰফেচ

তলত দিয়া complete runnable example `examples/spawn_dispatch.rs`-ৰ সৈতে সংগতি ৰাখে:

```rust
//! কাম কোৰত `!Send` future চলাই, mesh-ৰ প্ৰতিটো কোৰৰ মাজত স'কেট বিতৰণ কৰা।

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

/// দূৰৱৰ্তী সৃষ্টি কৰা কাম কোৰ গ্ৰহণ কৰা।
const SPAWN_CORE: usize = 0;

/// বিতৰকক পঠোৱা স'কেটৰ সংখ্যা।
const CONN_CNT: usize = 16;

/// বিতৰকে পৰিভাৱিত কোৰৰ সংখ্যা।
const CORE_CNT: usize = 3;

/// ৰিং ক্ষমতা: প্ৰতিটো বিতৰিত স'কেট স্থান দিব পাৰে, কিউ পূৰ্ণতকৈ ৰিবাউন্ড নহয়।
const RING_CAP: usize = CONN_CNT;

/// প্ৰতি-ৰাউণ্ড কাম থ্ৰেডে প্ৰসাৰিত কাম আৰু টাৰ্কাবল বাজেট।
const BUDGET: usize = 32;

/// ৰৈখিক স'কেট অনুকৰণ: `Copy` নহয়, সেয়ে বিতৰণৰ সময়ত প্ৰকৃত ডেছ্কৰিপ্টৰৰ দৰে স্থানান্তৰিত হয়।
struct MockUnboundSock {
  /// ফাইল ডেছ্কৰিপ্টৰৰ সলগা একমাত্ৰ চন'হাৰ।
  fd_id: usize,
}

/// স'কেট চন'হাৰৰ পৰা নিৰ্ধাৰিত প্ৰতিপক্ষ ঠিকনা।
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// সীমা-বছৰ চেনেলে সম্ভাৱিত ৱেক হেণ্ডেল।
///
/// স্লিপ-পুনঃপৰীক্ষা আৰু হেংৰ মাজত পঠোৱা ৱেকআপ কিউত পৰি থাকে, সেয়ে
/// কাম থ্ৰেডে ইতিমধ্যে ঘটিয়া ন'টিফিকেচনত ব্লক নকৰে।
#[derive(Clone)]
struct ParkWake {
  /// হেং হৈ থকা কাম থ্ৰেডক ৱেকআপ কৰা।
  tx: Sender<()>,
}

impl ParkWake {
  /// কাম থ্ৰেডে ধৰি থকা ৰিচেভাৰ আৰু সমগামী হেণ্ডেল সৃষ্টি কৰা।
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// কতিপৰেও হেং নকৰা কোৰৰ বাবে হেণ্ডেল সৃষ্টি কৰা।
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

/// অপেক্যা থ্ৰেড হেংৰ পৰি মুক্ত কৰা ল'কাৰ টাৰ্কাব্ল ৱেকাৰ।
struct ThreadWake {
  /// `block_on`-ত ব্লক হৈ থকা থ্ৰেড।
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

/// কল থ্ৰেডত `fut` চলাই পৰিসমাপ্তলৈ ধাৱাই ৰাখি।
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

/// এটা কোৰৰ বাবে সৃষ্টি কৰা কাম আৰু ল'কাৰ টাৰ্কাবল খালী কৰে, `stop` নিৰ্ধাৰিত লগালৈ।
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step`-এ প্ৰথমে কিউত থকা কাম চলাই, তাৰপিছত স্লিপ-গেটৰ ফুল-বাৰিয়াৰত
    // ইনবক্স আৰু ল'কাৰ কিউৰ পুনঃপৰীক্ষা কৰে, তাৰপিছতহে হেংৰ অনুমতি দিয়ে।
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

/// `SPAWN_CORE`-ত `!Send` future চলাই ফলাফলৰ অপেক্যা কৰা।
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // ভিতৰৰ result-এ ইতিমধ্যে enqueue হোৱা টাস্কৰ wake result ৰিপৰ্ট কৰে; যদিও wake পুনৰ চেষ্টা কৰিব লাগে, handle তথাপিও বৈধ।
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // দুটা `Rc<Cell>` ল'কাৰ ভ্যাপৰেই future-টো `!Send` কৰে; দুয়ো কাম
      // কোৰতহে সৃষ্টি আৰু ব্যৱহাৰ হয়, কল থ্ৰেডত কতিপৰেও নহয়।
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // হেং হৈ থকা কাম থ্ৰেড মুক্ত কৰি, ল'পে ষ্টপ ফ্লগ চিনাকি কৰিব পাৰক।
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// দ্বিতীয়-বাৰ যাদৃচ্ছিক নিৰ্বাচনে ৰৈখিক স'কেট বিতৰণ কৰি ল'ড মুক্তি পৰীক্ষা কৰা।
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

  // কোৰ 0 এক্সিাপ্টাৰ হিচাপে: প্ৰতিটো স'কেট দ্বিতীয়-বাৰ যাদৃচ্ছিক
  // নীতিৰে বাছি লোৱা হয়, আৰু নিশ্চিষ্ট কোৰৰ দিশনিৰ্দেশিত ৰিংৰে স্থানান্তৰিত হয়।
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // প্ৰতিটো প'ৰ্টে নিজৰ কোৰত পঠোৱা স'কেট খালী কৰে।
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

  // গ্ৰহ কৰা স'কেটবোৰ নষ্ট কৰি সকলো গাৰ্ড মুক্ত কৰে, আৰু ল'ড টেবুল শূন্যত সোমাে।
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

## নক্সা প্ৰেক্ষাপট

ক্ৰছ-কৰ কমিউনিকেচনৰ দুটা সাধাৰণ পদ্ধতি আছে: একটা গ্ল'বাৰ কিউ শেয়াৰ কৰা, অথবা প্ৰতিটো কোৰ-যোৰৰ বাবে স্বতন্ত্ৰ চেনেল গঢ়া। গ্ল'বাৰ কিউৰ বাবে গ্ল'বাৰ সিংক্ৰণিসেশ্বন প্ৰয়োজন, কোৰৰ সংখ্যা বঢ়িলে কনটেছন বঢ়ে; স্বতন্ত্ৰ চেনেলে কনটেছন দুটা কোৰৰ মাজত সীমিত কৰে, কিন্তু `core_cnt²` টা ৰিং-ৰ ছ'ট মেমৰিয়ে প্ৰকৃত কমিউনিকেচন পৰিমাণতকৈ বহুত বেছি হ'ব পাৰে। `hio_mesh`-এ স্বতন্ত্ৰ চেনেলৰ লক-বছৰ বৈশিষ্ট্য ৰাখি, ছ'ট বণ্টন প্ৰথম লিখনিৰ সময়লৈ পিছ কৰে: স্থিৰ খৰচ মাত্ৰ `core_cnt²` টা ৰিং-হেড আৰু `core_cnt` টা ৱেক গেট, প্ৰকৃত খৰচ সক্ৰিয় দিশনিৰ্দেশিত যোৰৰ সৈতে বৃদ্ধি পায়। নিষ্ক্ৰিয় কোৰ-যোৰে নতুনকৈ ছ'ট বণ্টন নকৰে, আৰু কেশ-লাইন কনটেছন সৃষ্টি নকৰে।

স্লিপ-এজৰ নক্সা দু পক্ষৰ খৰচৰ অসমতাই লক্ষ্য কৰি কৰা। প্ৰ'ডিউছাৰে প্ৰতিটো বাৰ্তাত মাত্ৰ এবাৰ `light_barrier` আৰু এবাৰ অৱস্থা পঢ়ণ কৰে, `CORE_RUNNING` বা `CORE_NOTIFIED` নিশ্চিষ্টত সিস্টেম কল ট্ৰিগাৰ নহয়; কনচিউমাৰে প্ৰতি হেংত মাত্ৰ এবাৰ `heavy_barrier` কৰে, আৰু স্লিপ-স্টেটত প্ৰৱেশৰ পিছত কিউ পুনঃপৰীক্ষাই ল'ষ্ট ৱেকআপ উইন্ড' বন্ধ কৰে। কেৱল `CORE_SLEEPING` ৰ পৰা `CORE_PENDING` ক্লেইম কৰা প্ৰ'ডিউছাৰেহে ব্যাকএণ্ড ৱেকআপ কল কৰে, ব্যাকএণ্ড গ্ৰহণ কৰাতকৈ `CORE_NOTIFIED` প্ৰকাশ কৰে; ব্যৰ্থ হ'লে `CORE_SLEEPING`-ত ঘূৰাই দিয়ে, পৰৱৰ্তী প্ৰ'ডিউছাৰৰ ন'টিফিকেচনে এই ৱেকআপ পুনৰ আৰম্ভ কৰে। `CORE_PENDING`-ত পকা প্ৰ'ডিউছাৰে প্ৰকৃততে সম্পূৰ্ণ নহা লৈ অপেক্যা কৰে, সেয়ে "ক্লেইম হৈছে কিন্তু কতিপৰেও পাবাৰ নোৱাৰিছিল" বুলি গণি ন'টিফাইড বুলি ধৰা এজ নহয়। গেট প্ৰতি কোৰত স্বতন্ত্ৰকৈ কেশ-লাইন পূৰণ কৰে, এটা প্ৰ'ডিউছাৰৰ ন'টিফিকেচনে আটমাজিক কোৰৰ স্লিপ-অৱস্থা অবৈধ কৰি নহে।

Socket placement-ত two-choice random selection ব্যৱহাৰ কৰা হয়: প্ৰতিটোবাৰত কেৱল দুটা core-ৰ relaxed count পঢ়ি তাতৈ কম-লগতাক বাছি লয়, global lockৰ প্ৰয়োজন নাই, আৰু সকলো core-ৰ atomic snapshotৰ প্ৰয়োজন নাই। `CoreLoadTable`-ৰ counter-বোৰ স্বতন্ত্ৰ, selection result কেৱল placement hint, synchronization point নহয়; আচল correctness `OwnedConnGuard`-ই নিশ্চুত কৰে, ring পূৰ্ণ, cancel, আৰু close-ত envelope drop-ৰে প্ৰতিটোবাৰত এক exact rollback হয়। Selector state port-ৰ সৈতে local core-ত থাকে, `PowerOfTwo` আৰু `RoundRobin` constant time, `LeastLoaded` linear scan।
