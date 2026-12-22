# hio_queue

hio ランタイムのロックフリーキューとクロスプロセス共有メモリコンポーネント。有界リング、容量1引き渡し、アンバウンデッドセグメントキュー、および共有メモリマッピング上のリングとページングスラブを提供する。ウェイクアップ側では三状態フラグ、トポロジー認識バックオフ、プロセス内アドレス待機、およびクロスプロセスfutexとwait-on-addressドライバを提供する。

キュー自体はアトミック操作のみを使用する。パーキングとウェイクアップはプラットフォームのシステムコールを経由し、アドレス待機プリミティブがないシステムではプロセス内の条件変数バケットテーブルにフォールバックする。プロセス内のリング、シングルスロット、セグメントキューはすべて`RawQueue`インターフェースに集約され、セレクタと待機ロジックは具体的なキュータイプを区別する必要がない。

## パフォーマンス評価

${ ./bench.md }

## 主な特徴

- キャッシュライン分離：`CachePad`はターゲットアーキテクチャのキャッシュラインに合わせてアライメントする（x86_64、aarch64、arm64ec、powerpc64は128バイト）。プロデューサーとコンシューマーのカーソルを異なるラインに配置し、偽の共有を回避する。
- 有界リング：`SpscRing`、`MpscRing`、`MpmcRing`のスロット配列は論理容量に従ってレイアウトされ、チケット番号は各ラップで未使用の末尾位置をスキップする。プロデューサーはファストパスでコンシューマーカーソルを読み取らない。`SpscRing`と`LazySpscRing`はバッチプッシュとポップをサポートし、`MpscRing`はバッチポップをサポートする。`LazySpscRing`は初回書き込み前にスロットメモリを割り当てない。
- シングルスロット引き渡し：`OneSpsc`は単一スロットとアトミックステータスワードを使用し、`OneMpsc`、`OneMpmc`はデュアルスロットとチケット番号を使用する。論理容量は1に固定され、ストレージはインラインでヒープメモリを割り当てない。
- セグメントキュー：`SpscSeg`、`MpscSeg`、`MpmcSeg`の容量に上限はなく、メッセージはブロック単位で構成される。読み終えたブロックは予備プールに戻り、安定状態ではアロケーターが繰り返し呼び出されない。

  ブロック内の各スロットは`WRITE`、`READ`、`DESTROY`状態を持ち、最後のリーダーがブロック全体を回収する。

  プロデューサーはCASでチケット番号を確保する。ブロック内の最後の空きスロットを確保したプロデューサーは、値を書き込む前に後続ブロックを設置するため、コンシューマーが後続ブロックを探す際に既に回収されたブロックを飛び越えることはない。

  `MpscSeg`のコンシューマーは公開済みスロットのみを読み取り、`MpmcSeg`のコンシューマーはまずチケット番号を確保してから、対応するプロデューサーが値を書き込むのを待機する。

  アンバウンデッドMPMCには、プロデューサースレッドごとにレーンを分割する`MpmcShardSeg`もある。各レーンは独立したセグメントキューであり、それぞれが完全な回収プロトコルを保持する。プロデューサーとコンシューマーは同じチケット番号行で競合する必要がなくなり、コンシューマーは`used`ビットマップに従って使用済みレーンのみをスキャンする。

  レーンは必要に応じてインスタンス化され、各レーンは少数の予備ブロックのみをキャッシュする。未使用のレーンにはメッセージブロックが割り当てられない。
