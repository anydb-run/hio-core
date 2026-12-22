# hio_chan

hio 的通道庫：同一套無鎖佇列內核同時提供阻塞端點與非同步端點。

通道建立時確定靜態種類，端點可零複製換向。掛起與喚醒的等待節點固定在未來或調用者堆疊框架上，常規收發不分配堆記憶體。

## 效能評測

${ ./bench.md }

## 核心特點

- 堆疊固定等待節點：`SingleWait` 內聯在通道內核中，`WaitNode` 直接作為 `RecvFut`、`SendFut` 的欄位，非同步掛起與阻塞掛起共用同一套狀態機，等待路徑不裝箱。
- 靜態種類：`spsc`、`mpsc`、`mpmc` 在編譯期選定佇列實作、生產與消費基數以及等待註冊表；`Single` 與 `Multi` 標記句柄能否克隆與跨執行緒共享。
- 阻塞與非同步端點互通：四種建構組合涵蓋阻塞收發、非同步收發與混合收發；`into_async`、`into_blocking` 直接轉移內核所有權，不複製資料。
- 單次原子讀改寫的一次性通道：`oneshot` 用發送方與接收方各自的退出旗標確定內核歸屬，已完成的一輪在接收方沒有原子操作；`OneshotPool` 重用內核以避免重複分配。
- 關閉廣播：`NullQueue` 不承載訊息，只廣播全部發送方已關閉；`CloseHandle` 可克隆，最後一個句柄釋放或顯式 `close` 時喚醒接收方。
- 緊湊等待組：`WaitGroup` 把等待位、守護數與擁有者計數打包進單個 64 位原子字，`guard` 與守護解構各執行一次原子更新；`InlineWaitGroup` 可直接內嵌。
- 選路原語：`Select` 用位圖登記最多 64 個通道的到達事件，超出後按需掛接溢位字，支援阻塞與非同步等待；活動槽同型時整輪掃描在單態函數內完成。`TypedSelect` 在簽名中固定接收端型別，執行時走 `Select` 的同一輪轉選路，只用型別參數在編譯期拒絕異類接收端；`Multiplex` 按每通道權重排空同構通道。
- 同執行緒通道：`*_local_async` 回傳 `!Send` 端點，編譯器保證兩端留在同一執行緒，內核因此關掉全部跨核心喚醒柵欄。
- 依平台與容量選擇喚醒協議：建立跨執行緒端點時，會根據 `barrier::light_barrier_free()` 與容量決定協議。Linux 註冊了加速用的 `membarrier`；Windows 上大容量與無界端點會採用「熱路徑零硬體柵欄＋停駐側一次進程級刷新」的非對稱協議；小容量（`cap <= ASYNC_SC_MAX_BOUND`，256）與其餘平台則維持對稱 SC，詳見 `shared::async_sc_bounded`。
- 可選執行時整合：啟用 `rt` 後，同核心喚醒以 0 原子 LIFO 入佇列，逾時重用 4KB 定時輪，並以 1Hz 鉤子回收分段佇列的閒置塊。

## 特性門控

