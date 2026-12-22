# hio_queue

hio 執行時的無鎖佇列與跨程序共享記憶體組件。它提供有界環、容量 1 交接、無界分段佇列，以及共享記憶體映射上的環與分頁 slab。喚醒側提供三態標誌、拓撲感知退避、程序內地址等待，以及跨程序 futex 與 wait-on-address 驅動。

佇列本身只用原子操作；停車與喚醒走平台系統呼叫，在沒有地址等待原語的系統上會回退到程序內的條件變數桶表。程序內的環、單槽與分段佇列統一匯入 `RawQueue` 介面，選擇器與等待邏輯無需區分具體佇列類型。

## 效能評測

${ ./bench.md }

## 核心特點

- 快取行隔離：`CachePad` 按目標架構的快取行對齊（x86_64、aarch64、arm64ec、powerpc64 為 128 位元組），生產者與消費者游標分處不同行，避免偽共享。
- 有界環：`SpscRing`、`MpscRing`、`MpmcRing` 的槽陣列按邏輯容量配置，票號跳過每圈未使用的尾部位置，生產者在快路徑上不讀取消費者游標。`SpscRing` 與 `LazySpscRing` 支援批次推入與取出，`MpscRing` 支援批次取出；`LazySpscRing` 在首次寫入前不配置槽記憶體。
- 單槽交接：`OneSpsc` 使用單槽與原子狀態字，`OneMpsc`、`OneMpmc` 使用雙槽與票號；邏輯容量固定為 1，儲存內嵌，不配置堆積記憶體。
- 分段佇列：`SpscSeg`、`MpscSeg`、`MpmcSeg` 的容量無上限，訊息以區塊組織，已讀完的區塊進入備用池，穩定狀態下不會反覆呼叫分配器。

  區塊內每個槽帶有 `WRITE`、`READ`、`DESTROY` 狀態，由最後一個讀取者回收整個區塊。

  生產者用 CAS 領取票號；領取到區塊內最後一個可用槽的生產者，在寫入值之前會安裝後續區塊，因此消費者搜尋後續區塊時不會跳過已被回收的區塊。

  `MpscSeg` 的消費者只讀取已發布的槽；`MpmcSeg` 的消費者先領取票號，再等待對應生產者將值寫入。

  無界 MPMC 另有按生產者執行緒分道的 `MpmcShardSeg`：每個車道都是一條獨立的分段佇列，各自保留整套回收協議，生產者與消費者不再爭用同一條票號行，消費者按 `used` 位圖只掃描用過的車道。

  車道按需安裝，每條只快取少量備用區塊；未使用的車道不分配訊息區塊。
- 喚醒旗標：`AwakeFlag` 維護 `IDLE`、`NOTIFIED`、`AWAKE` 三態；`mark_notified` 在目標已醒時直接回傳，發現別人的喚醒仍在途時先等待認領落定，撤回則重新認領並發起系統呼叫，`reset_to_idle` 回傳與入睡競爭的喚醒，避免遺失喚醒。
- 統一睡眠門：`SleepGate` 把門控狀態、快取行填充與 `light_barrier` / `heavy_barrier` 配對收在一處，供選擇器、執行時核心與 UI 迴圈共用。狀態為 `IDLE`、`ARMED`、`PENDING`、`SIGNALED`：認領後先停在 `PENDING`，喚醒成功才置 `SIGNALED`，失敗退回 `ARMED`，因此看到在途認領的一方會等它落定，而不是把未送達的喚醒當成已通知。`AwakeFlag` 在喚醒失敗時撤回 `NOTIFIED` 位元，重試才不會被自己上一次的標記擋住。
- 一次性交接：`oneshot` 用一次 `fetch_or` 發布值與喚醒，接收端只需讀取一次即可取走；非同步 waker 內聯存放、重複輪詢不會重複複製，支援非同步輪詢、非阻塞接收、接收端取消與基於 drop 的關閉。
- 退避與停車：`Backoff` 與 `BackoffCfg` 按自旋、讓出兩級預算推進，預設值按架構與可用 CPU 數選擇，`set_cfg` 可覆寫全域配置。`park` 模組提供行程內 `wait`、`wait_timeout`、`wake_one`、`wake_all`，以及配對非對稱屏障的 `Doorbell`。
- 原始佇列介面：`RawQueue` 統一推入、取出、長度與容量查詢；`RawSelectQueue` 用 `try_select` 取 token、`read_token` 移動元素，MPMC 實作在 select 階段佔槽。
- 共享記憶體標頭的配置指紋由本機 FNV-1a 計算，共享環與 slab 不使用雜湊函式庫；`ihash` 只用於 Windows 命名信號量等待表快取。
- 跨程序等待：`OsSharedPark` 實作 [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) 的 `SharedPark`，macOS 使用 `os_sync_wait_on_address`，Linux 使用 `FUTEX_WAIT_BITSET` 與單調時鐘截止時間。`ShmParkTable` 與 `ShmParkCtx` 將等待計數表放入共享映射，並按映射基址換算偏移。
- 共享記憶體環與 slab：`ShmSpscRing`、`ShmMpscRing` 把內部指標表示為相對映射基底位址的位元組偏移，可在不同行程的不同虛擬位址上附加；`ShmPagedSlab` 用固定頁、位圖與代際 seqlock 提供快照讀取。

