# hio_slab

Haen sylfaen ogedr isel y rhedfa hio, sy'n darparu i gylch digwyddiadau un-griwys cadeni aros mewnosodol, slotiau ar y daith wedi'u rheoli drwy dudalennau, allweddol parod cyfrannol gan gaelb ymylon, a dabl slotiau dilysuswydd signalau.

Mae galwadau system gorffennol yn dal byffyrwyr a strwythurau platfform nes iddynt ddychwelyd, ond gall cwistiau gael eu canslo cyn hynny; rhaid i'r symudydd hefyd oleddio cefndraeithiau gorwedydd mewn trefn ffifo, ac adael digwyddiadau ymylon a adroddir unwaith yn unig gan y cwrn ar ochr y defnyddiwr. Mae'r strwythurau hyn i gyd yn perthyn i un griwys yn unig, heb eu rhannu ar draws ffrwd.

## Goleukiad Perfformiad

${ ./bench.md }

## Nodweddion craidd

- Cadwyn aros ymwthiol: mae `LinkNode` yn cymryd 16 beit, wedi'i leoli gan bwyntwyr blaen/diôl a rhagosodiad sefydlog; nid yw'r rhestr gysylltiedig yn dal elfennau, mae `DrainGuard` yn defnyddio sentinel i gyflawni gwagio FIFO sy'n ddiogel rhag ailymyrraeth, a gall galwadau yn ôl barhau i ymuno â'r ciw ar ôl y sentinel.
- Slot ar y gwaith: mae `InFlightSlot` yn union 64 beit, mae `SlotCtx` ar offset 0, a gall strwythur gorchudd platfform drosglwyddo cyfeiriad y slot yn uniongyrchol i'r cnewyllyn.
- Llwyth amddifad: wrth ganslo, mae llwythi nad yw eu maint dros 24 beit ac nad yw eu haliniad dros 8 beit yn cael eu storio'n fewnol, a'r gweddill yn cael eu bocsio; dim ond pan fydd y cwblhad yn cyrraedd y cânt eu rhyddhau, ac mae'r distrywiwr yn dal ar y craidd perchennog.
- Plât tudaIennog: 4KB pob tudalen, yn dal 64 slot; mae `hio_trait::BitDir` yn gwnwyno'r gair bitmap cyntaf, pob un yn defnyddio un alw `trailing_zeros` i ganfod tudalen wag a slot wag.
- Adfer addasol: mae `PagedSlab::reclaim_idle` yn defnyddio `hio_trait::EwmaWatermark` i amcangyfrif nifer y slotiau gweithredol, ac yn rhyddhau tudalennau â maskiau llawn yn unig.
- Atal ABA: wrth adfer tudalennau, mae'n cynyddu `gen_floor` yn ôl rheol amgylchio; mae tudalennau newydd yn dechrau o genedl newyddach, felly ni chyffwrdd gorffeniadau hwyr â slotiau ailddefnyddiedig.
- Dabl slotiau genedlaethol dwys: mae `GenSlab<T>` yn defnyddio `entry_li` i storio gwerthoedd yn ddwys, mae mynegion rhodd yn rhwydwaith cadwyn wedi'u trwythru trwy'r slotiau gwag eu hunain; prwyfyn `u64` yn cymryd dim ond 16 beit pob slot; datrys O(1) drwy allwedd. Mae `iter` / `iter_mut` yn deithio â allwedd; pan i'r genedl gyrraedd y to, mae'n amgylchio i 1, mae slotiau bob amser yn ailgyfraddadwy; mae `reset` / `drain` yn cadw genedl nesaf annibynol ar gyfer pob mynegyn, ac mae allweddol hynny'n null pan aildadeiladu.
- Dabl slotiau cyfrol: mae `Slab<T>` yn defnyddio mynegyn `u32` i gyfeirio, gwerthoedd wedi'u storio'n gyfrol, mynegion rhodd wedi'u trwythru trwy'r slotiau gwag eu hunain, mewnosod yn ailgyfraddio'r twll agosaf; llawesblygon heb genedl, wedi'u hanfon i berchnogwyr eiswr wedi'u gwarchod gan gyfrif cyfeirio, dim alloc yn y cyflwr sefydlog.
- Dabl crochod gwan: mae `WeakHookList<T>` yn uwchraddio crochod gwan i ffrwyd lwygyn cryf ailddefnyddiedig, dim alloc mewn cylchoedd sefydlog; mae `take_live` / `give_back` yn galluogi adolygiadau i weithredu allan o farniadau, ac mae `has_reclaim` yn galluogi cylch gwan i benderfynu a dal yn gorwedi.
- Gwyliwyr adfer byffyr: mae `RawGuard` a gwyliwyr teipiedig yn `hio_trait`, yn ailadeiladu tocio wrth ddadau neu ailgyfraddio esblyg; nid yw'r dabl slotiau ei hun yn dibynnu ar weithrediad gytganiad byffyr.
- Cefndraeth gwaith oedi: mae `DeferQueue<O, T>` yn defnyddio `RefCell` i gadw eitemau pendig ar y criwys hwn; os caiff llawesblygyn ei ddadau tra'r cylch wedi ei arnau, caiff y gwaith rhyddhau ei osod i'r cylch nesaf; mae goleddio'n cymryd y cefndraeth gyfan yn gyntaf, gall adolygiadau ail-chenfyd mewnosod.
- Allwedd parod: mae `ReadyKey` yn cywasgu mynegyn slot a genedl i mewn i un gair 64-bit; mae `encode` / `decode` yn y ABI cyfrannol ar gyfer `udata` epoll, `udata` kqueue ac allwedd orffen; mae `GEN_MAX` a `READY_PER_SEG` yn sefydlu uchafswm y genedl a nifer y slotiau fesyn segment.
- Dabl slotiau signal: mae `SignalTable` yn ailgyfraddio slotiau gydag `ReadyKey` 8 beit, yn cadw cyfrifau arm criwys fesyn math o signal, ac yn storio signalau pencau, gwallau a gorwedyddion; mae rhyddhau angen dim ond un chwiliad.
- Sylfaen borthol: yn cympylu â `#![no_std]` + `alloc`, heb gyflwyno'r un clo, atomig neu fath a rhannir rhwng griwys oherwydd `hio_trait`; dim ond Unix a Windows sy'n defnyddio alloc platfform a chyflwyniad cof rhyddel, mae targedau heb OS ynildio i'r alloc global.
- Dabl slotiau gwrthryol genedlaethol tudalennog: mae `PagedGenSlab<T>` yn storio unrhyw werth `T` gyda `[MaybeUninit<T>; 64]`, map bit llenwad 64-bit `occ` a map bit hierarchig `hole` (`BitDir`), yn osgoi cost gwahaniaethydd `Option<T>`; mae `reclaim_idle` yn rhannu marc lefel EWMA gyda `PagedSlab`, yn cadw tudalennau ar ôl llwyth gollyngiad yn hytrach na tocio'n ailadroddus ar unwaith.
- Cynllun ar adeg cyfieithu: mae maint beit ac aliniad y strwythurau allweddol yn cael eu gosod gan `assert_size!` ac `assert_align!`.

