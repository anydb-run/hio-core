# hio_slab

Die Low-Level-Speicherschicht von hio zur Laufzeit; stellt für den Single-Core-Ereigniszyklus eine invasive Warteschlange, im Paging verwaltete Zwischenslots, für Edge-Backends gemeinsam genutzte Ready-Keys sowie eine Signal-Subscription-Slot-Tabelle bereit.

Ein asynchroner Systemaufruf behält Puffer und Plattformstrukturen bis zur Rückgabe, während die Aufgabe möglicherweise bereits abgebrochen wurde; der Scheduler muss zudem die Wake-up-Handler in FIFO-Reihenfolge leeren und Edge-Ereignisse, die vom Kernel nur einmal gemeldet wurden, auf der Benutzerseite zurückbehalten. All diese Strukturen gehören jeweils nur einem Kern und werden nicht über Threads hinweg geteilt.

## Leistungsbewertung

${ ./bench.md }

## Kernmerkmale

- Intrusive Wartekette: `LinkNode` belegt 16 Byte und wird über Vorwärts-/Rückwärtszeiger sowie einen festen Offset adressiert; die Liste hält keine Elemente, `DrainGuard` realisiert eine reentrysichere FIFO-Leerung per Sentinel – Callbacks können weiterhin nach dem Sentinel einreihen.
- In-Flight-Slot: `InFlightSlot` ist exakt 64 Byte groß, `SlotCtx` liegt bei Offset 0; die Plattform-Overlay-Struktur kann die Slot-Adresse direkt an den Kernel übergeben.
- Orphan-Payload: Bei Abbruch werden Payloads mit einer Größe von maximal 24 Byte und einer Ausrichtung von maximal 8 Byte inline gespeichert, alle übrigen in eine Box verpackt; beide werden erst beim Eintreffen der Completion freigegeben – der Abriss bleibt auf dem Owner-Kern.
- Paging-Blöcke: Jeder Block hat 4 KB und fasst 64 Slots; `hio_trait::BitDir` inlineisiert das erste Bitmap-Wort, und mit jeweils einmaligem `trailing_zeros` werden freie Blöcke und freie Slots ermittelt.
- Adaptive Wiederverwendung: `PagedSlab::reclaim_idle` schätzt die Anzahl aktiver Slots mithilfe von `hio_trait::EwmaWatermark` und gibt nur Blöcke frei, deren Masken vollständig belegt sind.
- ABA-Schutz: Beim Freigeben von Blöcken wird `gen_floor` gemäß der Wraparound-Regel vorangeschoben; neue Blöcke beginnen mit der aktualisierten Generation, sodass verspätete Aufrufe keine wiederverwendeten Slots treffen.
- Generationenbasierte dichte Slot-Tabelle: `GenSlab<T>` speichert Werte mit `entry_li` kompakt; freie Indizes werden als verkettete Liste in die leeren Slots selbst eingefügt. Bei einem `u64`-Payload belegt jeder Slot nur 16 Byte; die Key-Auflösung erfolgt in O(1). `iter` / `iter_mut` ermöglichen die Iteration mit Keys. Nach Erreichen des maximalen Generationswerts wird wieder bei 1 begonnen, sodass Slots dauerhaft wiederverwendet werden können; `reset` / `drain` reservieren für jeden Index eine eigene nächste Generation, und beim Neuaufbau werden alte Keys ungültig.
- Flache Slot-Tabelle: `Slab<T>` adressiert mit `u32`-Indizes und speichert Werte zusammenhängend; freie Indizes werden in die leeren Slots selbst verkettet, und beim Einfügen wird die nächstgelegene Lücke wiederverwendet. Handles enthalten keine Generation und werden an den bereits durch Referenzzählung geschützten Besitzer übergeben; im Normalbetrieb finden keine Allokationen statt.
- Tabelle für schwache Hooks: `WeakHookList<T>` hebt schwache Hooks auf einen wiederverwendeten Puffer für starke Handles hoch, sodass im normalen Betrieb keine Allokationen anfallen; `take_live` / `give_back` ermöglichen die Ausführung von Callbacks außerhalb der Leihdauer, während `has_reclaim` der Leerlaufschleife mitteilt, ob weiterhin Wake-up-Handler ausgelöst werden sollen.
- Schutz für die Pufferwiederherstellung: `RawGuard` und die typisierten Guards befinden sich in `hio_trait` und stellen das Token beim Destruktor oder bei expliziter Wiederherstellung wieder her; die Slot-Tabelle selbst ist nicht von der Implementierung des Puffervertrags abhängig.
- Aufgeschobene Arbeitswarteschlange: `DeferQueue<O, T>` speichert mit `RefCell` die für den eigenen Kern ausstehenden Elemente. Wird ein Handle während der Schleife ausgeliehen und anschließend zerstört, wird die Freigabearbeit in die nächste Runde verschoben; beim Leeren wird die gesamte Warteschlange zunächst entnommen, und Callbacks können rekursiv neue Elemente einreihen.
- Ready-Key: `ReadyKey` packt Slot-Index und Generation in ein 64-Bit-Wort; `encode` / `decode` bilden die gemeinsame ABI für epolls `udata`, kqueues `udata` und Completion-Keys. `GEN_MAX` und `READY_PER_SEG` legen die maximale Generation sowie die Anzahl der Slots pro Segment fest.
- Signal-Slot-Tabelle: `SignalTable` verwendet 8-Byte-`ReadyKey`-Slots zur Wiederverwendung, verwaltet pro Kern die Arm-Zählung nach Signalart und zwischenspeichert auszustellende Signale, Fehler sowie Wake-up-Handler; die Freigabe erfordert nur eine einzige Suche.
- Portabler Unterbau: Das Crate wird mit `#![no_std]` + `alloc` kompiliert und führt außer `hio_trait` keine Locks, atomaren Typen oder kernübergreifenden Shared-Typen ein. Nur Unix und Windows nutzen plattformspezifische Allokation und Virtual-Memory-Committed-Regionen; bei Zielplattformen ohne Betriebssystem wird auf den globalen Allocator zurückgegriffen.
- Generationenbasierte Paging-Slot-Tabelle für Objekte: `PagedGenSlab<T>` speichert beliebige Werte `T` in `[MaybeUninit<T>; 64]`, einem 64-Bit-Belegungsbitmap `occ` und einem hierarchischen Bitmap `hole` (`BitDir`), wodurch der Overhead eines `Option<T>`-Diskriminators entfällt. `reclaim_idle` teilt sich die EWMA-Wassermarke mit `PagedSlab` und behält Blöcke nach Lastspitzen, anstatt sie sofort wiederholt ein- und auszuschalten.
- Layout zur Kompilierzeit: Schlüsselstrukturen sind über `assert_size!` und `assert_align!` in Bytegröße und Ausrichtung fixiert.

