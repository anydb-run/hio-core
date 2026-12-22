[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio se runtime se lae-geheue fondamentlaag, wat drie strukture vir die enkelkern-gebeurtenislus bied: 'n intrusiewe wagketting, paginasiebestuurde in-vluggleuwe, en 'n tabel wat die gereedheidstatus van beskrywers kas.

Voltooiende stelseloproepe hou die buffers en platformstrukture tot terugkeer vas, terwyl die taak intussen gekanselleer kan word; die skeduleerder moet ook die wekkers in FIFO-volgorde dreineer en randgebeurtenisse wat die kern slegs een keer rapporteer aan die gebruikerskant hou. Al drie strukture behoort aan slegs een kern en word nie oor drade gedeel nie.

## Kernkenmerke

- Intrusiewe wagketting: `LinkNode` beslaan 16 grepe en word deur voor- en agterwysers met 'n vaste verskuiwing gelokaliseer; die gekoppelde lys hou nie die elemente nie; `DrainGuard` gebruik 'n sentinel om 'n herintree-veilige FIFO-dreineering te bewerkstellig, en terugroepe kan ná die sentinel voortgaan om in die ry te voeg.
- In-vluggleuf: `InFlightSlot` is presies 64 grepe, `SlotCtx` is by verskuiwing 0 geleë, en die platform se oorlaagstruktuur kan die gleufadres direk aan die kern gee.
- Weeë-lading: by kansellasie word ladings met 'n grootte van hoogstens 24 grepe en 'n belyning van hoogstens 8 grepe inlyn gestoor, die res word in 'n boks geplaas; albei word eers vrygestel wanneer die voltooiing aankom, en die destruktor bly op die eienaarkern.
- Paginasiepaneel: elke bladsy is 4KB en hou 64 gleuwe; 'n twee-vlak `u64`-bietjiekaart gebruik elkeen een `trailing_zeros`-oproep om 'n leë bladsy en 'n leë gleuf te vind.
- Aanpasbare herwinning: `PagedSlab::reclaim_idle` skat die aantal aktiewe gleuwe met 'n heelgetal-EWMA en stel slegs bladsye vry waarvan die masker heeltemal vol is.
- ABA-beskerming: die maksimum generasie van 'n herwinde bladsy verhoog die monotoniese `gen_floor`; nuwe bladsye begin by 'n hoër generasie, en 'n laat voltooiing sal nie 'n hergebruikte gleuf tref nie.
- Gereedkas: `ReadySlot` is hoogstens 48 grepe groot en hou `ReadyMask`, die aantal leesbare grepe en die wekkers aan beide die lees- en skryfkant; segmentherwinning vereis ook dat alle gleuwe leeg is.
- Levendigheidstoets met 'n enkele vergelyking: die gleuf plaas die generasie onveranderd in die lae 32 bis van 'n 64-bis woord, met die hoogste bis as die vry-merker; sleutels bo `GEN_MAX` word vooraf verwerp, en 'n enkele vergelyking bepaal of dit lewendig is; leë gleuwe, afgetrede gleuwe en leë gidsinskrywings pas by geen sleutel nie, so laat gebeure en vervalste sleutels kan nie inkom nie.
- Onlangse-gleufkas: die mees onlangs afgelewerde of vrygestelde gleuf bly saam met sy adres en sleutel in die tabel; die registrasie en deregistrasie daarvan lees nie die gids nie en raak nie die bietjiekaart nie; wanneer die verbinding gesluit word, word presies daardie kaslyn getref wat vooraf verhit is toe die verbinding aanvaar is.
- Geen eksterne afhanklikhede nie: gebruik slegs die standaardbiblioteek en `hio_trait` se uitleg-asserties, en stel nie slotte, atome of kruiskern-gedeelde tipes in nie.
- Kompileertyd-uitleg: sleutelstrukture se grepegrootte en belyning word deur `assert_size!` en `assert_align!` vasgelê.

## Lêeruitleg

- `src/lib.rs`: module-uitvoere; openbare tipes word almal vanaf die crate-wortel ingevoer.
- `src/list.rs`: `LinkNode`, `IntrusiveList` en `DrainGuard`.
- `src/slot.rs`: 64-grepe `InFlightSlot`, generasiesleutels en die konteks vir weeslading.
- `src/paged.rs`: 4KB-bladsye, twee-vlak bietjiekaarte en bladsyvlak-herwinning.
- `src/ready.rs`: gereedgleuwe van hoogstens 48 grepe, segmentgidse en die gereedkas.
- `examples/slab_basic.rs`: volledige, uitvoerbare demonstrasie.

## Gebruik en koppelvlak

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

Sien [examples/slab_basic.rs](../../examples/slab_basic.rs) vir die volledige demonstrasie.

## Koppelvlak

### Intrusiewe gekoppelde lys

`LinkTarget` dui die grepe-verskuiwing `NODE_OFFSET` van die ingebedde `LinkNode` aan; sodra 'n waarde in die ketting is, moet dit 'n vaste adres behou; die demonstrasie doen dit met `Box` plus pin.

`IntrusiveList<T>` besit nie die elemente nie en herskryf slegs die noduswysers.

- `new` / `is_empty`: skep 'n leë ketting en toets vir leegtheid.
- `push_back` / `push_front`: voeg by die stert of kop by die ketting in; die oproeper waarborg die teiken is vas en nie in 'n ander ketting ingeskakel nie.
- `peek_front` / `peek_back`: lees die eerste of laaste teiken sonder om dit van die ketting te verwyder.
- `pop_front` / `pop_back`: verwyder van die ketting en gee die teiken terug.
- `remove`: verwyder 'n bepaalde teiken in konstante tyd; gee `false` terug as dit nie in die ketting is nie.
- `detach_all`: neem die hele ketting in konstante tyd weg; die oorspronklike ketting word leeg.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: die sentinel merk die dreineergrens van hierdie rondte by die kettingstert; slegs elemente voor die sentinel word gepop.

`DrainGuard::new` hang 'n sentinel aan die kettingstert, en `pop_next` gee die elemente voor die sentinel een vir een terug; wanneer die wag vernietig word, word die sentinel verwyder. Tydens dreinering kan terugroepe slegs `push_back` of `remove` doen; nuwe elemente val ná die sentinel en verleng nie hierdie rondte nie.

### In-vluggleuwe

`SlotState` is `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` en `OrphanNotif`.

`InFlightSlot` is vas op 64 grepe, met die status en weesmerker in dieselfde grepe gepak.

- `new`: skep 'n leë gleuf met die gespesifiseerde generasie.
- `arm`: die gleuf gaan van leeg na `Submitted` en teken die operasietipe en hulpmerker aan.
- `register_waker` / `complete` / `complete_notif`: registreer 'n wekker en pas die voltooiing toe; 'n twee-fase-operasie gaan eerste na `PendingNotif` en wek eers op wanneer die tweede fase voltooi.
- `take_result`: ná voltooiing, neem die resultaatkode en voltooiingsvlag.
- `abandon`: dra die lading oor wanneer die taak weggegooi word; ladings met 'n grootte van hoogstens 24 grepe en 'n belyning van hoogstens 8 grepe word inlyn gestoor, die res word in 'n boks geplaas en eers vernietig wanneer die voltooiing aankom; gee `true` terug om aan te dui die gleuf kan onmiddellik vrygestel word.
- `abandon_keep_ctx`: wanneer die kern nog die konteks-oorlaagstruktuur hou, verander slegs die status en skryf nie die lading nie.
- `reset_free`: maak die gleuf leeg en bevorder die generasie; wanneer die generasie uitgeput is, rapporteer dat dit nie hergebruik kan word nie.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: lees die status, merkers en generasie.
- `ctx_raw_ptr` / `raw_ctx_ptr`: kry die rou adres van die konteks; `gen_raw` / `is_free_raw` lees die generasie en leegtheidstatus sonder om 'n verwysing te vorm.

`SlotCtx` is 'n 32-grepe unie; verskuiwing 0 val saam met die gleufadres.

- `empty` / `is_inline`: skep 'n leë konteks en bepaal of die lading inlyn kan wees.
- `raw_ptr`: die rou 32-grepe-aansig wat aan die platform gegee word.
- `store_orphan` / `drop_orphan`: skryf die weeslading en installeer die destruktor, of stel dit op die eienaarkern vry.

`SlotKey` bestaan uit `idx` en `r#gen`; `encode` / `decode` skakel tussen 'n 64-bis woord en 'n sleutel om. `CompleteAction` is `None`, `Wake` en `ReleaseSlot`.

### Paginasiepaneel

`PagedSlab` bestuur 64 in-vluggleuwe met 4KB-bladsye; `SLOT_PER_PAGE` is die aantal gleuwe per bladsy; `Page` is die bladsy-uitlegtipe, met 'n kompileertyd-assertie van 4096 grepe en 4096-belyning.

- `new` / `with_min_keep_page`: skep die tabel en stel die minimum aantal bladsye wat behou moet word.
- `alloc` / `free`: ken 'n reeds gelaai gleuf toe en gee die sleutel terug, of stel dit per sleutel vry; gleuwe met uitgeputte generasies tree af en keer nie terug na die vry bietjiekaart nie.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: kry die rou wyser, gedeelde aansig of eksklusiewe aansig per sleutel; verouderde sleutels gee `None` terug.
- `reclaim_idle`: ontvang 'n monotoniese nanosekondelose horlosie, stel heeltemal leë bladsye vry volgens die EWMA-doel en gee die aantal bladsye terug.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: aantal aktiewe gleuwe, aktiewe bladsye, besette grepe en die beginpunt van die generasie vir nuwe bladsye.

### Gereedtabel

`ReadyTable` stoor beskrywerstatus in segmente van 64 gleuwe; `READY_PER_SEG` is die aantal gleuwe per segment.

- `new` / `with_min_keep_seg`: skep die tabel en stel die minimum aantal segmente wat behou moet word.
- `register` / `unregister`: registreer 'n beskrywer en gee `ReadyKey` terug, of deregistreer per sleutel en bevorder die generasie; die mees onlangs vrygestelde gleuf word eerste afgelewer, die res neem die laagste leë gleuf.
- `mark_ready`: voeg die gereedbis en die leesbare-grepe-hint saam, en gee die wekkers terug wat aan die lees- en skryfkant gewek is.
- `take_rd_hint` / `peek_rd_hint`: neem weg of lees die leesbare-grepe-hint; verouderde sleutels gee `None` terug.
- `poll_read` / `poll_write`: gee die gekaste masker terug as dit reeds gereed is, anders registreer die huidige wekker en gee `Pending` terug; verouderde sleutels gee `Ready(None)` terug.
- `clear_ready`: verwyder die gespesifiseerde gereedbis; wanneer die leesbare bis uitgevee word, word die grepe-hint terselfdertyd laat vaar.
- `reclaim_idle`: stel heeltemal leë segmente vry en gee die aantal segmente terug; segmente met afgetrede gleuwe word behou.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: rou wyser en aktiewe statistieke.

`ReadyMask` is 'n geslote 4-bis versameling (gestoor as `u8`), met `EMPTY`, `READ`, `WRITE`, `EOF` en `ERR` as vaste bisse; `from_raw` laat onbekende bisse val, en `raw`, `is_empty`, `has`, `has_any`, `union` en `without` bied bisbewerkings; verder word `BitOr`, `BitOrAssign` en `BitAnd` geïmplementeer.

`ReadyKey` bestaan uit `idx` en `r#gen`; `encode` / `decode` skakel tussen 'n 64-bis woord en 'n sleutel om. Die generasie is hoogstens `GEN_MAX` (2³¹ − 1); 'n gleuf wat die maksimum bereik het, tree af en word nie weer afgelewer nie. `ReadySlot` bied `new`, `r#gen`, `rd_hint` en `ready_mask`.
