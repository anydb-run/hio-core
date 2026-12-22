# hio_buf

hio ランタイムのバッファ基盤レイヤ。シングルコアイベントループ向けに、アラインメント付き格納、コンパクトビュー、非アトミックなローカル所有権、ページアラインのページブロックプール、およびボックス不要な読み書きコンバイナを提供する。

完了型読み書きコールでは、カーネルがバッファを保持している間、ユーザーランドで独占ポインタを残すことはできず、返却後にバッファをそのまま返す必要がある。`hio_buf` はこれらの制約を型として固定する：アドレスはライフタイム内で安定し、所有権は全体で引き渡してから再構築され、失敗やキャンセルでもアロケーションはリークしない。

## 性能評価

${ ./bench.md }

## コア機能

- 引き継ぎに別名を残さない：トークンはブロック全体の所有権を保持し、カーネル使用期間にダングリング参照は生じない。
- アドレス安定：インラインペイロードはカーネルに渡す前に共有ブロックへ昇格し、トークンを移してもポインタが無効化されない。
- コンパクトビュー：オフセットを `u32` で保存し、繰り返し分割でもアロケーションしない。
- 非アトミックカウント：シングルクォア内で通常整数により所有権数を管理し、アトミック命令を省く。
- コンパクトな可変オ〖ナ：`LocalBufMut` はタグ付き `Backing` を用いて「生アロケーション」と「共有ヘッダ」を 32 バイト以内に圧縮し、フロンティア回収に別途のベースアドレスフィールドが不要になる。
- 単回アロケーションでフリーズ：`LocalBufMut::with_shared_cap` がヘッダとペイロードを直接アロケートし、以降の `freeze` は既存ヘッダを移譲するのみで、2 回目アロケーションを省ける。
- アクティブブロック統計：`BufPool::total_live_block_cnt` が 5 個のサイズクラスの使用ブロック数を集計する。
- プール化ゼロコピー：フリーズ時は所有権のみ移管し、ブロックは最後のビューが解放される際に返却される。ヘッダーはプール内でキャッシュ再利用され、定常状態でのフリーズ時には割り当てが発生しない。
- コンパクトなプール化ハンドル：`PooledBuf` と `ManagedBuf` は固定24バイトで、長さとグレード、スロットのフラグを1つの `u32` に圧縮して格納する。
- アイドルリカリー：アクティブ高水位に基づき、マッピング解除かリジーデントページのその場破棄かを決定。
- ページサイズ統一：`page_byte` がプロセスのベースページを読み、`io_align` がベースページと `ALIGN_4K` の较大者を採用、`page_round_up` / `page_round_down` がページブロックのマッピングと回収スパンに供される。Apple Silicon の 16 KiB ページは 4 KiB として扱われない。
- 失敗でバッファを失わない：コンビナがエラーとバッファを同時に返す。
- デフォルトは `no_std` + `alloc`：OS 非依存ターゲットでもコンパイル可能、`std` は標準ライブラリのエラー変換のみを付加する。

## ファイルレイアウト

- `src/lib.rs`：モジュールエクスポート。公開型はすべてクレートルートからインポート。
- `src/error.rs`：`BufError` と `io::Error` への変換。
- `src/sys.rs`：プライベートシステムコールとページサイズキャッシュ。ラージページ ヒント、ページブロックのマッピングと解放、常駐ページのディスカード。
- `src/raw.rs`：`IoPair`。
- `src/aligned.rs`：`ALIGN_4K` と `AlignedBuf`。
- `src/slice.rs`：`Slice` と読み書き両面の分割拡張トレイト `IoBufExt`、`IoBufMutExt`。
- `src/local/`：`LocalBuf`、`LocalBufMut` およびトークン `LocalRaw`、`LocalMutRaw`。
- `src/pool/`：`BufPool`、`PoolCfg`、`PooledBuf`、`PooledRaw`、`SizeClass` および `CLASS_CNT`。
- `src/managed.rs`：`ManagedBufPool` と `ManagedBuf`。ネットワークバックエンドのマネージド受信バッファ再利用に供する。`new` は構築時に `buf_len` をサイズクラスに解決してキャッシュし、`acquire` はその階層から直接ブロックを借用する。最大階層を超えると非対応を報告する。
- `src/comb.rs`：4つのコンビナトレイト、および `copy_managed` と `copy_managed_pooled`。
- `examples/buf_basic.rs`：完全に実行可能なデモ。

## 使用とインターフェース

