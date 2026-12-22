# hio_queue

Lock-free queue and cross-process shared-memory components for the hio runtime. It provides bounded rings, capacity-1 handoff, unbounded segmented queues, and rings and paged slabs over shared-memory mappings. The wake side offers tri-state flags, topology-aware backoff, in-process address-based waiting, and cross-process futex and wait-on-address drivers.

Queues themselves rely only on atomic operations; parking and waking go through platform syscalls, falling back to in-process condition-variable bucket tables on systems without address-waiting primitives. In-process rings, single-slot, and segmented queues all collapse into the `RawQueue` interface, so selector and waiting logic need not distinguish concrete queue types.

## Performance Evaluation

${ ./bench.md }

## Core Features

- Cache-line isolation: `CachePad` aligns to the target architecture's cache line (128 bytes on x86_64, aarch64, arm64ec, powerpc64), placing producer and consumer cursors on separate lines to avoid false sharing.
- Bounded rings: The slot arrays in `SpscRing`, `MpscRing`, and `MpmcRing` are laid out to the logical capacity; ticket numbers skip unused tail positions each lap, and producers never read the consumer cursor on the fast path. `SpscRing` and `LazySpscRing` support batch push and pop; `MpscRing` supports batch pop; `LazySpscRing` defers slot-memory allocation until the first write.
- Single-slot handoff: `OneSpsc` uses a single slot with an atomic state word; `OneMpsc` and `OneMpmc` use dual slots with ticket numbers. Logical capacity is fixed at 1, storage is inline, and no heap allocation is made.
- Segmented queues: `SpscSeg`, `MpscSeg`, and `MpmcSeg` have unbounded capacity; messages are organized in blocks, and read blocks are returned to a spare pool so that the allocator is not called repeatedly in steady state.

  Each slot within a block carries `WRITE`, `READ`, and `DESTROY` states; the last reader reclaims the entire block.

  Producers claim ticket numbers via CAS; the producer that claims the last available slot in a block installs the successor block before writing its value, so a consumer walking successor blocks will never skip over a reclaimed block.

  `MpscSeg` consumers read only published slots; `MpmcSeg` consumers first claim a ticket number, then wait for the corresponding producer to write the value.

  Unbounded MPMC also offers a per-producer-thread sharded variant, `MpmcShardSeg`: each lane is an independent segmented queue retaining the full reclamation protocol; producers and consumers no longer contend on the same ticket line, and consumers scan only the lanes marked used in the `used` bitmap.

  Lanes are installed on demand; each caches only a small number of spare blocks, and unused lanes do not allocate message blocks.
- Wake flag: `AwakeFlag` maintains three states: `IDLE`, `NOTIFIED`, `AWAKE`. `mark_notified` returns immediately when the target is already awake; if another sender's wake is still in flight, it waits for that claim to settle—if the claim is retracted, it re-claims and issues the syscall. `reset_to_idle` returns any wake racing with sleep, preventing lost wakes.
- The in-process sleep gate `SleepGate` is shared between the runtime core and the UI loop. After the consumer calls `arm`, it re-polls the queue and calls `reset_idle` upon return. The producer uses `try_signal` to synchronously execute the wake callback. During a claim the state is `PENDING`; on success it transitions to `SIGNALED`, and on error or unwind it reverts to `ARMED`. Each claim exclusively owns a stack marker, so late-arriving callbacks cannot modify the state of a subsequent round. For a reliable handoff without awaiting the callback result, use `signal_now` to submit directly.
- One-shot handoff: `oneshot` publishes value and wake in a single `fetch_or`; the receiver takes it with a single read. The async waker is stored inline; repeated polling does not re-clone. Supports async polling, non-blocking receive, receiver-side cancellation, and drop-based close.
- Backoff and parking: `Backoff` and `BackoffCfg` advance through two-tier budgets of spin and yield; defaults are chosen by architecture and available CPU count, and `set_cfg` can override the global configuration. The `park` module provides in-process `wait`, `wait_timeout`, `wake_one`, `wake_all`, plus a `Doorbell` with paired asymmetric barriers.
- Raw queue interface: `RawQueue` unifies push, pop, length, and capacity queries; `RawSelectQueue` uses `try_select` to obtain a token and `read_token` to move an element—MPMC implementations claim a slot during the select phase.
- The layout fingerprint of the shared-memory header is computed with a local FNV-1a; shared rings and slabs use no hashing library. `ihash` is used only for the Windows named-semaphore wait-table cache.
- Cross-process waiting: `OsSharedPark` implements `SharedPark` from [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); macOS uses `os_sync_wait_on_address`, while Linux uses `FUTEX_WAIT_BITSET` with a monotonic-clock deadline. `ShmParkTable` and `ShmParkCtx` place the wait-count table in a shared mapping and compute offsets relative to the mapping base.
- Shared-memory rings and slab: `ShmSpscRing` and `ShmMpscRing` represent internal pointers as byte offsets relative to the mapping base, so they can be attached at different virtual addresses in different processes; `ShmPagedSlab` provides snapshot reads via fixed pages, bitmaps, and generational seqlocks.

