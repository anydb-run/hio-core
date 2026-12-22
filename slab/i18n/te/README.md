[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio రన్‌టైమ్ యొక్క తక్కువ మెమరీ పునాది పొర, ఒకే కోర్ ఈవెంట్ లూప్ కోసం మూడు నిర్మాణాలను అందిస్తుంది: ఇంట్రూసివ్ వెయిట్ చైన్, పేజీలుగా నిర్వహించబడే ఇన్-ఫ్లైట్ స్లాట్లు, మరియు డెస్క్రిప్టర్ రెడీ స్థితిని క్యాష్ చేసే టేబుల్.

కంప్లీషన్-ఆధారిత సిస్టమ్ కాల్స్ తిరిగి రాకముందు బఫర్ మరియు ప్లాట్‌ఫారమ్ నిర్మాణాన్ని పట్టుకుని ఉంటాయి, కానీ టాస్క్ ముందే రద్దు కావచ్చు; షెడ్యూలర్ ఇంకా FIFO క్రమంలో వేకర్లను ఖాళీ చేయాలి, మరియు కెర్నల్ ఒకేసారి నివేదించే ఎడ్జ్ ఈవెంట్లను యూజర్ వైపే ఉంచాలి. మూడు నిర్మాణాలు ఒకే కోర్కు మాత్రమే చెందుతాయి, థ్రెడ్ల మధ్య పంచుకోబడవు.

## ముఖ్య లక్షణాలు

- ఇంట్రూసివ్ వెయిట్ చైన్: `LinkNode` 16 బైట్లను ఆక్రమిస్తుంది, ముందు/వెనుక పాయింటర్లు మరియు స్థిర ఆఫ్‌సెట్ ద్వారా స్థానం నిర్ణయించబడుతుంది; లింక్డ్ లిస్ట్ ఎలిమెంట్లను కలిగి ఉండదు, `DrainGuard` సెంటినెల్‌తో రీఎంట్రెన్సీ-సురక్షితమైన FIFO డ్రైనింగ్‌ను అమలు చేస్తుంది, కాల్‌బ్యాక్‌లు సెంటినెల్ తర్వాత కూడా ఎన్‌క్యూ కొనసాగించవచ్చు.
- ఇన్-ఫ్లైట్ స్లాట్: `InFlightSlot` సరిగ్గా 64 బైట్లు, `SlotCtx` ఆఫ్‌సెట్ 0 వద్ద ఉంటుంది, ప్లాట్‌ఫారమ్ ఓవర్‌లే నిర్మాణం స్లాట్ చిరునామాను నేరుగా కెర్నల్‌కు అప్పగించగలదు.
- ఆర్ఫన్ పేలోడ్: రద్దు సమయంలో పరిమాణం 24 బైట్లను మించని మరియు అలైన్‌మెంట్ 8 బైట్లను మించని పేలోడ్ ఇన్‌లైన్‌గా నిల్వ చేయబడుతుంది, మిగిలిన పేలోడ్‌లు బాక్స్ చేయబడతాయి; రెండూ కూడా కంప్లీషన్ వచ్చినప్పుడే విడుదల అవుతాయి, డిస్ట్రక్టర్ ఇప్పటికీ యజమాని కోర్‌లోనే ఉంటుంది.
- పేజీడ్ స్లాబ్: ప్రతి పేజీ 4KB, 64 స్లాట్లను కలిగి ఉంటుంది; రెండు స్థాయిల `u64` బిట్‌మ్యాప్‌లు ఖాళీ పేజీ మరియు ఖాళీ స్లాట్‌ను కనుగొనడానికి ఒక్కోసారి `trailing_zeros`ను ఉపయోగిస్తాయి.
- అడాప్టివ్ రీక్లెయిమ్: `PagedSlab::reclaim_idle` పూర్ణాంక EWMAతో యాక్టివ్ స్లాట్ల సంఖ్యను అంచనా వేస్తుంది, మాస్క్ పూర్తిగా నిండిన పేజీలను మాత్రమే విడుదల చేస్తుంది.
- ABA నివారణ: రీక్లెయిమ్ చేసిన పేజీల గరిష్ట జనరేషన్ మోనోటోనిక్ `gen_floor`ను పెంచుతుంది, కొత్త పేజీలు అధిక జనరేషన్ నుండి మొదలవుతాయి, ఆలస్యంగా వచ్చిన కంప్లీషన్లు మళ్లీ ఉపయోగించిన స్లాట్‌ను తాకవు.
- రెడీ క్యాష్: `ReadySlot` 48 బైట్లను మించదు, `ReadyMask`, చదవగలిగే బైట్ల సంఖ్య, మరియు రీడ్/రైట్ రెండు వైపుల వేకర్లను నిల్వ చేస్తుంది; సెగ్మెంట్ రీక్లెయిమ్ కూడా స్లాట్లు పూర్తిగా ఖాళీగా ఉండాలని కోరుతుంది.
- ఒకే పోలికతో లైవ్ నిర్ణయం: స్లాట్ జనరేషన్‌ను యథాతథంగా 64-బిట్ పదం యొక్క దిగువ 32 బిట్లలో ఉంచుతుంది, అత్యున్నత బిట్ ఖాళీ ఫ్లాగ్‌గా ఉంటుంది; `GEN_MAX` దాటిన కీలు ముందే తిరస్కరించబడతాయి, ఒకే పోలికతో అది లైవ్‌లో ఉందా లేదా నిర్ణయించవచ్చు, ఖాళీ స్లాట్లు, రిటైర్డ్ స్లాట్లు మరియు ఖాళీ డైరెక్టరీ ఎంట్రీలు ఏ కీకీ సరిపోలవు, ఆలస్య ఈవెంట్లు మరియు నకిలీ కీలు లోపలికి రాలేవు.
- ఇటీవలి స్లాట్ క్యాష్: ఇటీవల పంపిణీ చేయబడిన లేదా విడుదల చేయబడిన స్లాట్, దాని చిరునామా మరియు కీతో పాటు పట్టికలో ఉంటుంది; దాని నమోదు మరియు తొలగింపు డైరెక్టరీని చదవవు, బిట్‌మ్యాప్‌ను తాకవు; కనెక్షన్ మూసివేసేటప్పుడు కనెక్షన్ అంగీకరించిన సమయంలో వార్మ్ చేసిన క్యాష్ లైన్‌నే హిట్ అవుతుంది.
- బాహ్య ఆధారాలు లేవు: స్టాండర్డ్ లైబ్రరీ మరియు `hio_trait` యొక్క లేఅవుట్ అసర్షన్లను మాత్రమే ఉపయోగిస్తుంది, లాక్‌లు, అటామిక్‌లు లేదా క్రాస్-కోర్ షేర్డ్ రకాలను చేర్చదు.
- కంపైల్-టైమ్ లేఅవుట్: కీలక నిర్మాణాలు `assert_size!` మరియు `assert_align!` ద్వారా బైట్ పరిమాణం మరియు అలైన్‌మెంట్ స్థిరంగా ఉంటాయి.

## ఫైల్ లేఅవుట్

- `src/lib.rs`: మాడ్యూల్ ఎక్స్‌పోర్ట్‌లు, పబ్లిక్ రకాలన్నీ crate రూట్ నుండి ఇంపోర్ట్ చేయబడతాయి.
- `src/list.rs`: `LinkNode`, `IntrusiveList` మరియు `DrainGuard`.
- `src/slot.rs`: 64-బైట్ `InFlightSlot`, జనరేషన్ కీ మరియు ఆర్ఫన్ పేలోడ్ కాంటెక్స్ట్.
- `src/paged.rs`: 4KB పేజీలు, రెండు-స్థాయి బిట్‌మ్యాప్ మరియు పేజీ-స్థాయి రీక్లెయిమ్.
- `src/ready.rs`: 48 బైట్లలోపు రెడీ స్లాట్లు, సెగ్మెంట్ డైరెక్టరీ మరియు రెడీ క్యాష్.
- `examples/slab_basic.rs`: పూర్తిగా రన్ చేయగలిగే డెమో.

## వినియోగం మరియు ఇంటర్‌ఫేస్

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

పూర్తి డెమో కోసం [examples/slab_basic.rs](../../examples/slab_basic.rs) చూడండి.

## ఇంటర్‌ఫేస్

### ఇంట్రూసివ్ లింక్డ్ లిస్ట్

`LinkTarget` అనేది ఎంబెడ్ చేసిన `LinkNode` యొక్క బైట్ ఆఫ్‌సెట్ `NODE_OFFSET`ను సూచిస్తుంది; విలువ ఒకసారి లింక్‌లో చేరిన తర్వాత స్థిర చిరునామాను నిలుపుకోవాలి, డెమోలో `Box` మరియు pin ఉపయోగించి ఇది సాధించబడింది.

`IntrusiveList<T>` ఎలిమెంట్లను స్వంతం చేసుకోదు, నోడ్ పాయింటర్లను మాత్రమే తిరిగి రాస్తుంది.

- `new` / `is_empty`: ఖాళీ లింక్డ్ లిస్ట్‌ను సృష్టించడం మరియు ఖాళీగా ఉందా అని తనిఖీ చేయడం.
- `push_back` / `push_front`: వెనుక లేదా ముందు భాగంలో లింక్‌లో చేర్చడం; కాలర్ లక్ష్యం స్థిరంగా ఉందని మరియు ఇతర లింక్‌లలో చేరలేదని హామీ ఇవ్వాలి.
- `peek_front` / `peek_back`: లింక్ నుండి తీసివేయకుండా ముందు/వెనుక లక్ష్యాలను చదవడం.
- `pop_front` / `pop_back`: లింక్ నుండి తీసివేసి లక్ష్యాన్ని తిరిగి ఇవ్వడం.
- `remove`: స్థిర సమయంలో పేర్కొన్న లక్ష్యాన్ని తీసివేయడం; అది లింక్‌లో లేకపోతే `false` తిరిగి ఇవ్వడం.
- `detach_all`: స్థిర సమయంలో మొత్తం చైన్‌ను తీసుకోవడం, అసలు చైన్ ఖాళీ అవుతుంది.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: సెంటినెల్ చైన్ చివరలో ఈ రౌండ్ డ్రైన్ సరిహద్దును గుర్తిస్తుంది, సెంటినెల్‌కు ముందున్న ఎలిమెంట్లను మాత్రమే పాప్ చేస్తుంది.

`DrainGuard::new` చైన్ చివరలో సెంటినెల్‌ను వేలాడదీస్తుంది, `pop_next` సెంటినెల్‌కు ముందున్న ఎలిమెంట్లను వరుసగా తిరిగి ఇస్తుంది; గార్డ్ డిస్ట్రక్ట్ అయ్యేటప్పుడు సెంటినెల్‌ను తీసివేస్తుంది. డ్రైనింగ్ సమయంలో కాల్‌బ్యాక్‌లు `push_back` లేదా `remove` మాత్రమే చేయగలవు, కొత్త ఎలిమెంట్లు సెంటినెల్ తర్వాత చేరతాయి, ఈ రౌండ్‌ను పొడిగించవు.

### ఇన్-ఫ్లైట్ స్లాట్లు

`SlotState` అనేది `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` మరియు `OrphanNotif`.

`InFlightSlot` స్థిరంగా 64 బైట్లు, స్థితి మరియు ఆర్ఫన్ ఫ్లాగ్ ఒకే బైట్‌లో కలిపి ఉంచబడతాయి.

- `new`: పేర్కొన్న జనరేషన్‌తో ఖాళీ స్లాట్‌ను సృష్టించడం.
- `arm`: స్లాట్ ఖాళీ నుండి `Submitted` స్థితిలోకి వెళుతుంది, ఆపరేషన్ రకం మరియు సహాయక ఫ్లాగ్‌ను నమోదు చేస్తుంది.
- `register_waker` / `complete` / `complete_notif`: వేకర్‌ను నమోదు చేయడం, కంప్లీషన్‌ను అన్వయించడం; రెండు-దశల ఆపరేషన్ మొదట `PendingNotif`లోకి వెళుతుంది, రెండవ దశ పూర్తయినప్పుడు మాత్రమే వేక్ చేస్తుంది.
- `take_result`: పూర్తయిన తర్వాత రిజల్ట్ కోడ్ మరియు కంప్లీషన్ ఫ్లాగ్‌ను తీసుకోవడం.
- `abandon`: టాస్క్ వదిలివేయబడినప్పుడు పేలోడ్‌ను అప్పగించడం; పరిమాణం 24 బైట్లను మించని మరియు అలైన్‌మెంట్ 8 బైట్లను మించని పేలోడ్ ఇన్‌లైన్‌గా నిల్వ చేయబడుతుంది, మిగిలినవి బాక్స్ చేయబడతాయి, కంప్లీషన్ వచ్చినప్పుడే డిస్ట్రక్ట్ అవుతాయి, `true` తిరిగి వస్తే స్లాట్ వెంటనే విడుదల చేయవచ్చు.
- `abandon_keep_ctx`: కెర్నల్ ఇంకా కాంటెక్స్ట్ ఓవర్‌లే నిర్మాణాన్ని పట్టుకుని ఉన్నప్పుడు స్థితిని మాత్రమే మారుస్తుంది, పేలోడ్‌ను రాయదు.
- `reset_free`: స్లాట్‌ను ఖాళీ చేసి జనరేషన్‌ను పెంచుతుంది; జనరేషన్ అయిపోయినప్పుడు మళ్లీ ఉపయోగించలేమని నివేదిస్తుంది.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: స్థితి, ఫ్లాగ్లు మరియు జనరేషన్‌ను చదవడం.
- `ctx_raw_ptr` / `raw_ctx_ptr`: కాంటెక్స్ట్ యొక్క ముడి చిరునామాను పొందడం; `gen_raw` / `is_free_raw` రెఫరెన్స్‌ను ఏర్పరచకుండా జనరేషన్ మరియు ఖాళీ స్థితిని చదువుతాయి.

`SlotCtx` 32-బైట్ యూనియన్, ఆఫ్‌సెట్ 0 స్లాట్ చిరునామాతో సరిపోతుంది.

- `empty` / `is_inline`: ఖాళీ కాంటెక్స్ట్‌ను సృష్టించడం, పేలోడ్ ఇన్‌లైన్ చేయగలమా అని నిర్ణయించడం.
- `raw_ptr`: ప్లాట్‌ఫారమ్‌కు అప్పగించే ముడి 32-బైట్ వీక్షణ.
- `store_orphan` / `drop_orphan`: ఆర్ఫన్ పేలోడ్‌ను రాయడం మరియు డిస్ట్రక్టర్‌ను ఇన్‌స్టాల్ చేయడం, లేదా యజమాని కోర్‌పై విడుదల చేయడం.

`SlotKey` లో `idx` మరియు `r#gen` ఉంటాయి, `encode` / `decode` 64-బిట్ పదం మరియు కీ మధ్య మారుస్తాయి. `CompleteAction` విలువలు `None`, `Wake` మరియు `ReleaseSlot`.

### పేజీడ్ స్లాబ్

`PagedSlab` 4KB పేజీలతో 64 ఇన్-ఫ్లైట్ స్లాట్లను నిర్వహిస్తుంది, `SLOT_PER_PAGE` ప్రతి పేజీ స్లాట్ల సంఖ్య, `Page` పేజీ లేఅవుట్ రకం, కంపైల్-టైమ్‌లో 4096 బైట్లు మరియు 4096 అలైన్‌మెంట్ అని అసర్ట్ చేయబడుతుంది.

- `new` / `with_min_keep_page`: పట్టికను సృష్టించడం మరియు కనీసం ఉంచాల్సిన పేజీల సంఖ్యను సెట్ చేయడం.
- `alloc` / `free`: మౌంట్ చేయబడిన స్లాట్‌ను కేటాయించి కీని తిరిగి ఇవ్వడం, లేదా కీ ద్వారా విడుదల చేయడం; జనరేషన్ అయిపోయిన స్లాట్లు రిటైర్ అవుతాయి, ఇకపై ఖాళీ బిట్‌మ్యాప్‌లోకి రావు.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: కీ ద్వారా ముడి పాయింటర్, షేర్డ్ వీక్షణ లేదా ఎక్స్‌క్లూసివ్ వీక్షణను పొందడం; గడువు ముగిసిన కీ `None`ను తిరిగి ఇస్తుంది.
- `reclaim_idle`: మోనోటోనిక్ నానోసెకన్ల గడియారాన్ని స్వీకరించి, EWMA లక్ష్యం ప్రకారం పూర్తిగా ఖాళీ పేజీలను విడుదల చేసి పేజీల సంఖ్యను తిరిగి ఇస్తుంది.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: యాక్టివ్ స్లాట్ల సంఖ్య, యాక్టివ్ పేజీల సంఖ్య, ఆక్రమించిన బైట్లు మరియు కొత్త పేజీల జనరేషన్ ప్రారంభం.

### రెడీ టేబుల్

`ReadyTable` 64 స్లాట్ల సెగ్మెంట్లలో డెస్క్రిప్టర్ స్థితిని నిల్వ చేస్తుంది, `READY_PER_SEG` ప్రతి సెగ్మెంట్ స్లాట్ల సంఖ్య.

- `new` / `with_min_keep_seg`: పట్టికను సృష్టించడం మరియు కనీసం ఉంచాల్సిన సెగ్మెంట్ల సంఖ్యను సెట్ చేయడం.
- `register` / `unregister`: డెస్క్రిప్టర్‌ను నమోదు చేసి `ReadyKey`ను తిరిగి ఇవ్వడం, లేదా కీ ద్వారా నమోదు రద్దు చేసి జనరేషన్‌ను పెంచడం; ఇటీవల విడుదలైన స్లాట్లు ముందుగా ఇవ్వబడతాయి, మిగిలినవి అత్యల్ప ఖాళీ స్లాట్‌ను తీసుకుంటాయి.
- `mark_ready`: రెడీ బిట్లను మరియు చదవగలిగే బైట్ల సూచనను విలీనం చేసి, రీడ్ మరియు రైట్ రెండు వైపుల మేల్కొన్న వేకర్లను తిరిగి ఇస్తుంది.
- `take_rd_hint` / `peek_rd_hint`: చదవగలిగే బైట్ల సూచనను తీసుకోవడం లేదా చదవడం; గడువు ముగిసిన కీ `None`ను తిరిగి ఇస్తుంది.
- `poll_read` / `poll_write`: ఇప్పటికే రెడీగా ఉంటే క్యాష్ మాస్క్‌ను తిరిగి ఇస్తాయి, లేకపోతే ప్రస్తుత వేకర్‌ను నమోదు చేసి `Pending`ను తిరిగి ఇస్తాయి; గడువు ముగిసిన కీ `Ready(None)`ను తిరిగి ఇస్తుంది.
- `clear_ready`: పేర్కొన్న రెడీ బిట్‌ను తొలగించడం; చదవగలిగే బిట్‌ను క్లియర్ చేసినప్పుడు బైట్ల సూచనను కూడా పడవేయడం.
- `reclaim_idle`: పూర్తిగా ఖాళీ సెగ్మెంట్లను విడుదల చేసి సెగ్మెంట్ల సంఖ్యను తిరిగి ఇస్తుంది, రిటైర్ అయిన స్లాట్లు ఉన్న సెగ్మెంట్లు ఉంచబడతాయి.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: ముడి పాయింటర్ మరియు యాక్టివ్ గణాంకాలు.

`ReadyMask` అనేది మూసివేసిన 4-బిట్ సమితి (`u8`లో నిల్వ చేయబడుతుంది), `EMPTY`, `READ`, `WRITE`, `EOF` మరియు `ERR` స్థిర బిట్లు; `from_raw` తెలియని బిట్లను విస్మరిస్తుంది, `raw`, `is_empty`, `has`, `has_any`, `union` మరియు `without` బిట్ ఆపరేషన్లను అందిస్తాయి, అదనంగా `BitOr`, `BitOrAssign` మరియు `BitAnd` అమలు చేయబడతాయి.

`ReadyKey` లో `idx` మరియు `r#gen` ఉంటాయి, `encode` / `decode` 64-బిట్ పదం మరియు కీ మధ్య మారుస్తాయి. జనరేషన్ `GEN_MAX` (2³¹ − 1)ను మించదు, పరిమితికి చేరిన స్లాట్లు రిటైర్ అయిన తర్వాత ఇకపై ఇవ్వబడవు. `ReadySlot` లో `new`, `r#gen`, `rd_hint` మరియు `ready_mask` ఉంటాయి.
