# hio_exec

Das uniprocere Scheduling-Kernel von hio. Ein Betriebssystem-Thread besitzt exklusiv einen Ausführungskern; Tasks, Ready-Queues, Timer-Räder und Blockierungs-Pools gehören diesem Thread. Der Scheduling-Hot-Path verwendet weder Locks noch atomare Anweisungen.

Es bietet der oberen Ebene drei Funktionen an: das Erstellen und Wecken von Tasks, das Wecken von Tasks nach Ablauf einer Frist sowie die Überleitung blockierender Aufrufe an Threads außerhalb des Kernels. Fertigstellungsereignisse werden durch den Treiber des Aufrufenden eingespeist; dadurch lässt sich derselbe Kernel sowohl mit echten Plattformtreibern als auch mit einem rein speicherbasierten, deterministischen Testhintergrund betreiben.

## Leistungsbewertung

${ ./bench.md }

## Kernmerkmale

- Verzerrte Referenzzählung: Der 56-Byte-Task-Header verwendet im Owner-Thread eine gewöhnliche Zählung; erst über Kern-Grenzen klonter Waker greifen auf den fernen Zähler zu. Lokales Wecken, Klonen und Freigeben sind einfache Lese-/Schreibzugriffe.
- Paginierte Task-Slots: fünf Size-Klassen von 128 bis 2048 Byte werden in 16-Byte-Ausrichtung von 16-KiB-Seiten aufgeschnitten. Jeder Kern hält einen Cache freier Blöcke; der Hot-Path für Spawn und Completion emittiert keine atomaren Anweisungen, die Adresse ändert sich während der Lebensdauer einer Task nicht. Sind alle Blöcke einer Seite zurückgegeben, wird die Seite direkt an den globalen Allocator übergeben. Size-Klassen, die über einen aufeinanderfolgenden 1-Hz-Tick ungenutzt bleiben, spülen ihre Cache-Blöcke ebenfalls in die Seite zurück, sodass idle Kerne keinen Speicher langfristig halten. Futures mit Alignierungsbedarf über 16 Byte fallen auf eine separate Heap-Allokation zurück.
- Atomar-freier Root-Wake: Der Waker der `block_on`-Root-Future hält Ref-Count und Wake-Flag in gewöhnlichen Speicherzellen des Owner-Threads; lokaler Wake, Clone und Drop emittieren keine atomaren Anweisungen. Erst wenn ein Waker in einen anderen Thread geklont wird, wird er zu einer Strong-Reference aufgewertet und signalisiert den Loop über ein atomares Feld. Cross-Core-Wakes werden über einen lock-freien Hook-Slot emittiert – es wird nicht mehr pro Wake gesperrt. Beim Shutdown-Signal werden in-flight Cross-Core-Signale auf ihren Abschluss gewartet, dann werden verbleibende lokale Referenzen in Strong-Ref-Counts umgerechnet, und verspätete Waker werden vom letzten Thread, der sie freigibt, recycelt.
- Einzelner Entry pro Runde: Der Executor führt pro Runde genau einen Context-Entry aus; Wake-Tickets, Time-Advance und Task-Drive teilen denselben Entered-Zustand. Runden ohne Timer sampeln den Reclaim-Clock träge im 64-Runden-Takt; idle oder rein lokale Loops rufen die Uhr nicht mehr pro Runde auf.
- Adaptiver Spin durch Remote-Wakes: Die Park-Budget wird nur dann auf `SHORT_SPIN_CNT` zurückgesetzt, wenn tatsächlich ein Ticket cross-core zurückfließt oder die Root-Future einen Remote-Wake beobachtet; jeder Spin ohne erfasste Arbeit halbiert sie. Ein rein uniprozessorer I/O-Loop spinnt daher nullmal vor dem Kernel-Wait und erfasst bei Remote-Producer-Bursts den unmittelbar darauffolgenden Wake.
- Tasks halten keine Referenz: Tasks, die über einen Core-Context gespawnt werden, speichern nur Context-ID, In-Box-Pointer und Generation; Erzeugung und Freigabe sparen jeweils eine Ref-Count-Operation. Cross-Core-Tickets landen direkt in der In-Box; es wird keine globale Registry mehr durchsucht. In-Boxen werden pro Generation wiederverwendet, abgelaufene Tickets gehen an den Sender zurück, sodass verspätete Waker nicht in einen neuen Context geschrieben werden.
- Allocations-freie Ready-Queue: Ein 2-KB-Fix-Ring residiert im L1-Cache, dazu ein Recently-Woken-Slot und eine intrusive Overflow-Liste, die Task-Header-Felder wiederverwendet. Nach Abklingen des Peaks fällt die Queue auf ihre feste Belegung zurück.
- Konstantzeit-Timing: Das Zeitrad mit vier Stufen und 64 Slots (Bitkarte) belegt insgesamt 4 KB. Die nächste Fälligkeitszeit wird durch Rotation der Bitkarte und Zählen der nachfolgenden Nullen in einem einzigen Durchlauf ermittelt; leere Slots werden vollständig übersprungen. Zusätzlich wird ein unabhängiger `TimerSlot` bereitgestellt, der an Ort und Stelle neu geladen oder abgebrochen werden kann. Mit `with_tick_ns` lässt sich die Skala auf 250 µs oder 500 µs umstellen; die Anordnung mit vier Stufen und 64 Slots sowie der Speicherbedarf von 4 KB bleiben unverändert, während die über eine vollständige Runde darstellbare Dauer sich mit der Skala verkürzt. Subskalen-Deadlines nutzen den präzisen Nanosekunden-Schnellpfad: Solange die Deadline noch nicht erreicht ist, bleibt die verkettete Liste unverändert; beim Übersteigen einer Stufe wird die gesamte Liste bereits fälliger Einheiten in einem Batch neu verteilt, wobei innerhalb desselben Slots die FIFO-Reihenfolge gewahrt bleibt. Bei massenhaften Abbrüchen erfolgt erst nach Entfernung des aktuell kleinsten Elements eine einzige Neuberechnung, um ein wiederholtes Durchsuchen einzelner Einheiten zu vermeiden.
- Träge Wanduhr und Wakeup-Hooks: `now_ns` / `now_ms` lesen den von jedem Executor pro Runde zwischengespeicherten monotonen Zeitstempel. `wall_clock_us` / `wall_clock_ms` vermeiden häufige `clock_gettime`-Systemaufrufe durch träge Kalibrierung; `register_wake_hook` ermöglicht es Verbindungspools oder Zustandsautomaten, pro Generation einen ressourcenschonenden Callback für den Rückfall nach einem Kernel-Wakeup zu registrieren.
- Gewichtetes Gruppenscheduling: Hilfs-Scheduling-Gruppen werden anhand der kleinsten skalierten virtuellen Laufzeit ausgewählt. Die Umrechnung von Anteilen nutzt vorab berechnete Festkomma-Reziprokwerte – eine Multiplikation mit Addition und eine Rechtsverschiebung reichen für die Abrechnung, keine Ganzzahldivision mehr. Jede Abfrage wird anhand der Wanduhrdifferenz abgerechnet; die Abrechnung pro Durchlauf ist durch den kooperativen Zeitschnitt
- Idle-Memory-Reclaim: Der 1-Hz-Reclaim-Hook avanciert mit dem Loop; Slot-Tabellen, Buffer-Pools oder Treiber können so freie physische Seiten zurückgeben, ohne eine dedizierte Timer-Task zu benötigen. Der Hook lebt in einer generationierten dicht besetzten Slot-Tabelle; Deregistrierung und Liveness-Check sind konstante Zeit. Die Tick-Snapshot wiederverwendet denselben Buffer; bei stabilem Betrieb wird nicht mehr allokiert. Auch die idle Size-Klassen der Task-Slot-Tabelle hängen an diesem Tick und fließen nur in die Park-Obergrenze ein, wenn tatsächlich Caches-Blöcke vorhanden sind.
- Lazy-Start des Blockierungs-Pools: Erst die erste blockierende Task erzeugt einen Worker-Thread; nach Idle-Timeout beendet der Thread sich selbst. Kerne ohne Blockierungs-Bedürfnis hinterlassen keine Threads. Ergebnisse fließen über einen lock-freien Single-Value-Channel zurück; der Waiter spinnt lock-frei. Cancel und Pool-Shutdown werden in explizite Fehler umgewandelt.
- Geordnetes Herunterfahren: Der Executor schließt zunächst das Root-Wake, hebt dann aktive Tasks auf, leert das Timer-Rad, joined die Worker-Threads und gibt den Driver erst zuletzt frei. Verspätetes Wake trifft lediglich das bereits geschlossene Signal.
- `no_std` + `alloc` Dual-Track: Das Default-Feature `std` liefert System-Clock, Blockierungs-Pool und Standard-Library-Fehlerkonvertierung. Sind die Default-Features deaktiviert, kompiliert der Scheduling-Kernel, das Timer-Rad und die Ticket-In-Box vollständig; der lokale Zustand wird stattdessen über eine unified Slot-Schnittstelle getragen. Bare-Target-Plattformen können über `register_bare_tls_hook` einen Callback „current core ID + per-core slot pointer" registrieren; ohne Registrierung wird auf den eingebauten statischen Slot von Core 0 zurückgefallen.

