[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio റൺടൈമിന്റെ കുറഞ്ഞ മെമ്മറി അടിസ്ഥാന പാളി, സിംഗിൾ-കോർ ഇവന്റ് ലൂപ്പിനായി മൂന്ന് ഘടനകൾ നൽകുന്നു: ഇൻട്രൂസീവ് വെയിറ്റ് ചെയിൻ, പേജിംഗ് മാനേജ് ചെയ്യുന്ന ഇൻ-ഫ്ലൈറ്റ് സ്ലോട്ടുകൾ, ഡിസ്ക്രിപ്റ്ററുകളുടെ റെഡി അവസ്ഥ കാഷെ ചെയ്യുന്ന പട്ടിക.

കംപ്ലീഷൻ തരം സിസ്റ്റം കോളുകൾ മടങ്ങുന്നതിന് മുമ്പ് വരെ ബഫറും പ്ലാറ്റ്ഫോം ഘടനയും കൈവശം വയ്ക്കുന്നു, എന്നാൽ ടാസ്ക് ആദ്യം റദ്ദാക്കപ്പെടാം; ഷെഡ്യൂളർ ഫിഫോ ക്രമത്തിൽ വേക്കർമാരെ കാലിയാക്കുകയും കെർണൽ ഒരിക്കൽ മാത്രം റിപ്പോർട്ട് ചെയ്യുന്ന എഡ്ജ് ഇവന്റുകൾ ഉപയോക്തൃ വശത്ത് നിലനിർത്തുകയും വേണം. മൂന്ന് ഘടനകളും ഒരു കോറിന് മാത്രം സ്വന്തം, ത്രെഡുകൾക്കിടയിൽ പങ്കിടുന്നില്ല.

## പ്രധാന സവിശേഷതകൾ

- ഇൻട്രൂസീവ് വെയിറ്റ് ചെയിൻ: `LinkNode` 16 ബൈറ്റ് ഉൾക്കൊള്ളുന്നു, മുൻ-പിൻ പോയിന്ററുകളും സ്ഥിര ഓഫ്സെറ്റും കൊണ്ട് സ്ഥാനം നിർണ്ണയിക്കുന്നു; ലിങ്ക്ഡ് ലിസ്റ്റ് ഘടകങ്ങളെ കൈവശം വയ്ക്കുന്നില്ല, `DrainGuard` സെന്റിനൽ ഉപയോഗിച്ച് റീഎന്റ്രന്റ്-സേഫ് ഫിഫോ ഡ്രെയ്നിംഗ് നടപ്പിലാക്കുന്നു, കോൾബാക്കുകൾ സെന്റിനലിന് ശേഷവും ക്യൂവിൽ ചേരാം.
- ഇൻ-ഫ്ലൈറ്റ് സ്ലോട്ട്: `InFlightSlot` കൃത്യം 64 ബൈറ്റ്, `SlotCtx` ഓഫ്സെറ്റ് 0-ൽ സ്ഥിതി ചെയ്യുന്നു, പ്ലാറ്റ്ഫോം ഓവർലേ ഘടന സ്ലോട്ട് വിലാസം നേരിട്ട് കെർണലിന് നൽകാം.
- ഓർഫൻ പേലോഡ്: റദ്ദാക്കുമ്പോൾ വലിപ്പം 24 ബൈറ്റിൽ കവിയാത്തതും അലൈൻമെന്റ് 8 ബൈറ്റിൽ കവിയാത്തതുമായ പേലോഡുകൾ ഇൻലൈൻ ആയി സംഭരിക്കുന്നു, ബാക്കിയുള്ള പേലോഡുകൾ ബോക്സ് ചെയ്യുന്നു; രണ്ടും കംപ്ലീഷൻ എത്തുമ്പോൾ മാത്രം റിലീസ് ചെയ്യുന്നു, ഡിസ്ട്രക്ടർ ഉടമ കോറിൽ തന്നെ തുടരുന്നു.
- പേജിംഗ് സ്ലാബ്: ഓരോ പേജും 4KB, 64 സ്ലോട്ടുകൾ ഉൾക്കൊള്ളുന്നു, രണ്ട് നില `u64` ബിറ്റ്മാപ്പുകൾ ഓരോന്നും ഒരു തവണ `trailing_zeros` ഉപയോഗിച്ച് ശൂന്യമായ പേജും ശൂന്യമായ സ്ലോട്ടും കണ്ടെത്തുന്നു.
- അഡാപ്റ്റീവ് റീക്ലെയിം: `PagedSlab::reclaim_idle` ഇന്റിജർ EWMA ഉപയോഗിച്ച് സജീവ സ്ലോട്ടുകളുടെ എണ്ണം കണക്കാക്കുന്നു, മാസ്ക് മുഴുവൻ നിറഞ്ഞ പേജുകൾ മാത്രം റിലീസ് ചെയ്യുന്നു.
- ABA പ്രതിരോധം: റീക്ലെയിൻ ചെയ്ത പേജിന്റെ പരമാവധി ജനറേഷൻ മോണോടോണിക് `gen_floor` ഉയർത്തുന്നു, പുതിയ പേജുകൾ ഉയർന്ന ജനറേഷനിൽ നിന്ന് ആരംഭിക്കുന്നു, വൈകിയ കംപ്ലീഷനുകൾ പുനരുപയോഗിച്ച സ്ലോട്ടുകളിൽ ഇടപെടുന്നില്ല.
- റെഡി കാഷെ: `ReadySlot` 48 ബൈറ്റിൽ കവിയുന്നില്ല, `ReadyMask`, വായിക്കാവുന്ന ബൈറ്റുകളുടെ എണ്ണം, വായനയുടെയും എഴുത്തിന്റെയും വേക്കർമാരെ സംഭരിക്കുന്നു; സെഗ്മെന്റ് റീക്ലെയിമിനും സ്ലോട്ടുകൾ പൂർണ്ണമായി ശൂന്യമായിരിക്കണം.
- ഒറ്റ താരതമ്യത്തിൽ ജീവിത നിർണ്ണയം: സ്ലോട്ട് ജനറേഷൻ നമ്പർ അതേപടി 64-ബിറ്റ് വാക്കിന്റെ താഴ്ന്ന 32 ബിറ്റുകളിൽ വയ്ക്കുന്നു, ഏറ്റവും ഉയർന്ന ബിറ്റ് ഫ്രീ ഫ്ലാഗായി നിലനിർത്തുന്നു; `GEN_MAX` കവിയുന്ന കീകൾ ആദ്യമേ നിരസിക്കുന്നു, ഒരു താരതമ്യത്തിൽ ജീവനുണ്ടോ എന്ന് തീരുമാനിക്കാം, ഫ്രീ സ്ലോട്ടുകളും റിട്ടയർ ചെയ്ത സ്ലോട്ടുകളും ശൂന്യ ഡയറക്ടറി എൻട്രികളും ഏത് കീയുമായും പൊരുത്തപ്പെടുന്നില്ല, വൈകിയ ഇവന്റുകൾക്കും വ്യാജ കീകൾക്കും കടക്കാനാവില്ല.
- ഏറ്റവും പുതിയ സ്ലോട്ട് കാഷെ: ഏറ്റവും പുതിയതായി ഡെലിവർ ചെയ്തതോ റിലീസ് ചെയ്തതോ ആയ സ്ലോട്ട് വിലാസവും കീയുമൊപ്പം ടേബിളിൽ തുടരുന്നു, അതിന്റെ രജിസ്ട്രേഷനും ഡീറജിസ്ട്രേഷനും ഡയറക്ടറി വായിക്കുന്നില്ല, ബിറ്റ്മാപ്പ് സ്പർശിക്കുന്നില്ല; കണക്ഷൻ അടയ്ക്കുമ്പോൾ കണക്ഷൻ സ്വീകരിച്ചപ്പോൾ ചൂടാക്കിയ അതേ കാഷെ ലൈനാണ് ഹിറ്റ് ചെയ്യുന്നത്.
- ബാഹ്യ ആശ്രിതത്വങ്ങളില്ല: സ്റ്റാൻഡേർഡ് ലൈബ്രറിയും `hio_trait`-ന്റെ ലേയൗട്ട് അസർഷനുകളും മാത്രം ഉപയോഗിക്കുന്നു, ലോക്കുകളോ അറ്റോമിക്കുകളോ ക്രോസ്-കോർ പങ്കിട്ട തരങ്ങളോ അവതരിപ്പിക്കുന്നില്ല.
- കംപൈൽ-ടൈം ലേയൗട്ട്: പ്രധാന ഘടനകൾ `assert_size!` ഉം `assert_align!` ഉം ഉപയോഗിച്ച് ബൈറ്റ് വലിപ്പവും അലൈൻമെന്റും നിശ്ചയിക്കുന്നു.

## ഫയൽ ലേയൗട്ട്

- `src/lib.rs`: മൊഡ്യൂൾ എക്സ്പോർട്ടുകൾ, പൊതു തരങ്ങൾ എല്ലാം ക്രേറ്റ് റൂട്ടിൽ നിന്ന് ഇംപോർട്ട് ചെയ്യുന്നു.
- `src/list.rs`: `LinkNode`, `IntrusiveList`, `DrainGuard`.
- `src/slot.rs`: 64 ബൈറ്റ് `InFlightSlot`, ജനറേഷൻ കീ, ഓർഫൻ പേലോഡ് കോൺടെക്സ്റ്റ്.
- `src/paged.rs`: 4KB പേജുകൾ, രണ്ട് നില ബിറ്റ്മാപ്പ്, പേജ്-ലെവൽ റീക്ലെയിം.
- `src/ready.rs`: 48 ബൈറ്റിനുള്ളിൽ ഒതുങ്ങുന്ന റെഡി സ്ലോട്ടുകൾ, സെഗ്മെന്റ് ഡയറക്ടറി, റെഡി കാഷെ.
- `examples/slab_basic.rs`: പൂർണ്ണമായി പ്രവർത്തിപ്പിക്കാവുന്ന ഡെമോ.

## ഉപയോഗവും ഇന്റർഫേസും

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

പൂർണ്ണ ഡെമോ കാണുക [examples/slab_basic.rs](../../examples/slab_basic.rs).

## ഇന്റർഫേസ്

### ഇൻട്രൂസീവ് ലിങ്ക്ഡ് ലിസ്റ്റ്

`LinkTarget` എംബെഡ് ചെയ്ത `LinkNode`-ന്റെ ബൈറ്റ് ഓഫ്സെറ്റ് `NODE_OFFSET` വ്യക്തമാക്കുന്നു; ഒരു മൂല്യം ലിസ്റ്റിൽ ചേർന്നാൽ അതിന്റെ വിലാസം സ്ഥിരമായിരിക്കണം, ഡെമോ `Box` ഉപയോഗിച്ച് പിൻ ചെയ്ത് ഇത് നേടുന്നു.

`IntrusiveList<T>` ഘടകങ്ങളെ ഉടമസ്ഥതയിൽ വയ്ക്കുന്നില്ല, നോഡ് പോയിന്ററുകൾ മാത്രം മാറ്റിഎഴുതുന്നു.

- `new` / `is_empty`: ശൂന്യമായ ലിസ്റ്റ് സൃഷ്ടിക്കുകയും ശൂന്യമാണോ എന്ന് പരിശോധിക്കുകയും ചെയ്യുന്നു.
- `push_back` / `push_front`: വാലിലോ തലയിലോ ലിസ്റ്റിൽ ചേർക്കുന്നു, ലക്ഷ്യം സ്ഥിരമാണെന്നും മറ്റൊരു ലിസ്റ്റിൽ ചേർത്തിട്ടില്ലെന്നും വിളിക്കുന്നവൻ ഉറപ്പാക്കണം.
- `peek_front` / `peek_back`: ലിസ്റ്റിൽ നിന്ന് നീക്കം ചെയ്യാതെ തലയിലെയും വാലിലെയും ലക്ഷ്യങ്ങൾ വായിക്കുന്നു.
- `pop_front` / `pop_back`: ലിസ്റ്റിൽ നിന്ന് നീക്കം ചെയ്ത് ലക്ഷ്യം മടക്കി നൽകുന്നു.
- `remove`: സ്ഥിരസമയത്തിൽ നിർദ്ദിഷ്ട ലക്ഷ്യം നീക്കം ചെയ്യുന്നു, ലിസ്റ്റിൽ ചേർത്തിട്ടില്ലെങ്കിൽ `false` മടക്കുന്നു.
- `detach_all`: സ്ഥിരസമയത്തിൽ മുഴുവൻ ലിസ്റ്റും എടുത്തുമാറ്റുന്നു, യഥാർത്ഥ ലിസ്റ്റ് ശൂന്യമാക്കുന്നു.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: സെന്റിനൽ ലിസ്റ്റിന്റെ വാലിൽ ഈ റൗണ്ട് ഡ്രെയ്നിംഗിന്റെ അതിർത്തി അടയാളപ്പെടുത്തുന്നു, സെന്റിനലിന് മുമ്പുള്ള ഘടകങ്ങൾ മാത്രം പോപ്പ് ചെയ്യുന്നു.

`DrainGuard::new` ലിസ്റ്റിന്റെ വാലിൽ സെന്റിനൽ തൂക്കുന്നു, `pop_next` സെന്റിനലിന് മുമ്പുള്ള ഘടകങ്ങൾ ക്രമത്തിൽ മടക്കുന്നു; ഗാർഡ് ഡിസ്ട്രക്റ്റ് ചെയ്യുമ്പോൾ സെന്റിനൽ നീക്കം ചെയ്യുന്നു. ഡ്രെയ്നിംഗ് സമയത്ത് കോൾബാക്കുകൾക്ക് `push_back` അല്ലെങ്കിൽ `remove` മാത്രം ചെയ്യാം, പുതിയ ഘടകങ്ങൾ സെന്റിനലിന് ശേഷം വീഴുന്നു, ഈ റൗണ്ട് നീട്ടുന്നില്ല.

### ഇൻ-ഫ്ലൈറ്റ് സ്ലോട്ടുകൾ

`SlotState` എന്നത് `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan`, `OrphanNotif` എന്നിവയാണ്.

`InFlightSlot` സ്ഥിരം 64 ബൈറ്റ്, സ്റ്റേറ്റും ഓർഫൻ ഫ്ലാഗും ഒരേ ബൈറ്റിൽ ഞെരുക്കി വയ്ക്കുന്നു.

- `new`: നിർദ്ദിഷ്ട ജനറേഷൻ നമ്പറുള്ള ഫ്രീ സ്ലോട്ട് സൃഷ്ടിക്കുന്നു.
- `arm`: സ്ലോട്ട് ഫ്രീയിൽ നിന്ന് `Submitted` ലേക്ക് കടക്കുന്നു, ഓപ്പറേഷൻ തരവും സഹായ ഫ്ലാഗുകളും രേഖപ്പെടുത്തുന്നു.
- `register_waker` / `complete` / `complete_notif`: വേക്കർ രജിസ്റ്റർ ചെയ്യുക, കംപ്ലീഷൻ പ്രയോഗിക്കുക; രണ്ട് ഘട്ട ഓപ്പറേഷൻ ആദ്യം `PendingNotif` ലേക്ക് കടക്കുന്നു, രണ്ടാം ഘട്ടം പൂർത്തിയാകുമ്പോൾ വേക്ക് ചെയ്യുന്നു.
- `take_result`: കംപ്ലീഷന് ശേഷം റിസൾട്ട് കോഡും കംപ്ലീഷൻ ഫ്ലാഗും എടുക്കുന്നു.
- `abandon`: ടാസ്ക് ഉപേക്ഷിക്കപ്പെടുമ്പോൾ പേലോഡ് കൈമാറുന്നു; വലിപ്പം 24 ബൈറ്റിൽ കവിയാത്തതും അലൈൻമെന്റ് 8 ബൈറ്റിൽ കവിയാത്തതുമായ പേലോഡുകൾ ഇൻലൈൻ ആയി സംഭരിക്കുന്നു, ബാക്കിയുള്ളവ ബോക്സ് ചെയ്യുന്നു, കംപ്ലീഷൻ എത്തുമ്പോൾ മാത്രം ഡിസ്ട്രക്റ്റ് ചെയ്യുന്നു, സ്ലോട്ട് ഉടനടി റിലീസ് ചെയ്യാമെന്ന് സൂചിപ്പിക്കാൻ `true` മടക്കുന്നു.
- `abandon_keep_ctx`: കോൺടെക്സ്റ്റ് ഓവർലേ ഘടന കെർണൽ ഇപ്പോഴും കൈവശം വയ്ക്കുമ്പോൾ സ്റ്റേറ്റ് മാത്രം മാറ്റുന്നു, പേലോഡ് എഴുതുന്നില്ല.
- `reset_free`: സ്ലോട്ട് ശൂന്യമാക്കി ജനറേഷൻ മുന്നോട്ട് നീക്കുന്നു; ജനറേഷൻ തീരുമ്പോൾ പുനരുപയോഗിക്കാനാവില്ലെന്ന് റിപ്പോർട്ട് ചെയ്യുന്നു.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: സ്റ്റേറ്റും ഫ്ലാഗുകളും ജനറേഷനും വായിക്കുന്നു.
- `ctx_raw_ptr` / `raw_ctx_ptr`: കോൺടെക്സ്റ്റിന്റെ റോ വിലാസം നേടുന്നു; `gen_raw` / `is_free_raw` റഫറൻസ് ഉണ്ടാക്കാതെ ജനറേഷനും ഫ്രീ അവസ്ഥയും വായിക്കുന്നു.

`SlotCtx` 32 ബൈറ്റ് യൂണിയൻ ആണ്, ഓഫ്സെറ്റ് 0 സ്ലോട്ട് വിലാസവുമായി ഒത്തുപോകുന്നു.

- `empty` / `is_inline`: ശൂന്യമായ കോൺടെക്സ്റ്റ് സൃഷ്ടിക്കുന്നു, പേലോഡ് ഇൻലൈൻ ആക്കാനാകുമോ എന്ന് നിർണ്ണയിക്കുന്നു.
- `raw_ptr`: പ്ലാറ്റ്ഫോമിന് നൽകുന്ന റോ 32-ബൈറ്റ് കാഴ്ച.
- `store_orphan` / `drop_orphan`: ഓർഫൻ പേലോഡ് എഴുതി ഡിസ്ട്രക്ടർ ഇൻസ്റ്റാൾ ചെയ്യുന്നു, അല്ലെങ്കിൽ ഉടമ കോറിൽ റിലീസ് ചെയ്യുന്നു.

`SlotKey` `idx` ഉം `r#gen` ഉം കൊണ്ട് നിർമ്മിതമാണ്, `encode` / `decode` 64-ബിറ്റ് വാക്കിനും കീയ്ക്കും ഇടയിൽ പരിവർത്തനം ചെയ്യുന്നു. `CompleteAction` `None`, `Wake`, `ReleaseSlot` എന്നിവയാണ്.

### പേജിംഗ് സ്ലാബ്

`PagedSlab` 4KB പേജുകളിൽ 64 ഇൻ-ഫ്ലൈറ്റ് സ്ലോട്ടുകൾ കൈകാര്യം ചെയ്യുന്നു, `SLOT_PER_PAGE` ഓരോ പേജിലെയും സ്ലോട്ട് എണ്ണം, `Page` പേജ് ലേയൗട്ട് തരം, കംപൈൽ-ടൈം അസർഷൻ 4096 ബൈറ്റും 4096 അലൈൻമെന്റുമാണ്.

- `new` / `with_min_keep_page`: ടേബിൾ സൃഷ്ടിക്കുന്നു, കുറഞ്ഞത് നിലനിർത്തേണ്ട പേജുകളുടെ എണ്ണം സജ്ജമാക്കുന്നു.
- `alloc` / `free`: ലോഡ് ചെയ്ത സ്ലോട്ട് അലോക്കേറ്റ് ചെയ്ത് കീ മടക്കുന്നു, അല്ലെങ്കിൽ കീ ഉപയോഗിച്ച് റിലീസ് ചെയ്യുന്നു; ജനറേഷൻ തീർന്ന സ്ലോട്ടുകൾ റിട്ടയർ ചെയ്യുന്നു, ഫ്രീ ബിറ്റ്മാപ്പിലേക്ക് തിരികെ വരുന്നില്ല.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: കീ ഉപയോഗിച്ച് റോ പോയിന്റർ, പങ്കിട്ട കാഴ്ച അല്ലെങ്കിൽ എക്സ്ക്ലൂസീവ് കാഴ്ച നേടുന്നു; കാലഹരണപ്പെട്ട കീകൾ `None` മടക്കുന്നു.
- `reclaim_idle`: മോണോടോണിക് നാനോസെക്കൻഡ് ക്ലോക്ക് സ്വീകരിക്കുന്നു, EWMA ലക്ഷ്യത്തിനനുസരിച്ച് പൂർണ്ണമായി ശൂന്യമായ പേജുകൾ റിലീസ് ചെയ്ത് പേജുകളുടെ എണ്ണം മടക്കുന്നു.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: സജീവ സ്ലോട്ടുകളുടെ എണ്ണം, സജീവ പേജുകളുടെ എണ്ണം, ഉപയോഗിച്ച ബൈറ്റുകൾ, പുതിയ പേജുകളുടെ ജനറേഷൻ തുടക്കം.

### റെഡി ടേബിൾ

`ReadyTable` 64 സ്ലോട്ടുകളുള്ള സെഗ്മെന്റുകളിൽ ഡിസ്ക്രിപ്റ്റർ സ്റ്റേറ്റ് സംഭരിക്കുന്നു, `READY_PER_SEG` ഓരോ സെഗ്മെന്റിലെയും സ്ലോട്ട് എണ്ണം.

- `new` / `with_min_keep_seg`: ടേബിൾ സൃഷ്ടിക്കുന്നു, കുറഞ്ഞത് നിലനിർത്തേണ്ട സെഗ്മെന്റുകളുടെ എണ്ണം സജ്ജമാക്കുന്നു.
- `register` / `unregister`: ഡിസ്ക്രിപ്റ്റർ രജിസ്റ്റർ ചെയ്ത് `ReadyKey` മടക്കുന്നു, അല്ലെങ്കിൽ കീ ഉപയോഗിച്ച് അൺരജിസ്റ്റർ ചെയ്ത് ജനറേഷൻ മുന്നോട്ട് നീക്കുന്നു; ഏറ്റവും പുതിയതായി റിലീസ് ചെയ്ത സ്ലോട്ട് ആദ്യം നൽകുന്നു, ബാക്കിയുള്ളവയ്ക്ക് ഏറ്റവും കുറഞ്ഞ ഫ്രീ സ്ലോട്ട് എടുക്കുന്നു.
- `mark_ready`: റെഡി ബിറ്റുകളും വായിക്കാവുന്ന ബൈറ്റ് സൂചനയും ലയിപ്പിക്കുന്നു, വായനയുടെയും എഴുത്തിന്റെയും വശങ്ങളിൽ വേക്ക് ചെയ്യപ്പെട്ട വേക്കർമാരെ മടക്കുന്നു.
- `take_rd_hint` / `peek_rd_hint`: വായിക്കാവുന്ന ബൈറ്റ് സൂചന എടുക്കുകയോ വായിക്കുകയോ ചെയ്യുന്നു, കാലഹരണപ്പെട്ട കീകൾ `None` മടക്കുന്നു.
- `poll_read` / `poll_write`: ഇതിനകം റെഡിയാണെങ്കിൽ കാഷെ ചെയ്ത മാസ്ക് മടക്കുന്നു, അല്ലെങ്കിൽ നിലവിലെ വേക്കർ രജിസ്റ്റർ ചെയ്ത് `Pendingegin` മടക്കുന്നു; കാലഹരണപ്പെട്ട കീകൾ `Ready(None)` മടക്കുന്നു.
- `clear_ready`: നിർദ്ദിഷ്ട റെഡി ബിറ്റ് നീക്കം ചെയ്യുന്നു; വായനാക്ഷമത ബിറ്റ് മായ്ക്കുമ്പോൾ ബൈറ്റ് സൂചനയും ഒപ്പം ഉപേക്ഷിക്കുന്നു.
- `reclaim_idle`: പൂർണ്ണമായി ശൂന്യമായ സെഗ്മെന്റുകൾ റിലീസ് ചെയ്ത് സെഗ്മെന്റുകളുടെ എണ്ണം മടക്കുന്നു, റിട്ടയർ ചെയ്ത സ്ലോട്ടുകൾ ഉള്ള സെഗ്മെന്റുകൾ നിലനിർത്തുന്നു.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: റോ പോയിന്ററും സജീവ കണക്കുകളും.

`ReadyMask` അടഞ്ഞ 4-ബിറ്റ് കൂട്ടമാണ് (`u8` ആയി സംഭരിക്കുന്നു), `EMPTY`, `READ`, `WRITE`, `EOF`, `ERR` എന്നിവ സ്ഥിര ബിറ്റുകൾ; `from_raw` അജ്ഞാത ബിറ്റുകൾ ഉപേക്ഷിക്കുന്നു, `raw`, `is_empty`, `has`, `has_any`, `union`, `without` എന്നിവ ബിറ്റ് പ്രവർത്തനങ്ങൾ നൽകുന്നു, കൂടാതെ `BitOr`, `BitOrAssign`, `BitAnd` നടപ്പിലാക്കുന്നു.

`ReadyKey` `idx` ഉം `r#gen` ഉം കൊണ്ട് നിർമ്മിതമാണ്, `encode` / `decode` 64-ബിറ്റ് വാക്കിനും കീയ്ക്കും ഇടയിൽ പരിവർത്തനം ചെയ്യുന്നു. ജനറേഷൻ `GEN_MAX` (2³¹ − 1) കവിയരുത്, പരിധിയെത്തിയ സ്ലോട്ടുകൾ റിട്ടയർ ചെയ്ത് പിന്നീട് നൽകുന്നില്ല. `ReadySlot` `new`, `r#gen`, `rd_hint`, `ready_mask` നൽകുന്നു.
