# hio_mock

Дэтермінаваная хаатычная пазя hio дае для аднастравага цыкла падзей паўтаральнае ўвядзенне адказ, чыста ўспамінную файлавую сістэму і сетку, а таксама ручна абавярхоны гадзінік. Ён трымае падачу, завяршэнне, адмену і аднаўленне камплётных аперацый у адным тэставым цыкле, каб шляхі нулявога капіравання, арэнды буфераў і аднаўлення старонак можна было шматразова правераць без сапраўднага ядра.

## Ацэнка прадукцыйнасці

${ ./bench.md }

## Асноўныя асаблівасці

- Устаўленне памылак у аднавым ядры: усе аперацыі чаруюцца на драйверзе ў адным патоку; па насенні ўстаўляюцца хаатычнае завяршэнне, кароткія перадачы, вяршэнне ўпраўляемых буфераў і запаздалае завяршэнне.
- Пажынавальная табліца слотаў: `PagedSlab` утрымлівае 64 слотаў у ходзе на старонцы 4 КБ; цалкам пустыя старонкі звольняюцца пры цыклічнай ці ручной перапрацоўцы паводле ўзроўню экспанэнцыяльнага рухомага сярэдняга; перапрацоўка паднімае `gen_floor`, і запаздалае завяршэнне не трапляе ў паўторна выкарыстаны слот.
- Двухэтапнае нулявое капіраванне: `tcp_send_zc` спачатку атрымлівае завяршэнне з `MORE`, буфер усё яшчэ ўтрымліваецца ядром, потым `NOTIF` прачыняе задачу і аддае тую ж партыю; калі задача адкінуцца, токен `hio_slab::RawGuard` пакідае ўласніцтва ў слочцы, і вызваляецца толькі пры прыходзе паведамлення.
- Супадзенне магчымасцей: `cap()` дэкларуе толькі сапраўдныя магчымасці рэалізацыі, ўспамінная сетка не мае апісання TLS ядра, таму `ktls` — хібнае.
- Бэкенд выключна ў аператыўнай памяці: `MockFs` захоўвае дрэва каталогаў і змест файлаў, а `MockNet` злучае канцы патокаў з дапамогай байтавага кольца; пакеты падтрымліваюць пакетную адпраўку і прыём, паэтапнае выгрузжанне, адпраўку і прыём праз злучэнне (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), а таксама TTL і біт яўнага апавяшчэння пра перагружанасць.
- Інекцыя сігналаў у памяці: `SignalState` падтрымлівае назіранне за `MockSignal` праз свабодны спіс слотаў, `inject_signal` і `inject_signal_err` фіксуюць дастаўку і збоі паводле бітровага малюнка сігналаў, без страты падзей паміж паслядоўнымі `await`, без сістэмных выклікаў і атамных інструкцый.
- Ручная гадзіна: `MockClock` не чытае час аператыўнай сістэмы; яна рухаецца па кроках тэставага цыкла, і драйвер на кожны крок рухае яе на адну мілісекунду.
- Рэпрадуктыўнасць па насенні: тое ж насенне `ChaosCfg` генеруе тую ж паслядоўнасць памылак; змены лічэннікаў і слотаў-старонак можна параўноўваць паслядоўна.

## Укладка файлаў

| Файл                     | Змест                                                                                                                  |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Экспарт модуляў; усія публічныя інтэрфейсы імпартаваны з кораня пакета.                                                |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` і выпадковыя патокі.                              |
| `src/clock.rs`           | `MockClock` і канстанта наносекунд за мілісекунду.                                                                     |
| `src/wake.rs`            | `MockWake`, паток-лакальныя рэгістрацыі прачонання і нумарацыя драйвераў.                                              |
| `src/signal.rs`          | `SignalState`, `MockSignal` і свабодны спіс слотаў сігналаў.                                |
| `src/topo.rs`            | `MockTopo` і фіксаваная схема з 12 працэсарамі.                                                                        |
| `src/fs/`                | `MockFs` — дрэва каталогаў выключна ў аператыўнай памяці і дескриптары `MockFile`.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | Рэалізацыі ў аператыўнай памяці для `FsExtDriver` і `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` і `MockUnboundSock`.                                            |
| `src/net_ext.rs`         | Налада, аналіз і хэшаванне пакетаў для `NetExtDriver`.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | Мадэляванне з дапамогай `ProcSpawnDriver`, `ShmDriver` і `TtyDriver`, а таксама `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | Мадэляванне з дапамогай `MountWatchDriver`, `WatchDriver` і `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` і лічыльнікі ўвядзення збояў праз пашырэнні.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, чарга аперацый і розныя асіnrонныя задачы.                        |
| `examples/mock_chaos.rs` | Поўная дэманстрацыя: топалогія, нульвае капіяванне, адмена, файлы, ўзнаўленыя буферы, перапрацоўка старонак і гадзіна. |