## 功能門控

- `default`：同時開啟 `std` 与 `shm`。
- `std`：連同開啟 `hio_trait/std`、`thiserror?/std`、`libc` 與（僅 Windows 目標的）`ihash`。新增程序內地址等待與門鈴（`park`、`Doorbell`、`OsSharedPark`）、`oneshot` 一次性交接、`ShmError` 到 `std::io::Error` 的轉換，以及按 CPU 數量偵測退避的設定；Windows 的命名訊號量等待表使用 `ihash`。
- `shm`：引入 `thiserror`。新增 `ShmSpscRing`、`ShmMpscRing`、`ShmPagedSlab`、`ShmHandle`、`ShmSlabHdr` 与 `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`。
- `spin-stats`：連同開啟 `std`。新增執行緒本地退避與 inflight 讀取計數器（`spin_stat::Stats`、`take` 與 `record_*`），供測量工具將等待歸因到執行緒；選擇器計數器位於 `hio_chan::spin_stat`。預設關閉，開啟後每步退避會多執行幾條指令。

關閉 `std`（`--no-default-features`）時，整個套件以 `#![no_std]` + `alloc` 編譯：程序內環、單槽佇列、分段佇列、`Backoff`、`AwakeFlag` 與 `ShmParkTable`/`ShmParkCtx` 仍可使用，退避的讓出階段會退化為 `core::hint::spin_loop()`，屏障則走純硬體 `fence`；`park`、`Doorbell`、`OsSharedPark` 與 `std::io::Error` 轉換會被移除。再關閉 `shm` 時，還會移除共享記憶體環、共享記憶體 slab、`ShmError` 與 `thiserror` 依賴，此時依賴樹中不含 `std`、`libc` 與 `windows-sys`。

## 檔案配置

只有外部按路徑引用的實作會保留 `pub mod`（`backoff`、`barrier`、`park`、`spin_stat`）；其餘模組皆為私有，公開項目統一從 crate 根扁平匯出。

