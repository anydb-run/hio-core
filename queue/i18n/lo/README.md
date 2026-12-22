# hio_queue

ພາກສ່ວນ queue lock-free ແລະ shared memory ລະຫວ່າງ process ໃນ runtime ຂອງ hio. ໃຫ້ bounded ring, capacity-1 handoff, unbounded segmented queue, ແລະ ring ກັບ paged slab ເທິ shared memory mapping. ເຂດ wake-up ໃຫ້ tri-state flag, topology-aware backoff, in-process address wait, ແລະ cross-process futex ແລະ wait-on-address driver.

ເນື້ອ queue ໃຊ້ atomic operations ເທົ່ານັ້ນ; park ແລະ wake ເດີນທາງຜ່ານ system call ຂອງ platform, ໃນລະບົບທີ່ບໍ່ມີ address wait primitive ຈະ fallback ໄປ condition variable bucket table ໃນ process. Ring, single-slot ແລະ segmented queue ໃນ process ທັງໝົດກາຍເປັນ `RawQueue` interface ເຊັ່ນກັນ, selector ແລະ wait logic ບໍ່ຈຳເປັນຕ້ອງແຍກປະເພດ queue ທີ່ຈະແຈ້ງ.

## ການປະເມີນປະສິດທິພາບ

${ ./bench.md }

## ຄຸມຸມຫຼັກ

- Cache line isolation: `CachePad` ເຮັດ alignment ຕາມ cache line ຂອງ target architecture (x86_64, aarch64, arm64ec, powerpc64 ເປັນ 128 ບາຍ), producer cursor ແລະ consumer cursor ຢູ່ຕ່າງ cache line ຕາມລຳດັບ, ເພື່ອຫຼຸດ false sharing.
- Bounded ring: slot array ຂອງ `SpscRing`, `MpscRing`, `MpmcRing` ເປັນ layout ຕາມ logical capacity, ticket ຈະ skip ຕຸ້ນ position ທີ່ບໍ່ໄດ້ໃຊ້ແຕ່ລະຮອບ, producer ບໍ່ເອີ້ດ consumer cursor ໃນ fast path. `SpscRing` ແລະ `LazySpscRing` ສະໜັບສະໜູນ batch push ແລະ pop, `MpscRing` ສະໜັບສະໜູນ batch pop; `LazySpscRing` ບໍ່ allocate slot memory ກ່ອນ first write.
- Single-slot handoff: `OneSpsc` ໃຊ້ single slot ກັບ atomic state word, `OneMpsc`, `OneMpmc` ໃຊ້ double slot ກັບ ticket; logical capacity ຖາຍແຕ້ມເປັນ 1, storage inline, ບໍ່ allocate heap memory.
- Segmented queue: capacity ຂອງ `SpscSeg`, `MpscSeg`, `MpmcSeg` ບໍ່ມີເທດ, message ຖືກ organize ເປັນ block, block ທີ່ອ່ານຮຽບແລ້ວເຂົ້າ spare pool, ໃນ stable state ບໍ່ call allocator ຊ້ນ.

  ແຕ່ລະ slot ໃນ block ມີ state `WRITE`, `READ`, `DESTROY`, last reader ຈະ reclaim block ທັງໂຕ.

  Producer ໃຊ້ CAS ເພື່ອ claim ticket; producer ທີ່ claim ໄປຮອດ last available slot ໃນ block ຈະ install next block ກ່ອນ write ຄ່າ, ດັ່ງນັ້ນ consumer ເວລາ search next block ຈະບໍ່ skip ວ່າ block ທີ່ reclaim ແລ້ວ.

  Consumer ຂອງ `MpscSeg` ເອີ້ດ slot ທີ່ publish ແລ້ວເທົ່ານັ້ນ; consumer ຂອງ `MpmcSeg` ຈະ claim ticket ກ່ອນ, ຕໍ່ຈາກນັ້ນ wait ໃຫ້ producer ທີ່ກ່ຽວຂ້ອງ write ຄ່າເຂົ້າ.

  Unbounded MPMC ຍັງມີ `MpmcShardSeg` ທີ່ shard ຕາມ producer thread: ແຕ່ລະ lane ເປັນ independent segmented queue, ແຕ່ລະ lane ຮັກສາ reclaim protocol ທັງໂຕ, producer ແລະ consumer ບໍ່ຕ້ອງ contend ໃນ ticket row ດຽວກັນ, consumer ໃຊ້ `used` bitmap scan ວ່າ lane ທີ່ໃຊ້ແລ້ວເທົ່ານັ້ນ.

  Lane ຈະ install on-demand, ແຕ່ລະ lane ຈະ cache ໄວ້ spare block ຕາມນ້ອຍ; lane ທີ່ບໍ່ໄດ້ໃຊ້ ຈະບໍ່ allocate message block.
