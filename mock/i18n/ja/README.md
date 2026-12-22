# hio_mock

hio の決定論的カオスバックエンド。単一コアイベントループに、再現可能な障害注入、純インメモリファイルシステムとネットワーク、手動進める時計を提供する。将来完了型操作の提出・完了・キャンセル・回収を同一のテストループに集約し、ゼロコピー、バッファ貸出、ページ回収といったパスを実際のカーネルなしで反復検証可能にする。

## パフォーマンス評価

${ ./bench.md }

## コア特徴

- 単一コアのフォールトインジェクション：全操作が同一スレッドのドライブ上でキューイングされ、シードに基づき乱序完了、短縮転送、管理バッファ枯渇、遅延完了を注入する。
- ページスロットテーブル：`PagedSlab` は 4KB ページに 64 個のインフライトスロットを保持する。全空ページは指数移動平均水位により、周期回収または手動回収時に解放される。回収により `gen_floor` が上昇し、遅れた完了は再利用スロットにヒットしない。
- 2フェーズゼロコピー：`tcp_send_zc` はまず `MORE` を伴う完了を受取り、バッファはまだカーネルが保持している。その後 `NOTIF` でタスクがウェイクアップされ同一ブロックが返却される。タスクが破棄された場合、`hio_slab::RawGuard` トークンが所有権をスロットに残し、通知が到達して初めて解放される。
- 能力の整合：`cap()` は実装が実際に持つ能力のみを宣言する。インメモリネットワークにはカーネル TLS 記述子が存在しないため、`ktls` は偽となる。
- 純メモリバックエンド：`MockFs` がディレクトリツリーとファイル内容を保存し、`MockNet` はバイトリングでストリームエンドポイントをつなぐ。データグラムはバッチ送受信、セグメントオフロード、コネクテッド送受信（`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`）、TTL および Explicit Congestion Notification ビットをサポート。
- メモリ状態シグナル注入：`SignalState` はスロット自由リストで `MockSignal` の監視を管理し、`inject_signal` と `inject_signal_err` はシグナルビットマップに従ってラッチして配信と障害を注入する。連続した `await` 間でもイベントを失わず、システムコールおよび原子命令は不要。
- 手動クロック：`MockClock` は OS の時刻を読み取らず、テストループがステップごとに進める。各ステップで固定 1ms 前進。
- シード再現可能：同一の `ChaosCfg` シードは同一のフォールトシーケンスを生成し、カウンターとスロットページ変化を逐次比較できる。

## ファイルレイアウト

| ファイル                 | 内容                                                                                         |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | モジュールエクスポート。パブリックインターフェースはすべてパッケージルートからインポート。   |
| `src/chaos.rs`           | `ChaosCfg`、`ChaosStat`、`is_enobufs` および乱数ストリーム。                              |
| `src/clock.rs`           | `MockClock` と 1ms ごとのナノ秒定数。                                                        |
| `src/wake.rs`            | `MockWake`、スレッドローカルウェイク登録とドライブ番号。                                     |
| `src/signal.rs`          | `SignalState`、`MockSignal` およびシグナルスロットの自由リスト。              |
| `src/topo.rs`            | `MockTopo` と固定の 12 プロセッサレイアウト。                                                |
| `src/fs/`                | `MockFs` 純メモリディレクトリツリーと `MockFile` ハンドル。                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` と `FsBulkDirDriver` のメモリ実装。                     |
| `src/net.rs`             | `MockNet`、`MockBufPool`、`MockManagedBuf`、`MockSock` と `MockUnboundSock`。                |
| `src/net_ext.rs`         | `NetExtDriver` のチューニング、ピークとハッシュデータグラム。                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`、`ShmDriver` および `TtyDriver` のシミュレーション、ならびに `MockSpawnRecord` / `MockShm` / `MockRawGuard`。 |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`、`WatchDriver` および `UdsHandlePassDriver` のシミュレーション。 |
| `src/ext.rs`             | `ExtChaosCfg`、`ExtChaosStat` および拡張フォールトインジェクションカウンター。                            |
| `src/driver/`            | `MockDriver`、`MockPlatform`、操作キューと各種非同期タスク。                        |
| `examples/mock_chaos.rs` | 完全デモ：トポロジー、ゼロコピー、キャンセル、ファイル、借用バッファ、ページ回収とクロック。 |

## 使用とインターフェース

```rust
//! 単一スレッド上で決定論的カオスバックエンドを駆動する：模擬トポロジーの探索、2フェーズゼロコピー送信、
//! カーネルがまだバッファを保持している状態で future をキャンセルし、模擬ファイルを模擬ソケットへストリーミングで送信、
//! マネージド受信バッファを借り出し、4KB スロットページを縮小する。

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

