# hio_mock

hio 的確定性混沌後端，為單核心事件迴圈提供可重現的故障注入、純記憶體檔案系統與網路，以及手動推進的時鐘。它把完成型操作的提交、完成、取消與回收放在同一條測試迴圈裡，讓零複製、緩衝區租借與頁面回收這些路徑可以在沒有真實核心的情況下反覆驗證。

## 效能評測

${ ./bench.md }

## 核心特點

- 單核故障注入：全部操作在同一條執行緒的驅動上排隊，依種子注入亂序完成、短傳輸、託管緩衝耗盡與遲到完成。
- 分頁槽表：`PagedSlab` 以 4KB 頁容納 64 個在途槽，全空頁依指數移動平均水位在週期回收或手動回收時釋放；回收抬升 `gen_floor`，遲到的完成不會命中復用槽。
- 兩段式零複製：`tcp_send_zc` 先收到帶 `MORE` 的完成，緩衝區仍由核心持有，隨後 `NOTIF` 才喚醒任務並交回同一塊；任務被捨棄時，`hio_slab::RawGuard` 權杖將所有權留在槽位中，通知抵達後才釋放。
- 能力對齊：`cap()` 只宣告真實實作的能力，記憶體網路沒有核心 TLS 描述子，因此 `ktls` 為假。
- 純記憶體後端：`MockFs` 儲存目錄樹與檔案內容，`MockNet` 以位元組環連接流端點，資料報支援批次收發、分段卸載、已連線收發（`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`）、TTL 與顯式擁塞通知位。
- 記憶體態信號注入：`SignalState` 用槽位自由列表維護 `MockSignal` 監聽，`inject_signal` 與 `inject_signal_err` 按信號位圖鎖存投递和故障，連續 `await` 之間不丟事件，無須系統呼叫與原子指令。
- 手動時鐘：`MockClock` 不讀取作業系統時間，由測試循環按步推進，驅動每步固定前進一毫秒。
- 種子可再現：同一 `ChaosCfg` 種子產生同一條故障序列，計數器與槽頁變化可逐次比對。

## 檔案佈局

| 檔案                     | 內容                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | 模組匯出，公開介面皆從套件根匯入。                                            |
| `src/chaos.rs`           | `ChaosCfg`、`ChaosStat`、`is_enobufs` 與隨機串流。                              |
| `src/clock.rs`           | `MockClock` 與每毫秒的奈秒常數。                                              |
| `src/wake.rs`            | `MockWake`、執行緒本地喚醒登記與驅動編號。                                    |
| `src/signal.rs`          | `SignalState`、`MockSignal` 與信號槽自由列表。                                |
| `src/topo.rs`            | `MockTopo` 與固定的 12 處理器佈局。                                           |
| `src/fs/`                | `MockFs` 純記憶體目錄樹與 `MockFile` 句柄。                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` 與 `FsBulkDirDriver` 的記憶體實作。                     |
| `src/net.rs`             | `MockNet`、`MockBufPool`、`MockManagedBuf`、`MockSock` 與 `MockUnboundSock`。 |
| `src/net_ext.rs`         | `NetExtDriver` 的調校、窺探與散列資料報。                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`、`ShmDriver` 與 `TtyDriver` 模擬，以及 `MockSpawnRecord` / `MockShm` / `MockRawGuard`。 |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`、`WatchDriver` 與 `UdsHandlePassDriver` 模擬。 |
| `src/ext.rs`             | `ExtChaosCfg`、`ExtChaosStat` 與擴展故障注入計數。                            |
| `src/driver/`            | `MockDriver`、`MockPlatform`、操作佇列與各類非同步任務。                        |
| `examples/mock_chaos.rs` | 完整示範：拓撲、零拷貝、取消、檔案、租借緩衝、頁回收與時鐘。                  |

## 使用與介面

```rust
//! 在單執行緒上驅動確定性混沌後端：探測模擬拓撲，以兩段式零複製傳送，
//! 在核心仍持有緩衝區時取消 future，將模擬檔案串流送入模擬通訊端，
//! 租用託管接收緩衝區並收縮 4KB 槽頁。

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

/// 可重現故障串流的種子。
const SEED: u64 = 0x5eed_cafe;
/// 零複製示範的酬載。
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// 寫入模擬檔案的酬載。
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// 送入託管接收的酬載。
const MANAGED_TEXT: &[u8] = b"managed receive";
/// 一個模擬毫秒的奈秒數。
const NS_PER_MS: u64 = 1_000_000;
/// 頁面收縮示範中提交的槽位數，超過兩個 4KB 頁面。
const BURST_CNT: usize = 130;

