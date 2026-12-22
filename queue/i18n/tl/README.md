# hio_queue

Ang mga lock-free queue at cross-process shared memory component ng hio sa runtime. Nagbibigay ito ng bounded ring, capacity-1 handoff, unbounded segmented queue, pati na rin ng ring at paged slab sa shared memory mapping. Sa panig ng paggising, nag-aalok ito ng three-state flag, topology-aware backoff, in-process address waiting, at cross-process futex at wait-on-address driver.

Ang queue mismo ay gumagamit lamang ng mga atomic operation; ang paghinto at paggising ay dumadaan sa mga system call ng platform, at sa mga sistemang walang address-waiting primitive, bumabalik ito sa isang in-process condition-variable bucket table. Ang mga in-process ring, single-slot, at segmented queue ay pare-parehong pumapasok sa `RawQueue` interface, kaya hindi na kailangang pag-ibahin ng selector at waiting logic ang partikular na uri ng queue.

## Pagsusukat ng Performance

${ ./bench.md }

## Pangunahing Katangian

- Paghihiwalay ng cache line: Ang `CachePad` ay nakaka-align ayon sa cache line ng target architecture (x86_64, aarch64, arm64ec, powerpc64 ay 128 bytes); ang producer at consumer cursor ay nasa magkaibang line upang maiwasan ang false sharing.
- Bounded ring: Ang slot array ng `SpscRing`, `MpscRing`, `MpmcRing` ay nakala-ayon sa logical capacity; ang ticket number ay lumalampa sa walang-gamit na tail position sa bawat lapig, at hindi binabasa ng producer ang consumer cursor sa fast path. Ang `SpscRing` at `LazySpscRing` ay nagtataguyod ng batch push at pop; ang `MpscRing` ay nagtataguyod ng batch pop. Ang `LazySpscRing` ay hindi nag-a-allocate ng slot memory bago ang unang pag-write.
- Single-slot handoff: Ang `OneSpsc` ay gumagamit ng isang slot at atomic state word; ang `OneMpsc` at `OneMpmc` ay gumagamit ng dalawang slot at ticket number. Ang logical capacity ay nakatatak sa 1, ang storage ay inline, at walang heap memory allocation.
- Segmented queue: Walang limitasyon ang kapasidad ng `SpscSeg`, `MpscSeg`, at `MpmcSeg`. Ang mga mensahe ay nakaayos ayon sa mga block; ang mga nabasa nang buo ay pumapasok sa spare pool, at sa stable state ay hindi paulit-ulit na tinatawag ang allocator.

  Bawat slot sa loob ng block ay may estado na `WRITE`, `READ`, at `DESTROY`, at ang huling reader ang nagre-recycle ng buong block.

  Gumagamit ang mga producer ng CAS para kunin ang ticket number; ang producer na nakakuha ng huling bakanteng slot sa block ay nag-i-install ng susunod na block bago isulat ang value, kaya hindi lalampasan ng consumer ang mga block na na-recycle na kapag hinahanap nito ang susunod na block.

  Ang mga consumer ng `MpscSeg` ay nagbabasa lamang ng mga na-publish na slot; ang mga consumer ng `MpmcSeg` ay kumukuha muna ng ticket number, pagkatapos ay naghihintay na isulat ng kaukulang producer ang value.

  Mayroon ding `MpmcShardSeg` para sa unbounded MPMC na hinahati ayon sa producer thread: bawat lane ay isang independiyenteng segmented queue na may sariling buong recycling protocol. Hindi na nag-aagawan ang mga producer at consumer sa iisang ticket-number line; ini-scan ng mga consumer ang mga ginamit na lane lamang batay sa `used` bitmap.

  Ini-install ang mga lane ayon sa pangangailangan, at bawat isa ay nagca-cache lamang ng iilang spare block; hindi nag-a-allocate ng message block ang mga hindi ginagamit na lane.