/// 再現可能な障害ストリームのシード。
const SEED: u64 = 0x5eed_cafe;
/// ゼロコピーデモのペイロード。
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// 模擬ファイルに書き込むペイロード。
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// マネージド受信に渡すペイロード。
const MANAGED_TEXT: &[u8] = b"managed receive";
/// 1 模擬ミリ秒のナノ秒数。
const NS_PER_MS: u64 = 1_000_000;
/// ページ縮小デモで提出されるスロット数。4KB ページ 2 枚を超える。
const BURST_CNT: usize = 130;

/// ループの各ステップ間で `fut` をポーリングし、完了まで繰り返す。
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

/// 12 CPU・2 ノードのトポロジーと 1 回のコア割り当てを出力する。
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

/// 2フェーズゼロコピー送信を実行し、同一バッファを返却する。
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // 第 1 フェーズ：カーネルが `MORE` を投递しバッファを保持する。
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // 第 2 フェーズ：`NOTIF` が future をウェイクアップし同一バッファを返却する。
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

/// カーネルがまだバッファを保持している状態でゼロコピー future を破棄する。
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

  // future は既に消えているが、スロットはまだバッファを保持している。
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

/// 模擬ファイルに書き込み、領域を予約し、模擬ソケットへストリーミングで送信する。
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

/// マネージド受信バッファを借り出し、注入された枯渇を許容する。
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

/// 複数のスロットページを埋め、空きページをアローケータに返却する。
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
  // 回収ページの遅延完了が到達して破棄されるのを待つ。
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

/// 2 つのクロックを読み取り、駆動時刻を手動で進める。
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

/// カオスエンジンが集めたカウンターを出力する。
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

完全実行可能なデモは [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) を参照。

## インターフェース

### ドライブとプラットフォーム

`MockPlatform` は `Platform` を実装：`probe_topo` は `MockTopo` を返し、`new_driver` はドライブとウェイクハンドルを返す。関連型 `Topo`、`Wake`、`Driver` はそれぞれ `MockTopo`、`MockWake`、`MockDriver`。

`MockDriver` はテストループ全体の状態を持ち、作成スレッドでのみ使用可能。

