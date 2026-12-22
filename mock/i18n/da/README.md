# hio_mock

hios deterministiske chaos-bagende, der giver reproducerbar fejlinjektion, i-hukorts-filsystem og -netværk samt et manuelt fremdrivet ur til en enkernet hændelsessløjfe. Det placerer aflevering, færdiggørelse, aflysning og genindsamling af afslutningsbaserede operationer i samme testsøjle, så stier som nul-kopi, bufferlejning og sidens genindsamling kan verificeres gentagne gange uden en reel kerne.

## Ydeevne-evaluering

${ ./bench.md }

## Kernesegenskaber

- Single-core-fejlindsprøjtning: Alle operationer køes på driveren i samme tråd, hvor ud fra frøen indsprøjtes uordenlige fuldendelser, korte overføringer, udtømte forvaltede buffere og forsinkede fuldendelser.
- Sideslot-tabel: `PagedSlab` rummer 64 i gang-vejende slots i 4KB-sider; fuldt tomme sider frigives ved periodisk eller manuel rekvirering baseret på eksponentiel glidende gennemsnit-vandstand; rekvirering hæver `gen_floor`, så forsinkede fuldendelser ikke rammer genbrugte slots.
- To-fases nul-kopi: `tcp_send_zc` modtager først en færdiggørelse med `MORE`, bufferen holdes stadig af kernen, derefter vækker `NOTIF` opgaven og returnerer samme blok; når opgaven smides, lader `hio_slab::RawGuard`-tokenet ejerskabet blive i sloten, og frigørelsen sker først ved notifikation.
- Kapacitetsalignment: `cap()` deklarerer kun de evner som den faktiske implementering besidder; i-hukorts-netværket har ingen kerne-TLS-deskriptorer, så `ktls` er falsk.
- Ren hukrygsbackend: `MockFs` gemmer mappestrukturer og filindhold, `MockNet` forbinder stream-endepunkter via byte-ringe, datagrams understøtter batch-udsendelse/-modtagelse, segment-offload, forbundet udsendelse/modtagelse (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL og eksplícit congestion notification bit.
- Signalinjektion i hukommelse: `SignalState` vedligeholder `MockSignal`-overvågning via en fri slotliste, `inject_signal` og `inject_signal_err` låser og leverer signaler samt fejl efter signalmasken, ingen hændelser tabes mellem på hinanden følgende `await`, uden systemskald eller atomære instruktioner.
- Manuelt ur: `MockClock` læser ikke operativsystemets tid, men avanceres trinvis af testløkken; driveren fremadvendes fast én millisekond pr. skridt.
- Reproducerbart frø: Samme `ChaosCfg`-frø producerer samme fejlsekvens, så tæller- og slot-sidesvariationer kan sammenlignes skridt for skridt.

## Filopbygning

| Fil                      | Indhold                                                                                                |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modul-eksport; alle offentlige grænseflader importeres fra pakkeroden.                                 |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` og tilfældige strømme.                              |
| `src/clock.rs`           | `MockClock` og nanosekondkonstanten pr. millisekond.                                                   |
| `src/wake.rs`            | `MockWake`, trådspecifik wake-registrering og driver-nummer.                                           |
| `src/signal.rs`          | `SignalState`, `MockSignal` og fri signall-slotliste.                                |
| `src/topo.rs`            | `MockTopo` og den faste 12-processtor-lægge.                                                           |
| `src/fs/`                | `MockFs`-hukstrygt mappestruktur og `MockFile`-håndtag.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Hukstrygt implementering af `FsExtDriver` og `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` og `MockUnboundSock`.                           |
| `src/net_ext.rs`         | `NetExtDriver` med tuning, peek og hashede datagrams.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simulering af `ProcSpawnDriver`, `ShmDriver` og `TtyDriver`, samt `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simulering af `MountWatchDriver`, `WatchDriver` og `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` samt tællere for udvidet fejlindsprøjtning.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, operationskø og diverse asynkrone opgaver.                        |
| `examples/mock_chaos.rs` | Fuld demonstration: topologi, zero-copy, annullering, filer, udlånte buffere, sidegenindvinding og ur. |

## Brug og grænseflader

```rust
//! Driver den deterministiske chaos-bagende på en enkelttråd: sondrer den simulerede topologi, sender med to-fases nul-kopi,
//! aflyser future mens kernen stadig holder bufferen, strømmer den simulerede fil til den simulerede sokkel,
//! lejer administrerede modtagelsesbuffere og trækker 4KB slotsider ind.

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

/// Frø til reproducerbar fejlstrøm.
const SEED: u64 = 0x5eed_cafe;
/// Belastning til nul-kopi-demo.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Belastning til skrivning i den simulerede fil.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Belastning der sendes til administrerede modtagelser.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Antal nanosekunder pr. simuleret millisekund.
const NS_PER_MS: u64 = 1_000_000;
/// Antal slots der afleveres i sideindtrækningsdemoen, mere end to 4KB sider.
const BURST_CNT: usize = 130;

/// Poller `fut` mellem sløjfetruks, indtil den er færdig.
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

/// Udskriver topologien med 12 CPU'er og to noder samt en kerneplacering.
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

/// Udfører to-fases nul-kopi-sending og returnerer samme bufferblok.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Fase 1: Kernen afleverer `MORE` og bevarer bufferen.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Fase 2: `NOTIF` vækker future og returnerer samme bufferblok.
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

/// Smider nul-kopi-future når kernen stadig holder bufferen.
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

  // Future er forsvundet, men sloten holder stadig bufferen.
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

/// Skriver til den simulerede fil, reserverer plads og strømmer den til den simulerede sokkel.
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

/// Lejer administrerede modtagelsesbuffere og tolererer injiceret udtømning.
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

/// Fylder en række slotsider og afleverer derefter inaktive sider tilbage til allocator.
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
  // Venter på at forsinkede færdiggørelser fra rekvirerede sider ankommer og smides.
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

/// Læser to ure og driver drivertiden manuelt fremad.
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

/// Udskriver de countere chaos-motoren har samlet.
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

Se en komplet, kørebar demonstration i [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Grænseflader

### Driver og platform

`MockPlatform` implementerer `Platform`: `probe_topo` returnerer `MockTopo`, `new_driver` returnerer driver og wake-håndtagsbeskrivelse; de tilknyttede typer `Topo`, `Wake` og `Driver` er henholdsvis `MockTopo`, `MockWake` og `MockDriver`.

`MockDriver` bærer hele testløkkens tilstand og kan kun bruges i den tråd, der skabte den.

- `new` / `with_chaos`: Opret en rolig driver i henhold til `DriverCfg`, eller med eksplicit kaotisk konfiguration; begge returnerer `Rc<Self>` og `MockWake`. Ugyldig `DriverCfg`-geometri afvises med `InvalidInput`, før nogen drivertilstand registreres.
- `tick`: Flytter den afventende kø over til i gang-listen og advancerer ét skridt; returnerer antallet af operationer fuldført i dette skridt.
- `advance_clock` / `now_ns`: Manuelt fremadvending eller læsning af simuleret tid.
- `chaos_stat`: Henter et øjebliksbillede af tællerne.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: Antal i gang-vejende slots, antal 4KB-sider, generationsgulv og kumulativt antal rekvirerede sider.
- `raw_wait_slot_cnt`: Antallet af oprindelige ventende slots; nul indikerer ingen slotslækage.
- `tcp_pair` / `uds_pair`: Opretter et par forbundne strømpunkter.
- `set_direct_io`: Vælger om ubufferede åbninger accepteres.
- `take_wake_cnt` / `take_wake_record`: Læser og nulstiller det lokale wake-registrering; den sidstnævnte returnerer også sidst pågældende kildekern fra `wake_from_core` i ejertråden.
- Implementerer `Clock`: `now_ns` videresendes til det simulerede ur.
- Implementerer `IoDriver`: `flush_submit` flytter den bufferede kø, `submit_wait` driver kun et virtuelt trin frem og ignorerer `timeout`, `reclaim_idle` rekvirer inaktive sider med det samme, `local_wake` returnerer et vågningshåndtag der peger på denne sløjfe. Mock parkerer ikke reelle tråde: netværks- og filtilstand tilhører ejerkernen, der er ingen ekstern kilde mellem to trin der kan færdiggøre en operation; fjernvågning `unpark`'er kun ejerkernen, man skal virkelig parkere for at det kan observeres. Reel blokering vil også bryde determinismen og gøre det umuligt for Miri at tjekke, så ventningssemantik kræver at kaldenden poller færdiggørelse og driver videre; den kan ikke forstås som kernens `submit_wait` blokerende semantik.
- Implementerer desuden `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` og `FsDriver`, så fil- og sokleforespørgsler køes i den samme i gang-liste.

### Chaos-konfiguration og tællere

`ChaosCfg` beskriver fejlprocent; procentfelter beskåret til 100 ved indstilling via `with_*`-metoder.

- `seed`: Frøen til den reproducerbare tilfældige strøm.
- `reorder_pct`: Procentdel af fuldendelser med forstyrringsrækkefølge.
- `short_io_pct`: Procentdel af overføringer, der bliver beskåret.
- `short_max_len`: Maksimum antal bytes for korte overføringer.
- `enobufs_pct`: Procentdel af forvaltet buffer-allokeringsfejl.
- `zc_notif_delay_max`: Det maksimale antal forsinkelsesslag før zero-copy-notifikation; typen garanterer, at værdien er forskellig fra nul.
- `stale_cqe_pct`: Procentdel af forsinkede fuldendelser der efterlades.
- `reclaim_every_tick`: Antal taktslag mellem hver rekvirering af ledige sider; nul deaktiverer.
- `new`: Rolig konfiguration uden fejlindsprøjtning; `Default` er ækvivalent med `new(0)`.
- `stress`: Højintensiv konfiguration, forstyrret rækkefølge 40 %, korte overføringer 35 %, kort-øvre grænse 64 bytes, udtømning 15 %, notifikationssædvanligvis 3 taktslag, forsinkelse 30 %, rekvirering hvert 16. taktslag.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: Overstyrer de respektive felter enkeltvis.

`ChaosStat` gemmer countere: `submit_cnt` afleveringer, `complete_cnt` færdiggørelser, `reorder_cnt` rækkefølksbrud, `short_io_cnt` korte overførsler, `enobufs_cnt` udtømninger (både pool- og injiceret udtømning tæller), `zc_more_cnt` første færdiggørelser med `MORE`, `zc_notif_cnt` notifikationsfærdiggørelser, `cancel_cnt` smidte in-flight opgaver, `orphan_drop_cnt` frigjorte forældreløse slots (både forældreløse slots frigjort ved færdiggørelse og uadopterede endepunkter frigjort ved destruktions i enhver tråd tæller), `stale_cqe_injected_cnt` injicerede forsinkede færdiggørelser, `stale_cqe_ignored_cnt` smidte forsinkede færdiggørelser, `reclaim_page_cnt` rekvirer sider.

`is_enobufs` afgør om en fejl er injiceret udtømning: klassificeret som `OutOfMemory` og systemkode lig med injektionsmarkøret `105`. Fejlværdien allokere nul; pool- og injiceret udtømning returnerer samme fejl.

### Topologi

`MockTopo` simulerer 2 NUMA-noder, hver med 2 ydelseskerner og 2 effektivitetskerner; hver ydelseskern har 2 SMT-brødre, i alt 12 logiske processorer.

- `new` / `with_cpu_li` / `Default`: Konstruerer standardlæggen, eller en lægge baseret på den tilkaldendes processorliste.
- `reset_pin`: Rydder den aktuelle tråds kernepin-registrering.
- `Topology`: `probe` returnerer den faste lægge, `allowed_cpu_li` angiver processorlisten, `pin_current` registrerer den aktuelle procesor, `pin_verify` verificerer registreringen.

### Wake

`MockWake` er et tværgående wake-håndtagsbeskrivelse, implementerer `RemoteWake`.

- `wake` / `wake_from_core`: Inkrementerer tælleren i ejertråden; `wake_from_core` registrerer desuden kildekernen; i andre tråde kalder begge kun `Thread::unpark` og ændrer ikke registreringslisten.
- Wake-kald der ankommer efter drivers destruktør genopretter ikke registreringsposter; trådspecifikke registreringslister efterlades ikke bag.
- `MockDriver::take_wake_record` læser og nulstiller tælleren samt den seneste kildekern; `take_wake_cnt` returnerer kun tælleren, nulstiller dog også registreringen.

### Ur

`MockClock` er et monotont ur, der ikke læser operativsystemets tid.

- `new`: Står ved nul-tidspunkt.
- `now_ns` / `tick_cnt`: Aktuelt antallet af nanosekunder og udførte skridt.
- `advance` / `advance_ns`: Advancerer med tidsinterval eller antallet af nanosekunder, mættet adition.
- `step_tick`: Advancerer med givet antal nanosekunder og inkrementerer skridttælleren med én.
- `Clock::now_ns`: Samme navn som den indbyggede metode, videresendes til samme aflæsning.

### Filsystem

`MockFs` er den rene in-memory-implementation bag `FsDriver`: rodatalog er `/`, stier splittes på `/` og `\` og `.` samt `..` reduceres; hver åben fil har et håndtagsbeskrivelse, kataloglister sorteres efter navn. `MockFile` er et nummereret håndtagsbeskrivelse, implementerer `Debug`.

- Ved åbning kontrolleres `direct`, `create`, `create_new` og `truncate`; forældrestien skal være en mappe, og eksklusiv oprettelse returnerer `AlreadyExists`, hvis navnet allerede er optaget (herunder løse symbolske links), uden at følge et link i sidste led.
- Åbning med kun tilføjelse giver skriveadgang, og skrivninger placeres altid i slutningen af filen; nye filer bruger de tilladelser, som kaldende part angiver, uden at værtsmaskinens umask anvendes, og genåbning ændrer ikke eksisterende tilladelser.
- Læs- og skrivetilgange kontrolleres efter åbningstilstanden; tilføjelsesskrivning placeres i slutningen af filen; ikke-tomme skrivninger udvider filen med nul; tomme skrivninger returnerer nul uden ændring af længde eller tidsstempel; `file_alloc` reserverer kun kapacitet; `file_set_len` justerer længden; længder, der overskrider adresserummet, afvises, og fejl ved reservation returneres som utilstrækkelig hukommelse.
- Registrerede rå handles bevare åbningstilstanden og inode-existens fra registreringstidspunktet og kan kun overtages én gang; lukning efter overtagelse frigiver den oprindelige reference.
- Katalogoperationer dækker opretning, rekursiv opretning, slet fil, slet tomt katalog, omdøb, katalogsync og liste; rodet kan ikke slettes eller omdøbes, omdøbning kan ikke flytte et katalog ind i dets eget undertræ.
- Ikke-valideret UTF-8 i stier, intervals overflow af addresserum, ikke-tomme katalig m.fl. kortlægges til tilsvarende `io::ErrorKind`.

`FsDriver`'s associerede type `File` er `MockFile`; metoderne inkluderer `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`s `send_file_raw` læser et givent interval fra den simulerede fil og skriver det til strømpunktet; returnerer det faktiske antal bytes.

### Bufferpulje og sokler

`MockBufPool` oprettes af `NetDriver::buf_pool_new`, gemmer et fast antal nul-initialiserede blokke.

- `total_cap` / `buf_len` / `free_cnt`: Samlet antal blokke, byteantal pr. blok og aktuelt antal ledige.
- Mislykket bufferhentning giver `ENOBUFS`; injiceret udtømning ender i samme fejl. `buf_acquire` deler samme injektionscount med alle administrerede modtagelsessstier, så UDP-administrerede modtagelsers pooludtømning er ligeledes synlig i mock.
- `MockManagedBuf` er en udlejet blok: `as_slice` returnerer den initialiserede prefix, `cap` angiver blokens fulde kapacitet; implementerer `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` og `SetLen`; ved destruktør returneres blokken til puljen.

`MockSock` er et sokkelhåndtag registreret på driveren. `MockUnboundSock` er et håndtag driveren har åbnet men endnu ikke har overgivet til hændelsessløjfen; `sock_adopt` verificerer driver og ejerkern, fremmede håndtag giver `Unsupported`; accepterede men uadopterede håndtag skriver endepunkt-nummeret i driverens delte frigørelskø uanset om destruktions sker i denne eller en anden tråd, og driveren frigør ved næste trin, i overensstemmelse med `UnboundSock`'s `Send` og lineær ejerskabs-pagt.

`NetDriver`s metoder er `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` og `sock_close`; de to metoder der overtager fra standardbibliotekssokler returnerer `Unsupported`.

`TcpDriver` overskriver `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`; `tcp_connect_with` opretter først forbindelsen og sender derefter bufferen. Ved accept af forbindelser fra en wildcard-lytning bruges klientens destinationsadresse som lokaladresse, og når de midlertidige porte er opbrugt, rapporteres `AddrInUse` ved binding. Accept på en strømsocket, hvor `listen` ikke er blevet kaldt, afsluttes med `InvalidInput`.

`UdpDriver` overskriver `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` samt `udp_send_gso`. Derudover findes de ikke-blokerende funktioner `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` og `try_send_gso`. `udp_recv_meta_from` og batch-stien rapporterer samme metadata: `len` overstiger ikke modtagerbuffertens kapacitet, `truncated` markerer at datagrammet er beskåret, og segmentstørrelse samt ECN-bits bevares uændret; standardimplementeringen af `udp_recv_managed_from` henter blokke via `buf_acquire` og deler udmattingsindsprøjtning med andre administrerede blok-hentninger. Standard segmentload er 1472 bytes, og datagrammers midlertidige porte allokeres fra 50000; ved udmattelse rapporteres `AddrInUse` ved binding.

`UdsDriver` dækker `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`; sti-lytningstabelen sikrer, at samme sti kun kan bindes én gang; lokaladresse repræsenteres med en uspecificeret adresse.

### Udvidet chaos-simulation

- `ExtChaosCfg` og `ExtChaosStat`: injicerer henholdsvis katalogovervågning-overflow (`watch_overflow_pct`), uordnet rækkefølge (`watch_reorder_pct`), byte-låsekonflikter (`lock_conflict_pct`), UDS-håndtagskvotagørning (`handle_quota_cap`) og truncering af kontrolbeskeder (`cmsg_trunc_pct`).
- Dækningskontrakt: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, hårde links, bløde links, område-låse, tidsstempler og vektor-læs/skriv), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` og `TtyDriver`, alle single-core uden systemskald og tilpasset Miris strikte inspektion.
- Tilsvarende handles: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` returnerer `MockSpawnRecord` for det pågældende pid og registrerer program, parametre, miljø, arbejdskatalog, arvede handles, leverede signaler samt suspenderet status.

## Ydeevne-evaluering detaljer

${ ./bench/detail.md }
