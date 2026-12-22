# hio_mesh

hio 執行階段的跨核心通訊層，面向共享記憶體多核與執行緒綁定執行階段。它為每對核心維護一條有向單生產者單消費者通道，為每個核心維護一個外部生產者可並發寫入的收件箱，並用睡眠邊緣協調跨核心喚醒。

在通道與收件箱之上提供三個子系統：`SockDispatcher` 把監聽側收到的未綁定套接字按負載分散到各核心；`SpawnHub` 按核建立收件箱並拆分為 worker 與 client，`SpawnClient::spawn_on` 把 `!Send` future 投遞到指定核心執行；`Sharded<T>` 為每個核心在專屬線程上持有一份 `!Send` 服務實例，並提供跨核調用入口。`Sharded` 直接使用每片內部的 `SpawnInbox` 與喚醒槽 `WakeSlot`，不經過 `SpawnHub` 或 `WakeMatrix`。這些路徑都只傳遞所有權，不共享任務狀態。

## 核心特點

- 惰性分配的有向 SPSC 矩陣：`MeshSpscMatrix::new(core_cnt, ring_cap)` 只分配 `core_cnt²` 個 `CachePad<LazySpscRing<T>>` 頭部，槽位陣列在首次寫入時才分配。未通信的定向對與未使用的對角線不佔槽位記憶體。`CachePad` 在 x86_64 與 aarch64 上按 128 位元組對齊，相鄰定向對不會互相爭用快取行。矩陣為 `!Sync`，`split` 按核切出唯一的 `CoreEndpoint`；端點 `Send` 而 `!Sync`，保證每條環只有一個生產者執行緒和一個消費者執行緒。
- 分段無盒 MPSC 收件箱：`MpscInbox<T>` 直接以 `hio_queue::MpscSeg<T>` 保存值，首次入隊前不分配，穩定流量按 64 槽塊複用並保留兩塊備用塊，不再為每條訊息裝箱。入隊先 `pending_cnt.fetch_add(1, Release)` 再寫入值，睡眠邊沿的重查不會漏掉正在發布的元素；`try_pop` 取出後 `fetch_sub(1, Release)`，遇到已佔位未發布的元素時退避而不是空轉，`trim_spare` 可歸還備用塊。生產者句柄 `MpscPush<'_, T>` 與 `InboxTx<T>` 實現 `Sync` 以支援多生產者共享寫入，`InboxRx<T>` 與 `MpscInbox` 透過單字節無鎖喚醒槽位 `InboxWaker` 提供零輪詢 `recv_async` 與 `drain_async`。
- 睡眠邊緣喚醒：`CoreWakeGate<R>` 以 `CORE_RUNNING`、`CORE_SLEEPING`、`CORE_PENDING`、`CORE_NOTIFIED` 四個狀態協調兩側，狀態機複用 `hio_queue::SleepGate`，與執行器及其他 hio 組件閉合同一條 Dekker 邊緣。生產者先發布消息，執行 `light_barrier` 後讀取狀態；只有 `CORE_SLEEPING -> CORE_PENDING` 這一窄邊緣才調用 `RemoteWake` 進入核心，後端接受後才置 `CORE_NOTIFIED`。撞上 `CORE_PENDING` 的生產者等待這次認領落定，不會把未送達的認領當成已通知；喚醒失敗則把邊緣退回 `CORE_SLEEPING`，下一個生產者（或呼叫方重試）會重新發起喚醒。消費者 `prepare_sleep` 先進入睡眠態（該操作自帶全程式寫入緩衝區快取），再重查佇列，只有確實無工作才允許掛起；掛起返回後調用 `finish_sleep`。`WakeMatrix<R>` 為每個核心保存一條獨立的快取行對齊門，可用 `new` 獨立建態，也可用 `new_with_state` 共享執行器的 `CoreState`。
- 遠端執行 `!Send` future：`SpawnClient::spawn_on` 的約束是 `F: AsyncFnOnce() -> T + Send + 'static` 與 `T: Send + 'static`，閉包環境與輸出需要跨線程，閉包在目標核心內構造的 future 可以是 `!Send`，可持有 `Rc`、`Cell`、`RefCell`。目標核心在線程進入 `CoreContext` 後執行閉包，並用 `try_spawn_local` 調度 future；panic 被捕獲並轉換為 `MeshError::TaskPanicked`。結果經 `RemoteJoinHandle<T>` 返回，該句柄基於 `hio_queue::Oneshot` 無鎖單值通道，目標核心發布結果時不加鎖，可在原核心、第三核心或外部執行器中等待；丟棄句柄只解除等待，不取消任務。任務先入隊再喚醒，`spawn_on` 因此返回 `(RemoteJoinHandle<T>, Result<()>)`：外層只表示未入隊，內層報告已入隊任務的喚醒結果。喚醒失敗時返回 `MeshError::WakeFailed`，任務仍在收件箱、句柄仍然有效，調用方用 `SpawnClient::notify` 重試喚醒後照常 await 句柄取得結果，無需重複投遞，結果也不會遺失。
- 對稱分片容器：`Sharded<T>` 為每個核心在專屬線程上構造一份 `!Send` 服務實例，`invoke_on` / `invoke_on_all` / `map_reduce` 跨核調用並匯聚結果，`stop` 先排空任務再逐個回收。`invoke_on` 只發一次喚醒：任務寫入該片的 `SpawnInbox` 後，由分片自己的根喚醒器同時標記目標 Future 並喚醒循環；分片循環與停止訊號共用同一個內部無鎖喚醒槽 `WakeSlot`，替換舊喚醒器時只把舊盒掛到退休鏈表，等槽位析構再釋放。啟動入口分三級：`start_with` 以單位參數啟動，`start_with_arg` 接收每核參數，`start_with_enter` 在驅動建立後安裝一個隨工作線程存活到退出的進入守衛，覆蓋 `init` 與全部調用；`start_with_enter_tick` 讓分片執行器沿用調用方運行時的定時器刻度。`core_cnt`、`stop` 與 `stop_blocking` 分別查詢分片數與異步或同步關閉。
- 套接字分發：`SockDispatcher::new(core_cnt, ring_cap, wake, policy)` 固定核心數、環容量、喚醒矩陣與選擇策略，`split` 給出每核一個 `SockCorePort`、共享的 `Arc<CoreLoadTable>` 與 `Arc<WakeMatrix<R>>`。`CoreLoadTable` 為每核一條快取行對齊的 `AtomicU32`；`SelectPolicy::PowerOfTwo` 只做兩次鬆弛讀取並在常數時間內選出目標，`RoundRobin` 使用端口私有遊標，`LeastLoaded` 線性掃描；隨機源為 `fastrand::Rng`，種子由調用方給出。每次分發先由 `OwnedConnGuard::acquire` 佔用目標負載槽，環滿、取消或關閉時隨信封析構自動回滾。目標核心透過 `try_recv_from` 或 `drain_inbox` 取得 `AdoptedSock<S>`，套接字存活期間負載計數保持，守衛釋放後將該核心計數減一，無其他連接時歸零。`dispatch_to` 直接投遞到指定核，`try_recv_envelope_from` 取回帶守衛的 `SockEnvelope<S>`；`new_from_remote_li` 用每核喚醒句柄直接建分發器，`load_table` / `wake_gate` / `has_pending` 供工作線程查詢。

