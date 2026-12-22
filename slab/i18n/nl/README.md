[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

De basislaag voor lage geheugengebruik van de hio-runtime, die voor een eenkernige eventlus drie structuren levert: een intrusieve wachtketen, op paginering beheerde in-vlug-slots en een tabel die de ready-status van descriptoren cached.

Systemcalls die voltooiingsmeldingen retourneren, houden het buffer en de platformstructuur vast totdat ze terugkeren, terwijl een taak echter vóór de retournering kan worden geannuleerd; de scheduler moet ook wakkermakers in FIFO-volgorde uitwissen en kantenevents die de kernel slechts één keer rapporteert, aan de gebruikerszijde behouden. Alle drie structuren zijn uitsluitend eigendom van één kern en worden niet over threads gedeeld.

## Kernkenmerken

- Intrusieve wachtketen: `LinkNode` beslaat 16 bytes, gelokaliseerd door voor- en achterpointers en een vaste offset; de lijst houdt de elementen niet vast, `DrainGuard` gebruikt een wachtpost voor het herinvoer-safe FIFO-uitwissen, waarna callbacks achter de wachtpost kunnen blijven inqueuen.
- In-vlug-slot: `InFlightSlot` is precies 64 bytes, `SlotCtx` ligt bij offset 0, de platformoverlaystructuur kan het slotadres direct aan de kernel overhandigen.
- Weespayload: bij annulering wordt een payload met een grootte van maximaal 24 bytes en een alignering van maximaal 8 bytes inline opgeslagen, de overige payloads worden geboxed; beide worden pas vrijgegeven wanneer de voltooiing aankomt, destructie blijft op de eigenaarskern.
- Pagineringsbord: per pagina 4KB, welke 64 slots bevat, gebruiken twee `u64`-bitmappen elk eenmaal `trailing_zeros` om een lege pagina en een leeg slot te vinden.
- Adaptief reclaim: `PagedSlab::reclaim_idle` gebruikt een integer-EWMA om het aantal actieve slots te schatten en vrijgeeft alleen pagina's waarvan het masker volledig vol is.
- Anti-ABA: het maximale generation-nummer van teruggeverzamelde pagina's verhoogt het monotone `gen_floor`, nieuwe pagina's beginnen met een hoger generation-nummer, late voltooiingen treffen geen hergebruikte slot.
- Ready-cache: `ReadySlot` is niet groter dan 48 bytes, behoudt `ReadyMask`, het aantal leesbare bytes en de wakkermakers voor zowel de lees- als de schrijfkant; segment-reclaim vereist eveneens dat de slots volledig leeg zijn.
- Levenscontrole met een enkele vergelijking: een slot plaatst het generation-nummer ongewijzigd in de 32 laagste bits van een 64-bits woord, de hoogste bit blijft vrij als leegmarkering; sleutels die `GEN_MAX` overschrijden, worden vooraf afgewezen, één vergelijking is voldoende om te bepalen of het in leven is, lege slots, gepensioneerde slots en lege directory-items komen met geen enkele sleutel overeen, late events en vervalste sleutels komen niet binnen.
- Cache voor de meest recente slot: het meest recent geleverd of vrijgegeven slot blijft in de tabel, samen met adres en sleutel, zijn registratie en deregistratie lezen de directory niet en raken de bitmap niet; bij het sluiten van een verbinding wordt precies de cachelijn geraakt die bij het accepteren van de verbinding was voorverwarmd.
- Geen externe afhankelijkheden: gebruikt alleen de standaardbibliotheek en de lay-outasserties van `hio_trait`, introduceert geen locks, atomen of door kernen gedeelde types.
- Lay-out op compileertijd: kritieke structuren worden door `assert_size!` en `assert_align!` vastgelegd in bytegrootte en alignering.

## Filelay-out

- `src/lib.rs`: module-export, alle publieke types worden van de crate-root geïmporteerd.
- `src/list.rs`: `LinkNode`, `IntrusiveList` en `DrainGuard`.
- `src/slot.rs`: 64-byte `InFlightSlot`, generation-nummersleutel en orphan-payloadcontext.
- `src/paged.rs`: 4KB-pagina's, tweelaagse bitmappen en pagina-niveaureclaim.
- `src/ready.rs`: ready-slots van maximaal 48 bytes, segmentdirectory en ready-cache.
- `examples/slab_basic.rs`: volledige, uitvoerbare demonstratie.

## Gebruik en interface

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

Een volledige demonstratie vindt je bij [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Interface

### Intrusieve lijst

`LinkTarget` geeft de byte-offset `NODE_OFFSET` van de ingesloten `LinkNode` aan; zodra een waarde in de lijst is ingevoegd, moet het een vaste adres behouden, de demonstratie achieveert dit met `Box` en pin.

`IntrusiveList<T>` bezit de elementen niet, alleen de knooppuntpointers worden gewijzigd.

- `new` / `is_empty`: maak een lege lijst en controleer of deze leeg is.
- `push_back` / `push_front`: invoeg in de achterkant of voorkant, de roeper garandeert dat het doel vast is en niet in een andere lijst is ingevoegd.
- `peek_front` / `peek_back`: lees het eerste en laatste doel zonder uit de lijst te halen.
- `pop_front` / `pop_back`: haal uit de lijst en retourneer het doel.
- `remove`: verwijder het opgegeven doel in constante tijd, retourneert `false` indien niet in de lijst.
- `detach_all`: haal de hele lijst in constante tijd weg, de oorspronkelijke lijst wordt leeg.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: de wachtpost markeert aan de achterkant van de lijst de grens van deze uitwisronde, en haal alleen elementen vóór de wachtpost weg.

`DrainGuard::new` plaatst een wachtpost aan de achterkant van de lijst, `pop_next` retourneert achtereenvolgens de elementen vóór de wachtpost; bij destructie van de guard wordt de wachtpost verwijderd. Tijdens het uitwissen kunnen callbacks alleen `push_back` of `remove`, nieuwe elementen vallen achter de wachtpost en verlengen deze ronde niet.

### In-vlug-slots

`SlotState` is `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` en `OrphanNotif`.

`InFlightSlot` is vast 64 bytes, de status en de orphan-marker worden in dezelfde byte samengedrukt.

- `new`: maak een leeg slot met een opgegeven generation-nummer.
- `arm`: het slot gaat van leeg naar `Submitted`, en registreert het operation-type en de aanvullende markering.
- `register_waker` / `complete` / `complete_notif`: registreer de wakkermaker, pas voltooiing toe; tweestapsoperaties gaan eerst naar `PendingNotif`, de tweede stap voltooit en wekt dan weer wakker.
- `take_result`: haal na voltooiing de resultaatcode en de voltooiingsflag.
- `abandon`: overhandig de payload wanneer de taak wordt weggeworpen; payloads met een grootte van maximaal 24 bytes en een alignering van maximaal 8 bytes worden inline opgeslagen, de overige worden geboxed, destructie vindt pas plaats wanneer de voltooiing aankomt, retourneert `true` als het slot direct kan worden vrijgegeven.
- `abandon_keep_ctx`: als de kernel de contextoverlaystructuur nog vasthoudt, wordt alleen de status gewijzigd, de payload wordt niet geschreven.
- `reset_free`: maak het slot leeg en verhoog het generation-nummer; indien het generation-nummer is opgebruikt, wordt niet-herbruikbaar gerapporteerd.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: lees status, markering en generation-nummer.
- `ctx_raw_ptr` / `raw_ctx_ptr`: haal het oorspronkelijke adres van de context; `gen_raw` / `is_free_raw` lezen het generation-nummer en de leegstatus zonder referentie te vormen.

`SlotCtx` is een 32-byte-union, offset 0 komt samen met het slotadres.

- `empty` / `is_inline`: maak een lege context, bepaal of de payload inline kan zijn.
- `raw_ptr`: het oorspronkelijke 32-byte-overzicht dat aan de platform wordt overhandigd.
- `store_orphan` / `drop_orphan`: schrijf de orphan-payload en installeer destructie, of vrijgeef op de eigenaarskern.

`SlotKey` bestaat uit `idx` en `r#gen`, `encode` / `decode` converteren tussen een 64-bits woord en de sleutel. `CompleteAction` is `None`, `Wake` en `ReleaseSlot`.

### Pagineringsbord

`PagedSlab` beheert 64 in-vlug-slots met 4KB-pagina's, `SLOT_PER_PAGE` is het aantal slots per pagina, `Page` is het paginalay-outtype, met een compileertijdassertie van 4096 bytes en een alignering van 4096.

- `new` / `with_min_keep_page`: maak de tabel en stel het minimale aantal behouden pagina's in.
- `alloc` / `free`: alloceer een ingeladen slot en retourneer de sleutel, of vrijgeef op basis van de sleutel; slots waarvan het generation-nummer is opgebruikt, worden gepensioneerd en keren niet terug naar de leegbitmap.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: haal op basis van de sleutel een oorspronkelijk pointer, een gedeeld overzicht of een exclusief overzicht; verlopen sleutels retourneren `None`.
- `reclaim_idle`: ontvang een monotone nanosecondenklok, vrijgeef volledig lege pagina's op EWMA-doel en retourneer het aantal pagina's.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: aantal actieve slots, aantal actieve pagina's, bezette bytes en startpunt van het generation-nummer voor nieuwe pagina's.

### Ready-tabel

`ReadyTable` behoudt de descriptorstatus in segmenten van 64 slots, `READY_PER_SEG` is het aantal slots per segment.

- `new` / `with_min_keep_seg`: maak de tabel en stel het minimale aantal behouden segmenten in.
- `register` / `unregister`: registreer de descriptor en retourneer `ReadyKey`, of dekregistreer op basis van de sleutel en verhoog het generation-nummer; de meest recent vrijgegeven slots worden in de eerste plaats geleverd, de rest neemt het laagste lege slot.
- `mark_ready`: combineer de ready-bit met de hint van leesbare bytes, en retourneer de wakkermakers die aan beide kanten, lezen en schrijven, zijn gewekt.
- `take_rd_hint` / `peek_rd_hint`: neem de hint van leesbare bytes weg of lees deze, verlopen sleutels retourneren `None`.
- `poll_read` / `poll_write`: indien ready, retourneer het gecachede masker, anders registreer de huidige wakkermaker en retourneer `Pending`; verlopen sleutels retourneren `Ready(None)`.
- `clear_ready`: verwijder de opgegeven ready-bit; bij het wissen van de leesbit wordt de bytehint ook weggeworpen.
- `reclaim_idle`: vrijgeef volledig lege segmenten en retourneer het aantal segmenten, segmenten met gepensioneerde slots worden behouden.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: oorspronkelijke pointer en actieve statistieken.

`ReadyMask` is een gesloten 4-bits verzameling (opgeslagen als `u8`), `EMPTY`, `READ`, `WRITE`, `EOF` en `ERR` zijn vaste bits; `from_raw` gooit onbekende bits weg, `raw`, `is_empty`, `has`, `has_any`, `union` en `without` bieden bitoperaties, en implementeert ook `BitOr`, `BitOrAssign` en `BitAnd`.

`ReadyKey` bestaat uit `idx` en `r#gen`, `encode` / `decode` converteren tussen een 64-bits woord en de sleutel. Het generation-nummer mag niet `GEN_MAX` (2³¹ − 1) overschrijden, slots die aan de maximumwaarde zitten, worden na pensionering niet meer geleverd. `ReadySlot` biedt `new`, `r#gen`, `rd_hint` en `ready_mask`.
