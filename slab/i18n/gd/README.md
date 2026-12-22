# hio_slab

Tha hio na bhunait ìosal-chuimhne aig àm ruith, a' toirt seachad slabhraidh feitheamh ionnsaigheach do lùb thachartais aon-chroise, slocan anns a' bheul air an riaghladh le duilleach, iuchraichean deiseil air an roinn aig cùl na h-oir, agus clàr-sloc fo-sgrìobhaidh comharr.

Tha gairmichean siostaim crìochnachaidh a' cumail a' bhuafair agus structaran platfòim gu ruige a' tilleadh, ach faodaidh tasg a bhith air a chur às ro sin; feumaidh an t-sgèilear fànaichean drèanadh ann an òrdugh FIFO agus tachartasan oir aig a bheil am muinear a' deasbad aon uair air an cumail air taobh neach-cleachdaidh. Tha na structaran sin uile a' buntainn ri aon chuar a-mhàin, chan eil iad air an roinn eadar snàithean.

## Dheuchainn Coileanaidh

${ ./bench.md }

## Feartan cridhe

- Slabhraidh feitheachd ionnsrachaidh: bheir `LinkNode` 16 bhiotag, stèidhichte le comharran roimh is às dèidh is sgaoileadh stèillte; chan eil an t-slabhraidh a' cumail eileaman, bidh `DrainGuard` a' cleachdadh sentary airson drèanadh FIFU sàbhailte gu ath-ruaidh, agus faodaidh gluais air ais ceangal a dhèanamh às dèidh na sentary.
- Sleatan air a' bhealach: bidh `InFlightSlot` dìreach 64 bhiotag, tha `SlotCtx` aig sgaoileadh 0, agus faodaidh structar cuairt fo-suidheachaidh seachdainn seòladh an sleit gu dìreach don chiùl.
- Cèile naibeachd: nuair a thathar a' cur às, chumaidh iad cèilean nach eil nas motha na 24 bhiotag is co-thaobhadh nach eil nas motha na 8 bhiotag ann an dòigh inntinn, agus bogsaich iad a' chèile eile; thèid an dà chuid a sgaoileadh nuair a ruigeas an crìochnachadh a-mhàin, agus tha an sgrios a' fuireach air crith uallaich.
- Clàr-sgaoilidh: 4KB gach duilleag, a' cumail 64 sloc; tha `hio_trait::BitDir` a' cur a' chiad fhacal bitmap gu h-inntim, a' cleachdadh aon `trailing_zeros` gus duilleagan falamh agus slocan falamh a lorg.
- Slànachadh feumail: tha `PagedSlab::reclaim_idle` a' cleachdadh `hio_trait::EwmaWatermark` gus àireamh nan slocan beò a mheas, chan eil ach duilleagan le màsc làn air an leigeachadh ma thaghaidh.
- Dìon bho ABA: nuair a tha duilleagan air an slànachadh, thig `gen_floor` air adhart a-rèir riaghailt cùlaidh; bidh duilleagan ùra a' tòiseachadh bho ghlionnas nas ùire, agus chan buail crìochnaidhean ùine slocan air an ath-chorrach.
- Clàr-sloc làmhach glionnach: tha `GenSlab<T>` a' cleachdadh `entry_li` gus luachan a stòradh gu làmhach, tha comharran-falamh air an ceangal ann an slocan falamh fhèin, chan eil ach 16 byte gach sloc le luchd `u64`; seachd O(1) le euslaint. Tha `iter` / `iter_mut` a' siubhal le euslaint; nuair a tha an glionnas a' ruighinn a' mhuir, tha e a' cùlaidh gu 1, tha slocan an-còrd a' gabhail a chleachd, tha `reset` / `drain` a' cumail an ath ghlionnas dhòigh eile gach comharr, agus tha euslaintichean seann falamh aig am ùine ùra.
- Clàr-sloc rèidh: tha `Slab<T>` a' cleachdadh comharr `u32` airson seòladh, tha luachan air an stòradh gu leantainneach, tha comharran-falamh air an ceangal ann an slocan falamh fhèin, tha cur a-steach a' gabhail an toll as aiceim a-rithist; chan eil euslaint aig dealanachan, air an cur ri ùghdar air a dhìon le cunnt-làimh a tha ann mu thràth, chan eil cur an sàs anns an t-saoghail.
- Clàr-càg lag: tha `WeakHookList<T>` a' togail càg lag gu buafair dhealanach làidir air an ath-chorrach, chan eil cur an sàs anns an raon seasmhach; bidh `take_live` / `give_back` a' cur crìoch-labhairt air adhart a-mach à ùmhlachd, bidh `has_reclaim` a' leigeil leis an t-siubhal falamh a dhearbhadh an eile fànaiche a dhèanamh fhathast.
- Dìon ath-thòiseachaidh buafair: tha `RawGuard` agus gach dìon seòrsach aig `hio_trait`, a' togail a-rithist an comharr nuair a thèid sgrios no atharrachadh soilleir; chan eil clàr-sloc fhèin an urra ri cur an sàs conaltradh buafair.
- Sreath obair a-mach: tha `DeferQueue<O, T>` a' cumail sgrìobhaidhean a' feuchainn a ruith aig a' chuair sa `RefCell`, ma thèid dealanach a sgrios nuair a tha an siubhal air a bhuain, thèid obair sgaoilidh a chur a-steach don ath raon; bidh drèanadh a' toirt sreath gu lèir a-mach an toiseach, faodaidh crìoch-labhairt a-steach a-rithist.
- Euslaint deiseil: tha `ReadyKey` a' bruthadh comharr sloc agus glionnas a-steach do fhacal 64-bit, tha `encode` / `decode` na ABI air an roinn eadar epoll `udata`, kqueue `udata` agus euslaint crìochnachaidh; tha `GEN_MAX` agus `READY_PER_SEG` a' seachnadh ìre as àirde glionnas agus àireamh slocan gach earrann.
- Clàr-sloc comharr: tha `SignalTable` a' cleachdadh `ReadyKey` 8-byte gus slocan ath-chorrach, a' cumail cunnt arm aig a' chuair le seòrsa comharr, agus a' cumail comharran ann an cùl-tomhas, mearachdan agus fànaichean; chan eil ach aon lorg a dhìle air sgaoileadh.
- Bonaid feumail: air a chompàileachadh le `#![no_std]` + `alloc`, chan eil dad sam bho dhòrn, atom no seòrsa air a roinn eadar cuaran anns an `hio_trait`; chan eil ach Unix agus Windows a' cleachdadh àbhar-dàilidh platfòim agus seachd muimhneachd bhearna, agus nuair nach eil siostam-obrachaidh ann, thèid a lorg gu àbhar-dàilidh iomlan.
- Clàr-sloc sgaoilteach glionnach airson oibject: tha `PagedGenSlab<T>` a' stòradh luach sam bith `T` le `[MaybeUninit<T>; 64]`, bitmap gabhail 64-bit `occ` agus bitmap ìre `hole` (`BitDir`), a' sàbhaladh chosgais dearbhach `Option<T>`; tha `reclaim_idle` a' roinn uachdar-uisge EWMA le `PagedSlab`, a' cumail duilleagan às deidh luchd sgap seach a' fosgladh agus a' dùnadh a-rithist sa bhad.
- Cruith aig ùine còdair: bheir `assert_size!` is `assert_align!` mheud-bhiotag is co-thaobhadh stèillte do structaran chudromach.