## Выкарыстанне і інтэрфейсы

```rust
//! Кіруючы дэтэрмінаваным хаатычным пазяй у адным патоку: даследаванне мадэльнай тапалогіі, адпраўка двухэтапным нулявым капіраваннем,
//! адмена future пакуль ядро ўсё яшчэ ўтрымлівае буфер, перадача мадэльнага файла патокам у мадэльны сокеты,
//! арэнда апекіраванага прыёмнага буфера і сцісненне 4KB слотных старонак.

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

/// Семя паўтаральнага патокі адказ.
const SEED: u64 = 0x5eed_cafe;
/// Нагрузка для дысперацыі нулявога капіравання.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Нагрузка для запісу ў мадэльны файл.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Нагрузка для перадачы ў апекіраваны прыёмнік.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Колькасць нанасекунд адной мадэльнай міласекунды.
const NS_PER_MS: u64 = 1_000_000;
/// Колькасць слотных пазіцый, пададзеных у дысперацыі сціснення старонак, большая за дзве старонкі 4KB.
const BURST_CNT: usize = 130;

/// Спытваць `fut` паміж крокамі цыкла, пакуль не завяршыцца.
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

/// Вывесці тапалогію з 12 CPU і двума вузламі разам з адным размяшчэннем ядра.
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

/// Выканаць двухэтапную адпраўку нулявым капіраваннем і аддаць тую ж партыю буфера.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Першы этап: ядро падае `MORE` і захоўвае буфер.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Другі этап: `NOTIF` прачыняе future і аддае тую ж партыю буфера.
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

/// Адкінуць future нулявога капіравання, пакуль ядро ўсё яшчэ ўтрымлівае буфер.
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

  // future знік, але слот усё яшчэ ўтрымлівае буфер.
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

/// Запісаць у мадэльны файл, зарэзерваваць прастору і патокам перадаць у мадэльны сокеты.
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

/// Аренда апекіраванага прыёмнага буфера з цярпеннем да ўведзенага вычарпання.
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

/// Запоўніць некалькі слотных старонак, потым вярнуць свабодныя старонкі алкаятару.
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
  // Чакаць, пакуль пазнілае завяршэнне адноўленых старонак прыйдзе і будзе адкінута.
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

/// Чытаць два гадзінікі і ручна сунуць час драйвера.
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

/// Вывесці лічальнікі, якія збірае хаатычны рухавік.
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

Поўны дэманстрацыйны прыклад, які можна запусціць, гл. у [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Інтэрфейсы

### Драйвер і платформа

`MockPlatform` рэалізуе `Platform`: `probe_topo` вяртае `MockTopo`, `new_driver` вяртае драйвер і дэскарыптар прачонання; асацыяваныя тыпы `Topo`, `Wake` і `Driver` — гэта `MockTopo`, `MockWake` і `MockDriver` адпаведна.

`MockDriver` захоўвае ўвесь стан тэставага цыкла і можа выкарыстоўвацца толькі ў патоку, у якім ён быў створаны.

- `new` / `with_chaos`: стварае спакойны драйвер паводле `DriverCfg` або з яўнай канфігурацыяй хаосу; абодва вяртаюць `Rc<Self>` і `MockWake`. Несапраўныя геаметрычныя параметры `DriverCfg` адхіляюцца праз `InvalidInput` яшчэ да рэгістрацыі якога б тое не было стану драйвера.
- `tick`: пераносіць часовы чарог у спіс у ходзе і рухае на адзін крок; вяртае колькасць аперацый, завершаных на гэтым кроку.
- `advance_clock` / `now_ns`: ручнае адсчэпленне або чытанне мадэльнага часу.
- `chaos_stat`: атрымлівае сцэнку лічэннікаў.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: колькасць слотаў у ходзе, колькасць старонак 4 КБ, пачатковы нумар пакалення і агульная колькасць перапрацаваных старонак.
- `raw_wait_slot_cnt`: колькасць сырых слотаў чакання гатоўнасці; нуль азначае, што слоты не працякаюць.
- `tcp_pair` / `uds_pair`: стварае пару ўзаемна падключаных паточных канцоў.
- `set_direct_io`: выбар, ці прымаць адкрыццё без буфера.
- `take_wake_cnt` / `take_wake_record`: чытаюць і ачышчаюць лакальны запіс прачонання; другі аداзвае таксама апошняе ядро-крыніцу, зарэгістраванае ў уладным патоку праз `wake_from_core`.
- Рэалізуе `Clock`: `now_ns` пераносіцца ў мадэльную гадзіну.
- Рэалізацыя `IoDriver`: `flush_submit` пераносіць чаргу пастаноўкі, `submit_wait` рухае толькі адзін віртуальны крок і ігноруе `timeout`, `reclaim_idle` неадкладна аднаўляе бездзейныя старонкі, `local_wake` вяртае ўказальнік прачынення на гэты цыкл. mock не паркуе сапраўдныя палі: стан сеткі і файлаў належыць уласнікаму палі, паміж двума крокамі няма знешняга крыніцы, якая можа завяршыць аперацыю; аддаленае прачыненне толькі `unpark` уласнікага паля, трэба сапраўды паркаваць, каб назіраць. Сапраўднае блакаванне разбіла б дэтэрмінаванасць і зрабіла б Miri нямоглым правяраць, таму семанты
- Таксама рэалізуе `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` і `FsDriver`; запыты да файлаў і сакетаў чаруюцца ў тым жа спісе у ходзе.

### Канфігурацыя хаосу і лічэнне

`ChaosCfg` апісвае хуткасці памылак; працэнтныя палі пры ўстаўленні праз метады `with_*` абрэзаюцца да 100.

- `seed`: насенне рэпрадуктуючага выпадковага патоку.
- `reorder_pct`: працэнт хаатычнага завяршэння.
- `short_io_pct`: працэнт перадач, якія абрэзаюцца.
- `short_max_len`: максімальная колькасць байтоў для кароткіх перадач.
- `enobufs_pct`: працэнт няўдалых выдзяленняў упраўляемых буфераў.
- `zc_notif_delay_max`: максімальная колькасць тактаў затрымкі перад апавяшчэннем без капіравання; тып гарантуе, што значэнне не роўнае нулю.
- `stale_cqe_pct`: працэнт пакінутых запаздалых завяршэнняў.
- `reclaim_every_tick`: кожныя столькі тактаў выконваецца перапрацоўка свабодных старонак; нуль азначае, што функцыя выключана.
- `new`: спакойная канфігурацыя, без ўстаўлення памылак; `Default` эквівалентна `new(0)`.
- `stress`: канфігурацыя высокай інтэнсіўнасці: хаатычнае завяршэнне 40 %, кароткія перадачы 35 %, мяжа кароткіх перадач 64 байты, вяршэнне 15 %, затрымка паведамлення 3 такты, запазненне 30 %, перапрацоўка кожныя 16 тактаў.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: паасобнае перапісанне адпаведных палёў.

`ChaosStat` захоўвае лічальнікі: `submit_cnt` — колькасць падач, `complete_cnt` — колькасць завяршэнняў, `reorder_cnt` — колькасць перастаноў, `short_io_cnt` — колькасць кароткіх перадач, `enobufs_cnt` — колькасць вычарпаньняў (лічацца і вычарпаньне пулу, і уведзенае вычарпаньне), `zc_more_cnt` — колькасць першых завяршэнняў з `MORE`, `zc_notif_cnt` — колькасць паведамляльных завяршэнняў, `cancel_cnt` — колькасць адкінутых задач у дарозе, `orphan_drop_cnt` — колькасць звольненых сіротных слотак (лічацца і сіротныя слоткі, звольненыя пры завяршэнні, і неўхаваныя вузлы, звольненыя пры разбурэнні ў любым паку), `stale_cqe_injected_cnt` — колькасць уведзеных пазнілых завяршэнняў, `stale_cqe_ignored_cnt` — колькасць адкінутых пазнілых завяршэнняў, `reclaim_page_cnt` — колькасць аднаўленых старонак.

`is_enobufs` вызначае, ці з'яўляецца памылка уведзеным вычарпаньнем: класіфікацыя як `OutOfMemory`, і сістэмны код роўны уведзенай адзнацы `105`. Значэнне памылкі без алкацыі, вычарпаньне пулу і уведзенае вычарпаньне вяртаюць адну і тую ж памылку.

### Топалогія

`MockTopo` мадэлюе 2 вузлы з неадноўным доступам да памяці, кожны з 2 ядрамі пераважнага тыпу і 2 ядрамі энергаэфектыўнасці; кожнае ядро пераважнага тыпу мае 2 SMT-старшаўскія ядзеры; усяго 12 лагічных працэсароў.

- `new` / `with_cpu_li` / `Default`: стварае зыхоўную схему або па спісе працэсароў, перададзеным кліентам.
- `reset_pin`: ачышчае запіс аб прывязцы да ядра ў бягучым патоку.
- `Topology`: `probe` вяртае фіксаваную схему, `allowed_cpu_li` дае спіс працэсароў, `pin_current` запісвае бягучы працэсар, `pin_verify` правервае запіс.

### Прачонанне

`MockWake` — гэта міжпатаковы дэскарыптар прачонання, які рэалізуе `RemoteWake`.

- `wake` / `wake_from_core`: у уладным патоку дадаюць лічэнне, `wake_from_core` таксама запісвае ядро-крыніцу; у іншым патоку абодва выклікаюць толькі `Thread::unpark` і не мяняюць рэгістр.
- Прачонанне, якое прыходзіць пасля разбурэння драйвера, не перастварае запіс у рэгістры; паток-лакальны рэгістр не застаецца.
- `MockDriver::take_wake_record` чытае і ачышчае лічэнне і апошняе ядро-крыніцу; `take_wake_cnt` вяртае толькі лічэнне, таксама ачышчае гэты запіс.

### Гадзіна

`MockClock` — гэта манатонная гадзіна, якая не чытае час аператыўнай сістэмы.

- `new`: спыняецца на нулевым моманце.
- `now_ns` / `tick_cnt`: бягучая колькасць наносекунд і выкананых крокаў.
- `advance` / `advance_ns`: рухае па інтэрвале часу або па колькасці наносекунд, з насычаным даданнем.
- `step_tick`: рухае на зададзеную колькасць наносекунд і павялічвае лік крокаў на адзін.
- `Clock::now_ns`: той жа назва, што і ўласны метад; пераносіцца ў тое ж значэнне.

### Фільзавая сістэма

`MockFs` — гэта чыста ў-памяці рэалізацыя за `FsDriver`: каранёвы каталог — `/`, шляхі разбіваюцца па `/` і `\` і спрашчаюцца `.` і `..`; кожны адкрыты файл мае свой дэскарыптар, спісы каталогаў сартаваюцца па назвах. `MockFile` — гэта нумараваны дэскарыптар, які рэалізуе `Debug`.

- пры адкрыцці правяраюцца `direct`, `create`, `create_new` і `truncate`; бацькаўскі шлях павінен быць каталогам. Пры эксклюзіўным стварэнні занятае імя (уключаючы завіслае сімвалічнае спасыканне) вяртае `AlreadyExists`, а канцавое спасыканне не пераследуецца.
- адкрыццё толькі на дапісванне адразу дае правы на запіс, а запісы заўсёды робяцца ў канцы файла. Для новых файлаў выкарыстоўваюцца перададзеныя выклікальнікам біты правоў без уліку umask хасця; паўторнае адкрыццё не змяняе існуючыя правы.
- права на чытанне і запіс правяраецца паводле рэжыму, зададзенага пры адкрыцці; дапісванне робіцца ў канцы файла. Непусты запіс пашырае файл нулямі; пусты запіс вяртае нуль, не змяняючы ні даўжыню, ні часовыя меткі. `file_alloc` толькі зарэзервоўвае ёмістасць; `file_set_len` змяняе даўжыню. Даўжыні, якія выходзяць за межы адраснай прасторы, адхіляюцца, а няўдача рэзервавання вяртае недахоп памяці.
- зарэгістраваныя сырыя дэскрыватары захоўваюць рэжым адкрыцця і inode на момант рэгістрацыі, могуць быць перахвачаныя толькі адзін раз; закрыццё пасля перахопу вызваляе першапачатковыя спасылкі.
- Аперацыі з каталогамі ўключаюць стварэнне, рэкурсівнае стварэнне, выдаленне файлаў, выдаленне пустых каталогаў, пераіменаванне, сінхранізацыю каталогаў і вылічэнне; каранёвы каталог нельга выдаліць ці пераіменаваць, каталог нельга перанесці ў сваё ж паддрэва.
- Шлях, які не з'яўляецца правільным UTF-8, перавыхад за межы прасторы адрасаў, непусты каталог і іншыя выпадкі мапуецца ў адпаведныя значэнні `io::ErrorKind`.

Падказаны тып `File` у `FsDriver` — `MockFile`, метады ўключаюць `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, а таксама `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` у `SendFileDriver` чытае зададзены дыяпазон з мадэльнага файла і запісвае ў паточны канец; вяртае рэальную колькасць байтоў.

