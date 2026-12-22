# hio_queue

hio runtime ၏ lock မသုံးသော queue များနှင့် cross-process shared memory component များ။ ၎င်းသည် bounded ring၊ capacity 1 one-shot handoff၊ unbounded segmented queue၊ shared memory mapping ပေါ်ရှိ ring နှင့် paged slab များကို ပံ့ပိုးပေးသည်။ Wakeup ဘက်တွင် three-state flag၊ topology-aware backoff၊ in-process address waiting၊ cross-process futex နှင့် wait-on-address driver များကို ပံ့ပိုးထားသည်။

Queue ကိုယ်တိုင်သည် atomic operation များကိုသာ အသုံးပြုသည်။ Park နှင့် wakeup များကို platform system call များဖြင့် လုပ်ဆောင်ပြီး address waiting primitive မရှိသော system များတွင် in-process condition variable bucket table သို့ ပြန်ဆုတ်သည်။ In-process ring၊ single-slot နှင့် segmented queue များကို `RawQueue` interface တစ်ခုတည်းအောက်သို့ ပေါင်းစည်းထားသဖြင့် selector နှင့် waiting logic များသည် queue အမျိုးအစားကို ခွဲခြားစဉ်းစားစရာ မလိုအပ်ပေ။

## လုပ်ဆောင်မှု တွေ့ဆန်း

${ ./bench.md }

## ပင်မ ဂုဏ်သတ္တိများ

- Cache line isolation: `CachePad` သည် target architecture ၏ cache line အတိုအခုံ (x86_64၊ aarch64၊ arm64ec၊ powerpc64 အတွက် 128 bytes) ဖြစ်သည်။ Producer နှင့် consumer cursor များသည် မတူညီသော lines တွင် နေရာယူပြီး false sharing ကို ရှောင်ရှားသည်။
- Bounded ring: `SpscRing`၊ `MpscRing`၊ `MpmcRing` ၏ slot array သည် logical capacity အရ layout လုပ်ထားပြီး၊ ticket number သည် lap တစ်ခုစီတွင် မသုံးသော tail positions များကို မှားသည်။ Producer သည် fast path တွင် consumer cursor ကို မဖတ်တော့ပါ။ `SpscRing` နှင့် `LazySpscRing` များသည် batch push နှင့် pop ကို support ပြီး၊ `MpscRing` သည် batch pop ကို support သည်။ `LazySpscRing` သည် initial write မတိုင်မီ slot memory မမှဝေပါ။
- Single-slot handoff: `OneSpsc` သည် single-slot နှင့် atomic state word ကို အသုံးပြုပြီး၊ `OneMpsc`၊ `OneMpmc` များသည် dual-slot နှင့် ticket number ကို အသုံးပြုသည်။ Logical capacity သည် 1 တာ fixed ဖြစ်ပြီး၊ storage သည် inline ဖြစ်ကာ heap memory မမှဝေပါ။
- Segmented queue များဖြစ်သော `SpscSeg`၊ `MpscSeg`၊ `MpmcSeg` တို့၏ capacity သည် အကန့်အသတ်မရှိဘဲ message များကို block အဖြစ် စီစဉ်ထားသည်။ ဖတ်ပြီးသော block များကို spare pool သို့ ပြန်ထည့်ပြီး stable state တွင် allocator ကို ထပ်လဲလဲ မခေါ်ဆိုတော့ပေ။

  Block အတွင်းရှိ slot တစ်ခုစီတွင် `WRITE`၊ `READ`၊ `DESTROY` state များရှိပြီး နောက်ဆုံး reader က block တစ်ခုလုံးကို ပြန်လည်ရယူသည်။

  Producer များသည် CAS ဖြင့် ticket number ကို လက်ခံယူသည်။ Block အတွင်းရှိ နောက်ဆုံးအသုံးပြုနိုင်သော slot ကို လက်ခံရရှိသည့် producer သည် value ကို ရေးသွင်းမီ successor block ကို တပ်ဆင်ထားသဖြင့် consumer မျare successor block ကို ရှာဖွေစဉ် ပြန်လည်ရယူပြီးသော block မျare ဖြတ်ကျော်မည်မဟုတ်ပေ။

  `MpscSeg` ၏ consumer မျare published slot မျare ကိုသာ ဖတ်သည်။ `MpmcSeg` ၏ consumer မျare သည် ဦးစွာ ticket number ကို လက်ခံယူပြီးနောက် သက်ဆိုင်ရာ producer က value ကို ရေးသွင်းပေးမည်ကို စောင့်ဆိုင်းသည်။

  Unbounded MPMC တွင် producer thread အလိုက် lane ခွဲထားသော `MpmcShardSeg` လည်း ရှိသည်။ Lane တစ်ခုစီသည် ကိုယ်ပိုင် segmented queue တစ်ခုဖြစ်ပြီး ကိုယ်ပိုင် recycling protocol အစုံကို ထိန်းသိမ်းထားသည်။ Producer နှင့် consumer မျare သည် တစ်ခုတည်းသော ticket number row ကို မယှဉ်ပြိုင်တော့ဘဲ consumer မျare သည် `used` bitmap အရ အသုံးပြုထားသော lane မျare ကိုသာ scan လုပ်သည်။

  လမ်းကြောများကို လိုအပ်သည့်အခါတွင်သာ တပ်ဆင်ပြီး လမ်းကြောတစ်ခုစီတွင် spare block အနည်းငယ်ကိုသာ cache ထားသည်။ မသုံးစွဲသော လမ်းကြောများတွင် message block များကို မအပ်နှံပေ။
