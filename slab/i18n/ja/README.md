# hio_slab

hio ランタイムの低メモリ基盤層。シングルコア・イベントループ向けに、侵入型ウェイトチェーン、ページ管理されたインフライトスロット、エッジ型バックエンドで共有されるレディキー、シグナル購読スロットテーブルを提供する。

完了型システムコールは return までバッファとプラットフォーム構造を保持し続けるが、タスクはそれより先にキャンセルされうる。スケジューラは FIFO 順でウェイカーを排空し、カーネルが一度しか報告しないエッジイベントをユーザー側に残さねばならない。これらの構造はすべて単一コアに属し、スレッド間で共有されない。

## パフォーマンス評価

${ ./bench.md }

## 主な特徴

- 侵入型待機チェーン：`LinkNode` は16バイトで、前後のポインターと固定オフセットによって位置を特定する。リストは要素を所有せず、`DrainGuard` はセンチネルを使ってリエントラントセーフなFIFOドレインを実現し、コールバックはセンチネルの後ろに要素を追加し続けられる。
- インフライトスロット：`InFlightSlot` はちょうど64バイトで、`SlotCtx` はオフセット0に位置するため、プラットフォームのオーバーレイ構造体はスロットアドレスをそのままカーネルに渡せる。
- オーファンペイロード：キャンセル時には、サイズ24バイト以下、アライメント8バイト以下のペイロードをインライン格納し、それ以外をボックス化する。いずれも完了が到達した時点でのみ解放され、デストラクションも所有コア上で行われる。
- ページングスラブ：ページあたり 4KB・64 スロットを収容。`hio_trait::BitDir` が最初のビットマップワードをインラインし、`trailing_zeros` を各 1 回で空きページと空きスロットを特定する。
- 適応的リクレーム：`PagedSlab::reclaim_idle` が `hio_trait::EwmaWatermark` でアクティブスロット数を推定し、マスクがすべて占有されたページのみを解放する。
- ABA 防止：ページのリクレーム時にラップアラウンド規則に従い `gen_floor` を進める。新規ページはより新しい世代番号から開始されるため、遅れて到着した完了が再利用スロットにヒットしない。
- 世代別デンススロットテーブル：`GenSlab<T>` は `entry_li` で値をデンスに格納し、空きインデックスを連結リストとして空きスロット自体に繋ぐ。`u64` ペイロード時にスロットあたり 16 バイトのみ。キーによる O(1) 解決。`iter` / `iter_mut` はキー付き走査。世代が上限に達すると 1 にラップし、スロットは常に再利用可能。`reset` / `drain` は各インデックスに独立した次世代を保持し、再構築時に旧キーが無効化される。
- フラットスロットテーブル：`Slab<T>` は `u32` インデックスでアドレス指定し、値は連続格納。空きインデックスを空きスロット自体に連結し、挿入時は最も近いホールを再利用。ハンドルには世代番号を付与せず、既存の参照カウントで保護された所有者に渡す。定常状態では割り当てを行わない。
- 弱フックテーブル：`WeakHookList<T>` は弱フックを再利用可能な強ハンドルバッファに昇格し、定常ラウンドでは割り当てを行わない。`take_live` / `give_back` でコールバックを借用の外で実行し、`has_reclaim` でアイドルループがまだウェイクアップすべきかを判定する。
- バッファ回復ガード：`RawGuard` と各型付きガードは `hio_trait` に定義され、デストラクトまたは明示的な復元時にトークンを再構築する。スロットテーブル自体はバッファ契約の実装に依存しない。
- 遅延ワークキュー：`DeferQueue<O, T>` は `RefCell` で本コアの未実行アイテムを保持。ハンドルがループの借用中にデストラクトされると、解放処理を次のラウンドにスケジュールする。排空時はまずキューを丸ごと取り出し、コールバックは再帰的にエンキュー可能。
- レディキー：`ReadyKey` はスロットインデックスと世代番号を 64 ビットワードにパックする。`encode` / `decode` は epoll の `udata`、kqueue の `udata`、完了キーで共有される ABI。`GEN_MAX` と `READY_PER_SEG` が世代番号の上限とセグメントごとのスロット数を固定する。
- シグナルスロットテーブル：`SignalTable` は 8 バイトの `ReadyKey` でスロットを再利用し、シグナル種別ごとに本コアの arm カウントを維持しつつ、配信待ちシグナル・エラー・ウェイカーをキャッシュする。解放は 1 回の lookup のみ。
- ポータブル基盤：`#![no_std]` + `alloc` でコンパイル。`hio_trait` 以外にロック・アトミック・コア間共有型を一切導入しない。Unix と Windows のみプラットフォーム割り当てと仮想メモリコミットを使用し、OS 非搭載ターゲットではグローバルアロケータにフォールバックする。
- ページング世代別オブジェクトスロットテーブル：`PagedGenSlab<T>` は `[MaybeUninit<T>; 64]`、64 ビット占有ビットマップ `occ`、階層ビットマップ `hole`（`BitDir`）で任意の `T` を格納し、`Option<T>` のディスクリミナントオーバーヘッドを排除する。`reclaim_idle` は `PagedSlab` と EWMA ウォーターマークを共有し、バースト負荷後もページを保持して即座にオン・オフを繰り返さない。
- コンパイル時レイアウト：主要な構造体は、`assert_size!` と `assert_align!` によってバイトサイズとアライメントが固定される。

