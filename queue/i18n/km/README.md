# hio_queue

ម៉ូឌ្យូលជួរ lock-free និងអត្ថបទចែករំលែកឆ្លងដំណើរការក្នុង hio runtime។ វាផ្តល់ bounded ring, ការបញ្ជូនសមត្ថភាព 1, unbounded segment queue, និង ring ជាមួយ paged slab លើ shared memory mapping។ ផ្នែក wake ផ្តល់ tristate flag, topology-aware backoff, in-process address wait, និង cross-process futex ជាមួយ wait-on-address driver។

ជួរខ្លួនឯងប្រើតែ atomic operation ប៉ុណ្ណោះ; park និង wake ដំណើរការតាម system call របស់ platform, លើប្រព័ន្ធដែលគ្មាន address wait primitive វាសម្រេចទៅ condition variable bucket table ក្នុងដំណើរការ។ In-process ring, single-slot និង segment queue សរីសក់គ្នាដាក់លើ interface `RawQueue`, selector និង wait logic មិនត្រូវការបែងចែកប្រភេទជួរជាក់លាក់។

## ការវាយតម្លៃសមត្ថភាព

${ ./bench.md }

## លក្ខណៈសំខាន់

- ការបំបែក cache line: `CachePad` ធ្វើ alignment តាម cache line របស់ target architecture (x86_64, aarch64, arm64ec, powerpc64 គឺ 128 bytes), producer និង consumer cursor ឈរលើ cache line ផ្សេងគ្នា, ដើម្បីជៀសវាង false sharing។
- Bounded ring: slot array របស់ `SpscRing`, `MpscRing`, `MpmcRing` តម្រៀបតាម logical capacity, ticket number កម្លំលប់ trailing position ដែលមិនប្រើនៅចុងមួយជុំ, producer ក្នុង fast path មិនអាន consumer cursor។ `SpscRing` និង `LazySpscRing` គាំទ្រ batch push និង batch pop, `MpscRing` គាំទ្រ batch pop; `LazySpscRing` មិន allocate slot memory មុនការសរសេរដំបូង។
- Single-slot handoff: `OneSpsc` ប្រើ single slot និង atomic state word, `OneMpsc`, `OneMpmc` ប្រើ dual slot និង ticket number; logical capacity កំណត់ជា 1, storage គឺ inline, មិន allocate heap memory។
- Segment queue: capacity របស់ `SpscSeg`, `MpscSeg`, `MpmcSeg` គ្មានកំណត់, message តម្រៀបតាម block, block ដែលអានរួចចូល spare pool, ក្នុងស្ថានភាពស្ថិរ មិន call allocator ឡើងវិញ។

  ម្តងមួយ slot ក្នុង block មាន state `WRITE`, `READ`, `DESTROY`, អ្នកអានចុងក្រោយ reclaim ទាំង block។

  Producer ប្រើ CAS claim ticket number; producer ដែល claim slot ដែលអាចប្រើចុងក្រោយក្នុង block នឹង install successor block មុនពេលសរសេរ value, ដូច្នេះ consumer ពេលរក successor block មិន jump ឆ្លង block ដែលបាន reclaim រួចទេ។

  Consumer របស់ `MpscSeg` អានតែ published slot; consumer របស់ `MpmcSeg` claim ticket number ក្រើម, រួចរង់ចាំ producer ដែលត្រូវគ្នាសរសេរ value។

  Unbounded MPMC មាន `MpmcShardSeg` ដែលបែងចែក lane តាម producer thread: ម្តងមួយ lane ជា segment queue ឯករាជ្យ, រក្សា reclaim protocol ពេញលេញ, producer និង consumer មិន contend លើ ticket row តែមួយទៀត, consumer scan តែ lane ដែលបានប្រើតាម `used` bitmap។

  Lane ត្រូវបាន install តាមតម្រូវការ, ម្តងមួយ cache តែ spare block មួយចំនួនតិច; lane ដែលមិនប្រើ មិន allocate message block។
