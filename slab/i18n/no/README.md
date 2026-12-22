[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio-kjøretidens lavminne-grunnlagssjikt gir en enkjerners hendelsesløkke tre strukturer: en intrusiv vente-kjede, sideadministrerte slot under behandling og en tabell som mellomlagrer klar-tilstanden til deskriptorer.

Fullførelsestype-systemkall holder buffere og plattformstrukturer helt til retur, men oppgaven kan bli kansellert først; planleggeren må også tømme wakere i FIFO-rekkefølge og la kanthendelser som kjernen bare rapporterer én gang, bli værende på brukersiden. Alle tre strukturene tilhører bare én kjerne og deles ikke på tvers av tråder.

## Kjerneegenskaper

- Intrusiv vente-kjede: `LinkNode` opptar 16 byte og posisjoneres av forover-/bakoverpekere og en fast forskyvning; listen eier ikke elementene, og `DrainGuard` bruker en sentinel til å implementere reentrant-sikker FIFO-tømming, slik at tilbakekall kan fortsette å sette i kø etter sentinelen.
- Slot under behandling: `InFlightSlot` er nøyaktig 64 byte, `SlotCtx` ligger ved forskyvning 0, og plattformens overleggsstruktur kan gi slot-adressen direkte til kjernen.
- Orphan-payload: ved kansellering lagres payload med størrelse på høyst 24 byte og justering på høyst 8 byte inline; resten bokses. Begge frigjøres først når fullføringen ankommer, og destruksjonen blir fortsatt på eierkjernen.
- Sidetavle: hver side er 4 KB og rommer 64 slot; to-nivå `u64`-bitkart bruker hver én `trailing_zeros` for å finne ledig side og ledig slot.
- Adaptiv gjenvinning: `PagedSlab::reclaim_idle` estimerer antall aktive slot med heltalls-EWMA og frigjør bare sider der masken er fullsatt.
- ABA-vern: maksimal generasjon for gjenvunnede sider hever den monotone `gen_floor`; nye sider starter ved en høyere generasjon, og en sen fullføring treffer ikke en gjenbrukt slot.
- Klar-cache: `ReadySlot` er høyst 48 byte og lagrer `ReadyMask`, antall lesbare byte og wakere for lese- og skrivesiden; segmentgjenvinning krever på samme måte at alle slot er tomme.
- Levdhet med én sammenligning: slottet legger generasjonen uendret i de lave 32 bitene av et 64-bits ord, med høyeste bit reservert som ledig-markør; nøkler over `GEN_MAX` avvises først, og én sammenligning avgjør om den er levende. Ledige slot, pensjonerte slot og tomme katalogoppføringer matcher ingen nøkkel, og sene hendelser og forfalskede nøkler slipper ikke inn.
- Cache for nylig slot: nylig levert eller frigjort slot blir værende i tabellen sammen med adresse og nøkkel; registrering og avregistrering av det leser ikke katalogen og rører ikke bitkartet; når en forbindelse lukkes, er det nettopp den cache-linjen som ble varmet opp da forbindelsen ble akseptert, som treffes.
- Ingen eksterne avhengigheter: bruker bare standardbiblioteket og layout-påstandene i `hio_trait`, og innfører ikke låser, atomer eller typer som deles mellom kjerner.
- Kompileringstidslayout: `assert_size!` og `assert_align!` fastsetter byte-størrelse og justering for nøkkelstrukturene.

## Filoppsett

- `src/lib.rs`: moduleksport; alle offentlige typer importeres fra crate-roten.
- `src/list.rs`: `LinkNode`, `IntrusiveList` og `DrainGuard`.
- `src/slot.rs`: 64-byte `InFlightSlot`, generasjonsnøkkel og kontekst for orphan-payload.
- `src/paged.rs`: 4 KB-sider, to-nivå bitkart og sidegjenvinning.
- `src/ready.rs`: klar-slot på høyst 48 byte, segmentkatalog og klar-cache.
- `examples/slab_basic.rs`: komplett kjørbar demonstrasjon.

## Bruk og grensesnitt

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

Se [examples/slab_basic.rs](../../examples/slab_basic.rs) for en komplett demonstrasjon.

## Grensesnitt

### Intrusiv liste

`LinkTarget` angir byte-forskyvningen `NODE_OFFSET` for den innebygde `LinkNode`; når en verdi først er lagt i listen, må den ha en stabil adresse; demonstrasjonen oppnår dette med `Box` pluss pin.

`IntrusiveList<T>` eier ikke elementene og skriver bare om nodepekerne.

- `new` / `is_empty`: oppretter en tom liste og sjekker om den er tom.
- `push_back` / `push_front`: legger inn i listen ved halen eller hodet; kalleren garanterer at målet er stabilt og ikke er lenket inn i en annen liste.
- `peek_front` / `peek_back`: leser målet ved hode eller hale uten å ta det ut av listen.
- `pop_front` / `pop_back`: tar ut av listen og returnerer målet.
- `remove`: fjerner et angitt mål i konstant tid; returnerer `false` når det ikke er i listen.
- `detach_all`: tar ut hele listen i konstant tid; den opprinnelige listen tømmes.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: en sentinel ved listenes hale markerer tømmegrensen for denne runden; bare elementer før sentinelen poppes.

`DrainGuard::new` henger en sentinel på listenes hale, og `pop_next` returnerer elementene før sentinelen etter tur; når guard-en destrueres, fjernes sentinelen. Under tømming kan tilbakekall bare bruke `push_back` eller `remove`; nye elementer havner etter sentinelen og forlenger ikke denne runden.

### Slot under behandling

`SlotState` er `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` og `OrphanNotif`.

`InFlightSlot` er fast 64 byte; tilstand og orphan-flagg er pakket i samme byte.

- `new`: oppretter et ledig slot med angitt generasjon.
- `arm`: slottet går fra ledig til `Submitted` og registrerer operasjonstype og hjelpeflagg.
- `register_waker` / `complete` / `complete_notif`: registrerer waker og utfører fullføring; en totrinns-operasjon går først til `PendingNotif`, og vekking skjer først når andre trinn er fullført.
- `take_result`: etter fullføring hentes resultatkode og fullføringsflagg.
- `abandon`: når en oppgave forkastes, overlates payloaden; payload med størrelse på høyst 24 byte og justering på høyst 8 byte lagres inline, resten bokses; den destrueres først når fullføringen ankommer; retur `true` betyr at slottet kan frigjøres umiddelbart.
- `abandon_keep_ctx`: når kjernen fortsatt holder en kontekstoverleggsstruktur, endres bare tilstanden, og payloaden skrives ikke.
- `reset_free`: tømmer slottet og øker generasjonen; når generasjonen er uttømt, rapporteres at det ikke kan gjenbrukes.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: leser tilstand, flagg og generasjon.
- `ctx_raw_ptr` / `raw_ctx_ptr`: henter kontekstens rå adresse; `gen_raw` / `is_free_raw` leser generasjon og ledig-tilstand uten å danne referanser.

`SlotCtx` er en 32-byte union; ved forskyvning 0 faller den sammen med slot-adressen.

- `empty` / `is_inline`: oppretter en tom kontekst og avgjør om payloaden kan lagres inline.
- `raw_ptr`: en rå 32-byte visning som gis til plattformen.
- `store_orphan` / `drop_orphan`: skriver orphan-payload og installerer destructor, eller frigjør på eierkjernen.

`SlotKey` består av `idx` og `r#gen`; `encode` / `decode` konverterer mellom 64-bit-ord og nøkkel. `CompleteAction` er `None`, `Wake` og `ReleaseSlot`.

### Sidetavle

`PagedSlab` administrerer 64 slot under behandling med 4 KB-sider; `SLOT_PER_PAGE` er antall slot per side, `Page` er side-layouttypen og kompileringstidsassertes til 4096 byte og justering 4096.

- `new` / `with_min_keep_page`: oppretter tabellen og angir minimum antall sider som skal beholdes.
- `alloc` / `free`: tildeler et allerede lastet slot og returnerer en nøkkel, eller frigjør etter nøkkel; slot med uttømt generasjon pensjoneres og går ikke tilbake til det ledige bitkartet.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: henter rå peker, delt visning eller eksklusiv visning etter nøkkel; utdatert nøkkel returnerer `None`.
- `reclaim_idle`: mottar monotonisk nanosekundklokke, frigjør helt tomme sider i henhold til EWMA-målet og returnerer antall sider.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: antall aktive slot, antall aktive sider, okkuperte byte og startgenerasjon for nye sider.

### Klar-tabell

`ReadyTable` lagrer deskriptortilstand i segmenter med 64 slot; `READY_PER_SEG` er antall slot per segment.

- `new` / `with_min_keep_seg`: oppretter tabellen og angir minimum antall segmenter som skal beholdes.
- `register` / `unregister`: registrerer en deskriptor og returnerer `ReadyKey`, eller avregistrerer etter nøkkel og øker generasjonen; nylig frigjorte slot leveres først, ellers brukes det laveste ledige slottet.
- `mark_ready`: slår sammen klar-biter og hint om lesbare byte, og returnerer wakerne som ble vekket på lese- og skrivesiden.
- `take_rd_hint` / `peek_rd_hint`: tar eller leser hintet om lesbare byte; utdatert nøkkel returnerer `None`.
- `poll_read` / `poll_write`: hvis allerede klart, returneres den cachede masken; ellers registreres gjeldende waker og `Pending` returneres; utdatert nøkkel returnerer `Ready(None)`.
- `clear_ready`: fjerner angitte klar-biter; når lesbar-biten fjernes, forkastes også byte-hintet.
- `reclaim_idle`: frigjør helt tomme segmenter og returnerer antall segmenter; segmenter som inneholder pensjonerte slot, beholdes.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: rå peker og aktive statistikker.

`ReadyMask` er et lukket 4-bits sett (lagret som `u8`), der `EMPTY`, `READ`, `WRITE`, `EOF` og `ERR` er faste biter; `from_raw` forkaster ukjente biter, `raw`, `is_empty`, `has`, `has_any`, `union` og `without` tilbyr bitoperasjoner, og i tillegg implementeres `BitOr`, `BitOrAssign` og `BitAnd`.

`ReadyKey` består av `idx` og `r#gen`; `encode` / `decode` konverterer mellom 64-bit-ord og nøkkel. Generasjonen er høyst `GEN_MAX` (2³¹ − 1); slot som når taket, pensjoneres og leveres ikke lenger. `ReadySlot` tilbyr `new`, `r#gen`, `rd_hint` og `ready_mask`.
