# hio_exec

hio 的单核调度内核。一个操作系统线程独占一个执行核心，任务、就绪队列、时间轮和阻塞池都归该线程所有，调度热路径不加锁，也不发原子指令。

它向上层提供三件事：创建并唤醒任务、按截止时间唤醒任务、把阻塞调用交给核外线程。完成事件由调用方的驱动送入，因此同一内核既能跑在真实平台驱动上，也能跑在纯内存的确定性测试后端上。

## 性能评测

${ ./bench.md }

## 核心特点

- 偏置引用计数：56 字节任务头在属主线程使用普通计数，只有跨核克隆的唤醒器才走远端计数，本地唤醒、克隆与释放都是普通读写。
- 分页任务槽：128 至 2048 字节五档尺寸类按 16 字节对齐从 16 KiB 页切块，每核缓存空闲块，派生与完成的热路径不发原子指令，地址在任务存活期间不变；整页块全部归还时页面直接交还全局分配器，连续一个 1 Hz 节拍未被使用的尺寸类也把缓存块刷回页，空闲核心因此不会长期握住内存。对齐需求超过 16 字节的 future 回退到独立堆分配。
- 零原子根唤醒：`block_on` 根 future 的唤醒器把引用计数与唤醒位放在属主线程的普通单元里，本地唤醒、克隆与释放都不发原子指令；只有克隆到其他线程的唤醒器才升级为强引用并经原子字段通知循环。跨核唤醒经一个无锁钩子槽位发出，不再为每次唤醒加锁；关闭信号时先等待在途跨核信号退出，再把尚存的本地引用折算为强引用计数，迟到的唤醒器由最后一个释放它的线程回收。
- 单次进入循环：执行器每轮只做一次上下文进入，唤醒票据、时间推进与任务驱动复用同一个进入态；无定时器的一轮按 64 轮节拍懒采样回收时钟，空闲或纯本地循环不再每轮调用时钟。
- 远端唤醒驱动的自适应自旋：只有真正跨核回流了票据、或根 future 观察到远端唤醒时，停驻预算才重置为 `SHORT_SPIN_CNT`；每次自旋若没等到工作就减半。纯单核 I/O 循环因此在内核等待前零自旋，远端生产者突发时又能抓住紧随其后的下一次唤醒。
- 任务不持引用：经核上下文派生的任务只记录上下文编号、收件箱指针与代次，生成与释放各少一次引用计数；跨核票据直接落到该收件箱，不再扫描全局注册表。收件箱按代次复用，过期的票据返回发送方，因此迟到的唤醒器不会写进新上下文。
- 零分配就绪队列：2 KB 固定环常驻一级缓存，另有一个最近唤醒槽和一条复用任务头字段的侵入式溢出链表，洪峰退去后队列回到固定占用。
- 常量时间定时：四级 64 槽位图时间轮共占 4 KB，下一截止时间由位图旋转与尾零计数一次求出，空槽全部跳过；另提供可原地重装与取消的独立 `TimerSlot`。`with_tick_ns` 可把刻度改到 250 µs 或 500 µs，四级 64 槽布局与 4 KB 占用不变，整轮可表示时长随刻度缩短；亚刻度截止时间走精确纳秒快道，未到期时保持链表不动，跨级联时整条到期链表批量重新分布，同一槽内保持 FIFO。批量取消只在移走当前最小值后做一次重算，避免逐个重扫。
- 惰性墙钟与唤醒后钩子：`now_ns` / `now_ms` 读取每轮执行器缓存的单调时钟，`wall_clock_us` / `wall_clock_ms` 以惰性校准避免高频 `clock_gettime` 系统调用；`register_wake_hook` 允许连接池或状态机按代次注册内核唤醒返回后的低开销回调。
- 加权分组调度：辅助调度组按最小缩放虚拟运行时间择优，份额换算改用预计算的定点倒数，一次乘加一次右移即可计费，不再做整数除法；每次轮询按墙钟差计费，单次计费以协作切片为上界，核线程被操作系统抢占的时间不会记进被抢占组；poll 内真阻塞同样只记一个切片，因为它已独占整核，阻塞任务本应交给阻塞池；从未使用辅助组的核心完全跳过空闲复位。
- 空闲内存回收：1 Hz 回收钩子随循环推进，槽表、缓冲池或驱动可以借此归还空闲物理内存，无需专用定时任务；钩子存放在带代次的稠密槽表中，注销与查活都是常数时间，节拍快照复用同一缓冲，稳定运行时不再分配；任务槽表的空闲尺寸类也挂在这条节拍上，且只在确有缓存块时才把下一次回收时间纳入停驻上限。
- 懒启动阻塞池：首个阻塞任务才创建工作线程，空闲超时后线程自行退出，未使用阻塞能力的核心不残留线程；结果经无锁单值通道交回，等待方轮询时不加锁，取消与池关闭都折算成明确的错误。
- 有序关闭：执行器先关闭根唤醒，再取消活动任务、清空时间轮、汇合工作线程，最后才释放驱动，迟到的唤醒只会命中已关闭的信号。
- `no_std` + `alloc` 双轨：默认 `std` 特性提供系统时钟、阻塞线程池与标准库错误转换；关闭默认特性后，调度内核、时间轮与票据收件箱完整编译，局部状态改由一份统一槽位接口承载，裸机平台可用 `register_bare_tls_hook` 注册“当前核编号 + 每核槽指针”回调，未注册时回落到核 0 的内建静态槽。

