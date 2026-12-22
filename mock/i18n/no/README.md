# hio_mock

hios deterministiske kaos-backend gir en hendelsesløkke på én kjerne reproduserbar feilinjeksjon, et rent minnebasert filsystem og nettverk samt en klokke som fremmes manuelt. Den samler innsending, fullføring, avbrytelse og gjenvinning av fullføringsbaserte operasjoner i samme testløkke, slik at stier for nullkopiering, bufferutleie og sidegjenvinning kan verifiseres gjentatte ganger uten en virkelig kjerne.

## Ytelsesvurdering

${ ./bench.md }

## Sentralfunksjoner

- Enkjernet feilinjeksjon: Alle operasjoner kjøres i kø på en enkelt trådets driver, med forstyrret fullføringsrekkefølge, korte overføringer, uttømte forvaltede buffere og sene fullføringer injectert basert på frø.
- Paginert sporregister: `PagedSlab` huser 64 i-gang-spor på 4 KB-sider; helt tomme sider frigis ved eksponentielt glidende gjennomsnitt-vannstand under periodisk gjenvinning eller manuell gjenvinning; gjenvinning hever `gen_floor`, og sene fullføringer rammer ikke gjennbrukte spor.
- Tofaset nullkopiering: `tcp_send_zc` mottar først en fullføring med `MORE`, mens bufferet fortsatt er i kjernens eie. Deretter vekker `NOTIF` oppgaven og returnerer samme buffer. Når oppgaven forkastes, lar tokenet `hio_slab::RawGuard` eierskapet forbli i sporet, og det frigis først når varslingen ankommer.
- Egenskapssamsvar: `cap()` deklarerer bare egenskaper som faktisk er implementert. Minnenettverket har ingen TLS-deskriptor i kjernen, så `ktls` er usann.
- Backend utelukkende i minnet: `MockFs` lagrer katalogtreet og filinnholdet, mens `MockNet` kobler strømendepunkter med en bytering. Datagrammer støtter sending og mottak i batch, segmenteringsoffload, tilkoblet sending og mottak (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL og ECN-bit.
- Signalinnsprøyting i minnetilstand: `SignalState` vedlikeholder `MockSignal`-overvåking via en friteglist over kanaler, `inject_signal` og `inject_signal_err` låser fast leveringer og feil etter signalbitmønster, ingen hendelser tappes mellom påfølgende `await`, ingen systemkall eller atomære instruksjoner kreves.
- Manuelt ur: `MockClock` leser ikke operativsystemets tid, men fremmes trinnvis av testløkken; hvert trinn fremskytter ur med én millisekund.
- Reproduserbar frø: Samme `ChaosCfg`-frø produserer samme feilsekvens; tellere og siderspor-endringer kan sammenlignes steg for steg.

## Fyllayout

| Fil                      | Innhold                                                                                    |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Moduleksporter; alle offentlige grensesnitt importeres fra pakkeroten.                     |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` og tilfeldighetsstrømmen.                              |
| `src/clock.rs`           | `MockClock` og nanosekundkonstanten per millisekund.                                       |
| `src/wake.rs`            | `MockWake`, trådløkal vekkingregistrering og drivernummer.                                 |
| `src/signal.rs`          | `SignalState`, `MockSignal` og friteglist for signal-kanaler.                                |
| `src/topo.rs`            | `MockTopo` og det faste 12-prosessoroppsettet.                                             |
| `src/fs/`                | Rent minnebasert katalogtre i `MockFs` og `MockFile`-håndtak.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Minneimplementasjoner av `FsExtDriver` og `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` og `MockUnboundSock`.               |
| `src/net_ext.rs`         | Justering, inspeksjon og hasjede datagrammer for `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simuleringer av `ProcSpawnDriver`, `ShmDriver` og `TtyDriver`, samt `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simuleringer av `MountWatchDriver`, `WatchDriver` og `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` og tellere for utvidet feilinjeksjon.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, operasjonskø og ulike asynkrone oppgaver.                        |
| `examples/mock_chaos.rs` | Full demo: topologi, nullkopiering, avbrytelse, filer, bufferutlån, sidegjenvinning og ur. |

## Bruk og grensesnitt

```rust
//! Kjører den deterministiske kaos-backenden på én tråd: undersøker den simulerte topologien, sender med tofaset nullkopiering,
//! avbryter futuren mens kjernen fortsatt holder bufferet, strømmer den simulerte filen til en simulert socket,
//! leier administrerte mottaksbuffere og krymper sporsidene på 4 KB.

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

/// Frø for den reproduserbare feilstrømmen.
const SEED: u64 = 0x5eed_cafe;
/// Nyttelast for demonstrasjonen av nullkopiering.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Nyttelast som skrives til den simulerte filen.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Nyttelast som sendes til administrert mottak.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Antall nanosekunder i ett simulert millisekund.
const NS_PER_MS: u64 = 1_000_000;
/// Antall spor som sendes inn i demonstrasjonen av sidekrymping, nok til å overstige to sider på 4 KB.
const BURST_CNT: usize = 130;

/// Poller `fut` mellom hvert steg i løkken til den er fullført.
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

/// Skriver ut topologien med 12 CPU-er og to noder samt én kjernetilordning.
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

/// Utfører en tofaset nullkopieringssending og returnerer samme buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Fase én: Kjernen leverer `MORE` og beholder bufferet.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Fase to: `NOTIF` vekker futuren og returnerer samme buffer.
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

/// Forkaster nullkopierings-futuren mens kjernen fortsatt holder bufferet.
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

  // Futuren er borte, men sporet holder fortsatt bufferet.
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

/// Skriver til den simulerte filen, forhåndsallokerer plass og strømmer den til en simulert socket.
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

/// Leier en administrert mottaksbuffer og tolererer injisert ressursuttømming.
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

/// Fyller flere sporsider og returnerer deretter ledige sider til allokatoren.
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
  // Venter på at forsinkede fullføringer for gjenvunne sider ankommer og blir forkastet.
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

/// Leser to klokker og fremmer driverens tid manuelt.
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

/// Skriver ut tellere samlet inn av kaosmotoren.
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

En komplett, kjørbar demonstrasjon finnes i [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Grensesnitt

### Driver og plattform

`MockPlatform` implementerer `Platform`: `probe_topo` returnerer `MockTopo`, `new_driver` returnerer driver og vekkehåndtak; tilknyttede typer `Topo`, `Wake` og `Driver` er henholdsvis `MockTopo`, `MockWake` og `MockDriver`.

`MockDriver` eier hele testløkkens tilstand og kan kun brukes på tråden som opprettet den.

- `new` / `with_chaos`: Oppretter en rolig driver i henhold til `DriverCfg`, eller med eksplisitt kaotisk konfigurasjon; begge returnerer `Rc<Self>` og `MockWake`. Ugyldig `DriverCfg`-geometri avvises med `InvalidInput` før noen driverstatus registreres.
- `tick`: Flytter midlertidig kø til i-gang-listen og fremmer ett trinn, returnerer antall operasjoner fullført i dette trinnet.
- `advance_clock` / `now_ns`: Manuelt fremme eller lese simulasjonstid.
- `chaos_stat`: Henter en tellersnapshot.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: Antall i-gang-spor, antall 4 KB-sider, generasjonsgolv og akkumulert antall gjenvunne sider.
- `raw_wait_slot_cnt`: Antall opprinnelige klare ventelommer; null betyr at ingen lommer lekket.
- `tcp_pair` / `uds_pair`: Oppretter et par med opprettede strøm-endepunkter.
- `set_direct_io`: velger om ubuffret åpning skal godtas.
- `take_wake_cnt` / `take_wake_record`: Leste og nullstille lokalt vekkingregister; sistnevnte returnerer også den siste kjernen registrert via `wake_from_core` på eiertråden.
- Implementerer `Clock`: `now_ns` videresendes til simulert ur.
- Implementerer `IoDriver`: `flush_submit` flytter mellomlagringskøen, `submit_wait` fremmer bare ett virtuelt steg og ignorerer `timeout`, `reclaim_idle` gjenvinner umiddelbart ledige sider, og `local_wake` returnerer et vekkehåndtak som peker på denne løkken. Mocken parkerer ikke virkelige tråder: Både nettverks- og filtilstand tilhører eiertråden, og det finnes ingen ekstern kilde som kan fullføre operasjoner mellom trinnene. Fjernvekking kaller bare `unpark` på eiertråden, og tråden må faktisk være parkert for at dette skal kunne observeres. Virkelig blokkering vil også ødelegge determinismen og gjøre det umulig for Miri å kontrollere koden. Ventesemantikken krever derfor at den som kaller, poller etter fullføring og fremmer på nytt, og må ikke tolkes som blokkeringsemantikken til kjernens `submit_wait`.
- Implementerer også `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` og `FsDriver`, som plasserer fil- og sokkelforespørsler i samme i-gang-liste.

### Kaosekonfigurasjon og tellere

`ChaosCfg` beskriver feilfrekvenser; prosentfeltene avrundes ned til 100 ved innstilling via `with_*`-metoder.

- `seed`: Frø for reproduserbar tilfeldig strøm.
- `reorder_pct`: Prosentandel for forstyrret fullføringsrekkefølge.
- `short_io_pct`: Prosentandel for avkappede overføringer.
- `short_max_len`: Maks antall byte for korte overføringer.
- `enobufs_pct`: Prosentandel for mislykkede forvalte bufferallokeringer.
- `zc_notif_delay_max`: Maksimalt antall forsinkelsestikk før nullkopieringsvarsel; typen garanterer at verdien ikke er null.
- `stale_cqe_pct`: Prosentandel for late fullføringer som forlates.
- `reclaim_every_tick`: Hvor ofte (i trinn) inaktive sider gjenvinnes; null betyr deaktivert.
- `new`: Rolig konfigurasjon uten feilinjeksjon; `Default` er ekvivalent med `new(0)`.
- `stress`: Høyintensitetskonfigurasjon – 40 % forstyrring, 35 % korte overføringer, kortoverføringsgrense 64 byte, 15 % uttømme, varseldely 3 trinn, 30 % late, gjenvinning hvert 16. trinn.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: Punktvis overrides av tilsvarende felter.

`ChaosStat` lagrer tellere: `submit_cnt` antall innsendinger, `complete_cnt` antall fullføringer, `reorder_cnt` antall omordninger, `short_io_cnt` antall korte overføringer, `enobufs_cnt` antall ressursuttømminger (både uttømt pool og injisert uttømming telles), `zc_more_cnt` antall første fullføringer med `MORE`, `zc_notif_cnt` antall varslingsfullføringer, `cancel_cnt` antall pågående oppgaver som forkastes, `orphan_drop_cnt` antall frigitte foreldreløse spor (både foreldreløse spor frigitt ved fullføring og ikke-adopterte endepunkter frigitt ved destruksjon på en vilkårlig tråd telles), `stale_cqe_injected_cnt` antall injiserte forsinkede fullføringer, `stale_cqe_ignored_cnt` antall forkastede forsinkede fullføringer og `reclaim_page_cnt` antall gjenvunne sider.

`is_enobufs` avgjør om en feil er injisert ressursuttømming: Den klassifiseres som `OutOfMemory`, og systemkoden er lik injeksjonsmerket `105`. Feilverdien allokerer ingenting, og både uttømt pool og injisert uttømming returnerer samme feil.

### Topologi

`MockTopo` simulerer 2 NUMA-noder, hver med 2 ytelseskjerner og 2 energikjerner, hver ytelseskjerne med 2 hypertrådssøstre – totalt 12 logiske prosessorer.

- `new` / `with_cpu_li` / `Default`: Bygger standardoppsett, eller med prosessorliste gitt av kalleren.
- `reset_pin`: Rydder kjerneping for gjeldende tråd.
- `Topology`: `probe` returnerer det faste oppsettet, `allowed_cpu_li` gir prosessorlisten, `pin_current` registrer gjeldende prosessor, `pin_verify` verifiserer registreringen.

### Vekking

`MockWake` er et tverrtråds vekkehåndtak som implementerer `RemoteWake`.

- `wake` / `wake_from_core`: På eiertråden inkrementeres telleren; `wake_from_core` registrerer også kildekjernen. På andre tråder kaller begge kun `Thread::unpark` og endrer ikke registeret.
- Vekking som ankommer etter at driveren er ødelagt gjenoppretter ikke registerposten; trådløkalt register forblir ikke.
- `MockDriver::take_wake_record` leser og nullstiller teller og siste kildekjerne; `take_wake_cnt` returnerer kun telleren og nullstiller også posten.

### Ur

`MockClock` er et monotont ur som ikke leser operativsystemets tid.

- `new`: Står ved nulltidspunkt.
- `now_ns` / `tick_cnt`: Gjeldende nanosekund og utførte trinn.
- `advance` / `advance_ns`: Fremme med tidsintervall eller nanosekunder, mætningstillegg.
- `step_tick`: Fremme gitt antall nanosekunder og inkrementere trinn.
- `Clock::now_ns`: Samme navn som innebygd metode, videresender til samme avlesning.

### Filsystem

`MockFs` er den minnebaserte implementasjonen bak `FsDriver`: rotkatalog er `/`, stier deles på `/` og `\` og oppløses `.` og `..`; hver åpnet fil samsvarer med et håndtak; kataloglister er sortert etter navn. `MockFile` er et nummerert håndtak som implementerer `Debug`.

- Ved åpning kontrolleres `direct`, `create`, `create_new` og `truncate`; foreldrepasen må være en katalog. Eksklusiv opprettelse returnerer `AlreadyExists` dersom navnet allerede er i bruk (inkludert løse symbolske lenker), og følger ikke lenker i siste segment.
- Åpning bare for tillegg gir skriveadgang, og skriving skjer alltid på slutten av filen. Nye filer bruker tillatelsesbitene som kalleren sender inn; vertens umask brukes ikke, og gjenåpning endrer ikke eksisterende tillatelser.
- Lesing og skriving kontrolleres mot tillatelsene ved åpningstilstanden; tilleggsskriving skjer på slutten av filen. Ikke-tom skriving utvider filen med nuller; tom skriving returnerer null uten å endre lengde eller tidsstempel. `file_alloc` reserverer bare kapasitet; `file_set_len` justerer lengden. Lengder som overskrider adresseområdet avvises, og mislykket reservasjon returnerer utilstrekkelig minne.
- Registrerte råhåndter beholdt åpningstilstanden og inoden fra registreringstidspunktet, og kan bare overtas én gang. Lukking etter overtakelse frigjør den opprinnelige referansen.
- Katalogoperasjoner dekker oppretting, rekursiv oppretting, sletting av filer, sletting av tomme kataloger, omdøping, katalogsynkronisering og listing; rotkatalog kan ikke slettes eller omdøpes, og omdøping kan ikke flytte en katalog inn i sitt eget undertre.
- Stier som ikke er gyldig UTF-8, intervalloverskrid i adresserommet, ikke-tomme kataloger og lignende kartlegges til tilsvarende `io::ErrorKind`.

`FsDriver`s assosierte type `File` er `MockFile`, og metodene omfatter `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`-sin `send_file_raw` leser et spesifikt intervall fra en simulert fil og skriver til et strøm-endepunkt, og returnerer faktisk antall byte.

### Bufferpule og sokkeler

`MockBufPool` opprettes av `NetDriver::buf_pool_new` og lagrer et fast antall null-initialiserte blokker.

- `total_cap` / `buf_len` / `free_cnt`: Totalt antall blokker, byte per blokk og gjeldende antall frie.
- Hvis henting av en blokk mislykkes, rapporteres `ENOBUFS`; injisert uttømming fører til samme feil. `buf_acquire` og alle administrerte mottaksstier deler samme injeksjonsteller, så pooluttømming ved administrert mottak av UDP-pakker er også synlig i mocken.
- `MockManagedBuf` er en utlånt blokk: `as_slice` gir initialisert prefiks, `cap` gir total kapasitet, implementerer `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` og `SetLen`; ved ødeleggelse returneres blokken til pulen.

`MockSock` er et socket-håndtak registrert hos driveren. `MockUnboundSock` er et håndtak som driveren har åpnet, men som ennå ikke er overlevert til hendelsesløkken. `sock_adopt` kontrollerer driver og eiertråd, og eksterne håndtak gir `Unsupported`. Et akseptert, men ikke adoptert håndtak skriver endepunktsnummeret til driverens delte frigivelseskø uansett om det destrueres på denne tråden eller en annen, og driveren frigir det i neste steg, i samsvar med `UnboundSock`s kontrakter for `Send` og lineært eierskap.

`NetDriver`-metoder: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` og `sock_close`; de to som overtar standardbiblioteksokkeler returnerer `Unsupported`.

`TcpDriver` overskriver `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`; `tcp_connect_with` oppretter først forbindelsen før den sender bufferinnholdet. Ved aksept av forbindelser fra en wildcard-lytting brukes klientens oppringingsmål som lokal adresse; når de midlertidige portene er oppbrukt, rapporterer bindingen `AddrInUse`. Accept på en strømsocket som ikke har kalt `listen`, fullføres med `InvalidInput`.

`UdpDriver` dekker `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` og `udp_send_gso`. I tillegg finnes de ikke-blokkerende `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` og `try_send_gso`. `udp_recv_meta_from` og batch-stiene rapporterer samme metadata: `len` overstiger ikke kapasiteten til mottaksbufferen, `truncated` angir at datagrammet ble avkortet, og segmentstørrelse og ECN-bit beholdes uendret. Standardimplementasjonen av `udp_recv_managed_from` henter blokker via `buf_acquire` og bruker samme mekanisme for å injisere oppbrukttilstand som andre administrerte blokkhentinger. Standard nyttelast per segment er 1472 byte, og midlertidige porter for datagrammer tildeles fra og med 50000. Når portene er oppbrukt, rapporterer bindingen `AddrInUse`.

`UdsDriver` dekker `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`; stibinde-tabellen sikrer at samme sti kun kan bindes én gang; lokal adresse vises som uspesifisert adresse.

### Utvidet kaos-simulering

- `ExtChaosCfg` og `ExtChaosStat`: henholdsvis injeksjon av katalogovervåkingsoverflyt (`watch_overflow_pct`), omordning (`watch_reorder_pct`), byte-låsekonflikter (`lock_conflict_pct`), UDS-håndtakskvotagrense (`handle_quota_cap`) og kontrollmeldingskutt (`cmsg_trunc_pct`).
- Dekningsavtale: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, hardlenker, symlenker, intervall-låser, tidsstempel og vektor-I/O), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` og `TtyDriver`, alle holdt på enkeltkjerne uten systemkall og tilpasset Miris strenge kontroller.
- Tilsvarende håndtak: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` returnerer `MockSpawnRecord` for den aktuelle pid-en og registrerer program, argumenter, miljø, arbeidskatalog, arvede håndtak, leverte signaler og suspensjonsstatus.

## Detaljer om ytelsesvurderingen

${ ./bench/detail.md }
