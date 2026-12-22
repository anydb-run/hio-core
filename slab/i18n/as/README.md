[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio ৰানটাইমৰ কম-মেমৰি মূল স্তৰ, একক-কৰ ইভেণ্ট লুপৰ বাবে তিনিটা গাঁথনি আগবঢ়ায়: ইনট্ৰুচিভ ৱেইট চেইন, পেজ-পৰিচালিত ইন-ফ্লাইট স্লট, আৰু ডেস্ক্ৰিপ্টৰৰ ৰেডি অৱস্থা কেশ্ব কৰা টেবুল।

কম্প্লিশ্যন-ধৰ্মী চিষ্টেম কলে ঘূৰাৰ আগলৈকে বাফাৰ আৰু প্লেটফৰ্ম গাঁথনি ধৰি ৰাখে, কিন্তু টাস্ক আগতেই বাতিল হ'ব পাৰে; শ্বিডিউলাৰে প্ৰথম-ইন-প্ৰথম-আউট ক্ৰমত ৱেকাৰবোৰ খালী কৰিব লাগে, আৰু কৰ্ণেলে মাত্ৰ এবাৰ ৰিপৰ্ট কৰা এজ ইভেণ্টবোৰ ব্যৱহাৰকাৰী পক্ষত ৰাখিব লাগে। তিনিওটা গাঁথনি একেটা কৰৰহে, থ্ৰেডৰ মাজত ভাগ কৰা নহয়।

## মূল বৈশিষ্ট্যসমূহ

- ইনট্ৰুচিভ ৱেইট চেইন: `LinkNode` য়ে 16 বাইট লয়, পিছৰ-আগৰ পইণ্টাৰ আৰু স্থিৰ অফচেটেৰে অৱস্থান নিৰ্ধাৰণ হয়; লিংকড লিষ্টে উপাদান ধৰি নৰাখে, `DrainGuard` য়ে চেণ্টিনেল ব্যৱহাৰ কৰি পুনঃপ্ৰৱেশ-সুৰক্ষিত ফাৰ্ষ্ট-ইন-ফাৰ্ষ্ট-আউট ড্ৰেইন কৰে, কলবেকবোৰে চেণ্টিনেলৰ পিছত terus enqueue কৰিব পাৰে।
- ইন-ফ্লাইট স্লট: `InFlightSlot` ঠিক 64 বাইট, `SlotCtx` অফচেট 0ত থাকে, প্লেটফৰ্ম ওভাৰলে গাঁথনিয়ে স্লটৰ ঠিকনা পোনপটীয়াকৈ কৰ্ণেলক দিব পাৰে।
- অৰ্ফান পেলোড: বাতিল কৰাৰ সময়ত 24 বাইটৰ ভিতৰ আৰু 8 বাইটৰ ভিতৰ এলাইনমেণ্টৰ পেলোড ইনলাইন সংৰক্ষিত হয়, বাকীবোৰ বক্স কৰা হয়; দুয়োটা সম্পূৰ্ণতা আহোঁতে‌হে মুকলি কৰা হয়, ডিষ্ট্ৰাক্টৰটো মালিক কৰতহে থাকে।
- পেজড্ স্লেব: প্ৰতিটো পেজ 4KB, 64টা স্লট ধাৰণ কৰে, দুস্তৰীয় `u64` বিটমেপে খালী পেজ আৰু খালী স্লট বিচাৰিবলৈ প্ৰত্যেকটোৰে এটা `trailing_zeros` ব্যৱহাৰ কৰে।
- অনুকূলনকাৰী পুনৰুদ্ধাৰ: `PagedSlab::reclaim_idle` এ অখণ্ড EWMA ব্যৱহাৰ কৰি সক্ৰিয় স্লটৰ সংখ্যা অনুমান কৰে, কেৱল মাস্ক সম্পূৰ্ণ ভৰা থকা পৃষ্ঠাহে মুকলি কৰে।
- ABA প্ৰতিৰোধ: পুনৰুদ্ধাৰ কৰা পেজৰ সৰ্বোচ্চ জেনেৰেশ্যই মনোটনিক `gen_floor` কৰি তোলে, নতুন পেজ অধিক ওখ জেনেৰেশ্যনৰ পৰা আৰম্ভ হয়, দেৰিকৈ অহা সম্পূৰ্ণতাই পুনৰ্ব্যৱহৃত স্লটত খুন্দা নাখায়।
- ৰেডি কেশ্ব: `ReadySlot` ৪৮ বাইটৰ অধিক নহয়, ই `ReadyMask`, পঢ়িব পৰা বাইটৰ সংখ্যা, আৰু পঢ়া-লিখা দুয়ো পক্ষৰ ৱেকাৰ সংৰক্ষণ কৰে; ছেগমেণ্ট পুনৰুদ্ধাৰতো স্লটবোৰ সম্পূৰ্ণ খালী হোৱা দৰকাৰ।
- এটা তুলনাৰে জীৱিত-থকা পৰীক্ষা: স্লটে জেনেৰেশ্যন যেনেদৰে আছে সেয়েদৰে ৬৪-বিট শব্দৰ নিম্ন ৩২ বিটত ৰাখে, সৰ্বোচ্চ বিট মুক্ত ফ্লেগ হিচাপে সংৰক্ষিত; `GEN_MAX` অতিক্ৰম কৰা কী আগতেই নাকচ কৰা হয়, এটা তুলনাৰেই জীৱিত-থকা নিৰ্ণয় হয়, মুক্ত স্লট, অৱসৰপ্ৰাপ্ত স্লট আৰু খালী ডাইৰেক্টৰী এণ্ট্ৰিয়ে কোনো কীৰ সৈতে নিমিলে, দেৰিকৈ অহা ইভেণ্ট আৰু জাল কী ভিতৰত সোমাব নোৱাৰে।
- শেহতীয়া স্লট কেশ্ব: শেহতীয়াকৈ প্ৰদান বা মুকলি কৰা স্লট ঠিকনা আৰু কীৰ সৈতে তালিকাখনতে থাকি যায়, ইয়াৰ পঞ্জীয়ন আৰু বাতিলকৰণে ডাইৰেক্টৰী নপঢ়ে, বিটমেপ নুচুৱে; সংযোগ বন্ধ কৰোঁতে ঠিক সংযোগ গ্ৰহণ কৰোঁতে ৱৰ্ম কৰা কেশ্ব লাইনটোতেই খুন্দা মাৰে।
- বাহ্যিক নিৰ্ভৰশীলতা নাই: কেৱল ষ্টেণ্ডাৰ্ড লাইব্ৰেৰী আৰু `hio_trait`ৰ লেৱাউট এছাৰশ্যন ব্যৱহাৰ কৰে, লক, এটমিক বা ক্ৰছ-কৰ শ্বেয়াৰ কৰা টাইপ আনিব না।
- কম্পাইল-সময় লেৱাউট: মূল গাঁথনিবোৰ `assert_size!` আৰু `assert_align!`ৰ দ্বাৰা নিৰ্দিষ্ট বাইট-আকাৰ আৰু এলাইনমেণ্টত লক কৰা হয়।

## ফাইল লেৱাউট

- `src/lib.rs`: মডিউল এক্সপৰ্ট, ৰাজহুৱা টাইপবোৰ crate মূলৰ পৰা ইম্পৰ্ট কৰা হয়।
- `src/list.rs`: `LinkNode`, `IntrusiveList` আৰু `DrainGuard`।
- `src/slot.rs`: 64 বাইট `InFlightSlot`, জেনেৰেশ্যন কী আৰু অৰ্ফান পেলোড কণ্টেক্সট।
- `src/paged.rs`: 4KB পৃষ্ঠা, দুস্তৰীয় বিটমেপ আৰু পৃষ্ঠা-পৰ্যায়ৰ পুনৰুদ্ধাৰ।
- `src/ready.rs`: 48 বাইটৰ ভিতৰৰ ৰেডি স্লট, ছেগমেণ্ট ডাইৰেক্টৰী আৰু ৰেডি কেশ্ব।
- `examples/slab_basic.rs`: সম্পূৰ্ণ চলনক্ষম ডেমো।

## ব্যৱহাৰ আৰু ইণ্টাৰফেচ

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

সম্পূৰ্ণ ডেমো [examples/slab_basic.rs](../../examples/slab_basic.rs)ত চাওক।

## ইণ্টাৰফেচ

### ইনট্ৰুচিভ লিংকড লিষ্ট

`LinkTarget` এ অন্তৰ্নিৱেশিত `LinkNode`ৰ বাইট অফচেট `NODE_OFFSET` নিৰ্দেশ কৰে; মান এটা লিংকত সোমোৱাৰ পিছত ইয়াৰ ঠিকনা স্থিৰ হৈ থাকিব লাগিব, ডেমোত `Box` আৰু pin ব্যৱহাৰ কৰি ইয়াক কৰা হৈছে।

`IntrusiveList<T>` এ উপাদানবোৰৰ মালিকী নৰাখে, কেৱল নোড পইণ্টাৰ সলনি কৰে।

- `new` / `is_empty`: খালী লিংক সৃষ্টি কৰা আৰু খালী নে নাই পৰীক্ষা কৰা।
- `push_back` / `push_front`: শেষত বা আৰম্ভণিতে লিংকত সুমুৱায়, কল কৰোঁতাই লক্ষ্য স্থিৰ আৰু অন্য লিংকত নথকা বুলি নিশ্চিত কৰিব লাগে।
- `peek_front` / `peek_back`: লিংকৰ পৰা নোকোৱাকৈ আৰম্ভণি আৰু শেষৰ লক্ষ্য পঢ়ে।
- `pop_front` / `pop_back`: লিংকৰ পৰা নিয়ে আৰু লক্ষ্য ঘূৰাই দিয়ে।
- `remove`: স্থিৰ সময়ত নিৰ্দিষ্ট লক্ষ্য আঁতৰায়, লিংকত নথকা অৱস্থাত `false` ঘূৰাই দিয়ে।
- `detach_all`: স্থিৰ সময়ত গোটেই লিংক লৈ যায়, মূল লিংক খালী কৰা হয়।
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: চেণ্টিনেলে লিংকৰ শেষত এই ৰাউণ্ডৰ ড্ৰেইনৰ সীমা চিহ্নিত কৰে, চেণ্টিনেলৰ আগৰ উপাদানবোৰহে পপ কৰা হয়।

`DrainGuard::new` এ লিংকৰ শেষত চেণ্টিনেল ওলোমাই, `pop_next` এ চেণ্টিনেলৰ আগৰ উপাদানবোৰ ক্ৰমে ঘূৰাই দিয়ে; গাৰ্ড ডিষ্ট্ৰাক্ট হওঁতে চেণ্টিনেল আঁতৰোৱা হয়। ড্ৰেইন চলি থকাৰ সময়ত কলবেকে কেৱল `push_back` বা `remove` কৰিব পাৰে, নতুন উপাদান চেণ্টিনেলৰ পিছত পৰে, এই ৰাউণ্ড দীঘল নকৰে।

### ইন-ফ্লাইট স্লট

`SlotState` হৈছে `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` আৰু `OrphanNotif`।

`InFlightSlot` নিৰ্দিষ্ট 64 বাইট, অৱস্থা আৰু অৰ্ফান চিহ্ন একে বাইটতে সংকুচিত কৰা হয়।

- `new`: নিৰ্দিষ্ট জেনেৰেশ্যনৰ এটা খালী স্লট সৃষ্টি কৰে।
- `arm`: স্লটে খালী অৱস্থাৰ পৰা `Submitted`ত প্ৰৱেশ কৰে, অপাৰেশ্যনৰ প্ৰকাৰ আৰু সহায়ক চিহ্ন ৰেকৰ্ড কৰে।
- `register_waker` / `complete` / `complete_notif`: ৱেকাৰ পঞ্জীয়ন কৰে, সম্পূৰ্ণতা প্ৰয়োগ কৰে; দুখণ্ডৰ অপাৰেশ্যন প্ৰথমে `PendingNotif`ত সোমায়, দ্বিতীয় খণ্ড সম্পূৰ্ণ হোৱাৰ পিছতহে ৱেক কৰে।
- `take_result`: সম্পূৰ্ণ হোৱাৰ পিছত ফলাফল ক'ড আৰু সম্পূৰ্ণতাৰ ফ্লেগ উলিয়ায়।
- `abandon`: টাস্ক পৰিত্যক্ত হ'লে পেলোড হস্তান্তৰ কৰে; 24 বাইটৰ ভিতৰ আৰু 8 বাইটৰ ভিতৰ এলাইনমেণ্টৰ পেলোড ইনলাইন ৰখা হয়, বাকীবোৰ বক্স কৰা হয়, সম্পূৰ্ণতা নহা‌লৈকে ডিষ্ট্ৰাক্ট নহয়, `true` ঘূৰালে স্লটটো তৎক্ষণাৎ মুকলি কৰিব পৰা যায়।
- `abandon_keep_ctx`: কৰ্ণেলে এতিয়াও কণ্টেক্সট ওভাৰলে গাঁথনি ধৰি ৰাখিলে কেৱল অৱস্থা সলনি কৰে, পেলোড নিলিখে।
- `reset_free`: স্লট খালী কৰে আৰু জেনেৰেশ্যন আগবঢ়ায়; জেনেৰেশ্যন শেষ হ'লে পুনৰ্ব্যৱহাৰ অযোগ্য বুলি জনায়।
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: অৱস্থা, চিহ্ন আৰু জেনেৰেশ্যন পঢ়ে।
- `ctx_raw_ptr` / `raw_ctx_ptr`: কণ্টেক্সটৰ কাঁচা ঠিকনা পায়; `gen_raw` / `is_free_raw` এ ৰেফাৰেন্স নগঠিকৈ জেনেৰেশ্যন আৰু খালী অৱস্থা পঢ়ে।

`SlotCtx` এটা 32 বাইটৰ ইউনিয়ন, ইয়াৰ অফচেট 0 স্লটৰ ঠিকনাত পৰে।

- `empty` / `is_inline`: খালী কণ্টেক্সট সৃষ্টি কৰে, পেলোড ইনলাইন হ'ব পৰা নে নাই নিৰ্ণয় কৰে।
- `raw_ptr`: প্লেটফৰ্মক দিয়াৰ বাবে কাঁচা 32-বাইট ভিউ।
- `store_orphan` / `drop_orphan`: অৰ্ফান পেলোড লিখে আৰু ডিষ্ট্ৰাক্টৰ ইনষ্টল কৰে, বা মালিক কৰত মুকলি কৰে।

`SlotKey` `idx` আৰু `r#gen`ৰে গঠিত, `encode` / `decode` এ 64-বিট শব্দ আৰু কীৰ মাজত ৰূপান্তৰ কৰে। `CompleteAction` হৈছে `None`, `Wake` আৰু `ReleaseSlot`।

### পেজড্ স্লেব

`PagedSlab` এ 4KB পৃষ্ঠাৰে 64টা ইন-ফ্লাইট স্লট পৰিচালনা কৰে, `SLOT_PER_PAGE` প্ৰতি পৃষ্ঠাৰ স্লট সংখ্যা, `Page` পৃষ্ঠা লেৱাউটৰ টাইপ, কম্পাইল-সময়ত 4096 বাইট আৰু 4096 এলাইনমেণ্ট বুলি এছাৰ্ট কৰা হয়।

- `new` / `with_min_keep_page`: তালিকা সৃষ্টি কৰে, আৰু নিম্নতম কিমান পৃষ্ঠা ৰাখিব লাগে নিৰ্ধাৰণ কৰে।
- `alloc` / `free`: লোড কৰা স্লট আবণ্টন কৰি কী ঘূৰাই দিয়ে, বা কীৰে মুকলি কৰে; জেনেৰেশ্যন শেষ হোৱা স্লট অৱসৰ লয়, আৰু খালী বিটমেপলৈ ঘূৰি নাহে।
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: কীৰে কাঁচা পইণ্টাৰ, শ্বেয়াৰড ভিউ বা এক্সক্লুচিভ ভিউ পায়; ম্যাদউত্তীৰ্ণ কীৰ বাবে `None` ঘূৰাই দিয়ে।
- `reclaim_idle`: মনোটনিক নেনোচেকেণ্ড ঘড়ী গ্ৰহণ কৰে, EWMA লক্ষ্য অনুসৰি সম্পূৰ্ণ খালী পৃষ্ঠা মুকলি কৰে আৰু পৃষ্ঠাৰ সংখ্যা ঘূৰাই দিয়ে।
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: সক্ৰিয় স্লটৰ সংখ্যা, সক্ৰিয় পৃষ্ঠাৰ সংখ্যা, ব্যৱহৃত বাইট আৰু নতুন পৃষ্ঠাৰ জেনেৰেশ্যনৰ আৰম্ভণি।

### ৰেডি টেবুল

`ReadyTable` এ 64 স্লটৰ ছেগমেণ্টত ডেস্ক্ৰিপ্টৰৰ অৱস্থা সংৰক্ষণ কৰে, `READY_PER_SEG` প্ৰতি ছেগমেণ্টৰ স্লট সংখ্যা।

- `new` / `with_min_keep_seg`: টেবুল সৃষ্টি কৰে, আৰু নিম্নতম কিমান ছেগমেণ্ট ৰাখিব লাগে নিৰ্ধাৰণ কৰে।
- `register` / `unregister`: ডেস্ক্ৰিপ্টৰ পঞ্জীয়ন কৰি `ReadyKey` ঘূৰাই দিয়ে, বা কীৰে বাতিল কৰি জেনেৰেশ্যন আগবঢ়ায়; শেহতীয়াকৈ মুকলি কৰা স্লট আগতে প্ৰদান কৰা হয়, বাকীবোৰৰ বাবে সৰ্বনিম্ন খালী স্লট লোৱা হয়।
- `mark_ready`: ৰেডি বিট আৰু পঢ়িব পৰা বাইটৰ সংকেত একত্ৰিত কৰে, পঢ়া-লিখা দুয়ো পক্ষৰ ৱেক হোৱা ৱেকাৰবোৰ ঘূৰাই দিয়ে।
- `take_rd_hint` / `peek_rd_hint`: পঢ়িব পৰা বাইটৰ সংকেত লৈ যায় বা পঢ়ে, ম্যাদউত্তীৰ্ণ কীৰ বাবে `None` ঘূৰাই দিয়ে।
- `poll_read` / `poll_write`: ইতিমধ্যে ৰেডি হ'লে কেশ্বড্ মাস্ক ঘূৰাই দিয়ে, নহ'লে বৰ্তমান ৱেকাৰ পঞ্জীয়ন কৰি `Pending` ঘূৰাই দিয়ে; ম্যাদউত্তীৰ্ণ কীৰ বাবে `Ready(None)` ঘূৰাই দিয়ে।
- `clear_ready`: নিৰ্দিষ্ট ৰেডি বিট আঁতৰায়; পঢ়িব পৰা বিট পৰিষ্কাৰ কৰোঁতে বাইটৰ সংকেতো একে সময়তে এৰি দিয়ে।
- `reclaim_idle`: সম্পূৰ্ণ খালী ছেগমেণ্ট মুকলি কৰে আৰু ছেগমেণ্টৰ সংখ্যা ঘূৰাই দিয়ে, অৱসৰপ্ৰাপ্ত স্লট থকা ছেগমেণ্ট ৰখা হয়।
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: কাঁচা পইণ্টাৰ আৰু সক্ৰিয় পৰিসংখ্যা।

`ReadyMask` এট। Need correct.

`ReadyKey` `idx` আৰু `r#gen`ৰে গঠিত, `encode` / `decode` এ 64-বিট শব্দ আৰু কীৰ মাজত ৰূপান্তৰ কৰে। জেনেৰেশ্যন `GEN_MAX` (2³¹ − 1) তকৈ বেছি নহয়, ওপৰৰ সীমাত পোৱা স্লট অৱসৰ লোৱাৰ পিছত আৰু প্ৰদান কৰা নহয়। `ReadySlot` এ `new`, `r#gen`, `rd_hint` আৰু `ready_mask` আগবঢ়ায়।
