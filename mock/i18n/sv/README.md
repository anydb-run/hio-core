# hio_mock

hios deterministiska kaos-backend erbjuder reproducerbar felinjicering, ett helt minnesbaserat filsystem och nätverk samt en manuellt framdriven klocka för en enkärnig händelseloop. Den samlar inskick, fullbordande, avbrytande och återvinning av completion-baserade operationer i en och samma testslinga, så att vägarna för nollkopiering, buffertlån och sidåtervinning kan verifieras om och om igen utan en riktig kärna.

## Prestandaevaluering

${ ./bench.md }

## Huvudfunktioner

- Enkärnig felinjektion: Alla operationer köas hos drivrutinen på en enda tråd; fröstyrd ininjektion av omordnade slutföranden, avklippta överföringar, uttömd hanterad buffert och fördröjda slutföranden.
- Sidlagrad slottabell: `PagedSlab` rymmer 64 parallella slotar per 4 kB-sida. Helt tomma sidor frigörs vid periodisk eller manuell återvinning med bas på ett exponentiellt glidande medelvattenstånd; återvinning höjer `gen_floor` så att fördröjda slutföranden inte träffar återanvända slotar.
- Tvåfasnollkopia: `tcp_send_zc` mottar först en fullbordan med `MORE`, bufferten hålls fortfarande av kärnan, därefter väcker `NOTIF` uppgiften och returnerar samma block; när uppgiften kasseras, låter `hio_slab::RawGuard`-tokenet äganderätten kvar i slotten och släpper först när meddelandet når.
- Förmågestämning: `cap()` deklarerar endast den faktiska implementationens förmågor, minnesnätverket saknar kärnans TLS-deskriptorer, därför är `ktls` falskt.
- Renminnesbaserad backend: `MockFs` lagrar katalogträdet och filinnehållet, medan `MockNet` ansluter strömindpunkter via byte-ringar. Datagram stöder batchvis sändning och mottagning, segmenterad avlastning, ansluten sändning och mottagning (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL samt explicita ECN-bitar.
- Signalinjicering i minnet: `SignalState` hanterar `MockSignal`-lyssnare med en fri lista över platser. `inject_signal` och `inject_signal_err` låser in leveranser och fel utifrån signalbitmappen, utan att några händelser går förlorade mellan på varandra följande `await`-operationer och utan att kräva systemanrop eller atomära instruktioner.
- Manuell klocka: `MockClock` läser inte operativsystemets tid utan drivs av testcirkeln stegvis; varje steg i drivrutinen flyttar tiden exakt en millisekund framåt.
- Fröbaserad reproducerbarhet: Samma `ChaosCfg`-frö producerar samma felsekvens, vilket gör att räknare och sidändringar kan jämföras steg för steg.

## Fildistribution

| Fil                      | Innehåll                                                                                                 |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modulexport; publika gränssnitt importeras alla från paketets rot.                                       |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` och slumpströmmar.                              |
| `src/clock.rs`           | `MockClock` och nanosekundkonstanten per millisekund.                                                    |
| `src/wake.rs`            | `MockWake`, trådspecifika vaknadsregistreringar och drivarnummer.                                        |
| `src/signal.rs`          | `SignalState`, `MockSignal` och den fria listan över signalplatser.                                |
| `src/topo.rs`            | `MockTopo` och en fast 12 processors layout.                                                             |
| `src/fs/`                | `MockFs` renminnesbaserat katalogträd och `MockFile`-handtag.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Minnesimplementationer för `FsExtDriver` och `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` och `MockUnboundSock`.                            |
| `src/net_ext.rs`         | Justering, inspektion och haschade datagram för `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simulering av `ProcSpawnDriver`, `ShmDriver` och `TtyDriver`, samt `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simulering av `MountWatchDriver`, `WatchDriver` och `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` samt räknare för utökad felinjektion.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, operationskö och olika asynkrona uppgifter.                        |
| `examples/mock_chaos.rs` | Komplett demo: topologi, nollkopiering, avbokning, filer, utlånade buffertar, sidåtervinning och klocka. |

## Användning och gränssnitt

```rust
//! Driva den deterministiska kaosbackenden på en tråd: upptäck den simulerade topologin, skicka med tvåfasnollkopia,
//! avbryta future när kärnan fortfarande håller bufferten, strömma en simulerad fil till en simulerad socket,
//! utlåna en hanterad mottagsbuffert och krympa 4 KB-slottssidor.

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

/// Seed för en reproducerbar felström.
const SEED: u64 = 0x5eed_cafe;
/// Last för nollkopiademonstrationen.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Last för skrivning till en simulerad fil.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Last för mottagning i hanterad buffert.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Antal nanosekunder per simulerad millisekund.
const NS_PER_MS: u64 = 1_000_000;
/// Antal inskickade slott i sidkrympningsdemoen, överstiger två 4 KB-sidor.
const BURST_CNT: usize = 130;

/// Polla `fut` mellan loopsteg, tills den är fullbordad.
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

/// Skriv ut topologin med 12 CPU:er, två noder samt en kärnplacering.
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

/// Exekvera en tvåfasnollkopiasändning och returnera samma buffertblock.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Fas 1: kärnan levererar `MORE` och behåller bufferten.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Fas 2: `NOTIF` väcker futuren och returnerar samma buffertblock.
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

/// Kassera nollkopia-futuren medan kärnan fortfarande håller bufferten.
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

  // Futuren har försvunnit, men slotten behåller fortfarande bufferten.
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

/// Skriv till en simulerad fil, reservera utrymme och strömma innehållet till en simulerad socket.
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

/// Utlåna en hanterad mottagsbuffert och tåla injicerad uttömning.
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

/// Fylla några slottssidor och sedan returnera lediga sidor till allokeraren.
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
  // Vänta på att sena fullbordanden för återhämtade sidor når och kasseras.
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

/// Läs två klockor och manuellt framdriva drivtiden.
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

/// Skriv ut de räknare kaosmotorn har samlat in.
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

Se [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) för en komplett körbar demonstration.

## Gränssnitt

### Drivrutiner och plattform

`MockPlatform` implementerar `Platform`: `probe_topo` returnerar `MockTopo`, och `new_driver` returnerar drivrutinen samt vaknashandtaget; associerade typer `Topo`, `Wake` och `Driver` är `MockTopo`, `MockWake` respektive `MockDriver`.

`MockDriver` innehåller tillståndet för hela testcirkeln och kan bara användas i den tråd som skapade den.

- `new` / `with_chaos`: Skapar en lugn drivrutin enligt `DriverCfg`, eller med explicit kaotisk konfiguration; båda returnerar `Rc<Self>` och `MockWake`. Ogiltig geometri i `DriverCfg` avvisas med `InvalidInput` innan någon drivrutinsstatus registreras.
- `tick`: Flyttar den köade kön till den parallella listan och driver ett steg; returnerar antalet slutförda operationer under steget.
- `advance_clock` / `now_ns`: Manuell framdrivning eller läsning av simulerad tid.
- `chaos_stat`: Hämtar en snapshot av räknarna.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: Antal parallella slotar, antal 4 kB-sidor, generationsgolv och totalt antal återvunna sidor.
- `raw_wait_slot_cnt`: Antalet råa redo-väntningsplatser; noll innebär att inga platser läcker.
- `tcp_pair` / `uds_pair`: Skapar ett par upplänkade flödesändpunkter.
- `set_direct_io`: välj om obuffrad öppning accepteras.
- `take_wake_cnt` / `take_wake_record`: Läser och nollställer lokala vaknadsregister; sistnämnd returnerar även den senaste källkärnan som registrerades via `wake_from_core` på ägartråden.
- Implementerar `Clock`: `now_ns` vidarebefordras till simulerade klockan.
- Implementerar `IoDriver`: `flush_submit` flyttar staggköen, `submit_wait` framdriva bara ett virtuellt steg och ignorerar `timeout`, `reclaim_idle` återhämtar lediga sidor omedelbart, `local_wake` returnerar en uppväckningshanterare som pekar på denna loop. Mock parkar inte verkliga trådar: nätverks- och filstatus tillhör ägartråden, det finns ingen extern källa som kan fullborda operationer mellan stegen; fjärruppväckning `unpark`:ar bara ägartråden, en verklig parkering krävs för att observera. Verklig blockering skulle också bryta determinismen och förhindra att Miri kan inspektera, därför måste väntsemantiken kräva att anroparen pollar fullbordan och framdriver igen, inte förstås som kärnans `submit_wait` blockeringsssemantik.
- Implementerar även `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` och `FsDriver`, och köar fil- och socketförfrågningar i samma parallella lista.

### Kaoskonfiguration och räknare

`ChaosCfg` beskriver felprocenter; procentsatserna kläms till 100 när de sätts via `with_*`-metoderna.

- `seed`: Frö för en reproducerbar slumpström.
- `reorder_pct`: Andel av slutföranden som ska omordnas.
- `short_io_pct`: Andel av överföringar som ska klippas kort.
- `short_max_len`: Maximalt antal byte för en kort överföring.
- `enobufs_pct`: Andel av hanterade bufferttilldelningar som ska misslyckas.
- `zc_notif_delay_max`: maximalt antal fördröjningsintervall före nollkopieringsmeddelanden; typen garanterar att värdet inte är noll.
- `stale_cqe_pct`: Andel som lämnar kvar fördröjda slutföranden.
- `reclaim_every_tick`: Antal taktslag mellan varje återvinning av inaktiva sidor; noll stänger av.
- `new`: Lugn konfiguration utan felinjektion; `Default` är ekvivalent med `new(0)`.
- `stress`: Högintensiv konfiguration: 40 % omordning, 35 % kort överföring, kort maxlängd 64 byte, 15 % uttömning, 3 taktslag aningenfördröjning, 30 % fördröjda slutföranden, återvinning var 16:e taktslag.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: Överstyr respektive fält individuellt.

`ChaosStat` lagrar räknare: `submit_cnt` antal inskick, `complete_cnt` antal fullbordanden, `reorder_cnt` antal oordnade, `short_io_cnt` antal korta överföringar, `enobufs_cnt` antal uttömningar (både pooluttömning och injicerad uttömning räknas in), `zc_more_cnt` antal första fullbordanden med `MORE`, `zc_notif_cnt` antal meddelandefullbordanden, `cancel_cnt` antal kasserade pågående uppgifter, `orphan_drop_cnt` antal frigjorda förslåtna slott (både förslåtna slott frigjorda vid fullbordan och oantagda ändpunkter frigjorda vid vilken tråds destruktörer än räknas in), `stale_cqe_injected_cnt` antal injicerade sena fullbordanden, `stale_cqe_ignored_cnt` antal kasserade sena fullbordanden, `reclaim_page_cnt` antal återhämtade sidor.

`is_enobufs` avgör om felet är en injicerad uttömning: klassificerat som `OutOfMemory` och systemkoden är lika med injicerad markör `105`. Felvärdet tilldelas noll minne, pooluttömning och injicerad uttömning returnerar samma fel.

### Topologi

`MockTopo` simulerar två NUMA-noder, var med två prestandakärnor och två energieffektiva kärnor. Varje prestandakärna har två supertrådssyskon, vilket ger totalt 12 logiska processorer.

- `new` / `with_cpu_li` / `Default`: Bygger standardlayouten eller en layout enligt anroparens processorlista.
- `reset_pin`: Rensar den aktuella trådens kärnbundningspost.
- `Topology`: `probe` returnerar den fasta layouten, `allowed_cpu_li` ger processorlistan, `pin_current` registrerar aktuell processor, och `pin_verify` verifierar posten.

### Vackning

`MockWake` är ett tvärtråds vaknashandtag som implementerar `RemoteWake`.

- `wake` / `wake_from_core`: På ägartråden ökas räknarna; `wake_from_core` registrerar dessutom källkärnan. På andra trådar anropar båda endast `Thread::unpark` och ändrar inte registreringsposten.
- Väckningar som når efter att drivrutinen förstörts återbygger inte registreringsposten; den trådspecifika registertabellen lämnas inte kvar.
- `MockDriver::take_wake_record` läser och nollställer räknare samt senaste källkärna; `take_wake_cnt` returnerar bara räknaren men nollställer även posten.

### Klocka

`MockClock` är en monotond klocka som inte läser operativsystemets tid.

- `new`: Stannar vid nuläge.
- `now_ns` / `tick_cnt`: Aktuellt nanoantal och antal utförda steg.
- `advance` / `advance_ns`: Framdrivning med tidsintervall eller nanosekunder, mättat tillägg.
- `step_tick`: Framdrivning med angivet nanoantal, stegräknaren ökas med ett.
- `Clock::now_ns`: Samma namn som den inneboende metoden; vidarebefordras till samma mätning.

### Filsystem

`MockFs` är `FsDrivers` minnesbaserade implementation: rotkatalogen är `/`, sökvägar delas upp på `/` och `\` samt `.` och `..` upplöses, varje öppen fil motsvarar ett handtag, och kataloglistor sorteras efter namn. `MockFile` är ett numrerat handtag som implementerar `Debug`.

- Vid öppnande kontrolleras `direct`, `create`, `create_new` och `truncate`; föräldrapönen måste vara en katalog. Exklusiv skapande avvisar med `AlreadyExists` om namnet redan är upptaget (inklusive hängande symboliska länkar), och följer inte länkar i sista sökvägssegmentet.
- Endast öppnande i tilläggsläge ger skrivbehörighet; skrivningar hamnar alltid i slutet av filen. Nya filer använder de behörighetsbitar som anroparen anger, utan att tillämpa värdprocessens umask; omöppnande ändrar inte befintliga behörigheter.
- Läs- och skrivbehörighet kontrolleras enligt läget vid öppnande; tilläggsskrivningar hamnar i slutet av filen; icke-tomma skrivningar utökar filen med nollfyllning; tomma skrivningar returnerar noll med oförändrad längd och tidsstämpel; `file_alloc` reserverar endast kapacitet; `file_set_len` justerar längden; längder som överskrider adressrymden avvisas, och misslyckad reservation returnerar otillräckligt med minne.
- Registrerade råa handhavare behåller det öppningsläge och den inode som gällde vid registrering, och kan endast tas över en gång; stängning efter övertagning frigör den ursprungliga referensen.
- Katalogoperationer täcker skapande, rekursivt skapande, borttagning av filer, borttagning av tomma kataloger, omdöpt, katalogsynkronisering och listning; rotkatalogen kan inte raderas eller omdöpas, och omdöpning får inte flytta en katalog in i sin egen delträd.
- Ogiltig UTF-8 i sökväg, adressrumsoverflöde, icke-tom katalog m.m. mappas till motsvarande `io::ErrorKind`.

`FsDriver` relaterade typ `File` är `MockFile`, metoder inkluderar `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDrivers` `send_file_raw` läser angiven intervall från en simulerad fil och skriver till en flödesändpunkt; returnerar faktiskt antal byte.

### Buffertpool och socketar

`MockBufPool` skapas av `NetDriver::buf_pool_new` och lagrar ett fast antal nollinitialiserade block.

- `total_cap` / `buf_len` / `free_cnt`: Totalt antal block, antal byte per block och antal lediga block för närvarande.
- Fel vid blockhämtning rapporterar `ENOBUFS`, injicerad uttömning leder till samma fel; `buf_acquire` och alla hanterade mottagssparter delar samma injiceringräknare, därför är pooluttömning vid UDP-hanterat mottagande också synlig i mock.
- `MockManagedBuf` är ett utlånat block: `as_slice` ger initierad prefix, `cap` ger total kapacitet. Implementerar `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` och `SetLen`; blocket återlämnas till poolen vid destruktorn.

`MockSock` är en socket-hanterare registrerad hos drivaren. `MockUnboundSock` är en hanterare som drivaren öppnat men ännu inte levererat till händelseloopen; `sock_adopt` verifierar drivare och ägartråd, främmande hanterare rapporterar `Unsupported`; accepterade men oantagda hanterare, oavsett om de destrueras i denna tråd eller en annan, skriver ändpunktens nummer till drivarens delade frigivningskö där drivaren frigör dem på nästa steg, i enlighet med `UnboundSock` kontrakt kring `Send` och linjär äganderätt.

`NetDrivers` metoder inkluderar `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` och `sock_close`; de två som övertar standardlibrari-socketar returnerar `Unsupported`.

`TcpDriver` överskriver `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` och `tcp_shutdown`; `tcp_connect_with` ansluter först och skickar sedan bufferten. Förbindelser som accepteras från ett wildcard-listningsläge använder klientens anslutningsmål som lokal adress; när tillfälliga porter tar slut rapporteras `AddrInUse` vid bindning. Att anropa `accept` på en strömsoket som inte har anropat `listen` slutförs med `InvalidInput`.

`UdpDriver` implementerar `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` och `udp_send_gso`, samt de icke-blockerande `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` och `try_send_gso`. `udp_recv_meta_from` och batchvägen rapporterar samma metadata: `len` överstiger inte mottagningsbuffertens kapacitet, `truncated` markerar att datagrammet har trunkerats, segmentstorlek och ECN-bitar bevaras oförändrade. Standardvärdet för `udp_recv_managed_from` hämtar block via `buf_acquire` och delar uttömningssimuleringen med andra hanterade blockhämtningar. Standardlasten per segment är 1472 byte, datagram tilldelas tillfälliga portar från 50000; när portarna tar slut returneras `AddrInUse` vid bindning.

`UdsDriver` täcker `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` och `uds_shutdown`; väglägets lyssnartabell säkerställer att en och samma sökväg bara kan bindas en gång, och lokal adress anges med en ospecificerad adress.

### Utökad kaossimulering

- `ExtChaosCfg` och `ExtChaosStat`: injicerar överflöde vid katalogövervakning (`watch_overflow_pct`), omordning (`watch_reorder_pct`), bytelåskonflikter (`lock_conflict_pct`), kvottak för UDS-handtag (`handle_quota_cap`) och trunkering av kontrollmeddelanden (`cmsg_trunc_pct`).
- Kontrakt som täcks: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inoder, hårda länkar, symboliska länkar, intervallås, tidsstämplar och vektoriserade läs- och skrivoperationer), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` och `TtyDriver`. Samtliga körs fortfarande på en enda kärna utan systemanrop och är anpassade för Miri:s strikta kontroller.
- Motsvarande handtag: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` returnerar `MockSpawnRecord` för den angivna pid:n, med information om program, parametrar, miljö, arbetskatalog, ärvda handtag, levererade signaler och pausat tillstånd.

## Prestandaevaluering i detalj

${ ./bench/detail.md }
