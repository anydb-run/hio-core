[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Tabaka la msingi la kumbukumbu ndogo la runtime ya hio hutoa miundo mitatu kwa mzunguko wa matukio wa kiini kimoja: mnyororo wa kusubiri unaopenya, sloti zinazoendelea zinazosimamiwa kwa kurasa, na jedwali linalohifadhi hali ya utayari ya vifafanuzi.

Simu za mfumo zinazokamilika hushikilia bafa na miundo ya jukwaa hadi zirejee, lakini kazi inaweza kughairiwa kwanza; kipanga ratiba pia lazima kiondoe wakers kwa mpangilio wa FIFO, na kuacha matukio ya ukingo ambayo kerneli huyaripoti mara moja tu upande wa mtumiaji. Miundo yote mitatu ni ya kiini kimoja tu; haishirikiwi kati ya nyuzi.

## Sifa kuu

- Mnyororo wa kusubiri unaopenya: `LinkNode` huchukua baiti 16, hupatikana kwa viashiria vya mbele na nyuma pamoja na ofseti isiyobadilika; orodha haimiliki vipengee, `DrainGuard` hutumia sentinel kutekeleza uondoshaji salama wa kuingia tena kwa mpangilio wa FIFO, na callback zinaweza kuendelea kuingiza kwenye foleni baada ya sentinel.
- Sloti zinazoendelea: `InFlightSlot` ni baiti 64 hasa, `SlotCtx` iko katika mwanya 0, muundo wa ufunikaji wa jukwaa unaweza kupeana anwani ya sloti moja kwa moja kwa kerneli.
- Mzigo wa yatima: wakati wa kughairi, mizigo isiyozidi baiti 24 kwa ukubwa na isiyozidi baiti 8 kwa mpangilio huhifadhiwa ndani (inline), mingine hupangwa kwenye boksi; zote mbili huachiliwa tu ukamilifu unapowasili, na destructor hubaki kwenye kiini mmiliki.
- Bodi ya kurasa: kila ukurasa ni 4KB na huchukua sloti 64; bitmapi za ngazi mbili za `u64` hutumia `trailing_zeros` mara moja kila moja kupata ukurasa tupu na sloti tupu.
- Urejeshaji unaojibadilisha: `PagedSlab::reclaim_idle` hutumia EWMA ya nambari kamili kukadiria idadi ya sloti hai, na hurejesha tu kurasa zenye maski zilizojaa kabisa.
- Kuzuia ABA: kizazi cha juu zaidi cha ukurasa unaorejeshwa huinua `gen_floor` inayofuata mwelekeo mmoja; kurasa mpya huanza kutoka kizazi cha juu zaidi, na ukamilishaji uliochelewa hautaweza kugonga sloti iliyotumika tena.
- Akiba ya utayari: `ReadySlot` haizidi baiti 48, huhifadhi `ReadyMask`, idadi ya baiti zinazoweza kusomwa, na waker za pande za kusoma na kuandika; urejeshaji wa sehemu pia huhitaji sloti ziwe tupu kabisa.
- Uamuzi wa uhai kwa ulinganisho mmoja: sloti huweka kizazi kizima katika biti 32 za chini za neno la biti 64, na biti ya juu zaidi hutumika kama alama ya utupu; funguo zinazozidi `GEN_MAX` hukataliwa kwanza, na ulinganisho mmoja unatosha kubaini kama sloti iko hai. Sloti tupu, sloti zilizostaafu, na maingizo tupu ya saraka hazilingani na funguo yoyote; matukio yaliyochelewa na funguo za kughushi hayapati kuingia.
- Akiba ya sloti ya hivi karibuni: sloti iliyowasilishwa au kuachiliwa hivi karibuni, pamoja na anwani na ufunguo, hubaki ndani ya jedwali; usajili na uondoaji wake hausomi saraka wala haugusi bitmapi; wakati muunganisho unafungwa, kinachogongwa ni mstari huo wa akiba uliopashwa joto mapema wakati muunganisho ulipokubaliwa.
- Hakuna utegemezi wa nje: hutumia tu maktaba ya kawaida na madai ya mpangilio ya `hio_trait`; haileti kufuli, atomiki, wala aina zinazoshirikiwa kati ya viini.
- Mpangilio wa wakati wa kompili: miundo muhimu hufungwa ukubwa wa baiti na mpangilio na `assert_size!` na `assert_align!`.

## Mpangilio wa faili

- `src/lib.rs`: uhamishaji wa moduli; aina za umma huingizwa zote kutoka kwenye mzizi wa crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` na `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` ya baiti 64, ufunguo wa kizazi, na muktadha wa mzigo wa yatima.
- `src/paged.rs`: kurasa za 4KB, bitmapi za ngazi mbili, na urejeshaji wa ngazi ya kurasa.
- `src/ready.rs`: sloti za utayari zisizozidi baiti 48, saraka za sehemu, na akiba ya utayari.
- `examples/slab_basic.rs`: onyesho kamili linaloweza kuendeshwa.

## Matumizi na kiolesura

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

Onyesho kamili linaonekana katika [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Kiolesura

### Orodha iliyounganishwa inayopenya

`LinkTarget` hubainisha mwanya wa baiti `NODE_OFFSET` wa `LinkNode` iliyopachikwa ndani; thamani mara tu inapoingia kwenye orodha lazima ihifadhi anwani isiyobadilika; onyesho hutumia `Box` pamoja na pin kufanikisha hili.

`IntrusiveList<T>` haimiliki vipengee; hubadilisha tu viashiria vya nodi.

- `new` / `is_empty`: kuunda orodha tupu na kuangalia kama ni tupu.
- `push_back` / `push_front`: kuingiza mwishoni au mwanzoni wa orodha; mwitaji huhakikisha lengo ni thabiti na halijaunganishwa kwenye orodha nyingine.
- `peek_front` / `peek_back`: kusoma lengo la mwanzo au mwisho bila kuliondoa kwenye orodha.
- `pop_front` / `pop_back`: kuondoa kwenye orodha na kurudisha lengo.
- `remove`: kuondoa lengo lililotajwa kwa muda usiobadilika; likiwa halijaunganishwa kwenye orodha hurudisha `false`.
- `detach_all`: kuchukua orodha yote kwa muda usiobadilika; orodha ya awali hubaki tupu.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel huweka alama ya ukingo wa uondoshaji wa awamu hii mwishoni mwa orodha; hutoa tu vipengee vilivyo mbele ya sentinel.

`DrainGuard::new` huweka sentinel mwishoni mwa orodha, na `pop_next` hurudisha vipengee vilivyo mbele ya sentinel moja baada ya nyingine; destructor ya mlinzi huondoa sentinel. Wakati wa uondoshaji, callback zinaweza tu kutumia `push_back` au `remove`; vipengee vipya huanguka baada ya sentinel, hivyo haviongezi muda wa awamu hii.

### Sloti zinazoendelea

`SlotState` ni `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` na `OrphanNotif`.

`InFlightSlot` ina ukubwa usiobadilika wa baiti 64; hali na alama ya yatima hufinywa katika baiti moja.

- `new`: kuunda sloti tupu yenye kizazi kilichotajwa.
- `arm`: sloti huondoka kwenye utupu kwenda `Submitted`, na kurekodi aina ya operesheni pamoja na alama za ziada.
- `register_waker` / `complete` / `complete_notif`: kusajili waker na kutumia ukamilifu; operesheni ya hatua mbili huingia kwanza `PendingNotif`, kisha hatua ya pili inayokamilisha huamsha.
- `take_result`: baada ya kukamilika, huchukua msimbo wa matokeo na alama ya ukamilifu.
- `abandon`: kazi inapotupwa, mzigo huhamishwa; mizigo isiyozidi baiti 24 kwa ukubwa na isiyozidi baiti 8 kwa mpangilio huhifadhiwa ndani, mingine hupangwa kwenye boksi, na huharibiwa tu ukamilifu unapowasili; kurudisha `true` hudhihirisha kuwa sloti inaweza kuachiliwa mara moja.
- `abandon_keep_ctx`: kerneli bado inaposhikilia muundo wa ufunikaji wa muktadha, hubadilisha hali tu, bila kuandika mzigo.
- `reset_free`: husafisha sloti na kuendeleza kizazi; kizazi kinapokwisha, huripoti kuwa sloti haiwezi kutumika tena.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: kusoma hali, alama, na kizazi.
- `ctx_raw_ptr` / `raw_ctx_ptr`: kupata anwani ghafi ya muktadha; `gen_raw` / `is_free_raw` husoma kizazi na hali ya utupu bila kuunda rejeleo.

`SlotCtx` ni muungano wa baiti 32; mwanya wake 0 unaambatana na anwani ya sloti.

- `empty` / `is_inline`: kuunda muktadha tupu na kubainisha kama mzigo unaweza kuhifadhiwa ndani.
- `raw_ptr`: mwonekano ghafi wa baiti 32 unaokabidhiwa kwa jukwaa.
- `store_orphan` / `drop_orphan`: kuandika mzigo wa yatima na kusakinisha destructor, au kuachilia kwenye kiini mmiliki.

`SlotKey` inaundwa na `idx` na `r#gen`; `encode` / `decode` hubadilisha kati ya neno la biti 64 na ufunguo. `CompleteAction` ni `None`, `Wake` na `ReleaseSlot`.

### Bodi ya kurasa

`PagedSlab` husimamia sloti 64 zinazoendelea kwa kurasa za 4KB; `SLOT_PER_PAGE` ni idadi ya sloti kwa kila ukurasa; `Page` ni aina ya mpangilio wa ukurasa, na madai ya wakati wa kompili ni baiti 4096 na mpangilio wa 4096.

- `new` / `with_min_keep_page`: kuunda jedwali na kuweka idadi ya chini ya kurasa zinazohifadhiwa.
- `alloc` / `free`: kugawa sloti iliyopakiwa na kurudisha ufunguo, au kuachilia kwa ufunguo; sloti ambazo kizazi kimekwisha hustaafu na hazirudi tena kwenye bitmapi ya utupu.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: kupata kiashiria ghafi, mwonekano wa kushirikiwa, au mwonekano wa kipekee kwa ufunguo; ufunguo uliopitwa na wakati hurudisha `None`.
- `reclaim_idle`: hupokea saa ya nanosekunde isiyorudi nyuma; kwa lengo la EWMA huachilia kurasa zote tupu na kurudisha idadi ya kurasa.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: idadi ya sloti hai, idadi ya kurasa hai, baiti zinazotumika, na mwanzo wa kizazi cha kurasa mpya.

### Jedwali la utayari

`ReadyTable` huhifadhi hali za vifafanuzi katika sehemu za sloti 64; `READY_PER_SEG` ni idadi ya sloti kwa kila sehemu.

- `new` / `with_min_keep_seg`: kuunda jedwali na kuweka idadi ya chini ya sehemu zinazohifadhiwa.
- `register` / `unregister`: kusajili kifafanuzi na kurudisha `ReadyKey`, au kufuta kwa ufunguo na kuendeleza kizazi; sloti zilizoachiliwa hivi karibuni hutolewa kwa kipaumbele, na zilizobaki huchukua sloti ya chini zaidi iliyo tupu.
- `mark_ready`: huunganisha biti za utayari na kidokezo cha baiti zinazoweza kusomwa, na kurudisha wakers walioamshwa upande wa kusoma na kuandika.
- `take_rd_hint` / `peek_rd_hint`: kuchukua au kusoma kidokezo cha baiti zinazoweza kusomwa; ufunguo uliopitwa na wakati hurudisha `None`.
- `poll_read` / `poll_write`: ikiwa tayari, hurudisha maski ya akiba; vinginevyo husajili waker wa sasa na kurudisha `Pending`; ufunguo uliopitwa na wakati hurudisha `Ready(None)`.
- `clear_ready`: kuondoa biti ya utayari iliyotajwa; biti ya kusomeka inapofutwa, kidokezo cha baiti pia hutupwa.
- `reclaim_idle`: huachilia sehemu zote tupu na kurudisha idadi ya sehemu; sehemu zenye sloti zilizostaafu huhifadhiwa.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: kiashiria ghafi na takwimu za shughuli hai.

`ReadyMask` ni seti funge ya biti 4 (huhifadhiwa kama `u8`); `EMPTY`, `READ`, `WRITE`, `EOF` na `ERR` ni biti zisizobadilika; `from_raw` hutupa biti zisizojulikana; `raw`, `is_empty`, `has`, `has_any`, `union` na `without` hutoa shughuli za biti; pia hutekeleza `BitOr`, `BitOrAssign` na `BitAnd`.

`ReadyKey` inaundwa na `idx` na `r#gen`; `encode` / `decode` hubadilisha kati ya neno la biti 64 na ufunguo. Kizazi hakizidi `GEN_MAX` (2³¹ − 1); sloti zinazofika kilele hustaafu na hazitolewi tena. `ReadySlot` hutoa `new`, `r#gen`, `rd_hint` na `ready_mask`.
