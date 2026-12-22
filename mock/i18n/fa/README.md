# hio_mock

پشتیبان قطعی (deterministic) chaos در hio که برای حلقه رویداد تک‌هسته‌ای، تزریق خرابی قابل بازتولید، فایل‌سیستم و شبکه کاملاً درون‌حافظه‌ای و ساعت دستی‌جوشده ارائه می‌کند. ثبت، تکمیل، لغو و بازیابی عملیات تکمیل‌نهاد را در یک حلقه آزمایشی واحد جای می‌دهد تا مسیرهای کپی صفر، اجاره بافر و بازیابی صفحه بدون نیاز به kernel واقعی به‌تکرار تأیید شوند.

## ارزیابی عملکرد

${ ./bench.md }

## ویژگی‌های اصلی

- تزریق خطای تک‌مرکزی: تمام عملیات روی درایور همان یک ریسه صف می‌شوند و بر اساس دانه، تکمیل خارج از ترتیب، انتقال کوتاه، تخلیهٔ بافر مدیریت‌شده و تکمیل دیرهنگام تزریق می‌شود.
- جدول اسلات صفحه‌ای: `PagedSlab` با صفحه‌های 4KB، ۶۴ اسلات در حال اجرا را نگه می‌دارد؛ صفحه‌های کاملاً خالی بر اساس آستانهٔ میانگین متحرک نمایی، در بازیابی دوره‌ای یا دستی آزاد می‌شوند؛ بازیابی `gen_floor` را بالا می‌برد تا تکمیل‌های دیرهنگام به اسلات‌های بازاستفاده‌شده برخورد نکنند.
- کپی صفر دو مرحله‌ای: `tcp_send_zc` ابتدا تکمیلی با `MORE` دریافت می‌کند در حالی که بافر هنوز در اختیار kernel است؛ سپس `NOTIF` وظیفه را بیدار و همان بلاک را برمی‌گرداند. هنگام حذف وظیفه، توکن `hio_slab::RawGuard` مالکیت را در اسلات نگه می‌دارد و فقط با رسیدن اعلان آزاد می‌شود.
- هم‌راستایی قابلیت‌ها: `cap()` فقط قابلیت‌های پیاده‌سازی واقعی را اعلام می‌کند؛ شبکه درون‌حافظه‌ای هیچ توصیف‌کننده TLS درون‌هسته‌ای ندارد، لذا `ktls` نادرست (false) است.
- پشتیبان صرفاً حافظه‌ای: `MockFs` درخت دایرکتوری و محتوای فایل‌ها را ذخیره می‌کند و `MockNet` نقاط انتهایی جریان را با حلقهٔ بایتی به هم متصل می‌نماید. دیتاگرام‌ها ارسال و دریافت دسته‌ای، تخلیهٔ مرحله‌ای، ارسال و دریافت پس از اتصال (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`)، TTL و بیت‌های اطلاعیهٔ صریح ازدحام را پشتیبانی می‌کنند.
- تزریق سیگنال در حافظه: `SignalState` با فهرستِ آزادِ اسلات‌ها، پایشِ `MockSignal` را مدیریت می‌کند؛ `inject_signal` و `inject_signal_err` بر اساس نقشه‌ی بیتیِ سیگنال، تحویل و خطا را لاتچ‌گذاری و ارسال می‌کنند؛ در فاصله‌ی `await`های متوالی رویدادی گم نمی‌شود و نیازی به فراخوانِ سیستمی یا دستورِ اتمیک نیست.
- ساعت دستی: `MockClock` زمان سیستم‌عامل را نمی‌خواند؛ حلقهٔ آزمون آن را گام‌به‌گام پیش می‌برد و درایور در هر گام دقیقاً یک میلی‌ثانیه جلو می‌رود.
- دانه قابل بازتولید: همان دانهٔ `ChaosCfg` همان دنبالهٔ خطا را تولید می‌کند؛ تغییرات شمارنده‌ها و اسلات‌ها/صفحه‌ها را می‌توان گام‌به‌گام مقایسه کرد.

## چیدمان فایل‌ها

| فایل                     | محتوا                                                                        |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | صادرات ماژول؛ رابط‌های عمومی همگی از ریشهٔ بسته وارد می‌شوند.                |
| `src/chaos.rs`           | `ChaosCfg`، `ChaosStat`، `is_enobufs` و جریان تصادفی.                              |
| `src/clock.rs`           | `MockClock` و ثابت نانوثانیه در هر میلی‌ثانیه.                               |
| `src/wake.rs`            | `MockWake`، ثبت بیدارسازی محلی ریسه و شمارهٔ درایور.                         |
| `src/signal.rs`          | `SignalState`، `MockSignal` و فهرستِ آزادِ اسلات‌های سیگنال.                                |
| `src/topo.rs`            | `MockTopo` و چیدمان ثابت ۱۲ پردازنده.                                        |
| `src/fs/`                | درخت دایرکتوری صرفاً حافظه‌ای `MockFs` و دستگیرهٔ `MockFile`.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | پیاده‌سازی حافظه‌ای `FsExtDriver` و `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`، `MockBufPool`، `MockManagedBuf`، `MockSock` و `MockUnboundSock`.  |
| `src/net_ext.rs`         | تنظیم دقیق، کاوش و دیتاگرام‌های هش‌شدهٔ `NetExtDriver`.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | شبیه‌سازی `ProcSpawnDriver`، `ShmDriver` و `TtyDriver`، همراه با `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | شبیه‌سازی `MountWatchDriver`، `WatchDriver` و `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`، `ExtChaosStat` و شمارنده‌های تزریق خطای گسترده.                            |
| `src/driver/`            | `MockDriver`، `MockPlatform`، صف عملیات و انواع وظایف ناهمگام.                        |
| `examples/mock_chaos.rs` | نمایش کامل: توپولوژی، کپی صفر، لغو، فایل‌ها، بافر قرضی، بازیابی صفحه و ساعت. |

## استفاده و رابط

```rust
//! رانندگی پشتیبان chaos قطعی در یک thread واحد: شناسایی توپولوژی شبیه‌سازی‌شده، ارسال کپی صفر دو مرحله‌ای،
//! لغو future در حالی که kernel هنوز بافر را نگه داشته، هدایت پهن‌بندی‌ای فایل شبیه‌سازی‌شده به سوکت شبیه‌سازی‌شده،
//! اجاره بافر دریافت تحت‌مدیریت و انقباض صفحه اسلات 4KB.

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

/// بذر جریان خرابی قابل بازتولید.
const SEED: u64 = 0x5eed_cafe;
/// بار نمایش کپی صفر.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// بار نوشتن در فایل شبیه‌سازی‌شده.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// بار هدایت‌شده به دریافت تحت‌مدیریت.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// تعداد نانو‌ثانیه معادل یک میلی‌ثانیه شبیه‌سازی‌شده.
const NS_PER_MS: u64 = 1_000_000;
/// تعداد اسلات‌های ثبت‌شده در نمایش انقباض صفحه، بیش از دو صفحه 4KB.
const BURST_CNT: usize = 130;

/// نظارت (polling) بر `fut` در میان گام‌های حلقه تا تکمیل.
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

/// نمایش توپولوژی 12 CPU و دو گره و یک بارگذاری هسته.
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

/// اجرای ارسال کپی صفر دو مرحله‌ای و بازگرداندن همان بلاک بافر.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // مرحله اول: kernel `MORE` را تحویل می‌دهد و بافر را نگه می‌دارد.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // مرحله دوم: `NOTIF` future را بیدار و همان بلاک بافر را برمی‌گرداند.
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

/// حذف future کپی صفر در حالی که kernel هنوز بافر را نگه داشته.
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

  // future از بین رفته، اما اسلات هنوز بافر را در اختیار دارد.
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

/// نوشتن در فایل شبیه‌سازی‌شده، رزرو فضا و هدایت پهن‌بندی‌ای آن به سوکت شبیه‌سازی‌شده.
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

/// اجاره بافر دریافت تحت‌مدیریت و تحمل تخلیه تزریق‌شده.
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

/// پر کردن چندین صفحه اسلات و بازگرداندن صفحات آزاد به تخصیص‌دهنده.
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
  // انتظار برای رسیدن تکمیل تأخیری صفحات بازیابی‌شده و حذف آن.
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

/// خواندن دو ساعت و جلو بردن دستی زمان درایور.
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

/// نمایش شمارنده‌های جمع‌آوری‌شده توسط موتور chaos.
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

نمونهٔ کامل و قابل اجرا را در [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) ببینید.

## رابط

### درایور و پلتفرم

`MockPlatform` رابط `Platform` را پیاده‌سازی می‌کند: `probe_topo` یک `MockTopo` برمی‌گرداند، `new_driver` درایور و دستگیرهٔ بیدارسازی را برمی‌گرداند؛ انواع وابستهٔ `Topo`، `Wake` و `Driver` به ترتیب `MockTopo`، `MockWake` و `MockDriver` هستند.

`MockDriver` وضعیت کل حلقهٔ آزمون را نگه می‌دارد و تنها در همان ریسه‌ای که ساخته شده قابل استفاده است.

- `new` / `with_chaos`: درایوِرِ آرامی را مطابق با `DriverCfg` ایجاد می‌کند، یا پیکربندی آشوبِ صریح را نیز همراه آن می‌آورد؛ هر دو `Rc<Self>` و `MockWake` را برمی‌گردانند. هندسهٔ نامعتبر `DriverCfg` پیش از ثبت هرگونه وضعیت درایوِر با `InvalidInput` رد می‌شود.
- `tick`: صف موقت را به لیست در حال اجرا منتقل می‌کند و یک گام پیش می‌رود و تعداد عملیات تکمیل‌شده در این گام را برمی‌گرداند.
- `advance_clock` / `now_ns`: پیشبرد دستی یا خواندن زمان شبیه‌سازی‌شده.
- `chaos_stat`: گرفتن عکس فوری از شمارنده‌ها.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: تعداد اسلات‌های در حال اجرا، تعداد صفحه‌های 4KB، نقطهٔ شروع نسل و تعداد تجمعی صفحه‌های بازیابی‌شده.
- `raw_wait_slot_cnt`: تعداد اسلات‌های خامِ آمادهٔ انتظار؛ مقدار صفر یعنی هیچ اسلاتی نشت نکرده است.
- `tcp_pair` / `uds_pair`: ایجاد یک جفت نقطهٔ پایانی جریان متصل.
- `set_direct_io`: انتخاب پذیرفتن باز کردن بدون بافر.
- `take_wake_cnt` / `take_wake_record`: خواندن و صفر کردن ثبت بیدارسازی محلی؛ دومی همچنین هستهٔ مبدأ را برمی‌گرداند که آخرین بار در ریسهٔ مالک از طریق `wake_from_core` ثبت شده است.
- پیاده‌سازی `Clock`: `now_ns` به ساعت شبیه‌سازی‌شده ارجاع داده می‌شود.
- پیاده‌سازی `IoDriver`: `flush_submit` صف موقت را جابه‌جا می‌کند، `submit_wait` فقط یک گام مجازی را جلو می‌برد و `timeout` را نادیده می‌گیرد، `reclaim_idle` بلافاصله صفحات آلوگد را بازیابی می‌کند و `local_wake` دستگیره بیدارکننده‌ای اشاره‌کننده به همین حلقه را برمی‌گرداند. mock از thread واقعی park نمی‌کند: وضعیت شبکه و فایل هر دو متعلق به thread مالک است و میان دو گام هیچ منبع خارجی برای تکمیل عملیات وجود ندارد؛ بیدار شدن دور فقط thread مالک را `unpark` می‌کند و برای مشاهده باید park واقعی انجام شود. مسدودسازی واقعی همچنین قطعی‌سازی را خراب کرده و Miri را از بررسی محروم می‌کند؛ بنابراین معنای انتظار باید توسط فراخوان با نظارت بر تکمیل و دوباره جلو بردن انجام شود، نه به‌شکلی که معنای مسدودکننده `submit_wait` kernel باشد.
- همزمان `NetDriver`، `TcpDriver`، `UdpDriver`، `UdsDriver`، `SendFileDriver` و `FsDriver` را پیاده‌سازی می‌کند و درخواست‌های فایل و سوکت را در همان لیست در حال اجرا صف می‌کند.

### پیکربندی آشوب و شمارش

`ChaosCfg` نرخ خطا را توصیف می‌کند؛ فیلدهای درصدی هنگام تنظیم از طریق متدهای `with_*` در ۱۰۰ بریده می‌شوند.

- `seed`: دانهٔ جریان تصادفی قابل بازتولید.
- `reorder_pct`: درصد تکمیل خارج از ترتیب.
- `short_io_pct`: درصد انتقال‌های بریده‌شده.
- `short_max_len`: حداکثر تعداد بایت برای انتقال کوتاه.
- `enobufs_pct`: درصد شکست تخصیص بافر مدیریت‌شده.
- `zc_notif_delay_max`: بیشینهٔ تعداد گام‌های تأخیر پیش از اطلاعیهٔ انتقال بدون کپی؛ تضمین نوعی می‌کند که مقدار صفر نیست.
- `stale_cqe_pct`: درصد باقی‌ماندن تکمیل‌های دیرهنگام.
- `reclaim_every_tick`: هر چند تیک یک‌بار صفحه‌های بی‌کار بازیابی شوند؛ صفر یعنی غیرفعال.
- `new`: پیکربندی آرام بدون تزریق خطا؛ `Default` معادل `new(0)` است.
- `stress`: پیکربندی فشار بالا، خارج از ترتیب ۴۰٪، انتقال کوتاه ۳۵٪، حداکثر طول انتقال کوتاه ۶۴ بایت، تخلیه ۱۵٪، تأخیر اعلان ۳ تیک، دیرهنگام ۳۰٪، بازیابی هر ۱۶ تیک.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: بازنویسی آیتم‌به‌آیتم فیلدهای متناظر.

`ChaosStat` شمارنده‌ها را ذخیره می‌کند: `submit_cnt` تعداد ثبت، `complete_cnt` تعداد تکمیل، `reorder_cnt` تعداد بی‌نظمی، `short_io_cnt` تعداد انتقال کوتاه، `enobufs_cnt` تعداد تخلیه (هم تخلیه استخر و هم تخلیه تزریق‌شده محاسبه می‌شود)، `zc_more_cnt` تعداد تکمیل اولیه با `MORE`، `zc_notif_cnt` تعداد تکمیل اعلان، `cancel_cnt` تعداد وظایف در حال اجرا که حذف شده‌اند، `orphan_drop_cnt` تعداد اسلات‌های یتیم آزادشده (هم اسلات‌های یتیم آزادشده هنگام تکمیل و هم نقاط انتهایی فرزندگیری‌نشده آزادشده هنگام destructor هر thread محاسبه می‌شود)، `stale_cqe_injected_cnt` تعداد تکمیل‌های تأخیری تزریق‌شده، `stale_cqe_ignored_cnt` تعداد تکمیل‌های تأخیری حذف‌شده، `reclaim_page_cnt` تعداد صفحات بازیابی‌شده.

`is_enobufs` تعیین می‌کند آیا خطا یک تخلیه تزریق‌شده است: طبقه‌بندی `OutOfMemory` و کد سیستم برابر با علامت تزریق `105`. مقدار خطا بدون تخصیص صفر است؛ تخلیه استخر و تخلیه تزریق‌شده هر دو همان خطا را برمی‌گردانند.

### توپولوژی

`MockTopo` دو گره دسترسی نامتقارن به حافظه را شبیه‌سازی می‌کند؛ هر گره دارای ۲ هستهٔ عملکردی و ۲ هستهٔ کارایی است؛ هر هستهٔ عملکردی ۲ خواهر هایپرتردینگ دارد؛ در مجموع ۱۲ پردازندهٔ منطقی.

- `new` / `with_cpu_li` / `Default`: ساختن چیدمان پیش‌فرض، یا ساختن بر اساس فهرست پردازنده‌هایی که فراخوان ارائه می‌دهد.
- `reset_pin`: پاک کردن ثبت تثبیت هستهٔ ریسهٔ جاری.
- `Topology`: `probe` چیدمان ثابت را برمی‌گرداند، `allowed_cpu_li` فهرست پردازنده‌ها را می‌دهد، `pin_current` پردازندهٔ جاری را ثبت می‌کند، و `pin_verify` ثبت را بررسی می‌کند.

### بیدارسازی

`MockWake` دستگیرهٔ بیدارسازی میان‌ریسه‌ای است و `RemoteWake` را پیاده‌سازی می‌کند.

- `wake` / `wake_from_core`: روی ریسهٔ مالک شمارنده را افزایش می‌دهند، و `wake_from_core` همچنین هستهٔ مبدأ را ثبت می‌کند؛ روی ریسه‌های دیگر هر دو تنها `Thread::unpark` را فراخوانی می‌کنند و جدول ثبت را تغییر نمی‌دهند.
- بیدارسازی‌هایی که پس از تخریب درایور می‌رسند اقلام ثبت‌شده را بازسازی نمی‌کنند و جدول ثبت محلی ریسه باقی نمی‌ماند.
- `MockDriver::take_wake_record` شمارنده و آخرین هستهٔ مبدأ را می‌خواند و صفر می‌کند؛ `take_wake_cnt` فقط شمارنده را برمی‌گرداند و همان رکورد را نیز صفر می‌کند.

### ساعت

`MockClock` یک ساعت یکنواست که زمان سیستم‌عامل را نمی‌خواند.

- `new`: در لحظهٔ صفر متوقف است.
- `now_ns` / `tick_cnt`: نانوثانیهٔ جاری و تعداد گام‌های اجراشده.
- `advance` / `advance_ns`: پیشبرد بر اساس بازهٔ زمانی یا تعداد نانوثانیه، با جمع اشباعی.
- `step_tick`: پیشبرد به اندازهٔ نانوثانیه‌های داده‌شده و افزودن یک به تعداد گام‌ها.
- `Clock::now_ns`: هم‌نام با متد ذاتی، و به همان خوانش ارجاع داده می‌شود.

### سیستم فایل

`MockFs` پیاده‌سازی تماماً در حافظهٔ پشت `FsDriver` است: ریشه `/` است، مسیرها بر اساس `/` و `\` تجزیه شده و `.` و `..` را حل می‌کنند، هر فایل بازشده یک دستگیره دارد، و فهرست پوشه بر اساس نام مرتب می‌شود. `MockFile` دستگیره‌ای شماره‌دار است که `Debug` را پیاده‌سازی می‌کند.

- هنگام باز کردن، `direct`، `create`، `create_new` و `truncate` بررسی می‌شوند؛ مسیر والد باید دایرکتوری باشد. در ایجاد انحصاری، برخورد با نامی اشغال‌شده (از جملهٔ لینک نمادین آویزان) `AlreadyExists` برمی‌گرداند و از دنبال‌کردن لینکِ بخش پایانی پرهیز می‌شود.
- باز کردن فقط در حالت الحاق، دسترسی نوشتن را هم می‌دهد و نوشتن همواره در انتهای فایل انجام می‌شود؛ فایلِ نو با بیت‌های دسترسی ارسالی از سوی فراخواننده ساخته می‌شود و `umask` میزبان اعمال نمی‌شود؛ باز کردن مجدد، دسترسی‌های موجود را تغییر نمی‌دهد.
- خواندن و نوشتن بر اساس حالتِ زمان باز کردن کنترل می‌شوند؛ نوشتن الحاقی در انتهای فایل انجام می‌شود؛ نوشتنِ غیرخالی فایل را با صفر گسترش می‌دهد؛ نوشتن خالی صفر برمی‌گرداند و طول و مهرِ زمانی دست‌نخورده می‌مانند؛ `file_alloc` صرفاً ظرفیت را رزرو می‌کند؛ `file_set_len` طول را تنظیم می‌کند؛ طول‌های فراتر از فضای آدرس‌دهی رد می‌شوند و شکست رزرو با خطای کمبود حافظه گزارش می‌شود.
- دستگیره‌های خامِ ثبت‌شده، حالتِ باز کردن و زنده‌بودن `inode` را در زمان ثبت حفظ می‌کنند، تنها یک‌بار قابل تحویل‌گیری‌اند و بستن پس از تحویل‌گیری، ارجاعِ قبلی را آزاد می‌کند.
- عملیات پوشه شامل ایجاد، ایجاد بازگشتی، حذف فایل، حذف پوشهٔ خالی، تغییر نام، همگام‌سازی پوشه و فهرست‌کردن است؛ پوشهٔ ریشه را نمی‌توان حذف یا تغییر نام داد، و تغییر نام نمی‌تواند پوشه‌ای را به زیردرخت خودش منتقل کند.
- مواردی مانند نامعتبر بودن مسیر به‌عنوان UTF-8، سرریز بازه از فضای آدرس، و خالی نبودن پوشه به `io::ErrorKind` متناظر نگاشت می‌شوند.

نوع مرتبط `File` در `FsDriver`، `MockFile` است؛ روش‌ها شامل `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close` و همچنین `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir` هستند.

`send_file_raw` در `SendFileDriver` بازهٔ مشخصی را از فایل شبیه‌سازی‌شده می‌خواند و در نقطهٔ پایانی جریان می‌نویسد و تعداد بایت‌های واقعی را برمی‌گرداند.

### استخر بافر و سوکت

`MockBufPool` توسط `NetDriver::buf_pool_new` ساخته می‌شود و تعداد ثابتی بلوک صفرمقدار اولیه را نگه می‌دارد.

- `total_cap` / `buf_len` / `free_cnt`: تعداد کل بلوک‌ها، تعداد بایت هر بلوک و تعداد آزاد جاری.
- شکست در دریافت بلاک، `ENOBUFS` گزارش می‌کند و تخلیه تزریق‌شده نیز به همان خطا منجر می‌شود؛ `buf_acquire` و تمام مسیرهای دریافت تحت‌مدیریت از یک شمارنده تزریق مشترک بهره می‌برند، لذا تخلیه استخر در دریافت تحت‌مدیریت UDP در mock نیز قابل مشاهده است.
- `MockManagedBuf` بلوکی قرض‌داده‌شده است: `as_slice` پیشوند مقدار اولیه‌شده را می‌دهد، `cap` ظرفیت کل بلوک را می‌دهد، و `Deref`، `AsRef`، `Debug`، `IoBuf`، `IoBufMut` و `SetLen` را پیاده‌سازی می‌کند؛ هنگام تخریب بلوک را به استخر برمی‌گرداند.

`MockSock` دستگیره سوکتی است که در درایور ثبت شده. `MockUnboundSock` دستگیره‌ای است که درایور آن را باز کرده اما هنوز به حلقه رویداد ندهانده؛ `sock_adopt` درایور و thread مالک را هم‌سنجی می‌کند و دستگیره بیگانه `Unsupported` گزارش می‌دهد؛ دستگیره‌ای که پذیرفته شده اما فرزندگیری (adopt) نشده، چه در thread فعلی و چه در thread دیگر destructor شود، شماره نقطه انتهایی را در صف آزادسازی مشترک درایور می‌نویسد و درایور در گام بعدی آن را آزاد می‌کند، مطابق با قرارداد `Send` و مالکیت خطی `UnboundSock`.

متدهای `NetDriver` عبارت‌اند از `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new` و `sock_close`؛ دو متدی که سوکت را از کتابخانهٔ استاندارد تحویل می‌گیرند `Unsupported` برمی‌گردانند.

`TcpDriver` متدهای `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` و `tcp_shutdown` را پوشش می‌دهد؛ `tcp_connect_with` نخست متصل می‌شود و سپس بافر را ارسال می‌کند. اتصالات پذیرفته‌شده از طریق گوش‌دادنِ حراجی، مقصدِ فراخوانیِ سمتِ مشتری را به‌عنوان آدرسِ محلی در نظر می‌گیرند؛ هنگامِ ته‌ماندن پورت‌های گذرا، پیوند `AddrInUse` گزارش می‌کند. اجرای `accept` روی سوکتِ جریان‌ای که `listen` روی آن فراخوانی نشده، با `InvalidInput` به پایان می‌رسد.

`UdpDriver` متدهای `udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`، `set_ttl`، `dont_frag_ok`، `udp_recv_from`، `udp_recv_connected`، `udp_recv_meta_from`، `udp_recv_batch`، `udp_send_to`، `udp_send_connected`، `udp_send_batch` و `udp_send_gso` را پوشش می‌دهد؛ همچنین متدهای غیرمسدودکنندهٔ `try_recv_from`، `try_recv_connected`، `try_send_to`، `try_send_connected`، `try_recv_batch`، `try_send_batch` و `try_send_gso` نیز وجود دارند. `udp_recv_meta_from` و مسیرهای دسته‌ای یک مجموعهٔ واحد از متادیتا را گزارش می‌کنند: `len` از ظرفیت بافر دریافتی تجاوز نمی‌کند، `truncated` نشان می‌دهد که دیتاگرام کوتاه شده است و اندازهٔ بخش‌ها و بیت‌های ECN دست‌نخورده باقی می‌مانند؛ `udp_recv_managed_from` پیش‌فرض با `buf_acquire` بلوک دریافت می‌کند و در صورت تمام‌شدن منابع، با سایر دریافت‌های مدیریت‌شده مشترک است. بار مفید پیش‌فرض بخش‌بندی 1472 بایت است؛ پورت‌های موقت دیتاگرام از 50000 تخصیص داده می‌شوند و هنگام تمام‌شدن، عملیات اتصال با خطای `AddrInUse` مواجه می‌شود.

`UdsDriver` موارد `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` و `uds_shutdown` را پوشش می‌دهد؛ جدول شنود مسیر تضمین می‌کند که یک مسیر تنها یک بار bind شود، و آدرس محلی با آدرس تعیین‌نشده نشان داده می‌شود.

### شبیه‌سازی آشوبِ گسترده

- `ExtChaosCfg` و `ExtChaosStat`: به‌ترتیب سرریزِ پایش دایرکتوری (`watch_overflow_pct`)، بی‌نظمیِ ترتیب (`watch_reorder_pct`)، تعارضِ قفلِ بایت (`lock_conflict_pct`)، سقفِ سهمِ دسترس UDS (`handle_quota_cap`) و قطعِ پیامِ کنترل (`cmsg_trunc_pct`) را تزریق می‌کنند.
- پوششِ قراردادها: `WatchDriver`، `MountWatchDriver`، `FsExtDriver` (inode، لینکِ سخت، لینکِ نرم، قفلِ بازه، نشانِ زمان و خواندن/نوشتنِ برداری)، `FsBulkDirDriver`، `NetExtDriver`، `UdsHandlePassDriver`، `ShmDriver`، `ProcSpawnDriver` و `TtyDriver`؛ همگی در حالتِ تک‌هسته و بدون فراخوانِ سیستمی، سازگار با بررسی‌های سختگیرانه‌ی Miri.
- دستگیره‌های متناظر: `MockDirWatch`، `MockMountWatch`، `MockShm`، `MockSignal`، `MockRawGuard`؛ `MockDriver::proc_record` یک `MockSpawnRecord` مربوط به این pid را برمی‌گرداند که برنامه، آرگومان‌ها، محیط، دایرکتوری کاری، دستگیره‌های موروثی، سیگنال‌های ارسالی و وضعیت سیگنال‌های معلق را ثبت می‌کند.

## جزئیات ارزیابی عملکرد

${ ./bench/detail.md }