- Wakeup flag: Pinapag-alagaan ng `AwakeFlag` ang `IDLE`, `NOTIFIED`, `AWAKE` na tri-state. Kapag nakapagpahiwasim na ang target, direktang bumabalik ang `mark_notified`; kapag nakita na may in-transit na wake-up ng ibang, inaalayan muna ang claim upang malinaw; kung na-rollback, mag-claim-ulit at magsisimula ng system call. Ang `reset_to_idle` ay nagbabalik ng wake-up na nagsasabayan sa pagtulog, upang maiwasan ang pagkawala ng wake-up.
- Unified sleep gate: Pinagsasama ng `SleepGate` ang gate state, cache line padding, at `light_barrier` / `heavy_barrier` pairing sa isang lugar, upang magkaroon ng shared access ang selector, runtime core, at UI loop. Ang mga state ay `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: pagkatapos mag-claim, nakatitira muna sa `PENDING`; kapag tagumpay ang wake-up, nilalagay sa `SIGNALED`; kapag nabigo, bumabalik sa `ARMED`. Kaya't ang nakakakita ng in-transit claim ay ahintayan ang pagka-settle nito, hindi naigagawa na ang hindi pa-delivered na wake-up ay na-notified na. Ang `AwakeFlag` ay bumubuksan ng `NOTIFIED` bit kapag nabigo ang wake-up, upang hindi ma-block ng sarili nilang nakaraang mark ang retry.
- One-time handoff: Ginagamit ng `oneshot` ang isang `fetch_or` para i-publish ang value at magpukaw; isang beses lang itong babasahin ng receiver para makuha ito. Ang mga asynchronous waker ay naka-inline, at hindi na-uulitang i-clone sa paulit-ulit na polling. Sinusuportahan nito ang asynchronous polling, nonblocking receive, cancellation sa panig ng receiver, at pagsasara batay sa drop.
- Backoff at parking: Ang `Backoff` at `BackoffCfg` ay nagpupursige sa spin at yield na dalawang-tahang budget; ang default ay base sa architecture at available CPU count; ang `set_cfg` ay maaaring i-override ang global configuration. Ang `park` module ay naglalaman ng in-process `wait`, `wait_timeout`, `wake_one`, `wake_all`, at `Doorbell` na may paired asymmetric barrier.
- Raw queue interface: Ang `RawQueue` ay nagpapayaman ng push, pop, length, at capacity query; ang `RawSelectQueue` ay gumagamit ng `try_select` upang kumuha ng token at `read_token` upang ilipat ang element; ang MPMC implementation ay nag-c-claim ng slot sa select phase.
- Ang layout fingerprint ng shared memory header ay kinokompute ng local FNV-1a; ang shared ring at slab ay hindi gumagamit ng hash library. Ang `ihash` ay ginagamit lamang sa Windows named semaphore wait table cache.
- Cross-process waiting: Ipinapatupad ng `OsSharedPark` ang `SharedPark` mula sa [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs). Gumagamit ang macOS ng `os_sync_wait_on_address`, habang ang Linux naman ay gumagamit ng `FUTEX_WAIT_BITSET` at monotonic clock deadline. Inilalagay ng `ShmParkTable` at `ShmParkCtx` ang waiting-count table sa shared mapping, at kinakalkula ang offset batay sa base address ng mapping.
- Shared memory ring at slab: Ang `ShmSpscRing` at `ShmMpscRing` ay kumakatawan sa internal pointers bilang byte offset base sa mapping base address; maaari itong mag-attach sa iba't ibang virtual address ng iba't ibang process. Ang `ShmPagedSlab` ay nagbibigay ng snapshot read gamit ang fixed pages, bitmap, at generational seqlock.

## Feature Gating

- `default`: Sabay na ina-activate ang `std` at `shm`.
- `std`: Kasabay na ina-activate ang `hio_trait/std`, `thiserror?/std`, `libc`, at (para sa Windows target lamang) `ihash`. Idinagdag ang in-process address waiting at doorbell (`park`, `Doorbell`, `OsSharedPark`), one-time handoff ng `oneshot`, conversion mula `ShmError` patungo sa `std::io::Error`, at backoff configuration na nakabase sa bilang ng CPU; gumagamit ang Windows ng `ihash` para sa named semaphore waiting table.
- `shm`: Ipinakilala ang `thiserror`. Idinagdag ang `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr`, at `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Kasabay na ina-activate ang `std`. Idinagdag ang thread-local backoff at inflight-read counter (`spin_stat::Stats`, `take`, at `record_*`), para magamit ng mga measurement tool sa pag-ugnay ng paghihintay sa partikular na thread; nasa `hio_chan::spin_stat` ang mga counter ng selector. Naka-off ito bilang default; kapag na-activate, nagdaragdag ito ng ilang instruction sa bawat hakbang ng backoff.

