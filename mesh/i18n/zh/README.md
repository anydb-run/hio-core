# hio_mesh

hio 运行时的跨核通信层，面向共享内存多核与线程绑定运行时。它为每对核心维护一条有向单生产者单消费者通道，为每个核心维护一个外部生产者可并发写入的收件箱，并用睡眠边沿协调跨核唤醒。

在通道与收件箱之上提供三个子系统：`SockDispatcher` 把监听侧收到的未绑定套接字按负载分散到各核心；`SpawnHub` 按核建立收件箱并拆分为 worker 与 client，`SpawnClient::spawn_on` 把 `!Send` future 投递到指定核心执行；`Sharded<T>` 为每个核心在专属线程上持有一份 `!Send` 服务实例，并提供跨核调用入口。`Sharded` 直接使用每片内部的 `SpawnInbox` 与唤醒槽 `WakeSlot`，不经过 `SpawnHub` 或 `WakeMatrix`。这些路径都只传递所有权，不共享任务状态。

## 核心特点

- 惰性分配的有向 SPSC 矩阵：`MeshSpscMatrix::new(core_cnt, ring_cap)` 只分配 `core_cnt²` 个 `CachePad<LazySpscRing<T>>` 头部，槽位数组在首次写入时才分配。未通信的定向对与未使用的对角线不占槽位内存。`CachePad` 在 x86_64 与 aarch64 上按 128 字节对齐，相邻定向对不会互相争用缓存行。矩阵为 `!Sync`，`split` 按核切出唯一的 `CoreEndpoint`；端点 `Send` 而 `!Sync`，保证每条环只有一个生产者线程和一个消费者线程。
- 分段无盒 MPSC 收件箱：`MpscInbox<T>` 直接以 `hio_queue::MpscSeg<T>` 保存值，首次入队前不分配，稳定流量按 64 槽块复用并保留两块备用块，不再为每条消息装箱。入队先 `pending_cnt.fetch_add(1, Release)` 再写入值，睡眠边沿的重查不会漏掉正在发布的元素；`try_pop` 取出后 `fetch_sub(1, Release)`，遇到已占位未发布的元素时退避而不是空转，`trim_spare` 可归还备用块。生产者句柄 `MpscPush<'_, T>` 与 `InboxTx<T>` 实现 `Sync` 以支持多生产者共享写入，`InboxRx<T>` 与 `MpscInbox` 通过单字节无锁唤醒槽位 `InboxWaker` 提供零轮询 `recv_async` 与 `drain_async`。
- 睡眠边沿唤醒由 `CoreWakeGate<R>` 协调。消费者调用 `prepare_sleep` 重查队列，仅在返回真时挂起，醒来后调用 `finish_sleep`。生产者发布消息后调用 `notify` 或 `notify_from`，唤醒失败时只重试通知。
- `WakeMatrix<R>` 为每个核心保存独立门控，可用 `new` 创建，也可用 `new_with_state` 共享执行器的 `CoreState`。
- 远程执行 `!Send` future：`SpawnClient::spawn_on` 的约束是 `F: AsyncFnOnce() -> T + Send + 'static` 与 `T: Send + 'static`，闭包环境与输出需要跨线程，闭包在目标核心内构造的 future 可以是 `!Send`，可持有 `Rc`、`Cell`、`RefCell`。目标核心在线程进入 `CoreContext` 后执行闭包，并用 `try_spawn_local` 调度 future；panic 被捕获并转换为 `MeshError::TaskPanicked`。结果经 `RemoteJoinHandle<T>` 返回，该句柄基于 `hio_queue::Oneshot` 无锁单值通道，目标核心发布结果时不加锁，可在原核心、第三核心或外部执行器中等待；丢弃句柄只解除等待，不取消任务。任务先入队再唤醒，`spawn_on` 因此返回 `(RemoteJoinHandle<T>, Result<()>)`：外层只表示未入队，内层报告已入队任务的唤醒结果。唤醒失败时返回 `MeshError::WakeFailed`，任务仍在收件箱、句柄仍然有效，调用方用 `SpawnClient::notify` 重试唤醒后照常 await 句柄取得结果，无需重复投递，结果也不会丢失。
- 对称分片容器：`Sharded<T>` 为每个核心在专属线程上构造一份 `!Send` 服务实例，`invoke_on` / `invoke_on_all` / `map_reduce` 跨核调用并汇聚结果，`stop` 先排空任务再逐个回收。`invoke_on` 只发一次唤醒：任务写入该片的 `SpawnInbox` 后，由分片自己的根唤醒器同时标记目标 Future 并唤醒循环；分片循环与停止信号共用同一个内部无锁唤醒槽 `WakeSlot`，替换旧唤醒器时只把旧盒挂到退休链表，等槽位析构再释放。启动入口分三级：`start_with` 以单位参数启动，`start_with_arg` 接收每核参数，`start_with_enter` 在驱动建立后安装一个随工作线程存活到退出的进入守卫，覆盖 `init` 与全部调用；`start_with_enter_tick` 让分片执行器沿用调用方运行时的定时器刻度。`core_cnt`、`stop` 与 `stop_blocking` 分别查询分片数与异步或同步关闭。
- 套接字分发：`SockDispatcher::new(core_cnt, ring_cap, wake, policy)` 固定核心数、环容量、唤醒矩阵与选择策略，`split` 给出每核一个 `SockCorePort`、共享的 `Arc<CoreLoadTable>` 与 `Arc<WakeMatrix<R>>`。`CoreLoadTable` 为每核一条缓存行对齐的 `AtomicU32`；`SelectPolicy::PowerOfTwo` 只做两次松弛读取并在常数时间内选出目标，`RoundRobin` 使用端口私有游标，`LeastLoaded` 线性扫描；随机源为 `fastrand::Rng`，种子由调用方给出。每次分发先由 `OwnedConnGuard::acquire` 占用目标负载槽，环满、取消或关闭时随信封析构自动回滚。目标核心通过 `try_recv_from` 或 `drain_inbox` 取得 `AdoptedSock<S>`，套接字存活期间负载计数保持，守卫释放后将该核心计数减一，无其他连接时归零。`dispatch_to` 直接投递到指定核，`try_recv_envelope_from` 取回带守卫的 `SockEnvelope<S>`；`new_from_remote_li` 用每核唤醒句柄直接建分发器，`load_table` / `wake_gate` / `has_pending` 供工作线程查询。

