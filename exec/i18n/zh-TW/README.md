# hio_exec

hio 的單核調度內核。一個作業系統執行緒獨占一個執行核心，任務、就緒佇列、時間輪與阻塞池都歸該執行緒所有，調度熱路徑不加鎖，也不發原子指令。

它向上層提供三件事：建立並喚醒任務、依截止時間喚醒任務、把阻塞呼叫交給核外執行緒。完成事件由呼叫方的驅動送入，因此同一內核既能跑在真實平台驅動上，也能跑在純記憶體的確定性測試後端上。

## 效能評估

${ ./bench.md }

## 核心特點

- 偏置引用計數：56 位元組任務頭在屬主執行緒使用普通計數，只有跨核心克隆的喚醒器才走遠端計數，本地喚醒、克隆與釋放都是普通讀寫。
- 分頁任務槽：128 至 2048 位元五檔尺寸類按 16 位元對齊從 16 KiB 頁切塊，每核快取閒置塊，衍生與完成的熱路徑不發原子指令，位址在任務存活期間不變；整頁塊全部歸還時頁面直接交還全域配置器，連續一個 1 Hz 節拍未使用的尺寸類也將快取塊刷回頁，閒置核心因此不會長期握住記憶體。對齊需求超過 16 位元的 future 回退到獨立堆配置。
- 零原子根喚醒：`block_on` 根 future 的喚醒器把引用計數與喚醒位放在屬主執行緒的普通單元裡，本地喚醒、複製與釋放都不發原子指令；只有複製到其他執行緒的喚醒器才升級為強引用並經原子欄位通知循環。跨核喚醒經一個無鎖鉤子槽位發出，不再為每次喚醒加鎖；關閉訊號時先等待在途跨核訊號退出，再把尚存的本地引用折算為強引用計數，遲到的喚醒器由最後一個釋放它的執行緒回收。
- 單次進入循環：執行器每輪只做一次上下文進入，喚醒票據、時間推進與任務驅動複用同一個進入態；無計時器的一輪按 64 輪節拍懶樣本回收時鐘，閒置或純本地循環不再每輪呼叫時鐘。
- 遠端喚醒驅動的自適應自旋：只有真正跨核回流了票據、或根 future 觀察到遠端喚醒時，停駐預算才重置為 `SHORT_SPIN_CNT`；每次自旋若沒等到工作就減半。純單核 I/O 循環因此在核心等待前零自旋，遠端生產者突發時又能抓住緊隨其後的下一次喚醒。
- 任務不持引用：經核心上下文衍生的任務只記錄上下文編號、收件匣指標與世代，產生與釋放各少一次引用計數；跨核票據直接落到該收件匣，不再掃描全域註冊表。收件匣按世代複用，過期的票據返回發送方，因此遲到的喚醒器不會寫進新上下文。
- 零分配就緒佇列：2 KB 固定環常駐一級快取，另有一個最近喚醒槽和一條複用任務頭欄位的侵入式溢位鏈表，洪峰退去後佇列回到固定佔用。
- 恆定時間定時：四級 64 槽位圖時間輪共佔 4 KB，下一個截止時間由位圖旋轉與尾零計數一次求出，空槽全部跳過；另提供可原地重新安裝與取消的獨立 `TimerSlot`。`with_tick_ns` 可將刻度改為 250 µs 或 500 µs，四級 64 槽佈局與 4 KB 佔用不變，整輪可表示時長隨刻度縮短；亞刻度截止時間走精確納秒快道，未到期時保持鏈表不動，跨級聯動時整條到期鏈表批量重新分佈，同一槽內保持 FIFO。批量取消只在移走當前最小值後做一次重算，避免逐一重新掃描。
- 惰性牆鐘與喚醒後鉤子：`now_ns` / `now_ms` 讀取每輪執行器快取的單調時鐘，`wall_clock_us` / `wall_clock_ms` 以惰性校準避免高頻 `clock_gettime` 系統呼叫；`register_wake_hook` 允許連接池或狀態機按代次註冊內核喚醒返回後的低開銷回調。
- 加權分組調度：輔助調度組按最小縮放虛擬運行時間優選，份額換算改用預計算的定点倒數，一次乘加一次右移即可計費，不再做整數除法；每次輪詢按牆鐘差計費，單次計費以協作切片為上界，核心線程被作業系統搶佔的時間不會記入被搶佔組；poll 內真阻塞同樣只記一個切片，因為它已獨佔整核，阻塞任務本應交給阻塞池；從未使用輔助組的核心完全跳過空閒復位。
- 閒置記憶體回收：1 Hz 回收鉤子隨循環推進，槽表、緩衝池或驅動可以藉此歸還閒置實體記憶體，無需用到專用計時任務；鉤子存放在帶世代的稠密槽表中，註銷與查活都是常數時間，節拍快照複用同一緩衝，穩定運行時不再配置；任務槽表的閒置尺寸類也掛在這條節拍上，且只在確有快取塊時才把下一次回收時間納入停駐上限。
- 懶啟動阻塞池：首個阻塞任務才建立工作執行緒，閒置超時後執行緒自行退出，未使用阻塞能力的核心不殘留執行緒；結果經無鎖單值通道交回，等待方輪詢時不加鎖，取消與池關閉都折算成明確的錯誤。
- 有序關閉：執行器先關閉根喚醒，再取消活動任務、清空時間輪、匯合工作執行緒，最後才釋放驅動，遲到的喚醒只會命中已關閉的訊號。
- `no_std` + `alloc` 雙軌：預設 `std` 特性提供系統時鐘、阻塞執行緒池與標準函式庫錯誤轉換；關閉預設特性後，調度核心、時間輪與票據收件匣完整編譯，局部狀態改由一份統一槽位介面承載，裸機平台可用 `register_bare_tls_hook` 註冊「目前核心編號 + 每核槽指標」回呼，未註冊時回落至核心 0 的內建靜態槽。