Kapag naka-off ang `std` (gamit ang `--no-default-features`), ang buong package ay kino-compile gamit ang `#![no_std]` + `alloc`: Magagamit pa rin ang in-process ring, single-slot queue, segmented queue, `Backoff`, `AwakeFlag`, at `ShmParkTable`/`ShmParkCtx`. Ang yield phase ng backoff ay babalik sa `core::hint::spin_loop()`, at ang barrier ay gagamit ng purong hardware `fence`; aalisin ang `park`, `Doorbell`, `OsSharedPark`, at conversion sa `std::io::Error`. Kapag naka-off din ang `shm`, aalisin din ang shared-memory ring, shared-memory slab, `ShmError`, at dependency sa `thiserror`; sa puntong ito, hindi na kasama sa dependency tree ang `std`, `libc`, at `windows-sys`.

## Pagkakabuo ng Mga File

Tanging ang mga implementasyong tinutukoy mula sa labas gamit ang path ang nagpapanatili ng `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); pribado ang ibang mga module, at ang mga pampublikong item ay pare-parehong inilalabas nang direkta mula sa root ng crate.

- `src/lib.rs`: module declaration, feature gating at public exports.
- `src/raw.rs`: `RawQueue` at `RawSelectQueue` trait.
- `src/pad.rs`: cache line alignment wrapper `CachePad`.
- `src/lap.rs`: ticket number computation at slot mapping ng bounded ring.
- `src/heap.rs`: Binabawasan ang heap-recycling batch sa ilalim ng glibc para maiwasan ang pag-trigger ng `malloc_trim` sa bawat release.
- `src/shm_util.rs`: Mga utility para sa alignment, layout calculation, at boundary validation ng shared region.
- `src/spsc_ring.rs`: bounded SPSC ring at lazy allocation variant.
- `src/mpsc_ring.rs`: bounded MPSC ring.
- `src/mpmc_ring.rs`: bounded MPMC ring.
- `src/turn_ring.rs`: Ang ticket-number ring na pinagsasaluhan ng `MpscRing` at `MpmcRing`; internal type ito at hindi inilalabas sa labas.
- `src/seg_spare.rs`: Ang spare-block pool na `SparePool` at block protocol na `SpareBlock` para sa segmented queue; internal type ito.
- `src/one.rs`: SPSC, MPSC, MPMC queue na may capacity 1.
- `src/seg_spsc.rs`: unbounded SPSC segmented queue.
- `src/seg_mpsc.rs`: unbounded MPSC segmented queue, single ticket chain, cross-producer global FIFO.
- `src/seg_shard.rs`: Ang lane mechanism na pinagsasaluhan ng MPSC at MPMC shard queues: thread-local lane cache, lazy-installation table, first-installation contention, spare-block recycling, bitmap scanning, at destruction (sa ilalim ng `std` feature).
- `src/seg_mpsc_shard.rs`: Isang variant ng unbounded MPSC na hinahati ayon sa producer thread; bawat lane ay isang independiyenteng `MpscSeg`. FIFO ito sa loob ng iisang thread, pero unordered sa pagitan ng mga thread (sa ilalim ng `std` feature).
- `src/seg_mpmc.rs`: unbounded MPMC segmented queue, single ticket chain, cross-producer global FIFO.
- `src/seg_mpmc_shard.rs`: Isang variant ng unbounded MPMC na hinahati ayon sa producer thread; bawat lane ay isang independiyenteng `MpmcSeg`. Ini-scan ng mga consumer ang lahat ng lane; FIFO ito sa loob ng iisang thread, pero unordered sa pagitan ng mga thread (sa ilalim ng `std` feature).
- `src/awake.rs`: tri-state wakeup flag.
- `src/sleep_gate.rs`: sleep gate `SleepGate` na may in-transit claim state na `PENDING`.
- `src/oneshot.rs`: one-shot single-value handoff na `OneshotTx`, `OneshotRx` at `oneshot` (`std` feature).
- `src/backoff.rs`: spin at yield backoff.
- `src/park.rs`: in-process address wait, wakeup at doorbell (`std` feature).
- `src/barrier.rs`: Mga memory barrier sa gilid ng paggising, na hinati sa apat na grupo.
  - Hindi-simetrikong pagpapares: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Kapag narehistro ang Linux ng expedited `membarrier`, zero hardware barrier sa hot path; sa Windows naman, `compiler_fence` kasama ang `FlushProcessWriteBuffers` sa cold path. Iniuulat ng `light_barrier_free` kung ang lokal na light side ay walang hardware barrier, para mapili ng tumatawag kung aling protocol ang gagamitin.
  - Simetrikong SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Pantulong sa pag-detect pagkatapos ng RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Parking barrier: `park_fence`.
- `src/park_shared.rs`: cross-process `SharedPark` driver (`std` feature) at shared wait table na available kahit walang `std`.
- `src/shm_ring.rs`: shared memory SPSC at MPSC ring (`shm` feature).
- `src/shm_slab.rs`: shared memory paged slab (`shm` feature).
- `src/spin_stat.rs`: thread-local na backoff at inflight read counter (feature na `spin-stats`).
- `src/error.rs`: `ShmError` (`shm` feature).

## Paggamit at Interface

Ang mga ring, single-slot, at segmented queue sa loob ng proseso ay lahat nagpapatupad ng `hio_queue::RawQueue`. `unsafe` ang mga method sa push at pop endpoint: kailangang tiyakin ng tumatawag na bawat queue ay may pinahihintulutang bilang lamang ng producer at consumer—isang producer at isang consumer para sa SPSC, maraming producer at isang consumer para sa MPSC, at kahit anuman para sa MPMC. Ang `len`, `cap`, `is_empty`, at `is_full` ay read-only cursor na ligtas ibahagi. Minamarkahan ng `MultiProducer` at `MultiConsumer` ang queue bilang may maraming producer o consumer, at ginagamit ito ng high-level na channel para limitahan ang pag-clone ng mga endpoint handle. Ang `LazySpscRing` ay nagpapatupad lamang ng `RawQueue`; ang iba pang bounded ring, single-slot queue, at segmented queue ay nagpapatupad din ng `RawSelectQueue` para sa two-stage na pagkuha ng data ng selector.

### Bounded Ring

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Ito lamang ang producer at consumer sa halimbawang ito.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Ang kumpleto at tumatakbong bersyon ay nasa `examples/queue_basic.rs` (ipinapakita rin nito ang single-slot handoff at segmented queue).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` ay lumilikha ng queue na may logical capacity na `cap`.