## 文件布局

- `src/lib.rs`：包级概述与公开接口导出。
- `src/task/`：任务头、偏置引用计数、状态机与原始任务句柄。
- `src/slab.rs`：每核尺寸类任务槽缓存、16 KiB 分页切块与页级回收。
- `src/tls.rs`：核局部状态统一槽位、宿主线程局部与裸机槽位回调。
- `src/cold_mutex.rs`：冷路径互斥：宿主 `Mutex` 或裸机单字节自旋锁。
- `src/portable.rs`：恐慌收敛、引用计数溢出终止与让出回退。
- `src/waker.rs`：双路径唤醒表、借用唤醒器与跨核票据收件箱。
- `src/queue/`：就绪环、溢出链表、协作预算与核上下文。
- `src/sched/`：时间片协作抢占与加权公平队列（`SchedGroup`、`maybe_yield`、`need_preempt`）。
- `src/timer/`：时间轮、睡眠与超时原语、周期定时、可原地重装的 `TimerSlot`、1 Hz 回收钩子（`ReclaimSlot`）与唤醒后钩子。
- `src/blocking.rs`：按需创建、空闲退出的阻塞线程池（仅 `std`）。
- `src/blocking_job.rs`：阻塞任务类型擦除单元、结果单值槽与 `BlockingHandle`（仅 `std`）。
- `src/stack.rs`：工作线程栈底线计算（`worker_stack_byte`，仅 `std`）。
- `src/exec/`：执行器循环、系统时钟与关闭顺序。
- `src/step.rs`：面向宿主事件循环的非阻塞单步驱动桥（`Executor::poll_step`、`StepOutcome`）。
- `src/fast_wake.rs` 提供核睡眠门控 `CoreState` 与零原子直连唤醒句柄 `TaskWakeRef`。
- `src/ui_wake.rs`：跨线程边沿合并的宿主 UI 唤醒桥 `UiWakeBridge`。
- `src/join.rs`：任务连接句柄与结果扩展。
- `src/comb.rs`：零分配的 `join`、`try_join`、`select` 与 `Either`。
- `src/error.rs`：任务失败原因。
- `examples/exec_loop.rs`：完整演示：派生任务、让出、定时、阻塞与关闭时清理。

## 使用与接口

