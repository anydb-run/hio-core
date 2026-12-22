# hio_queue

hio 运行时的无锁队列与跨进程共享内存组件。它提供有界环、容量 1 交接、无界分段队列，以及共享内存映射上的环与分页 slab。唤醒侧提供三态标志、拓扑感知退避、进程内地址等待，以及跨进程 futex 与 wait-on-address 驱动。

队列本身只用原子操作；停车与唤醒走平台系统调用，在没有地址等待原语的系统上回退到进程内的条件变量桶表。进程内的环、单槽与分段队列统一落到 `RawQueue` 接口，选择器与等待逻辑无需区分具体队列类型。

## 性能评测

${ ./bench.md }

## 核心特点

- 缓存行隔离：`CachePad` 按目标架构的缓存行对齐（x86_64、aarch64、arm64ec、powerpc64 为 128 字节），生产者与消费者游标分处不同行，避免伪共享。
- 有界环：`SpscRing`、`MpscRing`、`MpmcRing` 的槽数组按逻辑容量布局，票号跳过每圈未使用的尾部位置，生产者在快路径上不读取消费者游标。`SpscRing` 与 `LazySpscRing` 支持批量压入与弹出，`MpscRing` 支持批量弹出；`LazySpscRing` 在首次写入前不分配槽内存。
- 单槽交接：`OneSpsc` 使用单槽与原子状态字，`OneMpsc`、`OneMpmc` 使用双槽与票号；逻辑容量固定为 1，存储内联，不分配堆内存。
- 分段队列：`SpscSeg`、`MpscSeg`、`MpmcSeg` 的容量无上限，消息按块组织，读完的块进入备用池，稳定状态下不反复调用分配器。

  块内每个槽带 `WRITE`、`READ`、`DESTROY` 状态，由最后一个读者回收整块。

  生产者用 CAS 认领票号；认领到块内最后一个可用槽的生产者在写值之前安装后继块，因此消费者查找后继块时不会跨过已被回收的块。

  `MpscSeg` 的消费者只读取已发布的槽；`MpmcSeg` 的消费者先认领票号，再等待对应生产者把值写入。

  无界 MPMC 另有按生产者线程分道的 `MpmcShardSeg`：每个车道是一条独立的分段队列，各自保留整套回收协议，生产者与消费者不再争用同一条票号行，消费者按 `used` 位图只扫描用过的车道。

  车道按需安装，每条只缓存少量备用块；未使用的车道不分配消息块。
- 唤醒标志：`AwakeFlag` 维护 `IDLE`、`NOTIFIED`、`AWAKE` 三态；`mark_notified` 在目标已醒时直接返回，发现别人的唤醒仍在途时先等待认领落定，撤回则重新认领并发起系统调用，`reset_to_idle` 返回与入睡竞争的唤醒，避免丢失唤醒。
- 进程内睡眠门 `SleepGate` 供运行时核心与 UI 循环共用。消费者调用 `arm` 后重查队列，返回时调用 `reset_idle`。生产者用 `try_signal` 同步执行唤醒回调。认领期间状态为 `PENDING`，成功转为 `SIGNALED`，出错或展开退回 `ARMED`。每次认领独占一个栈标记，迟到的回调无法修改新一轮状态。无需等待回调结果的可靠交接可用 `signal_now` 直接提交。
- 一次性交接：`oneshot` 用一次 `fetch_or` 发布值与唤醒，接收端单次读取即可取走；异步 waker 内联存放、重复轮询不重复克隆，支持异步轮询、非阻塞接收、接收端取消与基于 drop 的关闭。
- 退避与停车：`Backoff` 与 `BackoffCfg` 按自旋、让出两级预算推进，默认值按架构与可用 CPU 数选择，`set_cfg` 可覆盖全局配置。`park` 模块提供进程内 `wait`、`wait_timeout`、`wake_one`、`wake_all`，以及配对非对称屏障的 `Doorbell`。
- 原始队列接口：`RawQueue` 统一压入、弹出、长度与容量查询；`RawSelectQueue` 用 `try_select` 取 token、`read_token` 移动元素，MPMC 实现在 select 阶段占槽。
- 共享内存头的布局指纹由本地 FNV-1a 计算，共享环与 slab 不使用哈希库；`ihash` 只用于 Windows 命名信号量等待表缓存。
- 跨进程等待：`OsSharedPark` 实现 [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) 的 `SharedPark`，macOS 使用 `os_sync_wait_on_address`，Linux 使用 `FUTEX_WAIT_BITSET` 与单调时钟截止时间。`ShmParkTable` 与 `ShmParkCtx` 将等待计数表放入共享映射，并按映射基址换算偏移。
- 共享内存环与 slab：`ShmSpscRing`、`ShmMpscRing` 把内部指针表示为相对映射基址的字节偏移，可在不同进程的不同虚拟地址上附加；`ShmPagedSlab` 用固定页、位图与代际 seqlock 提供快照读。