- Wake flag: `AwakeFlag` maintain `IDLE`, `NOTIFIED`, `AWAKE` បីស្ថានភាព; `mark_notified` ត្រឡប់ផ្ទាល់ពេល target បាន wake រួច, ពេលឃើញ wake របស់អ្នកដទៃកំពុង in-flight វារង់ចាំ claim ច្បាស់ជាមុន, បើ retract វា claim ម្តងទៀតនិង issue system call, `reset_to_idle` ត្រឡប់ wake ដែល compete ជាមួយ sleep, ជៀសវាងការខាត wake។
- Unified sleep gate: `SleepGate` រៀបចំ gate state, cache line padding និង `light_barrier` / `heavy_barrier` គូដាក់ក្នុងកន្លែងតែមួយ, ប្រើរួមគ្នារវាង selector, runtime core និង UI loop។ ទ្បានភាពគឺ `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: ក្រោយ claim ឈប់នៅ `PENDING` ដំបូង, wake ជោគជ័យទើបដាក់ `SIGNALED`, មិនជោគជ័យត្រឡប់ទៅ `ARMED`, ដូច្នេះភាគីដែលឃើញ in-flight claim នឹងរង់ចាំវាច្បាស់, មិនមែនយល់ថា wake ដែលមិនទាន់ដល់គឺបាន notify រួច។ `AwakeFlag` retract bit `NOTIFIED` ពេល wake មិនជោគជ័យ, retry មិនត្រូវបាន block ដោយ mark មុននោះរបស់ខ្លួនឯង។
- One-shot handoff: `oneshot` ប្រើ `fetch_or` ម្តង publish value និង wake, ទ្បានភាពទទួល អានម្តងឃើយបាន; async waker រក្សាទុក inline, poll រាប់ មិន clone រាប់, គាំទ្រ async poll, non-blocking receive, ទ្បានភាពទទួល cancel និង close ដោយ drop។
- Backoff និង park: `Backoff` និង `BackoffCfg` ដំណើរការតាម budget ពីរកម្រិត spin និង yield, តម្លៃ default ជ្រើសតាម architecture និងចំនួន CPU ដែលអាចប្រើ, `set_cfg` អាច override ការកំណត់ global។ ម៉ូឌ្យូល `park` ផ្តល់ `wait`, `wait_timeout`, `wake_one`, `wake_all` ក្នុងដំណើរការ, និង `Doorbell` ជាមួយ paired asymmetric barrier។
- Raw queue interface: `RawQueue` រួមបញ្ចូល push, pop, length និង capacity query; `RawSelectQueue` ប្រើ `try_select` ទទួល token, `read_token` បង្វែរ element, MPMC implementation កាន់ slot នៅ select ដំណាក់កាល។
- Layout fingerprint នៃ shared memory header គណនាដោយ FNV-1a ក្នុងមុខ, shared ring និង slab មិនប្រើ hash library; `ihash` ប្រើតែសម្រាប់ Windows named semaphore wait table cache។
- Cross-process wait: `OsSharedPark` implement `SharedPark` នៃ [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs), macOS ប្រើ `os_sync_wait_on_address`, Linux ប្រើ `FUTEX_WAIT_BITSET` ជាមួយ monotonic clock deadline។ `ShmParkTable` និង `ShmParkCtx` ដាក់ wait count table ក្នុង shared mapping, និង convert offset តាម mapping base address។
- Shared memory ring និង slab: `ShmSpscRing`, `ShmMpscRing` បង្ហាញ internal pointer ជា byte offset ធៀបនឹង mapping base address, អាច attach លើ virtual address ផ្សេងគ្នាក្នុងដំណើរការផ្សេងគ្នា; `ShmPagedSlab` ប្រើ fixed page, bitmap និង generational seqlock ដើម្បីផ្តល់ snapshot read។

## Feature gate

- `default`: បើក `std` និង `shm` ក្នុងពេលតែមួយ។
- `std`: បើករួមគ្នា `hio_trait/std`, `thiserror?/std`, `libc` និង `ihash` (សម្រាប់ Windows target តែមួយគត់)។ បន្ថែម in-process address wait និង doorbell (`park`, `Doorbell`, `OsSharedPark`), one-shot handoff របស់ `oneshot`, ការ convert `ShmError` ទៅ `std::io::Error`, និង backoff config ដែល detect តាមចំនួន CPU; Windows named semaphore wait table ប្រើ `ihash`។
- `shm`៖ បញ្ចូល `thiserror`។ បន្ថែម `ShmSpscRing`、`ShmMpscRing`、`ShmPagedSlab`、`ShmHandle`、`ShmSlabHdr` និង `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`។
- `spin-stats`៖ បើក `std` ជាមួយគ្នា។ បន្ថែមកាត់ត្រាចាកចេញបណ្ដោះអាសន្នតាមថ្នេរ និងកាត់ត្រាការអាន inflight（`spin_stat::Stats`、`take` និង `record_*`）ដើម្បីឱ្យឧបករណ៍វាស់វែងកំណត់មូលហេតុនៃការរង់ចាំទៅថ្នេរ; កាត់ត្រាជម្រើសស្ថិតនៅ `hio_chan::spin_stat`។ តាមធម្មតាបិទ បើកបន្ទាប់ពីនីមួយៗជំហានចាកចេញបណ្ដោះអាសន្នបន្ថែមការណែនាំមួយចំនួន។

នៅពេលបិទ `std`（`--no-default-features`）កញ្ចប់ទាំងមូលត្រូវបានកុំផ្លុំដោយ `#![no_std]` + `alloc`៖ រង្វិលជុំក្នុងដំណើរការ、ជួរស្លត់តែមួយ、ជួរបែងផ្នែក、`Backoff`、`AwakeFlag` និង `ShmParkTable`/`ShmParkCtx` នៅតែអាចប្រើបាន ដំណាក់កាលបោះបង់នៃការចាកចេញបណ្ដោះអាសន្នធ្លាក់ចុះទៅជា `core::hint::spin_loop()` របាំងប្រើ `fence` ផ្នែករឹងសុទ្ធ; `park`、`Doorbell`、`OsSharedPark` និងការបម្លែង `std::io::Error` ត្រូវបានដកចេញ។ បើបិទ `shm` ទៀត នោះរង្វិលជុំអង្គចងចាំចែករំលែក、slab អង្គចងចាំចែករំលែក、`ShmError` និងអាស្រ័យ `thiserror` ក៏ត្រូវបានដកចេញដែរ នៅពេលនេះដើមឈើអាស្រ័យមិនមាន `std`、`libc` និង `windows-sys` ទៀតទេ។

