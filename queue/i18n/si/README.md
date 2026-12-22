# hio_queue

hio runtime හි lock-free පෝලුම් සහ cross-process shared memory සංරචකය. එය bounded ring, capacity 1 handoff, unbounded segmented queue, සහ shared memory mapping මත ring සහ paged slab සපයයි. Wake-up පාර්ශ්වය tri-state flag, topology-aware backoff, in-process address wait, සහ cross-process futex සහ wait-on-address driver සපයයි.

Queue එක atomic operations පමණක් භාවිතා කරයි; parking සහ wake-up platform system call මගින් සිදු වන අතර, address wait primitive නොමැති sys මත in-process condition variable bucket table වෙත fallback වේ. In-process ring, single-slot සහ segmented queue සියල්ල `RawQueue` interface එකට ඒකාගත වන අතර, selector සහ wait logic නිශ්චිත queue වර්ගය වෙනස් කිරීම අවශ්‍ය නොවේ.

## කාර්යසාධන ඇගයීම

${ ./bench.md }

## ප්‍රධාන ලක්ෂණ

- කැෂ් පේළි හුදෙකලා කිරීම: `CachePad` ඉලක්ක ගෘහ නිර්මාණයේ කැෂ් පේළියට ගැළපෙන පරිදි පෙළගැස්වේ (x86_64, aarch64, arm64ec, powerpc64 සඳහා බයිට් 128), නිෂ්පාදකයාගේ සහ පාරිභෝගිකයාගේ කර්සර වෙනම පේළිවල තැබීමෙන් අසත්‍ය බෙදාගැනීම වළක්වයි.
- සීමා සහිත වළලු: `SpscRing`, `MpscRing`, `MpmcRing` හි ස්ලොට අරාව තාර්කික ධාරිතාවට අනුව සකස් වේ. ටිකට් අංක සෑම චක්‍රයකම භාවිත නොකෙරෙන අග ස්ථාන මඟහරින අතර, නිෂ්පාදකයා වේග මාර්ගයේදී පාරිභෝගික කර්සරය කියවන්නේ නැත. `SpscRing` සහ `LazySpscRing` කණ්ඩායම් ලෙස ඇතුළු කිරීම සහ ඉවත් කිරීමට සහාය දෙන අතර `MpscRing` කණ්ඩායම් ලෙස ඉවත් කිරීමට සහාය දෙයි; `LazySpscRing` පළමු ලිවීමට පෙර ස්ලොට මතකය වෙන් නොකරයි.
- තනි-ස්ලොට හස්තාන්තරය: `OneSpsc` තනි ස්ලොටයක් සහ පරමාණුක තත්ත්ව වචනයක් භාවිතා කරන අතර `OneMpsc`, `OneMpmc` ද්විත්ව ස්ලොට සහ ටිකට් අංක භාවිතා කරයි; තාර්කික ධාරිතාව 1 ලෙස ස්ථාවර වේ, ගබඩාව inline වන අතර heap මතකය වෙන් නොකරයි.
- Segmented queue: `SpscSeg`, `MpscSeg`, `MpmcSeg` හි capacity ඉහළ සීමාවක් නොමැත; messages block අනුච්ඡාදනය කරන අතර, කියවූ blocks spare pool එකට ඇතුළු වන අතර, stable state මත allocator නැවත නැවත ආයෝජනය කිරීම සිදු නොවේ.

  Block එක තුළ සෑම slot එකකටම `WRITE`, `READ`, `DESTROY` states ඇති අතර, අවසාන reader block එක සම්පූර්ණයෙන් reclaim කරයි.

  Producer CAS මගින් ticket number එක claim කරයි; block එකේ අවසාන available slot claim කරන producer එක value ලියීමට පෙර successor block install කරයි, එබැවින් successor block සොයා ගැනීමේදී consumer එක reclaimed block එකක් හරහා යාමක් සිදු නොවේ.

  `MpscSeg` හි consumer published slots පමණක් කියවයි; `MpmcSeg` හි consumer පළමුව ticket number claim කරන අතර, නිශ්චිත producer value ලියන තෙක් wait කරයි.

  Unbounded MPMC හි producer thread අනුච්ඡාදනය වූ `MpmcShardSeg` වෙනම ඇත: සෑම lane එකක්ම independent segmented queue එකක් වන අතර, සෑම lane එකක්ම full reclaim protocol තබා ගනී; producer සහ consumer යිසම ticket number line එකක් contest නොකරන අතර, consumer `used` bitmap භාවිතයෙන් used lanes පමණක් scan කරයි.

  Lanes on-demand install වන අතර, සෑම lane එකක්ම small number of spare blocks cache කරයි; unused lanes message blocks allocate නොකරයි.
