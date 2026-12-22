# hio_slab

hio လည်ပတ်စဉ်၏ မှတ်ဉာဏ်သုံးစွဲမှုနိမ့် အခြေခံအလွှာဖြစ်ပြီး၊ တစ်ကိုယ်တည်း event loop အတွက် ကိုယ်တိုင်ချိတ်ဆက်ထားသော စောင့်ဆိုင်းမှုကွင်းဆက်၊ စာမျက်နှာခွဲစီမံထားသော လုပ်ဆောင်နေဆဲ slot များ၊ edge backend များအကြား မျှဝေသည့် ready key များနှင့် signal subscription slot table တို့ကို ပံ့ပိုးပေးသည်။

completion system call များသည် ပြန်လာမည့်အချိန်အထိ buffer နှင့် platform structure များကို ဆက်လက်ထိန်းသိမ်းထားသော်လည်း task သည် ယင်းမတိုင်မီ ပယ်ဖျက်ခံရနိုင်သည်။ Scheduler သည်လည်း FIFO အစီအစဉ်အတိုင်း wake-up များကို အဆုံးထိဖယ်ရှားရမည်ဖြစ်ပြီး၊ kernel က တစ်ကြိမ်တည်းသာ အစီရင်ခံသော edge event များကို user side တွင် ဆက်လက်ထားရှိရမည်။ ဤ structure များအားလုံးသည် core တစ်ခုတည်းအတွက်သာ ဖြစ်ပြီး thread များကြား မျှဝေခြင်းမရှိပေ။

## စွမ်းဆောင်ရည် တိုင်းတာခြင်း

${ ./bench.md }

## Core Features