## Goleukiad Nodwedd

- `std` (ddiofyn): yn trosglwyddo `hio_trait/std` yn unig, nid yw ymddygiad adeiladu'r host yn newid.
- Wrth dal y nodweddion diofyn, mae'r crate yn cympylu â `#![no_std]` + `alloc`, gellir ei ailgyfraddio ar `target_os = "none"`; mae cyflwyniad cof rhyddel platfform yn ailgyfraddio i'r alloc global.

## Cynllun ffeiliau

- `src/lib.rs`: allforion modiwl; mae'r holl fathau cyhoeddus yn cael eu mewnforio o wraidd y crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` a `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64 beit, allwedd genhedlaeth a chyd-destun llwyth amddifad.
- `src/paged.rs`: tudalennau 4KB, bitmap dwy lefel ac adennill ar lefel tudalen.
- `src/paged_gen.rs`: dabl slotiau genedlaethol tudalennog `PagedGenSlab<T>` gyda `[MaybeUninit<T>; 64]` 64 slot a `SlabKey`.
- `src/gen_slab.rs`: dabl slotiau genedlaethol dwys `GenSlab<T>`.
- `src/slab.rs`: dabl slotiau cyfrol `Slab<T>` gyda chyfeirio mynegyn `u32`.
- `src/defer.rs`: dderfyniad o waith oedi `DeferQueue` a phenderfyniad perchnogaeth `DeferOwner` i'r craidd hwn.
- `src/weak_hook.rs`: rhestr gwylianhau gwan `WeakHookList` a throthwy fas arhogaeth `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` a `READY_PER_SEG`.
- `src/signal.rs`: rhestr sbot tanysgrifio signal `SignalTable` a chanlyniad ymholiad `SignalPoll`.
- `src/waker.rs`: ysglyfaethwr sbot unigol `WakerSlot`, gan ddefnyddio `Cell<Option<Waker>>` hollol ddiogel i ganiatáu i nodau aros ar y stac ddisodli a chael ysglyfaethwr yn ôl tu allan i benthyg.
- `src/weak_hook.rs`: cofrestr gwylianhau gwan `WeakHookList<T>`, sy'n cefnogi tynnu, gwagio a chadw adfer fas arhogaeth.
- `examples/slab_basic.rs`: demo cwbl weithredadwy.

