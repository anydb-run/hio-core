# hio_slab

hio रनटाइमचा कमी मेमोरी मूलभूत थर, जो एक-कोर इव्हेंट लूपसाठी इनव्हेशिव्ह वेटिंग शेन, पृष्ठ-प्रबंधित इन-फ्लाइट स्लॉट्स, इज बॅकएंडमध्ये सामायिक केलेले रेडी कीज, आणि सिग्नल सबस्क्रिप्शन स्लॉट टेबल देतो.

कॉम्प्लेशन-टाइप सिस्टॅम कॉल परतायापूर्वी बफर व प्लॅटफॉर्म स्ट्रक्चर हक्कात धरून असतात, तरीही टास्क आधी रद्द केला जाऊ शकतो; शेड्यूलरला FIFO क्रमाने वॉकअपर्स रिकामे करायलाही लागते आणि कर्नलने एकदाच सूचित केलेले इज इव्हेंट वापरपक्षाकडे ठेवायलाही लागते. या सर्व संरचना फक्त एका कोरच्या असून, ट्रेडमध्ये सामायिक केलेल्या नाहीत.

## प्रदर्शन मूल्यांकन

${ ./bench.md }

## मूळ वैशिष्ट्ये

- आक्रमक प्रतीक्षा-साखळी: `LinkNode` 16 बाइट जागा घेते, पुढील/मागील पॉइंटर्स व स्थिर offset द्वारे ठेवले जाते; साखळी घटक स्वतःचे नसतात, `DrainGuard` सेन्टिनेलद्वारे पुनरावृत्ती-सुरक्षित FIFO ड्रेन करतो, callback सेन्टिनेलनंतर पुन्हा रांगेत टाकू शकतो.
- प्रगतीधीन स्लॉट: `InFlightSlot` खाली 64 बाइट, `SlotCtx` offset 0 वर, प्लॅटफॉर्म override रचना स्लॉट पत्ता कर्नेलला थेट देऊ शकते.
- वनाथ payload: रद्दीकरणवेळी 24 बाइटपर्यंतची आणि 8 बाइटपर्यंत alignment असलेली payload inline ठेवली जाते, उरलेली box करून ठेवली जाते; दोन्हीही पूर्णता आल्यावरच free होतात, destructor owner core वरच राहते.
- पृष्ठ-बोर्ड: प्रति पृष्ठ 4KB, 64 स्लॉट घालण्याची क्षमता, `hio_trait::BitDir` पहिले बीटमॅप वर्ड इनलाइन करते, प्रत्येकी एकदा `trailing_zeros` वापरून रिकामे पृष्ठ व रिकामा स्लॉट शोधता.
- ऑटोमॅटिक रिकव्हरी: `PagedSlab::reclaim_idle` `hio_trait::EwmaWatermark` वापरून सक्रिय स्लॉटंची संख्या अंदाज घेते, फक्त मास्क पूर्ण भरलेले पृष्ठच मुक्ता करता.
- ABA प्रतिबंध: पृष्ठ रिकव्हरी करताना व्रापअराउल नियमानुसार `gen_floor` पुढे नेतात, नवीन पृष्ठ अधिक नवीन जनरेशन पासून सुरू होतात, उशीरा पूर्ण झालेल्या कॉम्प्लीशनचा पुनर्वापर केलेल्या स्लॉटवर परिणाम होत नाही.
- जनरेशन-आधारित सघन स्लॉट टेबल: `GenSlab<T>` `entry_li` वापरून मूल्यांचे सघन संवर्धन ठेवतो, मुक्त इंडेक्स लिंक केलेल्या लॉक स्वरूपात रिकाम्या स्लॉटमध्येच साठवला जातो, `u64` प्लुहीत असताना प्रत्येक स्लॉट फक्त 16 बाइट्स घेते; कीनुसार O(1) रिसोल्युशन. `iter` / `iter_mut` कीसह इटरेशन; जनरेशन कमाल मर्यादेला पोहोचल्यावर 1 वर व्रापअराउल, स्लॉट नेहमी पुनर्वापरयोग्य, `reset` / `drain` प्रत्येक इंडेक्ससाठी स्वतंत्र पुढील जनरेशन ठेवतात, पुनर्निर्मितीवेळी जुने कीज अवैध होतात.
- फ्लॅट स्लॉट टेबल: `Slab<T>` `u32` इंडेक्सने पत्ता शोधतो, मूल्ये सलग साठविली जातात, मुक्त इंडेक्स रिकाम्या स्लॉटमध्येच लिंक केले जातात, इन्सेशनमध्ये सर्वात जवळच्या खोलचा पुनर्वापर होतो; हँडलसोबत कोणतेही जनरेशन नसते, ते आधीपासून रेफरन्स काउंटिंग संरक्षण असलेल्या ऑनर्सना दिले जाते, स्थिर स्थितीत कोणतीही आवंटन होत नाही.
- व्हर्क हुक टेबल: `WeakHookList<T>` व्हर्क हुक्स पुनर्वापर केलेल्या स्ट्रॉँग हँडल बफरमध्ये अपग्रेड करते, स्थिर वृत्तीमध्ये कोणतीही आवंटन होत नाही; `take_live` / `give_back` कॉलबॅकना बरोइंगबाहेर चालवतात, `has_reclaim` मुक्त लूपला जागं घ्यायची गरज आहे की नाही हे ठरवण्यास मदत करता.
- बफर रिकव्हरी गार्ड: `RawGuard` आणि सर्व टाइप केलेले गार्ड्स `hio_trait` मध्ये आहेत, डीस्ट्रक्शन किंवा स्पष्ट रिकव्हरीवेळी टोकन पुनर्निर्मित होते; स्लॉट टेबल स्वतः बफर कंत्राटाच्या अंशकारणी अवलंबून नाही.
- पुश्टार्थ कामाची पंगळ: `DeferQueue<O, T>` `RefCell` वापरून या कोरची प्रत्यक्षीकरण करायची वस्तू साठवतो, हँडल लूप बरोइंगला देताना डीस्ट्रक्ट होतो तेव्हा मुक्तीचे काम पुढच्या वृत्तीत लावले जाते; रिकामे करताना सर्वप्रथम संपूर्ण पंगळबाहेर काढला जातो, कॉलबॅक पुनर्प्रवेश करून पंगळमध्ये टाकू शकतात.
- रेडी की: `ReadyKey` स्लॉट इंडेक्स व जनरेशन एका 64-बिट वर्डमध्ये दाबतो, `encode` / `decode` हे epoll `udata`, kqueue `udata` आणि कॉम्प्लीशन की सामायिक ABIs आहेत; `GEN_MAX` आणि `READY_PER_SEG` जनरेशनच्या कमाल मर्यादा आणि प्रति सेगमेंट स्लॉट संख्या निश्चित करतात.
- सिग्नल स्लॉट टेबल: `SignalTable` 8-बाइट `ReadyKey` वापरून स्लॉट पुनर्वापरतो, सिग्नल प्रकारानुसार या कोरचे अर्म काउंट ठेवतो, आणि प्रतीक्षा करणाऱ्या सिग्नल, त्रुटी आणि वॉकअपर्सचे कॅशिंग करतो; मुक्तीसाठी फक्त एक लुकअप पुरेसा.
- पोर्टेबल बेस: `#![no_std]` + `alloc` ने कम्पाइल केले जाते, `hio_trait` वगळता कोणतेही लॉक, अटॉमिक किंवा मल्टी-कोर सामायिक टाइप नाहीत; फक्त Unix आणि Windows प्लॅटफॉर्म आवंटन आणि व्हर्चुअल मेमोरी कमिट वापरतात, ऑपरेटिंग सिस्टम नसलेले टार्गेट ग्लोबल आवंटकाला परततात.
- पृष्ठ-जनरेशन ऑब्जेक्ट स्लॉट टेबल: `PagedGenSlab<T>` `[MaybeUninit<T>; 64]`, 64-बिट उपयोग बीटमॅप `occ` आणि हिरार्किकल बीटमॅप `hole` (`BitDir`) वापरून कोणतेही मूल्य `T` साठवतो, `Option<T>` डिस्क्रिमिनेंट ओहोड टाळते; `reclaim_idle` आणि `PagedSlab` एकच EWMA वॉटरमार्क वापरतात, अचानक भारानंतर पृष्ठ साठवून ठेवतात, लगेच चालू-बंद करत नाहीत.
- Compile-time layout: मुख्य रचना `assert_size!` व `assert_align!` द्वारे byte आकार व alignment ठेवले जाते.