## Geata-cuspair

- `std` (as ùidh): chan eil ach a' seachd `hio_trait/std`, tha giùlan togail an t-òstair a' seasmhach.
- An dèidh cuspair as ùidh a dhùnadh, tha an crate air a chompàileachadh le `#![no_std]` + `alloc`, agus faodar a ath-chorrachadh air `target_os = "none"`; bidh seachd muimhneachd bhearna platfòim a' dol air ais gu àbhar-dàilidh iomlan.

## Cruth faidhlichean

- `src/lib.rs`: sgaoileadh modalan, thèid a h-uile seòrsach fosgailte a thogail bho fhreumh a' chrate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` is `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64 bhiotag, luchan-ginealaich is cunntas cèile-naibeachd.
- `src/paged.rs`: dhuilleagan 4KB, bitmaps dà-ùrlair is glacadh aig ìre dhuilleag.
- `src/paged_gen.rs`: clàr-sloc sgaoilteach glionnach `[MaybeUninit<T>; 64]` le 64 sloc, `PagedGenSlab<T>` agus `SlabKey`.
- `src/gen_slab.rs`: clàr-sloc glionnach làmhach `GenSlab<T>`.
- `src/slab.rs`: clàr-sloc rèidh `Slab<T>` le seòladh comharr `u32`.
- `src/defer.rs`: sreath obair a-mach aig a' chuair `DeferQueue` agus dearbhadh ùghdarr `DeferOwner`.
- `src/weak_hook.rs`: clàr-càg lag `WeakHookList` agus ìre chomas falamh `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` agus `READY_PER_SEG`.
- `src/signal.rs`: clàr-sloc fo-sgrìobhaidh comharr `SignalTable` agus toradh poill `SignalPoll`.
- `src/waker.rs`: fànaiche aon-shloc `WakerSlot`, le `Cell<Option<Waker>>` tèaraint gu h-iomlan airson nod-rabhadh air a' phìos dealanach a chur an àite agus a thogail a-mach à ùmhlachd.
- `src/weak_hook.rs`: clàra-càg lag `WeakHookList<T>`, a' cur taic ri gearradh, drèanadh agus slànachadh comas falamh.
- `examples/slab_basic.rs`: sealladh slàn a dh'fhaodas a rith.