## Defnydd a rhyngwyneb

```rust
//! Arddangos cydrannau sylfaenol `hio_slab`: cadwyn aros ymyrrydol a sbotiau ar y ffordd wedi'u tudalen.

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

/// Uchafswm anghenfilion mewn-linell pan fydd y llwyth yn fwy na 24 bait, ac yn `Rc` i'w gwneud yn `!Send`.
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

/// Ysglyfaethwr sy'n cynnwys nod cysylltiedig mewn-gollenedig ar ysgytwad sefydlog.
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

// DIOGELWCH: Mae `node` yn cadw'r ysgytwad bait hwn drwy gydol oes `Waiter`,
// ac mae pob ysglyfaethwr wedi'i gysylltu wedi'i roi mewn `Box` sefydlog, heb symud.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Cadwyn ymyrrydol: mae ysglyfaethwyr sefydlog yn ymuno o'r pen, ac mae gwarchodwyr yn gwasgaru yn dilyn trefn FFIO,
  // ac wrth ddadfeilio, tynnir y gwarchodwr o'r gadwyn.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // DIOGELWCH: Mae ysglyfaethwyr wedi'u pecynnu yn aros yn sefydlog drwy gydol y gwagio,
    // ac yn cael eu cysylltu â'r gadwyn hon unwaith yn unig.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // DIOGELWCH: Mae'r gwarchodwr yn aros yn sefydlog tra bo'r gwarchodwr yn bodoli, ac ar y dechrau nid yw wedi'i gysylltu,
  // ac wrth ddadfeilio'r gwarchodwr, nid yw'r gadwyn yn cael ei bentyrru.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // DIOGELWCH: Mae'r ysglyfaethwr a gafodd ei dynnu allan yn dal i gael ei ddal gan `waiter_li`, mae ei oes yn hirach na'r cylch,
    // ac yn ei gadw'n sefydlog.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Sbotiau ar y ffordd: mae sbotiau annibynnol yn arddangos `arm`; mae'r rhestr sbotiau tudalennu yn dosbarthu allweddion â diogelu cenedlaethau,
  // ac yn adfer tudalennau sydd yn gwbl wag.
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

  // Mae dyfodol a disgwyddwyd yn rhoi carg fwy na'r buffr mewnlin. Mae'r slot yn ei bocsio,
  // Dim ond pan fydd cwblhau craidd yn cyrraedd y caiff ei ryddhau.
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

Gweld arddangosiad llawn yn [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Rhyngwyneb

### Rhestr gysylltiedig ymwthiol

Mae `LinkTarget` yn nodi offset beit y `LinkNode` mewnosod, sef `NODE_OFFSET`; unwaith y bydd gwerth wedi'i gysylltu â'r rhestr, rhaid i'w gyfeiriad aros yn sefydlog, ac mae'r demo'n cyflawni hyn gyda `Box` ynghyd â phin.

Nid yw `IntrusiveList<T>` yn berchen ar elfennau; dim ond pwyntwyr y nodau y mae'n eu hailysgrifennu.

- `new` / `is_empty`: creu cadwyn wag a gwirio a yw'n wag.
- `push_back` / `push_front`: cysylltu yn y gynffon neu yn y pen; mae'r galwr yn sicrhau bod y targed yn sefydlog ac nad yw eisoes wedi'i gysylltu â rhestr arall.
- `peek_front`: Darllen targed pen y gadwyn heb ei datgysylltu.
- `pop_front` / `pop_back`: datgysylltu o'r rhestr a dychwelyd y targed.
- `remove`: datgysylltu targed penodedig mewn amser cyson; os nad yw yn y rhestr, dychwelir `false`.
- `detach_all`: cymryd y gadwyn gyfan mewn amser cyson, gan wagio'r gadwyn wreiddiol.

Mae `DrainGuard::new` yn crogi sentinel ar ddiwedd y gadwyn, ac mae `pop_next` yn dychwelyd yr elfennau o flaen y sentinel un ar ôl y llall; pan fydd y gwarchodwr yn cael ei ddistrywio, tynnir y sentinel. Yn ystod y gwagio, dim ond `push_back` neu `remove` a gaiff galwadau yn ôl eu defnyddio; bydd elfennau newydd yn disgyn ar ôl y sentinel ac ni fyddant yn ymestyn y rownd hon.

### Slotiau ar y gwaith

`SlotState` yw `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` ac `OrphanNotif`.

Mae `InFlightSlot` yn 64 beit sefydlog, gyda'r cyflwr a'r marc amddifad wedi'u gwasgu i'r un beit.

- `new`: creu slot gwag â chenhedlaeth benodedig.
- `arm`: mae'r slot yn symud o fod yn wag i `Submitted`, gan gofnodi math y gweithrediad a'r marc ategol.
- `register_waker` / `complete` / `complete_notif`: cofrestru deffrwr a chymhwyso'r cwblhad; mae gweithrediad dau gam yn mynd i `PendingNotif` yn gyntaf, ac yn deffro ar ôl i'r ail gam gwblhau.
- `take_result`: ar ôl cwblhau, tynnu'r cod canlyniad a'r marc cwblhau.
- `abandon`: Pan gaiff tasg ei disgwyddu, rhoir y carg; cargau o faint 24 byte neu lai a llinio 8 byte neu lai caiff eu cadw mewnlin, y gweddill yn cael eu bocsio, yn cael eu dinistrio dim ond pan fydd cwblhau yn cyrraedd. Dychwela `(rhyddhau ar unwaith, deffrydwr wedi parcio)`, a dychweliwyd y deffrydwr i'r galwgyrch i gael ei dinistrio y tu allan i'r borthwy.
- `abandon_keep_ctx`: Pan fo craidd yn dal i chadw strwythur gorchmwys cyd-destun, newid cyflwr yn unig, dim ysgrifennu carg; dychweln `(rhyddhau ar unwaith, deffrydwr wedi parcio)` hefyd.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: darllen cyflwr, marcwyr a'r genhedlaeth.
- `ctx_raw_ptr` / `raw_ctx_ptr`: Cael cyfeiriad craff y cyd-destun; `gen_raw` yn darllen cyfrif heb ffurfio cyfeirnod.

Mae `SlotCtx` yn undiad 32 byte, goryn 0 yn cyd-fynd â chyfeiriad y slot. Ysgrifennu carg, dinistrio a golwg gorchmwys platfform bob un yn cael eu gwneud o fewn `InFlightSlot`.

- `is_inline`: Penderfynu a all carg gael ei storio mewnlin.

Mae `SlotKey` yn cynnwys `idx` a `r#gen`; mae `encode` / `decode` yn trosi rhwng gair 64 did ac allwedd. `CompleteAction` yw `None`, `Wake` a `ReleaseSlot`.