## फीचर गेटिंग

- `std` (डीफॉल्ट): फक्त `hio_trait/std` पुढे सोडतो, होस्ट बिल्डचे वागणूक बदलत नाही.
- डीफॉल्ट फीचर बंद केल्यावर, crate `#![no_std]` + `alloc` ने कम्पाइल होतो, `target_os = "none"` वर वापरता येतो; प्लॅटफॉर्म व्हर्चुअल मेमोरी कमिट ग्लोबल आवंटकाला परतते.

## फाइल रचना

- `src/lib.rs`: module exports, public types सर्व crate root वरून import केल जातात.
- `src/list.rs`: `LinkNode`, `IntrusiveList` व `DrainGuard`.
- `src/slot.rs`: 64-बाइट `InFlightSlot`, generation कीs व orphan payload context.
- `src/paged.rs`: 4KB पृष्ठे, दोन-स्तरीय bitmap व पृष्ठ-स्तरीय पुनर्प्राप्ती.
- `src/paged_gen.rs`: 64-स्लॉट `[MaybeUninit<T>; 64]` पृष्ठ-जनरेशन स्लॉट टेबल `PagedGenSlab<T>` आणि `SlabKey`.
- `src/gen_slab.rs`: जनरेशन-आधारित सघन स्लॉट टेबल `GenSlab<T>`.
- `src/slab.rs`: `u32` इंडेक्स-आधारित फ्लॅट स्लॉट टेबल `Slab<T>`.
- `src/defer.rs`: या कोरमधील स्थगित कार्य रांग `DeferQueue` आणि मालक निर्धारण `DeferOwner`.
- `src/weak_hook.rs`: दुर्बल हुक तालिका `WeakHookList` आणि निष्क्रिय क्षमतेची सीमा `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` आणि `READY_PER_SEG`.
- `src/signal.rs`: सिग्नल सदस्यत्व स्लॉट तालिका `SignalTable` आणि पोलिंग परिणाम `SignalPoll`.
- `src/waker.rs`: एकल-स्लॉट जागवणीकार `WakerSlot`; स्टॅकवरील प्रतीक्षित नोड्सना बाह्य संदर्भांद्वारे जागवणीकार बदलता यावा आणि पुन्हा मिळवता यावा यासाठी पूर्णपणे सुरक्षित `Cell<Option<Waker>>` वापरतो.
- `src/weak_hook.rs`: `WeakHookList<T>` दुर्बल हुक नोंदणी तालिका; कापणी, रिक्तीकरण आणि निष्क्रिय क्षमता पुनर्प्राप्तीस समर्थन देते.
- `examples/slab_basic.rs`: पूर्ण चालू demo.