- Intrusive wait chain: `LinkNode` က 16 bytes တွက်၊ forward/backward pointers နဲ့ fixed offset ဖြင့် locate လုပ်တယ်။ List က elements တွေကို own မထားဘူး၊ `DrainGuard` က sentinel ဖြင့် reentrant-safe FIFO drain လုပ်ပေးတယ်၊ callback တွေက sentinel နောက်မှာ enqueue ဆက်လုပ်နိုင်တယ်။
- In-flight slots: `InFlightSlot` က 64 bytes အတိအကျ ဖြစ်တယ်၊ `SlotCtx` က offset 0 မှာ ရှိတယ်၊ platform overlay structures တွေက slot address ကို kernel ကို တိုက်ရိုက် hand-off လုပ်နိုင်တယ်။
- Orphan payloads: cancel ခံရတဲ့အခါ size ≤ 24 bytes နဲ့ alignment ≤ 8 bytes ရှိတဲ့ payload တွေက inline မှာ store လုပ်တယ်၊ ကျန်တာတွေက box လုပ်တယ်။ နှစ်မျိုးလုံး completion မရောက်မီအထိ release မလုပ်ဘူး၊ destructor တွေက owner core မှာ ဆက်ရှိတယ်။
- စာမျက်နှာခွဲ slab: စာမျက်နှာတစ်ခုလျှင် 4KB ဖြစ်ပြီး slot 64 ခုကို ထည့်သွင်းနိုင်သည်။ `hio_trait::BitDir` သည် ပထမ bitmap word ကို inline ထည့်သွင်းထားပြီး၊ `trailing_zeros` ကို တစ်ကြိမ်စီအသုံးပြု၍ ဟာကွက်ရှိသော စာမျက်နှာနှင့် slot များကို ရှာဖွေသည်။
- အလိုအလျောက် ပြန်လည်ယူဆောင်မှု: `PagedSlab::reclaim_idle` သည် `hio_trait::EwmaWatermark` ဖြင့် လှုပ်ရှားနေသော slot အရေအတွက်ကို ခန့်မှန်းပြီး၊ mask အားလုံးပြည့်နေသော စာမျက်နှာများကိုသာ ပြန်လည်ယူဆောင်သည်။
- ABA ကာကွယ်မှု: စာမျက်နှာများကို ပြန်လည်ယူဆောင်စဉ် wrap-around စည်းမျဉ်းအတိုင်း `gen_floor` ကို ရှေ့တိုးသည်။ စာမျက်နှာသစ်များသည် အပ်ဒိတ်လုပ်ထားသော generation မှ စတင်သဖြင့် နှောင့်နှေးစွာ ပြီးဆုံးသော လုပ်ဆောင်မှုများသည် ပြန်လည်အသုံးပြုသည့် slot များနှင့် မတိုက်ဆိုင်တော့ပေ။
- generation ခွဲထားသော သိပ်သည်း slot table: `GenSlab<T>` သည် `entry_li` ဖြင့် တန်ဖိုးများကို သိပ်သည်းစွာ သိမ်းဆည်းပြီး၊ ဟာကွက်ရှိသော index များကို linked list အဖြစ် slot များတွင် ချိတ်ဆက်ထားသည်။ `u64` payload အတွက် slot တစ်ခုလျှင် 16 byte သာ သုံးစွဲပြီး key ကို O(1) ဖြင့် ဖြေရှင်းနိုင်သည်။ `iter` / `iter_mut` တို့သည် key နှင့်အတူ iterate လုပ်နိုင်သည်။ generation သည် အမြင့်ဆုံးသို့ ရောက်သောအခါ 1 သို့ ပြန် wrap-around လုပ်သဖြင့် slot များကို အမြဲပြန်လည်အသုံးပြုနိုင်သည်။ `reset` / `drain` တို့သည် index တစ်ခုစီအတွက် သီးခြား next generation ကို သိမ်းဆည်းထားပြီး ပြန်လည်တည်ဆောက်စဉ် key အဟောင်းများသည် အသုံးမဝင်တော့ပေ။
- ပြားသော slot table: `Slab<T>` သည် `u32` index ဖြင့် လိပ်စာရှာဖွေပြီး တန်ဖိုးများကို ဆက်တိုက်သိမ်းဆည်းသည်။ ဟာကွက်ရှိသော index များကို slot များတွင် ချိတ်ဆက်ထားပြီး ထည့်သွင်းစဉ် အနီးဆုံး ဟာကွက်ကို ပြန်လည်အသုံးပြုသည်။ handle တွင် generation မပါဘဲ ရှိပြီး၊ reference count ဖြင့် ကာကွယ်ထားပြီးသား ပိုင်ရှင်က အသုံးပြုရမည်ဖြစ်သဖြင့် ပုံမှန်အခြေအနေတွင် allocation မလုပ်ပေ။
- weak hook table: `WeakHookList<T>` သည် weak hook များကို ပြန်လည်အသုံးပြုနိုင်သော strong handle buffer သို့ upgrade လုပ်ပြီး၊ ပုံမှန် round များတွင် allocation မလုပ်ပေ။ `take_live` / `give_back` တို့သည် callback များကို borrow မပါဘဲ အကောင်အထည်ဖော်နိုင်စေပြီး၊ `has_reclaim` သည် ဟာကွက်ရှိသော loop များအနေဖြင့် ဆက်လက် wake-up လုပ်သင့်မလုပ်သင့်ကို ဆုံးဖြတ်နိုင်စေသည်။
- buffer recovery guard: `RawGuard` နှင့် type-specific guard များသည် `hio_trait` တွင် ရှိပြီး၊ destructor သို့မဟုတ် explicit restore လုပ်သောအခါ token ကို ပြန်လည်တည်ဆောက်သည်။ Slot table ကိုယ်တိုင်သည် buffer contract အကောင်အထည်ဖော်မှုအပေါ် မမှီခိုပေ။
- နောက်ဆုတ်ထားသော work queue: `DeferQueue<O, T>` သည် `RefCell` ဖြင့် ယင်း core တွင် အကောင်အထည်ဖော်ရန် စောင့်ဆိုင်းနေသော item များကို သိမ်းဆည်းထားသည်။ Loop ကို borrow လုပ်ထားစဉ် handle ကို destructor လုပ်ပါက release လုပ်ရမည့် work ကို နောက်တစ် round သို့ ရွှေ့ဆိုင်းသည်။ အားလုံးဖယ်ရှားရာတွင် queue ကို အစုလိုက်ပင် ယူဆောင်ပြီး၊ callback များသည် queue ထဲသို့ ထပ်မံ enqueue လုပ်နိုင်သည်။
- ready key: `ReadyKey` သည် slot index နှင့် generation ကို 64-bit word တစ်ခုတွင် ထည့်သွင်းထားပြီး၊ `encode` / `decode` တို့သည် epoll `udata`၊ kqueue `udata` နှင့် completion key များအကြား မျှဝေသော ABI ဖြစ်သည်။ `GEN_MAX` နှင့် `READY_PER_SEG` တို့သည် generation ၏ အမြင့်ဆုံးနှင့် segment တစ်ခုစီရှိ slot အရေအတွက်တို့ကို သတ်မှတ်ထားသည်။
- signal slot table: `SignalTable` သည် 8-byte `ReadyKey` ကို slot များတွင် ပြန်လည်အသုံးပြုပြီး၊ signal အမျိုးအစားအလိုက် ယင်း core ၏ arm count ကို ထိန်းသိမ်းသည်။ ထို့အပြင် ပို့ဆောင်ရန်စောင့်နေသော signal များ၊ error များနှင့် wake-up များကို cache ထားသဖြင့် release လုပ်ရာတွင် တစ်ကြိမ်သာ ရှာဖွေရုံဖြင့် လုံလောက်သည်။
- သယ်ဆောင်နိုင်သော အခြေခံ: `#![no_std]` + `alloc` ဖြင့် compile လုပ်ထားပြီး၊ `hio_trait` မှလွဲ၍ lock၊ atomic သို့မဟုတ် cross-core shared type များကို မည်သည့်တစ်ခုမျှ မထည့်သွင်းပေ။ Unix နှင့် Windows တို့သာ platform allocation နှင့် virtual memory commit ကို အသုံးပြုပြီး၊ operating system မရှိသော target များတွင် global allocator သို့ ပြန်လည်ဆုတ်ယူသည်။
- စာမျက်နှာခွဲ generation object slot table: `PagedGenSlab<T>` သည် `[MaybeUninit<T>; 64]`၊ 64-bit usage bitmap `occ` နှင့် hierarchical bitmap `hole` (`BitDir`) တို့ဖြင့် မည်သည့် value `T` ကိုမဆို သိမ်းဆည်းနိုင်ပြီး၊ `Option<T>` discriminator overhead ကို ဖယ်ရှားထားသည်။ `reclaim_idle` သည် `PagedSlab` နှင့် EWMA watermark ကို အတူတကွ အသုံးပြုသဖြင့် ရုတ်တရက် load တက်လိုက်သောအချိန်တွင် စာမျက်နှာများကို ချက်ချင်းဖွင့်ပိတ်ခြင်းမရှိဘဲ ဆက်လက်ထိန်းသိမ်းထားသည်။
- Compile-time layout: key structures တွေက `assert_size!` နဲ့ `assert_align!` ဖြင့် byte size နဲ့ alignment ကို fix လုပ်ထားတယ်။

