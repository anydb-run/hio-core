[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio – nizek-pomnilniško temeljno slojevo poganjalnika, ki enojedrni dogodkovni zanki zagotovi tri strukture: invazivno čakalno verigo, slotove v teku, upravljenje po straneh, in tabelo za predpomnjenje stanja pripravljenosti opisovalcev.

Predmetni klici sistema do vrnitve držijo odseke pomnilnika in platformske strukture, naloge pa se lahko prej prekličejo; razporejevalec mora izprazniti zbujalce v vrstnem redu FIFO in robovne dogodke, ki jih jedro poroča samo enkrat, ohraniti na strani uporabnika. Vse tri strukture pripadajo samo enemu jedru in se ne delijo med niti.

## Osnovne lastnosti

- Invazivna čakalna veriga: `LinkNode` zasede 16 bajtov, s kazalcema na predhodnika in naslednika ter fiksno odmikom določi lokacijo; veriga ne poseduje elementov, `DrainGuard` z upombo straža omogoča ponovno vstopno varno izpraznjevanje v vrstnem redu FIFO, povratni klici pa lahko še naprej vstavljajo elemente za stražem.
- Sloti v teku: `InFlightSlot` natanko 64 bajtov, `SlotCtx` je na odmiku 0, platformske prekrivajoče strukture lahko naslov slotu neposredno izročijo jedru.
- Sirote obremenitve: ob preklicu obremenitve, katere velikost ne presega 24 bajtov in poravnava ne presega 8 bajtov, se shrani neposredno v slot, ostale pa se zapakirajo; obe se sprostijo šele ob prihodu dokončanja, razgradnja pa ostane na lastniškem jedru.
- Strangasta plošča: vsaka stran 4 KB in vsebuje 64 slotov, dvojni `u64` bitna zemljevid z enojnim klicem `trailing_zeros` najdejo prazno stran oziroma prazen slot.
- Prilagodljivo povrnjanje: `PagedSlab::reclaim_idle` z celoštevilčno EWMA oceni število aktivnih slotov in sprošča samo strani, kjer je bitna maska v celoti nastavljena.
- Preprečevanje ABA: največja koda povrnjene strani dvigne monoton `gen_floor`, nove strani začenjajo z višjo kodo, zamudno dokončanje torej ne trfa ponovno uporabljenega slotu.
- Predpomnilnik pripravljenosti: `ReadySlot` ne presega 48 bajtov, hrani `ReadyMask`, število berljivih bajtov ter zbujalca na obeh straneh branja in pisanja; sproščanje odsekov prav tako zahteva, da so vsi položaji prazni.
- Preživetje z enojno primerjavo: položaj kodno številko nenazadovano shrani v spodnjih 32 bitih 64-bitne besede, najvišji bit služi kot oznaka prostosti; ključi, ki presegajo `GEN_MAX`, se zavrnejo vnaprej, ena primerjava torej zadošča za ugotovitev, ali je slot še živ – prosti sloti, upokojeni sloti in prazni vnosi imenika za noben ključ ne zadenejo, zamudni dogodki in ponarejeni ključi torej ne morejo priti.
- Predpomnilnik zadnjega slotu: zadnji izročeni ali sproščeni položaj skupaj z naslovom in ključem ostane v tabeli; njegova registracija in odjava ne bereta imenika in ne dotikata bitnega zemljevida; ob zapiranju povezave zadene prav tistega predpomnilniškega vrstice, ki je bila ogreta ob sprejemu povezave.
- Brez zunanjih odvisnosti: uporablja samo standardno knjižnico in trditve o postavitvi iz `hio_trait`, ne uvaja zajmov, atomskih tipov ali medjedrnih deljenih tipov.
- Kompilacijsko-obdobje postavitve: ključne strukture so s pomočjo `assert_size!` in `assert_align!` fiksirane na določeno število bajtov in poravnava.

## Postavitev datotek

- `src/lib.rs`: izvoz modula, javni tipi se uvozijo iz korena cratea.
- `src/list.rs`: `LinkNode`, `IntrusiveList` in `DrainGuard`.
- `src/slot.rs`: 64-bajtni `InFlightSlot`, kodni ključi in kontekst sirote obremenitve.
- `src/paged.rs`: 4 KB strani, dvojni bitni zemljevid in sproščanje na ravni strani.
- `src/ready.rs`: pripravljeni slot do 48 bajtov, imenik odsekov in predpomnilnik pripravljenosti.
- `examples/slab_basic.rs`: popolna izvedljiva predstavitvena programska koda.

## Uporaba in vmesnik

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

Celotna predstavitvena programska koda je v [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Vmesnik

### Invazivna veriga

`LinkTarget` določi odmik `NODE_OFFSET` vgrajenega `LinkNode`; vrednost, ko je v verigi, mora ohraniti fiksni naslov – predstavitvena programska koda to doseže z `Box` in pin.

`IntrusiveList<T>` ne poseduje elementov, samo prepiše kazalce v vozlih.

- `new` / `is_empty`: ustvari prazno verigo in preveri praznost.
- `push_back` / `push_front`: vstavi na konec oziroma začetek, klicatelj zagotovi, da je cilj fiksiran in ne vdrži v drugi verigi.
- `peek_front` / `peek_back`: prebere prvi oziroma zadnji cilj, ne izvleče iz verige.
- `pop_front` / `pop_back`: izvleče in vrne cilj.
- `remove`: v konstantnem času odstrani določen cilj, če ni v verigi, vrne `false`.
- `detach_all`: v konstantnem času odtrga celo verigo, prvotna veriga se izprazni.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: straž na koncu verige označi mejo tekačega izpraznjevanja, izloči se samo elementi pred stražem.

`DrainGuard::new` obesi straža na konec verige, `pop_next` zaporedno vrne elemente pred stražem; ob razgradnji straž se odstrani. Med izpraznjevanjem povratni klici smejo le `push_back` ali `remove`, novi elementi padejo za straža in ne podaljšajo te roke.

### Sloti v teku

`SlotState` je `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` in `OrphanNotif`.

`InFlightSlot` fiksiran na 64 bajtov, stanje in sirotska oznaka sta stisnena v isti bajt.

- `new`: ustvari prost slot z določeno kodo.
- `arm`: slot preide iz prostega v `Submitted`, zabeleži vrsto operacije in pomožno oznako.
- `register_waker` / `complete` / `complete_notif`: registracija zbujalca, uporaba dokončanja; dvostopenjska operacija najprej preide v `PendingNotif`, druga stopnja dokončanja zbudi.
- `take_result`: po dokončanju vzame kodno številko rezultata in dokončevalno zastavico.
- `abandon`: ko naloga zavrže obremenitev; obremenitve, katere velikost ne presega 24 bajtov in poravnava ne presega 8 bajtov, se shrani neposredno, ostale se zapakirajo, razgradnja šele ob dokončanju, vrača `true`, če se slot lahko takoj sprosti.
- `abandon_keep_ctx`: ko jedro še drži prekrivajoče strukture konteksta, spremeni samo stanje, ne piše obremenitve.
- `reset_free`: izprazni slot in napreduje kodo; ko so kodne številke izčrpane, poroča, da se slot ne da ponovno uporabiti.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: berje stanje, oznake in kodo.
- `ctx_raw_ptr` / `raw_ctx_ptr`: pridobi neposredni naslov konteksta; `gen_raw` / `is_free_raw` bereta kodo in prostost brez tvorjenja referenc.

`SlotCtx` je 32-bajtunija unija, odmik 0 ustreza naslovu slotu.

- `empty` / `is_inline`: ustvari prazen kontekst, preveri, ali se obremenitev lahko shrani neposredno.
- `raw_ptr`: neposredni 32-bajtni pogled, ki se izroči platformi.
- `store_orphan` / `drop_orphan`: zapiše sirota obremenitev in namesti razgradnjo ali pa sprosti na lastniškem jedru.

`SlotKey` sestavljeno iz `idx` in `r#gen`, `encode` / `decode` pretvarjata med 64-bitno besedo in ključem. `CompleteAction` je `None`, `Wake` in `ReleaseSlot`.

### Strangasta plošča

`PagedSlab` upravlja 64 slotov v teku po straneh 4 KB, `SLOT_PER_PAGE` je število slotov na stran, `Page` je tip postavitve strani, s kompilacijsko trditvijo 4096 bajtov in poravnava 4096.

- `new` / `with_min_keep_page`: ustvari tabelo in določi minimalno število zadržanih strani.
- `alloc` / `free`: dodeli naložen slot in vrne ključ ali sprosti po ključu; sloti z izčrpano kodo se upokojijo in se ne vrnejo več na prosti bitni zemljevid.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: po ključu pridobi neposredni kazalec, skupni pogled ali izključni pogled; pretečen ključ vrne `None`.
- `reclaim_idle`: sprejme monoton nanosekundni ura, po EWMA cilju sprošča popolnoma prazne strani in vrne njihovo število.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: število aktivnih slotov, aktivnih strani, zasedenih bajtov in začetna koda novih strani.

### Tabela pripravljenosti

`ReadyTable` hrani stanje opisovalcev v odsekih po 64 slotov, `READY_PER_SEG` je število slotov na odsek.

- `new` / `with_min_keep_seg`: ustvari tabelo in določi minimalno število zadržanih odsekov.
- `register` / `unregister`: registrira opisovalca in vrne `ReadyKey` ali odjavi po ključu in napreduje kodo; zadnji sproščen položaj se prioritarno izroči, ostali dobijo najnižji prosti slot.
- `mark_ready`: združi pripravljalne bite in namig o berljivih bajtih, vrne zbujalca na obeh straneh branja in pisanja.
- `take_rd_hint` / `peek_rd_hint`: vzame oziroma prebere namig o berljivih bajtih, pretečen ključ vrne `None`.
- `poll_read` / `poll_write`: če je pripravljen, vrne predpomnjen masko, sicer registrira tekočega zbujalca in vrne `Pending`; pretečen ključ vrne `Ready(None)`.
- `clear_ready`: odstrani določene pripravljalne bite; pri čiščenju berljivega bita hkrati odvrže namig o bajtih.
- `reclaim_idle`: sprosti popolnoma prazne odseke in vrne njihovo število, odseki z upokojenimi sloti se ohranijo.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: neposredni kazalec in aktivna statistika.

`ReadyMask` je zaprta 4-bitna množica (shranjena kot `u8`), `EMPTY`, `READ`, `WRITE`, `EOF` in `ERR` so fiksni biti; `from_raw` zavrne neznan biti, `raw`, `is_empty`, `has`, `has_any`, `union` in `without` ponudijo bitne operacije, dodatno so implementirani `BitOr`, `BitOrAssign` in `BitAnd`.

`ReadyKey` sestavljeno iz `idx` in `r#gen`, `encode` / `decode` pretvarjata med 64-bitno besedo in ključem. Koda ne presega `GEN_MAX` (2³¹ − 1), sloti, ki dosegajo vrh, po upokojitvi se ne izročajo več. `ReadySlot` ponuja `new`, `r#gen`, `rd_hint` in `ready_mask`.