## フィーチャーゲート

- `std`（デフォルト）：`hio_trait/std` をそのままフォワードするのみ。ホストビルドの挙動は変わらない。
- デフォルトフィーチャーを無効にすると、crate は `#![no_std]` + `alloc` でコンパイルされ、`target_os = "none"` でも再利用可能。プラットフォームの仮想メモリコミットはグローバルアロケータにフォールバックする。

## ファイル構成

- `src/lib.rs`：モジュールのエクスポート。公開型はすべてクレートルートからインポートする。
- `src/list.rs`：`LinkNode`、`IntrusiveList`、`DrainGuard`。
- `src/slot.rs`：64バイトの `InFlightSlot`、世代キー、オーファンペイロードのコンテキスト。
- `src/paged.rs`：4KBページ、2段ビットマップ、ページ単位の回収。
- `src/paged_gen.rs`：64スロット `[MaybeUninit<T>; 64]` ページング世代スロットテーブル `PagedGenSlab<T>` と `SlabKey`。
- `src/gen_slab.rs`：世代付き密スロットテーブル `GenSlab<T>`。
- `src/slab.rs`：`u32` インデックスでアドレス指定するフラットスロットテーブル `Slab<T>`。
- `src/defer.rs`：本コアの遅延ワークキュー `DeferQueue` と所有権判定 `DeferOwner`。
- `src/weak_hook.rs`：弱フックテーブル `WeakHookList` とアイドル容量しきい値 `IDLE_CAP`。
- `src/ready_key.rs`：`ReadyKey`、`GEN_MAX` と `READY_PER_SEG`。
- `src/signal.rs`：シグナル購読スロットテーブル `SignalTable` とポーリング結果 `SignalPoll`。
- `src/waker.rs`：単一スロットのウェーカー `WakerSlot`。完全に安全な `Cell<Option<Waker>>` を用い、スタック上の待機ノードが借用の外でウェーカーの置換・取り出しを行える。
- `src/weak_hook.rs`：`WeakHookList<T>` 弱フック登録表。削除・排空・アイドル容量の回収に対応。
- `examples/slab_basic.rs`：そのまま実行できる完全なデモ。

## 使用方法とインターフェース

