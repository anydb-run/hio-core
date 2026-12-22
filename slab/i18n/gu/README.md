# hio_slab

hio રનટાઈમનો લો-મેમરી ફાઉન્ડેશન લેયર, જે સિંગલ-કોર ઈવેન્ટ લૂપ માટે intrusiv વૈટર ચેઇન, પેજ-મેનેજ્ડ ઇન-ફ્લાઇટ સ્લોટ, ઈજ-બેકએન્ડ-શેઅર્ડ રેડી કી, અને સિગ્નલ સબ્સ્ક્રિપ્શન સ્લોટ ટેબલ પૂરો પાડે છે.

કંપ્લેશન-પ્રકારના સિસ્ટમ કોલ રિટર્ન પહેલાં જ બફર અને પ્લેટફોર્મ સ્ટ્રક્ચર રાખતા રહે છે, છતાં ટાસ્ક પહેલાં કેન્સલ થઈ શકે છે; સ્કેડ્યુલરે FIFO ક્રમમાં વેકર ડ્રેઇન કરવાનાં છે અને કણ્ઝરની એકવાર જ રિપોર્ટ કરતી ઈજ ઈવેન્ટ યૂઝર-સાઇડે રાખવી પડે છે. આ બધા સ્ટ્રક્ચર ફક્ત એક કોરનાં છે, ક્રોસ-થ્રેડ શેર થતા નથી.

## પરફોર્મન્સ મૂલ્યાંકન

${ ./bench.md }

## મુખ્ય લાક્ષણિકતાઓ