- ウェイクアップフラグ：`AwakeFlag`は`IDLE`、`NOTIFIED`、`AWAKE`の3状態を維持する。`mark_notified`はターゲットが既にウェイクアップ済みなら直接返り、他者のウェイクアップが進行中だと判明したらまず確保が完了するまで待機し、撤回された場合は再確保してシステムコールを発行する。`reset_to_idle`は就寝と競合するウェイクアップを返却し、ウェイクアップの喪失を防ぐ。
- 統一スリープゲート：`SleepGate`はゲート状態、キャッシュラインパディング、`light_barrier`/`heavy_barrier`を1か所に集約し、セレクタ、ランタイムコア、UIループで共有する。状態は`IDLE`、`ARMED`、`PENDING`、`SIGNALED`の4通り。確保後はまず`PENDING`で停止し、ウェイクアップ成功時のみ`SIGNALED`に設定、失敗時は`ARMED`に戻る。そのため、進行中の確保を検知した側は完了するまで待機し、未配信のウェイクアップを既に通知済みと見なすことはない。`AwakeFlag`はウェイクアップ失敗時に`NOTIFIED`ビットを取り消すため、再試行時に前回のフラグに妨げられない。
- ワンスホット引き渡し：`oneshot`は1回の`fetch_or`で値の公開とウェイクアップを行い、受信側は1回の読み取りで値を取得できる。非同期ウェーカーはインラインで格納され、繰り返しポーリングしても重複クローンが発生しない。非同期ポーリング、非ブロッキング受信、受信側キャンセル、dropベースのクローズをサポートする。
- バックオフとパーキング：`Backoff`と`BackoffCfg`はスピンとイールドの2段階予算で進行する。デフォルト値はアーキテクチャと利用可能なCPU数に基づいて選択され、`set_cfg`でグローバル設定を上書きできる。`park`モジュールは、プロセス内の`wait`、`wait_timeout`、`wake_one`、`wake_all`、および対になる非対称バリアを持つ`Doorbell`を提供する。
- レイヤーキューインターフェース：`RawQueue`はプッシュ、ポップ、長さ・容量クエリを統一する。`RawSelectQueue`は`try_select`でトークンを取得し、`read_token`で要素を移動する。MPMC実装はselect段階でスロットを確保する。
- 共有メモリヘッダーのレイアウトフィンガープリントはローカルFNV-1aで計算され、共有リングとスラブはハッシュライブラリを使用しない。`ihash`はWindowsの命名セマフォ待機テーブルキャッシュにのみ使用される。
- クロスプロセス待機：`OsSharedPark`は[hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs)の`SharedPark`を実装する。macOSでは`os_sync_wait_on_address`を、Linuxでは`FUTEX_WAIT_BITSET`と単調クロックのデッドラインを使用する。`ShmParkTable`と`ShmParkCtx`は待機カウントテーブルを共有マッピングに配置し、マッピングのベースアドレスに基づいてオフセットを算出する。
- 共有メモリリングとスラブ：`ShmSpscRing`、`ShmMpscRing`は内部ポインタをマッピングベースアドレスからのバイトオフセットとして表現し、異なるプロセスの異なる仮想アドレス上でアタッチ可能。`ShmPagedSlab`は固定ページ、ビットマップ、世代seqlockを用いてスナップショット読み取りを提供する。

## 機能ゲート

- `default`：`std`と`shm`を同時に有効にする。
- `std`：`hio_trait/std`、`thiserror?/std`、`libc`、および（Windowsターゲットのみ）`ihash`を有効にする。プロセス内アドレス待機とドアベル（`park`、`Doorbell`、`OsSharedPark`）、`oneshot`ワンスホット引き渡し、`ShmError`から`std::io::Error`への変換、CPU数に応じたバックオフ設定の検出が追加される。Windowsの命名セマフォ待機テーブルは`ihash`を使用する。
- `shm`：`thiserror` を導入。`ShmSpscRing`、`ShmMpscRing`、`ShmPagedSlab`、`ShmHandle`、`ShmSlabHdr` 及び `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX` を新規追加。
- `spin-stats`：`std` を連動して有効化。スレッドローカルバックオフおよびインフライト読み取りカウンタ（`spin_stat::Stats`、`take`、`record_*`）を新規追加し、計測ツールがウェイトをスレッドに帰因できるようにする。セレクトカウンタは `hio_chan::spin_stat` にある。デフォルトでは無効。有効化するとバックオフの各ステップで数命令増加。

`std` を無効化（`--no-default-features`）した場合、crate 全体が `#![no_std]` + `alloc` でコンパイルされる。プロセス内リング、シングルスロットキュー、セグメント化キュー、`Backoff`、`AwakeFlag`、`ShmParkTable`/`ShmParkCtx` は引き続き使用可能。バックオフのイールドフェーズは `core::hint::spin_loop()` に退化し、バリアは純粋なハードウェア `fence` を通る。`park`、`Doorbell`、`OsSharedPark`、`std::io::Error` 変換は削除される。さらに `shm` を無効化すると、共有メモリリング、共有メモリスラブ、`ShmError`、`thiserror` 依存も削除され、この場合依存ツリーに `std`、`libc`、`windows-sys` が含まれない。

