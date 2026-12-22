[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

ក្រ័មមូលដ្ឋានដែលប្រើ memory ទាប របស់ hio runtime ដែលផ្តល់រចនាសម្ព័ន្ធ ៣ ដល់ event loop មួយ core ៖ ខ្សែងរង់ចាំ intrusive ខ្នាត in-flight ដែលគ្រប់គ្រងដោយ pagination និងតារាង cache ស្ថានភាព ready របស់ descriptor។

Syscall ប្រភេទ completion រក្សាទុក buffer និងរចនាសម្ព័ន្ធ platform រហូតដល់មុន return ប៉ុន្តែ task អាចត្រូវ cancel ជាមុនសិន៖ scheduler ត្រូវ drain waker តាមលំដាប់ FIFO ហើយរក្សា edge event ដែល kernel របាយតែម្តង ដាក់នៅខាង user-space។ រចនាសម្ព័ន្ធ ៣ ទាំងនេះស្ថិតនៅមួយ core តែមួយ មិន share រវាង thread ទេ។

## លក្ខណៈសម្បតិភុសំខាន់

- ខ្សែងរង់ចាំ intrusive៖ `LinkNode` ប្រើ 16 byte ទ្រង់វាត្រូវបានកំណត់ដោយ pointer មុខ-ក្រោយ និង offset ថេរ៖ ខ្សែងមិន hold element ទេ ហើយ `DrainGuard` ប្រើ sentinel ដើម្បី drain FIFO ឥតឧបសគ្គ reentrant ហើយ callback អាចបន្ត push បន្ទាប់ពី sentinel។
- ខ្នាត in-flight៖ `InFlightSlot` កំណត់ 64 byte ឥតខ្ចះ `SlotCtx` ស្ថិតនៅ offset 0 រចនាសម្ព័ន្ធ platform overlay អាច give slot address ផ្ទាល់ទៅ kernel។
- Payload មិនមែនរបស់អ្នកណា (orphan)៖ ពេល cancel payload ដែល size មិនលើស 24 byte និង alignment មិនលើស 8 byte ត្រូវ inline ទុក ចំណែក payload ផ្សេងទៀតត្រូវ box ទុក៖ ទាំងពីរត្រូវបាន release ពេល completion មកដល់ ប៉ុន្តែ destructor នៅតែនៅ core ម្ចាស់។
- Paged slab៖ មួយ page 4KB ដ៏រក្សា slot 64 ទេ វីតូប្រឡង `u64` ពីរដង ប្រើ `trailing_zeros` ម្តងមួយដង ដើម្បីរក empty page និង empty slot។
- ការ recycle ដោយស្វ័យប្រវត្តិ៖ `PagedSlab::reclaim_idle` ប្រើ integer EWMA ដើម្បី estimate ចំនួន active slot ហើយ release តែ page ដែល mask ពេញ។
- ការគ្រប់គ្រង ABA៖ ការ recycle page ដែលលើស ធ្វើឱ្យ `gen_floor` monotonic ឡើង ចំណែក page ថ្មីចាប់ផ្តើមពី generation ខ្ពស់ជាង ចំណែក completion ពេលខ្លះ មិន hit slot ដែល reuse ទេ។
- ការ cache ready៖ `ReadySlot` មិនលើស 48 byte រក្សាទុក `ReadyMask` ចំនួន byte ដែលអាចអាន ហើយ waker នៃខាង read និង write៖ ការ recycle ក្នុង segment ក៏តម្រូវឱ្យ slot ទាំងអស់ទទេដែរ។
- ការសម្រង់សម្គាល់ស្ថានភាពដោយ compare ម្តងទៀត៖ slot ដាក់ generation ដូចគ្នាក្នុង 32 bit ខាងក្រោមនៃ word 64-bit ដណ្តើម bit ខ្ពស់ជាងគេជា flag ទទេ៖ key ដែលលើស `GEN_MAX` ត្រូវ reject ជាមុន ហើយ compare ម្តងឯងក៏ដឹងបានថាស្ថិតនៅឬទេ slot ទទេ slot ដែល retired និង directory entry ទទេ មិន match key ណាទេ ចំណែក event ពេលខ្លះ និង key ឈ្លានភាន មិនចូលបានទេ។
- ការ cache slot ថ្មីៗ៖ slot ដែលកំណត់ ឬ release ថ្មីៗ រួមជាមួយ address និង key នៅតែក្នុង table ការ register និង unregister របស់វាមិនត្រូវការ read directory មិនប៉ះ bitmap៖ ពេល close connection វា hit cache line ដែល warm ឡើងពេល accept connection។
- គ្មាន dependency ខាងក្រៅ៖ ប្រើតែ standard library និង layout assertion របស់ `hio_trait` មិន introduce lock atomic ឬ type ដែល share រវាង core ទេ។
- Layout ក្នុង compile time៖ រចនាសម្ព័ន្ធសំខាន់ ត្រូវបាន fixed size និង alignment ដោយ `assert_size!` និង `assert_align!`។

## រចនាសម្ព័ន្ធ ឯកសារ

- `src/lib.rs`៖ module export គ្រប់ public type ត្រូវបាន import ពី root របស់ crate។
- `src/list.rs`៖ `LinkNode` `IntrusiveList` និង `DrainGuard`។
- `src/slot.rs`៖ `InFlightSlot` 64 byte generation key និង orphan payload context។
- `src/paged.rs`៖ page 4KB រចនាសម្ព័ន្ធ bitmap ពីរដង និង recycle ក្នុងម៉ាត្រង់ page។
- `src/ready.rs`៖ ready slot មិនលើស 48 byte ចងក្រង់ segment និង cache ready។
- `examples/slab_basic.rs`៖ demo ពេញលើញដែលអាច run បាន។

## ការប្រើប្រាស់ និង interface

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

Demo ពេញលើញ មើល [examples/slab_basic.rs](../../examples/slab_basic.rs)។

## Interface

### ខ្សែង intrusive

`LinkTarget` បង្ហាញ byte offset `NODE_OFFSET` នៃ `LinkNode` ដែល embed៖ តម្លៃ ម្តងមួយចូល ខ្សែង ត្រូវ maintain address ថេរ demo ប្រើ `Box` ជាមួយ pin ដើម្បីធ្វើឱ្យទៅរួច។

`IntrusiveList<T>` មិន own element ទេ គ្រាន់តែ rewrite pointer នៃ node។

- `new` / `is_empty`៖ បង្កើត ខ្សែង ទទេ និង ពិនិត្យថា ទទេ ឬ អត់។
- `push_back` / `push_front`៖ ដាក់ ចូល ខ្សែង បញ្ចុរ ឬ ខាងមុខ អ្នក ហៅ ត្រូវ ធានា ថា គោលបំណង ថេរ និង មិន ចូល ខ្សែង ផ្សេង ទៀត។
- `peek_front` / `peek_back`៖ អាន គោលបំណង ខាងមុខ ឬ ខាងក្រោយ ដោយ មិន ដក ចេញ ពី ខ្សែង។
- `pop_front` / `pop_back`៖ ដក ចេញ ពី ខ្សែង និង បង្វិញ គោលបំណង។
- `remove`៖ ដក គោលបំណង បញ្ជាក់ ដោយ O(1) ប្រសិន មិន ចូល ខ្សែង វិញ បង្វិញ `false`។
- `detach_all`៖ យក ខ្សែង ទាំងមូល ដោយ O(1) ខ្សែង ដើម ទទេ។
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`៖ sentinel ដាក់ នៅ បញ្ចុរ ខ្សែង ដើម្បី កំណត់ ព្រំដែន ដង បច្ចុប្បន្ន របស់ ការ drain ហើយ pop តែ គោល ដែល នៅ មុន sentinel។

`DrainGuard::new` ដាក់ sentinel នៅ បញ្ចុរ ខ្សែង `pop_next` បង្វិញ គោល នៅ មុន sentinel តាម លំដាប់ ពេល guard ត្រូវ ដោះ ចេញ នោះ sentinel ក៏ ត្រូវ ដក ចេញ ដែរ។ ពេល កំពុង drain callback អាច តែ `push_back` ឬ `remove` គោល ថ្មី ស្ថិត នៅ ក្រោយ sentinel មិន បន្ថយ ដង បច្ចុប្បន្ន ទេ។

### ខ្នាត in-flight

`SlotState` មាន `Free` `Submitted` `Waiting` `PendingNotif` `Completed` `Orphan` និង `OrphanNotif`។

`InFlightSlot` កំណត់ 64 byte ស្ថានភាព និង orphan flag ដាក់ ក្នុង មួយ byte តែមួយ។

- `new`៖ បង្កើត slot ទទេ ដែល កំណត់ ដោយ generation បង្ហាញ។
- `arm`៖ slot ផ្លាស់ ពី ទទេ ទៅ `Submitted` រក្សា ទុក ប្រភេទ operation និង auxiliary flag។
- `register_waker` / `complete` / `complete_notif`៖ register waker ដាក់ ការ complete ចុះ ប្រើ៖ operation ពីរ សំណាង ដំបូង ចូល `PendingNotif` សំណាង ទី ២ complete ទើប បង្កើត wake។
- `take_result`៖ បន្ទាប់ ពី complete យក មក result code និង flag របស់ ការ បាន បញ្ចប់។
- `abandon`៖ ពេល task ត្រូវ បោះ ចោល យើង transfer payload៖ payload ដែល size មិនលើស 24 byte និង alignment មិនលើស 8 byte ត្រូវ inline ទុក ចំណែក ផ្សេង ទៀត ត្រូវ box ទុក៖ ពេល complete មកដល់ ទើប destruct វិញ ប្រសិន វិញ `true` មាន ច្បាប់ ថា slot អាច release ភ្លាម។
- `abandon_keep_ctx`៖ ពេល kernel នៅ តែ hold context overlay structure គ្រាន់ តែ ផ្លាស់ ទ្បាប់ មិន រក្សា ទុក payload។
- `reset_free`៖ ដុះ ទំា slot ហើយ advance generation៖ ប្រសិន បើ generation អស់ វា report ថា មិន អាច reuse ទៀត។
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`៖ អាន ស្ថានភាព flag និង generation។
- `ctx_raw_ptr` / `raw_ctx_ptr`៖ យក មក raw address របស់ context៖ `gen_raw` / `is_free_raw` អាន generation និង ស្ថានភាព ទទេ ដោយ មិន បង្ក reference។

`SlotCtx` ជា union 32 byte ដែល offset 0 ស្មើ តាម តាម slot address។

- `empty` / `is_inline`៖ បង្កើត context ទទេ ហើយ កំណត់ ថា payload អាច inline បាន ឬ អត់។
- `raw_ptr`៖ ផ្តល់ raw 32 byte view ទៅ កាន់ platform។
- `store_orphan` / `drop_orphan`៖ រក្សា ទុក orphan payload និង install destructor ឬ release នៅ លើ core ម្ចាស់។

`SlotKey` រៀប ចំ ដោយ `idx` និង `r#gen` `encode` / `decode` ប្តូរ រវាង word 64-bit និង key៖ `CompleteAction` មាន `None` `Wake` និង `ReleaseSlot`។

### ក្របក់ paged slab

`PagedSlab` គ្រប់ គ្រង slot in-flight 64 ដោយ ប្រើ page 4KB `SLOT_PER_PAGE` ជា ចំនួន slot ក្នុង មួយ page `Page` ជា layout type នៃ page ដែល compile-time assertion ថា 4096 byte និង alignment 4096។

- `new` / `with_min_keep_page`៖ បង្កើត table និង កំណត់ ចំនួន page បាត់ បំផុត ដែល ត្រូវ keep។
- `alloc` / `free`៖ ចែក រាល់ ដាក់ slot ដែល បាន load ហើយ បង្វិញ key ឬ free ដោយ ប្រើ key៖ slot ដែល generation អស់ ត្រូវ retire មិន ត្រឡប់ ទៅ ក្នុង បូ ទ្បាប់ ទទេ ទៀត។
- `get_ptr_checked` / `get_checked` / `get_checked_mut`៖ យក មក raw pointer shared view ឬ exclusive view ដោយ ប្រើ key៖ key ដែល កន្លង ហើយ បង្វិញ `None`។
- `reclaim_idle`៖ ទទួល monotonic nanosecond clock ដោយ ប្រើ EWMA target ដើម្បី release page ទទេ ទាំងមូល ហើយ បង្វិញ ចំនួន page។
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`៖ ចំនួន active slot ចំនួន active page byte ដែល ប្រើ និង generation ចាប់ ផ្តើម នៃ page ថ្មី។

### តារាង ready

`ReadyTable` រក្សា ទុក ស្ថានភាព descriptor ក្នុង ចង្កោម ដែល មាន slot 64 `READY_PER_SEG` ជា ចំនួន slot ក្នុង មួយ ចង្កោម។

- `new` / `with_min_keep_seg`៖ បង្កើត table និង កំណត់ ចំនួន ចង្កោម បាត់ បំផុត ដែល ត្រូវ keep។
- `register` / `unregister`៖ register descriptor ហើយ បង្វិញ `ReadyKey` ឬ unregister ដោយ ប្រើ key ហើយ advance generation៖ slot ដែល ដោះ ចេញ ថ្មី ៗ ត្រូវ បាន ផ្តល់ ជា អាទិភាព ចំណែក ផ្សេង ទៀត យក slot ទទេ ដែល ទាប បំផុត។
- `mark_ready`៖ រួប រួម ready bit និង កំណត់ ចំនួន byte ដែល អាច អាន បង្វិញ waker ដែល បាន ដោះ កំណត់ នៃ ខាង read និង write។
- `take_rd_hint` / `peek_rd_hint`៖ យក មក ឬ អាន កំណត់ ចំនួន byte ដែល អាច អាន key ដែល កន្លង ហើយ បង្វិញ `None`។
- `poll_read` / `poll_write`៖ ប្រសិន បើ បាន ready ហើយ បង្វិញ cached mask មិន មែន register waker បច្ចុប្បន្ន ហើយ បង្វិញ `Pending`៖ key ដែល កន្លង ហើយ បង្វិញ `Ready(None)`។
- `clear_ready`៖ ដក ចេញ ready bit បង្ហាញ ហើយ ពេល clear readable bit ក៏ drop byte hint ដែរ។
- `reclaim_idle`៖ ដោះ ចេញ ចង្កោម ទទេ ទាំងមូល ហើយ បង្វិញ ចំនួន ចង្កោម ចង្កោម ដែល មាន slot ដែល បាន retire នៅ តែ hold។
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`៖ raw pointer និង វិភាគ តាម វិភាគ រវាង ភាព active។

`ReadyMask` ជា closed set 4 bit (រក្សា ទុក ជា `u8`) ដែល `EMPTY` `READ` `WRITE` `EOF` និង `ERR` ជា fixed bit៖ `from_raw` ដាក់ ចោល unknown bit ចំណែក `raw` `is_empty` `has` `has_any` `union` និង `without` ផ្តល់ bit operations ដោយ បន្ថែម ដាក់ ឱ្យ បំពេញ `BitOr` `BitOrAssign` និង `BitAnd`។

`ReadyKey` រៀប ចំ ដោយ `idx` និង `r#gen` `encode` / `decode` ប្តូរ រវាង word 64-bit និង key។ Generation មិន លើស `GEN_MAX` (2³¹ − 1) slot ដែល ដល់ គឺ ត្រូវ retire មិន ផ្តល់ ទៀត ទេ។ `ReadySlot` ផ្តល់ `new` `r#gen` `rd_hint` និង `ready_mask`។
