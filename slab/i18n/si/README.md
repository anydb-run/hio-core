[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio රන්ටයිමයේ අඩු-මතක පදනම් ස්තරය, තනි-කෝර් ඉවෙන්ට් ලූපයක් සඳහා ව්යුහ තුනක් සපයයි: ඉන්ට්රූසිව් රැඳවුම් දාමය, පිටු-කළමනාකරණ ඉන්-ෆ්ලයිට් ස්ලොට්, සහ විස්තරකාරක සූදානම් තත්ත්වයන් කෑෂ් කරන වගුවක්.

සම්පූර්ණ වීම මත පදනම් වූ පද්ධති ඇමතුම් ආපසු එළඹෙන තෙක් බෆරය සහ වේදිකා ව්යුහයන් දරා සිටින නමුත්, කාර්යය මුලින්ම අවලංගු කළ හැක; කාලසටහන්කරු තවදුරටත් අවදි කරන්නන් පළමු-ඇතුළු-පළමු-පිට (FIFO) අනුපිළිවෙලින් හිස් කළ යුතු අතර, කර්නලය වරක් පමණක් වාර්තා කරන දාර සිදුවීම් පරිශීලක පැත්තේ රඳවා තබයි. ව්යුහ තුනම එක් කෝර් එකකට පමණක් අයත් වන අතර, ත්රෙඩ් අතර බෙදා නොගනී.

## ප්රධාන ලක්ෂණ

- ඉන්ට්රූසිව් රැඳවුම් දාමය: `LinkNode` බයිට් 16ක් ගනී; එය පෙර සහ පසු පොයින්ටර සහ ස්ථිර ඕෆ්සෙට් එකකින් ස්ථානගත වේ; දාමය මූලද්රව්යවල අයිතිය නොදරයි; `DrainGuard` සෙන්ටිනලයක් භාවිතයෙන් නැවත-ඇතුළු වීමට ආරක්ෂිත පළමු-ඇතුළු-පළමු-පිට (FIFO) ඉවත් කිරීම සිදු කරයි; කෝල්බැක් සෙන්ටිනලයෙන් පසුව ද පෝලිමට දිගටම එක් කළ හැක.
- ඉන්-ෆ්ලයිට් ස්ලොට්: `InFlightSlot` හරියටම බයිට් 64ක් වන අතර, `SlotCtx` ඕෆ්සෙට් 0 හි පිහිටයි; වේදිකා ආවරණ ව්යුහයට ස්ලොට් ලිපිනය කෙළින්ම කර්නලයට භාර දිය හැක.
- අනාථ පේලෝඩ්: අවලංගු කිරීමේදී බයිට් 24ට නොවැඩි ප්රමාණයක් සහ බයිට් 8ට නොවැඩි පෙළගැස්මක් ඇති පේලෝඩ් ඉන්ලයින් ලෙස ගබඩා වේ; ඉතිරි පේලෝඩ් බොක්ස් කරනු ලැබේ; දෙකම සම්පූර්ණ වීම පැමිණි විට පමණක් මුදා හරිනු ලබන අතර, ඩ්රොප් කිරීම අයිති කෝර් එකේම රැඳේ.
- පිටු ස්ලැබ්: සෑම පිටුවක්ම 4KB වන අතර ස්ලොට් 64ක් රඳවයි; මට්ටම් දෙකේ `u64` බිට්මැපය, හිස් පිටුවක් සහ හිස් ස්ලොටයක් සොයාගැනීමට එක් එක් වරක් `trailing_zeros` භාවිත කරයි.
- අනුවර්තනීය නැවත ලබාගැනීම: `PagedSlab::reclaim_idle` පූර්ණ සංඛ්යා EWMA එකක් භාවිතයෙන් සක්රීය ස්ලොට් ගණන ඇස්තමේන්තු කරන අතර, සම්පූර්ණයෙන් පිරුණු මාස්ක් ඇති පිටු පමණක් මුදා හරියි.
- ABA වැළැක්වීම: නැවත ලබාගත් පිටුවේ උපරිම ජෙනරේෂන් අංකය මොනොටොනික් `gen_floor` අගය ඉහළ නංවයි; නව පිටු ඊට වඩා ඉහළ ජෙනරේෂන් අංකයකින් ආරම්භ වේ; ප්රමාද වූ සම්පූර්ණ වීම් නැවත භාවිත කළ ස්ලොට්වලට නොවැදේ.
- සූදානම් කෑෂ්: `ReadySlot` බයිට් 48ට නොවැඩි වන අතර, `ReadyMask`, කියවිය හැකි බයිට් ගණන, සහ කියවීම/ලිවීම් යන දෙපැත්තේ අවදි කරන්නන් ගබඩා කරයි; කොටස් නැවත ලබාගැනීම ද ස්ලොට් සියල්ලම හිස් වීම අවශ්ය කරයි.
- තනි සංසන්දනයකින් ජීවීත්වය තීරණය කිරීම: ස්ලොටය ජෙනරේෂන් අංකය එලෙසම 64-බිට් වචනයේ පහළ 32 බිටුවලට තබන අතර, ඉහළම බිටුව නිදහස් බව සලකුණු කිරීමට රඳවා තබයි; `GEN_MAX` ඉක්මවන යතුරු මුලින්ම ප්රතික්ෂේප කරනු ලැබේ; එක් සංසන්දනයකින් ජීවීද යන්න තීරණය කළ හැක. හිස් ස්ලොට්, විශ්රාම ගිය ස්ලොට් සහ හිස් ඩිරෙක්ටරි ඇතුළත් කිරීම් ඕනෑම යතුරකට නොගැළපේ; ප්රමාද වූ සිදුවීම් සහ ව්යාජ යතුරු ඇතුළු විය නොහැක.
- නවතම ස්ලොට් කෑෂ්: මෑතකදී භාර දුන් හෝ මුදා හැරුණු ස්ලොට්, ලිපිනය සහ යතුර සමඟ වගුව තුළ රැඳේ; එහි ලියාපදිංචිය සහ ඉවත් කිරීම ඩිරෙක්ටරිය කියවන්නේ නැති අතර බිට්මැපය ස්පර්ශ නොකරයි; සම්බන්ධතාවය වැසීමේදී කෑෂ් හිට් වන්නේ සම්බන්ධතාවය පිළිගැනීමේදී පෙර-උණුසුම් කළ එම කෑෂ් පේළියමයි.
- බාහිර යැපීම් නැත: සම්මත පුස්තකාලය සහ `hio_trait` හි පිරිසැලසුම් සත්යාපන පමණක් භාවිත කරන අතර, ලොක්, පරමාණුක හෝ කෝර් හරහා බෙදාගන්නා වර්ග ඇතුළත් නොකරයි.
- සම්පාදන-කාලීන පිරිසැලසුම: ප්රධාන ව්යුහ `assert_size!` සහ `assert_align!` මගින් බයිට් ප්රමාණය සහ පෙළගැස්ම ස්ථාවර කර ඇත.

## ගොනු පිරිසැලසුම

- `src/lib.rs`: මොඩියුල අපනයන; ප්රසිද්ධ වර්ග සියල්ල crate මූලයෙන් ආයාත කරනු ලැබේ.
- `src/list.rs`: `LinkNode`, `IntrusiveList` සහ `DrainGuard`.
- `src/slot.rs`: බයිට් 64ක `InFlightSlot`, ජෙනරේෂන් යතුර සහ අනාථ පේලෝඩ් සන්දර්භය.
- `src/paged.rs`: 4KB පිටු, මට්ටම් දෙකේ බිට්මැප් සහ පිටු-මට්ටමේ නැවත ලබාගැනීම.
- `src/ready.rs`: බයිට් 48ට නොවැඩි සූදානම් ස්ලොට්, කොටස් නාමාවලිය සහ සූදානම් කෑෂ්.
- `examples/slab_basic.rs`: සම්පූර්ණ ක්රියාත්මක කළ හැකි ආදර්ශනයක්.

## භාවිතය සහ අතුරුමුහුණත්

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

සම්පූර්ණ ආදර්ශනය [examples/slab_basic.rs](../../examples/slab_basic.rs) හි බලන්න.

## අතුරුමුහුණත්

### ඉන්ට්රූසිව් සම්බන්ධිත ලැයිස්තුව

`LinkTarget` කාවැද්දූ `LinkNode` හි බයිට් ඕෆ්සෙට් `NODE_OFFSET` දක්වයි; අගයක් ලැයිස්තුවට ඇතුළු වූ පසු එය ස්ථිර ලිපිනයකම තිබිය යුතු අතර, ආදර්ශනයේ දී `Box` සමඟ pin භාවිතයෙන් මෙය සිදු කරයි.

`IntrusiveList<T>` මූලද්රව්යවල අයිතිය නොදරයි, නෝඩ් පොයින්ටර පමණක් නැවත ලියයි.

- `new` / `is_empty`: හිස් දාමයක් සෑදීම සහ හිස්ද යන්න පරීක්ෂා කිරීම.
- `push_back` / `push_front`: පසු හෝ ඉදිරි කෙළවරේ දාමයට ඇතුළු කිරීම; ඇමතුම් දෙන්නා ඉලක්කය ස්ථිර බවත් වෙනත් දාමයකට සම්බන්ධ නොවී ඇති බවත් සහතික කළ යුතුය.
- `peek_front` / `peek_back`: දාමයෙන් ඉවත් නොකර මුල් සහ අග ඉලක්ක කියවයි.
- `pop_front` / `pop_back`: දාමයෙන් ඉවත් කර ඉලක්කය ආපසු දෙයි.
- `remove`: නියත කාලයකින් නිශ්චිත ඉලක්කය ඉවත් කරයි; දාමයට ඇතුළත් නොවූ විට `false` ආපසු දෙයි.
- `detach_all`: නියත කාලයකින් සම්පූර්ණ දාමයම වෙන් කරගෙන, මුල් දාමය හිස් කරයි.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: සෙන්ටිනලය දාමයේ අග මෙම වටයේ ඉවත් කිරීමේ සීමාව සලකුණු කරයි; සෙන්ටිනලයට පෙර ඇති මූලද්රව්ය පමණක් පොප් කරයි.

`DrainGuard::new` දාමයේ අගට සෙන්ටිනලයක් තබයි; `pop_next` සෙන්ටිනලයට පෙර ඇති මූලද්රව්ය පිළිවෙලින් ආපසු දෙයි; ආරක්ෂකය ඩ්රොප් වන විට සෙන්ටිනලය ඉවත් කරයි. ඉවත් කිරීම අතරතුර කෝල්බැක් සඳහා අවසර ඇත්තේ `push_back` හෝ `remove` පමණි; නව මූලද්රව්ය සෙන්ටිනලයට පසුව වැටෙන අතර මෙම වටය දිගු නොකරයි.

### ඉන්-ෆ්ලයිට් ස්ලොට්

`SlotState` යනු `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` සහ `OrphanNotif` යන අගයන් වේ.

`InFlightSlot` බයිට් 64ක් ලෙස ස්ථිර වන අතර, තත්ත්වය සහ අනාථ සලකුණ එකම බයිටයට ඇසුරුම් කර ඇත.

- `new`: නිශ්චිත ජෙනරේෂන් අංකයක් සහිත හිස් ස්ලොටයක් සාදයි.
- `arm`: ස්ලොටය හිස් තත්ත්වයේ සිට `Submitted` තත්ත්වයට පිවිසෙයි; මෙහෙයුම් වර්ගය සහ සහායක සලකුණ වාර්තා කරයි.
- `register_waker` / `complete` / `complete_notif`: අවදි කරන්නා ලියාපදිංචි කිරීම සහ සම්පූර්ණ වීම යෙදවීම; දෙකොටස් මෙහෙයුම මුලින්ම `PendingNotif` වෙත පිවිසෙන අතර, දෙවන කොටස සම්පූර්ණ වූ පසුව පමණක් අවදි කරයි.
- `take_result`: සම්පූර්ණ වූ පසු ප්රතිඵල කේතය සහ සම්පූර්ණ වීමේ සලකුණ එළියට ගනී.
- `abandon`: කාර්යය අත්හැර දමන විට පේලෝඩ් පවරා දෙයි; බයිට් 24ට නොවැඩි ප්රමාණයක් සහ බයිට් 8ට නොවැඩි පෙළගැස්මක් ඇති පේලෝඩ් ඉන්ලයින් ලෙස ගබඩා වේ, ඉතිරි පේලෝඩ් බොක්ස් කරනු ලැබේ; සම්පූර්ණ වීම පැමිණි විට පමණක් ඒවා ඩ්රොප් කරනු ලැබේ; `true` ආපසු දුන්නොත් ස්ලොටය වහාම මුදා හැරිය හැකි බව අදහස් වේ.
- `abandon_keep_ctx`: කර්නලය තවමත් සන්දර්භ ආවරණ ව්යුහය දරා සිටින විට තත්ත්වය පමණක් වෙනස් කරයි, පේලෝඩ් ලියන්නේ නැත.
- `reset_free`: ස්ලොටය හිස් කර ජෙනරේෂන් අංකය ඉදිරියට ගෙන යයි; ජෙනරේෂන් අවසන් වූ විට නැවත භාවිත කළ නොහැකි බව වාර්තා කරයි.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: තත්ත්වය, සලකුණු සහ ජෙනරේෂන් අංකය කියවයි.
- `ctx_raw_ptr` / `raw_ctx_ptr`: සන්දර්භයේ අමු ලිපිනය ලබා ගනියි; `gen_raw` / `is_free_raw` යොමුවක් නොසාදා ජෙනරේෂන් අංකය සහ හිස් තත්ත්වය කියවයි.

`SlotCtx` යනු බයිට් 32ක සංගමයක් වන අතර, ඕෆ්සෙට් 0 ස්ලොට් ලිපිනය සමඟ සමපාත වේ.

- `empty` / `is_inline`: හිස් සන්දර්භයක් සාදයි, පේලෝඩ් එක ඉන්ලයින් කළ හැකිද යන්න තීරණය කරයි.
- `raw_ptr`: වේදිකාවට භාර දෙන අමු බයිට් 32ක දසුන.
- `store_orphan` / `drop_orphan`: අනාථ පේලෝඩ් එක ලියා එහි ඩ්රොප් ක්රියාව ස්ථාපනය කරයි, නැතහොත් අයිති කෝර් එක මත මුදා හරියි.

`SlotKey` `idx` සහ `r#gen` වලින් සමන්විත වේ; `encode` / `decode` 64-බිට් වචනය සහ යතුර අතර පරිවර්තනය කරයි. `CompleteAction` යනු `None`, `Wake` සහ `ReleaseSlot` වේ.

### පිටු ස්ලැබ්

`PagedSlab` 4KB පිටු මගින් ඉන්-ෆ්ලයිට් ස්ලොට් 64ක් කළමනාකරණය කරයි; `SLOT_PER_PAGE` යනු එක් පිටුවකට ස්ලොට් ගණනයි; `Page` යනු පිටු පිරිසැලසුම් වර්ගයයි; සම්පාදන-කාලීන සත්යාපනය මගින් එය බයිට් 4096ක් සහ 4096ට පෙළගැස්වී ඇති බව තහවුරු කරයි.

- `new` / `with_min_keep_page`: වගුව සාදයි, සහ අවම වශයෙන් රඳවා ගත යුතු පිටු ගණන සකසයි.
- `alloc` / `free`: පටවා ඇති ස්ලොටයක් වෙන් කර යතුරක් ආපසු දෙයි, නැතහොත් යතුර අනුව මුදා හරියි; ජෙනරේෂන් අවසන් වූ ස්ලොට් විශ්රාම යයි, නැවත හිස් බිට්මැපයට නොඑයි.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: යතුර අනුව අමු පොයින්ටරය, බෙදාගත් දසුන හෝ සුවිශේෂී දසුන ලබා ගනියි; කල් ඉකුත් වූ යතුරු `None` ආපසු දෙයි.
- `reclaim_idle`: මොනොටොනික් නැනෝතත්පර ඔරලෝසුවක් ලබා ගෙන, EWMA ඉලක්කය අනුව සම්පූර්ණයෙන් හිස් පිටු මුදා හරින අතර මුදා හැරුණු පිටු ගණන ආපසු දෙයි.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: සක්රීය ස්ලොට් ගණන, සක්රීය පිටු ගණන, වෙන් කළ බයිට් සහ නව පිටු සඳහා ජෙනරේෂන් ආරම්භක අගය.

### සූදානම් වගුව

`ReadyTable` ස්ලොට් 64ක කොටස් මගින් විස්තරකාරක තත්ත්ව ගබඩා කරයි; `READY_PER_SEG` යනු එක් කොටසකට ස්ලොට් ගණනයි.

- `new` / `with_min_keep_seg`: වගුව සාදයි, සහ අවම වශයෙන් රඳවා ගත යුතු කොටස් ගණන සකසයි.
- `register` / `unregister`: විස්තරකාරකය ලියාපදිංචි කර `ReadyKey` එකක් ආපසු දෙයි, නැතහොත් යතුර අනුව ඉවත් කර ජෙනරේෂන් අංකය ඉදිරියට ගෙන යයි; මෑතකදී මුදා හැරුණු ස්ලොටය පළමුව භාර දෙනු ලබන අතර, ඉතිරි අවස්ථාවලදී අවම හිස් ස්ලොටය ගනු ලැබේ.
- `mark_ready`: සූදානම් බිට් සහ කියවිය හැකි බයිට් ඉඟිය ඒකාබද්ධ කර, කියවීම සහ ලිවීම යන දෙපැත්තේ අවදි කරනු ලැබූ අවදි කරන්නන් ආපසු දෙයි.
- `take_rd_hint` / `peek_rd_hint`: කියවිය හැකි බයිට් ඉඟිය ගෙන යයි හෝ කියවයි; කල් ඉකුත් වූ යතුරු `None` ආපසු දෙයි.
- `poll_read` / `poll_write`: දැනටමත් සූදානම් නම් කෑෂ් කළ මාස්කය ආපසු දෙයි; නැතහොත් වත්මන් අවදි කරන්නා ලියාපදිංචි කර `Pending` ආපසු දෙයි; කල් ඉකුත් වූ යතුරු `Ready(None)` ආපසු දෙයි.
- `clear_ready`: නිශ්චිත සූදානම් බිට් ඉවත් කරයි; කියවිය හැකි බිට් එක හිස් කරන විට බයිට් ඉඟිය ද අත්හැර දමයි.
- `reclaim_idle`: සම්පූර්ණයෙන් හිස් කොටස් මුදා හරිමින් මුදා හැරුණු කොටස් ගණන ආපසු දෙයි; විශ්රාම ගිය ස්ලොට් අඩංගු කොටස් රඳවා ගනු ලැබේ.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: අමු පොයින්ටරය සහ සක්රීය සංඛ්යාලේඛන.

`ReadyMask` යනු සංවෘත බිට් 4ක කුලකයකි (`u8` ලෙස ගබඩා වේ); `EMPTY`, `READ`, `WRITE`, `EOF` සහ `ERR` ස්ථිර බිටු වේ; `from_raw` නොදන්නා බිටු ඉවත් කරයි; `raw`, `is_empty`, `has`, `has_any`, `union` සහ `without` බිට් මෙහෙයුම් සපයයි; තවද `BitOr`, `BitOrAssign` සහ `BitAnd` ක්රියාත්මක කරයි.

`ReadyKey` `idx` සහ `r#gen` වලින් සමන්විත වේ; `encode` / `decode` 64-බිට් වචනය සහ යතුර අතර පරිවර්තනය කරයි. ජෙනරේෂන් අංකය `GEN_MAX` (2³¹ − 1) නොඉක්මවිය යුතුය; උපරිමයට පැමිණි ස්ලොට් විශ්රාම ගිය පසු නැවත භාර නොදෙනු ලැබේ. `ReadySlot` `new`, `r#gen`, `rd_hint` සහ `ready_mask` සපයයි.
