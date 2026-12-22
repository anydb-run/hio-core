# hio_chan

Das Kanalmodul von hio: Ein und derselbe lock-freie Warteschlagenkern stellt sowohl blockierende als auch asynchrone Endpunkte bereit.

Die statische Art wird beim Kanalerstellen festgelegt; Endpunkte lassen sich ohne Datenkopieren umschalten. Wartenknoten für Aussetzung und Weckung sind in Futures oder im Stack-Frame des Aufrufers verankert; regulärer Datenversand und -empfang verursacht keine Heap-Alllokationen.

## Performance-Benchmarks

${ ./bench.md }

## Kernmerkmale

- Stack-fixierte Wartenknoten: `SingleWait` ist im Kanal-Kern inline eingebettet, `WaitNode` dient direkt als Feld von `RecvFut` und `SendFut`; asynchrone und blockierende Aussetzung teilen denselben Zustandsautomaten, der Wartepfad verwendet kein Boxen.
- Statische Arten: `spsc`, `mpsc`, `mpmc` legen zur Kompilierungszeit die Warteschlangenimplementierung, den Produktions- und Konsumentengrad sowie das Warten-Register fest; `Single` und `Multi` kennzeichnen, ob Handles klonbar und threadsicher teilbar sind.
- Interoperabilität zwischen blockierenden und asynchronen Endpunkten: Vier Konstruktionskombinationen decken blockierenden, asynchronen und gemischten Datenverkehr ab; `into_async` und `into_blocking` übertragen die Kerneigentümerschaft direkt, ohne Daten zu kopieren.
- Einmaliger Kanal mit atomarem Lese-Schreib-Zyklus: `oneshot` bestimmt die Kernaugabe anhand der jeweiligen Beendigungsflags von Sender und Empfänger; eine abgeschlossene Runde verursacht keine atomaren Operationen auf der Empfängerseite; `OneshotPool` wiederverwendet Kerne, um doppelte Allokationen zu vermeiden.
- Schließungsbroadcast: `NullQueue` trägt keine Nachrichten, sondern sendet lediglich aus, dass alle Sender geschlossen sind; `CloseHandle` ist klonbar – der Empfänger wird geweckt, wenn das letzte Handle freigegeben oder explizit `close` aufgerufen wird.
- Kompakte Wartegruppen: `WaitGroup` bündelt Warten-Bit, Guard-Anzahl und Besitzerzähler in ein einziges 64-Bit-atomares Wort; `guard` und die Guard-Destruktion führen jeweils ein atomares Update aus; `InlineWaitGroup` lässt sich direkt einbetten.
- Routing-Primitiven: `Select` registriert per Bitmaske Ankunftsereignisse für bis zu 64 Kanäle, bei Überschreitung werden nach Bedarf Overflow-Wörter angehängt, unterstützt blockierendes und asynchrones Warten; sind die aktiven Slots desselben Typs, wird der gesamte Rundenablauf innerhalb einer monomorphe Funktion abgewickelt. `TypedSelect` fixiert den Empfängertyp in der Signatur, zur Laufzeit erfolgt dieselbe Round-Robin-Auswahl wie bei `Select`, Typparameter dienen lediglich der Kompilierzeit-Ablehnung inhomogener Empfänger; `Multiplex` entleert isomorphe Kanäle nach pro-Kanal-Gewichten.
- Intra-Thread-Kanäle: `*_local_async` liefert `!Send`-Endpunkte zurück; der Compiler garantiert, dass beide Enden im selben Thread verbleiben – der Kern deaktiviert daraufhin alle zwischenkern-Weckungssperren.
- Die Wahl des Wakeup-Protokolls richtet sich nach Plattform und Kapazität: Beim Konstruieren von Endpunkten für den Threadübergang wird das Protokoll anhand von `barrier::light_barrier_free()` und der Kapazität bestimmt. Linux registriert das beschleunigte `membarrier`; auf Windows nutzen große und unbegrenzte Endpunkte ein asymmetrisches Protokoll mit »null Hardware-Zäune im Hot-Path + ein einziger prozessweiter Refresh auf der Park-Seite«. Kleine Kapazitäten (`cap <= ASYNC_SC_MAX_BOUND`, 256) und übrige Plattformen behalten symmetrisches SC, siehe `shared::async_sc_bounded`.
- Optionale Laufzeitintegration: Mit aktiviertem `rt` werden Intra-Thread-Weckungen ohne atomare Operationen LIFO eingereiht, Timeouts den 4-KB-Zeitgeber-Loop wiederverwendet und ein 1-Hz-Hook räumt freie Blöcke der segmentierten Warteschlange.

