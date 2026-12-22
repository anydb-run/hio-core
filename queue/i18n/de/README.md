# hio_queue

Lock-freie Warteschlangen und prozessübergreifende Shared-Memory-Komponenten der hio-Laufzeitumgebung. Sie bietet begrenzte Ringe, Übergaben mit Kapazität 1, unbeschränkte segmentierte Warteschlangen sowie Ringe und Slabs mit Seitenstruktur auf Shared-Memory-Abbildungen. Die Weckseite stellt Drei-Zustands-Flags, topologiebewusste Backoff, prozessinterne Adresswartung sowie prozessübergreifende futex- und wait-on-address-Treiber bereit.

Die Warteschlangen selbst verwenden ausschließlich atomare Operationen; Parken und Wecken laufen über Plattform-Systemaufrufe, auf Systemen ohne Adresswartungsprimitiv wird auf prozessinterne Bedingungsvariablen-Tabellen zurückgefallen. Prozessinterne Ringe, Einzel-Slot- und segmentierte Warteschlangen sind einheitlich unter der `RawQueue`-Schnittstelle gebündelt, sodass Selektoren und Wartelogik keine konkrete Warteschlangenart unterscheiden müssen.

## Benchmarks

${ ./bench.md }

## Zentrale Merkmale

- Isolierung von Cache-Zeilen: `CachePad` richtet Daten an der Cache-Zeilengröße der Zielarchitektur aus (128 Byte bei x86_64, aarch64, arm64ec und powerpc64). Produzenten- und Konsumentenzeiger liegen in unterschiedlichen Zeilen, wodurch False Sharing vermieden wird.
- Begrenzte Ringpuffer: Die Slot-Arrays von `SpscRing`, `MpscRing` und `MpmcRing` sind entsprechend der logischen Kapazität angelegt. Ticketnummern überspringen in jeder Runde die ungenutzten Positionen am Ende, und Produzenten lesen auf dem Schnellpfad keinen Konsumentenzeiger. `SpscRing` und `LazySpscRing` unterstützen stapelweises Einfügen und Entnehmen, `MpscRing` stapelweises Entnehmen; `LazySpscRing` alloziert vor dem ersten Schreibzugriff keinen Slot-Speicher.
- Übergabe über einen Slot: `OneSpsc` verwendet einen einzelnen Slot und ein atomares Statuswort, `OneMpsc` und `OneMpmc` zwei Slots und Ticketnummern. Die logische Kapazität ist fest auf 1 eingestellt, der Speicher ist inline angeordnet, und es wird kein Heap-Speicher alloziert.
- Segmentierte Warteschlangen: Die Kapazität von `SpscSeg`, `MpscSeg` und `MpmcSeg` ist unbegrenzt; Nachrichten sind in Blöcken organisiert, gelesene Blöcke gehen in den Reservepool; im stationären Zustand wird der Allokator nicht wiederholt aufgerufen.

  Jeder Slot im Block trägt einen `WRITE`-, `READ`- oder `DESTROY`-Zustand; der letzte Leser recycelt den gesamten Block.

  Der Erzeuger sichert sich per CAS eine Ticketnummer; der Erzeuger, der den letzten verfügbaren Slot im Block belegt, installiert den Nachfolgeblock, bevor er den Wert schreibt, sodass der Konsument beim Nachschlagen des Nachfolgeblocks keinen bereits recycelten Block überspringt.

  Die Konsumenten von `MpscSeg` lesen nur veröffentlichte Slots; die Konsumenten von `MpmcSeg` sichern sich zuerst eine Ticketnummer und warten dann, bis der jeweilige Erzeuger den Wert geschrieben hat.

  Die unbeschränkte MPMC bietet zusätzlich eine nach Erzeuger-Thread aufgeteilte Variante `MpmcShardSeg`: Jede Lane ist eine eigenständige segmentierte Warteschlange, die das gesamte Recycling-Protokoll beibehält. Erzeuger und Konsumenten rücken nicht mehr auf dieselbe Ticket-Zeile ein; Konsumenten scannen anhand des `used`-Bitmaps nur die genutzten Lanes.

  Lanes werden bedarfsgesteuert installiert; jede hält nur wenige Reserveblöcke bereit; ungenutzte Lanes allokieren keine Nachrichtenblöcke.