```rust
//! `hio_buf` の核心を走査する：アラインメント付き格納とコンパクトビュー、非アトミックなローカル所有権、
//! ページアラインのページブロックプール、およびローン型ストリームコンバイナ、
//! すべてが分片シミュレーション転送上の簡易シングルファイルエグゼキュータによって駆動される。

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// 現在のスレッドで `fut` を完了まで駆動する。
///
/// 以下の変則転送はいずれもウェイクアップを待たずに終了するため、バスィーループ 1 回で十分。
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// 分片ソース：単回 `read` 最大 `frag` バイトを返す。
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    // SAFETY: 以下のコピーはちょうど `0..take` を初期化し、`set_len` によって同じ範囲が公開される。
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: ペイロード内 `pos` から `take` バイトが読取可であり、
    // 対象バッファは `buf_cap()` バイトの書込可領域を保有する。
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: 上記のコピーは先頭 `take` バイトをちょうど初期化している。
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// 分片行き先：単回 `write` 最大 `frag` バイトを受領する。
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: 分割後、各自有バッファは有効なテーブルエントリ 1 件に対応し、
      // `take` は依然としてその読取可能範囲内に収まる。
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` は本コールで唯一未リセットのトークンである。
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// マネージドソース：`fill_buf` が最大 `frag` バイトのウィンドウを借用する。
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // アラインメント付き格納とコンパクトビュー。`slice_mut` が書込可能ウィンドウを開き、
  // `read_exact` がそれを満たし、`into_inner` が所有権を返却、その後 `slice`
  // が初期化済みプレフィックスを読み取り、2 回目アロケーションが発生しない。
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // 2 つの自有バッファを 1 つの分散集積ベクタに結合し、単回コールで使用。
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, cnt, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(cnt, 12);
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // ローカル所有権。フリーズ済みプレフィックスとフリーズ済みテールが同一アロケーションを共有し、
  // スライスでコピーが発生せず、ブロックは唯一所有権になる時に回収される。
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // ページブロックプール。最小適切な階層のブロックを取り出し、分片読み込みで満たしてコピー不要でフリーズ；
  // フリーズ済みビューの破棄時にブロックを返却し、アイドルなページブロック領域は次回トリミング時にマッピング解除される。
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // ローン型コンバイナ。`read_exact` が分片ソースを満たし、`write_all` が分片行き先を排出、
  // `copy_managed_pooled` がマネージドリーダのウィンドウを同一プール化ブロック経由で流す。
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

完全な実行可能デモは [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) を参照。

## インターフェース

### アラインストレージ

`AlignedBuf` の先頭アドレスは `ALIGN_4K`（4096 バイト）にアライメントされ、構造体は 24 バイトを占有し、直接の読み書きに使用可能。ブロック全体のアロケーションを排他的に保持し、スレッド間で移動可能だが、書き込み可能バイトを共有しない。

