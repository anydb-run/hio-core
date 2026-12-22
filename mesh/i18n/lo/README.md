# hio_mesh

ຊັ້ນການສຳພັນຂ້າມ core ຂອງ runtime hio, ສຳລັບ runtime ຫຼາຍ core ແບບໃຊ້ແຜ່ນຄວາມປາກົດຮ່ວມກັນ ແລະ thread-binding. ມັນຮັກສາທາງດາຍແບບໜຶ່ງຜູ້ຜະລິດໜຶ່ງຜູ້ບໍລິໂພກສຳລັບແຕ່ລະຄູ່ core, ຮັກສາຕູ້ຮັບສຳລັບແຕ່ລະ core ທີ່ຜູ້ຜະລິດພາຍນອກສາມາດຂຽນໄດ້ຫຼາຍເລຂະໜານກັນ, ແລະໃຊ້ຂອບການນອນເພື່ອປັບການເຮັດໃຫ້ຮູ້ການແຕກຕ່າງ core.

ເທິງຊ່ອງທາງ ແລະ ກ່ອງຮັບສານ ໄດ້ມີການສະໜອງລະບົບຍ່ອຍສາມລະບົບ: `SockDispatcher` ຈະແຈກຈ່າຍໂຊເຄັດທີ່ຍັງບໍ່ໄດ້ພັນທະຈາກຝັ່ງຟັງຢູ່ທີ່ໄດ້ຮັບໄປຍັງແຕ່ລະແກນຕາມການແຈກຢາຍໂຫມດ; `SpawnHub` ຈະສ້າງກ່ອງຮັບສານຕາມແກນ ແລະ ແຍກອອກເປັນ worker ກັບ client, `SpawnClient::spawn_on` ຈະສົ່ງ future ທີ່ `!Send` ໄປຍັງແກນທີ່ກຳນົດເພື່ອດຳເນີນການ; `Sharded<T>` ຈະຮັກສາອິນສະແຕນຊ໌ຂອງບໍລິການ `!Send` ໜຶ່ງອັນໄວ້ໃນ thread ສະເພາະຂອງແຕ່ລະແກນ ແລະ ສະໜອງຈຸດເຂົ້າເຊື່ອມສຳລັບການເອີ້ນຂ້າມແກນ. `Sharded` ໃຊ້ `SpawnInbox` ແລະ WakeSlot ສຳລັບການຕື່ນເຊື້ອ ທີ່ຢູ່ພາຍໃນແຕ່ລະພາກສ່ວນໂດຍກົງ, ບໍ່ຜ່ານ `SpawnHub` ຫຼື `WakeMatrix`. ທຸກເສັ້ນທາງເຫຼົ່ານີ້ຈະສົ່ງຜ່ານພຽງແຕ່ສິດເປັນເຈົ້າຂອງເທົ່ານັ້ນ, ບໍ່ມີການແບ່ງປັນສະຖານະຂອງ task.

## ຂໍ້ດີຫຼັກ

