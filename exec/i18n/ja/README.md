# hio_exec

hio の単コアスケジューリングカーネル。1 つの OS スレッドが 1 つの実行コアを専有し、タスク、レディキュー、タイミングホイール、ブロッキングプールのすべてがそのスレッドに帰属する。スケジューリングのホットパスではロックも原子命令も発しない。

上層に三つの機能を j 提供する：タスクの生成とウェイク、締切時刻でのタスクウェイク、ブロッキング呼び出しのカーネル外スレッドへの委譲。完了イベントは呼び出し側のドライバが投入するため、同一カーネルは実プラットフォームのドライバ上でも、純メモリベースのデターミニスティックなテストバックエンド上でも動作する。

## 性能評価

${ ./bench.md }

## 主な特徴

- バイアス付き参照カウント：56 バイトのタスクヘッダは属主スレッドでは通常のカウントを使用し、クロスカーネルクローンしたウェーカーのみがリモートカウントを経由する。ローカルウェイク・クローン・解放はいずれも通常の読み書きである。
- ペイジ分割タスクリング：128〜2048 バイトの 5 段階サイズクラスを 16 バイトアラインで 16 KiB ペイジから切り出す。コアごとに空きブロックをキャッシュし、派生と完了のホットパスでは原子命令を発しない。タスクの生存期間中はアドレスが不変。ページ全体分のブロックがすべて返却された場合、ページはそのままグローバルアロケータに返す。連続して 1 Hz の 1 拍使用されなかったサイズクラスもキャッシュブロックをページにフラッシュし、アイドルなコアがメモリを長期保持することを防ぐ。アライン要件が 16 バイトを超える future は独立ヒープ割り当てにフォールバックする。
- 零原子ルートウェイクアップ：`block_on` ルート future のウェーカーは参照カウントとウェイクビットを属主スレッドの通常セルに保持し、ローカルウェイクアップ、クローン、解放のいずれでも原子命令を発しない。他スレッドにクローンしたウェーカーのみが strong 参照に昇格し、原子フィールド経由でループに通知する。コア間ウェイクアップはロックなしフックスロットから発行され、各ウェイクアップごとにロックを取ることはなくなった。シャットダウンシグナル時はまず進行中のコア間シグナルの退去を待った後、残存するローカル参照を strong 参照カウントに換算し、遅れたウェーカーは最後に解放したスレッドが回収する。
- 単一エントリループ：エグゼキュータは各ラウンドでコンテキストエントリを 1 回のみ実行し、ウェイクアップチケット、時間進捗、タスク駆動が同じエントリ状態を共有する。タイマーなしラウンドでは 64 ラウンド単位の遅延サンプリングでクロックを回収し、アイドルまたは純ローカルループでは毎ラウンドクロックを呼び出さない。
- リモートウェイクアップ駆動の適応型スピン：実際にコア間からチケットが還流した場合、またはルート future がリモートウェイクアップを検出した場合のみ、停駐予算を `SHORT_SPIN_CNT` にリセットする。各スピンで作業を待てなければ半分にする。純単コア I/O ループではカーネル待機前にスピンがゼロになり、リモート生産者のバースト時は直後に来る次のウェイクアップをキャッチできる。
- タスクは参照を持たない：コアコンテキスト経由で派生したタスクはコンテキスト番号、受信ボックスポインタ、世代のみを記録し、生成と解放でそれぞれ参照カウント操作が 1 回ずつ省かれる。コア間チケットは当該受信ボックスに直接届くようになり、グローバルレジストリの走査は不要。受信ボックスは世代ごとに再利用され、期限切れのチケットは送信側へ戻されるため、遅れたウェーカーが新しいコンテキストに書き込まれることはない。
- ゼロアロケーションのレディキュー：2 KB の固定リングは L1 キャッシュに常駐し、加えて最近ウェイクスロット 1 本と、タスクヘッダのフィールドを再利用する侵入型オーバーフロウリストを持つ。トラフィックのピークが過ぎるとキューは固定占用に戻る。
- 定常時間タイマー：4段階64スロットのビットマップ時間ホイールは合計4 KBを占有し、次の期限時刻はビットマップの回転と末尾ゼロカウントで一度に算出され、空スロットはすべてスキップされます。また、その場で再ロード・キャンセルが可能な独立した `TimerSlot` も提供されます。`with_tick_ns` でティックを250 µsまたは500 µsに変更でき、4段階64スロットのレイアウトと4 KBの占有量は不変で、1サイクル全体で表現可能な時間はティックに応じ短縮されます。サブティックの期限時刻は正確なナノ秒の高速パスをたどり、期限が切れていない場合は連結リストを動かさず、階層連鎖をまたぐ際は期限切れの連結リスト全体を一括で再配置し、同一スロット内はFIFOを維持します。一括キャンセルは現在の最小値を除去した後、一度だけ再計算を行い、個別の再スキャンを回避します。
- 遅延ウォールクロックとウェイクアップ後フック：`now_ns` / `now_ms` は各実行ラウンドでエグゼキューターがキャッシュした単調クロックを読み取ります。`wall_clock_us` / `wall_clock_ms` は遅延キャリブレーションにより高頻度の `clock_gettime` システムコールを回避します。`register_wake_hook` を使用すると、コネクションプールや状態機械が世代ごとにカーネルからのウェイクアップ返却後の低オーバーヘッドコールバックを登録できます。
- 重み付けグループスケジューリング：補助スケジューリンググループは最小のスケーリング仮想実行時間で最適を選択し、シェア変換には事前計算済みの固定小数点逆数を使用します。乗算加算1回と右シフト1回で課金でき、もはや整数除算は行いません。各ポーリングではウォールクロックの差額で課金し、1回の課金は協調スライスを上限とします。コアスレッドがOSにプリエンプトされた時間はプリエンプトされたグループには計上されません。poll 内での真のブロッキングも同様に1スライスのみ計上します。これはスレッドがコア全体を独占しているためで、ブロッキングタスクは本来ブロッキングプールに任せるべきものです。補助グループを一度も使用したことのないコアは、アイドルリセットを完全にスキップします。
- アイドルメモリ回収：1 Hz 回収フックはループの推進に合わせて進み、スロットテーブル、バッファプール、またはドライバーがこれによりアイドルな物理メモリを返却できる。専用タイマータスクは不要。フックは世代を備えた密集スロットテーブルに格納され、登録解除と活性確認はともに定数時間。拍快照は同一バッファを再利用し、定常動作時はアロケーションが発生しない。タスクリングテーブルの空きサイズクラスもこの拍に挂靠し、かつキャッシュブロックが実際に存在する場合のみ次の回収時間を停駐上限に組み込む。
- レイジー始動ブロッキングプール：最初のブロッキングタスクで初めてワークスレッドを作成し、アイドルタイムアウト後はスレッドが自主終了。ブロッキング機能を使用しないコアにはスレッドが残留しない。結果はロックなし単一値チャネル経由で返され、待機側はポーリング時にロックを取らず、キャンセルとプールのクローズはいずれも明示的なエラーに換算される。
- 順序付きシャットダウン：エグゼキュータはまずルートウェイクを閉じ、次にアクティブタスクをキャンセルし、タイムホイールをクリアし、ワーカースレッドをジョインし、最後にドライバを解放する。遅れて到着したウェイクは既に閉じたシグナルにのみヒットする。
- `no_std` + `alloc` のデュアルトラック：デフォルトの `std` 機能はシステムクロック、ブロッキングスレッドプール、標準ライブラリエラー変換を提供。デフォルト機能を無効にすると、スケジューリングカーネル、タイミングホイール、チケット受信ボックスは完全にコンパイル可能。ローカル状態は統一スロットインターフェースに移管され、bare-metal プラットフォームでは `register_bare_tls_hook` で「現在のコア番号 + コア毎スロットポインタ」コールバックを登録でき、未登録時はコア 0 の内蔵静的スロットにフォールバック。

