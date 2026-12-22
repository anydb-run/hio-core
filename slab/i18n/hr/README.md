[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Niskomemorijski temeljni sloj hio runtimea za jednojezgrenu događajnu petlju pruža tri strukture: intruzivni lanac čekanja, stranično upravljane slotove u tijeku i tablicu koja predmemorira stanje spremnosti deskriptora.

Sustavski pozivi dovršnog tipa drže međuspremnike i platformne strukture sve do povratka, a zadatak ipak može biti prvo otkazan; raspoređivač također mora po FIFO redoslijedu isprazniti budilice i ostaviti na korisničkoj strani rubne događaje koje jezgra prijavi samo jednom. Sve tri strukture pripadaju samo jednoj jezgri i ne dijele se među nitima.

## Ključne značajke

- Intruzivni lanac čekanja: `LinkNode` zauzima 16 bajtova, određen je pokazivačima na prethodni i sljedeći element te fiksnim pomakom; lista ne posjeduje elemente, `DrainGuard` pomoću sentinela implementira reentrantno sigurno FIFO pražnjenje, a povratni poziv može nakon sentinela nastaviti stavljati u red.
- Slotovi u tijeku: `InFlightSlot` ima točno 64 bajta, `SlotCtx` se nalazi na pomaku 0, a struktura platformskog prekrivanja može adresu slota izravno predati jezgri.
- Teret siročeta: pri otkazivanju se tereti veličine do 24 bajta i poravnanja do 8 bajtova pohranjuju inline, ostali se boxaju; oba se oslobađaju tek kada dovršetak stigne, a destruktor ostaje na vlasničkoj jezgri.
- Stranična ploča: svaka stranica ima 4 KB i sadrži 64 slota; dvorazinske `u64` bitmape koriste po jedan `trailing_zeros` za pronalaženje prazne stranice i praznog slota.
- Adaptivno vraćanje: `PagedSlab::reclaim_idle` cjelobrojnom EWMA procjenom broja aktivnih slotova oslobađa samo stranice čija je maska posve puna.
- Zaštita od ABA: najveća generacija vraćene stranice podiže monotoni `gen_floor`, nove stranice počinju od više generacije, pa zakašnjeli dovršetak neće pogoditi ponovno iskorišteni slot.
- Predmemorija spremnosti: `ReadySlot` ima najviše 48 bajtova i čuva `ReadyMask`, broj čitljivih bajtova te budilice za čitanje i pisanje; vraćanje segmenta također zahtijeva da su svi slotovi prazni.
- Provjera živosti jednom usporedbom: slot stavlja generaciju doslovno u nižih 32 bita 64-bitne riječi, a najviši bit ostavlja kao oznaku slobodnog; ključeve iznad `GEN_MAX` odbija unaprijed, jednom usporedbom može se utvrditi je li živ, a slobodni slotovi, umirovljeni slotovi i prazni unosi u direktoriju ne odgovaraju nijednom ključu, pa zakašnjeli događaji i krivotvoreni ključevi ne mogu ući.
- Predmemorija najnovijih slotova: najnovije dostavljeni ili oslobođeni slotovi, zajedno s adresom i ključem, ostaju u tablici; njihova registracija i odjava ne čitaju direktorij ni ne diraju bitmape; pri zatvaranju veze pogađa se upravo onaj redak predmemorije koji je bio zagrijan pri prihvaćanju veze.
- Bez vanjskih ovisnosti: koristi samo standardnu biblioteku i provjere rasporeda iz `hio_trait`, ne uvodi brave, atomike ni tipove dijeljene među jezgrama.
- Raspored u vrijeme prevođenja: ključne strukture fiksiraju veličinu u bajtovima i poravnanje pomoću `assert_size!` i `assert_align!`.

## Raspored datoteka

- `src/lib.rs`: izvoz modula; javni tipovi uvoze se iz korijena cratea.
- `src/list.rs`: `LinkNode`, `IntrusiveList` i `DrainGuard`.
- `src/slot.rs`: 64-bajtni `InFlightSlot`, generacijski ključ i kontekst tereta siročeta.
- `src/paged.rs`: 4 KB stranice, dvorazinske bitmape i vraćanje na razini stranice.
- `src/ready.rs`: slotovi spremnosti do 48 bajtova, direktorij segmenata i predmemorija spremnosti.
- `examples/slab_basic.rs`: potpuni primjer koji se može pokrenuti.

## Korištenje i sučelje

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

Potpuni primjer vidi [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Sučelje

### Intruzivna povezana lista

`LinkTarget` označava pomak u bajtovima `NODE_OFFSET` ugrađenog `LinkNode`; nakon što vrijednost uđe u listu, mora zadržati fiksnu adresu, što se u primjeru postiže pomoću `Box` i pinanja.

`IntrusiveList<T>` ne posjeduje elemente, samo prepisuje pokazivače čvorova.

- `new` / `is_empty`: stvaranje prazne liste i provjera je li prazna.
- `push_back` / `push_front`: umetanje na kraj ili početak liste; pozivatelj jamči da je cilj fiksiran i da nije u drugu listu.
- `peek_front` / `peek_back`: čitanje prvog ili posljednjeg cilja bez uklanjanja iz liste.
- `pop_front` / `pop_back`: uklanjanje iz liste i vraćanje cilja.
- `remove`: uklanjanje zadanog cilja u konstantnom vremenu; ako nije u listi, vraća `false`.
- `detach_all`: u konstantnom vremenu preuzima cijelu listu i prazni izvornu listu.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel na kraju liste označava granicu ovog kruga pražnjenja; vade se samo elementi prije sentinela.

`DrainGuard::new` na kraj liste stavlja sentinel; `pop_next` redom vraća elemente prije sentinela; pri uništavanju guarda uklanja sentinel. Tijekom pražnjenja povratni poziv smije samo `push_back` ili `remove`; novi elementi padaju nakon sentinela i ne produljuju ovaj krug.

### Slotovi u tijeku

`SlotState` je `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` i `OrphanNotif`.

`InFlightSlot` ima fiksna 64 bajta; stanje i oznaka siročeta zbijeni su u isti bajt.

- `new`: stvara slobodni slot sa zadanom generacijom.
- `arm`: slot prelazi iz slobodnog u `Submitted` i bilježi vrstu operacije i pomoćnu oznaku.
- `register_waker` / `complete` / `complete_notif`: registrira budilicu, primjenjuje dovršetak; dvofazna operacija prvo prelazi u `PendingNotif`, a budi se tek nakon dovršetka druge faze.
- `take_result`: nakon dovršetka vadi rezultantni kod i oznaku dovršetka.
- `abandon`: predaje teret kada se zadatak odbaci; tereti veličine do 24 bajta i poravnanja do 8 bajtova pohranjuju se inline, ostali se boxaju, uništavaju se tek kada dovršetak stigne; vraća `true` ako se slot može odmah osloboditi.
- `abandon_keep_ctx`: kada jezgra još drži strukturu prekrivanja konteksta, mijenja samo stanje i ne piše teret.
- `reset_free`: prazni slot i pomiče generaciju; kada se generacija iscrpi, javlja da se ne može ponovno upotrijebiti.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: čitanje stanja, oznaka i generacije.
- `ctx_raw_ptr` / `raw_ctx_ptr`: dobavljanje sirove adrese konteksta; `gen_raw` / `is_free_raw` čitaju generaciju i stanje slobodnog bez stvaranja reference.

`SlotCtx` je 32-bajtni union; na pomaku 0 podudara se s adresom slota.

- `empty` / `is_inline`: stvaranje praznog konteksta; provjera može li teret biti inline.
- `raw_ptr`: sirovi prikaz od 32 bajta koji se predaje platformi.
- `store_orphan` / `drop_orphan`: upisuje teret siročeta i postavlja destruktor, ili ga oslobađa na vlasničkoj jezgri.

`SlotKey` se sastoji od `idx` i `r#gen`; `encode` / `decode` pretvaraju između 64-bitne riječi i ključa. `CompleteAction` je `None`, `Wake` i `ReleaseSlot`.

### Stranična ploča

`PagedSlab` sa 4 KB stranica upravlja s 64 slota u tijeku; `SLOT_PER_PAGE` je broj slotova po stranici, `Page` je tip rasporeda stranice, a tvrdnja u vrijeme prevođenja iznosi 4096 bajtova i poravnanje 4096.

- `new` / `with_min_keep_page`: stvara tablicu i postavlja najmanji broj stranica koji se zadržava.
- `alloc` / `free`: dodjeljuje učitani slot i vraća ključ, ili oslobađa prema ključu; slotovi kojima je generacija iscrpljena umirovljuju se i više se ne vraćaju u bitmapu slobodnih.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: prema ključu dobavlja sirovi pokazivač, dijeljeni ili isključivi prikaz; zastario ključ vraća `None`.
- `reclaim_idle`: prima monotoni sat u nanosekundama, prema EWMA cilju oslobađa posve prazne stranice i vraća broj stranica.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: broj aktivnih slotova, broj aktivnih stranica, zauzeti bajtovi i početna generacija novih stranica.

### Tablica spremnosti

`ReadyTable` pohranjuje stanje deskriptora u segmentima od 64 slota; `READY_PER_SEG` je broj slotova po segmentu.

- `new` / `with_min_keep_seg`: stvara tablicu i postavlja najmanji broj segmenata koji se zadržava.
- `register` / `unregister`: registrira deskriptor i vraća `ReadyKey`, ili odjavljuje prema ključu i pomiče generaciju; nedavno oslobođeni slotovi isporučuju se prvi, a inače se uzima najniži slobodni slot.
- `mark_ready`: spaja bitove spremnosti i napojnicu o broju čitljivih bajtova, vraća budilice probuđene na stranama čitanja i pisanja.
- `take_rd_hint` / `peek_rd_hint`: uzima ili čita napojnicu o broju čitljivih bajtova; zastario ključ vraća `None`.
- `poll_read` / `poll_write`: ako je već spremno, vraća predmemoriranu masku; inače registrira trenutačnu budilicu i vraća `Pending`; zastario ključ vraća `Ready(None)`.
- `clear_ready`: uklanja navedeni bit spremnosti; pri čišćenju bita čitljivosti istodobno odbacuje napojnicu o bajtovima.
- `reclaim_idle`: oslobađa posve prazne segmente i vraća broj segmenata; segmenti s umirovljenim slotovima zadržavaju se.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: sirovi pokazivač i aktivne statistike.

`ReadyMask` je zatvoreni skup od 4 bita (pohranjen kao `u8`); `EMPTY`, `READ`, `WRITE`, `EOF` i `ERR` fiksni su bitovi; `from_raw` odbacuje nepoznate bitove, a `raw`, `is_empty`, `has`, `has_any`, `union` i `without` pružaju bitne operacije; dodatno implementira `BitOr`, `BitOrAssign` i `BitAnd`.

`ReadyKey` se sastoji od `idx` i `r#gen`; `encode` / `decode` pretvaraju između 64-bitne riječi i ključa. Generacija ne prelazi `GEN_MAX` (2³¹ − 1); slot koji dosegne vrh umirovljuje se i više se ne isporučuje. `ReadySlot` nudi `new`, `r#gen`, `rd_hint` i `ready_mask`.