```rust
//! `hio_slab` の基礎構成要素を演習：侵入型待機チェーンとページング実行中スロット。

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::Waker,
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  SLOT_PER_PAGE, SlotState,
};

/// ペイロードが 24 バイトを超えるインライン・オアファンの上限。`Rc` により `!Send` とする。
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// 固定オフセットにリンクノードを内蔵する待機者。
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// SAFETY: `Waiter` のライフタイム全体を通じて `node` はこのバイトオフセットを維持し、
// 各リンク済み待機者は固定の `Box` に配置され、移動しない。
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // 侵入型チェーン：固定の待機者は末尾からエンキューされ、ガードは FIFO 順で排空し、
  // 破棄時にセンチネルをチェーンから外す。
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: ボックス化された待機者は排空の全期間中固定され、
    // このチェーンにリンクされるのは一度のみである。
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: センチネルはガードの生存期間中固定され、初期状態で未リンクであり、
  // ガードが破棄される時点でリンクリストは借用されない。
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: 取り出された待機者は依然として `waiter_li` が所有しており、そのライフタイムはループより長く、
    // 固定状態を維持する。
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // 実行中スロット：独立スロットで `arm` をデモ。ページングスロットテーブルは世代保護付きキーを付与し、
  // 完全にアイドルのページを回収する。
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // 破棄される future はインラインバッファを超えるペイロードを引き渡す。スロットはそれを箱詰めし、
  // カーネルの完了通知が届いたときにのみ解放する。
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    let (released, displaced) = slot.abandon(orphan);
    assert!(!released);
    drop(displaced);
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.live_page_cnt() * 4096, 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );
}
```

完全なデモは [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs) を参照。

## インターフェース

### 侵入型リスト

`LinkTarget` は、埋め込まれた `LinkNode` のバイトオフセット `NODE_OFFSET` を指定する。値はいったんリストにリンクしたら固定アドレスを維持しなければならず、デモでは `Box` とピン留めを組み合わせてこれを実現している。

`IntrusiveList<T>` は要素を所有せず、ノードポインターの書き換えのみを行う。

- `new` / `is_empty`：空のリストを作成し、空かどうかを判定する。
- `push_back` / `push_front`：末尾または先頭にリンクする。呼び出し側は、対象が固定されていて他のリストにリンクされていないことを保証する。
- `peek_front`：リストの先頭にあるターゲットを、リストから取り除かずに読み取る。
- `pop_front` / `pop_back`：リストから外して対象を返す。
- `remove`：指定した対象を定数時間で切り離す。リストに入っていない場合は `false` を返す。
- `detach_all`：定数時間でリスト全体を取り出し、元のリストを空にする。

`DrainGuard::new` はリスト末尾にセンチネルを付け、`pop_next` はセンチネルより前の要素を順に返す。ガードのデストラクト時にセンチネルを外す。ドレイン中のコールバックは `push_back` または `remove` のみを実行でき、新しい要素はセンチネルの後ろに置かれるため、今回のドレインが延長されることはない。

### インフライトスロット

`SlotState` には、`Free`、`Submitted`、`Waiting`、`PendingNotif`、`Completed`、`Orphan`、`OrphanNotif` がある。

`InFlightSlot` は64バイトに固定され、状態とオーファンフラグは同じ1バイトにパックされる。

- `new`：指定した世代の空きスロットを作成する。
- `arm`：スロットを空き状態から `Submitted` に遷移させ、操作タイプと補助フラグを記録する。
- `register_waker` / `complete` / `complete_notif`：ウェイカーの登録と完了の適用を行う。2段階操作はまず `PendingNotif` に入り、第2段階が完了してからウェイクアップする。
- `take_result`：完了後に結果コードと完了フラグを取り出す。
- `abandon`：タスクが破棄される際にペイロードを引き渡す。サイズが 24 バイト以内かつアライメントが 8 バイト以下のペイロードはインライン格納し、それ以外は箱詰めして完了通知が届いたときにのみデストラクチャする。`(直ちに解放可能か, 停止済みウェイカー)` を返し、ウェイカーは呼び出し元に返され借用期間外でデストラクチャされる。
- `abandon_keep_ctx`：カーネルが依然としてコンテキストのオーバーレイ構造を保持している場合、状態のみ変更しペイロードは書き込まない。同様に `(直ちに解放可能か, 停止済みウェイカー)` を返す。
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`：状態、フラグ、世代を読み取る。
- `ctx_raw_ptr` / `raw_ctx_ptr`：コンテキストの生アドレスを取得する。`gen_raw` は参照を形成せずに世代番号を読み取る。

`SlotCtx` は 32 バイトの共用体で、オフセット 0 はスロットのアドレスと一致する。ペイロードの書き込み、デストラクチャ、およびプラットフォームのオーバーレイビューはすべて `InFlightSlot` の内部で処理される。

- `is_inline`：ペイロードがインライン格納可能かどうかを判断する。

`SlotKey` は `idx` と `r#gen` で構成され、`encode` / `decode` は64ビットワードとキーを相互変換する。`CompleteAction` には、`None`、`Wake`、`ReleaseSlot` がある。