### Пул буфераў і сакеты

`MockBufPool` ствараецца праз `NetDriver::buf_pool_new` і захоўвае фіксаваную колькасць нулявых блокаў.

- `total_cap` / `buf_len` / `free_cnt`: агульная колькасць блокаў, колькасць байтоў у блоку і бягучая колькасць свабодных.
- Негатэльнае атрыманне партыі паведамляе `ENOBUFS`, уведзенае вычарпаньне таксама прыводзіць да той жа памылкі; `buf_acquire` і ўсе апекіраваныя прыёмныя шляхі дзеляць адно уведзенае лікаванне, таму вычарпаньне пулу пры UDP-апекіраваным прыёме таксама бачнае ў mock.
- `MockManagedBuf` — гэта ўзнаўлены блок: `as_slice` дае ініцыяваны прэфікс, `cap` дае поўную ёмістасць блока; рэалізаваныя `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` і `SetLen`; пры разбурэнні блок вяртаецца ў пул.

`MockSock` — гэта манет сокета, зарэгістраваны ў драйверы. `MockUnboundSock` — манет, які драйвер адкрывае, але яшчэ не перадае цыклу падзей; `sock_adopt` праверае драйвер і ўласнікае пака, чужыя манеты паведамляюць `Unsupported`; прынятыя, але неўхаваныя манеты, разбураныя ў любым паку, пішуць нумар вузла ў агульную чаргу звальнення драйвера, і драйвер звальняе іх на наступным кроку, што адпавядае кантракту `Send` і лінейнага ўласніцтва `UnboundSock`.