- Directed SPSC matrix ທີ່ assign ແບບ lazy: `MeshSpscMatrix::new(core_cnt, ring_cap)` ສ້າງສະໜາມແຕ່ພຽງ `core_cnt²` ເດັ່ງ `CachePad<LazySpscRing<T>>`, slot array ຈະຖືກ assign ເມື່ອຂຽນຄັ້ງທຳອິດ. Directed pair ທີ່ບໍ່ມີການສື່ສານ ແລະ diagonal ທີ່ບໍ່ໄດ້ໃຊ້ ບໍ່ຍຶດສະໜາມ slot. `CachePad` ທັງ x86_64 ແລະ aarch64 ທີ່ 128 ຍຸນຫຼາຍ, directed pair ທີ່ຕິດກັນບໍ່ຈະເກີດ cache line contention. Matrix ເປັນ `!Sync`, `split` ແຍກອອກ CoreEndpoint ທີ່ມີພຽງດຽວສຳລັບແຕ່ລະ core; endpoint ເປັນ `Send` ແຕ່ `!Sync`, ກຳນົດໃຫ້ແຕ່ລະ ring ມີພຽງ producer thread ດຽວ ແລະ consumer thread ດຽວ.
- ເຮືອນຮັບ MPSC ແບບແບ່ງໄລ່ບໍ່ມີກ່ອງ: `MpscInbox<T>` ຊົນຄ່າໂດຍກົງໃນ `hio_queue::MpscSeg<T>`, ກ່ອນເຂົ້າຄາຄັ້ງທຳອິດບໍ່ມີການກຳນົດທີ່ສະຖານທີ່, ໂລຫະສະຖຽດອຳນວຍໃຊ້ບລັອກ 64 ສໂດ ພ້ອມສະກັດຮັກສາບລັອກສຸດທິສອງບລັອກ, ບໍ່ໄດ້ແຍກປັນກ່ອງເລກລາຍກ່ອນໃນແຕ່ລະຂໍ້ຄວາມ. ເຂົ້າຄາກ່ອນ `pending_cnt.fetch_add(1, Release)` ຈາກນັ້ນຂຽນຄ່າ, ການກວດສອບໃໝ່ຢູ່ຂ້າງຕອບຜ່ານຂອງການນອນບໍ່ໄດ້ຫຼີ້ນອັດຕະສາມາດທີ່ກຳລັງຜະລິດ; `try_pop` ແກ້ໄດ້ຈາກນັ້ນ `fetch_sub(1, Release)`, ເມື່ອພົບອັດຕະສາມາດທີ່ມີທີ່ສຳກັບຕໍ່ບໍ່ໄດ້ຜະລິດແລ້ວ ຢ່າງການເຄື່ອນຫຼັງ ຈາກນັ້ນບໍ່ໝູນຈອມ, `trim_spare` ສາມາດກັບຄືນບລັອກສຸດທິ. ຮາກເຊີສັນຜະລິດ `MpscPush<'_, T>` ແລະ `InboxTx<T>` ຕັ້ງ `Sync` ເພື່ອຮອງຮັບການຫຼາຍຜະລິດຕະພັນສຳລັບການຂຽນ, `InboxRx<T>` ແລະ `MpscInbox` ຜ່ານຊ່ອງຫວ່າງຕອບຜ່ານບໍ່ມີ lock ອາກສອນເດັດ `InboxWaker` ໃຫ້ `recv_async` ແລະ `drain_async` ທີ່ບໍ່ມີການໝູນຈອມ.
- ການເຮັດໃຫ້ຮູ້ຂອບການນອນ: `CoreWakeGate<R>` ຕັ້ງຄ່າສະຖິຕິສີ່ແບບ `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` ເພື່ອປັບທັງສອງຂ້າມ, state machine ໃຊ້ຊຶ່ງກັນແບບ `hio_queue::SleepGate`, ຕູ້ executor ແລະ ຕົວແປ້ງ hio ອື່ນໆ ຫ້າມຂອບ Dekker ເສດທາດຽວກັນ. ຜູ້ຜະລິດເຜີຍແຜ່ຂໍ້ມູນກ່ອນ, ໃຊ້ `light_barrier` ແລ້ວຖອກສະຖິຕິ; ເຫດກະທົບໃຫ້ `CORE_SLEEPING -> CORE_PENDING` ທາງດຽວນີ້ເທົ່ານັ້ນ ຈຶ່ງໃຊ້ `RemoteWake` ເຂົ້າ kernel, ທີ່ backend ຮັບແລ້ວຈຶ່ງຕັ້ງ `CORE_NOTIFIED`. ຜູ້ຜະລິດທີ່ຕົກກັບ `CORE_PENDING` ຈະຮັບໃຫ້ການຕັ້ງຖ້ວຍນີ້ສຸດທ້າຍ, ບໍ່ນຳໃຊ້ການຕັ້ງຖ້ວຍທີ່ຍັງບໍ່ໄປຮອດເປັນໄດ້ແລ້ວ; ເມື່ອເຮັດໃຫ້ຮູ້ແພ້ ຈະຖອຍຂອບກັບ `CORE_SLEEPING`, ຜູ້ຜະລິດຕໍ່ໄປ (ຫຼື ຜູ້ໃຊ້ຄຶນໃໝ່) ຈະເລີ່ມການເຮັດໃຫ້ຮູ້ອີກ. ຜູ້ບໍລິໂພກ `prepare_sleep` ເຂົ້າສະຖານການນອນກ່ອນ (ການນີ້ມີການຟລັຊ buffer ຂຽນທັງໄປທັງມາເຊິ່ງກັນ), ຈຶ່ງກວດຊ້າ queue, ຖ້າບໍ່ມີວຽກເຮັດເລີຍ ຈຶ່ງອະນຸຍາດນອນ; ທີ່ກັບຮອດຈາກນອນ ຈຶ່ງໃຊ້ `finish_sleep`. `WakeMatrix<R>` ຮັກສາສ່ວນເຂດປ້ອງກັນ cache line ຕາມ core ທຸກຕົວ, ສາມາດໃຊ້ `new` ສ້າງສະຖິຕິດຽວ, ຫຼືໃຊ້ `new_with_state` ໃຊ້ `CoreState` ຂອງ executor ຮ່ວມກັນ.
- ການດຳເນີນຄຳສັ່ງໄກ `!Send` future: ກຳນົດການຈຳກັດຂອງ `SpawnClient::spawn_on` ແມ່ນ `F: AsyncFnOnce() -> T + Send + 'static` ແລະ `T: Send + 'static`, ບໍລິເວນຂອງ closure ແລະ ຜະລິດຕະພັນຕ້ອງຂ້າມ thread, future ທີ່ closure ສ້າງພາຍໃນ core ເປົ້າໝາຍສາມາດເປັນ `!Send`, ສາມາດມີ `Rc`, `Cell`, `RefCell`. Core ເປົ້າໝາຍດຳເນີນ closure ຫຼັງຈາກ thread ເຂົ້າ `CoreContext`, ແລະ ໃຊ້ `try_spawn_local` ຈັດວາງ future; panic ຖືກຈັບ ແລະ ປ່ຽນເປັນ `MeshError::TaskPanicked`. ຜະລິດຕະພັນກັບຄືນຜ່ານ `RemoteJoinHandle<T>`, ຮາກເຊີສັນນີ້ບາສຜ່ານ `hio_queue::Oneshot` ຊ່ອງບໍ່ມີ lock ສຳລັບຄ່າດຽວ, core ເປົ້າໝາຍຜະລິດຜະລິດຕະພັນບໍ່ຈູງ lock, ສາມາດລໍຖ້າໃນ core ເດີມ, core ທີສາມ, ຫຼື executor ຫຼັງ; ປິ່ນປອດ handle ເປັນແຕ່ແຍກການລໍຖ້າ, ບໍ່ລົງຄຳສັ່ງ. ຕົວເມສັ່ງເຂົ້າຄາກ່ອນແລ້ວຕອບຜ່ານ, `spawn_on` ຈຶ່ງກັບຄືນ `(RemoteJoinHandle<T>, Result<()>)`: ງົງນອກເຊີຍສະແດງບໍ່ໄດ້ເຂົ້າຄາ, ງົງໃນລາຍງານຜະລິດຕະພັນຂອງການຕອບຜ່ານ. ເມື່ອການຕອບຜ່ານລົ້ມເຫຼວ ກັບຄືນ `MeshError::WakeFailed`, ຕົວເມສັ່ງຍັງຢູ່ໃນ inbox, handle ຍັງມີປະສິດທິພາບ, ຜູ້ເອີ້ນໃຊ້ `SpawnClient::notify` ເຊີຍການຕອບຜ່ານ ແລ້ວ await handle ຕາມປົກກະຕິເພື່ອໄດ້ຜະລິດຕະພັນ, ບໍ່ຕ້ອງສັ່ງຄືນ, ຜະລິດຕະພັນຈະບໍ່ຫາຍໄປ.
- ວັດໂຈມຸ່ງແບບ shard ທົງກົງ: `Sharded<T>` ຈະສ້າງຕົວຢ່າງ service `!Send` ແຕ່ລະ 1 ຕົວ ໃນ thread ລັກສະະຂອງແຕ່ລະ core, `invoke_on` / `invoke_on_all` / `map_reduce` ຈະເອີ້ນຂ້າມ core ແລະ ສະບູບຜົນໄດ້ຮັບ, `stop` ຈະ drain ເມືອງກ່ອນ ແລ້ວຍ້າຍອອກຕາມລຳດັບ. `invoke_on` ຈະສົ່ງ wake ແຕ່ 1 ເທົ່າ: ເມືອງຖືກຂຽນເຂົ້າ `SpawnInbox` ຂອງ shard ນັ້ນ, root waker ຂອງ shard ນັ້ນເອງຈະ mark target Future ແລະ ເຕີມ loop ຊ້ອນ; shard loop ແລະ stop signal ສະບາຍໃຊ້ lock-free wake slot ທຽງໃນ `WakeSlot`, ເວລາແທນ waker ເກົ່າ ຈະແຕ່ງ box ເກົ່າໃສ່ retirement linked list, ລໍ slot ທີ່ drop ກ່ອນຈະ release. ຄວາງເລີ່ມຕົ້ນແບ່ງ 3 ຂັ້ນ: `start_with` ເລີ່ມດ້ວຍ unit param, `start_with_arg` ຮັບ param ຕາມ core, `start_with_enter` ຈະ install enter guard ທີ່ຢູ່ຮ່ວມກັບ worker thread ຈາກ driver ຖືກ build ຫາ exit, ປຸມກວ້າງ `init` ແລະ ເມືອງທັງໝົດ; `start_with_enter_tick` ໃຫ້ sharded executor ໃຊ້ timer tick ຂອງ runtime ຂອງ call site. `core_cnt`, `stop` ແລະ `stop_blocking` ຈະ query ຈຳນວນ shard ແລະ async ຫຼື sync shutdown.
- ການແຈກຢາຍ socket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ຈະ lock ຈຳນວນ core, ring capacity, wake matrix ແລະ selection policy, `split` ຈະໃຫ້ core ຕໍ່ໄປແຕ່ລະ 1 `SockCorePort`, `Arc<CoreLoadTable>` ທີ່ share ແລະ `Arc<WakeMatrix<R>>`. `CoreLoadTable` ຈະມີ cache-line aligned `AtomicU32` ແຕ່ລະ 1 ຕົວຕໍ່ core; `SelectPolicy::PowerOfTwo` ຈະເຮັດແຕ່ 2 ຄັ້ງ relaxed read ແລະ ເລືອກ target ໃນ constant time, `RoundRobin` ໃຊ້ cursor ລັກສະະຂອງ port, `LeastLoaded` ຈະ linear scan; random source ແມ່ນ `fastrand::Rng`, seed ຖືກໃຫ້ໂດຍ caller. ທຸກຄັ້ງ dispatch ຈະໃຊ້ `OwnedConnGuard::acquire` ຍຶດ target load slot ກ່ອນ, ເວລາ ring ຄົບ, cancel ຫຼື close ຈະ auto rollback ເມື່ອ envelope drop. target core ຈະໄດ້ `AdoptedSock<S>` ໂດຍ `try_recv_from` ຫຼື `drain_inbox`, ໃນຂະນະທີ່ socket ຍັງຢູ່ load count ຈະຢູ່, ເມື່ອ guard release ຈະ minus 1 ແລະ ກັບສູນ zero ເມື່ອບໍ່ມີ connection ໜ້ອຍໆ. `dispatch_to` ຈະ deliver ໄປ target core ລັກສະະ, `try_recv_envelope_from` ຈະໄດ້ `SockEnvelope<S>` ທີ່ມີ guard; `new_from_remote_li` ໃຊ້ per-core wake handle ສ້າງ dispatcher ໂດຍກົງ, `load_table` / `wake_gate` / `has_pending` ສໍາລັບ worker thread query.