- Intrusive wait chain: `LinkNode` 16 bytes, front/back pointer અને fixed offset વડે; chain elements ને own કરતું નથી, `DrainGuard` sentinel દ્વારા reentrant-safe FIFO drain, callback sentinel ની પછી પણ enqueue કરી શકે.
- In-flight slots: `InFlightSlot` ચોક્કસ 64 bytes, `SlotCtx` offset 0 પર, platform override structure slot address kernel ને direct પાડી શકે.
- Orphan payload: cancel થતાં, size 24 bytes કેમંદ અને alignment 8 bytes કેમંદ ના payload inline store થાય, અન્ય payload box થાય; બંને completion આવે ત્યારે જ free થાય, destructor owner core પર રહે.
- પેજ્ડ સ્લેબ: દરેક પેજ 4KB, 64 સ્લોટ ધરાવતો, `hio_trait::BitDir` પહેલું બિટમેપ વોર્ડ ઇનલાઇન રાખે છે, દરેક એક `trailing_zeros` વડે ખાલી પેજ અને ખાલી સ્લોટ શોધે છે.
- એડાપ્ટિવ રિક્લેમ: `PagedSlab::reclaim_idle` `hio_trait::EwmaWatermark` વડે એક્ટિવ સ્લોટની સંખ્યા અંદાજે છે, માત્ર મેસ્ક સંપૂર્ણ હોય તેવાં પેજ જ રિલીઝ કરે છે.
- ABA પ્રતિરોધ: પેજ રિક્લેમ વખતે વ્રૅપ-અરાઉન્ડ નિયમ પ્રમાણે `gen_floor` આગળ વધારે, નવા પેજ નવા જનરેશનમાંથી શરૂ થાય છે, વીલમથી આવેલું કંપ્લેશન રી-યુઝ્ડ સ્લોટને મેળવતું નથી.
- જનરેશનલ ડેન્સ સ્લોટ ટેબલ: `GenSlab<T>` `entry_li` વડે ડેન્સ વેલ્યુ સ્ટોર કરે છે, ફ્રી ઇન્ડેક્સને લિસ્ટ તરીકે ખાલી સ્લોટમાં જ લિંક કરે છે, `u64` પેલોફ્ટ પર દરેક સ્લોટ માત્ર 16 બાઇટ ઘેરે છે; કી-બાય-કી O(1) રિસોલ્યુશન. `iter` / `iter_mut` કી-સહિત ટ્રવર્સ કરે છે; જનરેશન મહત્તમ પર પહોંચીને 1 પર વ્રૅપ થાય છે, સ્લોટ હંમેશાં રી-યુઝ થઈ શકે, `reset` / `drain` દરેક ઇન્ડેક્સ માટે સ્વતંત્ર નીચલ જનરેશન રાખે છે, રિબિલ્ડ વખતે જૂની કી અપ્રતિભાવ ધરાવતી બને છે.
- ફ્લેટ સ્લોટ ટેબલ: `Slab<T>` `u32` ઇન્ડેક્સ-બેઝ્ડ એડ્રેસિંગ વપરાય છે, વેલ્યુ કન્ટિન્યુઅસ ટ્રેઝ્ટમાં રાખાય છે, ફ્રી ઇન્ડેક્સ ખાલી સ્લોટમાં જ લિંક થાય છે, ઇન્સર્ટ સૌથી નીજે હોલ રી-યુઝ કરે છે; હૅન્ડલ પર કોઈ જનરેશન નથી, રેફરન્સ-કાઉન્ટ પ્રોટેક્શન ધરાવતા ઓનરને આપવામાં આવે છે, સ્ટેડી-સ્ટેટમાં કોઈ એલોકેશન થતી નથી.
- વિક હૂક ટેબલ: `WeakHookList<T>` વિક હૂકને રી-યુઝ થતા સ્ટ્રોંગ હૅન્ડલ બફરમાં પ્રમોટ કરે છે, સ્ટેડી-સ્ટેટ રાઉન્ડમાં એલોકેશન થતી નથી; `take_live` / `give_back` કૉલબેકને બોરો બહાર ચલાવવા દે છે, `has_reclaim` ફ્રી લૂપને નક્કી કરવા દે છે કે વેક કરવું જોઈએ કે નહીં.
- બફર રિકવરી ગાર્ડ: `RawGuard` અને દરેક ટાઈપ્ડ ગાર્ડ `hio_trait` માં છે, ડિસ્ટ્રક્શન અથવા સ્પષ્ટ રિસ્ટોર વખતે ટોકન રીબિલ્ડ થાય છે; સ્લોટ ટેબલ પોતે બફર કન્ટ્રેક્ટના ઇમ્પ્લિમેન્ટ પર નિર્ભર નથી.
- ડિફર વર્ક ક્વો: `DeferQueue<O, T>` `RefCell` વડે કોર-લોકલ પેન્ડિંગ ઇટેમ રાખે છે, હૅન્ડલ લૂપ બોરો થતી વખતે ડિસ્ટ્રક્ટ થાય તો રીલીઝ વર્ક નેક્સ્ટ રાઉન્ડમાં સ્કેડ્યુલ થાય છે; ડ્રેઇન પહેલાં આખું ક્વો બહાર લે છે, કૉલબેક રી-એન્ટરેબલ રીતે ક્વોમાં દાખલ થઈ શકે છે.
- રેડી કી: `ReadyKey` સ્લોટ ઇન્ડેક્સ અને જનરેશનને એક 64-બિટ વોર્ડમાં પેક કરે છે, `encode` / `decode` epoll `udata`, kqueue `udata` અને કંપ્લેશન કી દ્વારા શેર થતું ABI છે; `GEN_MAX` અને `READY_PER_SEG` જનરેશન મહત્તમ અને દરેક સેગમેન્ટમાં સ્લોટની સંખ્યા ફિક્સ કરે છે.
- સિગ્નલ સ્લોટ ટેબલ: `SignalTable` 8-બાઇટ `ReadyKey` વડે સ્લોટ રી-યુઝ કરે છે, સિગ્નલ પ્રકાર પ્રમાણે કોર-લોકલ આર્મ કાઉન્ટ જાળવે છે, અને પેન્ડિંગ સિગ્નલ, એરર અને વેકરની કેશ કરે છે; રીલીઝ માત્ર એક લૂકઅપ લે છે.
- પોર્ટેબલ ડેવ: `#![no_std]` + `alloc` વડે કમ્પાઈલ થાય છે, `hio_trait` સિવાય કોઈ લોક, એટમિક અથવા ક્રોસ-કોર શેર્ડ ટાઈપ ઇન્ટ્રોડ્સ નથી; ફક્ત Unix અને Windows પ્લેટફોર્મ એલોકેશન અને વર્ચ્યુઅલ મેમરી કમિટ વાપરે છે, ઓપરેટિંગ સિસ્ટમ-લેસ ટાર્ગેટ ગ્લોબલ એલોકેટર પર ફોલબેક કરે છે.
- પેજ્ડ જનરેશનલ ઓબ્જેક્ટ સ્લોટ ટેબલ: `PagedGenSlab<T>` `[MaybeUninit<T>; 64]`, 64-બિટ ઓક્સ્યુપન્સી બિટમેપ `occ` અને હાયરાર્કિકલ બિટમેપ `hole` (`BitDir`) વડે કોઈ પણ વેલ્યુ `T` સ્ટોર કરે છે, `Option<T>` ડિસ્ક્રિમિનન્ટ ઓવરહેડ ટાળે છે; `reclaim_idle` `PagedSlab` સાથે EWMA વોટરમાર્ક શેર કરે છે, બર્સ્ટ લોડ પછી પેજ રાખી રાખે છે બદલે તરત જ ઓન-ઓફ કરતું નથી.
- Compile-time layout: key structures ને `assert_size!` અને `assert_align!` વડે fixed byte size અને alignment.

