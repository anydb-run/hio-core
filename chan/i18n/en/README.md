# hio_chan

hio's channel library: one lock-free queue core simultaneously provides blocking endpoints and async endpoints.

The static kind is determined when the channel is created, and endpoints can switch direction with zero copy. Waiting nodes for suspension and wakeup are fixed on a future or on the caller's stack frame, and regular send/receive does not allocate heap memory.

## Performance Benchmark

${ ./bench.md }

## Core Features

- Stack-fixed waiting nodes: `SingleWait` is inlined in the channel core, and `WaitNode` serves directly as a field of `RecvFut` and `SendFut`; async suspension and blocking suspension share the same state machine, and the wait path does not box.
- Static kind: `spsc`, `mpsc`, and `mpmc` select the queue implementation, producer and consumer cardinality, and wait registry at compile time; `Single` and `Multi` mark whether a handle can be cloned and shared across threads.
- Blocking and async endpoints interoperate: four construction combinations cover blocking send/receive, async send/receive, and hybrid send/receive; `into_async` and `into_blocking` transfer ownership of the core directly without copying data.
- One-shot channel with a single atomic read-modify-write: `oneshot05` determines core ownership via separate exit flags on the sender and receiver, and a completed round performs no atomic operation on the receiver side; `OneshotPool` reuses cores to avoid repeated allocation.
- Close broadcast: `NullQueue` carries no messages and only broadcasts that all senders have closed; `CloseHandle` is cloneable, and the receiver is woken when the last handle is released or `close` is called explicitly.
- Compact wait group: `WaitGroup` packs the wait bits, guard count, and owner count into a single 64-bit atomic word; `guard` and guard destruction each perform one atomic update; `InlineWaitGroup` can be embedded directly.
- Routing primitives: `Select` uses a bitmap to register arrival events for up to 64 channels; beyond that, overflow words are spliced in on demand. It supports both blocking and async waiting; when active slots are homogeneous, a full round scan completes within a single monomorphic function. `TypedSelect` pins the receiver type in its signature and routes through the same round-robin path as `Select` at runtime, using the type parameter only to reject heterogeneous receivers at compile time; `Multiplex` drains homogeneous channels by per-channel weight.
- Same-thread channels: `*_local_async` returns `!Send` endpoints; the compiler guarantees both ends stay on the same thread, so the core turns off all cross-core wakeup fences.
- Choose the wake-up protocol by platform and capacity: when constructing cross-thread endpoints, the protocol is determined by `barrier::light_barrier_free()` and the capacity. Linux registers an accelerated `membarrier`; on Windows, large-capacity and unbounded endpoints use an asymmetric protocol of "zero hardware fences on the hot path + a single process-level refresh on the parked side." Small-capacity endpoints (`cap <= ASYNC_SC_MAX_BOUND`, 256) and other platforms retain symmetric SC; see `shared::async_sc_bounded`.
- Optional runtime integration: with `rt` enabled, same-core wakeups are enqueued into a 0-atomic LIFO, timeouts reuse a 4KB timer wheel, and a 1Hz hook reclaims free blocks from the segmented queue.

## Feature Gates