- Wake flag: `AwakeFlag` သည် `IDLE`၊ `NOTIFIED`၊ `AWAKE` tri-state ကို maintain လုပ်သည်။ `mark_notified` သည် target သည် already awake ဖြစ်လျှင် directly return လုပ်ပြီး၊ အခြားသူ၏ wake-up တစ်ခု in-transit ဖြစ်နေလျှင် first claim ကို wait လုပ်ကာ၊ cancel လျှင် re-claim ပြီး system call ကို initiate လုပ်သည်။ `reset_to_idle` သည် sleep နှင့် race ဖြစ်နေသော wake-up ကို ပြန်ဆန်ပြီး၊ wake-up မပျောက်ဆုံးစေရန် သေချာစေသည်။
- Unified sleep gate: `SleepGate` သည် gate state၊ cache line padding နှင့် `light_barrier` / `heavy_barrier` pair များကို တစ်နေရာတည်းတွင် စုစည်းထားပြီး၊ selector၊ runtime core နှင့် UI loop အတွက် shared ဖြစ်သည်။ State များမှာ `IDLE`၊ `ARMED`၊ `PENDING`၊ `SIGNALED` ဖြစ်သည်။ Claim ပြီးလျှင် `PENDING` တွင် အနားယူပြီး၊ wake-up မဖြစ်အောင် `SIGNALED` သို့မဟုတ် `ARMED` သို့ ပြန်ဆန်သည်။ ထို့ကြောင့် in-transit claim ကို မြင်သူသည် ၎င်းသက်ရောက်ပြီးမှ မည်သူမှ undelivered wake-up ကို notified အဖြစ် မယူမည်။ `AwakeFlag` သည် wake-up လွှဲနည်းအခါ `NOTIFIED` bit ကို withdraw လုပ်ပြီး၊ retry သည် သူ့မတိုင်မီ mark မှတစ်ဆင့် မတားဆို့ခံရပါ။
- One-shot handoff: `oneshot` သည် `fetch_or` တစ်ကြိမ်ဖြင့် value ကို publish လုပ်ပြီး wakeup ပေးသဖြင့် receiver ဘက်တွင် တစ်ကြိမ်ဖတ်ရုံဖြင့် ရယူနိုင်သည်။ Async waker မျare ကို inline တွင် သိမ်းဆည်းထားပြီး ထပ်တလဲလဲ poll လုပ်သည့်အခါ ထပ်မံ clone မလုပ်တော့ပေ။ Async polling၊ non-blocking receive၊ receiver ဘက်မှ cancellation နှင့် drop အခြေပြု close လုပ်ခြင်းတို့ကို ပံ့ပိုးသည်။
- Backoff နှင့် park: `Backoff` နှင့် `BackoffCfg` များသည် spin၊ yield two-level budget အရ advance လုပ်ပြီး၊ default values များသည် architecture နှင့် available CPU count အရ select လုပ်သည်။ `set_cfg` ဖင့် global config ကို override လုပ်နိုင်သည်။ `park` module သည် in-process `wait`၊ `wait_timeout`၊ `wake_one`၊ `wake_all`၊ နှင့် paired asymmetric barrier ၏ `Doorbell` ကို ပေးဆောင်သည်။
- Raw queue interface: `RawQueue` သည် push၊ pop၊ length နှင့် capacity query များကို unified လုပ်ပြီး၊ `RawSelectQueue` သည် `try_select` ဖင့် token ဆည်းယူကာ၊ `read_token` ဖင့် element ကို move လုပ်သည်။ MPMC implementation သည် select phase တွင် slot ကို occupy လုပ်သည်။
- Shared memory header ၏ layout fingerprint သည် local FNV-1a ဖင့် compute လုပ်ပြီး၊ shared ring နှင့် slab များသည် hash library ကို မသုံးပါ။ `ihash` သည် Windows named semaphore wait table cache အတွက်သာ သုံးသည်။
- Cross-process waiting: `OsSharedPark` သည် [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) ရှိ `SharedPark` ကို အကောင်အထည်ဖော်ထားသည်။ macOS တွင် `os_sync_wait_on_address` ကို အသုံးပြုပြီး Linux တွင် `FUTEX_WAIT_BITSET` နှင့် monotonic clock deadline ကို အသုံးပြုသည်။ `ShmParkTable` နှင့် `ShmParkCtx` တို့သည် waiting count table ကို shared mapping အတွင်း ထည့်သွင်းပြီး mapping base address အပေါ်အခြေခံ၍ offset မျare ကို တွက်ချက်သည်။
- Shared memory ring နှင့် slab: `ShmSpscRing`၊ `ShmMpscRing` များသည် internal pointer များကို mapping base address မှ relative byte offset အဖြစ် represent လုပ်ပြီး၊ process မတူညီသော virtual address များတွင် attach လုပ်နိုင်သည်။ `ShmPagedSlab` သည် fixed page၊ bitmap နှင့် generational seqlock ဖင့် snapshot read ကို ပေးဆောင်သည်။