Nagbibigay ang `SpscRing` at `LazySpscRing` ng `unsafe push_batch` at `unsafe pop_batch`; ang `MpscRing` naman ay nagbibigay ng `unsafe pop_batch` (kailangang iisa lang ang consumer ang tumatawag). Sa SPSC, patuloy pa ring inuusad ng `unsafe pop_batch_mapped` ang consumer cursor kahit mag-panic ang mapping closure, at hindi muling babasahin ang mga slot na nakuha na; hindi dapat tawagin ng mapping closure muli ang parehong ring. Hindi naglalaan ng slot array ang `LazySpscRing` hanggang sa unang pagsulat, at iniuulat ng `is_allocated` ang estado nito.

Pinagsasaluhan ng `MpscRing` at `MpmcRing` ang internal na ticket ring na `TurnRing` para matukoy ang slot batay sa ticket. Ginagamit nito ang `Release` slot stamp para i-publish ang mga elemento, kasama ang hindi-simetrikong barrier (light barrier sa producer, heavy barrier sa parking side), na ipinapares sa pag-detect ng selector sa mga walang laman na queue. Isinusulat lang ng consumer side ng `MpscRing` ang sarili nitong cache word at hindi gumagamit ng CAS.

### Single-Slot Handoff at Segmented Queue

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Ito lamang ang producer at consumer sa halimbawang ito.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` ay hindi tanggap ng capacity; ang logical capacity ay nakatatak sa 1, at ang state at slot ay inline sa struct.

Nililikha ng `SpscSeg::new()`, `MpscSeg::new()`, at `MpmcSeg::new()` ang mga unbounded queue. Hindi nagbabalik ng failure ang `push`, ngunit `unsafe` ito at kailangang iisa lang ang producer ang tumatawag; ganoon din ang `try_pop`—kailangan iisa lang ang consumer. Pinapakawalan ng `trim_spare` ang mga block sa spare pool at ibinabalik ang bilang nito.

### Wakeup, Backoff at Parking

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sender: kapag nakapagpahiwasim na ang target, bumabalik ng true, walang kailangang system call; kapag may in-transit na wake-up na hindi pa settle, magmumula ang sariling system call
let already_awake = flag.mark_notified();
// Target loop: i-publish ang IDLE, at ibalik kung may nagsasabayan sa iyang wake-up
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Ang kumpleto at tumatakbong bersyon ay nasa `examples/wake_backoff.rs`.

Ang `new` ng `AwakeFlag` ay nagbabalik ng `AWAKE` state; ang `set_awake` ay naglilinis ng pending notification; ang `reset_to_idle` ay nagpapatupad ng `IDLE` bago sa pagtulog. Ang `mark_notified` ay nare-record ang wake-up at nag-uulat kung kailangan ng system call sa pagkakataong ito: kapag active ang target, bumabalik ng true; kapag `NOTIFIED` bit lamang, ibig sabihin nasa in-transit ang system call ng ibang sender, muna sa bounded spin yield upang hintayin ang pagka-settle; kung naging `AWAKE` ang target, itinuturing na delivered na; kung na-rollback ang claim, mag-claim-ulit at bumalik ng false, at ang caller ang magmumula ng system call.

`BackoffCfg::new(spin_limit, yield_limit)` ay nagtatakda ng budget; `Backoff::new` ay gumagamit ng kasalukuyang global configuration; `with_cfg` ay gumagamit ng explicit configuration; `with_profile` ay tumatanggap ng spin at yield depth na nade-drive mula sa `HardwareProfile`; `for_selector_wait` ay para sa selector blocking wait. Ang `spin`, `snooze`, `yield_now` ay nagpupursige sa sequence; `is_done` ay nag-uulat ng pinahulog na budget; `reset` ay magsisimula-ulit. Ang `set_cfg` ay nagsisilbing process-level configuration; `active_cfg` ay nagbabalik ng effective configuration.

Ang `wait`, `wait_timeout`, `wake_one`, `wake_all` ng `hio_queue::park` module ay nagsasa-operasyon sa `AtomicU32`. Ang `Doorbell` ay may `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` at `park_until`.

### Raw Queue Interface

Ang `RawQueue` ay nagdedeklarar ng `Item` at `IS_BOUNDED`, at naglalaman ng mga sumusunod na method:

- `unsafe try_push_ptr`: nag-iilipat ng isang element mula sa pointer; kapag tagumpay, ang ownership ay nasa queue na.
- `unsafe try_push` at `unsafe try_push_one`: nagpupush ng value; kung mabigo, ibinabalik ang orihinal na value. Kailangang producer na pinahihintulutan ng queue ang tumatawag. Isang beses lang magde-detect ang `try_push_one`: agad itong mabibigo kapag puno ang ring at hindi patakbuhin ang full-ring grace spin ng blocking sender, para kontrolin ng async send at `try_send` ang sarili nilang retry budget.
- `unsafe try_pop` at `unsafe try_pop_final`: nagpupop ng elemento; kailangang consumer na pinahihintulutan ng queue ang tumatawag. Ang huli ay para sa muling pagsusuri ng waiting at select path.
- `len`, `cap`, `is_empty`, `is_full`: query ng length at capacity; ang `cap` ng unbounded queue ay nagbabalik ng `None`.

Ang `RawSelectQueue` ay nagdaragdag ng `Token` at `CLAIM_ON_SELECT`, at naglalaman:

- `unsafe try_select`: sinusubukang piliin ang susunod na mababasang elemento at ibinabalik ang token; kapag true ang `CLAIM_ON_SELECT`, ina-claim din nito ang slot.
- `unsafe read_token`: ilabas ang element base sa token.
- `unsafe drop_token`: ibagot ang hindi pa nabasang claimed token; kailangan i-tawag kapag `CLAIM_ON_SELECT` ay true.

True ang `CLAIM_ON_SELECT` para sa `MpmcRing`, `OneMpmc`, `MpmcSeg`, at `MpmcShardSeg`; false naman ito sa ibang implementasyon.

Ina-align ng `CachePad<T>` ang value sa cache line; ginagawa ito gamit ang `CachePad::new`, at direktang dala ng mga pampublikong field ang panloob na value.

### Cross-Process Wait

Ipinatutupad ng `OsSharedPark` ang `wait_u32`, `wake_one`, at `wake_all` ng `hio_trait::SharedPark`. Sa macOS, nire-resolve nito ang `os_sync_wait_on_address` gamit ang `dlsym`; sa Linux, ginagamit nito ang `FUTEX_WAIT_BITSET` at monotonic clock deadline; sa Miri, gumagamit ito ng in-process table. Sa ibang system, nagbabalik ito ng `Unsupported`. Hinahati ng in-process table ang mga bucket gamit ang hash ng address; ginigising ng `wake_one` ang buong bucket, at muling nagpa-park ang ibang naghihintay sa loob nito matapos suriin ang kani-kanilang value, kaya hindi nawawala ang wake para sa mga nagkaka-conflict na address.

Ang `ShmParkTable<BUCKET>` ay isang waiting count table na nasa unahan ng shared region, na naglalaman ng `magic`, `region_hash`, at `wait_cnt_li`; kinukumpleto ng `init_in_place(region_hash)` ang initialization. Ang bawat word ng bucket ay naglalaman ng rotating epoch sa itaas na 16 bit at waiting count ng kasalukuyang epoch sa ibabang 16 bit. Ang cross-process waiting sa Windows ay gumagamit ng pag-rotate ng 16 na named semaphore batay sa `epoch & 15`; ang magkaibang address sa iisang bucket ay hindi mag-aagaw ng wakeup mula sa isa't isa.

Ang `ShmParkCtx::new(table, base_addr)` ay nag-uugnay ng waiting table at ang mapping base address ng kasalukuyang proseso; kinakalkula ng `rel_offset` ang atomic address bilang offset sa loob ng mapping. Sa Windows, ang context na ito ay nagdadala ng mga handle ng named semaphore na binuksan para sa cross-process waiting; kapag na-destruct ang context, isinasara nang sabay gamit ang `CloseHandle`, kaya wala nang process-level permanenteng cache.

### Shared Memory Ring at Paged Structure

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

Ang kumpleto at tumatakbong bersyon ay makikita sa `examples/shm_ring.rs`.

Ang base address ng shared area para sa `ShmSpscRing` at `ShmMpscRing` ay naka-align nang hindi bababa sa 128 bytes; ang `ShmRingHdr`, `ShmProducerLine`, at `ShmConsumerLine` ay nasa offset 0, 128, at 256, ayon sa pagkakasunod-sunod. Kailangang mag-implement ng `Copy` ang element type ng dalawang ring; kinakailangan naman ng `ShmPagedSlab` ang `ShmPlain`, ibig sabihin isang `Copy` type na walang padding, walang pointer, at valid ang anumang bit pattern—na-implement na ang mga scalar at array. Ginagamit ang `usize` at `isize` gamit ang parehong word width sa magkabilang panig; kapag ibinabahagi sa pagitan ng iba't ibang arkitektura, kailangan gumamit ng fixed-width types.

Maaaring i-implement nang manu-mano ang isang custom na structure na may `#[repr(C)]` basta't walang padding ang mga field nito:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Magkakasundo ang mga field at walang padding; valid ang lahat ng bit pattern para sa mga integer.
unsafe impl ShmPlain for Row {}
```

Paggawa at pag-attach:

- `required_byte_len(cap)` ay nagbabalik ng exact na bilang ng bytes.
- `init_in_slice` ay nag-init sa isang writable slice.
- `unsafe init_raw` ay nag-init sa raw mapping pointer.
- `unsafe attach_raw` at `unsafe attach_shm` ay nag-a-attach sa na-initialized na mapping; ang `attach_shm` ay tumatanggap ng `hio_trait::ShmRegion`.

Ang `ShmSpscRing` ay may `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. Ang `ShmMpscRing` ay may `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

Ang SPSC ring ay naghihiwalay ng producer at consumer state, angkop para sa bawat worker process PID na magkaroon ng isang ring. Ang MPSC ring ay inaaraw na magkakatiwala ang mga producer: kung ma-crash ang producer pagkatapos mag-claim ng `tail` ngunit bago ang pag-publish ng `slot.turn`, ang consumer ay tatigil sa incomplete slot na iyon.

Nag-a-allocate ang `ShmPagedSlab<T: ShmPlain>` ng mga slot sa loob ng isang fixed, pre-mapped na area, at naglalaman ng `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot`, at `for_each_live`.

Kapag nag-panic ang closure sa `update`, ibinabalik ang slot sa `TAG_LIVE` state na nandating bago ang update; hindi nabago ang payload at nananatiling valid ang lumang handle. Ayosin ng mga na-allocate na slot ang mga bit sa bitmap na aksidenteng nilinis ng isang late `free`.

Kapag nag-crash ang writer sa gitna ng `alloc` o `update`, mananatili nang permanente ang slot sa writing state: mabibigo ang `free`, `update`, at `try_read_snapshot` kung sa slot na iyan, at hindi na rin ito muling maa-allocate. Ang mga crash boundary sa panig ng ring ay nakasulat sa module documentation ng `src/shm_ring.rs`; ang nasa itaas naman ang crash boundary sa panig ng slab.

Minamarkahan ang mga state ng slot ng `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, at `TAG_RETIRED`; kapag umabot na sa `SHM_GEN_MAX` ang generation, permanenteng nire-retire ang slot. Pinagsasama ng `ShmHandle` ang page number, slot number, at generation, at naglalaman ng `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64`, at `from_u64`.

Kasama sa `ShmError` ang `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap`, at `SlabFull`. Ang `ShmSlabHdr` ang in-export na slab header structure; hindi inilalabas sa labas ang structure ng slot.

## Detalye ng Pagsusukat ng Performance

${ ./bench/detail.md }
