[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio ランタイムの純粋な契約レイヤー。バッファ引継ぎ、スカタガザ、データバッチ処理、ハードウェアトポロジー、コア間ウェイクアップ、およびプラットフォーム・プロトコル・ファイルドライバのインターフェースをカバーする。

完成型システムコールが処理中（in-flight）の間でもバッファを保持する必要があるため、`IoBuf` はバッファを所有権トークンとカーネルが要求するアドレス・長さに分解し、コールが返却した後、トークンから復元する。

レイアウトが同一のトークンは元のヒープバッファを直接書き換え、分解と復元で追加アロケーションは発生しない。トークンと要素のレイアウトが異なる場合は独立したトークンテーブルを使用し、アンワインド時に既に分解された要素を復元する。

## 主要な特徴

- 外部依存ゼロ：標準ライブラリのみを使用。エラーと診断は手書きで、上位レイヤーへの透過的なフォワードが可能。
- 単一バッファで追加アロケーションゼロ：`Vec<u8>`、`Box<[u8]>`、`Box<[u8; N]>`、`String`、カスタム固定長フレームの分解は所有権の移転のみを行う。
- コンテナのインプレース書き換え：`Vec<B>` と `Box<[B]>` はトークンと要素のレイアウトが同一の場合、元のヒープバッファを直接書き換え、レイアウトが異なる場合のみ別途トークンテーブルをアロケートする。分解中にパニックでアンワインドしても生成済みのトークンは復元され、要素がリークしない。
- プラットフォーム分岐ゼロ：条件コンパイルは一切登場しない。トポロジー検出・コアピニング・ウェイクアップは各システムバックエンドが実装する。
- 単一路径のエクスポート：公開型はすべてクレートルートの直下からインポートする。例：`hio_trait::UdpBatch`。
- コンパイル時レイアウトアサーション：`assert_size!` と `assert_align!` で主要構造体のバイトサイズとアラインメントを固定する。

## 使用とインターフェース

```rust
use std::slice::from_raw_parts;

use hio_trait::{IoBuf, IoSliceRaw, IoVecBuf};

fn main() {
  // Read side: the kernel gets the address, the token keeps the owner alive.
  let text = String::from("hello");
  let (raw, head, len) = text.into_raw();
  // SAFETY: `head` covers `len` initialized bytes owned by `raw`.
  let seen = unsafe { from_raw_parts(head, len) };
  assert_eq!(seen, b"hello");
  // SAFETY: `raw` came from the matching `into_raw` call on a `String`.
  let text = unsafe { <String as IoBuf>::from_raw(raw) };
  assert_eq!(text, "hello");

  // Scatter/gather: one table entry per buffer, tokens stay on the stack.
  let buf_li = [b"GET ".to_vec(), b"/index HTTP/1.1\r\n\r\n".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: every entry stays valid while `raw` owns the element allocations.
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  assert_eq!(first, b"GET ");
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let _buf_li = unsafe { <[Vec<u8>; 2] as IoVecBuf>::from_raw(raw) };
}
```

完全なデモは [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs) を参照。

## インターフェース

バッファ、スカタガザ、バッチ処理のトレイトはすべて `unsafe`：実装者は借用期間中アドレスが安定していること、およびトークンがアロケーションの所有権を完全に保持していることを保証しなければならない。

### バッファ引継ぎ

`IoBuf` 読み取り専用バッファ。

- `as_init`：初期化済みプレフィックス。
- `buf_ptr` / `buf_len` / `is_empty`：プレフィックスのアドレス・長さ・空判定。
- `into_raw`：所有権トークン・アドレス・長さに分解。
- `from_raw`：トークンからバッファを復元。読み取り・書き取りの両方の分解パスで生成されたトークンの両方を受け付ける。

`IoBufMut` 書き込み可能バッファ。`IoBuf` と `SetLen` を継承する。

- `as_uninit`：全容量の未初期化ビュー。
- `buf_mut_ptr` / `buf_cap`：書き込み可能アドレスと全容量。
- `into_raw_mut`：トークン・書き込み可能アドレス・全容量に分解。

`SetLen` 可視の初期化済み長さを調整する。

- `set_len`：新長さは容量を超えてはならない。その範囲内のバイトは必ず初期化済みでなければならない。リマインド容量のないバッファは全体が可視のまま。

`IoBuf` は `Vec<u8>`、`Box<[u8]>`、`Box<[u8; N]>`、`String`、`&'static [u8]`、`&'static str` に実装。`IoBufMut` と `SetLen` は最初の 3 型のみ。

### スカタガザ

`IoSliceRaw` と `IoSliceMutRaw` は `iovec` に対応する `#[repr(C)]` エントリで、それぞれ空エントリ定数 `EMPTY` を提供。`WSABUF` はレイアウトが異なるためフィールド毎のコンバージョンが必要。

`IoVecBuf` 読み取り専用バッファベクトル。

- `vec_len` / `total_len`：要素数と初期化済み長の合計。
- `into_raw_vec`：`min(vec_len, dst_li.len())` 個のエントリを書き込み、書き込み件数を返す。
- `from_raw`：トークンからコンテナを復元。

`IoVecBufMut` 書き込み可能バッファベクトル。

- `vec_len` / `total_cap`：要素数と容量の合計。
- `into_raw_mut_vec`：`min(vec_len, dst_li.len())` 個の書き込み可能エントリを書き込む。
- `from_raw`：トークンからコンテナを復元。
- `set_vec_len`：総長さを要素順に配分し、以降の要素をゼロに設定。

`[B; N]` はトークンをスタックに配置。`Vec<B>` と `Box<[B]>` はトークンと要素のレイアウトが同一ならインプレース書き換え、異なる場合のみ別途トークンテーブルを作成。

### データバッチ処理

`UdpBatch` 単一コールで送信するデータグラムバッチ。

- `batch_len` / `batch_cap`：現在のデータグラム数と最大スロット数。
- `into_raw_batch`：ペイロードエントリと送信先アドレスを同時書き込み。書き込み件数は `batch_len`、ペイロードテーブル、アドレステーブルの三者の最小値。
- `from_raw_batch`：トークンからバッチを復元。

`UdpBatchMut` 単一コールで受信するデータグラムバッチ。

- `batch_len` / `batch_cap`：スロット数と最大スロット数。
- `into_raw_mut_batch`：書き込み可能ペイロードエントリを書き込む。
- `from_raw_mut_batch`：トークンからバッチを復元。
- `set_batch_len`：メタデータを要素順に適用し、未報告の尾端スロットをゼロに設定。`batch_len` は変更しない。

`UdpPktMeta` 単一データグラムの完了メタデータ。

- `addr`：受信時はソースアドレス、送信時は宛先アドレス。
- `len`：ペイロードの長さ。
- `gso_seg`：受信側オフロードが報告するセグメントのバイトサイズ。セグメント数ではない。
- `ecn`：データグラムの明示的混雑通知（ECN）ビット。

### ハードウェアトポロジーとコアピニング

`Topology` はプロセスが使用できる論理コアを記述し、配置ポリシーに基づいてピニング先を選択する。

- `probe`：ローカルトポロジーを検出。
- `allowed_cpu_li`：プロセスが実行可能なコアのサブセット。コンテナの `cpuset` や `taskset` の制約を反映済み。
- `select_core_li`：`Placement` に従って最大 `cnt` 個のコアを選択。`cnt` が 0 または利用可能セットが空なら空のテーブルを返す。
- `pin_current` / `pin_verify`：現在のスレッドを指定コアにピニングし、読み戻して検証。

`Placement` の既定は `PerfCoreFirst`：まず全性能コアのプライマリスレッド、次にエフィシェンシーコアのプライマリスレッドを取得し、最後に両種の SMT 兄弟スレッドで補完する。`Auto` は物理コアを先に埋め、残りは兄弟コアを使用。ビッグ・リトルの区別はしない。`PinList` は呼び出し側の順序を維持し、利用可能セット外の番号は破棄、重複番号は初回出現のみ保持。

`CpuInfo` は `id`、`kind`（`Perf` / `Eff`）、`numa`、`smt_group` を記録。同一物理コアのスレッドは `smt_group` を共有する。`CoreId` と `NumaId` は対応する識別子型。

### コア間ウェイクアップとドロップチケット

各コアは自身の `!Send` タスク状態を独占し、他コアや外部スレッドでは解放できない。`DropTicket` はポインタとその解放関数を生成元コアへ返送し、そのコアのスレッドが実行する。

- `RemoteWake`：`wake` はターゲットコアのエビートループを割り込む。`wake_from_core` は既定で `wake` にフォワードし、バックエンドが直接送信パスに特化して実装可能。
- `DropReturn::send_ticket`：生成側がチケットをターゲットコアへ返送。失敗時はチケットを取り戻し、リトライするかオーナーコアに到達可能になった時点で解放するかを選べる。
- `WakeSink`：ターゲットコア側のチケットキュー。`drop_return` で生成側ハンドルを取得、`drain_ticket_li` で 1 枚ずつ実行し件数を返す、`has_pending` でメインループが排出の要否を判定する。クロージャはチケットを実行するか保持しなければならず、破棄するとそのガードしているアロケーションがリークする。
- `DropTicket`：`unsafe` な `new` がポインタと解放関数をラップ。`exec_on_owner` はオーナーコアで実行する。`Copy` でも `Drop` でもなく、同一チケットを 2 回実行できない。破棄は明示的なリークであり、誤ったスレッドで無音に解放されるものではない。

### プラットフォームと共通ネットワーク

`Platform` はバックエンドを一度選択し、`Topo`、`Wake`、`Driver` を関連付ける。

- `probe_topo`：ハードウェアトポロジーを検出。
- `new_driver`：`DriverCfg` に従いエビートループのドライバとウェイクハンドルを作成。ドライバは `Rc` で返却され、作成スレッドに留まる。

`IoDriver` は単一コアのスレッドが駆動する。

- `flush_submit`：キュー中の操作をカーネルへ送信し、送信件数を返す。各ラウンドの送信件数は `submit_all` が決める。
- `submit_wait`：送信後完了を待機。`None` は完了・ウェイク・シグナルのいずれかまで待機、`Some` は待機時間を制限。
- `reclaim_idle`：アイドルリクライムフック。おおよそ毎秒 1 回、既定はヌープ。
- `local_wake`：当該ループのウェイクハンドルを取得。

`DriverCfg` はリング容量を記述し、バックエンド共通。

- 既定値は `sq_cap` = 256、`cq_mult` = 2、`fixed_fd_cap` = 0、`submit_all` = `true`。
- `cq_mult` は完了キューの送信キューに対する倍率。1 未満にするとループ混雑時に到着する完了を吸収できる。
- `fixed_fd_cap` が 0 の場合、ディスクリプタの固定登録を無効化。バックエンドは操作毎のディスクリプタ送信にフォールバックする。
- `submit_all` が true の場合各ラウンドで全キュー操作を送信し、false の場合はバッチ分割で送信。

`NetDriver` は `IoDriver` の上にハンドルとバッファプールの規約のみ追加する。

- 関連型：スレッド間移動可能な `UnboundSock`、ドライバが保持する `Sock` と `BufPool`、プールから取得した `ManagedBuf`。
- `sock_open` / `sock_adopt`：前者はドライバ所在スレッドで未登録ハンドルを開いて設定し、返却される `UnboundSock` はスレッド間移動可能。後者はターゲットコアのスレッドで引き継ぎ、各ハンドルは一度のみ引き継ぎ可能。
- `sock_from_std_tcp` / `sock_from_std_udp`：接続済みまたはバインド済みの標準ライブラリハンドルを引き継ぎ、ディスクリプタを再オープンしない。
- `buf_pool_new`：`buf_len` バイトのバッファを `buf_cap` 個持つプーアを作成。
- `sock_close`：ハンドルをクローズし、カーネルがディスクリプタを解放した時点で完了。
- `sock_drop`：同期デストラクション契約、デフォルトではハンドルを直接破棄する。上位レイヤーのデストラクションはこれを介して呼び出しスレッド内でゼロアロケーションで解放し、タスクをキューに投入せず、イベントループが実行中であることも要求しない；バックエンドはオーバーライドして登録表エントリやレディスロットを即座に返却できる。

`Domain` は `V4` / `V6`、`from_addr` はアドレスからファミリを取得。`SockType` は `Stream` / `Dgram`。`SockCfg` はオープン時のオプションを記述：`reuse_addr`、`reuse_port`、`nodelay`、`snd_buf`、`rcv_buf`、`v6_only`。既定はすべてオフまたは `None` でシステムに委ねる。

### 直交プロトコルとファイルドライバ

`TcpDriver` は `NetDriver` の上にバイトストリーム操作を提供。

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`。
- `tcp_accept_unbound`：未登録ハンドルと対先アドレスを返す。ハンドルは後で `sock_adopt` により引き継がれる。
- `tcp_connect` / `tcp_connect_with`：後者はハンドシェイク内で最初のペイロードセグメントを乗せられる。乗せられないバックエンドは接続完了後に送信する。
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`：最後はプールから直接 `ManagedBuf` を取得し、バイト数は返さない。
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`：ゼロコピーが利用不可なら通常送信にフォールバック。カーネルへ渡したバイト数を返す。コピー未実施を保証しない。
- `tcp_shutdown`：`Shutdown` に従いハーフクローズまたはフルクローズ。

`AsDriverSock<D>` はソケットラッパーからドライバとハンドルを公開：`driver` は `&Rc<D>` を、`driver_sock` は `&D::Sock` を返す。

`KtlsKey` はカーネル TLS オフロードの鍵材料を保持：`version`、`cipher`、`key`、`key_len`、`iv`、`iv_len`、`salt`、`seq`。`key_slice` / `iv_slice` は有効バイトのみを返す。`Debug` は鍵を隠蔽し、ドロップ時に volatile 書きでゼロクリア。`KtlsVersion` は `Tls12` / `Tls13`、`KtlsCipher` は `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`。

`AsKtlsFd` は任意のオフロードを提供：既定で `ktls_raw_fd` は `None`、`install_ktls` は非対応を返す。`&T` と `&mut T` は自動フォワード。

`UdpDriver` は非同期と非ブロッキングの両パスを提供。

- `udp_bind` / `udp_connect` / `udp_local_addr`。接続後はコストの低い接続済みデータグラムコールが利用可能。
- `set_gro` / `gso_max_seg` / `set_tos_ecn`：バックエンドが受け取って無視してよい。`gso_max_seg` は 1 セグメントあたりのペイロードバイト数で、1 は利用不可を意味する。
- `udp_recv_from` / `udp_send_to`：単一データグラム。
- `udp_recv_batch` / `udp_send_batch`：データグラムの件数を返し、バイト数ではない。
- `udp_send_gso`：`seg_size` ごとに連続セグメントに分割。ペイロード総バイト数を返し、セグメント数ではない。
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`：1 回のみ試行。`WouldBlock` か `EAGAIN` の場合のみ `None` を返す。

`UdsDriver` はパスでローカルストリームを統一。

- `uds_bind`：リスニングハンドルを作成してバインドし、ドライバが直接保持。
- `uds_listen` / `uds_accept_unbound` / `uds_connect`。
- `uds_recv` / `uds_send` / `uds_shutdown`。
- `UdsHandlePassDriver`：ネイティブハンドルリストをメッセージに付随してアトミックに送信・受信する。

`WatchDriver` と `MountWatchDriver` は、システム監視とボリュームマウント変更を同一イベントループに統合する。

- `WatchDriver`：`dir_watch_open`/`dir_watch_next`/`dir_watch_close`、`proc_wait_exit` および `raw_fd_wait`。
- `MountWatchDriver`：`mount_watch_open`/`mount_watch_next`/`mount_watch_close` および `mount_list`（`Mounted`/`Unmounted`/`Remounted`/`Overflow`）。

`ProcSpawnDriver` と `TtyDriver` は、クロスプラットフォームのプロセス派生と端末モードの契約を提供し、その `ProcSignal` は `Interrupt`、`Terminate`、`Kill`、`Suspend` および `Resume` をカバーする。

`FsDriver` は `IoDriver` の上にファイル・ディレクトリ操作を提供。

- `direct_supported`：既定 `false`。true の場合呼び出し側が `OpenOpt::direct` を試行。
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`。
- `file_close`：ハンドルを消費。クローズ後の再使用はコンパイルエラー。
- `file_drop`：同期デストラクション契約、デフォルトではハンドルを直接破棄する。`File` のデストラクション時にこれを介して呼び出しスレッド内でゼロアロケーションで解放し、`file_close` とデュアルトラックを構成する；バックエンドはオーバーライドしてディスクリプタとロック状態を同期的に返却できる。
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`。

`OpenOpt` はオープンオプションを記述：`read`、`write`、`create`、`create_new`、`truncate`、`append`、`direct`、`no_cache`、`mode`。既定では権限を一切要求せず、`mode` は既定 `0o666`。バックエンドが `direct` を満たせなければオープン失敗となり、無音にバッファリングはしない。`no_cache` は無視されてもよい。

`SyncMode` は `Data`、`Barrier`、`Full`。`Full` が最強力。デバイスが弱ければ取得可能な最も強力なフラッシュを実行して成功を報告。`Advise` は `DontNeed`、`Sequential`、`Random`。

`FileStat` は `size`、`is_file`、`is_dir`、`mtime_ns` を含み、修正時間は符号付きナノ秒で纪元より前もあり得る。`DirEntry` は `name`、`is_file`、`is_dir` を含み、`name_str` は名が UTF-8 でない場合 `None` を返す。

`AsDriverFile<D>` は `driver` と `driver_file` を公開。`SendFileDriver` は `TcpDriver` と `FsDriver` の両方を要求。`send_file_raw` はファイル区間をストリームハンドルへ転送し、転送バイト数を返す。

### ストリームトレイトとスケジューリングフック

ストリームトレイトは所有権を借用のみとし、返される future には `Send` 制約がない。`use<..>` が借用を正確にキャプチャするため、ラッパートype が `.await` をまたいで `&mut` を保持できる。

`AsyncReadRent` 自身のバッファにシーケンシャルに読み込む。

- `read`：成功時 `Ok(n)` は `0..=buf_cap()` の範囲にあり、バッファはこの `n` バイトが初期化済みプレフィックス。`Ok(0)` は入力の終了、または容量未指定を意味する。
- `read_vec`：要素をまたいでシーケンシャルに書き込み、連結バッファへ 1 回 `read` するのと同価。
- `&mut T` は自動フォワード。

`AsyncWriteRent` 自身のバッファからシーケンシャルに書き出す。

- `write`：1 コールで最大 1 回の送信。短縮カウントは正常。`Ok(0)` はバッファが空、または受信側が受け付けなくなりを意味する。
- `write_vec`、`flush`、`shutdown`。
- `&mut T` は自動フォワード。

`AsyncReadAtRent` は `&self` でオフセット位置から読み取り、ファイルカーソルは進めない。`&T` と `&mut T` の両方がフォワード。

`AsyncWriteAtRent` は `&mut self` でオフセット位置に書き込み、交錯を防ぐため排他。`&mut T` がフォワード。

`AsyncReadManaged` は読み取り専用ウィンドウを貸し出し、バイト毎のコピーを回避。

- `fill_buf`：即座に読み取り可能なウィンドウを返す。空ウィンドウは入力の終了を意味し、借用中はストリームを進められない。
- `consume`：直前のウィンドウ先頭から `amt` バイトを退役。そのウィンドウ長を超えてはならない。実装は截断またはパニックが可能。
- `&mut T` は自動フォワード。

`LocalSpawn` は所属コアにボクシングタスクをキューに追加。タスクは `Send` 制約がなく、`Rc` や `RefCell` などのシングルスレッド状態をキャプチャ可能。`&T` と `Rc<T>` がフォワード。

`Clock` は所属コアから単調ナノ秒を読み取り。原点は任意で、同一クロックの読み取り値との比較のみ可能。`&T` と `Rc<T>` がフォワード。

`ReclaimHook` はループの低頻度アイドルリクライムに購読。`on_reclaim` は `now_ns` を受信し、フックが解放する状態量を決定。メソッドは `&self` を取り、`Rc<dyn ReclaimHook>` として直接登録可能。`&T` と `Rc<T>` がフォワード。

### エラーと結果

`BufResult<T, B>` は `(io::Result<T>, B)`。失敗時もバッファを併せて返却し、`let (res, buf)` で直接デストラクト可能。

`TraitError` は `Io`、`Unsupported`、`Canceled`、`Closed`、`InvalidLen { len, cap }`、`InvalidArg` をカバレッジし、`io::Error` に変換可能。`Io` はそのまま透過し、残りのバリアントはそれぞれ `Unsupported`、`Interrupted`、`BrokenPipe`、`InvalidData`、`InvalidInput` にマッピング。

`assert_size!` はコンパイル時にバイトサイズを固定：`assert_size!(T, 64)` はちょうど 64 を要求、`assert_size!(T <= 24)` は 24 超過のみ禁止。

`assert_align!` はコンパイル時にアラインメントを固定：`assert_align!(T, 64)` はアラインメントがちょうど 64 バイトであることを要求。
