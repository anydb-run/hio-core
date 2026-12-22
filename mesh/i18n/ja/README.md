# hio_mesh

hio ランタイムのコア間通信レイヤー。共有メモリ型マルチコアおよびスレッドバインド型ランタイム向け。各コア pair について有向の単一生産者単一消費者チャネルを維持し、各コアについて外部生産者が並行書き込み可能な受信トレイを維持し、スリープエッジによりコア間ウェイクアップを調整する。

チャネルと受信トレイの上に三つのサブシステムを提供する：`SockDispatcher` はリッスン側で受信した未バインドのソケットを負荷に応じて各コアに分散する；`SpawnHub` はコアごとに受信トレイを構築し worker と client に分割する、`SpawnClient::spawn_on` は `!Send` future を指定コアに投下して実行させる；`Sharded<T>` は各コアの専用スレッド上で `!Send` サービスインスタンスを1つ保持し、コア間呼び出しのエントリを提供する。`Sharded` は各パーティション内部の `SpawnInbox` とウェイクアップスロット `WakeSlot` を直接使用し、`SpawnHub` や `WakeMatrix` を介さない。これらのパスは所有権のみを渡し、タスク状態を共有しない。

## コア機能

- 遅延アロケーションの有向 SPSC メートリクス：`MeshSpscMatrix::new(core_cnt, ring_cap)` は `core_cnt²` 個の `CachePad<LazySpscRing<T>>` ヘッダのみをアロケートし、スロット配列は初回書き込み時に初めてアロケートされる。通信が発生しない方向性ペアおよび未使用の対角要素はスロットメモリを占有しない。`CachePad` は x86_64 と aarch64 で 128 バイトアラインメントされ、隣接する方向性ペア間はキャッシュラインを競合しない。メートリクスは `!Sync` であり、`split` によりコアごとに固有の `CoreEndpoint` を切り出す。エンドポイントは `Send` かつ `!Sync` であり、各リングに生産者スレッドと消費者スレッドが各一つであることを保証する。
- セグメント型無ボックス MPSC 受信トレイ：`MpscInbox<T>` は `hio_queue::MpscSeg<T>` を直接用いて値を保存し、初回入隊前に割り当てを行わない。安定トラフィックでは 64 スロットブロックを再利用し 2 ブロックの予備ブロックを保持するため、メッセージごとにボックス化する必要がなくなる。入隊時はまず `pending_cnt.fetch_add(1, Release)` を実行してから値を書き込み、スリープエッジでの再チェックでも公開中の要素を見逃すことはない；`try_pop` で取り出した後 `fetch_sub(1, Release)` を実行し、プレースホルダーが置かれているが未公開の要素に遭遇した場合はスピンバックして空回りを避け、`trim_spare` で予備ブロックを返却できる。プロデューサーハンドル `MpscPush<'_, T>` と `InboxTx<T>` は `Sync` を実装して複数プロデューサーによる共有書き込みをサポートし、`InboxRx<T>` と `MpscInbox` は 1 バイトのロックフリーなウェイクアップスロット `InboxWaker` を介してポーリングゼロの `recv_async` と `drain_async` を提供する。
- スリープエッジウェイクアップ：`CoreWakeGate<R>` は `CORE_RUNNING`、`CORE_SLEEPING`、`CORE_PENDING`、`CORE_NOTIFIED` の 4 状態により両側を調整し、状態機械は `hio_queue::SleepGate` を再利用し、エグゼキュータおよびその他の hio コンポーネントと同一の Dekker エッジを閉じる。生産者はまずメッセージを公開し、`light_barrier` を実行してから状態を読み取る；`CORE_SLEEPING -> CORE_PENDING` のこの狭いエッジでのみ `RemoteWake` を呼び出してカーネルに入り、バックエンドが受け入れた後に `CORE_NOTIFIED` を設定する。`CORE_PENDING` に当たった生産者はこの claim が確定するまで待機し、未達 claim を通知済みと誤認しない；ウェイクアップ失敗時はエッジを `CORE_SLEEPING` に戻し、次の生産者（または呼び出し側リトライ）が再ウェイクアップを发起する。消費者の `prepare_sleep` はまずスリープ状態に入る（この操作は全プロセス書き込みバッファフラッシュを内蔵）、その後キューを再チェックし、実際に作業がない場合のみサスペンドを許可；サスペンド復帰後は `finish_sleep` を呼び出す。`WakeMatrix<R>` は各コアに 1 行のキャッシュライン整列ゲートを保持し、`new` で独立に状態を作成でき、`new_with_state` でエグゼキュータの `CoreState` を共有可能。
- `!Send` future のリモート実行：`SpawnClient::spawn_on` の制約は `F: AsyncFnOnce() -> T + Send + 'static` と `T: Send + 'static` であり、クロージャの環境と出力はスレッド間を越える必要がある。クロージャがターゲットコア内で構築する future は `!Send` であり、`Rc`、`Cell`、`RefCell` を保持できる。ターゲットコアはスレッドが `CoreContext` に入ってからクロージャを実行し、`try_spawn_local` で future をスケジューリングする；panic は捕捉されて `MeshError::TaskPanicked` に変換される。結果は `RemoteJoinHandle<T>` を経由して返され、このハンドルは `hio_queue::Oneshot` をベースにしたロックフリーな単一値チャネルである。ターゲットコアが結果を公開する際にロックを取らず、元のコア、第3コア、または外部エクゼキューターで待機できる；ハンドルを破棄しても待機が解除されるだけでタスクはキャンセルされない。タスクはまずキューに入れてからウェイクアップされるため、`spawn_on` は `(RemoteJoinHandle<T>, Result<()>)` を返す：外層は未入隊のみの示し、内層は既に入隊されたタスクのウェイクアップ結果を報告する。ウェイクアップに失敗した場合は `MeshError::WakeFailed` を返し、タスクは依然として受信トレイに存在しハンドルも有効のまま、呼び出し側は `SpawnClient::notify` でウェイクアップを再試行した後に通常通りハンドルを await して結果を取得でき、再投下は不要で結果も失われない。
- 対称シャーディングコンテナ：`Sharded<T>` は各コアの専用スレッド上で `!Send` サービスインスタンスを1つ構築し、`invoke_on` / `invoke_on_all` / `map_reduce` でコア間呼び出しを行い結果を集約する。`stop` はまずタスクを空にしてから1つずつ回収する。`invoke_on` はウェイクアップを1回のみ送信する：タスクがそのパーティションの `SpawnInbox` に書き込まれると、パーティション自身のルートウェーカーがターゲット Future をマークしてループをウェイクアップする；パーティションループと停止シグナルは同じ内部ロックフリーなウェイクアップスロット `WakeSlot` を共有し、古いウェーカーを置き換える際は旧ボックスを引退リストに連結するだけで、スロットがデストラクトされた後に解放する。起動エントリは三段階：`start_with` は単位引数で起動し、`start_with_arg` はコアごとの引数を受け取り、`start_with_enter` はドライバが構築された後、ワーカースレッドの存続期間中に有効な進入ガードをインストールして `init` と全呼び出しをカバーする；`start_with_enter_tick` はパーティションエクゼキューターが呼び出し側実行環境のタイマースケールを引き継ぐようにする。`core_cnt`、`stop`、`stop_blocking` はそれぞれパーティション数、非同期または同期的なシャットダウンを照会する。
- ソケットディスパッチ：`SockDispatcher::new(core_cnt, ring_cap, wake, policy)` はコア数、リング容量、ウェイクアップ行列、選択ポリシーを固定し、`split` は各コアに `SockCorePort` を1つ、共有の `Arc<CoreLoadTable>` と `Arc<WakeMatrix<R>>` を提供する。`CoreLoadTable` は各コアごとにキャッシュラインアライメントされた `AtomicU32` を1本持つ；`SelectPolicy::PowerOfTwo` は 2 回のリラクドリードのみで行い定数時間でターゲットを選択し、`RoundRobin` はポート固有のカーソルを使用、`LeastLoaded` は線形スキャンを行う；乱数源は `fastrand::Rng` でシードは呼び出し側が指定する。各ディスパッチ時にまず `OwnedConnGuard::acquire` でターゲットの負荷スロットを確保し、リング満杯・キャンセル・クローズの場合はエンベロープのデストラクトに伴って自動ロールバックされる。ターゲットコアは `try_recv_from` または `drain_inbox` で `AdoptedSock<S>` を取得し、ソケットの存続中は負荷カウントが保持され、ガードが解放されると当該コアのカウントを 1 減らし、他接続がなければゼロになる。`dispatch_to` は指定コアに直接投下し、`try_recv_envelope_from` はガード付き `SockEnvelope<S>` を取り出す；`new_from_remote_li` はコアごとのウェイクアップハンドルでディスパッチャを直接構築し、`load_table` / `wake_gate` / `has_pending` はワーカースレッドが照会用として使用する。

