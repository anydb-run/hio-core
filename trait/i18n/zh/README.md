# hio_trait

hio 运行时的纯契约层，覆盖缓冲区移交、分散聚集、数据报批处理、硬件拓扑、跨核唤醒，以及平台、协议与文件驱动接口。

完成型系统调用在途期间仍需持有缓冲区，因此 `IoBuf` 把缓冲区拆成所有者令牌与内核所需的地址、长度，调用返回后再由令牌还原。

同布局令牌直接改写原堆缓冲区，拆解与还原不产生额外分配；令牌布局不同时改走独立令牌表，并在展开时恢复已拆元素。

## 核心特点

- 零外部依赖：除 `core` 与 `alloc` 外不引入任何 crate，错误与诊断手写，供上层透明转发。
- 单个缓冲零额外分配：`Vec<u8>`、`Box<[u8]>`、`Box<[u8; N]>`、`String` 与自定义定长帧的拆解只移交所有权。
- 容器原地改写：`Vec<B>` 与 `Box<[B]>` 在令牌与元素同布局时直接改写原堆缓冲区，异布局才单独分配令牌表；拆解中途恐慌展开会还原已产生的令牌，不泄漏元素。
- 平台无关接口：探测、绑核与唤醒由各系统后端实现；`closed` 与超长数据报的原始错误码取自平台 ABI（unix 为 `EBADF`，Windows 为 `ERROR_INVALID_HANDLE` 与 `WSAEMSGSIZE`），没有系统码的裸机目标使用非零哨兵，避免与只带分类的 `Other` 错误混淆。
- 单路径导出：全部公开类型从 crate 根直接导入，例如 `hio_trait::UdpBatch`。
- 编译期布局断言：`assert_size!` 与 `assert_align!` 用于固定关键结构的字节尺寸与对齐。
- 辅助排空钩子：`AuxDrain` 让就绪循环在入睡与醒来时排空池、计时器等附属工作，`release` 默认空实现。
- 活跃水位：`EwmaWatermark` 用整数指数滑动平均给出回收目标，分页 slab 与缓冲池共用同一套平滑与峰值处理。
- 两级位图：`BitDir` 把前 64 位内联、其余放进溢出字与摘要字，`lowest` 一次 `trailing_zeros` 定位最低空闲位。

## 使用与接口

```rust
use std::slice::from_raw_parts;

use hio_trait::{IoBuf, IoSliceRaw, IoVecBuf};

fn main() {
  // 读侧：内核拿到地址，令牌维持所有者存活。
  let text = String::from("hello");
  let (raw, head, len) = text.into_raw();
  // SAFETY: `head` 覆盖 `raw` 持有的 `len` 个已初始化字节。
  let seen = unsafe { from_raw_parts(head, len) };
  assert_eq!(seen, b"hello");
  // SAFETY: `raw` 来自对 `String` 的对应 `into_raw` 调用。
  let text = unsafe { <String as IoBuf>::from_raw(raw) };
  assert_eq!(text, "hello");

  // 分散聚集：每个缓冲对应一个表项，令牌留在栈上。
  let buf_li = [b"GET ".to_vec(), b"/index HTTP/1.1\r\n\r\n".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: `raw` 持有元素分配期间，每个表项始终有效。
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  assert_eq!(first, b"GET ");
  // SAFETY: `raw` 来自对应的 `into_raw_vec` 调用。
  let _buf_li = unsafe { <[Vec<u8>; 2] as IoVecBuf>::from_raw(raw) };
}
```