- Wake flag: `AwakeFlag` ຮັບຊຳ `IDLE`, `NOTIFIED`, `AWAKE` ສາມສະຖານະ; `mark_notified` ຈະ return ໂດຍກົງ ເມື່ອ target ປັນແລ້ວ, ເຫັນວ່າ wake ຂອງຜູ້ອົນຫັ້ນຍັງ in-flight ຈະ wait ໃຫ້ claim ວາງຕົວກ່ອນ, ເມື່ອ retract ຈະ re-claim ແລ້ວ issue system call, `reset_to_idle` ຈະ return ໄປກັບ wake ທີ່ compete ກັບ sleep, ເພື່ອຫຼຸດ miss wake.
- Unified sleep gate: `SleepGate` ລວມ gating state, cache line padding ແລະ ການ pair `light_barrier` / `heavy_barrier` ໃນບ່ອນດຽວ, ໃຫ້ selector, runtime core ແລະ UI loop ໃຊ້ຮ່ວມກັນ. State ເປັນ `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: ຫຼັງ claim ຈະ stop ທີ່ `PENDING` ກ່ອນ, wake ທີ່ສຳເລັດຈຶ່ງ set `SIGNALED`, ຂາດແຄນຈະ retreat ວ່າ `ARMED`, ດັ່ງນັ້ນ party ທີ່ເຫັນ claim in-flight ຈະ wait ໃຫ້ຢຶດແຍກກ່ອນ, ບໍ່ແມ່ນນຳ in-flight wake ເປັນ notified ວ່າແລ້ວ. `AwakeFlag` ຈະ retract `NOTIFIED` bit ເມື່ອ wake ຂາດແຄນ, retry ຈະບໍ່ block ດ້ວຍ mark ຂອງຕົນເອງເທື່ອກ່ອນ.
- One-shot handoff: `oneshot` ໃຊ້ `fetch_or` ເທື່ອດຽວ ເພື່ອ publish ຄ່າ ແລະ wake, receiver ເອີ້ດຕາມຄັ້ງດຽວກໍ່ຄາດໄດ້; async waker inline storage, repeat poll ບໍ່ repeat clone, ສະໜັບສະໜູນ async polling, non-blocking receive, receiver cancellation ແລະ drop-based close.
- Backoff ແລະ park: `Backoff` ກັບ `BackoffCfg` ຮຸນເນັ້ນຕາມ spin, yield ສອງຊັ້ນ budget, ຄ່າ default ຂາຍຕາມ architecture ແລະ available CPU count, `set_cfg` ສາມາດ override global config. `park` module ໃຫ້ in-process `wait`, `wait_timeout`, `wake_one`, `wake_all`, ແລະ `Doorbell` ທີ່ pair asymmetric barrier.
- Raw queue interface: `RawQueue` ລວມ push, pop, length ແລະ capacity query; `RawSelectQueue` ໃຊ້ `try_select` ເອີ້ດ token, `read_token` move element, MPMC implementation ຈະ reserve slot ໃນ select phase.
- Layout fingerprint ຂອງ shared memory header ເຮັດໂດຍ local FNV-1a, shared ring ແລະ slab ບໍ່ໃຊ້ hash library; `ihash` ໃຊ້ສະເພາະ Windows named semaphore wait table cache.
- Cross-process wait: `OsSharedPark` implement [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) ຂອງ `SharedPark`, macOS ໃຊ້ `os_sync_wait_on_address`, Linux ໃຊ້ `FUTEX_WAIT_BITSET` ແລະ monotonic clock deadline. `ShmParkTable` ແລະ `ShmParkCtx` ຈະ put wait count table ໃນ shared mapping, ແລະ ຄຳນວນ offset ຕາມ mapping base address.
- Shared memory ring ແລະ slab: `ShmSpscRing`, `ShmMpscRing` ເປີດ internal pointer ສ່ວນ byte offset ຕາມ mapping base address, ສາມາດ attach ໄດ້ໃນ different virtual address ຂອງ different process; `ShmPagedSlab` ໃຊ້ fixed page, bitmap ແລະ generational seqlock ເພື່ອໃຫ້ snapshot read.

## Feature gating

- `default`: ຕິດຕັ້ງ `std` ກັບ `shm` ຂ້າມກັນ.
- `std`: ຕິດຕັ້ງ `hio_trait/std`, `thiserror?/std`, `libc` ແລະ (ສະເພາະ Windows target) `ihash`. ເພີ່ມ in-process address wait ແລະ doorbell (`park`, `Doorbell`, `OsSharedPark`), `oneshot` one-shot handoff, `ShmError` ສູນ `std::io::Error` conversion, ແລະ backoff config detection ຕາມ CPU count; Windows named semaphore wait table ໃຊ້ `ihash`.
- `shm`：ນຳເຂົ້າ `thiserror` ເພີ່ມໃໝ່ `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` ແລະ `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`。
- `spin-stats`：ເປີດໃຊ້ `std` ພ້ອມກັນ ເພີ່ມໃໝ່ການຖອຍຫຼັງແບບ thread-local ແລະ ເຄົ້າໄນເຕີອ່ານ inflight (`spin_stat::Stats`, `take` ແລະ `record_*`) ເພື່ອໃຫ້ເຄື່ອງມືວັດແທກສາມາດຈັດກຸ່ມການລໍຖ້າຕາມເທຣດ ເຄົ້າໄນເຕີຕົວເລືອກຢູ່ໃນ `hio_chan::spin_stat` ຕົ້ນສະບັບປິດໄວ້ ເມື່ອເປີດໃຊ້ແລ້ວແຕ່ລະຂັ້ນຕອນ backoff ຈະໃຊ້ຄຳສັ່ງເພີ່ມອີກບາດ。

ເມື່ອປິດ `std` (`--no-default-features`) ທັງໂປຣເຊັກຈະຖືກ compile ດ້ວຍ `#![no_std]` + `alloc` ແຫວນໃນໂປຣເຊສ, ຄิว single-slot, ຄิวແບບ segmented, `Backoff`, `AwakeFlag` ແລະ `ShmParkTable`/`ShmParkCtx` ຍັງໃຊ້ໄດ້ ສ່ວນຂັ້ນ yield ຂອງ backoff ຈະກາຍເປັນ `core::hint::spin_loop()` ແລະ barrier ຈະໃຊ້ hardware `fence` ລ້ວນໆ `park`, `Doorbell`, `OsSharedPark` ແລະ ການ convert `std::io::Error` ຖືກລຶບ ເມື່ອປິດ `shm` ອີກ ຈະລຶບ shared memory ring, shared memory slab, `ShmError` ແລະ ການຂຶ້ນກັບ `thiserror` ອອກ ເມື່ອນັ້ນ dependency tree ຈະບໍ່ມີ `std`, `libc` ແລະ `windows-sys`。