- Aufweck-Flag: `AwakeFlag` verwaltet die drei Zustände `IDLE`, `NOTIFIED` und `AWAKE`. `mark_notified` kehrt direkt zurück, wenn das Ziel bereits wach ist. Ist noch ein Aufwecken eines anderen Aufrufers unterwegs, wird zunächst auf den Abschluss seiner Inanspruchnahme gewartet. Wurde diese zurückgezogen, erfolgt eine erneute Inanspruchnahme mit Systemaufruf. `reset_to_idle` meldet ein mit dem Einschlafen konkurrierendes Aufwecken zurück und verhindert so verlorene Aufweckvorgänge.
- Einheitliches Sleep-Gate: `SleepGate` bündelt den Gate-Zustand, das Cache-Zeilen-Padding und die Paarung von `light_barrier` / `heavy_barrier` zur gemeinsamen Nutzung durch Selektoren, Laufzeitkern und UI-Schleifen. Die Zustände lauten `IDLE`, `ARMED`, `PENDING` und `SIGNALED`: Nach einer Inanspruchnahme verbleibt das Gate zunächst in `PENDING`; nur ein erfolgreiches Aufwecken setzt `SIGNALED`, bei einem Fehlschlag wird zu `ARMED` zurückgekehrt. Wer eine noch nicht abgeschlossene Inanspruchnahme sieht, wartet daher auf deren Abschluss, statt ein nicht zugestelltes Aufwecken als erfolgte Benachrichtigung zu behandeln. Bei einem fehlgeschlagenen Aufwecken zieht `AwakeFlag` das `NOTIFIED`-Bit zurück, damit ein Wiederholungsversuch nicht an der eigenen vorherigen Markierung scheitert.
- Eintausch-Übergabe: `oneshot` veröffentlicht Wert und Wecksignal per einfachem `fetch_or`; die Empfängerseite liest einmal und kann den Wert abholen. Asynchrone Waker werden inline abgelegt, wiederholtes Polling erzeugt keine zusätzlichen Klone; unterstützt werden asynchrones Polling, nichtblockierender Empfang, Abbruch auf der Empfängerseite und drop-basiertes Schließen.
- Backoff und Parken: `Backoff` und `BackoffCfg` arbeiten mit zweistufigen Budgets für Spinning und Yielding. Die Standardwerte werden anhand der Architektur und der Anzahl verfügbarer CPUs gewählt; `set_cfg` kann die globale Konfiguration überschreiben. Das Modul `park` stellt die prozessinternen Operationen `wait`, `wait_timeout`, `wake_one` und `wake_all` sowie `Doorbell` für eine gepaarte asymmetrische Barriere bereit.
- Rohe Warteschlangenschnittstelle: `RawQueue` vereinheitlicht Einfügen, Entnehmen sowie Längen- und Kapazitätsabfragen. `RawSelectQueue` ruft mit `try_select` ein Token ab und verschiebt Elemente mit `read_token`; MPMC-Implementierungen belegen den Slot bereits in der Select-Phase.
- Der Layout-Fingerabdruck des Shared-Memory-Headers wird lokal mit FNV-1a berechnet; gemeinsam genutzte Ringpuffer und Slabs verwenden keine Hash-Bibliothek. `ihash` wird ausschließlich für den Cache der Wartetabelle benannter Semaphore unter Windows verwendet.
- Prozessübergreifendes Warten: `OsSharedPark` implementiert die `SharedPark`-Schnittstelle aus [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs). macOS nutzt `os_sync_wait_on_address`, Linux nutzt `FUTEX_WAIT_BITSET` mit Monotonuhr-Cutoff. `ShmParkTable` und `ShmParkCtx` legen die Wartezähler-Tabellen in die geteilte Abbildung und rechnen Offsets über die Basisadresse der Abbildung um.
- Shared-Memory-Ringpuffer und -Slab: `ShmSpscRing` und `ShmMpscRing` stellen interne Zeiger als Byte-Offsets relativ zur Basisadresse des Mappings dar und können daher in verschiedenen Prozessen an unterschiedlichen virtuellen Adressen angehängt werden. `ShmPagedSlab` ermöglicht Snapshot-Lesevorgänge mithilfe fester Seiten, Bitmaps und eines generationenbasierten Seqlocks.