## Datei-Layout

- `src/lib.rs`: Paketübersicht und Export der öffentlichen Schnittstellen.
- `src/task/`: Aufgabenkopf, Offset-Referenzzählung, Zustandsmaschine und rohe Task-Handles.
- `src/slab.rs`: Kernweise Slab-Cache nach Task-Größenklassen, 16-KiB-Seitensegmentierung und Seiten-Recycling.
- `src/tls.rs`: Einheitliche Slots für kernlokale Zustände, Host-Thread-Local und Bare-Metal-Slot-Callbacks.
- `src/cold_mutex.rs`: Exklusivität auf dem kalten Pfad: Host-`Mutex` oder Bare-Metal-Ein-Byte-Spinlock.
- `src/portable.rs`: Panikkonvergenz, Beendigung bei Referenzzählungs-Overflow und Yield-Fallback.
- `src/waker.rs`: Zweipfad-Weckertabelle, entlehnte Waker und kernübergreifende Ticket-Inbox.
- `src/queue/`: Bereitschaftsring, Überlauf-LinkedList, Kooperationsbudget und Kernkontext.
- `src/sched/`: Zeitscheibenbasierte kooperative Präemption und gewichtete faire Warteschlange (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: Zeitrad, Schlaf- und Timeout-Primitiven, periodische Timer, vor Ort neu ladbarer `TimerSlot`, 1-Hz-Recycling-Hooks (`ReclaimSlot`) sowie Hooks nach dem Aufwachen.
- `src/blocking.rs`: Auf Abruf erstellter, bei Inaktivität beendeter Blockier-Thread-Pool (nur `std`).
- `src/blocking_job.rs`: Typentyp-entfernte Einheit für blockierende Aufgaben, Einzelwert-Slot für Ergebnisse und `BlockingHandle` (nur `std`).
- `src/stack.rs`: Berechnung des Stack-Untergrenzwerts für Arbeits-Threads (`worker_stack_byte`, nur `std`).
- `src/exec/`: Executor-Schleife, Systemuhr und Shutdown-Reihenfolge.
- `src/step.rs`: Nicht blockierende Einzelschritt-Treiberbrücke für die Host-Event-Schleife (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: Drei-Zustands-Kernschlaf mit Flankengatter (`CoreState`) sowie atomarfreier direkter Aufwach-Handle (`TaskWakeRef`).
- `src/ui_wake.rs`: Threadübergreifende Flankenzusammenführung für die Host-UI-Aufwachbrücke (`UiWakeBridge`).
- `src/join.rs`: Join-Handles für Tasks und Ergebnis-Erweiterungen.
- `src/comb.rs`: Allokationsfreie `join`, `try_join`, `select` und `Either`.
- `src/error.rs`: Ursachen für Task-Fehler.
- `examples/exec_loop.rs`: Vollständige Demo: abgeleitete Tasks, Yield, Zeitmessung, Blockierung und Bereinigung beim Shutdown.

## Verwendung und Schnittstellen

```rust
//! Auf einem deterministischen Mock-Backend einen `Executor` antreiben: Tasks spawnen,
//! kooperativ yielden, auf sleep, interval und timeout warten, eine
//! Blockierungs-Closure offloaden, einen 1-Hz-Reclaim-Hook registrieren
//! und demonstrieren, wie beim Drop des Executors eine Hintergrund-Task abgebrochen wird.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Zählt die Anzahl empfangener Reclaim-Ticks.
struct TickHook {
  /// Anzahl empfangener Ticks.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Setzt ein Flag, wenn die haltende Future discarded wird.
struct DropProbe {
  /// Flag, das mit dem Haupt-Thread geteilt wird.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonstrativ gesammelte Werte.
struct Summary {
  /// Output der gespawnten Task, über `JoinResultExt` lesbar.
  joined: u32,
  /// Output einer über den freien Entry-Point gespawnten Task.
  nested: u32,
  /// Output der offgeladenen Blockierungs-Closure.
  offloaded: u32,
  /// Anzahl der während des Sleeps der Root-Future empfangenen Reclaim-Ticks.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // Die gespawnte Task yieldet dreimal, bevor sie einen Wert erzeugt.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Der freie Entry-Point zeigt auf den von diesem Thread betretenen Context.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Die Blockierungs-Closure läuft außerhalb des Kerns und meldet das Ergebnis über den Loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Ein Tick pro Periode, bereitgestellt vom selben 4-KB-Timer-Rad.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Der innere sleep überschreitet die Deadline, daher time-out der Race zuerst.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Abgebrochene Tasks melden Cancel statt einen Rückgabewert.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Nach Überschreiten eines Intervalls auf der simulierten Uhr wird der 1-Hz-Hook ausgelöst.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Die Hintergrund-Task parkt hier; der Drop des Executors bricht sie ab.
    // Der Probe wird von der Future erfasst; eine nicht gepollte Task gibt ihn trotzdem frei.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

Die vollständige Demo befindet sich in `examples/exec_loop.rs` und läuft auf einem deterministischen Test-Backend.

## Schnittstellen

### Executor

`Executor<D, C = SystemClock>` bindet unter `std` standardmäßig die Systemuhr und koppelt einen Kernkontext mit einem Treiber zusammen; im Bare-Metal-Modus ohne `feature = "std"` gibt es keine Systemuhr, daher muss `Executor<D, C>` den Uhrentyp explizit angeben. Eine einzige generische Implementierung deckt beide Build-Arten ab; die Schleifen- und Beendigungsreihenfolge wird nur einmal geschrieben.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: Instanziierung mit der Systemuhr (standardmäßig oder mit angegebenem Radschritt), der eigenen Treiberuhr oder einer beliebigen Uhr; `new` und `with_tick_ns` sind nur unter `std` verfügbar.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: Rufen den Treiber, den Kernkontext, den Schleifen-Aufwach-Handle ab, treten in den Kontext ein oder holen das `CoreState`-Schlaf-Flankengatter dieses Kerns.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: Leiten Aufgaben in der Standardgruppe oder einer angegebenen `SchedGroup` ab und setzen oder lesen den Scheduler-Gruppenanteil.
- `spawn_blocking`, `set_blocking_cfg`: Reicht eine blockierende Closure ein und legt deren Konfiguration vor der Pool-Erstellung fest; beide existieren nur unter `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: Installiert oder liest das Polling-Budget; `PollBudget` gliedert sich in ein Budget für kooperative Aufgaben und ein Benutzermodus-Busy-Poll-Budget. `from_mode` bildet `PollMode::BusyPoll` auf ein Spin-Fenster ab, das `MAX_BUSY_POLL_US` (50 µs) nicht überschreitet; übrige Wartestrategien behalten das Interrupt-Budget bei. `set_backoff_from_profile` schreibt die Spin- und Yield-Tiefen aus dem Hardware-Profil in die globale Backoff-Konfiguration.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: Fügt 1-Hz-Recycling-Hooks oder Aufwach-Callbacks hinzu, die nach Rückkehr aus einer blockierenden Wartezeit ausgelöst werden, und entfernt sie.
- `set_ui_wake`, `clear_ui_wake`: Installiert oder entfernt die `UiWakeBridge`, bündelt bei einem entfernten Aufwachen die Trigger für die Host-UI-Event-Schleife und rüstet die Flanken-Latch-Elemente zu Beginn jedes `poll_step` automatisch neu.
- `block_on`: Trieb die Root-Future. Pro Runde werden zuerst die Cross-Core-Tickets geleert, das Timer-Rad und der Reclaim-Tick vorangewärmt und ein kooperativer Budget-Durchlauf ausgeführt. Der uniprozessorer Fast-Path geht direkt in die nächste Runde, wenn lokale Queue, ausstehende Tickets oder Root-Wake noch Arbeit haben; nur wenn alle drei leer sind, wird gewartet. Ohne Timer und bei `has_dirty_reclaim()` des Drivers gleich `false` wird `None` als unendliche Blockierung übergeben, andernfalls wird auf die nächste Deadline bounded gewartet. Die lokale Leere-Prüfung der Queue liest nur den Längen-Zähler, ohne die Ready-Ring zu durchsuchen. In Runden ohne Deadlines, ohne Reclaim-Hooks und bei nicht-dirty Driver wird der Clock-Lesung übersprungen; die Anzeige bleibt bei der letzten Advance-Position. Danach montierte relative Deadlines und periodische Ticks refreshen diese Anzeige erst über die Uhr und werden dann in absolute Zeit umgerechnet. Re-Entry innerhalb einer von sich selbst getriebenen Future liefert direkt einen Fehler.
- `poll_step`: Führt eine nicht blockierende Runde des lokalen Budgets durch; beim Ernten von I/O wird strikt `Duration::ZERO` verwendet, ohne den aufrufenden Thread zu blockieren. Es wird `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` zurückgegeben, damit der Event-Loop der Host-UI die nächste Scheduling-Runde plant.
- Implementiert `Clock` und `LocalSpawn`; der Drop-Prozedere schließt das Signal, hebt Tasks auf, joined Worker-Threads und gibt den Driver frei – jeweils in fester Reihenfolge.

`SystemClock` basiert auf `Instant`, die Anzeige liefert monotone Nanosekunden und schließt System-Suspend-Zeiten aus; verfügbar nur unter `std`. Auf Bare-Metal übergibt der Aufrufer seinen eigenen `Clock` über `with_clock`.

### Kernkontext und Tasks

`CoreContext` hält die Ready-Queue, die aktive Task-Tabelle, das Timer-Rad, den interkern-Ticket-Eingang und den Blocking-Pool.

- `new`, `with_now_ns`: Erstellung ab null oder mit gegebenem Zeitwert.
- `enter`: Betritt den Kontext, bis `CoreGuard` destruiert wird; `spawn` und `spawn_in` leiten Aufgaben in der Standard- oder einer angegebenen Gruppe ab; `set_group_share` und `group_share` lesen und schreiben den Gruppenanteil.
- `drive_budget`, `drive_until_idle`, `drain_remote`: Führt eine Kooperationsbudget-Runde aus, läuft bis Idle oder verarbeitet ausschließlich ferne Tickets.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: Führt die Zeitleiste vorwärts und fragt sie ab; `next_deadline_ns` liest den bei jedem Mount, jeder Demontage und jedem Vorwärtschritt aktualisierten Cache, die Abfrage selbst entlehnt nichts vom Zeitrad.
- `next_slab_reclaim_ns`: Der nächste 1-Hz-Takt für die Freigabe ungenutzter Task-Slots, wird nur zurückgegeben, wenn gecachte Blöcke vorhanden sind; wenn der Wert bereits `u64::MAX` erreicht hat und ein weiterer Takt zu einem Überlauf führen würde, wird `None` zurückgegeben.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` existieren nur unter `std`.

Die Ready-Queue wird durch `CoreContext::drive_budget` und `has_queued` angesteuert; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` und `clear` sind Layout-Details innerhalb des Crates. `drive_budget` liefert `DriveStat { polled, has_more }` zurück. `COOP_BUDGET` ist das öffentliche Kooperationsbudget; Ringkapazität, LIFO-Entnahmeobergrenze und feste Formate sind Layout-Konstanten innerhalb des Crates und werden extern nicht benannt.

- Freie Einstiegspunkte: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` verteilen Aufgaben für den aktuell betretenen Kontext und erfragen oder passen das Gruppengewicht an.
- Kollaboratives Abgeben und Vorrangeroberung: `yield_now` gibt `YieldNow` zurück, gibt die CPU für einen Zyklus ab und überträgt die Neuanordnung an die FIFO-Seite; `maybe_yield` gibt `MaybeYield` zurück und gibt die CPU nur dann ab, wenn das Zeitscheibenlimit erreicht ist; `need_preempt`, `preempt_slice_ns` und `set_preempt_slice_ns` lesen bzw. konfigurieren die kollaborativen Zeitscheiben pro Kern (Standard: `DEFAULT_PREEMPT_SLICE_NS`).
- Gewichtete Scheduler-Gruppen: `SchedGroup` (mit `DEFAULT`, `from_raw`, `as_u8` und `index`) kennzeichnet die Gruppennummer, deren Obergrenze `MAX_SCHED_GROUP` beträgt; das Standardgewicht ist `DEFAULT_SHARE`.
- Speicherlos-kombinierbare Konstruktoren: `join`, `try_join`, `select` und `Either` führen auf dem Stack des Aufrufers eine parallele Abfrage oder ein Wettrennen mit fester Operandenanzahl durch.
- Aufgaben-Handles: `RawTask` bietet aufgabenseitiges Scheduling, Abbruch, Aufwecken und Verbinden; `TaskSched` ist der mit der Aufgabe verbundene Scheduler-Vertrag, `TaskHdr` ein fester 56-Byte-Aufgabenkopf, und `current_owner_id` gibt die Besitzer-ID des aktuellen Threads zurück.

Die Join-Task, die auf ein `JoinHandle<T>` wartet, wird per Fertigstellungs-Nachricht ans FIFO-Ende statt in den nächsten Wake-Slot eingereiht: Tasks derselben Stufe einer gerade fertig gewordenen Task enden üblicherweise in derselben Runde; das Vorziehen der Join-Task würde sie nur erneut blockieren. `JoinHandle<T>` implementiert `Future<Output = ExecResult<T>>`; unter `std` ist dieser Alias `io::Result<T>`, auf Bare-Metal die allokalations-unabhängige `hio_trait::IoResult<T>`; bereitgestellt werden `is_finished`, `cancel`, `detach` und `abort`. `JoinResultExt` bietet auf dem Ergebnis `exec_error`, `is_cancelled`, `is_panicked` und `unwrap_or_cancel`, sodass Cancel und Panic getrennt behandelt werden können.

### Timing

`TimerWheel` ist ein vierstufiges Bitmap-Zeitrad; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` decken Einhängen, Aufheben, Vorwärtsbewegung und Abfrage ab; `SLOT_CNT` und `WHEEL_SPAN` sind Layout-Konstanten innerhalb des Crates, `NS_PER_TICK` ist der öffentliche Standard-Tick, `NS_PER_TICK_NZ` ist dessen `NonZeroU64`-Form für den Tick-Konstruktor; `tick_ns` und `span_ns` berichten über den aktuellen Tick und die längste darstellbare Spanne. `WHEEL_SPAN` wird stets in Ticks gezählt (2²⁴ Ticks), daher gilt `span_ns = WHEEL_SPAN × tick_ns`: Standardmäßig 1 ms ≈ 4,7 h, 250 µs ≈ 70 min, 125 µs ≈ 35 min.

`sleep` und `sleep_until` geben ein `Sleep` mit eingebettetem `TimerNode` zurück, ohne Speicher zu allozieren; der Knoten wird bei der ersten Abfrage an Ort und Stelle initialisiert, daher ist das innere Future bereits bereit und ein `Timeout`, das nie abgefragt wird, schreibt lediglich die Ablaufzeitbeschreibung, ohne einen Knoten zu erstellen; `node` gibt vor der ersten Abfrage `None` zurück. `timeout` und `timeout_at` geben `Timeout<F>` zurück und melden bei Ablauf `Elapsed`; `interval` gibt `Interval` zurück, wobei `tick` periodisch vorrückt und überholte Takte überspringt. `Deadline` akzeptiert einen `Instant` (nur `std`) oder einen Nanosekundenwert. `TimerSlot` ist ein wiederverwendbarer Timer-Slot, der an Ort und Stelle wiederholt mit `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` und `poll_elapsed` bedient werden kann; das erneute Einrichten auf dieselbe Ablaufzeit ist eine No-Op.

`now_ns`, `now_ms`, `try_now_ns` und `try_now_ms` lesen die monotone Uhr zum Zeitpunkt des aktuellen Kontexteintritts; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` und `try_set_wall_clock_us` (nur `std`) lesen und schreiben die träge kalibrierte Unix-Wanduhr.

`register_reclaim`, `try_register_reclaim` und `unregister_reclaim` verwalten den 1-Hz-Reclaiming-Hook beim Kontexteintritt, mit einer Periode von `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` meldet die Anzahl der bei einem Durchlauf ausgelösten Knoten und ausgeführten Hooks. `ReclaimId` erfasst den zugehörigen Kontext sowie den Slot-Schlüssel mit Generation und ist `!Send`; `ReclaimSlot` verwaltet in der übergeordneten Struktur mittels RAII die idempotente Registrierung und die Destruktions-Abmeldung. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` und `WakeHookId` verwalten kostengünstige Callbacks, die unmittelbar nach der Rückkehr aus einem Kernel-Blockvorgang ausgeführt werden.

`WeakReclaim<T>` senkt `Rc<T>` auf eine schwache Referenz ab und registriert sie anschließend. Der Reclaim-Takt verlängert die Lebensdauer des Eigentümers nicht: Pro Takt wird nur ein Upgrade versucht, ist der Eigentümer bereits freigegeben, wird die Operation zu einem No-Op. `is_alive` und `has_reclaim` geben in diesem Fall beide `false` zurück, woraufhin die Idle-Schleife unbefristet parkt. `new` kapselt den Eigentümer; `is_alive` prüft die Aktivität direkt.

Nachdem die Uhr `u64::MAX` erreicht hat, gibt es keinen nächsten Takt mehr: Abfragen der Reclaiming-Ablaufzeit ergeben `None`, und ausgelöste Vorgänge werden ebenfalls ohne Ablaufbehandlung verarbeitet; die Schleife dreht sich nicht endlos bei einem Null-Timeout, und Hooks werden nicht in jeder Runde wiederholt ausgeführt.

### Blocking-Pool

Der gesamte Blockierungs-Pool liegt unter dem `std`-Feature. `BlockingPool` erzeugt erst beim ersten `spawn` den ersten Worker-Thread; Threads, die länger als `idle_timeout` idle sind, beenden sich selbst.

- `new(cfg)` und `with_wake(cfg, wake)`: Erzeugt den Pool gemäß Konfiguration; die zweite Variante zusätzlich mit einer Schleifen-Aufweckquelle.
- `spawn`: Reicht eine Closure ein und liefert `BlockingHandle<R>` zurück.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: Zähler abfragen oder den Pool schließen.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: Die Standardobergrenze ist `DEFAULT_MAX_THREAD`, die Standard-Leerlaufzeit `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` ist ein Hook, der vor der ersten Aufgabe jedes Worker-Threads einmal ausgeführt wird. Standardmäßig erfolgt keine Aktion; die Plattform kann ihn nutzen, um die Bindung an energieeffiziente Kerne oder die Hintergrund-QoS einzurichten.
- `BlockingHandle` implementiert `Future<Output = io::Result<R>>` und bietet `is_finished`, `cancel` und `abort`. Das Verwerfen der Handle bricht den Task ab.
- `spawn_blocking`, `try_spawn_blocking` und `worker_stack_byte`: Reichen einen Closure in den aktuellen Kontext ein oder berechnen die untere Grenze des Worker-Thread-Stacks (mindestens 8 MiB, entsprechend `RUST_MIN_STACK`).

### Interkern-Wake und Fehler

- `WakeDrainQueue` und `WakeReturn`: `WakeDrainQueue` ist die Ticket-Empfangsbox auf der Seite des Besitzer-Threads; `set_remote_wake` installiert eine zyklische Aufweckquelle. `WakeReturn` ist das dem entfernten Thread übergebene Producer-Handle. Kerneübergreifende Tickets gelangen direkt an den in der Aufgabe gespeicherten Zeiger auf die Empfangsbox, ohne ein Verzeichnis zu durchlaufen oder Sperren zu verwenden; die Empfangsbox wird generationenbasiert wiederverwendet, Tickets mit einer nicht übereinstimmenden Generation werden unverändert an den Absender zurückgegeben, und bei der Zerstörung des Kontexts kehren sie in den prozessinternen Wiederverwendungspool zurück.
- `CoreState` und `TaskWakeRef`: `CoreState` kapselt die threadsübergreifende Steuerung von Schlaf-Übergängen und stellt die vier Statuskonstanten `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` und `CORE_PENDING` bereit; `TaskWakeRef` ist ein 8-Byte-Handle für eine atomlose direkte Aufweckverbindung, dessen Erstellung, Aufwecken und Freigabe auf der Besitzer-Thread-Seite vollständig atomlos erfolgen.
- `UiWakeBridge`: Bündelt threadsübergreifende Aufwecksignale um den plattformspezifischen `UiWakeAdapter` und stellt `new`, `adapter`, `is_armed` und `rearm_latch` bereit.
- `BareCoreTlsSlot` und `register_bare_tls_hook`: Nur unter `not(feature = "std")` verfügbar; dienen Bare-Metal-Plattformen zur Bereitstellung eines statischen Slots pro Kern sowie eines Callbacks.
- `ExecError`: Unterscheidung zwischen Aufgabenabbau, Aufgabenpanik, fehlendem Executor und bereits geschlossenem Executor; unter `std` wird es zu `std::io::Error` konvertiert, unter Bare Metal zu `hio_trait::IoError`, wobei der konkrete Grund im Feld für den ursprünglichen Systemcode kodiert wird, sodass `JoinResultExt` weiterhin zwischen Abbau und Panik unterscheiden kann. `TaskWakeRef` behält einen 8-Byte-Null-Atom-Handle bei, `TaskHdr` behält 56 Byte bei; beide werden durch `assert_size!` zur Kompilierzeit fixiert.

## Details zur Leistungsbewertung

${ ./bench/detail.md }