## ການຈັດລຽງໄຟລ໌

ມີພຽງໂມດູນທີ່ຖືກອ້າງຈາກພາຍນອກຕາມເສັ້ນທາງເທົ່ານັ້ນທີ່ຍັງຮັກສາ `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`) ໂມດູນອື່ນໆເປັນ private ແລະ ສິ່ງທີ່ເປີດສາທາລະນະຈະຖືກ export ແບບ flat ຈາກ crate root。

- `src/lib.rs` ການປະກາດໂມດູນ, feature gating ແລະ ການ export ສາທາລະນະ。
- `src/raw.rs` trait `RawQueue` ແລະ `RawSelectQueue`。
- `src/pad.rs` ການຫໍ່ເພື່ອຈັດຈັງຫວະ cache line `CachePad`。
- `src/lap.rs` ການຄຳນວນ sequence number ແລະ ການ map slot ຂອງ bounded ring。
- `src/heap.rs` ການ shrink heap ໃນ glibc ເພື່ອຫຼີກລ່ຽງ `malloc_trim` ໃນທຸກຄັ້ງ free。
- `src/shm_util.rs` ຕົວຊ່ວຍ alignment, layout calculation ແລະ boundary check ຂອງ shared region。
- `src/spsc_ring.rs` bounded SPSC ring ແລະ ຮູບແບບ lazy allocation。
- `src/mpsc_ring.rs` bounded MPSC ring。
- `src/mpmc_ring.rs` bounded MPMC ring。
- `src/turn_ring.rs` sequence ring ທີ່ `MpscRing` ແລະ `MpmcRing` ໃຊ້ຮ່ວມກັນ ເປັນ internal type ບໍ່ export ອອກ。
- `src/seg_spare.rs` spare block pool `SparePool` ແລະ block protocol `SpareBlock` ຂອງ segmented queue ເປັນ internal type。
- `src/one.rs` SPSC, MPSC, MPMC queue ທີ່ມີ capacity 1。
- `src/seg_spsc.rs` ຄิว segmented SPSC ທີ່ບໍ່ມີຂອບເຂດ。
- `src/seg_mpsc.rs` unbounded MPSC segmented queue ສາຍ sequence ດ່ຽວ ແລະ global FIFO ລະຫວ່າງ producers。
- `src/seg_shard.rs` lane mechanism ທີ່ MPSC ແລະ MPMC sharded queue ໃຊ້ຮ່ວມກັນ: thread lane cache, lazy install table, first-install contention, spare block recycling, bitmap scan ແລະ destruction (`std` feature)。
- `src/seg_mpsc_shard.rs` unbounded MPSC per-producer-thread sharded variant ແຕ່ລະ lane ມີ `MpscSeg` ເປັນເອກະລາກ FIFO ໃນ thread ດຽວກັນ ແລະ ບໍ່ຈັດລຽງລະຫວ່າງ thread (`std` feature)。
- `src/seg_mpmc.rs` unbounded MPMC segmented queue ສາຍ sequence ດ່ຽວ ແລະ global FIFO ລະຫວ່າງ producers。
- `src/seg_mpmc_shard.rs` unbounded MPMC per-producer-thread sharded variant ແຕ່ລະ lane ມີ `MpmcSeg` ເປັນເອກະລາກ consumer ຈະ scan ທຸກ lane FIFO ໃນ thread ດຽວກັນ ແລະ ບໍ່ຈັດລຽງລະຫວ່າງ thread (`std` feature)。
- `src/awake.rs` ແຜ່ນໝາຍການປຸກສາມສະຖານະ。
- `src/sleep_gate.rs` sleep gate `SleepGate` ລວມທັງ in-flight claim state `PENDING`。
- `src/oneshot.rs` one-shot single-value handoff `OneshotTx`, `OneshotRx` ແລະ `oneshot` (`std` feature)。
- `src/backoff.rs` spin ແລະ yield backoff。
- `src/park.rs` in-process address waiting, wake-up ແລະ doorbell (`std` feature)。
- `src/barrier.rs` memory barrier ຢູ່ boundary ຂອງ wake-up ແບ່ງເປັນ 4 ກຸ່ມ。
  - Asymmetric pairing `light_barrier`, `heavy_barrier`, `light_barrier_free` ເມື່ອ Linux register expedited `membarrier` hot path ຈະບໍ່ມີ hardware fence ສ່ວນ Windows ໃຊ້ `compiler_fence` ພ້ອມ cold path `FlushProcessWriteBuffers` `light_barrier_free` ຈະລາຍງານວ່າ lightweight half ຂອງ machine ນີ້ບໍ່ຕ້ອງໄດ້ hardware fence ຫຼືບໍ່ ເພື່ອໃຫ້ caller ເລືອກລະຫວ່າງ 2 protocol。
  - Symmetric SC `sc_fence`, `sc_edge`, `sc_fence_after_rmw`。
  - Probe helpers ຫຼັງ RMW `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`。
  - parking fence `park_fence`。