## ફીચર ગેટિંગ

- `std` (ડિફોલ્ટ): માત્ર `hio_trait/std` પસાર કરે છે, હોસ્ટ બિલ્ડ વર્તન બદલાતું નથી.
- ડિફોલ્ટ ફીચર બંધ કર્યા પછી, crate `#![no_std]` + `alloc` વડે કમ્પાઈલ થાય છે, `target_os = "none"` પર રી-યુઝ થઈ શકે છે; પ્લેટફોર્મ વર્ચ્યુઅલ મેમરી કમિટ ગ્લોબલ એલોકેટર પર ડિગ્રેડ થાય છે.

## ફાઈલ લેઆઉટ

- `src/lib.rs`: module exports, public types બધા crate root થી import.
- `src/list.rs`: `LinkNode`, `IntrusiveList` અને `DrainGuard`.
- `src/slot.rs`: 64-byte `InFlightSlot`, generation key અને orphan payload context.
- `src/paged.rs`: 4KB pages, two-level bitmaps અને page-level reclamation.
- `src/paged_gen.rs`: 64-સ્લોટ `[MaybeUninit<T>; 64]` પેજ્ડ જનરેશનલ સ્લોટ ટેબલ `PagedGenSlab<T>` અને `SlabKey`.
- `src/gen_slab.rs`: જનરેશનલ ડેન્સ સ્લોટ ટેબલ `GenSlab<T>`.
- `src/slab.rs`: `u32` ઇન્ડેક્સ-બેઝ્ડ ફ્લેટ સ્લોટ ટેબલ `Slab<T>`.
- `src/defer.rs`: કોર-લોકલ ડિફર વર્ક ક્વો `DeferQueue` અને ઓનર ડિટરમિનેશન `DeferOwner`.
- `src/weak_hook.rs`: વિક હૂક ટેબલ `WeakHookList` અને ફ્રી કેપાસિટી થ્રેશોલ્ડ `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` અને `READY_PER_SEG`.
- `src/signal.rs`: સિગ્નલ સબ્સ્ક્રિપ્શન સ્લોટ ટેબલ `SignalTable` અને પોલિંગ રિઝલ્ટ `SignalPoll`.
- `src/waker.rs`: સિંગલ-સ્લોટ વેકર `WakerSlot`, પ્યુરે સેફ `Cell<Option<Waker>>` વડે સ્ટેક-બેઝ્ડ વૈટિંગ નોડને બોરો બહાર વેકર રિપ્લેસ અને રિટ્રીવ કરવા દે છે.
- `src/weak_hook.rs`: `WeakHookList<T>` વિક હૂક રેજિસ્ટ્રી, કંપ, ડ્રેઇન અને ફ્રી કેપાસિટી રિક્લેમનું સમર્થન.
- `examples/slab_basic.rs`: સંપૂર્ણ runnable demo.

## વાપરવાનું અને interface

```rust
//! `//!` `hio_slab` ના મૂળ ઘટકોનો અભ્યાસ: intrusiv વૈટર ચેઇન અને પેજ્ડ ઇન-ફ્લાઇટ સ્લોટ.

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

