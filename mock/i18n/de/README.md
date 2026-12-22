# hio_mock

hio ist das deterministische Chaos-Backend; es bietet für eine Single-Core-Ereignisschleife reproduzierbare Fehlerinjektion, ein rein speicherbasiertes Dateisystem und Netzwerk sowie eine manuell vorangetriebene Uhr. Es legt das Einreichen, Abschließen, Abbrechen und Zurückgewinnen von Completion-Operationen in dieselbe Testschleife, sodass Pfade wie Zero-Copy, Buffer-Leihe und Seitenrückgewinnung ohne einen realen Kernel wiederholt verifiziert werden können.

## Leistungsbewertung

${ ./bench.md }

## Kernmerkmale

- Ein-Kern-Fehlerinjektion: Alle Operationen werden auf dem Treiber desselben Threads eingereiht; aus dem Seed werden Vollendungen in falscher Reihenfolge, Kurzübertragungen, Erschöpfung verwalteter Puffer und verspätete Vollendungen injiziert.
- Geseitige Slot-Tabelle: `PagedSlab` fasst 64 in-Transit-Slots in 4-KB-Seiten zusammen; vollständig leere Seiten werden anhand des exponentiell gleitenden Durchschnittswasserstands bei periodischer oder manueller Rückgewinnung freigegeben; die Rückgewinnung hebt `gen_floor` an, verspätete Vollendungen treffen nicht auf wiederverwendete Slots.
- Zweistufiges Zero-Copy: `tcp_send_zc` erhält zunächst eine Completion mit `MORE`, der Puffer bleibt weiterhin vom Kernel gehalten; erst danach weckt `NOTIF` die Task und gibt denselben Block zurück; wenn die Task verworfen wird, belässt das Token `hio_slab::RawGuard` den Besitz im Slot, und erst beim Eintreffen der Benachrichtigung wird er freigegeben.
- Fähigkeitsabgleich: `cap()` deklariert nur die tatsächlich implementierten Fähigkeiten; das In-Memory-Netzwerk besitzt keinen Kernel-TLS-Deskriptor, daher ist `ktls` falsch.
- Reines In-Memory-Backend: `MockFs` speichert den Verzeichnismbaum und die Dateiinhalte, `MockNet` verbindet Stream-Endpunkte über Byte-Ringe; Datagramme unterstützen Bulk-Sende/Empfang, Segment-Offloading, verbundene Sende/Empfang (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL und Bits für explizite Konstantenverstopfung.
- In-Memory-Signal-Injection: `SignalState` verwaltet `MockSignal`-Abonnements über eine freie Slot-Liste, `inject_signal` und `inject_signal_err` liefern per Signal-Bitmaske Latch-Ereignisse und Fehler aus, zwischen aufeinanderfolgenden `await`s gehen keine Ereignisse verloren, ohne Systemaufrufe und atomare Instruktionen.
- Manuelle Uhr: `MockClock` liest keine Betriebssystemzeit; der Testlauf schreitet schrittweise vor, jeder Schritt treibt die Uhr um genau eine Millisekunde.
- Seed-reproduzierbar: Derselbe `ChaosCfg`-Seed erzeugt dieselbe Fehlersequenz; Zähler und Slot-Seitenveränderungen können Schritt für Schritt abgeglichen werden.

## Dateiaufbau

| Datei                    | Inhalt                                                                                                   |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modul-Exports; alle öffentlichen Schnittstellen werden vom Paketstamm importiert.                        |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` und Zufallsströme.                              |
| `src/clock.rs`           | `MockClock` und die Nanosekunden-Konstante pro Millisekunde.                                             |
| `src/wake.rs`            | `MockWake`, threadlokale Weck-Eintragung und Treiber-Nummer.                                             |
| `src/signal.rs`          | `SignalState`, `MockSignal` und freie Slot-Liste für Signal-Slots.                                |
| `src/topo.rs`            | `MockTopo` und die feste 12-Prozessor-Topologie.                                                         |
| `src/fs/`                | `MockFs` In-Memory-Verzeichnisbaum und `MockFile`-Handles.                   |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | In-Memory-Implementierungen von `FsExtDriver` und `FsBulkDirDriver`. |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` und `MockUnboundSock`.                            |
| `src/net_ext.rs`         | Tuning, Peek und gehashte Datagramme für `NetExtDriver`.                   |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simulationen von `ProcSpawnDriver`, `ShmDriver` und `TtyDriver` sowie `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simulationen von `MountWatchDriver`, `WatchDriver` und `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` und erweiterte Fehlerinjektionszähler.        |
| `src/driver/`            | `MockDriver`, `MockPlatform`, Operationswarteschlangen und verschiedene asynchrone Tasks.                        |
| `examples/mock_chaos.rs` | Vollständiges Demo: Topologie, Null-Kopie, Abbruch, Dateien, Pufferverleih, Seitenrückgewinnung und Uhr. |

## Verwendung und Schnittstellen

```rust
//! Treibt das deterministische Chaos-Backend auf einem Single-Thread: erkundet die simulierte Topologie, sendet mit zweistufigem Zero-Copy,
//! bricht das Future ab, während der Kernel den Puffer noch hält, streamt die simulierte Datei in den simulierten Socket,
//! leiht einen verwalteten Empfangspuffer und schrumpft 4-KB-Slot-Seiten.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its scenario report to stdout"
)]