- `new` / `with_chaos`：`DriverCfg` に従って静穏ドライバを作成するか、明示的なカオス設定を付与します。どちらにも `Rc<Self>` と `MockWake` が返されます。不正な `DriverCfg` ジオメトリは、いかなるドライバ状態も登録される前に `InvalidInput` によって拒否されます。
- `tick`：ステージングキューをインフライトリストに移し 1 ステップ進め、このステップで完了した操作数を返す。
- `advance_clock` / `now_ns`：シミュレーション時間を手動進めたり読取ったりする。
- `chaos_stat`：カウンターのスナップショットを取得。
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`：インフライトスロット数、4KB ページ数、世代フロア、累計回収ページ数。
- `raw_wait_slot_cnt`：生のレディウェイトスロット数。ゼロの場合はスロットリークがないことを示します。
- `tcp_pair` / `uds_pair`：接続済みストリームエンドポイントの一対を作成。
- `set_direct_io`：バッファなしオープンを受けるかどうかを選択する。
- `take_wake_cnt` / `take_wake_record`：ローカルウェイク記録を読み取ってゼロクリア。後者はさらに所有スレッドで `wake_from_core` 経由で登録された直前のソースコアも返す。
- `Clock` を実装：`now_ns` はシミュレーションクロックに転送。
- `IoDriver` を実装：`flush_submit` がスタッシュキューを転送し、`submit_wait` は仮想ステップを 1 進め `timeout` を無視し、`reclaim_idle` は即座にアイドルページを回収し、`local_wake` は本ループを指すウェイクハンドルを返す。mock は実際のスレッドを park しない：ネットワークとファイルの状態はすべて属主スレッドに属し、2 ステップの間に操作を完了できる外部ソースが存在しない。リモートウェイクは属主スレッドを `unpark` するだけで、観察するには実際に park する必要がある。実際のブロッキングは決定論性を壊し Miri の検査も不能にするため、待ちセマンティクスは呼び出し側が完了をポーリングして再度進める必要があり、カーネルの `submit_wait` のブロッキングセマンティクスと同様に解釈してはならない。
- さらに `NetDriver`、`TcpDriver`、`UdpDriver`、`UdsDriver`、`SendFileDriver`、`FsDriver` を実装し、ファイルとソケットリクエストを同一インフライトリストにキューイングする。

### カオス設定とカウンタ

`ChaosCfg` はフォールトラートを記述し、パーセンテージフィールドは `with_*` メソッド経由で設定時に 100 で切り捨てられる。

- `seed`：再現可能な乱数ストリームのシード。
- `reorder_pct`：完了乱序のパーセンテージ。
- `short_io_pct`：転送が短縮されるパーセンテージ。
- `short_max_len`：短転送の最大バイト数。
- `enobufs_pct`：管理バッファ割当て失敗のパーセンテージ。
- `zc_notif_delay_max`：ゼロコピー通知前の最大遅延ビート数（型によりゼロでないことが保証される）。
- `stale_cqe_pct`：遅延完了を残すパーセンテージ。
- `reclaim_every_tick`：何ステップごとにアイドルページを回収するか。ゼロは無効。
- `new`：静穏設定、フォールトを注入しない。`Default` は `new(0)` と等価。
- `stress`：高強度設定。乱序 40%、短転送 35%、短転送上限 64 バイト、枯渇 15%、通知遅延 3 ステップ、遅延 30%、16 ステップ毎に回収。
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`：対応するフィールドを個別にオーバーライド。

`ChaosStat` がカウンターを保持する：`submit_cnt` 提出数、`complete_cnt` 完了数、`reorder_cnt` 乱順数、`short_io_cnt` 短送受信数、`enobufs_cnt` 枯渇回数（プールの枯渇と注入枯渇の両方を計上）、`zc_more_cnt` `MORE` 付きの初回完了数、`zc_notif_cnt` 通知完了数、`cancel_cnt` 実行中タスクの破棄数、`orphan_drop_cnt` 解放された孤児スロット数（完了時に解放された孤児スロットと、任意のスレッドのデストラクト時に解放された未採用エンドポイントを両方計上）、`stale_cqe_injected_cnt` 注入された遅延完了数、`stale_cqe_ignored_cnt` 破棄された遅延完了数、`reclaim_page_cnt` 回収ページ数。

`is_enobufs` はエラーが注入された枯渇かどうかを判定する：分類が `OutOfMemory` かつシステムコードが注入マーカー `105` に等しい。エラー値はゼロアロケーションで、プール枯渇と注入枯渇は同じエラーを返す。

### トポロジー

`MockTopo` は 2 個の NUMA ノードをシミュレート。各ノードにパフォーマンスコア 2 個と省電力コア 2 個、各パフォーマンスコアに 2 個のハイパスレッド兄弟があり、合計 12 個の論理プロセッサ。

- `new` / `with_cpu_li` / `Default`：デフォルトレイアウトを構築するか、呼び出し側が指定したプロセッサリストで構築。
- `reset_pin`：現在のスレッドのピン記録をクリア。
- `Topology`：`probe` は固定レイアウトを返し、`allowed_cpu_li` はプロセッサリストを返す、`pin_current` は現在のプロセッサを記録、`pin_verify` は記録を照合。