```rust
//! 在确定性 mock 后端上驱动一个 `Executor`：派生任务、
//! 协作让出，等待 sleep、interval 与 timeout，卸载一个
//! 阻塞闭包，挂载 1 Hz 回收钩子，并演示执行器析构时
//! 后台任务被取消。

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// 统计收到的回收节拍次数。
struct TickHook {
  /// 收到的节拍数。
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// 持有它的 future 被丢弃时置位一个标志。
struct DropProbe {
  /// 与主线程共享的标志。
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// 演示收集的值。
struct Summary {
  /// 派生任务的输出，经 `JoinResultExt` 读取。
  joined: u32,
  /// 经自由入口派生的任务输出。
  nested: u32,
  /// 卸载的阻塞闭包输出。
  offloaded: u32,
  /// 根 future 睡眠期间收到的回收节拍数。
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
    // 派生任务在产出值之前让出三次。
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // 自由入口指向本线程进入的上下文。
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // 阻塞闭包在核外运行，并经循环回报结果。
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // 每个周期一个节拍，由同一个 4 KB 时间轮提供。
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // 内层 sleep 超过截止时间，因此竞速先超时。
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // 被取消的任务报告取消而非返回值。
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // 模拟时钟越过一个间隔后，1 Hz 钩子触发。
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // 后台任务停驻在此；丢弃执行器会取消它。
    // 探针被 future 捕获，因此未被轮询的任务仍会丢弃它。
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

完整演示见 `examples/exec_loop.rs`，在确定性测试后端上运行。

## 接口

### 执行器

`Executor<D, C = SystemClock>` 在 `std` 下默认绑定系统时钟，把一个核上下文与一个驱动组合在一起；裸机 `not(feature = "std")` 下没有系统时钟，因此 `Executor<D, C>` 必须显式给出时钟类型。单份泛型实现同时承载两种构建，循环与关闭顺序只写一次。

- `new`、`with_tick_ns`、`with_driver_clock`、`with_clock`、`with_clock_and_tick_ns`：分别以系统时钟（默认或指定轮刻度）、驱动自身时钟或任意时钟构造；`new` 与 `with_tick_ns` 仅在 `std` 下可用。
- `driver`、`ctx`、`local_wake`、`enter`、`core_state`：取回驱动、核上下文、循环唤醒句柄、进入上下文，或获取该核的 `CoreState` 睡眠边沿门控。
- `spawn`、`spawn_in`、`set_group_share`、`group_share`：在默认组或指定 `SchedGroup` 中派生任务，并设置或读取调度组份额。
- `spawn_blocking`、`set_blocking_cfg`：提交阻塞闭包、在池创建前设置其配置；两者仅在 `std` 下存在。
- `set_poll_budget`、`poll_budget`、`set_backoff_from_profile`：安装或读取轮询预算；`PollBudget` 分协作任务预算与用户态忙轮询预算，`from_mode` 把 `PollMode::BusyPoll` 映射为不超过 `MAX_BUSY_POLL_US`（50 µs）的自旋窗口，其余等待策略保持中断预算；`set_backoff_from_profile` 将硬件画像的自旋与让出深度写入全局退避配置。
- `register_reclaim`、`unregister_reclaim`、`register_wake_hook`、`unregister_wake_hook`：增删 1 Hz 回收钩子或阻塞等待返回后触发的唤醒回调。
- `set_ui_wake`、`clear_ui_wake`：安装或卸载 `UiWakeBridge`，在远端唤醒时合并触发宿主 UI 事件循环，并在每次 `poll_step` 开始时自动重装边沿锁存。
- `block_on`：驱动根 future。每轮先清空跨核票据，推进时间轮与回收节拍，执行一轮协作预算；单核快速路径在本地队列、待处理票据或根唤醒仍有工作时直接进入下一轮，只有三者皆空才等待。无定时且驱动 `has_dirty_reclaim()` 为假时传入 `None` 无限阻塞，否则按最近截止时间有界等待。本地空队列判断只读长度计数，不扫描就绪环。时间轮无截止、无回收钩子且驱动不脏的一轮跳过读时钟，读数停在上次推进的位置；此后挂载的相对截止时间与周期节拍先用时钟刷新该读数，再解析成绝对时间。在自身驱动的 future 内重入会直接报错。
- `poll_step`：以非阻塞方式推进一轮本地预算，收割 I/O 严格使用 `Duration::ZERO` 而不阻塞调用线程，返回 `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` 供宿主 UI 事件循环安排下一次调度。
- 实现 `Clock` 与 `LocalSpawn`；析构按固定顺序关闭信号、取消任务、汇合工作线程并释放驱动。

`SystemClock` 以 `Instant` 为原点，读数为单调纳秒，排除了系统休眠时间，仅在 `std` 下提供。裸机上由调用方通过 `with_clock` 传入自己的 `Clock`。

### 核上下文与任务

`CoreContext` 持有就绪队列、活动任务表、时间轮、跨核票据收件箱和阻塞池。

- `new`、`with_now_ns`：从零或给定读数创建。
- `enter`：进入上下文直到 `CoreGuard` 析构；`spawn` 与 `spawn_in` 在默认组或指定组派生任务；`set_group_share` 与 `group_share` 读写组份额。
- `drive_budget`、`drive_until_idle`、`drain_remote`：执行一轮协作预算、跑到空闲，或只处理远端票据。
- `advance_time`、`now_ns`、`now_ms`、`next_deadline_ns`、`next_wakeup_ns`、`set_clock_anchor`：推进与查询时间线；`next_deadline_ns` 读取每次挂载、撤销与推进时刷新的缓存，查询本身不借用时间轮。
- `next_slab_reclaim_ns`：任务槽空闲回收的下一个 1 Hz 节拍，仅在有缓存块时返回；读数已到 `u64::MAX`、再加一拍溢出时返回 `None`。
- `register_reclaim`、`unregister_reclaim`、`register_wake_hook`、`unregister_wake_hook`、`set_remote_wake`、`has_active`、`has_queued`、`wake_sink`、`shutdown_active`；`wall_clock_us`、`wall_clock_ms`、`set_wall_clock_us`、`set_clock_anchor`、`set_blocking_cfg`、`spawn_blocking`、`blocking_worker_cnt`、`has_blocking_pool` 仅在 `std` 下存在。

就绪队列由 `CoreContext::drive_budget` 与 `has_queued` 驱动；`ReadyQueue`、`push_fifo`、`push_lifo`、`pop` 与 `clear` 是 crate 内布局细节。`drive_budget` 返回 `DriveStat { polled, has_more }`。`COOP_BUDGET` 是公开的协作预算；环形容量、LIFO 连取上限与固定形状均为 crate 内布局常量，不由外部命名。

- 自由入口：`spawn_local`、`try_spawn_local`、`spawn_local_in`、`try_spawn_local_in`、`sched_group`、`set_group_share`、`try_set_group_share`、`group_share`、`try_group_share` 面向当前进入的上下文派发任务与查询或调整组权重。
- 协作让出与抢占：`yield_now` 返回 `YieldNow` 让出一次并把重排交给 FIFO 端；`maybe_yield` 返回 `MaybeYield`，仅在时间片耗尽时让出；`need_preempt`、`preempt_slice_ns` 与 `set_preempt_slice_ns` 读取与配置每核协作时间片（默认 `DEFAULT_PREEMPT_SLICE_NS`）。
- 加权调度组：`SchedGroup`（含 `DEFAULT`、`from_raw`、`as_u8`、`index`）标识组编号，上限为 `MAX_SCHED_GROUP`，默认权重为 `DEFAULT_SHARE`。
- 零分配组合子：`join`、`try_join`、`select` 与 `Either` 在调用方栈上固定操作数并发轮询或竞速。
- 任务句柄：`RawTask` 提供任务级调度、取消、唤醒与连接；`TaskSched` 是任务携带的调度器契约，`TaskHdr` 是固定 56 字节的任务头，`current_owner_id` 返回当前线程的属主编号。

等待 `JoinHandle<T>` 的汇合任务由完成通知排到 FIFO 端而不是最近唤醒槽：刚完成任务的同级任务通常会在同一轮结束，先跑汇合方只会让它再次阻塞。`JoinHandle<T>` 实现 `Future<Output = ExecResult<T>>`，`std` 下该别名就是 `io::Result<T>`，裸机下为分配无关的 `hio_trait::IoResult<T>`；提供 `is_finished`、`cancel`、`detach` 与 `abort`。`JoinResultExt` 在结果上提供 `exec_error`、`is_cancelled`、`is_panicked` 与 `unwrap_or_cancel`，让取消与恐慌可以区分处理。

### 定时

`TimerWheel` 是四级位图时间轮，`new`、`with_tick_ns`、`arm`、`disarm`、`advance_into`、`clear`、`next_deadline_ns` 覆盖挂载、撤销、推进与查询；`SLOT_CNT` 与 `WHEEL_SPAN` 是 crate 内布局常量，`NS_PER_TICK` 是公开的默认刻度，`NS_PER_TICK_NZ` 是其供刻度构造器使用的 `NonZeroU64` 形式；`tick_ns` 与 `span_ns` 报告运行时刻度与可表示的最长时长。`WHEEL_SPAN` 始终以刻度计数（2²⁴ 拍），因此 `span_ns = WHEEL_SPAN × tick_ns`：默认 1 ms 约 4.7 小时，250 µs 约 70 分钟，125 µs 约 35 分钟。

`sleep` 与 `sleep_until` 返回内嵌 `TimerNode` 的 `Sleep`，不分配内存；节点在首次轮询时就地初始化，因此内层 future 已就绪、从不轮询的 `Timeout` 只写入截止时间描述，不构建节点，`node` 在其首次轮询前返回 `None`。`timeout` 与 `timeout_at` 返回 `Timeout<F>`，超时报告 `Elapsed`；`interval` 返回 `Interval`，`tick` 按周期推进并跳过积压的节拍。`Deadline` 接受 `Instant`（仅 `std`）或纳秒读数。`TimerSlot` 是可原地反复 `arm`、`arm_after`、`rearm`、`rearm_after`、`disarm` 与 `poll_elapsed` 的可复用定时器槽位，重装到同一截止时间时为空操作。

`now_ns`、`now_ms`、`try_now_ns` 与 `try_now_ms` 读取当前进入上下文的单调时钟；`wall_clock_us`、`wall_clock_ms`、`try_wall_clock_us`、`try_wall_clock_ms`、`set_wall_clock_us` 与 `try_set_wall_clock_us`（仅 `std`）读写惰性校准的 Unix 墙钟。

`register_reclaim`、`try_register_reclaim` 与 `unregister_reclaim` 管理进入上下文的 1 Hz 回收钩子，周期为 `RECLAIM_INTERVAL_NS`；`TimerStat { fired, reclaimed }` 汇报一次推进中触发的节点数与执行的钩子数。`ReclaimId` 记录属主上下文与带代际的槽位键，且为 `!Send`；`ReclaimSlot` 在宿主结构体中以 RAII 管理幂等注册与析构注销。`register_wake_hook`、`try_register_wake_hook`、`unregister_wake_hook` 与 `WakeHookId` 管理内核阻塞返回后立即执行的低开销回调。

`WeakReclaim<T>` 把 `Rc<T>` 降为弱引用后注册，回收节拍不会延长属主寿命：每拍只尝试升级一次，属主已释放时成为空操作，`is_alive` 与 `has_reclaim` 都返回 `false`，空闲循环据此无限停驻。`new` 包装属主，`is_alive` 直接查活。

时钟推进到 `u64::MAX` 后不存在下一拍：回收截止时间查询返回 `None`，触发也按无截止处理，循环不会零超时空转，钩子也不会每轮重复执行。

### 阻塞池

阻塞池整体位于 `std` 特性下。`BlockingPool` 在首次 `spawn` 时才创建第一个工作线程，空闲超过 `idle_timeout` 的线程自行退出。

- `new(cfg)`、`with_wake(cfg, wake)`：按配置创建池，后者附带循环唤醒源。
- `spawn`：提交闭包并返回 `BlockingHandle<R>`。
- `worker_cnt`、`idle_cnt`、`pending_cnt`、`shutdown`：观察计数或关闭池。
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`：默认上限 `DEFAULT_MAX_THREAD`，默认空闲 `DEFAULT_IDLE_TIMEOUT`；`WorkerInit` 是每个工作线程在首个任务前执行一次的钩子，默认无操作，平台可用它设置能效核绑定或后台 QoS。
- `BlockingHandle` 实现 `Future<Output = io::Result<R>>`，提供 `is_finished`、`cancel` 与 `abort`，丢弃句柄即取消任务。
- `spawn_blocking`、`try_spawn_blocking` 与 `worker_stack_byte`：向当前进入的上下文提交闭包，或计算工作线程栈底线（至少 8 MiB，响应 `RUST_MIN_STACK`）。