/// `///` પેલોફ્ટ 24 બાઇટથી વધુ ઇનલાઇન ઓર્ફન મહત્તમ, અને `Rc` વડે તેને `!Send` બનાવે છે.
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

/// `///` ફિક્સેડ ઓફસેટ પર લિંક નોડ ઇમ્બેડ કરેલો વૈટર.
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

// `// SAFETY:` `Waiter` ના આખા લાઇફટાઇમ દરમિયાન `node` એ જ બાઇટ ઓફસેટ પર રહે છે,
// `//` અને દરેક લિંકેડ વૈટર ફિક્સેડ `Box` માં રહે છે, ખસેતું નથી.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // `//` Intrusiv ચેઇન: ફિક્સેડ વૈટર બેક પર યુઆર-ક્યૂ થાય છે, ગાર્ડ FIFO ક્રમમાં ડ્રેઇન કરે છે,
  // `//` ડિસ્ટ્રક્શન વખતે સેન્ટિનલ ચેઇન પરથી ડિલિંક થાય છે.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // `// SAFETY:` બોક્સેડ વૈટર આખી ડ્રેઇન દરમિયાન ફિક્સેડ રહે છે,
    // `//` અને ફક્ત એકવાર જ આ ચેઇનમાં લિંક થાય છે.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // `// SAFETY:` સેન્ટિનલ ગાર્ડના લાઇફટાઇમ દરમિયાન ફિક્સેડ રહે છે, પ્રારંભિક રીતે ડિલિંકેડ,
  // `//` અને ગાર્ડ ડિસ્ટ્રક્શન વખતે લિન્કેડ લિસ્ટ બોરો થતી નથી.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // `// SAFETY:` પોપ કરેલો વૈટર હજી `waiter_li` દ્વારા હોલ્ડ થાય છે, તેનો લાઇફટાઇમ લૂપ કરતાં લાંબો છે,
    // `//` અને તેને ફિક્સેડ રાખે છે.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // `//` ઇન-ફ્લાઇટ સ્લોટ: સ્વતંત્ર સ્લોટ `arm` નો ડેમો; પેજ્ડ સ્લોટ ટેબલ જનરેશન-પ્રોટેક્ટેડ કી જારિ કરે છે,
  // `//` અને સંપૂર્ણ ફ્રી પેજ રિક્લેમ કરે છે.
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

  // છૂટાંપાડેલો future ઓનલાઇન બફર કરતાં મોટો પેલોડ સોંપે છે. સ્લોટ તેને બોક્સ કરે છે,
  // ફક્ત કર્નલ પૂર્ણતા મળી ત્યારે જ મુક્ત કરવામાં આવે છે.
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

પૂર્ણ દર્શાવણી માટે [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs) જુઓ.

## Interface

### પ્રવેશક લિંક્ડ લિસ્ટ

`LinkTarget` embedded `LinkNode` નું byte offset `NODE_OFFSET` સૂચવે; value એકવાર chain માં આવ્યા પછી fixed address રાખવી પડે, demo માટે `Box` plus pin વડે.

`IntrusiveList<T>` elements ને own કરતું નથી, માત્ર node pointer ની rewrite.

- `new` / `is_empty`: empty chain બનાવે અને empty check.
- `push_back` / `push_front`: end અથવા head પર chain માં, caller target fixed છે અને અન્ય chain માં નથી એ confirm કરે.
- `peek_front` : લિંકના પ્રથમ લક્ષ્યને વાંચે છે પરંતુ લિંક દૂર કરતું નથી.
- `pop_front` / `pop_back`: chain થી remove અને target return.
- `remove`: constant time માં specified target remove, chain માં ન હોય તો `false` return.
- `detach_all`: constant time માં પૂરો chain લઈ જાય, original chain ખાલી.

`DrainGuard::new` chain ના end પર sentinel attach, `pop_next` sentinel પહેલાના elements sequential return; guard drop થતી વખતે sentinel remove. drain દરમિયાન callback માત્ર `push_back` અથવા `remove` કરી શકે, નવા elements sentinel પછી પડે, current round લાંબી ન થાય.