- 預設組建（無特性）：通道、阻塞與非同步端點、選路、等待組、一次性通道與關閉廣播
- `rt`（非預設）：引入 [hio_exec](https://docs.rs/hio_exec)；為非同步端點新增 `send_timeout`、`recv_timeout`，以及 `select_timeout_async`、`recv_timeout_async`、`bind_ui_wake`、`register_reclaim`、`TrimSpare` 與 UI 喚醒閘
- `spin-stats`（非預設）：執行緒本機選擇器計數器（`spin_stat::Stats`、`take` 與 `record_*`），並轉發 `hio_queue/spin-stats`；選路器會依執行緒記錄槽位偵測次數；預設關閉時計數開銷為零

`rt` 模組本身為 `pub(crate)`，不對外暴露；啟用後僅經 crate 根匯出 `TrimSpare`，UI 喚醒門經 `ui_wake` 模組與 `ChanUiGate` 匯出。

非同步端點不依賴 `rt`：`send`、`recv` 產生零裝箱 future，`send_with_timer`、`recv_with_timer` 接受任意計時 future。

## 檔案佈局

- `src/lib.rs`：模組聲明、端點與錯誤型別重匯出，以及 `BlockTx`、`BlockRx`、`AsyncTxOp`、`AsyncRxOp` 統一 trait。
- `src/error.rs`：通道操作與逾時錯誤型別。
- `src/block_tx.rs`：阻塞發送端 `Tx`、`MTx` 與 `WeakTx`。
- `src/block_rx.rs`：阻塞接收端 `Rx`、`MRx`、`WeakRx` 與迭代器視圖。
- `src/async_tx.rs`：非同步發送端 `AsyncTx`、`MAsyncTx` 與零裝箱發送 future `SendFut`。
- `src/async_rx.rs`：非同步接收端 `AsyncRx`、`MAsyncRx` 與零裝箱接收 future `RecvFut`。
- `src/local.rs`：同執行緒端點 `LocalTx`、`LocalRx` 與 `!Send` future `LocalSendFut`、`LocalRecvFut`。
- `src/spsc.rs`：單生產者單消費者建構器，以及 `Ring`、`One`、`Seg` 種類別名。
- `src/mpsc.rs`：多生產者單消費者建構器，以及 `Ring`、`One`、`Seg`、`SegFifo`、`Null` 等類型別名。
- `src/mpmc.rs`：多生產者多消費者建構器，以及 `Ring`、`One`、`Seg`、`SegFifo`、`Null` 等類型別名。
- `src/flavor.rs`：`Flavor`、`FlavorMp`、`FlavorMc`、`FlavorSelect`、`Single`、`Multi` 靜態種類定義。
- `src/shared.rs`：`ChanShared` 內核，以 128 位元組快取行隔離佇列與冷引用計數。
- `src/wait/`：等待註冊表 `WaitReg`、阻塞節點 `BlockNode`、可固定於未來中的非同步節點 `WaitNode` 與行內 `SingleWait`。
- `src/wait_multi.rs`：多等待者註冊表 `MultiWait`。
- `src/select/`：`Select`、`SelectMode`、`SelectToken` 與 `SelectRx`，含非同步入口與槽位實作。
- `src/typed.rs`：`Select` 的同型型別殼 `TypedSelect` 與 `TypedToken`，用型別參數在編譯期固定接收端。
- `src/sel_state.rs`：`Select` 與 `Multiplex` 共用的無鎖到達位圖與等待狀態。
- `src/mux.rs`：加權批次排空的 `Multiplex`、`Mux` 與 `DEFAULT_WEIGHT`。
- `src/oneshot.rs`：一次性通道 `OneshotTx`、`OneshotRx` 與內核池 `OneshotPool`。
- `src/null.rs`：零緩衝關閉廣播佇列 `NullQueue` 與 `CloseHandle`。
- `src/wg.rs`：`WaitGroup`、`InlineWaitGroup` 與 `WaitGuard`。
- `src/stream.rs`：計時競賽輔助與可重用的 `AsyncStream`、`AsyncSink` 輪詢狀態。
- `src/rt.rs`：`rt` 特性下的私有模組，提供 `TrimSpare` 與閒置區塊回收掛鉤，僅經 crate 根匯出 `TrimSpare`。
- `src/ui_wake.rs`：`rt` 特性下的單邊沿 UI 喚醒閘 `ChanUiGate`，複用 [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) 的 `SleepGate`。
- `src/spin_stat.rs`：`spin-stats` 特性下的執行緒本機選擇器計數模組（`Stats`、`take` 與 `record_*`）。
- `examples/basic.rs`：阻塞選路與阻塞轉非同步的完整示範。
- `examples/typed_select.rs`：同型通道 `TypedSelect` 的阻塞選路示範。
- `examples/mem_audit.rs`：統計閒置通道常駐記憶體，按建構、單次發送與排空後三項報告分配事件。

## 使用與介面

以下完整範例對應 `examples/basic.rs`：

```rust
//! 示範阻塞與非同步混合的 hio_chan、Select 選路以及 rt 逾時。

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
  // 1. 阻塞 MPSC 與跨作業系統執行緒的多通道 Select。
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

  // 2. 阻塞生產者 -> 非同步 hio_exec 接收端，配 4KB 定時輪逾時。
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

示範輸出兩行：`blocking select received: ["alpha", "beta"]`（順序取決於兩個生產者執行緒的先後）與 `hybrid async value: 42`。第二段需要啟用 `rt` 特性。

### 建構器

`hio_chan::spsc`、`mpsc`、`mpmc` 各自匯出以下函式：

- `bounded_block(cap)`：有界環，阻塞發送端與阻塞接收端。
- `bounded_async(cap)`：有界環，非同步發送端與非同步接收端。
- `bounded_block_async(cap)`：有界環，阻塞發送端與非同步接收端。
- `bounded_async_block(cap)`：有界環，非同步發送端與阻塞接收端。
- `one_block()`、`one_async()`：容量 1 的交接佇列。
- `unbounded_block()`、`unbounded_async()`：無界分段佇列。
- `unbounded_block_fifo()`、`unbounded_async_fifo()`：無界分段佇列的全域先進先出變體（`SegFifo`），按票號保證跨所有生產者、以及句柄跨執行緒移動後仍是接收順序，代價是多生產者共享一條票號行。`mpmc` 與 `mpsc` 都提供。
- `bounded_local_async(cap)`、`one_local_async()`、`unbounded_local_async()`：`spsc` 與 `mpsc` 的同執行緒通道，回傳 `LocalTx` 與 `LocalRx`。
- `mpsc` 與 `mpmc` 另有 `null_block()`、`null_async()`：關閉廣播通道，回傳 `CloseHandle` 與接收端。
- `build(flavor)`、`build_sc(flavor, rx_sc, tx_sc)` 與 `new::<F, S, R>()`：從自訂 `Flavor` 建構端點；`build_sc` 強制兩端的喚醒協議。

建構器回傳端點對別名：`BlockPair<F>`、`AsyncPair<F>`、`BlockAsyncPair<F>` 與 `AsyncBlockPair<F>`；`spsc` 與 `mpsc` 另有同執行緒的 `LocalPair<F>`。

`mpsc::unbounded_block()`、`mpsc::unbounded_async()` 與 `mpsc::unbounded_local_async()` 的 `Seg` 是按生產者執行緒分道的無界佇列：同一生產者執行緒內的發送嚴格先進先出，不同生產者之間無順序保證。分道依據執行緒而非發送句柄，因此把一個 `MTx`、`MAsyncTx` 句柄移動到另一執行緒後，該句柄自己此前的訊息可能晚於新執行緒發出的訊息被收到。需要在跨執行緒移動後仍保持單句柄順序時，請讓該句柄固定在某一個執行緒上發送，或自行同步發送。

需要全域順序時改用 `mpsc::unbounded_block_fifo()` 或 `mpsc::unbounded_async_fifo()`（`SegFifo`）：它保留單票據鏈，接收端按發送順序看到所有生產者的訊息，句柄跨執行緒移動也不會亂序；代價是多生產者每發一條訊息都要爭用同一條票號快取行，吞吐量隨生產者數量下降。吞吐量優先且只依賴單執行緒內順序時用預設的 `Seg`。

`mpmc::unbounded_block()`、`mpmc::unbounded_async()` 的 `Seg` 同樣按生產者執行緒分道：16 條獨立 `MpmcSeg` 車道各自處理多個生產者與多個消費者，消費者在車道間輪轉掃描。同一生產者執行緒內先進先出，不同生產者之間無序；句柄跨執行緒移動的影響與 `mpsc` 相同。需要單句柄跨執行緒順序或全域票號順序時改用 `mpmc::unbounded_block_fifo()`、`mpmc::unbounded_async_fifo()`（`SegFifo`），它回到單條 `tail`/`head` 鏈，代價是所有執行緒爭用同一條票號行。

兩條預設 `Seg` 的 16 條車道按需安裝、每條只快取 1 / 2 個備用塊，空通道常駐約 1.2 KB（MPSC）與 0.9 KB（MPMC），單車道 `SegFifo` 約 2.0 KB 與 1.4 KB（`u64` 負載）。未使用車道不分配訊息塊，每條生產者車道首次發送時才安裝外殼並分配第一塊（`u64` 下外殼 512 位元組、塊 2072 / 1024 位元組）；消費者按 `used` 位圖掃描，單個生產者落在高號車道也只探一條。通道多、發送執行緒少時優先 `Ring` 或 `SegFifo`。

### 阻塞端點

`Tx`、`MTx` 提供 `try_send`、`send`、`send_timeout`、`send_batch` 與 `send_batch_vec`；`Rx`、`MRx` 提供 `try_recv`、`recv`、`recv_timeout`、`recv_batch`、`try_iter`、`iter`。

兩端均有 `len`、`cap`、`is_empty`、`is_full`、`is_closed`、`tx_cnt`、`rx_cnt` 查詢狀態，`into_async` 轉為非同步端點。`MTx`、`MRx` 的 `downgrade` 得到 `WeakTx`、`WeakRx`，弱句柄不延長通道壽命。

### 非同步端點

`AsyncTx`、`MAsyncTx`、`AsyncRx`、`MAsyncRx` 提供 `try_send`、`send`、`try_recv`、`recv`、`try_send_batch`、`try_recv_batch`，以及 `send_with_timer`、`recv_with_timer`。啟用 `rt` 後另有 `send_timeout`、`recv_timeout`、`bind_ui_wake` 與 `register_reclaim`。`MAsyncTx`、`MAsyncRx` 的 `downgrade` 取得 `WeakAsyncTx`、`WeakAsyncRx`，弱句柄不延長通道壽命。

`AsyncTx`、`AsyncRx` 使用單一等待槽註冊表，`send`、`recv` 及其計時變體獨佔借用 `&mut self`，因此同一端點只能有一個掛起 future；`MAsyncTx`、`MAsyncRx` 使用多等待者註冊表，但仍為 `&self`，可並發等待。

`AsyncStream`、`AsyncSink` 在建立時分別獨佔借用 `AsyncRx`、`AsyncTx`（`new(&mut rx)`、`new(&mut tx)`），儲存跨輪詢的 future 狀態，供 select 迴圈反覆輪詢收發。

### 同執行緒通道

兩端都在同一執行緒使用時，喚醒協議的柵欄只是成本。`spsc::bounded_local_async`、`mpsc::bounded_local_async` 等建構器回傳 `LocalTx`、`LocalRx`，其 `PhantomData<Rc<()>>` 讓端點與 `send`、`recv` 產生的 future 都是 `!Send`，編譯器拒絕跨執行緒移動，內核據此跳過 `sc_fence`、`light_barrier` 與停駐邊柵欄。

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// 同一執行緒內可直接非阻塞收發，交替進行時永不掛起。
tx.try_send(1).expect("有空位");
assert_eq!(rx.try_recv().expect("已入佇列"), 1);

// 環滿時 send future 登記喚醒，等待同執行緒對端出佇列。
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` 提供 `try_send`、`send`、`try_send_batch` 與狀態查詢，`LocalRx` 提供 `try_recv`、`recv`、`try_recv_batch` 與狀態查詢。`mpsc` 的 `LocalTx` 可在同一執行緒內 `clone`，`spsc` 的不可克隆。

同執行緒端點不提供阻塞收發、`into_blocking`、弱句柄、`Select` 登記與 `register_reclaim`：這些介面會把內核交給別的執行緒或引入跨執行緒邊界，與免柵欄前提衝突。

### 喚醒協議

跨執行緒端點有兩條閉合 Dekker 邊的路線，建立時依平台與容量二選一（`shared::async_sc` / `shared::async_sc_bounded`；阻塞端點與異步端點遵循同一規則，只有混合建立時會將阻塞端固定為非對稱那一側）：

- 非對稱：熱路徑上生產者只做 `light_barrier`，Linux 註冊了 `MEMBARRIER_CMD_PRIVATE_EXPEDITED`（或 Windows）時它是 `compiler_fence`，即每訊息零硬體柵欄；停駐側付一次程序層級 `heavy_barrier`（`SYS_membarrier` / `FlushProcessWriteBuffers`）。
- 對稱 SC：兩端在發布與探測之間各執行一次 `fence(SeqCst)`，每訊息約 7.5 ns，但停駐不需要程序層級刷新。

非對稱方案每訊息省下兩道柵欄，代價只在真正停駐時。停駐率低時它更快（吞吐量場景 −25% −44%），但停駐密集時反輸 1.5–1.6 倍（容量 1 的乒乓形態）。因此有界端點的預設值是：`cap <= ASYNC_SC_MAX_BOUND`（256）走 SC，`cap > 256` 與無界端點走平台預設的非對稱協議；`Multiplex` 每條流按自己的容量選邊。`chan/rt_*_park` 場景帶 `_asym` 對照行，`chan/rt_*_b100` 場景帶 `_sc` 對照行，`./tool/benchGuard.js` 用它們的中位比值守住這條規則的兩端。

### 選路

`Select::new(mode)` 建立選擇器，`add` 回傳 `Result<usize, SelectError>`，成功時附上槽位編號；`remove` 取消登記，`active_cnt` 統計已登記的通道。同一接收端在選擇器中最多佔一個槽；單等待者（SPSC/MPSC）接收端同一時間只能綁定一個選擇器；違反任一約束會回傳 `SelectError::AlreadySelected`，原有的綁定維持不變。多等待者（MPMC）接收端可被多個選擇器共用。選擇器最多登記 `sel_state::SLOT_CAP` 個槽位，超出時 `add` 回傳 `SelectError::Full`；被拒絕的 `add` 不會變更就緒位圖，登記成本與已登記通道數無關。

阻塞等待使用 `try_select`、`select`、`select_timeout`；非同步等待使用 `select_async`、`select_with_timer`，`select_timeout_async` 在 `rt` 下重用定時輪。`SelectMode` 的 `Rr`、`Rand`、`Bias` 決定多通道同時就緒時的掃描順序。

`SelectToken::slot_idx` 讀出槽位號，`recv` 從對應接收端取出訊息；token 未消費即解構時會釋放預佔槽位。

`state` 回傳選擇器與各通道共用的 `sel_state::SelState`；其他執行緒可用它觀察等待狀態（`is_waiting_sc`），因為選擇器本身不跨執行緒。

多個接收端類型相同時，可使用 `TypedSelect`：它會在簽名中固定接收端類型，執行時實際上就是採用 `SelectMode::Rr` 的 `Select`，槽位、位圖、同型掃描與喚醒協議都完全一致；類型參數只在編譯期拒絕異類接收端。其介面與 `Select` 相同：`add`、`remove`、`active_cnt`、`try_select`、`select`、`select_timeout`、`select_async`、`select_with_timer`；啟用 `rt` 後另提供 `select_timeout_async`。`TypedToken::slot_idx` 會提供槽位，`recv(&R)` 則取出訊息。

以下示範對應 `examples/typed_select.rs`：

```rust
//! 示範在同類通道上使用類型固定的 `TypedSelect`。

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

`Multiplex::new()` 建立同構多流複用器，`bounded_tx`、`bounded_tx_with_weight` 掛接發送端並回傳 `MTx`。阻塞排空使用 `try_recv`、`recv`、`recv_timeout`，非同步排空使用 `recv_async`、`recv_with_timer`，`recv_timeout_async` 在 `rt` 下重用定時輪。每個通道每輪最多排空權重條訊息，`DEFAULT_WEIGHT` 為 128。

### 一次性通道

`oneshot::channel()` 傳回 `(OneshotTx, OneshotRx)`。發送端 `send(self, val)` 只能呼叫一次；接收端可使用 `try_recv`、`recv`、`recv_timeout` 阻塞讀取，也可直接當成 `Future` 使用，或呼叫 `recv_with_timer` 進行非同步等待；啟用 `rt` 後會提供 `recv_timeout_async` 與 `bind_ui_wake`。

`OneshotPool::new(cap)` 快取至多 `cap` 個內核，`channel()` 取用並在完成後歸還，後續請求優先重用快取內核。

### 關閉廣播

`mpsc::null_block()`、`mpsc::null_async()`、`mpmc::null_block()`、`mpmc::null_async()` 回傳 `CloseHandle` 與接收端。

`CloseHandle` 可複製，`tx_cnt` 回傳剩餘句柄數，`close` 顯式消耗目前句柄；發送端句柄的 `is_closed` 回報所有接收端是否都已退出。最後一個句柄釋放時，接收端的 `recv` 以關閉錯誤回傳。

### 等待組

`WaitGroup::new`、`with_data`、`with_threshold` 可用來建立等待組；`guard` 會衍生出 `WaitGuard`，其析構時會將計數減一；`set_threshold` 可動態調整喚醒閾值；`cnt`、`is_ready`、`data`、`wait`、`wait_timeout`、`wait_async` 可用來查詢與等待；啟用 `rt` 後另提供 `bind_ui_wake`。

`InlineWaitGroup` 以常數泛型給定閾值，提供 `add`、`done`、`done_many`、`cnt`、`is_ready`、`wait`、`wait_timeout`，自身可內嵌在結構體中。

### 記憶體測量

`examples/mem_audit.rs` 安裝計數分配器，為每種通道印出三項精確的堆分配事件：建構後、單條訊息發送後，以及排空後仍持有的備用塊。

```sh
cargo run -p hio_chan --example mem_audit
```

內聯部分另以 `size_of` 單獨印出。有界環與訊息塊以堆部分為主，句柄與分道車道陣列以內聯部分為主。

### 統一操作與錯誤

`BlockTx`、`BlockRx`、`AsyncTxOp`、`AsyncRxOp` 讓泛型程式碼統一處理同類端點。

錯誤按操作區分：`TrySendErr` 有 `Full`、`Closed`，`SendErr` 表示接收端全部關閉，`SendTimeoutErr` 有 `Timeout`、`Closed`，`TryRecvErr` 有 `Empty`、`Closed`，`RecvErr` 表示發送端全部關閉，`RecvTimeoutErr` 有 `Timeout`、`Closed`。發送失敗的錯誤均可通過 `into_inner` 取回訊息。

## 效能評測明細

${ ./bench/detail.md }
