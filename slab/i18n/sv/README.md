# hio_slab

hio-runtidens minnescirkundande grundlaggande lager, som tillhandahåller en invasiv väntkedja, sidhanterade pågående platser, kantbackend-delade beredskapsnycklar samt signalprenumerationsslot-tabell för en enkel kärnans händelseloop.

Slutförande systemanrop behåller bufferten och plattformsstrukturen ända fram till retur, men uppgiften kan avbrytas redan innan dess. Schemaläggaren måste dessutom tömma väckare i FIFO-ordning och lämna kant-händelser, som kärnan endast rapporterar en gång, kvar på användarsidan. Dessa strukturer tillhör endast en kärna och delas inte mellan trådar.

## Prestandautvärdering

${ ./bench.md }

## Huvudfunktioner

- Intrusiv väntkedja: `LinkNode` upptar 16 byte och lokaliseras av framåt-/bakåtpekare och en fast offset; listan äger inga element, `DrainGuard` använder en sentinel för att åstadkomma en reentrant-säker FIFO-tömning, och återanrop kan fortsätta att köas efter sentineln.
- Pågående slot: `InFlightSlot` är exakt 64 byte, `SlotCtx` ligger vid offset 0, och plattformens överlagringsstruktur kan ge slotadressen direkt till kärnan.
- Orphan-payload: Vid avbokning lagras payloads med storlek upp till 24 byte och justering upp till 8 byte inline; övriga payloads boxas. Båda frigörs först när completion anländer, och destruktion sker fortfarande på ägarkärnan.
- Sidblock: varje sida är 4 KB och rymmer 64 platser; `hio_trait::BitDir` inlinear den första bitmappsordet och använder en `trailing_zeros`-anrop vardera för att hitta lediga sidor och lediga platser.
- Adaptiv återvinning: `PagedSlab::reclaim_idle` använder `hio_trait::EwmaWatermark` för att uppskatta antalet aktiva platser och frigör endast sidor vars mask är helt satt.
- Förhindra ABA: vid återvinning av sidor skubbas `gen_floor` fram enligt omvindsregeln; nya sidor börjar från uppdaterad generation, och sena fullföljanden träffar aldrig återanvända fält.
- Generationsbaserad tät fälttabell: `GenSlab<T>` lagrar värden tätt via `entry_li`; lediga indexer länkas som en kedja i de tomma fälten själva. Vid `u64`-last upptar varje fält bara 16 byte; nyckelbaserad uppslagning i O(1). `iter` / `iter_mut` itererar med nycklar; vid max generation omvinds till 1 och fälten är alltid återanvändbara. `reset` / `drain` bevarar en oberoende nästa generation per index; gamla nycklar blir ogiltiga vid återkapning.
- Platt fälttabell: `Slab<T>` adresserar med `u32`-index, värden lagras kontinuerligt, lediga indexer länkas i de tomma fälten själva, och insättning återanvänder det närmaste hålet; handtaget bär ingen generation och lämnas åt en ägare som redan skyddas av referensräkning, ingen allokering i jämvikt.
- Svag hooktabell: `WeakHookList<T>` uppgraderar svaga hooks till återanvända starka handtagsbuffertar, ingen allokering i jämviktsrundor; `take_live` / `give_back` låter callbacker exekveras utanför lånet, och `has_reclaim` låter loopen över lediga resurser avgöra om den fortfarande behöver väcka.
- Buffertåterställningsvakt: `RawGuard` och de typade vakterna ligger i `hio_trait` och bygger om token vid destruction eller explicit återställning; fälttabellen i sig är oberoende av buffertavtalets implementation.
- Utsett arbetskö: `DeferQueue<O, T>` lagrar kärnlokala väntande poster i en `RefCell`; om handtaget destrueras medan loopen är lånat, köas frigöringsarbetet till nästa omgång; töjning plockar först ut hela kön, och callbacker kan återinträda i kön.
- Redonckel: `ReadyKey` packar fältindex och generation i ett 64-bitars ord; `encode` / `decode` är det delade ABI:t för epolls `udata`, kqueues `udata` och fullföljandencklar; `GEN_MAX` och `READY_PER_SEG` fastställer generationsgränsen och fältantalet per segment.
- Signalfälttabell: `SignalTable` återanvänder fält med 8-bytes `ReadyKey`, underhåller kärnlokala arm-täna per signaltyp, och cachar väntande signaler, fel och väckare; frigörning kräver bara en uppslagning.
- Portabel grund: kompilerad med `#![no_std]` + `alloc`, introducerar ingen lås, atom eller tvärkärnig delad typ utanför `hio_trait`; endast Unix och Windows använder plattformsspecifik allokering och virtminnescommit, andra OS-mål faller tillbaka på global allokator.
- Sidat genererad objektfälttabell: `PagedGenSlab<T>` lagrar godtyckliga värden `T` i `[MaybeUninit<T>; 64]`, med 64-bitars okkupationsbitmapp `occ` och hierarkisk bitmapp `hole` (`BitDir`), undviker `Option<T>`-diskriminatorök; `reclaim_idle` delar EWMA-vattenyta med `PagedSlab`, bevarar sidor efter spiklast istället för att omedelbart växla på/av upprepade gånger.
- Kompileringstidslayout: kritiska strukturer låser byte-storlekar och justering med `assert_size!` och `assert_align!`.