- අවදි කිරීමේ ධජය: `AwakeFlag` `IDLE`, `NOTIFIED`, `AWAKE` යන තත්ත්ව තුන පවත්වාගෙන යයි; ඉලක්කය දැනටමත් අවදි වී ඇත්නම් `mark_notified` කෙලින්ම ආපසු එයි. වෙනත් අයෙකුගේ අවදි කිරීමක් තවම ගමනේ පවතින බව පෙනේ නම්, හිමිකම් ගැනීම අවසන් වන තුරු මුලින් බලා සිටී; එය ඉවත් වූවහොත් නැවත හිමිකරගෙන පද්ධති ඇමතුමක් කරයි. `reset_to_idle` නිදාගැනීමට තරඟ කරන අවදි කිරීම ආපසු දීමෙන් අවදි කිරීම් අහිමි වීම වළක්වයි.
- ඒකාබද්ධ නිද්‍රා ද්වාරය: `SleepGate` ද්වාර තත්ත්වය, කැෂ් පේළි පැඩිං සහ `light_barrier` / `heavy_barrier` යුග්මය එක් තැනකට එකතු කර තේරීම්කාරක, ධාවන කාල හරසය සහ UI ලූප අතර බෙදාගැනීමට සලස්වයි. තත්ත්ව `IDLE`, `ARMED`, `PENDING`, `SIGNALED` වේ: හිමිකම් ගැනීමෙන් පසු මුලින් `PENDING` හි රැඳී සිටින අතර, අවදි කිරීම සාර්ථක වූ විට පමණක් `SIGNALED` ලෙස සකසයි. අසාර්ථක නම් `ARMED` වෙත ආපසු යයි. එබැවින් ගමනේ පවතින හිමිකම් ගැනීමක් දකින පාර්ශ්වය එය අවසන් වන තුරු බලා සිටින අතර, ලඟා නොවූ අවදි කිරීමක් දැනටමත් දැනුම් දී ඇති එකක් ලෙස සලකන්නේ නැත. අවදි කිරීම අසාර්ථක වූ විට `AwakeFlag` `NOTIFIED` බිට් ඉවත් කරන බැවින්, නැවත උත්සාහ කිරීමට තම පෙර සලකුණ බාධාවක් නොවේ.
- One-shot handoff: `oneshot` single `fetch_or` මගින් value සහ wake-up publish කරයි; receiver single read එකෙන් pick කර ගත හැක. Async waker inline store, repeated polling නැවත clone නොවන අතර, async polling, non-blocking receive, receiver cancel සහ drop-based close සපුර්දායෝජනය කළයි.
- පසුබැසීම සහ නැවතීම: `Backoff` සහ `BackoffCfg` spin සහ yield යන මට්ටම් දෙකේ වියදම් සීමා අනුව ඉදිරියට යන අතර, පෙරනිමි අගයන් ගෘහ නිර්මාණය සහ ලබාගතහැකි CPU ගණන අනුව තෝරාගනී. `set_cfg` මගින් ගෝලීය වින්‍යාසය ඉක්මවා යා හැකිය. `park` මොඩියුලය ක්‍රියාවලිය තුළ `wait`, `wait_timeout`, `wake_one`, `wake_all` සහ යුගලන අසමමිතික බාධක සඳහා `Doorbell` සපයයි.
- අමු පෝලිම් අතුරුමුහුණත: `RawQueue` ඇතුළු කිරීම, ඉවත් කිරීම, දිග සහ ධාරිතාව විමසීම් ඒකාබද්ධ කරයි; `RawSelectQueue` `try_select` මගින් token ලබාගෙන `read_token` මගින් අංග ගෙනයයි. MPMC ක්‍රියාත්මක කිරීම් select අදියරේදී ස්ලොටය හිමිකරගනී.
- බෙදාගත් මතක ශීර්ෂයේ පිරිසැලසුම් ඇඟිලි සලකුණ දේශීය FNV-1a මගින් ගණනය කෙරේ; බෙදාගත් වළලු සහ slab හැෂ් පුස්තකාල භාවිතා නොකරයි; `ihash` භාවිතා වන්නේ Windows නම් කළ සිග්නල් බලා සිටීමේ වගු කැෂ් සඳහා පමණි.
- Cross-process wait: `OsSharedPark` [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) හි `SharedPark` implement කරයි; macOS `os_sync_wait_on_address` භාවිතා කරන අතර, Linux `FUTEX_WAIT_BITSET` සහ monotonic clock deadline භාවිතා කරයි. `ShmParkTable` සහ `ShmParkCtx` wait count table shared mapping එකට place කරන අතර, mapping base address භාවිතයෙන් offset convert කරයි.
- බෙදාගත් මතක වළලු සහ slab: `ShmSpscRing`, `ShmMpscRing` අභ්‍යන්තර පොයින්ටර සිතියම් පාදක ලිපිනයට සාපේක්ෂ බයිට් ඕෆ්සට් ලෙස නිරූපණය කරන බැවින් විවිධ ක්‍රියාවලිවල විවිධ අතථ්‍ය ලිපිනවලට සම්බන්ධ කළ හැකිය; `ShmPagedSlab` ස්ථාවර පිටු, බිට්සිති සහ පරම්පරා seqlock භාවිතා කර ස්නැප්ෂොට් කියවීම් සපයයි.

