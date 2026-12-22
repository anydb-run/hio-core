# hio_mock

hio का निर्धारणी चैस बैकएंड, एक-कोर इवेंट लूप के लिए पुनरुत्पादनीय विफलता इंजेक्शन, शुद्ध-मेमोरी फाइल सिस्टम और नेटवर्क, तथा हाथ से आगे बढ़ाई जाने वाली घड़ी प्रदान करता है। यह सम्पन्नता-आधारित ऑपरेशन के सबमिट, सम्पन्न, रद्द और पुनर्प्राप्ति को एक ही परीक्षण लूप में रखता है, जिससे ज़ीरो-कॉपी, बफ़र लोन और पेज पुनर्प्राप्ति जैसे पथ बिना असली कर्नेल के बार-बार सत्यापित किए जा सकें।

## प्रदर्शन मूल्यांकन

${ ./bench.md }

## मुख्य विशेषताएँ

- एकल-कोर त्रुटि-निवेश: सभी कार्यों को एक ही थ्रेड के ड्राइवर में कतार में रखा जाता है, सीड के अनुसार अव्यवस्थित पूर्णन, छोटियाँ संचरण, प्रबंधित बफ़र सतह और देर-से-आने वाला पूर्णन निवेशित किए जाते हैं।
- पेजित स्लॉट टेबल: `PagedSlab` 4KB पेज में 64 गतिमान स्लॉट समाविष्ट करता है; पूर्णतः खाली पेज घातांकीय गतिशील माध्यनिक स्तर के अनुसार आवधिक पुनर्प्राप्ति या हस्तचालित पुनर्प्राप्ति पर मुक्त किए जाते हैं; पुनर्प्राप्ति `gen_floor` को ऊपर उठाती है, देर से आने वाला पूर्णन पुनर्वापरित स्लॉट पर नहीं गिरता।
- दो-चरण ज़ीरो-कॉपी: `tcp_send_zc` पहले `MORE` सहित सम्पन्नता प्राप्त करता है, बफ़र अभी भी कर्नेल के पास रहता है, तब `NOTIF` टास्क को जागृत करता है और वही ब्लॉक वापस सौंपता है; टास्क त्याग दिया जाए तो, `hio_slab::RawGuard` टोकन स्वामित्व को स्लॉट में छोड़ता है, सूचना आने पर ही रिहा होता है।
- क्षमता संरेखण: `cap()` केवल वास्तविक कार्यान्वयन की क्षमता ही घोषित करता है, मेमोरी नेटवर्क में कर्नेल TLS विवरणक नहीं है, इसलिए `ktls` झूठा है।
- शुद्ध-मेमोरी बैकएंड: `MockFs` डायरेक्टरी ट्री और फ़ाइल सामग्री को संग्रहीत करता है; `MockNet` बाइट रिंग द्वारा स्ट्रीम एंडपॉइंट्स को जोड़ता है। डेटाग्राम बैच भेजने-प्राप्त करने, खंडित अनलोडिंग, कनेक्टेड भेजने-प्राप्त करने (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL और स्पष्ट कंजेशन नोटिफ़िकेशन (ECN) बिट्स का समर्थन करते हैं।
- ममोरी-स्थिति सिग्नल इंजेक्शन: `SignalState` स्लॉट फ्री-लिस्ट द्वारा `MockSignal` मॉनिटरिंग बनाए रखता है, `inject_signal` तथा `inject_signal_err` सिग्नल बितमैप के अनुसार लैच-डिलीवरी और फॉल्ट करते हैं; क्रमिक `await` के बीच कोई इवेंट नष्ट नहीं होता, न सिस्टम कॉल न परमाणु निर्देश आवश्यक।
- हस्तचालित घड़ी: `MockClock` ऑपरेटिंग-प्रणाली समय नहीं पढ़ता, परीक्षण लूप चरण-दर-चरण इसे अग्रसर करता है, प्रत्येक चरण में ठीक एक मिलीसेकंड आगे बढ़ता है।
- सीड पुनरुत्पादनशील: समान `ChaosCfg` सीड से समान त्रुटि-क्रम उत्पन्न होता है, गणक और स्लॉट-पेज परिवर्तनों को क्रमशः तुलना की जा सकती है।

## फ़ाइल व्यवस्था

| फ़ाइल                    | सामग्री                                                                                       |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | मॉड्यूल निर्यात, सार्वजनिक अंटरफ़ेस सभी पैकेज-मूल से आयातित होते हैं।                         |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` और रैंडम स्ट्रीम।                              |
| `src/clock.rs`           | `MockClock` तथा प्रति-मिलीसेकंड नैनोसेकंड स्थिरांक।                                           |
| `src/wake.rs`            | `MockWake`, थ्रेड-स्थानीय जागरण पंजीकरण व ड्राइवर क्रमांक।                                    |
| `src/signal.rs`          | `SignalState`, `MockSignal` तथा सिग्नल स्लॉट फ्री-लिस्ट।                                |
| `src/topo.rs`            | `MockTopo` तथा स्थिर 12 प्रोसेसर विन्यास।                                                     |
| `src/fs/`                | `MockFs` का शुद्ध-मेमोरी डायरेक्टरी ट्री और `MockFile` हैंडल।                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` और `FsBulkDirDriver` का मेमोरी कार्यान्वयन।                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` व `MockUnboundSock`।                   |
| `src/net_ext.rs`         | `NetExtDriver` का ट्यूनिंग, पीकिंग और हैशिंग डेटाग्राम।                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` और `TtyDriver` का अनुकरण, साथ ही `MockSpawnRecord` / `MockShm` / `MockRawGuard`। |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` और `UdsHandlePassDriver` का अनुकरण। |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` और एक्सटेंशन फ़ॉल्ट इंजेक्शन काउंटर।                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, ऑपरेशन कतार और विभिन्न असिंक टास्क।                        |
| `examples/mock_chaos.rs` | पूर्ण प्रदर्शन: टोपोलॉजी, शून्य-कॉपी, रद्दीकरण, फ़ाइल, किराये-बफ़र, पेज पुनर्प्राप्ति व घड़ी। |

## प्रयोग व अंटरफ़ेस

```rust
//! एक-सूत्र पर निर्धारणी चैस बैकएंड चलाएँ: सिम्युलेटेड टोपोलॉजी का पता लगाएँ, दो-चरण ज़ीरो-कॉपी भेजें,
//! कर्नेल बफ़र अभी भी धारण करता है तो future को रद्द करें, सिम्युलेटेड फाइल को सिम्युलेटेड सॉकेट में स्ट्रीम करें,
//! होस्टेड रिसीव बफ़र किराए पर लें और 4KB स्लॉट पेज को संकुचित करें।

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

/// पुनरुत्पादनीय विफलता स्ट्रीम का बीज।
const SEED: u64 = 0x5eed_cafe;
/// ज़ीरो-कॉपी प्रदर्शन का भार।
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// सिम्युलेटेड फाइल में लिखने का भार।
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// होस्टेड रिसीव में भेजने का भार।
const MANAGED_TEXT: &[u8] = b"managed receive";
/// एक सिम्युलेटेड मिलीसेकंड का नैनोसेकंड मान।
const NS_PER_MS: u64 = 1_000_000;
/// पेज संकुचन प्रदर्शन में सबमिट किए गए स्लॉट संख्या, दो 4KB पेज से अधिक।
const BURST_CNT: usize = 130;

/// लूप स्टेप के बीच `fut` को पोल करें, जब तक सम्पन्न न हो जाए।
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

/// 12 CPU, दो नोड की टोपोलॉजी और एक बार कोर प्लेसमेंट छापें।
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

/// दो-चरण ज़ीरो-कॉपी भेजना चलाएँ और वही ब्लॉक बफ़र वापस सौंपें।
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // प्रथम चरण: कर्नेल `MORE` डिलीवर करता है और बफ़र सुरक्षित रखता है।
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // द्वितीय चरण: `NOTIF` future को जागृत करता है और वही ब्लॉक बफ़र वापस सौंपता है।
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

/// कर्नेल अभी भी बफ़र धारण करता है तो ज़ीरो-कॉपी future को त्यागें।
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

  // future लुप्त हो चुका है, परंतु स्लॉट अभी भी बफ़र धारण करता है।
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

/// सिम्युलेटेड फाइल में लिखें, स्थान आरक्षित करें और उसे सिम्युलेटेड सॉकेट में स्ट्रीम करें।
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

/// होस्टेड रिसीव बफ़र किराए पर लें और इंजेक्टेड क्षय को सहन करें।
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

/// कुछ स्लॉट पेज भरें, फिर निष्क्रिय पेज को आवंटक को वापस सौंपें।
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
  // ' पुनर्प्राप्त पेज की विलंबित सम्पन्नता का आना और त्याग दिया जाना देखें।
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

/// दो घड़ियाँ पढ़ें और ड्राइवर समय को हाथ से आगे बढ़ाएँ।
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

/// चैस इंजन द्वारा संकलित काउंटर छापें।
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

पूर्ण रूप से चलने योग्य डेमो के लिए [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) देखें।

## अंटरफ़ेस

### ड्राइवर व प्लेटफ़ॉर्म

`MockPlatform` `Platform` को कार्यान्वित करता है: `probe_topo` से `MockTopo` लौटता है, `new_driver` से ड्राइवर व जागरण हैंडल लौटता है; सहसंबद्ध प्रकार `Topo`, `Wake` व `Driver` क्रमशः `MockTopo`, `MockWake` व `MockDriver` हैं।

`MockDriver` समूचे परीक्षण-लूप की अवस्था धारण करता है, केवल उस थ्रेड पर ही उपयोग किया जा सकता है जिसने इसे बनाया है।

- `new` / `with_chaos`: `DriverCfg` के अनुसार एक शांत ड्राइवर बनाता है, या स्पष्ट कैओस कॉन्फ़िगरेशन के साथ; दोनों ही `Rc<Self>` और `MockWake` लौटाते हैं। अमान्य `DriverCfg` जियॉमेट्री को किसी भी ड्राइवर स्थिति पंजीकृत होने से पहले ही `InvalidInput` के साथ अस्वीकार कर दिया जाता है।
- `tick`: रोक-कतार को गतिमान-सूची में भेजता है व एक चरण अग्रसर करता है, वर्तमान चरण में पूर्ण किए गए कार्यों की संख्या लौटाता है।
- `advance_clock` / `now_ns`: हस्तचालित अग्रसरन या सिमुलित समय पढ़ना।
- `chaos_stat`: गणक स्नैपशॉट प्राप्त करना।
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: गतिमान स्लॉट संख्या, 4KB पेज संख्या, शृंखला-आरंभ व कुल पुनर्प्राप्त पेज संख्या।
- `raw_wait_slot_cnt`: मूल रेडी-वेटिंग स्लॉट की संख्या; शून्य का अर्थ है कि कोई स्लॉट लीक नहीं हुई है।
- `tcp_pair` / `uds_pair`: एक जोड़ा जुड़े प्रवाह-अंत बिंदुओं का निर्माण।
- `set_direct_io`: बिना बफ़र के खोलने को स्वीकार करने का चयन करें।
- `take_wake_cnt` / `take_wake_record`: स्थानीय जागरण रिकॉर्ड पढ़ व शून्य करना; दूसरा अंतिम बार मालिक-थ्रेड द्वारा `wake_from_core` के माध्यम से दर्ज स्रोत-कोर भी लौटाता है।
- `Clock` कार्यान्वित करता है: `now_ns` सिमुलित घड़ी पर अगेरी करता है।
- `IoDriver` कार्यान्वयन: `flush_submit` अस्थायी कतार को स्थानांतरित करता है, `submit_wait` केवल एक вирचुअल स्टेप आगे बढ़ाता है और `timeout` को अनदेखा करता है, `reclaim_idle` निष्क्रिय पेज को तुरंत पुनर्प्राप्त करता है, `local_wake` इस लूप के लिए जागृति हैंडल लौटाता है। mock वास्तविक टास्क को park नहीं करता: नेटवर्क और फाइल स्थिति दोनों मालिक टास्क के हैं, दो स्टेप के बीच ऑपरेशन सम्पन्न करने वाला कोई बाह्य स्रोत नहीं है; दूर-जागृति केवल मालिक टास्क को `unpark` करती है, अवलोकन के लिए वास्तविक park आवश्यक है। वास्तविक ब्लॉकिंग निर्धारणीता भी नष्ट कर देगा और Miri की जांच असंभव कर देगा, इसलिए प्रतीक्षा प्रतीकत्व को कॉलर को सम्पन्नता का पोलिंग करके फिर से आगे बढ़ाने की आवश्यकता होती है, कर्नेल `submit_wait` की ब्लॉकिंग प्रतीकत्व के रूप में समझा नहीं जा सकता।
- साथ-ही `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` व `FsDriver` कार्यान्वित करता है, फ़ाइल व सॉकेट अनुरोधों को एक ही गतिमान-सूची में रखता है।

### भ्रमण-विन्यास व गणक

`ChaosCfg` त्रुटि-दर का वर्णन करता है; प्रतिशत क्षेत्र `with_*` विधि से सेट करने पर 100 तक कटा जाता है।

- `seed`: पुनरुत्पादनीय यादृच्छिक धारा का बीज।
- `reorder_pct`: पूर्णन-अव्यवस्था का प्रतिशत।
- `short_io_pct`: संचरण की कटौती का प्रतिशत।
- `short_max_len`: छोटियाँ संचरण का अधिकतम बाइट-मात्रा।
- `enobufs_pct`: प्रबंधित बफ़र आवंटन विफलता का प्रतिशत।
- `zc_notif_delay_max`: ज़ीरो-कॉपी नोटिफ़िकेशन से पहले अधिकतम विलंब टैक्ट की संख्या; टाइप द्वारा गारंटी कि यह शून्य नहीं है।
- `stale_cqe_pct`: देर-से-आने वाले पूर्णनों को छोड़ने का प्रतिशत।
- `reclaim_every_tick`: कितने प्रहारों के अंतराल पर नैरामी पेज पुनर्प्राप्त हों, शून्य = बंद।
- `new`: शांत विन्यास, कोई त्रुटि निवेशित नहीं; `Default` का अर्थ `new(0)` के बराबर।
- `stress`: उच्च-तीव्रता विन्यास, अव्यवस्था 40%, छोटियाँ संचरण 35%, छोटों का छत 64 बाइट, सतह 15%, सूचना विलंब 3 प्रहार, देरी 30%, हर 16 प्रहार पुनर्प्राप्ति।
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: क्रमशः संबंधित क्षेत्रों की अधिलेखन।

`ChaosStat` काउंटर संग्रहित करता है: `submit_cnt` सबमिट संख्या, `complete_cnt` सम्पन्नता संख्या, `reorder_cnt` क्रम-उलटाई संख्या, `short_io_cnt` छोटे ट्रांसफर संख्या, `enobufs_cnt` क्षय बार (पूल क्षय और इंजेक्टेड क्षय दोनों शामिल), `zc_more_cnt` `MORE` सहित प्रथम सम्पन्नता संख्या, `zc_notif_cnt` सूचना सम्पन्नता संख्या, `cancel_cnt` संचालन-धारा में टास्क त्याग संख्या, `orphan_drop_cnt` रिहा अनाथ स्लॉट संख्या (सम्पन्नता पर रिहा किए गए अनाथ स्लॉट और किसी भी टास्क विनाश पर रिहा किए गए अनाथ एंडपॉइंट दोनों शामिल), `stale_cqe_injected_cnt` इंजेक्टेड विलंबित सम्पन्नता संख्या, `stale_cqe_ignored_cnt` त्यागित विलंबित सम्पन्नता संख्या, `reclaim_page_cnt` पुनर्प्राप्त पेज संख्या।

`is_enobufs` निर्धारित करता है कि त्रुटि इंजेक्टेड क्षय है या नहीं: वर्गीकरण `OutOfMemory`, तथा प्रणाली कोड इंजेक्शन चिह्न `105` के बराबर। त्रुटि मान शून्य आवंटन, पूल क्षय और इंजेक्टेड क्षय दोनों एक ही त्रुटि लौटाते हैं।

### टोपोलॉजी

`MockTopo` 2 असंगत स्मृति-प्रसंस्करण (NUMA) नोड का अनुकरण करता है, प्रत्येक नोड में 2 प्रदर्शन-कोर व 2 ऊर्जा-दक्षता कोर होते हैं, प्रत्येक प्रदर्शन-कोर के 2 ओवरथ्रेडिंग भाई, कुल 12 तर्कसंमत प्रोसेसर।

- `new` / `with_cpu_li` / `Default`: मानक विन्यास निर्माण, या आवोहक द्वारा दिए प्रोसेसर-सूची के अनुसार निर्माण।
- `reset_pin`: वर्तमान थ्रेड का कोर-बाइंडिंग रिकॉर्ड साफ़ करना।
- `Topology`: `probe` से स्थिर विन्यास लौटता है, `allowed_cpu_li` प्रोसेसर-सूची देता है, `pin_current` वर्तमान प्रोसेसर दर्ज करता है, `pin_verify` रिकॉर्ड सत्यापित करता है।

### जागरण

`MockWake` क्रॉस-थ्रेड जागरण हैंडल है, `RemoteWake` कार्यान्वित करता है।

- `wake` / `wake_from_core`: मालिक-थ्रेड पर गणक जोड़ता है, `wake_from_core` साथ-ही स्रोत-कोर दर्ज करता है; अन्य थ्रेड पर दोनों केवल `Thread::unpark` कॉल करते हैं, पंजी-तालिका नहीं बदलते।
- ड्राइवर विनाश के बाद पहुँचने वाला जागरण पंजी-आइटम पुनर्निर्माण नहीं करता, थ्रेड-स्थानीय पंजी-तालिका अवशेषित नहीं रहती।
- `MockDriver::take_wake_record` गणक व अंतिम स्रोत-कोर पढ़ व शून्य करता है; `take_wake_cnt` केवल गणक लौटाता है, वही रिकॉर्ड शून्य भी करता है।

### घड़ी

`MockClock` ऑपरेटिंग-प्रणाली समय न पढ़ने वाली एकानुक्रमी घड़ी है।

- `new`: शून्य-समय पर तत्स्थ।
- `now_ns` / `tick_cnt`: वर्तमान नैनोसेकंड-मात्रा व पूर्ण चरण-संख्या।
- `advance` / `advance_ns`: समय-अंतराल या नैनोसेकंड-मात्रा में अग्रसरन, संतृप्ति-समावेशन।
- `step_tick`: निर्दिष्ट नैनोसेकंड-मात्रा अग्रसर कर चरण-गणक में एक जोड़ता है।
- `Clock::now_ns`: स्वयं-समरूप विधि के समान नाम, उसी पठन पर अगेरी।

### फ़ाइल प्रणाली

`MockFs` `FsDriver` के पीछे शुद्ध-स्मृति कार्यान्वयन है: मूल-निर्देशिका `/`, मार्ग `/` व `\` से विभाजित कर `.` व `..` समाधान, प्रत्येक खुली फ़ाइल का एक हैंडल, निर्देशिका-सूची नामानुक्रमित। `MockFile` क्रमांकित हैंडल है, `Debug` कार्यान्वित करता है।

- खोलते समय `direct`, `create`, `create_new` और `truncate` की जाँच की जाती है; पैरेंट पाथ एक डायरेक्टरी होना अनिवार्य है, एक्सक्लूसिव क्रिएशन में पहले से उपयोग में आ रहे नाम (डैंग्लिंग सिम्बोलिक लिंक सहित) पर `AlreadyExists` लौटाया जाता है, और अंतिम सेगमेंट के लिंक को फ़ॉलो नहीं किया जाता है।
- केवल ऐपेंड मोड में खोलने पर भी लिखने की अनुमति मिल जाती है, और लिखाई हमेशा फ़ाइल के अंत में होती है; नई फ़ाइल बनाने पर कॉलर द्वारा दिए गए परमिशन बिट्स का उपयोग किया जाता है, होस्ट का umask लागू नहीं होता, और दोबारा खोलने पर मौजूदा परमिशन में कोई परिवर्तन नहीं होता।
- पढ़ने-लिखने की अनुमति खोलते समय के मोड के अनुसार जाँची जाती है; ऐपेंड लिखाई फ़ाइल के अंत में होती है; गैर-शून्य लिखाई फ़ाइल को ज़ीरो-एक्सटेंड करती है; शून्य लिखाई पर शून्य लौटाया जाता है और लंबाई तथा टाइमस्टैम्प अपरिवर्तित रहते हैं; `file_alloc` केवल क्षमता आरक्षित करता है; `file_set_len` लंबाई समायोजित करता है; एड्रेस स्पेस से अधिक लंबाई अस्वीकृत की जाती है, और आरक्षण विफल होने पर मेमोरी की कमी लौटाई जाती है।
- पंजीकृत रॉ हैंडल पंजीकरण के समय के खोलने के मोड और inode की जीवित स्थिति को बनाए रखता है, इसे केवल एक बार टेकओवर किया जा सकता है, और टेकओवर के बाद बंद करने पर मूल रेफ़रेंस रिलीज़ हो जाता है।
- निर्देशिका-कार्य निर्माण, पुनरावृत्ती-निर्माण, फ़ाइल-निवारण, खाली-निर्देशिका-निवारण, पुनर्नामकरण, निर्देशिका-सिंक व सूची-बद्धन को ढकते हैं; मूल-निर्देशिका को न मिटाया जा सकता है न पुनर्नामकरण; पुनर्नामकरण निर्देशिका को स्वयं के उपवृक्ष में नहीं ले जा सकता।
- मार्ग वैध UTF-8 न हो, सीमा-ओवरफ़्लो पता-क्षेत्र, निर्देशिका गैर-शून्य आदि परिस्थितियों को संबंधित `io::ErrorKind` में रूपांतरित किया जाता है।

`FsDriver` का संबंधित प्रकार `File` है `MockFile`, विधियाँ शामिल `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, तथा `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।

`SendFileDriver` का `send_file_raw` सिमुलित फ़ाइल से निर्दिष्ट अंतराल पढ़कर प्रवाह-अंत बिंदु में लेखन करता है, वास्तविक बाइट-मात्रा लौटाता है।

### बफ़र पूल व सॉकेट

`MockBufPool` `NetDriver::buf_pool_new` से निर्मित होता है, निश्चित संख्या शून्य-आरंभित ब्लॉक संग्रहित करता है।

- `total_cap` / `buf_len` / `free_cnt`: कुल ब्लॉक, प्रति-ब्लॉक बाइट, वर्तमान निःशुल्क संख्या।
- ब्लॉक प्राप्ति विफलता `ENOBUFS` रिपोर्ट करती है, इंजेक्टेड क्षय भी उसी त्रुटि तक पहुँचती है; `buf_acquire` सभी होस्टेड रिसीव पथों के साथ एक ही इंजेक्शन काउंट साझा करता है, इसलिए UDP होस्टेड पैकेट प्राप्त का पूल क्षय mock में भी दृश्यमान है।
- `MockManagedBuf` किराये पर दिया गया ब्लॉक है: `as_slice` आरंभित प्रीफ़िक्स देता है, `cap` सम्पूर्ण-ब्लॉक क्षमता, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` व `SetLen` कार्यान्वित; विनाश पर ब्लॉक को पूल को वापस सौंपता है।

`MockSock` ड्राइवर पर दर्ज सॉकेट हैंडल है। `MockUnboundSock` ड्राइवर द्वारा खोला पर अभी इवेंट लूप को सौंपा नहीं गया हैडल है; `sock_adopt` ड्राइवर और मालिक टास्क की सत्यापन करती है, विदेशी हैंडल `Unsupported` रिपोर्ट करता है; स्वीकृत परंतु अपनाने-न-वाले हैंडल चाहे इस टास्क में विनाश हो चाहे किसी अन्य टास्क में, दोनों में एंडपॉइंट नंबर ड्राइवर की साझा रिहाई कतार में लिखा जाता है, जिसे ड्राइवर अगले स्टेप में रिहा करता है, `UnboundSock` का `Send` और रेखीय स्वामित्व अनुबंध का पालन करते हुए।

`NetDriver` की विधियाँ: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` व `sock_close`; मानक-पुस्तकालय सॉकेट से हस्तान्तरण की दोनों विधियाँ `Unsupported` लौटाती हैं।

`TcpDriver` निम्नलिखित को ओवरराइड करता है: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` और `tcp_shutdown`; `tcp_connect_with` पहले कनेक्ट करता है फिर बफ़र भेजता है। वाइल्डकार्ड लिसनिंग द्वारा स्वीकार किए गए कनेक्शन में क्लाइंट के डायल-आउट लक्ष्य को स्थानीय पता माना जाता है; अस्थायी पोर्ट समाप्त होने पर बाइंडिंग `AddrInUse` लौटाती है। `listen` कॉल किए बिना स्ट्रीम सॉकेट पर `accept` निष्पादित करने पर `InvalidInput` के साथ समापन होता है।

`UdpDriver` इनके लिए कवरेज देता है: `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` और `udp_send_gso`; इसके अलावा नॉन-ब्लॉकिंग `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` और `try_send_gso` भी हैं। `udp_recv_meta_from` और बैच पाथ दोनों एक ही मेटाडेटा रिपोर्ट करते हैं: `len` रिसीव बफ़र क्षमता से अधिक नहीं होता, `truncated` चिह्नित करता है कि डेटाग्राम को काट दिया गया था, और सेगमेंट आकार तथा ECN बिट्स को जैसा है वैसा ही रखा जाता है; डिफ़ॉल्ट `udp_recv_managed_from` `buf_acquire` के माध्यम से ब्लॉक लेता है और अन्य मैनेज्ड ब्लॉक-टेकिंग के साथ समाप्ति इंजेक्शन साझा करता है। डिफ़ॉल्ट सेगमेंटेड लोड 1472 बाइट है; डेटाग्राम के लिए अस्थायी पोर्ट 50000 से आवंटित किए जाते हैं, और समाप्त होने पर बाइंडिंग `AddrInUse` रिपोर्ट करती है।

`UdsDriver` में: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` व `uds_shutdown`; मार्ग-निगरान तालिका सुनिश्चित करती है कि एक मार्ग एक ही बार बाइंड हो, स्थानीय पता अप्रतिबद्धित पते से दर्शाया जाता है।

### चॉस सिम्युलेशन विस्तारण

- `ExtChaosCfg` तथा `ExtChaosStat`: क्रमशः डायरेक्ट्री वॉच ओवरफ्लो (`watch_overflow_pct`), अनुक्रम उलटापुछा (`watch_reorder_pct`), बाइट-लॉक संघर्ष (`lock_conflict_pct`), UDS हैंडल क्वाटा सीमा (`handle_quota_cap`) तथा नियंत्रण संदेश कटौती (`cmsg_trunc_pct`) इंजेक्ट करते हैं।
- कवरेंज कॉन्ट्रैक्ट: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (इनोड, हार्ड लिंक, सिमलिंक, रेंज लॉक, टाइमस्टैम्प एवं वेक्टर रीड/राइट), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` तथा `TtyDriver` — समस्त एकल-कोर, बिना सिस्टम कॉल, तथा Miri कठोर जाँच के अनुकूल।
- संबंधित हैंडल: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` इस pid का `MockSpawnRecord` लौटाता है, जिसमें प्रोग्राम, तर्क, परिवेश, कार्य-निर्देशिका, विरासत में मिले हैंडल, भेजे गए सिग्नल और लंबित स्थिति दर्ज होती है।

## प्रदर्शन मूल्यांकन विवरण

${ ./bench/detail.md }
