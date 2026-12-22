# hio_mock

hio deterministični kaosovni backend, ki dogodkovni zanki na enem jedru zagotavlja ponovljivo vnašanje okvar, čistomemorski datotečni sistem in omrežje ter ročno napredujočo uro. Oddajo, dokončanje, preklic in porabo operacij s slogom dokončanja združi v eno testno zanko, s čimer omogoči ponovljeno preverjanje poti brez kopiranja, izposojanja odsekov in porabe strani brez dejanskega jedra.

## Preizkus zmogljivosti

${ ./bench.md }

## Glavne značilnosti

- Enojedrovno vstavljanje napak: vse operacije se razporedijo v vrsto na gonilniku ene same niti, po semenu pa se vstavlja izrazokončno dokončanje, kratki prenos, izčrpanost upravljanega odseka in zamudno dokončanje.
- Stranska tabela odprtin: `PagedSlab` v straneh po 4 KB namesti 64 aktivnih odprtin; popolnoma prazne strani se po eksponentnem premičnem povprečju vode sproščajo ob periodičnem ali ročnem odzivanju; odzivanje dvigne `gen_floor`, zamudno dokončanje pa ne doseže ponovno uporabljene odprtine.
- Dvofazno brez kopiranja: `tcp_send_zc` najprej prejme dokončanje s `MORE`, odsek še drži jedro, nato `NOTIF` zbudi nalogo in vrne istega odseka; ko se naloga vrže, žeton `hio_slab::RawGuard` lastništvo pusti v vrzeli, sprosti pa šele ob prihodu obvestila.
- Uskladitev zmožnosti: `cap()` razglasi le zmožnosti dejanske izvedbe, pomnilniško omrežje nima opisnikov jedrskega TLS, zato je `ktls` laž.
- Backend, ki uporablja zgolj pomnilnik: `MockFs` shranjuje drevo imenikov in vsebine datotek, `MockNet` pa z zankami bajtov povezuje konce tokov; paketi omogočajo množično pošiljanje in sprejemanje, razdeljeno razkladanje, pošiljanje in sprejemanje prek vzpostavljenih povezav (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL ter bit eksplicitnega obveščanja o zastoju.
- Vpis signala v pomnilniškem stanju: `SignalState` vzdržuje poslušanje `MockSignal` s prostim seznamom predalov; `inject_signal` in `inject_signal_err` po bitnem nizu signala z zaklepom oddateta prenos in napako; med zaporednimi `await`i se ne izgubi noben dogodek, brez klicev k sistemu in atomskih ukazov.
- Ročna ura: `MockClock` ne bere sistema časa, poganja ga preskusna zanka po korakih, gonilnik pa vsak korak napreduje natanko eno milisekundo.
- Reproducibilnost po semenu: isto seme `ChaosCfg` proizvede isto zaporedje napak, števci in spremembe odprtin ter strani so možno primerjati korak za korakom.

## Postavitev datotek

| Datoteka                 | Vsebina                                                                                                |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Izvoz modula; javni vmesniki se uvozijo z vrha paketa.                                                 |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` in naključni tok.                              |
| `src/clock.rs`           | `MockClock` in konstanta za nanosekunde na milisekundo.                                                |
| `src/wake.rs`            | `MockWake`, nitno-lokalna registracija budenja in številka gonilnika.                                  |
| `src/signal.rs`          | `SignalState`, `MockSignal` in prosti seznam signalnih predalov.                                |
| `src/topo.rs`            | `MockTopo` in fiksna postavitev 12 predelovalnikov.                                                    |
| `src/fs/`                | `MockFs`: drevo imenikov v pomnilniku in ročaji `MockFile`.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Pomnilniški implementaciji `FsExtDriver` in `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` in `MockUnboundSock`.                           |
| `src/net_ext.rs`         | Prilagajanje, pregledovanje in razprševanje paketov pri `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simulacije `ProcSpawnDriver`, `ShmDriver` in `TtyDriver` ter `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simulacije `MountWatchDriver`, `WatchDriver` in `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` in števci za vbrizgavanje napak v razširitvah.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, vrsta operacij in različne vrste asinkronih nalog.                        |
| `examples/mock_chaos.rs` | Celoten demo: topologija, brez kopiranja, preklic, datoteke, posojilo odseka, odzivanje strani in ura. |

## Uporaba in vmesnik

```rust
//! Na eni niti poganja deterministični kaosovni backend: raziskuje simulirano topologijo, pošilja z dvofaznim brez kopiranja,
//! prekliče futuro, medtem ko jedro še drži odsek, simulirano datoteko pretoči v simuliran konekter,
//! izposodi upravljan odsek za prejem in skrči 4KB strani vrzeli.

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

/// Semeno za ponovljiv tok okvar.
const SEED: u64 = 0x5eed_cafe;
/// Naloga za demonstracijo brez kopiranja.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Naloga za pisanje v simulirano datoteko.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Naloga za pošiljanje v upravljan prejem.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Število nanosekund za eno simulirano milisekundo.
const NS_PER_MS: u64 = 1_000_000;
/// Število oddanih vrzel v demonstraciji skrčenja strani, večje od dveh strani 4KB.
const BURST_CNT: usize = 130;

/// V presledkih med koraki zanke opazuje `fut`, dokler se ne dokonča.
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

/// Natisne topologijo s 12 CPU in dvema vozliščema ter eno razporeditev jedra.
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

/// Izvede dvofazno pošiljanje brez kopiranja in vrne istega odseka.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Prva faza: jedro odda `MORE` in zadrži odsek.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Druga faza: `NOTIF` zbudi futuro in vrne istega odseka.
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

/// Vrgе futuro brez kopiranja, medtem ko jedro še drži odsek.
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

  // Futuro je že vržena, vendar vrzel še drži odsek.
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

/// Zapiše v simulirano datoteko, rezervira prostor in jo pretoči v simuliran konekter.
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

/// Izposodi upravljan odsek za prejem in prenese vnašeno izčrpanost.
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

/// Iznasli nekaj vrzeli, nato proste strani vrne dodeljevalcu.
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
  // Čaka, da zamudno dokončanje porabe strani pride in se vrže.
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

/// Prebere dve uri in ročno napreduje čas gonilnika.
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

/// Natisne štvalke, ki jih zbere kaosovni motor.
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

Polnopravni zagonljivi prikaz je na voljo v [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Vmesnik

### Gonilnik in platforma

`MockPlatform` implementira `Platform`: `probe_topo` vrne `MockTopo`, `new_driver` vrne gonilnik in ročico za buditve; asocirani tipi `Topo`, `Wake` in `Driver` so oziroma `MockTopo`, `MockWake` in `MockDriver`.

`MockDriver` drži celoten stanje preskusne zanke in je na voljo le v niti, ki ga je ustvarila.

- `new` / `with_chaos`: Ustvari miren gonilnik v skladu z `DriverCfg` ali z eksplicitno konfiguracijo kaosa; oba vrneta `Rc<Self>` in `MockWake`. Neveljavna `DriverCfg` geometrija se zavrne z `InvalidInput` pred registriranjem kateregakoli stanja gonilnika.
- `tick`: prenese zadoženo vrsto v seznam aktivnih in napreduje en korak, vrne število operacij, dokončanih v tem koraku.
- `advance_clock` / `now_ns`: ročno napreduje ali prebere simulirani čas.
- `chaos_stat`: prenese posnetek števcev.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: število aktivnih odprtin, število strani 4 KB, spodnja meja generacije in skupno število odzvanih strani.
- `raw_wait_slot_cnt`: Število izvornih rež za čakanje na pripravljenost; nič pomeni, da ni zamujenih rež.
- `tcp_pair` / `uds_pair`: ustvari povezano dvojico tokovnih koncev.
- `set_direct_io`: izbere, ali se sprejme neposredno odpiranje brez odseka.
- `take_wake_cnt` / `take_wake_record`: prebere in niči lokalno zabeležko budenja; slednja vrne tudi zadnje izvorno jedro, registrirano v lastniški niti prek `wake_from_core`.
- Implementira `Clock`: `now_ns` posreduje simulirani uri.
- Izvede `IoDriver`: `flush_submit` prenese odloženo vrsto, `submit_wait` napreduje le za en virtualni korak in ignorira `timeout`, `reclaim_idle` takoj porabi proste strani, `local_wake` vrne ročaj zbujanja, ki kaže na to zanko. Mock ne parkira dejanskih niti: stanje omrežja in datotek pripada lastniški niti, med korakoma ni zunanjega vira, ki bi dokončal operacijo; oddaljeno zbuhanje le `unpark` lastniške niti, opaziti pa ga je mogoče šele z dejanskim parkiranjem. Dejansko blokiranje bi tudi uničilo determinističnost in onemogočilo preverjanje s Mirijem, zato pomen čakanja zahteva, da klicatelj opazi dokončanje in znova napreduje, ne da bi se ga razumelo po blokiralnem pomenu jedrskega `submit_wait`.
- Hkrati implementira `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` in `FsDriver`; datotečne in vtične zahteve razporedi v isti seznam aktivnih.

### Kaotične nastavitve in števci

`ChaosCfg` opisuje stopnjo napak; odstotkovna polja se pri nastavljanju z metodami `with_*` obrežejo na 100.

- `seed`: seme reproducibilnega naključnega toka.
- `reorder_pct`: odstotek izrazokončnega dokončanja.
- `short_io_pct`: odstotek prekinjenih prenosov.
- `short_max_len`: največje število bajtov kratkega prenosa.
- `enobufs_pct`: odstotek neuspehov pri dodeli upravljanega odseka.
- `zc_notif_delay_max`: največje število časovnih enot zakasnitve pred obvestilom o pošiljanju brez kopiranja; tip zagotavlja, da vrednost ni nič.
- `stale_cqe_pct`: odstotek zapuščenih zamudnih dokončanj.
- `reclaim_every_tick`: vsakih koliko korakov se odziva prazne strani; nič pomeni izklopljeno.
- `new`: mirna nastavitev, ne vstavlja napak; `Default` je ekvivalentno `new(0)`.
- `stress`: intenzivna nastavitev – izrazokončno 40 %, kratki prenos 35 %, zgornja meja kratkega prenosa 64 B, izčrpanost 15 %, zamuda obvestila 3 koraki, zamudno 30 %, odzivanje vsakih 16 korakov.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: prekrivanje posameznih polj.

`ChaosStat` shranjuje štvalke: `submit_cnt` število oddaj, `complete_cnt` število dokončanj, `reorder_cnt` število zamenjanih vrst, `short_io_cnt` število kratkih prenosov, `enobufs_cnt` število izčrpanosti (štejejo tako izčrpanost bazena kot vnašena izčrpanost), `zc_more_cnt` število prvih dokončanj s `MORE`, `zc_notif_cnt` število dokončanj z obvestilom, `cancel_cnt` število nalog v teku, ki so se vrgle, `orphan_drop_cnt` število sproščenih osamljenih vrzel (štejejo osamljene vrzeli, sproščene ob dokončanju, in neposvojene končnice, sproščene ob uničenju poljubne niti), `stale_cqe_injected_cnt` število vnašenih zamudnih dokončanj, `stale_cqe_ignored_cnt` število vrgenih zamudnih dokončanj, `reclaim_page_cnt` število porabljenih strani.

`is_enobufs` ugotovi, ali napaka predstavlja vnašeno izčrpanost: razvrščena je kot `OutOfMemory` in sistemski kod je enak vnašeni oznaki `105`. Vrednost napake ne dodeljuje ničesar, izčrpanost bazena in vnašena izčrpanost vrneta isto napako.

### Topologija

`MockTopo` simulira 2 vozla z neenakomernim dostopom do pomnilnika (NUMA); vsako vozlo ima 2 jedri za zmogljivost in 2 jedra za energetsko učinkovitost, vsako jedro za zmogljivost pa ima 2 nitni brati – skupaj 12 logičnih predelovalnikov.

- `new` / `with_cpu_li` / `Default`: konstruira privzeto postavitev ali jo sestavi po seznamu predelovalnikov, ki ga poda klicatelj.
- `reset_pin`: počisti zapis vezave trenutne niti.
- `Topology`: `probe` vrne fiksno postavitev, `allowed_cpu_li` poda seznam predelovalnikov, `pin_current` zabeleži trenutnega predelovalnika, `pin_verify` preveri zapis.

### Bujenje

`MockWake` je ročica za buditve prek nit, implementira `RemoteWake`.

- `wake` / `wake_from_core`: v lastniški niti prišteva, `wake_from_core` zabeleži tudi izvorno jedro; v drugi niti oba kličeta le `Thread::unpark` in ne posegata v register.
- Budenja, ki pridejo po uničenju gonilnika, ne ponovno ustanovijo zapisov; nitno-lokalni register ne ostane.
- `MockDriver::take_wake_record` prebere in niči števila ter zadnji izvor; `take_wake_cnt` vrne le številko, prav tako pa to zabeležko niči.

### Ura

`MockClock` je monoton ura, ki ne bere sistema časa.

- `new`: postane na ničli.
- `now_ns` / `tick_cnt`: trenutno število nanosekund in izvedenih korakov.
- `advance` / `advance_ns`: napreduje za časovni interval ali število nanosekund, z nasičenim seštevanjem.
- `step_tick`: napreduje za podano število nanosekund in poveča število korakov za eno.
- `Clock::now_ns`: enako ime kot lastna metoda, posreduje v isto uro.

### Datotečni sistem

`MockFs` je čisto pomnilniška implementacija za `FsDriver`: korenski imenik je `/`, poti se delijo po `/` in `\` ter razrešijo `.` in `..`, vsaka odprta datoteka ustreza eni ročici, seznami imenikov so razvrščeni po imenu. `MockFile` je ročica s številko, implementira `Debug`.

- Ob odprtju se preverijo `direct`, `create`, `create_new` in `truncate`; nadrejena pot mora biti imenik, ekskluzivna kreacija ob že zasedenem imenu (vključno
- Pri odpiranju v načinu samo-dopisovanja se pisalne pravice pridobijo že ob odprtju, zapisovanje pa se vedno izvede na koncu datoteke; pri ustvarjanju nove datoteke se uporabijo pravice, posredovane s strani kličočega, umask gostitelja se ne uporabi, ponovno odprtje pa ne spremeni že obstoječih pravic.
- Branje in pisanje preverjata pravice glede na način odprtja; dopisovanje se izvede na koncu datoteke; neprazni zapis datoteko razširi z ničlami; prazen zapis vrne nič, dolžina in časovni žig pa ostanejo nespremenjena; `file_alloc` le rezervira prostornino; `file_set_len` prilagodi dolžino; dolžine, ki presegajo naslovni prostor, se zavrnejo, neuspešna rezervacija pa vrne napako o pomanjkanju pomnilnika.
- Registrirani izvorni ročaj ohrani način odprtja iz časa registracije, inode pa ostane živ; ročaj je mogoče prevzeti le enkrat, zaprtje po prevzemu pa sprosti prvotno referenco.
- Imeniške operacije pokrivajo ustvarjanje, rekurzivno ustvarjanje, brisanje datoteke, brisanje praznega imenika, preimenovanje, sinhronizacijo imenika in seznami; korenskega imenika ni mogoče izbrisati ali preimenovati, preimenovanje pa ne sme premakniti imenika v njegovo lastno poddrevo.
- Neveljavno UTF-8 pot, prekorakitev naslovne zasege, neprazen imenik in podobne okoliščine se preslikajo na ustrezne `io::ErrorKind`.

Povezana vrsta `File` v `FsDriver` je `MockFile`, metode vključujejo `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` ter `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` za `SendFileDriver` prebere podan razpon iz simulirane datoteke in ga zapiše v tokovni konec, vrne dejansko število bajtov.

### Bazen odsekov in vtičnice

`MockBufPool` ga ustvari `NetDriver::buf_pool_new`; hrani fiksno število ničlo inicializiranih blokov.

- `total_cap` / `buf_len` / `free_cnt`: skupno število blokov, število bajtov na blok in trenutno na voljo.
- Neuspešno pridobivanje odseka poroči `ENOBUFS`, vnašena izčrpanost privede do iste napake; `buf_acquire` in vse upravljalne poti prejemanja delijo isto vnašeno števec, zato je izčrpanost bazena za upravljanje prejema UDP v mocku prav tako vidna.
- `MockManagedBuf` je izposojen blok: `as_slice` poda inicializirani prefiks, `cap` kapaciteto celotnega bloka; implementira `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` in `SetLen`; ob razgradnji vrne blok v bazen.

`MockSock` je ročaj konektra, vpisan v gonilnik. `MockUnboundSock` je ročaj, ki ga gonilnik odpre, a še ni izdal dogodkovni zanki; `sock_adopt` preveri gonilnik in lastniško nit, tuj ročaj poroči `Unsupported`; sprejet, a neposvojen ročaj, ali se uniči na tej niti ali na drugi, številko končnice zapiše v skupno sprostitveno vrsto gonilnika, ki jo sprosti v naslednjem koraku, skladno s `Send` in linearno lastniško pogodbo za `UnboundSock`.

Metode `NetDriver` so `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` in `sock_close`; dve metodi za prevzem standardnih knjižničnih vtičnic vrne `Unsupported`.

`TcpDriver` nadomešča `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` in `tcp_shutdown`; `tcp_connect_with` se najprej poveže, nato pa pošlje predpomnilnik. Povezave, sprejete s poslušanjem na splošnem naslovu, uporabijo cilj, s katerim se je odjemalec povezal, kot lokalni naslov; ko se začasne vrata izčrpajo, vezanje vrne `AddrInUse`. Izvedba accepta na tokovnem soketu, pri katerem `listen` ni bil klican, se konča z `InvalidInput`.

`UdpDriver` nadomešča `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` in `udp_send_gso`; poleg tega so na voljo neblokirajoče različice `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` in `try_send_gso`. `udp_recv_meta_from` in množične poti poročajo o istih metapodatkih: `len` ne preseže zmogljivosti sprejemnega predpomnilnika, `truncated` označuje, da je bil paket skrajšan, velikosti segmentov in bita ECN pa ostanejo nespremenjene; privzeta `udp_recv_managed_from` pridobi bloke prek `buf_acquire` in jih deli z drugimi upravljanimi bloki, pri čemer vbrizgavanje izčrpanja velja za vse. Privzeta velikost segmenta je 1472 bajtov, začasne številke vrat za pakete pa se dodeljujejo od 50000 naprej; ko se izčrpajo, se pri vezavi javi `AddrInUse`.

`UdsDriver` pokriva `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` in `uds_shutdown`; miza poslušanja poti zagotavlja, da se ista pot veže le enkrat; lokalni naslov se izraža z neopredeljenim naslovom.

### Razširjena kaotična simulacija

- `ExtChaosCfg` in `ExtChaosStat`: oziroma vpisujejo preobremenitev spremljanja mape (`watch_overflow_pct`), premešanje (`watch_reorder_pct`), spore z zaklepi (`lock_conflict_pct`), omejitev kvote ročkov UDS (`handle_quota_cap`) in odrez krmilnih sporočil (`cmsg_trunc_pct`).
- Pokritost pogodbe: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, trdne povezave, mehke povezave, območni zaklepi, časovne značke ter vektorsko branje in pisanje), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` in `TtyDriver`; vse s enim jedrom brez klicev k sistemu in usklajene s strogimi preverjanji Miri.
- Ustrezni ročaji: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` vrne `MockSpawnRecord` za ta pid, ki vsebuje program, argumente, okolje, delovni imenik, podedovane ročaje, poslane signale in stanje zadržanih signalov.

## Podrobnosti preizkusa zmogljivosti

${ ./bench/detail.md }
