# hio_buf

The foundational buffer layer of the hio runtime, providing aligned storage, compact views, non-atomic local ownership, page-aligned page-block pools, and box-free read/write combiners for the single-core event loop.

During a completion-based read/write call, while the kernel holds the buffer, user-space must not retain an exclusive pointer; on return, the buffer must be handed back intact. `hio_buf` encodes these constraints into types: addresses remain stable for the lifetime, ownership is handed out whole and then reconstituted, and neither failure nor cancellation leaks an allocation.

## Performance Benchmark

${ ./bench.md }

## Core Features

- No aliasing on handoff: a token holds the entire block of ownership, with no dangling references during kernel use.
- Stable addresses: inline payloads are promoted to shared blocks before being handed to the kernel; moving a token does not invalidate pointers.
- Compact views: offsets are stored as `u32`, so repeated slicing does not allocate.
- Non-atomic counters: within a single core, plain integers track owner counts, eliminating atomic instructions.
- Compact mutable ownership: `LocalBufMut` uses a tagged `Backing` to pack "bare allocation" and "shared header" into 32 bytes, so frontier reclamation no longer needs a separate base-address field.
- Single-allocation freeze: `LocalBufMut::with_shared_cap` allocates header and payload in one shot; the subsequent `freeze` merely hands over the existing header, eliminating a second allocation.
- Live-block statistics: `BufPool::total_live_block_cnt` aggregates in-use block counts across the five size classes.
- Pooling zero-copy: freeze only transfers ownership; blocks are returned when the last view is dropped; headers are cached and reused within the pool; steady-state freeze performs no allocation.
- Compact pooled handles: `PooledBuf` and `ManagedBuf` are fixed at 24 bytes, with length, tier, and slot flags packed into a single `u32`.
- Idle reclamation: based on the active high-water mark, decides whether to unmap or discard resident pages in place.
- Unified page size: `page_byte` reads the process base page size; `io_align` takes the larger of the base page and `ALIGN_4K`; `page_round_up` / `page_round_down` serve page-block mapping and reclamation spans; Apple Silicon's 16 KiB pages are never treated as 4 KiB.
- No buffer loss on failure: combinators return errors and buffers together.
- Designed for `no_std` + `alloc` by default: compiles on targets without an operating system; `std` adds only standard-library error conversions.

## File Layout

- `src/lib.rs`: module exports; all public types are imported from the crate root.
- `src/error.rs`: `BufError` and conversion to `io::Error`.
- `src/sys.rs`: private syscalls and page-size caching; large-page hints, page-block mapping and release, and resident-page discard.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` and `AlignedBuf`.
- `src/slice.rs`: `Slice` and the read/write slicing extension traits `IoBufExt` and `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut`, and tokens `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass`, and `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` and `ManagedBuf` for reusing managed receive buffers in network backends; `new` resolves `buf_len` to a size class at construction and caches it; `acquire` borrows a block from that class directly, reporting unsupported when the maximum class is exceeded.
- `src/comb.rs`: four combinator traits, plus `copy_managed` and `copy_managed_pooled`.
- `examples/buf_basic.rs`: a complete runnable demo.

## Usage and API

```rust
//! Tour of `hio_buf`'s core: aligned storage with compact views, non-atomic local ownership,
//! page-aligned page-block pools, and a lease-based stream combiner,
//! all driven by a simple single-file executor over fragmented simulated transports.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// Drives `fut` to completion on the current thread.
///
/// Every simulated transport below finishes without awaiting a wake; a busy loop suffices.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragment source: a single `read` yields at most `frag` bytes.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    // SAFETY: The copy below just initializes `0..take`, and `set_len` publishes the same range.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: `take` bytes are readable starting at `pos` within the payload,
    // and the destination buffer holds `buf_cap()` writable bytes.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: the copy above initializes exactly the first `take` bytes.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// Fragment sink: a single `write` accepts at most `frag` bytes.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: after splitting, each owned buffer maps to a valid entry,
      // and `take` still falls within that readable range.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` is the only unreleased token in this call.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: `fill_buf` lends a window of at most `frag` bytes.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // Aligned storage and compact views. `slice_mut` opens a writable window,
  // `read_exact` fills it, `into_inner` returns ownership, then `slice`
  // reads the initialized prefix—no second allocation.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Two owned buffers are merged into a single scatter-gather vector for one call.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, cnt, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(cnt, 12);
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Local ownership. The frozen prefix and frozen tail share the same allocation,
  // slicing produces no copies, and the block is reclaimed when it becomes the sole owner.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // Page-block pool. Grab the smallest suitable-class block, fill it via fragmented reads, and freeze without copying;
  // when the frozen view is dropped, the block is returned; idle page-block regions are unmapped on the next trim.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // Lease-based combiner. `read_exact` fills the fragment source, `write_all` drains the fragment sink,
  // and `copy_managed_pooled` routes the managed reader's window through the same pooled block.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