## Feature-Gating

- `std` (Standard): Leitet lediglich `hio_trait/std` weiter; das Build-Verhalten des Hosts bleibt unverändert.
- Nach Deaktivierung des Standardfeatures wird das Crate mit `#![no_std]` + `alloc` kompiliert und kann auch auf `target_os = "none"` wiederverwendet werden; die plattformspezifische Virtual-Memory-Committed-Region wird auf den globalen Allocator zurückgestuft.

## Dateistruktur

- `src/lib.rs`: Modulus-Exporte; alle öffentlichen Typen werden aus dem Crate-Wurzelverzeichnis importiert.
- `src/list.rs`: `LinkNode`, `IntrusiveList` und `DrainGuard`.
- `src/slot.rs`: 64-Byte-`InFlightSlot`, Generations-Keys und Orphan-Payload-Kontext.
- `src/paged.rs`: 4-KB-Seiten, zweistufige Bitmap und seitenbasierte Reclaim.
- `src/paged_gen.rs`: Die generationenbasierte Paging-Slot-Tabelle `PagedGenSlab<T>` mit 64 Slots in `[MaybeUninit<T>; 64]` sowie `SlabKey`.
- `src/gen_slab.rs`: Die generationenbasierte dichte Slot-Tabelle `GenSlab<T>`.
- `src/slab.rs`: Die mit `u32`-Indizes adressierte flache Slot-Tabelle `Slab<T>`.
- `src/defer.rs`: Die kernlokale aufgeschobene Arbeitswarteschlange `DeferQueue` sowie der Besitzerprüfer `DeferOwner`.
- `src/weak_hook.rs`: Die Tabelle für schwache Hooks `WeakHookList` sowie der Schwellenwert für freie Kapazität `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` und `READY_PER_SEG`.
- `src/signal.rs`: Die Signal-Subscription-Slot-Tabelle `SignalTable` sowie das Polling-Ergebnis `SignalPoll`.
- `src/waker.rs`: Der Einzel-Slot-Wake-up-Handler `WakerSlot`, der mit einem rein sicheren `Cell<Option<Waker>>` ermöglicht, dass Stapelwarteknoten den Wake-up-Handler außerhalb der Leihdauer austauschen und wiederherstellen.
- `src/weak_hook.rs`: Das Registrierungsschema für schwache Hooks `WeakHookList<T>`, das Entfernen, Leeren und Freigeben ungenutzter Kapazität unterstützt.
- `examples/slab_basic.rs`: Vollständige, lauffähige Demo.