## Funktionportar

- `std` (standard): vidarebefordrar endast `hio_trait/std`, värdbyggnadsbeteendet förblir oförändrat.
- Med standardfunktioner avstängda kompileras krateen med `#![no_std]` + `alloc`, kan återanvändas på `target_os = "none"`; plattformsspecifik virtminnescommit degenererar till global allokator.

## Fillayout

- `src/lib.rs`: modulexporter; offentliga typer importeras alla från crate-roten.
- `src/list.rs`: `LinkNode`, `IntrusiveList` och `DrainGuard`.
- `src/slot.rs`: 64-byte `InFlightSlot`, generationsnyckel och orphan-payload-kontext.
- `src/paged.rs`: 4 KB-sidor, tvånivåbitmapp och sidåtervinning.
- `src/paged_gen.rs`: 64 fält `[MaybeUninit<T>; 64]` sidat genererad fälttabell `PagedGenSlab<T>` och `SlabKey`.
- `src/gen_slab.rs`: Genererad tät fälttabell `GenSlab<T>`.
- `src/slab.rs`: Platt fälttabell `Slab<T>` med `u32`-indexadressering.
- `src/defer.rs`: Kärnlokal utsett arbetskö `DeferQueue` och ägaravgörande `DeferOwner`.
- `src/weak_hook.rs`: Svag hooktabell `WeakHookList` och ledigt kapacitetströskel `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` och `READY_PER_SEG`.
- `src/signal.rs`: Signallansfälttabell `SignalTable` och pollningsresultat `SignalPoll`.
- `src/waker.rs`: Enkel-slot-väckare `WakerSlot`, med rent säker `Cell<Option<Waker>>` för att låta stäcknoder ersätta och hämta vakare utanför lånet.
- `src/weak_hook.rs`: `WeakHookList<T>` svag hookregistrering, stöder beskärning, töjning och ledigt kapacitetsåtervinning.
- `examples/slab_basic.rs`: komplett körbart exempel.

## Användning och gränssnitt

