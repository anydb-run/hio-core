# hio_chan

hio のチャネルライブラリ：同一のロックフリーキューカーネルが、ブロッキング端点と非同期端点を同時に提供する。

チャネル作成時に静的な種別が決定され、端点はゼロコピーで方向を切り替えられる。サスペンドとウェイクの待機ノードは、フューチャーまたは呼び出し元スタックフレーム上に固定され、通常の送受信ではヒープメモリを割り当てない。

## 性能評価

${ ./bench.md }

## コア特徴

- スタック固定の待機ノード：`SingleWait` はチャネルカーネルにインライン展開され、`WaitNode` は `RecvFut`、`SendFut` のフィールドとして直接格納される。非同期サスペンドとブロッキングサスペンドは同じ状態機械を共用し、待機パスはボックス化しない。
- 静的種別：`spsc`、`mpsc`、`mpmc` はコンパイル時にキュー実装、生産・消費基数、および待機レジストリを決定する。`Single` と `Multi` はハンドルがクローン可能・スレッド間で共有可能かどうかを示す。
- ブロッキングと非同期端点の相互変換：4 つの構成組み合わせが、ブロッキング送受信・非同期送受信・混合送受信をカバーする。`into_async`、`into_blocking` はカーネルの所有権を直接移譲し、データを複製しない。
- 単回アトミック読み書きのワンショットチャネル：`oneshot` は送信側と受信側それぞれの終了フラグでカーネルの帰属を決定し、完了したラウンドでは受信側にアトミック操作がない。`OneshotPool` はカーネルの再利用で重複割り当てを回避する。
- クローズブロードキャスト：`NullQueue` はメッセージを保持せず、全送信者がクローズしたことをブロードキャストするのみ。`CloseHandle` はクローン可能で、最後のハンドルが解放されるか明示的に `close` されると受信者をウェイクする。
- コンパクトなウェイトグループ：`WaitGroup` は待機ビット、ガード数、所有カウントを単一の 64 ビットアトミックワードにパックする。`guard` とガードの破棄は各 1 回ずつアトミック更新を実行する。`InlineWaitGroup` はそのまま埋め込める。
- ルーティングプリミティブ：`Select` はビットマップで最大 64 チャネルの到着イベントを登記し、超過時は必要に応じてオーバーフローワードを連結する。ブロッキングおよび非同期の待機をサポートする。活動スロットが同型の場合は、1ラウンドのスキャンがモノモルフィックな関数内で完了する。`TypedSelect` はシグネチャで受信側タイプを固定し、実行時には `Select` と同一のラウンドロビンルーティングを踏むが、型パラメータのみでコンパイル時に異種の受信側を拒否する。`Multiplex` はチャネルごとの重みで同型チャネルを排空する。
- 同一スレッドチャネル：`*_local_async` は `!Send` 端点を返し、コンパイラが両端が同一スレッドに留まることを保証する。カーネルはこれにより全クロスコアウェイクフェンスを無効化する。
- プラットフォームと容量に応じてウェイクアッププロトコルを選択：スレッドをまたぐエンドポイントを構築する際は `barrier::light_barrier_free()` と容量に基づいてプロトコルを決定します。Linux では高速化用の `membarrier` を登録し、Windows では大容量および無界エンドポイントが「ホットパス・ハードウェアバリアゼロ＋停止サイドで1回だけプロセスレベルのリフレッシュ」という非対称プロトコルを採用します。小容量（`cap <= ASYNC_SC_MAX_BOUND`、256）およびその他のプラットフォームでは対称 SC を維持します（`shared::async_sc_bounded` 参照）。
- オプションのランタイム統合：`rt` を有効にすると、同一コアウェイクは 0 アトミック LIFO でキューに入れられ、タイムアウトは 4KB タイマーラウンドを再利用し、1Hz フックでセグメントキューの空きブロックを回収する。

## フィーチャートゲル