### Bwrdd tudalennu

Mae `PagedSlab` yn rheoli 64 slot ar y gwaith mewn tudalennau 4KB; `SLOT_PER_PAGE` yw nifer y slotiau fesul tudalen; `Page` yw'r math cynllun tudalen, gyda honiad adeg cyfieithu ei fod yn 4096 beit ac wedi'i alinio i 4096.

- `new` / `with_min_keep_page`: creu tabl a gosod y nifer lleiaf o dudalennau i'w cadw.
- `alloc` / `free` / `free_take_waker`: Dosbarthu slot llwythol a dychwelyd allwedd, neu ryddhau yn ôl allwedd; mae llwybr canslo yn defnyddio `free_take_waker` i dymchwystro deffrydwr wedi parcio, dinistrio y tu allan i'r borthwy. Ar ôl rhyddhau, mae cyfrif yn amgylchynu ymlaen, ac mae safle slot bob amser yn dychwelyd i'r bitmap rhydd.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: cael pwyntydd crai, golwg a rennir neu olwg unigryw drwy allwedd; mae allweddau sydd wedi dod i ben yn dychwelyd `None`.
- `reclaim_idle`: derbyn cloc monotonaidd mewn nanosecennau, rhyddhau tudalennau cwbl wag yn ôl targed EWMA a dychwelyd nifer y tudalennau.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: Nifer slotau gweithredol, nifer tudalennau gweithredol a phwynt cychwyn cyfrif tudalen newydd.

### Tabl slot eitem cyfnodol tudalennu