## Cleachdadh is eadar-aghaidh

```rust
//! Deuchainn aonadan bunasach `hio_slab`: ceangal-rabhadh ionnsaigheach agus slocan sgaoilteach anns a' bheul.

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

/// Talla inntim airson luchd os cionn 24 byte, agus ga dhèanamh `!Send` le `Rc`.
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

/// Neach-rabhadh le nod-cheangail air a shuidheachadh aig eadar-dhèalach seasmhach.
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

// TÈARAINTEACHD: Tha `node` a' cumail an eadar-dhèalach byte sin fad a' bheatha `Waiter`,
// agus tha gach neach-rabhadh ceangailte ann an `Box` seasmhach, chan eil e a' gluasad.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Ceangal ionnsaigheach: tha neach-rabhadh seasmhach a' tighinn a-steach air a' mhullach, bidh dìon a' drèanadh ann an òrdugh FIFO,
  // agus a' toirt a seòrsa dheth a' cheangail nuair a thèid sgrios.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // TÈARAINTEACHD: Tha na nithean-rabhadh bogha a' seasmhach fad a' drèanaidh gu lèir,
    // agus chan eil iad air an ceangal anns a' cheangal seo ach aon uair.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // TÈARAINTEACHD: Tha an seòrsa a' seasmhach rè bheatha an dhìoin, gun cheangal aig an toiseach,
  // agus chan eil an t-slat-lìn air a bhuain nuair a thèid an dìon a sgrios.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // TÈARAINTEACHD: Tha an neach-rabhadh air a phlùcadh a' faighinn coinneachaidh le `waiter_li`, tha a bheatha nas fhaide na an t-siubhal,
    // agus a' cumail a seasmhachd.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Slocan anns a' bheul: tha sloc neo-eisimeach a' sealltainn `arm`; tha clàr-sloc sgaoilteach a' cur a-mach euslaint le dìon glionnach,
  // agus a' slànachadh duilleagan gu tur falamh.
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

  // Bidh amadan air a chur air falbh a' toirt seachad cuàrd nas motha na am bufair a-staigh. Bogsaich an t-sloc e,
  // cha chur e a-mach ach nuair a ruigeas crìochnachadh an chrèid.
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

Faic demo slàn aig [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Eadar-aghaidh

### Slabhraidh ceangail ionnsrachaidh

Bheir `LinkTarget` a shgaoileadh-bhiotag `NODE_OFFSET` air `LinkNode` a tha taobh a-staigh; aon uair 's gu bheil luach air a cheangal, feumaidh e an seòladh stèillte a chumail – bidh an t-sealladh a' cleachdadh `Box` is pin gus a choileadhs.

Chan eil `IntrusiveList<T>` a' cumail eileaman, ach a' sgrìobhadh comharran-nod a-mhàin.

- `new` / `is_empty`: cruthachadh slabhraidh fhalamh is dearbhadh fhalamh.
- `push_back` / `push_front`: ceangal aig an deireadh no aig an toiseach, bidh an gairmiche a' dèanamh cinnteach gu bheil am targaid stèillte is nach eil e ceangailte ri slabhraidh eile.
- `peek_front`: leugh an t-amas aig ceann na sèine gun a bhriseadh an ceangal aige.
- `pop_front` / `pop_back`: toirt a-mach às an t-slabhraidh is a tilleadh an targaid.
- `remove`: toirt air falbh an targaid shònraichte san àm stèillte, a' tilleadh `false` ma chaill e ceangal.
- `detach_all`: toirt air falbh an t-slabhraidh slàn san àm stèillte, bidh an t-slabhraidh thùail fhalamh.

Bidh `DrainGuard::new` a' ceangal sentinel aig deireadh na slabhraidh, bidh `pop_next` a' tilleadh eileamanan ro an sentinel ann an òrdugh; nuair a bhios an dìon air a sgrios, thèid an sentinel a thoirt air falbh. Feadhainn na drèanaidh, chan urrainn do ghluidsh air ais ach `push_back` no `remove` a dhèanamh, bidh eileamanan ùra a' fàgail às dèidh na sentinel, cha n-èiridh iad an turas seo a mhòdachadh.

### Sleatan air a' bhealach

Tha `SlotState` aig `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` is `OrphanNotif`.

Tha `InFlightSlot` stèillte aig 64 bhiotag, staid is comharra-naibeachd air an cuasach anns a' bhiotag aon.

- `new`: cruthachadh sleit shaor le ginealach shònraichte.
- `arm`: bho sheit shaor gu `Submitted`, a' toirt a-steach seòrsa gnìomha is comharra-còmhla.
- `register_waker` / `complete` / `complete_notif`: a' clàradh smachadair-deigh, a' cur crìochnachadh an sàs; bidh gnìomhan dà-ùrlair a' dol a-steach do `PendingNotif` an toiseach, an dèidh sin bidh an dàrna ùrlar a' cur às.
- `take_result`: às dèidh crìochnachaidh, a' togail cod-toraidh is comharra-crìochnachaidh.
- `abandon`: cuir an cuàrd seachad nuair a chuirtear an teacsa air falbh; cum cuàrd nach eil nas motha na 24 bhait sa mheud agus nach eil nas motha na 8 bhit ann an cothromachadh a-staigh, bogsaich an còrr, gun a bhith air a shgaoileadh ach nuair a ruigeas crìochnachadh. Tuna `(faicsinneach gu saorachadh sa bhad, airiseach air a phàrcadh)`; cuir an airiseach air ais don neach-gairm airson a shgaoileadh a-muigh an emairt.
- `abandon_keep_ctx`: nuair a tha an cridhe fhathast a' cumail structar còmhdhail a' chòmhrag, atharraich staid a-mhàin, gun sgrìobhadh cuàird; tuna `(faicsinneach gu saorachadh sa bhad, airiseach air a phàrcadh)` cuideachd.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: leughadh staid, comharran is ginealach.
- `ctx_raw_ptr` / `raw_ctx_ptr`: faigh seòl am a' chòmhrag; leugh gin am le `gen_raw` gun a bhith a' cruthachadh iomradh.

Tha `SlotCtx` na aonadh 32 bhait, le easbh 0 co-thaobh ri seòl an t-sloc. Tha sgrìobhadh cuàird, sgaoileadh agus sealladh còmhdhail an platfair uile air an cur gu buil taobh a-staigh `InFlightSlot`.

- `is_inline`: mìnich an urrainn dhan chuart a bhith air a chumail a-staigh.

Tha `SlotKey` air a dhèanamh de `idx` is `r#gen`, bidh `encode` / `decode` a' tionndadh eadar facal 64-bith is luch. Tha `CompleteAction` aig `None`, `Wake` is `ReleaseSlot`.