## Feature-Gating

- `default`: Schaltet `std` und `shm` gleichzeitig ein.
- `std`: Schaltet `hio_trait/std`, `thiserror?/std`, `libc` sowie (nur für Windows-Ziele) `ihash` mit ein. Neu: prozessinterne Adresswartung und Doorbell (`park`, `Doorbell`, `OsSharedPark`), `oneshot`-Eintausch-Übergabe, Umwandlung von `ShmError` in `std::io::Error` sowie CPU-basierte Backoff-Erkennung; die benannte Signalwartungstabelle auf Windows nutzt `ihash`.
- `shm`: Führt `thiserror` ein. Neu: `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` sowie `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Schaltet `std` mit ein. Neu: threadlokale Backoff- und Inflight-Leserzähler (`spin_stat::Stats`, `take` und `record_*`), mit denen Messtools Wartezeiten einzelnen Threads zuordnen können; die Selektor-Zähler befinden sich in `hio_chan::spin_stat`. Standardmäßig deaktiviert; aktiviert kostet jeder Backoff-Schritt einige zusätzliche Instruktionen.

Bei deaktiviertem `std` (`--no-default-features`) wird die gesamte Crate mit `#![no_std]` + `alloc` kompiliert: Prozessinterne Ringe, Einzel-Slot-Warteschlangen, segmentierte Warteschlangen, `Backoff`, `AwakeFlag` sowie `ShmParkTable`/`ShmParkCtx` bleiben verfügbar; die Abgabe-Phase der Backoff-Strategie degeneriert zu `core::hint::spin_loop()`, Barrieren laufen über reine Hardware-`fence`s; `park`, `Doorbell`, `OsSharedPark` und die `std::io::Error`-Umwandlung werden entfernt. Deaktiviert man zusätzlich `shm`, werden Shared-Memory-Ringe, Shared-Memory-Slabs, `ShmError` und die `thiserror`-Abhängigkeit entfernt; der Abhängigkeitsbaum enthält dann weder `std`, `libc` noch `windows-sys`.

## Dateiaufbau

Nur außerhalb per Pfad referenzierte Implementierungen behalten ihre `pub mod`-Deklaration (`backoff`, `barrier`, `park`, `spin_stat`); alle übrigen Module sind privat, öffentliche Elemente werden einheitlich am Crate-Wurzel-Export flach exportiert.

