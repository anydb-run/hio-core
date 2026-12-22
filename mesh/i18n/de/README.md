# hio_mesh

Die Cross-Core-Kommunikationsschicht der hio-Laufzeitumgebung, ausgelegt für Shared-Memory-Multicore- und Thread-Binding-Runtime. Sie verwaltet pro Kernpaar einen gerichteten Single-Producer-Single-Consumer-Kanal sowie pro Kern ein Postfach, in das externe Producer konkurrenzfähig schreiben können, und koordiniert Cross-Core-Weckvorgänge über Sleep-Edges.

Bietet drei Teilsysteme oberhalb der Kanäle und Eingangsboxen: `SockDispatcher` verteilt ungebundene Sockets, die auf der Hörseite empfangen wurden, lastbasiert auf die Kerne; `SpawnHub` richtet pro Kern eine Eingangsbox ein und gliedert sie in Worker und Client auf, `SpawnClient::spawn_on` übergibt `!Send`-Futures an einen bestimmten Kern zur Ausführung; `Sharded<T>` hält auf einem dedizierten Thread pro Kern eine `!Send`-Dienstinstanz vor und bietet Einpunkte für zwischenkernige Aufrufe. `Sharded` nutzt die internen `SpawnInbox`-Instanzen und den Weck-Slot `WakeSlot` jedes Shards direkt, ohne Umweg über `SpawnHub` oder `WakeMatrix`. Alle diese Pfade übergeben nur Ownership und teilen keinen Task-Zustand.

## Kernmerkmale