## ファイル構成

- `src/lib.rs`：モジュール宣言、crate ルートの再エクスポート、crate レベルドキュメントとグローバル lint 制約。
- `src/error.rs`：`MeshError` の各失敗分岐と `Result<T>` の型 alias。
- `src/spsc.rs`：`MeshSpscMatrix` と各コアエンドポイント `CoreEndpoint`。
- `src/mpsc.rs`：`MpscInbox` と生産者ハンドル `MpscPush`。
- `src/wake.rs`：`CoreWakeGate` の 4 状態エッジと `WakeMatrix`。
- `src/spawn.rs`：`SpawnHub`、`SpawnClient`、`SpawnWorker` および `hio_queue::Oneshot` ベースの `RemoteJoinHandle`。
- `src/sharded/`：`Sharded<T>` 対称シャーディングコンテナ。各パーティションの受信トレイ、ウェイクアップスロット、起動ハンドシェイク、停止シグナル、ワーカースレッドのライフサイクルを含む；ワーカースレッドのスタック下限はランタイムと一致する。
- `src/dispatch.rs`：`SockDispatcher`、`SockCorePort`、`SockDispatchSplit`、`SockEnvelope`、`AdoptedSock`、`CoreLoadTable`、`OwnedConnGuard`、`CoreSelector` と `SelectPolicy`。
- `examples/spawn_dispatch.rs`：リモート実行 `!Send` future とコア別ソケット分散の完全デモ。