```rust
//! Öva `hio_slab` grundkomponenter: invasiv väntkedja och sidat pågående fält.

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

/// Inlinad orfanövergräns för laster över 24 byte, och gör den `!Send` via `Rc`.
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

/// Väntare med inbäddad länknod vid fast offset.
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

// SAFETY: `Waiter` bevarar `node` vid den byte-offseten under hela dess livscykel,
// och varje länkad väntare placeras i ett fast `Box`, rör sig aldrig.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Invasiv kedja: fasta väntare köas från änden, vakten töjer i FIFO-ordning,
  // vid destruction plockas sentinelen ur kedjan.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: Boxade väntare förblir fasta under hela töjningen,
    // och länkas bara en gång in i denna kedja.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: Sentinelen förblir fast under vaktens livtid, initialt olänkad,
  // och kedjan är inte lånad vid vaktens destruction.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: Den utpopade väntaren hålls fortfarande av `waiter_li`, vars livscykel är längre än loopen,
    // och håller den fast.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Pågående fält: oberoende fält demonstrerar `arm`; sidat fälttabell utfärdar genererad-skyddade nycklar,
  // och återvinner helt lediga sidor.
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

  // En övergiven future överlämnar en nyttolast som är större än den inbäddade bufferten. Facket kapslar in den,
  // och frigör den först när kärnans slutförande anländer.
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

Se [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs) för en komplett demonstration.

## Gränssnitt

### Intrusiv länkad lista

`LinkTarget` anger byteoffset `NODE_OFFSET` för den inbäddade `LinkNode`; när ett värde väl har lagts i listan måste det behålla en fast adress, och demonstrationen gör detta med `Box` plus pinning.

`IntrusiveList<T>` äger inte elementen utan skriver bara om nodpekarna.

- `new` / `is_empty`: skapar en tom lista och kontrollerar tomhet.
- `push_back` / `push_front`: lägger in i slutet eller början av listan; anroparen garanterar att målet är fixerat och inte länkat i någon annan lista.
- `peek_front`: Läser målet i början av länken utan att ta bort det.
- `pop_front` / `pop_back`: tar bort från listan och returnerar målet.
- `remove`: tar bort ett angivet mål i konstant tid; returnerar `false` om det inte finns i listan.
- `detach_all`: tar loss hela listan i konstant tid och tömmer den ursprungliga listan.

`DrainGuard::new` hänger en sentinel i listans ände, och `pop_next` returnerar elementen före sentineln i tur och ordning; när vakten destrueras tas sentineln bort. Under tömningen får återanrop endast göra `push_back` eller `remove`; nya element hamnar efter sentineln och förlänger inte den aktuella omgången.

### Pågående slots

`SlotState` är `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` och `OrphanNotif`.

`InFlightSlot` är fast 64 byte; status och orphan-markering packas i samma byte.

- `new`: skapar en ledig slot med angiven generation.
- `arm`: sloten går från ledig till `Submitted` och registrerar operationstyp och aux-markering.
- `register_waker` / `complete` / `complete_notif`: registrerar en waker och tillämpar completion; tvåstegsoperationer går först till `PendingNotif` och väcker först när andra steget är klart.
- `take_result`: efter completion hämtas resultatkod och completion-flagga.
- `abandon`: Överlämnar nyttolasten när en uppgift överges; nyttolaster på högst 24 byte med en justering på högst 8 byte lagras inbäddat, medan resten kapslas in och destrueras först när slutförandet anländer. Returnerar `(kan frigöras omedelbart, pausad väckare)`, där väckaren återlämnas till anroparen för destruering utanför utlåningen.
- `abandon_keep_ctx`: När kärnan fortfarande håller i en kontextöverskrivningsstruktur ändras endast tillståndet, inte nyttolasten; returnerar likaså `(kan frigöras omedelbart, pausad väckare)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: läser status, flaggor och generation.
- `ctx_raw_ptr` / `raw_ctx_ptr`: Hämtar kontextens råa adress; `gen_raw` läser ersättningskoden utan att skapa en referens.

`SlotCtx` är en 32-byte union där offset 0 sammanfaller med fackets adress. Skrivning av nyttolast, destruering och plattformens översiktsvy hanteras alla internt av `InFlightSlot`.

- `is_inline`: Avgör om nyttolasten kan lagras inbäddat.

`SlotKey` består av `idx` och `r#gen`; `encode` / `decode` konverterar mellan 64-bitarsord och nycklar. `CompleteAction` är `None`, `Wake` och `ReleaseSlot`.

### Sidhanterad slab

`PagedSlab` hanterar 64 pågående slots i 4 KB-sidor; `SLOT_PER_PAGE` är antalet slots per sida, `Page` är sidlayouttypen, och kompileringstidsassertioner säkerställer 4096 byte samt 4096-byte-justering.

