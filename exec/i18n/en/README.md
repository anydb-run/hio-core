# hio_exec

hio's single-core scheduling kernel. One OS thread owns an execution core exclusively; tasks, the ready queue, the timer wheel, and the blocking pool all belong to that thread. The scheduling hot path takes no locks and issues no atomic instructions.

It exposes three things to the upper layers: create and wake tasks, wake tasks by deadline, and hand blocking calls off to off-core threads. Completion events are fed in by the caller's driver, so the same kernel can run on a real platform driver or on a pure in-memory deterministic test backend.

## Performance Benchmark

${ ./bench.md }

## Core Features

- Biased reference counting: the 56-byte task header uses a plain counter on the owner thread; only cross-core cloned wakers take the remote count. Local wake, clone, and release are all ordinary reads and writes.
- Paged task slots: five size classes from 128 to 2048 bytes are carved out of 16 KiB pages on 16-byte alignment. Each core caches free blocks; the spawn and completion hot paths issue no atomic instructions, and addresses remain stable for the lifetime of a task. When all blocks in a page are returned, the page is handed directly back to the global allocator. A size class unused for one consecutive 1 Hz tick also flushes its cached blocks back to the page, so idle cores do not pin memory indefinitely. Futures whose alignment requirement exceeds 16 bytes fall back to standalone heap allocation.
- Zero-atomic root wakeup: the `block_on` root future's waker stores its reference count and wakeup bit in plain (non-atomic) memory owned by the owner thread; local wake, clone, and drop all issue no atomic instructions. Only when the waker is cloned onto another thread is it promoted to a strong reference that notifies the loop via an atomic field. Cross-core wakeups are dispatched through a lock-free hook slot—no lock is taken per wakeup. On shutdown, in-flight cross-core signals are drained first; remaining local references are then converted to a strong-ref count, and any late waker is reclaimed by the last thread to drop it.
- Single-entry loop: the executor enters context exactly once per round. Wake tickets, time advancement, and task driving all share that single entered state. A round with no timers lazily samples the reclaim clock on a 64-round tick; idle or purely local loops no longer call the clock every round.
- Remote-wakeup-driven adaptive spinning: the park budget is reset to `SHORT_SPIN_CNT` only when a ticket genuinely crosses cores back or the root future observes a remote wakeup. Each spin halves the budget if no work arrives. A purely single-core I/O loop therefore spins zero times before entering the kernel wait, yet still catches the very next wakeup when a remote producer bursts.
- Tasks carry no references: a task spawned through the core context records only the context ID, inbox pointer, and generation—saving one ref-count increment on creation and one on drop. Cross-core tickets land directly in that inbox instead of scanning a global registry. Inboxes are reused by generation; expired tickets bounce back to the sender, so a late waker cannot write into a new context.
- Zero-allocation ready queue: a 2 KB fixed ring that stays resident in L1 cache, plus a most-recently-woken slot and an intrusive overflow list that reuses task-header fields. After a burst subsides, the queue returns to its fixed footprint.
- Constant-time scheduling: The four-level, 64-slot bitmap time wheel occupies 4 KB in total. The next deadline is determined in one pass via bitmap rotation and trailing-zero counting, skipping all empty slots. A standalone `TimerSlot` is also provided, supporting in-place reload and cancellation. `with_tick_ns` can change the tick interval to 250 µs or 500 µs; the four-level, 64-slot layout and 4 KB footprint remain unchanged, while the total duration representable by a full rotation shrinks as the tick interval shrinks. Sub-tick deadlines take a precise nanosecond fast path: when not yet due, the linked list is left untouched; across level cascades, the entire expired linked list is redistributed in bulk, with FIFO order preserved within the same slot. Batch cancellation performs a single recalculation only after removing the current minimum, avoiding per-element rescans.
- Lazy wall clock and post-wake hooks: `now_ns` / `now_ms` read the monotonic clock cached by the executor each round; `wall_clock_us` / `wall_clock_ms` use lazy calibration to avoid high-frequency `clock_gettime` system calls. `register_wake_hook` allows connection pools or state machines to register low-overhead callbacks on a per-generation basis to fire after returning from kernel wakeups.
- Weighted group scheduling: the auxiliary scheduling group picks the best candidate by minimum scaled virtual runtime. Quota conversion now uses a precomputed fixed-point reciprocal — one multiply-add and one right shift suffices for accounting, with no integer division. Each poll is charged by wall-clock delta, a single charge capped by one collaborative slice; time the core thread is preempted by the OS is not attributed to the preempted group. True blocking inside poll likewise records only one slice, since it already monopolizes the entire core — a blocking task should have been handed to the blocking pool. Cores that have never used the auxiliary group skip the idle reset entirely.
- Idle memory reclamation: a 1 Hz reclaim hook advances with the loop, letting slab tables, buffer pools, or drivers return idle physical memory without a dedicated timer task. Hooks reside in a generation-stamped dense slot table; unregistration and liveness checks are both O(1). The tick snapshot reuses a single buffer, so no allocation occurs during steady-state operation. Free size classes in the task slot table also hang off this tick, and the next reclaim time is factored into the park ceiling only when cached blocks actually exist.
- Lazy-start blocking pool: worker threads are created only on the first blocking task and self-terminate after an idle timeout, so cores that never use blocking leave no residual threads. Results are returned through a lock-free single-value channel; the waiting side polls without taking a lock, and both cancellation and pool shutdown are surfaced as explicit errors.
- Ordered shutdown: the executor first closes the root waker, then cancels active tasks, clears the timer wheel, joins worker threads, and finally releases the driver. Late wakes only hit the already-closed signal.
- `no_std` + `alloc` dual-track: the default `std` feature provides the system clock, the blocking thread pool, and std-lib error conversion. With default features disabled, the scheduling kernel, timer wheel, and ticket inbox still compile fully. Local state is then carried by a unified slot interface; bare-metal platforms can register a "current core ID + per-core slot pointer" callback via `register_bare_tls_hook`, falling back to core 0's built-in static slot when no callback is registered.