### In-flight slots

`SlotState` છે `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` અને `OrphanNotif`.

`InFlightSlot` fixed 64 bytes, state અને orphan flag એક જ byte માં.

- `new`: specified generation નું free slot બનાવે.
- `arm`: slot free થી `Submitted` માં, operation type અને auxiliary flag record.
- `register_waker` / `complete` / `complete_notif`: waker register, completion apply; two-phase operation પહેલાં `PendingNotif` માં, બીજું phase complete થતી વખતે wake.
- `take_result`: completion પછી result code અને completion flag take.
- `abandon` : કાર્ય છૂટાંપાડવામાં આવે ત્યારે પેલોડ સ્કંપ થાય છે; કદ 24 બાઇટ અથવા ઓછું અને એલાઇનમેંટ 8 બાઇટ અથવા ઓછું હોય તો પેલોડ ઓનલાઇન રાખવામાં આવે છે, બાકીનું બોક્સ થાય છે, પૂર્ણતા પ્રાપ્ત થયા બાદ જ વિઘટન થાય છે. `(તરત મુક્ત કરી શકાય, પાર્ક વેકર)` પરત કરે છે; વેકર કૉલરને કિરિય બહાર વિઘટન માટે સોંપવામાં આવે છે.
- `abandon_keep_ctx` : કર્નલ હજુ સંદર્ભ ઓવરલેય ઢાંચો ધરાવે છે ત્યારે ફક્ત અવસ્થા બદલે છે, પેલોડ લખતું નથી; તેવી રીતે `(તરત મુક્ત કરી શકાય, પાર્ક વેકર)` પરત કરે છે.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: state, flag અને generation વાંચે.
- `ctx_raw_ptr` / `raw_ctx_ptr` : સંદર્ભનું રો સરનામું મેળવે છે; `gen_raw` રેફરેન્સ બનાવ્યા વિના જનરેશન વાંચે છે.

`SlotCtx` એ 32 બાઇટ યુનિયન છે, ઓફસેટ 0 સ્લોટ સરનામું સાથે સંરેખિત છે. પેલોડ લેખન, વિઘટન અને પ્લેટફોર્મ ઓવરલેય વ્યૂ—all `InFlightSlot` ની અંદર સંપન્ન થાય છે.

- `is_inline` : પેલોડ ઓનલાઇન રાખી શકાય છે કે નહીં તે નક્કી કરે છે.

`SlotKey` `idx` અને `r#gen` થી બનેલું, `encode` / `decode` 64-bit word અને key વચ્ચે convert. `CompleteAction` છે `None`, `Wake` અને `ReleaseSlot`.

### Paged board

`PagedSlab` 4KB pages વડે 64 in-flight slots manage, `SLOT_PER_PAGE` દરેક page માં slot count, `Page` page layout type, compile-time assertion 4096 bytes અને alignment 4096.