完整演示见 [examples/raw_round_trip.rs](https://atomgit.com/anydb/hio-core/blob/main/trait/examples/raw_round_trip.rs)。

## 接口

缓冲、分散聚集与批处理特征均为 `unsafe`：实现者必须保证地址在借用期内稳定，且令牌完整持有分配所有权。

### 缓冲移交

`IoBuf` 只读缓冲。

- `as_init`：已初始化前缀。
- `buf_ptr` / `buf_len` / `is_empty`：前缀的地址、长度与空判断。
- `into_raw`：拆成所有者令牌、地址与长度。
- `from_raw`：由令牌还原缓冲区，同时接受读写两条拆解路径产生的令牌。

`IoBufMut` 可写缓冲，继承 `IoBuf` 与 `SetLen`。

- `as_uninit`：整段容量的未初始化视图。`unsafe` 方法，调用方必须保证返回后到下一次调整长度前，可见前缀保持已初始化。
- `buf_mut_ptr` / `buf_cap`：可写地址与总容量。
- `into_raw_mut`：拆成令牌、可写地址与整段容量。

`SetLen` 调整可见的已初始化长度。

- `set_len`：新长度不得超过容量，其下字节必须已初始化；无剩余容量的缓冲保持整段可见。

`IoBuf` 实现于 `Vec<u8>`、`Box<[u8]>`、`Box<[u8; N]>`、`String`、`&'static [u8]` 与 `&'static str`；`IoBufMut` 与 `SetLen` 只实现于前三种。

### 缓冲恢复守卫

`RawGuard<R, F>` 持有拆解令牌与复原回调，操作完成或未来被取消都恰好复原一次。

- `new`：登记令牌与回调。
- `disarm`：取出令牌并解除守卫，回调不再运行。

`BufRawGuard` / `VecRawGuard` / `VecMutRawGuard` / `BatchRawGuard` / `BatchMutRawGuard` 把回调固定为对应特征的 `from_raw`，供后端在完成路径与取消路径共用同一复原点。

### 分散聚集

`IoSliceRaw` 与 `IoSliceMutRaw` 是对应 `iovec` 的 `#[repr(C)]` 表项，各自提供空表项常量 `EMPTY`；`WSABUF` 布局不同，需逐字段转换。

`IoVecBuf` 只读缓冲向量。

- `vec_len` / `total_len`：元素数量与已初始化长度之和。
- `into_raw_vec`：写入 `min(vec_len, dst_li.len())` 个表项，返回写入数量。
- `from_raw`：由令牌还原容器。

`IoVecBufMut` 可写缓冲向量。

- `vec_len` / `total_cap`：元素数量与容量之和。
- `into_raw_mut_vec`：写入 `min(vec_len, dst_li.len())` 个可写表项。
- `from_raw`：由令牌还原容器。
- `set_vec_len`：按顺序分配总长度，后续元素置零。

`[B; N]` 把令牌放在栈上；`Vec<B>` 与 `Box<[B]>` 在令牌与元素同布局时原地改写，异布局才另建令牌表。

### 数据报批处理

`UdpBatch` 单次调用发送的数据报批次。

- `batch_len` / `batch_cap`：当前数据报数量与最大槽位数。
- `into_raw_batch`：同时写入负载表项与目的地址，写入数量取 `batch_len`、负载表与地址表三者的最小值。
- `from_raw_batch`：由令牌还原批次。

`UdpBatchMut` 单次调用接收的数据报批次。

- `batch_len` / `batch_cap`：槽位数量与最大槽位数。
- `into_raw_mut_batch`：写入可写负载表项。
- `from_raw_mut_batch`：由令牌还原批次。
- `set_batch_len`：按顺序应用元数据，未报告的尾部槽位置零，不改变 `batch_len`。

`UdpPktMeta` 单个数据报的完成元数据。

- `addr`：接收时的源地址或发送时的目的地址。
- `len`：负载长度。
- `gso_seg`：接收侧卸载报告的段字节大小，不是段数。
- `ecn`：数据报的显式拥塞通知位。
- `truncated`：内核是否把数据报裁到接收缓冲，无法观测截断的后端保持 `false`。

### 硬件拓扑与绑核

`Topology` 描述进程可用的逻辑核，并按放置策略选出绑核目标。

- `probe`：探测本机拓扑。
- `allowed_cpu_li`：进程可运行的核子集，已反映容器 `cpuset` 与 `taskset` 限制。
- `select_core_li`：按 `Placement` 选至多 `cnt` 个核；`cnt` 为 0 或可用集为空时返回空表。
- `pin_current` / `pin_verify`：把当前线程绑到指定核，并回读校验。

`Placement` 默认 `PerfCoreFirst`：先取全部性能核主线程，再取能效核主线程，最后补足两类核的超线程兄弟；`Auto` 先铺满物理核再用兄弟核，不分大小核；`PinList` 保持调用方顺序，丢弃可用集之外的编号，重复编号只留首次出现。

`CpuInfo` 记录 `id`、`kind`（`Perf` / `Eff`）、`numa` 与 `smt_group`；同一物理核的线程共享 `smt_group`。`CoreId` 与 `NumaId` 是对应的标识类型。

### 硬件自适应档位

`HardwareProfile` 是纯 `Copy` 数据的调优策略：`Cap` 说明后端能做什么，档位说明这次运行打算怎么用。`derive` 从允许核快照与 `ProfileEnv` 的基页、预设推导全部字段，不持有 `Vec`，失败一律回退到保守值；低功耗与 cgroup 配额由运行时构建器用于覆盖显式轮询请求。

- 页与对齐：`page_byte = max(4096, 环境基页)`，`io_align = max(4096, page_byte)`。
- 核与 NUMA：统计性能核、能效核与不同 NUMA 节点数，两处去重计数用栈上位图完成，不分配堆内存；允许集含同一物理核的 SMT 兄弟时视为有超线程。
- 阻塞池：允许核不超过 2 个时上限为 1；否则取 `clamp(max(1, 性能核数), 1, min(16, 允许核数))`；允许核不少于 32 个时空闲超时提高到 30 秒，其余为 10 秒。
- 退避：允许核不超过 16 个时 `yield_limit = 5`，更多为 1；超线程不影响该深度；`spin_limit = 6`。
- 环深度：`sq_cap = clamp(next_pow2(max(1, 允许核数) * 32), 64, 4096)`，`cq_mult = 2`。
- 预设：`Balanced` 保持 `Interrupt`；`Latency` 保持 `Interrupt`，只缩短时间轮刻度并收紧在途预算，因为内核 SQPOLL 与用户态忙轮询在请求/响应回环上都更慢（issue 209）；`LowMemory` 下调环深、阻塞池上限与在途预算；`Throughput` 上调环深、公平份额与在途预算。低功耗始终强制 `Interrupt` 并关闭 NAPI。

`to_driver_cfg` 把环深与等待策略写入 `DriverCfg`，保留其中的描述符与批处理选择。线程铺放在调用点由 `pin_cpu` / `pin_li` 或显式 `Placement` 决定。

### 跨核唤醒与析构票据

每核独占自己的 `!Send` 任务状态，异核与外部线程不能释放它。`DropTicket` 只把指针与其释放函数送回创建核，由该核线程执行。

- `RemoteWake`：`wake` 中断目标核事件循环；`wake_from_core` 默认转发到 `wake`，后端可特化走直发路径。
- `DropReturn::send_ticket`：生产者把票据投回目标核；失败时取回票据，可重试或留待属主核可达时再释放。
- `WakeSink`：目标核侧的票据队列，`drop_return` 取生产者句柄，`drain_ticket_li` 逐张执行并返回数量，`has_pending` 供主循环判断是否需要排出；闭包必须执行或持有票据，丢弃即泄漏其守护的分配。
- `DropTicket`：不安全的 `new` 包装指针与释放函数，`exec_on_owner` 在属主核执行；既非 `Copy` 也非 `Drop`，同一票据无法执行两次，丢弃是显式泄漏，而不是在错误线程静默释放。

### 平台与公共网络

`Platform` 选定一次后端，关联 `Topo`、`Wake` 与 `Driver`。

- `probe_topo`：探测硬件拓扑。
- `new_driver`：按 `DriverCfg` 创建事件循环驱动与唤醒句柄，驱动以 `Rc` 返回并留在创建它的线程。

`IoDriver` 由单核线程驱动。

- `CAP` / `cap`：`Cap` 静态描述后端的循环族与可选能力，包括 `direct_io`、`fixed_fd`、`fixed_buf`、`ktls`、`send_file`、`uds_pass`、`shm`、`watch`、`mount_watch`、`proc_spawn`、`tty`、`sqpoll`、`iopoll`、`napi` 与信号集合 `signal`。`CAP` 是编译期承诺，`cap()` 是运行时探测后的有效值。
- `has_dirty_reclaim`：动态状态，表示当前是否持有脏缓存或池化缓冲；它不是静态 `Cap`，缓存全干净时后端即使支持回收也返回 `false`。
- `flush_submit`：提交排队操作，返回交给内核的数量；每轮提交多少由 `submit_all` 决定。
- `submit_wait`：先提交再等待完成，`None` 等到完成、唤醒或信号，`Some` 限定等待时长。
- `reclaim_idle`：空闲回收钩子，约每秒一次，默认空实现。
- `local_wake`：取得该循环的唤醒句柄。

`DriverCfg` 描述环容量，跨后端通用。

- 默认 `sq_cap` 为 256，`cq_mult` 为 2，`fixed_fd_cap` 为 0，`submit_all` 为 `true`，`inline_open` 与 `inline_probe` 为 `true`，`setup_tier` 为 `Auto`，`poll_mode` 为 `Interrupt`，`napi` 为 `false`。
- `cq_mult` 是完成队列相对提交队列的倍数，大于 1 可吸收循环繁忙时到达的完成。
- `fixed_fd_cap` 为 0 时关闭描述符固定注册，后端退回逐操作提交描述符。
- `submit_all` 为真时每轮提交全部排队操作，否则分批提交。
- `inline_open` / `inline_probe` 允许后端在提交线程完成本地 open 与小缓冲传输；需要每个 open 或传输都可取消时关闭。
- `setup_tier` 选择 `io_uring` 的 setup 档位，`fallback_li` 是给出从高到低回退链的 `const fn`。
- `poll_mode` 为 `Interrupt`、`BusyPoll { us }`、`SqPoll { idle_us }` 或 `IoPoll`；`napi` 与 `net_busy_poll_us` 控制网络忙轮询。
- `validate` 在分配环之前拒绝零容量、零轮询预算以及 `IoPoll` 与 NAPI 等冲突组合。

`NetDriver` 在 `IoDriver` 之上只约定句柄与缓冲池。

- 关联类型：可跨线程移动的 `UnboundSock`、驱动持有的 `Sock` 与 `BufPool`、池中取出的 `ManagedBuf`。
- `sock_open` / `sock_adopt`：前者在驱动所在线程打开并配置未注册句柄，返回的 `UnboundSock` 可跨线程移动；后者在目标核线程接管，每个句柄只接管一次。
- `sock_from_std_tcp` / `sock_from_std_udp`：接管已连接或已绑定的标准库句柄，不重开描述符。
- `buf_pool_new`：创建 `buf_cap` 个 `buf_len` 字节的缓冲池。
- `buf_acquire`：从池中取一块托管缓冲；默认返回不支持，后端按需覆写，调用方据此回落到自带缓冲。
- `sock_close`：关闭句柄，并在内核释放描述符后完成。
- `sock_drop`：同步析构契约，默认直接丢弃句柄。上层析构经它在调用线程零分配释放，不排队任务，也不要求事件循环在运行；后端可覆写以立即归还登记表或就绪槽位。

`Domain` 为 `V4` / `V6`，`from_addr` 由地址取族。`SockType` 为 `Stream` / `Dgram`。`SockCfg` 描述打开时的选项：`reuse_addr`、`reuse_port`、`nodelay`、`snd_buf`、`rcv_buf` 与 `v6_only`，默认全关或 `None`，由系统决定。

### 正交协议与文件驱动

`TcpDriver` 在 `NetDriver` 之上提供字节流操作。

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`。
- `tcp_accept_unbound`：返回未注册句柄与对端地址，句柄稍后由 `sock_adopt` 接管。
- `tcp_connect` / `tcp_connect_with`：后者可在握手内携带首段负载，无法携带的后端在连接完成后发送。
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`：最后一个直接从池中取回 `ManagedBuf`，不再返回字节数。
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`：零拷贝不可用时回退到普通发送，返回交给内核的字节数，不承诺未复制。
- `tcp_shutdown`：按 `Shutdown` 半关或全关。

`AsDriverSock<D>` 从套接字包装暴露驱动与句柄：`driver` 返回 `&Rc<D>`，`driver_sock` 返回 `&D::Sock`。

`KtlsKey` 保存内核 TLS 卸载的密钥材料：`version`、`cipher`、`key`、`iv`、`salt` 与 `seq`；密钥与初始向量的有效长度由 `cipher` 经 `KtlsCipher::key_len` / `iv_len` 派生，`key_slice` / `iv_slice` 只返回有效字节；`Debug` 隐藏密钥；析构用 volatile 写清零。`KtlsVersion` 为 `Tls12` / `Tls13`，`KtlsCipher` 为 `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`。

`AsKtlsFd` 提供可选卸载：`ktls_supported` 默认返回 `false`，`ktls_raw_fd` 返回 `None`，`install_ktls` 返回不支持；`&T` 与 `&mut T` 自动转发。

`UdpDriver` 同时提供异步与非阻塞两条路径。

- `udp_bind` / `udp_connect` / `udp_local_addr`；连接后可用更便宜的已连接数据报调用。
- `set_gro` / `gso_max_seg` / `set_tos_ecn`：后端可接受后忽略；`gso_max_seg` 是每段负载字节数，1 表示不可用。
- `udp_recv_from` / `udp_send_to`：单个数据报。
- `udp_recv_connected` / `udp_send_connected`：已连接套接字省略对端地址；接收侧只返回字节数，内核已过滤其它来源。
- `udp_recv_meta_from`：单个数据报及其源地址、卸载段长与 ECN 位；无附加数据的后端报告零值。
- `udp_recv_managed_from`：从池中取块接收一个数据报，返回元数据与池化缓冲；默认走取块加单发路径，`io_uring` 用内核 multishot 覆写。
- `try_send_connected` / `try_recv_connected`：非阻塞的已连接收发，分别省略目的地址与源地址。
- `udp_recv_batch` / `udp_send_batch`：返回数据报数量，不是字节数。接收批中任一使用中的槽位容量为零时整批拒绝，不发起系统调用，不吞掉排队的数据报。
- `udp_send_gso`：按 `seg_size` 切成连续段，返回负载总字节数，不是段数。
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`：只尝试一次，仅 `WouldBlock` 或 `EAGAIN` 返回 `None`。
- 批处理策略由 `udp_empty_cap_err`、`check_udp_cap`、`check_udp_batch_cap` 与 `batch_send_cnt` 统一给出：空接收槽与没有目的地址的发送批都按 `InvalidInput` 拒绝，单地址发送批广播到该地址。

`UdsDriver` 用路径统一本地流。

- `uds_bind`：创建并绑定监听句柄，直接由驱动持有。
- `uds_listen` / `uds_accept_unbound` / `uds_connect`。
- `uds_recv` / `uds_send` / `uds_shutdown`。
- `UdsHandlePassDriver`：原子随报文发送和接收原生句柄列表。

`WatchDriver` 与 `MountWatchDriver` 将系统监控与卷挂载变动并入同一事件循环。

- `WatchDriver`：`dir_watch_open`/`dir_watch_next`/`dir_watch_close`、`proc_wait_exit` 与 `raw_fd_wait`。
- `MountWatchDriver`：`mount_watch_open`/`mount_watch_next`/`mount_watch_close` 与 `mount_list`（`Mounted`/`Unmounted`/`Remounted`/`Overflow`）。
- `diff_mount_li`：合并两份按挂载点排序的快照，追加/移除/重挂载各一条事件；容量变化不算重挂载。
- `sort_mount_li`：按挂载点原始字节排序，每个挂载点只留最后一条（栈叠挂载的可见层），满足 `diff_mount_li` 的有序前提。
- `diff_mount_snapshot`：在一次通知后把新快照并入事件流（先补 `Overflow`，再与新基线做差分），供各平台挂载监听复用。

`ProcSpawnDriver` 与 `TtyDriver` 提供跨平台进程派生与终端模式契约，其中 `ProcSignal` 涵盖 `Interrupt`、`Terminate`、`Kill`、`Suspend` 与 `Resume`。

`FsDriver` 在 `IoDriver` 之上提供文件与目录操作。

- 无缓冲打开由 `Cap::direct_io` 表示；为真时调用方才尝试 `OpenOpt::direct`，具体设备仍可能拒绝。
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`。
- `file_close`：消费句柄，关闭后再使用是编译错误。
- `file_drop`：同步析构契约，默认直接丢弃句柄。`File` 析构时经它在调用线程零分配释放，与 `file_close` 构成双轨；后端可覆写以同步归还描述符与锁状态。
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`。

`OpenOpt` 描述打开选项：`read`、`write`、`create`、`create_new`、`truncate`、`append`、`direct`、`no_cache` 与 `mode`，默认不请求任何权限，`mode` 默认 `0o666`。`OpenOpt::validate` 是所有后端共用的唯一合法性校验，规则与 `std::fs::OpenOptions` 一致：至少授予 read/write/append 之一；create、create_new 或 truncate 需要 write 或 append；append 与 truncate 互斥。后端无法满足 `direct` 时打开失败，不会静默缓冲；`no_cache` 可被忽略。

`SyncMode` 为 `Data`、`Barrier` 与 `Full`，后者最强，设备更弱时执行可得的最强刷新并报告成功。`Advise` 为 `DontNeed`、`Sequential` 与 `Random`。

`FileStat` 含 `size`、`is_file`、`is_dir` 与 `mtime_ns`，修改时间为有符号纳秒，可能早于纪元。`DirEntry` 含 `name`、`is_file` 与 `is_dir`，`name_str` 在名字非 UTF-8 时返回 `None`。

`AsDriverFile<D>` 暴露 `driver` 与 `driver_file`。`SendFileDriver` 同时要求 `TcpDriver` 与 `FsDriver`，`send_file_raw` 把文件区间送到流句柄，返回传输字节数。

### 流特征与调度钩子

流特征只租借所有权，返回的 future 均不带 `Send` 约束，`use<..>` 精确捕获借用，因此包装类型可以跨 `.await` 持有 `&mut`。

`AsyncReadRent` 顺序读入自有缓冲区。

- `read`：成功时 `Ok(n)` 落在 `0..=buf_cap()`，缓冲区以这 `n` 字节为已初始化前缀；`Ok(0)` 表示输入结束或未提供容量。
- `&mut T` 自动转发。

`AsyncReadRentVec` 在 `AsyncReadRent` 之上增加散聚读。

- `read_vec`：跨元素按顺序写入，等价于对拼接后的缓冲执行一次 `read`。
- 只有传输契约本身支持散聚的类型实现该特征；Unix 域流只实现连续读，泛型代码在编译期即可拒绝它。

`AsyncWriteRent` 从自有缓冲区顺序写出。

- `write`：一次调用至多一次提交，短计数正常；`Ok(0)` 表示缓冲区为空或接收端不再接受。
- `flush`、`shutdown`。
- `&mut T` 自动转发。

`AsyncWriteRentVec` 在 `AsyncWriteRent` 之上增加散聚写。

- `write_vec`：一次提交多个缓冲。
- 与散聚读一样，仅由支持向量写的传输实现。

`AsyncReadAtRent` 以 `&self` 在偏移处读取，不推进文件游标；`&T` 与 `&mut T` 均转发。

`AsyncWriteAtRent` 以 `&self` 在偏移处写入，允许对同一句柄的不相交区段并发写入；`&T` 与 `&mut T` 均转发。

`AsyncReadManaged` 借出只读窗口，避免逐字节复制。

- `fill_buf`：返回立即可读的窗口，空窗口表示输入结束，借用期间流不可再动。
- `consume`：从上一个窗口头部退役 `amt` 字节；不得超过该窗口长度，实现可以截断或恐慌。
- `&mut T` 自动转发。

`AsyncReadable` 允许流在空闲等待阶段不锁定或分配接收缓冲，直至可读信号就绪。

- `has_buffered_read`：指示流自身接收窗内是否仍有尚未消费的明文/字节。
- `readable`：等待直到流变为可读、对端关闭或出错；仅等待就绪通知，不消费数据。

`idle` 特性下，`IdlePoll::idle_check_poll` 在取回连接、移除槽位之前核对轮询器。使用驱动本地编号的后端应拒绝异驱动轮询器，保留原连接和元数据。默认实现直接成功。

`LocalSpawn` 在所属核排队一个装箱任务，任务不带 `Send`，可捕获 `Rc` 与 `RefCell` 等单线程状态；`&T` 与 `Rc<T>` 转发。

`Clock` 从所属核读取单调纳秒，原点任意，只可与同一时钟的读数比较；`&T` 与 `Rc<T>` 转发。

`ReclaimHook` 订阅循环的低频空闲回收，`on_reclaim` 接收 `now_ns` 并由钩子决定释放多少状态；`has_reclaim` 报告是否仍有内存可释放，`is_alive` 供弱适配器在属主已析构时返回 `false`，循环据此决定是否继续安排回收期限；方法取 `&self`，可直接以 `Rc<dyn ReclaimHook>` 注册；`&T` 与 `Rc<T>` 转发。

### 错误与结果

`BufResult<T, B>` 是 `(IoResult<T>, B)`，其中 `IoResult<T> = Result<T, IoError>`；即使失败也把缓冲区一起归还，可直接 `let (res, buf)` 解构。

`ErrorKind` 是系统失败的便携分类，判别式固定为 `repr(u8)`，与 `IoError` 一起构成 ABI。它覆盖运行时实际处理的稳定标准库分类，另有 hio 补充的 `MessageTooLong`、`DirectoryNotEmpty`、`NetworkUnreachable` 与 `HostUnreachable`；`from_std` / `to_std` 给出种类级映射，`MessageTooLong` 则在 `io::Error` 转换时按平台 `EMSGSIZE` / `WSAEMSGSIZE` 原始码恢复，`to_std` 将其归入 `InvalidInput`。

`IoError` 固定八个字节：一字节 `ErrorKind` 分类加原始系统码，不分配。`new` 不带系统码，`from_os` 保留原始码，`closed`、`would_block`、`invalid_input` 是常用构造；`kind` 与 `raw_os_error` 读回分类与代码，`Display` 输出静态英文描述，启用 `std` 时与 `io::Error` 双向转换。

`assert_size!` 在编译期固定字节尺寸：`assert_size!(T, 64)` 精确等于 64，`assert_size!(T <= 24)` 只禁止超过 24。

`assert_align!` 在编译期固定对齐：`assert_align!(T, 64)` 要求对齐恰为 64 字节。

## 按模块运行测试

在工作区根目录执行 `cargo nextest run -p hio_trait --test driver` 验证驱动接口。将 `driver` 换成 `buffer` 可验证缓冲区所有权和流接口，换成 `platform` 可验证平台约定和布局断言。各模块仍按原有平台和特性条件编译。