## Feature ထိန်းချုပ်မှု

- `std`（ပုံမှန်）: `hio_trait/std` ကိုသာ pass-through လုပ်ပြီး၊ host build behavior မပြောင်းလဲပေ။
- ပုံမှန် feature ကို ပိတ်ပြီးနောက် crate ကို `#![no_std]` + `alloc` ဖြင့် compile လုပ်ပြီး `target_os = "none"` တွင် ပြန်လည်အသုံးပြုနိုင်သည်။ Platform virtual memory commit သည် global allocator သို့ ပြန်လည်ဆုတ်ယူသည်။

## File Layout

- `src/lib.rs` မှာ module exports တွေရှိပြီး၊ public types တွေလုံးကို crate root မှာ import လုပ်ထားတယ်။
- `src/list.rs` မှာ `LinkNode`၊ `IntrusiveList` နဲ့ `DrainGuard` တွေရှိတယ်။
- `src/slot.rs` မှာ 64-byte `InFlightSlot`၊ generation key နဲ့ orphan payload context တွေရှိတယ်။
- `src/paged.rs` မှာ 4KB pages၊ two-level bitmaps နဲ့ page-level reclamation တွေရှိတယ်။
- `src/paged_gen.rs`: slot 64 ခုပါသော `[MaybeUninit<T>; 64]` စာမျက်နှာခွဲ generation slot table `PagedGenSlab<T>` နှင့် `SlabKey`။
- `src/gen_slab.rs`: generation ခွဲထားသော သိပ်သည်း slot table `GenSlab<T>`။
- `src/slab.rs`: `u32` index ဖြင့် လိပ်စာရှာဖွေသော ပြားသော slot table `Slab<T>`။
- `src/defer.rs`：ယခု core တွင် deferred work queue `DeferQueue` နှင့် ownership determination `DeferOwner`။
- `src/weak_hook.rs`：weak hook table `WeakHookList` နှင့် idle capacity threshold `IDLE_CAP`။
- `src/ready_key.rs`：`ReadyKey`၊ `GEN_MAX` နှင့် `READY_PER_SEG`။
- `src/signal.rs`：signal subscription slot table `SignalTable` နှင့် polling result `SignalPoll`။
- `src/waker.rs`：single-slot waker `WakerSlot`၊ pure safe `Cell<Option<Waker>>` ဖြင့် stack-based waiter node များအတွက် borrow ပြင်ပတွင် waker ကို replace နှင့် release လုပ်နိုင်သည်။
- `src/weak_hook.rs`：`WeakHookList<T>` weak hook registry၊ prune၊ drain နှင့် idle capacity reclaim ကို support ပေးသည်။
- `examples/slab_basic.rs` မှာ complete runnable demo ရှိတယ်။