### ウェイク

`MockWake` はスレッド間ウェイクハンドルで、`RemoteWake` を実装。

- `wake` / `wake_from_core`：所有スレッド上でカウントを累加。`wake_from_core` はソースコアも記録する。他スレッドでは両方とも `Thread::unpark` を呼ぶのみで、登録テーブルを書き換えない。
- ドライブ破棄後に到着したウェイクは登録エントリを再構築せず、スレッドローカル登録テーブルは滞留しない。
- `MockDriver::take_wake_record` はカウントと直前ソースコアを読み取ってゼロクリア。`take_wake_cnt` はカウントのみを返し、同様にこの記録をゼロクリアする。

### クロック

`MockClock` は OS 時刻を読まない単調クロック。

- `new`：ゼロ時刻で停止。
- `now_ns` / `tick_cnt`：現在のナノ秒数と実行済みステップ数。
- `advance` / `advance_ns`：時間区間またはナノ秒数で進め、飽和加算。
- `step_tick`：指定ナノ秒数進め、ステップ数を 1 加算。
- `Clock::now_ns`：同名の固有メソッドがあり、同一読み取り値に転送。

### ファイルシステム

`MockFs` は `FsDriver` 背後の純メモリ実装：ルートディレクトリは `/`、パスは `/` と `\` で分割し `.` と `..` を解消、各オープンファイルはハンドルに対応、ディレクトリ一覧は名称順。`MockFile` は番号付きハンドルで、`Debug` を実装。

- 開封時に `direct`、`create`、`create_new`、`truncate` をチェックします。親パスはディレクトリでなければならず、排他的作成時に既に使用されている名前（宙ぶらりんのシンボリックリンクを含む）に遭遇した場合 `AlreadyExists` を返し、末尾セグメントのリンクは追跡しません。
- 追記のみで開くと書き込み権限が得られ、書き込みは常にファイル末尾に行われます。新規作成ファイルには呼び出し元が指定した権限ビットが使用され、ホストの umask は適用されません。再開封しても既存の権限は変更されません。
- 読み書きは開封時のモードに従って権限がチェックされます。追記書き込みはファイル末尾に行われます。空でない書き込みはファイルをゼロ拡張します。空の書き込みはゼロを返し、長さとタイムスタンプは変更されません。`file_alloc` は容量の予約のみを行います。`file_set_len` は長さを調整します。アドレス空間を超える長さは拒否され、予約失敗時はメモリ不足を返します。
- 登録された生ハンドルの開封モードと inode の生存は登録時のまま維持され、引き継ぎは一度のみ可能です。引き継ぎ後のクローズで元の参照が解放されます。
- ディレクトリ操作は作成、再帰作成、ファイル削除、空ディレクトリ削除、名前変更、ディレクトリ sync、列挙をカバー。ルートディレクトリは削除・名前変更不可、名前変更でディレクトリを自身のサブツリー内に移動できない。
- パスが合法な UTF-8 でない、範囲がアドレス空間を超過、ディレクトリが空でないなどの場合に対応する `io::ErrorKind` にマッピング。

`FsDriver` の関連型 `File` は `MockFile`。メソッドには `file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、および `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir` が含まれる。

`SendFileDriver` の `send_file_raw` はシミュレーションファイルから指定範囲を読み、ストリームエンドポイントに書き込み、実際バイト数を返す。

### バフープールとソケット

`MockBufPool` は `NetDriver::buf_pool_new` で作成され、固定数のゼロ初期化チャンクを保持。

- `total_cap` / `buf_len` / `free_cnt`：チャンク総数、各チャンクのバイト数、現在アイドル数。
- ブロック取得の失敗は `ENOBUFS` を返し、注入枯渇も同じエラーに至る。`buf_acquire` と各マネージド受信パスは同一の注入カウンターを共有するため、UDP マネージド受信のプール枯渇も mock で同様に観測できる。
- `MockManagedBuf` は借用されたチャンク：`as_slice` は初期化済みプレフィックスを返し、`cap` はチャンク全体容量を返す。`Deref`、`AsRef`、`Debug`、`IoBuf`、`IoBufMut`、`SetLen` を実装。破棄時にチャンクをプールへ返却。