Mae `PagedGenSlab<T>` yn defnyddio `[MaybeUninit<T>; 64]` gyda bitmap `occ`, gwarchodwr disgwrdd `Page::drop` a bitmap lefel `hole` (`BitDir`) i reoli unrhyw eitem `T`, ac yn rhyddhau tudalennau gwag yn awtomatig wrth adalu lefel tudalen.

- `new`: Creu tabl gwag.
- `insert` / `try_insert_with`: Dosbarthu slot a chreu allwedd diogelu cyfnod `SlabKey`; mae'r olaf yn cefnogi cysylltu adnodd allanol yn ôl allwedd rhagosodedig yn ystod adeiladu a phillgan llif sero ar fethiant.
- `remove` / `get` / `get_mut`: Gwirio cyfnod yn ôl allwedd yna tynnu neu borthwy gwerth; mae allwedd gyfnod hen yn dychwelyd `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: Rhyddhau tudalennau gwag sydd yn rhagor na'r angen llyfn yn ôl lefel dŵr EWMA, symud `gen_floor` yn ôl rheol amgylchynu i atal ABA; mae'r olaf hefyd yn hysbysu i'r galwgyrch am ddarnsail tudalen a ddychwelwyd.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: Taer gwerthoedd byw, gweithgareddu maint a nifer tudalennau gweddol.

### Tabl slot dwys genhedlaethol

Mae `GenSlab<T>` yn cadw gwerthoedd yn ddwys yn ôl darnsail, mae dangosddwyny rhydd yn cael eu cysylltu i'r slot gwag ei hun, ac mae chwilio yn gwneud un gwiriad uchafswm cyfrif a un gymhariaeth cyflwr yn unig.

- `new` / `with_gen` / `with_gen_max`: Creu tabl, gellir gosod terfyn isaf cyfnod neu uchafswm amgylchynu ar gyfer slot newydd; os nad yw'r terfyn isaf na'r uchafswm o fewn `1..=GEN_MAX`, neu os yw'r terfyn isaf yn uwch na'r uchafswm, bydd panic yn y pwynt galw, a bydd galw cyson yn gosi gwall amser cyfieithu.
- `insert` / `remove`: Mewnosod gwerth a dychwelyd allwedd, neu gymryd gwerth yn ôl allwedd; os nad yw cyfrif yr allwedd yn cyfateb, mae `remove` yn dychwelyd `None`.
- `get` / `get_mut` / `contains`: Datrys i werth byw yn ôl allwedd; mae allweddau rhagorol a darnsail tu hwnt i'r tabl bob un yn dychwelyd `None`.
- `iter` / `iter_mut`: Taer gwerthoedd byw gydag allwedd.
- `len` / `is_empty` / `slot_cnt`: Nifer gwerthoedd byw, profi gwasgedd a nifer slotau a ddosbarthwyd.
- `reset` / `drain`: Clirio a rhyddhau arae slot, yn recordio nes genhedigaeth annibynnol ar gyfer pob dangosddwyn (cau'n ôl dangosddwyn, penwedd heb ailadeiladu'n cael ei cadw nes i'r dangosddwyn hwnnw gael ei ailadeiladu); mae allweddau oedd yn ddilys cyn ailosod yn annilysu pan gaiff y dangosddwyn cyfatebol ei ailadeiladu am y tro cyntaf.

Ar ôl i gyfrif gyrraedd `GEN_MAX`, mae'n amgylchynu i 1, gall safle slot bob amser gael ei hailddefnyddio, ni chaiff ei lifo oherwydd gwaedu cyfnod.

### Tabl slot fflat

Mae `Slab<T>` yn cadw gwerthoedd yn ddwys yn ôl darnsail `u32`, mae dangosddwyny rhydd yn cael eu cysylltu i'r slot gwag ei hun; nid yw llawlen yn cario cyfrif, mae cyfrif cyfeirnod perchennog ei hun yn sicrhau defnydd diogel ail ddefnydd.

- `new`: Creu tabl gwag.
- `insert` / `remove`: Cysylltu gwerth a dychwelyd darnsail, neu gymryd gwerth yn ôl; mae darnsail annilys yn dychwelyd `None`.
- `get` / `get_mut`: Datrys i werth byw yn ôl darnsail.
- `clear`: Rhyddhau pob gwerth a dychwelyd slot i'r tabl rhydd.
- `len` / `is_empty` / `slot_cnt`: Nifer gwerthoedd byw, profi gwasgedd a nifer slotau a ddosbarthwyd.

### Ciw gwaith wedi'i ohirio

Mae `DeferOwner` yn penderfynu perchennog eitem ciw: mae `Weak<T>` yn annilysu ar ôl i gyfrif cryf ddod yn nwyll, mae `Rc<T>` yn byth byw, mae `()` yn golygu nad yw perchenneig yn cael eu gwahaniaethu; mae `is_alive` / `same_owner` ar gyfer torri a gwadaru.

Mae `DeferQueue<O, T>` yn cadw `(perchennog, eitem)`, yn defnyddio `Cell<bool>` i drychweddu statws di-wag, dim borthwy ciw wrth brofi gwasgedd.

- `new`: Creu ciw gwag heb ddefnyddio stôr.
- `push`: Ychwanegu eitem ar gyfer perchennog penodol.
- `is_empty` / `len`: A yw'r ciw yn wag a nifer eitemau gweledol.
- `retain_other`: Gadael eitemau perchennog penodol, cadw eitemau cylchoedd eraill ar yr hwl un, ar gyfer pan gaiff cylch ei gau.
- `drain_with`: Tynnu'r ciw yn gyfan, gweithredu cyfwynhad eitem wrth eitem ar gyfer perchenneig byw; gellir `push` eto o fewn y cyfwynhad, eitemau newydd ar gyfer y cylch nesaf.
- `take_all`: Cymryd pob eitem (gan gynnwys rhai a ddiffoddwyd perchenneig).

### Tabl croc gwan

Mae `WeakHookList<T: ?Sized>` yn cofrestru croc gyda `Weak`, yn cefnogi `Weak<dyn Trait>`, nid yw'n ystyngod perchenneig; mae bwffr llawlen cryf yn cael ei hailddefnyddio trwy gylchoedd, dim ond pan fo'r rhestr yn wag ac mae cynhwysedd yn mynd heiban `IDLE_CAP` (8) y mae'n cael ei ryddhau.

- `new`: Creu tabl gwag heb ddefnyddio stôr.
- `register` / `register_rc`: Cofrestru o `Weak<T>` neu `&Rc<T>` yn unigol.
- `is_empty` / `len`: Nifer cofrestru, gan gynnwys eitemau annilys.
- `take_live` / `give_back`: codi hwc byw i bffwr droseddol, a dychwelyd ar ddiwedd y bori; gall y galw yn ôl ail-basio'r cylch yn ddiogel rhwng y ddau gam hyn.
- `drain_with`: gwblhau codi, gweithredu a dychwelyd yn fewnol; nid yw ail-basio yn cael ei chaniatáu yn ystod y galw yn ôl.
- `has_reclaim` (anghofir `T: ReclaimHook`): a oes unrhyw hwc byw sydd dal yn dal memor sydd ar gael i'w adglawni, gan ganiatáu i'r gylch wag benderfynu a pharhau â chynllunio adglawni.
- `has_idle_capacity` / `reclaim_idle`: adrodd a rhyddhau bffyrth ychwanegol yn ôl `IDLE_CAP`; derbyn `has_idle_capacity_with` a `reclaim_idle_with` tymheru arbenigol.
- `clear`: gollwng pob hwc a bffwr.

### Allweddau Parod

Mae `ReadyKey` yn cael ei gymhwyso o `idx` a `r#gen`; mae `encode` / `decode` yn troi rhwng gair 64-bit a allwedd, ac mae'n ABI a rannir gan `udata` epoll, `udata` kqueue, a allweddau cwblhau.

- `new`: pacytho sbot a gen.
- `encode` / `decode`: troi rhwng `u64` a allwedd, gen wedi'i osod yn y 32 bit uwch.
- `GEN_MAX`: terfyn gen (2³¹ − 1); ar gyrraedd, amgylchynu i 1 i barhau â gwasanaethu, nid yw sbota wedi'u ymddeol.
- `READY_PER_SEG`: 64 sbot parod fesul segment, ar gyfer y cefnffwrdd wrth i chi ychwanegu arae sbota.

Mae `SignalTable` yn cadw sbota tanysgrifiad signal; mae `open` / `release` / `poll_next` / `clear_waker` yn defnyddio `ReadyKey` 8 bwt yn unedig; mae `release` yn gwblhau gwirio a rhyddhau mewn chwili unigol, mae `poll_next` yn gyntaf cyrraedd signalau cysylltedig, yna gwallau, yna cofrestri gwyfferydd a dychwelyd `Pending`.

## Manylebau Archwilio Perfformiad

${ ./bench/detail.md }