### Bann dhuilleagan

Bidh `PagedSlab` a' riaghladh 64 sleit air a' bhealach ann an dhuilleagan 4KB, `SLOT_PER_PAGE` àireamh sleitan gach duilleag, `Page` seòrsa-cruith dhuilleag, dearbhte aig ùine còdair mar 4096 bhiotag le co-thaobhadh 4096.

- `new` / `with_min_keep_page`: cruthachadh an taib, is stèidheachadh an àireamh as ìsle de dh'ùghdarrasan ri chumail.
- `alloc` / `free` / `free_take_waker`: rionnadh sloc air a luchdachadh agus tuna iuchrach, no saoraich le iuchrach; air slighe cur-às cleachd `free_take_waker` airson an airisiche air a phàrcadh a tharraing air ais, agus a shgaoileadh a-muigh an emairt. An dèidh saorachaidh, lùghdaich gin a dhul thairis, agus bidh suidheachaidhean an-còmhnaidh a' tilleadh don bhith-mhapa saor.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: aig luch faigh seòladh-amh, sealladh co-roinn no sealladh dreacha; bidh luch seann a' tilleadh `None`.
- `reclaim_idle`: a' gabhail a' chloc nanos monotoneach, a' sgaoileadh dhuilleagan làn-shaor a rèir targaid EWMA is a' tilleadh àireamh dhuilleagan.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: àireamh slocaichean beò, àireamh duilleagan bheò, agus bonn gin duilleag-ùr.