- `src/lib.rs`：模組宣告、功能門控與公開匯出。
- `src/raw.rs`：`RawQueue` 與 `RawSelectQueue` trait。
- `src/pad.rs`：快取行對齊包裝 `CachePad`。
- `src/lap.rs`：有界環的票號運算與槽位映射。
- `src/heap.rs`：glibc 下的堆回收縮批，避免每次釋放都觸發一次 `malloc_trim`。
- `src/shm_util.rs`：共享區對齊、佈局計算與邊界校驗輔助。
- `src/spsc_ring.rs`：有界 SPSC 環與惰性配置變體。
- `src/mpsc_ring.rs`：有界 MPSC 環。
- `src/mpmc_ring.rs`：有界 MPMC 環。
- `src/turn_ring.rs`：`MpscRing` 與 `MpmcRing` 共用的票號環，內部類型，不對外匯出。
- `src/seg_spare.rs`：分段佇列的備用區塊池 `SparePool` 與區塊協議 `SpareBlock`，內部類型。
- `src/one.rs`：容量 1 的 SPSC、MPSC、MPMC 佇列。
- `src/seg_spsc.rs`：無界 SPSC 分段佇列。
- `src/seg_mpsc.rs`：無界 MPSC 分段佇列，單一票號鏈，跨生產者全域 FIFO。
- `src/seg_shard.rs`：MPSC 與 MPMC 分道佇列共用的車道機制：執行緒車道快取、惰性安裝表、首次安裝競爭、備用區塊回收、位圖掃描與銷毀（`std` 特性）。
- `src/seg_mpsc_shard.rs`：無界 MPSC 的按生產者執行緒分道變體，每個車道一條獨立的 `MpscSeg`，同一執行緒內 FIFO、跨執行緒無序（`std` 特性）。
- `src/seg_mpmc.rs`：無界 MPMC 分段佇列，單一票號鏈，跨生產者全域 FIFO。
- `src/seg_mpmc_shard.rs`：無界 MPMC 的按生產者執行緒分道變體，每個車道一條獨立的 `MpmcSeg`，消費者掃描全部車道；同一執行緒內 FIFO、跨執行緒無序（`std` 特性）。
- `src/awake.rs`：三態喚醒旗標。
- `src/sleep_gate.rs`：睡眠門 `SleepGate`，含在途認領態 `PENDING`。
- `src/oneshot.rs`：一次性單值交接 `OneshotTx`、`OneshotRx` 與 `oneshot`（`std` 功能）。
- `src/backoff.rs`：自旋與讓出退避。
- `src/park.rs`：行程內位址等待、喚醒與門鈴（`std` 功能）。
- `src/barrier.rs`：喚醒邊界的記憶體屏障，分為四組。
  - 非對稱配對：`light_barrier`、`heavy_barrier`、`light_barrier_free`。Linux 註冊 expedited `membarrier` 時，熱路徑零硬體柵欄；Windows 走 `compiler_fence` 加冷路徑 `FlushProcessWriteBuffers`；`light_barrier_free` 回報本機輕半段是否免硬體柵欄，供呼叫方在兩種協議間選擇。
  - 對稱 SC：`sc_fence`、`sc_edge`、`sc_fence_after_rmw`。
  - RMW 之後的偵測輔助：`light_probe_after_rmw_u8`、`sc_probe_after_rmw_u8`、`light_probe_u8`、`sc_probe_u8`。
  - 停車柵欄：`park_fence`。
- `src/park_shared.rs`：跨行程 `SharedPark` 驅動（`std` 功能）與無 `std` 可用的共享等待表。
- `src/shm_ring.rs`：共享記憶體 SPSC 與 MPSC 環（`shm` 功能）。
- `src/shm_slab.rs`：共享記憶體分頁 slab（`shm` 功能）。
- `src/spin_stat.rs`：執行緒本機退避與 inflight 讀取計數器（`spin-stats` 特性）。
- `src/error.rs`：`ShmError`（`shm` 功能）。

## 使用與介面

程序內的環、單槽與分段佇列都實作 `hio_queue::RawQueue`。壓入與彈出端點方法都是 `unsafe`：呼叫方須確保每個佇列只有允許的生產者與消費者數量；SPSC 為一個生產者與一個消費者，MPSC 為多生產者與一個消費者，MPMC 則不限。`len`、`cap`、`is_empty` 與 `is_full` 為唯讀游標，可安全共享。`MultiProducer` 與 `MultiConsumer` 標記佇列允許多個生產者或消費者，高階通道據此限制端點句柄的複製。`LazySpscRing` 只實作 `RawQueue`；其餘有界環、單槽佇列與分段佇列同時實作 `RawSelectQueue`，供選擇器做兩階段取數。

### 有界環

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: 本範例是唯一的生產者與消費者。
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

完整可執行的版本見 `examples/queue_basic.rs`（同時示範單槽交接與分段佇列）。

`SpscRing::new(cap)`、`LazySpscRing::new(cap)`、`MpscRing::new(cap)`、`MpmcRing::new(cap)` 建立邏輯容量為 `cap` 的佇列。

`SpscRing` 與 `LazySpscRing` 提供 `unsafe push_batch` 與 `unsafe pop_batch`，`MpscRing` 提供 `unsafe pop_batch`（呼叫方須為唯一消費者）。SPSC 的 `unsafe pop_batch_mapped` 在映射閉包 panic 時仍推進消費者游標，已取出的槽位不會被再次讀取；映射閉包不得回呼同一個環。`LazySpscRing` 在第一次寫入前不配置槽位陣列，`is_allocated` 回報此狀態。

