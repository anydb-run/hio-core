# hio_mock

الواجهة الخلفية للفوضى الحتمية في hio توفّر، لحلقة أحداث أحادية النواة، حقن أعطال قابلًا لإعادة الإنتاج، ونظام ملفات وشبكة في الذاكرة فقط، وساعة تُقدَّم يدويًا. وهي تضع إرسال العمليات القائمة على الإكمال وإكمالها وإلغاءها واستردادها في حلقة اختبار واحدة، بما يتيح التحقق من مسارات النسخ الصفري واستعارة المخازن المؤقتة واسترداد الصفحات مرارًا دون نواة حقيقية.

## تقييم الأداء

${ ./bench.md }

## المزايا الأساسية

- حقن أعطال أحادي النواة: تُصفَّف جميع العمليات على محرك واحد في خيط واحد، ويُحقن ترتيب إنجاز فوضوي، ونقلات قصيرة، واستنفاد المخازن المؤقتة المدارة، وإنجازات متأخرة وفقًا للبذرة.
- جدول الفتحات المصفح: تتسع `PagedSlab` 64 فتحة قيد التنفيذ في صفحات 4KB، وتُحرَّر الصفحات الفارغة كليًا وفق متوسط الحركة الأسي عند الاستعادة الدورية أو اليدوية؛ الاستعادة ترفع `gen_floor`، والإنجازات المتأخرة لن تصطدم بالفتحات المعاد استخدامها.
- نسخ صفري على مرحلتين: يتلقى `tcp_send_zc` أولًا إكمالًا يحمل `MORE`، ويظل المخزن المؤقت مملوكًا للنواة، ثم لا يوقظ `NOTIF` المهمة إلا لاحقًا ويعيد نفس الكتلة؛ وعند إسقاط المهمة، يُبقي الرمز `hio_slab::RawGuard` الملكية في الفتحة، ولا يُحرّرها إلا عند وصول الإشعار.
- مطابقة الإمكانات: لا يعلن `cap()` إلا عن الإمكانات المطوّرة فعليًا، ولا تملك الشبكة في الذاكرة واصف TLS الخاص بالنواة، لذا تكون `ktls` زائفة.
- الخلفية القائمة على الذاكرة بحتةً: تحفظ `MockFs` شجرة الدليل ومحتوى الملفات، وتربط `MockNet` نقاط نهاية التدفقات بحلقة بايتات. تدعم الحزم الدفعية الإرسال والاستقبال الدفعي، وتفريغ الأجزاء، والإرسال والاستقبال عبر اتصالات قائمة (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`)، وTTL، وبتات إشعار الازدحام الصريح.
- حقن الإشارات في حالة الذاكرة: يستخدم `SignalState` قائمة حُرّاس فارغة لإدارة الاستماع إلى `MockSignal`، وتُسجّل `inject_signal` و `inject_signal_err` قفلَ الإرسال والأعطال وفق خريطة بتّات الإشارات، دون فقدان أحداث بين `await` المتتالية، ودون حاجة إلى استدعاءات نظام أو أوامر ذرّية.
- ساعة يدوية: لا تقرأ `MockClock` وقت نظام التشغيل، بل تُدفع بخطوات من حلقة الاختبار، ويتقدم المحرك بمقدار مللي ثانية في كل خطوة.
- بذرة قابلة للتكرار: بذرة `ChaosCfg` نفسها تولّد سلسلة أعطال واحدة، ويمكن مقارنة التغييرات في العدادات وصفحات الفتحات دفعة تلو الأخرى.

## تخطيط الملفات

| الملف                    | المحتوى                                                                                             |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | تصدير الوحدات، جميع الواجهات العامة تُستورد من جذر الحزمة.                                          |
| `src/chaos.rs`           | `ChaosCfg` و`ChaosStat` و`is_enobufs` وتدفّق عشوائي.                              |
| `src/clock.rs`           | `MockClock` وثابت النانوثانية لكل مللي ثانية.                                                       |
| `src/wake.rs`            | `MockWake`، تسجيل الاستيقاظ المحلي للخيط ورقم المحرك.                                               |
| `src/signal.rs`          | `SignalState` و `MockSignal` وقائمة حُرّاس الإشارات الفارغة.                                |
| `src/topo.rs`            | `MockTopo` وتخطيط 12 معالجًا ثابت.                                                                  |
| `src/fs/`                | شجرة الدليل القائمة على الذاكرة بحتةً في `MockFs` ومقابض `MockFile`.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | التنفيذ في الذاكرة لـ `FsExtDriver` و`FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`، `MockBufPool`، `MockManagedBuf`، `MockSock` و`MockUnboundSock`.                          |
| `src/net_ext.rs`         | الضبط الدقيق، والتجسّس، وتجزئة الحزم الدفعية في `NetExtDriver`.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | محاكاة `ProcSpawnDriver` و`ShmDriver` و`TtyDriver`، إضافةً إلى `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | محاكاة `MountWatchDriver` و`WatchDriver` و`UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg` و`ExtChaosStat` وعدّادات حقن الأعطال الموسّعة.                            |
| `src/driver/`            | `MockDriver` و`MockPlatform` وقائمة انتظار العمليات ومختلف المهام غير المتزامنة.                        |
| `examples/mock_chaos.rs` | عرض شامل: البنية، النسخ الصفرى، الإلغاء، الملفات، المخازن المؤقتة المؤجرة، استعادة الصفحات والساعة. |

## الاستخدام والواجهات

```rust
//! تشغيل الواجهة الخلفية للفوضى الحتمية على خيط واحد: استكشاف الطوبولوجيا المحاكاة، والإرسال بنسخ صفري على مرحلتين،
//! إلغاء الـ future بينما لا تزال النواة تحتفظ بالمخزن المؤقت، وبثّ الملف المحاكى إلى المقبس المحاكى،
//! استعارة مخزن استقبال مُدار وتقليص صفحات الفتحات بسعة 4KB.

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

/// بذرة لتدفق أعطال قابل للإعادة.
const SEED: u64 = 0x5eed_cafe;
/// حمل العرض التوضيحي للنسخ الصفري.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// الحمل المراد كتابته إلى الملف المحاكى.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// الحمل المرسل إلى الاستقبال المُدار.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// عدد النانوثواني في ميلي ثانية محاكاة واحدة.
const NS_PER_MS: u64 = 1_000_000;
/// عدد الفتحات المُرسَلة في عرض تقليص الصفحات، بما يتجاوز صفحتين بسعة 4KB.
const BURST_CNT: usize = 130;

/// استطلع `fut` بين خطوات الحلقة حتى يكتمل.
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

/// طباعة طوبولوجيا تضم 12 وحدة CPU وعقدتين، وعملية واحدة لوضع النوى.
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

/// تنفيذ إرسال نسخ صفري على مرحلتين وإعادة المخزن المؤقت نفسه.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // المرحلة الأولى: تُصدر النواة `MORE` وتحتفظ بالمخزن المؤقت.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // المرحلة الثانية: يوقظ `NOTIF` الـ future ويعيد المخزن المؤقت نفسه.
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

/// إسقاط future النسخ الصفري بينما لا تزال النواة تحتفظ بالمخزن المؤقت.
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

  // اختفى future، لكن الفتحة لا تزال تحتفظ بالمخزن المؤقت.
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

/// الكتابة إلى الملف المحاكى، وحجز مساحة، وبثّه إلى المقبس المحاكى.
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

/// استعارة مخزن استقبال مُدار وتحمّل النفاد المحقون.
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

/// ملء عدة صفحات فتحات، ثم إعادة الصفحات الحرة إلى المخصِّص.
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
  // انتظار وصول إكمال متأخر لإحدى الصفحات قيد الاسترداد ثم إسقاطه.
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

/// قراءة ساعتين وتقديم وقت المشغّل يدويًا.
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

/// طباعة العدّادات التي جمعها محرك الفوضى.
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

للاطلاع على عرض تجريبي كامل قابل للتشغيل، انظر [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## الواجهات

### المحرك والمنصة

ينفذ `MockPlatform` الخاصية `Platform`: تُعيد `probe_topo` قيمة `MockTopo`، وتعيد `new_driver` المحرك ومقبض الاستيقاظ؛ الأنواع المرتبطة `Topo` و`Wake` و`Driver` هي `MockTopo` و`MockWake` و`MockDriver` على التوالي.

يحمل `MockDriver` حالة حلقة الاختبار كاملة، ولا يمكن استخدامه إلا في الخيط الذي أنشأه.

- `new` / `with_chaos`: ينشئ سائقًا هادئًا وفقًا لـ `DriverCfg`، أو مع تكوين صريح للفوضى؛ ويعيد كلاهما `Rc<Self>` و`MockWake`. يُرفض شكل `DriverCfg` غير الصالح بـ `InvalidInput` قبل تسجيل أي حالة للسائق.
- `tick`: يُسَلِّم الطابور المؤقت إلى قائمة قيد التنفيذ ويدفع خطوة، ويعيد عدد العمليات المكتملة في هذه الخطوة.
- `advance_clock` / `now_ns`: يدويًا تدفع أو تقرأ الوقت المُحاكى.
- `chaos_stat`: يسترد لقطة العدادات.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: عدد الفتحات قيد التنفيذ، عدد صفحات 4KB، نقطة بداية الجيل، وعدد الصفحات المستعادة المتراكمة.
- `raw_wait_slot_cnt`: العدد الأصلي لخانات الانتظار الجاهزة، وإشارتها إلى صفر تعني عدم تسرّب خانات.
- `tcp_pair` / `uds_pair`: ينشئ زوجًا من نقاط نهاية التدفق المتصلة.
- `set_direct_io`: اختيار ما إذا كان سيُقبل الفتح دون تخزين مؤقت.
- `take_wake_cnt` / `take_wake_record`: يقرأ سجل الاستيقاظ المحلي ويصفره؛ الأخير يعيد أيضًا أحدث نواة مصدر مُسجلة في خيط الملكية عبر `wake_from_core`.
- تنفيذ `Clock`: `now_ns` يُوجَّه إلى الساعة المُحاكاة.
- تنفيذ `IoDriver`: ينقل `flush_submit` قائمة الانتظار المؤقتة، بينما يقدّم `submit_wait` خطوة افتراضية واحدة فقط ويتجاهل `timeout`، ويسترد `reclaim_idle` الصفحات الخاملة فورًا، ويعيد `local_wake` مقبض إيقاظ يشير إلى هذه الحلقة. لا يقوم mock بإيقاف (park) خيوط حقيقية: فحالة الشبكة والملفات مملوكة لخيط المالك، ولا يوجد بين الخطوتين مصدر خارجي يمكنه إكمال العمليات؛ الإيقاظ البعيد يكتفي بـ `unpark` لخيط المالك، ولا يمكن ملاحظته إلا بإيقاف حقيقي. كما أن الحجب الحقيقي يفسد الحتمية ويمنع Miri من الفحص، لذا تتطلب دلالات الانتظار من المستدعي أن يستطلع الإكمال ويقدّم الخطوة مجددًا، ولا يجوز فهمها وفق دلالات الحجب الخاصة بـ `submit_wait` في النواة.
- تُنفَّذ أيضًا `NetDriver` و`TcpDriver` و`UdpDriver` و`UdsDriver` و`SendFileDriver` و`FsDriver`، حيث تُصفَّف طلبات الملفات والمآخذ في نفس قائمة قيد التنفيذ.

### إعداد الفوضى والعدادات

يصف `ChaosCfg` معدلات العطل، وتُقطَّع حقول النسب المئوية إلى 100 عند الإعداد عبر طرق `with_*`.

- `seed`: بذرة التدفق العشوائي القابل للتكرار.
- `reorder_pct`: نسبة الإنجاز الفوضوي.
- `short_io_pct`: نسبة النقلات القصيرة.
- `short_max_len`: الحد الأقصى لبايتات النقل القصير.
- `enobufs_pct`: نسبة فشل تخصيص المخزن المؤقت المُدار.
- `zc_notif_delay_max`: الحد الأقصى لعدد النبضات المؤجلة قبل إشعارات الصفر-نسخ؛ يضمن النوع أن القيمة غير صفرية.
- `stale_cqe_pct`: نسبة الإنجازات المتأخرة المُتروكة.
- `reclaim_every_tick`: عدد النَبَاطات بين كل استعادة لصفحات خاملة، صفر يعني الإيقاف.
- `new`: إعداد هادئ، لا يُحقن أعطال؛ `Default` يعادل `new(0)`.
- `stress`: إعداد عالي الشدة، فوضى 40%، نقل قصير 35%، حد النقل القصير 64 بايت، استنفاد 15%، تأخير الإشعار 3 نبضات، تأخر 30%، استعادة كل 16 نبضة.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: تغطية حقل تلو الآخر.

`ChaosStat` يحتفظ بالعدّادات: `submit_cnt` عدد عمليات الإرسال، `complete_cnt` عدد عمليات الإكمال، `reorder_cnt` عدد حالات إعادة الترتيب، `short_io_cnt` عدد عمليات الإدخال/الإخراج القصيرة، `enobufs_cnt` عدد مرات النفاد (يُحتسب نفاد المخزن والنفاد المحقون معًا)، `zc_more_cnt` عدد أول عمليات الإكمال الحاملة لـ `MORE`، `zc_notif_cnt` عدد عمليات إكمال الإشعارات، `cancel_cnt` عدد المهام قيد التنفيذ التي أُسقطت، `orphan_drop_cnt` عدد الفتحات اليتيمة المحرَّرة (تُحتسب الفتحات اليتيمة المحرَّرة عند الإكمال ونقاط النهاية غير المتبنّاة المحرَّرة عند تدمير أي خيط)، `stale_cqe_injected_cnt` عدد عمليات الإكمال المتأخرة المحقونة، `stale_cqe_ignored_cnt` عدد عمليات الإكمال المتأخرة التي أُسقطت، `reclaim_page_cnt` عدد الصفحات المستردة.

يحدد `is_enobufs` ما إذا كان الخطأ ناتجًا عن النفاد المحقون: يُصنّف كـ `OutOfMemory`، ويكون رمز النظام مساويًا لعلامة الحقن `105`. قيمة الخطأ بلا تخصيص، ويعيد نفاد المخزن والنفاد المحقون الخطأ نفسه.

### البنية

يحاكي `MockTopo` عقدين لوصول ذاكرة غير متسق، لكل عقدة نواة أداء ونواة كفاءة طاقة، لكل نواة أداء خيطان شقيقان فائقان، بإجمالي 12 معالجًا منطقيًا.

- `new` / `with_cpu_li` / `Default`: يبني التخطيط الافتراضي، أو يبني وفق قائمة المعالجات المقدمة من المستدعي.
- `reset_pin`: يُمسح سجل ربط النواة للخيط الحالي.
- `Topology`: تُعيد `probe` التخطيط الثابت، تُعطي `allowed_cpu_li` قائمة المعالجات، تُسجل `pin_current` المعالج الحالي، تتحقق `pin_verify` من السجل.

### الاستيقاظ

`MockWake` هو مقبض استيقاظ بين الخيوط، ينفذ `RemoteWake`.

- `wake` / `wake_from_core`: في خيط الملكية تُجمع العدادات، وتُضيف `wake_from_core` تسجيل نواة المصدر؛ في خيط آخر، كلاهما يستدعي `Thread::unpark` فقط دون تعديل سجلات التسجيل.
- الاستيقاظ الواصل بعد تدمير المحرك لا يعيد بناء عنصر التسجيل، وسجل الخيط المحلي لا يتراكم.
- `MockDriver::take_wake_record` يقرأ العداد وأحدث نواة مصدر ويصفّرهما؛ `take_wake_cnt` يعيد العداد فقط، ويصفّر السجل بنفس الطريقة.

### الساعة

`MockClock` ساعة أحادية الاتجاه لا تقرأ وقت نظام التشغيل.

- `new`: تتوقف عند اللحظة الصفرية.
- `now_ns` / `tick_cnt`: عدد النانوثانيات الحالية وعدد الخطوات المنفذة.
- `advance` / `advance_ns`: تدفع بفارق زمني أو عدد نانوثواني، بجمع مشبع.
- `step_tick`: تدفع بالنانوثواني المحددة وتزيد الخطوة بمقدار واحد.
- `Clock::now_ns`: تحمل الاسم نفسه مع الطريقة الأصلية، تُوجَّه إلى نفس القراءة.

### نظام الملفات

`MockFs` تنفيذ ذاكرة خالصة خلف `FsDriver`: المجلد الجذر هو `/`، تُقسَّم المسارات بـ `/` و ` \` وتُبسَّط `.` و `..`، كل ملف مفتوح يقابله مقبض، وتُعرض قائمة المجلدات مرتبة بالاسم. `MockFile` مقبض مرقم، ينفذ `Debug`.

- عند الفتح، تُفحص الخيارات `direct` و`create` و`create_new` و`truncate`؛ ويجب أن يكون المسار الأب دليلًا. عند الإنشاء الحصري، تُرجع الأسماء المشغولة بالفعل (بما فيها الروابط الرمزية العالقة) الخطأ `AlreadyExists`، ولا يُتبع الرابط في المقطع الأخير.
- يكتسب الفتح للإلحاق فقط أذونات الكتابة، وتُكتب البيانات دائمًا في نهاية الملف. يستخدم الملف الجديد بتات الأذونات التي يمررها المستدعي، ولا يُطبَّق umask الخاص بالمضيف؛ كما أن إعادة الفتح لا تغيّر الأذونات القائمة.
- تُفحص أذونات القراءة والكتابة وفقًا للنمط المستخدم عند الفتح؛ وتُكتب بيانات الإلحاق في نهاية الملف؛ وتوسّع الكتابة غير الفارغة الملف بصفر؛ أما الكتابة الفارغة فتُرجع صفرًا دون تغيير الطول أو الطابع الزمني. تقتصر `file_alloc` على حجز السعة، بينما تُعدّل `file_set_len` الطول. يُرفض الطول المتجاوز لمساحة العناوين، وتُرجع عمليات الحجز الفاشلة خطأ نفاد الذاكرة.
- تحافظ المقابض الأصلية المسجّلة على نمط الفتح وحالة inode كما كانت عند التسجيل، ولا يُمكن الاستحواذ عليها إلا مرة واحدة؛ وعند الإغلاق بعد الاستحواذ، تُحرَّر الإشارة الأصلية.
- عمليات المجلدات تشمل الإنشاء، الإنشاء التسلسلي، حذف ملف، حذف مجلد فارغ، إعادة تسمية، مزامنة المجلد، والعرض؛ لا يمكن حذف أو إعادة تسمية المجلد الجذر، وإعادة التسمية لا تنقل المجلد إلى داخل شجرته الفرعية.
- المسار غير صالح كـ UTF-8، تجاوز النطاق لمساحة العناوين، والمجلد غير فارغ تُرسم إلى `io::ErrorKind` المقابل.

النوع المرتبط `File` في `FsDriver` هو `MockFile`، وتشمل طرقه `file_open` و`file_read_at` و`file_write_at` و`file_sync` و`file_set_len` و`file_alloc` و`file_advise` و`file_stat` و`file_close`، إضافة إلى `fs_stat` و`fs_mkdir` و`fs_mkdir_all` و`fs_unlink` و`fs_rmdir` و`fs_rename` و`fs_sync_dir` و`fs_read_dir`.

`send_file_raw` في `SendFileDriver` يقرأ مدى محدد من ملف المحاكاة ويكتبه إلى نقطة نهاية التدفق، ويعيد عدد البايتات الفعلية.

### مسبح المخازن المؤقتة والمآخذ

`MockBufPool` يُنشأ عبر `NetDriver::buf_pool_new`، ويحفظ عددًا ثابتًا من الكتل مهيأة بالصفراء.

- `total_cap` / `buf_len` / `free_cnt`: إجمالي الكتل، عدد بايتات كل كتلة، والعدد الحر الحالي.
- يُبلّغ فشل اقتناء كتلة عن `ENOBUFS`، كما يفضي النفاد المحقون إلى الخطأ نفسه؛ وتشترك `buf_acquire` مع جميع مسارات الاستقبال المُدار في عدّاد الحقن نفسه، لذا يكون نفاد مخزن استقبال حزم UDP المُدار مرئيًا في mock أيضًا.
- `MockManagedBuf` هو كتلة مؤجرة: `as_slice` يعيد البادئة المهيأة، `cap` يعطي سعة الكتلة الكاملة، ينفذ `Deref` و`AsRef` و`Debug` و`IoBuf` و`IoBufMut` و`SetLen`؛ عند التفكيك تُعاد الكتلة إلى المسبح.

`MockSock` هو مقبض مقبس مسجَّل لدى المشغّل. و`MockUnboundSock` مقبض فتحه المشغّل لكنه لم يُسلَّم بعد إلى حلقة الأحداث؛ يتحقق `sock_adopt` من المشغّل وخيط المالك، ويُبلِغ عن المقابض الدخيلة بـ `Unsupported`؛ وأي مقبض قُبِل ولم يُتبنَّ بعد، سواء أُسقط في هذا الخيط أو في خيط آخر، يُكتب رقم نقطه النهائي في قائمة تحرير مشتركة لدى المشغّل، ليحرره المشغّل في الخطوة التالية، بما يتوافق مع عقد `Send` والملكية الخطية في `UnboundSock`.

طرق `NetDriver` تشمل `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new` و`sock_close`؛ الطريقتان اللتان تتسلمان مأخذًا من المكتبة القياسية تعيدان `Unsupported`.

يغطي `TcpDriver` الدوال `tcp_bind` و`tcp_listen` و`tcp_local_addr` و`tcp_peer_addr` و`tcp_set_nodelay` و`tcp_accept_unbound` و`tcp_connect` و`tcp_connect_with` و`tcp_recv` و`tcp_recv_managed` و`tcp_recv_vec` و`tcp_send` و`tcp_send_zc` و`tcp_send_vec` و`tcp_shutdown`؛ وتنجز `tcp_connect_with` الاتصال أولًا ثم إرسال المخزن المؤقت. تستخدم الاتصالات المقبولة عبر التنصت العام عنوان الوجهة التي اتصل بها العميل كعنوان محلي، وعند نفاد المنافذ المؤقتة يُرجع الربط `AddrInUse`. وينجز تنفيذ `accept` على مقبس تدفقي لم يُستدعَ عليه `listen` بالخطأ `InvalidInput`.

تُغطي `UdpDriver` الدوال `udp_bind` و`udp_connect` و`udp_local_addr` و`set_gro` و`gso_max_seg` و`set_tos_ecn` و`set_ttl` و`dont_frag_ok` و`udp_recv_from` و`udp_recv_connected` و`udp_recv_meta_from` و`udp_recv_batch` و`udp_send_to` و`udp_send_connected` و`udp_send_batch` و`udp_send_gso`، فضلًا عن غير الحاجزة `try_recv_from` و`try_recv_connected` و`try_send_to` و`try_send_connected` و`try_recv_batch` و`try_send_batch` و`try_send_gso`. تُبلغ `udp_recv_meta_from` ومسارات الدفع عن بيانات وصفية موحّدة: لا يتجاوز `len` سعة مخزن الاستقبال، ويُشير `truncated` إلى اقتصاص الحزمة، مع الحفاظ على حجم الأجزاء وبتات ECN كما هي؛ ويحصل `udp_recv_managed_from` الافتراضي على كتل عبر `buf_acquire`، ويتشارك حقن النفاد مع عمليات أخذ الكتل المُدارة الأخرى. يكون حمل الجزء الافتراضي 1472 بايت، وتُخصَّص منافذ الحزم المؤقتة بدءًا من 50000، وعند النفاد يُرجى الربط `AddrInUse`.

يغطي `UdsDriver` `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` و`uds_shutdown`؛ جدول الاستماع بالمسار يضمن أن كل مسار يُربط مرة واحدة فقط، والعنوان المحلي يُمثل بعنوان غير محدد.

### توسيع محاكاة الفوضى

- `ExtChaosCfg` و `ExtChaosStat`: تُحقن على التوالي تجاوز حدّ استماع الدليل (`watch_overflow_pct`)، والفوضى في الترتيب (`watch_reorder_pct`)، وتعارض قفل البايتات (`lock_conflict_pct`)، وسقف حصة مقابض UDS (`handle_quota_cap`)، وقصّ حزم التحكم (`cmsg_trunc_pct`).
- تغطية العقود: `WatchDriver`، و `MountWatchDriver`، و `FsExtDriver` (inode، وروابط صلبة، وروابط رمزية، وأقفال مدى، وخطوط زمنية وقراءة/كتابة متجهية)، و `FsBulkDirDriver`، و `NetExtDriver`، و `UdsHandlePassDriver`، و `ShmDriver`، و `ProcSpawnDriver`، و `TtyDriver`، جميعها تحافظ على نواة واحدة دون استدعاءات نظام وتتوافق مع الفحوص الصارمة في Miri.
- المقابض المقابلة: `MockDirWatch` و`MockMountWatch` و`MockShm` و`MockSignal` و`MockRawGuard`؛ تُرجع `MockDriver::proc_record` كائن `MockSpawnRecord` المعني برقم المعرّف (pid)، ويسجّل البرنامج والوسائط والبيئة ودليل العمل والمقابض الموروثة والإشارات المُسلَّمة والحالة المعلّقة.

## تفاصيل تقييم الأداء

${ ./bench/detail.md }