## Verwendung und Schnittstellen

```rust
//! Demonstration der Grundbausteine von `hio_slab`: invasive Warteschlangen und im Paging verwaltete Zwischenslots.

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

/// Obergrenze für inlinete Waisen, deren Payload mehr als 24 Byte umfasst; durch `Rc` wird `!Send` erzwungen.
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

/// Ein Wartender, der an einem festen Offset einen verknüpften Knoten inlineisiert.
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

// SAFETY: `node` behält während der gesamten Lebensdauer von `Waiter` diesen Byte-Offset bei,
// und jeder bereits verknüpfte Wartende befindet sich in einer festen `Box` und wird nicht verschoben.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Invasive Kette: Feste Wartende werden am Ende eingereiht, der Guard leert sie in FIFO-Reihenfolge,
  // und beim Destruktor wird der Sentinel aus der Kette entfernt.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: Die geboxten Wartenden bleiben während des gesamten Leerens fixiert,
    // und werden nur einmal in diese Kette eingefügt.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: Der Sentinel bleibt während der Lebensdauer des Guards fixiert, ist anfangs nicht verknüpft,
  // und die Kette wird beim Destruktor des Guards nicht ausgeliehen.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: Der herausgenommene Wartende wird weiterhin von `waiter_li` gehalten, dessen Lebensdauer länger als die der Schleife ist,
    // wodurch er fixiert bleibt.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Zwischenslots: Ein einzelner Slot demonstriert `arm`; die Paging-Slot-Tabelle gibt mit Generationsschutz versehene Keys aus,
  // und gibt vollständig leere Blöcke frei.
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

  // Eine verworfene Future übergibt eine Nutzlast, die größer als der Inline-Puffer ist. Der Slot kapselt sie,
  // und gibt sie erst frei, wenn der Kernel die Ankunft bestätigt.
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

Eine vollständige Demonstration finden Sie unter [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Schnittstellen

### Intrusive Liste

`LinkTarget` gibt den Byte-Offset `NODE_OFFSET` des eingebetteten `LinkNode` an; ein Wert muss nach der Einreihung eine feste Adresse behalten – in der Demo wird das über `Box` plus Pinning erreicht.

`IntrusiveList<T>` besitzt keine Elemente, sondern verändert ausschließlich Knoten-Zeiger.

- `new` / `is_empty`: Leere Liste erstellen bzw. Leere-Prüfung.
- `push_back` / `push_front`: Am Listenende bzw. am Listenanfang einreihen; der Aufrufer garantiert, dass das Ziel fix ist und nicht in einer anderen Liste verankert.
- `peek_front`: Liest das Ziel am Kopf der Kette, ohne sie zu entfernen.
- `pop_front` / `pop_back`: Element entfernen und zurückgeben.
- `remove`: Bestimmtes Element in konstanter Zeit entfernen; liefert `false`, wenn das Element nicht in der Liste ist.
- `detach_all`: Die gesamte Liste in konstanter Zeit abnehmen; die ursprüngliche Liste wird geleert.

`DrainGuard::new` hängt einen Sentinel ans Listenende; `pop_next` liefert die Elemente vor dem Sentinel nacheinander. Beim Aufräumen des Guards wird der Sentinel entfernt. Während des Drains dürfen Callbacks nur `push_back` oder `remove` aufrufen – neue Elemente landen nach dem Sentinel und verlängern die aktuelle Runde nicht.

### In-Flight-Slots

`SlotState`: `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` und `OrphanNotif`.

`InFlightSlot` ist fest 64 Byte; Status und Orphan-Flag werden in ein Byte gepackt.

- `new`: Erzeugt einen freien Slot mit der angegebenen Generation.
- `arm`: Slot wechselt vom freien Zustand in `Submitted`; Operationstyp und Auxiliary-Flag werden aufgezeichnet.
- `register_waker` / `complete` / `complete_notif`: Waker registrieren, Completion anwenden; bei zweistufigen Operationen wird zuerst `PendingNotif` erreicht, erst die Vollendung des zweiten Schritts löst die Weckung aus.
- `take_result`: Nach der Completion den Result-Code und den Completion-Flag abrufen.
- `abandon`: Übergibt die Nutzlast, wenn eine Aufgabe verworfen wird; Nutzlasten von höchstens 24 Bytes und mit einer Ausrichtung von höchstens 8 Bytes werden inline gespeichert, alle anderen werden gekapselt und erst bei Bestätigung der Ankunft destruiert. Gibt `(kann sofort freigegeben, geparkter Wake-up-Handler)` zurück; der Wake-up-Handler wird dem Aufrufer übergeben, um ihn außerhalb der Leihdauer zu destruktieren.
- `abandon_keep_ctx`: Solange der Kernel die Kontext-Overlay-Struktur noch hält, wird nur der Zustand geändert, nicht die Nutzlast geschrieben; gibt ebenfalls `(kann sofort freigegeben, geparkter Wake-up-Handler)` zurück.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: Status, Flags und Generation abrufen.
- `ctx_raw_ptr` / `raw_ctx_ptr`: Liefert die Rohadresse des Kontexts; `gen_raw` liest den Ersatzcode, ohne eine Referenz zu erzeugen.

`SlotCtx` ist eine 32-Byte-Union, deren Offset 0 mit der Slot-Adresse übereinstimmt. Das Schreiben der Nutzlast, die Destruktion und die Plattform-Overlay-Ansicht werden alle intern durch `InFlightSlot` abgewickelt.

- `is_inline`: Prüft, ob die Nutzlast inline gespeichert werden kann.

`SlotKey` besteht aus `idx` und `r#gen`; `encode` / `decode` wandelt zwischen 64-Bit-Wort und Key um. `CompleteAction`: `None`, `Wake` und `ReleaseSlot`.