## 檔案配置

- `src/lib.rs`：套件級概述與公開介面匯出。
- `src/task/`：任務頭、偏置參考計數、狀態機與原始任務句柄。
- `src/slab.rs`：每核尺寸類任務槽快取、16 KiB 分頁切塊與頁級回收。
- `src/tls.rs`：核局部狀態統一槽位、主機線程局部與裸機槽位回調。
- `src/cold_mutex.rs`：冷路徑互斥：主機 `Mutex` 或裸機單字節自旋鎖。
- `src/portable.rs`：恐慌收斂、參考計數溢出終止與讓出回退。
- `src/waker.rs`：雙路徑喚醒表、借用喚醒器與跨核票據收件箱。
- `src/queue/`：就緒環、溢出鏈表、協作預算與核上下文。
- `src/sched/`：時間片協作搶佔與加權公平佇列（`SchedGroup`、`maybe_yield`、`need_preempt`）。
- `src/timer/`：時間輪、睡眠與逾時原語、週期定時、可原地重新裝載的 `TimerSlot`、1 Hz 回收鉤子（`ReclaimSlot`）與喚醒後鉤子。
- `src/blocking.rs`：按需建立、空閒退出的阻塞線程池（僅 `std`）。
- `src/blocking_job.rs`：阻塞任務類型擦除單元、結果單值槽與 `BlockingHandle`（僅 `std`）。
- `src/stack.rs`：工作執行緒堆疊底線計算（`worker_stack_byte`，僅 `std`）。
- `src/exec/`：執行器循環、系統時鐘與關閉順序。
- `src/step.rs`：面向宿主事件迴圈的非阻塞單步驅動橋（`Executor::poll_step`、`StepOutcome`）。
- `src/fast_wake.rs`：三態核心睡眠邊沿閘控 `CoreState` 與零原子直連喚醒句柄 `TaskWakeRef`。
- `src/ui_wake.rs`：跨執行緒邊沿合併的宿主 UI 喚醒橋 `UiWakeBridge`。
- `src/join.rs`：任務連接句柄與結果擴展。
- `src/comb.rs`：零分配的 `join`、`try_join`、`select` 與 `Either`。
- `src/error.rs`：任務失敗原因。
- `examples/exec_loop.rs`：完整範例：衍生任務、讓出、定時、阻塞與關閉時清理。