## အသုံးပြုနည်းနှင့် interface

```rust
//! `hio_slab` ရဲ့ အခြေခံ building block များကို လေ့ကျင့်သည် - intrusive waiting chain နှင့် paged in-flight slot များ။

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

/// payload 24 byte ကျော်လွန်သော inline orphan limit၊ `Rc` ဖြင့် `!Send` ဖြစ်စေသည်။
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

/// fixed offset တွင် embedded link node ထည့်သွင်းထားသော waiter။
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

// SAFETY: `Waiter` lifetime တစ်ခုလုံးအတွက် `node` သည် ထို byte offset တွင် maintain လျက်ရှိပြီး၊
// linked waiter တိုင်းသည် fixed `Box` တွင် ထားရှိပြီး move မလုပ်နိုင်။
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // intrusive chain - fixed waiter များသည် tail မှ enqueue၊ guard သည် FIFO စီစဉ်ဖြင့် drain လုပ်သည်၊
  // drop ချိန်တွင် sentinel ကို chain မှ ဖြုတ်သည်။
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: boxed waiter များသည် drain ကာလတစ်လျှောက် fixed ဖြစ်ပြီး၊
    // ဤ chain တွင် တစ်ကြိမ်သာ link လုပ်သည်။
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: sentinel သည် guard alive ချိန်တစ်လျှောက် fixed ဖြစ်ပြီး၊ initially unlinked၊
  // guard drop ချိန်တွင် chain ကို borrow မလုပ်။
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: popped waiter သည် `waiter_li` ဖြင့် held လျက်ရှိပြီး၊ lifetime သည် loop ထက်ရှည်၊
    // ၎င်းကို fixed ဖြစ်စေသည်။
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // in-flight slot - standalone slot သည် `arm` ကို demonstrate၊ paged slot table သည် generation protection ရှိသော key များကို issue လုပ်သည်၊
  // fully idle page များကို reclaim လုပ်သည်။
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

  // ဖယ်ရှားလိုက်သော future က inline buffer ထက်ကြီးသော payload ကို hand-off လုပ်သည်။ slot သည် boxing လုပ်၊
  // kernel completion မသွားသောအထိ release မလုပ်။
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

ပုံပြင်ပြည့်စုံသော demo ကို [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs) တွင် ကြည့်ပါ။

## Interface

### တက်ကြွချိတ်ဆက်စာရင်းတန်း

`LinkTarget` က embedded `LinkNode` ၏ byte offset `NODE_OFFSET` ကို ဖော်ပြတယ်။ Value က chain ဝင်ပြီးသွားရင် fixed address ကို ထိန်းသိမ်းရမယ်၊ demo က `Box` နဲ့ pin ဖြင့် ဒါကို ဖြစ်စေတယ်။

`IntrusiveList<T>` က elements တွေကို own မထားဘူး၊ node pointers တွေကို rewrite လုပ်တာမျှ သာရှိတယ်။

- `new` / `is_empty`: empty chain တစ်ခုလုပ်ပြီး empty ဖြစ်မဖြစ် စစ်ဆေးတယ်။
- `push_back` / `push_front`: tail သို့မဟုတ် head မှာ enqueue လုပ်တယ်၊ caller က target က fixed ဖြစ်ပြီး တခြား chain မှာ မပါဘူးလို့ guarantee လုပ်ရတယ်။
- `peek_front` : list head target ကို unlink မလုပ်ဘဲ ဖတ်ယူသည်။
- `pop_front` / `pop_back`: chain ကနေ ထုတ်ပြီး target ကို return လုပ်တယ်။
- `remove`: O(1) ဖြင့် target သတ်မှတ်အနေနဲ့ remove လုပ်တယ်၊ chain မှာ မရှိရင် `false` ပြန်တယ်။
- `detach_all`: O(1) ဖြင့် chain တစ်ခုလုံးကို ယူမယ်၊ original chain က empty ဖြစ်သွားမယ်။

`DrainGuard::new` က chain tail မှာ sentinel push လုပ်တယ်၊ `pop_next` က sentinel ကို ခြံ့ elements တွေကို ချဉ်းချင်းနဲ့ return လုပ်တယ်။ Guard က drop တဲ့အခါ sentinel ကို remove လုပ်တယ်။ Drain လုပ်နေစဉ် callback တွေက `push_back` သို့မဟုတ် `remove` ပဲ လုပ်နိုင်တယ်၊ new elements တွေက sentinel နောက်မှာ ခံမယ်၊ လက်ရှိ round ကို မဆက်လက်စေဘူး။

### In-Flight Slots

`SlotState` တွေက `Free`၊ `Submitted`၊ `Waiting`၊ `PendingNotif`၊ `Completed`၊ `Orphan` နဲ့ `OrphanNotif` တွေဖြစ်တယ်။

`InFlightSlot` က 64 bytes အတိအကျ ဖြစ်တယ်၊ state နဲ့ orphan flag ကို တစ် byte တစ်ခုတည်းမှာ pack လုပ်ထားတယ်။

- `new`: generation သတ်မှတ်ပြီး idle slot တစ်ခုလုပ်တယ်။
- `arm`: slot က idle ကနေ `Submitted` သို့သွားတယ်၊ operation type နဲ့ auxiliary flag ကို record လုပ်တယ်။
- `register_waker` / `complete` / `complete_notif`: waker ကို register လုပ်တယ်၊ completion ကို apply လုပ်တယ်။ Two-phase operations တွေက `PendingNotif` ကို စပြီးဝင်တယ်၊ phase ၂ completion ဖြစ်မှ wake လုပ်တယ်။
- `take_result`: completion ဖြစ်ပြီးတဲ့အခါ result code နဲ့ completion flag ကို take out လုပ်တယ်။
- `abandon` : task ကို ဖယ်ရှားသောအခါ payload ကို hand-off လုပ်သည်။ size 24 byte မကျော်ဘဲ alignment 8 byte မကျော်သော payload ကို inline သိမ်းသည်၊ ကျန်သော boxing လုပ်ပြီး completion မသွားသောအထိ destruct မလုပ်။ `(immediately releasable, parked waker)` ပြန်ရသည်။ waker ကို caller ကို ပြန်ပေးပြီး borrow အပြင်၌ destruct လုပ်သည်။
- `abandon_keep_ctx` : kernel မှာ context overlay structure ကို ဆက်ပိုင်နေချိန်တွင် state ပြောင်းမည်သာ၊ payload မရေးမည်။ တူညီစွာ `(immediately releasable, parked waker)` ပြန်ရသည်။
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: state၊ flag နဲ့ generation တွေကို read လုပ်တယ်။
- `ctx_raw_ptr` / `raw_ctx_ptr` : context raw address ကို ရယူသည်။ `gen_raw` သည် reference မဖြစ်စေဘဲ generation ကို ဖတ်သည်။

`SlotCtx` သည် 32-byte union ဖြစ်ပြီး offset 0 သည် slot address နှင့် ကိုက်ညီသည်။ payload write၊ destruct နှင့် platform overlay view သုံးမျိုးလုံးကို `InFlightSlot` ပိုင်းတွင် လုပ်ဆောင်သည်။

- `is_inline` : payload ကို inline သိမ်းနိုင်မည်ကို သတ်မှတ်သည်။

`SlotKey` က `idx` နဲ့ `r#gen` တွေနဲ့ ဖွဲ့ထားတယ်၊ `encode` / `decode` က 64-bit word နဲ့ key ကို convert လုပ်တယ်။ `CompleteAction` တွေက `None`၊ `Wake` နဲ့ `ReleaseSlot` တွေဖြစ်တယ်။