## 檔案佈局

- `src/lib.rs`：模組宣告、crate 根重導出、crate 級文件與全域 lint 約束。
- `src/error.rs`：`MeshError` 的各失敗分支與 `Result<T>` 別名。
- `src/spsc.rs`：`MeshSpscMatrix` 與每核端點 `CoreEndpoint`。
- `src/mpsc.rs`：`MpscInbox` 與生產者句柄 `MpscPush`。
- `src/wake.rs`：`CoreWakeGate` 四態邊緣與 `WakeMatrix`。
- `src/spawn.rs`：`SpawnHub`、`SpawnClient`、`SpawnWorker` 與基於 `hio_queue::Oneshot` 的 `RemoteJoinHandle`。
- `src/sharded/`：`Sharded<T>` 對稱分片容器，含每片收件箱、喚醒槽、啟動握手、停止訊號與工作線程生命週期；工作線程棧下限與運行時一致。
- `src/dispatch.rs`：`SockDispatcher`、`SockCorePort`、`SockDispatchSplit`、`SockEnvelope`、`AdoptedSock`、`CoreLoadTable`、`OwnedConnGuard`、`CoreSelector` 與 `SelectPolicy`。
- `examples/spawn_dispatch.rs`：遠端執行 `!Send` future 與按核分發套接字的完整示範。

## 使用與介面

以下完整可執行範例對應 `examples/spawn_dispatch.rs`：