- `try_with_cap` / `with_cap`：`cap` バイトをアロケートし、可視長はゼロ。レイアウトで表現できない場合、前者は `BufError::CapOverflow` を返し、後者はパニック。
- `with_zeroed`：`cap` バイトをアロケートしてゼロ初期化し、可視長はキャパシティに等しい。
- `from_slice`：`src` をアロケートしてコピーし、可視長はスライスの長さに等しい。
- `cap` / `len` / `is_empty`：キャパシティ、可視長、空判定。
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`：先頭バイトアドレスと可視プレフィックス。
- `clear` / `truncate` / `set_len`：全バイトを非表示にする、切り詰める、可視長を調整する。`set_len` は `unsafe` であり、呼び出し側は新しい長さが容量を超えないことを保証しなければならない。

空値は `ALIGN_4K` アドレスのダンギングポインタを使用し、長ゼロスライスは依然として合法。`Deref`、`AsRef`、`AsMut` はすべて可視プレフィックスを指す。`IoBuf` トークンはアドレス・キャパシティ・長さ、`IoBufMut` はさらに全キャパシティをカーネルに渡す。

### コンパクトビュー

`Slice<B>` は基底バッファの上に `start..end` を保存し、2 つのオフセットを `u32` にパックする。`Slice<Vec<u8>>` は 64 ビットターゲットでちょうど 32 バイト、32 ビットターゲットで 20 バイトであり、再スライスでアロケーションは発生しない。

- `Slice::new` / `new_mut`：それぞれ初期化済みプレフィックスと書き込み可能キャパシティで範囲を検証。範囲外は `BufError::SliceOutOfBound`、末尾オフセットが `u32` に収まらない場合は `CapOverflow`。
- `into_inner` / `as_inner` / `as_inner_mut`：オーナーの取得または借用。後者はビューから抜け出す。
- `start` / `end` / `range`：基盤バッファ内での絶対オフセット。
- `flatten`：2 階のビューを 1 階に統合し、オフセットは最外層バッファ基準。
- `IoBufExt::try_slice` / `slice`：各読み出し専用バッファからビューを切り出す。`slice` は範囲外でパニック。
- `IoBufMutExt::try_slice_mut` / `slice_mut`：各書き込み可能バッファから書き込み可能ビューを切り出す。

`Slice` は `IoBuf`、`IoBufMut`、`SetLen` を実装：デコンポジション時に基盤アドレスを可視起点へ前方移動し、トークンはブロック全体を保持、復元時にトークンで同一ビューを再構築。

### 2段ベクトル

`IoPair<A, B>` は2つのバッファのペアで、フィールドは公開されており、1回の呼び出しで2段を提出可能。

- `new` / `into_inner`：2つのオーナーのラップと取得。
- `IoVecBuf`：`vec_len` は常に 2、`total_len` は2つの初期化長の和、`into_raw_vec` は最大2エントリを記述。
- `IoVecBufMut`：`total_cap` は2つのキャパシティの和、`into_raw_mut_vec` は最大2つの書き込み可能エントリを記述、`set_vec_len` は先段を埋めた後に次段をアロケート。

最初のバッファをデコンポーズした後にガードがトークンを保持し、2番目のデコンポーズでパニック時はガードが1番目を復元し、リークも二重解放も起きない。

### ローカルオーナー

`LocalBuf` と `LocalBufMut` は1つのコアにのみ属し、参照カウントは `Cell<u32>` に保持、型は `Send` でも `Sync` でもない。

`LocalBuf` の格納方式は 3 つある。`INLINE_CAP`（23 バイト）以下のペイロードは値内に格納される。静的ペイロードは `&'static [u8]` を借用する。より大きなペイロードは共有ブロックに格納される。共有ブロックのヘッダには 2 種類ある。通常ブロックは 16 バイトの `RcShared` とペイロードを同じアロケーション内に置き、分離ヘッダ `DetachedShared` は別途アロケートされて、正確なサイズの生ブロックを指す。`Clone` を実装するのは `LocalBuf` のみである。インラインペイロードはバイト単位でコピーされ、静的ペイロードは共有され、共有ブロックは参照カウントが 1 増える。

`LocalBuf` は `Deref<Target = [u8]>` と `AsRef<[u8]>` を実装し、`LocalBufMut` はさらに `DerefMut` と `AsMut<[u8]>` を実装する。

- `INLINE_CAP`：インラインペイロードの上限。定数 23。
- `new` / `from_static`：空値はアロケーションせず、静的ペイロードはコピーしない。
- `copy_from_slice`：ペイロードをインライン値または通常の共有ブロックにコピーする。
- `from_vec`：`INLINE_CAP` 以下のペイロードはインラインにコピーし、それより大きいペイロードは `Vec` のヒープ割り当てをそのまま引き継ぐ（コピーも再割り当てもしない）。空のベクトルは通常の複製として扱われ、自前で解放される。
- `len` / `is_empty` / `as_slice`：可視バイト。
- `slice`：インラインペイロードは新しいインライン値へコピー。静的・共有ブロックはゼロコピーで共有、共有ブロックは先にインクリメントしてポインタを前方移動。
- `split_to` / `split_off`：指定位置で可視バイトを2分割。共有ブロックは参照のみインクリメントしてポインタを移動、インラインペイロードはその場でコピー。
- `try_into_mut`：ペイロードが通常の共有ブロックまたは分離ヘッドブロックで、かつ `ref_cnt == 1` の場合のみ成功する。インライン、静的、他の所有者がまだ存在する場合、およびプール化ブロックはすべてそのまま返される。分離ヘッドブロックはヘッドとの分離も同時に実施され、元のベースアドレスと容量に基づいてヘッドなしの書き込み可能バッファに復元される。成功時、`len > 0` なら `ptr` からブロック末尾までが書き込み可能になり、`len == 0` ならプレフィックスを直接回収する。

`LocalBuf` の `IoBuf::into_raw` は非空インラインペイロードを先に共有ブロックへ昇格し、トークンを移してもカーネルに渡すアドレスが無効化されない。空インラインは長ゼロのダンギングアドレスを返す。トークン `LocalRaw` は元の値を完全に保持し、`from_raw` で直接取得。