## 特性门控

- `default`：同时开启 `std` 与 `shm`。
- `std`：连带开启 `hio_trait/std`、`thiserror?/std`、`libc` 与（仅 Windows 目标的）`ihash`。新增进程内地址等待与门铃（`park`、`Doorbell`、`OsSharedPark`）、`oneshot` 一次性交接、`ShmError` 到 `std::io::Error` 的转换，以及按 CPU 数探测退避配置；Windows 的命名信号量等待表使用 `ihash`。
- `shm`：引入 `thiserror`。新增 `ShmSpscRing`、`ShmMpscRing`、`ShmPagedSlab`、`ShmHandle`、`ShmSlabHdr` 与 `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`。
- `spin-stats`：连带开启 `std`。新增线程局部退避与 inflight 读取计数器（`spin_stat::Stats`、`take` 与 `record_*`），供测量工具把等待归因到线程；选择器计数器位于 `hio_chan::spin_stat`。默认关闭，开启后每步退避多几条指令。

关闭 `std`（`--no-default-features`）时整包以 `#![no_std]` + `alloc` 编译：进程内环、单槽队列、分段队列、`Backoff`、`AwakeFlag` 与 `ShmParkTable`/`ShmParkCtx` 仍可用，退避的让出阶段退化为 `core::hint::spin_loop()`，屏障走纯硬件 `fence`；`park`、`Doorbell`、`OsSharedPark` 与 `std::io::Error` 转换被移除。再关闭 `shm` 还会移除共享内存环、共享内存 slab、`ShmError` 与 `thiserror` 依赖，此时依赖树中不含 `std`、`libc` 与 `windows-sys`。

## 文件布局

只有外部按路径引用的实现保留 `pub mod`（`backoff`、`barrier`、`park`、`spin_stat`）；其余模块私有，公开项统一从 crate 根扁平导出。