- `src/lib.rs`: Moduldeklarationen, Feature-Gating und öffentliche Exporte.
- `src/raw.rs`: Die Traits `RawQueue` und `RawSelectQueue`.
- `src/pad.rs`: Der an Cache-Zeilen ausgerichtete Wrapper `CachePad`.
- `src/lap.rs`: Ticketnummernberechnung und Slot-Abbildung für begrenzte Ringpuffer.
- `src/heap.rs`: Reduzierte Batch-Größe für Heap-Recycling unter glibc, damit nicht jede Freigabe einen `malloc_trim`-Aufruf auslöst.
- `src/shm_util.rs`: Hilfsfunktionen für Ausrichtung, Layoutberechnung und Grenzprüfung im Shared-Bereich.
- `src/spsc_ring.rs`: Begrenzter SPSC-Ringpuffer und Variante mit verzögerter Allokation.
- `src/mpsc_ring.rs`: Begrenzter MPSC-Ringpuffer.
- `src/mpmc_ring.rs`: Begrenzter MPMC-Ringpuffer.
- `src/turn_ring.rs`: Gemeinsamer Ticket-Ring für `MpscRing` und `MpmcRing`, interner Typ, wird nicht exportiert.
- `src/seg_spare.rs`: Reserveblock-Pool `SparePool` und Blockprotokoll `SpareBlock` für segmentierte Warteschlangen, interner Typ.
- `src/one.rs`: SPSC-, MPSC- und MPMC-Warteschlangen mit Kapazität 1.
- `src/seg_spsc.rs`: Unbegrenzte segmentierte SPSC-Warteschlange.
- `src/seg_mpsc.rs`: Unbegrenzte segmentierte MPSC-Warteschlange mit einer einzigen Ticketkette und globalem FIFO über alle Produzenten hinweg.
- `src/seg_shard.rs`: Gemeinsame Lane-Mechanik für MPSC- und MPMC-Shard-Warteschlangen: Thread-Lane-Cache, lazy Install-Tabellen, Erstinstallation-Wettbewerb, Reserveblock-Recycling, Bitmap-Scanning und Zerstörung (`std`-Feature).
- `src/seg_mpsc_shard.rs`: Die nach Erzeuger-Thread aufgeteilte Variante der unbeschränkten MPSC, pro Lane eine eigenständige `MpscSeg`; innerhalb desselben Threads FIFO, zwischen Threads unsortiert (`std`-Feature).
- `src/seg_mpmc.rs`: Unbegrenzte segmentierte MPMC-Warteschlange mit einer einzigen Ticketkette und globalem FIFO über alle Produzenten hinweg.
- `src/seg_mpmc_shard.rs`: Die nach Erzeuger-Thread aufgeteilte Variante der unbeschränkten MPMC, pro Lane eine eigenständige `MpmcSeg`; Konsumenten scannen alle Lanes; innerhalb desselben Threads FIFO, zwischen Threads unsortiert (`std`-Feature).
- `src/awake.rs`: Dreistufiges Aufweck-Flag.
- `src/sleep_gate.rs`: Das Sleep-Gate `SleepGate` einschließlich des Zustands `PENDING` für noch nicht abgeschlossene Inanspruchnahmen.
- `src/oneshot.rs`: Einmalige Übergabe eines einzelnen Werts mit `OneshotTx`, `OneshotRx` und `oneshot` (`std`-Feature).
- `src/backoff.rs`: Backoff durch Spinning und Yielding.
- `src/park.rs`: Prozessinternes Warten auf Adressen, Aufwecken und Doorbells (`std`-Feature).
- `src/barrier.rs`: Speicherbarrieren an Weckgrenzen, in vier Gruppen unterteilt.
  - Asymmetrische Paarung: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Registriert Linux einen expedited `membarrier`, so bleibt der Hot-Path ohne Hardware-Zaun; Windows verwendet `compiler_fence` plus Cold-Path `FlushProcessWriteBuffers`; `light_barrier_free` meldet, ob die lokale Light-Hälfte hardwarefrei ist, damit der Aufrufende zwischen beiden Protokollen wählen kann.
  - Symmetrisches SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Prüf-Hilfsfunktionen nach RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Park-Zaun: `park_fence`.
- `src/park_shared.rs`: Prozessübergreifender `SharedPark`-Treiber (`std`-Feature) und gemeinsam genutzte Wartetabelle, die auch ohne `std` verfügbar ist.
- `src/shm_ring.rs`: SPSC- und MPSC-Ringpuffer im Shared Memory (`shm`-Feature).
- `src/shm_slab.rs`: Seitenbasierter Shared-Memory-Slab (`shm`-Feature).
- `src/spin_stat.rs`: threadlokale Backoff- und In-Flight-Lesezähler (`spin-stats`-Feature).
- `src/error.rs`: `ShmError` (`shm`-Feature).

## Verwendung und Schnittstellen

Alle In-Process-Ringe, Ein-Slot- und Segment-Queues implementieren `hio_queue::RawQueue`. Die Push- und Pop-Endpunkt-Methoden sind `unsafe`: Der Aufrufende muss garantieren, dass jede Queue nur die zulässige Anzahl an Produzenten und Konsumenten aufweist – SPSC einen Produzenten und einen Konsumenten, MPSC mehrere Produzenten und einen Konsumenten, MPMC beliebig. `len`, `cap`, `is_empty` und `is_full` sind read-only-Cursor, die sicher geteilt werden können. `MultiProducer` und `MultiConsumer` markieren Queues, die mehrere Produzenten oder Konsumenten erlauben; die höhere Schicht begrenzt daraufhin das Klonen von Endpunkt-Handles. `LazySpscRing` implementiert nur `RawQueue`; die übrigen begrenzten Ringe, Ein-Slot-Queues und Segment-Queues implementieren zusätzlich `RawSelectQueue`, um dem Selektor einen Zwei-Phasen-Abholmechanismus zu ermöglichen.

