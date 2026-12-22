# hio_mock

hio चे नियतात्मक चाओस बॅकएंड एकल-कोर इव्हेंट लूपसाठी पुनरुत्पादनक्षम दोष-इंजेक्शन, पूर्णपणे मेमरी-आधारित फाइल सिस्टम व नेटवर्क, तसेच हाताने पुढे नेण्यात येणारे घड्याळ पुरवते. ते पूर्णता-आधारित क्रियांचे सबमिशन, पूर्ण होणे, रद्द करणे व रिक्लेमेशन एकाच चाचणी लूपमध्ये ठेवते, त्यामुळे झिरो-कॉपी, बफर लोन आणि पेज रिक्लेमेशन हे मार्ग खऱ्या कर्नलशिवाय पुन्हा पुन्हा तपासता येतात.

## प्रदर्शन मोजमाप

${ ./bench.md }

## मुख्य वैशिष्ट्ये

- सिंगल-कोअर फॉल्ट इंजेक्शन: सर्व ऑपरेशन्स एकाच थ्रेडच्या ड्रायव्हरवर रांगेत लागतात; seed नुसार आउट-ऑफ-ऑर्डर कम्प्लीशन, शॉर्ट ट्रान्सफर, मॅनेज्ड बफर एक्झॉशन आणि लेट कम्प्लीशन इंजेक्ट केले जातात.
- पेज्ड स्लॉट टेबल: `PagedSlab` 4KB पेजांमध्ये 64 इन-फ्लाइट स्लॉट्स ठेवते; पूर्णपणे रिकामी पेजेस एक्सपोनेंशियल मूव्हिंग ॲव्हरेज वॉटरमार्कनुसार नियतकालिक रिक्लेम किंवा मॅन्युअल रिक्लेमच्या वेळी सोडली जातात; रिक्लेममुळे `gen_floor` वाढतो, त्यामुळे लेट कम्प्लीशन पुनर्वापरलेल्या स्लॉटशी जुळत नाही.
- दोन-टप्प्याची झिरो-कोपी: `tcp_send_zc` सगळ्यांत आधी `MORE` धरलेली पूर्णता घेते, बफर अजून कर्नेलकडे दडखळला असतो, मग `NOTIF` कार्य जागृत करून त्याच ब्लॉक परत देतो; कार्य टाकला गेल्यास, `hio_slab::RawGuard` टोकन मालकी स्लॉटमध्येच ठेवते, सूचना आल्यावरच मुक्त होते.
- शक्ती जुळवणी: `cap()` फक्त खऱ्या अंमलबजावणीच्या शक्ती जाहिर करते, मेमरी नेटवर्ककडे कर्नेल TLS वर्णनकर्ते नात, म्हणून `ktls` खोटे आहे.
- शुद्ध-मेमरी बॅकएंड: `MockFs` मध्ये डायरेक्टरी-ट्री आणि फाइल-प्रमाण संग्रहित असते; `MockNet` बाइट-रिंगद्वारे स्ट्रीम एंडपॉइंट्स जोडते. डेटाग्रामसाठी बॅचमधील पाठवणे-प्राप्त करणे, खंडित अनलोडिंग, कनेक्टेड पाठवणे-प्राप्त करणे (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL आणि स्पष्ट कंजेशन नोटिफिकेशन बिट समर्थित आहेत.
- स्मृती-स्थितीतील सिग्नल इनजेक्शन: `SignalState` ही `MockSignal` मॉनिटरिंग स्लॉट फ्री-लिस्टद्वारे सांभाळते, `inject_signal` व `inject_signal_err` सिग्नल बिटमॅपनुसार डिलिव्हरी व फॉल्ट लॅच करतात, सलग `await` च्या मध्ये इव्हेंट्स गमावले जात नाहीत, सिस्टम कॉल व अॅटमिक इंस्ट्रक्शन्सची आवश्यकता नाही.
- मॅन्युअल क्लॉक: `MockClock` OS वेळ वाचत नाही; टेस्ट लूप स्टेपनुसार पुढे सरकवतो, आणि ड्रायव्हर प्रत्येक स्टेपला ठरलेल्या एक मिलिसेकंदने पुढे जातो.
- seed पुनरुत्पादनीय: तोच `ChaosCfg` seed तीच फॉल्ट सीक्वेन्स निर्माण करतो; काउंटर्स आणि स्लॉट/पेज बदल प्रत्येक वेळी तुलना करता येतात.

## फाइल लेआउट

| फाइल                     | सामग्री                                                                                   |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | मॉड्यूल एक्सपोर्ट्स; सार्वजनिक इंटरफेस सर्व क्रेट रूटमधून इम्पोर्ट होतात.                 |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` आनी यादृच्छिक प्रवाह.                              |
| `src/clock.rs`           | `MockClock` आणि प्रति मिलिसेकंद नॅनोसेकंद कॉन्स्टंट.                                      |
| `src/wake.rs`            | `MockWake`, थ्रेड-लोकल वेक रजिस्ट्रेशन आणि ड्रायव्हर क्रमांक.                             |
| `src/signal.rs`          | `SignalState`, `MockSignal` व सग्नल स्लॉट फ्री-लिस्ट.                                |
| `src/topo.rs`            | `MockTopo` आणि निश्चित 12-प्रोसेसर लेआउट.                                                 |
| `src/fs/`                | `MockFs` चे शुद्ध-मेमरी डायरेक्टरी-ट्री आणि `MockFile` हँडल्स.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` आणि `FsBulkDirDriver` ची मेमरी अंमलबजावणी.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` आणि `MockUnboundSock`.             |
| `src/net_ext.rs`         | `NetExtDriver` चे ट्यूनिंग, पीकिंग आणि हॅशिंग डेटाग्राम.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` आणि `TtyDriver` चे अनुकरण, तसेच `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` आणि `UdsHandlePassDriver` चे अनुकरण. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` आणि विस्तारित त्रुटी-इंजेक्शन गणना.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, क्रिया रांग आनी विविध असंक्रमीत कार्य.                        |
| `examples/mock_chaos.rs` | संपूर्ण डेमो: टोपोलॉजी, झीरो-कॉपी, कॅन्सलेशन, फाइल्स, लीज्ड बफर्स, पेज रिक्लेम आणि क्लॉक. |

## वापर आणि इंटरफेस

```rust
//! एकल थ्रेडवर निश्चित खलबेल्य बॅकएंड चालवा: अनुकरण टॉपॉलॉजी तपासा, दोन-टप्प्याची झिरो-कोपी पाठवण वापरून,
//! कर्नेल अजून बफर धरतो असताना फ्युचर रद्द करा, अनुकरण फाइल अनुकरण सॉकेटमध्ये प्रवाहात पाठवा,
//! व्यवस्थापित ग्रहण बफर लोन करा आनी 4KB स्लॉट पेज आखडा.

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

/// पुनरुत्पादनक्षम खराबी प्रवाहासाठी बीज.
const SEED: u64 = 0x5eed_cafe;
/// झिरो-कोपी डेमोसाठी प्रवाह.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// मॉक फाइलमध्ये लिहिण्यासाठी प्रवाह.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// व्यवस्थापित ग्रहणीत पाठवण्यासाठी प्रवाह.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// अनुकरण मिल्लिसेकंदातील नॅनोसेकंदांची संख्या.
const NS_PER_MS: u64 = 1_000_000;
/// पेज आखडण्याच्या डेमोमध्ये सबमिट केलेले स्लॉट, दोन 4KB पेजपेक्षा जास्त.
const BURST_CNT: usize = 130;

/// लूप पायऱ्यांमधल्या `fut` पोल करत रहा, पूर्ण होईपर्यंत.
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

/// १२ CPU, दोन नोड्सची टॉपॉलॉजी आनी एक कोर प्लेसमेंट प्रिंट करा.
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

/// दोन-टप्प्याची झिरो-कोपी पाठवण चालवा आनी त्याच ब्लॉक बफर परत द्या.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // पहिला टप्पा: कर्नेल `MORE` देवत आनी बफर धरून ठेवतो.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // दुसरा टप्पा: `NOTIF` फ्युचर जागृत करत आनी त्याच ब्लॉक बफर परत देतो.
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

/// कर्नेल अजून बफर धरतो असताना झिरो-कोपी फ्युचर टाकून द्या.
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

  // फ्युचर गेला, पण स्लॉट अजून बफर धरतो.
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

/// मॉक फाइलमध्ये लिहा, जागा राखित करा आनी ती मॉक सॉकेटमध्ये प्रवाहात पाठवा.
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

/// व्यवस्थापित ग्रहण बफर लोन करा आनी इंजेक्ट केलेली कमाली सहन करा.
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

/// काही स्लॉट पेज भरून, सुसक्त पेज अलॉकेटरकडे परत द्या.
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
  // रिक्लेम केलेल्या पेजची उशीरा पूर्णता येऊन टाकली जाई याची वाट पहा.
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

/// दोन घड्याळ वाचून ड्राइव्हर वेळ हाताने चालू करा.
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

/// खलबेल्य इंजिनने गोळा केलेलीं काउंटर प्रिंट करा.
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

पूर्णपणे चालवता येणारा प्रदर्शनात्मक कोड [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) येथे पाहा.

## इंटरफेस

### ड्रायव्हर आणि प्लॅटफॉर्म

`MockPlatform` हा `Platform` लागू करतो: `probe_topo` `MockTopo` परत करतो, `new_driver` ड्रायव्हर आणि वेक हँडल परत करतो; associated types `Topo`, `Wake` आणि `Driver` अनुक्रमे `MockTopo`, `MockWake` आणि `MockDriver` आहेत.

`MockDriver` संपूर्ण टेस्ट लूपची स्टेट धारण करतो; तो फक्त ज्या थ्रेडवर तयार झाला आहे त्या थ्रेडवरच वापरता येतो.

- `new` / `with_chaos`: `DriverCfg` नुसार शांत ड्रायव्हर तयार करा, किंवा स्पष्ट केओस कॉन्फिगरेशनसह तयार करा; दोन्ही पद्धती `Rc<Self>` आणि `MockWake` परत करतात. अवैध `DriverCfg` भूमिती कोणताही ड्रायव्हर अवस्था नोंदवण्यापूर्वीच `InvalidInput` द्वारे नाकारली जाते.
- `tick`: स्टेजिंग क्यू इन-फ्लाइट लिस्टमध्ये पाठवून एक स्टेप पुढे सरकवतो, आणि या स्टेपमध्ये पूर्ण झालेल्या ऑपरेशन्सची संख्या परत करतो.
- `advance_clock` / `now_ns`: मॅन्युअली पुढे सरकवा किंवा सिम्युलेटेड वेळ वाचा.
- `chaos_stat`: काउंटर्सचा स्नॅपशॉट परत मिळवा.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: इन-फ्लाइट स्लॉट्सची संख्या, 4KB पेजांची संख्या, जनरेशन फ्लोअर आणि एकूण रिक्लेम केलेल्या पेजांची संख्या.
- `raw_wait_slot_cnt`: मूळ तयार वाट पाहणाऱ्या स्लॉट्सची संख्या; शून्य असल्यास कोणताही स्लॉट लीक होत नाही.
- `tcp_pair` / `uds_pair`: जोडलेल्या स्ट्रीम एंडपॉइंट्सची एक जोडी तयार करा.
- `set_direct_io`: बेबफर ऑपन स्वीकारायचे की नाही निवडा.
- `take_wake_cnt` / `take_wake_record`: लोकल वेक रेकॉर्ड्स वाचून शून्य करतात; `take_wake_record` हा शेवटचा स्रोत कोअर देखील परत करतो, जो owner thread वर `wake_from_core` द्वारे नोंदवला गेला होता.
- `Clock` लागू करतो: `now_ns` सिम्युलेटेड क्लॉककडे फॉरवर्ड होतो.
- `IoDriver` अंमलबजावणी: `flush_submit` स्टेज रांग हलवतो, `submit_wait` फक्त एक आभासी पायरी चालू करून `timeout` दुर्लक्षित करतो, `reclaim_idle` तत्काळ सुसक्त पेज रिक्लेम करतो, `local_wake` हिलाच लूपकडे संदर्भित वक-हँडल परत देतो. मॉक खऱ्या थ्रेड park करत नाही: नेटवर्क आनी फाइल स्थिती मालक थ्रेडकडे आहेत, दोन पायऱ्यांमधल्या क्रिया पूर्ण करू शकणारा बाह्य स्रोत नाही; रिमोट वक फक्त मालक थ्रेड `unpark` करतो, खऱ्या park केल्यावरच निरीक्षण शक्य. खऱ्या ब्लॉकिंगमुळे निश्चितताही भंगते आनी Miri तपासणीही शक्य होत नाही, म्हणून प्रतीक्षा-समजण्याकडे कळपीकडे पूर्णता पोल करून पुन्हा चालू करणे करावे लागते, कर्नेल `submit_wait` च्या ब्लॉकिंग समजणेनुसार नाही.
- तसेच `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` आणि `FsDriver` लागू करतो, आणि फाइल व सॉकेट रिक्वेस्ट्स एकाच इन-फ्लाइट लिस्टमध्ये रांगेत लावतो.

### काओस कॉन्फिगरेशन आणि काउंटर्स

`ChaosCfg` फॉल्ट रेट्सचे वर्णन करते; टक्केवारी फील्ड्स `with_*` मेथड्सनी सेट करताना 100 पर्यंत क्लॅम्प होतात.

- `seed`: पुनरुत्पादनीय रँडम स्ट्रीमसाठी seed.
- `reorder_pct`: कम्प्लीशन्स आउट-ऑफ-ऑर्डर होण्याचे टक्के.
- `short_io_pct`: ट्रान्सफर शॉर्ट होण्याचे टक्के.
- `short_max_len`: शॉर्ट ट्रान्सफरची कमाल बाइट्स संख्या.
- `enobufs_pct`: मॅनेज्ड बफर अलोकेशन फेल होण्याचे टक्के.
- `zc_notif_delay_max`: झिरो-कॉपी नोटिफिकेशनपूर्वीची कमाल विलंब टिकांची संख्या; प्रकाराद्वारे हे शून्य नसणे खात्रीशीर आहे.
- `stale_cqe_pct`: लेट कम्प्लीशन्स शिल्लक ठेवण्याचे टक्के.
- `reclaim_every_tick`: किती टिक्सने एकदा मोकळी पेजेस रिक्लेम करायची; शून्य म्हणजे बंद.
- `new`: शांत कॉन्फिगरेशन, फॉल्ट्स इंजेक्ट करत नाही; `Default` हे `new(0)` च्या सममूल्य आहे.
- `stress`: उच्च-तीव्रता कॉन्फिगरेशन, आउट-ऑफ-ऑर्डर 40%, शॉर्ट ट्रान्सफर 35%, शॉर्ट ट्रान्सफर मर्यादा 64 बाइट्स, एक्झॉशन 15%, नोटिफिकेशन विलंब 3 टिक्स, लेट 30%, प्रत्येक 16 टिक्सला रिक्लेम.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: संबंधित फील्ड्स एक-एक करून ओव्हरराइड करतात.

`ChaosStat` काउंटर सांभाळते: `submit_cnt` सबमिशन संख्या, `complete_cnt` पूर्णता संख्या, `reorder_cnt` विरूपण संख्या, `short_io_cnt` छोट्या स्थानांतरणांची संख्या, `enobufs_cnt` कमालीची संख्या (पूल कमाली आनी इंजेक्ट केलेली कमाली दोन्ही मोजल्या जातात), `zc_more_cnt` `MORE` धरलेली पहिली पूर्णता संख्या, `zc_notif_cnt` सूचना पूर्णता संख्या, `cancel_cnt` फ्लाइटमध्ये टाकलेले कार्य संख्या, `orphan_drop_cnt` मुक्त केलेले अनाथ स्लॉट संख्या (पूर्णतेच्या वेळी मुक्त केलेले अनाथ स्लॉट आनी कोणत्याही थ्रेडच्या डीस्ट्रък्टरमध्ये मुक्त केलेले अनाकलित एंडपॉइंट्स दोन्ही मोजले जातात), `stale_cqe_injected_cnt` इंजेक्ट केलेल्या उशीरा पूर्णता संख्या, `stale_cqe_ignored_cnt` टाकलेल्या उशीरा पूर्णता संख्या, `reclaim_page_cnt` रिक्लेम केलेले पेज संख्या.

`is_enobufs` त्रुटी इंजेक्ट केलेली कमाली आहे का ते ठरवते: वर्गीकरण `OutOfMemory` मध्ये, आनी सिस्टम कोड इंजेक्शन चिन्ह `105` शी समान. त्रुटी मूल्याला शून्य अलॉकेशन; पूल कमाली आनी इंजेक्ट केलेली कमाली समान त्रुटी परत देते.

### टोपोलॉजी

`MockTopo` 2 NUMA (नॉन-युनिफॉर्म मेमरी ॲक्सेस) नोड्स सिम्युलेट करते; प्रत्येक नोडमध्ये 2 परफॉर्मन्स कोअर्स आणि 2 एफिशियन्सी कोअर्स आहेत, प्रत्येक परफॉर्मन्स कोअरला 2 हायपरथ्रेड सिबलिंग्स आहेत, एकूण 12 लॉजिकल प्रोसेसर.

- `new` / `with_cpu_li` / `Default`: डिफॉल्ट लेआउट तयार करा, किंवा कॉलरने दिलेल्या प्रोसेसर लिस्टनुसार तयार करा.
- `reset_pin`: वर्तमान थ्रेडचे CPU पिनिंग रेकॉर्ड साफ करते.
- `Topology`: `probe` निश्चित लेआउट परत करते, `allowed_cpu_li` प्रोसेसर लिस्ट देते, `pin_current` वर्तमान प्रोसेसर रेकॉर्ड करते, `pin_verify` रेकॉर्ड तपासते.

### वेकअप

`MockWake` हा क्रॉस-थ्रेड वेकअप हँडल आहे, आणि `RemoteWake` लागू करतो.

- `wake` / `wake_from_core`: owner thread वर काउंट वाढवतात; `wake_from_core` स्रोत कोअर देखील रेकॉर्ड करते; दुसऱ्या थ्रेडवर दोन्ही फक्त `Thread::unpark` कॉल करतात आणि नोंदणी टेबल बदलत नाहीत.
- ड्रायव्हर नष्ट झाल्यानंतर येणारे वेकअप्स रजिस्ट्रेशन एंट्रीज पुन्हा तयार करत नाहीत; थ्रेड-लोकल रजिस्ट्रेशन टेबलमध्ये ते अडकून राहत नाहीत.
- `MockDriver::take_wake_record` काउंट आणि सर्वात अलीकडील स्रोत कोअर वाचून शून्य करते; `take_wake_cnt` फक्त काउंट परत करते आणि तीच नोंद शून्य करते.

### क्लॉक

`MockClock` हा OS वेळ न वाचणारा मोनोटोनिक क्लॉक आहे.

- `new`: शून्य क्षणावर थांबते.
- `now_ns` / `tick_cnt`: सध्याची नॅनोसेकंद संख्या आणि एक्झिक्यूट झालेल्या स्टेप्सची संख्या.
- `advance` / `advance_ns`: कालावधी किंवा नॅनोसेकंदांनुसार पुढे सरकवतात; बेरीज सॅच्युरेटिंग होते.
- `step_tick`: दिलेल्या नॅनोसेकंदांनी पुढे सरकवते आणि स्टेप काउंट एकाने वाढवते.
- `Clock::now_ns`: inherent method सारखेच नाव; तेच रीडिंग पुढे देते.

### फाइलसिस्टम

`MockFs` हे `FsDriver` मागील पूर्णपणे इन-मेमरी इम्प्लिमेंटेशन आहे: रूट डिरेक्टरी `/` आहे; पाथ्स `/` आणि `\` ने स्प्लिट होतात आणि `.` व `..` रिझॉल्व्ह होतात; प्रत्येक उघडलेल्या फाइलसाठी एक हँडल असतो; डिरेक्टरी लिस्टिंग नावानुसार सॉर्ट होते. `MockFile` हा क्रमांक असलेला हँडल आहे आणि `Debug` लागू करतो.

- उघडताना `direct`, `create`, `create_new` आणि `truncate` तपासा; पालक पथ निश्चितपणे डायरेक्टरी असले पाहिजे. एक्सक्लुझिव्ह निर्मितीत आधीपासून वापरात असलेले नाव (अटकलेले सिम्बोलिक लिंकसह) आढळल्यास `AlreadyExists` परत करा आणि शेवटच्या लिंकला अनुसरू नका.
- फक्त अॅपेंडमध्ये उघडल्यास लेखनाची परवानगी मिळते आणि लेखन नेहमी फाइलच्या शेवटी होते; नवीन फाइलसाठी कॉलरने दिलेले परवानगी-बिट्स वापरले जातात, होस्टची umask लागू करत नाहीत; पुनरुघडणी केल्याने आधीपासूनची परवानगी बदलत नाही.
- वाचन-लेखनासाठी उघडताना निश्चित केलेल्या मोडनुसार परवानग्या तपासल्या जातात; अॅपेंड लेखन फाइलच्या शेवटी होते; रिकाम्या नसलेले लेखन फाइल शून्यापर्यंत विस्तारित करते; रिकामे लेखन शून्य परत करते आणि लांबी व टाइमस्टॅम्प बदलत नाहीत; `file_alloc` केवळ क्षमता आरक्षित करते; `file_set_len` लांबी समायोजित करते; पत्ता-अवकाशाच्या मर्यादेपलीकडील लांबी नाकारली जाते आणि आरक्षण अपयशी झाल्यास मेमरीअभाव परत केला जातो.
- नोंदवलेले मूळ हँडल नोंदणीवेळीच्या उघडणीच्या मोडमध्ये आणि inode जिवंत असल्यावर टिकून राहते; ते केवळ एकदाच ताब्यात घेता येते आणि ताबा घेतल्यानंतरची बंदी मूळ रेफरन्स मुक्त करते.
- डिरेक्टरी ऑपरेशन्समध्ये create, recursive create, file delete, empty directory delete, rename, directory sync आणि list समाविष्ट आहेत; root directory delete किंवा rename करता येत नाही; rename करताना डिरेक्टरीला तिच्याच subtree मध्ये हलवता येत नाही.
- path वैध UTF-8 नसणे, रेंजने address space overflow होणे, डिरेक्टरी रिकामी नसणे इत्यादी प्रकरणे संबंधित `io::ErrorKind` मध्ये मॅप होतात.

`FsDriver` चो संबंधित प्रकार `File` म्हणजे `MockFile`, पद्धतींमध्ये `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, तशेंच `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` समाविष्ट आहेत.

`SendFileDriver` चा `send_file_raw` सिम्युलेटेड फाइलमधून दिलेली रेंज वाचते आणि स्ट्रीम एंडपॉइंटमध्ये लिहिते, प्रत्यक्ष bytes ची संख्या परत करते.

### बफर पूल आणि सॉकेट्स

`MockBufPool` हे `NetDriver::buf_pool_new` ने तयार होते; ते निश्चित संख्येचे zero-initialized ब्लॉक्स साठवते.

- `total_cap` / `buf_len` / `free_cnt`: एकूण ब्लॉक्स, प्रत्येक ब्लॉकचे bytes आणि सध्याची फ्री संख्या.
- ब्लॉक अधिग्रहण अयर्थ झाल्यास `ENOBUFS` उघडकीस येते, इंजेक्ट केलेली कमालीही त्याच त्रुटीकडे जाते; `buf_acquire` आनी सर्व व्यवस्थापित ग्रहण मार्ग समान इंजेक्शन काउंटर सामायिक करत असल्याने UDP व्यवस्थापित ग्रहण पॅकेट पूल कमाली मॉकमध्येही दिसते.
- `MockManagedBuf` हा लीज्ड ब्लॉक आहे: `as_slice` इनिशियलाइज्ड प्रीफिक्स देते, `cap` संपूर्ण ब्लॉक कॅपॅसिटी देते; तो `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` आणि `SetLen` लागू करतो; destructor च्या वेळी ब्लॉक पूलला परत करतो.

`MockSock` ड्राइव्हरवर नोंदवलेले सॉकेट हँडल आहे. `MockUnboundSock` ड्राइव्हरने उघडलेली पण अजून इव्हेंट लूपकडे दिलेली नसलेली हँडल आहे; `sock_adopt` ड्राइव्हर आनी मालक थ्रेड तपासतो, बाह्य हँडल `Unsupported` उघड करते; स्वीकारलेली पण अनाकलित हँडल, या थ्रेडवरून की दुसऱ्या थ्रेडवरून डीस्ट्रॅक्ट झाली तरी, एंडपॉइंट क्रमांक ड्राइव्हरच्या सामायिक मुक्ती रांगेत लिहिते, ड्राइव्हर पुढच्या पायरीत मुक्त करतो, `UnboundSock` च्या `Send` आनी रेषीय मालकी कराराशी जुळते.

`NetDriver` च्या methods मध्ये `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` आणि `sock_close` आहेत; standard library sockets कडून takeover करणारे दोन methods `Unsupported` परत करतात.

`TcpDriver` मध्ये `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` आणि `tcp_shutdown` ओव्हरराइट केले जातात; `tcp_connect_with` प्रथम कनेक्ट करते आणि त्यानंतर बफर पाठवते. वाइल्डकार्ट लिसनमधून स्वीकारलेल्या कनेक्शनसाठी क्लायंटने डायल केलेले लक्ष्य स्थानिक पत्ता म्हणून वापरले जाते; तात्पुरते पोर्ट संपल्यास बाइंडिंगमध्ये `AddrInUse` येते. `listen` कॉल केलेला नसलेल्या स्ट्रीम सॉकेटवर accept केल्यास `InvalidInput` सह पूर्ण होते.

`UdpDriver` मध्ये `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` आणि `udp_send_gso` यांचे कार्यान्वयन आहे, तसेच नॉन-ब्लॉकिंग `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` आणि `try_send_gso` उपलब्ध आहेत. `udp_recv_meta_from` आणि बॅच पथ एकच मेटाडेटा रिपोर्ट करतात: `len` प्राप्ती बफरच्या क्षमतेपेक्षा जास्त नसते, `truncated` फ्लॅग डेटाग्राम कापले गेल्याचे दर्शवतो, तर सेगमेंट आकार आणि ECN बिट्स त्यांच्या मूळ अवस्थेत राहतात; डीफॉल्ट `udp_recv_managed_from` हे `buf_acquire` द्वारे ब्लॉक घेते आणि इतर मॅनेज्ड ब्लॉक-अॅक्विझिशनशी संपुष्टात आलेल्या इंजेक्शनचा वापर करते. डीफॉल्ट सेगमेंटेड लोड 1472 बाइट्स आहे; डेटाग्रामसाठी तात्पुरती पोर्टे 50000 पासून वाटप केल्या जातात आणि संपल्यास बाइंडिंगवर `AddrInUse` त्रुटी मिळते.

`UdsDriver` खालील methods कव्हर करते: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` आणि `uds_shutdown`; path listen table हे सुनिश्चित करते की एकाच path ला फक्त एकदाच bind करता येईल, आणि local address साठी unspecified address वापरला जातो.

### चाऑस सिमुलेशन विस्तार

- `ExtChaosCfg` व `ExtChaosStat`: अनुक्रमे डायरेक्टरी वॉचिंग ओव्हरफ्लो (`watch_overflow_pct`), रायर्डरिंग (`watch_reorder_pct`), बाइट-लॉक कॉन्फ्लिक्ट (`lock_conflict_pct`), UDS हँडल क्वॉटा मर्यादा (`handle_quota_cap`) व कंट्रोल मेसेज ट्रंकेशन (`cmsg_trunc_pct`) ह्यांचे इन्जेक्शन करतात.
- कवरेज कन्ट्रॅक्ट: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (इनोड, हार्ड लिंक, सिमलिंक, रेंज लॉक, टाइमस्टॅम्प व वेक्टर आयओ), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` व `TtyDriver` — सर्व सिंगल-कोर, सिस्टम-कॉल-मुक्त असून Miri कठोर तपासणीस अनुकूल.
- संबंधित हँडल्स: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` हे त्या pid साठी `MockSpawnRecord` परत करते, ज्यामध्ये प्रोग्राम, पॅरामीटर, एन्व्हायरनमेंट, वर्किंग डायरेक्टरी, वारसा हँडल्स, पाठवलेली सिग्नल आणि पेंडिंग स्थिती नोंदवली जाते.

## प्रदर्शन मोजमाप तपशील

${ ./bench/detail.md }