## Feature Gate

- `default`: `std` နှင့် `shm` နှစ်ခုစလုံးကို တစ်ပြိုင်နက် ဖွင့်ထားသည်။
- `std`: `hio_trait/std`၊ `thiserror?/std`၊ `libc` နှင့် (Windows target တွင်သာ) `ihash` တို့ကိုလည်း ပါဝင်ဖွင့်ထားသည်။ In-process address waiting နှင့် doorbell (`park`၊ `Doorbell`၊ `OsSharedPark`)၊ `oneshot` one-shot handoff၊ `ShmError` မှ `std::io::Error` သို့ conversion နှင့် CPU အရေအတွက်အလိုက် backoff configuration ကို probe လုပ်ခြင်းတို့ကို ထည့်သွင်းထားသည်။ Windows ၏ named semaphore waiting table သည် `ihash` ကို အသုံးပြုသည်။
- `shm`: `thiserror` ကို ထည့်သွင်းထားသည်။ `ShmSpscRing`၊ `ShmMpscRing`၊ `ShmPagedSlab`၊ `ShmHandle`၊ `ShmSlabHdr` နှင့် `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX` တို့ကို ထည့်သွင်းထားသည်။
- `spin-stats`: `std` ကိုလည်း ပါဝင်ဖွင့်ထားသည်။ Thread-local backoff နှင့် inflight read counter (`spin_stat::Stats`၊ `take` နှင့် `record_*`) မျare ကို ထည့်သွင်းထားပြီး measurement tool မျare က waiting မျare ကို thread အလိုက် attribute လုပ်နိုင်စေသည်။ Selector counter မျare ကို `hio_chan::spin_stat` တွင် ထားရှိသည်။ Default တွင် ပိတ်ထားပြီး ဖွင့်လိုက်သည့်အခါ backoff step တစ်ခုစီတွင် instruction အနည်းငယ် ထပ်မံအသုံးပြုမည်။

`std` ကို ပိတ်လိုက်သည့်အခါ (`--no-default-features`) package တစ်ခုလုံးကို `#![no_std]` + `alloc` ဖြင့် compile လုပ်သည်။ In-process ring၊ single-slot queue၊ segmented queue၊ `Backoff`၊ `AwakeFlag` နှင့် `ShmParkTable`/`ShmParkCtx` တို့ကို ဆက်လက်အသုံးပြုနိုင်သည်။ Backoff ၏ yield phase သည် `core::hint::spin_loop()` သို့ ပြန်ဆုတ်ပြီး barrier သည် hardware-only `fence` ကို အသုံးပြုသည်။ `park`၊ `Doorbell`၊ `OsSharedPark` နှင့် `std::io::Error` conversion မျare ကို ဖယ်ရှားထားသည်။ `shm` ကိုလည်း ပိတ်လိုက်ပါက shared memory ring၊ shared memory slab၊ `ShmError` နှင့် `thiserror` dependency မျare ကိုလည်း ဖယ်ရှားမည်ဖြစ်ပြီး ထိုအချိန်တွင် dependency tree အတွင်း `std`၊ `libc` နှင့် `windows-sys` တို့ မပါဝင်တော့ပေ။

## File Layout

အပြင်ဘက်မှ path အရ reference ပြုထားသော implementation များတွင်သာ `pub mod` ကို ထိန်းသိမ်းထားသည် (`backoff`၊ `barrier`၊ `park`၊ `spin_stat`)။ ကျန် module များသည် private ဖြစ်ပြီး public item များကို crate root မှ တစ်သမတ်တည်း flat export လုပ်ထားသည်။