## Feature Gates

- `default`: enables both `std` and `shm`.
- `std`: pulls in `hio_trait/std`, `thiserror?/std`, `libc`, and (Windows targets only) `ihash`. Adds in-process address waiting and doorbell (`park`, `Doorbell`, `OsSharedPark`), `oneshot` one-shot handoff, `ShmError`-to-`std::io::Error` conversion, and backoff configuration auto-detected from CPU count; the Windows named-semaphore wait table uses `ihash`.
- `shm`: introduces `thiserror`. Adds `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr`, and `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: pulls in `std`. Adds thread-local backoff and in-flight read counters (`spin_stat::Stats`, `take`, and `record_*`) so measurement tools can attribute waits to individual threads; selector counters live in `hio_chan::spin_stat`. Off by default; when enabled, each backoff step adds a few instructions.

Disabling `std` (`--no-default-features`) compiles the entire crate as `#![no_std]` + `alloc`: in-process rings, single-slot queues, segmented queues, `Backoff`, `AwakeFlag`, and `ShmParkTable`/`ShmParkCtx` remain available; the yield phase of backoff degrades to `core::hint::spin_loop()`, and barriers use pure hardware `fence`. `park`, `Doorbell`, `OsSharedPark`, and the `std::io::Error` conversion are removed. Disabling `shm` on top of that also removes shared-memory rings, shared-memory slabs, `ShmError`, and the `thiserror` dependency, at which point the dependency tree contains no `std`, `libc`, or `windows-sys`.

## File Layout