## Feature-Gates

- Standard-Build (leere Features): Kanäle, blockierende und asynchrone Endpunkte, Routing, Wait-Groups, Oneshot-Kanäle und Shutdown-Broadcasts
- `rt` (nicht standardmäßig): Führt [hio_exec](https://docs.rs/hio_exec) ein; ergänzt für asynchrone Endpunkte `send_timeout`, `recv_timeout` sowie `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` und das UI-Wakeup-Gate
- `spin-stats` (nicht standardmäßig): Thread-lokale Selektor-Counter (`spin_stat::Stats`, `take` und `record_*`) und leitet `hio_queue/spin-stats` weiter; der Router protokolliert die Slot-Erkundungszahl pro Thread; bei deaktiviertem Standard ist der Counter-Overhead null

Das Modul `rt` selbst ist `pub(crate)` und nicht öffentlich sichtbar; bei Aktivierung wird nur `TrimSpare` über die Crate-Wurzel exportiert, das UI-Wake-Gate über das Modul `ui_wake` und `ChanUiGate`.

Asynchrone Endpunkte hängen nicht von `rt` ab: `send` und `recv` erzeugen box-freie Futures; `send_with_timer` und `recv_with_timer` akzeptieren beliebige Timing-Futures.

## Dateistruktur

- `src/lib.rs`: Moduldeklarationen, Re-Exports von Endpunkt- und Fehlerarten sowie die einheitlichen Traits `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: Fehlerarten für Kanaloperationen und Timeouts.
- `src/block_tx.rs`: Blockierende Sender `Tx`, `MTx` und `WeakTx`.
- `src/block_rx.rs`: Blockierende Empfänger `Rx`, `MRx`, `WeakRx` und Iterator-Ansichten.
- `src/async_tx.rs`: Asynchrone Sender `AsyncTx`, `MAsyncTx` und die box-freie Send-Future `SendFut`.
- `src/async_rx.rs`: Asynchrone Empfänger `AsyncRx`, `MAsyncRx` und die box-freie Empfang-Future `RecvFut`.
- `src/local.rs`: Intra-Thread-Endpunkte `LocalTx`, `LocalRx` sowie `!Send`-Futures `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: Konstruktoren für einen Producer und einen Consumer sowie die Art-Aliase `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: Mehr-Produzent-Ein-Verbraucher-Konstruktoren sowie `Ring`, `One`, `Seg`, `SegFifo`, `Null` als Sorten-Aliasse.
- `src/mpmc.rs`: Mehr-Produzent-Mehr-Verbraucher-Konstruktoren sowie `Ring`, `One`, `Seg`, `SegFifo`, `Null` als Sorten-Aliasse.
- `src/flavor.rs`: Definitionen der statischen Arten `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: `ChanShared`-Kern, der Warteschlange und kalte Referenzzähler in separaten 128-Byte-Cachezeilen isoliert.
- `src/wait/`: Warte-Registry `WaitReg`, blockierender Knoten `BlockNode`, asynchroner Knoten `WaitNode`, der in Futures gepinnt werden kann, sowie das Inline-`SingleWait`.
- `src/wait_multi.rs`: Mehr-Warten-Register `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` und `SelectRx`, einschließlich asynchroner Einstiegspunkte und der Slot-Implementierung.
- `src/typed.rs`: Isomorpher Typ-Hüllentyp `TypedSelect` und `TypedToken` für `Select`, Empfängertyp wird per Typparameter zur Kompilierzeit fixiert.
- `src/sel_state.rs`: Die von `Select` und `Multiplex` geteilte lock-freie Ankommen-Bitmap und der Wartezustand.
- `src/mux.rs`: Gewichtete Batch-Entleerung: `Multiplex`, `Mux` und `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: Einmal-Kanal `OneshotTx`, `OneshotRx` und der Kern-Pool `OneshotPool`.
- `src/null.rs`: Pufferlose Schließungsbroadcast-Warteschlange `NullQueue` und `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` und `WaitGuard`.
- `src/stream.rs`: Timing-Rennum-Hilfen und wiederverwendbarer Polling-Zustand für `AsyncStream` und `AsyncSink`.
- `src/rt.rs`: privates Modul bei aktiviertem Feature `rt`, das `TrimSpare` und Hooks zur Rückgewinnung freier Blöcke bereitstellt; nur `TrimSpare` wird über die Crate-Wurzel exportiert.
- `src/ui_wake.rs`: Das UI-Weck-Gate `ChanUiGate` mit einseitiger Flanke unter dem `rt`-Feature, das den `SleepGate` aus [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) wiederverwendet.
- `src/spin_stat.rs`: Thread-lokales Selektor-Zählmodul unter dem `spin-stats`-Feature (`Stats`, `take` und `record_*`).
- `examples/basic.rs`: Vollständige Demo für blockierendes Routing und den Übergang von blockierend zu asynchron.
- `examples/typed_select.rs`: Demo für blockierendes Routing mit `TypedSelect` auf gleichgearteten Kanälen.
- `examples/mem_audit.rs`: Erfassung des ständigen Arbeitsspeichers eines freien Kanals; meldet Allokationsereignisse in drei Kategorien: nach Konstruktion, nach einer einzelnen Sendung und nach der Entleerung.

## Verwendung und API

Das folgende vollständige Beispiel entspricht `examples/basic.rs`:

```rust
//! Demo: gemischter hio_chan mit blockierenden und asynchronen Endpunkten, Select-Routing und rt-Timeouts.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. Blockierendes MPSC und mehrkanaliges Select über OS-Threads hinweg.
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. Blockierender Producer -> asynchroner hio_exec-Empfänger, 4-KB-Zeitgeber-Loop mit Timeout.
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

Die Demo gibt zwei Zeilen aus: `blocking select received: ["alpha", "beta"]` (Reihenfolge abhängig von der Reihenfolge der beiden Producer-Threads) und `hybrid async value: 42`. Der zweite Abschnitt erfordert das aktivierte `rt`-Feature.

### Konstruktoren

`hio_chan::spsc`, `mpsc`, `mpmc` exportieren jeweils die folgenden Funktionen:

- `bounded_block(cap)`: Begrenzter Ring, blockierender Sender und blockierender Empfänger.
- `bounded_async(cap)`: Begrenzter Ring, asynchroner Sender und asynchroner Empfänger.
- `bounded_block_async(cap)`: Begrenzter Ring, blockierender Sender und asynchroner Empfänger.
- `bounded_async_block(cap)`: Begrenzter Ring, asynchroner Sender und blockierender Empfänger.
- `one_block()`, `one_async()`: Übergabe-Warteschlange mit Kapazität 1.
- `unbounded_block()`, `unbounded_async()`: Unbegrenzte segmentierte Warteschlange.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: Globale FIFO-Variante der unbegrenzten segmentierten Warteschlange (`SegFifo`), die über Ticketnummern die Empfangsreihenfolge für alle Producer sowie nach Threadwechsel der Handles garantiert – der Preis ist eine gemeinsam genutzte Ticketnummer-Cachezeile für alle Producer. Von `mpmc` und `mpsc` bereitgestellt.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: Intra-Thread-Kanäle für `spsc` und `mpsc`, liefern `LocalTx` und `LocalRx` zurück.
- `mpsc` und `mpmc` bieten zusätzlich `null_block()`, `null_async()`: Schließungsbroadcast-Kanal, liefert `CloseHandle` und den Empfänger.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` und `new::<F, S, R>()`: Konstruktion von Endpunkten aus einem benutzerdefinierten `Flavor`; `build_sc` erzwingt das Aufweckprotokoll an beiden Enden.

Die Konstruktoren geben Endpunktpaare mit den Typaliasen `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` und `AsyncBlockPair<F>` zurück; für `spsc` und `mpsc` gibt es zusätzlich `LocalPair<F>` für denselben Thread.

Das `Seg` in `mpsc::unbounded_block()`, `mpsc::unbounded_async()` und `mpsc::unbounded_local_async()` ist eine nach Producer-Thread aufgeteilte unbegrenzte Warteschlange: Innerhalb desselben Producer-Threads ist der Versand strikt FIFO, zwischen verschiedenen Producer-Threads gibt es keine Reihenfolgegarantie. Die Aufteilung erfolgt nach Thread, nicht nach Sende-Handle. Wird ein `MTx`- oder `MAsyncTx`-Handle in einen anderen Thread verschoben, können dessen frühere Nachrichten später als die des Ziel-Threads empfangen werden. Um nach einem Threadwechsel die Single-Handle-Reihenfolge beizubehalten, senden Sie über ein fest an einen Thread gebundenes Handle oder synchronisieren Sie den Versand manuell.

Für eine globale Reihenfolge verwenden Sie stattdessen `mpsc::unbounded_block_fifo()` oder `mpsc::unbounded_async_fifo()` (`SegFifo`): Sie erhält eine einzelne Ticket-Kette, der Empfänger sieht die Nachrichten aller Producer in Versandreihenfolge, auch bei Threadwechsel der Handles bleibt die Ordnung gewahrt. Der Preis: Jeder Producer muss für jede Nachricht dieselbe Ticketnummer-Cachezeile umkämpfen, die Durchsatzrate sinkt mit wachsender Producer-Anzahl. Priorisieren Sie Durchsatz und verlassen Sie sich nur auf die Reihenfolge innerhalb eines Threads, bleiben Sie beim Standard-`Seg`.

Das `Seg` in `mpmc::unbounded_block()` und `mpmc::unbounded_async()` ist ebenfalls nach Producer-Thread aufgeteilt: 16 unabhängige `MpmcSeg`-Spuren verarbeiten jeweils mehrere Producer und Consumer, die Consumer rotieren die Spuren ab. Innerhalb desselben Producer-Threads FIFO, zwischen verschiedenen Producer-Threads ohne Reihenfolge; der Effekt eines Threadwechsels der Handles entspricht dem von `mpsc`. Für eine Single-Handle-Thread-Reihenfolge oder globale Ticket-Reihenfolge verwenden Sie stattdessen `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), die zu einer einzelnen `tail`/`head`-Kette zurückkehrt – der Preis ist die gemeinsame Ticketnummer-Cachezeile für alle Threads.