- `src/lib.rs`：模块声明、特性门控与公开导出。
- `src/raw.rs`：`RawQueue` 与 `RawSelectQueue` trait。
- `src/pad.rs`：缓存行对齐包装 `CachePad`。
- `src/lap.rs`：有界环的票号运算与槽位映射。
- `src/heap.rs`：glibc 下的堆回收缩批，避免每次释放都触发一次 `malloc_trim`。
- `src/shm_util.rs`：共享区的对齐、布局计算与边界校验辅助。
- `src/spsc_ring.rs`：有界 SPSC 环与懒分配变体。
- `src/mpsc_ring.rs`：有界 MPSC 环。
- `src/mpmc_ring.rs`：有界 MPMC 环。
- `src/turn_ring.rs`：`MpscRing` 与 `MpmcRing` 共用的票号环，内部类型，不对外导出。
- `src/seg_spare.rs`：分段队列的备用块池 `SparePool` 与块协议 `SpareBlock`，内部类型。
- `src/one.rs`：容量 1 的 SPSC、MPSC、MPMC 队列。
- `src/seg_spsc.rs`：无界 SPSC 分段队列。
- `src/seg_mpsc.rs`：无界 MPSC 分段队列，单一票号链，跨生产者全局 FIFO。
- `src/seg_shard.rs`：MPSC 与 MPMC 分道队列共用的车道机制：线程车道缓存、惰性安装表、首次安装竞争、备用块回收、位图扫描与销毁（`std` 特性）。
- `src/seg_mpsc_shard.rs`：无界 MPSC 的按生产者线程分道变体，每个车道一条独立的 `MpscSeg`，同一线程内 FIFO、跨线程无序（`std` 特性）。
- `src/seg_mpmc.rs`：无界 MPMC 分段队列，单一票号链，跨生产者全局 FIFO。
- `src/seg_mpmc_shard.rs`：无界 MPMC 的按生产者线程分道变体，每个车道一条独立的 `MpmcSeg`，消费者扫描全部车道；同一线程内 FIFO、跨线程无序（`std` 特性）。
- `src/awake.rs`：三态唤醒标志。
- `src/sleep_gate.rs`：睡眠门 `SleepGate`，含在途认领态 `PENDING`。
- `src/oneshot.rs`：一次性单值交接 `OneshotTx`、`OneshotRx` 与 `oneshot`（`std` 特性）。
- `src/backoff.rs`：自旋与让出退避。
- `src/park.rs`：进程内地址等待、唤醒与门铃（`std` 特性）。
- `src/barrier.rs`：唤醒边界的内存屏障，分四组。
  - 非对称配对：`light_barrier`、`heavy_barrier`、`light_barrier_free`。Linux 注册 expedited `membarrier` 时热路径零硬件栅栏，Windows 走 `compiler_fence` 加冷路径 `FlushProcessWriteBuffers`；`light_barrier_free` 报告本机轻半段是否免硬件栅栏，供调用方在两种协议间选边。
  - 对称 SC：`sc_fence`、`sc_edge`、`sc_fence_after_rmw`。
  - RMW 之后的探测辅助：`light_probe_after_rmw_u8`、`sc_probe_after_rmw_u8`、`light_probe_u8`、`sc_probe_u8`。
  - 停车栅栏：`park_fence`。
- `src/park_shared.rs`：跨进程 `SharedPark` 驱动（`std` 特性）与无 `std` 可用的共享等待表。
- `src/shm_ring.rs`：共享内存 SPSC 与 MPSC 环（`shm` 特性）。
- `src/shm_slab.rs`：共享内存分页 slab（`shm` 特性）。
- `src/spin_stat.rs`：线程局部退避与 inflight 读取计数器（`spin-stats` 特性）。
- `src/error.rs`：`ShmError`（`shm` 特性）。

## 使用与接口

进程内的环、单槽与分段队列都实现 `hio_queue::RawQueue`。压入与弹出端点方法都是 `unsafe`：调用方须保证每个队列只有允许的生产者与消费者数量，SPSC 一个生产者一个消费者，MPSC 多生产者一个消费者，MPMC 任意。`len`、`cap`、`is_empty` 与 `is_full` 只读游标，可安全共享。`MultiProducer` 与 `MultiConsumer` 标记队列允许多个生产者或消费者，高层通道据此限制端点句柄的克隆。`LazySpscRing` 只实现 `RawQueue`；其余有界环、单槽队列与分段队列同时实现 `RawSelectQueue`，供选择器做两阶段取数。

### 有界环

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: 本例是唯一的生产者与消费者。
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

完整可运行的版本见 `examples/queue_basic.rs`（同时演示单槽交接与分段队列）。

`SpscRing::new(cap)`、`LazySpscRing::new(cap)`、`MpscRing::new(cap)`、`MpmcRing::new(cap)` 创建逻辑容量为 `cap` 的队列。

`SpscRing` 与 `LazySpscRing` 提供 `unsafe push_batch` 与 `unsafe pop_batch`，`MpscRing` 提供 `unsafe pop_batch`（调用方须为唯一消费者）。SPSC 的 `unsafe pop_batch_mapped` 在映射闭包 panic 时仍推进消费者游标，已取出的槽不会被再次读取；映射闭包不得回调同一个环。`LazySpscRing` 在第一次写入前不分配槽数组，`is_allocated` 报告该状态。

`MpscRing` 与 `MpmcRing` 共用内部票号环 `TurnRing`，按票号定位槽位，用 `Release` 槽戳发布元素并配非对称屏障（生产者轻屏障、停驻侧重屏障），与选择器的空队列探测配对；`MpscRing` 的消费端只写自己的缓存字，不做 CAS。