`LocalBufMut` にはインライン経路がなく、`Clone` も実装していない。`with_cap` は `cap > 0` のとき正確に `cap` バイトのヘッドなし生ブロックを割り当て、いかなるヘッドも付加しないため、4 KiB の要求は割り当て側の 4 KiB サイズクラスにちょうどヒットする。`cap == 0` は `new` と同様に割り当てを行わない。排他所有時の破棄では生ブロックを直接解放する。

- `new` / `with_cap` / `with_shared_cap`：空の値を作成する、ちょうど `cap` バイトの生ブロックをアロケートする、あるいは共有ヘッダとペイロードを一度にアロケートし、後続の `freeze` で直接引き渡せるようにする。
- `len` / `cap` / `is_empty` / `remaining_mut`：可視長、キャパシティ、空判定、残り書き込み可能。
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`：可視バイトの読み書きと長調整。`set_len` は `unsafe`。
- `clear`：すべてのバイトを非表示にし、唯一の所有者である場合はブロック先頭で空いたプレフィックスを容量に戻す。分離ヘッドブロックはヘッドとの分離も同時に実施され、ヘッドなし状態に復元される。
- `reserve`：残容量が十分なら割り当てを行わない。唯一の所有者でありブロック全体が足りる場合はプレフィックスをブロック先頭へ戻して回収する。それ以外の場合は新しい生ブロックを割り当て、容量を `len + additional`、`GROW_MIN`（64）、旧容量の2倍の3者の最大値とし、プレフィックスを複製する。
- `put_slice` / `put_u8`：先に空間を確保してから追記。
- `split_to_frozen` / `freeze`：先頭の `at` バイトまたは全体をリードオンリの `LocalBuf` に凍結し、可変値と同一ブロックを共有するが範囲は重複しない。ヘッドなしブロックが初めて共有される際に分離ヘッドを補い、`freeze` では `INLINE_CAP` 以下のペイロードはインライン複製に切り替えて生ブロックを解放する。

`LocalMutRaw` はカーネルに渡すトークン。`LocalBufMut` の `into_raw` は可視プレフィックスを渡し、`into_raw_mut` は全キャパシティを渡す。

### ページサイズとアラインメント

`ALIGN_4K`（4096）は直接 I/O の最小アラインメントであり、カーネルのベースページに等しいとは限らない：Apple Silicon のベースページは 16 KiB、一部の arm64 Linux は 64 KiB である。`PageArena` のマッピング長、`discard_range` の回収スパン、バックエンドの `F_NOCACHE` / 直書オフセットはすべてベースページ基準で計算しなければならない。

- `page_byte`：現在のプロセスのベースページ。Unix では `sysconf(_SC_PAGESIZE)` で解決する。`feature = "std"` では `OnceLock` で 1 回のみキャッシュ、`no_std + alloc` ビルドでは毎回クエリし `OnceLock` を使わない。Windows、Miri、バーメタルは `ALIGN_4K` にフォールバック。
- `io_align`：`ALIGN_4K.max(page_byte())`。直接 I/O とディスクリプタレベルのキャッシュバイパス転送はこの粒度を統一使用する。
- `page_round_up` / `page_round_down`：長さをベースページ単位で切り上げ／切り下げる。切り上げでオーバーフロー時は `usize::MAX` に飽和、アロケーションが必要な場合はレイアウトチェックで引き続き拒否される。
- `PageArena`：`try_new` は容量をベースページ単位で切り上げ、`len` は常にベースページの整数倍。`discard_range` は内側へベースページ単位で縮小のみ行い、ページまたぎ範囲でも生存中のサブページデータを誤傷しない。

### ページブロックプール

`SizeClass` は5段階のブロックサイズ、`CLASS_CNT` は 5。

- `K1` / `K2` / `K4` / `K16` / `K64`：`block_size` はそれぞれ 1、2、4、16、64 KB。
- `block_per_arena`：上3段はページブロックエリアあたり 64 ブロック、`K16` は 32、`K64` は 16。
- `arena_byte_len`：ブロックサイズ×ブロック数。常に 4KB の整数倍。
- `for_size`：そのサイズを収める最小クラス。ゼロまたは 64 KB 超は `None` を返す。

`PoolCfg` はリカリー策略を記述。`new` はデフォルトでページブロックエリアを保持せず、連続2ティックのアイドル後にリカリー。

- `with_min_keep_arena` / `min_keep_arena`：各クラスでアイドル時に最低保持するページブロックエリア数。
- `with_idle_tick_min` / `idle_tick_min`：連続何ティックのアイドル後にリカリーを許可するか。

`BufPool` は単一コア内で5段階のページブロックエリアを保持し、各ページブロックエリアはカーネルから直接マップされ、ブロック状態は `u64` ビットマップに圧縮される。先頭64個のページブロックエリアの利用可能ビットはバケットにインラインで保持され、それ以上は補助ビットマップに格納される。割り当てと返却はインラインのホットパスであり、返却時はページブロックエリアがフル状態から空きがある状態に遷移した場合のみ利用可能ビットを書き込み、それ以外のケースではビットマップを操作しない。バケットの状態は `UnsafeCell` に保持され、各操作は同一呼び出し内で1回だけ排他的借用を取得して即座に終了するため、借用の衝突も発生せず `RefCell` のランタイムチェックのコストもかからない。`handle_cnt` は構造体の先頭フィールドに置かれ、`Rc` のカウントと先頭バケットのホットフィールドとで先頭キャッシュラインを共有し、返却パスではまずこれを読み、その後で空き状態の操作を行うかを判断する。

- `new` / `with_cfg` / `cfg`：プールの作成と策略の読み書き。
- `alloc` / `alloc_for`：指定クラスまたは最小収容サイズのブロックを借用。後者はゼロと超大サイズに `None` を返す。
- `trim_idle_rss`：単調増加のナノ秒値を受け取り、整数指数加重移動平均によって高水位を推定する。アイドル状態のページブロック領域のマップを解除するか、常駐ページをその場で破棄し、同時にキャッシュされたフリーズ済みヘッダーを解放する。回収した量を返す。
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`：単一クラスまたは全体のライブブロック数、マップ済みページブロック領域、マップ済みバイト数。
- クローンはハンドルカウントのみインクリメント。最後のハンドル解放時に、完全アイドルのページブロックエリアは即座にマッピング解除、アクティブなページブロックエリアは最後のブロック返還時に自動解放。
- `PoolInner` は `ReclaimHook` を実装し、`BufPool` の `on_reclaim` は `trim_idle_rss` にフォワードする；`has_reclaim` の判定基準は `trim_idle_rss` の定常余量と一致し、定常で保持されているものの定住ページが既に破棄済みのページブロック領域は回収可能とせず、アイドルループは長時間スリープ可能である。
- `reclaim_weak`：共有プール状態にバインドした `Weak<dyn ReclaimHook>` を返す。フックはページブロックエリアの生存と連動するため、回収フックを登録する際に `Weak` のためにだけ存在する `Rc<BufPool>` を保持する必要がない。