Die 16 Spuren des Standard-`Seg` werden bei Bedarf installiert, jede cached nur 1/2 Reserveblöcke; ein leerer Kanal belegt ca. 1,2 KB (MPSC) bzw. 0,9 KB (MPMC), ein Einzel-Spur-`SegFifo` ca. 2,0 KB bzw. 1,4 KB (bei `u64`-Payload). Ungenutzte Spuren allozieren keine Nachrichtenblöcke; die Producer-Spur installiert bei der ersten Sendung den Rahmen und alloziert den ersten Block (bei `u64`: Rahmen 512 Byte, Block 2072/1024 Byte). Consumer scannten über die `used`-Bitmap – ein einzelner Producer auf einer hohen Spur wird ebenfalls nur einmal abgefragt. Bei vielen Kanälen und wenigen Sende-Threads sind `Ring` oder `SegFifo` vorzuziehen.

### Blockierende Endpunkte

`Tx` und `MTx` bieten `try_send`, `send`, `send_timeout`, `send_batch` und `send_batch_vec`; `Rx` und `MRx` bieten `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` und `iter`.

Beide Enden bieten `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` als Statusabfragen; `into_async` wandelt in einen asynchronen Endpunkt um. `downgrade` auf `MTx` bzw. `MRx` liefert `WeakTx` bzw. `WeakRx`; schwache Handles verlängern die Kanal-Lebensdauer nicht.