## විශේෂාංග පාලනය

- `default`: `std` සහ `shm` දෙකම enable කරයි.
- `std`: `hio_trait/std`, `thiserror?/std`, `libc` සහ (Windows target පමණ) `ihash` enable කරයි. In-process address wait සහ doorbell (`park`, `Doorbell`, `OsSharedPark`), `oneshot` one-shot handoff, `ShmError` → `std::io::Error` conversion, සහ CPU count base backoff config detection එකතු කරයි; Windows named semaphore wait table `ihash` භාවිතා කරයි.
- `shm`: `thiserror` introduce කරයි. `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` සහ `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX` එකතු කරයි.
- `spin-stats`: `std` enable කරයි. Thread-local backoff සහ inflight read counters (`spin_stat::Stats`, `take` සහ `record_*`) එකතු කරයි; measurement tools wait thread වෙත attribute කිරීමට භාවිතා කරයි; selector counters `hio_chan::spin_stat` වෙත position වේ. Default disable, enable කළත් backoff step එකකට extra few instructions.

`std` disable (`--no-default-features`) විට full package `#![no_std]` + `alloc` compile වේ: in-process ring, single-slot queue, segmented queue, `Backoff`, `AwakeFlag` සහ `ShmParkTable`/`ShmParkCtx` තවම use කළ හැක, backoff yield phase `core::hint::spin_loop()` වෙත degenerate වන අතර, barrier pure hardware `fence` වෙත; `park`, `Doorbell`, `OsSharedPark` සහ `std::io::Error` conversion remove වේ. `shm` ද disable කළත් shared memory ring, shared memory slab, `ShmError` සහ `thiserror` dependency remove වන අතර, dependency tree එකේ `std`, `libc` සහ `windows-sys` නොමැත.

## ගොනු පිරිසැලසුම

External path reference වලින් implement කරන items පමණක් `pub mod` maintain කරයි (`backoff`, `barrier`, `park`, `spin_stat`); අනෙක් modules private, public items crate root flat export වේ.