Only implementations referenced externally by path retain `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); all other modules are private, and public items are uniformly re-exported flat from the crate root.

- `src/lib.rs`: module declarations, feature gates, and public re-exports.
- `src/raw.rs`: `RawQueue` and `RawSelectQueue` traits.
- `src/pad.rs`: cache-line-aligned wrapper `CachePad`.
- `src/lap.rs`: ticket arithmetic and slot indexing for bounded rings.
- `src/heap.rs`: batch-shrinks heap reclamation under glibc to avoid triggering `malloc_trim` on every free.
- `src/shm_util.rs`: alignment, layout calculation, and bounds-checking helpers for shared regions.
- `src/spsc_ring.rs`: bounded SPSC ring and lazy-allocation variant.
- `src/mpsc_ring.rs`: bounded MPSC ring.
- `src/mpmc_ring.rs`: bounded MPMC ring.
- `src/turn_ring.rs`: The ticket ring shared by `MpscRing` and `MpmcRing`; an internal type that is not publicly exported.
- `src/seg_spare.rs`: The segmented queue's spare block pool `SparePool` and block protocol `SpareBlock`; both are internal types.
- `src/one.rs`: capacity-1 SPSC, MPSC, and MPMC queues.
- `src/seg_spsc.rs`: unbounded SPSC segmented queue.
- `src/seg_mpsc.rs`: unbounded MPSC segmented queue, single ticket chain, global FIFO across producers.
- `src/seg_shard.rs`: lane mechanism shared by MPSC and MPMC sharded queues: per-thread lane cache, lazy-install table, first-install contention, spare-block reclamation, bitmap scanning, and teardown (`std` feature).
- `src/seg_mpsc_shard.rs`: per-producer-thread sharded variant of unbounded MPSC; each lane is an independent `MpscSeg` — FIFO within a single thread, unordered across threads (`std` feature).
- `src/seg_mpmc.rs`: unbounded MPMC segmented queue, single ticket chain, global FIFO across producers.
- `src/seg_mpmc_shard.rs`: per-producer-thread sharded variant of unbounded MPMC; each lane is an independent `MpmcSeg`, and consumers scan all lanes — FIFO within a single thread, unordered across threads (`std` feature).
- `src/awake.rs`: three-state wake flag.
- `src/sleep_gate.rs`: sleep gate `SleepGate` with in-flight claim state `PENDING`.
- `src/oneshot.rs`: one-shot single-value handoff `OneshotTx`, `OneshotRx`, and `oneshot` (`std` feature).
- `src/backoff.rs`: spin-and-yield backoff.
- `src/park.rs`: in-process address wait, wake, and doorbell (`std` feature).
- `src/barrier.rs`: memory barriers for wake boundaries, grouped into four sets.
  - Asymmetric pairs: `light_barrier`, `heavy_barrier`, `light_barrier_free`. On Linux, registering an expedited `membarrier` gives zero hardware fences on the hot path; Windows uses `compiler_fence` plus a cold-path `FlushProcessWriteBuffers`; `light_barrier_free` reports whether the local light half is fence-free, letting callers pick between the two protocols.
  - Symmetric SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Post-RMW probing helpers: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Park fence: `park_fence`.
- `src/park_shared.rs`: cross-process `SharedPark` driver (`std` feature) and the shared wait table available without `std`.
- `src/shm_ring.rs`: shared-memory SPSC and MPSC rings (`shm` feature).
- `src/shm_slab.rs`: shared-memory paged slab (`shm` feature).
- `src/spin_stat.rs`: thread-local backoff and inflight read counters (`spin-stats` feature).
- `src/error.rs`: `ShmError` (`shm` feature).

## Usage and Interfaces

All in-process rings, single-slot queues, and segmented queues implement `hio_queue::RawQueue`. Both the push and pop endpoint methods are `unsafe`: callers must guarantee that each queue has only the permitted number of producers and consumers—SPSC allows one producer and one consumer, MPSC allows multiple producers and one consumer, and MPMC allows any number. `len`, `cap`, `is_empty`, and `is_full` are read-only cursors and can be safely shared. `MultiProducer` and `MultiConsumer` mark queues as permitting multiple producers or consumers; higher-level channels use these markers to restrict cloning of endpoint handles. `LazySpscRing` implements only `RawQueue`; the remaining bounded rings, single-slot queues, and segmented queues also implement `RawSelectQueue`, enabling selectors to perform two-phase element retrieval.

### Bounded Rings

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: This example is the sole producer and consumer.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

A fully runnable version is in `examples/queue_basic.rs` (demonstrates both single-slot handoff and segmented queues).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` create queues with logical capacity `cap`.

`SpscRing` and `LazySpscRing` provide `unsafe push_batch` and `unsafe pop_batch`; `MpscRing` provides `unsafe pop_batch` (the caller must be the sole consumer). For SPSC, `unsafe pop_batch_mapped` still advances the consumer cursor even if the mapping closure panics; slots already taken will not be read again. The mapping closure must not call back into the same ring. `LazySpscRing` does not allocate the slot array before the first write, and `is_allocated` reports this state.