### Asynchrone Endpunkte

`AsyncTx`, `MAsyncTx`, `AsyncRx` und `MAsyncRx` bieten `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` sowie `send_with_timer` und `recv_with_timer`. Bei aktiviertem `rt` stehen zusätzlich `send_timeout`, `recv_timeout`, `bind_ui_wake` und `register_reclaim` zur Verfügung. `downgrade` von `MAsyncTx` und `MAsyncRx` liefert `WeakAsyncTx` bzw. `WeakAsyncRx`; schwache Handles verlängern die Lebensdauer des Kanals nicht.

`AsyncTx` und `AsyncRx` verwenden ein Registrierungsverzeichnis mit einem einzelnen Warteslot; `send`, `recv` sowie deren zeitgesteuerte Varianten leihen sich exklusiv `&mut self` aus, sodass an einem Endpunkt stets nur ein ausstehender Future existieren kann. `MAsyncTx` und `MAsyncRx` verwenden ein Registrierungsverzeichnis für mehrere Wartende und arbeiten weiterhin mit `&self`, wodurch gleichzeitiges Warten möglich ist.

`AsyncStream` und `AsyncSink` leihen sich bei der Konstruktion exklusiv `AsyncRx` bzw. `AsyncTx` aus (`new(&mut rx)`, `new(&mut tx)`), speichern den Future-Zustand über Aufrufrunden hinweg und ermöglichen so wiederholtes Abfragen von Senden und Empfangen in einer select-Schleife.