## File Layout

- `src/lib.rs`: Package-level overview and public API re-exports.
- `src/task/`: Task header, biased reference counting, state machine, and raw task handles.
- `src/slab.rs`: Per-core size-class task slot caches, 16 KiB paged chunks, and page-level reclamation.
- `src/tls.rs`: Unified per-core state slots, host thread-locals, and bare-metal slot callbacks.
- `src/cold_mutex.rs`: Cold-path mutual exclusion: host `Mutex` or bare-metal single-byte spinlock.
- `src/portable.rs`: Panic convergence, reference-count overflow termination, and yield fallback.
- `src/waker.rs`: Dual-path wakeup tables, borrowed wakers, and cross-core ticket inboxes.
- `src/queue/`: Ready rings, overflow lists, cooperative budgets, and core contexts.
- `src/sched/`: Time-sliced cooperative preemption and weighted fair queuing (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: Timing wheel, sleep and timeout primitives, periodic timers, an in-place rearmable `TimerSlot`, a 1 Hz reclamation hook (`ReclaimSlot`), and a post-wake hook.
- `src/blocking.rs`: On-demand blocking thread pools with idle shutdown (`std` only).
- `src/blocking_job.rs`: A type-erased unit for blocking jobs, a single-value result slot, and `BlockingHandle` (`std` only).
- `src/stack.rs`: Worker-thread stack floor calculation (`worker_stack_byte`, `std` only).
- `src/exec/`: Executor loop, system clock, and shutdown ordering.
- `src/step.rs`: A nonblocking single-step driver bridge for host event loops (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs` provides the core sleep gate `CoreState` and the zero-atomic direct wake handle `TaskWakeRef`.
- `src/ui_wake.rs`: The host UI wake bridge `UiWakeBridge`, with cross-thread edge coalescing.
- `src/join.rs`: Task join handles and result extensions.
- `src/comb.rs`: Zero-allocation `join`, `try_join`, `select`, and `Either`.
- `src/error.rs`: Task failure causes.
- `examples/exec_loop.rs`: Full walkthrough: task spawning, yielding, timers, blocking, and cleanup on shutdown.

## Usage and API

```rust
//! Drive an `Executor` on a deterministic mock backend: spawn tasks,
//! cooperatively yield, await sleep / interval / timeout, offload a
//! blocking closure, mount a 1 Hz reclaim hook, and demonstrate that
//! background tasks are cancelled when the executor is dropped.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Counts reclaim ticks received.
struct TickHook {
  /// Number of ticks received.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sets a flag when the future holding it is dropped.
struct DropProbe {
  /// Flag shared with the main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demo-collected value.
struct Summary {
  /// Output of a spawned task, read via `JoinResultExt`.
  joined: u32,
  /// Output of a task spawned through the free entry point.
  nested: u32,
  /// Output of the offloaded blocking closure.
  offloaded: u32,
  /// Number of reclaim ticks received while the root future was sleeping.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // The spawned task yields three times before producing its value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // The free entry points to the context this thread entered.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // The blocking closure runs off-core and reports back via the loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // One tick per period, served by the same 4 KB timer wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // The inner sleep exceeds the deadline, so the race times out first.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A cancelled task reports cancellation instead of a return value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // After the mock clock crosses one interval, the 1 Hz hook fires.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // The background task parks here; dropping the executor cancels it.
    // The probe is captured by the future, so a task that is never polled still drops it.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

See `examples/exec_loop.rs` for a complete demo, run on the deterministic test backend.

## API

### Executor

Under `std`, `Executor<D, C = SystemClock>` is bound to the system clock by default and combines a core context with a driver; on bare metal with `not(feature = "std")`, no system clock is available, so `Executor<D, C>` must specify its clock type explicitly. A single generic implementation supports both builds, so the loop and shutdown sequence need only be written once.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: Construct using the system clock (with the default or a specified wheel tick), the driver's own clock, or an arbitrary clock, respectively; `new` and `with_tick_ns` are available only under `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: Retrieve the driver, core context, or loop wake handle, enter the context, or get the core's `CoreState` sleep edge gate.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: Spawn tasks in the default group or a specified `SchedGroup`, and set or read the scheduling group's share.
- `spawn_blocking`, `set_blocking_cfg`: Submit blocking closures and set the pool's configuration before it is created; both are available only under `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: Install or read the polling budget; `PollBudget` comprises separate budgets for cooperative tasks and user-space busy polling. `from_mode` maps `PollMode::BusyPoll` to a spin window capped at `MAX_BUSY_POLL_US` (50 µs), while other wait policies retain the interrupt budget; `set_backoff_from_profile` writes the spin and yield depths from the hardware profile into the global backoff configuration.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: Add or remove 1 Hz reclamation hooks or wake callbacks triggered after a blocking wait returns.
- `set_ui_wake`, `clear_ui_wake`: Install or uninstall `UiWakeBridge`, which coalesces remote wakeups into triggers for the host UI event loop and automatically rearms the edge latch at the start of each `poll_step`.
- `block_on`: drive the root future. Each round first drains cross-core tickets, advances the timer wheel and reclaim tick, then executes one cooperative budget; the single-core fast path goes straight to the next round while the local queue, pending tickets, or the root wakeup still has work, and only blocks when all three are empty. With no timers and the driver's `has_dirty_reclaim()` returning false, `None` is passed for an unbounded block; otherwise a bounded wait is used based on the nearest deadline. The local empty-queue check reads only the length counter, without scanning the ready ring. A round where the timer wheel has no deadlines, no reclaim hooks, and the driver is not clean skips the clock read; the reading stays at the last advanced position. Relatively-deadlined and periodic ticks mounted afterwards first refresh that reading via the clock, then resolve to absolute time. Re-entering within one's own driven future returns an error immediately.
- `poll_step`: Advance one round within the local budget without blocking, harvest I/O strictly using `Duration::ZERO` without blocking the calling thread, and return `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` so the host UI event loop can schedule the next step.
- Implements `Clock` and `LocalSpawn`; the destructor closes the signal, cancels tasks, joins worker threads, and releases the driver in a fixed order.

`SystemClock` is anchored to `Instant`; readings are monotonic nanoseconds excluding system sleep time, and it is available only under `std`. On bare metal the caller supplies its own `Clock` via `with_clock`.

### Core Context and Tasks

`CoreContext` holds the ready queue, active task table, timer wheel, cross-core ticket inbox, and blocking pool.

- `new`, `with_now_ns`: create from zero or from a given reading.
- `enter`: Enter the context until `CoreGuard` is dropped; `spawn` and `spawn_in` spawn tasks in the default group or a specified group; `set_group_share` and `group_share` write and read the group share, respectively.
- `drive_budget`, `drive_until_idle`, `drain_remote`: execute one cooperative budget, run until idle, or process only remote tickets.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: Advance and query the timeline; `next_deadline_ns` reads a cache refreshed on every mount, cancellation, and advance, so the query itself does not borrow the timing wheel.
- `next_slab_reclaim_ns`: The next 1 Hz tick for task-slot idle reclamation, returned only when cached blocks exist; returns `None` if the reading has reached `u64::MAX` and one more tick would overflow.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` are available only under `std`.

The ready queue is driven by `CoreContext::drive_budget` and `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop`, and `clear` are crate-internal layout details. `drive_budget` returns `DriveStat { polled, has_more }`. `COOP_BUDGET` is the public cooperative budget; the ring capacity, LIFO consecutive-pull limit, and fixed shape are crate-internal layout constants, not named externally.

- Free functions: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` spawn tasks in the currently entered context and query or adjust group weights.
- Cooperative yielding and preemption: `yield_now` returns `YieldNow` to yield once and hands rescheduling to the FIFO side; `maybe_yield` returns `MaybeYield` and yields only when the time slice is exhausted; `need_preempt`, `preempt_slice_ns`, and `set_preempt_slice_ns` read and configure the per-core cooperative time slice (default `DEFAULT_PREEMPT_SLICE_NS`).
- Weighted scheduling groups: `SchedGroup` (including `DEFAULT`, `from_raw`, `as_u8`, and `index`) identifies a group number, with an upper bound of `MAX_SCHED_GROUP` and a default weight of `DEFAULT_SHARE`.
- Zero-allocation combinators: `join`, `try_join`, `select`, and `Either` concurrently poll or race a fixed number of operands on the caller's stack.
- Task handles: `RawTask` provides task-level scheduling, cancellation, waking, and joining; `TaskSched` is the scheduler contract carried by a task; `TaskHdr` is a fixed 56-byte task header; `current_owner_id` returns the current thread's owner ID.

The join task that awaits `JoinHandle<T>` is enqueued on the FIFO end rather than the most-recently-woken slot: sibling tasks that just completed usually finish within the same round, so running the joiner first would only block it again. `JoinHandle<T>` implements `Future<Output = ExecResult<T>>`; under `std` that alias is `io::Result<T>`, while on bare metal it is the allocation-free `hio_trait::IoResult<T>`. `is_finished`, `cancel`, `detach`, and `abort` are provided. `JoinResultExt` adds `exec_error`, `is_cancelled`, `is_panicked`, and `unwrap_or_cancel` on the result, allowing cancellation and panics to be distinguished.

### Timers

`TimerWheel` is a four-level bitmap timer wheel; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, and `next_deadline_ns` cover mounting, cancellation, advancement, and querying. `SLOT_CNT` and `WHEEL_SPAN` are crate-internal layout constants. `NS_PER_TICK` is the public default tick interval, and `NS_PER_TICK_NZ` is its `NonZeroU64` form used by the tick constructor; `tick_ns` and `span_ns` report the running tick interval and the maximum representable duration. `WHEEL_SPAN` is always counted in ticks (2²⁴ ticks), so `span_ns = WHEEL_SPAN × tick_ns`: at the default 1 ms tick the span is roughly 4.7 hours, at 250 µs roughly 70 minutes, and at 125 µs roughly 35 minutes.

`sleep` and `sleep_until` return a `Sleep` with an embedded `TimerNode`, allocating no memory; the node is initialized in place on the first poll, so a `Timeout` whose inner future is already ready and never polled writes only the deadline descriptor without constructing a node, and `node` returns `None` before its first poll. `timeout` and `timeout_at` return `Timeout<F>`, reporting `Elapsed` on expiry; `interval` returns `Interval`, with `tick` advancing by the period and skipping backlogged beats. `Deadline` accepts an `Instant` (`std` only) or a nanosecond reading. `TimerSlot` is a reusable timer slot that supports in-place repeated `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm`, and `poll_elapsed`; re-arming to the same deadline is a no-op.

`now_ns`, `now_ms`, `try_now_ns`, and `try_now_ms` read the monotonic clock at the current context entry; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us`, and `try_set_wall_clock_us` (`std` only) read and write the lazily calibrated Unix wall clock.

`register_reclaim`, `try_register_reclaim`, and `unregister_reclaim` manage the 1 Hz reclaim hook at context entry, with a period of `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` reports the number of nodes triggered and hooks executed in a single advance. `ReclaimId` records the owning context and a generationed slot key, and is `!Send`; `ReclaimSlot` manages idempotent registration and destruction-time unregistration via RAII within its host struct. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook`, and `WakeHookId` manage low-overhead callbacks that fire immediately after a kernel block returns.

`WeakReclaim<T>` downgrades `Rc<T>` to a weak reference and registers it. The reclaim beat does not extend the owner's lifetime: each beat attempts exactly one upgrade, and once the owner has been dropped it becomes a no-op; both `is_alive` and `has_reclaim` return `false`, and the idle loop parks indefinitely on this signal. `new` wraps the owner, and `is_alive` checks aliveness directly.

Once the clock has advanced to `u64::MAX`, no next tick exists: reclaim-deadline queries return `None`, triggers are handled as having no deadline, the loop will not spin on zero timeout, and the hook will not re-execute on every round.

### Blocking Pool

The blocking pool is entirely under the `std` feature. `BlockingPool` creates its first worker thread only on the first `spawn`; threads idle longer than `idle_timeout` self-terminate.

- `new(cfg)`, `with_wake(cfg, wake)`: create the pool from the given config; the latter additionally carries a loop wake source.
- `spawn`: submit a closure and return a `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observe counts or shut the pool down.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: default cap `DEFAULT_MAX_THREAD`, default idle timeout `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` is a hook executed once per worker thread before its first task, defaulting to a no-op—platforms can use it to set energy-efficient core bindings or background QoS.
- `BlockingHandle` implements `Future<Output = io::Result<R>>`, providing `is_finished`, `cancel`, and `abort`; dropping the handle cancels the task.
- `spawn_blocking`, `try_spawn_blocking`, and `worker_stack_byte`: submit a closure to the current context, or compute the worker thread stack floor (at least 8 MiB, honoring `RUST_MIN_STACK`).

### Cross-core Waking and Errors

- `WakeDrainQueue` and `WakeReturn`: `WakeDrainQueue` is the ticket inbox on the owner-thread side, and `set_remote_wake` installs a loopback wake source; `WakeReturn` is the producer handle handed to a remote thread. Cross-core tickets land directly on the inbox pointer recorded in the task, bypassing any registry and acquiring no locks; inboxes are reused by generation, and tickets with a mismatched generation are returned to the sender unchanged. On context destruction, they are recycled back into the in-process reuse pool.
- `CoreState::try_notify` runs the passed wake callback only when it claims a sleep edge, and returns its result. If `None` is returned, re-query the state with `load`; `CORE_PENDING` means a wake is still pending.
- `TaskWakeRef` is constructed on the owning thread; neither wake nor release uses atomic instructions.
- `UiWakeBridge`: wraps a platform `UiWakeAdapter` to coalesce cross-thread wake signals, providing `new`, `adapter`, `is_armed`, and `rearm_latch`.
- `BareCoreTlsSlot` and `register_bare_tls_hook`: available only under `not(feature = "std")`, for publishing per-core static slots and callbacks on bare-metal platforms.
- `ExecError`: distinguishes task cancellation, task panic, missing executor, and executor-shutdown; under `std` it converts to `std::io::Error`, and on bare metal to `hio_trait::IoError`, with the specific cause encoded in the raw system-code field, so `JoinResultExt` can still tell cancellation apart from panic. `TaskWakeRef` remains an 8-byte zero-atomic handle, and `TaskHdr` remains 56 bytes; both are pinned by compile-time `assert_size!`.

## Performance Evaluation Details

${ ./bench/detail.md }
