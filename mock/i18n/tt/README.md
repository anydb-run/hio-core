# hio_mock

hio нең детерминантлы хаос бэкенды, бер ядролы вакыйгалар циклы өчен кабатланучы авария кертү, тулысынча хәтердәге файл системасы һәм челтәр, шулай ук кул белән алга сөйрәлгән сәгать бирә. Ул тамамлану төре операцияләрне тапшыру, тамамлау, туктату һәм кире алуны бер үк тест циклына урнаштыра, нуль копияләү, буфер ияләргә алу һәм бит кире алу юлларын чын ядросыз кабат-кабат тикшерергә мөмкинлек бирә.

## Эшкәртү тикшерүе

${ ./bench.md }

## Төп үзенчәлекләр

- Бер чәклә хата кертү: барлык операцияләр бер үк потның драйверында тәртипкә кертелә, зурт буенча тәртипсез тәмамлау, кыска тапшыру, идарә ителгән буфер ташу һәм соңгырау тәмамлау кертелә.
- Битләнгән урын таблицасы: `PagedSlab` 4KB битләр аша 64 юлда урын тота, тулысыннан буш битләр экспоненциаль хәрәкәтле уртача савыт буенча цикл кире алу яки кул белән кире алу вакытында иреккә чыгара; кире алу `gen_floor` билгесен күтәрә, соңгырау тәмамлау кабатланган урынга тигәнми.
- Ике этаплы нуль копияләү: `tcp_send_zc` башта `MORE` белән тамамлану ала, буфер ядрода кала, аннан соң `NOTIF` эшне уята һәм шул ук блокны кире бирә; эш ташланганда, `hio_slab::RawGuard` билгесе үзлекне слотта калдыра, бәяү килгәч генә азат ителә.
- Сәләтләр туры килү: `cap()` чын реализация сәләтләрен генә белдерә, хәтер челтәрендә ядро TLS тасвирламасы юк, шуңа `ktls` ялгыш.
- Саф хәтердәге аркасы: `MockFs` каталог агачын һәм файл эчтәлеген саклый, `MockNet` байтлар боҗрасы аша агым очларын тоташтыра; мәгълүмат пакетлары күпләп җибәрү-кабул итүне, өлешләп бушатып алуны, тоташтырылган хәлдә җибәрү-кабул итүне (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTLны һәм ачык тыгылма белдерү битен хуплый.
- Хәтердәге сигнал кирдереү: `SignalState` слот ирекле исемлеге аша `MockSignal` тыңлаучыларын саклый, `inject_signal` һәм `inject_signal_err` сигнал битмакасы буенча тапшыру һәм хата билгеләүне latch итә, бер-береннән соңгы `await` лар арасында вакыйгалар югалмый, система чакырулары һәм атомар командалар кирәкми.
- Кул белән җигелә торган сәгать: `MockClock` операцион система вакытын укыймый, тест циклы адымнар белән җигә, һәр адымда тулысыннан бер миллисекунд алга этерә.
- Зурт кабатлана ала: бер үк `ChaosCfg` зурты бер үк хата тәртибен тудыра, саналар һәм урын-бит үзгәрешләр адым-адым чагыштырыла ала.

## Файл урнашуы

| Файл                     | Эчтәк                                                                                                      |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Модуль чыгару, ачык интерфейс пакет тамырыннан кертелә.                                                    |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` һәм очраклы агым.                              |
| `src/clock.rs`           | `MockClock` һәм һәр миллисекундка нано-секунд даимие.                                                      |
| `src/wake.rs`            | `MockWake`, пот янындагы яндыру юлгаруы һәм драйвер номеры.                                                |
| `src/signal.rs`          | `SignalState`, `MockSignal` һәм сигнал слоты ирекле исемлеге.                                |
| `src/topo.rs`            | `MockTopo` һәм бәяле 12 процессор урнашуы.                                                                 |
| `src/fs/`                | `MockFs` — саф хәтердәге каталог агачы һәм `MockFile` дескрипторлары.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` һәм `FsBulkDirDriver`ның хәтердәге гамәлгә ашырылышы.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` һәм `MockUnboundSock`.                              |
| `src/net_ext.rs`         | `NetExtDriver`ның көйләү, күзәтү һәм хэшланган мәгълүмат пакетлары.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` һәм `TtyDriver` симуляцияләре, шулай ук `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` һәм `UdsHandlePassDriver` симуляцияләре. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` һәм киңәйтелгән хата инъекциясе санагычлары.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, операцияләр түгәрәге һәм төрле асинхрон эшләр.                        |
| `examples/mock_chaos.rs` | Тулы демонстрация: топология, нуль-копия, баш тарту, файллар, ирәк алынган буфер, бит кире алу һәм сәгать. |

## Куллану һәм интерфейс

```rust
//! Бер үткелдә детерминантлы хаос бэкенды эшләтә: симуляция тупологыйясен ачыклый, ике этаплы нуль копияләү белән җибәрә,
//! ядро буфер тотканда futureне туктата, симуляция файлын симуляция сокетка агым итеп җибәрә,
//! идарә ителгән кабул буферын ияләп ала һәм 4KB слот битләрен кечерәйт.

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

/// Кабатланучы авария агымының башы.
const SEED: u64 = 0x5eed_cafe;
/// Нуль копияләү күрсәтмәсенең йөкләмәсе.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Симуляция файлга язу йөкләмәсе.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Идарә ителгән кабулга җибәрелгән йөкләмә.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Бер симуляция миллисекунды өчен наноисә.
const NS_PER_MS: u64 = 1_000_000;
/// Бит кечеретү күрсәтмәсендә тапшырылган слотлар саны, ике 4KB биттән артык.
const BURST_CNT: usize = 130;

/// Цикл адымнары арасында `fut`ны урына белән тикшерә, тамамланганчы.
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

/// 12 CPU, ике тикәр тупологыйясен һәм бер ядро урнаштыруын чыгарып күрсәтә.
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

/// Ике этаплы нуль копияләү җибәрүн башкара һәм шул ук буферны кире бирә.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Беренче этап: ядро `MORE` куйдыра һәм буферне тотып тора.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Икенче этап: `NOTIF` futureне уята һәм шул ук буферне кире бирә.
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

/// Ядро буфер тотканда нуль копияләү futureн ташлый.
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

  // future юк ителгән, ләкин слотта буфер кала.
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

/// Симуляция файлга яза, урын яки һәм аны симуляция сокетка агым итеп җибәрә.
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

/// Идарә ителгән кабул буферын ияләп ала һәм керткән тартылуны түзлә.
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

/// Берничә слот битен тутыра, аннан соң буш битләрне бүлүгечкә кире бирә.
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
  // Кире алынган битнең соңга килгән тамамлануы килеп, ташланганчы көтә.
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

/// Ике сәгать укый һәм чын вакытны кул белән алга сөйрә.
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

/// Хаос моделе туплаучы санагычларын чыгарып күрсәтә.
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

Тулы эшләүче күрсәтмәне [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) файлыннан карагыз.

## Интерфейс

### Драйвер һәм платформа

`MockPlatform` `Platform` ны тормышка ашыра: `probe_topo` `MockTopo` кире кайтара, `new_driver` драйвер һәм яндыру куллану ысулын кире кайтара; бәйләнгән типлар `Topo`, `Wake` һәм `Driver` тиешенчә `MockTopo`, `MockWake` һәм `MockDriver` булып тора.

`MockDriver` бөтен тест циклының халәтен тотыла, генә аны тудырган потта гына кулланыла ала.

- `new` / `with_chaos`: `DriverCfg` буенча тыныч драйвер яки ачык хаос көйләнеше белән драйвер булдыра; икесе дә `Rc<Self>` һәм `MockWake` кайтара. Яраксыз `DriverCfg` геометриясе драйвер халәте теркәлгәнчә `InvalidInput` белән кире кагыла.
- `tick`: вакытлы тәртипне юлда исемлегә җибәрә һәм бер адым алга этерә, бу адымда тәмамланган операцияләр санын кире кайтара.
- `advance_clock` / `now_ns`: кул белән җигү яки симуляция вакытын уку.
- `chaos_stat`: саналар фотосын ала.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: юлда урыннар саны, 4KB битләр саны, код башлангыч һәм җыелмалы кире алынган битләр саны.
- `raw_wait_slot_cnt`: башлангыч әзерлек көтү слотлары саны; нульгә тигез булса, слотлар агып китүе юк дигән сүз.
- `tcp_pair` / `uds_pair`: бер үзәклә тоташкан агым чыгармалар парын тудыра.
- `set_direct_io`: бүферсез ачуны кабул итәрлек икәнен сайлый.
- `take_wake_cnt` / `take_wake_record`: яңы яндыруны укып нульгә китерә; соңгысы ия потта `wake_from_core` аша юлгарылган иң соңгы чыгу чәген дә кире кайтара.
- `Clock` ны тормышка ашыра: `now_ns` симуляция сәгатькә юнәлтелә.
- `IoDriver`не гомуми итә: `flush_submit` вакытлы түгәрәкне йөртә, `submit_wait` бер виртуаль адымны генә алга сөйрә һәм `timeout`ны исәпкә алмый, `reclaim_idle` буш битләрне шунда ук кире ала, `local_wake` шушы циклгә күрсәткән уяту билгесен кайтара. mock чын агымны park итми: челтәр һәм файл халәте ия агымына тиешле, ике адым арасында операцияне тамамлар тышкы чыганак юк; ерактан уяту ия агымны генә `unpark` итә, чын park иткәндә генә күзәтә ала. Чын блокация детерминантлыкны боза һәм Miri тикшерә алмый, шуңа көтү мәгънәсе чакыручы тамамлауны урына белән тикшерү һәм тагын алга сөйрәргә кирәк, ядродагы `submit_wait` блокация мәгънәсе буенча аңларга ярамый.
- Шул ук вакытта `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` һәм `FsDriver` ны тормышка ашыра, файл һәм сокет соравларны бер үк юлда исемлегә тәртипкә кертә.

### Хаос көйләве һәм саналар

`ChaosCfg` хата ешлыгын тасвирлый, процент кырлары `with_*` ысулы белән көйләнгәндә 100 гә киселә.

- `seed`: кабатланучы ocas бәйләнеш зурты.
- `reorder_pct`: тәртипсез тәмамлау проценты.
- `short_io_pct`: тапшыру кыскартылу проценты.
- `short_max_len`: кыска тапшыруның иң зур байт саны.
- `enobufs_pct`: идарә ителгән буфер бүлеп бирүнең уңышсыз булу проценты.
- `zc_notif_delay_max`: нуль күчерү белдерүенә кадәрге иң зур тоткарлык тактлары саны; тибы нульдән аерым булуын гарантияли.
- `stale_cqe_pct`: соңгырау тәмамлаулар калдыру проценты.
- `reclaim_every_tick`: һәр ничә такт саен ирек битләрне бер тапкыр кире ала, нуль – туктатуны аңлата.
- `new`: тын көйләү, хата кертелми; `Default` `new(0)` ка тигез.
- `stress`: югары көч көйләве, тәртипсезлек 40%, кыска тапшыру 35%, кыска тапшыру чиге 64 байт, ташу 15%, хәбәр соңгырау 3 такт, соңгырау 30%, һәр 16 тактта кире алу.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: кырны рәвеш рәвеш белән яңадан яза.

`ChaosStat` санагычларны саклый: `submit_cnt` тапшырулар саны, `complete_cnt` тамамланулар саны, `reorder_cnt` тәртипсезлек саны, `short_io_cnt` кыска тапшырулар саны, `enobufs_cnt` тартылулар саны (түгәрәк тартылуы һәм керткән тартылу икесе дә исәпләнә), `zc_more_cnt` `MORE` белән беренче тамамланулар саны, `zc_notif_cnt` бәяү тамамланулар саны, `cancel_cnt` юлда ташланган эшләр саны, `orphan_drop_cnt` азат ителгән ыланган слотлар саны (тамамлану азат ителгән ыланган слотлар һәм теләсә кайсы агымда аерым ителгән кабул ителмәгән очлар исәпләнә), `stale_cqe_injected_cnt` керткән соңга килгән тамамланулар саны, `stale_cqe_ignored_cnt` ташланган соңга килгән тамамланулар саны, `reclaim_page_cnt` кире алынган битләр саны.

`is_enobufs` катлау керткән тартылу икәнен тикшерә: `OutOfMemory` төрендә, система коды керткән билге `105`кә тигез. Катлау зирәге бүленмәс, түгәрәк тартылуы һәм керткән тартылу бер үк катлауны кайтара.

### Топология

`MockTopo` 2 бертөсле түгел хәзерлек мөрәҗәгат node'ын модельли, һәр node'та 2 өлешәү чәге һәм 2 энергия-тибәнле чәге бар, һәр өлешәү чәге 2 үтә-пот кардәшен алып бара, барлыгы 12 логик процессор.

- `new` / `with_cpu_li` / `Default`: башлангыч урнашу төзи яки чакыручы биргән процессор исемлеге буенча төзи.
- `reset_pin`: безнең потның чәккә бәйләү язмасын ташлый.
- `Topology`: `probe` бәяле урнашуны кире кайтара, `allowed_cpu_li` процессор исемлеген бирә, `pin_current` безнең процессорны яздыра, `pin_verify` язманы тикшерә.

### Яндыру

`MockWake` потлар аша яндыру куллану ысулы, `RemoteWake` ны тормышка ашыра.

- `wake` / `wake_from_core`: ия потта санну өсти, `wake_from_core` чыгу чәген дә яздыра; башка потта икесе дә бары тик `Thread::unpark` ны чакыра, юлгару таблицасын үзгәртми.
- Драйвер юк ителгәннән соң килгән яндыру юлгару элементын яңадан төзәми, пот янындагы юлгару таблицасы калып калмый.
- `MockDriver::take_wake_record` санну һәм иң соңгы чыгу чәген укый һәм нульгә китерә; `take_wake_cnt` бары тик саннуны кире кайтара, шул ук язманы нульгә китерә.

### Сәгать

`MockClock` – операцион система вакытын укымый торган бер карарлы сәгать.

- `new`: нуль мизгелдә тукта.
- `now_ns` / `tick_cnt`: безнең нано-секунд саны һәм үтәлгән адымнар саны.
- `advance` / `advance_ns`: вакыт арасы яки нано-секунд саны буенча алга этерә, туу өстәве белән.
- `step_tick`: бирелгән нано-секунд санын алга этерә һәм адымнарны бергә өсти.
- `Clock::now_ns`: үз ысулы белән ишәр атаклы, шул ук укылмага юнәлтелә.

### Файл системасы

`MockFs` – `FsDriver` арчасындагы чиста хәзерлек тормышка ашыру: тамыр каталог `/`, юллар `/` һәм `\` буенча бүленеп `.` һәм `..` аңлатыла, һәр ачык файлга бер куллану ысулы туры килә, каталог исемлеге исем буенча тәртипкә кертелә. `MockFile` – номеры булган куллану ысулы, `Debug` ны тормышка ашыра.

- ачканда `direct`, `create`, `create_new` һәм `truncate` тикшерелә; ата юл каталог булырга тиеш. Эксклюзив булдыру элек үк алынган исемгә (шул исәптән эленеп торган символык сылтамага) тап булса, `AlreadyExists` кайтарыла һәм соңгы сегмент сылтамасыннан узмый.
- бары тик өстәп ачу язу хокукын бирә, язу һәрвакыт файл ахырына башлана; яңа файл өчен чакыручы тапшырган хокук битләре кулланыла, хост umask'ы исә исәпкә алынмый. Кабат ачу элекке хокукларны үзгәртми.
- уку-язу хокуклары ачканда билгеләнгән режим буенча тикшерелә; өстәп язу файл ахырына башлана; буш булмаган язу файлны нуль белән киңәйтә; буш язу нуль кайтара, озынлык һәм вакыт тамгасы үзгәрми; `file_alloc` бары тик урын запаслый; `file_set_len` озынлыкны үзгәртә; адрес киңлегеннән чыккан озынлык кире кагыла, запаслау уңышсыз булса, хәтер җитмәү хатасы кайтарыла.
- теркәлгән башлангыч дескриптор теркәлгән вакыттагы ачу режимын һәм inode'ның яшәү вакытын саклый; аны бер тапкыр гына кулга алырга мөмкин, ә кулга алганнан соң ябу элекке референсны азат итә.
- Каталог гамәлләре тудыру, рекурсив тудыру, файлны ташлау, буш каталогны ташлау, исем үзгәртү, каталог синхронлау һәм исемлек чыгаруны каплый; тамыр каталогны ташлауга яки исмен үзгәртүгә ярамый, исмен үзгәртү каталогны үзенең агачы эченә күчерергә ярамый.
- Юл уңышлы UTF-8 булмау, аралык адрес киңлегеннән арып чыгу, каталог буш булмау кебек хәлләр тиешле `io::ErrorKind` кә салына.

`FsDriver`нең бәйле `File` төре `MockFile`, ысуллары арасында `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, шулай ук `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver` ның `send_file_raw` симуляция файлыннан билгеләнгән аралыкны укый һәм агым чыгармасына яза, чын байт санын кире кайтара.

### Буфер күлмәге һәм сокетлар

`MockBufPool` `NetDriver::buf_pool_new` аша тудырыла, бәяле сан нуль белән башланган блокларны саклый.

- `total_cap` / `buf_len` / `free_cnt`: блокләр гомуми саны, һәрблокка байт саны һәм безнең ирек саны.
- Блок алу уңышсыз булса `ENOBUFS` катлау килә, керткән тартылу да шул ук катлауга юла; `buf_acquire` һәм һәр идарә ителгән кабул юлы бер үк керткән санагыны уртак куллана, шуңа UDP идарә ителгән кабулның түгәрәк тартылуы mockта да күренә.
- `MockManagedBuf` – ирәк бирелгән блок: `as_slice` башланган алгы өлешне бирә, `cap` бөтен блок сыйдырышлыгын бирә, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` һәм `SetLen` ны тормышка ашыра; иреккә чыгарылганда блок күлмәккә кире тапшырыла.

`MockSock` - драйверга теркелгән сокет билгесе. `MockUnboundSock` - драйвер ачу, ләкин вакыйгалар циклына бирелмәгән билге; `sock_adopt` драйвер һәм ия агымны тикшерә, тышкы билгегә `Unsupported` килә; кабул ителгән ләкин кабул ителмәгән билгеләр шушы агымда да, башка агымда да аерым ителгәндә, очлар номерын драйвернең уртак азат итү түгәренә яза, драйвер икенче адымында азат ителә, `UnboundSock`нең `Send` һәм сызык үзлек контрактына туры килә.

`NetDriver` ның ысуллары арасында `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` һәм `sock_close` бар, стандарт китапханә сокетларын кулына алучы ике ысул `Unsupported` кире кайтара.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` һәм `tcp_shutdown` ысулларын каплап чыга; `tcp_connect_with` башта тоташа, аннары буферны җибәрә. Вайлдкарт белән тыңлау кабул иткән тоташуларда клиент эзләгән адрес җирле адрес итеп алына; вакытлы портлар бетсә, `AddrInUse` хатасы кайтарыла. `listen` чакырылмаган агым сокетендә accept башкарылса, ул `InvalidInput` белән тәмамлана.

`UdpDriver` түбәндәгеләрне каплап чыга: `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` һәм `udp_send_gso`; шулай ук блоклаусыз `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` һәм `try_send_gso` бар. `udp_recv_meta_from` һәм пакетлы юл бер үк метамәгълүмат хисабын бирә: `len` кабул итү буферы сыйдырышлыгыннан артмый, `truncated` билгесе пакетның киселгәнен күрсәтә, сегмент зурлыгы һәм ECN битләре үзгәрешсез саклана; стандарт `udp_recv_managed_from` `buf_acquire` аша блок ала һәм башка идарә ителгән блок алулар белән бетүне бергә уртаклаша. Стандарт сегмент йөкләмәсе — 1472 байт, мәгълүмат пакетлары өчен вакытлы портлар 50000нән башлап бүленә; алар беткәч, `AddrInUse` хатасы кайтарыла.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` һәм `uds_shutdown` ны каплый; юл тыңлау таблицасы бер үк юлның бер тапкыр гына бәяленүен тәэмин итә, яңы адрес мәгълүматсез адрес белән күрсәтелә.

### Хаос симуляциясен киңәйтү

- `ExtChaosCfg` һәм `ExtChaosStat`: директория тыңлау таштуы (`watch_overflow_pct`), тәртипсезлек (`watch_reorder_pct`), байт блокировкасы конфликты (`lock_conflict_pct`), UDS өлгечү квота чиге (`handle_quota_cap`) һәм контроль пакеты кисешүе (`cmsg_trunc_pct`) буенча аерым кирдереү.
- Тоткарлау шартлары: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, каты бәйләнеш, йомшак бәйләнеш, аралык блокировкасы, вакыт тамгалары һәм вектор уку-язу), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` һәм `TtyDriver`, барысы да бер ядрода системалар чакыруысыз һәм Miri катгый тикшерүләренә яраклы.
- Этип бирелгән дескрипторлар: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` әлеге pid өчен программа, аргументлар, мохит, эш каталогы, мираска алынган дескрипторлар, җибәрелгән сигналлар һәм туктатылган халәтне теркәүче `MockSpawnRecord` объектын кайтара.

## Эшкәртү тикшерүе белгәрмәләр

${ ./bench/detail.md }
