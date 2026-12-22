[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio ರನ್ಟೈಮ್ನ ಕಡಿಮೆ-ಮೆಮೊರಿ ಮೂಲಭೂತ ಪದರ, ಏಕ-ಕೋರ್ ಈವೆಂಟ್ ಲೂಪ್ಗೆ ಮೂರು ರಚನೆಗಳನ್ನು ಒದಗಿಸುತ್ತದೆ: ಇಂಟ್ರೂಸಿವ್ ನಿರೀಕ್ಷಣಾ ಸರಪಳಿ, ಪೇಜ್ ನಿರ್ವಹಣೆಯ ಇನ್-ಫ್ಲೈಟ್ ಸ್ಲಾಟ್ಗಳು, ಮತ್ತು descriptor ತಯಾರ ಸ್ಥಿತಿಯನ್ನು ಕ್ಯಾಶ್ ಮಾಡುವ ಕೋಷ್ಟಕ.

ಕಂಪ್ಲೀಷನ್-ರೀತಿಯ ಸಿಸ್ಟಂ ಕರೆಗಳು ಹಿಂತಿರುಗುವ ಮೊದಲು ಬಫರ್ಗಳು ಮತ್ತು ಪ್ಲಾಟ್ಫಾರ್ಮ್ ರಚನೆಗಳನ್ನು ಹಿಡಿದಿರುತ್ತವೆ, ಆದರೆ ಕಾರ್ಯವು ಮೊದಲೇ ರದ್ದಾಗಬಹುದು; ಶೆಡ್ಯೂಲರ್ ಇನ್ನೂ FIFO ಕ್ರಮದಲ್ಲಿ ವೇಕರ್ಗಳನ್ನು ಖಾಲಿ ಮಾಡಬೇಕು ಮತ್ತು ಕರ್ನಲ್ ಒಮ್ಮೆ ಮಾತ್ರ ವರದಿ ಮಾಡುವ ಎಡ್ಜ್ ಈವೆಂಟ್ಗಳನ್ನು ಬಳಕೆದಾರರ ಕಡೆಗೆ ಉಳಿಸಬೇಕು. ಮೂರು ರಚನೆಗಳು ಕೇವಲ ಒಂದು ಕೋರ್ಗೆ ಸೇರಿರುತ್ತವೆ, ಥ್ರೆಡ್ಗಳ ನಡುವೆ ಹಂಚಿಕೊಳ್ಳುವುದಿಲ್ಲ.

## ಪ್ರಮುಖ ಲಕ್ಷಣಗಳು

- ಇಂಟ್ರೂಸಿವ್ ನಿರೀಕ್ಷಣಾ ಸರಪಳಿ: `LinkNode` 16 ಬೈಟ್ಗಳನ್ನು ಆಕ್ರಮಿಸುತ್ತದೆ, ಮುಂದಿನ/ಹಿಂದಿನ ಪಾಯಿಂಟರ್ಗಳು ಮತ್ತು ಸ್ಥಿರ ಆಫ್ಸೆಟ್ನಿಂದ ನಿರ್ದೇಶಿಸಲ್ಪಡುತ್ತದೆ; ಸರಪಳಿಯು ಅಂಶಗಳನ್ನು ಹೊಂದಿರುವುದಿಲ್ಲ, `DrainGuard` ಸೆಂಟಿನೆಲ್ ಬಳಸಿ ಮರುಪ್ರವೇಶ-ಸುರಕ್ಷಿತ FIFO ಖಾಲೀಕರಣವನ್ನು ಜಾರಿಗೊಳಿಸುತ್ತದೆ, ಕಾಲ್ಬ್ಯಾಕ್ಗಳು ಸೆಂಟಿನೆಲ್ನ ನಂತರವೂ ಸರತಿಗೆ ಸೇರಬಹುದು.
- ಇನ್-ಫ್ಲೈಟ್ ಸ್ಲಾಟ್: `InFlightSlot` ನಿಖರವಾಗಿ 64 ಬೈಟ್ಗಳು, `SlotCtx` ಆಫ್ಸೆಟ್ 0 ನಲ್ಲಿದೆ, ಪ್ಲಾಟ್ಫಾರ್ಮ್ ಓವರ್ಲೇ ರಚನೆಯು ಸ್ಲಾಟ್ ವಿಳಾಸವನ್ನು ನೇರವಾಗಿ ಕರ್ನಲ್ಗೆ ನೀಡಬಹುದು.
- ಅನಾಥ ಪೇಲೋಡ್: ರದ್ದುಮಾಡುವಾಗ ಗಾತ್ರ 24 ಬೈಟ್ಗಳನ್ನು ಮೀರದ ಮತ್ತು ಜೋಡಣೆ 8 ಬೈಟ್ಗಳನ್ನು ಮೀರದ ಪೇಲೋಡ್ಗಳನ್ನು ಇನ್ಲೈನ್ ಆಗಿ ಸಂಗ್ರಹಿಸಲಾಗುತ್ತದೆ, ಉಳಿದ ಪೇಲೋಡ್ಗಳನ್ನು ಬಾಕ್ಸ್ ಮಾಡಲಾಗುತ್ತದೆ; ಎರಡನ್ನೂ ಸಂಪೂರ್ಣತೆ ಬಂದಾಗ ಮಾತ್ರ ಬಿಡುಗಡೆ ಮಾಡಲಾಗುತ್ತದೆ, ವಿನಾಶಕವು ಇನ್ನೂ ಮಾಲೀಕ ಕೋರ್ನಲ್ಲೇ ಇರುತ್ತದೆ.
- ಪೇಜ್ಡ್ ಸ್ಲ್ಯಾಬ್: ಪ್ರತಿ ಪುಟ 4KB, 64 ಸ್ಲಾಟ್ಗಳನ್ನು ಹಿಡಿದಿಡುತ್ತದೆ, ಎರಡು-ಹಂತದ `u64` ಬಿಟ್ಮ್ಯಾಪ್ ಪ್ರತಿಯೊಂದೂ ಒಮ್ಮೆ `trailing_zeros` ಬಳಸಿ ಖಾಲಿ ಪುಟ ಮತ್ತು ಖಾಲಿ ಸ್ಲಾಟ್ ಅನ್ನು ಕಂಡುಕೊಳ್ಳುತ್ತದೆ.
- ಹೊಂದಿಕೊಳ್ಳುವ ಮರುಪಡೆಯುವಿಕೆ: `PagedSlab::reclaim_idle` ಪೂರ್ಣಾಂಕ EWMA ಬಳಸಿ ಸಕ್ರಿಯ ಸ್ಲಾಟ್ಗಳ ಸಂಖ್ಯೆಯನ್ನು ಅಂದಾಜಿಸುತ್ತದೆ, ಮತ್ತು ಮಾಸ್ಕ್ ಸಂಪೂರ್ಣ ತುಂಬಿರುವ ಪುಟಗಳನ್ನು ಮಾತ್ರ ಬಿಡುಗಡೆ ಮಾಡುತ್ತದೆ.
- ABA ತಡೆ: ಮರುಬಳಕೆ ಮಾಡಿದ ಪುಟದ ಗರಿಷ್ಠ ಜನರೇಷನ್ ಏಕತಾನ `gen_floor` ಅನ್ನು ಎತ್ತುತ್ತದೆ, ಹೊಸ ಪುಟಗಳು ಹೆಚ್ಚಿನ ಜನರೇಷನ್ನಿಂದ ಪ್ರಾರಂಭವಾಗುತ್ತವೆ, ತಡವಾದ ಸಂಪೂರ್ಣತೆಗಳು ಮರುಬಳಕೆಯ ಸ್ಲಾಟ್ಗೆ ಹೊಂದಿಕೊಳ್ಳುವುದಿಲ್ಲ.
- ತಯಾರ ಕ್ಯಾಶ್: `ReadySlot` 48 ಬೈಟ್ಗಳನ್ನು ಮೀರುವುದಿಲ್ಲ, `ReadyMask`, ಓದಬಹುದಾದ ಬೈಟ್ಗಳ ಸಂಖ್ಯೆ, ಮತ್ತು ಓದು/ಬರವಣಿಗೆ ಎರಡೂ ಬದಿಗಳ ವೇಕರ್ಗಳನ್ನು ಉಳಿಸುತ್ತದೆ; ಸೆಗ್ಮೆಂಟ್ ಮರುಪಡೆಯುವಿಕೆಗೂ ಎಲ್ಲಾ ಸ್ಲಾಟ್ಗಳು ಖಾಲಿಯಾಗಿರುವುದು ಅಗತ್ಯ.
- ಒಂದೇ ಹೋಲಿಕೆಯ ಜೀವಂತತೆ ನಿರ್ಧಾರ: ಸ್ಲಾಟ್ ಜನರೇಷನ್ ಅನ್ನು ಹಾಗೆಯೇ 64-ಬಿಟ್ ಪದದ ಕೆಳ 32 ಬಿಟ್ಗಳಲ್ಲಿ ಇರಿಸುತ್ತದೆ, ಅತ್ಯುನ್ನತ ಬಿಟ್ ಖಾಲಿ ಗುರುತಿಗೆ reserved; `GEN_MAX` ಮೀರಿದ ಕೀಗಳನ್ನು ಮೊದಲೇ ನಿರಾಕರಿಸಲಾಗುತ್ತದೆ, ಒಂದು ಹೋಲಿಕೆಯೇ ಜೀವಂತವೇ ಎಂಬುದನ್ನು ನಿರ್ಧರಿಸಬಹುದು, ಖಾಲಿ ಸ್ಲಾಟ್ಗಳು, ನಿವೃತ್ತ ಸ್ಲಾಟ್ಗಳು ಮತ್ತು ಖಾಲಿ ಡೈರೆಕ್ಟರಿ ನಮೂದುಗಳು ಯಾವುದೇ ಕೀಗೂ ಹೊಂದಿಕೆಯಾಗುವುದಿಲ್ಲ, ತಡವಾದ ಈವೆಂಟ್ಗಳು ಮತ್ತು ನಕಲಿ ಕೀಗಳು ಒಳಗೆ ಬರಲಾರವು.
- ಇತ್ತೀಚಿನ ಸ್ಲಾಟ್ ಕ್ಯಾಶ್: ಇತ್ತೀಚೆಗೆ ವಿತರಿಸಿದ ಅಥವಾ ಬಿಡುಗಡೆ ಮಾಡಿದ ಸ್ಲಾಟ್, ಅದರ ವಿಳಾಸ ಮತ್ತು ಕೀ ಸಹಿತ ಕೋಷ್ಟಕದಲ್ಲಿರುತ್ತದೆ, ಅದರ ನೋಂದಣಿ ಮತ್ತು ನೋಂದಣಿ ರದ್ದತಿ ಡೈರೆಕ್ಟರಿಯನ್ನು ಓದುವುದಿಲ್ಲ, ಬಿಟ್ಮ್ಯಾಪ್ ಅನ್ನು ಸ್ಪರ್ಶಿಸುವುದಿಲ್ಲ; ಸಂಪರ್ಕವನ್ನು ಮುಚ್ಚುವಾಗ ಹೊಡೆದ ಕ್ಯಾಶ್ ಸಾಲು ಸಂಪರ್ಕವನ್ನು ಸ್ವೀಕರಿಸುವಾಗ ಪ್ರೀವಾರ್ಮ್ ಮಾಡಿದ ಸಾಲೇ ಆಗಿರುತ್ತದೆ.
- ಬಾಹ್ಯ ಅವಲಂಬನೆಗಳಿಲ್ಲ: ಪ್ರಮಾಣಿತ ಲೈಬ್ರರಿ ಮತ್ತು `hio_trait` ನ ಲೇಔಟ್ ಅಸೆರ್ಟ್ಗಳನ್ನು ಮಾತ್ರ ಬಳಸುತ್ತದೆ, ಲಾಕ್, ಪರಮಾಣು ಅಥವಾ ಕೋರ್-ಅಡ್ಡ ಹಂಚಿಕೆ ಪ್ರಕಾರಗಳನ್ನು ಪರಿಚಯಿಸುವುದಿಲ್ಲ.
- ಸಂಕಲನದ ಸಮಯದ ಲೇಔಟ್: ಪ್ರಮುಖ ರಚನೆಗಳು `assert_size!` ಮತ್ತು `assert_align!` ಮೂಲಕ ಬೈಟ್ ಗಾತ್ರ ಮತ್ತು ಜೋಡಣೆಯನ್ನು ಸ್ಥಿರಗೊಳಿಸುತ್ತವೆ.

## ಫೈಲ್ ಲೇಔಟ್

- `src/lib.rs`: ಮಾಡ್ಯೂಲ್ ರಫ್ತುಗಳು, ಸಾರ್ವಜನಿಕ ಪ್ರಕಾರಗಳನ್ನು crate ಮೂಲದಿಂದ ಆಮದು ಮಾಡಲಾಗುತ್ತದೆ.
- `src/list.rs`: `LinkNode`, `IntrusiveList` ಮತ್ತು `DrainGuard`.
- `src/slot.rs`: 64-ಬೈಟ್ `InFlightSlot`, ಜನರೇಷನ್ ಕೀ ಮತ್ತು ಅನಾಥ ಪೇಲೋಡ್ ಸಂದರ್ಭ.
- `src/paged.rs`: 4KB ಪುಟ, ಎರಡು-ಹಂತದ ಬಿಟ್ಮ್ಯಾಪ್ ಮತ್ತು ಪುಟ-ಮಟ್ಟದ ಮರುಪಡೆಯುವಿಕೆ.
- `src/ready.rs`: 48 ಬೈಟ್ಗಳ ಒಳಗಿನ ತಯಾರ ಸ್ಲಾಟ್ಗಳು, ಸೆಗ್ಮೆಂಟ್ ಡೈರೆಕ್ಟರಿ ಮತ್ತು ತಯಾರ ಕ್ಯಾಶ್.
- `examples/slab_basic.rs`: ಸಂಪೂರ್ಣ ಚಲಾಯಿಸಬಹುದಾದ ಡೆಮೊ.

## ಬಳಕೆ ಮತ್ತು ಇಂಟರ್ಫೇಸ್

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

ಸಂಪೂರ್ಣ ಡೆಮೊಗಾಗಿ [examples/slab_basic.rs](../../examples/slab_basic.rs) ನೋಡಿ.

## ಇಂಟರ್ಫೇಸ್

### ಇಂಟ್ರೂಸಿವ್ ಲಿಂಕ್ ಮಾಡಿದ ಪಟ್ಟಿ

`LinkTarget` ಎಂಬುದು ಎಂಬೆಡ್ ಮಾಡಿದ `LinkNode` ನ ಬೈಟ್ ಆಫ್ಸೆಟ್ `NODE_OFFSET` ಅನ್ನು ಸೂಚಿಸುತ್ತದೆ; ಮೌಲ್ಯವು ಒಮ್ಮೆ ಪಟ್ಟಿಗೆ ಸೇರಿದರೆ ಅದು ಸ್ಥಿರ ವಿಳಾಸವನ್ನು ಕಾಯ್ದುಕೊಳ್ಳಬೇಕು, ಡೆಮೊದಲ್ಲಿ `Box` ಜೊತೆಗೆ pin ಬಳಸಿ ಇದನ್ನು ಸಾಧಿಸಲಾಗಿದೆ.

`IntrusiveList<T>` ಅಂಶಗಳನ್ನು ಹೊಂದಿರುವುದಿಲ್ಲ, ಕೇವಲ ನೋಡ್ ಪಾಯಿಂಟರ್ಗಳನ್ನು ಮಾರ್ಪಡಿಸುತ್ತದೆ.

- `new` / `is_empty`: ಖಾಲಿ ಪಟ್ಟಿಯನ್ನು ರಚಿಸುವುದು ಮತ್ತು ಖಾಲಿಯೇ ಎಂದು ಪರಿಶೀಲಿಸುವುದು.
- `push_back` / `push_front`: ಬಾಲದಲ್ಲಿ ಅಥವಾ ತಲೆಯಲ್ಲಿ ಪಟ್ಟಿಗೆ ಸೇರಿಸುವುದು, ಕರೆ ಮಾಡುವವರು ಗುರಿಯು ಸ್ಥಿರವಾಗಿದೆ ಮತ್ತು ಬೇರೆ ಪಟ್ಟಿಗೆ ಸೇರಿಸಿಲ್ಲ ಎಂದು ಖಚಿತಪಡಿಸಬೇಕು.
- `peek_front` / `peek_back`: ಪಟ್ಟಿಯಿಂದ ತೆಗೆಯದೆ ಮುಂಭಾಗ ಮತ್ತು ಹಿಂಭಾಗದ ಗುರಿಗಳನ್ನು ಓದುವುದು.
- `pop_front` / `pop_back`: ಪಟ್ಟಿಯಿಂದ ತೆಗೆದು ಗುರಿಯನ್ನು ಹಿಂತಿರುಗಿಸುವುದು.
- `remove`: ಸ್ಥಿರ ಸಮಯದಲ್ಲಿ ನಿರ್ದಿಷ್ಟ ಗುರಿಯನ್ನು ತೆಗೆದುಹಾಕುತ್ತದೆ, ಪಟ್ಟಿಯಲ್ಲಿಲ್ಲದಿದ್ದರೆ `false` ಹಿಂತಿರುಗಿಸುತ್ತದೆ.
- `detach_all`: ಸ್ಥಿರ ಸಮಯದಲ್ಲಿ ಇಡೀ ಪಟ್ಟಿಯನ್ನು ಪಡೆದುಕೊಳ್ಳುತ್ತದೆ, ಮೂಲ ಪಟ್ಟಿ ಖಾಲಿಯಾಗುತ್ತದೆ.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: ಸೆಂಟಿನೆಲ್ ಪಟ್ಟಿಯ ಬಾಲದಲ್ಲಿ ಈ ಸುತ್ತಿನ ಖಾಲೀಕರಣ ಗಡಿಯನ್ನು ಗುರುತಿಸುತ್ತದೆ, ಸೆಂಟಿನೆಲ್ನ ಮೊದಲಿರುವ ಅಂಶಗಳನ್ನು ಮಾತ್ರ ಪಾಪ್ ಮಾಡುತ್ತದೆ.

`DrainGuard::new` ಪಟ್ಟಿಯ ಬಾಲದಲ್ಲಿ ಸೆಂಟಿನೆಲ್ ಅನ್ನು ಅಳವಡಿಸುತ್ತದೆ, `pop_next` ಸೆಂಟಿನೆಲ್ನ ಮೊದಲಿರುವ ಅಂಶಗಳನ್ನು ಅನುಕ್ರಮವಾಗಿ ಹಿಂತಿರುಗಿಸುತ್ತದೆ; ಗಾರ್ಡ್ ವಿನಾಶಗೊಳ್ಳುವಾಗ ಸೆಂಟಿನೆಲ್ ಅನ್ನು ತೆಗೆದುಹಾಕುತ್ತದೆ. ಖಾಲೀಕರಣದ ಸಮಯದಲ್ಲಿ ಕಾಲ್ಬ್ಯಾಕ್ಗಳು ಕೇವಲ `push_back` ಅಥವಾ `remove` ಮಾಡಬಹುದು, ಹೊಸ ಅಂಶಗಳು ಸೆಂಟಿನೆಲ್ನ ನಂತರ ಬೀಳುತ್ತವೆ, ಮತ್ತು ಈ ಸುತ್ತನ್ನು ವಿಸ್ತರಿಸುವುದಿಲ್ಲ.

### ಇನ್-ಫ್ಲೈಟ್ ಸ್ಲಾಟ್

`SlotState` ಎಂಬುದು `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` ಮತ್ತು `OrphanNotif`.

`InFlightSlot` ಸ್ಥಿರವಾಗಿ 64 ಬೈಟ್ಗಳು, ಸ್ಥಿತಿ ಮತ್ತು ಅನಾಥ ಗುರುತು ಒಂದೇ ಬೈಟ್ನಲ್ಲಿ ಸಂಕುಚಿತಗೊಂಡಿವೆ.

- `new`: ನಿರ್ದಿಷ್ಟ ಜನರೇಷನ್ನ ಖಾಲಿ ಸ್ಲಾಟ್ ಅನ್ನು ರಚಿಸುತ್ತದೆ.
- `arm`: ಸ್ಲಾಟ್ ಖಾಲಿಯಿಂದ `Submitted` ಸ್ಥಿತಿಗೆ ಪ್ರವೇಶಿಸುತ್ತದೆ, ಕಾರ್ಯಾಚರಣೆಯ ಪ್ರಕಾರ ಮತ್ತು ಸಹಾಯಕ ಗುರುತುಗಳನ್ನು ದಾಖಲಿಸುತ್ತದೆ.
- `register_waker` / `complete` / `complete_notif`: ವೇಕರ್ ಅನ್ನು ನೋಂದಿಸುವುದು, ಸಂಪೂರ್ಣತೆಯನ್ನು ಅನ್ವಯಿಸುವುದು; ಎರಡು-ಹಂತದ ಕಾರ್ಯಾಚರಣೆಗಳು ಮೊದಲು `PendingNotif` ಗೆ ಪ್ರವೇಶಿಸುತ್ತವೆ, ಎರಡನೇ ಹಂತ ಪೂರ್ಣಗೊಂಡಾಗ ಮಾತ್ರ ವೇಕ್ ಮಾಡುತ್ತವೆ.
- `take_result`: ಪೂರ್ಣಗೊಂಡ ನಂತರ ಫಲಿತಾಂಶ ಕೋಡ್ ಮತ್ತು ಸಂಪೂರ್ಣತೆ ಧ್ವಜವನ್ನು ಪಡೆಯುತ್ತದೆ.
- `abandon`: ಕಾರ್ಯವನ್ನು ತ್ಯಜಿಸಿದಾಗ ಪೇಲೋಡ್ ಅನ್ನು ಹಸ್ತಾಂತರಿಸುತ್ತದೆ; ಗಾತ್ರ 24 ಬೈಟ್ಗಳನ್ನು ಮೀರದ ಮತ್ತು ಜೋಡಣೆ 8 ಬೈಟ್ಗಳನ್ನು ಮೀರದ ಪೇಲೋಡ್ಗಳನ್ನು ಇನ್ಲೈನ್ ಆಗಿ ಸಂಗ್ರಹಿಸಲಾಗುತ್ತದೆ, ಉಳಿದವನ್ನು ಬಾಕ್ಸ್ ಮಾಡಲಾಗುತ್ತದೆ, ಸಂಪೂರ್ಣತೆ ಬಂದಾಗ ಮಾತ್ರ ವಿನಾಶಗೊಳಿಸಲಾಗುತ್ತದೆ, `true` ಹಿಂತಿರುಗಿಸಿದರೆ ಸ್ಲಾಟ್ ಅನ್ನು ತಕ್ಷಣ ಬಿಡುಗಡೆ ಮಾಡಬಹುದು ಎಂದರ್ಥ.
- `abandon_keep_ctx`: ಕರ್ನಲ್ ಇನ್ನೂ ಸಂದರ್ಭ ಓವರ್ಲೇ ರಚನೆಯನ್ನು ಹೊಂದಿರುವಾಗ ಕೇವಲ ಸ್ಥಿತಿಯನ್ನು ಬದಲಿಸುತ್ತದೆ, ಪೇಲೋಡ್ ಅನ್ನು ಬರೆಯುವುದಿಲ್ಲ.
- `reset_free`: ಸ್ಲಾಟ್ ಅನ್ನು ಖಾಲಿ ಮಾಡಿ ಜನರೇಷನ್ ಅನ್ನು ಮುಂದಕ್ಕೆ ಸರಿಸುತ್ತದೆ; ಜನರೇಷನ್ ಮುಗಿದಾಗ ಮರುಬಳಕೆ ಮಾಡಲಾಗದು ಎಂದು ವರದಿ ಮಾಡುತ್ತದೆ.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: ಸ್ಥಿತಿ, ಗುರುತುಗಳು ಮತ್ತು ಜನರೇಷನ್ ಅನ್ನು ಓದುತ್ತದೆ.
- `ctx_raw_ptr` / `raw_ctx_ptr`: ಸಂದರ್ಭದ ಕಚ್ಚಾ ವಿಳಾಸವನ್ನು ಪಡೆಯುತ್ತದೆ; `gen_raw` / `is_free_raw` ಉಲ್ಲೇಖವನ್ನು ರೂಪಿಸದೆ ಜನರೇಷನ್ ಮತ್ತು ಖಾಲಿ ಸ್ಥಿತಿಯನ್ನು ಓದುತ್ತವೆ.

`SlotCtx` 32-ಬೈಟ್ ಯೂನಿಯನ್ ಆಗಿದೆ, ಆಫ್ಸೆಟ್ 0 ಸ್ಲಾಟ್ ವಿಳಾಸದೊಂದಿಗೆ ಹೊಂದಿಕೆಯಾಗುತ್ತದೆ.

- `empty` / `is_inline`: ಖಾಲಿ ಸಂದರ್ಭವನ್ನು ರಚಿಸುತ್ತದೆ, ಪೇಲೋಡ್ ಇನ್ಲೈನ್ ಆಗಬಹುದೇ ಎಂದು ನಿರ್ಣಯಿಸುತ್ತದೆ.
- `raw_ptr`: ಪ್ಲಾಟ್ಫಾರ್ಮ್ಗೆ ನೀಡುವ ಕಚ್ಚಾ 32-ಬೈಟ್ ನೋಟ.
- `store_orphan` / `drop_orphan`: ಅನಾಥ ಪೇಲೋಡ್ ಅನ್ನು ಬರೆದು ವಿನಾಶಕವನ್ನು ಅಳವಡಿಸುತ್ತದೆ, ಅಥವಾ ಮಾಲೀಕ ಕೋರ್ನಲ್ಲಿ ಬಿಡುಗಡೆ ಮಾಡುತ್ತದೆ.

`SlotKey` `idx` ಮತ್ತು `r#gen` ನಿಂದ ರಚನೆಯಾಗಿದೆ, `encode` / `decode` 64-ಬಿಟ್ ಪದ ಮತ್ತು ಕೀ ನಡುವೆ ಪರಿವರ್ತಿಸುತ್ತವೆ. `CompleteAction` ಎಂಬುದು `None`, `Wake` ಮತ್ತು `ReleaseSlot`.

### ಪೇಜ್ಡ್ ಸ್ಲ್ಯಾಬ್

`PagedSlab` 4KB ಪುಟಗಳಿಂದ 64 ಇನ್-ಫ್ಲೈಟ್ ಸ್ಲಾಟ್ಗಳನ್ನು ನಿರ್ವಹಿಸುತ್ತದೆ, `SLOT_PER_PAGE` ಪ್ರತಿ ಪುಟದ ಸ್ಲಾಟ್ ಸಂಖ್ಯೆ, `Page` ಎಂಬುದು ಪುಟ ಲೇಔಟ್ ಪ್ರಕಾರ, ಸಂಕಲನದ ಸಮಯದಲ್ಲಿ 4096 ಬೈಟ್ಗಳು ಮತ್ತು 4096 ಜೋಡಣೆ ಎಂದು ಪ್ರತಿಪಾದಿಸಲಾಗಿದೆ.

- `new` / `with_min_keep_page`: ಕೋಷ್ಟಕವನ್ನು ರಚಿಸುತ್ತದೆ ಮತ್ತು ಕನಿಷ್ಠ ಉಳಿಸಿಕೊಳ್ಳಬೇಕಾದ ಪುಟಗಳ ಸಂಖ್ಯೆಯನ್ನು ಸೆಟ್ ಮಾಡುತ್ತದೆ.
- `alloc` / `free`: ಲೋಡ್ ಆಗಿರುವ ಸ್ಲಾಟ್ ಅನ್ನು ನಿಗದಿಪಡಿಸಿ ಕೀ ಹಿಂತಿರುಗಿಸುತ್ತದೆ, ಅಥವಾ ಕೀ ಮೂಲಕ ಬಿಡುಗಡೆ ಮಾಡುತ್ತದೆ; ಜನರೇಷನ್ ಮುಗಿದ ಸ್ಲಾಟ್ಗಳು ನಿವೃತ್ತಿಗೊಳ್ಳುತ್ತವೆ, ಮತ್ತು ಮತ್ತೆ ಖಾಲಿ ಬಿಟ್ಮ್ಯಾಪ್ಗೆ ಸೇರುವುದಿಲ್ಲ.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: ಕೀ ಮೂಲಕ ಕಚ್ಚಾ ಪಾಯಿಂಟರ್, ಹಂಚಿಕೊಂಡ ನೋಟ ಅಥವಾ ಏಕಸ್ವಾಮ್ಯ ನೋಟವನ್ನು ಪಡೆಯುತ್ತದೆ; ಅವಧಿ ಮುಗಿದ ಕೀ `None` ಹಿಂತಿರುಗಿಸುತ್ತದೆ.
- `reclaim_idle`: ಏಕತಾನ ನ್ಯಾನೋಸೆಕೆಂಡ್ ಗಡಿಯಾರವನ್ನು ಸ್ವೀಕರಿಸುತ್ತದೆ, EWMA ಗುರಿಯ ಪ್ರಕಾರ ಸಂಪೂರ್ಣ ಖಾಲಿ ಪುಟಗಳನ್ನು ಬಿಡುಗಡೆ ಮಾಡಿ ಪುಟಗಳ ಸಂಖ್ಯೆಯನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: ಸಕ್ರಿಯ ಸ್ಲಾಟ್ಗಳ ಸಂಖ್ಯೆ, ಸಕ್ರಿಯ ಪುಟಗಳ ಸಂಖ್ಯೆ, ಆವರಿಸಿರುವ ಬೈಟ್ಗಳು ಮತ್ತು ಹೊಸ ಪುಟಗಳ ಜನರೇಷನ್ ಆರಂಭ.

### ತಯಾರ ಕೋಷ್ಟಕ

`ReadyTable` 64 ಸ್ಲಾಟ್ಗಳ ಸೆಗ್ಮೆಂಟ್ಗಳಲ್ಲಿ descriptor ಸ್ಥಿತಿಯನ್ನು ಉಳಿಸುತ್ತದೆ, `READY_PER_SEG` ಪ್ರತಿ ಸೆಗ್ಮೆಂಟ್ನ ಸ್ಲಾಟ್ ಸಂಖ್ಯೆ.

- `new` / `with_min_keep_seg`: ಕೋಷ್ಟಕವನ್ನು ರಚಿಸುತ್ತದೆ ಮತ್ತು ಕನಿಷ್ಠ ಉಳಿಸಿಕೊಳ್ಳಬೇಕಾದ ಸೆಗ್ಮೆಂಟ್ಗಳ ಸಂಖ್ಯೆಯನ್ನು ಸೆಟ್ ಮಾಡುತ್ತದೆ.
- `register` / `unregister`: descriptor ಅನ್ನು ನೋಂದಿಸಿ `ReadyKey` ಹಿಂತಿರುಗಿಸುತ್ತದೆ, ಅಥವಾ ಕೀ ಮೂಲಕ ನೋಂದಣಿ ರದ್ದುಮಾಡಿ ಜನರೇಷನ್ ಅನ್ನು ಮುಂದಕ್ಕೆ ಸರಿಸುತ್ತದೆ; ಇತ್ತೀಚೆಗೆ ಬಿಡುಗಡೆಯಾದ ಸ್ಲಾಟ್ ಅನ್ನು ಆದ್ಯತೆಯಿಂದ ನೀಡಲಾಗುತ್ತದೆ, ಉಳಿದವುಗಳಿಗೆ ಕಡಿಮೆ ಖಾಲಿ ಸ್ಲಾಟ್ ತೆಗೆದುಕೊಳ್ಳಲಾಗುತ್ತದೆ.
- `mark_ready`: ತಯಾರ ಬಿಟ್ಗಳನ್ನು ಮತ್ತು ಓದಬಹುದಾದ ಬೈಟ್ ಸೂಚನೆಯನ್ನು ವಿಲೀನಗೊಳಿಸುತ್ತದೆ, ಓದು ಮತ್ತು ಬರವಣಿಗೆ ಎರಡೂ ಬದಿಗಳಲ್ಲಿ ಎಚ್ಚರಗೊಳಿಸಲಾದ ವೇಕರ್ಗಳನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ.
- `take_rd_hint` / `peek_rd_hint`: ಓದಬಹುದಾದ ಬೈಟ್ ಸೂಚನೆಯನ್ನು ತೆಗೆದುಕೊಳ್ಳುತ್ತದೆ ಅಥವಾ ಓದುತ್ತದೆ, ಅವಧಿ ಮುಗಿದ ಕೀ `None` ಹಿಂತಿರುಗಿಸುತ್ತದೆ.
- `poll_read` / `poll_write`: ಈಗಾಗಲೇ ತಯಾರಾಗಿದ್ದರೆ ಕ್ಯಾಶ್ ಮಾಡಿದ ಮಾಸ್ಕ್ ಹಿಂತಿರುಗಿಸುತ್ತದೆ, ಇಲ್ಲದಿದ್ದರೆ ಪ್ರಸ್ತುತ ವೇಕರ್ ಅನ್ನು ನೋಂದಿಸಿ `Pending` ಹಿಂತಿರುಗಿಸುತ್ತದೆ; ಅವಧಿ ಮುಗಿದ ಕೀ `Ready(None)` ಹಿಂತಿರುಗಿಸುತ್ತದೆ.
- `clear_ready`: ನಿರ್ದಿಷ್ಟ ತಯಾರ ಬಿಟ್ ಅನ್ನು ತೆಗೆದುಹಾಕುತ್ತದೆ; ಓದಬಹುದಾದ ಬಿಟ್ ಅನ್ನು ಅಳಿಸುವಾಗ ಬೈಟ್ ಸೂಚನೆಯನ್ನು ಸಹ ಕೈಬಿಡುತ್ತದೆ.
- `reclaim_idle`: ಸಂಪೂರ್ಣ ಖಾಲಿ ಸೆಗ್ಮೆಂಟ್ಗಳನ್ನು ಬಿಡುಗಡೆ ಮಾಡಿ ಸೆಗ್ಮೆಂಟ್ಗಳ ಸಂಖ್ಯೆಯನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ, ನಿವೃತ್ತ ಸ್ಲಾಟ್ಗಳನ್ನು ಹೊಂದಿರುವ ಸೆಗ್ಮೆಂಟ್ಗಳನ್ನು ಉಳಿಸಲಾಗುತ್ತದೆ.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: ಕಚ್ಚಾ ಪಾಯಿಂಟರ್ ಮತ್ತು ಸಕ್ರಿಯ ಅಂಕಿಅಂಶಗಳು.

`ReadyMask` ಎಂಬುದು ಮುಚ್ಚಿದ 4-ಬಿಟ್ ಗುಂಪು (`u8` ಆಗಿ ಸಂಗ್ರಹಿಸಲಾಗುತ್ತದೆ), `EMPTY`, `READ`, `WRITE`, `EOF` ಮತ್ತು `ERR` ಸ್ಥಿರ ಬಿಟ್ಗಳು; `from_raw` ಅಜ್ಞಾತ ಬಿಟ್ಗಳನ್ನು ಕೈಬಿಡುತ್ತದೆ, `raw`, `is_empty`, `has`, `has_any`, `union` ಮತ್ತು `without` ಬಿಟ್ ಕಾರ್ಯಾಚರಣೆಗಳನ್ನು ಒದಗಿಸುತ್ತವೆ, ಜೊತೆಗೆ `BitOr`, `BitOrAssign` ಮತ್ತು `BitAnd` ಅನ್ನು ಜಾರಿಗೊಳಿಸುತ್ತದೆ.

`ReadyKey` `idx` ಮತ್ತು `r#gen` ನಿಂದ ರಚನೆಯಾಗಿದೆ, `encode` / `decode` 64-ಬಿಟ್ ಪದ ಮತ್ತು ಕೀ ನಡುವೆ ಪರಿವರ್ತಿಸುತ್ತವೆ. ಜನರೇಷನ್ `GEN_MAX` (2³¹ − 1) ಮೀರುವುದಿಲ್ಲ, ಅತ್ಯುನ್ನತ ಮಟ್ಟ ತಲುಪಿದ ಸ್ಲಾಟ್ಗಳು ನಿವೃತ್ತಿಯ ನಂತರ ಇನ್ನು ಮುಂದೆ ನೀಡಲಾಗುವುದಿಲ್ಲ. `ReadySlot` `new`, `r#gen`, `rd_hint` ಮತ್ತು `ready_mask` ಅನ್ನು ಒದಗಿಸುತ್ತದೆ.