Метады `NetDriver` — гэта `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` і `sock_close`; два метады пераёмкі сакетаў з стандартнай бібліятэкі вяртаюць `Unsupported`.

`TcpDriver` перакрывае `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` і `tcp_shutdown`; `tcp_connect_with` спачатку ўстанаўлівае злучэнне, а потым адпраўляе буфер. Пры прыёме злучэнняў ад універсальнага слухання ў якасці лакальнага адраса выкарыстоўваецца мэта, да якой кліент спрабаваў падключыцца; калі часовыя парты заканчваюцца, прывязка вяртае `AddrInUse`. Выкананне accept на патокавым сокеце, для якога не выклікалі `listen`, завяршаецца з `InvalidInput`.

`UdpDriver` перакрывае `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` і `udp_send_gso`; акрамя таго, ён мае неблакуючыя `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` і `try_send_gso`. `udp_recv_meta_from` і пакетны шлях паведамляюць адныя і тыя ж метаданыя: `len` не перавышае ёмістасці прыёмнага буфера, `truncated` пазначае, што пакет быў абрэзаны, а памеры сегментаў і біты ECN захоўваюцца без змен; па змаўчанні `udp_recv_managed_from` атрымлівае блокі праз `buf_acquire` і дзеліць з іншымі кіраванымі вылучэннямі вычарпанне, уведзенае штучна. Па змаўчанні памер загрузкі сегмента складае 1472 байты, часовыя парты пакетаў вылучаюцца пачынаючы з 50000, а калі яны вычэрпваюцца, пры прывязцы выдаецца `AddrInUse`.

