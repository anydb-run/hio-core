# hio_mock

hio యొక్క నిర్ణయాత్మక కౌస్‌మస్ బ్యాక్‌ఎండ్, సింగిల్-కోర్ ఈవెంట్ లూప్‌కు ప్రతిరూపణీయ లోప ఇన్‌జెక్షన్, ప్యూర్-ఇన్-మెమరీ ఫైల్ సిస్టమ్‌తో నెట్‌వర్క్, మరియు మాన్యువల్‌గా సాగే క్లక్‌ను అందిస్తుంది. ఇది కంప్లిషన్-ఆధారిత ఆపరేషన్‌ల సబ్‌మిషన్, కంప్లిషన్, రద్దు మరియు రీక్లెయిమ్‌ను ఒకే టెస్ట్ లూప్‌లో చేరుస్తుంది, జీరో-కోపీ, బఫర్ లీజింగ్ మరియు పేజ్ రీక్లెయిమ్ వంటి మార్గాలను నిజమైన కెర్నెల్ లేకుండా పునరావృతంగా ధర్మం చేయడానికి అనుమతిస్తుంది.

## పర్ఫార్మెన్స్ అంచనా

${ ./bench.md }

## మూలం లక్షణాలు

- ఏక-ప్రాసెసర్ లోపం పరిచయం: అన్ని ఆపరేషన్లు ఒకే థ్రెడ్ డ్రైవర్‌పై కుయూ చేయబడతాయి, బీడ్ ప్రకారం అవతల-కాలం పూర్తి, స్వల్ప ట్రాన్స్‌ఫర్, నిర్వహిత బఫర్ ఖాళీ మరియు ఆలస్యమైన పూర్తి వంటి లోపాలు పరిచయం చేయబడతాయి.
- పేజీ చేయబడిన స్లాట్ టేబుల్: `PagedSlab` 4KB పేజీలలో 64 ఇన్-ఫ్లయిట్ స్లాట్‌లను నిర్వహిస్తుంది; పూర్తిగా ఖాళీ పేజీలు ఎక్స్‌పోనెన్షియల్ మూవింగ్ అవరేజ్ వాటర్‌మార్క్ ఆధారంగా ధర్మాత్మిక లేదా మ్యాన్యువల్ రీక్లైమ్ సమయంలో విడుదల చేయబడతాయి; రీక్లైమ్ `gen_floor`‌ను పెంచుతుంది, ఆలస్యమైన పూర్తులు పునర్వినియోగించిన స్లాట్‌లను కలిగించవు.
- ద్వి-దశ జీరో-కోపీ: `tcp_send_zc` ముందుగా `MORE` తో కంప్లిషన్‌ను పొందుతుంది, బఫర్ ఇంకా కెర్నెల్ వద్ద ఉంటుంది, తరువాత `NOTIF` టాస్క్‌ను రేపి దేవీ బ్లాక్‌ను తిరిగి అందిస్తుంది; టాస్క్ వదిలివేయబడినప్పుడు, `hio_slab::RawGuard` టోకెన్ పోకబాకీని స్లాట్‌లో ఉంచుతుంది, నోటిఫికేషన్ వచ్చినప్పుడు మాత్రమే విడుదల అవుతుంది.
- సామర్థ్య సమరూపత: `cap()` నిజమైన అమలు సామర్థ్యాలను మాత్రమే ప్రకటిస్తుంది, మెమరీ నెట్‌వర్క్‌లో కెర్నెల్ TLS డెస్క్రిప్టర్లు లేవు, కాబట్టి `ktls` తప్పు (false).
- పూర్తి మెమరీ బ్యాకెండ్: `MockFs` డైరెక్టరీ ట్రీ మరియు ఫైల్ కంటెంట్‌లను నిల్వ చేస్తుంది, `MockNet` బైట్ రింగ్‌తో స్ట్రీమ్ ఎండ్‌పాయింట్‌లను కనెక్ట్ చేస్తుంది, డేటాగ్రామ్‌లు బ్యాచ్ సెండ్/రిసీవ్, సెగ్మెంట్ ఆఫ్‌లోడ్, కనెక్టెడ్ సెండ్/రిసీవ్ (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL మరియు ECN బిట్‌లకు మద్దతు ఇస్తాయి.
- మెమరీ-స్టేట్ సిగ్నల్ ఇంజెక్షన్: `SignalState` స్లాట్ ఫ్రీ-లిస్టు ద్వారా `MockSignal` లిస్టనింగ్‌ను నిర్వహిస్తుంది, `inject_signal` మరియు `inject_signal_err` సిగ్నల్ బిట్‌మ్యాప్ ఆధారంగా లాచ్, డెలివరీ మరియు ఫాల్ట్లను నిర్వహిస్తాయి, అనుక్రమణ `await`ల మధ్య ఈవెంట్ కోయం లేదు, సిస్టమ్ కాల్లు లేదా అటామిక్ ఇన్స్ట్రక్షన్లు అవసరం లేవు.
- మ్యాన్యువల్ క్లాక్: `MockClock` ఆపరేటింగ్ సిస్టమ్ సమయాన్ని చదవదు, టెస్ట్ లూప్ దశల వారీగా ముందుకు జరుపుతుంది, ప్రతి దశ డ్రైవర్‌ను స్థిరంగా ఒక మిల్లీసెకండ్ ముందుకు కదులుతుంది.
- బీడ్ పునరుత్పాదించగలది: అదే `ChaosCfg` బీడ్ అదే లోపం క్రమాన్ని ఉత్పత్తి చేస్తుంది, కౌంటర్లు మరియు స్లాట్ పేజీ మార్పులు దశల వారీగా పోల్చబడగలవు.

## ఫైల్ అమరిక

| ఫైల్                     | కంటెంట్                                                                                       |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | మోడ్యూల్ ఎక్స్‌పోర్ట్‌లు, పబ్లిక్ ఇంటర్‌ఫేస్‌లు అన్నీ ప్యాకేజీ రూట్ నుండి ఐంపోర్ట్ చేయబడతాయి. |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` మరియు రెండమ్ యాక్యూల్ ప్రవాహం.                              |
| `src/clock.rs`           | `MockClock` మరియు ప్రతి మిల్లీసెకన్‌కు ననోసెకన్ల స్థిరాంకం.                                   |
| `src/wake.rs`            | `MockWake`, థ్రెడ్-లోకల్ వేక్ రిజిస్ట్రేషన్ మరియు డ్రైవర్ నంబరింగ్.                           |
| `src/signal.rs`          | `SignalState`, `MockSignal` మరియు సిగ్నల్ స్లాట్ ఫ్రీ-లిస్టు.                                |
| `src/topo.rs`            | `MockTopo` మరియు స్థిరమైన 12 ప్రాసెసర్ అమరిక.                                                 |
| `src/fs/`                | `MockFs` పూర్తి మెమరీ డైరెక్టరీ ట్రీ మరియు `MockFile` హ్యాండుల్స్.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | `FsExtDriver` మరియు `FsBulkDirDriver` మెమరీ ఇంప్లిమెంటేషన్లు.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` మరియు `MockUnboundSock`.               |
| `src/net_ext.rs`         | `NetExtDriver` ట్యూనింగ్, పీకింగ్ మరియు హ్యాష్డ్ డేటాగ్రామ్‌లు.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` మరియు `TtyDriver` సిమ్యులేషన్లు, అలాగే `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` మరియు `UdsHandlePassDriver` సిమ్యులేషన్లు. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` మరియు ఎక్స్‌టెన్షన్ ఫాల్ట్ ఇంజెక్షన్ కౌంట్‌లు.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, ఆపరేషన్ క్యూ మరియు అనేక అసింక్ టాస్క్‌లు.                        |
| `examples/mock_chaos.rs` | పూర్తి డెమో: టోపోజీ, జీరో-కాపీ, రద్దు, ఫైల్‌లు, లీజ్డ్ బఫర్‌లు, పేజీ రీక్లైమ్ మరియు క్లాక్.   |

## ఉపయోగం మరియు ఇంటర్‌ఫేస్

```rust
//! సింగిల్-థ్రెడ్‌పై నిర్ణయాత్మక కౌస్‌మస్ బ్యాక్‌ఎండ్‌ను డ్రైవ్ చేస్తుంది: మోక్ టోపోలజీని గుర్తించు, ద్వి-దశ జీరో-కోపీ సెండ్‌తో,
//! కెర్నెల్ ఇంకా బఫర్‌ను హోల్డ్ చేస్తున్నప్పుడు ఫ్యూచర్‌ను రద్దు చేయడం, మోక్ ఫైల్‌ను మోక్ సాకెట్‌కు స్ట్రీమ్‌గా పంపడం,
//! మ్యానేజ్డ్ రీసీవ్ బఫర్‌ను లీజ్ చేసి 4KB స్లాట్ పేజీలను రెడ్యూస్ చేయడం.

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

/// ప్రతిరూపణీయ లోప ప్రవాహం యొక్క సీడ్.
const SEED: u64 = 0x5eed_cafe;
/// జీరో-కోపీ డెమో యొక్క పేలోడ్.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// మోక్ ఫైల్‌లో రాయడానికి పేలోడ్.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// మ్యానేజ్డ్ రీసీవ్‌లోకి పంపే పేలోడ్.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// ఒక మోక్ మిల్లీసెకెండ్‌కు నానోసెకెండ్ల సంఖ్య.
const NS_PER_MS: u64 = 1_000_000;
/// పేజ్ రెడక్షన్ డెమోలో సబ్‌మిట్ చేసిన స్లాట్ల సంఖ్య, రెండు 4KB పేజీలకు మించి.
const BURST_CNT: usize = 130;

/// లూప్ స్టీప్ల మధ్యలో `fut`‌ను పాలింగ్ చేయడం, పూర్తయ్యే వరకు.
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

/// 12 CPUలు, రెండు నోడ్లతో టోపోలజీ మరియు ఒక కోర్ ప్లేస్‌మెంట్‌ను ప్రింట్ చేయడం.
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

/// ద్వి-దశ జీరో-కోపీ సెండ్‌ను అమలు చేసి దేవీ బ్లాక్ బఫర్‌ను తిరిగి అందించడం.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // మొదటి దశ: కెర్నెల్ `MORE`‌ను డిలీవర్ చేసి బఫర్‌ను నిలుపుకుంటుంది.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // రెండవ దశ: `NOTIF` ఫ్యూచర్‌ను రేపి దేవీ బ్లాక్ బఫర్‌ను తిరిగి అందిస్తుంది.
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

/// కెర్నెల్ ఇంకా బఫర్‌ను హోల్డ్ చేస్తున్నప్పుడు జీరో-కోపీ ఫ్యూచర్‌ను వదిలించుకోవడం.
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

  // ఫ్యూచర్ లేదు, అయితే స్లాట్ ఇంకా బఫర్‌ను హోల్డ్ చేస్తుంది.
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

/// మోక్ ఫైల్‌లో రాయడం, స్పేస్‌ను రిజర్వ్ చేయడం మరియు దాన్ని మోక్ సాకెట్‌కు స్ట్రీమ్‌గా పంపడం.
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

/// మ్యానేజ్డ్ రీసీవ్ బఫర్‌ను లీజ్ చేసి ఇన్‌జెక్టెడ్ ఎక్స్‌హాస్ట్‌షన్‌ను తట్టుకోవడం.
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

/// కొన్ని స్లాట్ పేజీలను నింపడం, తరువాత ఖాళీ పేజీలను అలకేటర్‌కు తిరిగి అందించడం.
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
  // రీక్లెయిమ్ చేయబడిన పేజీల టేర్డ్ కంప్లిషన్ వచ్చి వదిలివేయబడే వరకు వేచి ఉండటం.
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

/// రెండు క్లాక్‌లను చదవడం మరియు మాన్యువల్‌గా డ్రైవ్ టైమ్‌ను అడివెన్స్ చేయడం.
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

/// కౌస్‌మస్ ఇంజన్ కేటవైన కౌంటర్లను ప్రింట్ చేయడం.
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

పూర్తిగా రన్ చేయగల డెమో కోసం [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) చూడండి.

## ఇంటర్‌ఫేస్

### డ్రైవర్ మరియు ప్లాట్‌ఫామ్

`MockPlatform` `Platform`‌ను అమలు చేస్తుంది: `probe_topo` `MockTopo`‌ను తిరిగి ఇస్తుంది, `new_driver` డ్రైవర్ మరియు వేక్ హ్యాండుల్‌ను తిరిగి ఇస్తుంది; సంబంధిత రకాలు `Topo`, `Wake` మరియు `Driver` వరుసగా `MockTopo`, `MockWake` మరియు `MockDriver`.

`MockDriver` పూర్తి టెస్ట్ లూప్ స్థితిని కలిగి ఉంటుంది, కేవలం దానిని సృష్టించిన థ్రెడ్‌లోనే ఉపయోగించవచ్చు.

- `new` / `with_chaos`: `DriverCfg` ప్రకారం ప్రశాంత డ్రైవర్‌ను సృష్టిస్తుంది, లేదా స్పష్టమైన కేయోస్ కాన్ఫిగరేషన్‌తో సృష్టిస్తుంది; రెండూ `Rc<Self>` మరియు `MockWake`‌ను తిరిగి ఇస్తాయి. అసమర్థమైన `DriverCfg` జ్యామితి, ఏ డ్రైవర్ స్థితినీ నమోదు చేయడానికి ముందే `InvalidInput` ద్వారా తిరస్కరించబడుతుంది.
- `tick`: వాహక కుయూని ఇన్-ఫ్లయిట్ జాబితాలోకి తీసుకొని ఒక దశ ముందుకు నెడుతుంది, ఈ దశలో పూర్తయిన ఆపరేషన్ల సంఖ్యను తిరిగి ఇస్తుంది.
- `advance_clock` / `now_ns`: మ్యాన్యువల్‌గా ముందుకు జరపడం లేదా సిమ్యులేటెడ్ సమయం చదవడం.
- `chaos_stat`: కౌంటర్ స్నాప్‌షాట్‌ను తిరిగి తీసుకోవడం.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: ఇన్-ఫ్లయిట్ స్లాట్ సంఖ్య, 4KB పేజీల సంఖ్య, జన్ ఫ్లోర్ మరియు మొత్తం రీక్లైమ్ చేయబడిన పేజీల సంఖ్య.
- `raw_wait_slot_cnt`: మొదటి సిద్ధం అయిన వేట్ స్లాట్‌ల సంఖ్య; శూన్యం అంటే ఎటువంటి స్లాట్ లీకేజీ లేదని అర్థం.
- `tcp_pair` / `uds_pair`: ఒక జంట కనెక్టెడ్ స్ట్రీమ్ ఎండపాయింట్‌లను సృష్టించడం.
- `set_direct_io`: బఫర్‌లు లేని ఓపెన్‌ను స్వీకరించడం లేదా కాదని ఎంచుకోవడం.
- `take_wake_cnt` / `take_wake_record`: లోకల్ వేక్ రికార్డ్‌లను చదవడం మరియు శూన్యం చేయడం; తరగతీ అదనంగా అంతిమ సమయంలో ఓనర్ థ్రెడ్‌లో `wake_from_core` ద్వారా రిజిస్టర్ చేయబడిన సోర్స్ కోర్‌ను తిరిగి ఇస్తుంది.
- `Clock` అమలు: `now_ns` సిమ్యులేటెడ్ క్లాక్‌కు ఫార్వార్డ్ చేయబడుతుంది.
- `IoDriver` అమలు: `flush_submit` స్టేజ్డ్ క్యూను మార్పిడి చేస్తుంది, `submit_wait` ఒక వర్చువల్ స్టీప్‌ను మాత్రమే అడివెన్స్ చేసి `timeout`‌ను అసలుగా తీసుకోదు, `reclaim_idle` ఖాళీ పేజీలను వెంటనే రీక్లెయిమ్ చేస్తుంది, `local_wake` ఈ లూప్‌కు సూచించే వెయ్క్ హ్యాండెల్‌ను తిరిగి అందిస్తుంది. మోక్ నిజమైన థ్రెడ్లను పార్క్ చేయదు: నెట్‌వర్క్ మరియు ఫైల్ స్థితి ఓనర్ థ్రెడ్‌కు చెంది ఉంటాయి, రెండు స్టీప్ల మధ్య ఆపరేషన్ పూర్తయ్యే బాహ్య మూలాలు లేవు; రిమోట్ వెయ్క్ ఓనర్ థ్రెడ్‌ను మాత్రమే `unpark` చేస్తుంది, ఓపర్షన్ చేయడానికి నిజమైన పార్క్ అవసరం. నిజమైన బ్లాకింగ్ నిర్ణయాత్మకతను భంగం చేసి Miri చెక్ చేయలేనట్లు చేస్తుంది, కాబట్టి వేచి ఉండే సెమెంటిక్స్ కాల్‌యూసర్ కంప్లిషన్‌ను పాలింగ్ చేసి మళ్ళీ అడివెన్స్ చేయాలి, కెర్నెల్ `submit_wait` యొక్క బ్లాకింగ్ సెమెంటిక్స్‌గా అర్థం చేసుకోకూడదు.
- అదే సమయంలో `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` మరియు `FsDriver`‌లను అమలు చేసి, ఫైల్ మరియు సాకెట్ అనుమతులను ఒకే ఇన్-ఫ్లయిట్ జాబితాలో కుయూ చేయడం.

### చాస్ కాన్ఫిగరేషన్ మరియు కౌంట్

`ChaosCfg` లోప రేట్లను వివరిస్తుంది, శాతం ఫీల్డ్‌లు `with_*` పద్ధతుల ద్వారా సెట్ చేయబడినప్పుడు 100 కు ట్రంక్ చేయబడతాయి.

- `seed`: పునరుత్పాదించగల యాదృచ్ఛిక స్ట్రీమ్‌కు బీడ్.
- `reorder_pct`: పూర్తి అవతల-కాలం శాతం.
- `short_io_pct`: ట్రాన్స్‌ఫర్ ఖండన శాతం.
- `short_max_len`: స్వల్ప ట్రాన్స్‌ఫర్‌కు గరిష్ట బైట్ల సంఖ్య.
- `enobufs_pct`: నిర్వహిత బఫర్ అలోకేషన్ విఫలం శాతం.
- `zc_notif_delay_max`: జీరో-కాపీ నోటిఫికేషన్‌కు ముందు గరిష్ఠ ఆలస్య టిక్ సంఖ్య; టైప్ ద్వారా నాన్-జీరో అని హామీ ఇవ్వబడింది.
- `stale_cqe_pct`: ఆలస్యమైన పూర్తులను విడిచిపెట్టే శాతం.
- `reclaim_every_tick`: ప్రతి ఎన్ని టిక్‌లకు ఖాళీ పేజీలను రీక్లైమ్ చేయాలి, సున్నా అంటే ఆఫ్.
- `new`: అశాంత కాన్ఫిగరేషన్, లోపాలు పరిచయం చేయబడవు; `Default` `new(0)` కు సమానం.
- `stress`: అధిక-తీవ్రత కాన్ఫిగరేషన్, అవతల-కాలం 40%, స్వల్ప ట్రాన్స్‌ఫర్ 35%, స్వల్ప ట్రాన్స్‌ఫర్ పరిమితి 64 బైట్లు, ఖాళీ 15%, నోటిఫికేషన్ డేలీ 3 టిక్‌లు, ఆలస్యం 30%, ప్రతి 16 టిక్‌లకు రీక్లైమ్.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ప్రతి ఫీల్డ్‌ను వర్గంగా అతివ్రస్తవ.

`ChaosStat` కౌంటర్లను భద్దపరుస్తుంది: `submit_cnt` సబ్‌మిషన్ల సంఖ్య, `complete_cnt` కంప్లిషన్ల సంఖ్య, `reorder_cnt` రీఓర్డర్ల సంఖ్య, `short_io_cnt` షార్ట్ ట్రాన్స్‌ఫర్ల సంఖ్య, `enobufs_cnt` ఎక్స్‌హాస్ట్‌షన్ల సంఖ్య (పూల్ ఎక్స్‌హాస్ట్‌షన్ మరియు ఇన్‌జెక్టెడ్ ఎక్స్‌హాస్ట్‌షన్ రెండూ లెక్కగట్టబడతాయి), `zc_more_cnt` `MORE` తో మొదటి కంప్లిషన్ల సంఖ్య, `zc_notif_cnt` నోటిఫికేషన్ కంప్లిషన్ల సంఖ్య, `cancel_cnt` ఇన్-ఫ్లైట్ టాస్క్‌లు వదిలివేయబడిన సంఖ్య, `orphan_drop_cnt` విడుదల చేయబడిన ఆర్ఫన్ స్లాట్ల సంఖ్య (కంప్లిషన్ వద్ద విడుదల చేయబడిన ఆర్ఫన్ స్లాట్లు మరియు ఏదైనా థ్రెడ్ డెస్ట్రక్షన్ వద్ద విడుదల చేయబడిన అస్వాధీన ఎండ్‌పాయింట్లు రెండూ లెక్కగట్టబడతాయి), `stale_cqe_injected_cnt` ఇన్‌జెక్టెడ్ టేర్డ్ కంప్లిషన్ల సంఖ్య, `stale_cqe_ignored_cnt` వదిలివేయబడిన టేర్డ్ కంప్లిషన్ల సంఖ్య, `reclaim_page_cnt` రీక్లెయిమ్ చేయబడిన పేజీల సంఖ్య.

`is_enobufs` ఎర్రర్ ఇన్‌జెక్టెడ్ ఎక్స్‌హాస్ట్‌షన్‌లో ఉందా అని సెటల్ చేస్తుంది: వర్గీకరణ `OutOfMemory`, మరియు సిస్టమ్ కోడ్ ఇన్‌జెక్షన్ మార్కర్ `105`‌కు సమానం. ఎర్రర్ విలువలు జీరో-అలకేషన్, పూల్ ఎక్స్‌హాస్ట్‌షన్ మరియు ఇన్‌జెక్టెడ్ ఎక్స్‌హాస్ట్‌షన్ దేవీ ఎర్రర్‌ను తిరిగి అందిస్తాయి.

### టోపోజీ

`MockTopo` 2 నిహోమోజనీయస్ మెమరీ యాక్సెస్ నోడ్‌లను సిమ్యులేట్ చేస్తుంది, ప్రతి నోడ్‌కు 2 పర్ఫార్మెన్స్ కోర్లు మరియు 2 ఎనర్జీ-ఎఫీషియెంట్ కోర్లు, ప్రతి పర్ఫార్మెన్స్ కోరుకు 2 హైపర్‌థ్రెడింగ్ భ్రాతృలు, మొత్తం 12 లాజికల్ ప్రాసెసర్లు.

- `new` / `with_cpu_li` / `Default`: డిఫాల్ట్ అమరికను నిర్మించడం, లేదా కాలర్‌గారు అందించిన ప్రాసెసర్ జాబితా ప్రకారం నిర్మించడం.
- `reset_pin`: ప్రస్తుత థ్రెడ్‌లోని కోర్-పినింగ్ రికార్డును ఖాళీ చేయడం.
- `Topology`: `probe` స్థిర అమరికను తిరిగి ఇస్తుంది, `allowed_cpu_li` ప్రాసెసర్ జాబితాను అందిస్తుంది, `pin_current` ప్రస్తుత ప్రాసెసర్‌ను రికార్డు చేస్తుంది, `pin_verify` రికార్డును తనిఖీ చేస్తుంది.

### వేక్

`MockWake` క్రాస్-థ్రెడ్ వేక్ హ్యాండుల్, `RemoteWake`‌ను అమలు చేస్తుంది.

- `wake` / `wake_from_core`: ఓనర్ థ్రెడ్‌పై కౌంట్‌ను మెరుగుపరుస్తుంది, `wake_from_core` సోర్స్ కోర్‌ను కూడా రికార్డు చేస్తుంది; వేరే థ్రెడ్‌పై రెండూ కేవలం `Thread::unpark`‌ను పిలుస్తాయి, రిజిస్ట్రీని మార్చవు.
- డ్రైవర్ నశించిన తర్వాత వచ్చే వేక్లు రిజిస్ట్రీ ఐటమ్‌ను పునర్నిర్మించవు, థ్రెడ్-లోకల్ రిజిస్ట్రీ అస్థిరంగా ఉండదు.
- `MockDriver::take_wake_record` కౌంట్ మరియు అంతిమ సోర్స్ కోర్‌ను చదివి శూన్యం చేస్తుంది; `take_wake_cnt` కేవలం కౌంట్‌ను తిరిగి ఇస్తుంది, అదే విధంగా ఆ రికార్డును శూన్యం చేస్తుంది.

### క్లాక్

`MockClock` ఆపరేటింగ్ సిస్టమ్ సమయాన్ని చదవని మనోటానిక్ క్లాక్.

- `new`: శూన్య సమయాన ఆపబడుతుంది.
- `now_ns` / `tick_cnt`: ప్రస్తుత ననోసెకన్లు మరియు నిర్వహించబడిన దశల సంఖ్య.
- `advance` / `advance_ns`: సమయ అంతరం లేదా ననోసెకన్ల సంఖ్య ప్రకారం ముందుకు జరుగుదల, సోప్షనెడ్ అదాకరణ.
- `step_tick`: నిర్దేశించిన ననోసెకన్లను ముందుకు జరుపగా దశల సంఖ్యను ఒకటి పెంచడం.
- `Clock::now_ns`: స్వీయ పద్ధతికి ఒకే పేరు, అదే రీడింగ్‌కు ఫార్వార్డ్ చేయబడుతుంది.

### ఫైల్ సిస్టమ్

`MockFs` `FsDriver` వెనుక శుద్ధ-మెమరీ అమలు: రూట్ డైరెక్టరీ `/`, పాథ్‌లు `/` మరియు `\` తో విభజించబడి `.` మరియు `..` తొలగించబడతాయి, ప్రతి ఓపెన్ చేయబడిన ఫైల్‌కు ఒక హ్యాండుల్ ఉంటుంది, డైరెక్టరీ జాబితాలు పేరు ప్రకారం అవతరణం చేయబడతాయి. `MockFile` నంబర్డ్ హ్యాండుల్, `Debug`‌ను అమలు చేస్తుంది.

- తెరిచేటప్పుడు `direct`, `create`, `create_new` మరియు `truncate`‌లను తనిఖీ చేస్తుంది; పితామహ పథం డైరెక్టరీగా ఉండాలి, ఏకైక సృష్టి సమయంలో ఇప్పటికే ఆక్రమించబడిన పేరు (తేలుతున్న సింబాలిక్ లింక్‌లతో సహా) ఎదురైతే `AlreadyExists` తిరిగి ఇస్తుంది, అలాగే చివరి భాగంలోని లింక్‌ను అనుసరించదు.
- కేవలం అపెండ్‌లో తెరిచినప్పుడే రైట్ అనుమతి లభిస్తుంది; రైట్‌లు ఎల్లప్పుడూ ఫైల్ చివరకు జోడించబడతాయి; కొత్త ఫైల్‌ను సృష్టించేటప్పుడు కాల్ చేసేవారు అందించిన పర్మిషన్ బిట్‌లను ఉపయోగిస్తుంది, హోస్ట్ umask‌ను అన్వయించదు; మళ్లీ తెరిచినప్పుడు ఇప్పటికే ఉన్న పర్మిషన్‌లు మారవు.
- రీడ్/రైట్ అనుమతులను తెరిచేటప్పుడు నిర్దేశించిన మోడ్ ప్రకారం తనిఖీ చేస్తుంది; అపెండ్ రైట్ ఫైల్ చివరకు జోడించబడుతుంది; శూన్యం కాని రైట్ ఫైల్‌ను శూన్యంతో విస్తరిస్తుంది; శూన్య రైట్ శూన్యాన్ని తిరిగి ఇస్తుంది, పొడవు మరియు టైమ్‌స్టాంప్ మారవు; `file_alloc` కేవలం సామర్థ్యాన్ని ముందుగా కేటాయిస్తుంది; `file_set_len` పొడవును సర్దుబాటు చేస్తుంది; అడ్రస్ స్పేస్‌కు అందని పొడవు తిరస్కరించబడుతుంది, మిషన్ విఫలమైతే యాదృచ్ఛిక నిర్వహణ సమర్థత లేదని తిరిగి ఇస్తుంది.
- నమోదు చేసిన మొదటి హ్యాండిల్, నమోదు సమయంలోని తెరిచిన మోడ్ మరియు inode జీవితాన్ని కొనసాగిస్తుంది; దీనిని ఒక్కసారి మాత్రమే టేక్‌ఓవర్ చేయవచ్చు; టేక్‌ఓవర్ తర్వాత క్లోజ్ చేసినప్పుడు అసలు రిఫరెన్స్ విడుదల అవుతుంది.
- డైరెక్టరీ ఆపరేషన్లు సృష్టన, రెకార్సివ్ సృష్టన, ఫైల్ తొలగింపు, ఖాళీ డైరెక్టరీ తొలగింపు, రీనామింగ్, డైరెక్టరీ సింక్ మరియు జాబితా రూపణను కవర్ చేస్తాయి; రూట్ డైరెక్టరీ తొలగించలేరు లేదా రీనామ్ చేయలేరు, రీనామింగ్ డైరెక్టరీని తన స్వంత సబ్‌ట్రీలోకి కలుపుకోకూడదు.
- పాథ్ చెల్లుబాటు చేయని UTF-8, వ్యాప్తి అవకాళం పరిమితి, డైరెక్టరీ ఖాళీకాదు వంటి పరిస్థితులు సంబంధిత `io::ErrorKind`‌కు మ్యాప్ చేయబడతాయి.

`FsDriver` యొక్క అసోసియేటెడ్ టైప్ `File` `MockFile`, మెథడ్లు `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, మరియు `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver` యొక్క `send_file_raw` సిమ్యులేటెడ్ ఫైల్ నుండి నిర్దేశిత వ్యాప్తిని చదవడం మరియు స్ట్రీమ్ ఎండపాయింట్‌కు రాయడం, వాస్తవ బైట్ల సంఖ్యను తిరిగి ఇస్తుంది.

### బఫర్ పూల్ మరియు సాకెట్

`MockBufPool` `NetDriver::buf_pool_new` ద్వారా సృష్టించబడుతుంది, స్థిర సంఖ్యలో జీరో-ఇనిషియాలైజ్డ్ చంకలను నిల్వ చేస్తుంది.

- `total_cap` / `buf_len` / `free_cnt`: మొత్తం చంకల సంఖ్య, ప్రతి చంక్ బైట్ల సంఖ్య మరియు ప్రస్తుత ఖాళీల సంఖ్య.
- బ్లాక్ పొందడం విఫలం అయితే `ENOBUFS` నమోదయిస్తుంది, ఇన్‌జెక్టెడ్ ఎక్స్‌హాస్ట్‌షన్ కూడా దేవీ ఎర్రర్‌కు వెళ్తుంది; `buf_acquire` మరియు అన్ని మ్యానేజ్డ్ రీసీవ్ మార్గాలు దేవీ ఇన్‌జెక్షన్ కౌంటర్‌ను పంచుకుంటాయి, కాబట్టి UDP మ్యానేజ్డ్ రీసీవ్‌లో పూల్ ఎక్స్‌హాస్ట్‌షన్ మోక్‌లో కూడా దర్శనీయం.
- `MockManagedBuf` లీజ్ చేయబడిన చంక్: `as_slice` ఇనిషియలైజ్డ్ ప్రిఫిక్స్‌ను అందిస్తుంది, `cap` మొత్తం చంక్ క్యపాసిటీని అందిస్తుంది, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` మరియు `SetLen`‌లను అమలు చేస్తుంది; డిస్‌పాసిషన్ సమయంలో చంక్‌ను పూల్‌కు తిరిగి ఇస్తుంది.

`MockSock` డ్రైవర్‌పై నమోదయిన సాకెట్ హ్యాండెల్. `MockUnboundSock` డ్రైవర్ ఓపెన్ చేయడం అయినప్పటికీ ఇంకా ఈవెంట్ లూప్‌కు అందించని హ్యాండెల్; `sock_adopt` డ్రైవర్ మరియు ఓనర్ థ్రెడ్‌ను సెటల్ చేస్తుంది, బాహ్య హ్యాండెల్‌కు `Unsupported` రిపోర్ట్ చేస్తుంది; అకసెప్టెడ్ అయిన కానీ స్వాధీనం కాని హ్యాండెల్లు ఈ థ్రెడ్‌లో లేదా మరొక థ్రెడ్‌లో డెస్ట్రక్ట్ అయినప్పుడు, ఎండ్‌పాయింట్ నంబర్‌ను డ్రైవర్‌లోని షేర్డ్ ఫ్రీ క్యూ‌లో రాయబడుతుంది, డ్రైవర్ తదుపరి స్టీప్‌లో విడుదల చేస్తుంది, `UnboundSock` యొక్క `Send` మరియు లీనియర్ ఆర్గనైజేషన్ కాంట్రాక్ట్‌కు అనుగుణంగా.

`NetDriver` పద్ధతులు `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` మరియు `sock_close`, స్టాండర్డ్ లైబ్రరీ సాకెట్లను అనుసరించే రెండు పద్ధతులు `Unsupported`‌ను తిరిగి ఇస్తాయి.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` మరియు `tcp_shutdown`‌లను ఓవర్‌రైట్ చేస్తుంది; `tcp_connect_with` ముందుగా కనెక్ట్ అయి, తర్వాత బఫర్

`UdpDriver` ఈ ఫంక్షన్లను ఓవర్‌రైడ్ చేస్తుంది: `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` మరియు `udp_send_gso`, అలాగే నాన్-బ్లాకింగ్ `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` మరియు `try_send_gso`. `udp_recv_meta_from` మరియు బ్యాచ్ పాత్‌లు ఒకే మెటాడేటాను నివేదిస్తాయి: `len` రిసీవ్ బఫర్ కెపాసిటీ మించదు, `truncated` డేటాగ్రామ్ కట్ చేయబడిందని సూచిస్తుంది, సెగ్మెంట్ సైజ్ మరియు ECN బిట్‌లు అలాగే ఉంటాయి; డిఫాల్ట్ `udp_recv_managed_from` `buf_acquire` ద్వారా బ్లాక్స్ తీసుకుంటుంది, ఇతర మేనేజ్డ్ బ్లాక్-టేకింగ్‌లతో షేర్ చేసిన ఎక్‌జాస్‌టియన్ ఇంజెక్షన్. డిఫాల్ట్ సెగ్మెంట్ పేలోడ్ 1472 బైట్‌లు, డేటాగ్రామ్ ఎఫ్‌టెంప పోర్ట్‌లు 50000 నుండి అలోకేట్ అవుతాయి, అయిపోయినప్పుడు బైండ్ కి `AddrInUse` ఎర్రర్ వస్తుంది.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` మరియు `uds_shutdown`‌లను కవర్ చేస్తుంది; పాథ్ లిస్టెన్ పట్టిక ఒకే పాథ్ కేవలం ఒకసారి బైండ్ చేయబడేలా ధృవీకరిస్తుంది, లోకల్ అడ్రెస్ అన్‌స్పీఫైడ్ అడ్రెస్‌తో సూచించబడుతుంది.

### విస్తృత ఛాస్ సిమ్యులేషన్

- `ExtChaosCfg` మరియు `ExtChaosStat`: వరుసగా డైరెక్టరీ వాచ్ ఓవర్ఫ్లో (`watch_overflow_pct`), రీఓర్డరింగ్ (`watch_reorder_pct`), బైట్-లాక్ కన్ఫ్లిక్టు (`lock_conflict_pct`), UDS హ్యాండ్లీ క్వాటా అధిక పరిమితి (`handle_quota_cap`), మరియు కంట్రోల్ మెసేజ్ ట్రంకేషన్ (`cmsg_trunc_pct`) ఇంజెక్షన్లు.
- కవరేజ్ కాంట్రాక్ట్: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (ఇనోడ్, హార్డ్ లింకులు, సింబల్ లింకులు, రేంజ్ లాకులు, టైమ్‌స్టాంపులు మరియు వెక్టర్ రీడ్-వ్రైట్), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` మరియు `TtyDriver`, అన్నీ సింగ్ల్-కోర్, సిస్టమ్-కాల్-రహిత మరియు Miri కఠిన పరిశీలనలకు అనుగుణంగా ఉన్నాయి.
- సంబంధిత హ్యాండుల్స్: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` ఆ pid కు సంబంధించిన `MockSpawnRecord` ను రిటర్న్ చేస్తుంది; అది ప్రోగ్రామ్, అర్గ్‌లు, ఎన్వైరన్‌మెంట్, వర్కింగ్ డైరెక్టరీ, ఇన్‌హెరిటెడ్ హ్యాండుల్స్, డిలీవర్డ్ సిగ్నల్స్ మరియు పెండింగ్ స్టేటస్ ను రికార్డ్ చేస్తుంది.

## పర్ఫార్మెన్స్ అంచనా వివరాలు

${ ./bench/detail.md }