## រចនាសម្ព័ន្ធផ្ទាំង

មានតែការអនុវត្តដែលត្រូវបានយោងពីខាងក្រៅតាមផ្លូវប៉ុណ្ណោះដែលរក្សា `pub mod`（`backoff`、`barrier`、`park`、`spin_stat`）; ម៉ូឌុលផ្សេងទៀតជាឯកជន ធាតុសាធារណៈទាំងអស់ត្រូវបាននាំចេញត្រង់ពីឫស crate។

- `src/lib.rs`៖ ការប្រកាសម៉ូឌុល、ការគ្របដណ្ដប់លក្ខណៈ និងការនាំចេញសាធារណៈ។
- `src/raw.rs`៖ `RawQueue` និង `RawSelectQueue` trait។
- `src/pad.rs`៖ វេចខ្ចប់ការតម្រឹមខ្សែកាស `CachePad`។
- `src/lap.rs`៖ ការគណនាលេខសំបុត្រ និងការផ្គូផ្គងស្លត់សម្រាប់រង្វិលជុំមានដែនកំណត់។
- `src/heap.rs`៖ ការបង្រួមការស្ដារឡើងវិញនៃ heap ក្រោម glibc ដើម្បីជៀសវាងការបង្ក `malloc_trim` នៅពេលបញ្ចេញរាល់ដង។
- `src/shm_util.rs`៖ ជំនួយសម្រាប់ការតម្រឹម、ការគណនារចនាសម្ព័ន្ធ និងការផ្ទៀងផ្ទាត់ព្រំដែននៃតំបន់ចែករំលែក។
- `src/spsc_ring.rs`៖ រង្វិលជុំ SPSC មានដែនកំណត់ និងកំណែបំណែងចែកយឺតៗ។
- `src/mpsc_ring.rs`៖ រង្វិលជុំ MPSC មានដែនកំណត់។
- `src/mpmc_ring.rs`៖ រង្វិលជុំ MPMC មានដែនកំណត់។
- `src/turn_ring.rs`៖ រង្វិលជុំលេខសំបុត្រដែល `MpscRing` និង `MpmcRing` ប្រើរួមគ្នា ជាប្រភេទផ្ទៃក្នុង មិននាំចេញទៅខាងក្រៅ។
- `src/seg_spare.rs`៖ បណ្ដុំប្លុកបម្រុង `SparePool` និងពិធីការប្លុក `SpareBlock` សម្រាប់ជួរបែងផ្នែក ជាប្រភេទផ្ទៃក្នុង។
- `src/one.rs`៖ ជួរ SPSC、MPSC និង MPMC ដែលមានសមត្ថភាព 1។
- `src/seg_spsc.rs`៖ ជួរ SPSC បែងផ្នែកដែលមិនមានដែនកំណត់។
- `src/seg_mpsc.rs`៖ ជួរ MPSC បែងផ្នែកដែលមិនមានដែនកំណត់ មានខ្សែលេខសំបុត្រតែមួយ និង FIFO សកលឆ្លងកាត់អ្នកផលិត។
- `src/seg_shard.rs`៖ យន្តការឆានែលដែលជួរ MPSC និង MPMC បែងចែកប្រើរួមគ្នា៖ កាសឆានែលថ្នេរ、តារាងដំឡើងយឺតៗ、ការប្រកួតប្រជែងនៅពេលដំឡើងលើកដំបូង、ការស្ដារឡើងវិញប្លុកបម្រុង、ការរុករក bitmap និងការបំផ្លាញ（`std` លក្ខណៈ）។
- `src/seg_mpsc_shard.rs`៖ កំណែ MPSC ដែលមិនមានដែនកំណត់ និងបែងចែកតាមថ្នេរអ្នកផលិត ដោយមាន `MpscSeg` ឯករាជ្យមួយសម្រាប់ឆានែលនីមួយៗ ក្នុងថ្នេរតែមួយ FIFO ឆ្លងថ្នេរមិនមានលំដាប់（`std` លក្ខណៈ）។
- `src/seg_mpmc.rs`៖ ជួរ MPMC បែងផ្នែកដែលមិនមានដែនកំណត់ មានខ្សែលេខសំបុត្រតែមួយ និង FIFO សកលឆ្លងកាត់អ្នកផលិត។
- `src/seg_mpmc_shard.rs`៖ កំណែ MPMC ដែលមិនមានដែនកំណត់ និងបែងចែកតាមថ្នេរអ្នកផលិត ដោយមាន `MpmcSeg` ឯករាជ្យមួយសម្រាប់ឆានែលនីមួយៗ អ្នកប្រើប្រាស់រុករកឆានែលទាំងអស់; ក្នុងថ្នេរតែមួយ FIFO ឆ្លងថ្នេរមិនមានលំដាប់（`std` លក្ខណៈ）។
- `src/awake.rs`៖ សញ្ញាដឹងឱ្យដឹងដែលមានស្ថានភាពបី។
- `src/sleep_gate.rs`៖ ទ្វារគេង `SleepGate` រួមមានស្ថានភាពទទួលយកកំពុងដំណើរការ `PENDING`។
- `src/oneshot.rs`៖ ការប្រគល់តម្លៃតែមួយដង `OneshotTx`、`OneshotRx` និង `oneshot`（`std` លក្ខណៈ）។
- `src/backoff.rs`៖ ការចាកចេញបណ្ដោះអាសន្នតាមរយៈការវិលជុំ និងការបោះបង់។
- `src/park.rs`៖ ការរង់ចាំដោយប្រើអាសយដ្ឋានក្នុងដំណើរការ、ការដឹងឱ្យដឹង និងការដង្ហែកន្លង（`std` លក្ខណៈ）។
- `src/barrier.rs`៖ របាំងអង្គចងចាំនៅព្រំដែនដឹងឱ្យដឹង បែងចែកជាបួនក្រុម។
  - គូមិនស៊ីសង្វាក់៖ `light_barrier`、`heavy_barrier`、`light_barrier_free`។ នៅពេល Linux ចុះឈ្មោះ `membarrier` ប្រភេទ expedited ផ្លូវក្ដៅមិនប្រើរបាំងផ្នែករឹងទេ ខណៈ Windows ប្រើ `compiler_fence` រួមជាមួយ `FlushProcessWriteBuffers` នៅផ្លូវត្រជាក់; `light_barrier_free` រាយការណ៍ថាតើផ្នែកស្រាលនៃប្រព័ន្ធនេះមិនប្រើរបាំងផ្នែករឹងឬអត់ ដើម្បីឱ្យភាគីហៅអាចជ្រើសរើសរវាងពិធីការទាំងពីរ។
  - SC ស៊ីសង្វាក់៖ `sc_fence`、`sc_edge`、`sc_fence_after_rmw`។
  - ជំនួយរុករកបន្ទាប់ពី RMW៖ `light_probe_after_rmw_u8`、`sc_probe_after_rmw_u8`、`light_probe_u8`、`sc_probe_u8`។
  - របាំងឈប់រង់ចាំ៖ `park_fence`។