- `src/park_shared.rs` cross-process `SharedPark` driver (`std` feature) ແລະ shared wait table ທີ່ໃຊ້ໄດ້ໂດຍບໍ່ມີ `std`。
- `src/shm_ring.rs` shared memory SPSC ແລະ MPSC ring (`shm` feature)。
- `src/shm_slab.rs` ໜ່ວຍຄວາມຈຳແບບແບ່ງປັນແບ່ງຫຼັງ slab (`shm` feature)。
- `src/spin_stat.rs` thread-local backoff ແລະ inflight read counter (`spin-stats` feature)。
- `src/error.rs` `ShmError` (`shm` feature)。

## ການໃຊ້ງານ ແລະ interface

ທັງວົງແຫວນ, ຊ່ອງເຄື່ອງດຽວ ແລະ ຄີວແບບແບ່ງສ່ວນພາຍໃນໂປຣເຊສຕ່າງກໍຈັດການ `hio_queue::RawQueue`. ເມທອດສຳລັບຈຸດເຂົ້າ ແລະ ອອກທັງໝົດເປັນ `unsafe`: ຜູ້ເອີ້ນໃຊ້ຕ້ອງຮັບປະກັນວ່າແຕ່ລະຄີວມີຈຳນວນຜູ້ຜະລິດ ແລະ ຜູ້ບໍລິໂພກທີ່ໄດ້ຮັບອະນຸຍາດພຽງພໍ—SPSC ມີຜູ້ຜະລິດໜຶ່ງ ແລະ ຜູ້ບໍລິໂພກໜຶ່ງ, MPSC ມີຜູ້ຜະລິດຫຼາຍ ແລະ ຜູ້ບໍລິໂພກໜຶ່ງ, ສ່ວນ MPMC ສາມາດມີໄດ້ທຸກຈຳນວນ. `len`, `cap`, `is_empty` ແລະ `is_full` ເປັນຄູ່ເບິ່ງທີ່ອ່ານຢ່າງດຽວ ແລະ ສາມາດແບ່ງປັນໄດ້ຢ່າງປອດໄພ. `MultiProducer` ແລະ `MultiConsumer` ເປັນແທັກທີ່ບົ່ງວ່າຄີວຮອງຮັບຜູ້ຜະລິດ ຫຼື ຜູ້ບໍລິໂພກຫຼາຍໂຕ, ເຊິ່ງຊ່ອງສາຍລະດັບສູງຈະໃຊ້ກຳນົດຂໍ້ຈຳກັດໃນການຄລອນ handles ຂອງຈຸດເຂົ້າ-ອອກ. `LazySpscRing` ຈັດການ `RawQueue` ເທົ່ານັ້ນ; ສ່ວນວົງແຫວນແບບຈຳກັດ, ຄີວຊ່ອງເຄື່ອງດຽວ ແລະ ຄີວແບບແບ່ງສ່ວນທີ່ເຫຼືອຈັດການທັງ `RawQueue` ແລະ `RawSelectQueue`, ເພື່ອໃຫ້ຕົວເລືອກດຶງຂໍ້ມູນສອງຂັ້ນຕອນ.

