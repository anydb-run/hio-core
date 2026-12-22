# hio_slab

The low-memory foundation layer of the hio runtime, providing an intrusive wait chain, paged in-flight slots, ready keys shared by edge backends, and a signal-subscription slot table for the single-core event loop.

Completion-style syscalls hold their buffers and platform structures until they return, yet the task may be cancelled first; the scheduler must also drain wakers in FIFO order and keep the kernel's once-only edge events on the user side. All of these structures belong to a single core and are never shared across threads.

## Performance Evaluation

${ ./bench.md }

## Key Features

- Intrusive wait chain: `LinkNode` is 16 bytes and is located by prev/next pointers and a fixed offset; the list does not own elements, and `DrainGuard` uses a sentinel to implement reentrancy-safe FIFO draining, allowing callbacks to continue enqueueing after the sentinel.
- In-flight slot: `InFlightSlot` is exactly 64 bytes, `SlotCtx` is at offset 0, and the platform overlay structure can hand the slot address directly to the kernel.
- Orphan payload: on cancellation, payloads whose size does not exceed 24 bytes and alignment does not exceed 8 bytes are stored inline; other payloads are boxed; both are released only when completion arrives, and destruction remains on the owning core.
- Paged slab: 4 KB per page holding 64 slots; `hio_trait::BitDir` inlines the first bitmap word, and a single `trailing_zeros` call locates a free page and a free slot.
- Adaptive reclamation: `PagedSlab::reclaim_idle` estimates the active slot count via `hio_trait::EwmaWatermark` and releases only pages whose masks are fully populated.
- ABA prevention: when reclaiming a page, advance `gen_floor` per the wrap-around rule; new pages start from the updated generation so late completions never hit a reused slot.
- Generational dense slot table: `GenSlab<T>` densely stores values via `entry_li`, chaining free indices into a linked list threaded through the empty slots themselves. With a `u64` payload, each slot occupies only 16 bytes; key resolution is O(1). `iter` / `iter_mut` iterate with keys. When the generation code hits its maximum, it wraps back to 1, so slots are always reusable. `reset` / `drain` retain a separate next-generation per index; stale keys are invalidated upon reconstruction.
- Flat slab table: `Slab<T>` uses `u32` indices for addressing, stores values contiguously, and chains free indices into the empty slots themselves; insertions reuse the nearest hole. `with_capacity` preallocates capacity, and `drain_vec` retrieves all currently used values at once while resetting the slab table. Handles carry no identifiers and are used by owners already protected by reference counting; no allocations occur in steady state.
- Weak hook list: `WeakHookList<T>` promotes weak hooks into a reusable strong-handle buffer with zero allocations in steady-state rounds; `take_live` / `give_back` let callbacks run outside the borrow, and `has_reclaim` tells the idle loop whether it still needs to be woken.
- Buffer-restore guards: `RawGuard` and each typed guard live in `hio_trait`, reconstructing the token on drop or explicit restoration; the slot table itself has no dependency on the buffer contract implementation.
- Deferred work queue: `DeferQueue<O, T>` uses `RefCell` to hold pending items on the current core; when a handle is dropped while the loop is borrowed, the deallocation work is deferred to the next round. Draining first takes the whole queue, and callbacks may reentrantly enqueue.
- Ready key: `ReadyKey` packs a slot index and a generation into a single 64-bit word; `encode` / `decode` is the shared ABI for epoll `udata`, kqueue `udata`, and completion keys; `GEN_MAX` and `READY_PER_SEG` fix the generation cap and the number of slots per segment.
- Signal slot table: `SignalTable` reuses slots with an 8-byte `ReadyKey`, maintains per-signal-type arm counts on the current core, and caches pending signals, errors, and wakers; release requires only a single lookup.
- Portable base: compiles with `#![no_std]` + `alloc` and introduces no locks, atomics, or cross-core shared types beyond `hio_trait`; only Unix and Windows use platform allocators and virtual-memory commit, while OS-less targets fall back to the global allocator.
- Paged generational object slab: `PagedGenSlab<T>` stores arbitrary values of type `T` in a `[MaybeUninit<T>; 64]` array with a 64-bit occupancy bitmap `occ` and a hierarchical bitmap `hole` (`BitDir`), eliminating the `Option<T>` discriminant overhead. `reclaim_idle` shares the EWMA watermark with `PagedSlab`, retaining pages after burst loads instead of immediately and repeatedly toggling them on and off.
- Compile-time layout: key structures have their byte sizes and alignment fixed by `assert_size!` and `assert_align!`.