## वापर व interface

```rust
//! `hio_slab` च्या मूलभूत घटकांचा सराव: आक्रामक प्रतीक्षा साखळी आणि पृष्ठीकरणाधीन स्लॉट.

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

/// 24 बाइट्सपेक्षा मोठ्या पेलोडसाठी इनलाइन अनाथांची कमाल मर्यादा; तसेच `Rc` वापरून ते `!Send` बनवते.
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

/// निश्चित ऑफसेटवर अंतर्निहित लिंक्ड नोडचा प्रतीक्षक.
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

// SAFETY: `Waiter` च्या संपूर्ण जीवनकाळात `node` हा त्याच बाइट ऑफसेटवर राहतो,
// आणि लिंक केलेला प्रत्येक प्रतीक्षक निश्चित `Box` मध्ये ठेवलेला असल्यामुळे तो हलत नाही.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // आक्रामक साखळी: निश्चित प्रतीक्षक शेवटच्या बाजूने रांगेत जोडले जातात; संरक्षक त्यांना आले त्या क्रमाने रिक्त करतात,
  // आणि विनाशावेळी सेंटिनेलला साखळीतून काढतात.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: बॉक्स केलेले प्रतीक्षक संपूर्ण रिक्तीकरणादरम्यान स्थिर राहतात,
    // आणि या साखळीत त्यांना फक्त एकदाच लिंक केले जाते.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: संरक्षक जिवंत असताना सेंटिनेल स्थिर राहतो; सुरुवातीला तो लिंक केलेला नसतो,
  // आणि संरक्षकाच्या विनाशावेळी लिंक्ड लिस्टचा संदर्भ घेतलेला नसतो.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: पॉप केलेला प्रतीक्षक अजूनही `waiter_li` कडे असतो; त्याचे जीवनकाल लूपपेक्षा दीर्घ असते,
    // आणि त्यामुळे तो स्थिर राहतो.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // पृष्ठीकरणाधीन स्लॉट: स्वतंत्र स्लॉट `arm` चे प्रात्यक्षिकीकरण करते; पृष्ठीकरण स्लॉट तालिका पीढी-संरक्षित कीज जारी करते,
  // आणि पूर्णपणे निष्क्रिय पृष्ठे पुनर्प्राप्त करते.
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

  // विरहित future इनलाइन बफरपेक्षा मोठे पेलोउंड हस्तांतरित करतो. स्लॉट ते बॉक्स करते,
  // केवळ कर्नेल पूर्णता आल्यावरच ते मुक्त होते.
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

संपूर्ण प्रदर्शन [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs) मध्ये पाहा.

## Interface

### आक्रमक linked list

`LinkTarget` embedded `LinkNode` ची byte offset `NODE_OFFSET` नोंदवते; किंमत साखळेत प्रवेश केल्यावर त्याचा स्थिर पत्ता ठेवावा लागतो, demo मध्ये `Box` + pin वापरून हे करतात.

`IntrusiveList<T>` घटक स्वतःचे नसते, फक्त node पॉइंटर्स बदलते.

- `new` / `is_empty`: रिकामी साखळी तयार करणे व रिकामपण तपासणे.
- `push_back` / `push_front`: शेवटी किंवा पुढच्या बाजूला रांगेत टाकणे, caller लक्ष्य स्थिर असून इतर साखळीत नसल्याची खात्री करून देते.
- `peek_front`: साखळीच्या पहिल्या टोकाकडील उद्दिष्ट वाचते, पण साखळीपासून काढत नाही.
- `pop_front` / `pop_back`: साखळीतून काढून लक्ष्य परत देणे.
- `remove`: निश्चित-वेळेत दिलेल्या लक्ष्य काढणे, साखळीत नसेल तर `false` परतते.
- `detach_all`: निश्चित-वेळेत संपूर्ण साखळी घेण्या, मूळ साखळी रिकामी होते.

`DrainGuard::new` साखळीच्या शेवटी सेन्टिनेल लावते, `pop_next` सेन्टिनेलमधील घटक क्रमाने परत देते; guard नष्ट होताना सेन्टिनेल काढले जाते. ड्रेन कालावधीत callback फक्त `push_back` किंवा `remove` करू शकतो, नवीन घटक सेन्टिनेलनंतर पडतात, सध्याच्या फेरीला वाढवत नाहीत.

### प्रगतीधीन स्लॉट

`SlotState` म्हणजे `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` व `OrphanNotif`.

`InFlightSlot` स्थिर 64 बाइट, स्थिती व orphan flag एकाच बाइटमध्ये दाबलेले.

- `new`: दिलेल्या generation सह रिकामा स्लॉट तयार करणे.
- `arm`: स्लॉट रिकाम्यावरून `Submitted` मध्ये जातो, operation type व auxiliary flag नोंदवतो.
- `register_waker` / `complete` / `complete_notif`: वॅकर नोंदणी, पूर्णता प्रलागू करणे; दोन-फेरी operation आधी `PendingNotif` मध्ये प्रवेश करते, दुसरी फेरी पूर्ण होऊन जागृत होते.
- `take_result`: पूर्णता नंतर result code व completion flag घेणे.
- `abandon`: कार्य विरहित झाल्यावर पेलोउंड हस्तांतरित करतो; 24 बाइट्सपर्यंतची आणि 8 बाइट्स alignmentपर्यंतची पेलोउंड इनलाइन ठेवली जाते, बाकी बॉक्स केली जातात, आणि पूर्णता आल्यावरच destroy होते. परत `(लगेच मुक्त, parked waker)`; waker बरोव्हर बाहेर destroy करण्यासाठी कॉलरकडे परत दिला जातो.
- `abandon_keep_ctx`: कर्नेलकडे आधीपासून context override structure असल्यास फक्त अवस्था बदलतो, पेलोउंड लिहित नाही; तसेच `(लगेच मुक्त, parked waker)` परत दिला जातो.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: स्थिती, flag व generation वाचणे.
- `ctx_raw_ptr` / `raw_ctx_ptr`: context चा raw address मिळवतो; `gen_raw` reference तयार न करता generation वाचतो.

`SlotCtx` हे 32-बाइट union आहे, offset 0 स्लॉटच्या पत्याशी सुसंगत आहे. पेलोउंड लिहिणे, destroy आणि platform override view सगळे `InFlightSlot` आतून करतात.

- `is_inline`: पेलोउंड इनलाइन ठेवता येणार का ते तपासतो.

`SlotKey` `idx` व `r#gen` पासून बनलेला, `encode` / `decode` 64-बिट शब्द व कीमध्ये रूपांतर करतात. `CompleteAction` म्हणजे `None`, `Wake` व `ReleaseSlot`.