### 跨核唤醒与错误

- `WakeDrainQueue` 与 `WakeReturn`：`WakeDrainQueue` 是属主线程侧的票据收件箱，`set_remote_wake` 安装循环唤醒源；`WakeReturn` 是交给远端线程的生产者句柄。跨核票据直接落到任务记录的收件箱指针上，不经过任何注册表也不加锁；收件箱按代次复用，代次不符的票据原样退回发送方，上下文销毁时回到进程内复用池。
- `CoreState::try_notify` 只在认领到睡眠边沿时执行传入的唤醒回调并返回其结果。返回 `None` 时可用 `load` 重查状态，`CORE_PENDING` 表示有唤醒尚未完成。
- `TaskWakeRef` 在属主线程构造、唤醒与释放均不使用原子指令。
- `UiWakeBridge`：围绕平台 `UiWakeAdapter` 合并跨线程唤醒信号，提供 `new`、`adapter`、`is_armed` 与 `rearm_latch`。
- `BareCoreTlsSlot` 与 `register_bare_tls_hook`：仅在 `not(feature = "std")` 下提供，用于裸机平台发布每核静态槽与回调。
- `ExecError`：区分任务取消、任务恐慌、缺少执行器与执行器已关闭；`std` 下转换为 `std::io::Error`，裸机下转换为 `hio_trait::IoError`，并把具体原因编码在原始系统码字段中，`JoinResultExt` 因此仍能区分取消与恐慌。`TaskWakeRef` 保持 8 字节零原子句柄，`TaskHdr` 保持 56 字节，两者由编译期 `assert_size!` 钉住。

## 性能评测明细

${ ./bench/detail.md }