### ວົງແຫວນແບບມີຂອບເຂດ

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: ຕົວຢ່າງນີ້ເປັນຜູ້ຜະລິດ ແລະ ຜູ້ບໍລິໂພກພຽງໂຕດຽວ.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

ສະບັບເຕັມທີ່ສາມາດດຳເນີນໄດ້ຢູ່ `examples/queue_basic.rs` (ສະແດງທັງການສົ່ງຕໍ່ຊ່ອງດຽວ ແລະ ຄີວແບບແບ່ງສ່ວນ).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` ແລະ `MpmcRing::new(cap)` ສ້າງຄີວທີ່ມີຄວາມຈຸທາງໂລຊິກແມ່ນ `cap`.

`SpscRing` ແລະ `LazySpscRing` ໃຫ້ `unsafe push_batch` ແລະ `unsafe pop_batch`, ສ່ວນ `MpscRing` ໃຫ້ `unsafe pop_batch` (ຜູ້ເອີ້ນໃຊ້ຕ້ອງເປັນຜູ້ບໍລິໂພກພຽງໂຕດຽວ). `unsafe pop_batch_mapped` ຂອງ SPSC ຍັງຄົງຍ້າຍຄູ່ເບິ່ງຜູ້ບໍລິໂພກຕໍ່ໄປເຖິງວ່າຟັງຊັນແຄບເຊີທີ່ແມັບຈະ panic; ຊ່ອງທີ່ຕາດອອກແລ້ວຈະບໍ່ຖືກອ່ານອີກຄັ້ງ; ຟັງຊັນແຄບເຊີທີ່ແມັບຫ້າມກັບຄືນໄປເອີ້ນວົງແຫວນດຽວກັນ. `LazySpscRing` ຈະບໍ່ຈັດສັນອາເຣຊ່ອງຈົນກວ່າຈະມີການຂຽນຄັ້ງທຳອິດ, ແລະ `is_allocated` ຈະລາຍງານສະຖານະນີ້.

`MpscRing` ແລະ `MpmcRing` ໃຊ້ວົງແຫວນໝາຍເລກບັດພາຍໃນ `TurnRing` ຮ່ວມກັນ, ກຳນົດຕຳແໜ່ງຊ່ອງດ້ວຍໝາຍເລກບັດ, ໃຊ້ຮອບສະແຕມຊ່ອງ `Release` ເພື່ອປ່ອຍອົງປະກອບ ພ້ອມກັບ barrier ແບບບໍ່ສົມມາດ (ຜູ້ຜະລິດໃຊ້ barrier ເບົາ, ຝ່າຍຢຸດນອນໃຊ້ barrier ໜັກ) ເຂົ້າກັນກັບການກວດຫາຄີວວ່າງຂອງ selector; ຝ່າຍຜູ້ບໍລິໂພກຂອງ `MpscRing` ຂຽນພຽງແຕ່ຄ່າຄາຊຂອງຕົນເອງ, ບໍ່ໃຊ້ CAS.

### ການສົ່ງຕໍ່ຊ່ອງດຽວ ແລະ ຄີວແບບແບ່ງສ່ວນ

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: ຕົວຢ່າງນີ້ເປັນຜູ້ຜະລິດ ແລະ ຜູ້ບໍລິໂພກພຽງໂຕດຽວ.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` ບໍ່ຮັບຄວາມຈຸ, ຄວາມຈຸທາງໂລຊິກກຳກັດຢູ່ 1, ສະຖານະ ແລະ ຊ່ອງຖືກ inlin ໃນ struct.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` ສ້າງຄີວແບບບໍ່ມີຂອບເຂດ. `push` ບໍ່ຄືນຄ່າ loose, ແຕ່ເປັນ `unsafe`, ຜູ້ເອີ້ນໃຊ້ຕ້ອງເປັນຜູ້ຜະລິດພຽງໂຕດຽວ; `try_pop` ຍັງຕ້ອງການຜູ້ບໍລິໂພກພຽງໂຕດຽວ. `trim_spare` ຕອບແຕ່ງ block ໃນ pool ລະດຶງ ແລະ ຄືນຈຳນວນ.

### ການປ້ອນ, ການຖອນຕົວ ແລະ ການນອນຢຸດ

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// ຝ່າຍສົ່ງ: ຄືນຄ່າ true ເມື່ອຕົ້ນໄປຖືກປ້ອນແລ້ວ, ບໍ່ຕ້ອງໃຊ້ syscall; ຖ້າການປ້ອນທີ່ຢູ່ໃນກາງຍັງບໍ່ແນ່ນອນ ຈະປ່ອຍ syscall ໂດຍຕົນເອງ
let already_awake = flag.mark_notified();
// loop ຕົ້ນໄປ: ປ່ອຍ IDLE, ຄືນຄ່າວ່າມີການປ້ອນທີ່ແກ່ງກັບ ຫຼືບໍ່
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

ສະບັບເຕັມທີ່ສາມາດດຳເນີນໄດ້ຢູ່ `examples/wake_backoff.rs`.

`AwakeFlag` ຂອງ `new` ຄືນສະຖານະ `AWAKE`; `set_awake` ລຶບແຈ້ງການທີ່ຍັງລໍຖ້າການປະມຸນ, `reset_to_idle` ປ່ອຍ `IDLE` ກ່ອນນອນ. `mark_notified` ລົງທະບຽນການປ້ອນ ແລະ ລາຍງານວ່າຄັ້ງນີ້ຕ້ອງໃຊ້ syscall ຫຼືບໍ່: ຄືນຄ່າ true ເມື່ອຕົ້ນໄປຢູ່ໃນສະຖານະຕົກຕະຢຳ; ຖ້າມີພຽງ `NOTIFIED` ບິດ ໝາຍຄວາມວ່າ syscall ຂອງຜູ້ສົ່ງອີກຕົວຍັງຢູ່ໃນກາງ, ກ່ອນ spin ມີຂອບເຂດ ແລະ yield ລໍຖ້າຈົນແນ່ນອນ, ຖ້າຕົ້ນໄປປ່ຽນເປັນ `AWAKE` ຈຶ່ງຄຳນວນວ່າສົ່ງຮອດແລ້ວ, ຖ້າການຮັບຜິດຊອບຖືກຍົກຍ້າຍ ແລ້ວຮັບຜິດຊອບໃໝ່ ແລະ ຄືນຄ່າ false, ໃຫ້ຜູ້ເອີ້ນໃຊ້ປ່ອຍ syscall.

`BackoffCfg::new(spin_limit, yield_limit)` ກຳນົດງົບ; `Backoff::new` ໃຊ້ການຕັ້ງຄ່າລະດັບ global ປັດຈຸບັນ, `with_cfg` ໃຊ້ການຕັ້ງຄ່າແບບກຳນົດເອງ, `with_profile` ຮັບຄວາມເລິກຂອງການ spin ແລະ ການ yield ທີ່ຄິດໄລ່ຈາກ `HardwareProfile`, `for_selector_wait` ໃຊ້ສຳລັບການລໍຖ້າແບບ block ຂອງ selector. `spin`, `snooze`, `yield_now` ຍຶດຕົວຖືກ, `is_done` ລາຍງານວ່າງົບໝົດ, `reset` ເລີ່ມໃໝ່. `set_cfg` ລະບຸການຕັ້ງຄ່າລະດັບ process, `active_cfg` ຄືນການຕັ້ງຄ່າທີ່ກຳລັງໃຊ້.

ໂມດູນ `hio_queue::park` ໃຫ້ `wait`, `wait_timeout`, `wake_one`, `wake_all` ກະທຳການກັບ `AtomicU32`. `Doorbell` ໃຫ້ `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` ແລະ `park_until`.

### ຊ່ອງທາງຂອງຄີວແບບ raw

`RawQueue` ກຳນົດ `Item` ແລະ `IS_BOUNDED`, ແລະ ໃຫ້ເຟີງຊ່ວນຕໍ່ໄປນີ້:

- `unsafe try_push_ptr`: ເລື່ອນ 1 ອົງປະກອບຈາກ pointer, ເມື່ອສຳເຮັດ ການເປັນເອກະສິດຈະຖືກຍ້າຍໃຫ້ຄີວ.
- `unsafe try_push`, `unsafe try_push_one`: push ແບບ by value, ເມື່ອ loose ຄືນຄ່າເດີມ; ຜູ້ເອີ້ນໃຊ້ຕ້ອງເປັນຜູ້ຜະລິດທີ່ຄີວນີ້ຍອມຮັບ. `try_push_one` ລອງຄັ້ງດຽວ: ວົງແຫວນເຕັມ loose ລະດົກ, ບໍ່ດຳເນີນ spin ມີຂອບເຂດສຳລັບຝ່າຍສົ່ງທີ່ block ເມື່ອວົງແຫວນເຕັມ, ໃຫ້ການສົ່ງແບບ async ແລະ `try_send` ກຳຄ່າງົບ retry ໂດຍຕົນເອງ.
- `unsafe try_pop`, `unsafe try_pop_final`: pop ອົງປະກອບ; ຜູ້ເອີ້ນໃຊ້ຕ້ອງເປັນຜູ້ບໍລິໂພກທີ່ຄີວນີ້ຍອມຮັບ, ແບບຫຼັງສຸດໃຊ້ສຳລັບການກວດຊື່ໃນລະບົບລໍຖ້າ ແລະ ການເລືອກ.
- `len`, `cap`, `is_empty`, `is_full`: ກວດຄວາມຍາວ ແລະ ຄວາມຈຸ, `cap` ຂອງຄີວແບບບໍ່ມີຂອບເຂດຄືນ `None`.

`RawSelectQueue` ເພີ່ມ `Token` ແລະ `CLAIM_ON_SELECT`, ແລະ ໃຫ້:

- `unsafe try_select`: ລອງເລືອກອົງປະກອບຕໍ່ໄປທີ່ອ່ານໄດ້ ແລະ ຄືນ token; ເມື່ອ `CLAIM_ON_SELECT` ເປັນ true ຈະຄອງຊ່ອງພ້ອມກັນ.
- `unsafe read_token`: pop ອົງປະກອບຕາມ token.
- `unsafe drop_token`：ກຳຈັດ token ທີ່ຍັງບໍ່ໄດ້ອ່ານອອກຈາກ slot; ຕ້ອງເອີ້ນໃຊ້ເມື່ອ `CLAIM_ON_SELECT` ເປັນ true.

`CLAIM_ON_SELECT` ຂອງ `MpmcRing`, `OneMpmc`, `MpmcSeg` ແລະ `MpmcShardSeg` ເປັນ true, ສະຖານະການອື່ນໆເປັນ false.

`CachePad<T>` ຈັດທຳນຳຄ່າຕາມແຖບ cache line, ສ້າງດ້ວຍ `CachePad::new`, ຟີລ໌ທີ່ເປີດປະກອບຄ່າພາຍໃນໂດຍກົງ.

### ການລໍຖ້າຕະຫຼ່າງ process

`OsSharedPark` ລະອຽດການປະຕິບັດ `hio_trait::SharedPark` ທີ່ມີ `wait_u32`, `wake_one` ແລະ `wake_all`. macOS ແກ້ໄຂ `os_sync_wait_on_address` ຜ່ານ `dlsym`, Linux ໃຊ້ `FUTEX_WAIT_BITSET` ກັບ cutoff ເວລາໂມໂໂນທໍ, Miri ໃຊ້ຕາບໃນ process; ລະບົບອື່ນໆກັ່ນຕົວ `Unsupported`. ຕາບໃນ process ຈັດແບ່ງຕາມ hash ຂອງ address, `wake_one` ໄຫວຂຶ້ນທັງຫຼາຍໃນບັກ, ພາກລະຫັດອື່ນໆໃນບັກກວດຄ່າຂອງຕົນເອງກ່ອນປະ່ອກຊະນິດຄືນ, address ທີ່ຕ່າງກັນຈະບໍ່ມີການສູນເສຍການໄຫວຂຶ້ນ.

`ShmParkTable<BUCKET>` ເປັນຕາບຄິດເສັບການປະ່ອກຊະນິດທີ່ຢູ່ຫົວຂອງ shared region, ປະກອບມີ `magic`, `region_hash` ແລະ `wait_cnt_li`, ຕ້ອງການການລົງມືດ້ວຍ `init_in_place(region_hash)`. ລະດັບຕໍ່ໆໄປແຕ່ລະບັກ, ວັນ (word) ໃສ່ epoch ທີ່ວຽນຢູ່ 16 ບິດສູງ, ຈຳນວນລໍຖ້າຂອງ epoch ນັ້ນຢູ່ 16 ບິດຕໍ່າ. ການປະ່ອກຊະນິດຕະຫຼ່າງ process ຂອງ Windows ວຽນ 16 ສັນຍານາມມື້ຕາມ `epoch & 15`, ຕົວປ່ຽນທີ່ຕ່າງກັນໃນບັກດຽວກັນຈະບໍ່ກວມການໄຫວຂຶ້ນກັນ.

`ShmParkCtx::new(table, base_addr)` ກຳກັບຕາບລໍຖ້າກັບຂຶ້ນສ່ວນ mapping ຂອງ process ນັ້ນ, `rel_offset` ປ່ຽນ address ໂອຕໍມັດເປັນ offset ໃນ mapping. ໃນ Windows, context ນີ້ກັມນູນ handle ຂອງສັນຍານາມມື້ທີ່ເປີດສຳລັບການປະ່ອກຊະນິດຕະຫຼ່າງ process, ເມື່ອ context ຖືກຊະນິດຈະ `CloseHandle` ທັງໝົດ, ບໍ່ມີ cache ທົ່ວ process ອີກ.

### ຮົງ shared memory ແລະ ຂະໜາດຈຳແນກ page

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

ເວີເຊັນທີ່ເຮັດໄດ້ແບບເຂົ້າໃຈເຫັນໃນ `examples/shm_ring.rs`.

ເດີມຕົ້ນ shared region ຂອງ `ShmSpscRing` ແລະ `ShmMpscRing` ຕ້ອງ align ນ້ອຍໆ 128 ຊ້ວນ, `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` ຢູ່ offset 0, 128, 256 ຕາມລຳດັບ. ຕົວປ່ຽນຂອງ ring ທັງສອງຕ້ອງ `Copy`; `ShmPagedSlab` ຕ້ອງ `ShmPlain`, ໝາຍເຖິງປີ້ງບໍ່ມີ padding, ບໍ່ມີ pointer ແລະ ຄ່າໃດໆກໍ່ເປັນໄດ້, ແບບ ຊະນິ ແລະ array ໄດ້ລະອຽດ. `usize` ກັບ `isize` ໃຊ້ຕາມຂະໜາດ word ທີ່ດ້ານທັງສອງດຽວກັນ, ເມື່ອ share ຕະຫຼ່າງ architecture ຕ້ອງປ່ຽນໃຊ້ປີ້ງ fixed-width.

ຊະນິດ structure ທີ່ `#[repr(C)]` ສ້າງເອງໄດ້ລະອຽດໂດຍຕົນເອງເມື່ອ field ບໍ່ມີ padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: field ບັນຍຶດໃກ້ກັນບໍ່ມີ padding, bit pattern ຂອງຕົວເລກສັງຄະຕິທັງໝົດເປັນໄດ້.
unsafe impl ShmPlain for Row {}
```

ສ້າງ ແລະ ຕໍ່ເຮືອ:

- `required_byte_len(cap)` ກັ່ນຕົວຈຳນວນ byte ທີ່ຖືກຕ້ອງ.
- `init_in_slice` ລົງມືໃນ slice ທີ່ເຊັດໄດ້.
- `unsafe init_raw` ລົງມືໃນ raw mapping pointer.
- `unsafe attach_raw` ແລະ `unsafe attach_shm` ຕໍ່ເຮືອໃນ mapping ທີ່ລົງມືແລ້ວ; `attach_shm` ຮັບ `hio_trait::ShmRegion`.

`ShmSpscRing` ເດີນ `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` ເດີນ `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