### Deatach sloc le duilleagan is gin

Bidh `PagedGenSlab<T>` a' stiùir gin sam bith `T` le `[MaybeUninit<T>; 64]` aig a' chòrd ri bhith-mhapa `occ`, dìon sgaoil `Page::drop`, agus bhith-mhapa ìre `hole` (`BitDir`), agus a' saoradh duilleagan falamh gu fèin-ghluais nuair a nì thu ath-tharraing aig ìre duilleag.

- `new`: cruthaich deatach falamh.
- `insert` / `try_insert_with`: rionnadh sloc agus gine iuchrach dìon gin `SlabKey`; gabhaidh an dara fear le ceangal stòr seachra le iuchrach ro-shuidhichte rè cruthachadh, le tilleadh gun fhiachan air teip.
- `remove` / `get` / `get_mut`: mìnich gin le iuchrach an uair sin toir a-mach no emairt luach; tuna `None` airson iuchraich ginealachd a-staigh.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: saoraich duilleagan falamh os cionn feum rèidh le uachd-uisge EWMA, lùghdaich `gen_floor` a rè riaghailt lùghaidh gus ABA a sheachnadh, agus an dara fear a' cur fios chun neach-gairm air fo-shreath nan duilleagan air an cur air ais.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: cuairt luachan beò, faighnich meud agus àireamh duilleagan fo-stuth.

### Deatach sloc dùmhach le gin

