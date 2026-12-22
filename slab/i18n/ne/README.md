[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio रन्टाइमको कम-मेमोरी बेस तह, जुन एकल-कोर इभेन्ट लुपका लागि तीनवटा संरचना प्रदान गर्छ: इनट्रुसिभ वेइटेइंग चेन, पेज-प्रबन्धित इन-फ्लाइट स्लट, र डिस्क्रिप्टर रेडी स्टेट क्यास गर्ने तालिका।

कम्प्लिजन-टाइप सिस्टम कलहरू फर्कनु अघिसम्म बफर र प्लेटफर्म स्ट्रक्चरहरू थाम्दै रहन्छन्, तर टास्क पहिले नै रद्द हुन सक्छ; शेड्युलरले FIFO क्रममा वेकरहरू खाली गर्नुपर्छ, र कर्नेलले एकपटक मात्र रिपोर्ट गर्ने एज इभेन्टहरू युजर-साइडमा राख्नुपर्छ। ती तीनवटै स्ट्रक्चर एउटै कोरसँग मात्र सम्बन्धित हुन्, थ्रेडहरूबीच साझा हुँदैनन्।

## मुख्य विशेषताहरू

- इनट्रुसिभ वेइटेइंग चेन: `LinkNode` १६ ब्याइटको, फ्रन्ट-ब्याक पोइन्टर र फिक्स्ड ऑफसेटद्वारा इडेन्टिफाइ गरिन्छ; लिस्टले एलिमेन्टहरू समातँदैन, `DrainGuard` ले सेंटिनलद्वारा रि-इन्टर एन्स-सेक्यर FIFO ड्रेन गर्छ, कलब्याकले सेंटिनल पछि थपिंदा जारी राख्न सक्छ।
- इन-फ्लाइट स्लट: `InFlightSlot` ठ्याक्कै ६४ ब्याइटको, `SlotCtx` offset ० मा अवस्थित, प्लेटफर्म ओभरराइड स्ट्रक्चरले स्लट ठेगाना सिधै कर्नेलमा दिउन सक्छ।
- ओर्फन पेइलोड: क्यान्सल हुँदा २४ ब्याइटभन्दा कम साइज र ८ ब्याइटभन्दा कम एलाइनमेन्ट भएका पेइलोड इनलाइन राखिन्छ, बाँकी पेइलोड बक्स गरिन्छ; दुवैकै डेस्ट्रक्टन कम्प्लेसन आउँदा मात्र हुन्छ, डेस्ट्रक्टन अझै ओनर कोरमै रहन्छ।
- पेजिङ स्ल्याब: प्रति-पेज ४KB, ६४ वटा स्लट धान्छ, दुई-स्तरीय `u64` बिटम्यापले `trailing_zeros` एकपटक प्रयोग गरेर खाली पेज र खाली स्लट खोज्छ।
- एडप्टिभ रिक्लेम: `PagedSlab::reclaim_idle` ले इन्टिजर EWMA ले सक्रिय स्लट संख्या अनुमान गर्छ, केवल मास्क पूर्ण भरिएको पेजहरू रिक्लेम गर्छ।
- ABA रक्षा: रिक्लेम गरिएको पेजको अधिकतम जनरेसनले मोनोटोनिक `gen_floor` उँढो सर्छ, नयाँ पेज उच्च जनरेसनबाट सुरु हुन्छ, ढिला आउने कम्प्लेसनले पुनः-प्रयोग स्लटमा लाग्दैन।
- रेडी क्यास: `ReadySlot` ४८ ब्याइटभन्दा बढी होइन, `ReadyMask`, रिडेबल ब्याइट संख्या र रिड/राइट दुवै पक्षका वेकरहरू राख्छ; सेगमेन्ट रिक्लेमले पनि स्लट पूर्ण खाली हुनुपर्छ।
- एक-तुलना सर्भिभल जजमेन्ट: स्लटले जनरेसनलाई ६४-बिट वर्डको तल्लो ३२ बिटमा राख्छ, अन्तिम बिट फ्रि मार्करका लागि राखिन्छ; `GEN_MAX` भन्दा बढी कि काय पहिले नै अस्वीकार हुन्छ, एकपटक तुलनाले सर्भिभल निर्धारण गर्न सकिन्छ, फ्रि स्लट, रिटायर गरिएको स्लट र खाली डायरेक्टरी एन्ट्री कुनै पनि कि कासँग मेल खान्दैनन्, ढिला इभेन्ट र झूटा कि का आउन सक्दैनन्।
- रिसेन्ट स्लट क्यास: हालै डेलिभर वा फ्रि गरिएको स्लट आफ्नो ठेगाना र कि कासँगै तालिकामा रहन्छ, यसको रेजिस्ट्रेसन र अनरेजिस्ट्रेसन डायरेक्टरी पढ्दैन, बिटम्याप छुँदैन; कनेक्सन बन्द गर्दा ठिक उही क्यास लाइन हिट हुन्छ जुन कनेक्सन स्वीकार गर्दा प्री-हिट भएको थियो।
- बाहिरी निर्भरता छैन: केवल स्टान्डर्ड लाइब्रेरी र `hio_trait` को लेआउट एसर्शन प्रयोग गर्छ, लक, एटमिक वा क्रस-कोर साझा टाइप प्रविष्ट गर्दैन।
- कम्पाइल-टाइम लेआउट: मुख्य स्ट्रक्चरहरू `assert_size!` र `assert_align!` ले ब्याइट साइज र एलाइनमेन्ट फिक्स गर्छ।

## फाइल लेआउट

- `src/lib.rs`: मोड्युल एक्सपोर्ट, पब्लिक टाइपहरू crate root बाट import गरिन्छन्।
- `src/list.rs`: `LinkNode`, `IntrusiveList` र `DrainGuard`।
- `src/slot.rs`: ६४ ब्याइट `InFlightSlot`, जनरेसन कि र ओर्फन पेइलोड कन्टेक्स्ट।
- `src/paged.rs`: ४KB पेज, दुई-स्तरीय बिटम्याप र पेज-स्तरीय रिक्लेम।
- `src/ready.rs`: ४८ ब्याइटभन्दा भित्रको रेडी स्लट, सेगमेन्ट डायरेक्टरी र रेडी क्यास।
- `examples/slab_basic.rs`: पूर्ण चलाउन सकिने डेमो।

## प्रयोग र इन्टरफेस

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

पूर्ण डेमो [examples/slab_basic.rs](../../examples/slab_basic.rs) मा हेर्नुहोस्।

## इन्टरफेस

### इनट्रुसिभ लिस्ट

`LinkTarget` ले भित्रको `LinkNode` को ब्याइट offset `NODE_OFFSET` जनाउँछ; मान लिस्टमा राखिएपछि फिक्स्ड ठेगाना राख्नुपर्छ, डेमोले `Box` पिन गरेर यो गर्छ।

`IntrusiveList<T>` एलिमेन्टहरूमाथी हुँदैन, केवल नोड पोइन्टरहरू परिमार्जन गर्छ।

- `new` / `is_empty`: खाली लिस्ट सिर्जना र खाली जाँच।
- `push_back` / `push_front`: पछाडि वा अगाडि लिस्टमा राख्नु, कल्याकलरले लक्ष्य स्थिर र अरू लिस्टमा राखेको छैन भनी पक्का गर्छ।
- `peek_front` / `peek_back`: प्रथम र अन्तिम लक्ष्य पढ्नु तर लिस्टबाट निकाल्दैन।
- `pop_front` / `pop_back`: लिस्टबाट निकालेर लक्ष्य फर्काउनु।
- `remove`: स्थिर समयमा निर्दिष्ट लक्ष्य हटाउनु, लिस्टमा नभएमा `false` फर्काउनु।
- `detach_all`: स्थिर समयमा सम्पूर्ण लिस्ट लिनु, पुरानो लिस्ट खाली हुन्छ।
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: सेंटिनलले लिस्टको अन्त्यमा यसपल्टको ड्रेन सीमा चिन्ह लगाउँछ, सेंटिनल अगाडिका एलिमेन्टहरू मात्र pop गरिन्छ।

`DrainGuard::new` ले लिस्टको अन्त्यमा सेंटिनल राख्छ, `pop_next` ले सेंटिनल अगाडिका एलिमेन्टहरू क्रमशः फर्काउँछ; गार्ड डिस्ट्रक्ट हुँदा सेंटिनल हटाइन्छ। ड्रेन अवधिमा कलब्याकले `push_back` वा `remove` मात्र गर्न सक्छ, नयाँ एलिमेन्ट सेंटिनल पछि राखिन्छ, यसपल्टको ड्रेन लम्बो हुँदैन।

### इन-फ्लाइट स्लट

`SlotState` को मूल्यहरू: `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` र `OrphanNotif`।

`InFlightSlot` फिक्स्ड ६४ ब्याइट, स्टेट र ओर्फन मार्कर एउटै ब्याइटमा राखिन्छ।

- `new`: निर्दिष्ट जनरेसनसहितको फ्रि स्लट सिर्जना।
- `arm`: स्लट फ्रिबाट `Submitted` मा जान्छ, अपरेशन टाइप र एक्सिस्टिउ मार्कर रेकर्ड गर्छ।
- `register_waker` / `complete` / `complete_notif`: वेकर रेजिस्टर, कम्प्लेसन लागू; दुई-चरण अपरेशन पहिले `PendingNotif` मा जान्छ, दोस्रो चरण पूरा भएपछि वेक गर्छ।
- `take_result`: कम्प्लेसन पछि रिजल्ट कोड र कम्प्लिजन फ्ल्याग लिनु।
- `abandon`: टास्क फिँदा पेइलोड हस्तान्तरण; २४ ब्याइटभन्दा कम साइज र ८ ब्याइटभन्दा कम एलाइनमेन्ट भएका पेइलोड इनलाइन राखिन्छ, बाँकी बक्स गरिन्छ, कम्प्लेसन आउँदा मात्र डेस्ट्रक्टन हुन्छ, `true` फर्काउँदा स्लट तत्काल फ्रि गर्न सकिन्छ भन्ने हुन्छ।
- `abandon_keep_ctx`: कर्नेलले अझै कन्टेक्स्ट ओभरराइड स्ट्रक्चर थामेको अवस्थामा केवल स्टेट परिवर्तन गर्छ, पेइलोड लेख्दैन।
- `reset_free`: स्लट खाली गरी जनरेसन अगाडि बढाउनु; जनरेसन सकिन पुगेमा पुनःप्रयोग गर्न नमिल्ने भनी रिपोर्ट।
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: स्टेट, मार्कर र जनरेसन पढ्नु।
- `ctx_raw_ptr` / `raw_ctx_ptr`: कन्टेक्स्ट raw ठेगाना लिनु; `gen_raw` / `is_free_raw` ले रेफरन्स बनाउन नपरी जनरेसन र फ्रि स्टेट पढ्छन्।

`SlotCtx` ३२ ब्याइट यूनियन हो, offset ० स्लट ठेगानासँग मेल खान्छ।

- `empty` / `is_inline`: खाली कन्टेक्स्ट सिर्जना, पेइलोड इनलाइन हुन सक्छ कि होइन जाँच।
- `raw_ptr`: प्लेटफर्मलाई दिने raw ३२ ब्याइट भ्यु।
- `store_orphan` / `drop_orphan`: ओर्फन पेइलोड लेख्दै डेस्ट्रक्टर इन्स्टाल गर्नु, वा ओनर कोरमा फ्रि गर्नु।

`SlotKey` `idx` र `r#gen` बाट बनिरहेको, `encode` / `decode` ले ६४-बिट वर्ड र कि काबीच रूपान्तरण गर्छ। `CompleteAction` को मूल्यहरू: `None`, `Wake` र `ReleaseSlot`।

### पेजिङ स्ल्याब

`PagedSlab` ले ४KB पेजबाट ६४ वटा इन-फ्लाइट स्लट प्रबन्धन गर्छ, `SLOT_PER_PAGE` प्रति-पेज स्लट संख्या, `Page` पेज लेआउट टाइप हो, कम्पाइल-टाइम एसर्शन ४०९६ ब्याइट र ४०९६ एलाइनमेन्ट।

- `new` / `with_min_keep_page`: तालिका सिर्जना, र न्यूनतम राखिने पेज संख्या निर्धारण।
- `alloc` / `free`: लोडेड स्लट अलक गर्दै कि का फर्काउनु, वा कि काद्वारा फ्रि गर्नु; जनरेसन सकिन पुगेका स्लट रिटायर हुन्छन्, फ्रि बिटम्यापमा फर्कँदैनन्।
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: कि काद्वारा raw प्याटिटर, साझा भ्यु वा एकल भ्यु लिनु; स्टल कि का `None` फर्काउँछ।
- `reclaim_idle`: मोनोटोनिक नानोसेकेन्ड क्लोक गिने, EWMA लक्ष्यअनुसार पूर्ण खाली पेज रिक्लेम गर्दै पेज संख्या फर्काउनु।
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: सक्रिय स्लट संख्या, सक्रिय पेज संख्या, प्रयोग गरिएका ब्याइट र नयाँ पेज जनरेसन सुरुवात।

### रेडी तालिका

`ReadyTable` ले ६४ स्लटका सेगमेन्टमा डिस्क्रिप्टर स्टेट राख्छ, `READY_PER_SEG` प्रति-सेगमेन्ट स्लट संख्या।

- `new` / `with_min_keep_seg`: तालिका सिर्जना, र न्यूनतम राखिने सेगमेन्ट संख्या निर्धारण।
- `register` / `unregister`: डिस्क्रिप्टर रेजिस्टर गर्दै `ReadyKey` फर्काउनु, वा कि काद्वारा अनरेजिस्टर गर्दै जनरेसन अगाडि बढाउनु; हालै फ्रि गरिएको स्लट प्राथमिकतापूर्वक डेलिभर हुन्छ, बाँकी सबैभन्दा तल्लो फ्रि स्लट लिइन्छ।
- `mark_ready`: रेडी बिट र रिडेबल ब्याइट हिन्ट मर्ज गर्दै, रिड/राइट दुवै पक्षका वेक गरिएका वेकरहरू फर्काउनु।
- `take_rd_hint` / `peek_rd_hint`: रिडेबल ब्याइट हिन्ट लिनु वा पढ्नु, स्टल कि का `None` फर्काउँछ।
- `poll_read` / `poll_write`: तयार भइसकेको भए क्यास मास्क फर्काउनु, अन्यथा चालीको वेकर रेजिस्टर गर्दै `Pending` फर्काउनु; स्टल कि का `Ready(None)` फर्काउँछ।
- `clear_ready`: निर्दिष्ट रेडी बिट हटाउनु; रिडेबल बिट हट्दा ब्याइट हिन्ट पनि फिँटिन्छ।
- `reclaim_idle`: पूर्ण खाली सेगमेन्ट फ्रि गर्दै सेगमेन्ट संख्या फर्काउनु, रिटायर स्लट भएका सेगमेन्ट राखिन्छन्।
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: raw प्याटिटर र सक्रिय तथ्याङ्क।

`ReadyMask` बन्द ४-बिट सेट हो (`u8` मा राखिन्छ), `EMPTY`, `READ`, `WRITE`, `EOF` र `ERR` फिक्स्ड बिटहरू हुन्; `from_raw` ले अज्ञात बिटहरू फिँटाउँछ, `raw`, `is_empty`, `has`, `has_any`, `union` र `without` ले बिट अपरेशन प्रदान गर्छन्, थप `BitOr`, `BitOrAssign` र `BitAnd` implement गरिएको छ।

`ReadyKey` `idx` र `r#gen` बाट बनिरहेको, `encode` / `decode` ले ६४-बिट वर्ड र कि काबीच रूपान्तरण गर्छ। जनरेसन `GEN_MAX` (2³¹ − 1) भन्दा बढी हुँदैन, छुट्ट्दा पुगेका स्लट रिटायर भएपछि अगाडि डेलिभर हुँदैनन्। `ReadySlot` ले `new`, `r#gen`, `rd_hint` र `ready_mask` प्रदान गर्छ।