### Paged-Slab

`PagedSlab` verwaltet 64 In-Flight-Slots in 4-KB-Seiten; `SLOT_PER_PAGE` gibt die Slot-Anzahl pro Seite an. `Page` ist der Seitenlayout-Typ, per Kompilierzeit-Assertion 4096 Byte groß und 4096-Byte-ausgerichtet.

- `new` / `with_min_keep_page`: Tabelle erzeugen und die Mindestzahl der beizubehaltenden Seiten festlegen.
- `alloc` / `free` / `free_take_waker`: Weist einen bereits geladenen Slot zu und gibt den Schlüssel zurück, oder gibt den Slot anhand des Schlüssels frei; für den Abbruchpfad verwendet man `free_take_waker`, um den geparkten Wake-up-Handler zurückzugewinnen und ihn außerhalb der Leihdauer zu destruieren. Nach der Freigabe wird der Code durch Überlaufen weitergeführt, sodass der Slot stets wieder in die Bitmap der freien Slots zurückkehrt.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: Per Key Raw-Pointer, Shared-View bzw. Exclusive-View beziehen; abgelaufene Keys liefern `None`.
- `reclaim_idle`: Erhält einen monotonen Nanosekunden-Zeitstempel, gibt gemäß EWMA-Ziel vollständig leere Seiten frei und liefert die Anzahl zurück.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: Anzahl der aktiven Slots, Anzahl der aktiven Seiten und Startcode der neuen Seiten.

### Generationsbasierte Objekt-Slot-Tabelle mit Seiteneinteilung

`PagedGenSlab<T>` verwaltet beliebige Objekte `T` mithilfe von `[MaybeUninit<T>; 64]` zusammen mit der Bitmap `occ`, dem Destruktionswächter `Page::drop` und der hierarchischen Bitmap `hole` (`BitDir`). Bei der seitenweisen Bereinigung werden vollständig leere Seiten automatisch freigegeben.