- Träge allozierte gerichtete SPSC-Matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokiert lediglich `core_cnt²` Stück `CachePad<LazySpscRing<T>>`-Header; die Slot-Arrays werden erst beim ersten Schreiben allokiert. Nicht kommunizierende gerichtete Paare und ungenutzte Diagonalelemente belegen keinen Slot-Speicher. `CachePad` ist auf x86_64 und aarch64 auf 128 Byte ausgerichtet, sodass benachbarte gerichtete Paare keine Cache-Line-Contention verursachen. Die Matrix ist `!Sync`; `split` liefert pro Kern einen eindeutigen `CoreEndpoint`; Endpunkte sind `Send`, aber `!Sync`, was garantiert, dass jeder Ring genau einen Produzenten- und einen Konsumenten-Thread aufweist.
- Segmentierte, ungeboxte MPSC-Eingangsbox: `MpscInbox<T>` speichert Werte direkt in `hio_queue::MpscSeg<T>`, ohne Allokation vor dem ersten Einstecken; bei stabilem Verkehr werden 64-Slot-Blöcke wiederverwendet und zwei Reserveblöcke gehalten, pro Nachricht wird kein Boxing mehr vorgenommen. Beim Einstecken wird zuerst `pending_cnt.fetch_add(1, Release)` ausgeführt, dann der Wert geschrieben – die Neuprüfung am Sleep-Flanken-Rand verpasst kein Element, das gerade publiziert wird; `try_pop` führt nach dem Auslesen `fetch_sub(1, Release)` aus, bei einem belegten, aber noch nicht publizierten Element wird zurückgewichen statt Leerlauf durchlaufen, `trim_spare` gibt Reserveblöcke zurück. Die Producer-Handles `MpscPush<'_, T>` und `InboxTx<T>` implementieren `Sync` für geteilte Schreibzugriffe mehrerer Producer; `InboxRx<T>` und `MpscInbox` stellen über den einbayerischen, lockfreien Weck-Slot `InboxWaker` null-Polling-`recv_async` und `drain_async` bereit.
- Sleep-Edge-Weckung: `CoreWakeGate<R>` koordiniert beide Seiten über vier Zustände – `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`. Die Zustandsmaschine wiederverwendet `hio_queue::SleepGate` und schließt mit dem Executor und anderen hio-Komponenten dieselbe Dekker-Edge. Der Producer veröffentlicht zuerst die Nachricht, führt dann ein `light_barrier` aus und liest den Zustand; nur die schmale Kante `CORE_SLEEPING -> CORE_PENDING` löst `RemoteWake` in den Kernel aus, und erst nach der Annahme durch das Backend wird `CORE_NOTIFIED` gesetzt. Ein Producer, der auf `CORE_PENDING` stößt, wartet auf die Bestätigung dieser Claim-Phase und interpretiert keinen ungelieferten Claim als notified; bei einem Weck-Fehler wird die Kante auf `CORE_SLEEPING` zurückgesetzt, sodass der nächste Producer (oder der Aufrufer bei einem Retry) die Weckung erneut einleitet. Der Consumer ruft in `prepare_sleep` zunächst in den Sleep-Zustand (diese Operation umfasst ein prozessweites Write-Buffer-Flush), prüft dann die Queue erneut und darf nur bei tatsächlichem Work-Defizit suspendieren; nach Rückkehr aus der Suspendierung wird `finish_sleep` aufgerufen. `WakeMatrix<R>` hält pro Kern eine cache-line-aligned Gate; Zustände lassen sich über `new` unabhängig anlegen oder über `new_with_state` das `CoreState` des Executors teilen.
- Fernausführung von `!Send`-Futures: Die Constraints von `SpawnClient::spawn_on` sind `F: AsyncFnOnce() -> T + Send + 'static` und `T: Send + 'static`; die Closure-Umgebung und die Ausgabe müssen threadübergreifend sein, das vom Closure im Zielkern konstruierte Future kann `!Send` sein und `Rc`, `Cell`, `RefCell` halten. Der Zielkern führt das Closure aus, nachdem der Thread in `CoreContext` eingetreten ist, und plant das Future mit `try_spawn_local` ein; Panics werden abgefangen und in `MeshError::TaskPanicked` umgewandelt. Das Ergebnis wird über `RemoteJoinHandle<T>` zurückgegeben – dieser Handle basiert auf dem lockfreien Einzelwert-Kanal `hio_queue::Oneshot`, beim Publizieren des Ergebnisses auf dem Zielkern wird nicht blockiert; das Warten kann auf dem Ursprungskern, einem dritten Kern oder in einem externen Executor erfolgen. Das Verwerfen des Handles löst nur das Warten auf, nicht aber die Aufgabe. Die Aufgabe wird zuerst eingesteckt, dann wird aufgeweckt; `spawn_on` gibt daher `(RemoteJoinHandle<T>, Result<()>)` zurück: die äußere Ebene zeigt lediglich an, dass nicht eingesteckt wurde, die innere Ebene berichtet über das Weckergebnis der eingesteckten Aufgabe. Bei fehlgeschlagenem Wecken wird `MeshError::WakeFailed` zurückgegeben – die Aufgabe bleibt in der Eingangsbox, der Handle bleibt gültig; der Aufrufer nutzt `SpawnClient::notify` zum erneuten Wecken und awaitet anschließend den Handle wie gewohnt, um das Ergebnis zu erhalten, ohne erneutes Einstecken, das Ergebnis geht nicht verloren.
- Symmetrischer Sharded-Container: `Sharded<T>` konstruiert für jeden Kern auf einem dedizierten Thread eine `!Send`-Dienstinstanz; `invoke_on` / `invoke_on_all` / `map_reduce` führen zwischenkernige Aufrufe aus und aggregieren die Ergebnisse, `stop` leert die Aufgaben zuerst und räumt dann die Shards nacheinander auf. `invoke_on` sendet nur eine Weckung: nachdem die Aufgabe in die `SpawnInbox` des Shards geschrieben wurde, markiert der eigene Root-Waker des Shards das Ziel-Future und weckt den Loop gleichzeitig. Shard-Loop und Stopp-Signal teilen denselben internen lockfreien Weck-Slot `WakeSlot`; beim Ersetzen des alten Wakers wird die alte Box nur an die Retirement-Liste gehängt und erst bei der Destruktion des Slots freigegeben. Die Starteintrittspunkte sind dreistufig: `start_with` startet mit einem Einheitparameter, `start_with_arg` nimmt Kernparameter entgegen, `start_with_enter` installiert nach der Antriebsinitialisierung einen Eintrittswächter, der mit den Worker-Threads bis zum Ausscheiden lebt und `init` sowie alle Aufrufe abdeckt; `start_with_enter_tick` lässt den Shard-Executor den Timer-Takt des Aufrufer-Runtimes beibehalten. `core_cnt`, `stop` und `stop_blocking` ermitteln die Shard-Anzahl bzw. schließen asynchron oder synchron.
- Socket-Verteilung: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` legt Kernanzahl, Ringkapazität, Weckmatrix und Auswahlstrategie fest; `split` liefert pro Kern einen `SockCorePort` sowie die geteilten Instanzen `Arc<CoreLoadTable>` und `Arc<WakeMatrix<R>>`. `CoreLoadTable` enthält pro Kern eine cachezeilenalignierte `AtomicU32`; `SelectPolicy::PowerOfTwo` führt nur zwei lockere Lesezugriffe aus und wählt das Ziel in konstanter Zeit aus, `RoundRobin` verwendet einen port-privaten Cursor, `LeastLoaded` scannt linear; die Zufallsquelle ist `fastrand::Rng`, der Seed wird vom Aufrufer gestellt. Bei jeder Verteilung besetzt `OwnedConnGuard::acquire` zunächst den Ziel-Lastslot; bei vollem Ring, Abbruch oder Schließung wird mit der Destruktion des Envelopes automatisch zurückgerollt. Der Zielkern erhält `AdoptedSock<S>` über `try_recv_from` oder `drain_inbox`; während des Socket-Lebenszyklus bleibt die Lastzählung aktiv, nach Freigabe des Guards wird die Kernzählung um eins dekrementiert und bei fehlenden weiteren Verbindungen auf null gesetzt. `dispatch_to` übergibt direkt an den angegebenen Kern, `try_recv_envelope_from` holt das mit Guard versehene `SockEnvelope<S>` ab; `new_from_remote_li` errichtet den Dispatcher direkt über kernspezifische Weckhandles, `load_table` / `wake_gate` / `has_pending` stehen Worker-Threads zur Abfrage zur Verfügung.

## Dateianordnung

- `src/lib.rs`: Moduldeklarationen, Crate-Root-Re-Exports, Crate-Dokumentation und globale Lint-Beschränkungen.
- `src/error.rs`: Fehler-Enum-varianten von `MeshError` und der `Result<T>`-Alias.
- `src/spsc.rs`: `MeshSpscMatrix` und der Kern-Endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` und der Produzent-Handle `MpscPush`.
- `src/wake.rs`: Die vier Zustände der `CoreWakeGate`-Edge und `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` sowie auf `hio_queue::Oneshot` basierender `RemoteJoinHandle`.
- `src/sharded/`: Symmetrischer Sharded-Container `Sharded<T>`, enthält pro Shard eine Eingangsbox, einen Weck-Slot, die Start-Handshake-, Stopp-Signale und die Worker-Thread-Lebenszyklusverwaltung; die Worker-Thread-Stack-Untergrenze entspricht der Runtime.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` und `SelectPolicy`.
- `examples/spawn_dispatch.rs`: Vollständiges Beispiel zur Fernausführung von `!Send`-Futures und Socket-Dispatching pro Kern.

## Verwendung und Schnittstellen

Das folgende vollständige, ausführbare Beispiel entspricht `examples/spawn_dispatch.rs`:

```rust
//! `!Send`-Futures auf Worker-Kernen ausführen und Sockets über die Mesh-Kerne verteilen.

