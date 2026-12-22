# hio_mock

hio 的确定性混沌后端，为单核事件循环提供可复现的故障注入、纯内存文件系统与网络，以及手动推进的时钟。它把完成型操作的提交、完成、取消与回收放在同一条测试循环里，让零拷贝、缓冲租借和页回收这些路径可以在没有真实内核的情况下反复验证。

## 性能评测

${ ./bench.md }

## 核心特点

- 单核故障注入：全部操作在同一条线程的驱动上排队，按种子注入乱序完成、短传输、托管缓冲耗尽与迟到完成。
- 分页槽表：`PagedSlab` 以 4KB 页容纳 64 个在途槽，全空页按指数移动平均水位在周期回收或手动回收时释放；回收抬升 `gen_floor`，迟到的完成不会命中复用槽。
- 两段式零拷贝：`tcp_send_zc` 先收到带 `MORE` 的完成，缓冲区仍由内核持有，随后 `NOTIF` 才唤醒任务并交回同一块；任务被丢弃时，`hio_slab::RawGuard` 令牌把所有权留在槽里，通知到达才释放。
- 能力对齐：`cap()` 只声明真实实现的能力，内存网络没有内核 TLS 描述符，因此 `ktls` 为假。
- 纯内存后端：`MockFs` 保存目录树与文件内容，`MockNet` 用字节环连接流端点，数据报支持批量收发、分段卸载、已连接收发（`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`）、TTL 与显式拥塞通知位。
- 内存态信号注入：`SignalState` 用槽位自由列表维护 `MockSignal` 监听，`inject_signal` 与 `inject_signal_err` 按信号位图锁存投递和故障，连续 `await` 之间不丢事件，无需系统调用与原子指令。
- 手动时钟：`MockClock` 不读操作系统时间，由测试循环按步推进，驱动每步固定前进一毫秒。
- 种子可复现：同一 `ChaosCfg` 种子产生同一条故障序列，计数器与槽页变化可以逐次比对。

## 文件布局

| 文件                     | 内容                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | 模块导出，公开接口都从包根导入。                                              |
| `src/chaos.rs`           | `ChaosCfg`、`ChaosStat`、`is_enobufs` 与随机流。                              |
| `src/clock.rs`           | `MockClock` 与每毫秒的纳秒常量。                                              |
| `src/wake.rs`            | `MockWake`、线程本地唤醒登记与驱动编号。                                      |
| `src/signal.rs`          | `SignalState`、`MockSignal` 与信号槽自由列表。                                |
| `src/topo.rs`            | `MockTopo` 与固定的 12 处理器布局。                                           |
| `src/fs/`                | `MockFs` 纯内存目录树与 `MockFile` 句柄。                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` 与 `FsBulkDirDriver` 的内存实现。                     |
| `src/net.rs`             | `MockNet`、`MockBufPool`、`MockManagedBuf`、`MockSock` 与 `MockUnboundSock`。 |
| `src/net_ext.rs`         | `NetExtDriver` 的调优、窥探与散列数据报。                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`、`ShmDriver` 与 `TtyDriver` 模拟，以及 `MockSpawnRecord` / `MockShm` / `MockRawGuard`。 |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`、`WatchDriver` 与 `UdsHandlePassDriver` 模拟。 |
| `src/ext.rs`             | `ExtChaosCfg`、`ExtChaosStat` 与扩展故障注入计数。                            |
| `src/driver/`            | `MockDriver`、`MockPlatform`、操作队列与各类异步任务。                        |
| `examples/mock_chaos.rs` | 完整演示：拓扑、零拷贝、取消、文件、租借缓冲、页回收与时钟。                  |

## 使用与接口

```rust
//! 在单线程上驱动确定性混沌后端：探测模拟拓扑，用两段式零拷贝发送，
//! 在内核仍持有缓冲时取消 future，把模拟文件流式送入模拟套接字，
//! 租用托管接收缓冲并收缩 4KB 槽页。

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its scenario report to stdout"
)]

use core::num::NonZeroU32;
use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IntoPathView, IoDriver, NetDriver, OpenOpt, Placement,
  Platform, SendFileDriver, TcpDriver, Topology,
};

/// 可复现故障流的种子。
const SEED: u64 = 0x5eed_cafe;
/// 零拷贝演示的负载。
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// 写入模拟文件的负载。
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// 送入托管接收的负载。
const MANAGED_TEXT: &[u8] = b"managed receive";
/// 一个模拟毫秒的纳秒数。
const NS_PER_MS: u64 = 1_000_000;
/// 页收缩演示中提交的槽位数，超过两个 4KB 页。
const BURST_CNT: usize = 130;