### पृष्ठ slab

`PagedSlab` 4KB पृष्ठांत 64 प्रगतीधीन स्लॉट प्रबंधित करते, `SLOT_PER_PAGE` प्रति-पृष्ठ स्लॉट संख्या, `Page` हे पृष्ठ layout प्रकार, compile-time 4096 बाइट व 4096 aligned असल्याची तपासणी.

- `new` / `with_min_keep_page`: तक्ता तयार करणे, किमान ठेवण्याची पृष्ठ संख्या ठरवणे.
- `alloc` / `free` / `free_take_waker`: loaded स्लॉट allocate करून key परत देतो, किंवा keyने free करतो; cancel मार्गात `free_take_waker` वापरून parked waker परत मिळवतो, बरोव्हर बाहेर destroy करतो. free नंतर generation wrap forward होते, स्लॉट नेहमी free bitmap कडे परत येतो.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: कीने raw pointer, shared view किंवा exclusive view घेणे; अप्रचलित कीs `None` परतवतात.
- `reclaim_idle`: monotonic नॅनोसेकंद घड्याळ स्वीकारते, EWMA target नुसार पूर्ण रिकाम्या पृष्ठे release करून पृष्ठ संख्या परतवते.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: active स्लॉट संख्या, active page संख्या आणि नवीन page generation फर.