use core::num::NonZeroU32;
use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IntoPathView, IoDriver, NetDriver, OpenOpt, Placement,
  Platform, SendFileDriver, TcpDriver, Topology,
};

/// Der Seed für den reproduzierbaren Fehlerstrom.
const SEED: u64 = 0x5eed_cafe;
/// Die Nutzlast der Zero-Copy-Demo.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Die Nutzlast zum Schreiben in die simulierte Datei.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Die Nutzlast für den verwalteten Empfang.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Die Anzahl Nanosekunden in einer simulierten Millisekunde.
const NS_PER_MS: u64 = 1_000_000;
/// Die Anzahl der in der Seiten-Schrumpfungs-Demo eingereichten Slots, mehr als zwei 4-KB-Seiten.
const BURST_CNT: usize = 130;

/// Pollt `fut` zwischen Schleifenschritten, bis es abgeschlossen ist.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// Gibt die Topologie von 12 CPUs und zwei Knoten sowie eine Kernplatzierung aus.
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// Führt einen zweistufigen Zero-Copy-Versand aus und gibt denselben Pufferblock zurück.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Erste Phase: Der Kernel stellt `MORE` zu und behält den Puffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Zweite Phase: `NOTIF` weckt das Future und gibt denselben Pufferblock zurück.
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// Verwirft das Zero-Copy-Future, während der Kernel den Puffer noch hält.
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // Das Future ist verschwunden, aber der Slot hält den Puffer weiterhin.
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// Schreibt in die simulierte Datei, reserviert Speicherplatz und streamt sie in den simulierten Socket.
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(
    driver,
    driver.file_open(Path::new("/mock.bin").into_path_view(), opt),
  )
  .expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// Leiht einen verwalteten Empfangspuffer und toleriert die injizierte Erschöpfung.
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// Füllt mehrere Slot-Seiten und gibt dann die freien Seiten an den Allokator zurück.
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // Wartet auf die verspätete Completion der zurückgewonnenen Seite, bis sie eintrifft und verworfen wird.
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// Liest zwei Uhren und treibt die Treiberzeit manuell voran.
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// Gibt die von der Chaos-Engine gesammelten Zähler aus.
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(NonZeroU32::new(2).unwrap())
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