## 文件布局

- `src/lib.rs`：模块声明、crate 根重导出、crate 级文档与全局 lint 约束。
- `src/error.rs`：`MeshError` 的各失败分支与 `Result<T>` 别名。
- `src/spsc.rs`：`MeshSpscMatrix` 与每核端点 `CoreEndpoint`。
- `src/mpsc.rs`：`MpscInbox` 与生产者句柄 `MpscPush`。
- `src/wake.rs`：`CoreWakeGate` 四态边沿与 `WakeMatrix`。
- `src/spawn.rs`：`SpawnHub`、`SpawnClient`、`SpawnWorker` 与基于 `hio_queue::Oneshot` 的 `RemoteJoinHandle`。
- `src/sharded/`：`Sharded<T>` 对称分片容器，含每片收件箱、唤醒槽、启动握手、停止信号与工作线程生命周期；工作线程栈下限与运行时一致。
- `src/dispatch.rs`：`SockDispatcher`、`SockCorePort`、`SockDispatchSplit`、`SockEnvelope`、`AdoptedSock`、`CoreLoadTable`、`OwnedConnGuard`、`CoreSelector` 与 `SelectPolicy`。
- `examples/spawn_dispatch.rs`：远程执行 `!Send` future 与按核分发套接字的完整演示。

## 使用与接口

以下完整可运行示例对应 `examples/spawn_dispatch.rs`：