For a complete runnable demo, see [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## API

### Aligned Storage

`AlignedBuf` starts at an address aligned to `ALIGN_4K` (4096 bytes); the struct occupies 24 bytes and is used for direct read/write. It exclusively owns its entire allocation and can be moved across threads, but does not share writable bytes.

- `try_with_cap` / `with_cap`: allocates `cap` bytes with visible length zero; if the layout cannot be represented, the former returns `BufError::CapOverflow`, the latter panics.
- `with_zeroed`: allocates `cap` bytes and zero-initializes; visible length equals capacity.
- `from_slice`: allocates and copies `src`; visible length equals the slice length.
- `cap` / `len` / `is_empty`: capacity, visible length, and emptiness check.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: first-byte address and visible prefix.
- `clear` / `truncate` / `set_len`: hide all bytes, truncate, adjust the visible length; `set_len` is `unsafe`, and the caller must ensure the new length does not exceed the capacity.

Empty values use a dangling pointer at address `ALIGN_4K`; zero-length slices remain valid. `Deref`, `AsRef`, and `AsMut` all point to the visible prefix. The `IoBuf` token holds address, capacity, and length; `IoBufMut` additionally passes the entire capacity to the kernel.

### Compact Views

`Slice<B>` stores `start..end` over the underlying buffer, packing both offsets into `u32`; `Slice<Vec<u8>>` is exactly 32 bytes on 64-bit targets and 20 bytes on 32-bit targets, and re-slicing never allocates.

- `Slice::new` requires the range to lie within the initialized prefix. `Slice::new_mut` allows the end to extend into writable capacity, but the start still must not exceed the initialized length. Out-of-bounds access returns `BufError::SliceOutOfBound`; a tail offset exceeding `u32` returns `BufError::CapOverflow`.
- When retaining a pool block or reusing a receive window, use `Slice::new_keep` or `Slice::new_mut_keep`. On failure, returns `(BufError, B)`; the original buffer remains unchanged. On success, use `into_inner` to recover the buffer.
- `start` / `end` / `range`: absolute offsets of the view within the underlying buffer.
- `flatten`: merges two levels of view into one, with offsets relative to the outermost buffer.
- `IoBufExt::try_slice` / `slice`: slices a view out of each read-only buffer; `slice` panics on out-of-bounds.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: slices a writable view out of each writable buffer.

`Slice` implements `IoBuf`, `IoBufMut`, and `SetLen`: on decomposition the underlying address is advanced to the visible start; the token holds the entire allocation; reconstruction restores the same view from the token.

### Two-Segment Vector

`IoPair<A, B>` is a pair of two buffers with public fields; one call submits both segments.

- `new` / `into_inner`: wraps and retrieves the two owners.
- `IoVecBuf`: `vec_len` is always 2, `total_len` is the sum of both initialized lengths, `into_raw_vec` writes at most two entries.
- `IoVecBufMut`: `total_cap` is the sum of both capacities, `into_raw_mut_vec` writes at most two writable entries, `set_vec_len` fills the first segment first then allocates the second.

After decomposing the first buffer, a guard holds its token; if the second decomposition panics, the guard restores the first, leaking nothing and releasing nothing twice.

### Local Ownership

`LocalBuf` and `LocalBufMut` belong to a single core; the reference count lives in a `Cell<u32>`, and the types are neither `Send` nor `Sync`.

`LocalBuf` has three storage modes: payloads no larger than `INLINE_CAP` (23 bytes) are stored inline in the value; static payloads borrow `&'static [u8]`; larger payloads go into shared blocks. Shared blocks have two kinds of headers: normal blocks place the 16-byte `RcShared` and payload in the same allocation; the detached header `DetachedShared` is allocated separately and points to an exactly-sized raw block. Only `LocalBuf` implements `Clone`: inline payloads are copied byte by byte, static payloads are shared, and shared blocks increment the count by one.

`LocalBuf` implements `Deref<Target = [u8]>` and `AsRef<[u8]>`; `LocalBufMut` additionally implements `DerefMut` and `AsMut<[u8]>`.

- `INLINE_CAP`: the upper limit for inline payloads, a constant of 23.
- `new` / `from_static`: empty values do not allocate; static payloads are not copied.
- `copy_from_slice`: copies the payload into an inline value or a plain shared block.
- `from_vec`: payloads up to `INLINE_CAP` are copied inline; larger payloads directly take over the `Vec`'s heap allocation with no copy or reallocation; empty vectors are handled as a plain copy and self-freed.
- `len` / `is_empty` / `as_slice`: visible bytes.
- `slice`: inline payloads are copied into a new inline value; static and shared blocks are zero-copy shared, with the shared block incrementing the count first then advancing the pointer.
- `split_to` / `split_off`: splits visible bytes at the given position into two; shared blocks only increment the reference count and move the pointer, inline payloads are copied in place.
- `try_into_mut`: succeeds only when the payload is a plain shared block or a detached-header block and `ref_cnt == 1`; inline, static, other-owners-still-present, and pooled blocks are returned as-is. A detached-header block detaches the header simultaneously, restoring a headerless writable buffer at the original base address and capacity. On success, if `len > 0`, everything from `ptr` to the block tail is writable; if `len == 0`, the prefix is reclaimed directly.

`LocalBuf`'s `IoBuf::into_raw` promotes non-empty inline payloads to a shared block first, so moving the token does not invalidate the address handed to the kernel; empty inline returns a dangling address with zero length. The token `LocalRaw` holds the entire original value; `from_raw` simply takes it back.

`LocalBufMut` has no inline path and does not implement `Clone`: `with_cap` directly allocates a headerless raw block of exactly `cap` bytes when `cap > 0`, with no header at all, so a 4 KiB request hits the allocator's 4 KiB size class precisely; `cap == 0` does not allocate, same as `new`. Exclusive drop frees the raw block directly.

- `new` / `with_cap` / `with_shared_cap`: create an empty value, allocate a raw block of exactly `cap` bytes, or allocate the shared header and payload at once for direct handover by a subsequent `freeze`.
- First enforce the protocol's frame-length limit, then use `try_with_cap` or `try_with_shared_cap`. If the capacity cannot be represented, `BufError::CapOverflow` is returned. For a shared block, the payload length must fit in `u32`, and the combined size of header and payload must also satisfy memory layout constraints. Memory allocation failures are still handled by the global allocator.
- `len` / `cap` / `is_empty` / `remaining_mut`: visible length, capacity, emptiness check, and remaining writable space.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: read/write and length adjustment of visible bytes; `set_len` is `unsafe`.
- `clear`: hides all bytes and, when it is the sole owner, counts the prefix freed at the block head back into capacity; a detached-header block detaches the header simultaneously, restoring the headerless state.
- `reserve`: does not allocate if remaining capacity suffices; if it is the sole owner and the whole block is large enough, moves the prefix back to the block head and reclaims it; otherwise allocates a new raw block with capacity equal to the maximum of `len + additional`, `GROW_MIN` (64), and twice the old capacity, then copies the prefix.
- `put_slice` / `put_u8`: ensures space then appends.
- `split_to_frozen` / `freeze`: freezes the first `at` bytes or the entire range into a read-only `LocalBuf`, sharing the same block as the mutable value with non-overlapping ranges; a headerless block gets a detached header attached on first sharing, and `freeze` switches to an inline copy and frees the raw block for payloads up to `INLINE_CAP`.

`LocalMutRaw` is the token handed to the kernel; `LocalBufMut`'s `into_raw` passes the visible prefix, `into_raw_mut` passes the entire capacity.

### Page Size and Alignment

`ALIGN_4K` (4096) is merely the minimum alignment for direct I/O, not the kernel base page: Apple Silicon uses a 16 KiB base page, and some arm64 Linux kernels use 64 KiB. `PageArena` mapping lengths, `discard_range` reclamation spans, and backend `F_NOCACHE`/direct-write offsets must all be computed against the base page.

- `page_byte`: the current process's base page size, resolved via `sysconf(_SC_PAGESIZE)` on Unix; cached once with `OnceLock` under `feature = "std"`, queried on every call under `no_std + alloc` (no `OnceLock`); falls back to `ALIGN_4K` on Windows, Miri, and bare-metal.
- `io_align`: `ALIGN_4K.max(page_byte())`; both direct I/O and descriptor-level uncached transfers use this granularity uniformly.
- `page_round_up` / `page_round_down`: rounds a length up/down to a whole base page; overflow on rounding up saturates to `usize::MAX`, and allocation attempts are still rejected by layout checks.
- `PageArena`: `try_new` rounds capacity up to a whole base page, so `len` is always a multiple of the base page; `discard_range` shrinks inward only to whole base pages, so cross-page ranges never clobber still-live sub-page data.

### Page Block Pool

`SizeClass` is five tiers of block sizes; `CLASS_CNT` is 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` is 1, 2, 4, 16, and 64 KB respectively.
- `block_per_arena`: the first three tiers have 64 blocks per arena, `K16` has 32, `K64` has 16.
- `arena_byte_len`: block size times block count, always a multiple of 4 KB.
- `for_size`: the smallest tier that can accommodate the size; returns `None` for zero or sizes exceeding 64 KB.

`PoolCfg` describes the reclamation policy; `new` does not retain arenas by default, reclaiming only after two consecutive idle ticks.

- `with_min_keep_arena` / `min_keep_arena`: minimum number of idle arenas to retain per tier.
- `with_idle_tick_min` / `idle_tick_min`: number of consecutive idle ticks before reclamation is allowed.

`BufPool` holds five slab regions per core, each slab region mapped directly from the kernel, with block state packed into a `u64` bitmap: the free bits of the first 64 slab regions are inline in the bucket, and additional ones go into a supplementary bitmap. Allocation and deallocation are inline hot paths; on deallocation, the free bit is written only when a slab region transitions from fully occupied to having a free block—otherwise the bitmap is untouched. Bucket state lives in an `UnsafeCell`; each operation takes an exclusive borrow once within the same call and drops it immediately, so no borrow conflicts arise and no `RefCell` runtime checks are paid. `handle_cnt` is placed as the first struct field, sharing the first cache line with the `Rc` count and the first bucket's hot fields; the deallocation path reads it first before deciding whether to touch free-list state.

- `new` / `with_cfg` / `cfg`: creates the pool and reads or sets the policy.
- `alloc` / `alloc_for`: borrows a block of a specified tier or the smallest tier that fits; the latter returns `None` for zero or oversized inputs.
- `trim_idle_rss`: takes a monotonic nanosecond reading, estimates the high-water mark via an integer exponentially weighted moving average, unmaps idle page-block regions or discards resident pages in place, releases cached frozen headers, and returns the number of reclaims.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: live block count for a single tier or all tiers, mapped page block regions, and mapped byte count.
- Cloning only increments the handle count; when the last handle is dropped, fully idle arenas are immediately unmapped, while busy arenas are released when their last block is returned.
- `PoolInner` implements `ReclaimHook`, and `BufPool`'s `on_reclaim` forwards to `trim_idle_rss`; the criterion for `has_reclaim` is consistent with the steady-state margin of `trim_idle_rss`. Page block regions that are retained in steady state and have already discarded resident pages are not considered reclaimable, allowing the idle loop to sleep for extended periods.
- `reclaim_weak`: returns a `Weak<dyn ReclaimHook>` bound to the shared pool state. The hook lives as long as the page-block arena; registering the reclaim hook on the driver no longer requires holding an extra `Rc<BufPool>` that exists solely for the `Weak`.

`PooledBuf` is a borrowed writable block; drop, freeze, or token release all return the block to the arena.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: visible length, block size, tier, and length adjustment.
- `as_slice` / `as_mut_slice` / `set_len`: visible bytes and `unsafe` length adjustment.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: uninitialized views of the entire block and the address of its first byte, unaffected by `len` truncation; callers that preserve headroom/tailroom can directly address any offset even when `len` is zero, without needing to cache the base address themselves. `as_uninit_mut` is an `unsafe` method, and callers must keep the visible prefix initialized.
- `open_mut`: Extends the visible length to `offset + need` on demand and returns a mutable slice, skipping redundant zeroing of fully-initialized blocks; only zeroes the unwritten tail region on demand when block semantics have previously been corrupted through an uninitialized view.
- `freeze`: freezes the visible bytes into a `LocalBuf`, swapping the header for a block header with a custom drop callback; the header is pulled from the pool's cache and returned and re-cached when the last view is destructed, so steady-state freeze and release both perform zero allocation. Even after all pool handles are released, blocks still return to the correct page-block region; empty values are returned directly.
- Implements `IoBuf`, `IoBufMut`, and `SetLen`; the token `PooledRaw` holds the entire block.

### Combinators

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt`, and `WriteAtRentExt` are auto-implemented for all corresponding streams, returning native `impl Future` without boxing.

- `read_exact`: fills `0..buf_cap()`; the first pass hands the buffer directly to the stream without wrapping in a `Slice`—returns immediately once full, and only a partial read or `Interrupted` enters the resumption loop; zero capacity succeeds directly; exceeding `u32::MAX` is rejected before submission; the source ending early reports `UnexpectedEof`, and the stream shrinking the buffer reports `InvalidData`.
- `write_all`: writes out the entire initialized prefix; the first pass similarly hands the buffer directly, returning once fully written; the receiver accepting zero bytes reports `WriteZero`.
- `write_vec_all`: writes the entire vector up to `total_len`; after a partial write, an internal cursor hides the accepted bytes and the next iteration resumes from the correct position; returns `(Result, accepted_bytes, original_vec)`, providing the written prefix on failure so the caller can decide whether a full replay is safe.
- `write_pair_all`: Submits both buffer segments in a single call via `IoPair`; if the transport layer accepts no bytes and rejects scatter-gather writes with `Unsupported`, it automatically falls back to two sequential `write_all` calls and returns both buffers unchanged.
- `read_exact_at`: sequentially reads at position `off` with `&self`, advancing the offset with progress; offset addition exceeding `u64` reports `BufError::OffsetOverflow`.
- `write_all_at`: locate and write the entire initialized prefix using `&self`, allowing concurrent writes to disjoint regions on the same handle.

On any method error, the buffer is returned alongside the error.

### Managed Copy

`copy_managed` and `copy_managed_pooled` write each window borrowed from a managed reader into the write end; the window is first copied into staging, then `consume`d to retire it, and only then is it submitted for writing, so the write does not borrow the reader's ring buffer.

- Both share the same loop: re-acquire only when the staging capacity is insufficient for the current window, otherwise reuse; the window is first raw-copied into staging with `set_len`, then retired via `consume`.
- `copy_managed`: the first round allocates a fixed 64 KB header-less `LocalBufMut` as staging.
- `copy_managed_pooled`: the first round borrows the smallest fitting block from the pool for the window size; when the window grows, at most up to `K64`; exceeding all tiers reports `InvalidInput`; the staging block comes from the pool, and on failure or cancellation it is returned directly.
- Both return the total bytes accepted by the write end; exceeding `u64` reports `InvalidData`.

The only difference between the two is the staging source: the former creates its own heap block, the latter reuses pool blocks.

### Features and Compile Gating

`std` is enabled by default; when disabled, the crate compiles as `#![no_std]` + `alloc` and is usable on bare targets such as `aarch64-unknown-none` and `x86_64-unknown-none`.

- `default = ["std"]`: preserves host behavior.
- `std`: only add the conversion for `std::io::Error`, and pass through `hio_trait/std` and `thiserror/std`.
- The `libc` dependency on Unix has its default features disabled, making `--no-default-features` `#![no_std]` builds available.

Without `std`, `BufError` can still convert to `hio_trait::IoError`; only the `std::io::Error` conversion is gated. On bare-metal targets, page-block allocation goes through the global allocator's `alloc_zeroed`, deallocation through `dealloc`, and `discard_chunk` returns `false`.

### Errors

`BufError` has three variants: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }`, and `OffsetOverflow { off, delta }`. Under `std`, conversion to `io::Error` maps uniformly to `InvalidInput`; conversion to `hio_trait::IoError` is available under any feature combination.

## Performance Benchmark Details

${ ./bench/detail.md }