`MockSock` はドライバに登録されたソケットハンドル。`MockUnboundSock` はドライバが開いたがイベントループにまだ引き渡されていないハンドル。`sock_adopt` はドライバと属主スレッドを検証し、外部ハンドルは `Unsupported` を返す。accept 済みだが未採用のハンドルは、本スレッドでも他スレッドでもデストラクト時にエンドポイント番号をドライバの共有解放キューに書き込み、ドライバの次のステップで解放される。`UnboundSock` の `Send` と線形所有権契約に準拠する。

`NetDriver` のメソッドは `sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close`。標準ライブラリソケットから引き継ぐ 2 つのメソッドは `Unsupported` を返す。

`TcpDriver` は `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec`、`tcp_shutdown` をオーバーライドします。`tcp_connect_with` は先に接続し、その後バッファを送信します。ワイルドカードリスンで accept された接続は、クライアントのダイヤル先をローカルアドレスとして使用します。一時ポートが枯渇した場合、バインド時に `AddrInUse` を報告します。`listen` が呼び出されていないストリームソケットで accept を実行すると `InvalidInput` で完了します。

`UdpDriver` は `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`、`udp_recv_from`、`udp_recv_connected`、`udp_recv_meta_from`、`udp_recv_batch`、`udp_send_to`、`udp_send_connected`、`udp_send_batch` および `udp_send_gso` をカバーし、さらに非ブロッキングの `try_recv_from`、`try_recv_connected`、`try_send_to`、`try_send_connected`、`try_recv_batch`、`try_send_batch` および `try_send_gso` を提供する。`udp_recv_meta_from` とバッチパスは同一のメタデータを報告する：`len` は受信バッファ容量を超えず、`truncated` がデータグラムのトリミングを示し、セグメントサイズと ECN ビットはそのまま保持される。デフォルトの `udp_recv_managed_from` は `buf_acquire` 経由でブロックを取得し、他のマネージドブロック取得と枯渇インジェクションを共有する。デフォルトのセグメントペイロードは 1472 バイト、データグラムの一時ポートは 50000 以降で割り当てられ、枯渇時はバインドで `AddrInUse` が返される。

`UdsDriver` は `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send`、`uds_shutdown` をカバー。パスリスニングテーブルにより同一パスのバインドは一度のみ、ローカルアドレスは未指定アドレスで表現。

### カオスシミュレーションの拡張

- `ExtChaosCfg` と `ExtChaosStat`：ディレクトリ監視オーバーフロー（`watch_overflow_pct`）、リオーダー（`watch_reorder_pct`）、バイトロック競合（`lock_conflict_pct`）、UDS ハンドルクォータ上限（`handle_quota_cap`）、制御メッセージ切り詰め（`cmsg_trunc_pct`）をそれぞれ注入。
- カバレッジ契約：`WatchDriver`、`MountWatchDriver`、`FsExtDriver`（inode、ハードリンク、ソフトリンク、範囲ロック、タイムスタンプおよびベクトル読み書き）、`FsBulkDirDriver`、`NetExtDriver`、`UdsHandlePassDriver`、`ShmDriver`、`ProcSpawnDriver`、`TtyDriver` すべてがシングルコア・システムコール不要を維持し、Miri の厳格チェックに適合。
- 対応するハンドル：`MockDirWatch`、`MockMountWatch`、`MockShm`、`MockSignal`、`MockRawGuard`。`MockDriver::proc_record` は該当 pid の `MockSpawnRecord` を返し、プログラム、引数、環境、作業ディレクトリ、継承ハンドル、配送済みシグナル、および pending 状態を記録する。

## パフォーマンス評価の詳細

${ ./bench/detail.md }
