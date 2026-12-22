[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio ରନଟାଇମର ନିମ୍ନ-ମେମୋରୀ ମୂଳ ସ୍ତର, ଏକକ-କୋର ଇଭେଣ୍ଟ ଲୁପ ପାଇଁ ତିନୋଟି ଗଠନ ପ୍ରଦାନ କରେ: ଇନଟ୍ରୁସିଭ୍ ୱେଟ୍ ଚେନ୍, ପୃଷ୍ଠା-ପରିଚାଳିତ ଇନ୍-ଫ୍ଲାଇଟ୍ ସ୍ଲଟ୍, ଏବଂ ଡେସ୍କ୍ରିପ୍ଟର ପ୍ରସ୍ତୁତ ସ୍ଥିତିକୁ କ୍ୟାଚ୍ କରୁଥିବା ଟେବୁଲ୍।

ସମ୍ପୂର୍ଣ୍ଣ ପ୍ରକାରର ସିଷ୍ଟମ କଲ୍ ଫେରିବା ପୂର୍ବରୁ ବଫର୍ ଏବଂ ପ୍ଲାଟଫର୍ମ ଗଠନକୁ ଧାରଣ କରି ରଖେ, କିନ୍ତୁ କାର୍ଯ୍ୟ ପ୍ରଥମେ ବାତିଲ୍ ହୋଇପାରେ; ସେଡ୍ୟୁଲର୍ ମଧ୍ୟ ଫିଫୋ କ୍ରମରେ ୱେକର୍ଗୁଡ଼ିକୁ ନିଷ୍କାସନ କରିବା ଆବଶ୍ୟକ ଏବଂ କର୍ନେଲ କେବଳ ଥରେ ରିପୋର୍ଟ କରୁଥିବା ଏଜ୍ ଇଭେଣ୍ଟଗୁଡ଼ିକୁ ୟୁଜର୍ ପାର୍ଶ୍ୱରେ ରଖିବା ଆବଶ୍ୟକ। ତିନୋଟି ଗଠନ କେବଳ ଗୋଟିଏ କୋରର ଅଟେ, ଥ୍ରେଡ୍ ମଧ୍ୟରେ ଅଂଶୀଦାର ହୁଏ ନାହିଁ।

## ମୂଖ୍ୟ ବୈଶିଷ୍ଟ୍ୟ

- ଇନଟ୍ରୁସିଭ୍ ୱେଟ୍ ଚେନ୍: `LinkNode` 16 ବାଇଟ୍ ଅକ୍ତିଆର କରେ, ପୂର୍ବ ଏବଂ ପର ପଏଣ୍ଟର୍ ଏବଂ ସ୍ଥିର ଅଫସେଟ୍ ଦ୍ୱାରା ଅବସ୍ଥିତ; ଲିଙ୍କଡ୍ ଲିଷ୍ଟ ଉପାଦାନଗୁଡ଼ିକୁ ଧାରଣ କରେ ନାହିଁ, `DrainGuard` ସେଣ୍ଟିନେଲ ବ୍ୟବହାର କରି ପୁନଃ-ପ୍ରବେଶ ସୁରକ୍ଷିତ ଫିଫୋ ନିଷ୍କାସନ କାର୍ଯ୍ୟକାରୀ କରେ, କଲବ୍ୟାକ୍ ସେଣ୍ଟିନେଲ ପରେ ଧାଡ଼ିରେ ଯୋଡ଼ାଯାଇପାରେ।
- ଇନ୍-ଫ୍ଲାଇଟ୍ ସ୍ଲଟ୍: `InFlightSlot` ଠିକ୍ 64 ବାଇଟ୍, `SlotCtx` ଅଫସେଟ୍ 0 ରେ ଅବସ୍ଥିତ, ପ୍ଲାଟଫର୍ମ ଓଭରଲେ ଗଠନ ସ୍ଲଟ୍ ଠିକଣାକୁ ସିଧାସଳଖ କର୍ନେଲକୁ ଦେଇପାରେ।
- ଅନାଥ ପେଲୋଡ୍: ବାତିଲ୍ ସମୟରେ ଆକାର 24 ବାଇଟ୍ ରୁ ଅଧିକ ନଥାଏ ଏବଂ ଆଲାଇନମେଣ୍ଟ 8 ବାଇଟ୍ ରୁ ଅଧିକ ନଥାଏ ଏହିପରି ପେଲୋଡ୍ ଇନଲାଇନ୍ ଭାବରେ ସଂରକ୍ଷିତ ହୁଏ, ଅନ୍ୟ ପେଲୋଡଗୁଡ଼ିକ ବକ୍ସ ହୋଇଥାଏ; ଉଭୟ ସମ୍ପୂର୍ଣ୍ଣ ଆସିବା ସମୟରେ ହିଁ ମୁକ୍ତ ହୁଏ, ଡିଷ୍ଟ୍ରକ୍ଟର ତଥାପି ମାଲିକ କୋରରେ ରହେ।
- ପୃଷ୍ଠା ସ୍ଲାବ୍: ପ୍ରତ୍ୟେକ ପୃଷ୍ଠା 4KB, 64 ଟି ସ୍ଲଟ୍ ଧାରଣ କରେ, ଦୁଇ-ସ୍ତରୀୟ `u64` ବିଟମ୍ୟାପ୍ ପ୍ରତ୍ୟେକଟି ଗୋଟିଏ `trailing_zeros` ବ୍ୟବହାର କରି ଖାଲି ପୃଷ୍ଠା ଏବଂ ଖାଲି ସ୍ଲଟ୍ ଖୋଜେ।
- ଆଡାପ୍ଟିଭ୍ ପୁନଃପ୍ରାପ୍ତି: `PagedSlab::reclaim_idle` ପୂର୍ଣ୍ଣସଂଖ୍ୟା EWMA ବ୍ୟବହାର କରି ସକ୍ରିୟ ସ୍ଲଟ୍ ସଂଖ୍ୟା ଆକଳନ କରେ, କେବଳ ସମ୍ପୂର୍ଣ୍ଣ ମାସ୍କ ଥିବା ପୃଷ୍ଠାଗୁଡ଼ିକୁ ମୁକ୍ତ କରେ।
- ABA ପ୍ରତିରୋଧ: ପୁନଃପ୍ରାପ୍ତ ପୃଷ୍ଠାର ସର୍ବାଧିକ ଜେନେରେସନ୍ ମୋନୋଟୋନିକ୍ `gen_floor` କୁ ଉଠାଏ, ନୂଆ ପୃଷ୍ଠା ଅଧିକ ଜେନେରେସନ୍ ରୁ ଆରମ୍ଭ ହୁଏ, ବିଳମ୍ବିତ ସମାପ୍ତି ପୁନଃବ୍ୟବହୃତ ସ୍ଲଟକୁ ହିଟ୍ କରେ ନାହିଁ।
- ପ୍ରସ୍ତୁତ କ୍ୟାଚ୍: `ReadySlot` 48 ବାଇଟ୍ ରୁ ଅଧିକ ନୁହେଁ, `ReadyMask`, ପଠନୀୟ ବାଇଟ୍ ସଂଖ୍ୟା ଏବଂ ପଠନ ଓ ଲେଖନ ଉଭୟ ପାର୍ଶ୍ୱର ୱେକର୍ ସଂରକ୍ଷଣ କରେ; ସେଗମେଣ୍ଟ ପୁନଃପ୍ରାପ୍ତି ସମାନ ଭାବରେ ସମସ୍ତ ସ୍ଲଟ୍ ଖାଲି ହେବା ଆବଶ୍ୟକ କରେ।
- ଏକକ ତୁଳନା ଦ୍ୱାରା ଜୀବନ୍ତ ନିର୍ଣ୍ଣୟ: ସ୍ଲଟ୍ ଜେନେରେସନ୍କୁ 64-ବିଟ୍ ଶବ୍ଦର ନିମ୍ନ 32 ବିଟରେ ଅବିକଳ ଭାବରେ ରଖେ, ସର୍ବୋଚ୍ଚ ବିଟ୍ ଖାଲି ଚିହ୍ନ ଭାବରେ ଛାଡ଼ିଦିଏ; `GEN_MAX` ରୁ ଅଧିକ କି ପ୍ରଥମେ ପ୍ରତ୍ୟାଖ୍ୟାନ କରାଯାଏ, ଗୋଟିଏ ତୁଳନା ଦ୍ୱାରା ଜୀବନ୍ତ କି ନାହିଁ ନିର୍ଣ୍ଣୟ କରାଯାଇପାରେ, ଖାଲି ସ୍ଲଟ୍, ଅବସରପ୍ରାପ୍ତ ସ୍ଲଟ୍ ଏବଂ ଖାଲି ଡିରେକ୍ଟରୀ ଏଣ୍ଟ୍ରି କୌଣସି କି ସହିତ ମେଳ ଖାଏ ନାହିଁ, ବିଳମ୍ବିତ ଇଭେଣ୍ଟ ଏବଂ ନକଲି କି ପ୍ରବେଶ କରିପାରିବ ନାହିଁ।
- ସର୍ବଶେଷ ସ୍ଲଟ୍ କ୍ୟାଚ୍: ସର୍ବଶେଷ ବିତରିତ କିମ୍ବା ମୁକ୍ତ ହୋଇଥିବା ସ୍ଲଟ୍ ଠିକଣା ଏବଂ କି ସହିତ ଟେବୁଲରେ ରହେ, ଏହାର ପଞ୍ଜିକରଣ ଏବଂ ଅପଞ୍ଜିକରଣ ଡିରେକ୍ଟରୀ ପଢ଼େ ନାହିଁ, ବିଟମ୍ୟାପ୍ ସ୍ପର୍ଶ କରେ ନାହିଁ; ସଂଯୋଗ ବନ୍ଦ କରିବା ସମୟରେ ସଂଯୋଗ ଗ୍ରହଣ ସମୟରେ ପ୍ରିହିଟ୍ ହୋଇଥିବା ସେହି କ୍ୟାଚ୍ ଲାଇନକୁ ହିଁ ହିଟ୍ କରେ।
- ବାହ୍ୟ ନିର୍ଭରତା ନାହିଁ: କେବଳ ମାନକ ଲାଇବ୍ରେରୀ ଏବଂ `hio_trait` ର ଲେଆଉଟ୍ ଆସର୍ସନ୍ ବ୍ୟବହାର କରେ, ଲକ୍, ଆଟୋମିକ୍ କିମ୍ବା କ୍ରସ୍-କୋର ଅଂଶୀଦାର ପ୍ରକାର ଆଣେ ନାହିଁ।
- କମ୍ପାଇଲ୍-ଟାଇମ୍ ଲେଆଉଟ୍: ମୁଖ୍ୟ ଗଠନଗୁଡ଼ିକ `assert_size!` ଏବଂ `assert_align!` ଦ୍ୱାରା ବାଇଟ୍ ଆକାର ଏବଂ ଆଲାଇନମେଣ୍ଟ ସ୍ଥିର ହୋଇଥାଏ।

## ଫାଇଲ ଲେଆଉଟ୍

- `src/lib.rs`: ମଡ୍ୟୁଲ୍ ଏକ୍ସପୋର୍ଟ, ସର୍ବସାଧାରଣ ପ୍ରକାରଗୁଡ଼ିକ ସମସ୍ତେ crate ମୂଳରୁ ଆମଦାନୀ ହୁଏ।
- `src/list.rs`: `LinkNode`, `IntrusiveList` ଏବଂ `DrainGuard`।
- `src/slot.rs`: 64 ବାଇଟ୍ `InFlightSlot`, ଜେନେରେସନ୍ କି ଏବଂ ଅନାଥ ପେଲୋଡ୍ ପ୍ରସଙ୍ଗ।
- `src/paged.rs`: 4KB ପୃଷ୍ଠା, ଦୁଇ-ସ୍ତରୀୟ ବିଟମ୍ୟାପ୍ ଏବଂ ପୃଷ୍ଠା-ସ୍ତରୀୟ ପୁନଃପ୍ରାପ୍ତି।
- `src/ready.rs`: 48 ବାଇଟ୍ ମଧ୍ୟରେ ଥିବା ପ୍ରସ୍ତୁତ ସ୍ଲଟ୍, ସେଗମେଣ୍ଟ ଡିରେକ୍ଟରୀ ଏବଂ ପ୍ରସ୍ତୁତ କ୍ୟାଚ୍।
- `examples/slab_basic.rs`: ସମ୍ପୂର୍ଣ୍ଣ ଚଳାଯୋଗ୍ୟ ଡେମୋ।

## ବ୍ୟବହାର ଏବଂ ଇଣ୍ଟରଫେସ୍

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

ସମ୍ପୂର୍ଣ୍ଣ ଡେମୋ ପାଇଁ [examples/slab_basic.rs](../../examples/slab_basic.rs) ଦେଖନ୍ତୁ।

## ଇଣ୍ଟରଫେସ୍

### ଇନଟ୍ରୁସିଭ୍ ଲିଙ୍କଡ୍ ଲିଷ୍ଟ

`LinkTarget` ଏମ୍ବେଡ୍ ହୋଇଥିବା `LinkNode` ର ବାଇଟ୍ ଅଫସେଟ୍ `NODE_OFFSET` ନିର୍ଦ୍ଦେଶ କରେ; ମୂଲ୍ୟ ଥରେ ଶୃଙ୍ଖଳାରେ ପ୍ରବେଶ କଲେ ସ୍ଥିର ଠିକଣା ରଖିବା ଆବଶ୍ୟକ, ଡେମୋ `Box` ଏବଂ pin ବ୍ୟବହାର କରି ଏହା କରେ।

`IntrusiveList<T>` ଉପାଦାନଗୁଡ଼ିକୁ ଅଧିକାର କରେ ନାହିଁ, କେବଳ ନୋଡ୍ ପଏଣ୍ଟର ପୁନଃଲେଖା କରେ।

- `new` / `is_empty`: ଖାଲି ଶୃଙ୍ଖଳା ସୃଷ୍ଟି କରିବା ଏବଂ ଖାଲି କି ନାହିଁ ଯାଞ୍ଚ କରିବା।
- `push_back` / `push_front`: ପଛ କିମ୍ବା ଆଗରେ ଶୃଙ୍ଖଳାରେ ପ୍ରବେଶ, କଲର୍ ଲକ୍ଷ୍ୟ ସ୍ଥିର ଏବଂ ଅନ୍ୟ ଶୃଙ୍ଖଳାରେ ଲିଙ୍କ୍ ହୋଇନଥିବା ନିଶ୍ଚିତ କରେ।
- `peek_front` / `peek_back`: ଶୃଙ୍ଖଳାରୁ ବାହାର ନ କରି ଆଗ ଏବଂ ପଛ ଲକ୍ଷ୍ୟ ପଢ଼େ।
- `pop_front` / `pop_back`: ଶୃଙ୍ଖଳାରୁ ବାହାର କରି ଲକ୍ଷ୍ୟ ଫେରାଏ।
- `remove`: ସ୍ଥିର ସମୟରେ ନିର୍ଦ୍ଦିଷ୍ଟ ଲକ୍ଷ୍ୟ ବାହାର କରେ, ଶୃଙ୍ଖଳାରେ ନ ଥିଲେ `false` ଫେରାଏ।
- `detach_all`: ସ୍ଥିର ସମୟରେ ସମଗ୍ର ଶୃଙ୍ଖଳା ନେଇଯାଏ, ମୂଳ ଶୃଙ୍ଖଳା ଖାଲି ହୁଏ।
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: ସେଣ୍ଟିନେଲ ଶୃଙ୍ଖଳା ଶେଷରେ ଏହି ରାଉଣ୍ଡର ନିଷ୍କାସନ ସୀମା ଚିହ୍ନିତ କରେ, କେବଳ ସେଣ୍ଟିନେଲ ପୂର୍ବରୁ ଥିବା ଉପାଦାନଗୁଡ଼ିକୁ ପପ୍ କରେ।

`DrainGuard::new` ଶୃଙ୍ଖଳା ଶେଷରେ ସେଣ୍ଟିନେଲ ଲଗାଏ, `pop_next` କ୍ରମାନୁସାରେ ସେଣ୍ଟିନେଲ ପୂର୍ବରୁ ଥିବା ଉପାଦାନ ଫେରାଏ; ଗାର୍ଡ ଡିଷ୍ଟ୍ରକ୍ଟ ହେବା ସମୟରେ ସେଣ୍ଟିନେଲ ହଟାଏ। ନିଷ୍କାସନ ସମୟରେ କଲବ୍ୟାକ୍ କେବଳ `push_back` କିମ୍ବା `remove` କରିପାରେ, ନୂଆ ଉପାଦାନ ସେଣ୍ଟିନେଲ ପରେ ପଡ଼େ, ଏହି ରାଉଣ୍ଡକୁ ବଢ଼ାଏ ନାହିଁ।

### ଇନ୍-ଫ୍ଲାଇଟ୍ ସ୍ଲଟ୍

`SlotState` ର ମାନଗୁଡ଼ିକ ହେଉଛି `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` ଏବଂ `OrphanNotif`।

`InFlightSlot` ସ୍ଥିର 64 ବାଇଟ୍, ସ୍ଥିତି ଏବଂ ଅନାଥ ଚିହ୍ନ ସେହି ଏକ ବାଇଟରେ ସଙ୍କୁଚିତ ହୋଇଥାଏ।

- `new`: ନିର୍ଦ୍ଦିଷ୍ଟ ଜେନେରେସନ୍ର ଖାଲି ସ୍ଲଟ୍ ସୃଷ୍ଟି କରେ।
- `arm`: ସ୍ଲଟ୍ ଖାଲିରୁ `Submitted` କୁ ଯାଏ, କାର୍ଯ୍ୟ ପ୍ରକାର ଏବଂ ସହାୟକ ଚିହ୍ନ ରେକର୍ଡ କରେ।
- `register_waker` / `complete` / `complete_notif`: ୱେକର୍ ପଞ୍ଜିକରଣ, ସମାପ୍ତି ପ୍ରୟୋଗ; ଦୁଇ-ପର୍ଯ୍ୟାୟ କାର୍ଯ୍ୟ ପ୍ରଥମେ `PendingNotif` କୁ ଯାଏ, ଦ୍ୱିତୀୟ ପର୍ଯ୍ୟାୟ ସମାପ୍ତ ହେଲେ ୱେକ୍ କରେ।
- `take_result`: ସମାପ୍ତି ପରେ ଫଳାଫଳ କୋଡ୍ ଏବଂ ସମାପ୍ତି ଚିହ୍ନ ବାହାର କରେ।
- `abandon`: କାର୍ଯ୍ୟ ବାହିତ ହେଲେ ପେଲୋଡ୍ ହସ୍ତାନ୍ତର କରେ; ଆକାର 24 ବାଇଟ୍ ରୁ ଅଧିକ ନଥାଏ ଏବଂ ଆଲାଇନମେଣ୍ଟ 8 ବାଇଟ୍ ରୁ ଅଧିକ ନଥାଏ ଏହିପରି ପେଲୋଡ୍ ଇନଲାଇନ୍ ଭାବରେ ସଂରକ୍ଷିତ ହୁଏ, ଅନ୍ୟଗୁଡ଼ିକ ବକ୍ସ ହୋଇଥାଏ, ସମ୍ପୂର୍ଣ୍ଣ ଆସିବା ସମୟରେ ହିଁ ଡିଷ୍ଟ୍ରକ୍ଟ ହୁଏ, `true` ଫେରାଇଲେ ସ୍ଲଟ୍ ତୁରନ୍ତ ମୁକ୍ତ କରାଯାଇପାରିବ।
- `abandon_keep_ctx`: କର୍ନେଲ ତଥାପି ପ୍ରସଙ୍ଗ ଓଭରଲେ ଗଠନ ଧାରଣ କରିଥିବା ସମୟରେ କେବଳ ସ୍ଥିତି ବଦଳାଏ, ପେଲୋଡ୍ ଲେଖେ ନାହିଁ।
- `reset_free`: ସ୍ଲଟ୍ ଖାଲି କରେ ଏବଂ ଜେନେରେସନ୍ ଆଗେଇ ନିଏ; ଜେନେରେସନ୍ ସରିଗଲେ ପୁନଃବ୍ୟବହାର ଅକ୍ଷମ ବୋଲି ରିପୋର୍ଟ କରେ।
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: ସ୍ଥିତି, ଚିହ୍ନ ଏବଂ ଜେନେରେସନ୍ ପଢ଼େ।
- `ctx_raw_ptr` / `raw_ctx_ptr`: ପ୍ରସଙ୍ଗର ମୂଳ ଠିକଣା ପାଏ; `gen_raw` / `is_free_raw` ରେଫରେନ୍ସ ସୃଷ୍ଟି ନ କରି ଜେନେରେସନ୍ ଏବଂ ଖାଲି ସ୍ଥିତି ପଢ଼େ।

`SlotCtx` ହେଉଛି 32 ବାଇଟ୍ ୟୁନିୟନ, ଅଫସେଟ୍ 0 ସ୍ଲଟ୍ ଠିକଣା ସହିତ ମିଳିତ ହୁଏ।

- `empty` / `is_inline`: ଖାଲି ପ୍ରସଙ୍ଗ ସୃଷ୍ଟି କରେ, ପେଲୋଡ୍ ଇନଲାଇନ୍ ହୋଇପାରିବ କି ନାହିଁ ନିର୍ଣ୍ଣୟ କରେ।
- `raw_ptr`: ପ୍ଲାଟଫର୍ମକୁ ଦିଆଯାଉଥିବା ମୂଳ 32 ବାଇଟ୍ ଦୃଶ୍ୟ।
- `store_orphan` / `drop_orphan`: ଅନାଥ ପେଲୋଡ୍ ଲେଖେ ଏବଂ ଡିଷ୍ଟ୍ରକ୍ଟର ସ୍ଥାପନ କରେ, କିମ୍ବା ମାଲିକ କୋରରେ ମୁକ୍ତ କରେ।

`SlotKey` `idx` ଏବଂ `r#gen` ଦ୍ୱାରା ଗଠିତ, `encode` / `decode` 64-ବିଟ୍ ଶବ୍ଦ ଏବଂ କି ମଧ୍ୟରେ ରୂପାନ୍ତର କରେ। `CompleteAction` ହେଉଛି `None`, `Wake` ଏବଂ `ReleaseSlot`।

### ପୃଷ୍ଠା ସ୍ଲାବ୍

`PagedSlab` 4KB ପୃଷ୍ଠା ଦ୍ୱାରା 64 ଟି ଇନ୍-ଫ୍ଲାଇଟ୍ ସ୍ଲଟ୍ ପରିଚାଳନା କରେ, `SLOT_PER_PAGE` ପ୍ରତ୍ୟେକ ପୃଷ୍ଠାର ସ୍ଲଟ୍ ସଂଖ୍ୟା, `Page` ହେଉଛି ପୃଷ୍ଠା ଲେଆଉଟ୍ ପ୍ରକାର, କମ୍ପାଇଲ୍-ଟାଇମ୍ ଆସର୍ସନ୍ 4096 ବାଇଟ୍ ଏବଂ ଆଲାଇନମେଣ୍ଟ 4096।

- `new` / `with_min_keep_page`: ଟେବୁଲ୍ ସୃଷ୍ଟି କରେ, ଏବଂ ଅତି କମରେ ରଖିବାକୁ ଥିବା ପୃଷ୍ଠା ସଂଖ୍ୟା ସେଟ୍ କରେ।
- `alloc` / `free`: ଲୋଡ୍ ହୋଇଥିବା ସ୍ଲ�ଟ୍ ଆବଣ୍ଟନ କରେ ଏବଂ କି ଫେରାଏ, କିମ୍ବା କି ଅନୁସାରେ ମୁକ୍ତ କରେ; ଜେନେରେସନ୍ ସରିଯାଇଥିବା ସ୍ଲଟ୍ ଅବସର ନେଏ, ଆଉ ଖାଲି ବିଟମ୍ୟାପକୁ ଫେରେ ନାହିଁ।
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: କି ଅନୁସାରେ ମୂଳ ପଏଣ୍ଟର, ସେୟାର ଦୃଶ୍ୟ କିମ୍ବା ଏକ୍ସକ୍ଲୁସିଭ୍ ଦୃଶ୍ୟ ପାଏ; ମିଆଦ ପୁରୁଣା କି `None` ଫେରାଏ।
- `reclaim_idle`: ମୋନୋଟୋନିକ୍ ନାନୋସେକେଣ୍ଡ ଘଡ଼ି ଗ୍ରହଣ କରେ, EWMA ଲକ୍ଷ୍ୟ ଅନୁସାରେ ସମ୍ପୂର୍ଣ୍ଣ ଖାଲି ପୃଷ୍ଠା ମୁକ୍ତ କରେ ଏବଂ ପୃଷ୍ଠା ସଂଖ୍ୟା ଫେରାଏ।
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: ସକ୍ରିୟ ସ୍ଲଟ୍ ସଂଖ୍ୟା, ସକ୍ରିୟ ପୃଷ୍ଠା ସଂଖ୍ୟା, ଅକ୍ତିଆରିତ ବାଇଟ୍ ଏବଂ ନୂଆ ପୃଷ୍ଠା ଜେନେରେସନ୍ ଫ୍ଲୋର।

### ପ୍ରସ୍ତୁତ ଟେବୁଲ୍

`ReadyTable` 64 ସ୍ଲଟ୍ର ସେଗମେଣ୍ଟରେ ଡେସ୍କ୍ରିପ୍ଟର ସ୍ଥିତି ସଂରକ୍ଷଣ କରେ, `READY_PER_SEG` ପ୍ରତ୍ୟେକ ସେଗମେଣ୍ଟର ସ୍ଲଟ୍ ସଂଖ୍ୟା।

- `new` / `with_min_keep_seg`: ଟେବୁଲ୍ ସୃଷ୍ଟି କରେ, ଏବଂ ଅତି କମରେ ରଖିବାକୁ ଥିବା ସେଗମେଣ୍ଟ ସଂଖ୍ୟା ସେଟ୍ କରେ।
- `register` / `unregister`: ଡେସ୍କ୍ରିପ୍ଟର ପଞ୍ଜିକରଣ କରେ ଏବଂ `ReadyKey` ଫେରାଏ, କିମ୍ବା କି ଅନୁସାରେ ଅପଞ୍ଜିକରଣ କରେ ଏବଂ ଜେନେରେସନ୍ ଆଗେଇ ନିଏ; ସର୍ବଶେଷ ମୁକ୍ତ ହୋଇଥିବା ସ୍ଲଟ୍ ପ୍ରଥମେ ଦିଆଯାଏ, ଅବଶିଷ୍ଟ ପାଇଁ ସର୍ବନିମ୍ନ ଖାଲି ସ୍ଲଟ୍ ନିଆଯାଏ।
- `mark_ready`: ପ୍ରସ୍ତୁତ ବିଟ୍ ଏବଂ ପଠନୀୟ ବାଇଟ୍ ସୂଚନା ମିଶ୍ରଣ କରେ, ପଠନ ଓ ଲେଖନ ଉଭୟ ପାର୍ଶ୍ୱରେ ୱେକ୍ ହୋଇଥିବା ୱେକର୍ଗୁଡ଼ିକୁ ଫେରାଏ।
- `take_rd_hint` / `peek_rd_hint`: ପଠନୀୟ ବାଇଟ୍ ସୂଚନା ନେଇଯାଏ କିମ୍ବା ପଢ଼େ, ମିଆଦ ପୁରୁଣା କି `None` ଫେରାଏ।
- `poll_read` / `poll_write`: ପୂର୍ବରୁ ପ୍ରସ୍ତୁତ ଥିଲେ କ୍ୟାଚ୍ ମାସ୍କ ଫେରାଏ, ନଥିଲେ ବର୍ତ୍ତମାନର ୱେକର୍ ପଞ୍ଜିକରଣ କରେ ଏବଂ `Pending` ଫେରାଏ; ମିଆଦ ପୁରୁଣା କି `Ready(None)` ଫେରାଏ।
- `clear_ready`: ନିର୍ଦ୍ଦିଷ୍ଟ ପ୍ରସ୍ତୁତ ବିଟ୍ ହଟାଏ; ପଠନୀୟ ବିଟ୍ ସଫା କରିବା ସମୟରେ ବାଇଟ୍ ସୂଚନା ମଧ୍ୟ ତ୍ୟାଗ କରେ।
- `reclaim_idle`: ସମ୍ପୂର୍ଣ୍ଣ ଖାଲି ସେଗମେଣ୍ଟ ମୁକ୍ତ କରେ ଏବଂ ସେଗମେଣ୍ଟ ସଂଖ୍ୟା ଫେରାଏ, ଅବସରପ୍ରାପ୍ତ ସ୍ଲଟ୍ ଥିବା ସେଗମେଣ୍ଟ ରଖାଯାଏ।
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: ମୂଳ ପଏଣ୍ଟର ଏବଂ ସକ୍ରିୟ ପରିସଂଖ୍ୟାନ।

`ReadyMask` ହେଉଛି ବନ୍ଦ 4-ବିଟ୍ ସେଟ୍ (`u8` ରେ ସଂରକ୍ଷିତ), `EMPTY`, `READ`, `WRITE`, `EOF` ଏବଂ `ERR` ସ୍ଥିର ବିଟ୍; `from_raw` ଅଜ୍ଞାତ ବିଟ୍ ତ୍ୟାଗ କରେ, `raw`, `is_empty`, `has`, `has_any`, `union` ଏବଂ `without` ବିଟ୍ ଅପରେସନ୍ ପ୍ରଦାନ କରେ, ଅତିରିକ୍ତ ଭାବରେ `BitOr`, `BitOrAssign` ଏବଂ `BitAnd` କାର୍ଯ୍ୟକାରୀ କରେ।

`ReadyKey` `idx` ଏବଂ `r#gen` ଦ୍ୱାରା ଗଠିତ, `encode` / `decode` 64-ବିଟ୍ ଶବ୍ଦ ଏବଂ କି ମଧ୍ୟରେ ରୂପାନ୍ତର କରେ। ଜେନେରେସନ୍ `GEN_MAX` (2³¹ − 1) ରୁ ଅଧିକ ହୁଏ ନାହିଁ, ସର୍ବାଧିକ ପର୍ଯ୍ୟନ୍ତ ପହଞ୍ଚିଥିବା ସ୍ଲଟ୍ ଅବସର ନେବା ପରେ ଆଉ ଦିଆଯାଏ ନାହିଁ। `ReadySlot` `new`, `r#gen`, `rd_hint` ଏବଂ `ready_mask` ପ୍ରଦାନ କରେ।