### Paged Board

`PagedSlab` က 4KB pages မှာ in-flight slots ၆၄ ခုကို manage လုပ်တယ်၊ `SLOT_PER_PAGE` က page တစ်ခုအတွက် slots count ဖြစ်တယ်၊ `Page` က page layout type ဖြစ်ပြီး compile-time မှာ 4096 bytes နဲ့ alignment 4096 ဖြစ်ကြောင်း assert လုပ်ထားတယ်။

- `new` / `with_min_keep_page`: table တစ်ခုလုပ်ပြီး minimum pages count ကို set လုပ်တယ်။
- `alloc` / `free` / `free_take_waker` : loaded slot ကို allocate လုပ်ပြီး key ပြန်ရသက၊ သို့မဟုတ် key ဖြင့် release လုပ်သည်။ cancel path တွင် `free_take_waker` ဖြင့် parked waker ကို ရယူပြီး borrow အပြင်၌ destruct လုပ်သည်။ release ပြီးနောက် generation wrap နှင့် မှီစေပြီး slot သည် free bitmap သို့ ပြန်သွားမည်။
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: key ဖြင့် raw pointer၊ shared view၊ သို့မဟုတ် exclusive view ကို get လုပ်တယ်။ Expired keys တွေက `None` ပြန်တယ်။
- `reclaim_idle`: monotonic nanosecond clock ကို accept လုပ်တယ်၊ EWMA target ဖြင့် full empty pages တွေကို release လုပ်ပြီး page count ကို return လုပ်တယ်။
- `live_slot_cnt` / `live_page_cnt` / `gen_floor` : active slot count၊ active page count နှင့် new page generation starting point။