```rust
//! 在工作核心上執行 `!Send` future，並在 mesh 各核心間分發套接字。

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

/// 接收遠端派生的工作核心。
const SPAWN_CORE: usize = 0;

/// 交給分發器的套接字數量。
const CONN_CNT: usize = 16;

/// 分發器覆蓋的核心數。
const CORE_CNT: usize = 3;

/// 環容量：每個分發的套接字都能容納，不會因佇列滿而回滾。
const RING_CAP: usize = CONN_CNT;

/// 每輪工作執行緒處理的工作與任務預算。
const BUDGET: usize = 32;

/// 模擬線性套接字：非 `Copy`，因此分發時像真實描述元一樣移動。
struct MockUnboundSock {
  /// 代替檔案描述元的唯一標識。
  fd_id: usize,
}

/// 由套接字標識派生的確定性對端位址。
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// 由無界通道支撐的喚起句柄。
///
/// 在睡眠重查與掛起之間發出的喚起會留在佇列中，因此
/// 工作執行緒不會在已經發生的通知上阻塞。
#[derive(Clone)]
struct ParkWake {
  /// 喚起已掛起的工作執行緒。
  tx: Sender<()>,
}

impl ParkWake {
  /// 建立工作執行緒持有的接收端及對應句柄。
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// 為從不掛起的核心建立句柄。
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

/// 解除等待執行緒掛起的本地任務喚起器。
struct ThreadWake {
  /// 阻塞在 `block_on` 中的執行緒。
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

/// 在呼叫執行緒上驅動 `fut` 直到完成。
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

/// 為單一核心排空派生工作与本地任務，直到 `stop` 置位。
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` 先執行排隊工作，再在睡眠門的全屏障下
    // 重查收件箱與本地佇列，然後才允許掛起。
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

/// 在 `SPAWN_CORE` 上執行 `!Send` future 並等待結果。
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // 內層結果報告已入隊任務的喚醒結果；即便需要重試喚醒，句柄仍然有效。
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // 兩個 `Rc<Cell>` 區域變數使該 future 成為 `!Send`；兩者都只在
      // 工作核心上建立和使用，絕不在呼叫執行緒上。
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // 釋放掛起的工作執行緒，讓其循環觀察到停止旗標。
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// 以二次隨機選擇分發模擬套接字，並檢查負載釋放。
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

  // 核心 0 充當接受端：每個套接字由二次隨機
  // 策略選定，並經目標核心的有向環移動。
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // 每個埠排空發往自己核心的套接字。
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

  // 丟棄已接受的套接字以釋放全部守衛，並把負載表歸零。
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

## 設計背景

跨核心通訊有兩種常見做法：共享一個全域佇列，或者為每對核心建立獨立通道。共享佇列需要全域同步，核心越多爭用越重；獨立通道把爭用限制在一對核心之間，但 `core_cnt²` 條環的槽位記憶體可能遠超實際通訊量。`hio_mesh` 保留獨立通道的無鎖性質，同時把槽位分配延遲到首次寫入：固定成本只有 `core_cnt²` 個環頭部與 `core_cnt` 個喚醒門，實際成本隨活躍定向對增長。閒置核心對既不分配槽位，也不產生快取行爭用。

睡眠邊緣的設計針對兩側成本不對稱。生產者在每條消息上只執行一次 `light_barrier` 與一次狀態讀取，`CORE_RUNNING` 或 `CORE_NOTIFIED` 的目標不觸發系統呼叫；消費者每次掛起只執行一次 `heavy_barrier`，並用進入睡眠態後的佇列重查封住遺失喚起窗口。只有從 `CORE_SLEEPING` 認領到 `CORE_PENDING` 的生產者才調用後端喚起，後端接受後才發布 `CORE_NOTIFIED`；失敗則退回 `CORE_SLEEPING`，後續生產者的通知會重新發起這次喚起。撞上 `CORE_PENDING` 在途認領的生產者會等它落定再決定，因此不會出現「已認領但從未送達」卻被當成已通知的邊緣。門按核心獨立填充快取行，一個生產者的通知不會使相鄰核心的睡眠狀態失效。

套接字放置採用二次隨機選擇：每次只讀取兩個核心的鬆散計數並選擇較輕者，不需要全域鎖，也不需要所有核心的原子快照。`CoreLoadTable` 的計數器各自獨立，選擇結果只是放置提示而非同步點；真正的正確性由 `OwnedConnGuard` 保證，環滿、取消與關閉都會在信封析構時精確回滾一次佔用。選擇器狀態隨埠留在本核，`PowerOfTwo` 與 `RoundRobin` 為常數時間，`LeastLoaded` 為線性掃描。