- デフォルトビルド（機能なし）：チャネル、ブロッキングおよび非同期エンドポイント、ルーティング、ウェイトグループ、ワンタイムチャネル、クローズブロードキャスト
- `rt`（デフォルト外）：[hio_exec](https://docs.rs/hio_exec) を導入。非同期エンドポイントに `send_timeout`、`recv_timeout`、および `select_timeout_async`、`recv_timeout_async`、`bind_ui_wake`、`register_reclaim`、`TrimSpare`、UI ウェイクアップゲートを追加
- `spin-stats`（デフォルト外）：スレッドローカルなセレクタカウンタ（`spin_stat::Stats`、`take`、`record_*`）を追加し `hio_queue/spin-stats` を転送。ルーターはスレッドごとにスロットのプローブ回数を記録。デフォルトで無効な場合、計測オーバーヘッドはゼロ

`rt` モジュール自体は `pub(crate)` であり、対外に公開しない；有効化後は crate ルート経由で `TrimSpare` のみをエクスポート、UI ウェークゲートは `ui_wake` モジュールと `ChanUiGate` 経由でエクスポート。

非同期端点は `rt` に依存しない：`send`、`recv` はゼロボックス future を生成し、`send_with_timer`、`recv_with_timer` は任意のタイミング future を受ける。

## ファイル構成

- `src/lib.rs`：モジュール宣言、端点・エラー型の再エクスポート、および `BlockTx`、`BlockRx`、`AsyncTxOp`、`AsyncRxOp` の統一 trait。
- `src/error.rs`：チャネル操作とタイムアウトのエラー型。
- `src/block_tx.rs`：ブロッキング送信端 `Tx`、`MTx` と `WeakTx`。
- `src/block_rx.rs`：ブロッキング受信端 `Rx`、`MRx`、`WeakRx` とイテレータビュー。
- `src/async_tx.rs`：非同期送信端 `AsyncTx`、`MAsyncTx` とゼロボックス送信 future `SendFut`。
- `src/async_rx.rs`：非同期受信端 `AsyncRx`、`MAsyncRx` とゼロボックス受信 future `RecvFut`。
- `src/local.rs`：同一スレッド端点 `LocalTx`、`LocalRx` と `!Send` future `LocalSendFut`、`LocalRecvFut`。
- `src/spsc.rs`：単一生産者・単一消費者コンストラクタ、および `Ring`、`One`、`Seg` の種別エイリアス。
- `src/mpsc.rs`：マルチプロデューサー・シングルコンシューマーのコンストラクタ、および `Ring`、`One`、`Seg`、`SegFifo`、`Null` の種別エイリアス。
- `src/mpmc.rs`：マルチプロデューサー・マルチコンシューマーのコンストラクタ、および `Ring`、`One`、`Seg`、`SegFifo`、`Null` の種別エイリアス。
- `src/flavor.rs`：`Flavor`、`FlavorMp`、`FlavorMc`、`FlavorSelect`、`Single`、`Multi` の静的種別定義。
- `src/shared.rs`：`ChanShared` カーネル。128 バイトキャッシュラインでキューとコールド参照カウントを分離。
- `src/wait/`：待機レジストリ `WaitReg`、ブロックノード `BlockNode`、将来に固定可能な非同期ノード `WaitNode` とインライン `SingleWait`。
- `src/wait_multi.rs`：複数待機者レジストリ `MultiWait`。
- `src/select/`：`Select`、`SelectMode`、`SelectToken` と `SelectRx`、非同期エントリポイントとスロット実装を含む。
- `src/typed.rs`：`Select` の同型タイプラッパー `TypedSelect` と `TypedToken`。型パラメータでコンパイル時に受信側を固定する。
- `src/sel_state.rs`：`Select` と `Multiplex` が共用するロックフリー到達ビットマップと待機状態。
- `src/mux.rs`：重み付きバッチ排空の `Multiplex`、`Mux` と `DEFAULT_WEIGHT`。
- `src/oneshot.rs`：ワンショットチャネル `OneshotTx`、`OneshotRx` とカーネルプールの `OneshotPool`。
- `src/null.rs`：ゼロバッファクローズブロードキャストキュー `NullQueue` と `CloseHandle`。
- `src/wg.rs`：`WaitGroup`、`InlineWaitGroup` と `WaitGuard`。
- `src/stream.rs`：タイミングレースの補助機能と再利用可能な `AsyncStream`、`AsyncSink` のポーリング状態。
- `src/rt.rs`：`rt` フィーチャー下のプライベートモジュール、`TrimSpare` と空きブロック回収フックを提供、crate ルート経由で `TrimSpare` のみをエクスポート。
- `src/ui_wake.rs`：`rt` 機能下におけるエッジトリガの UI ウェイクアップゲート `ChanUiGate`。[hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) の `SleepGate` を再利用する。
- `src/spin_stat.rs`：`spin-stats` 機能におけるスレッドローカルなセレクタ計測モジュール（`Stats`、`take`、`record_*`）。
- `examples/basic.rs`：ブロッキングルーティングとブロッキング→非同期変換の完全デモ。
- `examples/typed_select.rs`：同型チャネル `TypedSelect` のブロッキングルーティングデモ。
- `examples/mem_audit.rs`：アイドルチャネルの常駐メモリを統計し、構築・単発送信・排空後の 3 項目で割り当てイベントをレポートする。

## 使用とインターフェース

以下の完全な例は `examples/basic.rs` に対応：

```rust
//! ブロッキングと非同期の混合 hio_chan、Select ルーティング、および rt タイムアウトのデモ。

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
  // 1. ブロッキング MPSC と OS スレッド間を跨ぐマルチチャネル Select。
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

  // 2. ブロッキング生産者 -> 非同期 hio_exec 受信端、4KB タイマーラウンドタイムアウト付き。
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

デモは 2 行出力する：`blocking select received: ["alpha", "beta"]`（順序は 2 つの生産者スレッドの先後に依存）と `hybrid async value: 42`。第 2 部は `rt` フィーチャーの有効化が必要。

### コンストラクタ

`hio_chan::spsc`、`mpsc`、`mpmc` がそれぞれ以下の関数をエクスポート：

- `bounded_block(cap)`：有界リング、ブロッキング送信端とブロッキング受信端。
- `bounded_async(cap)`：有界リング、非同期送信端と非同期受信端。
- `bounded_block_async(cap)`：有界リング、ブロッキング送信端と非同期受信端。
- `bounded_async_block(cap)`：有界リング、非同期送信端とブロッキング受信端。
- `one_block()`、`one_async()`：容量 1 のハンドオフキュー。
- `unbounded_block()`、`unbounded_async()`：無界セグメントキュー。
- `unbounded_block_fifo()`、`unbounded_async_fifo()`：無界セグメントキューのグローバル FIFO 変種（`SegFifo`）。チケット番号で全生産者およびハンドルのスレッド間移動後も受信順序を保証し、コストは複数生産者が 1 つのチケットキャッシュラインを共有すること。`mpmc` と `mpsc` 双方が提供する。
- `bounded_local_async(cap)`、`one_local_async()`、`unbounded_local_async()`：`spsc` と `mpsc` の同一スレッドチャネル。`LocalTx` と `LocalRx` を返す。
- `mpsc` と `mpmc` に `null_block()`、`null_async()` があり：クローズブロードキャストチャネル。`CloseHandle` と受信端を返す。
- `build(flavor)`、`build_sc(flavor, rx_sc, tx_sc)` と `new::<F, S, R>()`：カスタム `Flavor` からエンドポイントを構築；`build_sc` は両端のウェークプロトコルを強制する。

コンストラクタはエンドポイント対の別名を返す：`BlockPair<F>`、`AsyncPair<F>`、`BlockAsyncPair<F>` と `AsyncBlockPair<F>`；`spsc` と `mpsc` は同一スレッドの `LocalPair<F>` を別途提供する。

`mpsc::unbounded_block()`、`mpsc::unbounded_async()` と `mpsc::unbounded_local_async()` の `Seg` は生産者スレッドごとにレーンを分ける無界キュー：同一生産者スレッド内では送信が厳密に FIFO、異なる生産者の間には順序保証がない。レーン分けはスレッド単位で送信ハンドル単位ではないため、`MTx` や `MAsyncTx` ハンドルを別のスレッドに移動すると、そのハンドルが以前に送信したメッセージが新スレッドからのメッセージより遅れて受信される可能性がある。スレッド間移動後も単一ハンドルの順序を保つ必要がある場合は、そのハンドルを 1 つのスレッドに固定して送信するか、自身で送信を同期化する。

全体的な順序が必要な場合は `mpsc::unbounded_block_fifo()` または `mpsc::unbounded_async_fifo()`（`SegFifo`）を使う：単一チケットチェーンを維持し、受信端は全生産者のメッセージを送信順で受け取れる。ハンドルのスレッド間移動でも順序崩壊しない。コストは複数生産者が 1 メッセージごとに同じチケットキャッシュラインを競うため、生産者数が増えるとスループットが低下する。スループット優先で単一スレッド内順序列挙に依存する場合はデフォルトの `Seg` を使う。

`mpmc::unbounded_block()`、`mpmc::unbounded_async()` の `Seg` も生産者スレッドごとにレーン分け：16 本の独立 `MpmcSeg` レーンがそれぞれ複数の生産者と消費者を処理し、消費者はレーン間をラウンドロビンでスキャンする。同一生産者スレッド内は FIFO、異なる生産者の間は無順序。ハンドルのスレッド間移動の影響は `mpsc` と同じ。単一ハンドルのスレッド間順序やグローバルチケット順序が必要な場合は `mpmc::unbounded_block_fifo()`、`mpmc::unbounded_async_fifo()`（`SegFifo`）を使う。単一の `tail`/`head` チェーンに戻り、コストは全スレッドが同じチケットラインを競うこと。

デフォルト 2 系統の `Seg` の 16 レーンはオンデマンドにインストールされ、各レーンは 1 / 2 個のスペアブロックのみをキャッシュする。空チャネルの常駐メモリは約 1.2 KB（MPSC）・0.9 KB（MPMC）、単一レーンの `SegFifo` は約 2.0 KB・1.4 KB（`u64` ペイロード）。未使用レーンはメッセージブロックを割り当てず、各生産者レーンは初回送信時にのみシェルをインストールして第 1 ブロックを割り当てる（`u64` でシェル 512 バイト、ブロック 2072 / 1024 バイト）。消費者は `used` ビットマップでスキャンし、単一生産者が高番号レーンにあっても 1 本のみ探索する。チャネルが多く送信スレッドが少ない場合は `Ring` や `SegFifo` を優先。

### ブロッキング端点

`Tx`、`MTx` は `try_send`、`send`、`send_timeout`、`send_batch` と `send_batch_vec` を提供；`Rx`、`MRx` は `try_recv`、`recv`、`recv_timeout`、`recv_batch`、`try_iter`、`iter` を提供。

両端とも `len`、`cap`、`is_empty`、`is_full`、`is_closed`、`tx_cnt`、`rx_cnt` の状態照会があり、`into_async` で非同期端点へ変換。`MTx`、`MRx` の `downgrade` で `WeakTx`、`WeakRx` を取得し、弱ハンドルはチャネルのライフタイムを延ばさない。

### 非同期端点

`AsyncTx`、`MAsyncTx`、`AsyncRx`、`MAsyncRx` は `try_send`、`send`、`try_recv`、`recv`、`try_send_batch`、`try_recv_batch`、および `send_with_timer`、`recv_with_timer` を提供。`rt` を有効化すると `send_timeout`、`recv_timeout`、`bind_ui_wake` と `register_reclaim` が追加される。`MAsyncTx`、`MAsyncRx` の `downgrade` で `WeakAsyncTx`、`WeakAsyncRx` を取得し、弱ハンドルはチャネルの生存期間を延長しない。

`AsyncTx` と `AsyncRx` は単一待機スロットの登録表を使用し、`send`、`recv` およびそれらの計時バリアントは `&mut self` を排他的に借用するため、同一エンドポイントでは同時に1つの保留中 future しか存在できない。`MAsyncTx` と `MAsyncRx` は複数待機者の登録表を使用し、`&self` のままで並行して待機できる。

`AsyncStream` と `AsyncSink` は、生成時にそれぞれ `AsyncRx` と `AsyncTx` を排他的に借用する（`new(&mut rx)`、`new(&mut tx)`）。ポーリングをまたぐ future の状態を保持し、select ループで送受信を繰り返しポーリングする。

### 同一スレッドチャネル

両端が同一スレッドで使う場合、ウェイクプロトコルのフェンスはコストのみ。`spsc::bounded_local_async`、`mpsc::bounded_local_async` などのコンストラクタは `LocalTx`、`LocalRx` を返し、その `PhantomData<Rc<()>>` により端点と `send`、`recv` が生成する future がすべて `!Send` となり、コンパイラがスレッド間移動を拒否する。カーネルはこれにより `sc_fence`、`light_barrier`、エッジフェンスをスキップする。

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// 同一スレッド内では非ブロッキングの送受信が直接可能で、交互実行時は決してサスペンドしない。
tx.try_send(1).expect("空きあり");
assert_eq!(rx.try_recv().expect("キュー投入済み"), 1);

// リング満杯時は send future がウェイク登録を行い、同一スレッドの対端のデキューを待つ。
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` は `try_send`、`send`、`try_send_batch` と状態照会を提供し、`LocalRx` は `try_recv`、`recv`、`try_recv_batch` と状態照会を提供する。`mpsc` の `LocalTx` は同一スレッド内で `clone` 可能、`spsc` のは非クローン。

同一スレッド端点はブロッキング送受信、`into_blocking`、弱ハンドル、`Select` 登録、`register_reclaim` を提供しない：これらのインターフェースはカーネルを他のスレッドに渡すかスレッド間境界を導入し、フェンス免除の前提と矛盾する。

### ウェイクプロトコル

スレッド間エンドポイントには、閉じた Dekker エッジの2つのルートがある。生成時にプラットフォームと容量に応じてどちらか1つが選択される（`shared::async_sc` / `shared::async_sc_bounded`）。ブロッキングエンドポイントと非ブロッキングエンドポイントは同じルールに従い、混合構成の場合のみブロッキング側が非対称ルートに固定される：

- 非対称：ホットパスで生産者は `light_barrier` のみ実行。Linux で `MEMBARRIER_CMD_PRIVATE_EXPEDITED`（または Windows）が登録されている場合、それは `compiler_fence`、すなわちメッセージごとのハードウェアフェンスゼロ。パーク側で一度のプロセスレベル `heavy_barrier`（`SYS_membarrier` / `FlushProcessWriteBuffers`）を払う。
- 対称 SC：両端がパブリッシュとプローブの間に各 1 回 `fence(SeqCst)` を実行。メッセージあたり約 7.5 ns だが、パークにプロセスレベルリフレッシュが不要。

非対称方式ではメッセージごとにフェンス2つを節約でき、コストは実際に停駐が発生したときのみ。停駐率が低い場合はより高速（スループット シーン −25%〜−44%）だが、停駐密度が高い場合は逆に 1.5〜1.6 倍劣る（容量 1 のピンポン形態）。したがって、有界エンドポイントのデフォルト値は：`cap <= ASYNC_SC_MAX_BOUND`（256）の場合は SC を採用し、`cap > 256` と無界エンドポイントの場合はプラットフォームデフォルトの非対称プロトコルを採用；`Multiplex` は各ストリームが自身の容量に基づいて側を選択する。`chan/rt_*_park` シナリオには `_asym` 対照行、`chan/rt_*_b100` シナリオには `_sc` 対照行を付し、`./tool/benchGuard.js` はそれらの中央値比でこのルールの両端をガードする。

### ルーティング

`Select::new(mode)` でセレクタを作成する。`add` は `Result<usize, SelectError>` を返し、成功時にはスロット番号を伴う。`remove` は登録を取り消し、`active_cnt` は登録済みチャネル数を返す。同一受信側はセレクタ内で最大1スロットのみを占有でき、単一待機者（SPSC/MPSC）の受信側は同時に1つのセレクタにのみバインドできる。いずれかの制約に違反すると `SelectError::AlreadySelected` が返され、既存のバインドは変更されない。複数待機者（MPMC）の受信側は複数のセレクタで共有できる。セレクタは最大 `sel_state::SLOT_CAP` 個のスロットを登録でき、これを超えると `add` は `SelectError::Full` を返す。拒否された `add` は ready ビットマップを変更せず、登録コストは登録済みチャネル数に依存しない。

ブロッキング待機は `try_select`、`select`、`select_timeout`、非同期待機は `select_async`、`select_with_timer`、`select_timeout_async` は `rt` 下でタイマーラウンドを再利用。`SelectMode` の `Rr`、`Rand`、`Bias` が複数チャネル同時リーディ時のスキャン順序を決定。

`SelectToken::slot_idx` でスロット番号を読み出し、`recv` が対応する受信端からメッセージを取得。token が未消費で破棄されると予約スロットを解放する。

`state` は、セレクタと各チャネルで共有される `sel_state::SelState` を返す。セレクタ自体はスレッド間をまたがないため、他のスレッドからこれを使って待機状態（`is_waiting_sc`）を観測できる。

受信側タイプがすべて同じ場合は `TypedSelect` を利用できます。シグネチャで受信側タイプを固定し、実行時は `SelectMode::Rr` を用いた `Select` として動作します。スロット、ビットマップ、同型スキャン、ウェイクアッププロトコルは完全に一致します。型パラメータの役割はコンパイル時に異種受信側を拒否することのみです。インターフェースは `Select` と同じ：`add`、`remove`、`active_cnt`、`try_select`、`select`、`select_timeout`、`select_async`、`select_with_timer`。`rt` 有効時には `select_timeout_async` も提供されます。`TypedToken::slot_idx` でスロットを取得し、`recv(&R)` でメッセージを取り出します。

以下は `examples/typed_select.rs` に対応するデモ：

```rust
//! 同種のチャネル上で型が固定された `TypedSelect` を使用する方法を示す。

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

`Multiplex::new()` で同種マルチストリームマルチプレクサを作成、`bounded_tx`、`bounded_tx_with_weight` が送信端を接続して `MTx` を返す。ブロッキング排空は `try_recv`、`recv`、`recv_timeout`、非同期排空は `recv_async`、`recv_with_timer`、`recv_timeout_async` は `rt` 下でタイマーラウンドを再利用。各チャネルはラウンドごとに重み分のメッセージを排空し、`DEFAULT_WEIGHT` は 128。

### ワンショットチャネル

`oneshot::channel()` は `(OneshotTx, OneshotRx)` を返します。送信側の `send(self, val)` は1回のみ呼び出せます。受信側は `try_recv`、`recv`、`recv_timeout` でブロッキング読み取りを行い、`Future` として直接使用するか `recv_with_timer` を呼び出して非同期待機することもできます。`rt` を有効にすると `recv_timeout_async` と `bind_ui_wake` が提供されます。

`OneshotPool::new(cap)` が最大 `cap` 個のカーネルをキャッシュ、`channel()` が取得し完了後に返却、次回のリクエストはキャッシュカーネルを優先的に再利用。

### クローズブロードキャスト

`mpsc::null_block()`、`mpsc::null_async()`、`mpmc::null_block()`、`mpmc::null_async()` が `CloseHandle` と受信端を返す。

`CloseHandle` はクローン可能であり、`tx_cnt` で残りハンドル数を取得し、`close` で現在のハンドルを明示的に消費する。送信側ハンドルの `is_closed` は、すべての受信側が終了したかどうかを報告する。最後のハンドルが解放されると、受信側の `recv` はクローズエラーを返す。

### ウェイトグループ

`WaitGroup::new`、`with_data`、`with_threshold` でウェイトグループを作成。`guard` は `WaitGuard` を派生し、ガードが破棄される際にカウントを1減らします。`set_threshold` でウェイクアップ閾値を動的に調整。`cnt`、`is_ready`、`data`、`wait`、`wait_timeout`、`wait_async` でクエリおよび待機。`rt` を有効にすると `bind_ui_wake` も提供されます。

`InlineWaitGroup` は定数ジェネリクでしきい値を指定、`add`、`done`、`done_many`、`cnt`、`is_ready`、`wait`、`wait_timeout` を提供。自身を構造体に埋め込める。

### メモリ計測

`examples/mem_audit.rs` がカウントアロケータを設置し、各チャネル種について 3 つの正確なヒープ割り当てイベントを出力：構築後、単一メッセージ送信後、排空後も保持するスペアブロック。

```sh
cargo run -p hio_chan --example mem_audit
```

インライン部分は `size_of` で別途出力。有界リングとメッセージブロックはヒープ部分主体、ハンドルとレーン分岐配列はインライン部分主体。

### 統一操作とエラー

`BlockTx`、`BlockRx`、`AsyncTxOp`、`AsyncRxOp` がジェネリックコードで同種端点を統一処理する。

エラーは操作別に区分：`TrySendErr` は `Full`、`Closed`、`SendErr` は全受信端クローズ、`SendTimeoutErr` は `Timeout`、`Closed`、`TryRecvErr` は `Empty`、`Closed`、`RecvErr` は全送信端クローズ、`RecvTimeoutErr` は `Timeout`、`Closed`。送信失敗エラーはすべて `into_inner` でメッセージを取り戻せる。

## パフォーマンス評価明細

${ ./bench/detail.md }
