# hio_mock

hio sin deterministiske kaos-backend, som gjev reproduserbar feilinjeksjon, rein minne-basert filsystem og nettverk, og klokke med manuel fremskyting for énkjerne-hendelsesløyk. Ho legg samansetjing, fullføring, avbrot og gjenvinning av fullføringsbaserte operasjonar i éin testløyk, slik at stiar for nullkopiering, buffarleie og sidegjenvinning kan testast om og om utan sanntidskjernen.

## Ytelsesvurdering

${ ./bench.md }

## Kjernefunksjonar

- Feilinjeksjon på éin kjerne: alle operasjonar blir sette i kø på drivaren til same tråd, og etter frøet blir fullføringar i feil rekkefølge, korte overføringar, uttømming av administrerte buffer og seine fullføringar injiserte.
- Sideinndelt slot-tabell: `PagedSlab` huser 64 slot under arbeid i 4KB-sider; heilt tomme sider blir sleppte under periodisk eller manuell gjenvinning etter eit eksponentielt glidande gjennomsnittsvassmerke; gjenvinning hevar `gen_floor`, og seine fullføringar vil ikkje treffe gjenbrukte slot.
- To-trinns nullkopiering: `tcp_send_zc` mottar fyrst ein fullføring med `MORE`, bufferen er framleis halden av kjernen, deretter vekkar `NOTIF` opp oppgåva og gjev tilbake same blokka; når oppgåva vert kasta, held tokenet til `hio_slab::RawGuard` eigedomen i skoten, og frigjeringa skjer først når varslet kjem.
- Eigenskapssamsvar: `cap()` deklarerer berre evnar hos den faktiske implementasjonen, minne-basert nettverk har ingen kjern-TLS-beskrivarar, difor er `ktls` falsk.
- Ei rein minnebakende: `MockFs` lagrar katalogtreet og filinnhaldet, `MockNet` koplar saman straumendepunkt med byte-ringar; datagram støttar samla sending og mottak, segmentert avlasting, sending og mottak over etablerte samband (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL og eksplisitte overbelastningsbitar.
- Injisering av minnebaserte signal: `SignalState` opprettheld `MockSignal`-lyttarar via ei friliste for slottar, `inject_signal` og `inject_signal_err` låser levering og feil etter signalbitbildet, ingen hendelser går tapt mellom påfølgjende `await`, ingen systemkall eller atomiske instruksjonar nødvendig.
- Manuell klokke: `MockClock` les ikkje operativsystemtid, blir framskriven steg for steg av testløkka, og drivaren går fast fram ein millisekund for kvart steg.
- Frøet er reproduserbart: same `ChaosCfg`-frø gir same feilsekvens, og teljarar og endringar i slot-sider kan samanliknast steg for steg.

## Filoppsett

| Fil                      | Innhald                                                                                                      |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Moduleksportar; offentlege grensesnitt blir importerte frå crate-rota.                                       |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` og tilfeldig straum.                              |
| `src/clock.rs`           | `MockClock` og nanosekundkonstanten per millisekund.                                                         |
| `src/wake.rs`            | `MockWake`, trådlokal vekkeregistrering og drivarnummer.                                                     |
| `src/signal.rs`          | `SignalState`, `MockSignal` og frilisten for signal-slottar.                                |
| `src/topo.rs`            | `MockTopo` og eit fast oppsett med 12 prosessorar.                                                           |
| `src/fs/`                | `MockFs` rein minnekatalogtre og `MockFile`-handtak.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | `FsExtDriver` og `FsBulkDirDriver` sin minneimplementering.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` og `MockUnboundSock`.                                 |
| `src/net_ext.rs`         | `NetExtDriver` sin justering, sondering og datagram-hasjing.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simulering av `ProcSpawnDriver`, `ShmDriver` og `TtyDriver`, samt `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simulering av `MountWatchDriver`, `WatchDriver` og `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` og utvida feilinjeksjonsteljarar.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, operasjonskø og ulike asynkrone oppgåver.                        |
| `examples/mock_chaos.rs` | Fullstendig demonstrasjon: topologi, zero-copy, avbryting, filer, utlånte buffer, sidegjenvinning og klokke. |

## Bruk og grensesnitt

```rust
//! Styrer den deterministiske kaos-backenden i éin tråd: utforskar simulert topologi, sender i to trinn med nullkopiering,
//! avbryt future medan kjernen framleis held bufferen, strøymer simulert fil inn i simulert sokkel,
//! leier forvalta mottaksbuffer og krympar 4KB-skoteside.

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

/// Frø for reproduserbar feilstraum.
const SEED: u64 = 0x5eed_cafe;
/// Last for nullkopieringsdemonstrasjon.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Last for skriving til simulert fil.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Last til forvalta mottak.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Talet på nanosekund i ein simulert millisekund.
const NS_PER_MS: u64 = 1_000_000;
/// Talet på skotar som vert sendte i sidekrympingsdemonstrasjonen, over to 4KB-sider.
const BURST_CNT: usize = 130;

/// Pollar `fut` mellom løyketrinn, til fullført.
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

/// Skriv ut topologi med 12 CPU-er, to knutepunkt, og éin kjerneplassering.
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

/// Utfør to-trinns nullkopiering-sending og gjev tilbake same bufferblokka.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Første steg: kjernen leverer `MORE` og held bufferen.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Andre steg: `NOTIF` vekkar opp future og gjev tilbake same bufferblokka.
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

/// Kast nullkopiering-future medan kjernen framleis held bufferen.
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

  // Future er borte, men skoten held framleis bufferen.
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

/// Skriv til simulert fil, reserver plass og strøymer han inn i simulert sokkel.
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

/// Leier forvalta mottaksbuffer og tolerer injisert uttøying.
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

/// Fyll nokre skotesider, og gjev så ledige sider tilbake til tilskjotten.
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
  // Vent på at sein fullføring for gjenvinnings-side kjem og vert kasta.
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

/// Les to klokkar og fremskyt drivartida manuelt.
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

/// Skriv ut teljarane som kaosmotoren har samlad.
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

Sjå den fullstendige køyrbare demonstrasjonen i [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Grensesnitt

### Drivar og plattform

`MockPlatform` implementerer `Platform`: `probe_topo` returnerer `MockTopo`, `new_driver` returnerer drivar og vekkehandtak; dei tilknytte typane `Topo`, `Wake` og `Driver` er høvesvis `MockTopo`, `MockWake` og `MockDriver`.

`MockDriver` held tilstanden til heile testløkka og kan berre brukast i tråden som oppretta han.

- `new` / `with_chaos`: Opprettar ein roleg drivar i samsvar med `DriverCfg`, eller med ei eksplisitt kaotisk konfigurasjon; begge returnerer `Rc<Self>` og `MockWake`. Ugyldig `DriverCfg`-geometri blir avvist med `InvalidInput` før noka drivarstatus blir registrert.
- `tick`: flyttar mellomlagringskøen inn i in-flight-lista og gjer eitt steg fram, og returnerer talet på operasjonar som vart fullførte i dette steget.
- `advance_clock` / `now_ns`: framskriv eller les av simulert tid manuelt.
- `chaos_stat`: hentar eit augeblikksbilete av teljarane.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: talet på slot under arbeid, talet på 4KB-sider, starten på generasjonsnummeret og samla tal på gjenvunne sider.
- `raw_wait_slot_cnt`: Opphavleg tal på klare ventelommer; null tyder at ingen lommer er lekte.
- `tcp_pair` / `uds_pair`: opprettar eit par av samankopla straumendepunkt.
- `set_direct_io`: Vel om ubuffra opning skal aksepterast.
- `take_wake_cnt` / `take_wake_record`: les og nullstiller den lokale vekkeregistreringa; den siste returnerer samstundes kjernen som sist vart registrert som kjelde på eigartråden via `wake_from_core`.
- Implementerer `Clock`: `now_ns` blir vidaresendt til den simulerte klokka.
- Implementerer `IoDriver`: `flush_submit` flyttar midlætingskøen, `submit_wait` fremskyt berre eitt virtuelt steg og ignorerer `timeout`, `reclaim_idle` gjev umiddelbart tilbake ledige sider, `local_wake` returnerer vekkningshandtak som peikar til denne løyka. Mock parkerer ingen sanne trådar: nettverks- og filstatus tilhøyrer eigartråden, mellom to steg finst det ingen ekstern kjelde som kan fullføre operasjonen; fjernvekking gjev berre `unpark` på eigartråden, ein må faktisk parkere for å observere. Sanntidsblokering ville òg øydeleggje determinismen og gjere at Miri ikkje kan sjekke, difor må ventesemantikk vera at kallar pollar for fullføring og fremskyt på nytt, ikkje tolkast som blokkerande semantikk i kjernen `submit_wait`.
- Implementerer samstundes `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` og `FsDriver`, og set fil- og socket-førespurnader i same in-flight-liste.

### Kaoskonfigurasjon og teljing

`ChaosCfg` skildrar feilratar; prosentfelta blir klypte til 100 når dei blir sette med `with_*`-metodane.

- `seed`: frøet for den reproduserbare tilfeldige straumen.
- `reorder_pct`: prosentdelen av fullføringar som blir omordna.
- `short_io_pct`: prosentdelen av overføringar som blir avkorta.
- `short_max_len`: største talet på byte for ei kort overføring.
- `enobufs_pct`: prosentdelen av tildelingar av administrerte buffer som feilar.
- `zc_notif_delay_max`: Det maksimale talet på forsinkingstakt før nullkopieringsvarsel; typen garanterer at verdien er ikkje-null.
- `stale_cqe_pct`: prosentdelen av seine fullføringar som blir liggjande att.
- `reclaim_every_tick`: kor mange taktar det går mellom kvar gjenvinning av ledige sider; null tyder avslått.
- `new`: roleg konfigurasjon utan feilinjeksjon; `Default` svarar til `new(0)`.
- `stress`: konfigurasjon med høg intensitet, 40 % omordning, 35 % korte overføringar, kort overføringsgrense på 64 byte, 15 % uttømming, 3 taktar varselforseinking, 30 % seine fullføringar og gjenvinning kvart 16. takt.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: overstyrer dei tilsvarande felta eitt for eitt.

`ChaosStat` lagar teljarar: `submit_cnt` talet på samansetjingar, `complete_cnt` talet på fullføringer, `reorder_cnt` talet på forstyrringar, `short_io_cnt` talet på korte overføringar, `enobufs_cnt` talet på uttøying (både pultuttøying og injisert uttøying telast med), `zc_more_cnt` talet på første fullføringer med `MORE`, `zc_notif_cnt` talet på varselsfullføringer, `cancel_cnt` talet på kast av pågåande oppgåver, `orphan_drop_cnt` talet på frigjorde foreldrelause skotar (både foreldrelause skotar frigjorde ved fullføring og uadopterte sluttpunkt frigjorde ved nedbryting i noka tråd telast med), `stale_cqe_injected_cnt` talet på injiserte seinte fullføringer, `stale_cqe_ignored_cnt` talet på kasta seinte fullføringer, `reclaim_page_cnt` talet på gjenvunne sider.

`is_enobufs` avgjer om feilen er injisert uttøying: kategorisert som `OutOfMemory`, og systemkode lik injiseringsmerket `105`. Feileverdi er nullallokering, pultuttøying og injisert uttøying returnerer same feil.

### Topologi

`MockTopo` simulerer 2 NUMA-noder; kvar node har 2 ytingskjernar og 2 effektivitetskjernar, kvar ytingskjerne har 2 hyperthread-søsken, til saman 12 logiske prosessorar.

- `new` / `with_cpu_li` / `Default`: konstruerer eit standardoppsett, eller eit oppsett etter prosessorlista som kallaren gir.
- `reset_pin`: nullstiller kjernebindingsregistreringa for den gjeldande tråden.
- `Topology`: `probe` returnerer eit fast oppsett, `allowed_cpu_li` gir prosessorlista, `pin_current` registrerer den gjeldande prosessoren, og `pin_verify` kontrollerer registreringa.

### Vekking

`MockWake` er eit vekkehandtak på tvers av trådar og implementerer `RemoteWake`.

- `wake` / `wake_from_core`: aukar teljaren på eigartråden, og `wake_from_core` registrerer òg kjeldekjernen; på andre trådar kallar begge berre `Thread::unpark` og skriv ikkje om registreringstabellen.
- Vekkingar som kjem etter at drivaren er øydelagd, gjenopprettar ikkje registreringsoppføringar, og den trådlokale registreringstabellen blir ikkje liggjande att.
- `MockDriver::take_wake_record` les og nullstiller teljaren og den siste kjeldekjernen; `take_wake_cnt` returnerer berre teljaren og nullstiller òg den registreringa.

### Klokke

`MockClock` er ei monotonisk klokke som ikkje les operativsystemtid.

- `new`: blir ståande på nulltidspunktet.
- `now_ns` / `tick_cnt`: gjeldande nanosekundtal og talet på utførte steg.
- `advance` / `advance_ns`: flyttar fram etter eit tidsintervall eller eit tal nanosekund, med mettande addisjon.
- `step_tick`: flyttar fram det gitte talet nanosekund og aukar stegteljaren med éin.
- `Clock::now_ns`: har same namn som metoden på typen sjølv og blir vidaresend til same avlesing.

### Filsystem

`MockFs` er den reint minnebaserte implementasjonen bak `FsDriver`: rotkatalogen er `/`, stiar blir delte på `/` og `\` og `.` og `..` blir løyste opp, kvar open fil svarar til eit handtak, og kataloglistingar blir sorterte etter namn. `MockFile` er eit handtak med nummer og implementerer `Debug`.

- Ved opning blir `direct`, `create`, `create_new` og `truncate` kontrollerte. Foreldresøya må vere ei mappe. Eksklusiv oppretting av eit namn som alt er i bruk (inkludert lause symbolske lenker) returnerer `AlreadyExists`, og den siste lenkjen blir ikkje følgd.
- Berre opning for tillegg gir skriveadgang, og skriving skjer alltid på slutten av fila. Nye filar får skilnadsbitane som kallaren sender inn, utan at vertens umask blir brukte. Opning på nytt endrar ikkje eksisterande skilnader.
- Lesing og skriving blir kontrollerte etter modusen ved opning. Tilleggs skriving skjer på slutten av fila. Ikkje-tomme skriveoperasjonar utvidar fila med nullar. Tomme skriveoperasjonar returnerer null, utan at lengd eller tidsstempel blir endra. `file_alloc` reserverer berre kapasitet. `file_set_len` endrar lengda. Lengder som går utover adresseområdet blir avviste, og feil ved reservasjon returnerer utilstrekkeleg minne.
- Registrerte opphavlege handtak beheld opningsmodusen og inode-levetida frå registreringstidspunktet. Dei kan berre overtakast éin gong, og lukking etter overtaking frigjer den opphavlege referansen.
- Katalogoperasjonar dekkjer oppretting, rekursiv oppretting, sletting av filer, sletting av tomme katalogar, omdøyting, katalogsynkronisering og listing; rotkatalogen kan ikkje slettast eller døypast om, og ei omdøyting kan ikkje flytte ein katalog inn i sitt eige undertre.
- Tilfelle som at ein sti ikkje er gyldig UTF-8, at eit område går utanfor adresserommet, eller at ein katalog ikkje er tom, blir avbilda til tilsvarande `io::ErrorKind`.

Den assosierte typen `File` i `FsDriver` er `MockFile`, metodar omfatter `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` på `SendFileDriver` les eit gitt område frå ei simulert fil og skriv det til eit straumendepunkt, og returnerer det faktiske talet på byte.

### Bufferpool og socket

`MockBufPool` blir oppretta av `NetDriver::buf_pool_new` og held eit fast tal nullinitialiserte blokker.

- `total_cap` / `buf_len` / `free_cnt`: samla tal på blokker, talet på byte per blokk og talet på ledige blokker no.
- Mislykkje blockhenting gjev `ENOBUFS`, injisert uttøying gjev òg same feil; `buf_acquire` og alle forvalta mottaksstiar deler same injiseringsteljar, difor er pultuttøying for forvalta UDP-mottak synleg òg i mock.
- `MockManagedBuf` er ei utlånt blokk: `as_slice` gir det initialiserte prefikset, `cap` gir heile blokk-kapasiteten, og han implementerer `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` og `SetLen`; ved destruering blir blokka levert tilbake til poolen.

`MockSock` er eit sokkeltok registrert hos drivaren. `MockUnboundSock` er eit tok som drivaren har opna men som enno ikkje er overlevert hendelsesløyka; `sock_adopt` kontrollerer drivar og eigartråd, fremmand tok gjev `Unsupported`; aksepterte men uadopterte tok vert uansett om dei vert nedbrutte i denne tråden eller ein annan, skriv sluttpunkt-nummeret inn i drivaren sin delte frigjeringstø, som drivaren frigjer ved neste steg, i samsvar med `Send` og lineær eigedomsavtale for `UnboundSock`.

`NetDriver` har metodane `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` og `sock_close`; dei to metodane som tar over standardbibliotek-socketar, returnerer `Unsupported`.

`TcpDriver` overskriv `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`. `tcp_connect_with` opprettar først sambandet og sender deretter bufferen. Ved aksept av ein tilkopling frå ei wild card-lytting blir målet som klienten ringjer opp, brukt som lokaladresse. Når dei midlertidige portane er tomme, returnerer binding `AddrInUse`. Å utføre accept på ein strømsocket som ikkje har fått `listen` kalla, blir fullført med `InvalidInput`.

`UdpDriver` overskriv `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` og `udp_send_gso`; i tillegg finst ikkje-blokkerande `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` og `try_send_gso`. `udp_recv_meta_from` og samla stiar rapporterer same metadata: `len` overstig ikkje mottakbufferens kapasitet, `truncated` markerer at datagrammet er korta ned, segmentstorleik og ECN-bitar blir verne uendra; standard `udp_recv_managed_from` hentar blokk via `buf_acquire` og deler uttømingsinjeksjon med andre administrerte blokkhendingar. Standard segmentlast er 1472 byte; mellombelse datagramportar blir tildelte frå 50000, og ved uttømde portar rapporterer bindinga `AddrInUse`.

`UdsDriver` dekkjer `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`; tabellen over lyttande stiar sikrar at same sti berre kan bindast éin gong, og lokaladressa blir uttrykt med ei uspesifisert adresse.

### Utvida kaossimulering

- `ExtChaosCfg` og `ExtChaosStat`: injiserer høvesvis overløp for katalogvakt (`watch_overflow_pct`), omattordning (`watch_reorder_pct`), bytelåsekonflikt (`lock_conflict_pct`), tak for UDS-handtakkvotering (`handle_quota_cap`) og avkortning av kontrollmelding (`cmsg_trunc_pct`).
- Dekningskontrakt: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, hardlenkar, softlenkar, områdelåsar, tidsstemple og vektorlesing/skriving), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` og `TtyDriver`, alle bevarer einkjerrne utan systemkall og er tilpassa Miri sine strenge kontrollar.
- Tilsvarande handtak: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` returnerer `MockSpawnRecord` for den aktuelle pid, med program, parametrar, miljø, arbeidskatalog, arva handtak, leverte signal og påventande status.

## Detaljar for ytelsesvurdering

${ ./bench/detail.md }