/// 在迴圈步進之間輪詢 `fut`，直到完成。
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

/// 列印 12 個 CPU、兩個節點的拓撲與一次核心放置。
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

/// 執行兩段式零複製傳送並交回同一塊緩衝區。
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // 第一階段：核心投遞 `MORE` 並保留緩衝區。
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // 第二階段：`NOTIF` 喚醒 future 並交回同一塊緩衝區。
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

/// 在核心仍持有緩衝區時捨棄零複製 future。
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

  // future 已消失，但槽位仍持有緩衝區。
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

/// 寫入模擬檔案、預留空間並將它串流送入模擬通訊端。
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

/// 租用託管接收緩衝區並容忍注入的耗盡。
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

/// 填滿若干槽頁，再將空閒頁面歸還配置器。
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
  // 等待回收頁面的遲到完成抵達並被捨棄。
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

/// 讀取兩個時鐘並手動推進驅動程式的時間。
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

/// 列印混沌引擎收集的計數器。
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

完整的可執行示範請見 [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs)。

## 介面

### 驅動與平台

`MockPlatform` 實作 `Platform`：`probe_topo` 回傳 `MockTopo`，`new_driver` 回傳驅動與喚醒句柄；關聯型別 `Topo`、`Wake` 與 `Driver` 分別是 `MockTopo`、`MockWake` 與 `MockDriver`。

`MockDriver` 持有整條測試循環的狀態，只能在建立它的執行緒上使用。

- `new` / `with_chaos`：依據 `DriverCfg` 建立平靜驅動，或附上顯式的混沌配置；兩者皆會回傳 `Rc<Self>` 與 `MockWake`。無效的 `DriverCfg` 幾何在註冊任何驅動狀態前，即以 `InvalidInput` 拒絕。
- `tick`：把暫存佇列送入在途清單並推進一步，回傳本步完成的操作數量。
- `advance_clock` / `now_ns`：手動推進或讀取模擬時間。
- `chaos_stat`：取回計數器快照。
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`：在途槽數、4KB 頁數、世代起點與累計回收頁數。
- `raw_wait_slot_cnt`：原始的就緒等待槽數量，為零表示沒有槽洩漏。
- `tcp_pair` / `uds_pair`：建立一組已連線的串流端點。
- `set_direct_io`：選擇是否接受無緩衝開啟。
- `take_wake_cnt` / `take_wake_record`：讀取並清零本地喚醒記錄；後者同時回傳最近一次在屬主執行緒經 `wake_from_core` 登記的來源核心。
- 實作 `Clock`：`now_ns` 轉發至模擬時鐘。
- 實作 `IoDriver`：`flush_submit` 搬移暫存佇列，`submit_wait` 只推進一個虛擬步並忽略 `timeout`，`reclaim_idle` 立即回收空閒頁面，`local_wake` 回傳指向本迴圈的喚醒控制代碼。mock 不 park 真實執行緒：網路與檔案狀態都屬於擁有者執行緒，兩步之間沒有能完成操作的外部來源；遠端喚醒只 `unpark` 擁有者執行緒，必須真正 park 才能觀察。真實阻塞還會破壞確定性並讓 Miri 無法檢查，因此等待語義需要呼叫方輪詢完成並再次推進，不能依照核心 `submit_wait` 的阻塞語義理解。
- 同時實作 `NetDriver`、`TcpDriver`、`UdpDriver`、`UdsDriver`、`SendFileDriver` 與 `FsDriver`，把檔案與通訊端請求排入同一在途清單。

### 混沌配置與計數

`ChaosCfg` 描述故障率，百分比欄位經 `with_*` 方法設定時截斷至 100。

- `seed`：可再現隨機流的種子。
- `reorder_pct`：完成亂序的百分比。
- `short_io_pct`：傳輸被截短的百分比。
- `short_max_len`：短傳輸的最大位元組數。
- `enobufs_pct`：託管緩衝分配失敗的百分比。
- `zc_notif_delay_max`：零拷貝通知前的最大延遲節拍數，類型保證非零。
- `stale_cqe_pct`：留下遲到完成的百分比。
- `reclaim_every_tick`：每隔多少節拍回收一次閒置頁，零表示關閉。
- `new`：平靜配置，不注入故障；`Default` 等同於 `new(0)`。
- `stress`：高強度配置，亂序 40%、短傳輸 35%、短傳輸上限 64 位元組、耗盡 15%、通知延遲 3 拍、遲到 30%、每 16 拍回收。
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`：逐項覆蓋對應欄位。