Bidh `GenSlab<T>` a' cumail luachan gu dùmhach a rè fo-shreath, a' ceangal fo-shreathan saor a-steach do sloc falamh fhèin; chan eil lorg ach sgrùdadh uachdar gin aon uair agus coimeas staid aon uair.

- `new` / `with_gen` / `with_gen_max`: cruthaich an deatach, faodaidh tu bonn gin no uachdar lùghaidh a shuidheachadh airson slocan ùra; ma tha bonn no uachdar taobh a-muigh `1..=GEN_MAX`, no ma tha am bonn os cionn an uchdair, panig aig puing gairm; bidh gairm chun an t-seòrsa a' cur eòir aig àm-tomhas.
- `insert` / `remove`: cuir a-steach agus tuna luach is iuchrach, no tharraing luach le iuchrach; tuna `None` le `remove` ma chan eil gin an iuchraich a' freagairt.
- `get` / `get_mut` / `contains`: lorg luach beò le iuchrach; tuna `None` airson iuchraich seachad amannach agus fo-shreathan taobh a-muigh an deataich.
- `iter` / `iter_mut`: cuairt luachan beò le iuchraich.
- `len` / `is_empty` / `slot_cnt`: àireamh luachan beò, dearbhadh falamh, agus àireamh slocaichean air an rionnadh.
- `reset` / `drain`: falamhaich agus saoraich array slocaichean, aig an aon àm a' clàradh gin atharraichte onarach airson gach fo-shreath (air a ghabhail a rè fo-shreath, cùm an càrn nach deach ath-thogail gus an tè fo-shreath a thogail air ais), agus bidh iuchraich fhathast beò mus deach ath-shuidheachadh air an cur à bhaile aig toiseach ath-thogail an fo-shreath aca.

Nuair a thig gin gu `GEN_MAX`, lùghdaich gu 1; faodar suidheachaidhean an-còmhnaidh ath-ghhlanadh, chan eil sgapadh air sgàth ginealachd a bhith air a chuir às.

### Deatach sloc rèidh

Bidh `Slab<T>` a' cumail luachan gu dùmhach a rè fo-shreath `u32`, a' ceangal fo-shreathan saor a-steach do sloc falamh fhèin; chan eil gin aig làmh-a, tha àireamhachd iomraidh an t-seilbhiche fhèin a' dèanamh ath-ghhlanadh sàbhailte.

- `new`: cruthaich deatach falamh.
- `insert` / `remove`: ceangal luach agus tuna fo-shreath, no tharraing luach le fo-shreath; tuna `None` airson fo-shreath air a cur à bhaile.
- `get` / `get_mut`: lorg luach beò le fo-shreath.
- `clear`: saoraich a h-uile luach agus cuir slocan air ais don deatach saor.
- `len` / `is_empty` / `slot_cnt`: àireamh luachan beò, dearbhadh falamh, agus àireamh slocaichean air an rionnadh.

### Cuairt-obrachaidh an-dèidh

Bidh `DeferOwner` a' mìnich seilbhiche dachaigh an earrainn chuairte: tha `Weak<T>` air a chur à bhaile às dèidh dhan àireamhachd làidir dol gu neoni, tha `Rc<T>` an-còmhnaidh beò, agus tha `()` a' ciallachadh gun earrann seilbhiche; tha `is_alive` / `same_owner` airson gortachadh agus fualad.

Tha `DeferQueue<O, T>` a' cumail `(seilbhiche, earrainn)`, a' cleachdadh `Cell<bool>` gus staid neo-fhallainn a dhèanamh fosgailte, gun iomradh a ghabhail air an chuairt nuair a chearbhannar an fhoirfhinn.