- `new` / `with_min_keep_page`: table બનાવે, અને minimum retain pages set.
- `alloc` / `free` / `free_take_waker` : લોડેડ સ્લોટ અલોકેટ કરીને કી પરત કરે છે, અથવા કી પ્રમાણે મુક્ત કરે છે; રદ્દી પાથ `free_take_waker` વડે પાર્ક વેકર પાછું લઈ કિરિય બહાર વિઘટન કરે છે. મુક્તિ પછી જનરેશન રેપ-ફૉરવર્ડ વધે છે, સ્લોટ હંમેશાં ફ્રી બિટમેપ પર પાછો આવે છે.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: key વડે raw pointer, shared view અથવા exclusive view; expired key `None` return.
- `reclaim_idle`: monotonic nanosecond clock accept, EWMA target પ્રમાણે full empty pages free અને page count return.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor` : સક્રિય સ્લોટ સંખ્યા, સક્રિય પેજ સંખ્યા અને નવા પેજ જનરેશનની શરૂઆત.

### પેજેડ જનરેશનલ ઓબ્જેક્ટ સ્લોટ ટેબલ

`PagedGenSlab<T>` `[MaybeUninit<T>; 64]` સાથે બિટમેપ `occ`, `Page::drop` વિઘટન ગાર્ડ અને હાયરાર્કિકલ બિટમેપ `hole` (`BitDir`) વડે કોઈ પણ ઓબ્જેક્ટ `T` ની સંચાલના કરે છે, અને પેજ-લેવલ રીક્લેમેશન સાથે સંપૂર્ણ ખાલી પેજો આપોઆપ મુક્ત કરે છે.

- `new` : ખાલી ટેબલ બનાવે છે.
- `insert` / `try_insert_with` : સ્લોટ અલોકેટ કરીને જનરેશનલ પ્રોટેક્શન કી `SlabKey` બનાવે છે; પછીની કમાનિંગ બાંધન દરમિયાન પૂર્વ-સેટ કી પ્રમાણે બહારના સંસાધનો બાંધે છે અને નિષ્ફળતા પર ઝેરો-લીક રોલબેક કરે છે.
- `remove` / `get` / `get_mut` : કી પ્રમાણે જનરેશન ચકાસાયા બાદ મૂલ્ય દૂર કરે અથવા કિરિય કરે છે, જૂના જનરેશન કી `None` પરત કરે છે.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)` : EWMA વોટરમાર્ક પ્રમાણે સ્મૂથ-કેલ જરૂરિયાતથી વધારે ખાલી પેજ મુક્ત કરે છે, રેપ નિયમ પ્રમાણે `gen_floor` અગ્રતાપસર લઈ જઈને ABA ની રોક કરે છે, પછીની કમાનિંગ કૉલરને પાછાં મળેલા પેજ ઈન્ડેક્સની જાહેરાત કરે છે.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt` : સક્રિય મૂલ્યોની ગોઠવણ, માપ અને નીચેના પેજ સંખ્યા પૂછે છે.

### જનરેશનલ ડેન્સ સ્લોટ ટેબલ

`GenSlab<T>` ઈન્ડેક્સ પ્રમાણે મૂલ્યો ડેન્સ રીતે સ્ટોર કરે છે, ખાલી ઈન્ડેક્સ ખાલી સ્લોટોની અંદર લિંક થયેલા હોય છે, શોધમાં ફક્ત એક જનરેશન ઊંચાઈ-મર્યાદા ચકાસણી અને એક અવસ્થા સરખાવણી થાય છે.

- `new` / `with_gen` / `with_gen_max` : ટેબલ બનાવે છે, નવા સ્લોટ માટે જનરેશન નીચેની સીમા અથવા રેપ ઊંચાઈ-મર્યાદા સેટ કરી શકાય છે; નીચેની સીમા કે ઊંચાઈ-મર્યાદા `1..=GEN_MAX` માં ન હોય, અથવા નીચેની સીમા ઊંચાઈ-મર્યાદાથી મોટી હોય ત્યારે કોલ-સાઇટ પર પેનિક થાય છે, કન્સ્ટન્ટ કૉલ કંપાઇલ-ટાઇમ પર ભૂલ દર્શાવે છે.
- `insert` / `remove` : મૂલ્ય અને કી બાંધીને પરત કરે, અથવા કી પ્રમાણે મૂલ્ય પાછું લાવે છે; કીનું જનરેશન મેચ ન થાય ત્યારે `remove` `None` પરત કરે છે.
- `get` / `get_mut` / `contains` : કી પ્રમાણે સક્રિય મૂલ્ય સમજાવે છે; સમાપ્ત કી અને ટેબલ બહારનું ઈન્ડેક્સ બંને `None` પરત કરે છે.
- `iter` / `iter_mut` : કી સાથે સક્રિય મૂલ્યોની ગોઠવણ.
- `len` / `is_empty` / `slot_cnt` : સક્રિય મૂલ્યોની સંખ્યા, ખાલી ચકાસણી અને અલોકેટ થયેલ સ્લોટ સંખ્યા.
- `reset` / `drain` : સ્લોટ અરેય સાફ કરીને મુક્ત કરે છે, સાથેમાં દરેક ઈન્ડેક્સ માટે સ્વતંત્ર અગલો જનરેશન નોંધાય છે (ઈન્ડેક્સ પ્રમાણે ઉપયોગ, પુનઃબાંધાયેલ ન હોય તે છેલ્લો ભાગ તે ઈન્ડેક્સ પુનઃબાંધાય ત્યાં સુધી રહે છે), રીસેટ પહેલાં માન્ય હોય તેવી કી અનુસરિત ઈન્ડેક્સનું પ્રથમ પુનઃબાંધન થાય ત્યારે અમાન્ય થાય છે.

જનરેશન `GEN_MAX` પર પહોંચ્યા પછી 1 પર રેપ થાય છે, સ્લોટ હંમેશાં ફરી વાપરી શકાય છે, જનરેશન સમાપ્ત થવાથી લીક થતું નથી.

### ફ્લેટ સ્લોટ ટેબલ

`Slab<T>` `u32` ઈન્ડેક્સ પ્રમાણે મૂલ્યો ડેન્સ રીતે સ્ટોર કરે છે, ખાલી ઈન્ડેક્સ ખાલી સ્લોટોની અંદર લિંક થયેલા હોય છે; હેન્ડલમાં કોઈ જનરેશન નથી, માલિકની પોતાની રેફરેન્સ કાઉન્ટ ફરી વપરાશની સલામતી ખાતરી કરે છે.

- `new` : ખાલી ટેબલ બનાવે છે.
- `insert` / `remove` : મૂલ્ય બાંધીને ઈન્ડેક્સ પરત કરે છે, અથવા ઈન્ડેક્સ પ્રમાણે મૂલ્ય પાછું લાવે છે; અમાન્ય ઈન્ડેક્સ `None` પરત કરે છે.
- `get` / `get_mut` : ઈન્ડેક્સ પ્રમાણે સક્રિય મૂલ્ય સમજાવે છે.
- `clear` : બધાં મૂલ્યો મુક્ત કરે છે અને સ્લોટોને ફ્રી લિસ્ટમાં પાછાં મૂકે છે.
- `len` / `is_empty` / `slot_cnt` : સક્રિય મૂલ્યોની સંખ્યા, ખાલી ચકાસણી અને અલોકેટ થયેલ સ્લોટ સંખ્યા.

### વિલંબિત કાર્ય કતાર

`DeferOwner` કતારના ટુકાડાં કોના છે તે નક્કી કરે છે: `Weak<T>` સ્ટ્રોંગ કાઉન્ટ શૂન્ય થયા બાદ અમાન્ય થાય છે, `Rc<T>` હંમેશાં જીવિત રહે છે, `()` એટલે માલિકમાં તફાવત નથી; `is_alive` / `same_owner` કપાઈ અને ડ્રેઇનિંગ માટે વપરાય છે.

`DeferQueue<O, T>` `(માલિક, ટુકાડું)` સ્ટોર કરે છે, `Cell<bool>` દ્વારા ન-ખાલી અવસ્થાનું અંકિત રાખે છે, ખાલી ચકાસણી કતારને કિરિય કરતી નથી.

- `new` : અલોકેશન વગરનું ખાલી કતાર બનાવે છે.
- `push` : સ્પષ્ટ માલિક માટે એક ટુકાડું ઉમેરે છે.
- `is_empty` / `len` : કતાર ખાલી છે કે નહીં અને વાસ્તવિક ટુકાડાંની સંખ્યા.
- `retain_other` : સ્પષ્ટ માલિકના ટુકાડાં દૂર કરે છે, તે જ થ્રેડ પરના અન્ય લૂપના ટુકાડાં રાખે છે, લૂપ બંધ થતી વખતે વપરાય છે.
- `drain_with` : સમગ્ર કતાર બહાર લાવે છે, જીવિત માલિકો માટે દરેક ટુકાડા પર કૉલબેક ચલાવે છે; કૉલબેકની અંદર ફરી `push` કરી શકાય છે, નવા ટુકાડાં આગલા રાઉન્ડ માટે રાખવામાં આવે છે.
- `take_all` : બધાં ટુકાડાં લઈ લે છે (માલિક અમાન્ય થયેલાં સહિત).

### વીક હૂક ટેબલ

`WeakHookList<T: ?Sized>` `Weak` વડે હૂક નોંધાવે છે, `Weak<dyn Trait>` નો સમર્થન છે, માલિકનું જીવન ન વિસ્તારે; સ્ટ્રોંગ હેન્ડલ બફર રાઉન્ડ વચ્ચે ફરી વપરાય છે, ફક્ત લિસ્ટ ખાલી હોય અને ક્ષમતા `IDLE_CAP` (8) થી વધારે હોય ત્યારે મુક્ત થાય છે.

- `new` : અલોકેશન વગરનું ખાલી ટેબલ બનાવે છે.
- `register` / `register_rc` : અનુક્રમે `Weak<T>` અથવા `&Rc<T>` માંથી નોંધાવે છે.
- `is_empty` / `len` : નોંધાયેલ સંખ્યા, અમાન્ય થયેલાં ટુકાડાં સહિત.
- `take_live` / `give_back`：જીવંત હૂકને ટેમ્પ્રેટરી બફરમાં અપગ્રેડ કરો અને બોરો સમાપ્ત થયા પછી તેને પાછું આપો; કૉલબૅક આ બે પગલાં વચ્ચે સુરક્ષિત રીતે લૂપમાં ફરી પ્રવેશ કરી શકે છે.
- `drain_with`：આંતરિક રીતે અપગ્રેડ, ચલાવવા અને પાછું આપવાની પ્રક્રિયા પૂર્ણ કરે; કૉલબૅક દરમિયાન ફરી પ્રવેશ કરવાની મંજૂરી નથી.
- `has_reclaim` (`T: ReclaimHook` અવશ્ય)：કોઈ પણ જીવંત હૂક હજી પણ રિક્લેમ કરી શકાય તેવી મેમરી ધરાવે છે; ખાલી લૂપ તેના આધારે રિક્લેમ ચાલુ રાખવી કે નહીં તે નક્કી કરે છે.
- `has_idle_capacity` / `reclaim_idle`：`IDLE_CAP` પ્રમાણે વધારાની બફર ક્ષમતાની જાહેર કરો અને તેને મુક્ત કરો; `has_idle_capacity_with` અને `reclaim_idle_with` કસ્ટમ થ્રેશોલ્ડ સ્વીકારે છે.
- `clear`：તમામ હૂક અને બફરો ફેંકી દો.

### તૈયાર કી

`ReadyKey` એ `idx` અને `r#gen` થી બનેલી છે; `encode` / `decode` 64-બિટ શબ્દ અને કી વચ્ચે રૂપાંતરણ કરે છે અને epoll ની `udata`, kqueue ની `udata` તથા કમ્પ્લેશન કી વચ્ચે શેર થતી ABI છે.

