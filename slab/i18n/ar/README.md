[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

الطبقة منخفضة الذاكرة في وقت تشغيل hio، توفّر ثلاث هياكل لحلقة أحداث النواة الواحدة: سلسلة انتظار غائصة، فتحات قيد التنفيذ مُدارة بالتصفيف، وجدول يُخزّن حالة جاهزية المُصفّفات.

تُحتفظ الاستدعاءات النّظامية من نوع الاكتمال بالخُزانات وهيئات المنصّة حتى قبل الإرجاع، لكنّ المهام قد تُلغى أولاً؛ على المُجدوِل أيضاً تفريغ المُنبّهين بترتيب الأولوية القياسية (FIFO)، وإبقاء أحداث الحافة التي يبلّغ عنها النّواة مرة واحدة فقط في جانب المُستخدم. جميع الهياكل الثلاثة تنتمي لنواة واحدة، ولا تُشارك بين الخُيوط.

## الميزات الأساسية

- سلسلة انتظار غائصة: `LinkNode` حجمها 16 بايت، تُحدَّد بإشارات سابقة ولاحقة مع إزاحة ثابتة؛ القائمة لا تملك العناصر، و`DrainGuard` ينفّذ تفريغاً آمناً من إعادة الدخول بترتيب الأولوية القياسية (FIFO) عبر عنصر إشارة، مع إمكانية إبقاء المُرجِّعات تُضاف بعد الإشارة.
- فتحة قيد التنفيذ: `InFlightSlot` حجمها 64 بايت بالضبط، و`SlotCtx` عند الإزاحة 0، يمكن لهيئة التغطية في المنصّة تسليم عنوان الفتحة للنّواة مباشرة.
- حِمل يتيم: عند الإلغاء، يُخزَّن الحِمل المضمَّن إذا كان حجمه ≤ 24 بايت ومحاذاته ≤ 8 بايت، والبقية تُغلَّف؛ يُحرَّر كلاهما عند وصول الاكتمال فقط، ويظلّ المُدمِّر على النّواة المالكة.
- لوحة التصفيف: كل صفحة 4KB وتحتضن 64 فتحة، مخطط بتّ من مستويين من `u64`، كل مستوى يستخدم `trailing_zeros` مرة واحدة لإيجاد الصفحة الفارغة والفتحة الفارغة.
- استرجاع تكيفي: `PagedSlab::reclaim_idle` يُقدّر عدد الفتحات النشطة بـ EWMA صحيح، ويُحرّر الصفحات التي مكتمل قناعها فقط.
- منع ABA: أكبر رمز مُسترجع يُرفع `gen_floor` الأحادي، والصفحات الجديدة تبدأ من رمز أعلى، فلا يُصيب اكتمال متأخر فتحة مُعاد استخدامها.
- ذاكرة جاهزية: `ReadySlot` لا تتجاوز 48 بايت، تحفظ `ReadyMask` وعدد بايتات القراءة القابلة للقراءة والمُنبّهين على جانبي القراءة والكتابة؛ استرجاع المقطع أيضاً يشترط أن تكون الفتحات فارغة بالكامل.
- تحديد بقاء بمقارنة واحدة: تضع الفتحة رمزها كما هو في أدنى 32 بت من كلمة 64 بت، ويُترك أعلى بت كعلامة فارغة؛ المفاتيح التي تتجاوز `GEN_MAX` تُمْنَع أولاً، ومقارنة واحدة كافية لتحديد البقاء، والفتحات الفارغة والفتحات المُتقاعدة وعناصر المُدوّل الخالية لا تطابق أي مفتاح، فلا تدخل أحداث متأخرة ولا مفاتيح مُزوَّرة.
- ذاكرة فتحة أخيرة: آخر فتحة مُسلَّمة أو مُحرَّرة تبقى في الجدول مع عنوانها ومفتاحها؛ تسجيلها وإلغاء تسجيلها لا يقرآن المُدوّل ولا يمسّان مخطط البتّ؛ عند إغلاق اتصال تُصاب بالضرورة سجلّ الكاش المُسخَّن أثناء قبول الاتصال.
- لا اعتمادات خارجية: لا يُستخدَم سوى المكتبة القياسية وادّعاءات التخطيط في `hio_trait`، دون إدخال أقفال أو ذرّية أو أنواع مشتركة بين الأنوية.
- تخطيط وقت الإرسال: الهياكل الحاسمة تُثبَّت أبعادها بالمباينة والمحاذاة عبر `assert_size!` و`assert_align!`.

## تخطيط الملفات

- `src/lib.rs`: تصدير الوحدات، كل الأنواع العامة تُستورَد من جذر crate.
- `src/list.rs`: `LinkNode` و`IntrusiveList` و`DrainGuard`.
- `src/slot.rs`: `InFlightSlot` بحجم 64 بايت، مفاتيح الرموز وسياق الحِمل اليتيم.
- `src/paged.rs`: صفحات 4KB، مخطط بتّ بمستويين واسترجاع على مستوى الصفحة.
- `src/ready.rs`: فتحات جاهزية حتى 48 بايت، مُدوّل المقاطع وذاكرة الجاهزية.
- `examples/slab_basic.rs`: عرض قابل للتشغيل بالكامل.

## الاستخدام والواجهة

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

عرض كامل في [examples/slab_basic.rs](../../examples/slab_basic.rs).

## الواجهة

### القائمة الغائصة

يُبيّن `LinkTarget` الإزاحة بالمباينة `NODE_OFFSET` لـ`LinkNode` المُضمَّن؛ بمجرد إدراج القيمة في السلسلة يجب أن تبقى بعنوان ثابت، والاعتماد على `Box` مع تثبيت (pin) في العرض.

`IntrusiveList<T>` لا تملك العناصر، بل تُعيد كتابة إشارات العقد فقط.

- `new` / `is_empty`: إنشاء سلسلة فارغة وفحص الفراغ.
- `push_back` / `push_front`: إدخال في نهاية أو بداية السلسلة، على المُستدعي ضمان ثبات الهدف وعدم إدراجه في سلسلة أخرى.
- `peek_front` / `peek_back`: قراءة الهدف من البداية أو النهاية دون إخراجه من السلسلة.
- `pop_front` / `pop_back`: إخراج من البداية أو النهاية وإرجاع الهدف.
- `remove`: إزالة هدف محدَّد بزمن ثابت، تُرجع `false` إن لم يكن مُدرجاً.
- `detach_all`: أخذ السلسلة كاملة بزمن ثابت، فتصبح السلسلة الأصلية فارغة.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: عنصر الإشارة في نهاية السلسلة يحدد حدَّ تفريغ هذه الجولة، يُخرَج فقط العناصر قبل الإشارة.

`DrainGuard::new` يعلّق إشارة في نهاية السلسلة، و`pop_next` تُرجع العناصر قبل الإشارة تباعاً؛ عند تدمير الحارس تُزال الإشارة. أثناء التفريغ المُرجِّعات يمكنها فقط `push_back` أو `remove`، والعناصر الجديدة تقع بعد الإشارة فلا تُطوِّل الجولة الحالية.

### الفتحة قيد التنفيذ

`SlotState` قيمها `Free` و`Submitted` و`Waiting` و`PendingNotif` و`Completed` و`Orphan` و`OrphanNotif`.

`InFlightSlot` ثابتة 64 بايت، الحالة وعلامة اليتم مُضغطتان في بايت واحد.

- `new`: إنشاء فتحة فارغة برمز محدَّد.
- `arm`: انتقال الفتحة من فارغة إلى `Submitted`، مع تسجيل نوع العملية وعلامة مساعدة.
- `register_waker` / `complete` / `complete_notif`: تسجيل مُنبّه، تطبيق اكتمال؛ العمليات ثنائية المرحلة تدخل `PendingNotif` أولاً، ثم تُنبَّه عند اكتمال المرحلة الثانية.
- `take_result`: استرجاع رمز النتيجة وعلامة الاكتمال بعد الاكتمال.
- `abandon`: تسليم الحِمل عند هجر المهمة؛ الحِمل الذي حجمه ≤ 24 بايت ومحاذاته ≤ 8 بايت يُخزَّن مضمَّناً، والبقية تُغلَّف، يُدمَّر عند وصول الاكتمال، إرجاع `true` يعني أن الفتحة قابلة للتحرير فوراً.
- `abandon_keep_ctx`: عندما لا تزال النّواة تحتضن هيئة تغطية السياق، تغيير الحالة فقط دون كتابة حِمل.
- `reset_free`: تفريغ الفتحة وتقدُّم الرمز؛ عند استنفاد الرموز يُبلَّغ بعدم إمكانية إعادة الاستخدام.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: قراءة الحالة والعلامة والرمز.
- `ctx_raw_ptr` / `raw_ctx_ptr`: الحصول على عنوان السياق الخام؛ `gen_raw` / `is_free_raw` يقرآن الرمز وحالة الفراغ دون تكوين مرجع.

`SlotCtx` مُتَّحد من 32 بايت، إزاحته 0 تتطابق مع عنوان الفتحة.

- `empty` / `is_inline`: إنشاء سياق فارغ، وفحص إمكانية تضمين الحِمل.
- `raw_ptr`: عرض 32 بايت خام يُسلَّم للمنصّة.
- `store_orphan` / `drop_orphan`: كتابة الحِمل اليتيم وتثبيت المُدمِّر، أو التحرير على النّواة المالكة.

`SlotKey` يتألف من `idx` و`r#gen`، و`encode` / `decode` تُحوِّل بين كلمة 64 بت والمفتاح. `CompleteAction` قيمها `None` و`Wake` و`ReleaseSlot`.

### لوحة التصفيف

`PagedSlab` تُدير 64 فتحة قيد التنفيذ بصفحات 4KB، `SLOT_PER_PAGE` عدد الفتحات لكل صفحة، `Page` نوع تخطيط الصفحة، مُثبت عند الإرسال بأنه 4096 بايت بمحاذاة 4096.

- `new` / `with_min_keep_page`: إنشاء الجدول وتحديد أدنى عدد من الصفحات المُحتفَظة.
- `alloc` / `free`: تخصيص فتحة مُجهَّزة وإرجاع مفتاحها، أو التحرير بالمفتاح؛ الفتحات التي استُنفذ رمزها تتقاعد ولا تعود إلى مخطط البتّ الفارغ.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: الحصول بالمفتاح على إشارة خام، عرض مشترك، أو عرض حصري؛ المفاتيح المنتهية تُرجع `None`.
- `reclaim_idle`: تستقبل ساعة نانو ثانية أحادية، تُحرِّر الصفحات الفارغة بالكامل وفق هدف EWMA وتُرجع عدد الصفحات.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: عدد الفتحات النشطة، عدد الصفحات النشطة، البايتات المشغولة، ونقطة بداية رموز الصفحات الجديدة.

### جدول الجاهزية

`ReadyTable` تُخزّن حالة المُصفّفات في مقاطع من 64 فتحة، `READY_PER_SEG` عدد الفتحات لكل مقطع.

- `new` / `with_min_keep_seg`: إنشاء الجدول وتحديد أدنى عدد من المقاطع المُحتفَظة.
- `register` / `unregister`: تسجيل مُصفِّف وإرجاع `ReadyKey`، أو إلغاء تسجيل بالمفتاح وتقدُّم الرمز؛ آخر فتحة مُحرَّرة تُسلَّم بأولوية، والبقية تأخذ أقل فتحة فارغة.
- `mark_ready`: دمج بتات الجاهزية وتلميح بايتات القراءة القابلة للقراءة، وإرجاع المُنبّهين المُنبَّهين على جانبي القراءة والكتابة.
- `take_rd_hint` / `peek_rd_hint`: أخذ أو قراءة تلميح بايتات القراءة القابلة للقراءة، المفاتيح المنتهية تُرجع `None`.
- `poll_read` / `poll_write`: إن كانت جاهزة تُرجع القناع المخزَّن، وإلا تُسجِّل المُنبّه الحالي وتُرجع `Pending`؛ المفاتيح المنتهية تُرجع `Ready(None)`.
- `clear_ready`: إزالة بتات جاهزية محدَّدة؛ عند إزالة بتات القراءة يُرمَى تلميح البايتات أيضاً.
- `reclaim_idle`: تحرير المقاطع الفارغة بالكامل وإرجاع عددها، المقاطع التي تحتوي فتحات مُتقاعدة تبقى.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: الإشارة الخام وإحصاءات النشاط.

`ReadyMask` مجموعة مُغلقة من 4 بتات (تُخزَّن بـ`u8`)، `EMPTY` و`READ` و`WRITE` و`EOF` و`ERR` بتات ثابتة؛ `from_raw` يرمي البتات غير المعروفة، و`raw` و`is_empty` و`has` و`has_any` و`union` و`without` توفِّر عمليات على البتات، بالإضافة إلى تنفيذ `BitOr` و`BitOrAssign` و`BitAnd`.

`ReadyKey` يتألف من `idx` و`r#gen`، و`encode` / `decode` تُحوِّل بين كلمة 64 بت والمفتاح. الرمز لا يتجاوز `GEN_MAX` (2³¹ − 1)، الفتحات التي بلغت السقف تتقاعد ولا تُسلَّم بعد ذلك. `ReadySlot` توفِّر `new` و`r#gen` و`rd_hint` و`ready_mask`.
