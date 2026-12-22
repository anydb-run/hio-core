[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio ແມ່ນຊັ້ນພື້ນຖານທີ່ໃຊ້ຫນ່ວຍຄວາມຈຳຕໍ່າຂອງ runtime, ສະໜອງສາມໂຄງສ້າງໃຫ້ event loop ແບບ single-core: ລະບົບຄິວລໍຖ້າແບບ intrusive, ໃບຊ່ອງ (slot) ທີ່ຢູ່ລະຫວ່າງການດຳເນີນການທີ່ຈັດການເປັນໜ້າ, ແລະ ຕາຕະລາງທີ່ cache ສະຖານະຄວາມພ້ອມຂອງ descriptor.

ການເອີ້ນລະບົບແບບ completion ຈະຖື buffer ແລະ ໂຄງສ້າງ platform ໄວ້ຈົນກວ່າຈະ return, ແຕ່ task ອາດຈະຖືກ cancel ກ່ອນ; scheduler ຍັງຕ້ອງ drain waker ຕາມລຳດັບ FIFO, ແລະ ເກັບ edge event ທີ່ kernel ລາຍງານພຽງຄັ້ງດຽວໄວ້ຝັ່ງ user. ທັງສາມໂຄງສ້າງເປັນຂອງ core ດຽວເທົ່ານັ້ນ, ບໍ່ແບ່ງປັນຂ້າມ thread.

## ລັກສະນະຫຼັກ

- ລະບົບຄິວລໍຖ້າແບບ intrusive: `LinkNode` ມີຂະໜາດ 16 ໄບຕ໌, ກຳນົດຕຳແໜ່ງດ້ວຍ pointer ກ່ອນ/ຫຼັງ ແລະ offset ຄົງທີ່; linked list ບໍ່ຖື element, `DrainGuard` ໃຊ້ sentinel ເພື່ອ drain FIFO ຢ່າງປອດໄພຕໍ່ reentrancy, callback ສາມາດ enqueue ຕໍ່ຫຼັງ sentinel ໄດ້.
- in-flight slot: `InFlightSlot` ມີຂະໜາດ 64 ໄບຕ໌ພໍດີ, `SlotCtx` ຢູ່ທີ່ offset 0, ໂຄງສ້າງ platform overlay ສາມາດສົ່ງທີ່ຢູ່ຂອງ slot ໃຫ້ kernel ໂດຍກົງ.
- orphan payload: ເມື່ອ cancel, payload ທີ່ມີຂະໜາດບໍ່ເກີນ 24 ໄບຕ໌ ແລະ alignment ບໍ່ເກີນ 8 ໄບຕ໌ ຈະຖືກເກັບແບບ inline, payload ອື່ນໆຈະຖືກ box; ທັງສອງຈະຖືກປ່ອຍຕອນ completion ມາຮອດ, ການ destruct ຍັງຢູ່ core ເຈົ້າຂອງ.
- paged slab: ແຕ່ລະໜ້າມີ 4KB, ບັນຈຸ 64 slot, bitmap ສອງລະດັບ `u64` ໃຊ້ `trailing_zeros` ຄັ້ງລະໜຶ່ງເພື່ອຊອກຫາໜ້າວ່າງ ແລະ slot ວ່າງ.
- ການຄືນຄວາມຈຳແບບ adaptive: `PagedSlab::reclaim_idle` ໃຊ້ EWMA ແບບຈຳນວນເຕັມເພື່ອປະເມນຈຳນວນ slot ທີ່ active, ປ່ອຍສະເພາະໜ້າທີ່ mask ເຕັມທັງໝົດ.
- ປ້ອງກັນ ABA: ລະຫັດ generation ສູງສຸດຂອງໜ້າທີ່ຖືກຄືນຈະຍົກ `gen_floor` ແບບ monotonic, ໜ້າໃໝ່ເລີ່ມຈາກ generation ທີ່ສູງກວ່າ, completion ທີ່ມາຊ້າ จะບໍ່ຕົກໃສ່ slot ທີ່ຖືກນຳມາໃຊ້ຄືນ.
- ready cache: `ReadySlot` ບໍ່ເກີນ 48 ໄບຕ໌, ເກັບ `ReadyMask`, ຈຳນວນໄບຕ໌ທີ່ອ່ານໄດ້ ແລະ waker ຂອງຝັ່ງ read ແລະ write; ການຄືນ segment ກໍ່ຕ້ອງການໃຫ້ slot ວ່າງທັງໝົດ.
- ການກວດສອບການມີຊີວິດດ້ວຍການປຽບທຽບຄັ້ງດຽວ: slot ວາງ generation ຕາມເດີມໄວ້ໃນ 32 ບິດຕໍ່າຂອງ word 64 ບິດ, ບິດສູງສຸດເກັບໄວ້ເປັນທີ່ໝາຍ free; key ທີ່ເກີນ `GEN_MAX` ຈະຖືກປະຕິເສດກ່ອນ, ການປຽບທຽບຄັ້ງດຽວກໍ່ຕັດສິນໄດ້ວ່າຍັງມີຊີວິດຫຼືບໍ່, slot ວ່າງ, slot ທີ່ເລີກໃຊ້ ແລະ entry ໃນ directory ວ່າງ ຈະບໍ່ກົງກັບ key ໃດໆ, ເຫດການທີ່ມາຊ້າ ແລະ key ປອມ ຈະເຂົ້າບໍ່ໄດ້.
- cache ຂອງ slot ລ່າສຸດ: slot ທີ່ຖືກສົ່ງມອບ ຫຼື ປ່ອຍລ່າສຸດ ພ້ອມທີ່ຢູ່ ແລະ key ຈະຢູ່ໃນຕາຕະລາງ, ການລົງທະບຽນ ແລະ ຍົກເລີກຂອງມັນບໍ່ອ່ານ directory ແລະ ບໍ່ແຕະ bitmap; ຕອນປິດ connection ຈະ hit ພໍດີ cache line ທີ່ໄດ້ prewarm ຕອນ accept connection.
- ບໍ່ມີ dependency ພາຍນອກ: ໃຊ້ພຽງ standard library ແລະ layout assertion ຂອງ `hio_trait`, ບໍ່ນຳເຂົ້າ lock, atomic ຫຼື ປະເພດຂໍ້ມູນທີ່ແບ່ງປັນຂ້າມ core.
- layout ຕອນ compile: ໂຄງສ້າງສຳຄັນຖືກກຳນົດຂະໜາດໄບຕ໌ ແລະ alignment ດ້ວຍ `assert_size!` ແລະ `assert_align!`.

## ໂຄງສ້າງໄຟລ໌

- `src/lib.rs`: ການ export module, ປະເພດສາທາລະນະທັງໝົດ import ຈາກ crate root.
- `src/list.rs`: `LinkNode`, `IntrusiveList` ແລະ `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` ຂະໜາດ 64 ໄບຕ໌, generation key ແລະ context ຂອງ orphan payload.
- `src/paged.rs`: ໜ້າ 4KB, bitmap ສອງລະດັບ ແລະ ການຄືນໜ້າລະດັບ page.
- `src/ready.rs`: ready slot ຂະໜາດບໍ່ເກີນ 48 ໄບຕ໌, segment directory ແລະ ready cache.
- `examples/slab_basic.rs`: demo ຄົບຖ້ວນທີ່ສາມາດຮັນໄດ້.

## ການນຳໃຊ້ ແລະ ອິນເຕີເຟສ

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

ເບິ່ງ demo ຄົບຖ້ວນໄດ້ທີ່ [examples/slab_basic.rs](../../examples/slab_basic.rs).

## ອິນເຕີເຟສ

### ລາຍການແບບ intrusive

`LinkTarget` ລະບຸ byte offset `NODE_OFFSET` ຂອງ `LinkNode` ທີ່ຝັງຢູ່ພາຍໃນ; ເມື່ອ value ເຂົ້າລາຍການແລ້ວ ຕ້ອງຮັກສາທີ່ຢູ່ຄົງທີ່, demo ໃຊ້ `Box` ບວກ pin ເພື່ອເຮັດ.

`IntrusiveList<T>` ບໍ່ເປັນເຈົ້າຂອງ element, ພຽງແຕ່ຂຽນຄືນ pointer ຂອງ node.

- `new` / `is_empty`: ສ້າງ list ຫວ່າງ ແລະ ກວດວ່າວ່າງ.
- `push_back` / `push_front`: ເພີ່ມເຂົ້າທາງຫາງ ຫຼື ທາງຫົວ, ຜູ້ເອີ້ນຕ້ອງຮັບປະກັນວ່າ target ຄົງທີ່ ແລະ ບໍ່ຢູ່ໃນ list ອື່ນ.
- `peek_front` / `peek_back`: ອ່ານ target ຫົວ/ທ້າຍ ໂດຍບໍ່ຖອດອອກຈາກ list.
- `pop_front` / `pop_back`: ຖອດອອກຈາກ list ແລ້ວ return target.
- `remove`: ຖອດ target ທີ່ກຳນົດໃນເວລາຄົງທີ່, ຖ້າບໍ່ໄດ້ຢູ່ໃນ list ຈະ return `false`.
- `detach_all`: ຖອດທັງ list ອອກໃນເວລາຄົງທີ່, list ເດີມຈະຖືກເຮັດໃຫ້ຫວ່າງ.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel ຢູ່ທ້າຍ list ໝາຍຂອບເຂດການ drain ຮອບນີ້, ຈະ pop ສະເພາະ element ກ່ອນ sentinel.

`DrainGuard::new` ຕິດ sentinel ທີ່ທ້າຍ list, `pop_next` ຈະ return element ກ່ອນ sentinel ຕາມລຳດັບ; ເມື່ອ guard destruct ຈະຖອດ sentinel ອອກ. ໃນລະຫວ່າງການ drain callback ສາມາດ `push_back` ຫຼື `remove` ໄດ້ເທົ່ານັ້ນ, element ໃໝ່ຈະຕົກຢູ່ຫຼັງ sentinel ແລະ ບໍ່ຂະຫຍາຍຮອບນີ້.

### in-flight slot

`SlotState` ປະກອບມີ `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` ແລະ `OrphanNotif`.

`InFlightSlot` ມີຂະໜາດຄົງທີ່ 64 ໄບຕ໌, state ແລະ orphan flag ຖືກອັດລວມໃນໄບຕ໌ດຽວກັນ.

- `new`: ສ້າງ slot ຫວ່າງທີ່ມີ generation ຕາມກຳນົດ.
- `arm`: slot ຈາກຫວ່າງປ່ຽນເປັນ `Submitted`, ບັນທຶກປະເພດ operation ແລະ auxiliary flag.
- `register_waker` / `complete` / `complete_notif`: ລົງທະບຽນ waker, ນຳ completion ມາໃຊ້; operation ແບບສອງຂັ້ນຕອນຈະເຂົ້າ `PendingNotif` ກ່ອນ, ແລ້ວຂັ້ນຕອນທີສອງຈະ wake.
- `take_result`: ຫຼັງ completion ແລ້ວ ດຶງ result code ແລະ completion flag ອອກ.
- `abandon`: ເມື່ອ task ຖືກຖິ້ມ ຈະມອບ payload; payload ຂະໜາດບໍ່ເກີນ 24 ໄບຕ໌ ແລະ alignment ບໍ່ເກີນ 8 ໄບຕ໌ ເກັບແບບ inline, ທີ່ເຫຼືອ box, ຈະ destruct ຕອນ completion ມາຮອດ, return `true` ໝາຍຄວາມວ່າ slot ສາມາດປ່ອຍໄດ້ທັນທີ.
- `abandon_keep_ctx`: ເມື່ອ kernel ຍັງຖືໂຄງສ້າງ context overlay ຢູ່ ຈະປ່ຽນສະເພາະ state, ບໍ່ຂຽນ payload.
- `reset_free`: ລ້າງ slot ແລະ ເພີ່ມ generation; ເມື່ອ generation ໝົດ ຈະລາຍງານວ່ານຳມາໃຊ້ຄືນບໍ່ໄດ້.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: ອ່ານ state, flag ແລະ generation.
- `ctx_raw_ptr` / `raw_ctx_ptr`: ຂໍທີ່ຢູ່ດິບຂອງ context; `gen_raw` / `is_free_raw` ອ່ານ generation ແລະ free state ໂດຍບໍ່ສ້າງ reference.

`SlotCtx` ເປັນ union ຂະໜາດ 32 ໄບຕ໌, offset 0 ກົງກັບທີ່ຢູ່ຂອງ slot.

- `empty` / `is_inline`: ສ້າງ context ຫວ່າງ, ກວດວ່າ payload ສາມາດເກັບແບບ inline ໄດ້ຫຼືບໍ່.
- `raw_ptr`: ມອບ view ດິບ 32 ໄບຕ໌ ໃຫ້ platform.
- `store_orphan` / `drop_orphan`: ຂຽນ orphan payload ແລະ ຕິດ destructor, ຫຼື ປ່ອຍຢູ່ core ເຈົ້າຂອງ.

`SlotKey` ປະກອບດ້ວຍ `idx` ແລະ `r#gen`, `encode` / `decode` ແປງລະຫວ່າງ word 64 ບິດ ກັບ key. `CompleteAction` ມີ `None`, `Wake` ແລະ `ReleaseSlot`.

### Paged slab

`PagedSlab` ຈັດການ 64 in-flight slot ດ້ວຍໜ້າ 4KB, `SLOT_PER_PAGE` ແມ່ນຈຳນວນ slot ຕໍ່ໜ້າ, `Page` ແມ່ນປະເພດ layout ຂອງໜ້າ, ມີ compile-time assertion ວ່າມີຂະໜາດ 4096 ໄບຕ໌ ແລະ alignment 4096.

- `new` / `with_min_keep_page`: ສ້າງ table, ແລະ ກຳນົດຈຳນວນໜ້າທີ່ເກັບໄວ້ຢ່າງໜ້ອຍ.
- `alloc` / `free`: ຈັດສັນ slot ທີ່ໂຫຼດແລ້ວ ແລະ return key, ຫຼື ປ່ອຍຕາມ key; slot ທີ່ generation ໝົດຈະ retire, ບໍ່ກັບໄປ bitmap ຫວ່າງອີກ.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: ຂໍ raw pointer, shared view ຫຼື exclusive view ຕາມ key; key ທີ່ໝົດອາຍຸຈະ return `None`.
- `reclaim_idle`: ຮັບ monotonic nanosecond clock, ປ່ອຍໜ້າທີ່ຫວ່າງທັງໝົດຕາມເປົ້າໝາຍ EWMA ແລະ return ຈຳນວນໜ້າ.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: ຈຳນວນ slot ທີ່ active, ຈຳນວນໜ້າທີ່ active, ຈຳນວນໄບຕ໌ທີ່ໃຊ້, ແລະ ຈຸດເລີ່ມ generation ຂອງໜ້າໃໝ່.

### Ready table

`ReadyTable` ເກັບ state ຂອງ descriptor ເປັນ segment ລະ 64 slot, `READY_PER_SEG` ແມ່ນຈຳນວນ slot ຕໍ່ segment.

- `new` / `with_min_keep_seg`: ສ້າງ table, ແລະ ກຳນົດຈຳນວນ segment ທີ່ເກັບໄວ້ຢ່າງໜ້ອຍ.
- `register` / `unregister`: ລົງທະບຽນ descriptor ແລະ return `ReadyKey`, ຫຼື ຍົກເລີກຕາມ key ແລະ ເພີ່ມ generation; slot ທີ່ຖືກປ່ອຍລ່າສຸດຈະຖືກສົ່ງມອບກ່ອນ, ທີ່ເຫຼືອຈະເລືອກ slot ຫວ່າງທີ່ຕໍ່າສຸດ.
- `mark_ready`: ລວມ ready bit ກັບແຈ້ງເຕືອນຈຳນວນໄບຕ໌ທີ່ອ່ານໄດ້, return waker ທີ່ຖືກປຸກຂອງຝັ່ງ read ແລະ write.
- `take_rd_hint` / `peek_rd_hint`: ດຶງ ຫຼື ອ່ານ hint ຈຳນວນໄບຕ໌ທີ່ອ່ານໄດ້, key ທີ່ໝົດອາຍຸ return `None`.
- `poll_read` / `poll_write`: ຖ້າ ready ແລ້ວ ຈະ return cached mask, ຖ້າບໍ່ດັ່ງນັ້ນ ຈະ ລົງທະບຽນ waker ປັດຈຸບັນ ແລະ return `Pending`; key ທີ່ໝົດອາຍຸ return `Ready(None)`.
- `clear_ready`: ລຶບ ready bit ທີ່ກຳນົດ; ເມື່ອລຶບ readable bit ຈະ ຖິ້ມ byte hint ພ້ອມກັນ.
- `reclaim_idle`: ປ່ອຍ segment ທີ່ຫວ່າງທັງໝົດ ແລະ return ຈຳນວນ segment, segment ທີ່ມີ slot ຂອງການລາອອກ (retired) ຈະຖືກເກັບໄວ້.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: raw pointer ແລະ statistics ການເຮັດວຽກ (live).

`ReadyMask` ເປັນຊຸດ 4 ບິດແບບປິດ (ເກັບເປັນ `u8`), `EMPTY`, `READ`, `WRITE`, `EOF` ແລະ `ERR` ເປັນບິດຄົງທີ່; `from_raw` ຈະຖິ້ມບິດທີ່ບໍ່ຮູ້ຈັກ, `raw`, `is_empty`, `has`, `has_any`, `union` ແລະ `without` ສະໜອງການດຳເນີນການບິດ, ພ້ອມກັນນັ້ນກໍ່ implement `BitOr`, `BitOrAssign` ແລະ `BitAnd`.

`ReadyKey` ປະກອບດ້ວຍ `idx` ແລະ `r#gen`, `encode` / `decode` ແປງລະຫວ່າງ word 64 ບິດ ກັບ key. generation ບໍ່ເກີນ `GEN_MAX` (2³¹ − 1), slot ທີ່ຮອດຄະແນດຈະ retire ແລະ ບໍ່ຖືກສົ່ງມອບອີກ. `ReadySlot` ສະໜອງ `new`, `r#gen`, `rd_hint` ແລະ `ready_mask`.
