# hio_mock

hio-ren kaos-atzealde deterministak nukleo bakarreko gertaera-begiztarako akats-injekzio errepikagarria, memoria-hutseko fitxategi-sistema eta sarea, eta eskuz aurreratzen den erlojua eskaintzen ditu. Buruketa-oinarriko eragiketen bidalketa, buruketa, ezeztapena eta berreskurapena proba-begizta berean jartzen ditu, zero-kopiaren, buffer-maileguaren eta orri-berreskurapenaren bideak benetako kernelik gabe behin eta berriz egiaztatu daitezen.

## Errendimenduaren ebaluazioa

${ ./bench.md }

## Ezaugarri nagusiak

- Nukleo bakarreko akats-injekzioa: eragiketa guztiak hari bereko driverrean ilaran jartzen dira, eta hazia(n) arabera ordena-nahasteko osatzeak, transferentzia laburrak, kudeatutako bufferren agortzeak eta berandutako osatzeak injektatzen dira.
- Orrialde-slot taula: `PagedSlab`-ek 4 KB-ko orrialdetan bidean dauden 64 slot hartzen ditu; guztiz hutsik dauden orrialdeak batezbesteko mugikor esponentzialeko ur-mailaren arabera askatzen dira berreskurapen periodikoan edo eskuzkoan; berreskurapenak `gen_floor` igotzen du, eta berandutako osatzeek ez dute berrerabilitako slotik jotzen.
- Bi urratseko zero-kopia: `tcp_send_zc`-k `MORE` duen buruketa jasotzen du lehenik, eta kernelak bufferra oraindik du; gero, `NOTIF`-ek zeregina esnatzen du eta buffer bera itzultzen du. Zeregina baztertzen denean, `hio_slab::RawGuard` tokenak jabetza slot-ean uzten du, eta jakinarazpena iristean bakarrik askatzen du.
- Gaitasunen lerrokatzea: `cap()`-ek benetan inplementatutako gaitasunak bakarrik deklaratzen ditu; memoria-sareak ez ditu kernel TLS deskriptorerik, eta, beraz, `ktls` faltsua da.
- Atzealdea memoria hutsekoa: `MockFs`-k direktorio-zuhaitza eta fitxategien edukia gordetzen ditu; `MockNet`-ek byte-zirkulazio baten bidez konektatzen ditu fluxu-eremak; datagramak masa jasotze/bidalketa, segmentu-deskarga, konektatutako jasotze/bidalketa (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL eta trinkotasun-esplizituko ohartarazpen-bitek onartzen dituzte.
- Memori-egoerako seinale-injekzioa: `SignalState`-k sloten libre-zerrenda baten bidez mantentzen du `MockSignal`-en entzulea; `inject_signal` eta `inject_signal_err` seinale-biogramaren arabera lasterkatzen dute entregaketa eta akatsak, `await` jarraituen artean ez da gertakirik galtzen, eta ez dira sistema-deirik ezta instrukzio atomikorik behar.
- Eskuzko erlojua: `MockClock`-ek ez du sistema eragilearen denbora irakurtzen; proba-begiztak pausoz pauso aurreratzen du, eta driverrak pauso bakoitzean milisegundo bat aurreratzen du finko.
- Hazia errepikagarria: `ChaosCfg` hazia bera erabiliz gero, akats-sekuentzia bera sortzen da; kontagailuen eta slot/orrialdeen aldaketak urratsz urrats aldera daitezke.

## Fitxategi-egitura

| Fitxategia               | Edukia                                                                                                         |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modulu-esportazioak; interfaze publikoak paketearen errorik inportatzen dira.                                  |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` eta ausazko korrontea.                              |
| `src/clock.rs`           | `MockClock` eta milisegundo bakoitzeko nanosegundo konstantea.                                                 |
| `src/wake.rs`            | `MockWake`, hari-lokaleko esnatze-erregistroa eta driver-zenbakia.                                             |
| `src/signal.rs`          | `SignalState`, `MockSignal` eta seinale-sloten libre-zerrenda.                                |
| `src/topo.rs`            | `MockTopo` eta 12 prozesadoreko diseinu finkoa.                                                                |
| `src/fs/`                | `MockFs`-ren memoria hutseko direktorio-zuhaitza eta `MockFile` esku-hartzaileak.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` eta `FsBulkDirDriver`-ren memoria-bideratzeak.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` eta `MockUnboundSock`.                                  |
| `src/net_ext.rs`         | `NetExtDriver`-ren doikuntza, ikuskapena eta datagrama-hashtegiak.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`-ren, `ShmDriver`-ren eta `TtyDriver`-ren simulazioak, baita `MockSpawnRecord` / `MockShm` / `MockRawGuard` ere. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`-ren, `WatchDriver`-ren eta `UdsHandlePassDriver`-ren simulazioak. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` eta hedapen-akatsen injekzio-zenbaketa.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, eragiketa-ilarak eta hainbat zeregin asinkrono.                        |
| `examples/mock_chaos.rs` | Demo osoa: topologia, zero-kopia, ezeztatzea, fitxategiak, buffer-mailegua, orrien berreskurapena eta erlojua. |

## Erabilera eta interfazea

```rust
//! Exekutatu kaos-atzealde determinista hari bakarrean: antzeman simulatutako topologia, bidali bi urratseko zero-kopiarekin,
//! ezeztatu future-a kernelak bufferra oraindik duen bitartean, bidali simulatutako fitxategia korronte gisa simulatutako socket-era,
//! hartu maileguan kudeatutako jasotze-buffer bat eta txikitu 4KB-ko slot-orriak.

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

/// Akats-korronte errepikagarriaren hazia.
const SEED: u64 = 0x5eed_cafe;
/// Zero-kopiaren demostrazioaren karga.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Simulatutako fitxategian idazten den karga.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Kudeatutako jasotzera bidaltzen den karga.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Simulatutako milisegundo batek dituen nanosegundoak.
const NS_PER_MS: u64 = 1_000_000;
/// Orri-txiketaren demostrazioan bidalitako slot kopurua, bi 4KB-ko orri baino gehiago.
const BURST_CNT: usize = 130;

/// Inkestau `fut` begiztaren urratsen artean, burkitu arte.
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

/// Inprimatu 12 CPU eta bi nodoko topologia eta nukleo batean kokapen bat.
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

/// Exekutatu bi urratseko zero-kopia bidalketa eta itzuli buffer bera.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Lehen fasea: kernelak `MORE` entregatzen du eta bufferra mantentzen du.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Bigarren fasea: `NOTIF`-ek future-a esnatzen du eta buffer bera itzultzen du.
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

/// Baztertu zero-kopiako future-a kernelak bufferra oraindik duen bitartean.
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

  // future-a desagertu da, baina slot-ak bufferra oraindik du.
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

/// Idatzi simulatutako fitxategia, erreserbatu lekua eta bidali korronte gisa simulatutako socket-era.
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

/// Hartu maileguan kudeatutako jasotze-buffer bat eta toleratu injektatutako agortzea.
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

/// Bete hainbat slot-orri eta itzuli orri libreak memoria-esleitzaileari.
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
  // Itxaron berreskuratutako orrien beranduko buruketak iritsi eta baztertu arte.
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

/// Irakurri bi erloju eta aurreratu eskuz gidariaren denbora.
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

/// Inprimatu kaos-motorrak bildutako kontagailuak.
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

Erakustaldi oso eta funtzionaltzaile [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) helbidean ikus daiteke.

## Interfazea

### Driverra eta plataforma

`MockPlatform`-ek `Platform` inplementatzen du: `probe_topo`-k `MockTopo` itzultzen du, `new_driver`-ek driverra eta esnatze-heldulekua itzultzen ditu; `Topo`, `Wake` eta `Driver` lotutako motak hurrenez hurren `MockTopo`, `MockWake` eta `MockDriver` dira.

`MockDriver`-ek proba-begizta osoaren egoera gordetzen du, eta sortu zuen harian soilik erabil daiteke.

- `new` / `with_chaos`: `DriverCfg`-ren arabera gidari lasai bat sortzen du, edo kaos-konfigurazio esplizituarekin batera; biek `Rc<Self>` eta `MockWake` itzultzen dituzte. `DriverCfg`-ren geometria baliogabea edozein gidari-egoera erregistratu aurretik baztertzen da `InvalidInput` bidez.
- `tick`: prestaketa-ilara bidean dauden zerrendara bidaltzen du eta pauso bat aurreratzen du; pauso honetan osatutako eragiketa kopurua itzultzen du.
- `advance_clock` / `now_ns`: eskuz aurreratu edo simulatutako denbora irakurtzen du.
- `chaos_stat`: kontagailuen argazkia jasotzen du.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: bidean dauden slot kopurua, 4 KB-ko orrialde kopurua, belaunaldiaren oinarria eta berreskuratutako orrialde kopuru metatua.
- `raw_wait_slot_cnt`: prestatzeko itxarote-atal gordinen kopurua; zero bada, ez dago atal-isuririk.
- `tcp_pair` / `uds_pair`: konektatutako jario-endpoint pare bat sortzen dute.
- `set_direct_io`: aukeratu bufferrarik gabeko irekierak onartzen diren ala ez.
- `take_wake_cnt` / `take_wake_record`: tokiko esnatze-erregistroak irakurri eta zeroiztatzen dituzte; bigarrenak, gainera, jabe-harian `wake_from_core` bidez erregistratu zen azken iturburu-nukleoa itzultzen du.
- `Clock` inplementatzen du: `now_ns` erloju simulatura birbidaltzen da.
- `IoDriver` inplementatzea: `flush_submit`-ek behin-behineko ilara mugitzen du, `submit_wait`-ek urrats birtual bat bakarrik aurreratzen du eta `timeout` ez du kontuan hartzen, `reclaim_idle`-ek orri inaktiboak berehala berreskuratzen ditu, eta `local_wake`-ek begizta honetara seinalatzen duen esnatze-heldulekua itzultzen du. Mock-ak ez du benetako haririk parkatzen: sarearen eta fitxategien egoera jabe-hariarena dira, eta bi urratsen artean ez dago eragiketak burkitu ditzakeen kanpoko iturririk; urrutiko esnatzeak jabe-haria `unpark` egiten du bakarrik, eta behatu ahal izateko benetan parkatu behar da. Benetako blokeoak determinismoa apurtuko luke, gainera, eta Miri-k ezin izango luke egiaztatu; horregatik, itxaronpen-semantikak deitzaileak buruketa inkestau eta berriro aurrera egitea eskatzen dute, eta ez da kernelaren `submit_wait`-en blokeo-semantika gisa ulertu behar.
- Aldi berean `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` eta `FsDriver` inplementatzen ditu, eta fitxategi zein socket eskaerak bidean dauden zerrenda berean jartzen ditu.

### Kaos-konfigurazioa eta kontagailuak

`ChaosCfg`-ek akats-tasak deskribatzen ditu; ehunekoen eremuak `with_*` metodoekin ezartzean 100era mozten dira.

- `seed`: ausazko korronte errepikagarriaren hazia.
- `reorder_pct`: osatzeen ordena-nahastearen ehunekoa.
- `short_io_pct`: transferentziak laburtuta egoteko ehunekoa.
- `short_max_len`: transferentzia laburren gehieneko byte kopurua.
- `enobufs_pct`: kudeatutako bufferren esleketa huts egiteko ehunekoa.
- `zc_notif_delay_max`: zero-kopiatzearen ohartarazpenaren aurreko gehienezko atzerapen-taktikoen kopurua; motak ez-zeroa dela bermatzen du.
- `stale_cqe_pct`: berandutako osatzeak uzteko ehunekoa.
- `reclaim_every_tick`: zenbat tickero berreskuratzen diren orrialde hutsak; zeroak desgaituta adierazten du.
- `new`: konfigurazio lasaia, akatsik injektatzen ez duena; `Default` `new(0)`-ren baliokidea da.
- `stress`: karga handiko konfigurazioa: ordena-nahasketa %40, transferentzia laburrak %35, transferentzia laburren muga 64 byte, agortzea %15, jakinarazpen-atzerapena 3 tick, berandutako osatzeak %30, eta 16 tickero berreskurapena.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: dagokion eremua banan-banan gainidazten dute.

`ChaosStat`-ek kontagailuak gordetzen ditu: `submit_cnt` bidalketa-kopurua, `complete_cnt` buruketa-kopurua, `reorder_cnt` desordena-kopurua, `short_io_cnt` transferentzia laburren kopurua, `enobufs_cnt` agortze-kopurua (pool-agortzea eta injektatutako agortzea barne), `zc_more_cnt` `MORE` duten lehen buruketak, `zc_notif_cnt` jakinarazpen-buruketak, `cancel_cnt` abian zeuden eta baztertu ziren zereginak, `orphan_drop_cnt` askatutako slot umezurtzak (buruketan askatutako slot umezurtzak eta edozein haritan suntsitzean askatutako adoptatu gabeko mutuurrak barne), `stale_cqe_injected_cnt` injektatutako beranduko buruketak, `stale_cqe_ignored_cnt` baztertutako beranduko buruketak, `reclaim_page_cnt` berreskuratutako orriak.

`is_enobufs`-ek errorea injektatutako agortzea den ala ez zehazten du: `OutOfMemory` gisa sailkatuta dago eta sistema-kodea `105` injekzio-markaren berdina da. Errore-balioak ez du memoria-esleipenik egiten; pool-agortzeak eta injektatutako agortzeak errore bera itzultzen dute.

### Topologia

`MockTopo`-k 2 NUMA nodo simulatzen ditu; nodo bakoitzak 2 errendimenduzko nukleo eta 2 eraginkortasunezko nukleo ditu; errendimenduzko nukleo bakoitzak 2 hiperhari anai ditu; guztira 12 prozesadore logiko.

- `new` / `with_cpu_li` / `Default`: diseinu lehenetsia eraikitzen dute, edo deitzaileak emandako prozesadore-zerrendaren arabera eraikitzen dute.
- `reset_pin`: uneko hariaren CPU-lotura-erregistroa garbitzen du.
- `Topology`: `probe`-k diseinu finkoa itzultzen du, `allowed_cpu_li`-k prozesadore-zerrenda ematen du, `pin_current`-ek uneko prozesadorea erregistratzen du, eta `pin_verify`-k erregistroa egiaztatzen du.

### Esnatzeak

`MockWake` hari arteko esnatze-heldulekua da, eta `RemoteWake` inplementatzen du.

- `wake` / `wake_from_core`: jabe-harian kontagailua gehitzen dute; `wake_from_core`-k iturburu-nukleoa ere erregistratzen du. Beste hari batean, biek `Thread::unpark` soilik deitzen dute, eta ez dute erregistro-taula aldatzen.
- Driverra suntsitu ondoren iristen diren esnatzeek ez dituzte erregistro-sarrerak birsortzen, eta hari-lokaleko erregistro-taula ez da gelditzen.
- `MockDriver::take_wake_record`-ek kontagailua eta azken iturburu-nukleoa irakurri eta zeroiztatzen ditu; `take_wake_cnt`-ek kontagailua soilik itzultzen du, eta erregistro hori ere zeroiztatzen du.

### Erlojua

`MockClock` erloju monotonikoa da, eta ez du sistema eragilearen denbora irakurtzen.

- `new`: zero unean gelditzen da.
- `now_ns` / `tick_cnt`: uneko nanosegundo kopurua eta exekutatutako pauso kopurua.
- `advance` / `advance_ns`: denbora-tartearen edo nanosegundo kopuruaren arabera aurreratzen dute, batuketa saturatuta.
- `step_tick`: emandako nanosegundo kopurua aurreratzen du eta pauso-kopurua bati gehitzen dio.
- `Clock::now_ns`: bere metodo inherenkoarekin izen bera du, eta irakurketa berera bideratzen da.

### Fitxategi-sistema

`MockFs` `FsDriver`-en atzeko memoria hutseko inplementazioa da: erro-direktorioa `/` da; bideak `/` eta `\` karaktereen arabera zatitzen dira, eta `.` eta `..` ebazten dira; irekitako fitxategi bakoitzak helduleku bat du; direktorio-zerrendak izenaren arabera ordenatzen dira. `MockFile` zenbakia duen heldulekua da, eta `Debug` inplementatzen du.

- Irekitzean `direct`, `create`, `create_new` eta `truncate` egiaztatzen dira; guraso-bideari direktorioa izan behar du; sortze esklusiboak izen okupatua aurkitzean (lotura sinboliko zintzilikatuak barne) `AlreadyExists` itzultzen du, eta azken ataleko loturak ez ditu jarraitzen.
- Erantsiz bakarrik irekitzeak idazteko baimena ematen du berehala, eta idazketak beti fitxategiaren amaieran geratzen dira; fitxategi berriek deitzaileak emandako baimen-bitak erabiltzen dituzte, ostalariaren umask-a aplikatu gabe, eta berriz irekitzeak ez ditu lehendik dauden baimenak aldatzen.
- Irakurketa eta idazketa irekitzean ezarritako moduaren arabera egiaztatzen dira baimenak; erantsizko idazketak fitxategiaren amaieran geratzen dira; idazketa ez-hutsak fitxategia zeroz hedatzen du; idazketa hutsek zero itzultzen dute, luzera eta denbora-markak aldatu gabe; `file_alloc`-ek edukiera bakarrik erreserbatzen du; `file_set_len`-ek luzera doitzen du; helbide-espaziotik kanpoko luzerak baztertzen dira, eta erreserba huts egitean memoria-gabezia itzultzen da.
- Erregistratutako esku-jatorrak erregistratzeko irekiera-modua eta inodea bizirik mantentzen ditu; behin bakarrik har daiteke esku, eta esku hartu ondorengo itxiak jatorrizko erreferentzia askatzen du.
- Direktorio-eragiketek sorrera, sorrera errekurtsiboa, fitxategia ezabatu, direktorio hutsa ezabatu, berrizendatze, direktorioa sinkronizatu eta zerrendatzea estaltzen dituzte; erro-direktorioa ezin da ezabatu edo berrizendatu; berrizendatzeak ezin du direktorio bat bere azpizuhaitzean sartu.
- Bidea UTF-8 baliozkoa ez bada, barrutiak helbide-espazioa gainezkatzen badu, direktorioa ez bada hutsik eta antzeko egoerak dagokien `io::ErrorKind`-era mapatzen dira.

`FsDriver`-ren `File` mota elkartua `MockFile` da, eta metodoen artean daude `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, baita `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` ere.

`SendFileDriver`-en `send_file_raw`-ek tarte jakin bat irakurtzen du simulatutako fitxategitik eta jario-endpointera idazten du, eta benetako byte kopurua itzultzen du.

### Buffer-poola eta socketak

`MockBufPool` `NetDriver::buf_pool_new`-ek sortzen du, eta kopuru finkoko zeroz hasieratutako blokeak gordetzen ditu.

- `total_cap` / `buf_len` / `free_cnt`: bloke kopuru totala, bloke bakoitzeko byte kopurua eta uneko bloke libreen kopurua.
- Blokea eskuratzeak huts egiten badu, `ENOBUFS` errorea ematen du; injektatutako agortzeak errore berera eramaten du; `buf_acquire`-k eta kudeatutako jasotze-bide guztiek injekzio-kontagailu bera partekatzen dute eta, beraz, UDP-k kudeatutako pakete-jasotzean pool-a agortzea mock-ean ere ikusgai dago.
- `MockManagedBuf` mailegatutako blokea da: `as_slice`-k hasieratutako aurrizkia ematen du, `cap`-ek bloke osoaren edukiera ematen du, eta `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` eta `SetLen` inplementatzen ditu; suntsitzean blokea poolari itzultzen dio.

`MockSock` gidarian erregistratutako socket-heldulekua da. `MockUnboundSock` gidariak irekita duen baina oraindik gertaera-begiztari entregatu ez zaion heldulekua da; `sock_adopt`-ek gidaria eta jabe-haria egiaztatzen ditu, eta kanpoko heldulekuek `Unsupported` ematen dute; onartutako baina adoptatu gabeko heldulekuek, hari honetan zein beste hari batean suntsitu, muturraren zenbakia gidariaren askatze-ilara partekatuan idazten dute, eta gidariak hurrengo urratsean askatzen ditu, `UnboundSock`-en `Send` eta jabetza linealaren kontratua betez.

`NetDriver`-en metodoak hauek dira: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` eta `sock_close`; liburutegi estandarreko socketetatik hartzen dituzten bi metodoek `Unsupported` itzultzen dute.

`TcpDriver`-ek `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` eta `tcp_shutdown` estaltzen ditu; `tcp_connect_with`-ek lehenbizi konektatu eta gero buferra bidaltzen du. Komodin-entzutean onartutako konexioek bezeroak markatutako helbidea hartzen dute helbide lokal gisa; behin-behineko portuak agortzean, `bind`-ek `AddrInUse` ematen du. `listen` deitu gabeko socket fluentean `accept` egitea `InvalidInput`-ekin amaitzen da.

`UdpDriver`-ek honako hauek gainidazten ditu: `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` eta `udp_send_gso`; halaber, ez-blokeatzaileak diren `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` eta `try_send_gso`. `udp_recv_meta_from`-k eta masa-bideek metadatu berdinak ematen dituzte: `len` ez du jasotze-buferraren edukiera gainditzen, `truncated` datagrama moztu zela adierazten du, segmentuaren tamaina eta ECN bitak jatorrizko moduan gordetzen dira; berezko `udp_recv_managed_from`-k `buf_acquire` bidez hartzen ditu blokeak, eta beste bloke kudeatuekin agortze-injekzioa partekatzen du. Berezko segmentu-karga 1472 bytekoa da; datagramen behin-behineko portuak 50000etik aurrera esleitzen dira, eta agortzean `AddrInUse` errorea itzultzen da lotzean.

`UdsDriver`-ek `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` eta `uds_shutdown` estaltzen ditu; bideen entzute-taulak bermatzen du bide berber bat behin soilik lotu daitekeela; tokiko helbidea zehaztu gabeko helbide gisa adierazten da.

### Kauos-simulazio hedatua

- `ExtChaosCfg` eta `ExtChaosStat`: zehazki injektatzen dituzte zuzenean-begiratze gela-gehiegia (`watch_overflow_pct`), desordenamendua (`watch_reorder_pct`), byte-blokeo konflaktuak (`lock_conflict_pct`), UDS manea-kota muga (`handle_quota_cap`) eta kontrol-mesaien ebakitzea (`cmsg_trunc_pct`).
- Estaldura-hituak: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, gogeko esteka, leuneko esteka, tarteko blokeoak, ordu-markak eta bektore-irakurketa/idazketa), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` eta `TtyDriver`; guztiak nukleo bakarrean, sistema-deiak gabe, eta Miri azterketa zorrotza egokitu.
- Esku-hartzaile korresistentziak: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record`-k pid horren `MockSpawnRecord` itzultzen du, programaren, parametroen, ingurunearen, lan-direktorioaren, oinordetzako esku-hartzaileen, bidalitako seinaleen eta zintzilik dagoen egoeraren erregistroa.

## Errendimenduaren ebaluazioaren xehetasunak

${ ./bench/detail.md }