## ファイル構成

外部からパス経由で参照される実装のみ `pub mod` を維持する（`backoff`、`barrier`、`park`、`spin_stat`）。その他のモジュールはプライベートで、公開項目はすべて crate ルートからフラットにエクスポートされる。

- `src/lib.rs`：モジュール宣言、フィーチャートレーリング、公開エクスポート。
- `src/raw.rs`：`RawQueue` と `RawSelectQueue` trait。
- `src/pad.rs`：キャッシュラインアラインメントラップ `CachePad`。
- `src/lap.rs`：有界リングのシーケンス番号演算とスロットマッピング。
- `src/heap.rs`：glibc 環境でのヒープ回収バッチ化、毎回の解放で `malloc_trim` がトリガーされることを回避。
- `src/shm_util.rs`：共有領域のアラインメント、レイアウト計算、境界チェックユーティリティ。
- `src/spsc_ring.rs`：有界 SPSC リングと遅延割り当てバリアント。
- `src/mpsc_ring.rs`：有界 MPSC リング。
- `src/mpmc_ring.rs`：有界 MPMC リング。
- `src/turn_ring.rs`：`MpscRing` と `MpmcRing` が共用するシーケンス番号リング。内部型であり、外部へエクスポートしない。
- `src/seg_spare.rs`：セグメント化キューのスペアブロックプール `SparePool` とブロックプロトコル `SpareBlock`。内部型。
- `src/one.rs`：容量 1 の SPSC、MPSC、MPMC クュー。
- `src/seg_spsc.rs`：無界 SPSC セグメント化キュー。
- `src/seg_mpsc.rs`：無界 MPSC セグメント化キュー。単一シーケンス番号チェーン、プロデューサ間グローバル FIFO。
- `src/seg_shard.rs`：MPSC と MPMC シャーディングキューが共用するレーン機構：スレッドレーンキャッシュ、遅延インストールテーブル、初回インストール競合、スペアブロック回収、ビットマップスキャンと破棄（`std` フィーチャー）。
- `src/seg_mpsc_shard.rs`：無界 MPSC のプロデューサースレッド別シャーディングバリアント。各レーンに独立した `MpscSeg` を 1 本持つ。同一スレッド内は FIFO、スレッド間は順序保証なし（`std` フィーチャー）。
- `src/seg_mpmc.rs`：無界 MPMC セグメント化キュー。単一シーケンス番号チェーン、プロデューサ間グローバル FIFO。
- `src/seg_mpmc_shard.rs`：無界 MPMC のプロデューサースレッド別シャーディングバリアント。各レーンに独立した `MpmcSeg` を 1 本持ち、コンシューマーは全レーンをスキャンする。同一スレッド内は FIFO、スレッド間は順序保証なし（`std` フィーチャー）。
- `src/awake.rs`：三状態ウェイクアップフラグ。
- `src/sleep_gate.rs`：スリープゲート `SleepGate`。インフライトクレーム状態 `PENDING` を含む。
- `src/oneshot.rs`：一回性単一値ハンドオフ `OneshotTx`、`OneshotRx`、`oneshot`（`std` フィーチャー）。
- `src/backoff.rs`：スピンとイールドバックオフ。
- `src/park.rs`：プロセス内のアドレスウェイト、ウェイクアップ、ドアベル（`std` フィーチャー）。
- `src/barrier.rs`：ウェイクアップ境界のメモリバリア、4 グループに分かれる。
  - 非対称ペア：`light_barrier`、`heavy_barrier`、`light_barrier_free`。Linux で expedited `membarrier` を登録した場合、ホットパスでハードウェアフェンスゼロ。Windows は `compiler_fence` にコールドパスの `FlushProcessWriteBuffers` を追加。`light_barrier_free` はローカル機のライトハーフセグメントがハードウェアフェンス不要かを報告し、呼び出し側が 2 つのプロトコル間で選択できるようにする。
  - 対称 SC：`sc_fence`、`sc_edge`、`sc_fence_after_rmw`。
  - RMW 後のプローブユーティリティ：`light_probe_after_rmw_u8`、`sc_probe_after_rmw_u8`、`light_probe_u8`、`sc_probe_u8`。
  - パーキングフェンス：`park_fence`。