### စာမျက်နှာခွဲ သက်တမ်းအဆင့် အရာဝတ္ထု အကားဇယား

`PagedGenSlab<T>` သည် `[MaybeUninit<T>; 64]` နှင့် bitmap `occ`၊ `Page::drop` drop guard နှင့် hierarchical bitmap `hole` (`BitDir`) များဖြင့် arbitrary object `T` ကို စီမံပေးသည်။ page-level reclamation တွင် fully empty page များကို auto-release လုပ်သည်။

- `new` : empty table ကို ဖန်တီးသည်။
- `insert` / `try_insert_with` : slot ကို allocate လုပ်ပြီး generation-protected key `SlabKey` ကို ဖန်တီးသည်။ ကြားဝင်စက construction တွင် preset key ဖြင့် external resource ကို bind လုပ်ပြီး failure တွင် zero-leak rollback လုပ်နိုင်သည်။
- `remove` / `get` / `get_mut` : key ဖင့် generation သေချာစေပြီး value ကို remove သို့မဟုတ် borrow လုပ်သည်။ old generation key သည် `None` ပြန်သည်။
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)` : EWMA watermark ဖင့် smoothed demand ထက် ကျော်သော fully empty page များကို release လုပ်သည်။ wrap rule ဖင့် `gen_floor` ကို မှီစေပြီး ABA ကို ငြိမ်းပျေသည်။ နောက်သည် caller ကို returned page index ကို ထပ်ပေးသည်။
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt` : live values ကို iterate လုပ်သည်၊ size နှင့် underlying page count ကို ကြည့်သည်။

### သက်တမ်းအဆင့် ကြွယ်ဝ အကားဇယား

`GenSlab<T>` သည် index ဖင့် value များကို dense store လုပ်သည်။ free indices ကို empty slot မိမိထဲသို့ link လုပ်ထားပြီး lookup တွင် generation upper-bound check တစ်ကြိမ်နှင့် state comparison တစ်ကြိမ်သာ လုပ်သည်။

- `new` / `with_gen` / `with_gen_max` : table ကို ဖန်တီးသည်။ new slot ၏ generation lower-bound သို့မဟုတ် wrap upper-bound ကို set လုပ်နိုင်သည်။ lower-bound သို့မဟုတ် upper-bound သည် `1..=GEN_MAX` တွင် မပါဝင်လျှင်၊ သို့မဟုတ် lower-bound သည် upper-bound ထက် ကြီးလျှင် call site တွင် panic လုပ်မည်။ constant call သည် compile time တွင် error ပြမည်။
- `insert` / `remove` : value နှင့် key ကို ပြန်ရအောင် insert လုပ်သည်၊ သို့မဟုတ် key ဖင့် value ကို ယူသည်။ key ၏ generation မကိုက်လျှင် `remove` သည် `None` ပြန်သည်။
- `get` / `get_mut` / `contains` : key ဖင့် live value သို့ resolve လုပ်သည်။ expired key နှင့် table အပြင် index များသည် `None` ပြန်သည်။
- `iter` / `iter_mut` : key ဖင့် live values ကို iterate လုပ်သည်။
- `len` / `is_empty` / `slot_cnt` : live values အရ၊ empty check နှင့် allocated slot count။
- `reset` / `drain` : clear လုပ်ပြီး slot array ကို release လုပ်သည်။ index တစ်ခုချင်းစီအတွက် next generation ကို independent record လုပ်ထားသည် (index ဖင့် consume လုပ်သည်၊ rebuild မသွားသော tail သည် ထို index rebuild သည်အထိ remain လုပ်သည်)။ reset မတိုင်မီသော valid keys များသည် ထို index များ ပထမဆုံး rebuild တွင် invalid ဖြစ်မည်။

