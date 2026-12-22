# hio_mock

hio-ийн тогтмол хаосын арын хэсэг нь нэг цолын үйл явдлын хөргүүрт дахин бүтээх боломжтой тосгалийн шилжүүлэг, цэвэр санах ойн файл систем болон сүлжээ, мөн гарын хэрэгслээр урагшуулсан цагийг хангадаг. Үүнийг гүйцэтгэлтэй үйл ажиллагааны илгээлт, гүйцэтгэл, цуцлалт, буцаалтыг нэг тестийн хөргүүрт хамруулж, нуль хуудас, буферийн зээл болон хуудасны буцаалт зэрэг замыг бодит дотоодгүйгээр дахин дахин шалгах боломжийг олгодог.

## Шингэний хэмжилт

${ ./bench.md }

## Үндсэн онцлогууд

- Нэг ядртай алдаа оролтын: Бүх үйлдлүүд нэг утсан дахь driver-д цуваагаж, суурь ёсоор гүйцэтгэлтийн дараалал алдагдалт, богино тээлгэлт, удирдагдах буфер дуталт болон хоцролтодсон гүйцэтгэлтүүдийг оруулна.
- Хуваасан слогийн хүснэгт: `PagedSlab` нь 4KB хуудсаар 64 ширхэг явсаар байгаа слогийг агуулна. Бүрэн хоосон хуудас экспоненциал дундаж түвшний хэмжээгээр үе үед эсвэл гараар чөлөөлөх үед чөлөөлөгдөнө; чөлөөлөлт `gen_floor`-ийг дээшлүүлж, хоцролтодсон гүйцэтгэлт дахин ашиглагдсан слог хурдадгүй.
- Хоосон хоосон шатуун: `tcp_send_zc` эхлээд `MORE`-тэй гүйцэтгэлийг хүлээж авдаг, буфер нь дотоодын эзэмшилд хэвээр байх ба дараа нь `NOTIF` задаргаажуулж, ижил хэсгийг буцааж өгнө; задаргаажуулалт цуцлагдвал `hio_slab::RawGuard` маргаан эзэмшлийг слотод хэвээр авч үлдэгдэг, мэдэгдэл ирэхэд л чөлөөлөнө.
- Хүч зүйлсийн нэгтгэл: `cap()` нь бодит хэрэгжүүлэлтийн хүч зүйлсийг л зарлана, санах ойн сүлжээнд дотоодын TLS тайлбарлагч байхгүй тул `ktls` худал байна.
- Цэвэр дотоод санах ойн backend: `MockFs` нь директорийн мод болон файлын агуулгыг хадгална, `MockNet` нь байтын хугацаагаар урсгалын төгсгөлүүдийг холбодог бөгөөд мэдээллийн багц нь олноор илгээх-авах, хэсэгчилсэн ачилт, холбогдсон төлөвийн илгээх-авах (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL болон ил тодорхой нийлбэрийн хэт ачааллын мэдэгдлийн битийг дэмжинэ.
- Цонхны дүрслэлийн дохионы шингээлт: `SignalState` нь нөөлтийн чөлөөт жагсаалтаар `MockSignal` хянахыг хадгална, `inject_signal` ба `inject_signal_err` нь дохионы бит картын дагуу илгээлт ба алдааг лач хадгална, дараах `await`-үүдийн хооронд үйл явдал алдагддаггүй, системийн дуудлага болон атом заавар шаардлагагүй.
- Гар цаг: `MockClock` нь ОС-ын цагийг уншихгүй, туршилтын цуглуулга алхам алхмаар урагшлуулна, driver-ийн алхам бүр тогтмол 1мс урагшилна.
- Суурь давхарлагдвартай: Ижил `ChaosCfg` суурь нь ижил алдаа дарааллыг үүсгэнэ, тоолуур болон слог хуудасны өөрчлөлтүүдийг нэг нэгээр нь харьцуулах боломжтой.

## Файлын байрлал

| Файл                     | Агуулга                                                                                                        |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Модулийн экспорт, нээлттэй хэрэглээний бүх хэсгийг package-ийн эхлэлдээс импортолно.                           |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` болон санамсаргүй цус.                              |
| `src/clock.rs`           | `MockClock` болон millis-ийн нано-тогтмол.                                                                     |
| `src/wake.rs`            | `MockWake`, утсанд хязгаарлагдсан мэдэгдлийн бүртгэл ба driver дугаар.                                         |
| `src/signal.rs`          | `SignalState`, `MockSignal` болон дохио хослуулагчийн чөлөөт жагсаалт.                                |
| `src/topo.rs`            | `MockTopo` болон тогтмол 12 процессор бүтэц.                                                                   |
| `src/fs/`                | `MockFs`-ийн цэвэр дотоод санах ойн директорийн мод болон `MockFile` дескриптор.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` болон `FsBulkDirDriver`-ийн санах ойн хэрэгжүүлэлт.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` болон `MockUnboundSock`.                                |
| `src/net_ext.rs`         | `NetExtDriver`-ийн тохируулга, шинжилгээ болон хэшлэсэн мэдээллийн багц.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` болон `TtyDriver`-ийн загварчлал, мөн `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` болон `UdsHandlePassDriver`-ийн загварчлал. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` болон өргөтгөсөн алдаа оруулах тоолууд.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, үйл ажиллагааны эрэмбэлэлт болон өөр өөр төрлийн async задаргаажуулалтууд.                        |
| `examples/mock_chaos.rs` | Бүрэн ажиллагаатай дэлгэрэнгүй: топенологи, zero-copy, цуурах, файл, буфер зээл, хуудасны чөлөөлөлт болон цаг. |

## Хэрэглээ болон хэрэглээний

```rust
//! Нэг утас дээр тогтмол хаосын арын хэсгийг ажиллуулж: загварчлал топологийг илрүүлэх, хоёр шатны нуль хуудас илгээлт хэрэглэх,
//! дотоод буферыг эзэмшилд хэвээр үед future-г цуцлах, загварчлал файлын урсгыг загварчлал сокет руу урсгаж оруулах,
//! захирдаг хүлээн авах буферийг зээлж 4KB слотын хуудсыг багасгах.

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

/// дахин бүтээх боломжтой тосгалын цусны суурь.
const SEED: u64 = 0x5eed_cafe;
/// нуль хуудасны үзүүлэн ачаалал.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// загварчлал файл руу бичих ачаалал.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// тохирсон хүлээн авахдаа илгээх ачаалал.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// загварчлал миллисекундын наносекунд тоо.
const NS_PER_MS: u64 = 1_000_000;
/// хуудасны буцалтын үзүүлэнд илгээсэн слотын тоо, хоёр 4KB хуудасыг давсан.
const BURST_CNT: usize = 130;

/// хөргүүрийн алхмуудын хооронд `fut`-г хянаж, гүйцэхэд хүртэл.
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

/// 12 CPU, хоёр цэгийн топод болон нэг дундаж зайг хэвлэх.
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

/// хоосон хоосон шатуун илгээлтийг гүйцэтгэж, ижил хэсгийн буферийг буцааж өгөх.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // эхний шат: дотоод `MORE`-г буцааж, буферыг хадгалах.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // хоёр дахь шат: `NOTIF` задаргаажуулж future-г, ижил хэсгийн буферийг буцааж өгөх.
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

/// дотоодын буфер эзэмшлээ цуцлах үед нуль хуудасны future-г хаях.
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

  // future устаж, гэхдээ слотод буфер эзэмшлээ хэвээр.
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

/// загварчлал файл руу бичих, зайг өмнөтэй хадгалах болон түүнийг загварчлал зокет руу урсгах.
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

/// тохирсон хүлээн авах буферийг зээлж, шилжүүлсэн цасаралтыг дарах.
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

/// таван ширхэг слот хуудасныг дүүргээд, чөлөөт хуудсыг задгаажуулагч руу буцааж өгөх.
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
  // буцаалт хуудасны хохирсон гүйцэлгэлт ирэхийг хүлээж, цуцлагддаг.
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

/// хоёр цагийг уншиж, гүйцэтгэгчийн хугацааг гарын хэрэгслээр урагшуулх.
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

/// хаосын инжин хураавалсан тоолуурыг хэвлэх.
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

Бүрэн ажиллах үзүүлбэрийг [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs)-аас үзнэ үү.

## Хэрэглээний

### Driver болон Platform

`MockPlatform` нь `Platform`-ыг гүйцэтгэнэ: `probe_topo` нь `MockTopo`-г буцааж, `new_driver` нь driver болон мэдэгдлийн хандлыг өгнө; холбогдох төрлүүд `Topo`, `Wake`, `Driver` нь тус тусад нь `MockTopo`, `MockWake`, `MockDriver` байна.

`MockDriver` нь туршилтын бүтэн цуглуулгын байдлыг хадгална, зөвхөн үүсгэсэн утсан дээр ашиглаж болно.

- `new` / `with_chaos`: `DriverCfg`-ийн дагуу тайван драйвер үүсгэх, эсвэл ил хэлбэрийн хаосын тохиргоотойгоор үүсгэх; хоёулаа `Rc<Self>` болон `MockWake` буцаана. Хүчингүй `DriverCfg` геометр нь ямар ч драйверын төлөв бүртгэгдэхээс өмнө `InvalidInput`-ээр татгалзана.
- `tick`: түр хадгалах цувааг явсаар байгаа жагсаалтад шилжүүлж нэг алхам урагшуулна, уг алхамд гүйцэтгэсэн үйлдлийн тоог буцаана.
- `advance_clock` / `now_ns`: гараар урагшуулах эсвэл загварчлан цагийг унших.
- `chaos_stat`: тоолуурын хэлийг буцааж авна.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: явсаар байгаа слогийн тоо, 4KB хуудасны тоо, генерацийн хөлөө болон нийт чөлөөлөгдсөн хуудасны тоо.
- `raw_wait_slot_cnt`: Анхны бэлэн хүлээх слотын тоо; тэг байвал слотын урсгал алдагдсангүй гэсэн үг.
- `tcp_pair` / `uds_pair`: холбоос тогтоосон урсгалын төгсгөл хос үүсгэнэ.
- `set_direct_io`: буфергүй нээлтийг зөвшөөрөх эсэхийг сонгох.
- `take_wake_cnt` / `take_wake_record`: орон нутгийн мэдэгдлийн бүртгэлийг уншиж тунгаж; хойд нь сүүлийн үед эзэн утсан дээр `wake_from_core`-ээр бүртгэсэн эхлэнг мөн буцаана.
- `Clock`-ыг гүйцэтгэнэ: `now_ns` нь загварчлан цаг руу шилжүүлнэ.
- `IoDriver` хэрэгжүүлэх: `flush_submit` нь хугацааны эрэмбэлэлтийг шилжүүлэх, `submit_wait` нь зөвхөн нэг виртуал алхам хийж `timeout`-г оролцоогүй, `reclaim_idle` нь чөлөөт хуудсыг шууд буцаах, `local_wake` нь энэ хөргүүрт заадаг задаргаажуулах мөрийг буцааж өгөх. Загварчлал нь бодит утасны гачихгүй: сүлжээ ба файлын төлөв нь цөлөгтэй холбоотой, хоёр алхмын хооронд үйл ажиллагааг гүйцэх боломжтой гадны эх сурвалж байхгүй; холын задаргаажуулалт нь зөвхөн цөлөгтэй `unpark` хийх, гачихад л ажиглагдах. Бодит хэвтлэл нь тогтмол байдалыг эвдэж, Miri-г шалгах боломжгүйгээр, тул хүлээх агуулал нь дуудлагын тал гүйцэлгэлтийг хянаад дахин урагшуулх хэрэгтэй, дотоодын `submit_wait`-ийн хэвтлэлийн агуулгаар ойлгохгүй.
- Мөн `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver`, `FsDriver`-ийг гүйцэтгэнэ, файл болон socket хүсэлтүүдийг ижил явсаар байгаа жагсаалтад цуваална.

### Хаосын тохиргоо болон тоолуур

`ChaosCfg` нь алдаа хувь зэргийг тодорхойлно, хувийн талбаруудыг `with_*` аргаар тохиож байхад 100-д хязгаарлана.

- `seed`: давхарлагдвартай санамсаргүй дарааллын суурь.
- `reorder_pct`: гүйцэтгэлтийн дараалал алдагдалтын хувь.
- `short_io_pct`: тээлгэлт богиносон хувь.
- `short_max_len`: богино тээлгэлтийн хамгийн их байтын тоо.
- `enobufs_pct`: удирдагдах буферийн хуваариалалт алдаа хүлээсэн хувь.
- `zc_notif_delay_max`: Лингээс шууд авах мэдэгдлээс өмнөх хамгийн их хойшлуулалтын тактын тоо; төрөл нь тэгээс ялгаатай байхыг баталгаажуулна.
- `stale_cqe_pct`: хоцролтодсон гүйцэтгэлт үлдээх хувь.
- `reclaim_every_tick`: хэдэн алхам бүр үл хэрэгцээтэй хуудсыг чөлөөлөх, тэг нь унтраах.
- `new`: хэвийн тохиргоо, алдаа оруулахгүй; `Default` нь `new(0)`-тэй ижил.
- `stress`: өндөр хүчтэй тохиргоо, дараалал алдагдалт 40%, богино тээлгэлт 35%, богино хязгаар 64 байт, дуталт 15%, мэдэгдлийн хохирол 3 алхам, хоцролтодсон 30%, 16 алхам бүр чөлөөлнө.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: тус бүрийн талбарыг дахин тохируулна.

`ChaosStat` тоолох тоолуурыг хадгална: `submit_cnt` илгээлийн тоо, `complete_cnt` гүйцэлгэлтийн тоо, `reorder_cnt` дараалалгүй тоо, `short_io_cnt` богион шилжүүлэлтийн тоо, `enobufs_cnt` цасаралтын тоо (пүл цасаралт болон шилжүүлсэн цасаралт хамт тоолох), `zc_more_cnt` `MORE`-тэй эхний гүйцэлгэлтийн тоо, `zc_notif_cnt` мэдэгдлийн гүйцэлгэлтийн тоо, `cancel_cnt` замд буй задаргаажуулалтыг хаях тоо, `orphan_drop_cnt` чөлөөлгөгдсөн хүүхэгслэг слотын тоо (гүйцэлгэлтэд чөлөөлгөгдсөн хүүхэгслэг слот болон ямар ч цол дээр дараатайгаар чөлөөлгөгдсөн хүүхэгслэг цэгүүд хамт тоолох), `stale_cqe_injected_cnt` шилжүүлсэн хохирсон гүйцэлгэлтийн тоо, `stale_cqe_ignored_cnt` цуцлагдсан хохирсон гүйцэлгэлтийн тоо, `reclaim_page_cnt` буцаасан хуудасны тоо.

`is_enobufs` алдаа нь шилжүүлсэн цасаралт эсэхийг шийдэх: төрөл нь `OutOfMemory`-ээр ангилж, системийн код нь шилжүүлсэн тэмдэглэгээ `105`-тэй тэнцүү. Алдааны утга цэвэр задгаажуулалтгүй, пүл цасаралт болон шилжүүлсэн цасаралт нь ижил алдааг буцааж өгнө.

### Топологи

`MockTopo` нь 2 ширхэг NUMA төлөвийг загварчилна, бүр нь 2 performance core болон 2 energy core, бүр performance core-д 2 ширхэг hyper-threading элэг бүхий, нийт 12 логик процессор бүхий.

- `new` / `with_cpu_li` / `Default`: үндсэн бүтцийг үүсгэх, эсвэл дуудсан тал өгсөн процессорын жагсаалтаар бүтцийг зохицох.
- `reset_pin`: орон нутгийн утсан дахь хатуу холболтын бүртгэлийг цэвэрлэх.
- `Topology`: `probe` тогтмол бүтцийг буцаана, `allowed_cpu_li` процессорын жагсаалтыг өгнө, `pin_current` одоогийн процессорыг бүртгэнэ, `pin_verify` бүртгэлийг баталгаажуулна.

### Мэдэгдэл

`MockWake` нь утсуудын хоорондох мэдэгдлийн хандла бөгөөд `RemoteWake`-ийг гүйцэтгэнэ.

- `wake` / `wake_from_core`: эзэн утсан дээр тоог нэмэгдүүлнэ, `wake_from_core` нь эхлэнг мөн бүртгэнэ; өөр утсан дээр хоёулаа зөвхөн `Thread::unpark`-ийг дууддаг, бүртгэлийн хүснэгтэд өөрчлөлт хийхгүй.
- Driver унасны дараа ирсэн мэдэгдэл бүртгэлийн зурлыг дахин үүсгэхгүй, утсанд хязгаарлагдсан бүртгэлийн хүснэгт хурдаадгүй.
- `MockDriver::take_wake_record` нь тоо болон сүүлийн эхлэнг уншиж тунгаж; `take_wake_cnt` нь зөвхөн тоог буцаана, мөн тус бүртгэлийг тунгаж.

### Цаг

`MockClock` нь ОС-ын цагийг уншдаггүй хэвчлэн цаг.

- `new`: тэг цагийн үед зогссон.
- `now_ns` / `tick_cnt`: одоогийн нано-тоо болон гүйлгэсэн алхамын тоо.
- `advance` / `advance_ns`: хугацааны завсраар эсвэл нано-тоогоор урагшуулна, хураасан нэмлэгээр.
- `step_tick`: өгөгдсөн нано-тоогоор урагшуулж алхамын тоог нэмэгдүүлнэ.
- `Clock::now_ns`: хэвийн аргатай ижил нэр, ижил утга руу шилжүүлнэ.

### Файлын систем

`MockFs` нь `FsDriver`-ийн цааш цэвэр санаачлалд суугаа гүйцэтгэл: үндсэн каталог `/`, зам `/` ба `\`-ээр хуваагдана мөн `.` болон `..`-ийг олдвох, нээсэн файл бүр нь хандалттай, каталогийн жагсаалт нэрээр нь эрэмбэлэнэ. `MockFile` нь дугаартай хандла бөгөөд `Debug`-ийг гүйцэтгэнэ.

- Нээхэд `direct`, `create`, `create_new`, `truncate`-ийг шалгана; эцэг зам нь заавал директор байх ёстой. Давхардсан нэртэй (түүнчлэн хөвөгч симболик линк бүхий) нэрийг тусгайлан үүсгэхэд `AlreadyExists` буцаах бөгөөд төгсгөлийн линкийг дагаж үзэхгүй.
- Зөвхөн нэмж бичих горимоор нээхэд л бичих эрх авна; бичлэг үргэлж файл төгсгөлд хийгдэнэ. Шинэ файл үүсгэхэд дуудлагчийн өгсөн эрхийн битүүдийг ашиглана, хостын umask-ыг хэрэглэхгүй; дахин нээхэд өмнөх эрх өөрчлөгдөхгүй.
- Унших, бичихэд нээх үеийн горимын дагуу эрхийг шалгана; нэмж бичихэд файл төгсгөлд хийгдэнэ; хоосон бус бичлэг файл тэгээр өргөтгөнө; хоосон бичлэг тэг буцаах бөгөөд урт, цагийн тамга хэвээр байна; `file_alloc` зөвхөн багтаамж захиална; `file_set_len` уртыг тохируулна; хаягийн орон зайгаас хэтэрсэн уртыг татгалзана, захиалалт бүтэлгүйтвэл ой санамж дутсан гэж буцаана.
- Бүртгэгдсэн анхны дескриптор нь бүртгэх үеийн нээлтийн горим болон inode-ийн амьд байдлыг хадгална; зөвхөн нэг удаа шилжүүлэн авах боломжтой; шилжүүлэн авсны дараа хаахад анхны лавлагаа суллагдана.
- Каталогийн үйлдлүүд нь үүсгэх, рекурсив үүсгэх, файлыг унах, хоосон каталогуудыг унах, нэргэ хуулах, каталогуудыг синкрон хадгалах, жагсаахыг хамарна; үндсэн каталогуудыг унах эсвэл нэргэ хуулах боломжгүй, нэргэ хуудах нь каталогуудыг өөрийн дэд агсад татах боломжгүй.
- Зам зөв UTF-8 биш, муж хэтэрч, каталог хоосон биш гэх мэт зөрүүд харгалзах `io::ErrorKind`-эд шилжүүлнэ.

`FsDriver`-ийн холбоотой төрөл `File` нь `MockFile`, аргаас нь `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, мөн `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`-ийн `send_file_raw` нь загварчлалтай файлаас тодорхой мужыг уншиж урсгалын төгсгөл рүү бичнэ, бодит байтын тоог буцаана.

### Буферийн пул болон socket

`MockBufPool` нь `NetDriver::buf_pool_new`-ээр үүсгэгдэнэ, тогтмол тооны тэгтэй инициализацийн хэсгүүдийг хадгална.

- `total_cap` / `buf_len` / `free_cnt`: нийт хэсгийн тоо, хэсэг бүрийн байтын тоо болон одоогийн чөлөөтөөр тоо.
- хэсэг авах амжилтгүй бол `ENOBUFS` мэдэгдэх, шилжүүлсэн цасаралт нь ижил алдаа руу явна; `buf_acquire` болон тохирсон хүлээн авахын зам нар ижил цасаралтын тоолуурыг хуваах тул UDP тохирсон хүлээлтийн пүл цасаралт загварчлалд мөн харагдах.
- `MockManagedBuf` нь зээлсэн хэсэг: `as_slice` нь инициализаци хийгдсэн эх хэсгийг өгнө, `cap` нь бүтэн багтаамжийг өгнө, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut`, `SetLen`-ийг гүйцэтгэнэ; унах үед хэсгийг пул руу буцаана.

`MockSock` нь гүйцэтгэгч дээр бүртгэгдсэн зокет мөр. `MockUnboundSock` нь гүйцэтгэгч нээсэн гэхдээ үйл явдлын хөргүүрт өгөөгүй мөр; `sock_adopt` гүйцэтгэгч ба цөлөгтэй хяналт хийх, гадуу мөр нь `Unsupported` мэдэгдэх; зөвшөөрөгдсөн гэхдээ өгөөгүй мөр нь өөрийн цол эсвэл өөр цол дээр дараатайгаар чөлөөлгөгдөвөл, цэгийн дугаарыг гүйцэтгэгчийн хуваалгаатай чөлөөлөлтийн эрэмбэлэлтд бичих, гүйцэтгэгч дараагийн алхамд чөлөөлөх, `UnboundSock`-ийн `Send` ба шугаман эзэмшлийн зөвшилтөөр зэргэлцэх.

`NetDriver`-ийн аргууд: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`; стандарт socket-ээс авах хоёр арга `Unsupported` буцаана.

`TcpDriver` нь `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, `tcp_shutdown`-ийг давтана; `tcp_connect_with` эхлээд холбогдож, дараа нь буферийг илгээнэ. Wildcard listen-ээр хүлээн авсан холбоосын локал хаяаг клиентийн зорилтот хаяа болгоно; түр портууд дуусвал холбох үед `AddrInUse` буцаана. `listen` дуудлага хийгээгүй урсгал сокет дээр accept гүйцэтгэвэл `InvalidInput`-ээр дуусна.

`UdpDriver` нь `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` болон `udp_send_gso`-ыг давна; түүнчлэн блоклогдохгүй `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` болон `try_send_gso`-ыг санал болгоно. `udp_recv_meta_from` болон багцлалтын зам нь ижил метадатаг мэдээлнэ: `len` нь хүлээн авах буферын багтаамжаас хэтрэхгүй, `truncated` тэмдэглэгээ нь мэдээллийн багцыг тайрсныг илэрхийлнэ, сегментийн хэмжээ болон ECN битүүд хэвээр хадгалагдана; стандарт `udp_recv_managed_from` нь `buf_acquire`-аар блок авч, бусад менежменттэй блок авалтуудтай хамтран дуусгавар болгох алдааг оруулна. Стандарт сегментийн ачаалал 1472 байт бөгөөд мэдээллийн багцын түр портууд 50000-аас эхлэн хуваарилагдана; дуусвал `AddrInUse` алдааг холбоход мэдэгдэнэ.

`UdsDriver` нь `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, `uds_shutdown`-ийг хамарна; замаар сонгогдсон хүлээлтийн хүснэгт нь ижил зам зөвхөн нэг удаа сонгогдохыг баталгаажуулна, орон нутгийн хандалт нь сонгогдосон хандалтаар илэрхийлэгдэнэ.

### Хаосын загварчлалыг өргөтгөх

- `ExtChaosCfg` ба `ExtChaosStat`: харгалзан хавтас хянахын хавсаргагдал (`watch_overflow_pct`), дарааллын хураамал (`watch_reorder_pct`), байтын түлхүүрийн тэгшлэг (`lock_conflict_pct`), UDS гарааны тохиргоогийн дээд хязгаар (`handle_quota_cap`) болон удирдлагын мэдээллийн огтлол (`cmsg_trunc_pct`) шингээх.
- Хамрагдсан гэрээ: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, хатуу холбоос, зөөлөн холбоос, хүрээний түлхүүр, хугацааны хэмжигч болон векторын унших бичих), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` болон `TtyDriver`, бүгд нэг цэнхэр, систем дуудлагагүй бөгөөд Miri-ийн эрс шалгалтанд тохирох.
- Харгалзах дескрипторууд: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` нь тухайн pid-ийн `MockSpawnRecord`-ыг буцаах бөгөөд программ, параметр, орчин, ажиллах директор, өвлөгдсөн дескрипторууд, илгээгдсэн дохио болон түдгэлзүүлсэн төлөвийг тэмдэглэнэ.

## Шингэний хэмжилтийн дэлгэрэнгүй

${ ./bench/detail.md }