/// 在循环步进之间轮询 `fut`，直到完成。
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// 打印 12 个 CPU、两个节点的拓扑与一次核心放置。
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// 执行两段式零拷贝发送并交回同一块缓冲。
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // 第一阶段：内核投递 `MORE` 并保留缓冲。
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // 第二阶段：`NOTIF` 唤醒 future 并交回同一块缓冲。
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// 在内核仍持有缓冲时丢弃零拷贝 future。
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // future 已消失，但槽位仍持有缓冲。
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// 写入模拟文件、预留空间并把它流式送入模拟套接字。
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(
    driver,
    driver.file_open(Path::new("/mock.bin").into_path_view(), opt),
  )
  .expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// 租用托管接收缓冲并容忍注入的耗尽。
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// 填满若干槽页，再把空闲页归还分配器。
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // 等待回收页的迟到完成到达并被丢弃。
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// 读取两个时钟并手动推进驱动时间。
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// 打印混沌引擎收集的计数器。
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(NonZeroU32::new(2).unwrap())
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

完整可运行演示见 [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs)。

## 接口

### 驱动与平台

`MockPlatform` 实现 `Platform`：`probe_topo` 返回 `MockTopo`，`new_driver` 返回驱动与唤醒句柄；关联类型 `Topo`、`Wake` 与 `Driver` 分别是 `MockTopo`、`MockWake` 与 `MockDriver`。

`MockDriver` 持有整条测试循环的状态，只能在创建它的线程上使用。

- `new` / `with_chaos`：按 `DriverCfg` 创建平静驱动，或附带显式混沌配置；两者都返回 `Rc<Self>` 与 `MockWake`。非法 `DriverCfg` 几何在注册任何驱动状态前即以 `InvalidInput` 拒绝。
- `tick`：把暂存队列送入在途列表并推进一步，返回本步完成的操作数量。
- `advance_clock` / `now_ns`：手动推进或读取模拟时间。
- `chaos_stat`：取回计数器快照。
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`：在途槽数、4KB 页数、代号起点与累计回收页数。
- `raw_wait_slot_cnt`：原始就绪等待槽数量，为零表示没有槽泄漏。
- `tcp_pair` / `uds_pair`：创建一对已连接的流端点。
- `set_direct_io`：选择是否接受无缓冲打开。
- `take_wake_cnt` / `take_wake_record`：读取并清零本地唤醒记录；后者同时返回最近一次在属主线程经 `wake_from_core` 登记的来源核心。
- 实现 `Clock`：`now_ns` 转发到模拟时钟。
- 实现 `IoDriver`：`flush_submit` 搬移暂存队列，`submit_wait` 只推进一个虚拟步并忽略 `timeout`，`reclaim_idle` 立即回收空闲页，`local_wake` 返回指向本循环的唤醒句柄。mock 不 park 真实线程：网络与文件状态都属于属主线程，两步之间没有能完成操作的外部来源；远端唤醒只 `unpark` 属主线程，必须真实 park 才能观察。真实阻塞还会破坏确定性并让 Miri 无法检查，因此等待语义需要调用方轮询完成并再次推进，不能按内核 `submit_wait` 的阻塞语义理解。
- 同时实现 `NetDriver`、`TcpDriver`、`UdpDriver`、`UdsDriver`、`SendFileDriver` 与 `FsDriver`，把文件与套接字请求排入同一在途列表。

文件打开或 TCP、UDS 接受连接完成后，如果调用方在领取结果前取消等待，驱动会释放对应的文件句柄或连接端点。

### 混沌配置与计数

`ChaosCfg` 描述故障率，百分比字段经 `with_*` 方法设置时截到 100。

- `seed`：可复现随机流的种子。
- `reorder_pct`：完成乱序的百分比。
- `short_io_pct`：传输被截短的百分比。
- `short_max_len`：短传输的最大字节数。
- `enobufs_pct`：托管缓冲分配失败的百分比。
- `zc_notif_delay_max`：零拷贝通知前的最大延迟节拍数，类型保证非零。
- `stale_cqe_pct`：留下迟到完成的百分比。
- `reclaim_every_tick`：每隔多少节拍回收一次空闲页，零表示关闭。
- `new`：平静配置，不注入故障；`Default` 等价于 `new(0)`。
- `stress`：高强度配置，乱序 40%、短传输 35%、短传输上限 64 字节、耗尽 15%、通知延迟 3 拍、迟到 30%、每 16 拍回收。
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`：逐项覆盖对应字段。