## 使用とインターフェース

以下は `examples/spawn_dispatch.rs` に該当する完全実行可能な例である：

```rust
//! ワークコア上で `!Send` future を実行し、mesh の各コア間でソケットをディスパッチ。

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

/// 遠隔から派生されたワークコアを受け取る。
const SPAWN_CORE: usize = 0;

/// ディスパッチャに渡すソケット数。
const CONN_CNT: usize = 16;

/// ディスパッチャがカバーするコア数。
const CORE_CNT: usize = 3;

/// リング容量：ディスパッチされるソケットすべてを収容でき、キュー満杯でロールバックしない。
const RING_CAP: usize = CONN_CNT;

/// ワーカースレッドが 1 ラウンドで処理するジョブとタスクの予算。
const BUDGET: usize = 32;

/// リニアソケットのシミュレーション：`Copy` 非対応、したがってディスパッチ時に実記述子同様に移動される。
struct MockUnboundSock {
  /// ファイル記述子の代替となる一意 ID。
  fd_id: usize,
}

/// ソケット ID から派生される決定的なピアアドレス。
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// 無界チャネルで裏打ちされるウェイクアップハンドル。
///
/// スリープ再チェックとサスペンドの間に発行されたウェイクアップはキューに残るため、
/// ワーカースレッドは既に発生した通知でブロックしない。
#[derive(Clone)]
struct ParkWake {
  /// サスペンド済みのワーカースレッドをウェイクアップ。
  tx: Sender<()>,
}

impl ParkWake {
  /// ワーカースレッドが保持する受信側と対応ハンドルを作成。
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// 決してサスペンドしないコア用のハンドルを作成。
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

/// 待機スレッドのサスペンドを解除するローカルタスクウェーカ。
struct ThreadWake {
  /// `block_on` でブロックしているスレッド。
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

/// 呼び出しスレッド上で `fut` を完了まで駆動。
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

/// 単一コアの派生ジョブとローカルタスクを `stop` が設定されるまで排空。
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` はまずキューのジョブを実行し、スリープゲートの全バリアの下で
    // 受信トレイとローカルキューを再チェックし、その後にのみサスペンドを許可する。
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

