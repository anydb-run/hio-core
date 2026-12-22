# hio_mock

hio کا حتمی بے ترتیبی بیک اینڈ، جو سنگل کور ایونٹ لوپ کے لیے قابلِ دہرائی ناکامی انجیکشن، خالص میموری فائل سسٹم اور نیٹ ورک، اور دستی طور پر آگے بڑھائی جانے والی گھڑی فراہم کرتا ہے۔ یہ کمپلیشن ٹائپ آپریشنز کی جمع، تکمیل، منسوخی اور بحالی کو ایک ہی ٹیسٹ لوپ میں رکھتا ہے، تاکہ زیرو کاپی، بفر لیز اور پیج بحالی کے راستے بغیر حقیقی کیرنل کے بار بار تصدیق کیے جا سکیں۔

## کارکردگی کا جائزہ

${ ./bench.md }

## بنیادی خصوصیات

- سنگل کوئر فیلز انجیکشن: تمام آپریٹیشنز ایک ہی تھریڈ کے ڈرائیو پر قطار میں لگتی ہیں، بیج کے ذریعے آؤٹ آف آرڈر کمپلیشنز، شارٹ ٹرانسفرز، منیجڈ بفر ایکسوزیشن اور تاخیری کمپلیشنز انجیکٹ کی جاتی ہیں۔
- پیجزڈ سلاٹ ٹیبل: `PagedSlab` 4KB پیج میں 64 ان-فلائٹ سلاٹ رکھتا ہے، مکمل خالی پیجز ایکسپوننشل مومنگ اویرج واٹر لیول کے مطابق پیریڈک یا مانیوئل ریکلیم پر خارج ہو جاتے ہیں؛ ریکلیم `gen_floor` کو اوپر لے جاتا ہے، تاخیری کمپلیشنز ری یوزڈ سلاٹس پر نہیں لگیں گی۔
- دو مرحلے کی زیرو کاپی: `tcp_send_zc` پہلے `MORE` کے ساتھ مکملی موصول کرتا ہے، بفر ابھی کیرنل کے پاس ہے، پھر `NOTIF` ٹاسک کو جگاتا ہے اور وہی بلاک واپس دیتا ہے؛ جب ٹاسک خارج کیا جاتا ہے، `hio_slab::RawGuard` ٹوکن مالکانہ حق سلاٹ میں رکھتا ہے، اور ناتیفکیشن پہنچنے پر ہی خارج ہوتا ہے۔
- صلاحیتوں کی ہم آہنگی: `cap()` صرف حقیقی عملداری کی صلاحیتیں اعلان کرتا ہے، میموری نیٹ ورک میں کیرنل TLS دستاویزات نہیں ہیں، اس لیے `ktls` جھوٹا ہے۔
- خالص میموری بیک اینڈ: `MockFs` ڈائریکٹری ٹری اور فائلوں کے مواد کو محفوظ کرتا ہے، `MockNet` بٹ رِنگ کے ذریعے اسٹریم ایپوائنٹس کو جوڑتا ہے؛ ڈیٹا گرامس بچ کر ارسال و وصول، مرحلہ وار اَن لوڈنگ، کنیکٹڈ ارسال و وصول (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`)، TTL اور صریح کنگجیشن نوٹیفیکیشن بٹس کی حمایت کرتے ہیں۔
- درامیاتی سگنل انجیکشن: `SignalState` اسلاٹ فری لِسٹ کے ذریعے `MockSignal` کی مانیٹرنگ برقرار رکھتا ہے، `inject_signal` اور `inject_signal_err` سگنل بیٹ مَپ کے مطابق لچنگ ڈیلیوری اور فریجز انجام دیتے ہیں، مسلسل `await` کے درمیان کوئی ایونٹ ضائع نہیں ہوتا، اور کوئی سسٹم کال یا ایٹومک ہدایت درکار نہیں۔
- مانیوئل کلاک: `MockClock` آس اے ٹائیم نہیں پڑھتا، ٹیسٹ لوپ اسے اسٹیپس میں آگے بڑھاتا ہے، ڈرائیو ہر اسٹیپ میں مقررہ ایک ملی سیکنڈ آگے جاتا ہے۔
- بیج قابلِِِ: اسی `ChaosCfg` بیج ایک ہی فیلز سیکوئنس پیدا کرتا ہے، کائونٹرز اور سلاٹ پیج تبدیلیاں قدم بہ قدم موازنہ کی جا سکتی ہیں۔

## فائل لی آؤٹ

| فائل                     | مواد                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | ماڈول ایکسپورٹس، سارے عوامی انٹرفیسز پیکنگ روٹ سے اِمبرٹڈ ہیں۔                |
| `src/chaos.rs`           | `ChaosCfg`، `ChaosStat`، `is_enobufs` اور بے ترتیب اسٹریم۔                              |
| `src/clock.rs`           | `MockClock` اور فی ملی سیکنڈ کا نینو سیکنڈ کانسٹنٹ۔                           |
| `src/wake.rs`            | `MockWake`، تھریڈ لوکل ویک رجسٹریشن اور ڈرائیو نمبر۔                          |
| `src/signal.rs`          | `SignalState`، `MockSignal` اور سگنل اسلاٹ فری لِسٹ۔                                |
| `src/topo.rs`            | `MockTopo` اور فکسڈ 12 پروسیسر لی آؤٹ۔                                        |
| `src/fs/`                | `MockFs` کا خالص میموری ڈائریکٹری ٹری اور `MockFile` ہینڈلز۔                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` اور `FsBulkDirDriver` کے میموری نفاذ۔                     |
| `src/net.rs`             | `MockNet`، `MockBufPool`، `MockManagedBuf`، `MockSock` اور `MockUnboundSock`۔ |
| `src/net_ext.rs`         | `NetExtDriver` کی ٹیوننگ، جھانک اور ہیش شدہ ڈیٹا گرامس۔                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`، `ShmDriver` اور `TtyDriver` کی نقل کاری، نیز `MockSpawnRecord` / `MockShm` / `MockRawGuard`۔ |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`، `WatchDriver` اور `UdsHandlePassDriver` کی نقل کاری۔ |
| `src/ext.rs`             | `ExtChaosCfg`، `ExtChaosStat` اور توسیعی خرابی انجیکشن کے شمار۔                            |
| `src/driver/`            | `MockDriver`، `MockPlatform`، آپریشن قطار اور مختلف اسیَنک ٹاسک۔                        |
| `examples/mock_chaos.rs` | مکمل ڈیمو: ٹوپولوجی، زیرو کاپی، کینسل، فائلز، لیجڈ بفر، پیج ریکلیم اور کلاک۔  |

## استعمال اور انٹرفیس

```rust
//! سنگل ٹھریڈ پر مقررہ بے ترتیبی بیک اینڈ کو چلاتا ہے: امولی ٹوپالوگی کا اکتشاف، دو مرحلے کی زیرو کاپی سینڈ،
//! کیرنل بفر اپنے پاس رکھتے ہوئے فیوچر منسوخ کریں، امولی فائل کو امولی سوکٹ میں اسٹریم کریں،
//! منیجڈ ریسیو بفر لیز کریں اور 4KB سلاٹ پیج کو سکڑائیں۔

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

/// قابلِ دہرائی ناکامی اسٹریم کا بیج۔
const SEED: u64 = 0x5eed_cafe;
/// زیرو کاپی مظاہرے کی لوڈ۔
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// امولی فائل میں لکھی جانے والی لوڈ۔
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// منیجڈ ریسیو میں بھیجی جانے والی لوڈ۔
const MANAGED_TEXT: &[u8] = b"managed receive";
/// ایک امولی ملی سیکنڈ کے نینو سیکنڈز۔
const NS_PER_MS: u64 = 1_000_000;
/// پیج سکڑائے کے مظاہرے میں جمع کردہ سلاٹس کی تعداد، دو 4KB پیجز سے زیادہ۔
const BURST_CNT: usize = 130;

/// لوپ اسٹیپز کے درمیان `fut` کو پول کریں جب تک مکمل نہ ہو۔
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

/// 12 CPU، دو نُوڈز کی ٹوپالوگی اور ایک کور پلیسمنٹ پرنٹ کریں۔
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

/// دو مرحلے کی زیرو کاپی سینڈ چلائیں اور وہی بفر واپس دیں۔
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // پہلا مرحلہ: کیرنل `MORE` ٹوکار کرے اور بفر رکھے۔
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // دوسرا مرحلہ: `NOTIF` فیوچر کو جگائے اور وہی بفر واپس دے۔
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

/// کیرنل بفر اپنے پاس رکھتے ہوئے زیرو کاپی فیوچر خارج کریں۔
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

  // فیوچر غائب ہو چکا، مگر سلاٹ ابھی بفر رکھتا ہے۔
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

/// امولی فائل میں لکھیں، جگہ مخصوص کریں اور اسے امولی سوکٹ میں اسٹریم کریں۔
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

/// منیجڈ ریسیو بفر لیز کریں اور انجیکٹڈ ڈھلائی برداشت کریں۔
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

/// کچھ سلاٹ پیجز بھریں، پھر خالی پیجز کو ایلوکٹر کو واپس دیں۔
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
  // بحالی پیج کی تاخیر پذیر مکملی کی آمد اور اس کی منسوخی کا انتظار کریں۔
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

/// دو گھڑیاں پڑھیں اور ڈرائیور وقت کو دستی طور پر آگے بڑھائیں۔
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

/// بے ترتیبی انجن کے جمع کردہ کاؤنٹرز پرنٹ کریں۔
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

مکمل قابلِ اِجرا نمائش کے لیے [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) دیکھیں۔

## انٹرفیس

### ڈرائیو اور پلیٹ فارم

`MockPlatform` `Platform` کو اِئمپلیمنٹ کرتا ہے: `probe_topo` `MockTopo` واپس کرتا ہے، `new_driver` ڈرائیو اور ویک ہینڈل واپس کرتا ہے؛ ایسوشی ایٹڈ ٹائپس `Topo`، `Wake` اور `Driver` بالترتیب `MockTopo`، `MockWake` اور `MockDriver` ہیں۔

`MockDriver` پورے ٹیسٹ لوپ کی حالت رکھتا ہے، صرف اس تھریڈ پر استعمال کیا جا سکتا ہے جس نے اسے بنایا۔

- `new` / `with_chaos`: `DriverCfg` کے مطابق پرسکون ڈرائیور بنائیں، یا اس کے ساتھ صریح افراتفری کنفیگریشن شامل کریں؛ دونوں `Rc<Self>` اور `MockWake` واپس کرتے ہیں۔ غیر قانونی `DriverCfg` جیومیٹری کو کسی بھی ڈرائیور کے اسٹیٹ رجسٹر ہونے سے پہلے ہی `InvalidInput` کے ذریعے مسترد کر دیا جاتا ہے۔
- `tick`: اسٹیجڈ کوآٹے کو ان-فلائٹ لسٹ میں ڈالتا ہے اور ایک اسٹیپ آگے بڑھاتا ہے، اس اسٹیپ میں مکمل ہونے والے آپریٹیشنز کی تعداد واپس کرتا ہے۔
- `advance_clock` / `now_ns`: مانیوئل آگے بڑھائیں یا سمولیشن ٹائیم پڑھیں۔
- `chaos_stat`: کائونٹر اسنپ شاٹ واپس لیں۔
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: ان-فلائٹ سلاٹس کی تعداد، 4KB پیجز کی تعداد، جنریشن فلور اور کل ریکلیم شدہ پیجز کی تعداد۔
- `raw_wait_slot_cnt`: ابتدائی تیار ہونے کے انتظار کے سلاٹس کی تعداد؛ صفر کا مطلب ہے کہ کوئی سلاٹ لیک ہوا نہیں۔
- `tcp_pair` / `uds_pair`: جوڑے میں کنیکٹ شدہ سٹریم اینڈپوائنٹس بنائیں۔
- `set_direct_io`: بے بفر اوپن قبول کرنے کا انتخاب۔
- `take_wake_cnt` / `take_wake_record`: لوکل ویک ریکارڈ پڑھیں اور صفر کریں؛ دوسرا حالیہ بار کی `wake_from_core` کے ذریعے مالک تھریڈ پر رجسٹر شدہ سورس کور بھی واپس کرتا ہے۔
- `Clock` اِئمپلیمنٹ کرتا ہے: `now_ns` سمولیشن کلاک کو فارورڈ کرتا ہے۔
- `IoDriver` کی عملداری: `flush_submit` اسٹیجڈ قطار کو منتقل کرتا ہے، `submit_wait` صرف ایک مجازی اسٹیپ آگے بڑھاتا ہے اور `timeout` کو نظرانداز کرتا ہے، `reclaim_idle` فوری طور پر غیر فعال پیجز بحال کرتا ہے، `local_wake` اس لوپ کی طرف اشارہ کرنے والا ویک ہینڈل واپس دیتا ہے۔ موک حقیقی ٹھریڈز کو پارک نہیں کرتا: نیٹ ورک اور فائل حالت مالک ٹھریڈ کی ملکیت ہے، دو اسٹیپز کے درمیان کوئی خارجي ذریعہ آپریشن مکمل نہیں کر سکتا؛ دور ویک صرف مالک ٹھریڈ کو `unpark` کرتا ہے، حقیقی پارک کے بغیر مشاہدہ ممکن نہیں۔ حقیقی بلاکنگ حتمیاتی ٹوڑے گا اور Miri کی جانچ روکے گا، اس لیے انتظار کا مطلب کالر کو مکملی پول کرنا اور دوبارہ آگے بڑھانا ہوگا، کیرنل `submit_wait` کے بلاکنگ مطلب کے طور پر سمجھا نہیں جا سکتا۔
- ساتھ ہی `NetDriver`، `TcpDriver`، `UdpDriver`، `UdsDriver`، `SendFileDriver` اور `FsDriver` اِئمپلیمنٹ کرتا ہے، فائل اور سوکیٹ درخواستوں کو اسی ان-فلائٹ لسٹ میں قطار میں لگاتا ہے۔

### کوس کانفیگ اور کائونٹرز

`ChaosCfg` فیلز ریٹس کو بیان کرتا ہے، پیرسنٹیج فیلڈز `with_*` میٹھڈز کے ذریعے سیٹ کرنے پر 100 تک ٹرک ہوتے ہیں۔

- `seed`: قابلِِِ رینڈم اسٹریم کا بیج۔
- `reorder_pct`: کمپلیشن ری آرڈرنگ کا پیرسنٹیج۔
- `short_io_pct`: ٹرانسفر کو چھوٹا کرنے کا پیرسنٹیج۔
- `short_max_len`: شارٹ ٹرانسفر کی زیادہ سے زیادہ بائٹس۔
- `enobufs_pct`: منیجڈ بفر الائمیشن فیلیجر کا پیرسنٹیج۔
- `zc_notif_delay_max`: زیرو کاپی نوٹیفیکیشن سے پہلے زیادہ سے زیادہ تاخیر کے بیٹس کی تعداد؛ قسم کی ضمانت ہے کہ یہ صفر نہیں ہوگا۔
- `stale_cqe_pct`: تاخیری کمپلیشنز چھوڑنے کا پیرسنٹیج۔
- `reclaim_every_tick`: ہر کتنے ٹکس پر آئیڈل پیجز ریکلیم کریں، صفر بند ہوتا ہے۔
- `new`: کائنت کانفیگ، کوئی فیلز انجیکشن نہیں؛ `Default` `new(0)` کے برابر ہے۔
- `stress`: ہائی انٹینسیٹی کانفیگ، ری آرڈرنگ 40%، شارٹ ٹرانسفر 35%، شارٹ ٹرانسفر لیمٹ 64 بائٹس، ایکسوزیشن 15%، نوٹیفیکیشن ڈلی 3 ٹکس، تاخیری 30%، ہر 16 ٹکس پر ریکلیم۔
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ایک ایک کر کے متعلقہ فیلڈ کو اوور رائیڈ کریں۔

`ChaosStat` کاؤنٹرز محفوظ کرتا ہے: `submit_cnt` جمع شدگان، `complete_cnt` مکمل شدگان، `reorder_cnt` بے ترتیب شدگان، `short_io_cnt` مختصر ٹرانسفر، `enobufs_cnt` ڈھلائی شمار (پول ڈھلائی اور انجیکٹڈ ڈھلائی دونوں گنتی میں آتے ہیں)، `zc_more_cnt` `MORE` کے ساتھ ابتدائی مکملیاں، `zc_notif_cnt` ناتیفکیشن مکملیاں، `cancel_cnt` درمیان میں خارج کردہ ٹاسک، `orphan_drop_cnt` خارج کردہ یتیم سلاٹس (مکملی پر خارج یتیم سلاٹس اور کسی بھی ٹھریڈ کی تحلیل پر خارج غیر اپناے اینڈ پوائنٹس دونوں گنتی میں آتے ہیں)، `stale_cqe_injected_cnt` انجیکٹڈ تاخیر پذیر مکملیاں، `stale_cqe_ignored_cnt` خارج کردہ تاخیر پذیر مکملیاں، `reclaim_page_cnt` بحال کردہ پیجز۔

`is_enobufs` فیصلہ کرتا ہے کہ خرابی انجیکٹڈ ڈھلائی ہے یا نہیں: `OutOfMemory` کے طور پر درجہ بند، اور سسٹم کوڈ انجیکشن مارکر `105` کے برابر۔ خرابی ویلیو میں زیرو ایلوکیشن، پول ڈھلائی اور انجیکٹڈ ڈھلائی ایک ہی خرابی واپس کرتی ہیں۔

### ٹوپولوجی

`MockTopo` 2 نان-انسائیجیو میموری ایکسیس نوڈس کی سمولیشن کرتا ہے، ہر نوڈ میں 2 پرفارمنس کورز اور 2 ایفیشینسی کورز ہیں، ہر پرفارمنس کور کے 2 ہائپر تھریڈ برادرز ہیں، کل 12 لوگیکل پروسیسرز۔

- `new` / `with_cpu_li` / `Default`: ڈیفالٹ لی آؤٹ بنائیں، یا کالر کے دیے گئے پروسیسر لسٹ کے مطابق بنائیں۔
- `reset_pin`: موجودہ تھریڈ کا پِن ریکارڈ صاف کریں۔
- `Topology`: `probe` فکسڈ لی آؤٹ واپس کرتا ہے، `allowed_cpu_li` پروسیسر لسٹ دیتا ہے، `pin_current` موجودہ پروسیسر ریکارڈ کرتا ہے، `pin_verify` ریکارڈ کو تصدیق کرتا ہے۔

### ویک

`MockWake` کراس تھریڈ ویک ہینڈل ہے، `RemoteWake` اِئمپلیمنٹ کرتا ہے۔

- `wake` / `wake_from_core`: مالک تھریڈ پر کائونٹر جمع کرتے ہیں، `wake_from_core` سورس کور بھی ریکارڈ کرتا ہے؛ دوسرے تھریڈ پر دونوں صرف `Thread::unpark` کال کرتے ہیں، رجسٹریشن ٹیبل تبدیل نہیں کرتے۔
- ڈرائیو تباہ ہونے کے بعد آنے والی ویک رجسٹریشن آئٹم دوبارہ نہیں بناتی، تھریڈ لوکل رجسٹریشن ٹیبل نہیں ٹنگے گی۔
- `MockDriver::take_wake_record` کائونٹرز اور حالیہ سورس کور پڑھ کر صفر کرتا ہے؛ `take_wake_cnt` صرف کائونٹر واپس کرتا ہے، اسی طرح ریکارڈ کو صفر کرتا ہے۔

### کلاک

`MockClock` آس اے ٹائیم نہیں پڑھنے والا مونوٹونک کلاک ہے۔

- `new`: صفر پر رُک گیا۔
- `now_ns` / `tick_cnt`: موجودہ نینو سیکنڈز اور چلے گئے اسٹیپس کی تعداد۔
- `advance` / `advance_ns`: ٹائم انٹروول یا نینو سیکنڈز کے ذریعے آگے بڑھائیں، سیچریڈ ایڈیشن۔
- `step_tick`: دی گئی نینو سیکنڈز آگے بڑھائیں اور اسٹیپ کائونٹر ایک اضافہ کریں۔
- `Clock::now_ns`: اسی نام کا متعلقہ میٹھڈ، اسی ریڈنگ کو فارورڈ کرتا ہے۔

### فائل سسٹم

`MockFs` `FsDriver` کے پیچھے خالص میموری اِئمپلیمیشن ہے: رٹ ڈائری `/` ہے، راستے `/` اور `\` پر کٹ کر `.` اور `..` حل کیے جاتے ہیں، ہر کھلی فائل کے لیے ایک ہینڈل ہوتا ہے، ڈائری لسٹنگ نام کے لحاظ سے ترتیب دی جاتی ہے۔ `MockFile` نمبر شدہ ہینڈل ہے، `Debug` اِئمپلیمنٹ کرتا ہے۔

- کھولتے وقت `direct`، `create`، `create_new` اور `truncate` کی جانچ کی جاتی ہے؛ والد پاتھ لازماً ایک ڈائریکٹری ہونی چاہیے، منفرد تخلیق کے دوران کسی مشغول نام (بشمول بے تعلق سیمبولک لنک) سے ٹکراؤ پر `AlreadyExists` واپس کیا جاتا ہے، اور آخری حصے کے لنک کو فالو نہیں کیا جاتا۔
- صرف الحاقی طریقے سے کھولنے پر بھی تحریری اجازت حاصل ہو جاتی ہے، اور تحریر ہمیشہ فائل کے آخر میں ہوتی ہے؛ نئی فائل کے لیے کال کرنے والے کے فراہم کردہ اجازتی بٹس استعمال ہوتے ہیں، میزبان umask لاگو نہیں ہوتا، اور دوبارہ کھولنے سے موجودہ اجازتیں تبدیل نہیں ہوتیں۔
- پڑھنے اور لکھنے کی اجازت کھولنے کے وقت مقررہ موڈ کے مطابق چیک کی جاتی ہے؛ الحاقی تحریر فائل کے آخر میں ہوتی ہے؛ غیر خالی تحریر فائل کو صفر سے توسیع دیتی ہے؛ خالی تحریر صفر واپس کرتی ہے، جبکہ طول اور ٹائم اسٹیمپ تبدیل نہیں ہوتے؛ `file_alloc` صرف گنجائش محفوظ کرتا ہے؛ `file_set_len` طول تبدیل کرتا ہے؛ ایڈریس اسپیس سے تجاوز کرنے والا طول مسترد کر دیا جاتا ہے، اور گنجائش محفوظ کرنے میں ناکامی پر میموری کی کمی واپس کی جاتی ہے۔
- رجسٹر کردہ خام ہینڈل اپنی رجسٹریشن کے وقت کے کھلنے کے موڈ اور inode کی بقا برقرار رکھتا ہے، اسے صرف ایک بار سنبھالا جا سکتا ہے، اور سنبھالنے کے بعد بند کرنے پر اصل حوالہ آزاد ہو جاتا ہے۔
- ڈائری آپریٹیشنز تخلیق، ریکروسیو تخلیق، فائل ڈیلیشن، خالی ڈائری ڈیلیشن، رینیم، ڈائری سینک اور لسٹنگ کو کور کرتی ہیں؛ رٹ ڈائری کو ڈیلیٹ یا رینیم نہیں کیا جا سکتا، رینیمنگ ڈائری کو اپنی ہی سبسٹری میں نہیں ڈال سکتا۔
- راستہ درست UTF-8 نہیں، رینج ایڈریس اسپیس سے باہر، ڈائری غیر خالی وغیرہ کی صورتوں کو متعلقہ `io::ErrorKind` پر ایمپ کی جاتی ہیں۔

`FsDriver` کا متعلقہ ٹائپ `File` ہے `MockFile`، طریقے شامل ہیں `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، اور `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`۔

`SendFileDriver` کا `send_file_raw` سمولیشن فائل سے مقررہ رینج پڑھ کر سٹریم اینڈپوائنٹ پر لکھتا ہے، حقیقی بائٹس کی تعداد واپس کرتا ہے۔

### بفر پول اور سوکیٹس

`MockBufPool` `NetDriver::buf_pool_new` کے ذریعے بنایا جاتا ہے، مقررہ تعداد میں زیرو اِنیشنلائزڈ چانکس محفوظ رکھتا ہے۔

- `total_cap` / `buf_len` / `free_cnt`: کل چانکس، فی چانک بائٹس اور موجودہ فری تعداد۔
- بلاک حاصل کرنے کی ناکامی `ENOBUFS` رپورٹ کرتی ہے، انجیکٹڈ ڈھلائی بھی اسی خرابی تک پہنچتی ہے؛ `buf_acquire` اور ہر منیجڈ ریسیو راستہ ایک ہی انجیکشن کاؤنٹر شیئر کرتے ہیں، اس لیے UDP منیجڈ ریسیو کا پول ڈھلائی موک میں بھی قابلِ مشاہدہ ہے۔
- `MockManagedBuf` کرایے پر دیا گیا چانک ہے: `as_slice` اِنیشنلائزڈ پری فکس دیتا ہے، `cap` پوری چانک کیپاکیٹی دیتا ہے، `Deref`، `AsRef`، `Debug`، `IoBuf`، `IoBufMut` اور `SetLen` اِئمپلیمنٹ کرتا ہے؛ ڈیسٹرکشن پر چانک کو پول کو واپس دیتا ہے۔

`MockSock` ڈرائیپر پر رجسٹرڈ سوکٹ ہینڈل ہے۔ `MockUnboundSock` ڈرائیپر کھولتا ہے مگر ایونٹ لوپ کو ابھی نہیں دیا ہوا ہینڈل ہے؛ `sock_adopt` ڈرائیپر اور مالک ٹھریڈ کی تصدیق کرتا ہے، بیرونی ہینڈل کے لیے `Unsupported` رپورٹ ہوتا ہے؛ قبول کیے گئے مگر اپناے گئے ہینڈلز خواہ اس ٹھریڈ ہو یا کسی اور ٹھریڈ میں تحلیل، اینڈ پوائنٹ نمبر کو ڈرائیپر کی شیئرڈ ریلیز قطار میں لکھتے ہیں، ڈرائیپر اگلے اسٹیپ میں خارج کرتا ہے، جو `UnboundSock` کے `Send` اور لائنر مالکانہ عقدے کے مطابق ہے۔

`NetDriver` کے میٹھڈز `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new` اور `sock_close` ہیں، دونوں اسٹانڈرڈ لائبریری سوکیٹس سے تحویل کے میٹھڈز `Unsupported` واپس کرتے ہیں۔

`TcpDriver`، `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` اور `tcp_shutdown` کو اوور رائٹ کرتا ہے؛ `tcp_connect_with` پہلے کنکشن قائم کرتا ہے اور پھر بفر بھیجتا ہے۔ وائلڈ کارڈ لسننگ کے ذریعے قبول شدہ کنکشنز میں کلائنٹ کے ڈائل کرنے کا مقصد مقامی پتے کے طور پر استعمال ہوتا ہے، اور عارضی پورٹس ختم ہونے پر بائنڈنگ `AddrInUse` رپورٹ کرتی ہے۔ `listen` بلائے بغیر اسٹریم سوکٹ پر accept انجام دینے پر `InvalidInput` کے ساتھ مکمل ہوتا ہے۔

`UdpDriver`، `udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`، `set_ttl`، `dont_frag_ok`، `udp_recv_from`، `udp_recv_connected`، `udp_recv_meta_from`، `udp_recv_batch`، `udp_send_to`، `udp_send_connected`، `udp_send_batch` اور `udp_send_gso` کو اوور رائٹ کرتا ہے؛ اس کے علاوہ غیر بلاکنگ `try_recv_from`، `try_recv_connected`، `try_send_to`، `try_send_connected`، `try_recv_batch`، `try_send_batch` اور `try_send_gso` بھی موجود ہیں۔ `udp_recv_meta_from` اور بچ کر وصولی کے راستے ایک ہی میٹا ڈیٹا رپورٹ کرتے ہیں: `len` وصولی بفر کی گنجائش سے زیادہ نہیں ہوتا، `truncated` علامت لگاتا ہے کہ ڈیٹا گرام کو تراش دیا گیا، جبکہ سیگمنٹ سائز اور ECN بٹس جوں کے توں محفوظ رہتے ہیں؛ ڈیفالٹ `udp_recv_managed_from`، `buf_acquire` کے ذریعے بلاکس حاصل کرتا ہے اور دیگر منیجڈ بلاکس کے ساتھ ختم ہونے والی انجیکشن شیئر کرتا ہے۔ ڈیفالٹ سیگمنٹ لوڈ 1472 بائٹس ہے، ڈیٹا گرامز کے لیے وقتی پورٹس 50000 سے مختص کی جاتی ہیں؛ ختم ہونے پر بائنڈنگ `AddrInUse` رپورٹ کرتی ہے۔

`UdsDriver` میں `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` اور `uds_shutdown` شامل ہیں؛ پاتھ لسٹننگ ٹیبل یقینی بناتا ہے کہ اسی پاتھ کو صرف ایک بار بائنڈ کیا جا سکتا ہے، لوکل ایڈریس نان-سپیفائیڈ ایڈریس سے ظاہر ہوتا ہے۔

### انپنڈڈ کیوس سمولیشن

- `ExtChaosCfg` اور `ExtChaosStat`: بالترتیب ڈائریکٹری وچ مانیٹرنگ اوورفلو (`watch_overflow_pct`)، ترتیب کے برخلاف (`watch_reorder_pct`)، بائٹ لوک کانفلکٹ (`lock_conflict_pct`)، UDS ہینڈل کوٹا کی حد (`handle_quota_cap`) اور کنٹرول میسج ٹرنکیشن (`cmsg_trunc_pct`) انجیکٹ کرتے ہیں۔
- کوریج کنٹریکٹ: `WatchDriver`، `MountWatchDriver`، `FsExtDriver` (اینوڈ، ہارڈ لنک، سافٹ لنک، رینج لوک، ٹائم اسٹیمپ اور ویکٹر ریڈ/رائیٹ)، `FsBulkDirDriver`، `NetExtDriver`، `UdsHandlePassDriver`، `ShmDriver`، `ProcSpawnDriver` اور `TtyDriver`، سب ہی سنگل کور بغیر سسٹم کال کے برقرار رکھتے ہیں اور Miri کی سخت جانچ کے مطابق ڈھالے گئے ہیں۔
- متعلقہ ہینڈلز: `MockDirWatch`، `MockMountWatch`، `MockShm`، `MockSignal`، `MockRawGuard`؛ `MockDriver::proc_record` اس PID کا `MockSpawnRecord` واپس کرتا ہے، جس میں پروگرام، پیرامیٹرز، ماحول، ورکنگ ڈائریکٹری، ورثے میں ملے ہینڈلز، بھیجے گئے سگنلز اور معطلی کی حالت ریکارڈ ہوتی ہے۔

## کارکردگی کا جائزہ تفصیل

${ ./bench/detail.md }