- `src/lib.rs`: මොඩියුල ප්‍රකාශ, විශේෂාංග පාලනය සහ ප්‍රසිද්ධ නිර්යාත.
- `src/raw.rs`: `RawQueue` සහ `RawSelectQueue` trait.
- `src/pad.rs`: කැෂ් පේළි පෙළගැස්මේ එතුම `CachePad`.
- `src/lap.rs`: සීමා සහිත වළලු සඳහා ටිකට් අංක ගණිතය සහ ස්ලොට සිතියම්ගත කිරීම.
- `src/heap.rs`: glibc හි heap reclaim batch reduce, සෑම release එකකදීම `malloc_trim` trigger වීම වළක්වයි.
- `src/shm_util.rs`: shared area alignment, layout calculation සහ boundary validation helper.
- `src/spsc_ring.rs`: සීමා සහිත SPSC වළල්ල සහ කම්මැලි වෙන්කිරීමේ ප්‍රභේදය.
- `src/mpsc_ring.rs`: සීමා සහිත MPSC වළල්ල.
- `src/mpmc_ring.rs`: සීමා සහිත MPMC වළල්ල.
- `src/turn_ring.rs`: `MpscRing` සහ `MpmcRing` share කරන ticket number ring, internal type, external export නොවේ.
- `src/seg_spare.rs`: segmented queue හි spare block pool `SparePool` සහ block protocol `SpareBlock`, internal type.
- `src/one.rs`: ධාරිතාව 1 වන SPSC, MPSC, MPMC පෝලිම්.
- `src/seg_spsc.rs`: සීමා රහිත SPSC කොටස් පෝලිම.
- `src/seg_mpsc.rs`: සීමා රහිත MPSC කොටස් පෝලිම, තනි ටිකට් දාමයක් සහ නිෂ්පාදකයන් අතර ගෝලීය FIFO.
- `src/seg_shard.rs`: MPSC සහ MPMC shard queue share කරන lane mechanism: thread lane cache, lazy install table, first install competition, spare block reclaim, bitmap scan සහ destroy (`std` feature).
- `src/seg_mpsc_shard.rs`: unbounded MPSC හි producer thread අනුච්ඡාදනය වූ variant, සෑම lane එකකම independent `MpscSeg`, same thread within FIFO, cross-thread unordered (`std` feature).
- `src/seg_mpmc.rs`: සීමා රහිත MPMC කොටස් පෝලිම, තනි ටිකට් දාමයක් සහ නිෂ්පාදකයන් අතර ගෝලීය FIFO.
- `src/seg_mpmc_shard.rs`: unbounded MPMC හි producer thread අනුච්ඡාදනය වූ variant, සෑම lane එකකම independent `MpmcSeg`, consumer all lanes scan; same thread within FIFO, cross-thread unordered (`std` feature).
- `src/awake.rs`: ත්‍රි-තත්ත්ව අවදි කිරීමේ ධජය.
- `src/sleep_gate.rs`: නිද්‍රා ද්වාරය `SleepGate`, ගමනේ පවතින හිමිකම් තත්ත්වය `PENDING` ඇතුළුව.
- `src/oneshot.rs`: එක්-වරක් තනි-අගය හස්තාන්තරය `OneshotTx`, `OneshotRx` සහ `oneshot` (`std` විශේෂාංගය).
- `src/backoff.rs`: Spin සහ yield පසුබැසීම.
- `src/park.rs`: ක්‍රියාවලිය තුළ ලිපින බලා සිටීම, අවදි කිරීම සහ දොර සීනු (`std` විශේෂාංගය).
- `src/barrier.rs`: මතපිටවීමේ මායිමේ මතක බාධකය, කණ්ඩායම් හතරකට බෙදා ඇත.
  - අසමමිතික යුගල: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Linux විසින් expedited `membarrier` ලියාපදිංචි කරන විට උණුසුම් මාර්ගයේ ශූන්‍ය දෘඩාංග බාධක; Windows විසින් `compiler_fence` සහ සීතල මාර්ගයේ `FlushProcessWriteBuffers`; `light_barrier_free` මඟින් දේශීය ලාභ අර්ධ-බාධකය දෘඩාංග බාධක රහිතද යන්න වාර්තා කරන අතර, කැඳවුම්කරුට ප්‍රොටෝකෝල දෙකෙන් එකක් තෝරාගැනීමට ඉඩ සලසයි.
  - සමමිතික SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - RMW පසු සෝදිසි බැලීමේ සහාය: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - නැවතුම් බාධකය: `park_fence`.
- `src/park_shared.rs`: ක්‍රියාවලි අතර `SharedPark` ධාවකය (`std` විශේෂාංගය) සහ `std` නොමැතිව භාවිතා කළ හැකි බෙදාගත් බලා සිටීමේ වගුව.
- `src/shm_ring.rs`: බෙදාගත් මතක SPSC සහ MPSC වළලු (`shm` විශේෂාංගය).
- `src/shm_slab.rs`: බෙදාගත් මතක පිටුගත slab (`shm` විශේෂාංගය).
- `src/spin_stat.rs`: තන්ත්‍ර-දේශීය ඉවත්වීම සහ inflight කියවීම් ගණන්කරුණ (`spin-stats` විශේෂාංගය).
- `src/error.rs`: `ShmError` (`shm` විශේෂාංගය).

## භාවිතය සහ අතුරුමුහුණත්

ප්‍රක්‍රියා-අභ්‍යන්තර වළලු, එක්-ස්ලොට් සහ කොටස්ගත පෝලිම් සියල්ල `hio_queue::RawQueue` ක්‍රියාත්මක කරයි. ඇතුළු කිරීම සහ ඉවත් කිරීමේ අන්ත ක්‍රම දෙකම `unsafe` වේ: කැඳවුම්කරු සෑම පෝලිමකටම අවසර දී ඇති නිෂ්පාදක සහ පාරිභෝගික සංඛ්‍යාව පමණක් පවතින බව සහතික කළ යුතුය—SPSC එක් නිෂ්පාදකයෙකු සහ එක් පාරිභෝගිකයෙකු, MPSC බහු නිෂ්පාදකයන් සහ එක් පාරිභෝගිකයෙකු, MPMC ඕනෑම සංඛ්‍යාවක්. `len`, `cap`, `is_empty` සහ `is_full` කියවීමට පමණක් හැකි කර්සර වන අතර ඒවා ආරක්ෂිතව බෙදාගත හැක. `MultiProducer` සහ `MultiConsumer` සලකුණු පෝලිම් බහු නිෂ්පාදකයන් හෝ පාරිභෝගිකයන්ට අවසර දෙයි; ඉහළ මට්ටමේ නාලිකා මේ අනුව අන්ත හැන්ඩ්ල් පිටපත් කිරීම සීමා කරයි. `LazySpscRing` විසින් `RawQueue` පමණක් ක්‍රියාත්මක කරයි; අනෙකුත් සීමිත වළලු, එක්-ස්ලොට් පෝලිම් සහ කොටස්ගත පෝලිම් `RawSelectQueue` ද ක්‍රියාත්මක කරන අතර, එය තෝරාගැනීම්කරුට දෙ-අදියරේ දත්ත ලබාගැනීමට උපකාරී වේ.