```rust
//! 在工作核上运行 `!Send` future，并在 mesh 各核间分发套接字。

#![expect(
  clippy::disallowed_methods,
  reason = "the example dispatches with real threads and a std mpsc channel"
)]
use std::{
  cell::Cell,
  error::Error,
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::{IoResult, RemoteWake};

/// 接收远程派生的工作核。
const SPAWN_CORE: usize = 0;

/// 交给分发器的套接字数量。
const CONN_CNT: usize = 16;

/// 分发器覆盖的核数。
const CORE_CNT: usize = 3;

/// 环容量：每个分发的套接字都能容纳，不会因队满回滚。
const RING_CAP: usize = CONN_CNT;

/// 每轮工作线程处理的作业与任务预算。
const BUDGET: usize = 32;

/// 模拟线性套接字：非 `Copy`，因此分发时像真实描述符一样移动。
struct MockUnboundSock {
  /// 代替文件描述符的唯一标识。
  fd_id: usize,
}

/// 由套接字标识派生的确定性对端地址。
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// 由无界通道支撑的唤醒句柄。
///
/// 在睡眠重查与挂起之间发出的唤醒会留在队列中，因此
/// 工作线程不会在已经发生的通知上阻塞。
#[derive(Clone)]
struct ParkWake {
  /// 唤醒已挂起的工作线程。
  tx: Sender<()>,
}

impl ParkWake {
  /// 创建工作线程持有的接收端及对应句柄。
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// 为从不挂起的核创建句柄。
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// 解除等待线程挂起的本地任务唤醒器。
struct ThreadWake {
  /// 阻塞在 `block_on` 中的线程。
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// 在调用线程上驱动 `fut` 直到完成。
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// 为单个核排空派生作业与本地任务，直到 `stop` 置位。
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` 先运行排队作业，再在睡眠门的全屏障下
    // 重查收件箱与本地队列，然后才允许挂起。
    let may_park = worker.run_step(BUDGET, || ctx.has_queued());
    ctx.drive_budget(BUDGET);
    if may_park {
      if !ctx.has_queued() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep();
    }
  }
}

/// 在 `SPAWN_CORE` 上运行 `!Send` future 并等待结果。
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // 内层结果报告已入队任务的唤醒结果；即便需要重试唤醒，句柄仍然有效。
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // 两个 `Rc<Cell>` 局部变量使该 future 成为 `!Send`；二者都只在
      // 工作核上创建和使用，绝不在调用线程上。
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // 释放挂起的工作线程，让其循环观察到停止标志。
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// 以二次随机选择分发模拟套接字，并检查负载释放。
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // 核 0 充当接受者：每个套接字由二次随机
  // 策略选定，并经目标核的有向环移动。
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // 每个端口排空发往自己核的套接字。
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // 丢弃接纳的套接字释放全部守卫，并把负载表归零。
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## 设计背景

跨核通信有两种常见做法：共享一个全局队列，或者为每对核心建立独立通道。共享队列需要全局同步，核心越多争用越重；独立通道把争用限制在一对核心之间，但 `core_cnt²` 条环的槽位内存可能远超实际通信量。`hio_mesh` 保留独立通道的无锁性质，同时把槽位分配推迟到首次写入：固定成本只有 `core_cnt²` 个环头部与 `core_cnt` 个唤醒门，实际成本随活跃定向对增长。空闲核心对既不分配槽位，也不产生缓存行争用。

睡眠门复用 `hio_queue::SleepGate`。生产者通过轻屏障探测状态，目标处于 `CORE_RUNNING` 或 `CORE_NOTIFIED` 时无需系统调用。消费者进入睡眠态后执行重屏障并重查队列，避免错过并发发布的工作。

只有将 `CORE_SLEEPING` 改为 `CORE_PENDING` 的生产者才调用后端，其他生产者等待结果再决定是否唤醒。后端接受唤醒后转为 `CORE_NOTIFIED`，失败则退回 `CORE_SLEEPING`。若消费者已经开始下一轮等待，上一轮的成功、失败或展开都不会改变当前认领。

套接字放置采用二次随机选择：每次只读取两个核心的松弛计数并选择较轻者，不需要全局锁，也不需要所有核心的原子快照。`CoreLoadTable` 的计数器各自独立，选择结果只是放置提示而非同步点；真正的正确性由 `OwnedConnGuard` 保证，环满、取消与关闭都会在信封析构时精确回滚一次占用。选择器状态随端口留在本核，`PowerOfTwo` 与 `RoundRobin` 为常数时间，`LeastLoaded` 为线性扫描。
