# hio_mock

hio deterministiskā haosa aizmugursistēma vienkodola notikumu cilpai nodrošina reproducējamu kļūmju injicēšanu, tikai atmiņā darbojošos failu sistēmu un tīklu, kā arī manuāli virzāmu pulksteni. Tā uz pabeigšanu balstītu operāciju iesniegšanu, pabeigšanu, atcelšanu un atgūšanu apvieno vienā testēšanas cilpā, ļaujot atkārtoti pārbaudīt nulles kopēšanas, buferu aizņemšanās un lapu atgūšanas ceļus bez reāla kodola.

## Veiktspējas novērtējums

${ ./bench.md }

## Galvenās iezīmes

- Vienkodola kļūdu injicēšana: visas operācijas tiek rindātas uz viena un tā paša pavediena vadītāju, pēc sēklas tiek injicēti nesakārtoti pabeigumi, īsi pārsūtojumi, iznomātu buferu izsīkšana un aizkavēti pabeigumi.
- Lapu slotu tabula: `PagedSlab` 4 KB lapās ietver 64 in-flight slotus; pilnībā tukšās lapas tiek atlaidētas, izmantojot eksponenciāli pārvietotā vidējā līmeņa slieksni, periodiskās vai manuālās atgūšanas laikā; atgūšana pacel `gen_floor`, un aizkavētie pabeigumi nenonāk atkārtoti izmantotos slotus.
- Divu fāžu nulle-kopējums: `tcp_send_zc` vispirms saņem pabeigšanu ar `MORE`, buferis joprojām atrodas kodolā, tad `NOTIF` pamodina uzdevumu un atdod to pašu bloku; izmetot uzdevumu, `hio_slab::RawGuard` žetons atstāj īpašnieka tiesības slotā, un atbrīvojums notiek tikai saņemot paziņojumu.
- Spēju saskaņošana: `cap()` deklarē tikai reāli realizētās spējas, atmiņas tīklam nav kodola TLS deskriptoru, tāpēc `ktls` ir falsa.
- Tīri atmiņas aizmugure: `MockFs` saglabā direktoriju koku un failu saturu, `MockNet` izmanto baitu cilpu, lai savienotu plūsmas galapunktus, datagrammas atbalsta masveida sūtīšanu un saņemšanu, posmu izkraušanu, savienojuma sūtīšanu un saņemšanu (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL un skaidru noslogojuma paziņojuma bitu.
- Signāla injicēšana atmiņas stāvoklī: `SignalState` ar lokāņu brīvā saraksta palīdzību uztur `MockSignal` novērošanu, `inject_signal` un `inject_signal_err` saskaņā ar signāla bitu karti rezistē piegādi un kļūdas, starp secīgiem `await` notikumi nezūd, nav nepieciešami sistēmas izsaukumi un atomārās komandas.
- Manuāls pulkstenis: `MockClock` nolasās operētāj sistēmas laiku, testēšanas cikls to virza pakāpeniski, vadītājs katrā solī virza par fiksēti vienu milisekundi.
- Sēklas atkārtojamība: tā pati `ChaosCfg` sēkla rada to pašu kļūdu sekvenci; skaitītājus un slotu lapu izmaiņas var pakāpeniski salīdzināt.

## Failu izkārtojums

| Fails                    | Saturs                                                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Moduļu eksporti, publiskie interfeisi tiek importēti no pakuļa saknes.                                          |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` un nejaušās straumes.                              |
| `src/clock.rs`           | `MockClock` un nanosekunžu konstante uz milisekundi.                                                            |
| `src/wake.rs`            | `MockWake`, pavediena lokālais pamodīšanas reģistrs un vadītāja numurs.                                         |
| `src/signal.rs`          | `SignalState`, `MockSignal` un signāla lokāņu brīvais saraksts.                                |
| `src/topo.rs`            | `MockTopo` un fiksētais 12 procesoru izkārtojums.                                                               |
| `src/fs/`                | `MockFs` tīri atmiņas direktoriju koks un `MockFile` rokturi.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | `FsExtDriver` un `FsBulkDirDriver` īstenojums atmiņā.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` un `MockUnboundSock`.                                    |
| `src/net_ext.rs`         | `NetExtDriver` optimizēšana, datagrammu apskate un hasēšana.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` un `TtyDriver` simulācija, kā arī `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` un `UdsHandlePassDriver` simulācija. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` un paplašinājuma kļūdu ievadīšanas rādītāji.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, operāciju rinda un dažāda veida asinhronie uzdevumi.                        |
| `examples/mock_chaos.rs` | Pilns demonstrācija: topoloģija, nulle-kopija, atcelšana, faili, iznomātie buferi, lapu atgūšana un pulkstenis. |

## Lietošana un interfeisi

```rust
//! Deterministiskās haosa aizmugursistēmas darbināšana vienā pavedienā: simulētās topoloģijas izpēte, sūtīšana ar divfāžu nulles kopēšanu,
//! nākotnes uzdevuma atcelšana, kamēr kodols joprojām tur buferi, simulētā faila straumēšana simulētā ligzdā,
//! pārvaldītu saņemšanas buferu aizņemšanās un 4 KB slotu lapu samazināšana.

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

/// Atkārtojamas kļūdu straumes sēklas.
const SEED: u64 = 0x5eed_cafe;
/// Nulle-kopēšanas demonstrācijas slodze.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Simulētā faila rakstīšanas slodze.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Pārvaldītās saņemšanas slodze.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nanosekuntes skaitlis vienai simulētajai milisekundai.
const NS_PER_MS: u64 = 1_000_000;
/// Slotu skaits, ko iesniedz lapu sašaurināšanas demonstrācijā, pārsniedzot divas 4KB lapas.
const BURST_CNT: usize = 130;

/// Polēt `fut` starp cikla soļiem, līdz pabeigta.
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

/// Izprintēt 12 CPU, divu mezglu topoloģiju un vienu kodola novietojumu.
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

/// Izpildīt divu fāžu nulle-kopēšanas sūtīšanu un atdot to pašu buferi.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Pirmā fāze: kodols piegādā `MORE` un saglabā buferi.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Otrā fāze: `NOTIF` pamodina nākotni un atdod to pašu buferi.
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

/// Izmest nulle-kopēšanas nākotni, kamēr kodols vēl tur buferi.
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

  // Nākotne ir pazudusi, bet slots vēl tur buferi.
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

/// Rakstīt simulētā failā, rezervēt vietu un straumēt to simulētā ligzdā.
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

/// Aizņemt pārvaldīto saņemšanas buferi un panest injicēto izsīkumu.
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

/// Piepildīt vairākas slotu lapas, tad atgriezt brīvās lapas alikotājam.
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
  // Gaidīt, lai atgūto lapu vēlā pabeigšana ierodas un tiek izmesta.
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

/// Izlasīt divus pulksteņus un manuāli virzīt vadītāja laiku.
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

/// Izprintēt haosas dzināja savāktos skaitītājus.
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

Pilnīgu darbojošos demonstrējumu skatiet [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Interfeisi

### Vadītājs un platforma

`MockPlatform` implementē `Platform`: `probe_topo` atgriež `MockTopo`, `new_driver` atgriež vadītāju un pamodīšanas rokturi; saistītie tipi `Topo`, `Wake` un `Driver` attiecīgi ir `MockTopo`, `MockWake` un `MockDriver`.

`MockDriver` satur visu testēšanas cikla stāvokli, to var izmantot tikai pavedienā, kurā tas tika izveidots.

- `new` / `with_chaos`: izveido mierīgu draiveri saskaņā ar `DriverCfg` vai ar eksplicītu haosa konfigurāciju; abi atgriež `Rc<Self>` un `MockWake`. Nederīgs `DriverCfg` ģeometrija tiek noraidīta ar `InvalidInput` pirms jebkāda draivera stāvokļa reģistrēšanas.
- `tick`: pārsūta pagaidu rindu in-flight sarakstam un veic vienu soli, atgriež šī soļa pabeigto operāciju skaitu.
- `advance_clock` / `now_ns`: manuāli virza vai nolasās simulēto laiku.
- `chaos_stat`: iegūst skaitītāju uzņēmumu.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: in-flight slotu skaits, 4 KB lapu skaits, ģenerācijas līmenis un kopējais atgūto lapu skaits.
- `raw_wait_slot_cnt`: sākotnējais gatavības gaidīšanas slotu skaits; nulle nozīmē, ka nav slotu noplūdes.
- `tcp_pair` / `uds_pair`: izveido paaru savienotu plūsmas galu.
- `set_direct_io`: izvēlēties, vai pieņemt bez bufera atvēršanu.
- `take_wake_cnt` / `take_wake_record`: nolasās un nullē lokālo pamodīšanas ierakstu; otrais papildus atgriež pēdējo reizi reģistrēto avota kodolu `wake_from_core` īpašnieka pavedienā.
- Implementē `Clock`: `now_ns` pārsūta uz simulēto pulksteni.
- Reализация `IoDriver`: `flush_submit` pārvieto pagaidu rindu, `submit_wait` tikai virza vienu virtuālo soli un ignorē `timeout`, `reclaim_idle` nekavējoties atgūš brīvās lapas, `local_wake` atgriež pamodinājuma rokturi, kas norāda uz šo ciklu. Mock neapstāj reālus pavedienus: tīkla un failu stāvoklis pieder īpašnieka pavedienam, starp diviem soļiem nav ārēja avota, kas var pabeigt operāciju; tālu pamodinājums tikai `unpark` īpašnieka pavedienu, un reāls park ir nepieciešams, lai to novērotu. Reāla bloķēšana sabojātu determinismu un padarītu Miri nespējīgu pārbaudīt, tāpēc gaidīšanas semantika prasa, lai izsaucesis polētu pabeigšanu un atkal virzītu — to nevar interpretēt pēc kodola `submit_wait` bloķējošās semantikas.
- Tāpat implementē `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` un `FsDriver`, izvietojot failu un ligzdu pieprasījumus tajā pašā in-flight sarakstā.

### Haosa konfigurācija un skaitītāji

`ChaosCfg` apraksta kļūdu likmi; procentu lauki, iestatīti ar `with_*` metodēm, tiek samazināti līdz 100.

- `seed`: atkārtojamas nejaušās plūsmas sēkla.
- `reorder_pct`: nesakārtoto pabeigumu procenti.
- `short_io_pct`: saīsināto pārsūtojumu procenti.
- `short_max_len`: īsā pārsūtojuma maksimālais bajtu skaits.
- `enobufs_pct`: iznomātu buferu piešķiršanas neizdošanas procenti.
- `zc_notif_delay_max`: maksimālais aizkaves ciklu skaits pirms nulles kopēšanas paziņojuma; tipa garantija — nav nulle.
- `stale_cqe_pct`: aizkavētu pabeigumu atstāšanas procenti.
- `reclaim_every_tick`: cik soļos atkārtot tukšo lapu atgūšanu; nulle nozīmē izslēgts.
- `new`: mierīga konfigurācija bez kļūdu injicēšanas; `Default` ekvivalents `new(0)`.
- `stress`: augstas intensitātes konfigurācija — 40 % nesakārtotība, 35 % īsi pārsūtojumi, 64 baitu maksimālais īss pārsūtojums, 15 % izsīkšana, 3 soļu paziņojuma aizkave, 30 % aizkavētie, atgūšana ik 16 soļiem.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: paļaujas pārklāj atbilstošos laukus.

`ChaosStat` saglabā skaitītājus: `submit_cnt` iesniegto skaits, `complete_cnt` pabeigto skaits, `reorder_cnt` nepareizā secībā pabeigto skaits, `short_io_cnt` īsās pārsūtījumu skaits, `enobufs_cnt` izsīkumu reižu skaits (gan poola izsīkums, gan injicētais izsīkums tiek ieskaitīti), `zc_more_cnt` pirmo pabeigumu skaits ar `MORE`, `zc_notif_cnt` paziņojuma pabeigumu skaits, `cancel_cnt` ceļā izmesto uzdevumu skaits, `orphan_drop_cnt` atbrīvoto nepiekopto slotu skaits (gan pabeigšanas laikā atbrīvotie nepiekoptie sloti, gan jebkura pavediena atbrīvošanas laikā atbrīvotie neadoptētie galapunkti tiek ieskaitīti), `stale_cqe_injected_cnt` injicēto vēlo pabeigumu skaits, `stale_cqe_ignored_cnt` izmesto vēlo pabeigumu skaits, `reclaim_page_cnt` atgūto lapu skaits.

`is_enobufs` nosaka, vai kļūda ir injicētais izsīkums: klasificēta kā `OutOfMemory` un sistēmas kods ir vienāds ar injicēto marķieri `105`. Kļūdas vērtība tiek alokt bez pieprasījuma, poola izsīkums un injicētais izsīkums atgriež to pašu kļūdu.

### Topoloģija

`MockTopo` simulē 2 NUMA mezglus, katrs ar 2 veiktspējas kodoliem un 2 enerģijas efektivitātes kodoliem, katrs veiktspējas kodols ar 2 hiperšķiedra brāļiem, kopā 12 loģiskie procesori.

- `new` / `with_cpu_li` / `Default`: izveido noklusējuma izkārtojumu vai pēc aicinātāja sniegtā procesoru saraksta.
- `reset_pin`: notīra šī pavediena kodola piesaistes ierakstu.
- `Topology`: `probe` atgriež fiksētu izkārtojumu, `allowed_cpu_li` dod procesoru sarakstu, `pin_current` reģistrē aktuālo kodolu, `pin_verify` pārbauda ierakstu.

### Pamodināšana

`MockWake` ir starppavedienu pamodīšanas rokturis, kas implementē `RemoteWake`.

- `wake` / `wake_from_core`: īpašnieka pavedienā palielina skaitītāju, `wake_from_core` papildus reģistrē avota kodolu; citā pavedienā abi vienkārši sauc `Thread::unpark`, neizmanto reģistru.
- Pamodināšanas, kas ierauga pēc vadītāja iznīcināšanas, neatsāk reģistra ierakstu; pavediena lokālais reģistrs nepaliek piekārps.
- `MockDriver::take_wake_record` nolasās un nullē skaitītāju un pēdējo avota kodolu; `take_wake_cnt` atgriež tikai skaitītāju, tāpat nullē šo ierakstu.

### Pulkstenis

`MockClock` ir monots pulkstenis, kas nolasās operētāj sistēmas laiku.

- `new`: apstājas nullē.
- `now_ns` / `tick_cnt`: aktuālais nanosekunžu skaits un veikto soļu skaits.
- `advance` / `advance_ns`: virza pa laika intervālu vai nanosekunžu skaitu, piesātināta saskaitīšana.
- `step_tick`: virza par doto nanosekunžu skaitu un palielina soļu skaitu par vienu.
- `Clock::now_ns`: tāds pats nosaukums kā savā metode, pārsūta uz to pašu nolasījumu.

### Failu sistēma

`MockFs` ir `FsDriver` aizmugurējā tīra atmiņa implementācija: saknes katalogs ir `/`, ceļi tiek sadalīti ar `/` un `\` un vienkāršoti `.` un `..`, katrs atvērtais fails atbilst rokturim, kataloga saraksts tiek kārtots pēc nosaukuma. `MockFile` ir numurēts rokturis, kas implementē `Debug`.

- atverot tiek pārbaudīti `direct`, `create`, `create_new` un `truncate`; vecāka ceļam jābūt direktorijai; ekskluzīvas izveides gadījumā, sastopot aizņemtu nosaukumu (ieskaitot karājošu simbolisko saiti), tiek atgriezts `AlreadyExists`, un gala posma saite netiek sekojota.
- atverot tikai pievienošanai, tiek iegūtas rakstīšanas tiesības, un rakstīšana vienmēr notiek faila beigās; jauns fails izmanto izsaukuma veicēja norādītās piekļuves tiesību bitus, neizmantojot saimnieka umask; atkārtota atvēršana nemaina jau esošās tiesības.
- lasīšanas un rakstīšanas tiesības tiek pārbaudītas atbilstoši atvēršanas režīmam; pievienošana raksta faila beigās; netukša rakstīšana paplašina failu ar nullēm; tukša rakstīšana atgriež nulli, nemainot faila garumu un laika zīmogus; `file_alloc` tikai rezervē vietu; `file_set_len` maina garumu; garums, kas pārsniedz adreses telpu, tiek noraidīts, bet rezervēšanas neveiksme atgriež nepietiekamu atmiņu.
- reģistrētie sākotnējie desriptori saglabā atvēršanas režīmu un inode dzīvotspēju, kādi tie bija reģistrācijas brīdī; tos var pārņemt tikai vienu reizi, un pēc pārņemšanas aizvēršana atbrīvo sākotnējo atsauci.
- Kataloga operācijas ietver izveidi, rekursīvu izveidi, faila dzēšanu, tukša kataloga dzēšanu, pārsaukšanu, kataloga sinhronizāciju un saraksta veidošanu; saknes katalogu nevar dzēst vai pārsaukt, pārsaukšanā nevar pārvietot katalogu savā apakškogā.
- Ceļi, kas nav derīgs UTF-8, diapazona pārsniegums adresu telpā, nen tukšs katalogs utt. tiek atbilstoši kartēti `io::ErrorKind`.

`FsDriver` asociētais tips `File` ir `MockFile`; metodes ietver `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` kā arī `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver` metodes `send_file_raw` no simulētā faila nolasās norādīto diapazonu un raksta plūsmas galā, atgriežot faktisko bajtu skaitu.

### Buferu poļ un ligzdas

`MockBufPool` tiek izveidots ar `NetDriver::buf_pool_new`, saglabā fiksētu skaitu nulles inicializētu bloku.

- `total_cap` / `buf_len` / `free_cnt`: kopējais bloku skaits, bajtu skaits uz bloku un pašreizējie brīvie.
- Bloka saņemšanas kļūme ziņo `ENOBUFS`, injicētais izsīkums nonāk pie tās pašas kļūdas; `buf_acquire` un visas pārvaldītās saņemšanas ceļi dalās ar to pašu injicēšanas skaitītāju, tāpēc UDP pārvaldītās saņemšanas poola izsīkums mock vidē ir līdzīgi redzams.
- `MockManagedBuf` ir iznomāts bloks: `as_slice` dod inicializēto prefiksu, `cap` dod visa bloka kapacitāti, implementē `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` un `SetLen`; dekompozīcijā bloks tiek atgriezts polim.

`MockSock` ir ligzdas rokturs, kas reģistrēts vadītājā. `MockUnboundSock` ir rokturs, ko vadītājs atvēris, bet vēl nav nodots notikumu ciklam; `sock_adopt` pārbauda vadītāju un īpašnieka pavedienu, sveša roktura gadījumā ziņo `Unsupported`; jau pieņemts, bet neadoptēts rokturs, neatkarīgi no tā, vai tas tiek atbrīvots šajā vai citā pavedienā, raksta galapunkta numuru vadītāja kopīgajā atbrīvošanas rindā, un vadītājs to nākamajā solī atbrīvo, atbilstoši `UnboundSock` `Send` un lineāra īpašuma līgumam.

`NetDriver` metodes ietver `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` un `sock_close`; divas no standarta bibliotēkas ligzdu pāreņķemšanas metodes atgriež `Unsupported`.

`TcpDriver` pārraksta `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` un `tcp_shutdown`; `tcp_connect_with` vispirms izveido savienojumu un pēc tam nosūta buferi. Vīlslēga noklausīšanās pieņemtie savienojumi kā lokālo adresi izmanto klienta pieslēgšanās mērķi; kad pagaidu porti ir izsmelti, piesaiste atgriež `AddrInUse`. Ja `accept` tiek izpildīts uz straumes soketa, kuram nav izsaukts `listen`, darbība pabeidzas ar `InvalidInput`.

`UdpDriver` pārraksta `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` un `udp_send_gso`; papildus ir nebloķējošie `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` un `try_send_gso`. `udp_recv_meta_from` un masveida ceļa ziņojumi izmanto tādus pašus metadatus: `len` nepārsniedz saņemšanas bufera ietilpību, `truncated` norāda, ka datagramma ir apgriezta, bet posmu izmēri un ECN biti tiek saglabāti nemainīti; noklusējuma `udp_recv_managed_from` izmanto `buf_acquire`, lai iegūtu blokus, un koplieto tos ar citiem pārvaldītiem blokiem, līdz tie tiek izsmelti. Noklusējuma posmu slodze ir 1472 baiti, bet datagrammu īslaicīgie porti tiek piešķirti, sākot no 50000; kad tie ir izsmelti, piesaiste atgriež `AddrInUse`.

`UdsDriver` pārklāj `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` un `uds_shutdown`; ceļa ligzdošanas tabula garantē, ka tas pats ceļš var saistīties tikai vienu reizi, lokālais adresu ar nesaistītu adresu atzīmē.

### Paplašinota haosa simulācija

- `ExtChaosCfg` un `ExtChaosStat`: attiecīgi injecē direktoriju novērošanas pārpilnību (`watch_overflow_pct`), nepareizu secību (`watch_reorder_pct`), baītu slēdžu konfliktus (`lock_conflict_pct`), UDS rokturu kvotu robežu (`handle_quota_cap`) un vadības pakšu apgriešanu (`cmsg_trunc_pct`).
- Pārklāšanās līgumi: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, cietās saites, mīkšās saites, diapazona slēdzes, laika zīmogi un vektoru lasīšana-rakstīšana), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` un `TtyDriver` — visi saglabā vienkodolu režīmu bez sistēmas izsaukumiem un ir pielāgoti Miri stingrajai pārbaudei.
- Atbilstošie rokturi: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` atgriež šim pid atbilstošu `MockSpawnRecord`, kurā reģistrēta programma, parametri, vide, darba direktorija, mantotie rokturi, nosūtītie signāli un apturētā stāvokļa statuss.

## Veiktspējas novērtējuma detaļas

${ ./bench/detail.md }