Generation သည် `GEN_MAX` သို့ ရောက်မှ 1 သို့ wrap ပြန်သည်။ slot များသည် အမြဲ reuse လုပ်နိုင်ပြီး generation exhaustion ကြောင့် leak မဖြစ်မည်။

### Flat Slot Table

`Slab<T>` သည် `u32` index ဖင့် value များကို dense store လုပ်သည်။ free indices ကို empty slot မိမိထဲသို့ link လုပ်ထားသည်။ handle များတွင် generation မပါဝင်ဘဲ owner မိမိ၏ reference count ဖင့် reuse safety ကို သေချာစေသည်။

- `new` : empty table ကို ဖန်တီးသည်။
- `insert` / `remove` : value ကို bind လုပ်ပြီး index ပြန်ရသည်၊ သို့မဟုတ် value ကို ယူသည်။ invalid index သည် `None` ပြန်သည်။
- `get` / `get_mut` : index ဖင့် live value သို့ resolve လုပ်သည်။
- `clear` : value များအားလုံးကို release လုပ်ပြီး slot များကို free list သို့ ပြန်ပေးသည်။
- `len` / `is_empty` / `slot_cnt` : live values အရ၊ empty check နှင့် allocated slot count။

### နောက်ပို့ လုပ်ငန်း ဝင်တန်း

`DeferOwner` သည် queue item ၏ owner ကို သတ်မှတ်သည်။ `Weak<T>` သည် strong count မြေပြန့်သောအခါ invalid ဖြစ်ပြီး၊ `Rc<T>` သည် အမြဲ alive ဖြစ်သည်၊ `()` သည် owner မခွဲခြားဟု ဆိုသည်။ `is_alive` / `same_owner` သည် prune နှင့် drain အတွက် သုံးသည်။

`DeferQueue<O, T>` သည် `(owner, item)` ကို store လုပ်သည်။ `Cell<bool>` ဖင့် non-empty state ကို mirror လုပ်ထားပြီး empty check တွင် queue ကို borrow မလုပ်။

- `new` : allocation မရှိသော empty queue ကို ဖန်တီးသည်။
- `push` : သတ်မှတ်ထားသော owner အတွက် item တစ်ခုကို ချိတ်ထည့်သည်။
- `is_empty` / `len` : queue သည် empty မဖြစ်၊ item တကယ့်အရ။
- `retain_other` : သတ်မှတ်ထားသော owner ၏ item များကို ဖယ်ရှားပြီး same thread တွင် ကျန် loops ၏ item များကို retain လုပ်သည်။ loop close သောအခါ သုံးသည်။
- `drain_with` : queue အားလုံးကို ယူပြီး alive owner များအတွက် item တစ်ခုချင်း callback ကို run လုပ်သည်။ callback အတွင်း ထပ် `push` လုပ်နိုင်ပြီး new item များသည် next round အထိ await လုပ်သည်။
- `take_all` : item များအားလုံးကို ယူသည် (owner invalid ဖြစ်သော များလည်း ပါဝင်သည်)။

### Weak Hook Table

`WeakHookList<T: ?Sized>` သည် `Weak` ဖင့် hooks များကို register လုပ်သည်။ `Weak<dyn Trait>` ကို support လုပ်ပြီး owner ၏ lifetime ကို မတိုးသည်။ strong handle buffer များသည် round များအနောက် reuse လုပ်ပြီး list empty ဖြစ်သကနဲ့ capacity သည် `IDLE_CAP` (8) ထက် ကျော်သည့်အခါသာ release လုပ်သည်။

