[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio-runtimeens lavhukommelsesbasislag tilbyder tre strukturer til en enkeltkernet hændelsesløkke: en intrusiv ventekæde, sideadministrerede in-flight-slots og en tabel, der cacher descriptorers klarhedstilstande.

Fuldførende systemkald holder bufferen og platformsstrukturen, indtil de vender tilbage, men opgaven kan blive annulleret først; planlæggeren skal også tømme vækkere i FIFO-rækkefølge og efterlade kantbegivenheder, som kernen kun rapporterer én gang, på brugersiden. Alle tre strukturer tilhører kun én kerne og deles ikke på tværs af tråde.

## Centrale egenskaber

- Intrusiv ventekæde: `LinkNode` fylder 16 bytes og lokaliseres via for- og bagudpegere og en fast offset; listen ejer ikke elementerne, og `DrainGuard` bruger en sentinel til at implementere en reentrant-sikker FIFO-tømning, hvor callbacks kan fortsætte med at sætte i kø efter sentinelen.
- In-flight-slot: `InFlightSlot` er præcis 64 bytes, `SlotCtx` ligger ved offset 0, og platformens overlejringsstruktur kan give slotadressen direkte til kernen.
- Forældreløs payload: ved annullering gemmes payload på højst 24 bytes med justering på højst 8 bytes inline; øvrig payload bokses; begge frigives først, når fuldførelsen ankommer, og destruktionen forbliver på ejer-kernen.
- Sideopdelt slab: hver side er 4KB og rummer 64 slots; et to-niveau `u64`-bitkort bruger hver én `trailing_zeros` til at finde en ledig side og et ledigt slot.
- Adaptiv genindvinding: `PagedSlab::reclaim_idle` estimerer antallet af aktive slots med en heltals-EWMA og frigør kun sider, hvor masken er helt fyldt.
- ABA-beskyttelse: den største generation for genbrugte sider hæver den monotone `gen_floor`; nye sider starter ved en højere generation, og forsinkede fuldførelser rammer ikke et genbrugt slot.
- Klarhedscache: `ReadySlot` fylder højst 48 bytes og gemmer `ReadyMask`, antal læsbare bytes samt vækkere på både læse- og skrivesiden; segmentgenindvinding kræver ligeledes, at alle slots er tomme.
- Livstjek med én sammenligning: slottet placerer generationen uændret i de lave 32 bit af et 64-bit ord og lader det højeste bit stå tomt som ledig-markering; nøgler over `GEN_MAX` afvises på forhånd, og én sammenligning afgør, om slottet er levende. Ledige slots, pensionerede slots og tomme katalogposter matcher ingen nøgle, så forsinkede hændelser og forfalskede nøgler slipper ikke ind.
- Seneste-slot-cache: det senest udleverede eller frigjorte slot forbliver i tabellen sammen med adresse og nøgle; dets registrering og afregistrering læser ikke kataloget og rører ikke ved bitkortet; når forbindelsen lukkes, rammes præcis den cachelinje, der blev varmet op, da forbindelsen blev accepteret.
- Ingen eksterne afhængigheder: bruger kun standardbiblioteket og `hio_trait`s layout-assertions og indfører ikke låse, atomare eller typer, der deles mellem kerner.
- Kompileringstidslayout: kritiske strukturer får fast byte-størrelse og justering via `assert_size!` og `assert_align!`.

## Filopbygning

- `src/lib.rs`: modul-eksport; alle offentlige typer importeres fra crate-roden.
- `src/list.rs`: `LinkNode`, `IntrusiveList` og `DrainGuard`.
- `src/slot.rs`: 64-byte `InFlightSlot`, generationsnøgle og forældreløs payload-kontekst.
- `src/paged.rs`: 4KB-sider, to-niveau-bitkort og sidegenindvinding.
- `src/ready.rs`: klarhedsslots på højst 48 bytes, segmentkatalog og klarhedscache.
- `examples/slab_basic.rs`: komplet, kørbart eksempel.

## Brug og grænseflade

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

Se det komplette eksempel i [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Grænseflade

### Intrusiv lænket liste

`LinkTarget` angiver byte-offsetten `NODE_OFFSET` for den indlejrede `LinkNode`; når en værdi først er sat i kæden, skal den beholde en fast adresse, og eksemplet opnår dette med `Box` plus pin.

`IntrusiveList<T>` ejer ikke elementerne og ændrer kun nodepegere.

- `new` / `is_empty`: opretter en tom kæde og tester for tomhed.
- `push_back` / `push_front`: sætter i kæde ved halen eller hovedet; kalderen garanterer, at målet er fast, og ikke er kædet ind i en anden kæde.
- `peek_front` / `peek_back`: læser målene i hovedet og halen uden at tage dem af kæden.
- `pop_front` / `pop_back`: tager målene af kæden og returnerer dem.
- `remove`: fjerner et angivet mål i konstant tid; returnerer `false`, hvis det ikke er i kæden.
- `detach_all`: tager hele kæden ud i konstant tid, og den oprindelige kæde tømmes.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinelen markerer ved kædens hale grænsen for denne tømningsrunde, og kun elementer før sentinelen poppes.

`DrainGuard::new` hænger en sentinel på kædens hale, og `pop_next` returnerer elementerne før sentinelen én efter én; når guarden destrueres, fjernes sentinelen. Under tømningen kan callbacks kun `push_back` eller `remove`; nye elementer lander efter sentinelen og forlænger ikke denne runde.

### In-flight-slots

`SlotState` er `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` og `OrphanNotif`.

`InFlightSlot` er fast 64 bytes, og tilstand og forældreløs-markering er pakket i samme byte.

- `new`: opretter et ledigt slot med den angivne generation.
- `arm`: slottet går fra ledig til `Submitted` og registrerer operationstype og hjælpeflag.
- `register_waker` / `complete` / `complete_notif`: registrerer en vækker og anvender fuldførelse; en to-faset operation går først til `PendingNotif` og vækker først ved anden fases fuldførelse.
- `take_result`: efter fuldførelse udtages resultatkode og fuldførelsesflag.
- `abandon`: overdrager payloaden, når opgaven kasseres; payload på højst 24 bytes med justering på højst 8 bytes gemmes inline, resten bokses, og destrueres først, når fuldførelsen ankommer; returnerer `true`, hvis slottet kan frigives med det samme.
- `abandon_keep_ctx`: når kernen stadig holder kontekstoverlejringsstrukturen, ændres kun tilstanden, og payloaden skrives ikke.
- `reset_free`: tømmer slottet og rykker generationen frem; når generationen er opbrugt, rapporteres det, at slottet ikke kan genbruges.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: læser tilstand, flag og generation.
- `ctx_raw_ptr` / `raw_ctx_ptr`: henter kontekstens rå adresse; `gen_raw` / `is_free_raw` læser generation og ledig-tilstand uden at danne referencer.

`SlotCtx` er en 32-byte union, hvis offset 0 falder sammen med slotadressen.

- `empty` / `is_inline`: opretter en tom kontekst og afgør, om payloaden kan være inline.
- `raw_ptr`: den rå 32-byte-visning, der overgives til platformen.
- `store_orphan` / `drop_orphan`: skriver en forældreløs payload og installerer destruktion, eller frigiver på ejer-kernen.

`SlotKey` består af `idx` og `r#gen`, og `encode` / `decode` konverterer mellem 64-bit-ord og nøgle. `CompleteAction` er `None`, `Wake` og `ReleaseSlot`.

### Sideopdelt slab

`PagedSlab` administrerer 64 in-flight-slots i 4KB-sider; `SLOT_PER_PAGE` er antallet af slots pr. side, og `Page` er sidens layouttype, som ved kompileringstid påstås at være 4096 bytes og justeret til 4096.

- `new` / `with_min_keep_page`: opretter tabellen og angiver det mindste antal sider, der skal beholdes.
- `alloc` / `free`: allokerer et indlæst slot og returnerer nøglen, eller frigør efter nøgle; slots med opbrugt generation pensioneres og vender ikke tilbage til det ledige bitkort.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: henter rå pointer, delt visning eller eksklusiv visning efter nøgle; en forældet nøgle returnerer `None`.
- `reclaim_idle`: modtager et monotont nanosekund-ur, frigør helt tomme sider efter EWMA-målet og returnerer antallet af sider.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: antal aktive slots, antal aktive sider, optagne bytes og startgeneration for nye sider.

### Klarhedstabel

`ReadyTable` gemmer descriptorers tilstand i segmenter med 64 slots, og `READY_PER_SEG` er antallet af slots pr. segment.

- `new` / `with_min_keep_seg`: opretter tabellen og angiver det mindste antal segmenter, der skal beholdes.
- `register` / `unregister`: registrerer en descriptor og returnerer en `ReadyKey`, eller afregistrerer efter nøgle og rykker generationen frem; det senest frigjorte slot udleveres først, resten tager det laveste ledige slot.
- `mark_ready`: fletter klarhedsbits og et læsbare-bytes-hint og returnerer de vækkere, der blev vækket på læse- og skrivesiden.
- `take_rd_hint` / `peek_rd_hint`: tager eller læser et læsbare-bytes-hint; en forældet nøgle returnerer `None`.
- `poll_read` / `poll_write`: returnerer den cachede maske, hvis den allerede er klar; ellers registreres den aktuelle vækker, og der returneres `Pending`; en forældet nøgle returnerer `Ready(None)`.
- `clear_ready`: fjerner det angivne klarhedsbit; når det læsbare bit ryddes, kasseres byte-hintet samtidig.
- `reclaim_idle`: frigør helt tomme segmenter og returnerer antallet af segmenter; segmenter, der indeholder pensionerede slots, beholdes.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: rå pointer og aktive statistikker.

`ReadyMask` er et lukket 4-bit-sæt (gemt som `u8`), hvor `EMPTY`, `READ`, `WRITE`, `EOF` og `ERR` er faste bits; `from_raw` kasserer ukendte bits, og `raw`, `is_empty`, `has`, `has_any`, `union` og `without` tilbyder bitoperationer; desuden implementeres `BitOr`, `BitOrAssign` og `BitAnd`.

`ReadyKey` består af `idx` og `r#gen`, og `encode` / `decode` konverterer mellem 64-bit-ord og nøgle. Generationen overskrider ikke `GEN_MAX` (2³¹ − 1), og slots, der når loftet, pensioneres og udleveres ikke længere. `ReadySlot` tilbyder `new`, `r#gen`, `rd_hint` og `ready_mask`.