## 使用與介面

```rust
//! 在確定性 mock 後端上驅動一個 `Executor`：衍生任務、
//! 協作讓出，等待 sleep、interval 與 timeout，卸載一個
//! 阻塞閉包，掛載 1 Hz 回收鉤子，並演示執行器析構時
//! 背景任務被取消。

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// 統計收到的回收節拍次數。
struct TickHook {
  /// 收到的節拍數。
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// 持有它的 future 被丟棄時置位一個旗標。
struct DropProbe {
  /// 與主執行緒共用的旗標。
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// 演示收集的數值。
struct Summary {
  /// 衍生任務的輸出，經 `JoinResultExt` 讀取。
  joined: u32,
  /// 經自由入口衍生的任務輸出。
  nested: u32,
  /// 卸載的阻塞閉包輸出。
  offloaded: u32,
  /// 根 future 睡眠期間收到的回收節拍數。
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
    // 衍生任務在產出值之前讓出三次。
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // 自由入口指向本執行緒進入的上下文。
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // 阻塞閉包在核心外運行，並經循環回報結果。
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // 每個週期一個節拍，由同一個 4 KB 時間輪提供。
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // 內層 sleep 超過截止時間，因此競速先逾時。
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // 被取消的任務報告取消而非回傳值。
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // 模擬時鐘越過一個間隔後，1 Hz 鉤子觸發。
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // 背景任務停駐在此；丟棄執行器會取消它。
    // 探針被 future 捕獲，因此未被輪詢的任務仍會丟棄它。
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

完整示範見 `examples/exec_loop.rs`，在確定性測試後端上執行。

## 介面

### 執行器

`Executor<D, C = SystemClock>` 在 `std` 下預設綁定系統時鐘，將一個核心情境與一個驅動組合在一起；裸機 `not(feature = "std")` 下沒有系統時鐘，因此 `Executor<D, C>` 必須明確指定時鐘類型。單一泛型實作同時承載兩種建置，迴圈與關閉順序只撰寫一次。

- `new`、`with_tick_ns`、`with_driver_clock`、`with_clock`、`with_clock_and_tick_ns`：分別以系統時鐘（預設或指定輪刻度）、驅動自身時鐘或任意時鐘建構；`new` 與 `with_tick_ns` 僅在 `std` 下可用。
- `driver`、`ctx`、`local_wake`、`enter`、`core_state`：取回驅動、核心情境、迴圈喚醒句柄、進入情境，或取得該核心的 `CoreState` 睡眠邊沿閘控。
- `spawn`、`spawn_in`、`set_group_share`、`group_share`：在預設群組或指定的 `SchedGroup` 中衍生任務，並設定或讀取調度群組份額。
- `spawn_blocking`、`set_blocking_cfg`：提交阻塞閉包、在池建立前設定其配置；兩者僅在 `std` 下存在。
- `set_poll_budget`、`poll_budget`、`set_backoff_from_profile`：安裝或讀取輪詢預算；`PollBudget` 分為協作任務預算與使用者態忙輪詢預算，`from_mode` 將 `PollMode::BusyPoll` 映射為不超過 `MAX_BUSY_POLL_US`（50 µs）的自旋視窗，其餘等待策略維持中斷預算；`set_backoff_from_profile` 將硬體畫像的自旋與讓出深度寫入全域退避配置。
- `register_reclaim`、`unregister_reclaim`、`register_wake_hook`、`unregister_wake_hook`：增刪 1 Hz 回收鉤子或阻塞等待返回後觸發的喚醒回呼。
- `set_ui_wake`、`clear_ui_wake`：安裝或解除安裝 `UiWakeBridge`，在遠端喚醒時合併觸發宿主 UI 事件迴圈，並在每次 `poll_step` 開始時自動重新裝載邊沿鎖存。
- `block_on`：驅動根 future。每輪先清空跨核心票據，推進時間輪與回收節拍，執行一輪協作預算；單核快速路徑在本地佇列、待處理票據或根喚醒仍有工作時直接進入下一輪，只有三者皆空才等待。無定時且驅動 `has_dirty_reclaim()` 為假時傳入 `None` 無限阻塞，否則按最近截止時間有界等待。本地空佇列判斷只讀長度計數，不掃描就緒環。時間輪無截止、無回收鉤子且驅動不髒的一輪跳過讀時鐘，讀數停在上次推進的位置；此後掛載的相對截止時間與週期節拍先用時鐘刷新該讀數，再解析成絕對時間。在自身驅動的 future 內重入會直接報錯。
- `poll_step`：以非阻塞方式推進一輪本機預算，收割 I/O 嚴格使用 `Duration::ZERO` 而不阻塞呼叫執行緒，回傳 `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` 供宿主 UI 事件迴圈安排下一次調度。
- 實作 `Clock` 與 `LocalSpawn`；解構依固定順序關閉訊號、取消任務、匯合工作執行緒並釋放驅動。

`SystemClock` 以 `Instant` 為原點，讀數為單調奈秒，排除了系統休眠時間，僅在 `std` 下提供。裸機上由呼叫方透過 `with_clock` 傳入自己的 `Clock`。

### 核心上下文與任務

`CoreContext` 持有就緒佇列、活動任務表、時間輪、跨核心票據收件箱與阻塞池。

- `new`、`with_now_ns`：從零或給定讀數建立。
- `enter`：進入情境直到 `CoreGuard` 析構；`spawn` 與 `spawn_in` 在預設群組或指定群組衍生任務；`set_group_share` 與 `group_share` 讀寫群組份額。
- `drive_budget`、`drive_until_idle`、`drain_remote`：執行一輪協作預算、跑到閒置，或只處理遠端票據。
- `advance_time`、`now_ns`、`now_ms`、`next_deadline_ns`、`next_wakeup_ns`、`set_clock_anchor`：推進與查詢時間軸；`next_deadline_ns` 讀取每次掛載、撤銷與推進時更新的快取，查詢本身不借用時間輪。
- `next_slab_reclaim_ns`：任務槽閒置回收的下一個 1 Hz 節拍，僅在有快取區塊時回傳；讀數已達 `u64::MAX`、再加一拍即溢出時回傳 `None`。
- `register_reclaim`、`unregister_reclaim`、`register_wake_hook`、`unregister_wake_hook`、`set_remote_wake`、`has_active`、`has_queued`、`wake_sink`、`shutdown_active`；`wall_clock_us`、`wall_clock_ms`、`set_wall_clock_us`、`set_clock_anchor`、`set_blocking_cfg`、`spawn_blocking`、`blocking_worker_cnt`、`has_blocking_pool` 僅在 `std` 下存在。

就緒隊列由 `CoreContext::drive_budget` 與 `has_queued` 驅動；`ReadyQueue`、`push_fifo`、`push_lifo`、`pop` 與 `clear` 是套件內佈局細節。`drive_budget` 返回 `DriveStat { polled, has_more }`。`COOP_BUDGET` 是公開的協作預算；環形容量、LIFO 連取上限與固定形狀均為套件內佈局常量，不由外部命名。

- 自由入口：`spawn_local`、`try_spawn_local`、`spawn_local_in`、`try_spawn_local_in`、`sched_group`、`set_group_share`、`try_set_group_share`、`group_share`、`try_group_share` 針對目前進入的情境派發任務與查詢或調整群組權重。
- 協作讓出與搶佔：`yield_now` 回傳 `YieldNow`，讓出一次並把重排交給 FIFO 端；`maybe_yield` 回傳 `MaybeYield`，僅在時間片耗盡時讓出；`need_preempt`、`preempt_slice_ns` 與 `set_preempt_slice_ns` 用於讀取與設定每個核心的協作時間片（預設為 `DEFAULT_PREEMPT_SLICE_NS`）。
- 加權調度組：`SchedGroup`（包含 `DEFAULT`、`from_raw`、`as_u8`、`index`）用於標識組編號，上限為 `MAX_SCHED_GROUP`，預設權重為 `DEFAULT_SHARE`。
- 零配置組合子：`join`、`try_join`、`select` 與 `Either` 在呼叫方堆疊上以固定操作數進行並發輪詢或競速。
- 任務句柄：`RawTask` 提供任務級調度、取消、喚醒與連接；`TaskSched` 是任務所攜帶的調度器契約；`TaskHdr` 是固定 56 位元組的任務標頭；`current_owner_id` 回傳目前執行緒的所有者編號。

等待 `JoinHandle<T>` 的匯合任務由完成通知排到 FIFO 端而不是最近喚醒槽：剛完成任務的同級任務通常會在同一輪結束，先跑匯合方只會讓它再次阻塞。`JoinHandle<T>` 實作 `Future<Output = ExecResult<T>>`，`std` 下該別名就是 `io::Result<T>`，裸機下為配置無關的 `hio_trait::IoResult<T>`；提供 `is_finished`、`cancel`、`detach` 與 `abort`。`JoinResultExt` 在結果上提供 `exec_error`、`is_cancelled`、`is_panicked` 與 `unwrap_or_cancel`，讓取消與恐慌可以區分處理。

### 排程

`TimerWheel` 是四級位圖時間輪，`new`、`with_tick_ns`、`arm`、`disarm`、`advance_into`、`clear`、`next_deadline_ns` 涵蓋掛載、撤銷、推進與查詢；`SLOT_CNT` 與 `WHEEL_SPAN` 是套件內佈局常量，`NS_PER_TICK` 是公開的預設刻度，`NS_PER_TICK_NZ` 是其供刻度建構器使用的 `NonZeroU64` 形式；`tick_ns` 與 `span_ns` 回報運行時刻度與可表示的最長時長。`WHEEL_SPAN` 始終以刻度計數（2²⁴ 拍），因此 `span_ns = WHEEL_SPAN × tick_ns`：預設 1 ms 約 4.7 小時，250 µs 約 70 分鐘，125 µs 約 35 分鐘。

`sleep` 與 `sleep_until` 回傳內嵌 `TimerNode` 的 `Sleep`，不配置記憶體；節點在首次輪詢時就在地初始化，因此內層 future 已就緒；永不輪詢的 `Timeout` 僅寫入截止時間描述，不建立節點，`node` 在其首次輪詢前回傳 `None`。`timeout` 與 `timeout_at` 回傳 `Timeout<F>`，超時報告 `Elapsed`；`interval` 回傳 `Interval`，`tick` 按週期推進並跳過積壓的節拍。`Deadline` 接受 `Instant`（僅 `std`）或奈秒讀數。`TimerSlot` 是可原地反覆 `arm`、`arm_after`、`rearm`、`rearm_after`、`disarm` 與 `poll_elapsed` 的可重用定時器槽位，重新裝設到相同截止時間時為空操作。

`now_ns`、`now_ms`、`try_now_ns` 與 `try_now_ms` 用於讀取目前進入上下文時的單調時鐘；`wall_clock_us`、`wall_clock_ms`、`try_wall_clock_us`、`try_wall_clock_ms`、`set_wall_clock_us` 與 `try_set_wall_clock_us`（僅 `std`）用於讀寫惰性校準的 Unix 牆鐘。

`register_reclaim`、`try_register_reclaim` 與 `unregister_reclaim` 管理進入上下文時的 1 Hz 回收鉤子，週期為 `RECLAIM_INTERVAL_NS`；`TimerStat { fired, reclaimed }` 回報一次推進中觸發的節點數與執行的鉤子數。`ReclaimId` 記錄擁有者上下文與帶代際的槽位鍵，且為 `!Send`；`ReclaimSlot` 在宿主結構體中以 RAII 管理冪等註冊與析構取消。`register_wake_hook`、`try_register_wake_hook`、`unregister_wake_hook` 與 `WakeHookId` 管理核心阻塞返回後立即執行的低開銷回調。

`WeakReclaim<T>` 將 `Rc<T>` 降為弱引用後註冊，回收節拍不會延長屬主壽命：每拍只嘗試升級一次，屬主已釋放時成為空操作，`is_alive` 與 `has_reclaim` 都返回 `false`，空閒迴圈據此無限停駐。`new` 包裝屬主，`is_alive` 直接查活。

時鐘推進到 `u64::MAX` 後不存在下一拍：回收截止時間查詢回傳 `None`，觸發時也視為無截止時間處理，迴圈不會因零超時而空轉，鉤子也不會每輪重複執行。

### 阻塞池

阻塞池整體位於 `std` 特性下。`BlockingPool` 在首次 `spawn` 時才建立第一個工作執行緒，閒置超過 `idle_timeout` 的執行緒自行退出。

- `new(cfg)`、`with_wake(cfg, wake)`：依設定建立池，後者附帶迴圈喚醒來源。
- `spawn`：提交閉包並返回 `BlockingHandle<R>`。
- `worker_cnt`、`idle_cnt`、`pending_cnt`、`shutdown`：觀察計數或關閉池。
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`：預設上限為 `DEFAULT_MAX_THREAD`，預設空閒時間為 `DEFAULT_IDLE_TIMEOUT`；`WorkerInit` 是每個工作執行緒在第一個任務前執行一次的鉤子，預設無操作，平台可用它設定能效核心的綁定或後台 QoS。
- `BlockingHandle` 實作 `Future<Output = io::Result<R>>`，提供 `is_finished`、`cancel` 與 `abort`，丟棄句柄即取消任務。
- `spawn_blocking`、`try_spawn_blocking` 與 `worker_stack_byte`：將閉包提交到目前進入的上下文，或計算工作執行緒的堆疊底限（至少 8 MiB，對應 `RUST_MIN_STACK`）。