/// `SPAWN_CORE` 上で `!Send` future を実行し結果を待機。
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // 内層結果は既にキューに入れられたタスクのウェイクアップ結果を報告する；ウェイクアップの再試行が必要であっても、ハンドルは有効なまま。
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // 2 つの `Rc<Cell>` ローカル変数によりこの future が `!Send` となる；両者とも
      // ワークコア上でのみ作成・使用され、呼び出しスレッドでは決して使われない。
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // サスペンド中のワーカースレッドを解放し、ループが停止フラグを観測する。
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// 2 回乱数選択でシミュレーションソケットをディスパッチし、負荷解放を確認。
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

  // コア 0 がアクセプタ：各ソケットは 2 回乱数
  // ポリシーで選択され、ターゲットコアの向環経由で移動される。
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // 各ポートは自コア宛のソケットを排空。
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

  // 受け入れたソケットを破棄して全ガードを解放し、負荷表をゼロ化。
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

## デザイン背景

コア間通信には 2 つの一般的な手法がある：グローバルキューを 1 つ共有するか、各コア pair に独立チャネルを設ける。共有キューはグローバル同期が必要で、コアが増えるほど競合が増大；独立チャネルは競合を 1 つのコア pair に限定するが、`core_cnt²` 本のリングのスロットメモリは実際の通信量をはるかに超える可能性がある。`hio_mesh` は独立チャネルのロックなし性質を維持しつつ、スロットアロケーションを初回書き込みまで遅延する：固定コストは `core_cnt²` 個のリングヘッダと `core_cnt` 個のウェイクアップゲートののみで、実際コストはアクティブな有向 pair に比例して増加する。アイドルなコア pair はスロットもアロケートせず、キャッシュライン競合も生じない。

スリープエッジの設計は両側のコスト非対称に対応している。生産者はメッセージごとに `light_barrier` と状態読み取りを各 1 回のみ実行し、`CORE_RUNNING` または `CORE_NOTIFIED` のターゲットではシステムコールを発行しない；消費者は各サスペンド時に `heavy_barrier` を 1 回のみ実行し、スリープ状態移行後のキュー再チェックでウェイクアップ喪失ウィンドウを封じる。`CORE_SLEEPING` から `CORE_PENDING` への claim に成功した生産者のみバックエンドウェイクアップを呼び出し、バックエンドが受理した後に `CORE_NOTIFIED` を公開；失敗時は `CORE_SLEEPING` に退け、後続生産者の通知がこのウェイクアップを再開する。`CORE_PENDING` の進行中 claim に当たった生産者は確定を待って判断する、それにより「claim 済みだが一度も送达されていない」が通知済みと誤認されるエッジは生じない。ゲートはコアごとに独立したキャッシュラインに配置され、1 つの生産者の通知で隣接コアのスリープ状態がインバリデイトされることはない。

ソケット配置は二回ランダム選択を採用する：各回で二つのコアのリラックスカウンタを読み取り、軽い方を選ぶ。グローバルロックも全コアのアトミックスナップショットも不要。`CoreLoadTable` のカウンタは各自独立であり、選択結果は配置ヒントに過ぎず同期ポイントではない。真の正しさは `OwnedConnGuard` が保証し、リング満杯、キャンセル、クローズはすべてエンベロープのデストラクト時に正確に一度の占有をロールバックする。セレクタ状態はポートとともに本コアに留まり、`PowerOfTwo` と `RoundRobin` は定数時間、`LeastLoaded` は線形スキャンである。