#![expect(
  clippy::disallowed_methods,
  reason = "the example dispatches with real threads and a std mpsc channel"
)]
use std::{
  cell::Cell,
  error::Error,
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::{IoResult, RemoteWake};

/// Fern erzeugte Worker-Kerne empfangen.
const SPAWN_CORE: usize = 0;

/// Anzahl der an den Dispatcher übergebenen Sockets.
const CONN_CNT: usize = 16;

/// Anzahl der vom Dispatcher abgedeckten Kerne.
const CORE_CNT: usize = 3;

/// Ring-Kapazität: Jedes verteilte Socket passt hinein, kein Rollback bei vollem Ring.
const RING_CAP: usize = CONN_CNT;

/// Budget für Jobs und Tasks pro Worker-Runde.
const BUDGET: usize = 32;

/// Simuliert einen linearen Socket: Nicht `Copy`, wird daher beim Dispatch wie ein echter Descriptor bewegt.
struct MockUnboundSock {
  /// Eindeutige Identifikation, die den File-Descriptor ersetzt.
  fd_id: usize,
}

/// Deterministische Peer-Adresse, abgeleitet aus der Socket-Identifikation.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wake-Handle, unterlegt von einer unbegrenzten Queue.
///
/// Weckungen, die zwischen Sleep-Reabfrage und Suspendierung gesendet werden, verbleiben in der Queue, daher
/// blockiert der Worker nicht auf bereits erfolgten Benachrichtigungen.
#[derive(Clone)]
struct ParkWake {
  /// Suspendierten Worker-Thread wecken.
  tx: Sender<()>,
}

impl ParkWake {
  /// Receiver-Ende des Worker-Threads und zugehöriges Handle anlegen.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Handle für einen Kern anlegen, der nie suspendiert.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Local-Task-Waker, der die Suspendierung des wartenden Threads aufhebt.
struct ThreadWake {
  /// Thread, der in `block_on` blockiert.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// `fut` im Aufrufer-Thread bis zum Abschluss treiben.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Geparaste Jobs und Local-Tasks eines einzelnen Kerns leeren, bis `stop` gesetzt ist.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` führt zunächst die geparkten Jobs aus, dann unter der Full-Barrier des Sleep-Gates
    // werden Inbox und lokale Queue neu geprüft, bevor Suspendierung erlaubt wird.
    let may_park = worker.run_step(BUDGET, || ctx.has_queued());
    ctx.drive_budget(BUDGET);
    if may_park {
      if !ctx.has_queued() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep();
    }
  }
}

/// `!Send`-Future auf `SPAWN_CORE` ausführen und das Ergebnis erwarten.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Das innere Ergebnis berichtet über das Weckergebnis der eingesteckten Aufgabe; selbst bei erneutem Weckversuch bleibt der Handle gültig.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Zwei `Rc<Cell>`-Lokale machen das Future `!Send`; beide werden ausschließlich
      // im Worker-Kern erstellt und genutzt, nie im Aufrufer-Thread.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Suspendierten Worker-Thread freigegeben, damit seine Schleife die Stopp-Flag wahrnimmt.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Simulierte Sockets per Power-of-Two-Zufallsauswahl verteilen und Load-Freigabe prüfen.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Kern 0 agiert als Akzeptor: Jeder Socket wird per Power-of-Two
  // -Strategie gewählt und über den gerichteten Ring des Zielkerns transportiert.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Jeder Port leert die an seinen Kern adressierten Sockets.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Annimierte Sockets verwerfen, alle Guards freigeben und die Load-Tabelle auf null setzen.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Designhintergrund

Cross-Core-Kommunikation verfolgt zwei gängige Ansätze: eine gemeinsame globale Queue oder pro Kernpaar einen dedizierten Kanal. Die globale Queue erfordert globale Synchronisation – je mehr Kerne, desto höher die Kontention. Dedizierte Kanäle beschränken die Kontention auf ein Kernpaar, aber der Slot-Speicher für `core_cnt²` Ringe kann den tatsächlichen Kommunikationsaufwand um ein Vielfaches übersteigen. `hio_mesh` erhält die lockfreie Eigenschaft dedizierter Kanäle, verschiebt die Slot-Allozierung jedoch auf den ersten Write: Die Fixkosten betragen nur `core_cnt²` Ring-Header und `core_cnt` Wake-Gates, die tatsächlichen Kosten skalieren mit der Anzahl aktiver gerichteter Paare. Inaktive Kernpaare allozieren weder Slots noch verursachen sie Cache-Line-Kontention.

Das Sleep-Edge-Design adressiert die asymmetrischen Kosten beider Seiten. Der Producer führt pro Message nur ein `light_barrier` und einen Zustandsread aus; bei `CORE_RUNNING` oder `CORE_NOTIFIED` wird kein Syscall ausgelöst. Der Consumer führt pro Suspendierung nur ein `heavy_barrier` aus, und die Queue-Reabfrage nach dem Betreten des Sleep-Zustands schließt das Lost-Wakeup-Fenster. Nur der Producer, der den Claim von `CORE_SLEEPING` nach `CORE_PENDING` setzt, ruft die Backend-Weckung auf; erst nach der Backend-Annahme wird `CORE_NOTIFIED` veröffentlicht. Bei Fehlschlag wird der Zustand auf `CORE_SLEEPING` zurückgesetzt, und die Benachrichtigung eines Folge-Produzerns leitet die Weckung erneut ein. Ein Producer, der einen in-flight-Claim auf `CORE_PENDING` antrifft, wartet auf seine Bestätigung, bevor er weiter entscheidet – eine Kante „geclaimed, aber nie zugestellt" wird nie als notified interpretiert. Die Gates sind pro Kern cache-line-aligned aufgeteilt, sodass eine Benachrichtigung eines Producers den Sleep-Zustand benachbarter Kerne nicht invalidiert.

Das Socket-Placing nutzt eine Zwei-Kern-Zufallsauswahl: Pro Dispatch werden lediglich die relaxed Zähler zweier Kerne gelesen und der leichtere ausgewählt; ein globaler Lock oder ein atomares Snapshot aller Kerne ist nicht erforderlich. Die Zähler in `CoreLoadTable` sind jeweils unabhängig; das Auswahlergebnis ist lediglich ein Placement-Hinweis und kein Synchronisationspunkt. Die eigentliche Korrektheit wird durch `OwnedConnGuard` gewährleistet: bei vollem Ring, Abbruch und Schließen wird beim Drop der Envelope genau eine Besetzung zurückgerollt. Der Selektor-Zustand bleibt port-lokal im Kern; `PowerOfTwo` und `RoundRobin` arbeiten in konstanter Zeit, `LeastLoaded` scannt linear.