- `src/park_shared.rs`：プロセス間 `SharedPark` ドライバ（`std` フィーチャー）と `std` を使えない環境向け共有ウェイトテーブル。
- `src/shm_ring.rs`：共有メモリ SPSC と MPSC リング（`shm` フィーチャー）。
- `src/shm_slab.rs`：共有メモリページングスラブ（`shm` フィーチャー）。
- `src/spin_stat.rs`：スレッドローカルバックオフとインフライト読み取りカウンタ（`spin-stats` フィーチャー）。
- `src/error.rs`：`ShmError`（`shm` フィーチャー）。

## 使用方法とインターフェース

プロセス内のリング、単スロットおよびセグメントキューはいずれも `hio_queue::RawQueue` を実装する。プッシュとポップのエンドポイントメソッドはすべて `unsafe`：呼び出し側は各キューに対して許可されたプロデューサーとコンシューマーの数量を保証しなければならない。SPSC はプロデューサー 1・コンシューマー 1、MPSC はプロデューサー多数・コンシューマー 1、MPMC はそれぞれ任意。`len`、`cap`、`is_empty`、`is_full` は読み取り専用カーソルであり、安全に共有できる。`MultiProducer` および `MultiConsumer` はキューが複数プロデューサーまたは複数コンシューマーを許可することを示すマーカーであり、上位チャネルはこのマーカーに基づいてエンドポイントハンドルのクローンを制限する。`LazySpscRing` は `RawQueue` のみを実装する。残りの有界リング、単スロットキューおよびセグメントキューは `RawSelectQueue` を同時に実装し、セレクタによる 2 フェーズのデータ取得に供する。

### 有界リング

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: 本例は唯一のプロデューサーとコンシューマーです。
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

完全実行可能なバージョンは `examples/queue_basic.rs` を参照（単スロット引き継ぎとセグメントキューも同時にデモ）。

`SpscRing::new(cap)`、`LazySpscRing::new(cap)`、`MpscRing::new(cap)`、`MpmcRing::new(cap)` は論理容量が `cap` のキューを生成する。

`SpscRing` と `LazySpscRing` は `unsafe push_batch` および `unsafe pop_batch` を提供し、`MpscRing` は `unsafe pop_batch` を提供する（呼び出し側は唯一のコンシューマーでなければならない）。SPSC の `unsafe pop_batch_mapped` は、マッピングクロージャが panic した場合でもコンシューマーカーソルを進める。取得済みスロットは再読されない。マッピングクロージャは同一リングへのコールバックをしてはならない。`LazySpscRing` は初回書き込み前にスロット配列を割り当てず、`is_allocated` がその状態を報告する。

`MpscRing` と `MpmcRing` は内部ターンリング `TurnRing` を共有し、ターン番号でスロット位置を特定する。`Release` スロットスタンプで要素を公開し、非対称バリア（プロデューサー側はライトバリア、待機側はヘビーバリア）を併用する。セレクタの空キュー検出と対になる。`MpscRing` のコンシューマー側は自キャッシュワードのみを書き、CAS を行わない。