## ファイル構成

- `src/lib.rs`：パッケージレベルの概要と公開インターフェースのエクスポート。
- `src/task/`：タスクヘッダー、バイアス付き参照カウント、状態機械、および生のタスクハンドル。
- `src/slab.rs`：コアごとのサイズクラス別タスクスロットキャッシュ、16 KiBページ分割、およびページレベル回収。
- `src/tls.rs`：コアローカル状態の統一スロット、ホストスレッドローカル、およびネイティブ（bare-metal）スロットコールバック。
- `src/cold_mutex.rs`：コールドパスの相互排他：ホスト `Mutex` またはネイティブの1バイトスピンロック。
- `src/portable.rs`：パニック収束、参照カウントオーバーフローによる終了、および譲渡フォールバック。
- `src/waker.rs`：デュアルパスウェイクアップテーブル、借用ウェーカー、およびコア間チケット受信トレイ。
- `src/queue/`：準備リング、オーバーフロー連結リスト、協調予算、およびコアコンテキスト。
- `src/timer/`：時間ホイール、スリープとタイムアウトプリミティブ、周期タイマー、および回収フック。
- `src/blocking.rs`：オンデマンド作成・アイドル時退出のブロッキングスレッドプール（`std` のみ）。
- `src/exec/`：エグゼキュータループ、システムクロック、およびシャットダウン順序。
- `src/join.rs`：タスク結合ハンドルと結果拡張。
- `src/comb.rs`：ゼロアロケーションの `join`、`try_join`、`select`、および `Either`。
- `src/error.rs`：タスク失敗の原因。
- `examples/exec_loop.rs`：完全なデモ：派生タスク、譲渡、タイマー、ブロッキング、およびシャットダウン時クリーンアップ。

