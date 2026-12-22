[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio laiko paleidimo mažiausios atminties pagrindinis sluoksnis, vienam šerdies įvykių ciklui suteikiantis tris struktūras: intruzyvias laukimo grandines, puslapiu valdomus skrytinukus ir lentelę, kuri cache'ina programinių aprašiklių pasirengimo būseną.

Baigiamojo tipo sistemos kvietimai iki grįžimo laikosi buferių ir platformos struktūrų, o užduotys gali būti atšauktos anksčiau; planuotojui taip pat reikia ištverti prabudintuvus „first-in, first-out" tvarka ir naudotojo pusėje išlaikyti branduolio vieną kartą pranešamus krašto įvykius. Visos trys struktūros priklauso tik vienai šerdžiai ir nėra dalinamos tarp gijų.

## Pagrindinės savybės

- Intruzyvios laukimo grandinės: `LinkNode` užima 16 baitų, vietoje fiksuojamas pagal priekinius ir galinius rodyklius bei fiksuotą poslinkį; grandinė nevaldo elementų, o `DrainGuard` su sentinelio pagalba įgyvendina pakartotinai saugų FIFO ištuvinimą, atkakos po sentinelio gali ir toliau eiliuoti.
- In-flight skrytinukai: `InFlightSlot` tiksliai 64 baitai, `SlotCtx` esantys poslinkyje 0, platformos persidengiančios struktūros gali tiesiogiai perduoti skrytinuko adresą branduoliui.
- Pasiūtasis krūvis: atšaukus, ne didesnio nei 24 baitų ir ne didesnio nei 8 baitų išlygio krūviai dedami tiesiogiai, kiti dedami į dėžutę; abu atvejais atleidžiama tik pasiekus baigimą, o destruktorius lieka savininko šerdžijoje.
- Puslapinė skarda: kiekviena puslapis – 4 KB, talpina 64 skrytinukus; dviejų lygių `u64` bitiniai žemėlapiai kiekvienas vieną `trailing_zeros` naudoja laisvo puslapio ir laisvo skrytinuko radimui.
- Adaptyvus atgaivinimas: `PagedSlab::reclaim_idle` su vismeniu EWMA įvertis aktyvių skrytinukų skaičių ir atleidžia tik tas puslapius, kurių maskė pilnai užpildyta.
- ABA prevencija: atgaivintų puslapių didžiausia generacija pakelia monotoninį `gen_floor`, nauji puslapiai pradedami nuo didesnių generacijų, vėluojantis baigimas nepateiks į iš naujo naudojamos skrytinukų.
- Pasirengimo talpykla: `ReadySlot` ne didesnis nei 48 baitai, saugo `ReadyMask`, skaitytino baitų skaičių ir skaitymo bei rašymo pusių prabudintuvus; segmento atgaivinimas taip pat reikalauja, kad visi skrytinukai būtų tuščia.
- Vieno palyginimo gyvybingumo tikrinimas: skrytinukas generaciją kaip yra deda į 64-bit žodžio žemesnįsias 32 bitų, aukščiausias bitas paliekamas laisvo ženklo; raktai, viršijantys `GEN_MAX`, iš anksto atmetami, vienas palyginimas užtenka gyvybingumo nustatymui, laisvi, nutraukę tarnybą ir tuščio katalogo įrašai nesuderinami su jokiu raktu, vėluojantys įvykiai ir suklastoti raktai nepatenka.
- Šviežiausio skrytinuko talpykla: paskutinis pristatytas ar atleistas skrytinukas kartu su adresu ir raktu lieka lentelėje, jo registracija ir panaikinimas neiškausto katalogo, neliečia bitinio žemėlapio; uždarant ryšį patekama į tą pačią talpyklos eilutę, kuri buvo paruošta priimant ryšį.
- Nėra išorinių priklausomybių: naudojamas tik standartinis bibliotekos paketas ir `hio_trait` išdėstymo patvirtinimai, nevedamos užraktų, atominių ar tarp šerdimi dalinamų tipų.
- Kompiliavimo metu išdėstymas: svarbios struktūros baitų dydis ir išlygis fiksuojami per `assert_size!` ir `assert_align!`.

## Failų išdėstymas

- `src/lib.rs`: modulio eksportas, visi vieši tipai importuojami iš krate šaknies.
- `src/list.rs`: `LinkNode`, `IntrusiveList` ir `DrainGuard`.
- `src/slot.rs`: 64 baitų `InFlightSlot`, generacijos raktai ir pasiūto krūvio kontekstas.
- `src/paged.rs`: 4 KB puslapiai, dviejų lygių bitiniai žemėlapiai ir puslapio lygio atgaivinimas.
- `src/ready.rs`: ne didesni nei 48 baitų pasirengimo skrytinukai, segmento katalogas ir pasirengimo talpykla.
- `examples/slab_basic.rs`: pilnas veikiančio pavyzdys.

## Naudojimas ir sąsaja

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

Pilnas pavyzdys – žr. [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Sąsaja

### Intruzyvios grandinės

`LinkTarget` nurodo įterpto `LinkNode` baitų poslinkį `NODE_OFFSET`; vertė, kartą įtraukta į grandinę, turi išlaikyti fiksuotą adresą – pavyzdyje tai daroma per `Box` su pin.

`IntrusiveList<T>` nevaldo elementų, tik perrašo mazgų rodyklius.

- `new` / `is_empty`: sukuria tuščią grandinę ir patikrina, ar tuščia.
- `push_back` / `push_front`: įterpia į galą arba pradžią; kviečiantysis užtikrina, kad tikslas yra fiksuotas ir nepriklijuotas prie kitos grandinės.
- `peek_front` / `peek_back`: nuskaityti pirmąjį ar paskutinį tikslą, neatskeldžiant nuo grandinės.
- `pop_front` / `pop_back`: atsklausti nuo grandinės ir grąžinti tikslą.
- `remove`: pastoviu laiku pašalinti nurodytą tikslą; jei tikslas neįtrauktas, grąžinamas `false`.
- `detach_all`: pastoviu laiku perimti visą grandinę; senoji grandinė ištuštinama.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinelis grandinės gale žymi esamo ištuvinimo ribą; išvedami tik elementai prieš sentinelį.

`DrainGuard::new` grandinės gale pakabina sentinelį, o `pop_next` iš eilės grąžina elementus prieš sentinelį; sargybos destruktoriui nutraukiamas sentinelis. Ištuvinimo metu paksoi gali tik `push_back` arba `remove` – nauji elementai patenka po sentinelio ir nepratęsia esamo rato.

### In-flight skrytinukai

`SlotState` yra `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` ir `OrphanNotif`.

`InFlightSlot` fiksuoti 64 baitai; būsena ir pasiūto žymuo suspausti tame pačiame baite.

- `new`: sukuria laisvą skrytinuką su nurodyta generacija.
- `arm`: skrytinukas iš laisvos būsenos pereina į `Submitted`, fiksuojamas veiksmo tipas ir pagalbiniai ženkliukai.
- `register_waker` / `complete` / `complete_notif`: registruojamas prabudintuvas, taikomas baigimas; dviejų etapų veiksmas pirmiausia pereina į `PendingNotif`, o prabudimas įvyksta tik anksvo etapo baigimui.
- `take_result`: po baigimo išimamas rezultato kodas ir baigimo žymuo.
- `abandon`: užduoties supanaikinus krūvis perduodamas; ne didesnio nei 24 baitų ir ne didesnio nei 8 baitų išlygio krūviai dedami tiesiogiai, likusieji – į dėžutę; destrukcija atliekama tik atėjus baigimui; grąžinamas `true` reiškia, kad skrytinukas gali būti iškart atleistas.
- `abandon_keep_ctx`: kai branduolys dar turi konteksto persidengiančią struktūrą, tik pakeičiama būsena, krūvis nerašomas.
- `reset_free`: išvalyti skrytinuką ir padidinti generaciją; kai generacijos išsekinamos, pranešama, kad nebegalima panaudoti.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: nuskaityti būseną, ženkliukus ir generaciją.
- `ctx_raw_ptr` / `raw_ctx_ptr`: gauti konteksto žalią adresą; `gen_raw` / `is_free_raw` generaciją ir laisvą būseną nuskaityti nesukūrus nurodomojo.

`SlotCtx` – 32 baitų unija; poslinkis 0 sutampa su skrytinuko adresu.

- `empty` / `is_inline`: sukurti tuščią kontekstą, nustatyti, ar krūvį galima išdėstyti tiesiogiai.
- `raw_ptr`: perduoti platformai žalią 32 baitų vaizdą.
- `store_orphan` / `drop_orphan`: įrašyti pasiūto krūvį ir įdiegti destruktorių, arba atleisti savininko šerdžijoje.

`SlotKey` sudarytas iš `idx` ir `r#gen`; `encode` / `decode` konvertuoja tarp 64-bit žodžio ir rakto. `CompleteAction` – `None`, `Wake` ir `ReleaseSlot`.

### Puslapinė skarda

`PagedSlab` 4 KB puslapiuose valdo 64 in-flight skrytinukus; `SLOT_PER_PAGE` – skrytinukų skaičius puslapyje, `Page` – puslapio išdėstymo tipas, kompiliavimo metu patvirtintas 4096 baitų su 4096 išlygiu.

- `new` / `with_min_keep_page`: sukurti lentelę ir nustatyti mažiausia išsaugotinų puslapių skaičių.
- `alloc` / `free`: paskirti paruoštą skrytinuką ir grąžinti raktą, arba atleisti pagal raktą; generacija išsekusios skrytinukai nutraukia tarnybą ir nebegrįžta į laisvų bitinį žemėlapį.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: pagal raktą gauti žalią rodyklį, bendrąjį ar išskirtinį vaizdą; pasenusi raktai grąžina `None`.
- `reclaim_idle`: priima monotoninį nanosekundžių laikrodį, pagal EWMA tikslą atleidžia visiškai tuščius puslapius ir grąžina jų skaičių.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: aktyvių skrytinukų skaičius, aktyvių puslapių skaičius, užimti baitai ir naujų puslapių generacijos pradžia.

### Pasirengimo lentelė

`ReadyTable` 64 skrytinukų segmentuose saugo programinių aprašiklių būsenas; `READY_PER_SEG` – skrytinukų skaičius segmente.

- `new` / `with_min_keep_seg`: sukurti lentelę ir nustatyti mažiausia išsaugotinų segmentų skaičių.
- `register` / `unregister`: registruoti aprašiklį ir grąžinti `ReadyKey`, arba panaikinti pagal raktą ir padidinti generaciją; paskutinis atleistas skrytinukas pristatomas pirmenybe, likusieims imamas mažiausias laisvas skrytinukas.
- `mark_ready`: sujungti pasirengimo bitus ir skaitytino baitų žymą, grąžinti skaitymo ir rašymo pusių prabudintuvus.
- `take_rd_hint` / `peek_rd_hint`: perimti ar nuskaityti skaitytino baitų žymą; pasenusi raktai grąžina `None`.
- `poll_read` / `poll_write`: jei pasirengę, grąžinamas talpyklos maskė, kitu atveju registruojamas dabartinis prabudintuvas ir grąžinamas `Pending`; pasenusi raktai grąžina `Ready(None)`.
- `clear_ready`: pašalinti nurodytus pasirengimo bitus; išvalius skaitymo bitą, kartu atmestame ir baitų žymą.
- `reclaim_idle`: atleisti visiškai tuščius segmentus ir grąžinti jų skaičių; segmentai, kuriuose yra nutraukusių tarnybą skrytinukų, išsaugomi.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: žali rodykliai ir aktyvios statistikos.

`ReadyMask` – uždaras 4-bitų aibė (saugoma kaip `u8`); `EMPTY`, `READ`, `WRITE`, `EOF` ir `ERR` – fiksuoti bitai; `from_raw` meta nežinomus bitus, `raw`, `is_empty`, `has`, `has_any`, `union` ir `without` teikia bitinius veiksmus, be to įgyvendinami `BitOr`, `BitOrAssign` ir `BitAnd`.

`ReadyKey` sudarytas iš `idx` ir `r#gen`; `encode` / `decode` konvertuoja tarp 64-bit žodžio ir rakto. Generacija neviršija `GEN_MAX` (2³¹ − 1); pasiekus viršūnę skrytinukai nutraukia tarnybą ir toliau nepristatomi. `ReadySlot` teikia `new`, `r#gen`, `rd_hint` ir `ready_mask`.