### पृष्ठ-आधारित generational object स्लॉट टेबल

`PagedGenSlab<T>` `[MaybeUninit<T>; 64]` वापरून bitmap `occ`, `Page::drop` destroy guard आणि hierarchical bitmap `hole` (`BitDir`) यांच्यासह कोणतीही `T` object व्यवस्थावत ठेवते, आणि page-level reclaim झाल्यास पूर्णपणे रिकामे पृष्ठ आपोआप मुक्त करतात.

- `new`: रिकामा टेबल तयार करतो.
- `insert` / `try_insert_with`: स्लॉट allocate करून generational protection key `SlabKey` तयार करतो; दुसऱ्यामध्ये construction दरम्यान preset key वापरून external resource बांधणे आणि विफलता झाल्यास zero-leak rollback शक्य आहे.
- `remove` / `get` / `get_mut`: keyने generation तपासल्यानंतर value काढून टाकते किंवा बरोव्हर करतो; जुन्या generation ची key `None` परत देते.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: EWMA water level नुसार smooth demandपेक्षा जास्त रिकाम्या पृष्ठ मुक्त करतो, wrap नियमनुसार `gen_floor` पुढे घेऊन ABA टाळतो; दुसऱ्यामध्ये परतलेल्या page index ची कळू कॉलरला देते.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: live values वर iter, आकार आणि नीचे page संख्या विचारता.