### සීමා සහිත වළලු

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: මෙම උදාහරණයේ එකම නිෂ්පාදකයා සහ පාරිභෝගිකයා වේ.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

සම්පූර්ණයෙන් ක්‍රියා කරන සංස්කරණය `examples/queue_basic.rs` හි ඇත (එක්-ස්ලොට් බාරදීම සහ කොටස්ගත පෝලිම් ද පෙන්වයි).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` තාර්කික ධාරිතාව `cap` වන පෝලිම් සාදයි.

`SpscRing` සහ `LazySpscRing` විසින් `unsafe push_batch` සහ `unsafe pop_batch` සපයන අතර, `MpscRing` විසින් `unsafe pop_batch` සපයයි (කැඳවුම්කරු එකම පාරිභෝගිකයා විය යුතුය). SPSC හි `unsafe pop_batch_mapped` මැපින් ක්‍රියාපේඨය panic වුවත් පාරිභෝගික කර්සරය ඉදිරියට ගෙන යයි; ඉවත් කර ඇති ස්ලොට් නැවත කියවනු නොලැබේ. මැපින් ක්‍රියාපේඨය එකම වළල්ලට නැවත කැඳවිය නොහැක. `LazySpscRing` පළමු ලිවීමට පෙර ස්ලොට් වගුව වෙන් නොකරයි; `is_allocated` එම තත්ත්වය වාර්තා කරයි.

`MpscRing` සහ `MpmcRing` අභ්‍යන්තර ටිකට්-නංගි වළල්ල `TurnRing` බෙදාගනී; ටිකට්-නංගිය අනුව ස්ලොට් ස්ථානගත කර, `Release` ස්ලොට් මුද්‍රිතය මඟින් මූලද්‍රව්‍ය නිකුත් කර අසමමිතික බාධක යොදයි (නිෂ්පාදකයාට ලාභ බාධකයක්, නැවතුම් පැත්තට බර බාධකයක්), එය තෝරාගැනීම්කරුගේ හිස් පෝලිම් සෝදිසි බැලීම සමඟ යුගල කරයි. `MpscRing` හි පාරිභෝගික පැත්ත තමන්ගේ කැෂ් වචනය පමණක් ලියන අතර CAS භාවිත නොකරයි.

### තනි-ස්ලොට හස්තාන්තර සහ කොටස් පෝලිම්

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: මෙම උදාහරණයේ එකම නිෂ්පාදකයා සහ පාරිභෝගිකයා වේ.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` ධාරිතාවක් ලබා නොගන්නා අතර තාර්කික ධාරිතාව 1 ලෙස ස්ථාවර වේ. තත්ත්වය සහ ස්ලොට ව්‍යුහය තුළ inline වේ.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` විසින් සීමාවක් නැති පෝලිම් නිර්මාණය කරයි. `push` අසමත් වීමක් නොප්‍රතිදානය කරයි, එහෙත් `unsafe` වන අතර කැඳවුම්කරු එකම නිෂ්පාදකයා විය යුතුය; `try_pop` ද එකම පාරිභෝගිකයෙකු අවශ්‍ය කරයි. `trim_spare` විසින් වෙනකුරු පුළුල් පොතේ කොටස් නිදහස් කර ඒවායේ සංඛ්‍යාව ආපසු ලබා දෙයි.

### අවදි කිරීම, පසුබැසීම සහ නැවතීම

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// යවන්නා: ඉලක්කය දැනටමත් අවදි වී ඇත්නම් true ආපසු දෙයි, පද්ධති ඇමතුමක් අවශ්‍ය නැත; ගමනේ පවතින අවදි කිරීම අවසන් වී නැත්නම් තමන්ම පද්ධති ඇමතුමක් කරයි
let already_awake = flag.mark_notified();
// ඉලක්ක ලූපය: IDLE ප්‍රකාශයට පත් කර, ඊට තරඟ කරන අවදි කිරීමක් තිබේද යන්න ආපසු දෙයි
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

සම්පූර්ණයෙන් ක්‍රියා කරන සංස්කරණය `examples/wake_backoff.rs` හි ඇත.

`AwakeFlag` හි `new` `AWAKE` තත්ත්වය ආපසු දෙයි; `set_awake` පොරොත්තු දැනුම්දීම් හිස් කරන අතර `reset_to_idle` නිදාගැනීමට පෙර `IDLE` ප්‍රකාශයට පත් කරයි. `mark_notified` අවදි කිරීම සටහන් කර මෙම අවස්ථාවේ පද්ධති ඇමතුමක් අවශ්‍ය දැයි වාර්තා කරයි: ඉලක්කය අවදි වී සිටී නම් සැබෑ ආපසු දෙයි; `NOTIFIED` බිට් පමණක් තිබේ නම් වෙනත් යවන්නෙකුගේ ඇමතුම තවම ගමනේ පවතින බව පෙනේ. එය අවසන් වන තුරු මුලින් සීමිත spin yielding කර බලා සිටී. ඉලක්කය `AWAKE` වුවහොත් එය ලඟා වූ බව සලකයි. හිමිකම් ගැනීම ඉවත් වූවහොත් නැවත හිමිකරගෙන බොරු ආපසු දෙන අතර ඇමතුම්කරු පද්ධති ඇමතුම කරයි.

`BackoffCfg::new(spin_limit, yield_limit)` වියදම් සීමා නියම කරයි; `Backoff::new` වත්මන් ගෝලීය වින්‍යාසය භාවිතා කරන අතර `with_cfg` පැහැදිලි වින්‍යාසයක් භාවිතා කරයි. `with_profile` `HardwareProfile` වෙතින් ලැබෙන spin සහ yield ගැඹුරු ලබාගන්නා අතර `for_selector_wait` තේරීම්කාරක අවහිර බලා සිටීම සඳහා භාවිතා වේ. `spin`, `snooze`, `yield_now` අනුක්‍රමය ඉදිරියට ගෙනයන අතර `is_done` වියදම් සීමා හිස් වූ බව වාර්තා කරයි. `reset` නැවත ආරම්භ කරයි. `set_cfg` ක්‍රියාවලි මට්ටමේ වින්‍යාසය ඉක්මවා යන අතර `active_cfg` ක්‍රියාත්මක වින්‍යාසය ආපසු දෙයි.

`hio_queue::park` මොඩියුලයේ `wait`, `wait_timeout`, `wake_one`, `wake_all` `AtomicU32` මත ක්‍රියා කරයි. `Doorbell` `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` සහ `park_until` සපයයි.

### අමු පෝලිම් අතුරුමුහුණත

`RawQueue` `Item` සහ `IS_BOUNDED` නිර්වචනය කර පහත ක්‍රම සපයයි:

- `unsafe try_push_ptr`: පොයින්ටරයෙන් අංගයක් ගෙනයන අතර සාර්ථක වූ විට හිමිකාරිත්වය පෝලිමට මාරු වේ.
- `unsafe try_push`, `unsafe try_push_one`: අගය අනුව ඇතුළු කරයි; අසමත් වූ විට මුල් අගය ආපසු ලබා දෙයි. කැඳවුම්කරු එම පෝලිමට අවසර දී ඇති නිෂ්පාදකයෙකු විය යුතුය. `try_push_one` එක් වරක් පමණක් පරීක්ෂා කරයි: වළල්ල පිරී ඇත්නම් වහාම අසමත් වන අතර, බාධාකාරී යවන පැත්තේ පිරුණු වළල්ල සඳහා වූ දීර්ඝ spinning ක්‍රියා නොකරයි; එය ස්වයංක්‍රීය යවීම සහ `try_send` විසින් ප්‍රයත්න සීමාව තමන්ම පාලනය කිරීමට ඉඩ සලසයි.
- `unsafe try_pop`, `unsafe try_pop_final`: මූලද්‍රව්‍යයක් ඉවත් කරයි; කැඳවුම්කරු එම පෝලිමට අවසර දී ඇති පාරිභෝගිකයෙකු විය යුතුය. පසුගිය ක්‍රමය බලා සිටීමේ සහ තෝරාගැනීමේ මාර්ගයේ ප්‍රතිපරීක්ෂාව සඳහා භාවිත වේ.
- `len`, `cap`, `is_empty`, `is_full`: දිග සහ ධාරිතාව විමසයි; සීමා රහිත පෝලිම්වල `cap` `None` ආපසු දෙයි.

`RawSelectQueue` `Token` සහ `CLAIM_ON_SELECT` එක් කර පහත දෑ සපයයි:

- `unsafe try_select`: ඊළඟ කියවිය හැකි මූලද්‍රව්‍යය තෝරාගෙන token එකක් ආපසු ලබා දීමට උත්සාහ කරයි; `CLAIM_ON_SELECT` true නම් ස්ලොට් එක ද එකවර අයිති කරගනී.
- `unsafe read_token`: token අනුව අංගය ඉවතට ගෙනයයි.
- `unsafe drop_token`: කියවා නොමැති, ස්ලොටය හිමිකරගත් token ඉවතලයි; `CLAIM_ON_SELECT` true නම් මෙය ඇමතිය යුතුය.

`MpmcRing`, `OneMpmc`, `MpmcSeg` සහ `MpmcShardSeg` සඳහා `CLAIM_ON_SELECT` true වන අතර, අනෙකුත් ක්‍රියාන්විත සඳහා false වේ.

`CachePad<T>` අගය කැෂ් පේළියකට සමපාත කරයි; `CachePad::new` මඟින් නිර්මාණය කරන අතර, ප්‍රසිද්ධ ක්ෂේත්‍ර සෘජුවම අභ්‍යන්තර අගය රඳවයි.

### ක්‍රියාවලි අතර බලා සිටීම

`OsSharedPark` විසින් `hio_trait::SharedPark` හි `wait_u32`, `wake_one` සහ `wake_all` ක්‍රියාත්මක කරයි. macOS විසින් `dlsym` මඟින් `os_sync_wait_on_address` විශ්ලේෂණය කරයි; Linux විසින් `FUTEX_WAIT_BITSET` සහ ඒකාකාර කාලයේ කාලසීමාව භාවිත කරයි; Miri විසින් ප්‍රක්‍රියා-අභ්‍යන්තර වගුවක් භාවිත කරයි. අනෙකුත් පද්ධති `Unsupported` ආපසු ලබා දෙයි. ප්‍රක්‍රියා-අභ්‍යන්තර වගුව ලිපිනය අනුව හැෂ් කර බට්ටේ බෙදයි; `wake_one` මුළු බට්ටාවම අවදි කරයි, බට්ටාව තුළ ඇති අනෙකුත් බලා සිටින පාර්ශ්ව තමන්ගේ අගය නැවත පරීක්ෂා කර නැවත නැවතී සිටිති. ගැටුම් වන ලිපිනවල අවදි කිරීම් නැති නොවේ.

`ShmParkTable<BUCKET>` යනු බෙදාගත් ප්‍රදේශයේ ඉදිරිපෙළේ පිහිටි බලා සිටීම් ගණන් වගුවක් වන අතර, එහි `magic`, `region_hash` සහ `wait_cnt_li` ඇත; `init_in_place(region_hash)` මඟින් ආරම්භකරණය සම්පූර්ණ කරයි. සෑම බට්ටාවක වචනයේ ඉහළ 16 බිටු වටය epoch සඳහා සහ පහළ 16 බිටු වර්තමාන epoch හි බලා සිටීම් ගණන සඳහා භාවිත වේ. Windows හි ප්‍රක්‍රියා-අතර බලා සිටීම `epoch & 15` අනුව නම් කරන ලද සංඥා 16ක් අතර වටයෙන් හුවමාරු වේ; එකම බට්ටාව තුළ වෙනස් ලිපින එකිනෙකාගේ අවදි කිරීම් සොරකම් නොකරයි.

`ShmParkCtx::new(table, base_addr)` බලා සිටීම් වගුව සහ වර්තමාන ප්‍රක්‍රියාවේ මැපින් මූල ලිපිනය බැඳයි; `rel_offset` පරමාණුක ලිපිනය මැපින් තුළ ඇති ඉවත්වීමක් බවට පරිවර්තනය කරයි. Windows යටතේ මෙම සන්දර්භය ප්‍රක්‍රියා-අතර බලා සිටීම සඳහා විවෘත කරන ලද නම් කරන ලද සංඥා හැන්ඩ්ල් රඳවයි; සන්දර්භය විනාශ වන විට `CloseHandle` එකම විට සිදු කරන අතර, තවදුරටත් ප්‍රක්‍රියා-මට්ටමේ ස්ථිර කැෂ් නොපවතී.

### බෙදාගත් මතක වළලු සහ පිටුගත ව්‍යුහ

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

සම්පූර්ණයෙන් ක්‍රියා කරන සංස්කරණය `examples/shm_ring.rs` හි ඇත.

`ShmSpscRing` සහ `ShmMpscRing` වල බෙදාගත් ප්‍රදේශයේ මූලාශ්‍රය අවම වශයෙන් බයිට් 128කට සමමුහුර්ත විය යුතු අතර, `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` පිළිවෙළින් ඉස්ථාන 0, 128, 256 දී පිහිටයි. දෙවළවල මූලද්‍රව්‍ය වර්ගයට `Copy` අවශ්‍ය වේ; `ShmPagedSlab` සඳහා `ShmPlain` අවශ්‍ය වන අතර, එනම් padding නොමැති, පොයින්ටර් නොමැති සහ ඕනෑම බිටු රටාවක් වලංගු වන `Copy` වර්ගයකි. ස්කේලර් සහ ඇරේ දැනටමත් ක්‍රියාත්මක කර ඇත. `usize` සහ `isize` දෙපාර්ශ්වයටම එකම වචන පළයක් යොදාගෙන භාවිත කරන අතර, විවිධ වාස්තුකලා අතර බෙදාගැනීමේදී නියත-පළ වර්ග වෙත මාරු විය යුතුය.

`#[repr(C)]` යොදාගත් අභිරුචි ව්‍යුහයක්, ක්ෂේත්‍ර අතර padding නොමැති විට තමන්ම ක්‍රියාත්මක කළ හැක:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: ක්ෂේත්‍ර padding නොමැතිව සමීපව පෙළගස්වා ඇති අතර, පූර්ණ සංඛ්‍යා සඳහා සියලු බිටු රටාවන් වලංගු වේ.
unsafe impl ShmPlain for Row {}
```

සාදන ලදී සහ සම්බන්ධ කිරීම:

- `required_byte_len(cap)` නිවැරදි බයිට් ගණන ආපසු දෙයි.
- `init_in_slice` ලිවිය හැකි slice එකක් තුළ ආරම්භ කරයි.
- `unsafe init_raw` අමු සිතියම් පොයින්ටරයක් මත ආරම්භ කරයි.
- `unsafe attach_raw` සහ `unsafe attach_shm` දැනටමත් ආරම්භ කළ සිතියමක් සමඟ සම්බන්ධ වේ; `attach_shm` `hio_trait::ShmRegion` ලබාගනී.

`ShmSpscRing` `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap` සපයයි. `ShmMpscRing` `try_push`, `try_pop`, `len`, `is_empty`, `cap` සපයයි.

SPSC වළල්ල නිෂ්පාදක සහ පාරිභෝගික තත්ත්ව හුදෙකලා කරන අතර සෑම සේවක ක්‍රියාවලි PID එකකටම එක් වළල්ලක් භාවිතා කිරීමට සුදුසුය. MPSC වළල්ල නිෂ්පාදකයන් එකිනෙකා විශ්වාස කරන බව උපකල්පනය කරයි: නිෂ්පාදකයෙකු `tail` හිමිකරගත් පසු `slot.turn` ප්‍රකාශයට පත් කිරීමට පෙර බිඳ වැටුවහොත්, පාරිභෝගිකයා එම අසම්පූර්ණ ස්ලොටයේදී නැවතෙයි.

`ShmPagedSlab<T: ShmPlain>` පෙර සිතියම්ගත නියත ප්‍රදේශයක ස්ලොට් වෙන් කරයි. එය `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` සහ `for_each_live` සපයයි.

`update` හි ක්ලෝචරයක් panic වුවහොත්, ස්ලොටය යාවත්කාලීන කිරීමට පෙර තිබූ `TAG_LIVE` තත්ත්වයට ප්‍රතිස්ථාපනය වේ. ප්‍රයෝජන දත්ත නැවත ලිවෙන්නේ නැති අතර, පැරණි හැන්ඩ්ල් එක තවදුරටත් වලංගු වේ. දැනටමත් වෙන් කර ඇති ස්ලොටය `free` ක්‍රියාවලියෙන් ප්‍රමාදයෙන් වැරදියෙන් පිරිසිදු කරන ලද බිටුමැප් බිටු ද නිවැරදි කරයි.

ලේඛක පාර්ශ්වය `alloc` හෝ `update` ක්‍රියාවලිය අතරතුර කඩා වැටුණහොත්, එම ස්ලොටය ස්ථිරවම ලේඛන තත්ත්වයේ රැඳී සිටී: `free`, `update` සහ `try_read_snapshot` ක්‍රියා සියල්ල එයට අසාර්ථක වන අතර, එම ස්ලොටය නැවත වෙන් කරනු නැත. වළ පැත්තේ කඩා වැටීමේ සීමා `src/shm_ring.rs` හි මොඩියුල් ලේඛනයේ දක්වා ඇත; ස්ලැබ් පැත්තේ සීමාව මෙයයි.

ස්ලොට තත්ත්ව `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED` මඟින් සලකුණු කෙරේ. පරම්පරා අගය `SHM_GEN_MAX` වෙත ළඟා වූ පසු ස්ලොටය ස්ථිරව විශ්‍රාම ගනී. `ShmHandle` පිටු අංකය, ස්ලොට අංකය සහ පරම්පරාව එක්කර පැකේජ කරයි; එය `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` සහ `from_u64` සපයයි.

`ShmError` හි `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` සහ `SlabFull` ඇතුළත් වේ. `ShmSlabHdr` යනු පිටතට අපනයනය කරන ලද ස්ලැබ් හිඩැස් ව්‍යුහයයි; ස්ලොට ව්‍යුහය පිටතට අපනයනය නොකෙරේ.

## කාර්යසාධන ඇගයීමේ විස්තර

${ ./bench/detail.md }