- `new`: Erstellt eine leere Tabelle.
- `insert` / `try_insert_with`: Weist einen Slot zu und erzeugt einen generationsgeschützten Schlüssel `SlabKey`; letztere unterstützt die Bindung externer Ressourcen an einen vorgegebenen Schlüssel während der Konstruktion und führt bei einem Fehler eine rückstandslose Rollback-Aktion durch.
- `remove` / `get` / `get_mut`: Überprüft anhand des Schlüssels die Generation und entfernt oder leiht den Wert; ein Schlüssel mit veralteter Generation liefert `None` zurück.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: Gibt gemäß dem EWMA-Wasserstand vollständig leere Seiten frei, die über den geglätteten Bedarf hinausgehen, und führt `gen_floor` gemäß der Überlaufregel weiter, um ABA zu verhindern; letztere Variante benachrichtigt den Aufrufer zusätzlich über die Indizes der zurückgegebenen Seiten.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: Iteriert über aktive Werte und ermittelt die Größe sowie die Anzahl der zugrunde liegenden Seiten.

### Generationsbasierte dichte Slot-Tabelle

`GenSlab<T>` speichert Werte dicht nach Indizes; freie Indizes werden in die leeren Slots selbst verkettet. Die Suche führt lediglich eine Prüfung der Code-Obergrenze und einen Zustandsvergleich durch.

- `new` / `with_gen` / `with_gen_max`: Erstellt eine Tabelle und erlaubt die Festlegung der unteren Generationsgrenze oder der Überlauf-Obergrenze für neue Slots; liegen die untere oder obere Grenze nicht im Bereich `1..=GEN_MAX` oder ist die untere Grenze höher als die obere, wird am Aufrufort ein Panic ausgelöst; bei Konstantenaufrufen erfolgt die Fehlermeldung bereits zur Kompilierzeit.
- `insert` / `remove`: Fügt einen Rückgabewert samt Schlüssel ein oder holt den Wert anhand des Schlüssels ab; stimmt der Code des Schlüssels nicht überein, liefert `remove` `None` zurück.
- `get` / `get_mut` / `contains`: Löst anhand des Schlüssels einen aktiven Wert auf; abgelaufene Schlüssel sowie Indizes außerhalb der Tabelle liefern `None` zurück.
- `iter` / `iter_mut`: Iteriert mit Schlüsseln über aktive Werte.
- `len` / `is_empty` / `slot_cnt`: Anzahl aktiver Werte, Leerheitsprüfung und Anzahl der zugewiesenen Slots.
- `reset` / `drain`: Leert und gibt das Slot-Array frei; zugleich wird für jeden Index eine unabhängige nächste Generation gespeichert (pro Index abgerufen; der nicht neu aufgebaute Rest bleibt bis zum Neuaufbau dieses Index erhalten). Schlüssel, die vor dem Zurücksetzen noch gültig waren, werden beim ersten Neuaufbau des zugehörigen Index ungültig.

Der Generationszähler springt nach `GEN_MAX` auf 1 zurück; Slots sind stets wiederverwendbar, es entsteht kein Leck durch Generationserschöpfung.

### Flache Slot-Tabelle

`Slab<T>` speichert Werte dicht unter `u32`-Indizes; freie Indizes werden in die leeren Slots selbst eingefädelt; Handles tragen keine Generation, die Wiederverwendungssicherheit wird durch die eigene Referenzzählung des Besitzers gewährleistet.

- `new`: Erzeugt eine leere Tabelle.
- `insert` / `remove`: Bindet einen Wert und liefert den Index zurück bzw. ruft den Wert anhand des Index ab; ein ungültiger Index liefert `None`.
- `get` / `get_mut`: Löst anhand des Index auf einen lebenden Wert auf.
- `clear`: Gibt alle Werte frei und führt die Slots in die Freiliste zurück.
- `len` / `is_empty` / `slot_cnt`: Anzahl aktiver Werte, Leerheitsprüfung und Anzahl der zugewiesenen Slots.

### Warteschlange für aufgeschobene Arbeit

`DeferOwner` bestimmt den Besitzer, zu dem ein Warteschlangeneintrag gehört: `Weak<T>` wird ungültig, sobald der starke Zähler auf null fällt, `Rc<T>` ist stets lebendig, `()` bedeutet besitzerunabhängig; `is_alive` / `same_owner` dienen dem Ausdünnen und Entleeren.

