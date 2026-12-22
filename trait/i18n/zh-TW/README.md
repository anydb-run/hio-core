[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio 運行時的純契約層，覆蓋緩衝區移交、分散聚集、數據報批處理、硬體拓撲、跨核喚醒，以及平台、協議與檔案驅動介面。

完成型系統呼叫在途期間仍需持有緩衝區，因此 `IoBuf` 把緩衝區拆成所有者令牌與核心所需的位址、長度，呼叫返回後再由令牌還原。

同布局令牌直接改寫原堆緩衝區，拆解與還原不產生額外分配；令牌布局不同時改走獨立令牌表，並在展開時恢復已拆元素。

## 核心特點

- 零外部依賴：僅標準函式庫，錯誤與診斷手寫，供上層透明轉發。
- 單一緩衝零額外分配：`Vec<u8>`、`Box<[u8]>`、`Box<[u8; N]>`、`String` 與自訂定長幀的拆解只移交所有權。
- 容器原地改寫：`Vec<B>` 與 `Box<[B]>` 在令牌與元素同布局時直接改寫原堆緩衝區，異布局才單獨分配令牌表；拆解中途恐慌展開會還原已產生的令牌，不洩漏元素。
- 零平台分支：不出現任何平台條件編譯，探測、繫核與喚醒由各系統後端實作。
- 單一路徑匯出：全部公開型別從 crate 根直接匯入，例如 `hio_trait::UdpBatch`。
- 編譯期布局斷言：`assert_size!` 與 `assert_align!` 用於固定關鍵結構的位元組尺寸與對齊。

## 使用與介面

```rust
use std::slice::from_raw_parts;

use hio_trait::{IoBuf, IoSliceRaw, IoVecBuf};

fn main() {
  // Read side: the kernel gets the address, the token keeps the owner alive.
  let text = String::from("hello");
  let (raw, head, len) = text.into_raw();
  // SAFETY: `head` covers `len` initialized bytes owned by `raw`.
  let seen = unsafe { from_raw_parts(head, len) };
  assert_eq!(seen, b"hello");
  // SAFETY: `raw` came from the matching `into_raw` call on a `String`.
  let text = unsafe { <String as IoBuf>::from_raw(raw) };
  assert_eq!(text, "hello");

  // Scatter/gather: one table entry per buffer, tokens stay on the stack.
  let buf_li = [b"GET ".to_vec(), b"/index HTTP/1.1\r\n\r\n".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: every entry stays valid while `raw` owns the element allocations.
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  assert_eq!(first, b"GET ");
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let _buf_li = unsafe { <[Vec<u8>; 2] as IoVecBuf>::from_raw(raw) };
}
```

完整示範見 [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs)。

## 介面

緩衝、分散聚集與批次處理特徵均為 `unsafe`：實作者必須保證位址在借用期內穩定，且令牌完整持有分配所有權。

### 緩衝移交

`IoBuf` 唯讀緩衝。

- `as_init`：已初始化前綴。
- `buf_ptr` / `buf_len` / `is_empty`：前綴的位址、長度與空判斷。
- `into_raw`：拆成所有者令牌、位址與長度。
- `from_raw`：由令牌還原緩衝區，同時接受讀寫兩條拆解路徑產生的令牌。

`IoBufMut` 可寫緩衝，繼承 `IoBuf` 與 `SetLen`。

- `as_uninit`：整段容量的未初始化檢視。
- `buf_mut_ptr` / `buf_cap`：可寫位址與總容量。
- `into_raw_mut`：拆成令牌、可寫位址與整段容量。

`SetLen` 調整可見的已初始化長度。

- `set_len`：新長度不得超過容量，其下位元組必須已初始化；無剩餘容量的緩衝保持整段可見。

`IoBuf` 實作於 `Vec<u8>`、`Box<[u8]>`、`Box<[u8; N]>`、`String`、`&'static [u8]` 與 `&'static str`；`IoBufMut` 與 `SetLen` 只實作於前三種。

### 分散聚集

`IoSliceRaw` 與 `IoSliceMutRaw` 是對應 `iovec` 的 `#[repr(C)]` 表項，各自提供空表項常數 `EMPTY`；`WSABUF` 布局不同，需逐欄位轉換。

`IoVecBuf` 唯讀緩衝向量。

- `vec_len` / `total_len`：元素數量與已初始化長度之和。
- `into_raw_vec`：寫入 `min(vec_len, dst_li.len())` 個表項，返回寫入數量。
- `from_raw`：由令牌還原容器。

`IoVecBufMut` 可寫緩衝向量。

- `vec_len` / `total_cap`：元素數量與容量之和。
- `into_raw_mut_vec`：寫入 `min(vec_len, dst_li.len())` 個可寫表項。
- `from_raw`：由令牌還原容器。
- `set_vec_len`：按順序分配總長度，後續元素置零。

`[B; N]` 把令牌放在堆疊上；`Vec<B>` 與 `Box<[B]>` 在令牌與元素同布局時原地改寫，異布局才另建令牌表。

### 數據報批處理

`UdpBatch` 單次呼叫發送的數據報批次。

- `batch_len` / `batch_cap`：目前數據報數量與最大槽位數。
- `into_raw_batch`：同時寫入負載表項與目的位址，寫入數量取 `batch_len`、負載表與位址表三者的最小值。
- `from_raw_batch`：由令牌還原批次。

`UdpBatchMut` 單次呼叫接收的數據報批次。

- `batch_len` / `batch_cap`：槽位數量與最大槽位數。
- `into_raw_mut_batch`：寫入可寫負載表項。
- `from_raw_mut_batch`：由令牌還原批次。
- `set_batch_len`：按順序套用元數據，未報告的尾部槽位置零，不改變 `batch_len`。

`UdpPktMeta` 單一數據報的完成元數據。

- `addr`：接收時的來源位址或發送時的目的位址。
- `len`：負載長度。
- `gso_seg`：接收端卸載報告的段位元組大小，不是段數。
- `ecn`：數據報的顯式擁塞通知位。

### 硬體拓撲與繫核

`Topology` 描述行程可用的邏輯核心，並按放置策略選出繫核目標。

- `probe`：探測本機拓撲。
- `allowed_cpu_li`：行程可執行的核心子集，已反映容器 `cpuset` 與 `taskset` 限制。
- `select_core_li`：按 `Placement` 選至多 `cnt` 個核心；`cnt` 為 0 或可用集為空時返回空表。
- `pin_current` / `pin_verify`：把目前執行緒繫到指定核心，並讀回校驗。

`Placement` 預設 `PerfCoreFirst`：先取全部效能核心主執行緒，再取能效核心主執行緒，最後補足兩類核心的超執行緒兄弟；`Auto` 先鋪滿物理核心再用兄弟核心，不分大小核心；`PinList` 保持呼叫方順序，丟棄可用集之外的編號，重複編號只留首次出現。

`CpuInfo` 記錄 `id`、`kind`（`Perf` / `Eff`）、`numa` 與 `smt_group`；同一物理核心的執行緒共享 `smt_group`。`CoreId` 與 `NumaId` 是對應的標識型別。

### 跨核喚醒與析構票據

每核心獨佔自己的 `!Send` 任務狀態，異核與外部執行緒不能釋放它。`DropTicket` 只把指標與其釋放函式送回建立核心，由該核心執行緒執行。

- `RemoteWake`：`wake` 中斷目標核心事件迴圈；`wake_from_core` 預設轉發到 `wake`，後端可特化走直發路徑。
- `DropReturn::send_ticket`：生產者把票據投回目標核心；失敗時取回票據，可重試或留待屬主核心可達時再釋放。
- `WakeSink`：目標核心端的票據佇列，`drop_return` 取生產者句柄，`drain_ticket_li` 逐張執行並返回數量，`has_pending` 供主迴圈判斷是否需要排出；閉包必須執行或持有票據，丟棄即洩漏其守護的分配。
- `DropTicket`：不安全的 `new` 包裝指標與釋放函式，`exec_on_owner` 在屬主核心執行；既非 `Copy` 也非 `Drop`，同一票據無法執行兩次，丟棄是顯式洩漏，而不是在錯誤執行緒靜默釋放。

### 平台與公共網路

`Platform` 選定一次後端，關聯 `Topo`、`Wake` 與 `Driver`。

- `probe_topo`：探測硬體拓撲。
- `new_driver`：按 `DriverCfg` 建立事件迴圈驅動與喚醒句柄，驅動以 `Rc` 返回並留在建立它的執行緒。

`IoDriver` 由單核心執行緒驅動。

- `flush_submit`：提交佇列操作，返回交給核心的數量；每輪提交多少由 `submit_all` 決定。
- `submit_wait`：先提交再等待完成，`None` 等到完成、喚醒或訊號，`Some` 限定等待時長。
- `reclaim_idle`：閒置回收鉤子，約每秒一次，預設空實作。
- `local_wake`：取得該迴圈的喚醒句柄。

`DriverCfg` 描述環容量，跨後端通用。

- 預設 `sq_cap` 為 256，`cq_mult` 為 2，`fixed_fd_cap` 為 0，`submit_all` 為 `true`。
- `cq_mult` 是完成佇列相對提交佇列的倍數，大於 1 可吸收迴圈繁忙時到達的完成。
- `fixed_fd_cap` 為 0 時關閉描述符固定註冊，後端退回逐操作提交描述符。
- `submit_all` 為真時每輪提交全部佇列操作，否則分批提交。

`NetDriver` 在 `IoDriver` 之上只約定句柄與緩衝池。

- 關聯型別：可跨執行緒移動的 `UnboundSock`、驅動持有的 `Sock` 與 `BufPool`、池中取出的 `ManagedBuf`。
- `sock_open` / `sock_adopt`：前者在驅動所在執行緒開啟並設定未註冊句柄，返回的 `UnboundSock` 可跨執行緒移動；後者在目標核心執行緒接管，每個句柄只接管一次。
- `sock_from_std_tcp` / `sock_from_std_udp`：接管已連線或已繫結的標準函式庫句柄，不重開描述符。
- `buf_pool_new`：建立 `buf_cap` 個 `buf_len` 位元組的緩衝池。
- `sock_close`：關閉句柄，並在核心釋放描述符後完成。
- `sock_drop`：同步析構契約，預設直接丟棄句柄。上層析構經它在呼叫執行緒零分配釋放，不排隊任務，也不要求事件迴圈在運行；後端可覆寫以立即歸還登記表或就緒槽位。

`Domain` 為 `V4` / `V6`，`from_addr` 由位址取族。`SockType` 為 `Stream` / `Dgram`。`SockCfg` 描述開啟時的選項：`reuse_addr`、`reuse_port`、`nodelay`、`snd_buf`、`rcv_buf` 與 `v6_only`，預設全關或 `None`，由系統決定。

### 正交協議與檔案驅動

`TcpDriver` 在 `NetDriver` 之上提供位元組流操作。

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`。
- `tcp_accept_unbound`：返回未註冊句柄與對端位址，句柄稍後由 `sock_adopt` 接管。
- `tcp_connect` / `tcp_connect_with`：後者可在握手內攜帶首段負載，無法攜帶的後端在連線完成後發送。
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`：最後一個直接從池中取回 `ManagedBuf`，不再返回位元組數。
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`：零複製不可用時回退到普通發送，返回交給核心的位元組數，不承諾未複製。
- `tcp_shutdown`：按 `Shutdown` 半關或全關。

`AsDriverSock<D>` 從通訊端包裝暴露驅動與句柄：`driver` 返回 `&Rc<D>`，`driver_sock` 返回 `&D::Sock`。

`KtlsKey` 儲存核心 TLS 卸載的金鑰材料：`version`、`cipher`、`key`、`key_len`、`iv`、`iv_len`、`salt` 與 `seq`；`key_slice` / `iv_slice` 只返回有效位元組；`Debug` 隱藏金鑰；析構用 volatile 寫清零。`KtlsVersion` 為 `Tls12` / `Tls13`，`KtlsCipher` 為 `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`。

`AsKtlsFd` 提供選用卸載：預設 `ktls_raw_fd` 返回 `None`、`install_ktls` 返回不支援，`&T` 與 `&mut T` 自動轉發。

`UdpDriver` 同時提供非同步與非阻塞兩條路徑。

- `udp_bind` / `udp_connect` / `udp_local_addr`；連線後可用更便宜的已連線數據報呼叫。
- `set_gro` / `gso_max_seg` / `set_tos_ecn`：後端可接受後忽略；`gso_max_seg` 是每段負載位元組數，1 表示不可用。
- `udp_recv_from` / `udp_send_to`：單一數據報。
- `udp_recv_batch` / `udp_send_batch`：返回數據報數量，不是位元組數。
- `udp_send_gso`：按 `seg_size` 切成連續段，返回負載總位元組數，不是段數。
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`：只嘗試一次，僅 `WouldBlock` 或 `EAGAIN` 返回 `None`。

`UdsDriver` 用路徑統一本機流。

- `uds_bind`：建立並繫結監聽句柄，直接由驅動持有。
- `uds_listen` / `uds_accept_unbound` / `uds_connect`。
- `uds_recv` / `uds_send` / `uds_shutdown`。
- `UdsHandlePassDriver`：原子性地隨報文發送與接收原生句柄列表。

`WatchDriver` 與 `MountWatchDriver` 將系統監控與卷掛載變動併入同一事件循環。

- `WatchDriver`：`dir_watch_open`/`dir_watch_next`/`dir_watch_close`、`proc_wait_exit` 與 `raw_fd_wait`。
- `MountWatchDriver`：`mount_watch_open`/`mount_watch_next`/`mount_watch_close` 與 `mount_list`（`Mounted`/`Unmounted`/`Remounted`/`Overflow`）。

`ProcSpawnDriver` 與 `TtyDriver` 提供跨平台程序派生與終端模式契約，其中 `ProcSignal` 涵蓋 `Interrupt`、`Terminate`、`Kill`、`Suspend` 與 `Resume`。

`FsDriver` 在 `IoDriver` 之上提供檔案與目錄操作。

- `direct_supported`：預設 `false`；為真時呼叫方才嘗試 `OpenOpt::direct`。
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`。
- `file_close`：消耗句柄，關閉後再使用是編譯錯誤。
- `file_drop`：同步析構契約，預設直接丟棄句柄。`File` 析構時經它在呼叫執行緒零分配釋放，與 `file_close` 構成雙軌；後端可覆寫以同步歸還描述子與鎖狀態。
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`。

`OpenOpt` 描述開啟選項：`read`、`write`、`create`、`create_new`、`truncate`、`append`、`direct`、`no_cache` 與 `mode`，預設不請求任何權限，`mode` 預設 `0o666`。後端無法滿足 `direct` 時開啟失敗，不會靜默緩衝；`no_cache` 可被忽略。

`SyncMode` 為 `Data`、`Barrier` 與 `Full`，後者最強，裝置更弱時執行可得的最強刷新並回報成功。`Advise` 為 `DontNeed`、`Sequential` 與 `Random`。

`FileStat` 含 `size`、`is_file`、`is_dir` 與 `mtime_ns`，修改時間為有符號奈秒，可能早於紀元。`DirEntry` 含 `name`、`is_file` 與 `is_dir`，`name_str` 在名稱非 UTF-8 時返回 `None`。

`AsDriverFile<D>` 暴露 `driver` 與 `driver_file`。`SendFileDriver` 同時要求 `TcpDriver` 與 `FsDriver`，`send_file_raw` 把檔案區間送到流句柄，返回傳輸位元組數。

### 流特徵與排程鉤子

流特徵只租借所有權，返回的 future 均不帶 `Send` 約束，`use<..>` 精確捕獲借用，因此包裝型別可以跨 `.await` 持有 `&mut`。

`AsyncReadRent` 順序讀入自有緩衝區。

- `read`：成功時 `Ok(n)` 落在 `0..=buf_cap()`，緩衝區以這 `n` 位元組為已初始化前綴；`Ok(0)` 表示輸入結束或未提供容量。
- `read_vec`：跨元素按順序寫入，等價於對拼接後的緩衝執行一次 `read`。
- `&mut T` 自動轉發。

`AsyncWriteRent` 從自有緩衝區順序寫出。

- `write`：一次呼叫至多一次提交，短計數正常；`Ok(0)` 表示緩衝區為空或接收端不再接受。
- `write_vec`、`flush`、`shutdown`。
- `&mut T` 自動轉發。

`AsyncReadAtRent` 以 `&self` 在偏移處讀取，不推進檔案游標；`&T` 與 `&mut T` 均轉發。

`AsyncWriteAtRent` 以 `&mut self` 在偏移處寫入，獨佔以避免交錯；`&mut T` 轉發。

`AsyncReadManaged` 借出唯讀視窗，避免逐位元組複製。

- `fill_buf`：返回立即可讀的視窗，空視窗表示輸入結束，借用期間流不可再動。
- `consume`：從上一個視窗頭部退役 `amt` 位元組；不得超過該視窗長度，實作可以截斷或恐慌。
- `&mut T` 自動轉發。

`LocalSpawn` 在屬主核心佇列一個裝箱任務，任務不帶 `Send`，可捕獲 `Rc` 與 `RefCell` 等單執行緒狀態；`&T` 與 `Rc<T>` 轉發。

`Clock` 從屬主核心讀取單調奈秒，原點任意，只可與同一時鐘的讀數比較；`&T` 與 `Rc<T>` 轉發。

`ReclaimHook` 訂閱迴圈的低頻閒置回收，`on_reclaim` 接收 `now_ns` 並由鉤子決定釋放多少狀態；方法取 `&self`，可直接以 `Rc<dyn ReclaimHook>` 註冊；`&T` 與 `Rc<T>` 轉發。

### 錯誤與結果

`BufResult<T, B>` 是 `(io::Result<T>, B)`，即使失敗也把緩衝區一起歸還，可直接 `let (res, buf)` 解構。

`TraitError` 覆蓋 `Io`、`Unsupported`、`Canceled`、`Closed`、`InvalidLen { len, cap }` 與 `InvalidArg`，可轉換為 `io::Error`：`Io` 原樣透傳，其餘變體分別映射到 `Unsupported`、`Interrupted`、`BrokenPipe`、`InvalidData` 與 `InvalidInput`。

`assert_size!` 在編譯期固定位元組尺寸：`assert_size!(T, 64)` 精確等於 64，`assert_size!(T <= 24)` 只禁止超過 24。

`assert_align!` 在編譯期固定對齊：`assert_align!(T, 64)` 要求對齊恰為 64 位元組。