## Feature Gates

- `std` (default): merely forwards `hio_trait/std`; host build behaviour is unchanged.
- With default features disabled, the crate compiles with `#![no_std]` + `alloc` and can be reused on `target_os = "none"`; platform virtual-memory commit degrades to the global allocator.

## File Layout

- `src/lib.rs`: module exports; all public types are imported from the crate root.
- `src/list.rs`: `LinkNode`, `IntrusiveList`, and `DrainGuard`.
- `src/slot.rs`: 64-byte `InFlightSlot`, generation keys, and orphan payload context.
- `src/paged.rs`: 4KB pages, two-level bitmap, and page-level reclamation.
- `src/paged_gen.rs`: 64-slot `[MaybeUninit<T>; 64]` paged generational slot table `PagedGenSlab<T>` and `SlabKey`.
- `src/gen_slab.rs`: generational dense slot table `GenSlab<T>`.
- `src/slab.rs`: flat slot table `Slab<T>` with `u32` index addressing.
- `src/defer.rs`: per-core deferred work queue `DeferQueue` and owner resolution `DeferOwner`.
- `src/weak_hook.rs`: the weak hook list `WeakHookList` and the idle-capacity threshold `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX`, and `READY_PER_SEG`.
- `src/signal.rs`: signal-subscription slot table `SignalTable` and poll result `SignalPoll`.
- `src/waker.rs`: single-slot waker `WakerSlot`, using a pure-safe `Cell<Option<Waker>>` so that stack-resident wait nodes can replace and retrieve the waker outside of a borrow.
- `src/weak_hook.rs`: `WeakHookList<T>` weak-hook registry, supporting pruning, draining, and free-capacity reclamation.
- `examples/slab_basic.rs`: complete runnable demo.

## Usage and Interfaces

```rust
//! Exercises the foundational building blocks of `hio_slab`: intrusive wait chains and paged in-flight slots.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::Waker,
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  SLOT_PER_PAGE, SlotState,
};

/// Payload exceeds the 24-byte inline-orphan limit; `Rc` makes it `!Send`.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// A waiter with a linked-list node embedded at a fixed offset.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// SAFETY: `node` retains this byte offset for the entire lifetime of `Waiter`,
// and each linked waiter is placed in a fixed `Box` and never moves.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Intrusive chain: fixed waiters are enqueued from the tail; the guard drains in FIFO order,
  // and the sentinel is unlinked from the chain on drop.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: boxed waiters remain fixed for the entire drain period,
    // and are linked into this chain exactly once.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: the sentinel stays fixed for the guard's lifetime, starts unlinked,
  // and the chain is not borrowed when the guard is dropped.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: popped waiters are still held by `waiter_li`, whose lifetime outlives the loop,
    // keeping them fixed.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight slots: standalone slots demonstrate `arm`; the paged slot table issues generation-protected keys,
  // and reclaims fully idle pages.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // A dropped future yields a payload larger than the inline buffer. The slot boxes it,
  // and releases it only when kernel completion arrives.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    let (released, displaced) = slot.abandon(orphan);
    assert!(!released);
    drop(displaced);
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.live_page_cnt() * 4096, 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );
}
```

See [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs) for a complete demonstration.

## Interfaces

### Intrusive Linked List

`LinkTarget` specifies the byte offset `NODE_OFFSET` of the embedded `LinkNode`; once a value is linked, it must remain at a fixed address, which the demo achieves with `Box` plus pin.

`IntrusiveList<T>` does not own elements; it only rewrites node pointers.

- `new` / `is_empty`: create an empty list and check whether it is empty.
- `push_back` / `push_front`: link at the tail or head; the caller guarantees the target is fixed and not linked into another list.
- `peek_front`: reads the head target without unlinking.
- `pop_front` / `pop_back`: unlink and return the target.
- `remove`: unlink the specified target in constant time; returns `false` if it is not linked.
- `detach_all`: take the entire list in constant time, leaving the original list empty.