- `src/lib.rs`：module declarations၊ feature gate နှင့် public exports။
- `src/raw.rs`：`RawQueue` နှင့် `RawSelectQueue` traits။
- `src/pad.rs`: cache line alignment ကို ပတ်ပတ်ရံထားသော `CachePad`။
- `src/lap.rs`：bounded ring ၏ ticket computation နှင့် slot mapping။
- `src/heap.rs`: glibc အောက်ရှိ heap free batch size ကို လျှော့ချပီး free တစ်ကြိမ်တိုင်းတွင် `malloc_trim` ကို trigger လုပ်မည်မဟုတ်ပေ။
- `src/shm_util.rs`: shared region ၏ alignment၊ layout တွက်ချက်မှုနှင့် boundary validation အတွက် အကူအညီများ။
- `src/spsc_ring.rs`：bounded SPSC ring နှင့် lazy allocation variant။
- `src/mpsc_ring.rs`：bounded MPSC ring။
- `src/mpmc_ring.rs`：bounded MPMC ring။
- `src/turn_ring.rs`: `MpscRing` နှင့် `MpmcRing` တို့တွင် အတူအသုံးပြုသော ticket number ring ဖြစ်ပြီး internal type ဖြစ်သဖြင့် external မှ export မလုပ်ပေ။
- `src/seg_spare.rs`: segmented queue ၏ spare block pool `SparePool` နှင့် block protocol `SpareBlock` ဖြစ်ပြီး internal type ဖြစ်သည်။
- `src/one.rs`: capacity 1 ရှိသော SPSC၊ MPSC၊ MPMC queue မျare။
- `src/seg_spsc.rs`: အကန့်အသတ်မရှိ SPSC segmented queue။
- `src/seg_mpsc.rs`: unbounded MPSC segmented queue ဖြစ်ပြီး ticket number chain တစ်ခုတည်းကို အသုံးပြုကာ producer မျare ကြား global FIFO ဖြစ်သည်။
- `src/seg_shard.rs`: MPSC နှင့် MPMC lane ခွဲထားသော queue မျare တွင် အတူအသုံးပြုသော lane mechanism ဖြစ်သည်။ Thread lane cache၊ lazy installation table၊ initial installation contention၊ spare block recycling၊ bitmap scan နှင့် destruction တို့ကို ပါဝင်သည် (`std` feature)။
- `src/seg_mpsc_shard.rs`: unbounded MPSC ၏ producer thread အလိုက် lane ခွဲထားသော variant ဖြစ်ပြီး lane တစ်ခုစီတွင် ကိုယ်ပိုင် `MpscSeg` တစ်ခုစီ ရှိသည်။ တစ် thread အတွင်း FIFO ဖြစ်ပြီး thread မျare ကြားတွင် unordered ဖြစ်သည် (`std` feature)။
- `src/seg_mpmc.rs` : အကန့်အသတ်မရှိ MPMC အပိုင်းခွဲကျော့ကြိုး၊ တစ်ရှူးနံပါတ်ချိန်တစ်ခုတည်း၊ ထုတ်လုပ်သူများအကြား ကမ္ဘာ့ FIFO။
- `src/seg_mpmc_shard.rs` : အကန့်အသတ်မရှိ MPMC ၏ ထုတ်လုပ်သူ thread အလိုက် lane ခွဲထားသော variant ဖြစ်ပြီး၊ lane တစ်ခုတစ်ခုလျှင် ကိုယ်ပိုင် `MpmcSeg` တစ်ခုစီရှိကာ၊ စားသုံးသူက lane အားလုံးကို scan ပြုသည်။ thread တစ်ခုအတွင်းတွင် FIFO ဖြစ်ပြီး၊ thread များအကြားတွင် အစဉ်မရှိပေ (`std` feature)။
- `src/awake.rs` : အခြေအနေသုံးမျိုးရှိသော wake-up flag။
- `src/sleep_gate.rs`：sleep gate `SleepGate`၊ in-transit claim state `PENDING` ပါဝင်သည်။
- `src/oneshot.rs`：one-shot single value handoff `OneshotTx`၊ `OneshotRx` နှင့် `oneshot` (`std` feature)။
- `src/backoff.rs`：spin နှင့် yield backoff။
- `src/park.rs`：in-process address wait၊ wake နှင့် doorbell (`std` feature)။
- `src/barrier.rs` : wake-up boundary အတွက် memory barrier များ၊ အုပ်စုလေးခုခွဲထားသည်။
  - မညီမျှသော အတွဲများ: `light_barrier`၊ `heavy_barrier`၊ `light_barrier_free`။ Linux တွင် expedited `membarrier` ကို မှတ်ပုံတင်သည့်အခါ hot path တွင် hardware fence သုညဖြစ်ပြီး၊ Windows တွင် `compiler_fence` ကို အသုံးပြုကာ cold path တွင် `FlushProcessWriteBuffers` ကို သုံးသည်။ `light_barrier_free` က ကိုယ်ပိုင်စက်၏ light half section သည် hardware fence မလိုအပ်ကြောင်းကို အစီရင်ခံကာ၊ ခေါ်ဆိုသူက protocol နှစ်မျိုးအကြား တစ်ဖက်ရွေးချယ်နိုင်စေသည်။
  - တူညီသော SC: `sc_fence`၊ `sc_edge`၊ `sc_fence_after_rmw`။
  - RMW နောက်ပိုင်း probe အကူအညီများ: `light_probe_after_rmw_u8`၊ `sc_probe_after_rmw_u8`၊ `light_probe_u8`၊ `sc_probe_u8`။
  - Park fence: `park_fence`။
- `src/park_shared.rs`：cross-process `SharedPark` driver (`std` feature) နှင့် `std` မပါဝင်သော shared wait table။
- `src/shm_ring.rs`：shared memory SPSC နှင့် MPSC ring (`shm` feature)။
- `src/shm_slab.rs` : မျှဝေ memory paging slab (`shm` feature)။
- `src/spin_stat.rs` : thread-local backoff နှင့် inflight ဖတ်ရှုမှု counter များ (`spin-stats` feature)။
- `src/error.rs`：`ShmError` (`shm` feature)။

## အသုံးပြုမှုနှင့် Interface