## 使用とインターフェース

```rust
//! 決定論的モックバックエンドで `Executor` を駆動：タスク派生、
//! 協調譲渡、sleep / interval / timeout の待機、ブロッキング
//! クロージャのオフロード、1 Hz 回収フックの登録、エグゼキュータ破棄時に
//! バックグラウンドタスクがキャンセルされることをデモ。

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// 受信した回収拍の回数をカウント。
struct TickHook {
  /// 受信した拍数。
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// 保持している future が破棄された際にフラグを立てる。
struct DropProbe {
  /// メインスレッドと共有するフラグ。
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// デモで収集する値。
struct Summary {
  /// 派生タスクの出力、`JoinResultExt` 経由で読み取る。
  joined: u32,
  /// 自由エントリ経由で派生したタスクの出力。
  nested: u32,
  /// オフロードしたブロッキングクロージャの出力。
  offloaded: u32,
  /// ルート future の睡眠中に受信した回収拍数。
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
    // 派生タスクは値を生成する前に 3 回譲渡。
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // 自由エントリは本スレッドがエントリしたコンテキストを指す。
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // ブロッキングクロージャはコア外で実行し、ループ経由で結果を報告。
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // 各周期で 1 拍、同一の 4 KB タイミングホイールで提供。
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // 内層 sleep がデッドライン超過のため、レースは先にタイムアウト。
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // キャンセルされたタスクは返値ではなくキャンセルを報告。
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // モッククロックが 1 間隔を越えると、1 Hz フックがトリガー。
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // バックグラウンドタスクはここで停駐；エグゼキュータを破棄するとキャンセルされる。
    // プローブは future にキャプチャされるため、ポーリングされなかったタスクでも破棄される。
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

完全なデモは `examples/exec_loop.rs` を参照。デターミニスティックなテストバックエンド上で実行される。

## インターフェース

### エグゼキュータ

`Executor<D, C = SystemClock>` は `std` 下での `ExecutorWithClock<D, C>` のエイリアスで、1 つのコアコンテキストと 1 つのドライバをバインドする。bare-metal にはシステムクロックがないため、`Executor<D, C>` ではクロック型を明示的に指定する必要がある。単一の汎用構造体が両方のビルドを保持し、ループとクローズ順序を 1 回だけ記述。

- `new`、`with_driver_clock`、`with_clock`：それぞれシステムクロック、ドライバ自身クロック、または任意クロックで構築；`new` は `std` でのみ使用可能。
- `driver`、`ctx`、`local_wake`、`enter`：ドライバ・カーネルコンテキスト・ループウェイクハンドルを取得するか、コンテキストに入る。
- `spawn`、`spawn_blocking`、`set_blocking_cfg`：タスク派生、ブロッキングクロージャ提出、プール作成前の設定；後者は `std` でのみ存在。
- `set_poll_budget`、`poll_budget`：ポーリング予算のインストールまたは読み出し；`PollBudget` は協調タスク予算とユーザーモードバシypolling 予算に分かれ、`from_mode` が `PollMode::BusyPoll` を 50 µs 以下のスピンウィンドウにマッピングし、他の待機戦略は割り込み予算を維持。
- `register_reclaim`、`unregister_reclaim`：1 Hz リクルームフックの追加・削除。
- `block_on`：ルート future を駆動。各ラウンドでまずコア間チケットをクリアし、タイミングホイールと回収拍を推進、協調予算を 1 ラウンド実行；単コア高速パスはローカルキュー、未処理チケット、またはルートウェイクアップにまだ作業があれば次のラウンドに直接入り、三者がすべて空の場合のみ待機。タイマーなしでドライバの `has_dirty_reclaim()` が偽なら `None` を渡して無限待機、それ以外は最近のデッドラインで有界待機。ローカル空キュー判定は長さカウントのみ読み取り、レディリングを走査しない。タイミングホイールがデッドラインなし・回収フックなし・ドライバが非 dirty のラウンドはクロック読み取りをスキップし、読値は前回推進位置に停止；その後アームされた相対デッドラインと周期拍は先にクロックでその読値をリフレッシュし、絶対時間に解決。自身駆動の future 内で再入すると直接エラー。
- `Clock` と `LocalSpawn` を実装。デストロイは固定順序でシグナルを閉じ、タスクをキャンセルし、ワーカースレッドをジョインし、ドライバを解放する。

`SystemClock` は `Instant` を原点とし、読値はモノトニックナノ秒で、システム休眠時間を除外。`std` でのみ提供。bare-metal では呼び出し側が `with_clock` で自身の `Clock` を渡す。

### カーネルコンテキストとタスク

`CoreContext` はレディキュー、アクティブタスクテーブル、タイムホイール、クロスカーネルチケットインボックス、およびブロッキングプールを保持する。

- `new`、`with_now_ns`：ゼロまたは与えられた読み取り値から作成。
- `enter`：ガードのデストロイまでコンテキストにいる；`spawn` でタスクを派生。
- `drive_budget`、`drive_until_idle`、`drain_remote`：協調バジェットを 1 回実行、アイドルまで実行、またはリモートチケットのみ処理。
- `advance_time`、`now_ns`、`next_deadline_ns`、`next_wakeup_ns`、`set_clock_anchor`：時間ラインの推進と照会；`next_deadline_ns` は各回のアーム・解除・推進でリフレッシュされるキャッシュを読み取り、照会自体はタイミングホイールを借用しない。
- `next_slab_reclaim_ns`：タスクリング空き回収の次の 1 Hz 拍。キャッシュブロックがある場合のみ返す。
- `register_reclaim`、`unregister_reclaim`、`set_remote_wake`、`has_active`、`has_queued`、`wake_sink`、`shutdown_active`；`set_clock_anchor`、`set_blocking_cfg`、`spawn_blocking`、`blocking_worker_cnt`、`has_blocking_pool` は `std` の場合にのみ存在します。

準備キューは `CoreContext::drive_budget` と `has_queued` によって駆動されます。`ReadyQueue`、`push_fifo`、`push_lifo`、`pop`、`clear` は crate 内部のレイアウト詳細です。`drive_budget` は `DriveStat { polled, has_more }` を返します。`COOP_BUDGET` は公開されている協調予算です。リング容量、LIFO連続取得上限、および固定形状はすべて crate 内部のレイアウト定数であり、外部からは命名されていません。

`spawn_local` と `try_spawn_local` は現在のエントリコンテキストにタスクを派生し、`yield_now` は 1 回譲渡して再スケジュールを FIFO 側に委譲。`RawTask` はタスクレベルのスケジューリング、キャンセル、ウェイクアップ、接続を提供；`TaskSched` はタスクが保持するスケジューラ契約、`TaskHdr` は固定 56 バイトのタスクヘッダ、`current_owner_id` は現在スレッドの属主番号を返す。

`JoinHandle<T>` の結合タスクは完了通知で FIFO 側ではなく最近ウェイクアップスロットにキューイングされる：完了したタスクの同級タスクは通常同じラウンドで終了し、結合側を先に実行すると再びブロッキングするだけ。`JoinHandle<T>` は `Future<Output = ExecResult<T>>` を実装し、`std` 下では当該エイリアスは `io::Result<T>` であり、bare-metal ではアロケーション無依存の `hio_trait::IoResult<T>`。`is_finished`、`cancel`、`detach`、`abort` を提供。`JoinResultExt` は結果に `exec_error`、`is_cancelled`、`is_panicked`、`unwrap_or_cancel` を提供し、キャンセルとパニックの区別処理を可能にする。

### タイマー

`TimerWheel` は4段階ビットマップ時間ホイールです。`new`、`with_tick_ns`、`arm`、`disarm`、`advance_into`、`clear`、`next_deadline_ns` はマウント、解除、進行、照会をカバーします。`SLOT_CNT` と `WHEEL_SPAN` は crate 内部のレイアウト定数です。`NS_PER_TICK` は公開されているデフォルトティックで、`NS_PER_TICK_NZ` はティックコンストラクタが使用する `NonZeroU64` 形式です。`tick_ns` と `span_ns` は実行時のティックと表現可能な最長時間を報告します。`WHEEL_SPAN` は常にティック単位（2²⁴拍）で数値化されるため、`span_ns = WHEEL_SPAN × tick_ns` となります。デフォルト1 msでは約4.7時間、250 µsでは約70分、125 µsでは約35分です。

`sleep` と `sleep_until` は内蔵 `TimerNode` を持つ `Sleep` を返し、メモリを割り当てない。ノードは初回ポーリング時にその場で初期化されるため、内層 future がすでにレディでポーリングされない `Timeout` はデッドライン記述のみを書き、ノードを構築せず、`node` は初回ポーリング前に `None` を返す。`timeout` と `timeout_at` は `Timeout<F>` を返し、タイムアウトで `Elapsed` を報告；`interval` は `Interval` を返し、`tick` は周期で推進し、滞留拍をスキップ。`Deadline` は `Instant`（`std` 専用）またはナノ秒読値を受け取る。

`register_reclaim`、`try_register_reclaim`、`unregister_reclaim` は、コンテキストに登録される1 Hzの回収フックを管理し、周期は `RECLAIM_INTERVAL_NS` です。`TimerStat { fired, reclaimed }` は、1回の進行でトリガーされたノード数と実行されたフック数を報告します。登録は呼び出し時に進入したコンテキスト、または `Executor`/`CoreContext` で名付けられたコンテキストに適用されます。返される `ReclaimId` は所有コンテキストと世代付きスロットキーを記録し、`!Send` です。登録解除は所有コンテキストのみを照会するため、現在進入しているコンテキストがどれであるかは関係なく、所有コンテキストが破棄された後は `false` が返されます。

`WeakReclaim<T>` は `Rc<T>` を弱参照に降格させて登録する。リクレームのティックはオーナーの生存期間を延長しない：各ティックで強参照への昇格を試行するのは 1 回のみで、オーナーが解放済みの場合は何もしないとなり、`is_alive` と `has_reclaim` はいずれも `false` を返す。アイドルループはこの結果に応じて無期限に停止する。`new` はオーナーをラップし、`is_alive` は生存を直接確認する。

### ブロッキングプール

ブロッキングプールは完全に `std` 機能下にある。`BlockingPool` は初回 `spawn` で初めて最初のワークスレッドを作成し、`idle_timeout` を超えたスレッドは自主終了。

- `new(cfg)`、`with_wake(cfg, wake)`：設定に基づいてプールを作成し、後者はループのウェイクソースを持つ。
- `spawn`：クロージャを提出し `BlockingHandle<R>` を返す。
- `worker_cnt`、`idle_cnt`、`pending_cnt`、`shutdown`：カウントの観察またはプールの閉鎖。
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`：デフォルト上限 `DEFAULT_MAX_THREAD`、デフォルトアイドル `DEFAULT_IDLE_TIMEOUT`；`worker_init` は各ワークスレッドが初タスク前に 1 回実行するフックで、デフォルトは no-op、プラットフォームでこれを介して省電力コアバインドやバックグラウンド QoS を設定可能。
- `BlockingHandle` は `Future<Output = io::Result<R>>` を実装し、`is_finished`、`cancel`、`abort` を提供。ハンドルを破棄するとタスクがキャンセルされる。
- `spawn_blocking` と `try_spawn_blocking`：現在エンターしているコンテキストにクロージャを提出。

### クロスカーネルウェイクとエラー

`WakeDrainQueue` はオーナースレッド側のチケット受信箱であり、`set_remote_wake` はループのウェイクソースを設置する。`WakeReturn` はリモートスレッドに渡すプロダューサーハンドルである。

コア間チケットはレジストリを経由せずロックもかけず、タスクレコードの受信トレイポインタに直接届けられます。受信トレイは世代ごとに再利用され、世代が一致しないチケットはそのまま送信元に返されるため、遅延したウェーカーが新しいコンテキストに書き込まれることはありません。コンテキストが破棄されると、受信トレイは登録解除されるのではなく、プロセス内再利用プールに戻ります。

`ExecError` はタスクキャンセル、タスクパニック、エグゼキュータ不在、エグゼキュータクローズを区別；`std` 下では `std::io::Error` に変換、bare-metal では `hio_trait::IoError` に変換し、具体的な原因を元システムコードフィールドにエンコード。`JoinResultExt` によりキャンセルとパニックの区別処理が依然可能。`TaskWakeRef` は 8 バイトのゼロ原子ハンドル、`TaskHdr` は 56 バイトを維持し、両者はコンパイル時 `assert_size!` で固定。

## 性能評価明細

${ ./bench/detail.md }
