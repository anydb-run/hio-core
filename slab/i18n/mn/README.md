[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio runtime-ийн бага хүчдэлтэй суурь давхарга, нэг цөмтэй үйл явдлын тойрогт гурван бүтэц өгнө: нэвтэрсэн хүлээлтийн зэрэглэл, хуудсаар удирдагдах явцдах цогуур, мөн тодорхойлогчийн бэлэн байдлыг кэшлэдэг хүсэг.

Дүгдэлгээ систем дуудлага буцах хүртэл буфер болон платформын бүтцийг барьж байдаг, харин даалгавар эхлээд цуцлагдана; зэрэгсэл хүлээлэгчдээ анхны ирсэн анхны гарсан дараагаар цэвэрлэх, мөн зөвхөн нэг удаа мэдэгддэг хээрийн үйл явдлыг хэрэглэгчийн талд хадгалах шаардлагатай. Гурван бүтэц л нэг цөмд хамаардаг, хэрэгслэгчийн хооронд хуваалцдаггүй.

## Үндсэн онцлог

- Нэвтэрсэн хүлээлтийн зэрэглэл: `LinkNode` 16 баит эзэлж, урд-хажуу зааглагчид болон тогтмол зайгаар байрлал тодорхойлогддог; зэрэглэл элементийг эзэлдэггүй, `DrainGuard` шүдрүүрээр дахин оролцоход найдвартай FIFO цэвэрлэгээ хийж, дахин дуудлага шүдрүүс хойш цааш бичигдэнэ.
- Явцдах цогуур: `InFlightSlot` яг 64 баит, `SlotCtx` нь 0 зайд байрлаж, платформын давхарга бүтэц цогуурын хаягийг шууд kernel-д дамжуулж чадна.
- Хамгаалалтгүй ачаалал: цуцлагдсан үед хэмжээ 24 баитээс хэтрэхгүй, эвэрлэлт 8 баитээс хэтрэхгүй ачаалалыг дотоод хадгална, бусдыг хайрцаглая; хоёулаа дүгдэлэг ирсэн үед л чөлөөлөгдөх, устгагч эзэн цөм дээр хэвээр байна.
- Хуудсан самбар: нэг хуудас 4KB, 64 цогуур багтааж, хоёр түвшний `u64` бит зураг тус бүр нэг `trailing_zeros`-ээр хоосон хуудас болон хоосон цогуурыг олдог.
- Засах утга зүглэх: `PagedSlab::reclaim_idle` бүхэл тооны EWMA-аар идэвхтэй цогуурын тоог тооцоолж, зөвхөн mask бүрэлдсэн хуудсыг чөлөөлнө.
- ABA сэргийлэх: чөлөөлөгдөн хуудас дээд үедийг өргөж, монотон `gen_floor`-ийг дээшлүүлнэ, шинэ хуудас өндөр үедээр эхлэнэ, хоцолсон дүгдэлэг дахин ашиглагдсан цогуурт тусахгүй.
- Бэлэн кэш: `ReadySlot` 48 баитээс хэтрэхгүй, `ReadyMask`, унших баитын тоо болон унших, бичих талын хүлээлэгчдийг хадгална; хэсгийн чөлөөлөлт мөн цогуур бүр хоосон байхыг шаардана.
- Нэг удаагийн харьцуулалтаар амьд байдлыг тодорлох: цогуур үеийг 64-битийн үсгийн доод 32 бидт дорой, дээд бидыг хоосон тэмдэглэгээнд зарлагдана; `GEN_MAX`-аас хэтрэх түлхүүрийг эхлээд анхааралгүй үзнэ, нэг харьцуулалтаар амьд эсвэл амьгүйг тодорхойлно, хоосон цогуур, татсан цогуур, хоосон каталогийн бүртгэл аль ч түлхүүртэй таарахгүй, хоцолсон үйл явдал болон хуучин түлхүүр орж чадахгүй.
- Сүүлийн цогуурын кэш: сүүлд шилжүүлэгдсэн эсвэл чөлөөлөгдсөн цогуур хаягаар болон түлхүүрээр хүсэгт хэвээр үлдэнэ, түүний бүртгэл болон цэглэл каталоги уншихгүй, бит зургийг бүүрэхгүй; холбоос хацах үед цохих нь зөвхөн холбоос хүлээн авах үед дүүргэсэн кэш шугам л байна.
- Гадаад хамааралгүй: зөвхөн стандарт сан болон `hio_trait`-ийн бүтцийн баталгаажуулалтыг ашигладаг, цоог, атом, цөм хоорондын хуваалцсан бүтэц оруулдаггүй.
- Компилацийн үеийн бүтэц: гол бүтцүүд `assert_size!` ба `assert_align!`-ээр баит хэмжээ болон эвэрлэлт бэхжигдэнэ.

## Файлын бүтэц

- `src/lib.rs`: модуликийн экспорт, нээлттэй бүтцүүд бүгд crate гүүрнээс импортлогддог.
- `src/list.rs`: `LinkNode`, `IntrusiveList` ба `DrainGuard`.
- `src/slot.rs`: 64 баитын `InFlightSlot`, үеийн түлхүүр болон хамгаалалтгүй ачааллын контекст.
- `src/paged.rs`: 4KB хуудас, хоёр түвшний бит зураг болон хуудсийн түвшний чөлөөлөлт.
- `src/ready.rs`: 48 баит хүртэлх бэлэн цогуур, хэсгийн каталог болон бэлэн кэш.
- `examples/slab_basic.rs`: бүрэн ажиллагаатай тоглолгоо.

## Ашиглалт болон интерфейс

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

Бүрэн тоглолгоо [examples/slab_basic.rs](../../examples/slab_basic.rs)-д харагдана.

## Интерфейс

### Нэвтэрсэн холбоос зэрэглэл

`LinkTarget` нь дотоод `LinkNode`-ийн баит зай `NODE_OFFSET`-ийг заана; утга зэрэгслэд орсон дараа тогтмол хаягаа хадгалах ёстой, тоглолгоо `Box` ба pin-ээр хийнэ.

`IntrusiveList<T>` элементийг эзэлдэггүй, зөвхөн зангилааны зааглагчийг өөрчлөнө.

- `new` / `is_empty`: хоосон зэрэглэл үүсгэх болон хоосон эсвэл үүг шалгах.
- `push_back` / `push_front`: сүүлд эсвэл үүрнд зэрэглэх, дуудагч зорилго тогтмол байх, бусад зэрэглэлд байхгүй байхыг баталгаажуулна.
- `peek_front` / `peek_back`: үүр болон сүүлийн зорилгыг унших, зэрэгслээс хасахгүй.
- `pop_front` / `pop_back`: зэрэгслээс хасаж зорилгыг буцаана.
- `remove`: тогтмол хугацаагаар тодорхой зорилгыг хасах, зэрэглэлд байхгүй бол `false` буцана.
- `detach_all`: тогтмол хугацаагаар бүхэн зэрэглэлийг авч, анхны зэрэглэл хоосорно.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: шүдрүүр зэрэглэлийн сүүлд энэ үеийн цэвэрлэлийн хязгаарыг тэмдэглэнэ, зөвхөн шүдрүүс үүртэй элементийг гаргана.

`DrainGuard::new` нь зэрэглэлийн сүүлд шүдрүүр барина, `pop_next` нь шүдрүүс үүртэй элементийг дараагаар буцана; guard-ийн устгагч шүдрүүргийг хасна. Цэвэрлэх үед дахин дуудлага зөвхөн `push_back` эсвэл `remove` хийж чадна, шинэ элемент шүдрүүс хойш орно, энэ үеийг уртлуулэхгүй.

### Явцдах цогуур

`SlotState` нь `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` ба `OrphanNotif`.

`InFlightSlot` тогтмол 64 баит, төлөв болон хамгаалалтгүй тэмдэглэгээ нэг баитайд нийлж байрлана.

- `new`: тодорхой үедийн хоосон цогуур үүсгэх.
- `arm`: цогуур хоосноос `Submitted`-д шилжих, үйлдлийн төрөл ба туслах тэмдэглэгээг бичих.
- `register_waker` / `complete` / `complete_notif`: хүлээлэгчийг бүртгэх, дүгдэлгийг хэрэгжүүлэх; хоёр үет үйлдэл эхлээд `PendingNotif`-д орно, хоёр дахь хэсэг дүгдсэн үед сэргээх.
- `take_result`: дүгдсэн дараа үр дүний код болон дүгдэлтийн тэмдэглэгээг авах.
- `abandon`: даалгавар хаягдсан үед ачааллыг шилжүүлэх; хэмжээ 24 баитээс хэтрэхгүй, эвэрлэлт 8 баитээс хэтрэхгүй ачаалалыг дотоод хадгална, бусдыг хайрцаглая, дүгдэлэг ирсэн үед л устгагч ажиллана, `true` буцагдвал цогуурыг шууд чөлөөлж болно.
- `abandon_keep_ctx`: kernel контекст давхралтыг барьж байх үед зөвхөн төлөвийг өөрчлөх, ачааллыг бичдэггүй.
- `reset_free`: цогуурыг цэвэрлэж үеийг урагшуулах; үеийн дундаж дууссан үед дахин ашиглах боломжгүй гэж мэдэгнэ.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: төлөв, тэмдэглэгээ болон үеийг унших.
- `ctx_raw_ptr` / `raw_ctx_ptr`: контекстийн дорой хаягийг авах; `gen_raw` / `is_free_raw` нь санамж үүсгэхгүйгээр үе болон хоосон төлөвийг уншдаг.

`SlotCtx` нь 32 баитын нэгдэл, 0 зай цогуурын хаягтай нийлнэ.

- `empty` / `is_inline`: хоосон контекст үүсгэх, ачаалалыг дотоод хадгалах боломжтой эсэхийг тодорхойлох.
- `raw_ptr`: платформд өгөх 32 баитын дорой хараа.
- `store_orphan` / `drop_orphan`: хамгаалалтгүй ачааллыг бичиж устгагчийг байрлуулах, эсвэл эзэн цөм дээр чөлөөлөх.

`SlotKey` нь `idx` ба `r#gen`-ээр бүрдэнэ, `encode` / `decode` нь 64-битийн үсэг ба түлхүүрийн хооронд хувиргах. `CompleteAction` нь `None`, `Wake` ба `ReleaseSlot`.

### Хуудсан самбар

`PagedSlab` нь 4KB хуудсаар 64 явцдах цогуурыг удирдана, `SLOT_PER_PAGE` нь нэг хуудасны цогуурын тоо, `Page` нь хуудсийн бүтцийн төрөл, компилацийн үед 4096 баит, 4096-д эвэрлэгдсэн гэдэг баталгаажигдана.

- `new` / `with_min_keep_page`: хүсэг үүсгэх, дорой хадгалах хуудасны тоог тодорхойлох.
- `alloc` / `free`: дүүргэсэн цогуур өгч түлхүүр буцаах, эсвэл түлхүүрээр чөлөөлөх; үеийн дундаж дууссан цогуур татагдана, хоосон бит зургийн руу буцахгүй.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: түлхүүрээр дорой зааглагч, хуваалцсан хараа эсвэл даатгагдсан хараа авах; хугацаа дууссан түлхүүр `None` буцана.
- `reclaim_idle`: монотон наносекунд цагийг хүлээн авах, EWMA зорилтоор бүрэн хоосон хуудсыг чөлөөлж хуудасны тоог буцаах.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: идэвхтэй цогуурын тоо, идэвхтэй хуудасны тоо, эзэлсэн баит болон шинэ хуудасны үеийн эхлэл.

### Бэлэн хүсэг

`ReadyTable` нь 64 цогуурт хэсгээр тодорхойлогчийн төлөвийг хадгална, `READY_PER_SEG` нь нэг хэсгийн цогуурын тоо.

- `new` / `with_min_keep_seg`: хүсэг үүсгэх, дорой хадгалах хэсгийн тоог тодорхойлох.
- `register` / `unregister`: тодорхойлогчийг бүртгэж `ReadyKey` буцаах, эсвэл түлхүүрээр цэглэж үеийг урагшуулах; сүүлд чөлөөлөгдсөн цогуур эхлээд өгөгдөнө, бусад хамгийн доод хоосон цогуурыг авна.
- `mark_ready`: бэлэн бидууд болон уншах баит заалгыг нэгтгэж, унших болон бичих талын сэргээгдсэн хүлээлэгчдийг буцаана.
- `take_rd_hint` / `peek_rd_hint`: уншах баит заалгыг авах эсвэл унших, хугацаа дууссан түлхүүр `None` буцана.
- `poll_read` / `poll_write`: бэлэн бол кэш mask-ийг буцаана, өөр бол одоо хүлээлэгчийг бүртгэж `Pending` буцаана; хугацаа дууссан түлхүүр `Ready(None)` буцана.
- `clear_ready`: тодорхой бэлэн бидуудыг хасах; уншах бидийг цэвэрлэх үед баит заалгыг мөн ордуулна.
- `reclaim_idle`: бүрэн хоосон хэсгүүдийг чөлөөлж хэсгийн тоог буцаах, татсан цогууртэй хэсэг хэвээр үлдэнэ.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: дорой зааглагч болон идэвхтэй статистикийн мэдээ.

`ReadyMask` нь түгжигдсэн 4-битийн олонлог (`u8`-ээр хадгалдаг), `EMPTY`, `READ`, `WRITE`, `EOF` ба `ERR` нь тогтмол бидууд; `from_raw` нь мэдэгдэхгүй бидуудыг ордуулна, `raw`, `is_empty`, `has`, `has_any`, `union` ба `without` нь бит ажиллагаа өгнө, мөн `BitOr`, `BitOrAssign` ба `BitAnd`-ийг хэрэгжүүлнэ.

`ReadyKey` нь `idx` ба `r#gen`-ээр бүрдэнэ, `encode` / `decode` нь 64-битийн үсэг ба түлхүүрийн хооронд хувиргах. Үед `GEN_MAX` (2³¹ − 1)-ээс хэтрэхгүй, дээд хязгаард хүрсэн цогуур татагдана, цаашид өгөгдөхгүй. `ReadySlot` нь `new`, `r#gen`, `rd_hint` ба `ready_mask`-ийг өгнө.