`MpscRing` 與 `MpmcRing` 共用內部票號環 `TurnRing`，依票號定位槽位，使用 `Release` 槽戳發布元素並搭配非對稱屏障（生產者輕量屏障、停駐側較重屏障），與選擇器的空佇列偵測配對；`MpscRing` 的消費端只寫入自己的快取字，不執行 CAS。

### 單槽交接與分段佇列

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: 本範例是唯一的生產者與消費者。
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`、`OneMpsc::new()`、`OneMpmc::new()` 不接收容量，邏輯容量固定為 1，狀態與槽內嵌在結構體中。

`SpscSeg::new()`、`MpscSeg::new()`、`MpmcSeg::new()` 建立無界佇列。`push` 不傳回失敗，但為 `unsafe`，呼叫方須為唯一生產者；`try_pop` 同樣要求唯一消費者。`trim_spare` 釋放備用池中的區塊並傳回數量。

### 喚醒、退避與停車

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// 傳送方：目標已醒時回傳 true，無需系統呼叫；在途喚醒未落定則自行發起系統呼叫
let already_awake = flag.mark_notified();
// 目標迴圈：發佈 IDLE，回傳是否存在與之競爭的喚醒
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

完整可執行的版本見 `examples/wake_backoff.rs`。

`AwakeFlag` 的 `new` 回傳 `AWAKE` 狀態；`set_awake` 清除待處理通知，`reset_to_idle` 在入睡前發佈 `IDLE`。`mark_notified` 記錄喚醒並回報本次是否需要系統呼叫：目標清醒時回傳真；只有 `NOTIFIED` 位元時表示另一傳送方的呼叫仍在途，先有界自旋讓出等待它落定，若目標轉為 `AWAKE` 則視為已送達，若認領被撤回則重新認領並回傳假，由呼叫方發起系統呼叫。

`BackoffCfg::new(spin_limit, yield_limit)` 指定預算；`Backoff::new` 使用目前全域配置，`with_cfg` 使用明確配置，`with_profile` 接收 `HardwareProfile` 推導出的自旋與讓出深度，`for_selector_wait` 用於選擇器阻塞等待。`spin`、`snooze`、`yield_now` 推進序列，`is_done` 回報預算耗盡，`reset` 重新開始。`set_cfg` 覆寫行程級配置，`active_cfg` 回傳生效配置。

`hio_queue::park` 模組的 `wait`、`wait_timeout`、`wake_one`、`wake_all` 操作 `AtomicU32`。`Doorbell` 提供 `arm`、`ring`、`disarm`、`is_armed`、`wait_if_armed` 與 `park_until`。

### 原始佇列介面

`RawQueue` 定義 `Item` 與 `IS_BOUNDED`，並提供以下方法：

- `unsafe try_push_ptr`：從指標移動一個元素，成功時所有權轉移給佇列。
- `unsafe try_push`、`unsafe try_push_one`：按值壓入，失敗時傳回原值；呼叫方須為該佇列允許的生產者。`try_push_one` 只偵測一次：滿環立即失敗，不執行阻塞發送端的滿環寬限自旋，供非同步發送與 `try_send` 自行掌握重試預算。
- `unsafe try_pop`、`unsafe try_pop_final`：彈出元素；呼叫方須為該佇列允許的消費者，後者供等待與選擇路徑複查。
- `len`、`cap`、`is_empty`、`is_full`：查詢長度與容量，無界佇列的 `cap` 回傳 `None`。

`RawSelectQueue` 增加 `Token` 與 `CLAIM_ON_SELECT`，並提供：

- `unsafe try_select`：嘗試選取下一個可讀元素並傳回 token；`CLAIM_ON_SELECT` 為 true 時同時佔位。
- `unsafe read_token`：按 token 移出元素。
- `unsafe drop_token`：丟棄未讀取的佔槽 token；`CLAIM_ON_SELECT` 為 true 時需要呼叫。

`MpmcRing`、`OneMpmc`、`MpmcSeg` 與 `MpmcShardSeg` 的 `CLAIM_ON_SELECT` 為 true，其餘實作為 false。

`CachePad<T>` 將值依快取行對齊，由 `CachePad::new` 建構，公開欄位直接攜帶內值。

### 跨行程等待

`OsSharedPark` 實作 `hio_trait::SharedPark` 的 `wait_u32`、`wake_one` 與 `wake_all`。macOS 透過 `dlsym` 解析 `os_sync_wait_on_address`，Linux 使用 `FUTEX_WAIT_BITSET` 與單調時鐘截止時間，Miri 使用程序內表格；其他系統傳回 `Unsupported`。程序內表格依位址雜湊分桶，`wake_one` 喚醒整個桶，桶內其他等待方複查各自值後重新停車，衝突位址不會遺失喚醒。

`ShmParkTable<BUCKET>` 是位於共享區頭部的等待計數表格，包含 `magic`、`region_hash` 與 `wait_cnt_li`，`init_in_place(region_hash)` 完成初始化。每個桶的字將輪轉 epoch 置於高 16 位、當前 epoch 的等待計數置於低 16 位。Windows 的跨程序等待依 `epoch & 15` 輪轉 16 個命名信號量，同一桶內不同位址不會互相竊取喚醒。

`ShmParkCtx::new(table, base_addr)` 綁定等待表格與目前程序的映射基址，`rel_offset` 將原子位址換算為映射內偏移。Windows 下此上下文持有跨程序等待所開啟的命名信號量句柄，隨上下文析構時統一 `CloseHandle`，不再保留程序階層永久快取。

### 共享記憶體環與分頁結構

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

完整可執行的版本見 `examples/shm_ring.rs`。

`ShmSpscRing` 與 `ShmMpscRing` 的共享區基址至少按 128 位元組對齊，`ShmRingHdr`、`ShmProducerLine`、`ShmConsumerLine` 分別位於偏移 0、128、256。兩個環的元素類型要求 `Copy`；`ShmPagedSlab` 要求 `ShmPlain`，即無 padding、無指標且任意位模式都有效的 `Copy` 類型，標量與陣列已實作。`usize` 與 `isize` 按雙方相同的字寬使用，跨架構共享時須改用定寬類型。

`#[repr(C)]` 自訂結構體可在欄位無 padding 時自行實作：

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: 欄位緊密排列無 padding，整數位模式全部有效。
unsafe impl ShmPlain for Row {}
```

建構與附加：

- `required_byte_len(cap)` 回傳精確位元組數。
- `init_in_slice` 在可寫切片內初始化。
- `unsafe init_raw` 在原始映射指標上初始化。
- `unsafe attach_raw` 與 `unsafe attach_shm` 在已初始化映射上附加；`attach_shm` 接收 `hio_trait::ShmRegion`。

`ShmSpscRing` 提供 `try_push`、`push_batch`、`try_pop`、`pop_batch`、`len`、`is_empty`、`is_full`、`cap`。`ShmMpscRing` 提供 `try_push`、`try_pop`、`len`、`is_empty`、`cap`。

SPSC 環隔離生產者與消費者狀態，適合每個工作行程 PID 使用一個環。MPSC 環假定生產者互信：生產者在認領 `tail` 後、發佈 `slot.turn` 前當機時，消費者會停在該未完成槽。

`ShmPagedSlab<T: ShmPlain>` 在固定預映射區內分配槽位，提供 `required_byte_len(page_cnt, slot_per_page)`、`init_in_slice`、`unsafe init_raw`、`unsafe attach_raw`、`capacity`、`alloc`、`update`、`free`、`try_read_snapshot` 與 `for_each_live`。

`update` 的閉包 panic 時槽位恢復為更新前的 `TAG_LIVE` 狀態，負載未被改寫，舊句柄繼續有效。已分配的槽會修復被遲到的 `free` 誤清的位圖位。

寫方在 `alloc` 或 `update` 中途中斷會讓該槽永久停留在寫入態：`free`、`update` 與 `try_read_snapshot` 對它一律失敗，該槽也不會再被分配。環一側的中斷邊界寫在 `src/shm_ring.rs` 的模組文件裡，slab 一側即此條。

槽狀態由 `TAG_FREE`、`TAG_WRITING`、`TAG_LIVE`、`TAG_RETIRED` 標記，代際達到 `SHM_GEN_MAX` 後永久退休。`ShmHandle` 封裝頁號、槽號與代際，提供 `new`、`page_idx`、`slot_idx`、`r#gen`、`to_u64` 與 `from_u64`。

`ShmError` 包含 `BadMagic`、`VersionMismatch`、`KindMismatch`、`LayoutMismatch`、`Unaligned`、`BufferTooSmall`、`InvalidCap` 與 `SlabFull`。`ShmSlabHdr` 是匯出的 slab 標頭結構；槽結構不對外匯出。

## 效能評測明細

${ ./bench/detail.md }
