# hio_mock

De deterministische chaos-backend van hio biedt voor een single-core-eventloop een reproduceerbare foutinjectie, een puur in-memory bestandssysteem en netwerk, en een handmatig voortgeschoven klok. Hij plaatst het indienen, voltooien, annuleren en terugwinnen van op voltooiing gebaseerde bewerkingen in dezelfde testlus, zodat paden zoals zero-copy, bufferuitleen en paginaterugwinning herhaaldelijk kunnen worden geverifieerd zonder een echte kernel.

## Prestatie-evaluatie

${ ./bench.md }

## Kernkenmerken

- Enkelkern foutinjectie: alle operaties worden in de driver op dezelfde thread in de wachtrij geplaatst; per seed worden willekeurige volgorde van voltooiingen, afgekapte overdrachten, beheerde bufferuitputting en vertraagde voltooiingen geïnjecteerd.
- Paginatie-slot-tabel: `PagedSlab` huisvest 64 inloop slots in 4 KB-pagina's; volledig lege pagina's worden bij periodieke of handmatige reclaim vrijgegeven, op basis van een exponentieel gemiddeld waterpeil; reclaims verhoogt `gen_floor`, zodat vertraagde voltooiingen geen hergebruikte slot raken.
- Tweetraps zero-copy: `tcp_send_zc` ontvangt eerst een voltooiing met `MORE`, terwijl de buffer nog door de kernel wordt vastgehouden; daarna wekt `NOTIF` de taak pas en wordt dezelfde buffer teruggegeven; wanneer de taak wordt weggegooid, laat het `hio_slab::RawGuard`-token het eigendom in de slot achter, en pas bij aankomst van de melding wordt het vrijgegeven.
- Capability-afstemming: `cap()` declareert alleen de mogelijkheden van de echte implementatie; het in-memory netwerk heeft geen kernel-TLS-descriptor, daarom is `ktls` onwaar.
- Een back-end volledig in het geheugen: `MockFs` slaat de mapboom en bestandsinhoud op, `MockNet` verbindt stream-eindpunten via een bytering; datagrammen ondersteunen batchgewijs verzenden en ontvangen, segmentatie-offload, verzenden en ontvangen over een verbinding (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL en het bit voor expliciete congestiemeldingen.
- Signaalinjectie op geheugenniveau: `SignalState` onderhoudt `MockSignal`-luisters via een slotvrijlijst, `inject_signal` en `inject_signal_err` latches en injecteert fouten op basis van een signaalbitmap, geen events gaan verloren tussen opeenvolgende `await`s, zonder systeemoproepen en atomaire instructies.
- Handmatige klok: `MockClock` leest geen besturingssysteem-tijd; de testlus vordert per stap, en de driver schuift elke stap exact één milliseconde vooruit.
- Reproduceerbaar via seed: dezelfde `ChaosCfg`-seed levert dezelfde foutvolgorde op; tellers en slot-/paginaveranderingen kunnen stapsgewijs worden vergeleken.

## Bestandsindeling

| Bestand                  | Inhoud                                                                                                  |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Module-exports; alle publieke interfaces worden ingevoerd vanuit het pakkethoofd.                       |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` en een willekeurige stream.                              |
| `src/clock.rs`           | `MockClock` en de nanoseconde-constanten per milliseconde.                                              |
| `src/wake.rs`            | `MockWake`, threadlokale wake-registratie en drivernummering.                                           |
| `src/signal.rs`          | `SignalState`, `MockSignal` en de slotvrijlijst voor signalen.                                |
| `src/topo.rs`            | `MockTopo` en de vaste indeling van 12 processors.                                                      |
| `src/fs/`                | De volledig in het geheugen opgeslagen mapboom van `MockFs` en `MockFile`-handles.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | In-memoryimplementaties van `FsExtDriver` en `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` en `MockUnboundSock`.                            |
| `src/net_ext.rs`         | Optimalisatie, inspectie en hashing van datagrammen via `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simulaties van `ProcSpawnDriver`, `ShmDriver` en `TtyDriver`, evenals `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simulaties van `MountWatchDriver`, `WatchDriver` en `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` en tellers voor uitgebreide foutinjectie.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, operatiewachtrij en diverse asynchrone taken.                        |
| `examples/mock_chaos.rs` | Volledige demonstratie: topologie, zero-copy, annulering, bestanden, bufferhuur, paginareclaim en klok. |

## Gebruik en interface

```rust
//! Drijft de deterministische chaos-backend op één thread aan: detecteert de gesimuleerde topologie, verstuurt met tweetraps zero-copy,
//! annuleert de future terwijl de kernel de buffer nog vasthoudt, streamt het gesimuleerde bestand naar de gesimuleerde socket,
//! leent een beheerde ontvangstbuffer en krimpt 4KB-slotpagina's.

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

/// De seed voor de reproduceerbare foutstroom.
const SEED: u64 = 0x5eed_cafe;
/// De payload voor de zero-copy-demo.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// De payload die naar het gesimuleerde bestand wordt geschreven.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// De payload voor beheerde ontvangst.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Het aantal nanoseconden in één gesimuleerde milliseconde.
const NS_PER_MS: u64 = 1_000_000;
/// Het aantal in de paginakrimp-demo ingediende slots, meer dan twee 4KB-pagina's.
const BURST_CNT: usize = 130;

/// Pollt `fut` tussen lusstappen totdat deze is voltooid.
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

/// Print de topologie van 12 CPU's en twee nodes, en één core-plaatsing.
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

/// Voert een tweetraps zero-copy-verzending uit en geeft dezelfde buffer terug.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Eerste fase: de kernel levert `MORE` af en houdt de buffer vast.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Tweede fase: `NOTIF` wekt de future en geeft dezelfde buffer terug.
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

/// Gooit de zero-copy-future weg terwijl de kernel de buffer nog vasthoudt.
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

  // De future is verdwenen, maar de slot houdt de buffer nog vast.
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

/// Schrijft naar het gesimuleerde bestand, reserveert ruimte en streamt het naar de gesimuleerde socket.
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

/// Leent een beheerde ontvangstbuffer en tolereert geïnjecteerde uitputting.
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

/// Vult een aantal slotpagina's en geeft de vrije pagina's daarna terug aan de allocator.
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
  // Wacht tot een late voltooiing voor een teruggewonnen pagina aankomt en wordt weggegooid.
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

/// Leest twee klokken en schuift de drivertijd handmatig voort.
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

/// Print de tellers die de chaos-engine heeft verzameld.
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

Zie [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) voor een volledige, uitvoerbare demo.

## Interface

### Driver en platform

`MockPlatform` implementeert `Platform`: `probe_topo` geeft `MockTopo` terug, `new_driver` geeft de driver en het wake-handvat terug; de geassocieerde types `Topo`, `Wake` en `Driver` zijn respectievelijk `MockTopo`, `MockWake` en `MockDriver`.

`MockDriver` beheert de volledige toestand van de testlus en mag alleen op de thread die hem heeft aangemaakt worden gebruikt.

- `new` / `with_chaos`: creëert een rustige driver volgens `DriverCfg`, of met een expliciete chaosconfiguratie; beide retourneren `Rc<Self>` en `MockWake`. Een ongeldige `DriverCfg`-geometrie wordt al als `InvalidInput` geweigerd voordat er enige driverstatus wordt geregistreerd.
- `tick`: plaatst de wachtrij in de inlooplijst en vordert een stap; geeft het aantal in deze stap voltooide operaties terug.
- `advance_clock` / `now_ns`: handmatig vorderen of de simulerings-tijd opvragen.
- `chaos_stat`: de tellers-snapshot ophalen.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: aantal actieve slots, aantal 4 KB-pagina's, generatie-vloer en cumulatief aantal hergebruikte pagina's.
- `raw_wait_slot_cnt`: het oorspronkelijke aantal gereedheidswachtslots; nul betekent dat er geen slots lekken.
- `tcp_pair` / `uds_pair`: een paar aangesloten stromeindpunten aanmaken.
- `set_direct_io`: kiest of een unbuffered open wordt geaccepteerd.
- `take_wake_cnt` / `take_wake_record`: de lokale wake-registratie lezen en op nul zetten; de laatste geeft daarnaast de meest recente bronkern terug die via `wake_from_core` op de eigenaars-thread werd geregistreerd.
- Implementeert `Clock`: `now_ns` wordt doorgegeven aan de simuleringsklok.
- Implementeert `IoDriver`: `flush_submit` verplaatst de staging-wachtrij, `submit_wait` zet slechts één virtuele stap vooruit en negeert `timeout`, `reclaim_idle` maakt vrije pagina's onmiddellijk vrij, `local_wake` retourneert een wake-handle die naar deze lus wijst. De mock parkeert geen echte threads: netwerk- en bestandstoestand behoren toe aan de eigenaarsthread, en tussen twee stappen is er geen externe bron die een bewerking kan voltooien; een wake op afstand doet alleen `unpark` op de eigenaarsthread, en die kan alleen worden waargenomen als er echt wordt geparkeerd. Echt blokkeren zou ook de deterministische werking breken en Miri het controleren onmogelijk maken; daarom moet de aanroeper bij de wachtsemantiek op voltooiing pollen en opnieuw voortschrijden, en mag dit niet worden opgevat als de blokkerende semantiek van de kernel-`submit_wait`.
- Implementeert tevens `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` en `FsDriver`, en rangschikt bestands- en socketverzoeken in dezelfde inlooplijst.

### Chaosconfiguratie en tellers

`ChaosCfg` beschrijft de foutpercentages; percentagevelden worden bij instellen via `with_*`-methoden afgekapt op 100.

- `seed`: seed voor de reproduceerbare willekeurige stroom.
- `reorder_pct`: percentage voor willekeurige volgorde van voltooiingen.
- `short_io_pct`: percentage voor afgekapte overdrachten.
- `short_max_len`: maximale bytegroote van afgekapte overdrachten.
- `enobufs_pct`: percentage voor het mislukken van beheerde bufferallocatie.
- `zc_notif_delay_max`: het maximale aantal vertragingsticks vóór een zero-copy-melding; het type garandeert dat de waarde niet nul is.
- `stale_cqe_pct`: percentage voor achtergebleven vertraagde voltooiingen.
- `reclaim_every_tick`: hergebruik vrije pagina's elke N ticks; nul staat voor uitgeschakeld.
- `new`: rustige configuratie zonder foutinjectie; `Default` is equivalent aan `new(0)`.
- `stress`: hoge-intensiteitsconfiguratie, 40% willekeurige volgorde, 35% afgekapte overdrachten, afkaplimiet 64 bytes, 15% uitputting, meldvertraging 3 ticks, 30% vertraagd, reclaim elke 16 ticks.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: veld voor veld het corresponderende veld overschrijven.

`ChaosStat` bewaart tellers: `submit_cnt` aantal ingediende, `complete_cnt` aantal voltooide, `reorder_cnt` aantal herordende, `short_io_cnt` aantal korte overdrachten, `enobufs_cnt` aantal keren uitgeput (zowel pooluitputting als geïnjecteerde uitputting worden meegeteld), `zc_more_cnt` aantal eerste voltooiingen met `MORE`, `zc_notif_cnt` aantal notificatievoltooiingen, `cancel_cnt` aantal onderweg weggegooide taken, `orphan_drop_cnt` aantal vrijgegeven verweesde slots (zowel verweesde slots die bij voltooiing worden vrijgegeven als niet-geadopteerde eindpunten die bij destructie door een willekeurige thread worden vrijgegeven, worden meegeteld), `stale_cqe_injected_cnt` aantal geïnjecteerde late voltooiingen, `stale_cqe_ignored_cnt` aantal weggegooide late voltooiingen, `reclaim_page_cnt` aantal teruggewonnen pagina's.

`is_enobufs` bepaalt of een fout een geïnjecteerde uitputting is: geclassificeerd als `OutOfMemory`, en de systeemcode is gelijk aan de injectiemarkering `105`. De foutwaarde vereist geen allocatie; pooluitputting en geïnjecteerde uitputting retourneren dezelfde fout.

### Topologie

`MockTopo` simuleert 2 NUMA-knooppunten, elk met 2 prestatiekernen en 2 energie-efficiënte kernen; elke prestatiekern heeft 2 SMT-broers, in totaal 12 logische processors.

- `new` / `with_cpu_li` / `Default`: de standaardindeling aanmaken, of op basis van de door de aanroeper opgegeven processorlijst.
- `reset_pin`: de core-pinning-registratie van de huidige thread wissen.
- `Topology`: `probe` geeft de vaste indeling terug, `allowed_cpu_li` levert de processorlijst, `pin_current` registreert de huidige processor, `pin_verify` controleert de registratie.

### Wake

`MockWake` is een cross-thread wake-handvat en implementeert `RemoteWake`.

- `wake` / `wake_from_core`: op de eigenaars-thread wordt de teller verhoogd; `wake_from_core` registreert daarnaast de bronkern. Op andere threads roepen beide slechts `Thread::unpark` aan en wijzigen het registratietabellen niet.
- Wake-signalen die na destructie van de driver aankomen, herbouwen geen registratie; de threadlokale registratie blijft niet achter.
- `MockDriver::take_wake_record` leest de tellers en de meest recente bronkern en zet ze op nul; `take_wake_cnt` geeft alleen de tellers terug en zet deze registratie eveneens op nul.

### Klok

`MockClock` is een monotone klok die de besturingssysteem-tijd niet leest.

- `new`: staat stil op het nulpunt.
- `now_ns` / `tick_cnt`: huidige nanoseconden en aantal uitgevoerde stappen.
- `advance` / `advance_ns`: vorderen met een tijdsinterval of een aantal nanoseconden, met verzadigde optelling.
- `step_tick`: vorderen met een gegeven aantal nanoseconden en de stapenteller met één verhogen.
- `Clock::now_ns`: zelfde naam als de intrinsieke methode, wordt doorgegeven naar dezelfde lezing.

### Bestandssysteem

`MockFs` is de volledig in-geheugen implementatie achter `FsDriver`: de hoofdmapp is `/`, paden worden opgesplitst op `/` en `\` en opgelost voor `.` en `..`; elk geopend bestand heeft een handvat, maplijsten zijn alfabetisch gesorteerd. `MockFile` is een genummerd handvat en implementeert `Debug`.

- controleert bij het openen `direct`, `create`, `create_new` en `truncate`; het bovenliggende pad moet een map zijn. Bij een exclusieve creatie wordt `AlreadyExists` geretourneerd als de naam al bezet is (inclusief losgekoppelde symbolische links), en er wordt niet doorgelinkt op een link als laatste padsegment.
- openen met alleen toevoegen verleert al schrijfrechten; schrijven gebeurt altijd aan het einde van het bestand. Nieuw aangemaakte bestanden gebruiken de door de aanroeper meegegeven toegangsrechten, zonder toepassing van de umask van de host; heropenen wijzigt de bestaande rechten niet.
- lezen en schrijven controleren de rechten op basis van de modus bij het openen; toevoegschrijven valt aan het einde van het bestand; een niet-lege schrijfoperatie breidt het bestand met nul uit; een lege schrijfoperatie retourneert nul, waarbij de lengte en het tijdstempel ongewijzigd blijven; `file_alloc` reserveert alleen opslagruimte; `file_set_len` past de lengte aan; lengtes die de adresruimte te boven gaan worden geweigerd, en een mislukte reservering retourneert `OutOfMemory`.
- een geregistreerde ruwe handle behoudt de openmodus en de inode-zuigzaamheid van het moment van registratie; hij kan slechts één keer worden overgenomen. Na overname zorgt sluiten ervoor dat de oorspronkelijke referentie wordt vrijgegeven.
- Mapoperaties omvatten aanmaken, recursief aanmaken, bestand verwijderen, lege map verwijderen, hernoemen, map synchroniseren en opsommen; de hoofdmapp kan niet worden verwijderd of hernoemd, en hernoemen mag een map niet in zijn eigen subtak plaatsen.
- Onvervalide UTF-8-paden, reeksen die de adresruimte overschrijden, niet-lege mappen enz. worden afgebeeld op de bijbehorende `io::ErrorKind`.

Het geassocieerde type `File` van `FsDriver` is `MockFile`; de methoden omvatten `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, en `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` van `SendFileDriver` leest een gespecificeerd bereik uit het simulatiebestand en schrijft het naar het stromeindpunt; geeft het daadwerkelijke aantal bytes terug.

### Bufferpools en sockets

`MockBufPool` wordt aangemaakt door `NetDriver::buf_pool_new` en bewaart een vast aantal nulgeinitialiseerde segmenten.

- `total_cap` / `buf_len` / `free_cnt`: totaal aantal segmenten, bytes per segment en het momenteel vrije aantal.
- Het verkrijgen van een blok mislukt met `ENOBUFS`; geïnjecteerde uitputting leidt tot dezelfde fout; `buf_acquire` deelt dezelfde injectieteller met de verschillende beheerde ontvangstpaden, daarom is pooluitputting bij beheerde UDP-ontvangst ook in de mock zichtbaar.
- `MockManagedBuf` is een uitgeleend segment: `as_slice` geeft het geïnitialiseerde voorvoegsel, `cap` geeft de totale capaciteit van het segment; implementeert `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` en `SetLen`; bij destructie wordt het segment aan de pool teruggegeven.

`MockSock` is een socket-handle die bij de driver is geregistreerd. `MockUnboundSock` is een handle die de driver heeft geopend maar nog niet aan de eventloop heeft overgedragen; `sock_adopt` controleert de driver en de eigenaarsthread, en een externe handle rapporteert `Unsupported`; een geaccepteerde maar niet-geadopteerde handle schrijft, ongeacht of deze in deze thread of in een andere thread wordt vernietigd, het eindpuntnummer naar de gedeelde vrijgavewachtrij van de driver, die de driver in de volgende stap vrijgeeft, in overeenstemming met het `Send`- en lineaire-eigendomscontract van `UnboundSock`.

De methoden van `NetDriver` zijn `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` en `sock_close`; de twee methoden die overnemen van standaardbibliotheek-sockets geven `Unsupported` terug.

`TcpDriver` overschrijft `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown`; `tcp_connect_with` verbindt eerst en stuurt daarna de buffer. Een aan een wildcard luisterende socket toegewezen accepteerde verbinding gebruikt het doelpunt van de clientdialing als lokaal adres; als de tijdelijke poorten zijn uitgeput, wordt bij het binden `AddrInUse` geretourneerd. Een `accept` op een stream-socket waarvoor `listen` niet is aangeroepen, wordt voltooid met `InvalidInput`.

`UdpDriver` implementeert `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` en `udp_send_gso`, en biedt daarnaast de niet-blokkerende `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` en `try_send_gso`. `udp_recv_meta_from` en het batchpad rapporteren dezelfde metadata: `len` is niet groter dan de capaciteit van de ontvangstbuffer, `truncated` geeft aan dat het datagram is afgekapt, en de segmentgrootte en ECN-bits blijven ongewijzigd behouden. De standaardimplementatie van `udp_recv_managed_from` verkrijgt een buffer via `buf_acquire` en deelt de injectie voor bufferuitputting met andere beheerde bufferverwervingen. De standaardlading per segment bedraagt 1472 bytes. Tijdelijke poorten voor datagrammen worden vanaf 50000 toegewezen; wanneer deze zijn uitgeput, resulteert binden in `AddrInUse`.

`UdsDriver` dekt `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown`; de padluistertabel zorgt dat elk pad slechts één keer kan worden gebonden; lokale adressen worden weergegeven als onbepaald adres.

### Uitgebreide chaossimulatie

- `ExtChaosCfg` en `ExtChaosStat`: injecteren respectievelijk overloop van directory-watching (`watch_overflow_pct`), willekeurige volgorde (`watch_reorder_pct`), byteslotconflicten (`lock_conflict_pct`), UDS-handlekwota-max (`handle_quota_cap`) en truncatie van controleberichten (`cmsg_trunc_pct`).
- Contractdekking: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, harde koppels, zachte koppels, rangevergrendeling, tijdstempels en vectorlezen/schrijven), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` en `TtyDriver`, allemaal op één kern zonder systeemoproepen en conform de strikte Miri-controles.
- Bijbehorende handles: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` retourneert de `MockSpawnRecord` voor die pid, waarin het programma, de argumenten, de omgeving, de werkmap, overgenomen handles, afgeleverde signalen en de opschortingsstatus worden vastgelegd.

## Prestatie-evaluatiedetails

${ ./bench/detail.md }