### Intra-Thread-Kanäle

Wenn beide Enden im selben Thread verwendet werden, sind die Sperren des Weckprotokolls nur reiner Overhead. Konstruktoren wie `spsc::bounded_local_async`, `mpsc::bounded_local_async` liefern `LocalTx`, `LocalRx` zurück; deren `PhantomData<Rc<()>>` macht Endpunkte sowie die von `send` und `recv` erzeugten Futures zu `!Send` – der Compiler verweigert Threadwechsel, der Kern überspringt daraufhin `sc_fence`, `light_barrier` und Park-Flanken-Sperren.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Innerhalb desselben Threads ist nicht-blockierendes Senden/Empfangen direkt möglich; bei alternierendem Betrieb wird nie ausgesetzt.
tx.try_send(1).expect("frei");
assert_eq!(rx.try_recv().expect("eingereiht"), 1);

// Bei vollem Ring registriert die Send-Future eine Weckung und wartet, bis das andere Ende im selben Thread entleert.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` bietet `try_send`, `send`, `try_send_batch` und Statusabfragen; `LocalRx` bietet `try_recv`, `recv`, `try_recv_batch` und Statusabfragen. `LocalTx` von `mpsc` kann im selben Thread geklont werden, das von `spsc` nicht.

Intra-Thread-Endpunkte bieten keine blockierenden Senden/Empfangen, `into_blocking`, schwache Handles, `Select`-Registrierung oder `register_reclaim`: Diese Schnittstellen würden den Kern an einen anderen Thread abgeben oder Thread-Grenzen einführen und widersprechen der sperrenfreien Voraussetzung.

### Weckprotokoll

Für Endpunkte über Threadgrenzen hinweg gibt es zwei Pfade mit geschlossenen Dekker-Kanten; bei der Konstruktion wird je nach Plattform und Kapazität einer von beiden gewählt (`shared::async_sc` / `shared::async_sc_bounded`); blockierende und asynchrone Endpunkte folgen derselben Regel, nur bei gemischter Konstruktion wird der blockierende Endpunkt fest auf die asymmetrische Variante gesetzt:

- Asymmetrisch: Auf dem Hot-Path führt der Producer nur ein `light_barrier` aus; ist auf Linux `MEMBARRIER_CMD_PRIVATE_EXPEDITED` registriert (oder auf Windows), handelt es sich um ein `compiler_fence` – null Hardware-Sperren pro Nachricht. Die Park-Seite bezahlt ein einziges prozessweites `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Symmetrisch SC: Beide Enden führen zwischen Publish und Peek jeweils ein `fence(SeqCst)` aus, ca. 7,5 ns pro Nachricht, aber Parken erfordert kein prozessweites Auffrischen.

Das asymmetrische Schema spart pro Nachricht zwei Barrieren; die Kosten fallen nur beim tatsächlichen Parken an. Bei niedriger Parkquote ist es schneller (Durchsatzszenarien: −25 % bis −44 %), bei dichtem Parken verliert es jedoch im Umkehrschluss um den Faktor 1,5–1,6 (Ping-Pong-Konfiguration mit Kapazität 1). Der Standardwert für begrenzte Endpunkte lautet daher: `cap <= ASYNC_SC_MAX_BOUND` (256) nutzt SC, `cap > 256` sowie unbeschränkte Endpunkte nutzen das plattformseitige Standard-Asymmetrie-Protokoll; `Multiplex` wählt pro Stream die Seite nach eigener Kapazität. Die `chan/rt_*_park`-Szenarien enthalten eine `_asym`-Referenzeile, die `chan/rt_*_b100`-Szenarien eine `_sc`-Referenzeile, und `./tool/benchGuard.js` sichert über deren Median-Verhältnis beide Enden dieser Regel ab.

### Routing

`Select::new(mode)` erstellt einen Selektor; `add` gibt `Result<usize, SelectError>` zurück und liefert bei Erfolg die Slot-Nummer; `remove` hebt die Registrierung auf, während `active_cnt` die registrierten Kanäle zählt. Ein und derselbe Empfangsendpunkt belegt im Selektor höchstens einen Slot; Empfangsendpunkte mit einem einzigen Wartenden (SPSC/MPSC) können zur gleichen Zeit nur an einen Selektor gebunden sein. Die Verletzung einer dieser Bedingungen führt zu `SelectError::AlreadySelected`, wobei die bestehende Bindung unverändert bleibt. Empfangsendpunkte mit mehreren Wartenden (MPMC) können von mehreren Selektoren gemeinsam genutzt werden. Ein Selektor kann höchstens `sel_state::SLOT_CAP` Slots registrieren; wird diese Grenze überschritten, gibt `add` `SelectError::Full` zurück. Ein abgelehnter `add`-Aufruf verändert das Ready-Bitmap nicht, und die Registrierungskosten sind unabhängig von der Anzahl bereits registrierter Kanäle.

Blockierendes Warten nutzt `try_select`, `select`, `select_timeout`; asynchrones Warten nutzt `select_async`, `select_with_timer`, und `select_timeout_async` wendet unter `rt` den Zeitgeber-Loop an. `Rr`, `Rand`, `Bias` von `SelectMode` bestimmen die Scan-Reihenfolge, wenn mehrere Kanäle gleichzeitig bereit sind.

`SelectToken::slot_idx` liest die Slot-Nummer aus; `recv` holt die Nachricht vom zugehörigen Empfänger. Wird das Token nicht konsumiert, wird der vorgemerkte Slot bei der Destruktion freigegeben.

`state` gibt den von dem Selektor und den einzelnen Kanälen gemeinsam genutzten `sel_state::SelState` zurück; andere Threads können damit den Wartezustand beobachten (`is_waiting_sc`), da der Selektor selbst keine Threadgrenzen überquert.

Sind die Receiver-Typen mehrerer Endpunkte identisch, steht `TypedSelect` zur Verfügung: Es fixiert den Receiver-Typ in der Signatur und ist zur Laufzeit ein `Select`, das `SelectMode::Rr` verwendet – Slots, Bitmaps, Homogentyp-Scans und Wakeup-Protokoll sind vollständig identisch; der Typ-Parameter dient lediglich der Compile-Time-Ablehnung von unpassenden Receiver-Typen. Die Schnittstelle ist identisch mit `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; unter `rt` zusätzlich `select_timeout_async`. `TypedToken::slot_idx` liefert den Slot, `recv(&R)` holt die Nachricht ab.