SPSC ring ຈັດແຍກສະຖານະ producer ກັບ consumer, ເໝາະສຳລັບໃຊ້ ring ໜຶ່ງຕໍ່ worker process ໃດໆ PID. MPSC ring ເຊື່ອວ່າ producer ເຊື່ອໝັ້ນກັນ: ເມື່ອ producer ເປັນສະເພາະ `tail` ແລ້ວ, ກ່ອນຈະ publish `slot.turn`, ເປັນຕົວ consumer ຈະຕະກັບຢູ່ໃນ slot ທີ່ບໍ່ທັນຈຳ.

`ShmPagedSlab<T: ShmPlain>` ວາງ slot ໃນ fixed pre-mapped region, ເດີນ `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` ແລະ `for_each_live`.

ເມື່ອ closure ຂອງ `update` panic, slot ຈະກູ້ຄືນເປັນສະຖານະ `TAG_LIVE` ກ່ອນ update, payload ບໍ່ໄດ້ຖືກປ່ຽນ, handle ຫົວຍັງສືບຕໍ່ເຊັນ. Slot ທີ່ຖືກ alloc ໄວ້ແລ້ວຈະແກ້ຕົວ bitmap bit ທີ່ຖືກ `free` ທີ່ມາໃຫ້ຄາວລ້າແກ້ໄຂ.