`PooledBuf` は借用中の書き込み可能ブロック。デストラクタ、フリーズ、トークン解放のいずれでもブロックをページブロックエリアに返還。

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`：可視長、ブロックサイズ、クラス、長調整。
- `as_slice` / `as_mut_slice` / `set_len`：可視バイトと `unsafe` 長調整。
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`：ブロック全体の未初期化ビューと先頭バイトのアドレスを取得する。`len` による切り詰め影響を受けない。headroom/tailroom を保持する呼び出し側は、`len` がゼロの場合でも任意のオフセットに直接アクセスでき、自身でベースアドレスをキャッシュする必要がない。`as_uninit_mut` は `unsafe` メソッドであり、呼び出し側は可視接頭辞が初期化済みであることを保証しなければならない。
- `open_mut`：必要に応じて可視長を `offset + need` まで拡張して書き込み可能スライスを返す。全ブロックが初期化済みであるブロックの重複ゼロ埋めはスキップし、未初期化ビュー経由でブロック単位のセマンティクスを破壊した履歴がある場合のみ、末尾の未書込み領域を必要に応じてゼロで埋める。
- `freeze`：可視バイトを `LocalBuf` としてフリーズし、ヘッダーをカスタム解放コールバック付きのブロックヘッダーに置き換える。ヘッダーはプール内のキャッシュから取得され、最後のビューが破棄される際に返却・再キャッシュされる。定常状態でのフリーズと解放では割り当てが発生しない。プールのハンドルがすべて解放されても、ブロックは正しいページブロック領域に返却され、null値は直接返却される。
- `IoBuf`、`IoBufMut`、`SetLen` を実装。トークン `PooledRaw` はブロック全体を保持。

### コンビナ