- `new` : allocation မရှိသော empty table ကို ဖန်တီးသည်။
- `register` / `register_rc` : `Weak<T>` သို့မဟုတ် `&Rc<T>` မှ register လုပ်သည်။
- `is_empty` / `len` : registered အရ၊ invalid items များလည်း ပါဝင်သည်။
- `take_live` / `give_back`：အသက်ရှင်နေသော hook များကို ယာယီ buffer ထဲသို့ upgrade ပြုလုပ်ပြီး အသုံးပြုမှု ပြီးဆုံးသည့်နောက် ပြန်အမ်းပေးသည်။ callback သည် ဤအဆင့်နှစ်ဆင့်ကြားတွင် loop ထဲသို့ ဘေးကင်းစွာ ပြန်ဝင်နိုင်သည်။
- `drain_with`：အတွင်းပိုင်းတွင် upgrade ပြုလုပ်မှု၊ အကောင်အထည်ဖော်မှုနှင့် ပြန်အမ်းမှုတို့ကို ပြီးစီးစေသည်။ callback ကာလအတွင်း ပြန်ဝင်ခွင့်မရှိပေ။
- `has_reclaim`（`T: ReclaimHook` လိုအပ်သည်）：အသက်ရှင်နေသော hook တစ်ခုခုတွင် ပြန်လည်ရယူနိုင်သည့် memory များ ဆက်လက်ရှိနေပါက idle loop သည် reclaim ကို ဆက်လက်စီစဉ်မည်/မစီစဉ်မည် ဆုံးဖြတ်နိုင်သည်။
- `has_idle_capacity` / `reclaim_idle`：`IDLE_CAP` အရ အতিরောက် buffer များကို အစီရင်ခံပြီး လျှော့ချပေးသည်။ `has_idle_capacity_with` နှင့် `reclaim_idle_with` တို့သည် ကိုယ်ပိုင် threshold ကို လက်ခံသည်။
- `clear`：hook နှင့် buffer အားလုံးကို ပစ်ချဖျက်သိမ်းသည်။

### အသင့်ပြီး key များ

`ReadyKey` သည် `idx` နှင့် `r#gen` တို့ဖြင့် ဖွဲ့စည်းထားသည်။ `encode` / `decode` တို့သည် 64-bit word နှင့် key တို့ကို အပြန်အလှန် ပြောင်းလဲပေးပြီး epoll ၏ `udata`၊ kqueue ၏ `udata` နှင့် completion key များအကြား မျှဝေသည့် ABI ဖြစ်သည်။

- `new`：slot index နှင့် generation code ကို ပူးပေါင်းထုပ်ပိုးသည်။
- `encode` / `decode`：`u64` နှင့် key တို့ကို အပြန်အလှန် ပြောင်းလဲပေးပြီး code ကို အထက်ပိုင်း 32-bit တွင် ထားရှိသည်။
- `GEN_MAX`：code ၏ အမြင့်ဆုံးတန်ဖိုး (2³¹ − 1) ဖြစ်သည်။ ယင်းတန်ဖိုးသို့ ရောက်ရှိပြီးနောက် 1 သို့ ပြန်လည်လှည့်ပတ်ကာ delivery ကို ဆက်လက်ပြုလုပ်ပြီး slot များကိုမူ အငြိမ်းစားမသွင်းပေ။
- `READY_PER_SEG`：segment တစ်ခုစီတွင် အသင့်ပြီး slot 64 ခုရှိပြီး backend များက slot array များကို ကိုယ်တိုင် ခွဲဝေအသုံးပြုရန်အတွက် ဖြစ်သည်။

`SignalTable` သည် signal subscription slot များကို သိမ်းဆည်းထားပြီး `open` / `release` / `poll_next` / `clear_waker` တို့သည် 8-byte `ReadyKey` ကို တစ်သမတ်တည်း အသုံးပြုသည်။ `release` သည် တစ်ကြိမ်တည်းဖြင့် verification နှင့် release ပြုလုပ်သည်။ `poll_next` သည် ဖြတ်ထားသည့် signal များကို ပေးပို့ပြီးနောက် error များကို ပေးပို့ကာ နောက်ဆုံးတွင် waker ကို မှတ်ပုံတင်ပြီး `Pending` ကို ပြန်ပေးသည်။

## စွမ်းဆောင်ရည် အကဲဖြတ်မှု အသေးစိတ်အချက်အလက်များ

${ ./bench/detail.md }