ເມື່ອ writer ເປັນສະເພາະລະຫວ່າງ `alloc` ຫຼື `update`, slot ດັ່ງກ່າວຈະຕະກັບຢູ່ໃນສະຖານະກຳລັງຂຽນໄປສະເໝີ: `free`, `update` ແລະ `try_read_snapshot` ສຳລັບມັນຈະລົ້ມເຫຼວທັງໝົດ, ແລະ slot ນັ້ນຈະບໍ່ຖືກ alloc ອີກ. crash boundary ຂອງ ring ຂຽນໄວ້ໃນ module doc ຂອງ `src/shm_ring.rs`, slab ຕ່າງກັນກັບຂໍ້ນີ້.

ສະຖານະ slot ຖືກຖາວອນດ້ວຍ `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED`, ເມື່ອ generation ຕະກັນ `SHM_GEN_MAX` ຈະ retired ໄປສະເໝີ. `ShmHandle` ນຳ page ເລກ, slot ເລກ ແລະ generation, ເດີນ `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` ແລະ `from_u64`.

`ShmError` ປະກອບມີ `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` ແລະ `SlabFull`. `ShmSlabHdr` ເປັນ slab header ທີ່ຖືກ export; slot structure ບໍ່ export ໄປຂ້າງນອກ.

## ລາຍລະອຽດການວັດແທນສຸດທິ

${ ./bench/detail.md }
