[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Det lågmemor-basislaget i hio-runtime; gjev tre strukturar for enkjernet-hendingssyklus: invasiv ventekjede, sidebasert forvaltning av aktive slotar, og ein tabell som buffrar klarstatus for skildrarar.

Fullføringsbaserte systemsjålvendingar held bufferar og plattformsstrukturar heile tida fram til returnering, medan oppgåven kan bli avbroten først; skedularen må òg tømje vekkarar i FIFO-rekkjefølgje og halde kant-hendingar som kjernen berre rapporterer éin gong på brukarsida. Alle tre strukturane tilhøyre berre éin kjerne og er ikkje delt mellom trådar.

## Kjerneeigenskapar

- Invasiv ventekjede: `LinkNode` tek 16 byte og blir lokalisert via fram- og bak-peikarar samt fast offset; kjeda eigar ikkje elementa, `DrainGuard` brukar ein sentinel for reentrant-sikker FIFO-uttomming, og tilbakekall kan halde med å køye inn etter sentinelen.
- Aktive slotar: `InFlightSlot` er nøyaktig 64 byte, `SlotCtx` ligg ved offset 0, og plattforms dekkjande strukturar kan gje slot-adrressa direkte til kjernen.
- Foreldre-losen: Ved avbrott vert last som ikkje overstiger 24 byte og alignement som ikkje overstiger 8 byte lagd inline; resten vert boksa. Begge delar vert først frigjetne når fullføringa kjem, og destruksjon held på å utførje på eigar-kjernen.
- Sideplate: 4 KB per side, rom for 64 slotar; to-nivå `u64`-bitmap der kvar nivå brukar éin `trailing_zeros` for å finne tom side resp. tom slot.
- Adaptiv gjenvinning: `PagedSlab::reclaim_idle` brukar heiltal-EWMA for å estimere talet aktive slotar og frigjev berre sider med fullt maske.
- ABA-vern: Det høgste generasjonsnummeret på innsamla sider hever den monotone `gen_floor`; nye sider startar med høgare generasjonsnummer, så seint kommande fullføringer treiffar ikkje gjenbrukte slotar.
- Klar-cache: `ReadySlot` overstiger ikkje 48 byte og lagrar `ReadyMask`, talet lesbare byte og vekkarar på både lese- og skrive-sida; segment-gjenvinning krev òg at alle slotar er tomme.
- Einskots-jamføring for liv: Sloten legg generasjonsnummeret ubreidt i dei nedste 32 bitane av eit 64-bits tal, medan høgste biten vert halde som tom-markering; nøklar over `GEN_MAX` vert avvist først, éin jamføring avgjer om sloten lever, tomme slotar, avskilte slotar og tomme katalogposter samsvarer ikkje med nokon nøkkel, og seint kommande hendingar og forfalska nøklar slippast ikkje inn.
- Senaste-slot-cache: Den siste leverte eller frigjetne sloten med adresse og nøkkel blir halde i tabellen; registrering og avregistrering les ikkje katalogen og rører ikkje bitmapen. Ved stenging av forbinding treiffar den nøyaktige cache-linje som vart forvarma ved mottaking av forbinding.
- Ingen eksterne avhengigheiter: Berre standardbiblioteket og `hio_trait` sine layout-assertjonar blir brukt; ingen lås, atomar eller kjerne-delte typar er innførde.
- Kompileringslag: Viktige strukturar har faste byte-storleik og alignement ved hjelp av `assert_size!` og `assert_align!`.

## Filstruktur

- `src/lib.rs`: Modul-eksport; alle offentlege typar blir importerte frå crate-rota.
- `src/list.rs`: `LinkNode`, `IntrusiveList` og `DrainGuard`.
- `src/slot.rs`: 64-byte `InFlightSlot`, generasjonsnøklar og foreldre-losen kontekst.
- `src/paged.rs`: 4 KB-sider, to-nivå bitmap og sidebasert gjenvinning.
- `src/ready.rs`: Klar-slotar innan 48 byte, segmentkatalog og klar-cache.
- `examples/slab_basic.rs`: Fullt køyrbar demonstrasjon.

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

Full demonstrasjon finst i [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Grensesnitt

### Invasiv kjede

`LinkTarget` markerer byte-offseten `NODE_OFFSET` for den innfelt `LinkNode`; verdien må halde ein fast adresse når han først er køyd inn, demonstrasjonen bruker `Box` med pin.

`IntrusiveList<T>` eigar ikkje elementa; han berre endrar nod-peikarane.

- `new` / `is_empty`: Opprett tom kjede og test for tom.
- `push_back` / `push_front`: Køye inn i bak eller front; kallar sikrar at målet er fast og ikkje allereie er køyd i ei annan kjede.
- `peek_front` / `peek_back`: Les første eller siste mål utan å fjerne frå kjeda.
- `pop_front` / `pop_back`: Fjern frå kjeda og returner målet.
- `remove`: Fjern eit bestemt mål på konstant tid; returnerer `false` om det ikkje er køyd inn.
- `detach_all`: Ta heile kjeda på konstant tid; opphavleg kjeda vert tom.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: Sentinelen markerer tømme-grensa for denne runden i enden av kjeda; berre element før sentinelen vert poppa.

`DrainGuard::new` heng på sentinel i kjedens ende, `pop_next` returnerer elementa før sentinelen i rekkjefølgje; når vaktmannen vert destruert, vert sentinelen fjerna. Under tømming kan tilbakekall berre `push_back` eller `remove`; nye element landar etter sentinelen og forlengjer ikkje runden.

### Aktive slotar

`SlotState` er `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` og `OrphanNotif`.

`InFlightSlot` er fast 64 byte; status og foreldre-markering er pakka i same byte.

- `new`: Opprett ein tom slot med gitt generasjonsnummer.
- `arm`: Sloten går frå tom til `Submitted`; registrerer operasjonstype og hjelpe-markering.
- `register_waker` / `complete` / `complete_notif`: Registrer vekkar, apply fullføring; to-fas-operasjonar går først inn i `PendingNotif`, andre fasen fullføringer vekker.
- `take_result`: Etter fullføring henta resultatkode og fullførings-flagg.
- `abandon`: Når oppgåven kastast over, overlever last; last som ikkje overstiger 24 byte og alignement som ikkje overstiger 8 byte vert lagd inline, resten vert boksa; destruksjon skjer først når fullføringa kjem, og `true` i returen viser at sloten kan frigjast med ein gong.
- `abandon_keep_ctx`: Når kjernen fremleis held den dekkjande kontekststrukturen, endrast berre status; last vert ikkje skriven.
- `reset_free`: Tøm sloten og auke generasjonsnummer; når generasjonsnumra er tømde, rapporter at sloten ikkje kan gjenbrukast.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: Les status, markering og generasjonsnummer.
- `ctx_raw_ptr` / `raw_ctx_ptr`: Henta rå adresse for konteksten; `gen_raw` / `is_free_raw` les generasjonsnummer og tom-status utan å lage referansar.

`SlotCtx` er ein 32-byte union; offset 0 samfall med slot-adrressa.

- `empty` / `is_inline`: Opprett tom kontekst og avgjer om last kan lagast inline.
- `raw_ptr`: Rå 32-byte visning gitt til plattforma.
- `store_orphan` / `drop_orphan`: Skriv foreldre-losen og installer destruksjon, eller frigjå på eigar-kjernen.

`SlotKey` består av `idx` og `r#gen`; `encode` / `decode` konverterer mellom 64-bits tal og nøkkel. `CompleteAction` er `None`, `Wake` og `ReleaseSlot`.

### Sideplate

`PagedSlab` forvaltar 64 aktive slotar i 4 KB-sider; `SLOT_PER_PAGE` er tal slotar per side, `Page` er side-layout-typpen, kompileringslag assertert til 4096 byte med alignement 4096.

- `new` / `with_min_keep_page`: Opprett tabellen og set minimum tal sider å halde.
- `alloc` / `free`: Tildel lasta slot og returner nøkkel, eller frigjå etter nøkkel; slotar med uttømte generasjonsnumra vert avskilte og går ikkje attende til tom-bitmapen.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: Henta rå peikar, delt visning eller eksklusiv visning etter nøkkel; utgåtte nøklar returnerer `None`.
- `reclaim_idle`: Mottar monotont nanosekund-klokke, frigjev fullt tomme sider etter EWMA-mål og returner tal sider.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: Tal aktive slotar, tal aktive sider, brukte byte og start for generasjonsnummer på nye sider.

### Klartabell

`ReadyTable` lagrar skildrars status i segment på 64 slotar; `READY_PER_SEG` er tal slotar per segment.

- `new` / `with_min_keep_seg`: Opprett tabellen og set minimum tal segment å halde.
- `register` / `unregister`: Registrer skildrar og returner `ReadyKey`, eller avregistrer etter nøkkel og auke generasjonsnummer; sist frigjette slotar vert prioriterte ved levering, resten tek lågste tom slot.
- `mark_ready`: Samanlegg klar-bitar og lesbare-byte-hint; returner vekkarane som vart vekka på både lese- og skrive-sida.
- `take_rd_hint` / `peek_rd_hint`: Ta med eller les lesbare-byte-hint; utgåtte nøklar returnerer `None`.
- `poll_read` / `poll_write`: Om klar, returner buffra maske; om ikkje, registrer gjeldande vekkar og returner `Pending`; utgått nøkkel returnerer `Ready(None)`.
- `clear_ready`: Fjern angitte klar-bit; ved fjerne lesbar-bit vert byte-hint også kasta.
- `reclaim_idle`: Frigjev fullt tomme segment og returner tal segment; segment som inneheld avskilte slotar vert halde.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: Rå peikar og aktive statistikkar.

`ReadyMask` er ein lukka 4-bits mengd (lagra som `u8`); `EMPTY`, `READ`, `WRITE`, `EOF` og `ERR` er faste bitar. `from_raw` kastar ukjende bitar; `raw`, `is_empty`, `has`, `has_any`, `union` og `without` gjev bitoperasjonar; i tillegg er `BitOr`, `BitOrAssign` og `BitAnd` implementerte.

`ReadyKey` består av `idx` og `r#gen`; `encode` / `decode` konverterer mellom 64-bits tal og nøkkel. Generasjonsnummer overstiger ikkje `GEN_MAX` (2³¹ − 1); når ein slot når taket, vert han avskilt og lever ikkje lenger. `ReadySlot` gjev `new`, `r#gen`, `rd_hint` og `ready_mask`.