`DrainGuard::new` appends a sentinel at the tail; `pop_next` returns elements before the sentinel one by one; the guard removes the sentinel on drop. During draining, callbacks may only `push_back` or `remove`; new elements land after the sentinel and do not extend the current round.

### In-flight Slots

`SlotState` is `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan`, or `OrphanNotif`.

`InFlightSlot` is fixed at 64 bytes, with state and orphan flag packed into the same byte.

- `new`: create a free slot with the specified generation.
- `arm`: transition the slot from free to `Submitted`, recording the operation type and auxiliary flags.
- `register_waker` / `complete` / `complete_notif`: register a waker and apply completion; two-stage operations first enter `PendingNotif`, and wake only when the second stage completes.
- `take_result`: after completion, take the result code and completion flag.
- `abandon`: When a task is abandoned, its payload is handed over. Payloads no larger than 24 bytes in size with alignment no greater than 8 bytes are stored inline; the rest are boxed and deallocated only when completion is reached. Returns `(immediately releasable, parked waker)`; the waker is returned to the caller for deallocation outside the borrow.
- `abandon_keep_ctx`: When the kernel still holds a context-override structure, only the state is mutated; the payload is not written. Also returns `(immediately releasable, parked waker)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: read the state, flags, and generation.
- `ctx_raw_ptr` / `raw_ctx_ptr`: obtain the raw context address; `gen_raw` reads the generation without forming a reference.

`SlotCtx` is a 32-byte union whose offset 0 coincides with the slot address. Payload write, drop, and platform overlay views are all handled internally by `InFlightSlot`.

- `is_inline`: checks whether the payload can be stored inline.

`SlotKey` consists of `idx` and `r#gen`; `encode` / `decode` convert between a 64-bit word and a key. `CompleteAction` is `None`, `Wake`, or `ReleaseSlot`.

### Paged Slab

`PagedSlab` manages 64 in-flight slots with 4KB pages; `SLOT_PER_PAGE` is the number of slots per page; `Page` is the page layout type, compile-time asserted to be 4096 bytes and 4096-aligned.

- `new` / `with_min_keep_page`: create the slab and set the minimum number of pages to keep.
- `alloc` / `free` / `free_take_waker`: Allocates a preloaded slot and returns its key, or frees a slot by key. The cancellation path uses `free_take_waker` to reclaim the parked waker, deallocating it outside the borrow. After release, the generation code advances via wrap-around, and the slot always returns to the free bitmap.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: obtain a raw pointer, shared view, or exclusive view by key; stale keys return `None`.
- `reclaim_idle`: accepts a monotonic nanosecond clock, releases fully empty pages according to the EWMA target, and returns the number of pages.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: active slot count, active page count, and the starting generation for new pages.

### Paged Generational Object Slot Table

`PagedGenSlab<T>` manages arbitrary objects of type `T` using a `[MaybeUninit<T>; 64]` array with the `occ` bitmap, the `Page::drop` destructor guard, and the hierarchical bitmap `hole` (`BitDir`), automatically releasing fully empty pages during page-level reclamation.