Die folgende Demo entspricht `examples/typed_select.rs`:

```rust
//! Veranschaulicht die Verwendung eines typfesten `TypedSelect` auf Kanälen desselben Typs.

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` erstellt einen isomorphen Multi-Stream-Multiplexer; `bounded_tx` und `bounded_tx_with_weight` hängen Sender an und liefern `MTx` zurück. Blockierende Entleerung nutzt `try_recv`, `recv`, `recv_timeout`; asynchrone Entleerung nutzt `recv_async`, `recv_with_timer`, und `recv_timeout_async` wendet unter `rt` den Zeitgeber-Loop an. Pro Kanal werden pro Runde höchstens so viele Nachrichten geleert wie das Gewicht vorgibt; `DEFAULT_WEIGHT` ist 128.

### Einmal-Kanäle

`oneshot::channel()` liefert `(OneshotTx, OneshotRx)`. Die Sender-Seite `send(self, val)` kann nur einmal aufgerufen werden; die Receiver-Seite liest blockierend über `try_recv`, `recv`, `recv_timeout` oder dient direkt als `Future` bzw. nutzt `recv_with_timer` für das asynchrone Warten; mit aktiviertem `rt` stehen `recv_timeout_async` und `bind_ui_wake` zur Verfügung.

`OneshotPool::new(cap)` cached bis zu `cap` Kerne; `channel()` entnimmt und gibt nach Abschluss zurück, nachfolgende Anfragen wiederverwenden bevorzugt gecachte Kerne.

### Schließungsbroadcast

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` liefern `CloseHandle` und den Empfänger.

`CloseHandle` ist klonbar; `tx_cnt` gibt die verbleibende Anzahl von Handles zurück, während `close` das aktuelle Handle explizit verbraucht. `is_closed` des Sendehandles meldet, ob alle Empfangsendpunkte bereits beendet wurden. Wird das letzte Handle freigegeben, gibt `recv` auf der Empfangsseite einen Schließfehler zurück.

### Wartegruppen

`WaitGroup::new`, `with_data`, `with_threshold` erstellen eine Wait-Group; `guard` leitet `WaitGuard` ab, der beim Destruieren den Zähler um eins dekrementiert; `set_threshold` passt die Wakeup-Schwelle dynamisch an; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` dienen zum Abfragen und Warten; mit aktiviertem `rt` zusätzlich `bind_ui_wake`.

`InlineWaitGroup` definiert die Schwelle per konstanter Generika und bietet `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; er lässt sich direkt in eine Struktur einbetten.

### Speicherermittlung

`examples/mem_audit.rs` installiert einen zählenden Allokator und druckt für jeden Kanaltyp drei exakte Heap-Allocationsereignisse: nach der Konstruktion, nach einer einzelnen Sendung und die nach der Entleerung noch gehaltenen Reserveblöcke.

```sh
cargo run -p hio_chan --example mem_audit
```

Der inline-Anteil wird zusätzlich über `size_of` separat ausgegeben. Begrenzte Ringe und Nachrichtenblöcke liegen überwiegend im Heap; Handles und Aufteilungs-Spur-Arrays überwiegend im inline-Anteil.

### Einheitliche Operationen und Fehler

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` ermöglichen generischem Code, Endpunkte gleicher Art einheitlich zu verarbeiten.

Fehlerarten sind operationsspezifisch: `TrySendErr` mit `Full`, `Closed`; `SendErr` bedeutet alle Empfänger geschlossen; `SendTimeoutErr` mit `Timeout`, `Closed`; `TryRecvErr` mit `Empty`, `Closed`; `RecvErr` bedeutet alle Sender geschlossen; `RecvTimeoutErr` mit `Timeout`, `Closed`. Bei Sendefehler kann die Nachricht über `into_inner` zurückgeholt werden.

## Details der Performance-Benchmarks

${ ./bench/detail.md }