`ChaosStat` 保存计数器：`submit_cnt` 提交数，`complete_cnt` 完成数，`reorder_cnt` 乱序数，`short_io_cnt` 短传输数，`enobufs_cnt` 耗尽次数（池耗尽与注入耗尽都计入），`zc_more_cnt` 带 `MORE` 的首次完成数，`zc_notif_cnt` 通知完成数，`cancel_cnt` 在途任务被丢弃数，`orphan_drop_cnt` 被释放的孤儿槽数（完成时释放的孤儿槽与任意线程析构时释放的未领养端点都计入），`stale_cqe_injected_cnt` 注入的迟到完成数，`stale_cqe_ignored_cnt` 被丢弃的迟到完成数，`reclaim_page_cnt` 回收页数。

`is_enobufs` 判断错误是否为注入的耗尽：分类为 `OutOfMemory`，且系统码等于注入标记 `105`。错误值零分配，池耗尽与注入耗尽返回同一个错误。

### 拓扑

`MockTopo` 模拟 2 个非一致内存访问节点，每个节点有 2 个性能核与 2 个能效核，每个性能核带 2 个超线程兄弟，共 12 个逻辑处理器。

- `new` / `with_cpu_li` / `Default`：构造默认布局，或按调用方给出的处理器列表构造。
- `reset_pin`：清空当前线程的绑核记录。
- `Topology`：`probe` 返回固定布局，`allowed_cpu_li` 给出处理器列表，`pin_current` 记录当前处理器，`pin_verify` 核对记录。

### 唤醒

`MockWake` 是跨线程唤醒句柄，实现 `RemoteWake`。

- `wake` / `wake_from_core`：在属主线程上累加计数，`wake_from_core` 还会记录来源核心；在别的线程上两者都只调用 `Thread::unpark`，不改写登记表。
- 驱动销毁后到达的唤醒不会重建登记项，线程本地的登记表不会滞留。
- `MockDriver::take_wake_record` 读取并清零计数与最近来源核心；`take_wake_cnt` 只返回计数，同样会清零该记录。

### 时钟

`MockClock` 是不读操作系统时间的单调时钟。

- `new`：停在零时刻。
- `now_ns` / `tick_cnt`：当前纳秒数与已执行步数。
- `advance` / `advance_ns`：按时间间隔或纳秒数推进，饱和相加。
- `step_tick`：推进给定纳秒数并把步数加一。
- `Clock::now_ns`：与固有方法同名，转发到同一读数。

### 文件系统

`MockFs` 是 `FsDriver` 背后的纯内存实现：根目录为 `/`，路径按 `/` 与 `\` 切分并消解 `.` 与 `..`，每个打开的文件对应一个句柄，目录列表按名称排序。`MockFile` 绑定创建或接管它的驱动实例，不能跨线程传递。跨实例操作返回 `InvalidInput`，读写缓冲原样归还。

- 打开时检查 `direct`、`create`、`create_new` 与 `truncate`；父路径必须是目录，独占创建遇到已占用的名字（含悬空符号链接）返回 `AlreadyExists`，且不跟随末段链接。
- 仅追加打开即获得写权限，写入始终落在文件末尾；新建文件使用调用方传入的权限位，不应用宿主 umask，重新打开不改变已有权限。
- 读写按打开时的模式检查权限；追加写落在文件末尾；非空写入会零扩展文件；空写入返回零，长度与时间戳不变；`file_alloc` 只预留容量；`file_set_len` 调整长度；超出地址空间的长度被拒绝，预留失败返回内存不足。
- 调用 `file_close` 或丢弃句柄时立即释放句柄和区间锁。即使误用其他驱动关闭，原驱动仍会释放句柄，其他驱动的同号文件不受影响。
- 注册的原始句柄保持注册时的打开模式与 inode 存活，只能被接管一次，接管后的关闭释放原有引用。
- 目录操作覆盖创建、递归创建、删除文件、删除空目录、重命名、目录同步与列举；根目录不能删除或重命名，重命名不能把目录移入自身子树。源和目标是同一文件的硬链接时，重命名成功并保留两个名称。
- 路径不是合法 UTF-8、范围溢出地址空间、目录非空等情况映射为对应的 `io::ErrorKind`。

`FsDriver` 的关联类型 `File` 为 `MockFile`，方法包括 `file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`，以及 `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。