`MpscRing` and `MpmcRing` share the internal ticket ring `TurnRing`, which locates slots by ticket, publishes elements using `Release` slot stamps, and employs asymmetric fences (lightweight for producers and heavyweight on the parking side), paired with the selector's empty-queue probes; the consumer side of `MpscRing` writes only to its own cache word and performs no CAS.

### Single-Slot Handoff and Segmented Queues

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: This example is the sole producer and consumer.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` take no capacity argument; logical capacity is fixed at 1, with state and slot inline in the struct.

`SpscSeg::new()`, `MpscSeg::new()`, and `MpmcSeg::new()` create unbounded queues. `push` does not return an error but is `unsafe`; the caller must be the sole producer. `try_pop` likewise requires a sole consumer. `trim_spare` releases blocks from the spare pool and returns the count.

### Wake, Backoff, and Parking

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sender side: returns true when the target is already awake (no syscall needed); if an in-flight wake has not settled, the sender issues the syscall itself
let already_awake = flag.mark_notified();
// Target loop: publishes IDLE; returns whether a competing wake is in flight
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

A fully runnable version is in `examples/wake_backoff.rs`.

`AwakeFlag::new` returns the `AWAKE` state; `set_awake` clears pending notifications, and `reset_to_idle` publishes `IDLE` before sleeping. `mark_notified` records the wake and reports whether a syscall is needed this time: it returns true when the target is already awake. If only the `NOTIFIED` bit is set, another sender's call is still in flight—the caller spins with a bounded yield until it settles; if the target transitions to `AWAKE`, the wake is considered delivered; if the claim is retracted, the flag re-claims and returns false, leaving the caller to issue the syscall.

`BackoffCfg::new(spin_limit, yield_limit)` sets the budgets. `Backoff::new` uses the current global configuration, `with_cfg` takes an explicit configuration, `with_profile` accepts spin and yield depths derived from a `HardwareProfile`, and `for_selector_wait` is for selector blocking waits. `spin`, `snooze`, and `yield_now` advance the sequence; `is_done` reports budget exhaustion; `reset` restarts. `set_cfg` overrides the process-level configuration; `active_cfg` returns the effective configuration.

`wait`, `wait_timeout`, `wake_one`, and `wake_all` in the `hio_queue::park` module operate on `AtomicU32`. `Doorbell` provides `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed`, and `park_until`.

### Raw Queue Interface

`RawQueue` defines `Item` and `IS_BOUNDED`, and provides the following methods:

- `unsafe try_push_ptr`: moves an element from a pointer; on success, ownership transfers to the queue.
- `unsafe try_push` and `unsafe try_push_one` push a value by ownership and return the original value on failure; the caller must be a producer permitted for the queue. `try_push_one` probes only once: a full ring fails immediately without running the full-ring grace spin used by blocking senders, allowing asynchronous senders and `try_send` to manage their own retry budgets.
- `unsafe try_pop` and `unsafe try_pop_final` pop an element; the caller must be a consumer permitted for the queue. The latter is used by waiting and selection paths for re-checking.
- `len`, `cap`, `is_empty`, `is_full`: query length and capacity; `cap` returns `None` for unbounded queues.

`RawSelectQueue` adds `Token` and `CLAIM_ON_SELECT`, and provides:

- `unsafe try_select` attempts to select the next readable element and returns a token; when `CLAIM_ON_SELECT` is true, it also claims the slot.
- `unsafe read_token`: moves out the element identified by the token.
- `unsafe drop_token`: discards an unread slot-claiming token; must be called when `CLAIM_ON_SELECT` is true.

`MpmcRing`, `OneMpmc`, `MpmcSeg`, and `MpmcShardSeg` have `CLAIM_ON_SELECT` set to true; all other implementations set it to false.

`CachePad<T>` aligns the value to a cache-line boundary; `CachePad::new` constructs it; the public field directly carries the inner value.

### Cross-Process Wait

`OsSharedPark` implements `hio_trait::SharedPark`'s `wait_u32`, `wake_one`, and `wake_all`. macOS resolves `os_sync_wait_on_address` via `dlsym`; Linux uses `FUTEX_WAIT_BITSET` with a monotonic-clock deadline; Miri uses an in-process table; other systems return `Unsupported`. The in-process table buckets by address hash; `wake_one` wakes the entire bucket, and other waiters in the bucket re-check their values and re-park, so no wakeup is lost for conflicting addresses.

`ShmParkTable<BUCKET>` is the wait-count table located at the shared-region header, containing `magic`, `region_hash`, and `wait_cnt_li`; `init_in_place(region_hash)` completes initialization. Each bucket word places the rotating epoch in the high 16 bits and the current-epoch wait count in the low 16 bits. Cross-process waiting on Windows round-robins 16 named semaphores by `epoch & 15`; different addresses within the same bucket do not steal wakes from each other.

`ShmParkCtx::new(table, base_addr)` binds the wait table and the mapping base address of the current process, and `rel_offset` converts the atomic address into an offset within the mapping. On Windows, this context holds a named semaphore handle opened across processes for waiting, which is uniformly closed via `CloseHandle` when the context is destroyed, eliminating the need for a permanent process-level cache.

### Shared-Memory Rings and Paged Structures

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

A fully runnable version is in `examples/shm_ring.rs`.

The shared-region base addresses of `ShmSpscRing` and `ShmMpscRing` must be aligned to at least 128 bytes, with `ShmRingHdr`, `ShmProducerLine`, and `ShmConsumerLine` located at offsets 0, 128, and 256 respectively. The element types of both rings require `Copy`; `ShmPagedSlab` requires `ShmPlain`, meaning a `Copy` type with no padding, no pointers, and valid for any bit pattern—scalar types and arrays already implement it. `usize` and `isize` are used with the same word width on both sides; when sharing across architectures, fixed-width types must be used instead.

Custom structs with `#[repr(C)]` can be implemented directly when their fields have no padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Fields are tightly packed with no padding, and all integer bit patterns are valid.
unsafe impl ShmPlain for Row {}
```

Construction and attachment:

- `required_byte_len(cap)` returns the exact byte length.
- `init_in_slice` initializes within a writable slice.
- `unsafe init_raw` initializes on a raw mapping pointer.
- `unsafe attach_raw` and `unsafe attach_shm` attach to an already-initialized mapping; `attach_shm` accepts a `hio_trait::ShmRegion`.

`ShmSpscRing` provides `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, and `cap`. `ShmMpscRing` provides `try_push`, `try_pop`, `len`, `is_empty`, and `cap`.