### ページ化スラブ

`PagedSlab` は4KBページで64個のインフライトスロットを管理する。`SLOT_PER_PAGE` は1ページ当たりのスロット数、`Page` はページレイアウト型であり、コンパイル時にサイズ4096バイト、アライメント4096であることがアサートされる。

- `new` / `with_min_keep_page`：テーブルを作成し、最低限保持するページ数を設定する。
- `alloc` / `free` / `free_take_waker`：既にロード済みのスロットを割り当ててキーを返すか、キーに基づいて解放する。キャンセルパスでは `free_take_waker` で停止済みウェイカーを取り戻し、借用期間外でデストラクチャする。解放後、世代番号はラップアラウンドして進み、スロットは必ず空きビットマップに戻る。
- `get_ptr_checked` / `get_checked` / `get_checked_mut`：キーから生ポインター、共有ビュー、または独占ビューを取得する。失効したキーでは `None` を返す。
- `reclaim_idle`：単調増加するナノ秒クロックを受け取り、EWMAの目標に従って完全に空のページを解放し、そのページ数を返す。
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`：アクティブなスロット数、アクティブなページ数、および新ページの世代番号の起点。

### ページ化世代別オブジェクトスロットテーブル

`PagedGenSlab<T>` は `[MaybeUninit<T>; 64]` をビットマップ `occ`、`Page::drop` デストラクチャガード、および階層ビットマップ `hole`（`BitDir`）と組み合わせて任意のオブジェクト `T` を管理し、ページ単位の回収に伴い完全に空のページを自動的に解放する。

- `new`：空のテーブルを作成する。
- `insert` / `try_insert_with`：スロットを割り当てて世代保護キー `SlabKey` を生成する。後者は構築中に事前設定されたキーで外部リソースをバインドし、失敗時にリークなくロールバックできる。
- `remove` / `get` / `get_mut`：キーで世代を検証した後に値を削除または借用する。古い世代のキーには `None` が返される。
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`：EWMA 水位に基づき、平滑化された需要を超えた完全に空のページを解放する。ラップアラウンド規則に従って `gen_floor` を進めて ABA 問題を防止し、後者はさらに返却されたページのインデックスを呼び出し元に通知する。
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`：アクティブな値を走査し、規模や基盤となるページ数を照会する。

### 世代別密着スロットテーブル

`GenSlab<T>` はインデックス順に値を密着格納し、空きインデックスは空スロット自身に連結する。検索では世代番号の上限チェックと状態比較を各 1 回だけ実行する。

- `new` / `with_gen` / `with_gen_max`：テーブルを作成する。新スロットの世代下限またはラップアラウンド上限を設定できる。下限または上限が `1..=GEN_MAX` の範囲外、あるいは下限が上限を上回る場合は呼び出し元で panic し、定数呼び出しではコンパイル時にエラーとなる。
- `insert` / `remove`：値を挿入してキーを返すか、キーに基づいて値を取り戻す。キーの世代番号が一致しない場合、`remove` は `None` を返す。
- `get` / `get_mut` / `contains`：キーからアクティブな値を解決する。期限切れのキーおよびテーブル外のインデックスには `None` が返される。
- `iter` / `iter_mut`：キー付きでアクティブな値を走査する。
- `len` / `is_empty` / `slot_cnt`：アクティブな値の数、空かどうか、および割り当て済みのスロット数。
- `reset` / `drain`：スロット配列を空にして解放し、同時に各インデックスに独立した次の世代を記録する（インデックスごとに取得し、再構築されていない末尾部分は当該インデックスが再構築されるまで保持される）。リセット前にまだ有効だったキーは、対応するインデックスが初めて再構築されたときに無効になる。

世代IDが `GEN_MAX` に達すると 1 にラップアラウンドし、スロットは常に再利用可能で、世代の枯渇によるリークは起こりません。

### フラットスロットテーブル

`Slab<T>` は `u32` インデックスで値を密に格納し、空きインデックスは空きスロット自身に連結されます。ハンドルには世代IDが含まれず、所有権者自身の参照カウントによって再利用の安全性が保証されます。

- `new`：空のテーブルを作成します。
- `insert` / `remove`：値をバインドしてインデックスを返すか、値を取得して破棄します。無効なインデックスには `None` を返します。
- `get` / `get_mut`：インデックスから有効な値を解決します。
- `clear`：全値を解放し、スロットを空きスロットテーブルに返します。
- `len` / `is_empty` / `slot_cnt`：有効値の数、空かどうかの判定、割り当て済みスロット数を返します。

### 遅延タスクキュー

`DeferOwner` はキュー項目の所有権者を判定します。`Weak<T>` は強参照カウントがゼロになると無効化され、`Rc<T>` は常に生存状態、`()` は所有権者を区別しないことを意味します。`is_alive` / `same_owner` は不要項目の除去やキューの排空に使用されます。

`DeferQueue<O, T>` は `(所有権者, 項目)` を保持し、`Cell<bool>` で非空状態をミラーリングすることで、空判定時にキューを借用しません。

- `new`：割り当てを行わない空のキューを作成します。
- `push`：指定の所有権者に 1 項目を追加します。
- `is_empty` / `len`：キューが空かどうか、および実際の項目数を返します。
- `retain_other`：指定の所有権者の項目を破棄し、同一スレッド上の他のループの項目を保持します。ループのクローズ時に使用します。
- `drain_with`：キュー全体を取り出し、生存中の所有権者に対して項目ごとにコールバックを実行します。コールバック内で再度 `push` してもよい場合、新しい項目は次のラウンドに残ります。
- `take_all`：全項目（所有権者が無効化されたものを含む）を取得します。

### 弱フックテーブル

`WeakHookList<T: ?Sized>` は `Weak` でフックを登録し、`Weak<dyn Trait>` をサポートします。所有権者の寿命は延長しません。強ハンドルバッファはラウンド間で再利用され、リストが空でかつ容量が `IDLE_CAP`（8）を超えた場合のみ解放されます。

- `new`：割り当てを行わない空のテーブルを作成します。
- `register` / `register_rc`：それぞれ `Weak<T>` または `&Rc<T>` から登録します。
- `is_empty` / `len`：登録された項目数（無効化済みを含む）を返します。
- `take_live` / `give_back`：生存フックを一時的なバッファに昇格し、借用終了後に返却する。コールバックはこの2ステップの間に安全にループへ再突入できる。
- `drain_with`：内部で昇格・実行・返却を完了する。コールバック実行中は再突入禁止。
- `has_reclaim`（`T: ReclaimHook` を要求）：いずれかの生存フックが未だ回収可能なメモリを保持しているかを示す。アイドルループが回収処理の継続可否を判定するために使用。
- `has_idle_capacity` / `reclaim_idle`：`IDLE_CAP` に基づいて余剰バッファを報告・解放する。`has_idle_capacity_with` と `reclaim_idle_with` はカスタム閾値を受け取る。
- `clear`：全フックとバッファを破棄する。

### レディキー

`ReadyKey` は `idx` と `r#gen` で構成され、`encode` / `decode` は64ビットワードとキーの間で変換を行う。epoll の `udata`、kqueue の `udata`、およびコンプリートキーで共有される ABI である。

- `new`：スロットインデックスとジェネレーションをパックする。
- `encode` / `decode`：`u64` とキーの間で変換する。ジェネレーションは上位32ビットに配置する。
- `GEN_MAX`：ジェネレーション上限（2³¹ − 1）。到達後1にラップアラウンドして配信を継続し、スロットは引退しない。
- `READY_PER_SEG`：1セグメントあたり64個のレディスロット。バックエンドがスロット配列を独自にアロケートする際に使用。

`SignalTable` はシグナル購読スロットを保持する。`open` / `release` / `poll_next` / `clear_waker` はすべて8バイトの `ReadyKey` を一貫して使用する。`release` は単一の探索で検証と解放を完了し、`poll_next` はまずキャッシュ済みシグナルを配信し、次にエラーを配信した後、ウェーカーを登録して `Pending` を返す。

## パフォーマンス評価詳細

${ ./bench/detail.md }