### Generational dense स्लॉट टेबल

`GenSlab<T>` indexनुसार dense पद्धतीने values ठेवते, free indices रिकाम्या स्लॉटमध्येच साखळले जातात, शोध फक्त एक generation upper-bound तपासणी आणि एक अवस्था तुलना करतो.

- `new` / `with_gen` / `with_gen_max`: टेबल तयार करतो, नवीन स्लॉटसाठी generation floor किंवा wrap upper bound निश्चित करता येतो; floor किंवा upper bound `1..=GEN_MAX` शिवाय असल्यास किंवा floor upper boundपेक्षा जास्त असल्यास call site वर panic, constant expression compile-time वर error.
- `insert` / `remove`: value व key परत देऊन insert, किंवा keyने value परत मिळवतो; key च्या generation जुळेल्यास `remove` `None` परत देतो.
- `get` / `get_mut` / `contains`: keyने live value पर्यंत resolve; अपयुक्त key आणि टेबलबाहेरील index दोन्ही `None` परत देतात.
- `iter` / `iter_mut`: key सह live values वर iter.
- `len` / `is_empty` / `slot_cnt`: live values संख्या, रिकामपणा तपासणी आणि allocate केलेल्या स्लॉट संख्या.
- `reset` / `drain`: संपूर्ण स्वच्छ करून स्लॉट array मुक्त करतो, प्रत्येक index साठी स्वतंत्रपणे next generation नोंदवतो (indexनुसार वापरले जाते, reconstruct न झालेली मागची भाग त्या index reconstruct होईल पर्यंत जतन होते), reset आधी अजून वैध असलेल्या keys त्यांच्या संबंधित index चे पहिले reconstruct झाल्यावर अपयुक्त होतात.

generation `GEN_MAX` कडे पोहोचल्यानंतर 1 कडे wrap होते, स्लॉट नेहमी पुनर्वापरासाठी उपलब्ध राहतो, generation संपल्यामुळे leak होत नाही.

### Flat स्लॉट टेबल

`Slab<T>` `u32` indexनुसार dense पद्धतीने values ठेवते, free indices रिकाम्या स्लॉटमध्येच साखळले जातात; handle वर generation नसते, owner स्वतःच्या reference counting ने पुनर्वापर सुरक्षा सुनिश्चित करते.

- `new`: रिकामा टेबल तयार करतो.
- `insert` / `remove`: value बांधून index परत देतो, किंवा indexने value परत मिळवतो; अपयुक्त index `None` परत देतो.
- `get` / `get_mut`: indexने live value पर्यंत resolve.
- `clear`: सर्व values मुक्त करून स्लॉट free list कडे परत ठेवते.
- `len` / `is_empty` / `slot_cnt`: live values संख्या, रिकामपणा तपासणी आणि allocate केलेल्या स्लॉट संख्या.

### Defer कार्य queue

`DeferOwner` queue मधील item चा owner ठरवतो: `Weak<T>` strong count शून्य झाल्यावर अपयुक्त होते, `Rc<T>` नेहमी alive, `()` म्हणजे owner वेगळे करत नाही; `is_alive` / `same_owner` प्रूनिंग व drain करण्यासाठी वापरतात.

`DeferQueue<O, T>` `(owner, item)` ठेवते, `Cell<bool>` मध्ये non-empty स्थितीची प्रतिरूपे धरून, रिकामपणा तपासणी queue ला borrow करत नाही.

- `new`: allocate न करणारा रिकामा queue तयार करतो.
- `push`: निश्चित owner साठी एक item जोडतो.
- `is_empty` / `len`: queue रिकामा आहे का आणि प्रत्यक्ष item संख्या.
- `retain_other`: निश्चित owner चे items काढून टाकतो, त्याच thread वरच्या इतर loop च्या items जतन करतो, loop बंद होताना वापरण्यासाठी.
- `drain_with`: संपूर्ण queue बाहेर काढतो, alive owners साठी प्रत्येक item वर callback चालवतो; callback मध्ये पुन्हा `push` करता येते, नवीन items पुढील round पर्यंत राहतात.
- `take_all`: सर्व items बाहेर काढतो (owner आधीच अपयुक्त असलेले सह).