- `src/park_shared.rs`៖ ឌ្រាយវើរ `SharedPark` ឆ្លងដំណើរការ（`std` លក្ខណៈ） និងតារាងរង់ចាំចែករំលែកដែលអាចប្រើបានដោយគ្មាន `std`។
- `src/shm_ring.rs`៖ រង្វិលជុំ SPSC និង MPSC តាមអង្គចងចាំចែករំលែក（`shm` លក្ខណៈ）។
- `src/shm_slab.rs`៖ slab បែងទំព័រតាមអង្គចងចាំចែករំលែក（`shm` លក្ខណៈ）។
- `src/spin_stat.rs`៖ ការចាកចេញបណ្ដោះអាសន្នតាមថ្នេរ និងកាត់ត្រាការអាន inflight（`spin-stats` លក្ខណៈ）។
- `src/error.rs`៖ `ShmError`（`shm` លក្ខណៈ）។

## ការប្រើប្រាស់ និងចំណុចប្រទាក់

រង្វិលជុំ ស្លត់តែមួយ និងជួរឈរបំណែងក្នុងប្រូសេស សុទ្ធតែអនុវត្ត `hio_queue::RawQueue`។ មេធូដចុងបញ្ចូល និងចុងដកចេញសុទ្ធតែជា `unsafe`៖ ភាគីហៅប្រើត្រូវធានាថា ជួរឈរនីមួយៗមានតែចំនួនអ្នកផលិត និងអ្នកប្រើប្រាស់ដែលបានអនុញ្ញាតប៉ុណ្ណោះ SPSC មានអ្នកផលិតម្នាក់ និងអ្នកប្រើប្រាស់ម្នាក់ MPSC មានអ្នកផលិតច្រើន និងអ្នកប្រើប្រាស់ម្នាក់ MPMC មានចំនួនតាមត្រូវការ។ `len`、`cap`、`is_empty` និង `is_full` ជាគូរសនិទានអានតែប៉ុណ្ណោះ ដែលអាចចែករំលែកដោយសុវត្ថិភាព។ `MultiProducer` និង `MultiConsumer` គឺជាស្លាកដែលបញ្ជាក់ថាជួរឈរអនុញ្ញាតឱ្យមានអ្នកផលិត ឬអ្នកប្រើប្រាស់ច្រើន ហើយឆានែលកម្រិតខ្ពស់ប្រើស្លាកទាំងនេះដើម្បីកំណត់ការចម្លងដៃគ្រប់ចុងបញ្ចូល។ `LazySpscRing` អនុវត្តតែ `RawQueue` ប៉ុណ្ណោះ រីឯរង្វិលជុំមានដែនកំណត់ ស្លត់តែមួយ និងជួរឈរបំណែងផ្សេងទៀត អនុវត្តទាំង `RawQueue` និង `RawSelectQueue` ដើម្បីឱ្យឧបករណ៍ជ្រើសរើសអាចយកទិន្នន័យតាមពីរដំណាក់កាល។

### រង្វិលជុំមានដែនកំណត់

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: ឧទាហរណ៍នេះមានតែអ្នកផលិត និងអ្នកប្រើប្រាស់ម្នាក់ប៉ុណ្ណោះ។
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