- `new`: creates an empty table.
- `insert` / `try_insert_with`: allocate a slot and generate a generation-protected key `SlabKey`. The latter supports binding external resources during construction with a preset key and performs zero-leak rollback on failure.
- `remove` / `get` / `get_mut`: remove or borrow a value after verifying the generation by key; stale-generation keys return `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: frees fully empty pages that exceed the smoothed demand per the EWMA watermark and advances `gen_floor` under the wrap-around rule to prevent ABA; the latter additionally notifies the caller of the returned page indices.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: iterate live values, query size, and report the underlying page count.

### Generational Dense Slot Table

`GenSlab<T>` stores values densely by index; free indices are chained into empty slots themselves; lookup requires only one generation-cap check and one state comparison.

- `new` / `with_gen` / `with_gen_max`: Create a table, optionally setting the generation lower bound or wrap-around upper bound for new slots; panics at the call site if the lower or upper bound is outside `1..=GEN_MAX` or the lower bound exceeds the upper bound; const calls produce a compile-time error.
- `insert` / `remove`: insert a value and return its key, or retrieve a value by key; `remove` returns `None` when the key's generation does not match.
- `get` / `get_mut` / `contains`: resolve to a live value by key; stale keys and out-of-range indices both yield `None`.
- `iter` / `iter_mut`: iterate live values with keys.
- `len` / `is_empty` / `slot_cnt`: live-value count, emptiness check, and allocated slot count.
- `reset` / `drain`: Clears and frees the slot array while recording a separate next-generation for each index (retrieved by index; unreconstructed trailing entries are retained until that index is reconstructed). Keys still valid before the reset are invalidated the first time their corresponding index is reconstructed.

After the generation reaches `GEN_MAX`, it wraps to 1; slots remain reusable and are never leaked due to generation exhaustion.

### Flat Slot Table

`Slab<T>` stores values densely by `u32` index; free indices are chained into empty slots themselves; handles carry no generation and rely on the owner's own reference count for reuse safety.

- `new`: creates an empty table.
- `insert` / `remove`: bind a value and return an index, or retrieve a value by index; invalid indices return `None`.
- `get` / `get_mut`: resolve to a live value by index.
- `clear`: releases all values and returns the slots to the free list.
- `len` / `is_empty` / `slot_cnt`: live-value count, emptiness check, and allocated slot count.

### Deferred Work Queue

`DeferOwner` resolves the owner of a queue item: `Weak<T>` becomes invalid after the strong count reaches zero, `Rc<T>` is always alive, and `()` means no owner distinction. `is_alive` / `same_owner` are used for pruning and draining.

`DeferQueue<O, T>` stores (owner, item) pairs, mirrors non-empty state with a `Cell<bool>`, and checks emptiness without borrowing the queue.

- `new`: create a non-allocating empty queue.
- `push`: append an item for the given owner.
- `is_empty` / `len`: whether the queue is empty and the actual item count.
- `retain_other`: discard items owned by the given owner, retaining items from other loops on the same thread; used when a loop closes.
- `drain_with`: take the entire queue and invoke the callback item-by-item for live owners; the callback may `push` again, deferring new items to the next round.
- `take_all`: takes all items (including those whose owner has been dropped).

### Weak Hook List

`WeakHookList<T: ?Sized>` registers hooks via `Weak`, supports `Weak<dyn Trait>`, and does not extend the owner's lifetime; the strong-handle buffer is reused across rounds and is only freed when the list is empty and capacity exceeds `IDLE_CAP` (8).

- `new`: create a non-allocating empty list.
- `register` / `register_rc`: registers from `Weak<T>` or `&Rc<T>` respectively.
- `is_empty` / `len`: registered count, including invalidated entries.
- `take_live` / `give_back`: upgrade live hooks into a temporary buffer and return it after the borrow ends; callbacks can safely reenter the loop between these two steps.
- `drain_with`: internally completes upgrade, execution, and return; reentry is not permitted during the callback.
- `has_reclaim` (requires `T: ReclaimHook`): whether any live hook still holds reclaimable memory, letting the idle loop decide whether to schedule further reclamation.
- `has_idle_capacity` / `reclaim_idle`: report and release excess buffers per `IDLE_CAP`; `has_idle_capacity_with` and `reclaim_idle_with` accept a custom threshold.
- `clear`: discard all hooks and buffers.

### Ready Key

`ReadyKey` is composed of `idx` and `r#gen`; `encode` / `decode` converts between a 64-bit word and the key, serving as the shared ABI for epoll `udata`, kqueue `udata`, and completion keys.

- `new`: packs a slot index and a generation.
- `encode` / `decode`: converts between `u64` and the key; the generation occupies the upper 32 bits.
- `GEN_MAX`: generation ceiling (2³¹ − 1); once reached, wraps to 1 and continues serving—slots are never retired.
- `READY_PER_SEG`: 64 ready slots per segment, for backends that allocate their own slot arrays.

`SignalTable` stores signal-subscription slots; `open` / `release` / `poll_next` / `clear_waker` uniformly use the 8-byte `ReadyKey`; `release` completes validation and deallocation in a single lookup, while `poll_next` first delivers cached signals, then errors, and finally registers the waker before returning `Pending`.

## Performance Evaluation Details

${ ./bench/detail.md }
