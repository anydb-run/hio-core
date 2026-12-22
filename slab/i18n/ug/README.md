[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio ئىجرا ۋاقتىنىڭ تۆۋەن خاتىرىلىك ئاساسىي قاتلىمى بولۇپ، بىر يادرولۇق ۋەقە ئايلانمىسى ئۈچ قۇرۇلما بىلەن تەمىنلەيدۇ: ئىنترۇزىۋ كۈتۈش زەنجىرى، بەت ئارقىلىق باشقۇرۇلىدىغان ئىجرا ئۈستىدىكى سۇپىلار، ۋە تەسۋىرلىگۈچلەرنىڭ تەييارلىق ھالىتىنى كېشىكلەيدىغان جەدۋەل.

تاماملىنىش تىپىدىكى سىستېما چاقىرىقلىرى قايتۇرۇشتىن بۇرۇن بۇفېر ۋە سۇپا قۇرۇلمىلىرىنى تۇتۇپ تۇرىدۇ، ئەمما ۋەزىفە ئالدىن بىكار قىلىنىشى مۇمكىن؛ ئورۇنلاشتۇرغۇچى يەنە بىرىنچى كىرگەن-بىرىنچى چىقىدىغان تەرتىپ بويىچە ئويغاتقۇچلارنى بوشىتىدۇ ۋە يادرو پەقەت بىر قېتىم دوكلات قىلىدىغان گىرۋەك ۋەقەلىرىنى ئىشلەتكۈچى تەرەپتە قالدۇرىدۇ. ئۈچ قۇرۇلما يەنە پەقەت بىر يادرىغا مەنسۇپ بولۇپ، تېمىلار ئارىسىدا ھەمبەھرىلەنمەيدۇ.

## ئاساسلىق ئالاھىدىلىكلەر

- ئىنترۇزىۋ كۈتۈش زەنجىرى: `LinkNode` 16 بايت ئىگىلەيدۇ، ئالدى-كەينى كۆرسەتكۈچلەر ۋە مۇقىم ئوفسېت ئارقىلىق ئورۇنلاشتۇرۇلىدۇ؛ زەنجىر تىزىملىكى ئېلېمېنتلارغا ئىگە بولمايدۇ، `DrainGuard` سېنتىنېل ئارقىلىق قايتا كىرىشكە بىخەتەر بولغان بىرىنچى كىرگەن-بىرىنچى چىقىدىغان بوشىتىشنى ئەمەلگە ئاشۇرىدۇ، قايتۇرۇش چاقىرىقى سېنتىنېلدىن كېيىن يەنە قۇرۇققا كىرگۈزۈشنى داۋاملاشتۇرالايدۇ.
- ئىجرا ئۈستىدىكى سۇپىلار: `InFlightSlot` دەل 64 بايت بولۇپ، `SlotCtx` ئوفسېت 0 دا ئورۇنلىشىدۇ، سۇپا قاپلاش قۇرۇلمىسى سۇپا ئادرېسىنى بىۋاسىتە يادروغا تاپشۇرالايدۇ.
- يېتىم يۈكلەر: بىكار قىلىش ۋاقتىدا چوڭلۇقى 24 بايتتىن ئاشمايدىغان ۋە توغرىلىنىشى 8 بايتتىن ئاشمايدىغان يۈكلەر ئىچىدە ساقلىنىدۇ، قالغان يۈكلەر قۇتىغا سېلىنىدۇ؛ ئىككىسى تاماملاش يېتىپ كەلگەندە ئاندىن بوشىتىلىدۇ، يېمىرىلىش يەنە ئىگە يادرودا قالىدۇ.
- بەتلىك تاختا: ھەر بەت 4KB بولۇپ، 64 سۇپىنى سىغدۇرىدۇ، ئىككى دەرىجىلىك `u64` بىت خەرىتىسى بوش بەت ۋە بوش سۇپىنى تېپىش ئۈچۈن بىر قېتىمدىن `trailing_zeros` ئىشلىتىدۇ.
- ئۆزلۈكىدىن ماسلىشىدىغان قايتۇرۇۋېلىش: `PagedSlab::reclaim_idle` پۈتۈن سانلىق EWMA ئارقىلىق ئاكتىپ سۇپىلار سانىنى مۆلچەرلەيدۇ، پەقەت ماسكىسى پۈتۈنلەي تولغان بەتلەرنىلا قايتۇرۇۋېتىدۇ.
- ABA دىن ساقلىنىش: قايتۇرۇۋېلىنغان بەتنىڭ ئەڭ چوڭ ئەۋلاد كودى مونوتون `gen_floor` نى كۆتۈرىدۇ، يېڭى بەتلەر تېخىمۇ يۇقىرى ئەۋلاد كودىدىن باشلىنىدۇ، كېچىكىپ كەلگەن تاماملاش قايتا ئىشلىتىلگەن سۇپىغا ئۇچرىمايدۇ.
- تەييارلىق كېشى: `ReadySlot` 48 بايتتىن ئاشمايدۇ، `ReadyMask`، ئوقۇغىلى بولىدىغان بايت سانى ۋە ئوقۇش، يېزىش ئىككى تەرەپنىڭ ئويغاتقۇچلىرىنى ساقلايدۇ؛ بۆلەكنى قايتۇرۇۋېلىشمۇ سۇپىلارنىڭ پۈتۈنلەي بوش بولۇشىنى تەلەپ قىلىدۇ.
- بىرلا سېلىشتۇرۇش بىلەن ھاياتلىقنى ئېنىقلاش: سۇپا ئەۋلاد كودىنى ئەسلىي ھالىتى بويىچە 64 بىتلىق سۆزنىڭ تۆۋەن 32 بىتىگە قويىدۇ، ئەڭ يۇقىرى بىت بوش بەلگە ئۈچۈن قالدۇرۇلىدۇ؛ `GEN_MAX` دىن ئاشقان ئاچقۇچلار ئالدىن رەت قىلىنىدۇ، بىر قېتىم سېلىشتۇرۇش ئارقىلىق ھايات ياكى ئەمەسلىكى ئېنىقلىنىدۇ، بوش سۇپىلار، خىزمەتتىن چىققان سۇپىلار ۋە بوش مۇندەرىجە تۈرلىرى ھېچقانداق ئاچقۇچقا ماس كەلمەيدۇ، كېچىكىپ كەلگەن ۋەقەلەر ۋە ساختا ئاچقۇچلار كىرەلمەيدۇ.
- يېقىنقى سۇپا كېشى: يېقىنقى قېتىم تارقىتىلغان ياكى بوشىتىلغان سۇپا ئادرېس ۋە ئاچقۇچ بىلەن بىرگە جەدۋەل ئىچىدە قالىدۇ، ئۇنىڭ تىزىملىنىشى ۋە تىزىمدىن چىقىرىلىشى مۇندەرىجىنى ئوقۇمايدۇ، بىت خەرىتىسىگە تەگمەيدۇ؛ ئۇلىنىش تاقالغاندا ئۇچرىغىنى دەل ئۇلىنىش قوبۇل قىلغاندا ئىللىتىپ تەييارلانغان كېش قۇرى بولىدۇ.
- تاشقى تايىنىشسىز: پەقەت ستاندارت كۇتۇپخانىسى ۋە `hio_trait` نىڭ ئورۇنلاشتۇرۇش جەزىملىرىنى ئىشلىتىدۇ، قۇلۇپ، ئاتوم ياكى يادرولار ئارا ئورتاق تىپلارنى كىرگۈزمەيدۇ.
- كومپىللاش ۋاقتىدىكى ئورۇنلاشتۇرۇش: مۇھىم قۇرۇلمىلارنىڭ بايت چوڭلۇقى ۋە توغرىلىنىشى `assert_size!` ۋە `assert_align!` ئارقىلىق مۇقىملاشتۇرۇلىدۇ.

## ھۆججەت ئورۇنلاشتۇرۇشى

- `src/lib.rs`: مودۇل ئېكسپورتلىرى، ئاممىۋى تىپلارنىڭ ھەممىسى crate يىلتىزىدىن ئەكىرىلىدۇ.
- `src/list.rs`: `LinkNode`، `IntrusiveList` ۋە `DrainGuard`.
- `src/slot.rs`: 64 بايتلىق `InFlightSlot`، ئەۋلاد ئاچقۇچى ۋە يېتىم يۈك كونتېكسىتى.
- `src/paged.rs`: 4KB بەت، ئىككى دەرىجىلىك بىت خەرىتىسى ۋە بەت دەرىجىسىدىكى قايتۇرۇۋېلىش.
- `src/ready.rs`: 48 بايتتىن ئاشمايدىغان تەييارلىق سۇپىلىرى، بۆلەك مۇندەرىجىسى ۋە تەييارلىق كېشى.
- `examples/slab_basic.rs`: تولۇق ئىجرا قىلغىلى بولىدىغان ئۈلگە.

## ئىشلىتىش ۋە كۆرۈنمە يۈزى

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

تولۇق ئۈلگە [examples/slab_basic.rs](../../examples/slab_basic.rs) دە كۆرۈلىدۇ.

## كۆرۈنمە يۈزى

### ئىنترۇزىۋ زەنجىر تىزىملىكى

`LinkTarget` ئىچىگە ئورۇنلاشتۇرۇلغان `LinkNode` نىڭ بايت ئوفسېتى `NODE_OFFSET` نى بەلگىلەيدۇ؛ قىممەت بىر قېتىم زەنجىرگە كىرگەندىن كېيىن چوقۇم مۇقىم ئادرېستا تۇرۇشى كېرەك، ئۈلگەدە `Box` بىلەن pin قىلىش ئارقىلىق ئەمەلگە ئاشۇرۇلغان.

`IntrusiveList<T>` ئېلېمېنتلارغا ئىگە بولمايدۇ، پەقەت تۈگۈن كۆرسەتكۈچلىرىنى ئۆزگەرتىدۇ.

- `new` / `is_empty`: بوش زەنجىر قۇرۇش ۋە بوشلۇقىنى ئېنىقلاش.
- `push_back` / `push_front`: زەنجىرنىڭ ئاخىرى ياكى بېشىغا كىرگۈزۈش، چاقىرغۇچى نىشاننىڭ مۇقىم بولۇشى ۋە باشقا زەنجىرگە كىرمىگەنلىكىنى كاپالەتلىك قىلىدۇ.
- `peek_front` / `peek_back`: زەنجىردىن چىقارماي بېشى ۋە ئاخىرىدىكى نىشاننى ئوقۇش.
- `pop_front` / `pop_back`: زەنجىردىن چىقىرىش ۋە نىشاننى قايتۇرۇش.
- `remove`: تۇراقلىق ۋاقىتتا كۆرسىتىلگەن نىشاننى چىقىرىدۇ، زەنجىرگە كىرمىگەن بولسا `false` نى قايتۇرىدۇ.
- `detach_all`: تۇراقلىق ۋاقىتتا پۈتۈن زەنجىرنى ئېلىپ كېتىدۇ، ئەسلى زەنجىر بوشىتىلىدۇ.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: سېنتىنېل زەنجىرنىڭ ئاخىرىدا بۇ نۆۋەتتىكى بوشىتىش چېگرىسىنى بەلگىلەيدۇ، پەقەت سېنتىنېلدىن ئىلگىرىكى ئېلېمېنتلارنىلا چىقىرىدۇ.

`DrainGuard::new` زەنجىرنىڭ ئاخىرىغا سېنتىنېل ئېسىپ قويىدۇ، `pop_next` سېنتىنېلدىن ئىلگىرىكى ئېلېمېنتلارنى تەرتىپ بويىچە قايتۇرىدۇ؛ قوغدىغۇچى يېمىرىلگەندە سېنتىنېل ئېلىۋېتىلىدۇ. بوشىتىش جەريانىدا قايتۇرۇش چاقىرىقى پەقەت `push_back` ياكى `remove` نىلا ئىشلىتەلەيدۇ، يېڭى ئېلېمېنتلار سېنتىنېلدىن كېيىن چۈشىدۇ، بۇ نۆۋەتنى ئۇزارتمايدۇ.

### ئىجرا ئۈستىدىكى سۇپىلار

`SlotState` تۆۋەندىكىلەردىن ئىبارەت: `Free`، `Submitted`، `Waiting`، `PendingNotif`، `Completed`، `Orphan` ۋە `OrphanNotif`.

`InFlightSlot` مۇقىم 64 بايت بولۇپ، ھالەت بىلەن يېتىم بەلگىسى بىر بايتقا پىرىسلانغان.

- `new`: كۆرسىتىلگەن ئەۋلاد كودىغا ئىگە بوش سۇپا قۇرىدۇ.
- `arm`: سۇپا بوش ھالەتتىن `Submitted` ھالەتكە ئۆتىدۇ، مەشغۇلات تىپى ۋە ياردەمچى بەلگىلەرنى خاتىرىلەيدۇ.
- `register_waker` / `complete` / `complete_notif`: ئويغاتقۇچنى تىزىملاش، تاماملاشنى قوللىنىش؛ ئىككى باسقۇچلۇق مەشغۇلات ئالدى بىلەن `PendingNotif` كە كىرىدۇ، ئىككىنچى باسقۇچ تاماملانغاندىن كېيىن ئاندىن ئويغىتىدۇ.
- `take_result`: تاماملانغاندىن كېيىن نەتىجە كودى ۋە تاماملاش بەلگىسىنى ئېلىپ چىقىدۇ.
- `abandon`: ۋەزىفە تاشلانغاندا يۈكنى تاپشۇرىدۇ؛ چوڭلۇقى 24 بايتتىن ئاشمايدىغان ۋە توغرىلىنىشى 8 بايتتىن ئاشمايدىغان يۈكلەر ئىچىدە ساقلىنىدۇ، قالغانلىرى قۇتىغا سېلىنىدۇ، تاماملاش يېتىپ كەلگەندە ئاندىن يېمىرىلىدۇ، `true` قايتۇرسا سۇپىنى دەرھال بوشىتىشقا بولىدۇ.
- `abandon_keep_ctx`: يادرو يەنىلا كونتېكسىت قاپلاش قۇرۇلمىسىنى تۇتۇپ تۇرغاندا پەقەت ھالەتنى ئۆزگەرتىدۇ، يۈكنى يازمايدۇ.
- `reset_free`: سۇپىنى تازىلاپ ئەۋلاد كودىنى ئىلگىرى سۈرىدۇ؛ ئەۋلاد كودى تۈگىگەندە قايتا ئىشلىتىشكە بولمايدىغانلىقىنى دوكلات قىلىدۇ.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: ھالەت، بەلگە ۋە ئەۋلاد كودىنى ئوقۇيدۇ.
- `ctx_raw_ptr` / `raw_ctx_ptr`: كونتېكسىتنىڭ ئەسلى ئادرېسىنى ئېلىدۇ؛ `gen_raw` / `is_free_raw` ئىشارەت شەكىللەندۈرمەي ئەۋلاد كودى ۋە بوش ھالەتنى ئوقۇيدۇ.

`SlotCtx` 32 بايتلىق بىرلەشمە بولۇپ، 0 ئوفسېتىدا سۇپا ئادرېسى بىلەن قاپلىشىدۇ.

- `empty` / `is_inline`: بوش كونتېكسىت قۇرىدۇ، يۈكنىڭ ئىچىدە ساقلىنىشى مۇمكىن ياكى ئەمەسلىكىنى ئېنىقلايدۇ.
- `raw_ptr`: سۇپىغا تاپشۇرۇلىدىغان ئەسلىي 32 بايتلىق كۆرۈنۈش.
- `store_orphan` / `drop_orphan`: يېتىم يۈكنى يازىدۇ ۋە يېمىرىلىشنى ئورنىتىدۇ، ياكى ئىگە يادرودا بوشىتىدۇ.

`SlotKey` `idx` ۋە `r#gen` دىن تەركىب تاپىدۇ، `encode` / `decode` 64 بىتلىق سۆز بىلەن ئاچقۇچ ئارىسىدا ئالماشتۇرىدۇ. `CompleteAction` `None`، `Wake` ۋە `ReleaseSlot` دىن ئىبارەت.

### بەتلىك تاختا

`PagedSlab` 4KB بەت ئارقىلىق 64 ئىجرا ئۈستىدىكى سۇپىنى باشقۇرىدۇ، `SLOT_PER_PAGE` ھەر بەتتىكى سۇپا سانى بولۇپ، `Page` بەت ئورۇنلاشتۇرۇش تىپىدۇر، كومپىللاش ۋاقتىدا چوڭلۇقى 4096 بايت ۋە توغرىلىنىشى 4096 ئىكەنلىكى جەزىملەشتۈرۈلىدۇ.

- `new` / `with_min_keep_page`: جەدۋەل قۇرىدۇ ۋە ئاز دېگەندە ساقلىنىدىغان بەت سانىنى بەلگىلەيدۇ.
- `alloc` / `free`: ئورنىتىلغان سۇپىنى تەقسىملەپ ئاچقۇچ قايتۇرىدۇ، ياكى ئاچقۇچ بويىچە بوشىتىدۇ؛ ئەۋلاد كودى تۈگىگەن سۇپا خىزمەتتىن چېكىنىدۇ، ئەمدى بوش بىت خەرىتىسىگە قايتمايدۇ.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: ئاچقۇچ بويىچە ئەسلى كۆرسەتكۈچ، ئورتاق كۆرۈنۈش ياكى مەخسۇس كۆرۈنۈشنى ئېلىدۇ؛ مۇددىتى ئۆتكەن ئاچقۇچ `None` نى قايتۇرىدۇ.
- `reclaim_idle`: مونوتون نانوثانیە سائەتنى قوبۇل قىلىپ، EWMA نىشانى بويىچە پۈتۈنلەي بوش بەتلەرنى قايتۇرۇۋېتىدۇ ۋە بەت سانىنى قايتۇرىدۇ.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: ئاكتىپ سۇپا سانى، ئاكتىپ بەت سانى، ئىگىلىگەن بايت ۋە يېڭى بەتنىڭ ئەۋلاد كودىنىڭ باشلىنىش نۇقتىسى.

### تەييارلىق جەدۋىلى

`ReadyTable` 64 سۇپىلىق بۆلەك ئارقىلىق تەسۋىرلىگۈچنىڭ ھالىتىنى ساقلايدۇ، `READY_PER_SEG` ھەر بۆلەكتىكى سۇپا سانى.

- `new` / `with_min_keep_seg`: جەدۋەل قۇرىدۇ ۋە ئاز دېگەندە ساقلىنىدىغان بۆلەك سانىنى بەلگىلەيدۇ.
- `register` / `unregister`: تەسۋىرلىگۈچنى تىزىملاپ `ReadyKey` نى قايتۇرىدۇ، ياكى ئاچقۇچ بويىچە تىزىمدىن ئۆچۈرۈپ ئەۋلاد كودىنى ئىلگىرى سۈرىدۇ؛ يېقىنقى قېتىم بوشىتىلغان سۇپا ئالدى بىلەن بېرىلىدۇ، قالغانلىرى ئەڭ تۆۋەن بوش سۇپىدىن ئېلىنىدۇ.
- `mark_ready`: تەييارلىق بىتلىرى بىلەن ئوقۇغىلى بولىدىغان بايت ئۇچۇرىنى بىرلەشتۈرىدۇ، ئوقۇش ۋە يېزىش تەرەپلىرىدىن ئويغىتىلغان ئويغاتقۇچلارنى قايتۇرىدۇ.
- `take_rd_hint` / `peek_rd_hint`: ئوقۇغىلى بولىدىغان بايت ئۇچۇرىنى ئېلىۋېتىدۇ ياكى ئوقۇيدۇ، مۇددىتى ئۆتكەن ئاچقۇچ `None` نى قايتۇرىدۇ.
- `poll_read` / `poll_write`: ئاللىقاچان تەييار بولسا كېشلەنگەن ماسكىنى قايتۇرىدۇ، بولمىسا نۆۋەتتىكى ئويغاتقۇچنى تىزىملاپ `Pending` نى قايتۇرىدۇ؛ مۇددىتى ئۆتكەن ئاچقۇچ `Ready(None)` نى قايتۇرىدۇ.
- `clear_ready`: كۆرسىتىلگەن تەييارلىق بىتىنى چىقىرىۋېتىدۇ؛ ئوقۇغىلى بولىدىغان بىتنى تازىلىغاندا بايت ئۇچۇرىنىمۇ تاشلىۋېتىدۇ.
- `reclaim_idle`: پۈتۈنلەي بوش بۆلەكلەرنى قايتۇرۇۋېتىدۇ ۋە بۆلەك سانىنى قايتۇرىدۇ، خىزمەتتىن چىققان سۇپىسى بار بۆلەكلەر ساقلىنىپ قالىدۇ.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: ئەسلى كۆرسەتكۈچ ۋە ئاكتىپ ستاتىستىكىلار.

`ReadyMask` يېپىق 4 بىتلىق توپلام بولۇپ (`u8` بىلەن ساقلىنىدۇ)، `EMPTY`، `READ`، `WRITE`، `EOF` ۋە `ERR` مۇقىم بىتلاردۇر؛ `from_raw` نامەلۇم بىتلارنى تاشلايدۇ، `raw`، `is_empty`، `has`، `has_any`، `union` ۋە `without` بىت مەشغۇلاتلىرىنى تەمىنلەيدۇ، يەنە `BitOr`، `BitOrAssign` ۋە `BitAnd` نى ئەمەلگە ئاشۇرىدۇ.

`ReadyKey` `idx` ۋە `r#gen` دىن تەركىب تاپىدۇ، `encode` / `decode` 64 بىتلىق سۆز بىلەن ئاچقۇچ ئارىسىدا ئالماشتۇرىدۇ. ئەۋلاد كودى `GEN_MAX` (2³¹ − 1) دىن ئاشمايدۇ، چوققىغا يەتكەن سۇپا خىزمەتتىن چېكىنىپ، ئەمدى تارقىتىلمايدۇ. `ReadySlot` `new`، `r#gen`، `rd_hint` ۋە `ready_mask` نى تەمىنلەيدۇ.
