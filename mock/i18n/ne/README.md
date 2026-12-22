# hio_mock

hio को निर्धारित अराजकता बैकएन्ड, एकल-कर्नल इभेन्ट लूपका लागि पुनर्निर्माणीयोग्य दोष संक्रमण, शुद्ध स्मामेम फाइलसिस्टम र नेटवर्क, र हातेको घडी प्रदान गर्छ। यसले पूर्ण-प्रकारका सञ्चालनहरूको सौपुड, पूर्ण, रद्द र पुनःप्राप्ति एउटै परीक्षण लूपमा राख्छ, जसले शून्य-कपी, बफर लोन र पेज पुनःप्राप्ति यस्ता बाटोहरू बिना प्रत्यक्ष कर्नेल नै बारम्बार प्रमाणित गर्न सक्छ।

## प्रदर्शन मूल्याङ्कन

${ ./bench.md }

## मुख्य विशेषताहरू

- एकल-कोर विफलता इन्जेक्सन: सबै अपरेसन एउटै थ्रेडको ड्राइभरमा लाइनमा बस्छन्; बीउ (seed) अनुसार क्रम नमिलेका कम्प्लिसन, छोटो ट्रान्सफर, म्यानेज्ड बफरको कमी र ढिलो कम्प्लिसन इन्जेक्ट गरिन्छ।
- पेज-आधारित स्लट तालिका: `PagedSlab` ले 4KB पेजमा 64 वटा इन-फ्लाइट स्लट राख्छ; पूरै खाली पेजहरू एक्सपोनेन्सियल मुभिङ एभरेज वाटरलाइनका आधारमा आवधिक वा म्यानुअल रिक्लेमका बेला मुक्त गरिन्छन्; रिक्लेमले `gen_floor` बढाउँछ, त्यसैले ढिलो कम्प्लिसनले पुनःप्रयोग गरिएको स्लटमा हिट गर्दैन।
- दुई-चरण शून्य-कपी: `tcp_send_zc` ले पहिले `MORE` भएको पूर्ण प्राप्त गर्छ, बफर अझै कर्नेलले हातमा राख्छ, त्यसपछि `NOTIF` ले टास्क सचेतन गराएर एउटै ब्लक फर्काउँछ; टास्क फालिँदा, `hio_slab::RawGuard` टोकनले स्वामित्व स्लटमा राख्छ, सूचना पुग्दा मात्र छाड्छ।
- क्षमता मेल: `cap()` ले वास्तविक कार्यान्वयनका क्षमताहरू मात्र घोषणा गर्छ, स्मामेम नेटवर्कमा कर्नेल TLS विवरण छैन, त्यसैले `ktls` भल्स छ।
- शुद्ध-मेमोरी ब्याकएन्ड: `MockFs` ले डायरेक्टरी ट्री र फाइलको सामग्री सञ्चय गर्छ, `MockNet` ले बाइट रिङद्वारा स्ट्रिम एन्डपोइन्टहरू जोड्छ, र डेटाग्रामले थोक पठन–प्राप्ति, खण्डबद्ध अनअनलोड, कनेक्टेड पठन–प्राप्ति (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL तथा स्पष्ट कङ्जेस्टन नोटिफिकेसन बिटहरू समर्थन गर्छ।
- इन-मेमोरी सिग्नल इन्जेक्सन: `SignalState` ले स्लट फ्री-लिस्टमार्फत `MockSignal` लिसनरहरू व्यवस्थापन गर्छ, `inject_signal` र `inject_signal_err` ले सिग्नल बिटम्यापअनुसार डेलिभरी तथा फल्ट ल्याच गर्छन्, लगातार `await` हरूबीच कुनै घटना गुम्दैन, र सिस्टम कल वा एटोमिक निर्देशन चाहिँदैन।
- म्यानुअल घडी: `MockClock` ले अपरेटिङ सिस्टमको समय पढ्दैन; परीक्षण लूपले यसलाई चरणअनुसार अगाडि बढाउछ, र ड्राइभर हरेक चरणमा निश्चित रूपमा एक मिलिसेकेन्ड अगाडि बढ्छ।
- बीउ पुनरुत्पादनयोग्य: एउटै `ChaosCfg` बीउले एउटै विफलता अनुक्रम उत्पन्न गर्छ, र काउन्टर तथा स्लट पेजका परिवर्तनहरू प्रत्येक पटक तुलना गर्न सकिन्छ।

## फाइल लेआउट

| फाइल                     | सामग्री                                                                           |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | मोड्युल निर्यात, सार्वजनिक इन्टरफेसहरू सबै क्रेट रूटबाट आयात गरिन्छन्।            |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` र अनियमित प्रवाह।                              |
| `src/clock.rs`           | `MockClock` र प्रत्येक मिलिसेकेन्डको नानोसेकेन्ड स्थिरांक।                        |
| `src/wake.rs`            | `MockWake`, थ्रेड-स्थानीय वेक अभिलेख र ड्राइभर नम्बर।                             |
| `src/signal.rs`          | `SignalState`, `MockSignal` र सिग्नल स्लट फ्री-लिस्ट।                                |
| `src/topo.rs`            | `MockTopo` र निश्चित 12 प्रोसेसर लेआउट।                                           |
| `src/fs/`                | `MockFs` को शुद्ध-मेमोरी डायरेक्टरी ट्री र `MockFile` ह्यान्डलहरू।                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` र `FsBulkDirDriver` का मेमोरी कार्यान्वयनहरू।                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` र `MockUnboundSock`।       |
| `src/net_ext.rs`         | `NetExtDriver` को ट्युनिङ, पीकिङ र ह्यासिङ डेटाग्रामहरू।                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` र `TtyDriver` का अनुकरण तथा `MockSpawnRecord` / `MockShm` / `MockRawGuard`। |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` र `UdsHandlePassDriver` का अनुकरणहरू। |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` र एक्सटेन्सन दोष-इन्जेक्सन गणनाहरू।                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, सञ्चालन कतार र विभिन्न असिङ्क टास्कहरू।                        |
| `examples/mock_chaos.rs` | पूर्ण डेमो: टोपोलोजी, जीरो-कपी, क्यान्सिल, फाइल, उधार बफर, पेज रिक्लेम र घडी।     |

## प्रयोग र इन्टरफेस

```rust
//! एउटै-थ्रेडमा निर्धारित अराजकता बैकएन्ड चलाइन्छ: नक्कली टोपोलोजी पत्ता लगाउने, दुई-चरण शून्य-कपी सन्ड,
//! कर्नेल अझै बफर हातमा राख्दा future रद्द गर्ने, नक्कली फाइललाई नक्कली सकेटमा स्ट्रिमिङ,
//! हस्तगृहीत प्राप्त बफर लोन र 4KB स्लट पेज सुक्नु।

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

/// पुनर्निर्माणीयोग्य दोष प्रवाहको बीउ।
const SEED: u64 = 0x5eed_cafe;
/// शून्य-कपी प्रदर्शनको भार।
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// नक्कली फाइलमा लेखन गर्ने भार।
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// हस्तगृहीत प्राप्तमा पठाइने भार।
const MANAGED_TEXT: &[u8] = b"managed receive";
/// एउटा नक्कली मिलिसेकन्डको नानोसेकन्ड संख्या।
const NS_PER_MS: u64 = 1_000_000;
/// पेज संकुचन प्रदर्शनमा सौपुड स्लट संख्या, दुई 4KB पेजभन्दा बढी।
const BURST_CNT: usize = 130;

/// लूप कदमहरूबीच `fut` पोल गर्ने, पूर्ण हुनसम्म।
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

/// 12 CPU, दुई नोडको टोपोलोजी र एउटै कर्नल प्लेसमेन्ट प्रिन्ट गर्ने।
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

/// दुई-चरण शून्य-कपी सन्ड चलाएर एउटै ब्लक बफर फर्काउने।
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // पहिलो चरण: कर्नेलले `MORE` पुर्‍याउने र बफर राख्ने।
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // दोस्रो चरण: `NOTIF` ले future सचेतन गराएर एउटै ब्लक बफर फर्काउने।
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

/// कर्नेल अझै बफर हातमा राख्दा शून्य-कपी future फालिने।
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

  // future सकिँ, तर स्लट अझै बफर राख्छ।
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

/// नक्कली फाइलमा लेखन, स्थान सुरक्षण र नक्कली सकेटमा स्ट्रिमिङ गर्ने।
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

/// हस्तगृहीत प्राप्त बफर लोन र संक्रमित परिमितता सहन गर्ने।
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

/// केही स्लट पेज भरिने, पछि सुनिएको पेजलाई अलाकनेटरमा फर्काउने।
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
  // पुनःप्राप्त पेजको ढिला पूर्ण पुग्ने र फालिने प्रतीक्षा गर्ने।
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

/// दुई घडी पढेर चालक समय हातेसँग अगाडि बढाउने।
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

/// अराजकता इन्जिनले संकलन गरेको काउन्टर प्रिन्ट गर्ने।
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

पूर्ण रूपमा चलाउन सकिने प्रदर्शनका लागि [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) हेर्नुहोस्।

## इन्टरफेस

### ड्राइभर र प्लेटफर्म

`MockPlatform` ले `Platform` कार्यान्वयन गर्छ: `probe_topo` ले `MockTopo` फर्काउँछ, `new_driver` ले ड्राइभर र वेक ह्यान्डल फर्काउँछ; सम्बन्धित प्रकार `Topo`, `Wake` र `Driver` क्रमशः `MockTopo`, `MockWake` र `MockDriver` हुन्।

`MockDriver` ले सम्पूर्ण परीक्षण लूपको स्थिति राख्छ, र यसलाई यो सिर्जना गरिएको थ्रेडमा मात्र प्रयोग गर्न सकिन्छ।

- `new` / `with_chaos`: `DriverCfg` अनुसार शान्त ड्राइभर सिर्जना गर्‍यो, वा स्पष्ट केओस कन्फिगरेसनसहितको ड्राइभर सिर्जना गर्‍यो; दुवैले `Rc<Self>` र `MockWake` फर्काउँछन्। अवैध `DriverCfg` ज्यामिति कुनै पनि ड्राइभर अवस्था दर्ता गर्नुअघि नै `InvalidInput` मार्फत अस्वीकार गरिन्छ।
- `tick`: अस्थायी क्युलाई इन-फ्लाइट सूचीमा पठाएर एक चरण अगाडि बढाउँछ, र यो चरणमा सम्पन्न भएका अपरेसनको संख्या फर्काउँछ।
- `advance_clock` / `now_ns`: म्यानुअल रूपमा अगाडि बढाउने वा सिमुलेट गरिएको समय पढ्ने।
- `chaos_stat`: काउन्टरहरूको स्न्यापसट रिट्रिभ गर्छ।
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: इन-फ्लाइट स्लटको संख्या, 4KB पेजको संख्या, जेनेरेसन फ्लोरको सुरुवात बिन्दु र कुल रिक्लेम गरिएका पेजको संख्या।
- `raw_wait_slot_cnt`: मूल तयार प्रतीक्षा स्लटहरूको सङ्ख्या, शून्य भएमा कुनै स्लट चुहावट छैन भन्ने बुझिन्छ।
- `tcp_pair` / `uds_pair`: जोडिएका स्ट्रिम इन्डपोइन्टको एक जोडी सिर्जना गर्छ।
- `set_direct_io`: बिना-बफर खुला स्वीकार गर्ने वा नगर्ने छनोट गर्ने।
- `take_wake_cnt` / `take_wake_record`: स्थानीय वेक अभिलेख पढ्छ र शून्य गर्छ; पछिल्लोले मालिक थ्रेडमा `wake_from_core` मार्फत दर्ता गरिएको पछिल्लो पटकको स्रोत कोर पनि फर्काउँछ।
- `Clock` कार्यान्वयन गर्छ: `now_ns` सिमुलेटेड घडीमा फर्वार्ड गरिन्छ।
- `IoDriver` कार्यान्वयन: `flush_submit` ले तृम्प कतार सार्छ, `submit_wait` ले एउटा मात्र आभासिक कदम अगाडि बढाउने र `timeout` बेवास्ता गर्ने, `reclaim_idle` ले तुरुन्तै सुनिएको पेज पुनःप्राप्त गर्ने, `local_wake` ले यो लूपतिरिक्का सचेतन हुने ह्यान्डल फर्काउने। mock ले वास्तविक थ्रेड park गर्दैन: नेटवर्क र फाइल अवस्थाहरू सबै स्वामी थ्रेडका हुन्छन्, दुई चरणबीचमा सञ्चालन पूरा गर्न सक्ने बाहिरी स्रोत छैन; दुरावस्थित सचेतनले स्वामी थ्रेडलाई मात्र `unpark` गर्छ, वास्तविक park गरे मात्र अवलोकन गर्न सकिन्छ। वास्तविक ब्लकिङले निर्धारितता भँगाउने र Miri जाँच गर्न नसक्ने ग¥या गर्छ, त्यसैले पर्खन सञ्चालनले कलकर्ताले पूर्ण पोल गरेर फेरि अगाडि बढाउनुपर्छ, कर्नेल `submit_wait` को ब्लकिङ सञ्चालन जसरी बुझ्न मिल्दैन।
- साथै `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` र `FsDriver` कार्यान्वयन गर्छ, र फाइल तथा सकेट अनुरोधहरूलाई एउटै इन-फ्लाइट सूचीमा राख्छ।

### काओस कन्फिगरेसन र काउन्टर

`ChaosCfg` ले विफलता दर वर्णन गर्छ; प्रतिशत फिल्डहरू `with_*` विधिद्वारा सेट गर्दा 100 मा क्ल्याम्प गरिन्छ।

- `seed`: पुनरुत्पादनयोग्य र्यान्डम स्ट्रिमको बीउ।
- `reorder_pct`: कम्प्लिसन क्रम नमिलाउने प्रतिशत।
- `short_io_pct`: ट्रान्सफर छोटो पारिने प्रतिशत।
- `short_max_len`: छोटो ट्रान्सफरको अधिकतम बाइट संख्या।
- `enobufs_pct`: म्यानेज्ड बफर विनियोजन असफल हुने प्रतिशत।
- `zc_notif_delay_max`: जीरो-कपी नोटिफिकेसनअघिको अधिकतम देरी बीटहरू; यसको प्रकारले शून्य नहुने सुनिश्चित गर्छ।
- `stale_cqe_pct`: ढिलो कम्प्लिसन छाडिने प्रतिशत।
- `reclaim_every_tick`: कति टिकको अन्तरालमा खाली पेज रिक्लेम गर्ने; शून्यले बन्द जनाउँछ।
- `new`: शान्त कन्फिगरेसन, कुनै विफलता इन्जेक्ट गर्दैन; `Default` `new(0)` सँग बराबर छ।
- `stress`: उच्च तीव्रताको कन्फिगरेसन — क्रम नमिलाउने 40%, छोटो ट्रान्सफर 35%, छोटो ट्रान्सफरको अधिकतम 64 बाइट, बफर कमी 15%, अधिसूचना ढिलाइ 3 टिक, ढिलो कम्प्लिसन 30%, र प्रत्येक 16 टिकमा रिक्लेम।
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: सम्बन्धित फिल्डहरूलाई एक-एक गरी ओभरराइड गर्छ।

`ChaosStat` ले काउन्टरहरू राख्छ: `submit_cnt` सौपुड संख्या, `complete_cnt` पूर्ण संख्या, `reorder_cnt` गैर-क्रम संख्या, `short_io_cnt` छोटो सञ्चार संख्या, `enobufs_cnt` परिमितता संख्या (पूल परिमितता र संक्रमित परिमितता दुवै गिनिन्छन्), `zc_more_cnt` `MORE` भएको पहिलो पूर्ण संख्या, `zc_notif_cnt` सूचना पूर्ण संख्या, `cancel_cnt` प्रगतिमा टास्क फालिएको संख्या, `orphan_drop_cnt` छाडिएको अनाथ स्लट संख्या (पूर्ण भएको बेला छाडिएका अनाथ स्लट र कुनैपनि थ्रेड खारेज हुँदा छाडिएका न-लिनिएका एन्डप्योइन्ट दुवै गिनिन्छन्), `stale_cqe_injected_cnt` संक्रमित ढिला पूर्ण संख्या, `stale_cqe_ignored_cnt` फालिएका ढिला पूर्ण संख्या, `reclaim_page_cnt` पुनःप्राप्त पेज संख्या।

`is_enobufs` ले त्रुटि संक्रमित परिमितता हो कि भन्ने पत्ता लगाउँछ: वर्गीकरण `OutOfMemory`, र प्रणाली कोड संक्रमित चिन्ह `105` बराबर। त्रुटि मान शून्य अलाकेशन, पूल परिमितता र संक्रमित परिमितता एउटै त्रुटि फर्काउँछ।

### टोपोलोजी

`MockTopo` ले 2 वटा नन-युनिफर्म मेमोरी एक्सेस (NUMA) नोड सिमुलेट गर्छ; प्रत्येक नोडमा 2 वटा प्रदर्शन कोर र 2 वटा ऊर्जा-दक्ष कोर हुन्छन्, प्रत्येक प्रदर्शन कोरसँग 2 वटा हाइपरथ्रेडिङ सहोदर हुन्छन्, गरी 12 वटा तार्किक प्रोसेसर।

- `new` / `with_cpu_li` / `Default`: पूर्वनिर्धारित लेआउट बनाउँछ, वा कलरले दिएको प्रोसेसर सूचीअनुसार बनाउँछ।
- `reset_pin`: वर्तमान थ्रेडको कोर-पिनिङ अभिलेख खाली गर्छ।
- `Topology`: `probe` ले निश्चित लेआउट फर्काउँछ, `allowed_cpu_li` ले प्रोसेसर सूची दिन्छ, `pin_current` ले वर्तमान प्रोसेसर अभिलेख गर्छ, `pin_verify` ले अभिलेख जाँच्छ।

### वेकअप

`MockWake` क्रस-थ्रेड वेकअप ह्यान्डल हो, र `RemoteWake` कार्यान्वयन गर्छ।

- `wake` / `wake_from_core`: मालिक थ्रेडमा गणना बढाउँछ, `wake_from_core` ले स्रोत कोर पनि अभिलेख गर्छ; अन्य थ्रेडमा दुवैले `Thread::unpark` मात्र कल गर्छन्, दर्ता तालिका परिवर्तन गर्दैनन्।
- ड्राइभर नष्ट भएपछि आउने वेकअपले दर्ता प्रविष्टि पुनः निर्माण गर्दैन, र थ्रेड-स्थानीय दर्ता तालिकामा रहिरहँदैन।
- `MockDriver::take_wake_record` ले गणना र पछिल्लो स्रोत कोर पढ्छ र शून्य गर्छ; `take_wake_cnt` ले गणना मात्र फर्काउँछ, र त्यही अभिलेखलाई पनि शून्य गर्छ।

### घडी

`MockClock` अपरेटिङ सिस्टमको समय नपढ्ने मोनोटोनिक घडी हो।

- `new`: शून्य समयमा रोकिन्छ।
- `now_ns` / `tick_cnt`: वर्तमान नानोसेकेन्ड र सम्पन्न भएका चरण संख्या।
- `advance` / `advance_ns`: समय अन्तराल वा नानोसेकेन्ड संख्याअनुसार अगाडि बढाउँछ, स्याचुरेटिङ जोडद्वारा।
- `step_tick`: दिइएको नानोसेकेन्ड संख्या अगाडि बढाउँछ र चरण संख्या एकले बढाउँछ।
- `Clock::now_ns`: इनहेरेन्ट विधिसँगै उही नामको हुन्छ, र उही पठनमा फर्वार्ड गर्छ।

### फाइलसिस्टम

`MockFs` `FsDriver` पछाडिको शुद्ध इन-मेमोरी कार्यान्वयन हो: मूल डाइरेक्टरी `/` हो, पथहरू `/` र `\` अनुसार टुक्रा पारिन्छन् र `.` तथा `..` समाधान गरिन्छन्, प्रत्येक खोलिएको फाइल एउटा ह्यान्डलसँग सम्बन्धित हुन्छ, र डाइरेक्टरी सूची नामअनुसार क्रमबद्ध गरिन्छ। `MockFile` नम्बर भएको ह्यान्डल हो, जसले `Debug` कार्यान्वयन गर्छ।

- खोल्दा `direct`, `create`, `create_new` र `truncate` जाँच गरिन्छ; पितृ पथ डाइरेक्टरी हुनुपर्छ, एक्सक्लुसिभ सिर्जनामा पहिले नै ओगटिएको नाम (झुन्डिएको सिम्बोलिक लिङ्कसहित) भेटिए `AlreadyExists` फर्काइन्छ, र अन्तिम भागको लिङ्क पछ्याइँदैन।
- केवल थपेर खोल्दा लेखन अनुमति प्राप्त हुन्छ, लेखन सधैँ फाइलको अन्त्यमा हुन्छ; नयाँ फाइल सिर्जना गर्दा कलरले दिनुभएका अनुमति बिटहरू प्रयोग गरिन्छन्, होस्टको umask लागू हुँदैन; पुनः खोल्दा पहिलेका अनुमतिहरू परिवर्तन हुँदैनन्।
- पढाइ-लेखाइमा खोल्दाको मोडअनुसार अनुमति जाँच गरिन्छ; थप लेखन फाइलको अन्त्यमा हुन्छ; खाली नभएको लेखनले फाइललाई शून्यसम्म विस्तार गर्छ; खाली लेखनले शून्य फर्काउँछ, लम्बाइ र समय-मुहर अपरिवर्तित रहन्छ; `file_alloc` ले केवल क्षमता आरक्षण गर्छ; `file_set_len` ले लम्बाइ समायोजन गर्छ; ठेगाना स्पेसभन्दा बाहिरको लम्बाइ अस्वीकार गरिन्छ, र आरक्षण असफल भए मेमोरी अपर्याप्त भन्ने फर्काइन्छ।
- दर्ता गरिएका मूल ह्यान्डलहरू दर्ता गर्दाको खोल्ने मोड र inode जीवित नै रहन्छन्; तिनलाई एकपटक मात्र सम्हाल्न सकिन्छ, र सम्हालेपछि बन्द गर्दा मूल सन्दर्भ रिहा हुन्छ।
- डाइरेक्टरी अपरेसनहरूले सिर्जना, पुनरावर्ती सिर्जना, फाइल मेटाउने, खाली डाइरेक्टरी मेटाउने, पुनर्नामकरण, डाइरेक्टरी सिंक र सूचीकरण समेट्छन्; मूल डाइरेक्टरी मेटाउन वा पुनर्नामकरण गर्न सकिँदैन, र पुनर्नामकरणले डाइरेक्टरीलाई आफ्नै उप-वृक्षभित्र सार्न सक्दैन।
- पथ मान्य UTF-8 नहुनु, दायरा ठेगाना-स्थानबाट बाहिर जानु, डाइरेक्टरी खाली नहुनु जस्ता अवस्थाहरू सम्बन्धित `io::ErrorKind` मा म्याप गरिन्छन्।

`FsDriver` को सहसंबद्ध प्रकार `File` `MockFile` हो, विधिहरूमा `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, र `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` हुन्।

`SendFileDriver` को `send_file_raw` ले सिमुलेटेड फाइलबाट तोकिएको दायरा पढ्छ र स्ट्रिम इन्डपोइन्टमा लेख्छ, र वास्तविक बाइट संख्या फर्काउँछ।

### बफर पूल र सकेट

`MockBufPool` `NetDriver::buf_pool_new` द्वारा सिर्जना गरिन्छ, र निश्चित संख्याका शून्य-इनिशियलाइज्ड ब्लकहरू राख्छ।

- `total_cap` / `buf_len` / `free_cnt`: कुल ब्लक संख्या, प्रत्येक ब्लकको बाइट संख्या, र हालको खाली संख्या।
- ब्लक लिने असफल `ENOBUFS` प्रतिवेदन गर्छ, संक्रमित परिमितता पनि एउटै त्रुटित पुग्छ; `buf_acquire` र हरेक हस्तगृहीत प्राप्त बाटोले एउटै संक्रमण काउन्टर बाँड्छन्, त्यसैले UDP हस्तगृहीत प्राप्तको पूल परिमितता mock मा पनि देखिन्छ।
- `MockManagedBuf` उधारोमा लिइएको ब्लक हो: `as_slice` ले इनिशियलाइज भइसकेको प्रिफिक्स दिन्छ, `cap` ले पूरा ब्लकको क्षमता दिन्छ, र यसले `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` र `SetLen` कार्यान्वयन गर्छ; विनाश (drop) हुँदा ब्लक पूलमा फर्काइन्छ।

`MockSock` ड्राइभरमा दर्ता भएको सकेट ह्यान्डल हो। `MockUnboundSock` ड्राइभरले खुलेको तर अझ इभेन्ट लूपमा दिइएको ह्यान्डल हो; `sock_adopt` ले ड्राइभर र स्वामी थ्रेड जाँछ, बाहिरको ह्यान्डल `Unsupported` प्रतिवेदन गर्छ; स्वीकृत तर न-लिनिएका ह्यान्डलहरू यो थ्रेडमा वा अर्को थ्रेडमा खारेज भए, एन्डप्योइन्ट नम्बर ड्राइभरको साझा छाडा कतारमा लेखिन्छ, ड्राइभरले अर्को चरणमा छाड्छ, `UnboundSock` को `Send` र रेखीय स्वामित्व कार्यान्वयन अनुसार।

`NetDriver` का विधिहरूमा `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` र `sock_close` छन्; मानक लाइब्रेरीका सकेटबाट लिने दुई विधिले `Unsupported` फर्काउँछन्।

`TcpDriver` ले `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` र `tcp_shutdown` लाई ओभरराइट गर्छ; `tcp_connect_with` ले पहिले कनेक्सन स्थापना गरेर पछि बफर पठाउँछ। वाइल्डकार्ड लिसनिङले स्वीकारिएका कनेक्सनहरूमा क्लाइन्टले डायल गर्‍यौं लक्ष्यलाई स्थानीय ठेगाना मानिन्छ; अस्थायी पोर्टहरू सकिएपछि बाइन्ड गर्दा `AddrInUse` फर्काइन्छ। `listen` नबोलाएको स्ट्रिम सोकेटमा accept गर्‍यो `InvalidInput` सँग पूरा हुन्छ।

`UdpDriver` ले `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` र `udp_send_gso` लाई ओभरराइड गर्छ; साथै ननब्लकिङ `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` र `try_send_gso` पनि उपलब्ध छन्। `udp_recv_meta_from` र थोक पथहरूले एउटै मेटाडेटा रिपोर्ट गर्छन्: `len` प्राप्ति बफरको क्षमताभन्दा बढी हुँदैन, `truncated` ले डेटाग्राम काटिएको जनाउँछ, र सेगमेन्ट आकार तथा ECN बिटहरू जस्ताका तस्तै राखिन्छन्; डिफल्ट `udp_recv_managed_from` ले `buf_acquire` मार्फत ब्लक लिन्छ र अन्य म्यानेज्ड ब्लक-टेकहरूसँग साझा गरिएका ब्लकहरू सकिएपछि इन्जेक्सन गर्छ। डिफल्ट सेगमेन्टेड लोड 1472 बाइट हो, डेटाग्रामका अस्थायी पोर्टहरू 50000 बाट विनियोजित हुन्छन्, र सकिएपछि बाइन्डिङले `AddrInUse` रिपोर्ट गर्छ।

`UdsDriver` ले `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` र `uds_shutdown` समेट्छ; पथ-लिसन तालिकाले एउटै पथमा एक पटक मात्र बाइन्ड गर्न सकिने सुनिश्चित गर्छ, र स्थानीय ठेगानालाई अनिर्दिष्ट ठेगानाद्वारा प्रतिनिधित्व गरिन्छ।

### विस्तारित च्याओस सिमुलेसन

- `ExtChaosCfg` र `ExtChaosStat`: क्रमशः डाइरेक्टरी वाच ओभरफ्लो (`watch_overflow_pct`), वाच पुनःक्रमण (`watch_reorder_pct`), बाइट-लक द्वन्द्व (`lock_conflict_pct`), UDS ह्यान्डल कोटाको माथिल्लो सीमा (`handle_quota_cap`) र कन्ट्रोल मेसेज ट्रंकेशन (`cmsg_trunc_pct`) इन्जेक्ट गर्छन्।
- कभरेज सम्झौता: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, हार्ड लिङ्क, सिम्बोलिक लिङ्क, रेञ्ज लक, टाइमस्ट्याम्प र भेक्टर पढाइ-लेखाइ), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` र `TtyDriver`, सबैलाई एकल-कोर र सिस्टम कलरहित राखिएको छ तथा Miri को कडा जाँचसँग अनुकूल बनाइएको छ।
- सम्बन्धित ह्यान्डलहरू: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` ले उक्त pid को `MockSpawnRecord` फिर्ता गर्छ, जसमा प्रोग्राम, प्यारामिटरहरू, वातावरण, कार्य डायरेक्टरी, विरासतमा प्राप्त ह्यान्डलहरू, पठाइएका सिग्नलहरू र सस्पेन्डेड अवस्था दर्ज हुन्छन्।

## प्रदर्शन मूल्याङ्कन विवरण

${ ./bench/detail.md }