កំណែពេញលេញដែលអាចដំណើរការបាន សូមមើល `examples/queue_basic.rs`（ដែលក៏បង្ហាញពីការប្រគល់ស្លត់តែមួយ និងជួរឈរបំណែងផងដែរ）។

`SpscRing::new(cap)`、`LazySpscRing::new(cap)`、`MpscRing::new(cap)` និង `MpmcRing::new(cap)` បង្កើតជួរឈរដែលមានទំហំឡូជិក `cap`។

`SpscRing` និង `LazySpscRing` ផ្តល់ `unsafe push_batch` និង `unsafe pop_batch` រីឯ `MpscRing` ផ្តល់ `unsafe pop_batch`（ភាគីហៅប្រើត្រូវជាអ្នកប្រើប្រាស់តែម្នាក់គត់）។ `unsafe pop_batch_mapped` របស់ SPSC នៅតែរុញគូរសនិទានអ្នកប្រើប្រាស់ទៅមុខ ទោះបីជា closure ផ្គូផ្គងកើត panic ក៏ដោយ ហើយស្លត់ដែលបានដកចេញរួចនឹងមិនត្រូវបានអានម្តងទៀតឡើយ៖ closure ផ្គូផ្គងមិនត្រូវហៅវិញលើរង្វិលជុំដដែលទេ។ `LazySpscRing` មិនចំណាយទំហំសម្រាប់អារេស្លត់ទេ រហូតដល់ការសរសេរលើកដំបូង ហើយ `is_allocated` រាយការណ៍ពីស្ថានភាពនេះ។

`MpscRing` និង `MpmcRing` ចែករំលែករង្វិលជុំលេខសំបុត្រខាងក្នុង `TurnRing` ដើម្បីកំណត់ទីតាំងស្លត់តាមលេខសំបុត្រ ហើយប្រើស្លាកស្លត់ `Release` ដើម្បីបញ្ចេញធាតុ ព្រមទាំងប្រើប្រាស់បង្ការអសមមាត្រ（បង្ការស្រាលសម្រាប់អ្នកផលិត និងបង្ការធ្ងន់សម្រាប់ផ្នែករង់ចាំ）ដែលត្រូវគ្នានឹងការរកឃើញជួរឈរទទេរបស់ឧបករណ៍ជ្រើសរើស៖ ភាគីប្រើប្រាស់របស់ `MpscRing` រស់តែសរសេរទៅក្នុងកាស្សែរបស់ខ្លួន ដោយមិនប្រើ CAS។

