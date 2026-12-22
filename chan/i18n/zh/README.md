# hio_chan

hio 的通道库：同一套无锁队列内核同时提供阻塞端点与异步端点。

通道创建时确定静态种类，端点可零拷贝换向。挂起与唤醒的等待节点固定在未来或调用者栈帧上，常规收发不分配堆内存。

## 性能评测

${ ./bench.md }

## 核心特点

- 栈固定等待节点：`SingleWait` 内联在通道内核中，`WaitNode` 直接作为 `RecvFut`、`SendFut` 的字段，异步挂起与阻塞挂起共用同一套状态机，等待路径不装箱。
- 静态种类：`spsc`、`mpsc`、`mpmc` 在编译期选定队列实现、生产与消费基数以及等待注册表；`Single` 与 `Multi` 标记句柄能否克隆与跨线程共享。
- 阻塞与异步端点互通：四种构造组合覆盖阻塞收发、异步收发与混合收发；`into_async`、`into_blocking` 直接转移内核所有权，不复制数据。
- 单次原子读改写的一次性通道：`oneshot` 用发送方与接收方各自的退出标志确定内核归属，已完成的一轮在接收方没有原子操作；`OneshotPool` 复用内核以避免重复分配。
- 关闭广播：`NullQueue` 不承载消息，只广播全部发送方已关闭；`CloseHandle` 可克隆，最后一个句柄释放或显式 `close` 时唤醒接收方。
- 紧凑等待组：`WaitGroup` 把等待位、守卫数与所有者计数打包进单个 64 位原子字，`guard` 与守卫析构各执行一次原子更新；`InlineWaitGroup` 可直接内嵌。
- 选路原语：`Select` 用位图登记最多 64 个通道的到达事件，超出后按需挂接溢出字，支持阻塞与异步等待；活动槽同型时整轮扫描在单态函数内完成。`TypedSelect` 在签名中固定接收端类型，运行时走 `Select` 的同一轮转选路，只用类型参数在编译期拒绝异类接收端；`Multiplex` 按每通道权重排空同构通道。
- 同线程通道：`*_local_async` 返回 `!Send` 端点，编译器保证两端留在同一线程，内核因此关掉全部跨核唤醒栅栏。
- 按平台与容量选唤醒协议：跨线程端点构造时按 `barrier::light_barrier_free()` 与容量决定协议，Linux 注册了加速 `membarrier`、Windows 上大容量与无界端点走「热路径零硬件栅栏 + 停驻侧一次进程级刷新」的非对称协议，小容量（`cap <= ASYNC_SC_MAX_BOUND`，256）与其余平台保持对称 SC，见 `shared::async_sc_bounded`。
- 可选运行时集成：启用 `rt` 后，同核唤醒以 0 原子 LIFO 入队，超时复用 4KB 定时轮，并以 1Hz 钩子回收分段队列的空闲块。

## 特性门控