### 单槽交接与分段队列

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: 本例是唯一生产者与消费者。
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`、`OneMpsc::new()`、`OneMpmc::new()` 不接收容量，逻辑容量固定为 1，状态与槽内联在结构体中。

`SpscSeg::new()`、`MpscSeg::new()`、`MpmcSeg::new()` 创建无界队列。`push` 不返回失败，但为 `unsafe`，调用方须是唯一生产者；`try_pop` 同样要求唯一消费者。`trim_spare` 释放备用池中的块并返回数量。

### 唤醒、退避与停车

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// 发送方：目标已醒时返回 true，无需系统调用；在途唤醒未落定则自己发起系统调用
let already_awake = flag.mark_notified();
// 目标循环：发布 IDLE，返回是否存在与之竞争的唤醒
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

完整可运行的版本见 `examples/wake_backoff.rs`。

`AwakeFlag` 的 `new` 返回 `AWAKE` 状态；`set_awake` 清除待处理通知，`reset_to_idle` 在入睡前发布 `IDLE`。`mark_notified` 记录唤醒并报告本次是否需要系统调用：目标清醒时返回真；只有 `NOTIFIED` 位时说明另一发送方的调用仍在途，先有界自旋让出等待它落定，若目标转为 `AWAKE` 则视为已送达，若认领被撤回则重新认领并返回假，由调用方发起系统调用。

`BackoffCfg::new(spin_limit, yield_limit)` 指定预算；`Backoff::new` 使用当前全局配置，`with_cfg` 使用显式配置，`with_profile` 接收 `HardwareProfile` 推导出的自旋与让出深度，`for_selector_wait` 用于选择器阻塞等待。`spin`、`snooze`、`yield_now` 推进序列，`is_done` 报告预算耗尽，`reset` 重新开始。`set_cfg` 覆盖进程级配置，`active_cfg` 返回生效配置。

`hio_queue::park` 模块的 `wait`、`wait_timeout`、`wake_one`、`wake_all` 操作 `AtomicU32`。`Doorbell` 提供 `arm`、`ring`、`disarm`、`is_armed`、`wait_if_armed` 与 `park_until`。

### 原始队列接口

`RawQueue` 定义 `Item` 与 `IS_BOUNDED`，并提供以下方法：

- `unsafe try_push_ptr`：从指针移动一个元素，成功时所有权转移给队列。
- `unsafe try_push`、`unsafe try_push_one`：按值压入，失败时返回原值；调用方须是该队列允许的生产者。`try_push_one` 只探测一次：满环立即失败，不运行阻塞发送端的满环宽限自旋，供异步发送与 `try_send` 自行掌握重试预算。
- `unsafe try_pop`、`unsafe try_pop_final`：弹出元素；调用方须是该队列允许的消费者，后者供等待与选择路径复查。
- `len`、`cap`、`is_empty`、`is_full`：查询长度与容量，无界队列的 `cap` 返回 `None`。

`RawSelectQueue` 增加 `Token` 与 `CLAIM_ON_SELECT`，并提供：

- `unsafe try_select`：尝试选取下一个可读元素并返回 token；`CLAIM_ON_SELECT` 为 true 时同时占槽。
- `unsafe read_token`：按 token 移出元素。
- `unsafe drop_token`：丢弃未读取的占槽 token；`CLAIM_ON_SELECT` 为 true 时需要调用。

`MpmcRing`、`OneMpmc`、`MpmcSeg` 与 `MpmcShardSeg` 的 `CLAIM_ON_SELECT` 为 true，其余实现为 false。

`CachePad<T>` 将值按缓存行对齐，`CachePad::new` 构造，公开字段直接携带内值。

### 跨进程等待

`OsSharedPark` 实现 `hio_trait::SharedPark` 的 `wait_u32`、`wake_one` 与 `wake_all`。macOS 通过 `dlsym` 解析 `os_sync_wait_on_address`，Linux 使用 `FUTEX_WAIT_BITSET` 与单调时钟截止时间，Miri 使用进程内表；其他系统返回 `Unsupported`。进程内表按地址哈希分桶，`wake_one` 唤醒整个桶，桶内其他等待方复查各自的值后重新停车，冲突地址不会丢失唤醒。

`ShmParkTable<BUCKET>` 是位于共享区头部的等待计数表，含 `magic`、`region_hash` 与 `wait_cnt_li`，`init_in_place(region_hash)` 完成初始化。每个桶的字把轮转 epoch 放在高 16 位、当前 epoch 的等待计数放在低 16 位。Windows 的跨进程等待按 `epoch & 15` 轮转 16 个命名信号量，同一桶内不同地址不会互相窃取唤醒。

`ShmParkCtx::new(table, base_addr)` 绑定等待表与当前进程的映射基址，`rel_offset` 把原子地址换算为映射内偏移。Windows 下该上下文持有跨进程等待打开的命名信号量句柄，随上下文析构统一 `CloseHandle`，不再有进程级永久缓存。

### 共享内存环与分页结构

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

完整可运行的版本见 `examples/shm_ring.rs`。

`ShmSpscRing` 与 `ShmMpscRing` 的共享区基址至少按 128 字节对齐，`ShmRingHdr`、`ShmProducerLine`、`ShmConsumerLine` 分别位于偏移 0、128、256。两个环的元素类型要求 `Copy`；`ShmPagedSlab` 要求 `ShmPlain`，即无 padding、无指针且任意位模式都有效的 `Copy` 类型，标量与数组已实现。`usize` 与 `isize` 按双方相同的字宽使用，跨架构共享时须改用定宽类型。

`#[repr(C)]` 自定义结构体可在字段无 padding 时自行实现：

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: 字段紧密排列无 padding，整数位模式全部有效。
unsafe impl ShmPlain for Row {}
```

构造与附加：

- `required_byte_len(cap)` 返回精确字节数。
- `init_in_slice` 在可写切片内初始化。
- `unsafe init_raw` 在原始映射指针上初始化。
- `unsafe attach_raw` 与 `unsafe attach_shm` 在已初始化映射上附加；`attach_shm` 接收 `hio_trait::ShmRegion`。

`ShmSpscRing` 提供 `try_push`、`push_batch`、`try_pop`、`pop_batch`、`len`、`is_empty`、`is_full`、`cap`。`ShmMpscRing` 提供 `try_push`、`try_pop`、`len`、`is_empty`、`cap`。

SPSC 环隔离生产者与消费者状态，适合每个工作进程 PID 使用一个环。MPSC 环假定生产者互信：生产者在认领 `tail` 后、发布 `slot.turn` 前崩溃时，消费者会停在该未完成槽。

`ShmPagedSlab<T: ShmPlain>` 在固定预映射区内分配槽，提供 `required_byte_len(page_cnt, slot_per_page)`、`init_in_slice`、`unsafe init_raw`、`unsafe attach_raw`、`capacity`、`alloc`、`update`、`free`、`try_read_snapshot` 与 `for_each_live`。

`update` 的闭包 panic 时槽位恢复为更新前的 `TAG_LIVE` 状态，载荷未被改写，旧句柄继续有效。已分配的槽会修复被迟到的 `free` 误清的位图位。

写方在 `alloc` 或 `update` 中途崩溃会让该槽永久停留在写入态：`free`、`update` 与 `try_read_snapshot` 对它一律失败，该槽也不会再被分配。环一侧的崩溃边界写在 `src/shm_ring.rs` 的模块文档里，slab 一侧即此条。

槽状态由 `TAG_FREE`、`TAG_WRITING`、`TAG_LIVE`、`TAG_RETIRED` 标记，代际达到 `SHM_GEN_MAX` 后永久退休。`ShmHandle` 打包页号、槽号与代际，提供 `new`、`page_idx`、`slot_idx`、`r#gen`、`to_u64` 与 `from_u64`。

`ShmError` 包含 `BadMagic`、`VersionMismatch`、`KindMismatch`、`LayoutMismatch`、`Unaligned`、`BufferTooSmall`、`InvalidCap` 与 `SlabFull`。`ShmSlabHdr` 是导出的 slab 头结构；槽结构不对外导出。

## 性能评测明细

${ ./bench/detail.md }