### 跨核心喚醒與錯誤

- `WakeDrainQueue` 與 `WakeReturn`：`WakeDrainQueue` 是擁有者執行緒側的票據收件匣，`set_remote_wake` 安裝循環喚醒來源；`WakeReturn` 是交給遠端執行緒的生產者句柄。跨核票據直接落到任務記錄的收件匣指標上，不經過任何註冊表，也不加鎖；收件匣按代際複用，代際不符的票據原樣退回給發送方，上下文銷毀時則回到進程內複用池。
- `CoreState` 與 `TaskWakeRef`：`CoreState` 封裝跨執行緒睡眠邊緣閘控，提供 `CORE_RUNNING`、`CORE_SLEEPING`、`CORE_NOTIFIED` 與 `CORE_PENDING` 四個狀態常量；`TaskWakeRef` 是 8 位元組的零原子直連喚醒句柄，在擁有者執行緒的構造、喚醒與釋放階段均為零原子操作。
- `UiWakeBridge`：圍繞平台 `UiWakeAdapter` 合併跨執行緒喚醒訊號，提供 `new`、`adapter`、`is_armed` 與 `rearm_latch`。
- `BareCoreTlsSlot` 與 `register_bare_tls_hook`：僅在 `not(feature = "std")` 下提供，用於裸機平台發布每核靜態槽與回調。
- `ExecError`：區分任務取消、任務恐慌、缺少執行器與執行器已關閉；`std` 下轉換為 `std::io::Error`，裸機下轉換為 `hio_trait::IoError`，並將具體原因編碼在原始系統碼欄位中，`JoinResultExt` 因此仍能區分取消與恐慌。`TaskWakeRef` 保持 8 位元組零原子句柄，`TaskHdr` 保持 56 位元組，兩者由編譯期 `assert_size!` 釘住。

## 效能評估明細

${ ./bench/detail.md }