`SendFileDriver` 的 `send_file_raw` 从模拟文件读取指定区间并写入流端点，返回实际字节数。

### 缓冲池与套接字

`MockBufPool` 由 `NetDriver::buf_pool_new` 创建，保存固定数量的零初始化分块。

- `total_cap` / `buf_len` / `free_cnt`：分块总数、每块字节数与当前空闲数。
- 取块失败报 `ENOBUFS`，注入耗尽也走到同一错误；`buf_acquire` 与各条托管接收路径共享同一注入计数，因此 UDP 托管收包的池耗尽在 mock 中同样可见。
- `MockManagedBuf` 是租出的分块：`as_slice` 给出已初始化前缀，`cap` 给出整块容量，实现 `Deref`、`AsRef`、`Debug`、`IoBuf`、`IoBufMut` 与 `SetLen`；析构时把分块还给池。

`MockSock` 绑定创建或接管端点的驱动。跨实例收发、停泊或关闭会返回 `InvalidInput`，租借缓冲原样归还。关闭会消耗句柄，只释放原驱动上的端点。

`MockUnboundSock` 在本地新建时尚未分配端点，可以在另一驱动上接管。已接受的句柄带有端点，`sock_adopt` 会核对驱动与属主线程，外来句柄报 `Unsupported`。已接受但未领养的句柄无论在本线程还是其他线程析构，都把端点编号写入驱动的共享释放队列，由驱动下一步释放，符合 `UnboundSock` 的 `Send` 与线性所有权契约。

`NetDriver` 的方法有 `sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new` 与 `sock_close`，两个从标准库套接字接管的方法返回 `Unsupported`。

`TcpDriver` 覆盖 `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` 与 `tcp_shutdown`；`tcp_connect_with` 先连接再发送缓冲区。通配监听接受的连接以客户端拨号的目标作为本地地址，临时端口耗尽时绑定报 `AddrInUse`。未调用 `listen` 的流套接字上执行 accept 会以 `InvalidInput` 完成。

`UdpDriver` 覆盖 `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`、`udp_recv_from`、`udp_recv_connected`、`udp_recv_meta_from`、`udp_recv_batch`、`udp_send_to`、`udp_send_connected`、`udp_send_batch` 与 `udp_send_gso`，另有非阻塞的 `try_recv_from`、`try_recv_connected`、`try_send_to`、`try_send_connected`、`try_recv_batch`、`try_send_batch` 与 `try_send_gso`。`udp_recv_meta_from` 与批量路径报告同一份元数据：`len` 不超过接收缓冲容量，`truncated` 标记数据报被裁剪，段大小与 ECN 位原样保留；默认的 `udp_recv_managed_from` 经 `buf_acquire` 取块，与其他托管取块共享耗尽注入。默认分段负载为 1472 字节，数据报临时端口从 50000 起分配，耗尽时绑定报 `AddrInUse`。

`UdsDriver` 覆盖 `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` 与 `uds_shutdown`；路径监听表保证同一路径只能绑定一次，本地地址用未指定地址表示。

### 扩展混沌模拟

- `ExtChaosCfg` 与 `ExtChaosStat`：分别注入目录监听溢出（`watch_overflow_pct`）、乱序（`watch_reorder_pct`）、字节锁冲突（`lock_conflict_pct`）、UDS 句柄配额上限（`handle_quota_cap`）与控制报文截断（`cmsg_trunc_pct`）。
- 覆盖契约：`WatchDriver`、`MountWatchDriver`、`FsExtDriver`（inode、硬链、软链、范围锁、时间戳与向量读写）、`FsBulkDirDriver`、`NetExtDriver`、`UdsHandlePassDriver`、`ShmDriver`、`ProcSpawnDriver` 与 `TtyDriver`，全部保持单核无系统调用并适配 Miri 严格检查。
- 对应句柄：`MockDirWatch`、`MockMountWatch`、`MockShm`、`MockSignal`、`MockRawGuard`；`MockDriver::proc_record` 返回该 pid 的 `MockSpawnRecord`，记录程序、参数、环境、工作目录、继承句柄、已投递信号与挂起状态。

## 性能评测明细

${ ./bench/detail.md }