- `new` / `with_min_keep_page`: skapar tabellen och anger minsta antal sidor som ska behållas.
- `alloc` / `free` / `free_take_waker`: Allokera ett redan lastat fack och returnera en nyckel, eller frigör baserat på nyckel; för avbrottsvägar används `free_take_waker` för att hämta den pausade väckaren, som sedan destrueras utanför utlåningen. Efter frigöring roterar koden framåt, och facket återgår alltid till den lediga bitkartan.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: hämtar råpekare, delad vy eller exklusiv vy via nyckel; en inaktuell nyckel returnerar `None`.
- `reclaim_idle`: tar emot en monoton nanosekundsklocka, frigör helt tomma sidor enligt EWMA-målet och returnerar antalet sidor.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: Antal aktiva fack, antal aktiva sidor och startkoden för nya sidor.

### Sidindelad generationsbaserad facktabell

`PagedGenSlab<T>` hanterar objekt av valfri typ `T` med `[MaybeUninit<T>; 64]` tillsammans med bitkartan `occ`, sidans `Page::drop`-destruktionsvakt och den hierarkiska bitkartan `hole` (`BitDir`), och frigör automatiskt helt tomma sidor vid återvinning på sidnivå.

- `new`: Skapar en tom tabell.
- `insert` / `try_insert_with`: Allokera ett fack och generera en generationsbaserad skyddsnyckel `SlabKey`; den senare stöder bindning av externa resurser till en förinställd nyckel under konstruktion och rullar tillbaka utan läckage vid misslyckande.
- `remove` / `get` / `get_mut`: Verifiera generationen baserat på nyckel och ta sedan bort eller låna värdet; en gammal generationsnyckel returnerar `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: Frigör helt tomma sidor som överskrider det utjämnade behovet enligt EWMA-vattenståndet, och flyttar fram `gen_floor` enligt rotationsregeln för att förhindra ABA; den senare meddelar dessutom anroparen om indexen på de sidor som återlämnats.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: Iterera över aktiva värden samt hämta storlek, kapacitet och antal underliggande sidor.

### Generationsbaserad tät facktabell

`GenSlab<T>` lagrar värden tätt enligt index, medan lediga index länkas samman i de tomma facken; sökningen utför endast en kontroll av kodens övre gräns och en jämförelse av tillståndet.

- `new` / `with_gen` / `with_gen_max`: Skapa en tabell med valfri nedre generationsgräns eller övre rotationsgräns för nya fack; om gränsen inte ligger inom `1..=GEN_MAX`, eller om den nedre gränsen är högre än den övre, utlöses en panic vid anropspunkten; vid anrop med konstanter blir det ett fel vid kompilering.
- `insert` / `remove`: Infoga ett värde och returnera en nyckel, eller hämta värdet baserat på nyckel; om nyckelns kod inte matchar returnerar `remove` `None`.
- `get` / `get_mut` / `contains`: Lös upp till ett aktivt värde baserat på nyckel; både föråldrade nycklar och index utanför tabellen returnerar `None`.
- `iter` / `iter_mut`: Iterera över aktiva värden tillsammans med deras nycklar.
- `len` / `is_empty` / `slot_cnt`: Antal aktiva värden, tomhetskontroll och antal allokerade fack.
- `reset` / `drain`: Rensa och frigör fackarrayen, samtidigt som en oberoende nästa generation registreras för varje index (används vid åtkomst till indexet, och den oförnyade slutdelen bevaras tills indexet förnyas); nycklar som fortfarande var giltiga före återställning blir ogiltiga när deras index förnyas för första gången.

När koden når `GEN_MAX` roterar den tillbaka till 1, så facken kan alltid återanvändas utan att läckas på grund av uttömda generationer.

### Platt facktabell

`Slab<T>` lagrar värden tätt enligt `u32`-index, medan lediga index länkas samman i de tomma facken; handtag innehåller ingen kod, och säker återanvändning garanteras av ägarens egen referensräkning.

- `new`: Skapar en tom tabell.
- `insert` / `remove`: Bind ett värde och returnera ett index, eller hämta värdet baserat på index; ogiltiga index returnerar `None`.
- `get` / `get_mut`: Lös upp till ett aktivt värde baserat på index.
- `clear`: Frigör alla värden och återför facken till den lediga tabellen.
- `len` / `is_empty` / `slot_cnt`: Antal aktiva värden, tomhetskontroll och antal allokerade fack.

### Upskjuten arbetskö

`DeferOwner` avgör till vilken ägare en köpost hör: `Weak<T>` blir ogiltigt när det starka räknetalet når noll, `Rc<T>` är alltid giltigt, och `()` betyder att ägaren inte särskiljs; `is_alive` / `same_owner` används för borttagning och tömning.

`DeferQueue<O, T>` lagrar `(ägare, post)` och speglar icke-tomhetsstatus med `Cell<bool>`, så att tomhetskontrollen inte behöver låna kön.

- `new`: Skapar en tom kö utan allokering.
- `push`: Lägger till en post för en angiven ägare.
- `is_empty` / `len`: Avgör om kön är tom samt antalet poster.
- `retain_other`: Slår bort poster för den angivna ägaren men behåller poster från andra loopar på samma tråd, vilket används vid stängning av loopar.
- `drain_with`: Tar ut hela kön och anropar en callback för varje post som tillhör en giltig ägare; i callbacken kan man anropa `push` igen, och nya poster hamnar i nästa omgång.
- `take_all`: Tar alla poster, inklusive de vars ägare redan har blivit ogiltig.

### Svag krok-tabell

`WeakHookList<T: ?Sized>` registrerar krokar med `Weak`, stöder `Weak<dyn Trait>` och förlänger inte ägarens livslängd; bufferten för starka handtag återanvänds mellan omgångar och frigörs endast när listan är tom och kapaciteten överstiger `IDLE_CAP` (8).

- `new`: Skapar en tom tabell utan allokering.
- `register` / `register_rc`: Registrerar från antingen `Weak<T>` eller `&Rc<T>`.
- `is_empty` / `len`: Antal registrerade poster, inklusive ogiltiga sådana.
- `take_live` / `give_back`: Uppgradera en aktiv krok till en temporär buffert och återlämna den efter att utlåningen avslutats; callbacken kan säkert återinträda i loopen mellan dessa två steg.
- `drain_with`: Utför uppgradering, exekvering och återlämning internt; callbacken får inte återinträda under sin exekvering.
- `has_reclaim` (kräver `T: ReclaimHook`): Anger om någon aktiv krok fortfarande håller återvinningsbart minne, så att tomhetsloopen kan avgöra om ytterligare återvinning ska schemaläggas.
- `has_idle_capacity` / `reclaim_idle`: Rapportera och frigör överflödig buffert enligt `IDLE_CAP`; `has_idle_capacity_with` och `reclaim_idle_with` accepterar ett anpassat tröskelvärde.
- `clear`: Kassera alla krokar och buffertar.

### Redo-nycklar

`ReadyKey` består av `idx` och `r#gen`; `encode` / `decode` konverterar mellan 64-bitars ord och nycklar och utgör den ABI som delas av epolls `udata`, kqueues `udata` och färdigställandenöklar.

- `new`: Paketera fackindex och genereringsnummer.
- `encode` / `decode`: Konvertera mellan `u64` och nycklar, med genereringsnumret i de övre 32 bitarna.
- `GEN_MAX`: Övre gräns för genereringsnummer (2³¹ − 1); vid uppnådd gräns slås numret om till 1 och leveransen fortsätter, utan att facket tas ur drift.
- `READY_PER_SEG`: 64 redo-fack per segment, avsett för backendens egen allokering av fackarrayer.

`SignalTable` lagrar fack för signalprenumerationer; `open` / `release` / `poll_next` / `clear_waker` använder enhetligt 8 bytes `ReadyKey`. `release` utför validering och frigöring vid en enda sökning, medan `poll_next` först levererar cachelagrade signaler, sedan fel, och slutligen registrerar en väckare och returnerar `Pending`.

## Detaljerad prestandautvärdering

${ ./bench/detail.md }