process အတွင်းရှိ ring၊ single-slot နှင့် အပိုင်းခွဲကျော့ကြိုးအားလုံးက `hio_queue::RawQueue` ကို implement လုပ်ထားသည်။ push နှင့် pop endpoint method များသည် `unsafe` ဖြစ်သည်။ ခေါ်ဆိုသူက ကျော့ကြိုးတစ်ခုစီတွင် ခွင့်ပြုထားသော producer နှင့် consumer အရေအတွက်ကိုသာ ရှိစေရမည်ဟု အာမခံရမည်။ SPSC တွင် producer တစ်ဦး၊ consumer တစ်ဦး၊ MPSC တွင် producer များ၊ consumer တစ်ဦး၊ MPMC တွင် မည်သည့်အရေအတွက်မဆို ခွင့်ပြုသည်။ `len`၊ `cap`၊ `is_empty` နှင့် `is_full` တို့သည် read-only cursor များဖြစ်ပြီး ဘေးကင်းစွာ မျှဝေနိုင်သည်။ `MultiProducer` နှင့် `MultiConsumer` marker တို့က ကျော့ကြိုးတွင် producer များစွာ သို့မဟုတ် consumer များစွာ ခွင့်ပြုကြောင်း ဖော်ပြပြီး၊ high-level channel များက ယင်းအပေါ်အခြေခံ၍ endpoint handle clone များကို ကန့်သတ်သည်။ `LazySpscRing` က `RawQueue` ကိုသာ implement လုပ်ထားသည်။ ကျန် bounded ring၊ single-slot ကျော့ကြိုးနှင့် အပိုင်းခွဲကျော့ကြိုးများက `RawSelectQueue` ကိုလည်း တစ်ပြိုင်နက် implement လုပ်ထားကာ selector က two-phase fetch ပြုလုပ်နိုင်စေသည်။

### Bounded Ring

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: ဤဥပမာတွင် producer နှင့် consumer တစ်ဦးစီသာ ရှိသည်။
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

အပြည့်အစုံ run လုပ်နိုင်သော version ကို `examples/queue_basic.rs` တွင် တွေ့နိုင်သည် (single-slot handoff နှင့် အပိုင်းခွဲကျော့ကြိုးတို့ကိုလည်း ပြသထားသည်)။

`SpscRing::new(cap)`၊ `LazySpscRing::new(cap)`၊ `MpscRing::new(cap)`၊ `MpmcRing::new(cap)` များဖြင့် logical capacity `cap` ဖြစ်သော queue ကို create လုပ်သည်။

`SpscRing` နှင့် `LazySpscRing` တို့က `unsafe push_batch` နှင့် `unsafe pop_batch` ကို ပံ့ပိုးပေးပြီး၊ `MpscRing` က `unsafe pop_batch` ကို ပံ့ပိုးသည် (ခေါ်ဆိုသူသည် တစ်ဦးတည်းသော consumer ဖြစ်ရမည်)။ SPSC ၏ `unsafe pop_batch_mapped` သည် mapping closure panic ဖြစ်ပေါ်သည့်အခါတွင်ပင် consumer cursor ကို ရှေ့ဆက်တင်ပေးပြီး၊ ယူထုတ်ပြီးသော slot များကို ထပ်မံဖတ်ရှုမည်မဟုတ်ပေ။ mapping closure က တစ်ခုတည်းသော ring ကို ပြန်လည်ခေါ်ဆိုခြင်း မပြုရ။ `LazySpscRing` သည် ပထမဆုံး write မပြုမီ slot array ကို မစီးပွားအပ်ပေးဘဲ၊ `is_allocated` က ယင်းအခြေအနေကို အစီရင်ခံသည်။

`MpscRing` နှင့် `MpmcRing` တို့က အတွင်းပိုင်း turn number ring `TurnRing` ကို မျှဝေအသုံးပြုကာ၊ turn number အရ slot ကို ရှာဖွေသည်။ `Release` slot stamp ဖြင့် element များကို publish လုပ်ပြီး မညီမျှသော barrier များ (producer အတွက် light barrier၊ parked side အတွက် heavy barrier) နှင့် တွဲဖက်ကာ selector ၏ empty queue probe နှင့် ကိုက်ညီစေသည်။ `MpscRing` ၏ consumer end က ကိုယ်ပိုင် cache word ကိုသာ write လုပ်ပြီး CAS မပြုလုပ်ပေ။