- `new`：સ્લોટ ઇન્ડેક્સ અને જનરેશન કોડને પેક કરો.
- `encode` / `decode`：`u64` અને કી વચ્ચે રૂપાંતરણ કરો; જનરેશન કોડને ઊંચા 32 બિટમાં રાખો.
- `GEN_MAX`：જનરેશન કોડની અપર મર્યાદા (2³¹ − 1); આ સ્તરે પહોંચ્યા પછી 1 પર વ્રાપ્ત થઈને ડિલિવરી ચાલુ રાખો, સ્લોટને રિટાયર કરવામાં આવતું નથી.
- `READY_PER_SEG`：દરેક સેગમેન્ટમાં 64 તૈયાર સ્લોટ; બેકએન્ડ સ્લોટ એરે પોતે અલોકેટ કરે ત્યારે ઉપયોગ માટે.

`SignalTable` સિગ્નલ સબ્સ્ક્રિપ્શન સ્લોટ સાચવે છે; `open` / `release` / `poll_next` / `clear_waker` બધા 8-બાઇટ `ReadyKey` નો એકસમાન ઉપયોગ કરે છે; `release` એક જ લૂકઅપમાં વેરિફિકેશન અને રિલીઝ પૂર્ણ કરે છે; `poll_next` પહેલાં કૅશ કરેલા સિગ્નલ ડિલિવર કરે છે, ત્યારે ત્રુટિ ડિલિવર કરે છે અને અંતે વેકર નોંધાવીને `Pending` પાછું આપે છે.

## પ્રદર્શન મૂલ્યાંકનની વિગતો

${ ./bench/detail.md }