- 默认构建（空特性）：通道、阻塞与异步端点、选路、等待组、一次性通道与关闭广播
- `rt`（非默认）：引入 [hio_exec](https://docs.rs/hio_exec)；增加异步端点的 `send_timeout`、`recv_timeout`，以及 `select_timeout_async`、`recv_timeout_async`、`bind_ui_wake`、`register_reclaim`、`TrimSpare` 与 UI 唤醒门
- `spin-stats`（非默认）：线程局部选择器计数器（`spin_stat::Stats`、`take` 与 `record_*`）并转发 `hio_queue/spin-stats`，选路器按线程记录槽位探测次数；默认关闭时计数开销为零

`rt` 模块本身为 `pub(crate)`，不对外暴露；启用后只经 crate 根导出 `TrimSpare`，UI 唤醒门经 `ui_wake` 模块与 `ChanUiGate` 导出。

异步端点不依赖 `rt`：`send`、`recv` 生成零装箱 future，`send_with_timer`、`recv_with_timer` 接受任意计时 future。

## 文件布局

- `src/lib.rs`：模块声明、端点与错误类型重导出，以及 `BlockTx`、`BlockRx`、`AsyncTxOp`、`AsyncRxOp` 统一 trait。
- `src/error.rs`：通道操作与超时错误类型。
- `src/block_tx.rs`：阻塞发送端 `Tx`、`MTx` 与 `WeakTx`。
- `src/block_rx.rs`：阻塞接收端 `Rx`、`MRx`、`WeakRx` 与迭代器视图。
- `src/async_tx.rs`：异步发送端 `AsyncTx`、`MAsyncTx` 与零装箱发送 future `SendFut`。
- `src/async_rx.rs`：异步接收端 `AsyncRx`、`MAsyncRx` 与零装箱接收 future `RecvFut`。
- `src/local.rs`：同线程端点 `LocalTx`、`LocalRx` 与 `!Send` future `LocalSendFut`、`LocalRecvFut`。
- `src/spsc.rs`：单生产者单消费者构造器，以及 `Ring`、`One`、`Seg` 种类别名。
- `src/mpsc.rs`：多生产者单消费者构造器，以及 `Ring`、`One`、`Seg`、`SegFifo`、`Null` 种类别名。
- `src/mpmc.rs`：多生产者多消费者构造器，以及 `Ring`、`One`、`Seg`、`SegFifo`、`Null` 种类别名。
- `src/flavor.rs`：`Flavor`、`FlavorMp`、`FlavorMc`、`FlavorSelect`、`Single`、`Multi` 静态种类定义。
- `src/shared.rs`：`ChanShared` 内核，以 128 字节缓存行隔离队列与冷引用计数。
- `src/wait/`：等待注册表 `WaitReg`、阻塞节点 `BlockNode`、可固定在未来中的异步节点 `WaitNode` 与内联 `SingleWait`。
- `src/wait_multi.rs`：多等待者注册表 `MultiWait`。
- `src/select/`：`Select`、`SelectMode`、`SelectToken` 与 `SelectRx`，含异步入口与槽位实现。
- `src/typed.rs`：`Select` 的同型类型壳 `TypedSelect` 与 `TypedToken`，用类型参数在编译期固定接收端。
- `src/sel_state.rs`：`Select` 与 `Multiplex` 共用的无锁到达位图与等待状态。
- `src/mux.rs`：加权批量排空的 `Multiplex`、`Mux` 与 `DEFAULT_WEIGHT`。
- `src/oneshot.rs`：一次性通道 `OneshotTx`、`OneshotRx` 与内核池 `OneshotPool`。
- `src/null.rs`：零缓冲关闭广播队列 `NullQueue` 与 `CloseHandle`。
- `src/wg.rs`：`WaitGroup`、`InlineWaitGroup` 与 `WaitGuard`。
- `src/stream.rs`：计时赛跑辅助与可复用的 `AsyncStream`、`AsyncSink` 轮询状态。
- `src/rt.rs`：`rt` 特性下的私有模块，提供 `TrimSpare` 与空闲块回收钩子，仅经 crate 根导出 `TrimSpare`。
- `src/ui_wake.rs` 提供 `rt` 特性下的 UI 唤醒门 `ChanUiGate`。调用 `try_signal` 即完成本帧唤醒的认领和提交，返回真时由调用方通知 UI。
- `src/spin_stat.rs`：`spin-stats` 特性下的线程局部选择器计数模块（`Stats`、`take` 与 `record_*`）。
- `examples/basic.rs`：阻塞选路与阻塞转异步的完整演示。
- `examples/typed_select.rs`：同型通道 `TypedSelect` 的阻塞选路演示。
- `examples/mem_audit.rs`：统计空闲通道常驻内存，按构造、单次发送与排空后三项报告分配事件。

## 使用与接口

以下完整示例对应 `examples/basic.rs`：

```rust
//! 演示阻塞与异步混合的 hio_chan、Select 选路以及 rt 超时。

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
  // 1. 阻塞 MPSC 与跨操作系统线程的多通道 Select。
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

  // 2. 阻塞生产者 -> 异步 hio_exec 接收端，配 4KB 定时轮超时。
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

演示输出两行：`blocking select received: ["alpha", "beta"]`（顺序取决于两个生产者线程的先后）与 `hybrid async value: 42`。第二段需要启用 `rt` 特性。

### 构造器

`hio_chan::spsc`、`mpsc`、`mpmc` 各自导出以下函数：

- `bounded_block(cap)`：有界环，阻塞发送端与阻塞接收端。
- `bounded_async(cap)`：有界环，异步发送端与异步接收端。
- `bounded_block_async(cap)`：有界环，阻塞发送端与异步接收端。
- `bounded_async_block(cap)`：有界环，异步发送端与阻塞接收端。
- `one_block()`、`one_async()`：容量 1 的交接队列。
- `unbounded_block()`、`unbounded_async()`：无界分段队列。
- `unbounded_block_fifo()`、`unbounded_async_fifo()`：无界分段队列的全局先进先出变体（`SegFifo`），按票号保证跨所有生产者、以及句柄跨线程移动后仍是接收顺序，代价是多生产者共享一条票号行。`mpmc` 与 `mpsc` 都提供。
- `bounded_local_async(cap)`、`one_local_async()`、`unbounded_local_async()`：`spsc` 与 `mpsc` 的同线程通道，返回 `LocalTx` 与 `LocalRx`。
- `mpsc` 与 `mpmc` 另有 `null_block()`、`null_async()`：关闭广播通道，返回 `CloseHandle` 与接收端。
- `build(flavor)`、`build_sc(flavor, rx_sc, tx_sc)` 与 `new::<F, S, R>()`：从自定义 `Flavor` 构造端点；`build_sc` 强制两端的唤醒协议。

构造器返回端点对别名：`BlockPair<F>`、`AsyncPair<F>`、`BlockAsyncPair<F>` 与 `AsyncBlockPair<F>`；`spsc` 与 `mpsc` 另有同线程的 `LocalPair<F>`。

`mpsc::unbounded_block()`、`mpsc::unbounded_async()` 与 `mpsc::unbounded_local_async()` 的 `Seg` 是按生产者线程分道的无界队列：同一生产者线程内的发送严格先进先出，不同生产者之间无顺序保证。分道依据线程而非发送句柄，因此把一个 `MTx`、`MAsyncTx` 句柄移动到另一线程后，该句柄自己此前的消息可能晚于新线程发出的消息被收到。需要在跨线程移动后仍保持单句柄顺序时，请让该句柄固定在一个线程上发送，或自行同步发送。

需要全局顺序时改用 `mpsc::unbounded_block_fifo()` 或 `mpsc::unbounded_async_fifo()`（`SegFifo`）：它保留单票据链，接收端按发送顺序看到所有生产者的消息，句柄跨线程移动也不会乱序；代价是多生产者每发一条消息都要争用同一条票号缓存行，吞吐随生产者数量下降。吞吐优先且只依赖单线程内顺序时用默认的 `Seg`。

`mpmc::unbounded_block()`、`mpmc::unbounded_async()` 的 `Seg` 同样按生产者线程分道：16 条独立 `MpmcSeg` 车道各自处理多个生产者与多个消费者，消费者在车道间轮转扫描。同一生产者线程内先进先出，不同生产者之间无序；句柄跨线程移动的影响与 `mpsc` 相同。需要单句柄跨线程顺序或全局票号顺序时改用 `mpmc::unbounded_block_fifo()`、`mpmc::unbounded_async_fifo()`（`SegFifo`），它回到单条 `tail`/`head` 链，代价是所有线程争用同一条票号行。

两条默认 `Seg` 的 16 条车道按需安装、每条只缓存 1 / 2 个备用块，空通道常驻约 1.2 KB（MPSC）与 0.9 KB（MPMC），单车道 `SegFifo` 约 2.0 KB 与 1.4 KB（`u64` 载荷）。未使用车道不分配消息块，每条生产者车道首次发送时才安装外壳并分配第一块（`u64` 下外壳 512 字节、块 2072 / 1024 字节）；消费者按 `used` 位图扫描，单个生产者落在高号车道也只探一条。通道多、发送线程少时优先 `Ring` 或 `SegFifo`。

### 阻塞端点

`Tx`、`MTx` 提供 `try_send`、`send`、`send_timeout`、`send_batch` 与 `send_batch_vec`；`Rx`、`MRx` 提供 `try_recv`、`recv`、`recv_timeout`、`recv_batch`、`try_iter`、`iter`。

两端均有 `len`、`cap`、`is_empty`、`is_full`、`is_closed`、`tx_cnt`、`rx_cnt` 查询状态，`into_async` 转为异步端点。`MTx`、`MRx` 的 `downgrade` 得到 `WeakTx`、`WeakRx`，弱句柄不延长通道寿命。

### 异步端点

`AsyncTx`、`MAsyncTx`、`AsyncRx`、`MAsyncRx` 提供 `try_send`、`send`、`try_recv`、`recv`、`try_send_batch`、`try_recv_batch`，以及 `send_with_timer`、`recv_with_timer`。启用 `rt` 后另有 `send_timeout`、`recv_timeout`、`bind_ui_wake` 与 `register_reclaim`。`MAsyncTx`、`MAsyncRx` 的 `downgrade` 得到 `WeakAsyncTx`、`WeakAsyncRx`，弱句柄不延长通道寿命。

`AsyncTx`、`AsyncRx` 使用单等待槽注册表，`send`、`recv` 及其计时变体独占借用 `&mut self`，同一端点因此只能有一个挂起 future；`MAsyncTx`、`MAsyncRx` 使用多等待者注册表，仍为 `&self`，可并发等待。

`AsyncStream`、`AsyncSink` 在构造时分别独占借用 `AsyncRx`、`AsyncTx`（`new(&mut rx)`、`new(&mut tx)`），保存跨轮询的 future 状态，供 select 循环重复轮询收发。

### 同线程通道

两端都在同一线程使用时，唤醒协议的栅栏只是成本。`spsc::bounded_local_async`、`mpsc::bounded_local_async` 等构造器返回 `LocalTx`、`LocalRx`，其 `PhantomData<Rc<()>>` 让端点与 `send`、`recv` 产生的 future 都是 `!Send`，编译器拒绝跨线程移动，内核据此跳过 `sc_fence`、`light_barrier` 与停驻边栅栏。

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// 同一线程内可直接非阻塞收发，交替进行时永不挂起。
tx.try_send(1).expect("有空位");
assert_eq!(rx.try_recv().expect("已入队"), 1);

// 环满时 send future 登记唤醒，等待同线程对端出队。
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` 提供 `try_send`、`send`、`try_send_batch` 与状态查询，`LocalRx` 提供 `try_recv`、`recv`、`try_recv_batch` 与状态查询。`mpsc` 的 `LocalTx` 可在同一线程内 `clone`，`spsc` 的不可克隆。

同线程端点不提供阻塞收发、`into_blocking`、弱句柄、`Select` 登记与 `register_reclaim`：这些接口会把内核交给别的线程或引入跨线程边界，与免栅栏前提冲突。

### 唤醒协议

跨线程端点有两条闭合 Dekker 边的路线，构造时按平台与容量二选一（`shared::async_sc` / `shared::async_sc_bounded`；阻塞端点与异步端点遵循同一条规则，只有混合构造把阻塞端固定为非对称那条）：

- 非对称：热路径上生产者只做 `light_barrier`，Linux 注册了 `MEMBARRIER_CMD_PRIVATE_EXPEDITED`（或 Windows）时它是 `compiler_fence`，即每消息零硬件栅栏；停驻侧付一次进程级 `heavy_barrier`（`SYS_membarrier` / `FlushProcessWriteBuffers`）。
- 对称 SC：两端在发布与探测之间各执行一次 `fence(SeqCst)`，每消息约 7.5 ns，但停驻不需要进程级刷新。

非对称方案每消息省下两条栅栏，代价只在真正停驻时。停驻率低时它更快（吞吐场景 −25% −44%），但停驻密集时反输 1.5–1.6 倍（容量 1 的乒乓形态）。因此有界端点的默认值是：`cap <= ASYNC_SC_MAX_BOUND`（256）走 SC，`cap > 256` 与无界端点走平台默认的非对称协议；`Multiplex` 每条流按自己的容量选边。`chan/rt_*_park` 场景带 `_asym` 对照行，`chan/rt_*_b100` 场景带 `_sc` 对照行，`./tool/benchGuard.js` 用它们的中位比值守住这条规则的两端。

### 选路

`Select::new(mode)` 创建选择器，`add` 返回 `Result<usize, SelectError>`，成功时携带槽位号；`remove` 撤销登记，`active_cnt` 统计在册通道。同一接收端在选择器中至多占一个槽，单等待者（SPSC/MPSC）接收端同一时间只能绑定一个选择器；违反任一约束返回 `SelectError::AlreadySelected`，原有绑定保持不变。多等待者（MPMC）接收端可被多个选择器共享。选择器最多登记 `sel_state::SLOT_CAP` 个槽位，超出时 `add` 返回 `SelectError::Full`；被拒绝的 `add` 不改变就绪位图，登记代价与已登记通道数无关。

阻塞等待使用 `try_select`、`select`、`select_timeout`；异步等待使用 `select_async`、`select_with_timer`，`select_timeout_async` 在 `rt` 下复用定时轮。`SelectMode` 的 `Rr`、`Rand`、`Bias` 决定多通道同时就绪时的扫描顺序。

`SelectToken::slot_idx` 读出槽位号，`recv` 从对应接收端取出消息；token 未消费即析构时会释放预占槽位。

`state` 返回选择器与各通道共享的 `sel_state::SelState`；别的线程可用它观察等待态（`is_waiting_sc`），因为选择器本身不跨线程。

多个接收端类型相同时可用 `TypedSelect`：它在签名中固定接收端类型，运行时就是走 `SelectMode::Rr` 的 `Select`，槽位、位图、同型扫描与唤醒协议完全一致；类型参数只负责在编译期拒绝异类接收端。接口与 `Select` 相同：`add`、`remove`、`active_cnt`、`try_select`、`select`、`select_timeout`、`select_async`、`select_with_timer`，`rt` 下另有 `select_timeout_async`。`TypedToken::slot_idx` 给出槽位，`recv(&R)` 取出消息。

以下演示对应 `examples/typed_select.rs`：

```rust
//! 演示在同类通道上使用类型固定的 `TypedSelect`。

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

`Multiplex::new()` 创建同构多流复用器，`bounded_tx`、`bounded_tx_with_weight` 挂接发送端并返回 `MTx`。阻塞排空使用 `try_recv`、`recv`、`recv_timeout`，异步排空使用 `recv_async`、`recv_with_timer`，`recv_timeout_async` 在 `rt` 下复用定时轮。每个通道每轮最多排空权重条消息，`DEFAULT_WEIGHT` 为 128。

### 一次性通道

`oneshot::channel()` 返回 `(OneshotTx, OneshotRx)`。发送端 `send(self, val)` 只能调用一次；接收端用 `try_recv`、`recv`、`recv_timeout` 阻塞读取，也可直接作为 `Future` 或调用 `recv_with_timer` 异步等待；启用 `rt` 后提供 `recv_timeout_async` 与 `bind_ui_wake`。

`OneshotPool::new(cap)` 缓存至多 `cap` 个内核，`channel()` 取用并在完成后归还，后续请求优先复用缓存内核。

### 关闭广播

`mpsc::null_block()`、`mpsc::null_async()`、`mpmc::null_block()`、`mpmc::null_async()` 返回 `CloseHandle` 与接收端。

`CloseHandle` 可克隆，`tx_cnt` 返回剩余句柄数，`close` 显式消耗当前句柄；发送端句柄的 `is_closed` 报告所有接收端是否已退出。最后一个句柄释放时，接收端的 `recv` 以关闭错误返回。

### 等待组

`WaitGroup::new`、`with_data`、`with_threshold` 创建等待组；`guard` 派生 `WaitGuard`，守卫析构时计数减一；`set_threshold` 动态调整唤醒阈值；`cnt`、`is_ready`、`data`、`wait`、`wait_timeout`、`wait_async` 查询与等待，启用 `rt` 后另有 `bind_ui_wake`。

`InlineWaitGroup` 以常量泛型给定阈值，提供 `add`、`done`、`done_many`、`cnt`、`is_ready`、`wait`、`wait_timeout`，自身可内嵌在结构体中。

### 内存测量

`examples/mem_audit.rs` 安装计数分配器，为每种通道打印三项精确的堆分配事件：构造后、单条消息发送后，以及排空后仍持有的备用块。

```sh
cargo run -p hio_chan --example mem_audit
```

内联部分另以 `size_of` 单独打印。有界环与消息块以堆部分为主，句柄与分道车道数组以内联部分为主。

### 统一操作与错误

`BlockTx`、`BlockRx`、`AsyncTxOp`、`AsyncRxOp` 让泛型代码统一处理同类端点。

错误按操作区分：`TrySendErr` 有 `Full`、`Closed`，`SendErr` 表示接收端全部关闭，`SendTimeoutErr` 有 `Timeout`、`Closed`，`TryRecvErr` 有 `Empty`、`Closed`，`RecvErr` 表示发送端全部关闭，`RecvTimeoutErr` 有 `Timeout`、`Closed`。发送失败的错误均可通过 `into_inner` 取回消息。

## 性能评测明细

${ ./bench/detail.md }