### Single-Slot Handoff နှင့် Segmented Queue

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: ဤဥပမာတွင် producer နှင့် consumer တစ်ဦးစီသာ ရှိသည်။
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`၊ `OneMpsc::new()`၊ `OneMpmc::new()` များသည် capacity ကို မမေးပါ၊ logical capacity သည် 1 တာ fixed ဖြစ်ပြီး၊ state နှင့် slot သည် struct ထဲတွင် inline ဖြစ်သည်။

`SpscSeg::new()`၊ `MpscSeg::new()` နှင့် `MpmcSeg::new()` တို့သည် အကန့်အသတ်မရှိသော ကျော့ကြိုးများကို ဖန်တီးသည်။ `push` သည် failure ကို မပြန်ပေးသော်လည်း `unsafe` ဖြစ်သဖြင့် ခေါ်ဆိုသူသည် တစ်ဦးတည်းသော producer ဖြစ်ရမည်။ `try_pop` သည်လည်း တစ်ဦးတည်းသော consumer ဖြစ်ရမည်။ `trim_spare` က spare pool အတွင်းရှိ block များကို လွှတ်ပေးပြီး အရေအတွက်ကို ပြန်ပေးသည်။

### Wake၊ Backoff နှင့် Park

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sender ခက်：target သည် already awake ဖြစ်လျှင် true ပြန်ဆန်ပြီး၊ system call မလိုတော့ပါ။ In-transit wake-up မသက်ရောက်ပါက ကိုယ်တိုင် system call ကို initiate လုပ်သည်
let already_awake = flag.mark_notified();
// Target loop：`IDLE` ကို publish လုပ်ပြီး၊ race ဖြစ်နေသော wake-up ရှိမရှိ ပြန်ဆန်သည်
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

အပြည့်အစုံ run လုပ်နိုင်သော version ကို `examples/wake_backoff.rs` တွင် တွေ့နိုင်သည်။

`AwakeFlag` ၏ `new` သည် `AWAKE` state ကို ပြန်ဆန်သည်။ `set_awake` သည် pending notification ကို clear လုပ်ပြီး၊ `reset_to_idle` သည် sleep ဝင်မည့်အခါ `IDLE` ကို publish လုပ်သည်။ `mark_notified` သည် wake-up ကို record လုပ်ပြီး၊ ၎င်းအတွက် system call လိုအပ်မည်ကို report လုပ်သည်။ Target သည် awake ဖြစ်လျှင် true ပြန်ဆန်သည်။ `NOTIFIED` bit သာရှိလျှင် အခြား sender ၏ call မတိုင်မီ in-transit ဖြစ်နေပြီး၊ first bounded spin yield ဖင့် ၎င်းသက်ရောက်စောင့်သည်။ Target သည် `AWAKE` သို့ ခလတ်လျှင် delivered အဖြစ် ကြည့်ပြီး၊ claim ကို cancel လုပ်လျှင် re-claim ပြီး false ပြန်ဆန်ကာ၊ caller ကို system call ကို initiate ဖြစ်စေသည်။

`BackoffCfg::new(spin_limit, yield_limit)` ဖင့် budget ကို specify လုပ်သည်။ `Backoff::new` သည် current global config ကို သုံးပြီး၊ `with_cfg` သည် explicit config ကို သုံးကာ၊ `with_profile` သည် `HardwareProfile` မှ derive လုပ်ထားသော spin နှင့် yield depth ကို receive လုပ်ကာ၊ `for_selector_wait` သည် selector blocking wait အတွက် သုံးသည်။ `spin`၊ `snooze`၊ `yield_now` များသည် sequence ကို advance လုပ်ပြီး၊ `is_done` သည် budget ပြီးနီးကြောင်း report လုပ်ကာ၊ `reset` သည် ပြန်စသည်။ `set_cfg` သည် process-level config ကို override လုပ်ပြီး၊ `active_cfg` သည် effective config ကို ပြန်ဆန်သည်။

`hio_queue::park` module ၏ `wait`၊ `wait_timeout`၊ `wake_one`၊ `wake_all` များသည် `AtomicU32` ကို operate လုပ်သည်။ `Doorbell` သည် `arm`၊ `ring`၊ `disarm`၊ `is_armed`၊ `wait_if_armed` နှင့် `park_until` ကို ပေးဆောင်သည်။

### မူလ Queue interface များ

`RawQueue` သည် `Item` နှင့် `IS_BOUNDED` ကို define လုပ်ပြီး၊ အောက်ပါ methods များကို ပေးဆောင်သည်：

- `unsafe try_push_ptr`：pointer မှ element တစ်ခုကို move လုပ်ပြီး၊ success လျှင် ownership သည် queue သို့ transfer လုပ်သည်။
- `unsafe try_push`၊ `unsafe try_push_one`: တန်ဖိုးအရ push လုပ်ပြီး failure ဖြစ်ပါက မူလတန်ဖိုးကို ပြန်ပေးသည်။ ခေါ်ဆိုသူသည် ယင်း queue အတွက် ခွင့်ပြုထားသော producer ဖြစ်ရမည်။ `try_push_one` သည် တစ်ကြိမ်သာ probe လုပ်သည်။ ring ပြည့်နေပါက ချက်ချင်း failure ဖြစ်ပြီး၊ blocking sender ၏ full ring grace spin ကို မလည်ပတ်ပေ။ async send နှင့် `try_send` တို့က retry budget ကို ကိုယ်တိုင်ထိန်းချုပ်ရန် အသုံးပြုသည်။
- `unsafe try_pop`၊ `unsafe try_pop_final`: element ကို pop လုပ်သည်။ ခေါ်ဆိုသူသည် ယင်း queue အတွက် ခွင့်ပြုထားသော consumer ဖြစ်ရမည်။ နောက်တစ်ခုကို wait နှင့် select path တွင် ပြန်လည်စစ်ဆေးရန် အသုံးပြုသည်။
- `len`၊ `cap`၊ `is_empty`၊ `is_full`：length နှင့် capacity ကို query လုပ်သည်။ Unbounded queue တွင် `cap` သည် `None` ကို ပြန်ဆန်သည်။

`RawSelectQueue` သည် `Token` နှင့် `CLAIM_ON_SELECT` ကို ထပ်ထည့်ပြီး၊ အောက်ပါ များကို ပေးဆောင်သည်：

- `unsafe try_select`: နောက်ထပ်ဖတ်ရှုနိုင်သော element ကို ရွေးချယ်ရန်ကြိုးစားပြီး token ကို ပြန်ပေးသည်။ `CLAIM_ON_SELECT` သည် true ဖြစ်ပါက slot ကိုလည်း တစ်ပြိုင်နက် claim လုပ်သည်။
- `unsafe read_token`：token အရ element ကို move out လုပ်သည်။
- `unsafe drop_token`: မဖတ်ရှုရသေးသော slot-claim token ကို ပယ်ဖျက်သည်။ `CLAIM_ON_SELECT` သည် true ဖြစ်ပါက ခေါ်ဆိုရန်လိုအပ်သည်။

`MpmcRing`၊ `OneMpmc`၊ `MpmcSeg` နှင့် `MpmcShardSeg` တို့၏ `CLAIM_ON_SELECT` သည် true ဖြစ်ပြီး၊ ကျန် implementation များမှာ false ဖြစ်သည်။

`CachePad<T>` သည် တန်ဖိုးကို cache line အတိုင်းအတာဖြင့် align လုပ်ပြီး၊ `CachePad::new` ဖြင့် construct လုပ်ကာ ပွင့်လင်းထားသော field များက အတွင်းတန်ဖိုးကို တိုက်ရိုက်သယ်ဆောင်သည်။

### Process များအကြား wait လုပ်ခြင်း

`OsSharedPark` က `hio_trait::SharedPark` ၏ `wait_u32`၊ `wake_one` နှင့် `wake_all` တို့ကို implement လုပ်သည်။ macOS တွင် `dlsym` ဖြင့် `os_sync_wait_on_address` ကို resolve လုပ်ပြီး၊ Linux တွင် `FUTEX_WAIT_BITSET` နှင့် monotonic clock deadline ကို အသုံးပြုကာ Miri တွင် in-process table ကို အသုံးပြုသည်။ အခြားစနစ်များတွင် `Unsupported` ကို ပြန်ပေးသည်။ in-process table သည် address hash အရ bucket များအဖြစ် ခွဲထားပြီး၊ `wake_one` က bucket တစ်ခုလုံးကို wake လုပ်သည်။ bucket အတွင်းရှိ ကျန် waiting party များက ကိုယ်ပိုင်တန်ဖိုးများကို ပြန်လည်စစ်ဆေးပြီး ထပ်မံ park လုပ်ကြသဖြင့် ဝါဒပြဦးနေသော address များက wake-up ကို မဆုံးရှုံးပေ။

`ShmParkTable<BUCKET>` သည် shared region ၏ header တွင်ရှိသော wait count table ဖြစ်ပြီး `magic`၊ `region_hash` နှင့် `wait_cnt_li` ပါဝင်သည်၊ `init_in_place(region_hash)` ဖြင့် initialize လုပ်သည်။bucket တစ်ခုစီ၏ word တွင် rotating epoch ကို high 16 bits တွင်၊ လက်ရှိ epoch ၏ wait count ကို low 16 bits တွင်ထားသည်။Windows cross-process waiting သည် `epoch & 15` ဖြင့် named semaphore 16 ခုကို rotate လုပ်ပြီး၊ bucket တစ်ခုတည်းအတွင်း address မတူညီသောများသည် wakeup ကို မချေယူနိုင်ပါ။

`ShmParkCtx::new(table, base_addr)` သည် wait table နှင့် လက်ရှိ process ၏ mapping base address တို့ကို bind လုပ်ပြီး၊ `rel_offset` သည် atomic address ကို mapping အတွင်း offset အဖြစ် convert လုပ်သည်။Windows တွင် ဤ context သည် cross-process waiting အတွက် ဖွင့်ထားသော named semaphore handle များကို ထိန်းရင်း၊ context destruct ဖြစ်သည့်အခါ `CloseHandle` ကို တစ်ပြိုင်နက်ချီခေါ်ပြီး၊ process-level permanent cache မရှိတော့ပါ။

### Shared Memory Ring နှင့် Paged Structure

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

အပြည့်အစုံ run လုပ်နိုင်သော version ကို `examples/shm_ring.rs` တွင်ကြည့်နိုင်သည်။

`ShmSpscRing` နှင့် `ShmMpscRing` တို့၏ shared region base address များသည် အနည်းဆုံး 128 byte ဖြင့် align လုပ်ထားရမည်၊ `ShmRingHdr`၊ `ShmProducerLine`၊ `ShmConsumerLine` တို့ကို offset 0၊ 128၊ 256 တွင် အသီးသီးထားရှိသည်။ring နှစ်ခု၏ element type မှ `Copy` ကိုလိုအပ်သည်၊ `ShmPagedSlab` မှ `ShmPlain` ကိုလိုအပ်သည်၊ ဆိုလိုသည်မှာ padding မရှိ၊ pointer မပါဝင်၊ bit pattern မည်သည့်ပုံစံဖြစ်စေ valid ဖြစ်သော `Copy` type ဖြစ်ပြီး scalar နှင့် array များကို implement လုပ်ပြီးဖြစ်သည်။`usize` နှင့် `isize` တို့ကို နှစ်ဖက် word width တူညီသည်ဟု ယူဆ၍ အသုံးပြုပြီး၊ architecture မတူကြား shared လုပ်ရန် fixed-width type များသို့ ပြောင်းအသုံးပြုရမည်။

`#[repr(C)]` ဖြင့် သတ်မှတ်ထားသော custom struct များသည် field များတွင် padding မရှိပါက ကိုယ်တိုင် implement လုပ်နိုင်သည် -

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: field များကို padding မရှိဘဲ အနီးကပ်စီတင်ထားပြီး၊ integer များ၏ bit pattern အားလုံး valid ဖြစ်သည်။
unsafe impl ShmPlain for Row {}
```

Construction နှင့် Attachment：

- `required_byte_len(cap)` သည် accurate byte count ကို ပြန်ဆန်သည်။
- `init_in_slice` သည် writable slice အတွင်းတွင် initialize လုပ်သည်။
- `unsafe init_raw` သည် raw mapping pointer ပေါ်တွင် initialize လုပ်သည်။
- `unsafe attach_raw` နှင့် `unsafe attach_shm` များသည် initialized mapping ပေါ်တွင် attach လုပ်သည်။ `attach_shm` သည် `hio_trait::ShmRegion` ကို receive လုပ်သည်။

`ShmSpscRing` သည် `try_push`၊ `push_batch`၊ `try_pop`၊ `pop_batch`၊ `len`၊ `is_empty`၊ `is_full`၊ `cap` ကို ပေးဆောင်သည်။ `ShmMpscRing` သည် `try_push`၊ `try_pop`၊ `len`၊ `is_empty`၊ `cap` ကို ပေးဆောင်သည်။

SPSC ring သည် producer နှင့် consumer state ကို isolate လုပ်ပြီး၊ worker process PID တစ်ခုချင်းအတွက် ring တစ်ခုသုံးရန် ကိုက်ညီသည်။ MPSC ring သည် producer များသည် mutual trust ဖြစ်ကြသည်ဟု assume လုပ်သည်။ Producer သည် `tail` ကို claim ပြီး `slot.turn` ကို publish မိမတိုင်မီ crash ဖြစ်ပါက၊ consumer သည် unfinished slot တွင် တားနေမည်။

`ShmPagedSlab<T: ShmPlain>` သည် fixed pre-mapped region အတွင်း slot များကို allocate လုပ်ပြီး၊ `required_byte_len(page_cnt, slot_per_page)`၊ `init_in_slice`၊ `unsafe init_raw`၊ `unsafe attach_raw`၊ `capacity`၊ `alloc`၊ `update`၊ `free`၊ `try_read_snapshot` နှင့် `for_each_live` တို့ကို ပံ့ပိုးပေးသည်။

`update` ၏ closure တွင် panic ဖြစ်ပါက slot သည် update မလုပ်မီက `TAG_LIVE` state သို့ ပြန်လည်သွားရှိပြီး၊ payload ကို မပြောင်းလဲထားသဖြင့် ယခင် handle သည် ဆက်လက် valid ဖြစ်နေသည်။allocate လုပ်ပြီးသော slot များတွင် နောက်ကျစွာလာသော `free` ကြောင့် မှားယွင်းစွာ clear ခံလိုက်ရသည့် bitmap bit များကို ပြန်လည်ပြင်ဆင်ပေးသည်။

writer ဘက်မှ `alloc` သို့မဟုတ် `update` လုပ်ဆောင်နေစဉ် crash ဖြစ်ပါက ယင်း slot သည် writing state တွင် ထာဝရကျန်နေမည်၊ `free`၊ `update` နှင့် `try_read_snapshot` တို့သည် ယင်း slot အပေါ် မည်သို့မျှ အောင်မြင်မည်မဟုတ်သကဲ့သို့၊ ယင်း slot ကိုလည်း ပြန်လည် allocate မည်မဟုတ်ပါ။ring ဘက်ရှိ crash boundary များကို `src/shm_ring.rs` ၏ module documentation တွင် ရေးသားထားပြီး slab ဘက်ရှိ crash boundary သည် ဤအချက်ဖြစ်သည်။

slot state များကို `TAG_FREE`၊ `TAG_WRITING`၊ `TAG_LIVE` နှင့် `TAG_RETIRED` ဖြင့် သတ်မှတ်ထားပြီး၊ generation သည် `SHM_GEN_MAX` ရောက်သည့်အခါ ထာဝရ retire ဖြစ်သွားသည်။`ShmHandle` သည် page number၊ slot number နှင့် generation တို့ကို pack လုပ်ထားပြီး၊ `new`၊ `page_idx`၊ `slot_idx`၊ `r#gen`၊ `to_u64` နှင့် `from_u64` တို့ကို ပံ့ပိုးပေးသည်။

`ShmError` တွင် `BadMagic`၊ `VersionMismatch`၊ `KindMismatch`၊ `LayoutMismatch`၊ `Unaligned`၊ `BufferTooSmall`၊ `InvalidCap` နှင့် `SlabFull` ပါဝင်သည်။`ShmSlabHdr` သည် export လုပ်ထားသော slab header struct ဖြစ်ပြီး၊ slot struct များကို မှ export မလုပ်ထားပါ။

## စွမ်းဆောင်ရည်စမ်းသပ်မှု အသေးစိတ်

${ ./bench/detail.md }