`UdsDriver` уключае `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` і `uds_shutdown`; табліца паслухоў шляхоў гарантуе, што той сам шлях можа быць прызначаны толькі адзін раз; лакальны адрас задаецца нявызначаным адрасам.

### Расшыранае хаатычнае мадэляванне

- `ExtChaosCfg` і `ExtChaosStat`: адпаведна інжэкцыя перапоўнення назірання за каталогамі (`watch_overflow_pct`), збурэння парадку (`watch_reorder_pct`), канфліктаў байтавых замкоў (`lock_conflict_pct`), ліміта кваты UDS-рукояў (`handle_quota_cap`) і абразкі ўпраўленцкіх паведамленняў (`cmsg_trunc_pct`).
- Пакрыццё кантрактаў: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, цвёрдыя спасылкі, сімвалічныя спасылкі, дыяпазонныя замкі, меткі часу і вектарнае чытанне/запіс), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` і `TtyDriver` — усе захоўваюць аднаядзерны рэжым без сістэмных выклікаў і адаптаваныя да строгага правялення Miri.
- Адпаведныя дескриптары: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` вяртае `MockSpawnRecord` для гэтага pid, у якім запісаныя праграма, параметры, асяроддзе, рабочы каталог, унаследжаныя дескрыптары, дасланыя сігналы і стан прыпынення.

## Дэтальныя паказы прадукцыйнасці

${ ./bench/detail.md }