`ReadRentExt`、`WriteRentExt`、`ReadAtRentExt`、`WriteAtRentExt` は対応する全ストリームに自動実装され、ネイティブ `impl Future` を返し、ボックス化しない。

- `read_exact`：`0..buf_cap()` を埋める。第1回はバッファを `Slice` で巻かずに直接ストリームに渡すので、埋まれば即座に返り、部分読み取りまたは `Interrupted` の場合にのみ継続ループに入る。容量が0ならそのまま成功し、`u32::MAX` を超える場合は渡し前に拒否する。ソースが途中で終了すれば `UnexpectedEof` を返し、ストリームがバッファを縮めれば `InvalidData` を返す。
- `write_all`：初期化済みのプレフィックス全体を書き出す。第1回も同様にバッファを直接渡し、一度で書き切れば即座に返る。受信側が1バイトも受け取らない場合は `WriteZero` を返す。
- `write_vec_all`：`total_len` に従ってベクタ全体を完全に書き込む。部分的な書き込み後は内部カーソルが受け入れたバイト数を隠蔽し、次ラウンドで正しい位置から継続する。`(結果, 受け入れバイト数, 元ベクタ)` を返す。失敗時も書き込み済みプレフィックスを返し、呼び出し元はそれに基づき全区間リプレイが可能かを判断できる。
- `write_pair_all`：`IoPair` を通じて 2 段のバッファを一度に提出；トランスポート層が 1 バイトも受信せず分散集約書き込みに `Unsupported` で拒否した場合は、自動的に 2 回の順序 `write_all` にフォールバックし、両バッファをそのまま返却する。
- `read_exact_at`：`&self` で `off` から連続位置指定読み出し、オフセットは進捗に従い前方移動。オフセット加算が `u64` を超過すると `BufError::OffsetOverflow`。
- `write_all_at`：`&self` で位置指定して初期化済みプレフィックス全体を書き込み、同じハンドル上で重複しない区間への並行書き込みを許可する。

各メソッドのエラー時、バッファはエラーと共に取り戻される。

### マネージドコピー

`copy_managed` と `copy_managed_pooled` はマネージドリーダーが毎回借用するウィンドウを書き出し端へ書き込む。ウィンドウは先にステージへコピーし、`consume` で退役、それから書き出しを提出するため、書き出しはリーダーのリングバッファを借用しない。

- 両者は同一ループを共有する：ステージング容量が現在のウィンドウに不足する場合のみ再取得、それ以外は再利用。ウィンドウをまず生コピーでステージングに移し `set_len`、その後 `consume` で退役させる。
- `copy_managed`：初回は固定 64 KB のヘッダレス `LocalBufMut` ステージングをアロケートする。
- `copy_managed_pooled`：初回はウィンドウサイズに応じた最小収容ブロックをプールから取得。ウィンドウ拡大時に最大 `K64` まで昇格、全クラス超過は `InvalidInput`。ステージブロックはプール由来で、失敗やキャンセル時は直接返還。
- 両者は書き出し端が受入したバイト総数を返し、カウントが `u64` を超過すると `InvalidData`。

両者の違いはステージの取得元のみ：前者はヒープブロック自建、後者はプールブロック再利用。

### フィーチャとコンパイルゲート

デフォルトで `std` を有効化。無効時は `#![no_std]` + `alloc` でコンパイルされ、`aarch64-unknown-none`、`x86_64-unknown-none` などの OS 非依存ターゲットで使用可能。

- `default = ["std"]`：ホストの挙動を維持。
- `std`：`std::io::Error` への変換のみ追加し、`hio_trait/std` と `thiserror/std` は透過的に継承する。
- Unix の `libc` 依存はデフォルトフィーチャを無効化しており、`--no-default-features` の `#![no_std]` ビルドが使用可能。

`std` が無い場合でも、`BufError` は `hio_trait::IoError` へ変換可能であり、ゲートされるのは `std::io::Error` への変換のみ。バーメタルターゲットではページブロックアロケーションがグローバルアロケータの `alloc_zeroed`、解放が `dealloc` を経ち、`discard_chunk` は `false` を返す。

### エラー

`BufError` には `CapOverflow { cap }`、`SliceOutOfBound { start, end, limit }`、`OffsetOverflow { off, delta }` の 3 変体がある。`std` を有効時に `io::Error` への変換は一律 `InvalidInput` にマッピングされる。任意のフィーチャ組合せで `hio_trait::IoError` へ変換可能。

## 性能評価明細

${ ./bench/detail.md }