- `new`: cruthaich cuairt fhalamh gun a bhith a' rionnadh cuimhne.
- `push`: cuir earrainn ris airson seilbhiche sònraichte.
- `is_empty` / `len`: an eil an chuairt falamh no nach e, agus an àireamh earrainnean deathamach.
- `retain_other`: cuir air falbh earrainnean an seilbhiche sònraichte, cum earrainnean cuairtean eile air an an-litir aig an àm, airson a chleachdadh nuair a dhùneas cuairt.
- `drain_with`: tharraing a-mach an chuairt gu lèir, cuir a-mach gairm air ais airson gach earrainn aig seilbhichean beò; faodar `push` a-rithist taobh a-staigh a' ghairm air ais, bidh earrainnean ùra air an cumail airson an ath chuairt.
- `take_all`: tharraing a h-uile earrainn (agus earrainnean far an do chur an seilbhiche à bhaile).

### Deatach huc lag

Bidh `WeakHookList<T: ?Sized>` a' clàradh huc le `Weak`, gan cur an aghaidh `Weak<dyn Trait>`, gun fhaidheachadh beatha an t-seilbhiche; bidh bufair làmh-a làidir air a cleachdadh tro chuairtean, ach gun a bhith air a shgaoileadh ach nuair a tha an liosta falamh is an comas os cionn `IDLE_CAP` (8).

- `new`: cruthaich deatach falamh gun a bhith a' rionnadh cuimhne.
- `register` / `register_rc`: clàraich bho `Weak<T>` no `&Rc<T>` fa leth.
- `is_empty` / `len`: àireamh air a clàradh, a' gabhail a-steach earrainnean air an cur à bhaile.
- `take_live` / `give_back`: àrdaich crochadair bheò a-steach don bhufair shealach, is till iad nuair a bhios am faasg air deiseil; faodaidh an call-a-steach tilleadh gu sàbhailte dhan chuairt eadar an dà cheum seo.
- `drain_with`: cuir an àrdachadh, an giùlan is an tilleadh don dheireadh a-staigh; chan fhaodar tilleadh dhan chuairt rè an call-a-steach.
- `has_reclaim` (feumar `T: ReclaimHook`): ma tha crochadair beò sam bith fhathast a' cumail cuimhne a ghabhas ath-ghlacadh, gus an urrainn don chuairt fhalamh co-dhùnadh an lean e a' cur air dòigh ath-ghlacadh.
- `has_idle_capacity` / `reclaim_idle`: a rèir `IDLE_CAP`, innis is saor am bufair a bharrachd; gabhaidh `has_idle_capacity_with` is `reclaim_idle_with` ri crìoch a ghnàthachadh.
- `clear`: tilg air falbh a h-uile crochadair is bufair.

### iuchraichean deiseil

`ReadyKey` air a dhèanamh suas de `idx` is `r#gen`; nì `encode` / `decode` tionndadh eadar facal 64-bit is an iuchair; 's e seo an ABI a thathar a' roinn eadar `udata` epoll, `udata` kqueue is iuchair an crìochnachaidh.

- `new`: pacaidh clàr-innse na slota is an dearbh-aithne.
- `encode` / `decode`: tionndaidh eadar `u64` is an iuchair; cuir an dearbh-aithne anns na 32-bit àrda.
- `GEN_MAX`: crìoch an dearbh-aithne (2³¹ − 1); nuair a ruigear e, tionndaidh air ais gu 1 is lean air a lìbhrigeadh, gun na slotaichean a chur à seirbheis.
- `READY_PER_SEG`: 64 slota deiseil gach earrann, airson an t-eadar-aghaidh cùil a' cur air dòigh array de shlotan fhèin.

`SignalTable` a' cumail slotaichean fo-sgrìobhaidh comharran; cleachdaidh `open` / `release` / `poll_next` / `clear_waker` uile `ReadyKey` 8-byte; nì `release` sgrùdadh is saoradh ann an aon lorg; nì `poll_next` an toiseach an comharra stòraichte a lìbhrigeadh, an uair sin an mearachd, is mu dheireadh clàraich an neach-èiginn is till `Pending`.

## mion-fhiosrachadh measaidh coileanaidh

${ ./bench/detail.md }