Vollständige lauffähige Demo unter [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Schnittstellen

### Treiber und Plattform

`MockPlatform` implementiert `Platform`: `probe_topo` liefert `MockTopo`, `new_driver` liefert Treiber und Weck-Handle; die assoziierten Typen `Topo`, `Wake` und `Driver` sind `MockTopo`, `MockWake` und `MockDriver`.

`MockDriver` hält den gesamten Zustand des Testlaufs und darf nur im erzeugenden Thread verwendet werden.

- `new` / `with_chaos`: Erstellt einen ruhigen Treiber gemäß `DriverCfg` oder mit expliziter Chaos-Konfiguration; beide geben `Rc<Self>` und `MockWake` zurück. Eine ungültige `DriverCfg`-Geometrie wird bereits vor der Registrierung jeglicher Treiberzustände mit `InvalidInput` abgelehnt.
- `tick`: Führt die Zwischenspeicher-Warteschlange in die in-Transit-Liste ein und schreitet einen Schritt vor; liefert die Anzahl in diesem Schritt vollendeter Operationen.
- `advance_clock` / `now_ns`: Manuell die Simulationszeit voranbringen oder die simulierte Zeit lesen.
- `chaos_stat`: Zähler-Snapshot abrufen.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: Anzahl in-Transit-Slots, 4-KB-Seiten, Generations-Floor und kumulative Anzahl rückgewonnener Seiten.
- `raw_wait_slot_cnt`: Anzahl der Roh-Bereitschaftswarteschlitze; null bedeutet, dass keine Schlitze verloren gegangen sind.
- `tcp_pair` / `uds_pair`: Erzeugt ein Paar verbundener Stream-Endpunkte.
- `set_direct_io`: Legt fest, ob ungepufferte Opens akzeptiert werden.
- `take_wake_cnt` / `take_wake_record`: Lokale Weck-Eintragungen lesen und auf Null setzen; Letzterer gibt außerdem den zuletzt im Besitzerthread über `wake_from_core` registrierten Quellkern zurück.
- Implementiert `Clock`: `now_ns` wird an die simulierte Uhr weitergeleitet.
- Implementiert `IoDriver`: `flush_submit` verschiebt die Staging-Warteschlange, `submit_wait` treibt nur einen virtuellen Schritt voran und ignoriert `timeout`, `reclaim_idle` gewinnt sofort freie Seiten zurück, `local_wake` gibt ein Wake-Handle zurück, das auf diese Schleife zeigt. Mock parkt keine echten Threads: Netzwerk- und Dateizustand gehören ausschließlich dem Eigentümer-Thread, zwischen zwei Schritten gibt es keine externe Quelle, die eine Operation abschließen könnte; ein Remote-Wake ruft lediglich `unpark` für den Eigentümer-Thread auf, beobachtbar ist es erst nach echtem Parken. Echtes Blockieren würde außerdem den Determinismus zerstören und Miri an der Prüfung hindern; daher muss der Aufrufer in der Wartesemantik die Completion pollen und erneut vorantreiben, was nicht als blockierende Semantik des Kernel-`submit_wait` zu verstehen ist.
- Implementiert zugleich `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` und `FsDriver`, wobei Datei- und Socket-Anfragen in dieselbe in-Transit-Liste eingereiht werden.

### Chaos-Konfiguration und Zähler

`ChaosCfg` beschreibt die Fehlerrate; Prozentfelder werden bei `with_*`-Methoden auf 100 beschnitten.

- `seed`: Seed für den reproduzierbaren Zufallsstrom.
- `reorder_pct`: Prozentanteil der Vollendungen in falscher Reihenfolge.
- `short_io_pct`: Prozentanteil der abgeschnittenen Übertragungen.
- `short_max_len`: Maximale Byteanzahl für Kurzübertragungen.
- `enobufs_pct`: Prozentanteil der fehlgeschlagenen Zuweisungen verwalteter Puffer.
- `zc_notif_delay_max`: Maximale Anzahl an Delay-Ticks vor der Zero-Copy-Benachrichtigung; der Typ garantiert Nicht-Null.
- `stale_cqe_pct`: Prozentanteil der injizierten verspäteten Vollendungen.
- `reclaim_every_tick`: Alle wie viele Ticks eine Rückgewinnung von Leerseiten, null bedeutet deaktiviert.
- `new`: Ruhige Konfiguration ohne Fehlerinjektion; `Default` ist äquivalent zu `new(0)`.
- `stress`: Hochlast-Konfiguration mit 40 % Reihenfolge-Fehler, 35 % Kurzübertragungen, Kurzübertragungs-Grenze 64 Bytes, 15 % Erschöpfung, 3 Ticks Benachrichtigungsverzögerung, 30 % verspätete Vollendungen, Rückgewinnung alle 16 Ticks.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: Einzelne Felder überschreiben.

`ChaosStat` speichert Zähler: `submit_cnt` Einreichungen, `complete_cnt` Abschlüsse, `reorder_cnt` Umordnungen, `short_io_cnt` Kurzübertragungen, `enobufs_cnt` Erschöpfungsvorfälle (sowohl Pool-Erschöpfung als auch injizierte Erschöpfung werden gezählt), `zc_more_cnt` Erstabschlüsse mit `MORE`, `zc_notif_cnt` Benachrichtigungsabschlüsse, `cancel_cnt` verwerfene In-Flight-Aufgaben, `orphan_drop_cnt` freigegebene Waisen-Slots (sowohl Waisen-Slots bei Abschluss als auch nicht adoptierte Endpunkte beim Drop eines beliebigen Threads werden gezählt), `stale_cqe_injected_cnt` injizierte verspätete Abschlüsse, `stale_cqe_ignored_cnt` verworfene verspätete Abschlüsse, `reclaim_page_cnt` reclaimer Seiten.

`is_enobufs` prüft, ob ein Fehler die injizierte Erschöpfung bezeichnet: Er ist als `OutOfMemory` klassifiziert und der Systemcode entspricht der Injektionsmarkierung `105`. Der Fehlerwert wird ohne Allokation erzeugt; Pool-Erschöpfung und injizierte Erschöpfung liefern denselben Fehler.

### Topologie

`MockTopo` simuliert 2 NUMA-Knoten, jeder mit 2 Leistungskernen und 2 Effizienzkernen; jeder Leistungskern besitzt 2 Hyperthread-Brüder, insgesamt 12 logische Prozessoren.

- `new` / `with_cpu_li` / `Default`: Konstruiert die Standardtopologie oder eine aus der vom Aufrufer gelieferten Prozessorliste.
- `reset_pin`: Leert die Kern-Zuweisungs-Eintragung des aktuellen Threads.
- `Topology`: `probe` liefert die feste Topologie, `allowed_cpu_li` liefert die Prozessorliste, `pin_current` protokolliert den aktuellen Prozessor, `pin_verify` prüft die Zuordnung.

### Wecken

`MockWake` ist ein Thread-übergreifender Weck-Handle und implementiert `RemoteWake`.

- `wake` / `wake_from_core`: Im Besitzerthread wird der Zähler inkrementiert, `wake_from_core` protokolliert zusätzlich den Quellkern; in anderen Threads rufen beide nur `Thread::unpark` auf und ändern die Eintragstabelle nicht.
- Weckungen, die nach der Treiber-Zerstörung eintreffen, erzeugen keine neue Eintragung; die threadlokale Eintragstabelle hinterlässt keine Reste.
- `MockDriver::take_wake_record` liest Zähler und letzten Quellkern und setzt beide auf Null; `take_wake_cnt` liefert nur den Zähler und setzt ihn ebenfalls zurück.

### Uhr

`MockClock` ist eine monotone Uhr, die keine Betriebssystemzeit liest.

- `new`: Steht auf dem Nullpunkt.
- `now_ns` / `tick_cnt`: Aktuelle Nanosekunden und durchgeführte Schrittzahl.
- `advance` / `advance_ns`: Voranbringen um Zeitintervall oder Nanosekunden, mit Sättigungsverrechnung.
- `step_tick`: Voranbringen um gegebene Nanosekunden und die Schrittzahl um eins erhöhen.
- `Clock::now_ns`: Namegleiche Intrinsik-Methode, wird an denselben Wert weitergeleitet.

### Dateisystem

`MockFs` ist die reine In-Memory-Implementierung hinter `FsDriver`: Stammverzeichnis ist `/`, Pfade werden an `/` und `\` aufgespalten und `.` sowie `..` aufgelöst, jede geöffnete Datei entspricht einem Handle, Verzeichnislisten sind nach Name sortiert. `MockFile` ist ein nummeriertes Handle und implementiert `Debug`.

- Beim Öffnen werden `direct`, `create`, `create_new` und `truncate` geprüft; der Elternpfad muss ein Verzeichnis sein. Bei exklusiver Erstellung führt ein bereits belegter Name (einschließlich hängender symbolischer Links) zu `AlreadyExists`, und der letzte Pfadabschnitt wird nicht als Link aufgelöst.
- Das Öffnen im reinen Anhängemodus gewährt Schreibrechte; Schreibvorgänge erfolgen stets am Dateiende. Neu erstellte Dateien verwenden die vom Aufrufer übergebenen Berechtigungsbits, ohne die umask des Hosts anzuwenden; ein erneutes Öffnen ändert bestehende Berechtigungen nicht.
- Lese- und Schreibzugriffe prüfen die Berechtigungen gemäß dem beim Öffnen festgelegten Modus; Schreibvorgänge im Anhängemodus erfolgen am Dateiende; nichtleere Schreibvorgänge erweitern die Datei um null Bytes; leere Schreibvorgänge geben null zurück, ohne Länge und Zeitstempel zu ändern; `file_alloc` reserviert nur Kapazität; `file_set_len` passt die Länge an; Längen jenseits des Adressraums werden abgelehnt, und ein Fehlschlagen der Reservierung führt zu „Speicher nicht verfügbar".
- Ein registrierter Roh-Handle behält den beim Registrieren festgelegten Öffnungsmodus und die Inode-Existenz bei; er kann nur einmal übernommen werden, und das Schließen nach der Übernahme gibt die ursprüngliche Referenz frei.
- Verzeichnisoperationen umfassen Erzeugen, rekursives Erzeugen, Datei-Löschen, leeres Verzeichnis löschen, Umbenennen, Verzeichnis-Synchronisieren und Auflisten; das Stammverzeichnis kann weder gelöscht noch umbenannt werden, Umbenennen darf ein Verzeichnis nicht in einen eigenen Unterverzeichnisbaum verschieben.
- Pfade, die keine gültige UTF-8 sind, Adressraum-Überläufe und nicht-leere Verzeichnisse werden auf entsprechende `io::ErrorKind`-Werte abgebildet.

Der assoziierte Typ `File` von `FsDriver` ist `MockFile`; die Methoden umfassen `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` sowie `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver::send_file_raw` liest den angegebenen Bereich aus einer simulierten Datei und schreibt in einen Stream-Endpunkt; liefert die tatsächliche Byteanzahl zurück.

### Pufferpool und Sockets

`MockBufPool` wird von `NetDriver::buf_pool_new` erstellt und speichert eine feste Anzahl nullinitialisierter Blöcke.

- `total_cap` / `buf_len` / `free_cnt`: Gesamtanzahl der Blöcke, Byteanzahl pro Block und aktuelle freie Anzahl.
- Ein Fehlschlag beim Blockabruf meldet `ENOBUFS`; eine injizierte Erschöpfung führt zum selben Fehler. `buf_acquire` und die einzelnen verwalteten Empfangspfade teilen denselben Injektionszähler, daher ist die Pool-Erschöpfung beim verwalteten UDP-Empfang im Mock ebenfalls sichtbar.
- `MockManagedBuf` ist ein verleihener Block: `as_slice` liefert den initialisierten Präfix, `cap` die Gesamtkapazität des Blocks; implementiert `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` und `SetLen`; bei der Destruktion wird der Block in den Pool zurückgegeben.

`MockSock` ist ein beim Treiber registriertes Socket-Handle. `MockUnboundSock` ist ein vom Treiber geöffnetes Handle, das noch nicht an die Ereignisschleife übergeben wurde; `sock_adopt` prüft Treiber und Eigentümer-Thread, fremde Handles melden `Unsupported`; ein akzeptiertes, aber nicht adoptiertes Handle schreibt seine Endpunktnummer unabhängig davon, ob es im aktuellen Thread oder in einem anderen Thread zerstört wird, in die gemeinsame Freigabewarteschlange des Treibers, und der Treiber gibt es im nächsten Schritt frei; dies erfüllt den `Send`- und linearen Ownership-Vertrag von `UnboundSock`.

Die Methoden von `NetDriver` sind `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` und `sock_close`; die beiden Methoden zur Übernahme von Standard-Bibliotheks-Sockets liefern `Unsupported`.

`TcpDriver` überschreibt `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` und `tcp_shutdown`; `tcp_connect_with` stellt zunächst die Verbindung her und sendet anschließend den Puffer. Bei über einen Platzhalter-Listener akzeptierten Verbindungen dient das vom Client dialte Ziel als lokale Adresse; bei Erschöpfung der temporären Ports meldet die Bindung `AddrInUse`. Ein `accept` auf einem Stream-Socket, bei dem `listen` nicht aufgerufen wurde, endet mit `InvalidInput`.

`UdpDriver` überschreibt `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` und `udp_send_gso`, dazu nicht blockierende `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` und `try_send_gso`. `udp_recv_meta_from` und der Batch-Pfad melden dieselben Metadaten: `len` überschreitet die Empfangspufferkapazität nicht, `truncated` kennzeichnet ein beschnittenes Datagramm, die Segmentgröße und die ECN-Bits bleiben unverändert; der Standard-`udp_recv_managed_from` holt Blöcke über `buf_acquire` und teilt sich die Erschöpfungs-Injektion mit anderen verwalteten Blockabrufen. Die Standard-Segmentlast beträgt 1472 Byte, temporäre Datagramm-Porte werden ab 50000 vergeben, bei Erschöpfung meldet das Binden `AddrInUse`.

`UdsDriver` deckt `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` und `uds_shutdown` ab; die Pfad-Listen-Tabelle stellt sicher, dass ein Pfad nur einmal gebunden werden kann, lokale Adressen werden als unbestimmt dargestellt.

### Erweiterung der Chaos-Simulation

- `ExtChaosCfg` und `ExtChaosStat`: injizieren jeweils Verzeichnisbeobachtungs-Overflow (`watch_overflow_pct`), Reordering (`watch_reorder_pct`), Byte-Lock-Konflikte (`lock_conflict_pct`), UDS-Handle-Quota-Limit (`handle_quota_cap`) und Control-Message-Truncation (`cmsg_trunc_pct`).
- Abdeckungsvertrag: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, Hardlinks, Symlinks, Range-Locks, Timestamps und Vektor-I/O), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` und `TtyDriver`, alle Single-Core ohne Systemaufrufe, für Miri-Striktprüfung ausgelegt.
- Entsprechende Handles: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` gibt den `MockSpawnRecord` für die PID zurück, der das Programm, die Argumente, die Umgebung, das Arbeitsverzeichnis, geerbte Handles, gelieferte Signale und den Suspend-Status erfasst.

## Details zur Leistungsbewertung

${ ./bench/detail.md }