`ChaosStat` 保存計數器：`submit_cnt` 提交數，`complete_cnt` 完成數，`reorder_cnt` 亂序數，`short_io_cnt` 短傳輸數，`enobufs_cnt` 耗盡次數（池耗盡與注入耗盡都計入），`zc_more_cnt` 帶 `MORE` 的首次完成數，`zc_notif_cnt` 通知完成數，`cancel_cnt` 在途任務被捨棄數，`orphan_drop_cnt` 被釋放的孤兒槽數（完成時釋放的孤兒槽與任意執行緒解構時釋放的未領養端點都計入），`stale_cqe_injected_cnt` 注入的遲到完成數，`stale_cqe_ignored_cnt` 被捨棄的遲到完成數，`reclaim_page_cnt` 回收頁面數。

`is_enobufs` 判斷錯誤是否為注入的耗盡：分類為 `OutOfMemory`，且系統碼等於注入標記 `105`。錯誤值零配置，池耗盡與注入耗盡回傳同一個錯誤。

### 拓撲

`MockTopo` 模擬 2 個非統一記憶體存取節點，每個節點有 2 個效能核心與 2 個能效核心，每個效能核心帶 2 個超執行緒兄弟，共 12 個邏輯處理器。

- `new` / `with_cpu_li` / `Default`：建立預設佈局，或依呼叫方給出的處理器清單建立。
- `reset_pin`：清空目前執行緒的繫核心記錄。
- `Topology`：`probe` 回傳固定佈局，`allowed_cpu_li` 給出處理器清單，`pin_current` 記錄目前處理器，`pin_verify` 核對記錄。

### 喚醒

`MockWake` 是跨執行緒喚醒句柄，實作 `RemoteWake`。

- `wake` / `wake_from_core`：在屬主執行緒上累加計數，`wake_from_core` 還會記錄來源核心；在別的執行緒上兩者皆只呼叫 `Thread::unpark`，不改寫登記表。
- 驅動銷毀後到達的喚醒不會重建登記項，執行緒本地的登記表不會滯留。
- `MockDriver::take_wake_record` 讀取並清零計數與最近來源核心；`take_wake_cnt` 只回傳計數，同樣會清零該記錄。

### 時鐘

`MockClock` 是不讀取作業系統時間的單調時鐘。

- `new`：停在零時刻。
- `now_ns` / `tick_cnt`：目前奈秒數與已執行步數。
- `advance` / `advance_ns`：依時間間隔或奈秒數推進，飽和相加。
- `step_tick`：推進給定奈秒數並把步數加一。
- `Clock::now_ns`：與固有方法同名，轉發至同一讀數。

### 檔案系統

`MockFs` 是 `FsDriver` 背後的純記憶體實作：根目錄為 `/`，路徑依 `/` 與 `\` 切分並消解 `.` 與 `..`，每個開啟的檔案對應一個句柄，目錄清單依名稱排序。`MockFile` 是帶編號的句柄，實作 `Debug`。

- 開啟時會檢查 `direct`、`create`、`create_new` 與 `truncate`；父路徑必須是目錄，獨佔建立時若遇到已被佔用的名稱（包含懸空的符號連結），則回傳 `AlreadyExists`，且不跟隨末端連結。
- 僅以追加模式開啟即取得寫入權限，寫入操作始終落在檔案結尾；建立新檔案時使用呼叫方傳入的權限位，不套用主機的 umask，重新開啟則不改變已有權限。
- 讀寫操作會依開啟時的模式檢查權限；追加寫入落在檔案結尾；非空寫入會零擴展檔案；空寫入回傳零，長度與時間戳記維持不變；`file_alloc` 僅預留容量；`file_set_len` 調整長度；超出位址空間的長度會被拒絕，預留失敗則回傳記憶體不足。
- 註冊的原始句柄會保持註冊時的開啟模式與 inode 存活狀態，只能被接管一次，接管後關閉會釋放原有引用。
- 目錄操作涵蓋建立、遞迴建立、刪除檔案、刪除空目錄、重新命名、目錄同步與列舉；根目錄不能刪除或重新命名，重新命名不能把目錄移入自身子樹。
- 路徑非合法 UTF-8、範圍溢出位址空間、目錄非空等情況映射為對應的 `io::ErrorKind`。

`FsDriver` 的關聯型別 `File` 為 `MockFile`，方法包括 `file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`，以及 `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。