### 単スロット引き継ぎとセグメントキュー

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: 本例は唯一のプロデューサーとコンシューマーです。
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`、`OneMpsc::new()`、`OneMpmc::new()` は容量引数を取らず、論理容量は固定で 1。状態とスロットは構造体にインラインされる。

`SpscSeg::new()`、`MpscSeg::new()`、`MpmcSeg::new()` は無界キューを生成する。`push` は失敗を返さないが `unsafe` であり、呼び出し側は唯一のプロデューサーでなければならない。`try_pop` も同様に唯一のコンシューマーを要求する。`trim_spare` はスペアプールのブロックを解放し、解放数を返す。

### ウェイクアップ、バックオフとパーク

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// 送信側：ターゲットが既にウェイク状態なら true を返す（システムコール不要）。進行中のウェイクが未確定なら自らシステムコールを発行
let already_awake = flag.mark_notified();
// ターゲットループ：IDLE を公開し、競合するウェイクアップがあるかを返す
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

完全実行可能なバージョンは `examples/wake_backoff.rs` を参照。

`AwakeFlag` の `new` は `AWAKE` 状態を返す。`set_awake` は未処理通知をクリアし、`reset_to_idle` はスリープ前に `IDLE` を公開する。`mark_notified` はウェイクアップを記録し、今回システムコールが必要かを報告する：ターゲットが清醒状態なら真を返す。`NOTIFIED` ビットのみがセットされている場合は、別送信側の呼び出しが進行中であることを意味する。まず有界スピンイールドで確定を待ち、ターゲットが `AWAKE` に遷移すれば到達済みとみなす。クレームが取り消された場合は再クレームして偽を返し、呼び出し側がシステムコールを発行する。

`BackoffCfg::new(spin_limit, yield_limit)` で予算を指定。`Backoff::new` は現在のグローバル設定を使用し、`with_cfg` は明示的な設定を使用、`with_profile` は `HardwareProfile` から導出したスピン深度とイールド深度を受け取る。`for_selector_wait` はセレクタのブロッキング待ちに使用する。`spin`、`snooze`、`yield_now` でシーケンスを進め、`is_done` は予算枯渇を報告、`reset` は最初からやり直す。`set_cfg` はプロセスレベルの設定を上書きし、`active_cfg` は有効な設定を返す。

`hio_queue::park` モジュールの `wait`、`wait_timeout`、`wake_one`、`wake_all` は `AtomicU32` を操作する。`Doorbell` は `arm`、`ring`、`disarm`、`is_armed`、`wait_if_armed` および `park_until` を提供する。

### 生キューインターフェース

`RawQueue` は `Item` と `IS_BOUNDED` を定義し、以下メソッドを提供する：

- `unsafe try_push_ptr`：ポインタから要素をムーブし、成功時は所有権がキューに移転する。
- `unsafe try_push`、`unsafe try_push_one`：値でプッシュし、失敗時は元の値を返す。呼び出し側は当該キューが許可するプロデューサーでなければならない。`try_push_one` は一度だけ試行する：フルリングでは即座に失敗し、ブロッキング送信側のフルリング・グレーシアススピンは実行しない。非同期送信および `try_send` がリトライ予算を自行管理するためのもの。
- `unsafe try_pop`、`unsafe try_pop_final`：要素をポップする。呼び出し側は当該キューが許可するコンシューマーでなければならない。後者はウェイト・セレクションパスでの再確認に供する。
- `len`、`cap`、`is_empty`、`is_full`：長さおよび容量を照会。無界キューの `cap` は `None` を返す。

`RawSelectQueue` は `Token` と `CLAIM_ON_SELECT` を追加し、以下を提供する：

- `unsafe try_select`：次の可読要素の選択を試みトークンを返す。`CLAIM_ON_SELECT` が true の場合、同時にスロットを確保する。
- `unsafe read_token`：トークンに基づき要素を取り出す。
- `unsafe drop_token`：未読み取りのスロット占めトークンを破棄する。`CLAIM_ON_SELECT` が true の場合は呼び出す必要がある。

`MpmcRing`、`OneMpmc`、`MpmcSeg`、`MpmcShardSeg` の `CLAIM_ON_SELECT` は true であり、その他の実装は false である。

`CachePad<T>` は値をキャッシュライン境界にアラインする。`CachePad::new` で生成し、公開フィールドが内部値を直接保持する。

### プロセス間待機

`OsSharedPark` は `hio_trait::SharedPark` の `wait_u32`、`wake_one`、`wake_all` を実装する。macOS は `dlsym` で `os_sync_wait_on_address` を解決し、Linux は `FUTEX_WAIT_BITSET` とモノトニッククロックの期限を使用し、Miri はプロセス内テーブルを使用する。その他の OS は `Unsupported` を返す。プロセス内テーブルはアドレスをハッシュでバケットに振り分け、`wake_one` はバケット全体をウェイクする。バケット内の他の待機側は各自の値を再確認してから再度停车し、衝突したアドレスでもウェイクが失われない。

`ShmParkTable<BUCKET>` は共有領域ヘッダにある待機カウントテーブルで、`magic`、`region_hash`、`wait_cnt_li` を含む。`init_in_place(region_hash)` で初期化を完了する。各バケットの語は上位 16 ビットにローテーション epoch、下位 16 ビットに現在の epoch の待機カウントを格納する。Windows のプロセス間待機は `epoch & 15` で 16 個の名付きセマフォをローテーションし、同一バケット内の異なるアドレスがウェイクを奪い合うことはない。

`ShmParkCtx::new(table, base_addr)` は待機テーブルと現在のプロセスのマッピング基底アドレスをバインドし、`rel_offset` はアトミックアドレスをマッピング内オフセットに変換する。Windows ではこのコンテキストがプロセス間待機で開いた名付きセマフォのハンドルを保持し、コンテキストの破棄時にまとめて `CloseHandle` を呼び、プロセスレベルの永続キャッシュはもはや存在しない。

### 共有メモリリングとページング構造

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

完全に実行可能なバージョンは `examples/shm_ring.rs` を参照。

`ShmSpscRing` と `ShmMpscRing` の共有領域基底アドレスは少なくとも 128 バイトアラインである。`ShmRingHdr`、`ShmProducerLine`、`ShmConsumerLine` はそれぞれオフセット 0、128、256 に配置される。両リングの要素型は `Copy` を要求する。`ShmPagedSlab` は `ShmPlain`、すなわち padding なし、ポインタを含まず任意のビットパターンが有効な `Copy` 型を要求し、スカラーと配列は実装済みである。`usize` と `isize` は双方が同一の語幅の場合に使用し、クロスアーキテクチャでの共有には固定幅型への置き換えが必要である。

`#[repr(C)]` のカスタム構造体は、フィールドに padding が存在しない場合、自分で実装できる：

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: フィールドが密に配列され padding がなく、整数のビットパターンはすべて有効である。
unsafe impl ShmPlain for Row {}
```

生成とアタッチ：

- `required_byte_len(cap)` は正確なバイト数を返す。
- `init_in_slice` は書き込み可能なスライス内で初期化する。
- `unsafe init_raw` は生マッピングポインタ上で初期化する。
- `unsafe attach_raw` と `unsafe attach_shm` は初期化済みマッピングにアタッチする。`attach_shm` は `hio_trait::ShmRegion` を受け取る。

`ShmSpscRing` は `try_push`、`push_batch`、`try_pop`、`pop_batch`、`len`、`is_empty`、`is_full`、`cap` を提供する。`ShmMpscRing` は `try_push`、`try_pop`、`len`、`is_empty`、`cap` を提供する。

SPSC リングはプロデューサとコンシューマの状態を分離し、各ワーカプロセス（PID）に 1 つのリングを割り当てるのに適する。MPSC リングはプロデューサ間が互いを信頼すると仮定する：プロデューサが `tail` をクレームした後、`slot.turn` をパブリッシュする前にクラッシュした場合、コンシューマはその未完成スロットで停止する。

`ShmPagedSlab<T: ShmPlain>` は固定の事前マッピング領域内でスロットを割り当て、`required_byte_len(page_cnt, slot_per_page)`、`init_in_slice`、`unsafe init_raw`、`unsafe attach_raw`、`capacity`、`alloc`、`update`、`free`、`try_read_snapshot`、`for_each_live` を提供する。

`update` のクローズジャがパニックした場合、スロットは更新前の `TAG_LIVE` 状態に復元され、ペイロードは改書されず、旧ハンドルは引き続き有効である。割り当て済みのスロットは、遅延した `free` によって誤ってクリアされたビットマップビットを修復する。

ライト側が `alloc` または `update` の途中でクラッシュすると、そのスロットは永久的に書き込み状態のままとなる：`free`、`update`、`try_read_snapshot` はいずれも失敗し、そのスロットは再び割り当てられることはない。リング側のクラッシュ境界は `src/shm_ring.rs` のモジュールドキュメントに記載されており、slab 側はこの条項である。

スロット状態は `TAG_FREE`、`TAG_WRITING`、`TAG_LIVE`、`TAG_RETIRED` で区別され、ジェネレーションが `SHM_GEN_MAX` に達すると永久的にリタイアする。`ShmHandle` はページ番号、スロット番号、ジェネレーションをパッキングし、`new`、`page_idx`、`slot_idx`、`r#gen`、`to_u64`、`from_u64` を提供する。

`ShmError` は `BadMagic`、`VersionMismatch`、`KindMismatch`、`LayoutMismatch`、`Unaligned`、`BufferTooSmall`、`InvalidCap`、`SlabFull` を含む。`ShmSlabHdr` はエクスポートされた slab ヘッダ構造であり、スロット構造は公開されない。

## 性能評価の詳細

${ ./bench/detail.md }