## ໂຄງສ້າງໄຟລ໌

- `src/lib.rs`: ຄຳແຈ້ງ module, crate root re-exports, crate-level documentation ແລະ global lint constraints.
- `src/error.rs`: ແຕ່ລະ failure variant ຂອງ `MeshError` ແລະ `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` ແລະ per-core endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ແລະ producer handle `MpscPush`.
- `src/wake.rs`: ຂອບສີ່ສະຖິຕິຂອງ `CoreWakeGate` ແລະ `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` ແລະ `RemoteJoinHandle` ທີ່ໄວ້ໃນ `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>` ວັດໂຈມຸ່ງແບບ shard ທົງກົງ, ມີ per-shard inbox, wake slot, start handshake, stop signal ແລະ worker thread lifecycle; worker thread stack lower bound ສະເໝີກັບ runtime.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ແລະ `SelectPolicy`.
- `examples/spawn_dispatch.rs`: ຕົວຢ່າງຄົບຖ້ວນຂອງ remote execution `!Send` future ແລະ per-core socket dispatch.

## ການໃຊ້ ແລະ ເຂດປ້ອງກັນ

ຕົວຢ່າງຄົບຖ້ວນທີ່ສາມາດ run ໄດ້ດັ່ງນີ້ ແທັງກັບ `examples/spawn_dispatch.rs`:

```rust
//! ປະຕິບັດ `!Send` future ໃນ worker core, ແລະ ຫານ socket ລ້າງ mesh ແຕ່ລະ core.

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

/// ຮັບ worker core ທີ່ spawn ຈາກໄກ.
const SPAWN_CORE: usize = 0;

/// ຈຳນວນ socket ທີ່ໃຫ້ກັບ dispatcher.
const CONN_CNT: usize = 16;

/// ຈຳນວນ core ທີ່ dispatcher ປົກກະທົບ.
const CORE_CNT: usize = 3;

/// ອາໄສແຫ່ງ ring: ແຕ່ລະ socket ທີ່ຫານໄດ້ຮັບ, ບໍ່ມີ rollback ເມື່ອ queue ແຕກ.
const RING_CAP: usize = CONN_CNT;

/// ບຸດເງິນ job ແລະ ວຽກຂອງ worker thread ແຕ່ລະຮອບ.
const BUDGET: usize = 32;

/// socket ແບບ linear ສົມຜົນ: ບໍ່ແມ່ນ `Copy`, ດັ່ງນັ້ນເວລາຫານ ເລື່ອນຜ່ານແບບເປັນ descriptor ດຽວກັນ.
struct MockUnboundSock {
  /// ຕົວເລກສະເພາະທີ່ແທນ file descriptor.
  fd_id: usize,
}

/// ທີ່ແທຕ້າງ peer ທີ່ແນ່ນອນ ທີ່ຄິດໄລ່ຈາກຕົວເລກ socket.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// ລາກເຮັດໃຫ້ຮູ້ ທີ່ໃຊ້ unbounded channel ດຶງດູນ.
///
/// ການເຮັດໃຫ້ຮູ້ທີ່ສົ່ງລະຫວ່າງການກວດຊ້າຂອບການນອນ ແລະ ການນອນ ຈະຢູ່ໃນ queue, ດັ່ງນັ້ນ
/// worker thread ບໍ່ຈະບໍ່ໄວຕົກກັບ notification ທີ່ແລ້ວເກີດຂຶ້ນແລ້ວ.
#[derive(Clone)]
struct ParkWake {
  /// ເຮັດໃຫ້ຮູ້ worker thread ທີ່ຢູ່ໃນສະຖານນອນ.
  tx: Sender<()>,
}

impl ParkWake {
  /// ສ້າງຝາກຮັບທີ່ worker thread ຮັກສາ ແລະ ລາກກ່ຽວກັບ.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// ສ້າງລາກສຳລັບ core ທີ່ບໍ່ເຄີຍນອນ.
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

/// Waker ຂອງວຽກທ້ອງບ້ານ ເພື່ອປ່ອຍ thread ທີ່ກຳລັງຮັບໃຫ້ນອນ.
struct ThreadWake {
  /// Thread ທີ່ບໍ່ໄວໃນ `block_on`.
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

/// ຫຼັງ `fut` ໃນ thread ທີ່ໃຊ້ ຈົນກະທັ່ງສຳເລັດ.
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

/// ຕາດ job ທີ່ spawn ແລະ ວຽກທ້ອງບ້ານສຳລັບ core ໜຶ່ງ, ຈົນກະທັ່ງ `stop` ຖືກຕັ້ງ.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ກ່ອນປະຕິບັດ job ທີ່ຢູ່ໃນ queue, ຫຼັງນັ້ນໃນ full barrier ຂອງເຂດປ້ອງກັນນອນ
    // ກວດຊ້າ inbox ແລະ local queue, ຈຶ່ງຈະອະນຸຍາດນອນ.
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

/// ປະຕິບັດ `!Send` future ໃນ `SPAWN_CORE` ແລະ ຮັບຜົນ.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // inner result ຈະ report ຜົນ wake ຂອງ task ທີ່ຖືກ enqueue ແລ້ວ; ເຖິງແມ່ນຈະຕ້ອງ retry wake, handle ຍັງໃຊ້ໄດ້ຢູ່.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // ຕົວແປ້ງ local ທີ່ມີ `Rc<Cell>` ສອງຕົວ ເຮັດໃຫ້ future ນີ້ເປັນ `!Send`; ທັງສອງໃນ
      // ສ້າງ ແລະ ໃຊ້ໃນ worker core ເທົ່ານັ້ນ, ບໍ່ເຄີຍໃນ thread ທີ່ໃຊ້.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // ປ່ອຍ worker thread ທີ່ຢູ່ໃນສະຖານນອນ, ໃຫ້ loop ຂອງມັນສັງເກດຫັນ stop flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// ຫານ socket ສົມຜົນດ້ວຍການເລືອກ random ລາຍການສອງ ແລະ ກວດການປ່ອຍປະລິມານ.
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

  // core 0 ເຮັດໜ້າທີ່ acceptor: ແຕ່ລະ socket ເລືອກດ້ວຍ random ລາຍການສອງ
  // ວິທີ, ແລະ ເລື່ອນຜ່ານ directed ring ຂອງ core ທີ່ກຳນົດ.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // ທຸກ port ຕາດ socket ທີ່ສົ່ງມາຫາ core ເອງ.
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

  // ຫຼຸດ socket ທີ່ຮັບ ເພື່ອປ່ອຍ guard ທັງໝົດ, ແລະ ເອີ້ນ load table ກັບສູນ.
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

## ນຳພາກາລະບໍ່

ການສຳພັນຂ້າມ core ມີວິທີທຳທົ່ວໄປສອງແບບ: ໃຊ້ global queue ດຽວກັນ, ຫຼື ສ້າງທາງດາຍແບບແຍກກັນສຳລັບແຕ່ລະຄູ່ core. ແບ່ງ queue ທີ່ໃຊ້ຮ່ວມກັນ ຕ້ອງການ sync ທັງໄປທັງມາ, core ຫຼາຍ ການຂັດແຍ່ງຍິ່ງໜັກ; ທາງດາຍແບບແຍກກັນ ຈຳກັດການຂັດແຍ່ງຢູ່ໃນຄູ່ core ດຽວ, ແຕ່ `core_cnt²` ring slot ອາໄສເນື້ອ ອາດຫຼາຍກວ່າປະລິມານການສຳພັນຕົວຈິງຫຼາຍ. `hio_mesh` ສຳເນົາທາງດາຍແບບແຍກທີ່ບໍ່ໃຊ້ lock, ແລະ ຍັງພຸ້ງການບ່າງໃບ slot ຫາການຂຽນຄັ້ງທຳອິດ: ບຸດເງິນຄົງທີ່ມີພຽງ `core_cnt²` ring head ແລະ `core_cnt` ເຂດປ້ອງກັນເຮັດໃຫ້ຮູ້, ບຸດເງິນຈິງເພີ່ມຕາມ active directed pairs. ຄູ່ core ທີ່ບໍ່ໃຊ້ ບໍ່ແບ່ງໃບ slot, ແລະ ບໍ່ເກີດ cache line contention.

ການອອກແບບ sleep edge ນີ້ມຸ່ງໃສ່ຄວາມບໍ່ສົມດຸນຂອງຕົ້ນທຶນລະຫວ່າງສອງຝ່າຍ. ຜູ້ຜະລິດໃຊ້ `light_barrier` ພຽງຄັ້ງດຽວ ແລະ ອ່ານສະຖານະຄັ້ງດຽວຕໍ່ແຕ່ລະຂໍ້ຄວາມ; ເປົ້າໝາຍທີ່ຢູ່ໃນ `CORE_RUNNING` ຫຼື `CORE_NOTIFIED` ຈະບໍ່ກະຕຸ້ນ system call. ຜູ້ບໍລິໂພກໃຊ້ `heavy_barrier` ພຽງຄັ້ງດຽວຕໍ່ການ suspend ແຕ່ລະຄັ້ງ, ແລະ ໃຊ້ການກວດ queue ຄືນຫຼັງຈາກເຂົ້າສູ່ສະຖານະນອນ ເພື່ອປິດ window ທີ່ wake up ອາດສູນຫາຍ. ມີແຕ່ຜູ້ຜະລິດທີ່ claim ຈາກ `CORE_SLEEPING` ໄປ `CORE_PENDING` ເທົ່ານັ້ນ ຈຶ່ງເອີ້ນ backend wakeup, ແລະ ຈະ publish `CORE_NOTIFIED` ກໍຕໍ່ເມື່ອ backend ຮັບເອົາແລ້ວ; ຖ້າລົ້ມເຫຼວ ຈະຖອຍ edge ກັບໄປ `CORE_SLEEPING`, ແລະ notification ຂອງຜູ້ຜະລິດຄົນຕໍ່ໄປຈະເລີ່ມ wake up ນີ້ໃໝ່. ຜູ້ຜະລິດທີ່ພົບ in-flight claim `CORE_PENDING` ຈະລໍຖ້າໃຫ້ມັນສຳເລັດກ່ອນຈຶ່ງຕັດສິນໃຈ, ດັ່ງນັ້ນຈຶ່ງບໍ່ມີ edge ທີ່ "claim ແລ້ວແຕ່ບໍ່ເຄີຍສົ່ງເຖິງ" ຖືກຖືວ່າແຈ້ງເຕືອນແລ້ວ. Gate ແຕ່ລະ core ຖືກ pad ໃຫ້ຢູ່ cache line ແຍກກັນ, ດັ່ງນັ້ນ notification ຂອງຜູ້ຜະລິດຜູ້ໜຶ່ງຈະບໍ່ເຮັດໃຫ້ສະຖານະນອນຂອງ core ຂ້າງຄຽງ invalid.

Socket placement ໃຊ້ secondary random selection: ແຕ່ລະຄັ້ງອ່ານແຕ່ relaxed count ຂອງ 2 core ແລະ ເລືອກອັນທີ່ເຊັດ, ບໍ່ຕ້ອງການ global lock, ບໍ່ຕ້ອງການ atomic snapshot ຂອງທຸກ core. `CoreLoadTable` counters ແຕ່ລະອັນເອກະລັກ, ຜົນການເລືອກແມ່ນ placement hint ແທ້ ບໍ່ແມ່ນ sync point; ຄວາມຖືກຕ້ອງຈິງ ຖືກກຳໄພໂດຍ `OwnedConnGuard`, ring ພຽກ, cancel ແລະ close ຈະ rollback ຄວາມໃຊ້ງານ 1 ຄັ້ງ ຢ່າງຖືກຕ້ອງ ເມື່ອ envelope ທອນ. Selector state ຢູ່ກັບ port ໃນ core ເຮົາ, `PowerOfTwo` ແລະ `RoundRobin` ເປັນ constant time, `LeastLoaded` ເປັນ linear scan.