`SendFileDriver` 的 `send_file_raw` 從模擬檔案讀取指定區間並寫入串流端點，回傳實際位元組數。

### 緩衝池與通訊端

`MockBufPool` 由 `NetDriver::buf_pool_new` 建立，儲存固定數量的零初始化分塊。

- `total_cap` / `buf_len` / `free_cnt`：分塊總數、每塊位元組數與目前閒置數。
- 取得區塊失敗回報 `ENOBUFS`，注入耗盡也會導向同一錯誤；`buf_acquire` 與各條託管接收路徑共享同一注入計數，因此 UDP 託管接收封包的池耗盡在 mock 中同樣可見。
- `MockManagedBuf` 是租出的分塊：`as_slice` 給出已初始化前綴，`cap` 給出整塊容量，實作 `Deref`、`AsRef`、`Debug`、`IoBuf`、`IoBufMut` 與 `SetLen`；析構時把分塊還給池。

`MockSock` 是登記在驅動程式上的通訊端控制代碼。`MockUnboundSock` 是驅動程式開啟但尚未交給事件迴圈的控制代碼；`sock_adopt` 核對驅動程式與擁有者執行緒，外來控制代碼回報 `Unsupported`；已接受但未領養的控制代碼無論在本執行緒還是其他執行緒解構，都將端點編號寫入驅動程式的共享釋放佇列，由驅動程式下一步釋放，符合 `UnboundSock` 的 `Send` 與線性所有權契約。

`NetDriver` 的方法有 `sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new` 與 `sock_close`，兩個從標準庫通訊端接管的方法回傳 `Unsupported`。

`TcpDriver` 會覆蓋 `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` 與 `tcp_shutdown`；`tcp_connect_with` 會先連接再傳送緩衝區。通配監聽所接受的連接會以客戶端撥號的目標作為本機地址，臨時埠耗盡時綁定會回報 `AddrInUse`。未呼叫 `listen` 的串流套接字上執行 accept，會以 `InvalidInput` 完成。

`UdpDriver` 覆寫 `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`、`udp_recv_from`、`udp_recv_connected`、`udp_recv_meta_from`、`udp_recv_batch`、`udp_send_to`、`udp_send_connected`、`udp_send_batch` 與 `udp_send_gso`，另有非阻塞的 `try_recv_from`、`try_recv_connected`、`try_send_to`、`try_send_connected`、`try_recv_batch`、`try_send_batch` 與 `try_send_gso`。`udp_recv_meta_from` 與批次路徑會回報同一份中繼資料：`len` 不會超過接收緩衝容量，`truncated` 標示資料報遭裁剪，段大小與 ECN 位原樣保留；預設的 `udp_recv_managed_from` 經 `buf_acquire` 取得區塊，與其他託管取得區塊共享耗盡注入。預設分段負載為 1472 位元組，資料報臨時埠從 50000 起分配，耗盡時綁定會回報 `AddrInUse`。

`UdsDriver` 涵蓋 `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` 與 `uds_shutdown`；路徑監聽表保證同一路徑只能綁定一次，本機位址用未指定位址表示。

### 擴展混沌模擬

- `ExtChaosCfg` 與 `ExtChaosStat`：分別注入目錄監聽溢出（`watch_overflow_pct`）、亂序（`watch_reorder_pct`）、位元組鎖衝突（`lock_conflict_pct`）、UDS 句柄配額上限（`handle_quota_cap`）與控制報文截斷（`cmsg_trunc_pct`）。
- 覆蓋契約：`WatchDriver`、`MountWatchDriver`、`FsExtDriver`（inode、硬鏈、軟鏈、範圍鎖、時間戳與向量讀寫）、`FsBulkDirDriver`、`NetExtDriver`、`UdsHandlePassDriver`、`ShmDriver`、`ProcSpawnDriver` 與 `TtyDriver`，全部保持單核無系統呼叫並適配 Miri 嚴格檢查。
- 對應句柄：`MockDirWatch`、`MockMountWatch`、`MockShm`、`MockSignal`、`MockRawGuard`；`MockDriver::proc_record` 回傳該 pid 的 `MockSpawnRecord`，記錄程式、參數、環境、工作目錄、繼承句柄、已遞送訊號與掛起狀態。

## 效能評測明細

${ ./bench/detail.md }