SPSC rings isolate producer and consumer state, making it suitable to use one ring per worker-PID. MPSC rings assume producer trust: if a producer crashes after claiming `tail` but before publishing `slot.turn`, the consumer will stall at that unfinished slot.

`ShmPagedSlab<T: ShmPlain>` allocates slots within a fixed pre-mapped region and provides `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot`, and `for_each_live`.

When `update`'s closure panics, the slot reverts to its pre-update `TAG_LIVE` state; the payload is unmodified, and old handles remain valid. Allocated slots repair bitmap bits erroneously cleared by a late `free`.

A writer crashing mid-`alloc` or mid-`update` leaves the slot permanently in write state: `free`, `update`, and `try_read_snapshot` all fail on it, and the slot is never allocated again. The crash boundary on the ring side is documented in the module docs of `src/shm_ring.rs`; this note covers the slab side.

Slot states are marked by `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, and `TAG_RETIRED`; once the generation reaches `SHM_GEN_MAX`, the slot is permanently retired. `ShmHandle` packs the page number, slot index, and generation, providing `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64`, and `from_u64`.

`ShmError` includes `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap`, and `SlabFull`. `ShmSlabHdr` is the exported slab header structure; the slot structure is not exported.

## Performance Benchmark Details

${ ./bench/detail.md }