`DeferQueue<O, T>` speichert `(Besitzer, Eintrag)` und spiegelt den Nichtleer-Zustand über `Cell<bool>`; die Leerheitsprüfung borgt die Warteschlange nicht.

- `new`: Erzeugt eine leere Warteschlange ohne Allokation.
- `push`: Hängt einen Eintrag für den angegebenen Besitzer an.
- `is_empty` / `len`: Ob die Warteschlange leer ist, und die tatsächliche Anzahl der Einträge.
- `retain_other`: Verwirft Einträge des angegebenen Besitzers und behält Einträge anderer Schleifen im selben Thread; gedacht für die Verwendung beim Schließen einer Schleife.
- `drain_with`: Entnimmt die Warteschlange als Ganzes und führt für lebende Besitzer eintragsweise eine Callback-Funktion aus; innerhalb der Callback-Funktion kann erneut `push` aufgerufen werden, neue Einträge bleiben für die nächste Runde.
- `take_all`: Entnimmt alle Einträge (einschließlich derer mit bereits ungültigem Besitzer).

### Tabelle für schwache Hooks

`WeakHookList<T: ?Sized>` registriert Hooks über `Weak`, unterstützt `Weak<dyn Trait>` und verlängert die Lebensdauer des Besitzers nicht; der Puffer starker Handles wird über Runden hinweg wiederverwendet und nur freigegeben, wenn die Liste leer ist und die Kapazität `IDLE_CAP` (8) überschreitet.

- `new`: Erzeugt eine leere Tabelle ohne Allokation.
- `register` / `register_rc`: Registrieren jeweils aus `Weak<T>` bzw. `&Rc<T>`.
- `is_empty` / `len`: Anzahl der Registrierungen, einschließlich bereits ungültiger Einträge.
- `take_live` / `give_back`: Hebt lebende Hooks in den temporären Puffer an und gibt sie nach dem Ausleihen zurück; der Callback kann zwischen diesen beiden Schritten sicher erneut in die Schleife eintreten.
- `drain_with`: Führt die Anhebung, Ausführung und Rückgabe intern durch; während des Callbacks ist kein erneutes Eintreten erlaubt.
- `has_reclaim`（erfordert `T: ReclaimHook`）: Gibt an, ob mindestens ein lebender Hook noch wiederverwertbaren Speicher hält, damit die Leerlauf-Schleife entscheiden kann, ob die Wiederverwertung fortgesetzt wird.
- `has_idle_capacity` / `reclaim_idle`: Meldet und gibt überschüssigen Puffer gemäß `IDLE_CAP` frei; `has_idle_capacity_with` und `reclaim_idle_with` akzeptieren einen benutzerdefinierten Schwellenwert.
- `clear`: Verwirft alle Hooks und Puffer.

### Bereitschaftsschlüssel

`ReadyKey` besteht aus `idx` und `r#gen`; `encode` / `decode` konvertieren zwischen einem 64-Bit-Wort und dem Schlüssel und bilden die ABI ab, die von epolls `udata`, kqueues `udata` sowie von Fertigstellungsschlüsseln gemeinsam genutzt wird.

- `new`: Packt den Slot-Index und den Generationscode.
- `encode` / `decode`: Konvertieren zwischen `u64` und dem Schlüssel, wobei der Generationscode in den oberen 32 Bit steht.
- `GEN_MAX`: Obergrenze des Generationscode（2³¹ − 1）; danach wird auf 1 zurückgesetzt und die Zustellung fortgesetzt, der Slot wird nicht außer Dienst gestellt.
- `READY_PER_SEG`: 64 Bereitschaftsslots pro Segment, die vom Backend bei der Zuweisung von Slot-Arrays verwendet werden können.

`SignalTable` speichert die Signal-Abonnement-Slots; `open` / `release` / `poll_next` / `clear_waker` verwenden einheitlich einen 8-Byte-`ReadyKey`; `release` vollendet in einem Suchlauf die Überprüfung und Freigabe; `poll_next` liefert zuerst die zwischengespeicherten Signale aus, dann Fehler, registriert schließlich den Wächter und gibt `Pending` zurück.

## Detaillierte Leistungsbewertung

${ ./bench/detail.md }
