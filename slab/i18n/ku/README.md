[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Qata bingehîn a kêm-mezanî ya runtime-ê hio, sê beşên avahîyê ji bo xulasa bûyerên yek-çekirdekî peyda dike: zincîrên çavdêriya têketinî, slotên giştî bi rêveberiya rûpelan, û tabloya cache ya rewşa amadebûna nîşanderan.

Bixwedanên sîstemê yên temamker heta veguherandinê buffer û avahiyên platformê digirin, lê peyv dikare beriya wê cancel bibe; scheduler hûn jî divê rawestîneran bi rêza FIFO vala bike û bûyerên sergirtî yên ku kernel tenê carekê ragihandine li aliyê bikarhênerê bixe. Hemû sê beşên avahîyê tenê têkiliya yek çekirdekî ne, di navbera nexşan de nayên parvekirin.

## Taybetmên bingehîn

- Zincîrên çavdêriya têketinî: `LinkNode` 16 byte digire, bi nîşana pêş û paş û veqetandina sabit tê dîtin; zincîr elementan naxwe, `DrainGuard` bi sentinel-ek rêza valakirina FIFO ya ewle-ji-nûdengiyê pêk tîne, callback dikare piştî sentinel-ê li zincîrê zêde bike.
- Slotên giştî: `InFlightSlot` rastî 64 byte ye, `SlotCtx` li veqetandina 0 ye, avahiya perwerdeya platformê dikare nava slotê rasterast bidê kernel-ê.
- Barê bêtevî: dema cancel, barê ku mezinahiya wê ji 24 byte zêdetir nabe û veqetandina wê ji 8 byte zêdetir nabe rasterast tê danîn, barên mayî di qutiyê de tên danîn; her du jî tenê dema temamker anîna tê xilas kirin, destructor di çekirdekê xwedî de dimîne.
- Tavê rûpelan: her rûpel 4KB ye, 64 slot digire, her du nîşaneya bîtm a `u64` carekê `trailing_zeros` ji bo dîtinina rûpelê vala û slotê vala bikar tîne.
- Veguhastina xwezayî: `PagedSlab::reclaim_idle` bi EWMA ya hejmaran hejmara slotên çalak texmîn dike, tenê rûpelên ku maska wan tije xilas dike.
- Paşguhkirina ABA: koda herî mezin a veguhastina rûpelan `gen_floor` yektarî zêde dike, rûpelên nû ji koda bilindtir dest pê dikin, temamkerên dereng li slotên dubare bikaranînê nakevin.
- Cache ya amadebûnê: `ReadySlot` ji 48 byte zêdetir nabe, `ReadyMask`, hejmara byte-xwendinê û rawestînerên aliyên xwendin û nivîsînê diparêze; veguhastina beş jî dixwaze ku hemû slot vala bin.
- Diyarkirina jîndarî bi yek berawirdkirinê: slot koda xwe rasterast di 32 cihên jêrîn ên bîna 64-îte de dimêşîne, cihê herî bilind ji bo nîşana valahî ye; kîlîdên ji `GEN_MAX` mezintir beriya wê tên redkirin, bi yek berawirdkirinê tê diyarkirin ka jîndar e an na, slotên vala, slotên mamelî û beşên vala ji her kîlîdekê nayên hevkirin, bûyerên dereng û kîlîdên made nayên têketin.
- Cache ya nêzîkî slotan: slotê dawî hatî dayîn an berdana bi nava û kîlîda xwe di tabloyê de dimîne, danîna û jêbirina wê li ser tabloyê naxwîne, li nîşaneya bîtm naxe; dema girêdanê tê girtin, ew cache line ya ku dema qebûnkirina girêdanê tê germkirin e.
- Bê girêdayî derveyî: tenê kitiya standard û rastbûnên avahiyê yên `hio_trait` bikar tîne, kilît, atomîk an tipeyên parvekarîya navbera çekirdekan naze.
- Avahiya dema derxistinê: beşên girîng bi `assert_size!` û `assert_align!` mezinahiya byte û veqetandinê sabit dike.

## Avahiya pelan

- `src/lib.rs`: derxistina modulan, tipeyên vekirî hemû ji kokê crate têne vexwarin.
- `src/list.rs`: `LinkNode`, `IntrusiveList` û `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` a 64-byte, kîlîda gen û çarçoveya barê bêtevî.
- `src/paged.rs`: rûpelên 4KB, nîşaneya bîtm a du-stûyî û veguhastina rûpelan.
- `src/ready.rs`: slotên amadebûnê heta 48 byte, tabloya beşan û cache ya amadebûnê.
- `examples/slab_basic.rs`: nîşandana temam a mezin.

## Bikaranîn û Navî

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

Nîşandana temam li [examples/slab_basic.rs](../../examples/slab_basic.rs) ye.

## Navî

### Zincîra çavdêriya têketinî

`LinkTarget` veqetandina byte a têketandina `LinkNode` bi `NODE_OFFSET` nîşan dide; nirx piştî têketina zincîrê divê nava wê sabit bimîne, nîşander bi `Box` û pin-ê pêk tê.

`IntrusiveList<T>` elementan naxwe, tenê nîşanên knoktan biguherîne.

- `new` / `is_empty`: zincîra vala çê dike û valahiyê diyar dike.
- `push_back` / `push_front`: li dawî an destpêkê di zincîrê de tê danîn, dewamker nava armancê sabit û di zincîra din de nabe.
- `peek_front` / `peek_back`: armancê destpêkê û dawiyê dixwîne bêyî ji zincîrê jêbirin.
- `pop_front` / `pop_back`: ji zincîrê jê dike û armancê vedigerîne.
- `remove`: bi dema sabit armancê diyarkirî jê dike, dema di zincîrê de nebe `false` vedigerîne.
- `detach_all`: bi dema sabit zincîra temam dişîne, zincîra berê vala dibe.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel li dawî zincîrê sînorê valakirina vê carê nîşan dike, tenê elementên beriya sentinel-ê derdixîne.

`DrainGuard::new` sentinel-ê li dawî zincîrê digirê, `pop_next` elementên beriya sentinel-ê yek bi yek vedigerîne; dema destructorê guard, sentinel tê jêbirin. Di dema valakirinê de callback tenê `push_back` an `remove` dikare bikar bîne, elementên nû piştî sentinel-ê dikevin, vê carê dirêj nake.

### Slotên giştî

`SlotState` wekî `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` û `OrphanNotif` ye.

`InFlightSlot` sabit 64 byte ye, rewş û nîşana bêtevî di heman byte de tên pûçkirin.

- `new`: slotê vala bi koda diyarkirî çê dike.
- `arm`: slot ji valahî dikeve `Submitted`, cureya kar û nîşana alîkareyê tomar dike.
- `register_waker` / `complete` / `complete_notif`: rawestînerê tomar dike, temamkerê sepandin dike; karên du-pêşan beriya `PendingNotif` dikevin, temamkerê duyemîn dîsa rawestînerê wergerîne.
- `take_result`: piştî temamker, koda encamê û nîşana temamkerê derdixe.
- `abandon`: dema peyv tê vegerandin barê werbigire; barê ku mezinahiya wê ji 24 byte zêdetir nabe û veqetandina wê ji 8 byte zêdetir nabe rasterast tê danîn, mayî di qutiyê de tên danîn, tenê dema temamker anîna tê xilas kirin, veguherandina `true` nîşan dide ku slot dikare rasterast were xilas kirin.
- `abandon_keep_ctx`: dema kernel hîn avahiya perwerdeya çarçoveyê digire tenê rewşê biguherîne, barê naye nivîsîn.
- `reset_free`: slotê paqij dike û koda zêde dike; dema kodan qedîna, nêzîkî nehatî dubare bikaranînê rapo dike.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: rewş, nîşan û kodê dixwînin.
- `ctx_raw_ptr` / `raw_ctx_ptr`: nava xav a çarçoveyê distînin; `gen_raw` / `is_free_raw` bêsêwira referans kodê û rewşa valahiyê dixwînin.

`SlotCtx` yekîniyeke 32-byte ye, veqetandina 0 û nava slotê wekhev e.

- `empty` / `is_inline`: çarçoveya vala çê dike, diyar dike ka bar dikare rasterast were danîn an na.
- `raw_ptr`: nava xav a 32-byte ji bo platformê didînin.
- `store_orphan` / `drop_orphan`: barê bêtevî dinivîsin û destructorê saz dikin, an li çekirdekê xwedî xilas dike.

`SlotKey` ji `idx` û `r#gen` pêk tê, `encode` / `decode` di navbera bîna 64-îte û kîlîdê de veguherandînê dike. `CompleteAction` wekî `None`, `Wake` û `ReleaseSlot` ye.

### Tavê rûpelan

`PagedSlab` 64 slotên giştî bi rûpelên 4KB rê ve dike, `SLOT_PER_PAGE` hejmara slotan di her rûpelê de ye, `Page` tipa avahiyê ya rûpelê ye, dema derxistinê 4096 byte ye û veqetandina 4096 tê rastbûn.

- `new` / `with_min_keep_page`: tabloyê çê dike û hejmara herî kêm a rûpelên mayînê diyar dike.
- `alloc` / `free`: slotê barkirî belav dike û kîlîdê vedigerîne, an bi kîlîdê xilas dike; slotên ku koda wan qediyayî dimamin, vegeriya nîşaneya bîtm a valahî nayên.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: bi kîlîdê nava xav, nêra parve an nêra ekskluzîf distînin; kîlîdên qels `None` vedigerînin.
- `reclaim_idle`: saeta nanosecond yektarî werdigire, bi armancê EWMA rûpelên vala xilas dike û hejmara rûpelan vedigerîne.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: hejmara slotên çalak, hejmara rûpelên çalak, byte girtî û destpêka koda rûpelên nû.

### Tabloya amadebûnê

`ReadyTable` rewşa nîşanderan bi beşên 64 slotê diparêze, `READY_PER_SEG` hejmara slotan di her beşê de ye.

- `new` / `with_min_keep_seg`: tabloyê çê dike û hejmara herî kêm a beşên mayînê diyar dike.
- `register` / `unregister`: nîşanderê tomar dike û `ReadyKey` vedigerîne, an bi kîlîdê jê dike û koda zêde dike; slotê dawî xilasbûyî beriya hemûyan tê dayîn, mayî slotê vala yê herî kêm tê hilbijartin.
- `mark_ready`: bitên amadebûnê û nîşana byte-xwendinê tîne, rawestînerên aliyên xwendin û nivîsînê yên hatine rawestandin vedigerîne.
- `take_rd_hint` / `peek_rd_hint`: nîşana byte-xwendinê derdixe an dixwîne, kîlîdên qels `None` vedigerînin.
- `poll_read` / `poll_write`: heke amade be maska cache vedigerîne, an na rawestînerê niha tomar dike û `Pending` vedigerîne; kîlîdên qels `Ready(None)` vedigerînin.
- `clear_ready`: bita amadebûnê diyarkirê derdixe; dema bita xwendinê tê paqijkirin, nîşana byte jî tê xerckirin.
- `reclaim_idle`: beşên vala xilas dike û hejmara beşan vedigerîne, beşên ku slotên mamelî hene tên parastin.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: nava xav û estadîstîkên çalak.

`ReadyMask` komîteke girtî ya 4-bit e (bi `u8` tê tomarkirin), `EMPTY`, `READ`, `WRITE`, `EOF` û `ERR` bitên sabit in; `from_raw` bitên nezanî xerckir dike, `raw`, `is_empty`, `has`, `has_any`, `union` û `without` operasyonên bit pêk tînin, `BitOr`, `BitOrAssign` û `BitAnd` jî têne destnîşankirin.

`ReadyKey` ji `idx` û `r#gen` pêk tê, `encode` / `decode` di navbera bîna 64-îte û kîlîdê de veguherandînê dike. Koda heta `GEN_MAX` (2³¹ − 1) ye, slotên ku qediya dema mameliya hîn nayên dayîn. `ReadySlot` `new`, `r#gen`, `rd_hint` û `ready_mask` peyda dike.