### Weak hook टेबल

`WeakHookList<T: ?Sized>` `Weak` ने hooks register करतो, `Weak<dyn Trait>` समर्थित करते, owner ची आयुष्य वाढवत नाही; strong handle buffer rounds आघात reuse होतो, फक्त list रिकामा असून capacity `IDLE_CAP` (8) पेक्षा जास्त असल्यासच मुक्त होते.

- `new`: allocate न करणारा रिकामा टेबल तयार करतो.
- `register` / `register_rc`: अनुक्रमे `Weak<T>` किंवा `&Rc<T>` वरून register.
- `is_empty` / `len`: register केलेली संख्या, अपयुक्त entry सह.
- `take_live` / `give_back`：लिव्ह हुक टात्पुरत्या बफरमध्ये अपग्रेड करून उधार कालावधी संपल्यानंतर परत द्या; या दोन टप्प्यांमध्ये कॉलबॅक सुरक्षितपणे पुन्हा लूपमध्ये प्रवेश करू शकते.
- `drain_with`：अपग्रेड, अंमलबजावणी आणि परत हे सर्व अंतर्गत पूर्ण होते; कॉलबॅकदरम्यान पुन्हा प्रवेश करू नये.
- `has_reclaim`（`T: ReclaimHook` आवश्यक）：कोणताही लिव्ह हुक अजूनही पुनर्प्राप्त करण्यायोग्य मेमरी धारण करत आहे का, हे तपासते; मुक्त लूप पुनर्प्राप्ती योजना सुरू ठेवायची की नाही हे ठरवण्यासाठी वापरले जाते.
- `has_idle_capacity` / `reclaim_idle`：`IDLE_CAP` नुसार अतिरिक्त बफरची माहिती देऊन ते मुक्त करा; `has_idle_capacity_with` आणि `reclaim_idle_with` यांना सानुकूल उंबरठे स्वीकारतात.
- `clear`：सर्व हुक्स आणि बफर्स नष्ट करा.

### रेडी कीज

`ReadyKey` हा `idx` आणि `r#gen` यांच्या एकत्रीतून तयार होतो; `encode` / `decode` हे 64-बिट शब्द आणि की यांच्यात रूपांतर करतात, आणि हे epoll च्या `udata`, kqueue च्या `udata` आणि कम्प्लिशन की यांनी सामायिक केलेले ABI आहे.

- `new`：स्लॉट निर्देशांक आणि जनरेशन पॅक करा.
- `encode` / `decode`：`u64` आणि की यांच्यात रूपांतर; जनरेशन उच्च 32 बिट्समध्ये ठेवा.
- `GEN_MAX`：जनरेशनची कमाल मर्यादा (2³¹ − 1); ही मर्यादा गाठल्यानंतर 1 वरून पुन्हा सुरू होऊन डिलिव्हरी सुरू राहते; स्लॉट निवृत्त केले जात नाहीत.
- `READY_PER_SEG`：प्रत्येक सेगमेंटमध्ये 64 रेडी स्लॉट; बॅकएंडने स्लॉट अरे स्वतः वाटप करताना वापरण्यासाठी.

`SignalTable` मध्ये सिग्नल सबस्क्रिप्शन स्लॉट संग्रहित केले जातात; `open` / `release` / `poll_next` / `clear_waker` सर्व 8-बाइट `ReadyKey` एकसमानपणे वापरतात; `release` एकाच शोधात पडताळणी आणि रिलीज पूर्ण करतो, `poll_next` प्रथम कॅश केलेले सिग्नल डिलिव्हर करतो, नंतर त्रुटी डिलिव्हर करतो, शेवटी वेकर नोंदवून `Pending` परत देतो.

## परफॉर्मन्स मूल्याङकन तपशील

${ ./bench/detail.md }