- Default build (no features): channels, blocking and asynchronous endpoints, routing, wait groups, one-shot channels, and shutdown broadcast.
- `rt` (non-default): introduces [hio_exec](https://docs.rs/hio_exec); adds `send_timeout` and `recv_timeout` for async endpoints, as well as `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare`, and the UI wake gate.
- `spin-stats` (non-default): thread-local selector counters (`spin_stat::Stats`, `take`, and `record_*`), and forwards `hio_queue/spin-stats`. The router records slot probe counts per thread; when disabled by default, the counting overhead is zero.

The `rt` module itself is `pub(crate)` and not exposed externally; once enabled, only `TrimSpare` is re-exported from the crate root, while the UI wake gate is exported via the `ui_wake` module and `ChanUiGate`.

Async endpoints do not depend on `rt`: `send` and `recv` generate zero-boxing futures, and `send_with_timer` and `recv_with_timer` accept any timer future.

## File Layout

- `src/lib.rs`: module declarations, re-exports of endpoints and error types, and the unified `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` traits.
- `src/error.rs`: channel operation and timeout error types.
- `src/block_tx.rs`: blocking send ends `Tx`, `MTx`, and `WeakTx`.
- `src/block_rx.rs`: blocking receive ends `Rx`, `MRx`, `WeakRx`, and iterator views.
- `src/async_tx.rs`: async send ends `AsyncTx`, `MAsyncTx`, and the zero-boxing send future `SendFut`.
- `src/async_rx.rs`: async receive ends `AsyncRx`, `MAsyncRx`, and the zero-boxing receive future `RecvFut`.
- `src/local.rs`: same-thread endpoints `LocalTx` and `LocalRx`, and `!Send` futures `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: single-producer single-consumer constructors, and the `Ring`, `One`, `Seg` kind aliases.
- `src/mpsc.rs`: multi-producer single-consumer constructors, along with type aliases `Ring`, `One`, `Seg`, `SegFifo`, and `Null`.
- `src/mpmc.rs`: multi-producer multi-consumer constructors, along with type aliases `Ring`, `One`, `Seg`, `SegFifo`, and `Null`.
- `src/flavor.rs`: static kind definitions for `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: the `ChanShared` core, with 128-byte cache lines isolating the queue from cold reference counts.
- `src/wait/`: Wait registry `WaitReg`, blocking node `BlockNode`, async node `WaitNode` that can be pinned to a future, and inline `SingleWait`.
- `src/wait_multi.rs`: multi-waiter registry `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken`, and `SelectRx`, including async entry points and slot implementations.
- `src/typed.rs`: `TypedSelect` and `TypedToken`, the homogeneous type shell for `Select`, pin the receiver at compile time via the type parameter.
- `src/sel_state.rs`: the lock-free arrival bitmap and wait state shared by `Select` and `Multiplex`.
- `src/mux.rs`: weighted bulk draining `Multiplex`, `Mux`, and `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: one-shot channels `OneshotTx`, `OneshotRx`, and the core pool `OneshotPool`.
- `src/null.rs`: zero-buffer close broadcast queue `NullQueue` and `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup`, and `WaitGuard`.
- `src/stream.rs`: timing race helpers and reusable `AsyncStream`, `AsyncSink` polling state.
- `src/rt.rs`: Private module under the `rt` feature, providing `TrimSpare` and idle-block reclamation hooks; only `TrimSpare` is re-exported from the crate root.
- `src/ui_wake.rs` provides the `ChanUiGate` UI wake-up gate under the `rt` feature. A successful `try_signal` commits the wake for this frame. Notify the UI only when it returns true.
- `src/spin_stat.rs`: the thread-local selector counting module under the `spin-stats` feature (`Stats`, `take`, and `record_*`).
- `examples/basic.rs`: a complete demonstration of blocking select routing and blocking-to-async conversion.
- `examples/typed_select.rs`: a blocking select routing demonstration for same-type channels with `TypedSelect`.
- `examples/mem_audit.rs`: measures the resident memory of idle channels, reporting allocation events for three items: after construction, after a single send, and after draining.

## Usage and Interfaces

The following complete example corresponds to `examples/basic.rs`:

```rust
//! Demonstrates hio_chan mixing blocking and async, Select routing, and rt timeouts.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. Blocking MPSC and multi-channel Select across OS threads.
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. Blocking producer -> async hio_exec receiver, with a 4KB timer wheel timeout.
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

The demo outputs two lines: `blocking select received: ["alpha", "beta"]` (the order depends on the order of the two producer threads) and `hybrid async value: 42`. The second part requires the `rt` feature to be enabled.

### Constructors

`hio_chan::spsc`, `mpsc`, and `mpmc` each export the following functions:

- `bounded_block(cap)`: bounded ring, blocking send end and blocking receive end.
- `bounded_async(cap)`: bounded ring, async send end and async receive end.
- `bounded_block_async(cap)`: bounded ring, blocking send end and async receive end.
- `bounded_async_block(cap)`: bounded ring, async send end and blocking receive end.
- `one_block()`, `one_async()`: handoff queue with capacity 1.
- `unbounded_block()`, `unbounded_async()`: unbounded segmented queue.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: global first-in-first-out variants of the unbounded segmented queue (`SegFifo`), guaranteeing receive order by ticket number across all producers and also after a handle moves across threads, at the cost of multiple producers sharing a single ticket row. Provided by both `mpmc` and `mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: same-thread channels for `spsc` and `mpsc`, returning `LocalTx` and `LocalRx`.
- `mpsc` and `mpmc` additionally have `null_block()`, `null_async()`: close broadcast channels, returning `CloseHandle` and the receive end.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)`, and `new::<F, S, R>()`: Construct endpoints from a custom `Flavor`; `build_sc` enforces the wake protocols on both ends.

Constructors return endpoint-pair aliases: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>`, and `AsyncBlockPair<F>`; `spsc` and `mpsc` additionally offer a same-thread `LocalPair<F>`.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` and `mpsc::unbounded_local_async()`'s `Seg` are unbounded queues sharded by producer thread: sends within the same producer thread are strictly FIFO, with no ordering guarantee between different producers. Sharding is based on the thread rather than the send handle, so after moving an `MTx`, `MAsyncTx` handle to another thread, that handle's own earlier messages may be received later than messages sent by the new thread. When single-handle ordering must be preserved across thread moves, pin that handle to one thread for sending or synchronize sends yourself.

When global ordering is required, use `mpsc::unbounded_block_fifo()` or `mpsc::unbounded_async_fifo()` (`SegFifo`): it keeps a single ticket chain, so the receiver sees messages from all producers in send order, and handle moves across threads do not reorder them; the cost is that every message from multiple producers contends for the same ticket cache line, and throughput drops as the number of producers grows. Use the default `Seg` when throughput is the priority and only intra-thread ordering matters.

`mpmc::unbounded_block()`, `mpmc::unbounded_async()`'s `Seg` is likewise sharded by producer thread: 16 independent `MpmcSeg` lanes each handle multiple producers and multiple consumers, and consumers scan lanes round-robin. FIFO within the same producer thread, unordered across different producers; the impact of moving handles across threads is the same as with `mpsc`. When single-handle cross-thread ordering or global ticket ordering is required, switch to `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), which returns to a single `tail`/`head` chain, at the cost of all threads contending on the same ticket row.

The 16 lanes of both default `Seg` are installed on demand, each caching only 1/2 spare blocks; an empty channel has a resident footprint of about 1.2 KB (MPSC) and 0.9 KB (MPMC), and the single-lane `SegFifo` about 2.0 KB and 1.4 KB (with a `u64` payload). Unused lanes do not allocate message blocks; each producer lane installs its shell and allocates its first block only on its first send (with `u64`, the shell is 512 bytes and the block is 2072/1024 bytes); consumers scan via the `used` bitmap, so even a single producer landing on a high-numbered lane probes only one lane. Prefer `Ring` or `SegFifo` when there are many channels and few sending threads.

### Blocking Endpoints

`Tx` and `MTx` provide `try_send`, `send`, `send_timeout`, `send_batch`, and `send_batch_vec`; `Rx` and `MRx` provide `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, and `iter`.

Both ends have `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` for querying state, and `into_async` to convert to an async endpoint. `MTx` and `MRx`'s `downgrade` yields `WeakTx`, `WeakRx`; weak handles do not extend the channel's lifetime.

### Async Endpoints

`AsyncTx`, `MAsyncTx`, `AsyncRx`, and `MAsyncRx` provide `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, and `try_recv_batch`, as well as `send_with_timer` and `recv_with_timer`. With `rt` enabled, `send_timeout`, `recv_timeout`, `bind_ui_wake`, and `register_reclaim` are additionally available. `downgrade` on `MAsyncTx` and `MAsyncRx` yields `WeakAsyncTx` and `WeakAsyncRx`; weak handles do not extend the channel's lifetime.

`AsyncTx` and `AsyncRx` use a single-wait-slot registry: `send`, `recv`, and their timed variants exclusively borrow `&mut self`, so each endpoint can have only one pending future; `MAsyncTx` and `MAsyncRx` use a multi-waiter registry, still operating on `&self`, and allow concurrent waiters.

`AsyncStream` and `AsyncSink` exclusively borrow `AsyncRx` and `AsyncTx` respectively at construction (`new(&mut rx)`, `new(&mut tx)`), retaining future state across polls so a select loop can repeatedly poll send and receive.

### Same-Thread Channels

When both ends are used on the same thread, the wakeup protocol's fences are pure cost. Constructors such as `spsc::bounded_local_async`, `mpsc::bounded_local_async` return `LocalTx`, `LocalRx`, whose `PhantomData<Rc<()>>` makes the endpoints and the futures produced by `send`, `recv` all `!Send`; the compiler rejects cross-thread moves, and the core accordingly skips `sc_fence`, `light_barrier`, and the parking-side fence.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Within the same thread, non-blocking send/receive can be used directly; when alternating, it never suspends.
tx.try_send(1).expect("there is a free slot");
assert_eq!(rx.try_recv().expect("already enqueued"), 1);

// When the ring is full, the send future registers a wakeup calibre and waits for the same-thread peer to dequeue.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` provides `try_send`, `send`, `try_send_batch`, and state queries; `LocalRx` provides `try_recv`, `recv`, `try_recv_batch`, and state queries. `mpsc`'s `LocalTx` can be `clone`d within the same thread; `spsc`'s is not cloneable.

Same-thread endpoints do not provide blocking send/receive, `into_blocking`, weak handles, `Select` registration, or `register_reclaim`: these interfaces would hand the core to another thread or introduce a cross-thread boundary, conflicting with the fence-free premise.

### Wakeup Protocol

Cross-thread endpoints have two routes with closed Dekker edges; at construction time, pick one based on platform and capacity (`shared::async_sc` / `shared::async_sc_bounded`; blocking and async endpoints follow the same rule, and only mixed construction pins the blocking endpoint to the asymmetric one):

- Asymmetric: on the hot path the producer only performs `light_barrier`; when Linux registers `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (or on Windows), it is a `compiler_fence`, i.e. zero hardware fences per message; the parking side pays one process-level `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Symmetric SC: both ends each execute one `fence(SeqCst)` between publish and probe, about 7.5 ns per message, but parking does not require a process-level refresh.

The asymmetric scheme saves two fences per message; the cost is only paid on an actual park. At low parking rates it is faster (throughput scenarios: -25% to -44%), but under heavy parking it is 1.5–1.6× slower (the capacity-1 ping-pong shape). The default for bounded endpoints is therefore: `cap <= ASYNC_SC_MAX_BOUND` (256) uses SC, while `cap > 256` and unbounded endpoints use the platform-default asymmetric protocol; `Multiplex` picks its side per stream based on its own capacity. `chan/rt_*_park` scenarios carry `_asym` comparison rows, `chan/rt_*_b100` scenarios carry `_sc` comparison rows, and `./tool/benchGuard.js` guards both ends of this rule using their median ratios.

### Select Routing

`Select::new(mode)` creates a selector; `add` returns `Result<usize, SelectError>`, carrying the slot index on success; `remove` unregisters a channel, and `active_cnt` reports the count of registered channels. The same receiver occupies at most one slot within a selector; a single-waiter (SPSC/MPSC) receiver can be bound to only one selector at a time. Violating either constraint returns `SelectError::AlreadySelected`, leaving the existing binding unchanged. A multi-waiter (MPMC) receiver may be shared across multiple selectors. A selector registers at most `sel_state::SLOT_CAP` slots; exceeding this limit causes `add` to return `SelectError::Full`. A rejected `add` does not alter the readiness bitmap, and registration cost is independent of the number of already-registered channels.

Blocking waits use `try_select`, `select`, `select_timeout`; async waits use `select_async`, `select_with_timer`, and `select_timeout_async` reuses the timer wheel under `rt`. `SelectMode`'s `Rr`, `Rand`, `Bias` determine the scanning order when multiple channels are ready at the same time.

`SelectToken::slot_idx` reads out the slot number, `recv` takes the message from the corresponding receive end; if a token is dropped without being consumed, it releases the reserved slot.

`state` returns the `sel_state::SelState` shared by the selector and all channels; other threads can use it to observe the waiting state (`is_waiting_sc`), since the selector itself is not cross-thread.

When multiple receivers share the same type, you can use `TypedSelect`: it pins the receiver type in its signature, and at runtime is simply a `Select` using `SelectMode::Rr`—slots, bitmaps, same-type scanning, and the wake protocol are all identical. The type parameter only rejects heterogeneous receivers at compile time. The interface is the same as `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; under `rt`, also `select_timeout_async`. `TypedToken::slot_idx` yields the slot, and `recv(&R)` retrieves the message.

The following demonstration corresponds to `examples/typed_select.rs`:

```rust
//! Demonstrates using the type-fixed `TypedSelect` on channels of the same type.

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` creates a homogeneous multi-stream multiplexer; `bounded_tx`, `bounded_tx_with_weight` attach a send end and return `MTx`. Blocking draining uses `try_recv`, `recv`, `recv_timeout`; async draining uses `recv_async`, `recv_with_timer`, and `recv_timeout_async` reuses the timer wheel under `rt`. Each channel drains at most `weight` messages per round, and `DEFAULT_WEIGHT` is 128.

### One-Shot Channels

`oneshot::channel()` returns `(OneshotTx, OneshotRx)`. The sender's `send(self, val)` may be called only once; the receiver blocks on reads via `try_recv`, `recv`, or `recv_timeout`, or can be used directly as a `Future` or await asynchronously via `recv_with_timer`. With `rt` enabled, `recv_timeout_async` and `bind_ui_wake` are also available.

`OneshotPool::new(cap)` caches at most `cap` cores; `channel()` takes one and returns it when done, and subsequent requests preferentially reuse cached cores.

### Close Broadcast

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` return `CloseHandle` and the receive end.

`CloseHandle` is clonable; `tx_cnt` returns the remaining handle count, and `close` explicitly consumes the current handle. `is_closed` on a sender handle reports whether all receivers have been dropped. When the last handle is dropped, the receiver's `recv` returns a closed error.

### Wait Group

`WaitGroup::new`, `with_data`, and `with_threshold` create wait groups; `guard` derives a `WaitGuard` that decrements the count on drop. `set_threshold` dynamically adjusts the wake threshold. `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, and `wait_async` query and wait; with `rt` enabled, `bind_ui_wake` is also available.

`InlineWaitGroup` takes the threshold as a const generic and provides `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; it can itself be embedded in a struct.

### Memory Measurement

`examples/mem_audit.rs` installs a counting allocator and prints three precise heap allocation events for each channel kind: after construction, after a single message send, and the spare blocks still held after draining.

```sh
cargo run -p hio_chan --example mem_audit
```

The inline part is additionally printed separately with `size_of`. Bounded rings and message blocks are dominated by the heap part, while handles and sharded lane arrays are dominated by the inline part.

### Unified Operations and Errors

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` let generic code handle same-kind endpoints uniformly.

Errors are distinguished by operation: `TrySendErr` has `Full`, `Closed`; `SendErr` indicates all receive ends are closed; `SendTimeoutErr` has `Timeout`, `Closed`; `TryRecvErr` has `Empty`, `Closed`; `RecvErr` indicates all send ends are closed; `RecvTimeoutErr` has `Timeout`, `Closed`. All send-failure errors can retrieve the message via `into_inner`.

## Performance Benchmark Details

${ ./bench/detail.md }
