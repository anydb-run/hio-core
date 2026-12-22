[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio 執行時的低記憶體基礎層，為單核事件迴圈提供三塊結構：侵入式等待鏈、分頁管理的在途槽，以及快取描述符就緒狀態的表。

完成型系統呼叫在返回前一直持有緩衝區與平台結構，任務卻可能先被取消；排程器還要按先進先出順序排空喚醒器，並把核心只報告一次的邊沿事件留在使用者側。三塊結構都只屬於一個核心，不跨執行緒共用。

## 核心特點

- 侵入式等待鏈：`LinkNode` 佔 16 位元組，由前後指標與固定偏移定位；鏈表不持有元素，`DrainGuard` 用哨兵實現重入安全的先進先出排空，回呼可以在哨兵之後繼續入隊。
- 在途槽：`InFlightSlot` 恰好 64 位元組，`SlotCtx` 位於偏移 0，平台覆蓋結構可以把槽位位址直接交給核心。
- 孤兒負載：取消時尺寸不超過 24 位元組且對齊不超過 8 位元組的負載內聯存放，其餘負載裝箱；兩者都在完成到達時才釋放，析構仍留在屬主核心。
- 分頁板：每頁 4KB、容納 64 個槽，兩級 `u64` 位圖各用一次 `trailing_zeros` 找到空頁與空槽。
- 自適應回收：`PagedSlab::reclaim_idle` 用整數 EWMA 估計活躍槽數，只釋放掩碼全滿的頁。
- 防 ABA：回收頁的最大代號抬升單調的 `gen_floor`，新頁從更高的代號開始，遲到完成不會命中複用槽。
- 就緒快取：`ReadySlot` 不超過 48 位元組，保存 `ReadyMask`、可讀位元組數與讀、寫兩側的喚醒器；段回收同樣要求槽位全空。
- 單次比較存活判定：槽位把代號原樣放進 64 位字的低 32 位，最高位留作閒置標記；超過 `GEN_MAX` 的鍵先行拒絕，一次比較即可判定是否存活，閒置槽、退役槽與空目錄項對任何鍵都不匹配，遲到事件與偽造鍵都進不來。
- 最近槽位快取：最近交付或釋放的槽位連同位址與鍵留在表內，它的登記與註銷不讀目錄、不碰位圖；關閉連線時命中的正是接受連線時預熱的那條快取行。
- 無外部依賴：只使用標準函式庫與 `hio_trait` 的布局斷言，不引入鎖、原子或跨核心共用型別。
- 編譯期布局：關鍵結構由 `assert_size!` 與 `assert_align!` 固定位元組尺寸與對齊。

## 檔案布局

- `src/lib.rs`：模組匯出，公開型別都從 crate 根匯入。
- `src/list.rs`：`LinkNode`、`IntrusiveList` 與 `DrainGuard`。
- `src/slot.rs`：64 位元組 `InFlightSlot`、代號鍵與孤兒負載上下文。
- `src/paged.rs`：4KB 頁、兩級位圖與頁級回收。
- `src/ready.rs`：48 位元組以內的就緒槽、段目錄與就緒快取。
- `examples/slab_basic.rs`：完整可執行示範。

## 使用與介面

```rust
//! Exercises the three building blocks of `hio_slab`: an intrusive waiter
//! chain, a paged in-flight slab and an edge-triggered readiness table.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  READY_PER_SEG, ReadyMask, ReadyTable, SLOT_PER_PAGE, SlotState,
};

/// Payload larger than the 24-byte inline orphan cap and `!Send` through `Rc`.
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

/// One waiter embedding a link node at a fixed offset.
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

// SAFETY: `node` keeps this byte offset for the whole life of a `Waiter`, and
// every linked waiter is held in a pinned `Box`, so it never moves.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Intrusive chain: pinned waiters push at the tail, the guard drains them in
  // FIFO order, and its drop unlinks the sentinel.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: the boxed waiter stays pinned for the whole drain and is linked
    // into this chain only once.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: the sentinel is pinned for the guard lifetime, starts unlinked, and
  // the list is never borrowed while the guard drops.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: the popped waiter is still owned by `waiter_li`, which outlives the
    // loop and keeps it pinned.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight slot: the standalone slot shows `arm`; the paged slab hands out a
  // generation-guarded key and reclaims a fully free page.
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

  // A dropped future hands over a payload larger than the inline buffer. The
  // slot boxes it and releases it only when the kernel completion arrives.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    assert!(!slot.abandon(orphan));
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
  assert_eq!(slab.alloc_byte_cnt(), 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );

  // Readiness table: an edge-triggered backend reports readiness once, so the
  // slot caches the mask and the readable byte hint until the caller clears it.
  let mut ready = ReadyTable::new();
  let key = ready.register();
  let mut cx = Context::from_waker(waker);
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  let (rd_waker, wr_waker) = ready.mark_ready(key, ReadyMask::READ, Some(256));
  assert!(rd_waker.is_some());
  assert!(wr_waker.is_none());
  assert_eq!(ready.take_rd_hint(key), Some(256));
  assert_eq!(ready.peek_rd_hint(key), Some(0));
  assert!(matches!(
    ready.poll_read(key, &mut cx),
    Poll::Ready(Some(mask)) if mask.has(ReadyMask::READ)
  ));
  assert!(ready.clear_ready(key, ReadyMask::READ));
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  assert!(ready.unregister(key));
  assert_eq!(ready.take_rd_hint(key), None);
  println!("readiness key retired cleanly");

  let mut key_li = Vec::new();
  for _ in 0..=READY_PER_SEG {
    key_li.push(ready.register());
  }
  assert_eq!(ready.live_seg_cnt(), 2);
  for key in key_li {
    assert!(ready.unregister(key));
  }
  assert_eq!(ready.reclaim_idle(), 1);
  assert_eq!(ready.live_seg_cnt(), 1);
  println!("ready segments live: {}", ready.live_seg_cnt());
}
```

完整示範見 [examples/slab_basic.rs](../../examples/slab_basic.rs)。

## 介面

### 侵入式鏈表

`LinkTarget` 標明內嵌 `LinkNode` 的位元組偏移 `NODE_OFFSET`；值一旦入鏈就必須保持固定位址，示範用 `Box` 加 pin 做到。

`IntrusiveList<T>` 不擁有元素，只改寫節點指標。

- `new` / `is_empty`：建立空鏈與判空。
- `push_back` / `push_front`：在尾部或頭部入鏈，呼叫方保證目標固定且未鏈入其他鏈。
- `peek_front` / `peek_back`：讀取首尾目標而不摘鏈。
- `pop_front` / `pop_back`：摘鏈並返回目標。
- `remove`：常數時間摘除指定目標，未入鏈時返回 `false`。
- `detach_all`：常數時間取走整條鏈，原鏈清空。
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`：哨兵在鏈尾標記本輪排空邊界，只彈出哨兵之前的元素。

`DrainGuard::new` 在鏈尾掛上哨兵，`pop_next` 依序返回哨兵之前的元素；護衛析構時摘掉哨兵。排空期間回呼只能 `push_back` 或 `remove`，新元素落在哨兵之後，不會延長本輪。

### 在途槽

`SlotState` 為 `Free`、`Submitted`、`Waiting`、`PendingNotif`、`Completed`、`Orphan` 與 `OrphanNotif`。

`InFlightSlot` 固定 64 位元組，狀態與孤兒標記壓在同一位元組。

- `new`：建立指定代號的閒置槽。
- `arm`：槽從閒置進入 `Submitted`，記錄操作型別與輔助標記。
- `register_waker` / `complete` / `complete_notif`：登記喚醒器、套用完成；兩段式操作先進入 `PendingNotif`，第二段完成再喚起。
- `take_result`：完成後取出結果碼與完成旗標。
- `abandon`：任務被丟棄時移交負載；尺寸不超過 24 位元組且對齊不超過 8 位元組的負載內聯存放，其餘裝箱，完成到達才析構，返回 `true` 表示槽可立即釋放。
- `abandon_keep_ctx`：核心仍持有上下文覆蓋結構時只改狀態，不寫負載。
- `reset_free`：清空槽並推進代號；代號耗盡時回報不可複用。
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`：讀取狀態、標記與代號。
- `ctx_raw_ptr` / `raw_ctx_ptr`：取得上下文原始位址；`gen_raw` / `is_free_raw` 不形成參考地讀取代號與閒置狀態。

`SlotCtx` 是 32 位元組聯合體，偏移 0 與槽位位址重合。

- `empty` / `is_inline`：建立空上下文，判斷負載能否內聯。
- `raw_ptr`：交給平台的原始 32 位元組檢視。
- `store_orphan` / `drop_orphan`：寫入孤兒負載並安裝析構，或在屬主核心上釋放。

`SlotKey` 由 `idx` 與 `r#gen` 組成，`encode` / `decode` 在 64 位字與鍵之間轉換。`CompleteAction` 為 `None`、`Wake` 與 `ReleaseSlot`。

### 分頁板

`PagedSlab` 以 4KB 頁管理 64 個在途槽，`SLOT_PER_PAGE` 為每頁槽數，`Page` 是頁布局型別，編譯期斷言為 4096 位元組且對齊 4096。

- `new` / `with_min_keep_page`：建立表，並設定至少保留的頁數。
- `alloc` / `free`：分配已載入的槽並返回鍵，或按鍵釋放；代號耗盡的槽退休，不再回到閒置位圖。
- `get_ptr_checked` / `get_checked` / `get_checked_mut`：按鍵取得原始指標、共用檢視或獨佔檢視；過期鍵返回 `None`。
- `reclaim_idle`：接收單調納秒時鐘，按 EWMA 目標釋放全空頁並返回頁數。
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`：活躍槽數、活躍頁數、占用位元組與新頁代號起點。

### 就緒表

`ReadyTable` 以 64 槽的段保存描述符狀態，`READY_PER_SEG` 為每段槽數。

- `new` / `with_min_keep_seg`：建立表，並設定至少保留的段數。
- `register` / `unregister`：登記描述符並返回 `ReadyKey`，或按鍵註銷並推進代號；最近釋放的槽位優先交付，其餘取最低閒置槽。
- `mark_ready`：合併就緒位與可讀位元組提示，返回讀、寫兩側被喚起的喚醒器。
- `take_rd_hint` / `peek_rd_hint`：取走或讀取可讀位元組提示，過期鍵返回 `None`。
- `poll_read` / `poll_write`：已就緒則返回快取掩碼，否則登記目前喚醒器並返回 `Pending`；過期鍵返回 `Ready(None)`。
- `clear_ready`：移除指定就緒位；清除可讀位時同時丟棄位元組提示。
- `reclaim_idle`：釋放全空段並返回段數，含退役槽的段保留。
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`：原始指標與活躍統計。

`ReadyMask` 是封閉的 4 位集合（以 `u8` 儲存），`EMPTY`、`READ`、`WRITE`、`EOF` 與 `ERR` 為固定位；`from_raw` 丟棄未知位，`raw`、`is_empty`、`has`、`has_any`、`union` 與 `without` 提供位元運算，另實現 `BitOr`、`BitOrAssign` 與 `BitAnd`。

`ReadyKey` 由 `idx` 與 `r#gen` 組成，`encode` / `decode` 在 64 位字與鍵之間轉換。代號不超過 `GEN_MAX`（2³¹ − 1），到頂的槽位退役後不再交付。`ReadySlot` 提供 `new`、`r#gen`、`rd_hint` 與 `ready_mask`。