### ការប្រគល់ស្លត់តែមួយ និងជួរឈរបំណែង

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: ឧទាហរណ៍នេះមានតែអ្នកផលិត និងអ្នកប្រើប្រាស់ម្នាក់ប៉ុណ្ណោះ។
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`、`OneMpsc::new()` និង `OneMpmc::new()` មិនទទួលទំហំទេ ដោយមានទំហំឡូជិកថេរ 1 ហើយស្ថានភាពជាមួយស្លត់ត្រូវបានរួមបញ្ចូលក្នុង struct។

`SpscSeg::new()`、`MpscSeg::new()` និង `MpmcSeg::new()` បង្កើតជួរឈរគ្មានដែនកំណត់។ `push` មិនបង្ហាញកំហុសទេ ប៉ុន្តែជា `unsafe` ហើយភាគីហៅប្រើត្រូវជាអ្នកផលិតតែម្នាក់គត់៖ `try_pop` ក៏ទាមទារឱ្យមានអ្នកប្រើប្រាស់តែម្នាក់គត់ដែរ។ `trim_spare` ដោះស្រាយប្លុកក្នុងស្តុកបម្រុង និងបង្ហាញចំនួនដែលបានដោះស្រាយ។

### ការប្រកួតប្រជែងនឹងការប្រកួតប្រជែង ការចុះថយ និងការឈប់ស្ងៀម

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// ភាគីផ្ញើ៖ បើគោលដៅបានភ្ញាក់រួចហើយ នឹងបង្ហាញ true ដោយមិនចាំបាច់ប្រើការហៅប្រព័ន្ធ៖ បើការប្រកួតប្រជែងនឹងការប្រកួតប្រជែងដែលកំពុងដំណើរការមិនទាន់បានផ្តាច់ព្រៀងទេ ភាគីផ្ញើត្រូវចាប់ផ្តើមការហៅប្រព័ន្ធសរសេរខ្លួនឯង
let already_awake = flag.mark_notified();
// វដ្តរបស់គោលដៅ៖ បញ្ចេញ IDLE ហើយបង្ហាញថាមានការប្រកួតប្រជែងនឹងការប្រកួតប្រជែង
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

កំណែពេញលេញដែលអាចដំណើរការបាន សូមមើល `examples/wake_backoff.rs`។

`new` របស់ `AwakeFlag` បង្ហាញស្ថានភាព `AWAKE`៖ `set_awake` លុបបំបាត់ការជូនដំណឹងដែលកំពុងរង់ចាំដំណើរការ រីឯ `reset_to_idle` បញ្ចេញ `IDLE` មុនចូលស្ងប់។ `mark_notified` កត់ត្រាការប្រកួតប្រជែងនឹងការប្រកួតប្រជែង និងបង្ហាញថាតើលើកនេះត្រូវការការហៅប្រព័ន្ធឬអត់៖ បើគោលដៅភ្ញាក់ វាបង្ហាញ true៖ បើមានតែប៊ីត `NOTIFIED` ប៉ុណ្ណោះ នោះមានន័យថាការហៅរបស់ភាគីផ្ញើម្នាក់ទៀតនៅតែកំពុងដំណើរការ ដូច្នេះវាចាប់ផ្តើមវិលរង់ចាំដោយមានដែនកំណត់ ដើម្បីឱ្យការហៅនោះបានផ្តាច់ព្រៀង៖ បើគោលដៅប្រែទៅជា `AWAKE` វាត្រូវបានចាត់ទុកថាការជូនដំណឹងបានទៅដល់ហើយ៖ បើការទទួលត្រូវបានដកវិញ វានឹងទទួលវិញម្តងទៀត និងបង្ហាញ false ដើម្បីឱ្យភាគីហៅប្រើចាប់ផ្តើមការហៅប្រព័ន្ធ។

`BackoffCfg::new(spin_limit, yield_limit)` កំណត់ថវិកាដែលអាចប្រើបាន៖ `Backoff::new` ប្រើការកំណត់សកលបច្ចុប្បន្ន រីឯ `with_cfg` ប្រើការកំណត់ដែលបានបញ្ជាក់ជាក់លាក់ រីឯ `with_profile` ទទួល `HardwareProfile` ដើម្បីកំណត់ជម្រៅវិល និងជម្រៅប្រគល់ឱកាស ហើយ `for_selector_wait` ត្រូវបានប្រើសម្រាប់ការរង់ចាំបិទរបស់ឧបករណ៍ជ្រើសរើស។ `spin`、`snooze` និង `yield_now` រុញលំដាប់ទៅមុខ រីឯ `is_done` បង្ហាញថាថវិកាបានអស់ ហើយ `reset` ចាប់ផ្តើមឡើងវិញ។ `set_cfg` ជំនួសការកំណត់កម្រិតប្រូសេស រីឯ `active_cfg` បង្ហាញការកំណត់ដែលកំពុងមានប្រសិទ្ធភាព។

ម៉ូឌុល `hio_queue::park` មាន `wait`、`wait_timeout`、`wake_one` និង `wake_all` ដំណើរការ `AtomicU32`។ `Doorbell` ផ្តល់ `arm`、`ring`、`disarm`、`is_armed`、`wait_if_armed` និង `park_until`។

### ចំណុចប្រទាក់ជួរឈរដើម

`RawQueue` កំណត់ `Item` និង `IS_BOUNDED` ហើយផ្តល់មេធូដខាងក្រោម៖

- `unsafe try_push_ptr`៖ ផ្ទេរធាតុមួយពី pointer ទៅជួរឈរ ហើយកម្មសិទ្ធិត្រូវបានផ្ទេរទៅជួរឈរនៅពេលជោគជ័យ។
- `unsafe try_push` និង `unsafe try_push_one`៖ ចុចធាតុតាមតម្លៃ ហើយបើបរាជ័យ នឹងបង្ហាញតម្លៃដើមវិញ៖ ភាគីហៅប្រើត្រូវជាអ្នកផលិតដែលជួរឈរអនុញ្ញាត។ `try_push_one` ត្រួតពិនិត្យតែម្តងប៉ុណ្ណោះ៖ បើរង្វិលជុំពេញ វាបរាជ័យភ្លាមៗ ដោយមិនដំណើរការការវិលរង់ចាំដែលមានដែនកំណត់សម្រាប់ភាគីផ្ញើដែលកំពុងរង់ចាំ ដើម្បីឱ្យការផ្ញើអស៊ីនគ្រោង និង `try_send` អាចគ្រប់គ្រងថវិកាការសាកល្បងឡើងវិញដោយខ្លួនឯង។
- `unsafe try_pop` និង `unsafe try_pop_final`៖ ដកធាតុចេញ៖ ភាគីហៅប្រើត្រូវជាអ្នកប្រើប្រាស់ដែលជួរឈរអនុញ្ញាត ហើយកំណែចុងក្រោយត្រូវបានប្រើសម្រាប់ផ្លូវរង់ចាំ និងផ្លូវជ្រើសរើសដែលត្រូវពិនិត្យម្តងទៀត។
- `len`、`cap`、`is_empty` និង `is_full`៖ ពិនិត្យប្រវែង និងទំហំសម្រាប់ជួរឈរ ដែល `cap` របស់ជួរឈរគ្មានដែនកំណត់នឹងបង្ហាញ `None`។

`RawSelectQueue` បន្ថែម `Token` និង `CLAIM_ON_SELECT` ហើយផ្តល់៖

- `unsafe try_select`៖ ព្យាយាមជ្រើសរើសធាតុបន្ទាប់ដែលអាចអានបាន និងបង្ហាញ token៖ បើ `CLAIM_ON_SELECT` ជា true វានឹងកាន់កាប់ស្លត់នោះផងដែរ។
- `unsafe read_token`៖ ដកធាតុចេញតាម token។
- `unsafe drop_token`៖ បោះបង់ token កាន់កាប់ទំហឹង ដែលមិនទាន់បានអាន; ត្រូវហៅនៅពេល `CLAIM_ON_SELECT` ជា true។

`MpmcRing`、`OneMpmc`、`MpmcSeg` និង `MpmcShardSeg` មាន `CLAIM_ON_SELECT` ជា true ខណៈការអនុវត្តផ្សេងទៀតមានតម្លៃ false។

`CachePad<T>` រៀបតម្លៃឱ្យស្របតាមខ្សែកាស្សេ ហើយត្រូវបានបង្កើតដោយ `CachePad::new` ដោយវាលសាធារណៈផ្ទុកតម្លៃខាងក្នុងដោយផ្ទាល់។

### ការរង់ចាំឆ្លងដំណើរការ

`OsSharedPark` អនុវត្ត `wait_u32`、`wake_one` និង `wake_all` របស់ `hio_trait::SharedPark`។ macOS បកស្រាយ `os_sync_wait_on_address` តាមរយៈ `dlsym` ខណៈ Linux ប្រើ `FUTEX_WAIT_BITSET` និងពេលកំណត់តាមនាឡិកាម៉ូណូតូន ហើយ Miri ប្រើតារាងក្នុងដំណើរការ; ស៊ីស្ទេមផ្សេងទៀតត្រឡប់ `Unsupported`។ តារាងក្នុងដំណើរការបែងចែកបាច់តាមហាស៍អាសយដ្ឋាន `wake_one` បំផុសបាច់ទាំងមូល អ្នករង់ចាំផ្សេងទៀតក្នុងបាច់ពិនិត្យតម្លៃរបស់ខ្លួនឡើងវិញ រួចឈប់រង់ចាំម្តងទៀត អាសយដ្ឋានប៉ះទង្គិចមិនបាត់បង់ការបំផុស។

`ShmParkTable<BUCKET>` ជាតារាងរាប់ការរង់ចាំស្ថិតនៅផ្នែកខាងមុខតំបន់ចែករំលែក មាន `magic`、`region_hash` និង `wait_cnt_li` ហើយ `init_in_place(region_hash)` បំពេញការចាប់ផ្តើម។ ពាក្យនីមួយៗរបស់បាច់ដាក់ epoch ប្ដូរជារវល់នៅប៊ីត 16 ខាងលើ និងចំនួនអ្នករង់ចាំក្នុង epoch បច្ចុប្បន្ននៅប៊ីត 16 ខាងក្រោម។ ការរង់ចាំឆ្លងដំណើរការលើ Windows ប្ដូររវល់តាម `epoch & 15` ដោយប្រើសេម៉ាហ្វូរដែលមានឈ្មោះចំនួន 16 អាសយដ្ឋានផ្សេងគ្នាក្នុងបាច់តែមួយមិនលួចការបំផុសពីគ្នា។

`ShmParkCtx::new(table, base_addr)` ភ្ជាប់តារាងរង់ចាំទៅអាសយដ្ឋានមូលដ្ឋានការផ្គូផ្គងរបស់ដំណើរការបច្ចុប្បន្ន `rel_offset` បំលែងអាសយដ្ឋានអាតូមិកទៅជាចម្ងាយផ្លាស់ទីក្នុងតំបន់ផ្គូផ្គង។ ក្រោម Windows បរិបទនេះកាន់កាប់ handle នៃសេម៉ាហ្វូរដែលមានឈ្មោះសម្រាប់ការរង់ចាំឆ្លងដំណើរការ ហើយហៅ `CloseHandle` ជាសាធារណៈនៅពេលបរិបទត្រូវបានដំឡើង មិនមានការស្តុកទុកអចិន្ត្រៃយ៍កម្រិតដំណើរការទៀត។

### រង្វង់អង្គចងចាំចែករំលែក និងរចនាសម្ព័ន្ធបង្ហាញទំព័រ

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

កំណែពេញលេញដែលអាចដំណើរការបាន មើលក្នុង `examples/shm_ring.rs`។

អាសយដ្ឋានមូលដ្ឋានតំបន់ចែករំលែករបស់ `ShmSpscRing` និង `ShmMpscRing` ត្រូវរៀបស្របយ៉ាងហោចណាស់ 128 បៃតូ `ShmRingHdr`、`ShmProducerLine` និង `ShmConsumerLine` ស្ថិតនៅចម្ងាយផ្លាស់ទី 0、128 និង 256 រៀងគ្នា។ ប្រភេទធាតុរបស់រង្វង់ទាំងពីរត្រូវតែអនុវត្ត `Copy`; `ShmPagedSlab` ត្រូវការ `ShmPlain` ពោលគឺប្រភេទ `Copy` ដែលគ្មាន padding គ្មាន pointer ហើយរូបភាពប៊ីតណាមួយក៏សុពល ដែលប្រភេទស្កាលែរ និងអារេបានអនុវត្តរួច។ `usize` និង `isize` ប្រើដោយផ្អែកលើទទឹងពាក្យដូចគ្នារវាងភាគីទាំងពីរ ពេលចែករំលែកឆ្លងស្វ័យមានមែតត្រូវប្តូរជាប្រភេទមានទទឹងថេរ។

ស្ថាបត្យកម្មផ្ទាល់ខ្លួនដែលមាន `#[repr(C)]` អាចអនុវត្តដោយខ្លួនឯង ប្រសិនបើវាលគ្មាន padding៖

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: វាលត្រូវបានរៀបជាប់គ្នាដោយគ្មាន padding រូបភាពប៊ីតទាំងអស់របស់ចំនួនគឺសុពល។
unsafe impl ShmPlain for Row {}
```

ការបង្កើត និងការភ្ជាប់៖

- `required_byte_len(cap)` ត្រឡប់ចំនួនបៃតូដែលត្រឹមត្រូវ។
- `init_in_slice` បំពេញការចាប់ផ្តើមនៅក្នុង slice ដែលអាចសរសេរបាន។
- `unsafe init_raw` បំពេញការចាប់ផ្តើមលើ pointer ផ្គូផ្គងដើម។
- `unsafe attach_raw` និង `unsafe attach_shm` ភ្ជាប់ទៅតំបន់ផ្គូផ្គងដែលបានចាប់ផ្តើមរួច; `attach_shm` ទទួល `hio_trait::ShmRegion`។

`ShmSpscRing` ផ្តល់ `try_push`、`push_batch`、`try_pop`、`pop_batch`、`len`、`is_empty`、`is_full` និង `cap`។ `ShmMpscRing` ផ្តល់ `try_push`、`try_pop`、`len`、`is_empty` និង `cap`។

រង្វង់ SPSC បំបែកស្ថានភាពអ្នកផលិត និងអ្នកប្រើប្រាស់ ស័ក្តិសមសម្រាប់ឱ្យ PID នីមួយៗរបស់ដំណើរការការងារប្រើរង្វង់មួយ។ រង្វង់ MPSC សន្មតថាអ្នកផលិតទុកចិត្តគ្នា៖ ប្រសិនបើអ្នកផលិតដួលរលំក្រោយពេលកាន់កាប់ `tail` ប៉ុន្តែមុនពេលបង្ហាញ `slot.turn` អ្នកប្រើប្រាស់នឹងឈប់នៅ slot ដែលមិនទាន់បញ្ចប់នោះ។

`ShmPagedSlab<T: ShmPlain>` បំណែងចែក slot នៅក្នុងតំបន់ដែលបានផ្គូផ្គងជាមុនដោយទំហំថេរ ផ្តល់ `required_byte_len(page_cnt, slot_per_page)`、`init_in_slice`、`unsafe init_raw`、`unsafe attach_raw`、`capacity`、`alloc`、`update`、`free`、`try_read_snapshot` និង `for_each_live`។

ប្រសិនបើ closure ក្នុង `update` បង្កការ panic slot នឹងត្រូវបានស្តារទៅស្ថានភាព `TAG_LIVE` មុនការធ្វើបច្ចុប្បន្នភាព ដោយ payload មិនត្រូវបានសរសេរឡើងវិញ ហើយ handle ចាស់នៅតែមានសុពលភាព។ Slot ដែលបានបំណែងចែករួចនឹងជួសជុលប៊ីតក្នុង bitmap ដែលត្រូវបានលុបដោយច្រឡំដោយ `free` ដែលមកយឺត។

ប្រសិនបើភាគីសរសេរដួលរលំកណ្តាលពេល `alloc` ឬ `update` slot នោះនឹងនៅសល់ក្នុងស្ថានភាពកំពុងសរសេរជាអចិន្ត្រៃយ៍៖ `free`、`update` និង `try_read_snapshot` នឹងបរាជ័យទាំងអស់ ហើយ slot នោះក៏មិនត្រូវបានបំណែងចែកឡើងវិញដែរ។ ព្រំដែនការដួលរលំនៅម្ខាងរបស់រង្វង់ត្រូវបានកត់ត្រាក្នុងឯកសារម៉ូឌុលរបស់ `src/shm_ring.rs` ចំណែកព្រំដែននៅម្ខាងរបស់ slab គឺជាចំណុចនេះ។

ស្ថានភាព slot ត្រូវបានសម្គាល់ដោយ `TAG_FREE`、`TAG_WRITING`、`TAG_LIVE` និង `TAG_RETIRED` ហើយនឹងត្រូវបានស្នាក់នៅជាអចិន្ត្រៃយ៍នៅពេលជំនាន់ឈានដល់ `SHM_GEN_MAX`។ `ShmHandle` ផ្តុំលេខទំព័រ លេខ slot និងជំនាន់ ផ្តល់ `new`、`page_idx`、`slot_idx`、`r#gen`、`to_u64` និង `from_u64`។

`ShmError` រួមមាន `BadMagic`、`VersionMismatch`、`KindMismatch`、`LayoutMismatch`、`Unaligned`、`BufferTooSmall`、`InvalidCap` និង `SlabFull`។ `ShmSlabHdr` ជារចនាសម្ព័ន្ធខួរ slab ដែលបាននាំចេញ; រចនាសម្ព័ន្ធស្លតមិននាំចេញទៅខាងក្រៅទេ។

## ព័ត៌មានលម្អិតអំពីការវាយតម្លៃប្រសិទ្ធភាព

${ ./bench/detail.md }