### Begrenzte Ringpuffer

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Dieses Beispiel ist der einzige Produzent und Konsument.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Die vollständig lauffähige Version finden Sie in `examples/queue_basic.rs` (demonstriert sowohl Ein-Slot-Übergabe als auch Segment-Queue).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` und `MpmcRing::new(cap)` erzeugen Warteschlangen mit der logischen Kapazität `cap`.

`SpscRing` und `LazySpscRing` bieten `unsafe push_batch` und `unsafe pop_batch`, `MpscRing` bietet `unsafe pop_batch` (der Aufrufende muss der einzige Konsument sein). `unsafe pop_batch_mapped` von SPSC verschiebt den Konsumenten-Cursor weiter, auch wenn die Mapping-Closure panikiert; bereits abgerufene Slots werden nicht erneut gelesen; die Mapping-Closure darf nicht in denselben Ring zurückrufen. `LazySpscRing` alloziziert das Slot-Array erst vor der ersten Schreibung, `is_allocated` meldet diesen Zustand.

`MpscRing` und `MpmcRing` teilen sich einen internen Ticket-Ring `TurnRing`, lokalisieren Slots anhand der Ticketnummer, publizieren Elemente über `Release`-Slotstempel mit asymmetrischen Zäunen (Light-Zaun auf der Produzentenseite, Heavy-Zaun auf der Parkseite) und koppeln mit dem Idle-Queue-Prüfmechanismus des Selektors; die Konsumentenseite von `MpscRing` schreibt nur eigene Cache-Wörter und führt kein CAS durch.

### Übergabe über einen Slot und segmentierte Warteschlangen

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Dieses Beispiel ist der einzige Produzent und Konsument.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` und `OneMpmc::new()` nehmen keine Kapazität entgegen. Die logische Kapazität ist fest auf 1 eingestellt; Zustand und Slot sind inline in der Struktur abgelegt.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` erstellen unbegrenzte Queues. `push` liefert keinen Fehler zurück, ist aber `unsafe`; der Aufrufende muss der einzige Produzent sein; `try_pop` erfordert ebenfalls den einzigen Konsumenten. `trim_spare` gibt Blöcke aus dem Reserve-Pool frei und liefert deren Anzahl zurück.

### Aufwecken, Backoff und Parken

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sender: Gibt true zurück, wenn das Ziel wach ist; kein Systemaufruf erforderlich. Ist ein ausstehendes Aufwecken noch nicht abgeschlossen, führt er den Systemaufruf selbst aus
let already_awake = flag.mark_notified();
// Zielschleife: Veröffentlicht IDLE und gibt zurück, ob ein konkurrierendes Aufwecken vorliegt
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Die vollständig lauffähige Version finden Sie in `examples/wake_backoff.rs`.

`new` von `AwakeFlag` liefert den Zustand `AWAKE`; `set_awake` löscht ausstehende Benachrichtigungen, und `reset_to_idle` veröffentlicht vor dem Einschlafen `IDLE`. `mark_notified` zeichnet ein Aufwecken auf und meldet, ob diesmal ein Systemaufruf erforderlich ist: Bei einem wachen Ziel wird `true` zurückgegeben. Ist nur das `NOTIFIED`-Bit gesetzt, ist der Aufruf eines anderen Senders noch unterwegs; zunächst wird mit begrenztem Spinning und Yielding auf dessen Abschluss gewartet. Wechselt das Ziel zu `AWAKE`, gilt das Aufwecken als zugestellt. Wurde die Inanspruchnahme zurückgezogen, erfolgt eine erneute Inanspruchnahme und die Rückgabe von `false`; der Aufrufer führt dann den Systemaufruf aus.

`BackoffCfg::new(spin_limit, yield_limit)` legt die Budgets fest. `Backoff::new` verwendet die aktuelle globale Konfiguration, `with_cfg` eine explizite Konfiguration, `with_profile` übernimmt die aus `HardwareProfile` abgeleiteten Spinning- und Yielding-Tiefen, und `for_selector_wait` dient blockierenden Wartevorgängen von Selektoren. `spin`, `snooze` und `yield_now` schreiten in der Sequenz fort, `is_done` meldet erschöpfte Budgets, und `reset` beginnt von Neuem. `set_cfg` überschreibt die prozessweite Konfiguration, `active_cfg` liefert die wirksame Konfiguration.

`wait`, `wait_timeout`, `wake_one` und `wake_all` aus dem Modul `hio_queue::park` arbeiten auf `AtomicU32`. `Doorbell` stellt `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` und `park_until` bereit.

### Rohe Warteschlangenschnittstelle

`RawQueue` definiert `Item` und `IS_BOUNDED` und stellt folgende Methoden bereit:

- `unsafe try_push_ptr`: Verschiebt ein Element von einem Zeiger; bei Erfolg geht der Besitz auf die Warteschlange über.
- `unsafe try_push`, `unsafe try_push_one`: Push per Wert, bei Fehlschlag wird der Originalwert zurückgegeben; der Aufrufende muss ein zulässiger Produzent der Queue sein. `try_push_one` prüft nur einmal: Ein voller Ring schlägt sofort fehl, der Grace-Spinner des blockierenden Sendeseits wird nicht ausgeführt – so können asynchrone Sendungen und `try_send` ihr eigenes Retry-Budget steuern.
- `unsafe try_pop`, `unsafe try_pop_final`: Element poppen; der Auflfende muss ein zulässiger Konsument der Queue sein, Letzterer dient der Nachprüfung in Warte- und Selektionspfaden.
- `len`, `cap`, `is_empty`, `is_full`: Fragen Länge und Kapazität ab; bei unbegrenzten Warteschlangen liefert `cap` `None`.

`RawSelectQueue` ergänzt `Token` und `CLAIM_ON_SELECT` und stellt Folgendes bereit:

- `unsafe try_select`: Versucht, das nächste lesbare Element auszuwählen, und liefert ein Token zurück; bei `CLAIM_ON_SELECT` = true wird gleichzeitig der Slot reserviert.
- `unsafe read_token`: Entfernt das Element anhand des Tokens.
- `unsafe drop_token`: Verwirft ein Token für einen belegten, aber nicht gelesenen Slot; bei `CLAIM_ON_SELECT` gleich `true` muss diese Methode aufgerufen werden.

`CLAIM_ON_SELECT` ist für `MpmcRing`, `OneMpmc`, `MpmcSeg` und `MpmcShardSeg` true, für die übrigen Implementierungen false.

`CachePad<T>` richtet Werte cache-line-übergreifend aus, `CachePad::new` konstruiert, öffentliche Felder tragen den internen Wert direkt.

### Prozessübergreifendes Warten

`OsSharedPark` implementiert `wait_u32`, `wake_one` und `wake_all` von `hio_trait::SharedPark`. macOS löst `os_sync_wait_on_address` über `dlsym` auf, Linux verwendet `FUTEX_WAIT_BITSET` mit monotoner Uhr-Frist, Miri verwendet eine In-Process-Tabelle; andere Systeme geben `Unsupported` zurück. Die In-Process-Tabelle hash-buckett nach Adresse, `wake_one` weckt den gesamten Bucket, andere Warteinstellungen im Bucket prüfen ihre eigenen Werte und parken erneut; konfligierende Adressen verlieren keine Wecksignale.

`ShmParkTable<BUCKET>` ist die Warte-Zählertabelle im Shared-Region-Header und enthält `magic`, `region_hash` und `wait_cnt_li`; `init_in_place(region_hash)` initialisiert sie. Jedes Bucket-Wort legt die rotierende Epoch in die oberen 16 Bits und die Warte-Zählung der aktuellen Epoch in die unteren 16 Bits. Das Cross-Process-Warten auf Windows rotiert 16 benannte Signale anhand von `epoch & 15`; verschiedene Adressen innerhalb desselben Buckets stehlen sich gegenseitig keine Wecksignale.

`ShmParkCtx::new(table, base_addr)` bindet die Warte-Tabelle an die Mapping-Basisadresse des aktuellen Prozesses, `rel_offset` rechnet eine atomare Adresse in einen Offset innerhalb der Mapping um. Auf Windows hält dieser Kontext die geöffneten benannten Signale für Cross-Process-Warten, die beim Destruieren des Kontexts einheitlich per `CloseHandle` geschlossen werden – es existiert keine prozessweite dauerhafte Cacheschicht mehr.

### Shared-Memory-Ringpuffer und seitenbasierte Strukturen

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

Die vollständig lauffähige Version finden Sie in `examples/shm_ring.rs`.

Die gemeinsame Basisadresse von `ShmSpscRing` und `ShmMpscRing` ist mindestens 128 Byte ausgerichtet; `ShmRingHdr`, `ShmProducerLine` und `ShmConsumerLine` liegen an den Offsets 0, 128 und 256. Der Elementtyp beider Ringe erfordert `Copy`; `ShmPagedSlab` erfordert `ShmPlain`, d. h. einen `Copy`-Typ ohne Padding, ohne Zeiger und mit allen Bitmustern gültig – Skalarwerte und Arrays sind bereits implementiert. `usize` und `isize` werden mit gleicher Wortbreite auf beiden Seiten verwendet; bei architektübergreifender Gemeinspeicherung sind feste Breitentypen zu verwenden.

`#[repr(C)]`-Strukturen können bei paddingfreien Feldern den Trait selbst implementieren:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Felder sind eng aneinander ohne Padding, alle Integer-Bitmuster sind gültig.
unsafe impl ShmPlain for Row {}
```

Konstruktion und Anhängen:

- `required_byte_len(cap)` liefert die exakte Anzahl benötigter Bytes.
- `init_in_slice` initialisiert die Struktur innerhalb eines beschreibbaren Slices.
- `unsafe init_raw` initialisiert die Struktur über einen rohen Zeiger auf das Mapping.
- `unsafe attach_raw` und `unsafe attach_shm` hängen die Struktur an ein bereits initialisiertes Mapping an; `attach_shm` nimmt eine `hio_trait::ShmRegion` entgegen.

`ShmSpscRing` stellt `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` und `cap` bereit. `ShmMpscRing` stellt `try_push`, `try_pop`, `len`, `is_empty` und `cap` bereit.

Der SPSC-Ringpuffer isoliert Produzenten- und Konsumentenzustand und eignet sich für einen Ringpuffer pro PID eines Arbeitsprozesses. Der MPSC-Ringpuffer setzt voraus, dass sich die Produzenten gegenseitig vertrauen: Stürzt ein Produzent nach der Inanspruchnahme von `tail`, aber vor der Veröffentlichung von `slot.turn` ab, bleibt der Konsument an diesem unvollständigen Slot stehen.

`ShmPagedSlab<T: ShmPlain>` allokiert Slots in einem fest vorab gemappten Bereich und stellt `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` und `for_each_live` bereit.

Panicked im Closure von `update` stellt den Slot in den vor der Aktualisierung gültigen `TAG_LIVE`-Zustand wieder her; die Last bleibt unverändert und der alte Handle bleibt gültig. Zugesicherte Slots reparieren Bitmap-Bits, die durch ein verspätetes `free` fälschlich gelöscht wurden.

Ein Crash des Schreibers während `alloc` oder `update` lässt den Slot dauerhaft im Schreibzustand: `free`, `update` und `try_read_snapshot` schlagen für ihn stets fehl, und der Slot wird nicht erneut allokiert. Die Crash-Grenze auf der Ring-Seite ist in der Modul-Dokumentation von `src/shm_ring.rs` festgehalten; die Slab-Seite ist dieser Eintrag.

Slot-Zustände werden durch `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` und `TAG_RETIRED` markiert; nach Erreichen von `SHM_GEN_MAX` an Generationen werden Slots dauerhaft in den Ruhestand versetzt. `ShmHandle` packt Seitennummer, Slot-Nummer und Generation und stellt `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` und `from_u64` bereit.

`ShmError` umfasst `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` und `SlabFull`. `ShmSlabHdr` ist der exportierte Slab-Kopf; die Slot-Struktur wird nicht extern exportiert.

## Benchmark-Details

${ ./bench/detail.md }
