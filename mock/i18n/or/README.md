# hio_mock

hioର ନିର୍ଦ୍ଧାରକ କାଓସ୍ ବ୍ୟାକଏଣ୍ଡ ଏକକ-କୋର ଇଭେଣ୍ଟ ଲୁପ୍ ପାଇଁ ପୁନରୁତ୍ପାଦନଯୋଗ୍ୟ ଫଲ୍ଟ ଇନଜେକସନ୍, ସମ୍ପୂର୍ଣ୍ଣ ମେମୋରୀ-ଆଧାରିତ ଫାଇଲ୍ ସିଷ୍ଟମ୍ ଓ ନେଟୱର୍କ ଏବଂ ହସ୍ତଚାଳିତ ଭାବେ ଅଗ୍ରସର କରାଯାଉଥିବା ଘଣ୍ଟା ପ୍ରଦାନ କରେ। ଏହା ସମାପ୍ତି-ଆଧାରିତ ଅପରେସନଗୁଡ଼ିକର ସବମିସନ୍, ସମାପ୍ତି, ବାତିଲ ଓ ପୁନରୁଦ୍ଧାରକୁ ଗୋଟିଏ ପରୀକ୍ଷଣ ଲୁପ୍‌ରେ ରଖେ, ଯାହାଫଳରେ ପ୍ରକୃତ କର୍ଣ୍ଣେଲ ବିନା ଜିରୋ-କପି, ବଫର୍ ଲିଜିଂ ଏବଂ ପେଜ୍ ପୁନରୁଦ୍ଧାର ପଥଗୁଡ଼ିକୁ ବାରମ୍ବାର ଯାଞ୍ଚ କରାଯାଇପାରେ।

## ପ୍ରଭାବ ଦରଜ ମୂଲ୍ୟାଙ୍କନ

${ ./bench.md }

## ମୁଖ୍ୟ ବୈଶିଷ୍ଟ୍ୟ

- ଏକକ-କୋର ଫଲ୍ଟ ଇଞ୍ଜେକ୍ସନ: ସମସ୍ତ ଅପରେସନ ଏକ ହିଁ ଥ୍ରେଡର ଡ୍ରାଇଭର ଉପରେ କ୍ୟୁ ହୁଏ, ବୀଜ ଅନୁସାରେ ଅଣକ୍ରମିତ କମ୍ପ୍ଲିସନ, ଛୋଟ ଟ୍ରାନ୍ସଫର, ମ୍ୟାନେଜଡ ବଫର ଅଭାବ ଓ ବିଳମ୍ବିତ କମ୍ପ୍ଲିସନ ଇଞ୍ଜେକ୍ଟ କରାଯାଏ।
- ପେଜଡ ସ୍ଲଟ୍ ଟେବୁଲ: `PagedSlab` 4KB ପୃଷ୍ଠାରେ 64 ଟି ଇନ୍-ଫ୍ଲାଇଟ୍ ସ୍ଲଟ ଧରେ; ସମ୍ପୂର୍ଣ୍ଣ ଖାଲି ପୃଷ୍ଠାଗୁଡ଼ିକ ଏକ୍ସପୋନେନ୍ସିଆଲ ମୁଭିଂ ଆଭରେଜ ଉଟରମାର୍କ ଅନୁସାରେ ଆବର୍ତ୍ତୀୟ କିମ୍ବା ମାନୁଆଲ ରିକ୍ଲେମ ସମୟରେ ମୁକ୍ତ କରାଯାଏ; ରିକ୍ଲେମ `gen_floor` ବଢ଼ାଏ, ବିଳମ୍ବିତ କମ୍ପ୍ଲିସନ ପୁନଃବ୍ୟବହୃତ ସ୍ଲଟକୁ ହିଟ୍ କରିବ ନାହିଁ।
- ଦ୍ୱି-ପର୍ଯ୍ୟାୟ ଜିରୋ-କୋପି: `tcp_send_zc` ପ୍ରଥମେ `MORE` ସହିତ ସମ୍ପୂରଣ ପ୍ରାପ୍ତ କରେ, ବାଫରକୁ କର୍ନେଲ୍‌ ଦ୍ୱାରା ଧାରଣ କରାଯାଏ, ତା'ପରେ `NOTIF` ହିଁ ଟାସ୍କକୁ ଜାଗ୍ରତ କରେ ଓ ସେହି ସମାନ ବ୍ଲକ୍ ହାତରେ ଫେରାଇ ଦିଏ; ଟାସ୍କ ବାତିଲ୍ ହେଲେ, `hio_slab::RawGuard` ଟୋକେନ୍ ମାଲିକୀୟତାକୁ ସ୍ଲଟ୍‌ରେ ରଖିଦିଏ, ସୂଚନା ପହଞ୍ଚିଲେ ଟିଏ ହିଁ ମୁକ୍ତ ହୁଏ।
- କ୍ଷମତା ସମାନ୍ୱୟ: `cap()` କେବଳ ସତ୍ୟ ଅବକାରଣର କ୍ଷମତା ଘୋଷଣା କରେ, ସ୍ମରଣ-ନେଟୱର୍କରେ କର୍ନେଲ୍ TLS ବର୍ଣ୍ଣନାକୃତି ନାହିଁ, ତେଣୁ `ktls` ମିଥ୍ୟା।
- ଶୁଦ୍ଧ-ମେମୋରି ବ୍ୟାକଏଣ୍ଡ: `MockFs` ଡିରେକ୍ଟୋରି ଗଛ ଓ ଫାଇଲ୍‌ଗୁଡ଼ିକର ବିଷୟବସ୍ତୁ ସଂରକ୍ଷଣ କରେ, `MockNet` ବାଇଟ୍ ରିଙ୍ଗ ମାଧ୍ୟମରେ ଷ୍ଟ୍ରିମ୍ ଏଣ୍ଡପଏଣ୍ଟଗୁଡ଼ିକୁ ସଂଯୋଗ କରେ; ଡାଟାଗ୍ରାମ୍‌ରେ ବ୍ୟାଚ୍‌ରେ ପଠାପଠା ଓ ଗ୍ରହଣ, ସେଗମେଣ୍ଟେସନ୍ ଅଫ୍‌ଲୋଡ୍, ସଂଯୋଗିତ ପଠାପଠା ଓ ଗ୍ରହଣ（`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`）, TTL ଓ ସ୍ପଷ୍ଟ କଙ୍ଜେସ୍ଚନ୍ ନୋଟିଫିକେସନ୍ ବିଟ୍ ସମର୍ଥିତ।
- ମେମୋରି-ସ୍ଥାୟୀ ସିଗ୍ନାଲ୍ ଇଞ୍ଜେକ୍ସନ୍: `SignalState` ସ୍ଲଟ୍ ଫ୍ରି-ଲିଷ୍ଟ ଦ୍ୱାରା `MockSignal` ଲିଷ୍ଟେନିଂ ରକ୍ଷା କରେ, `inject_signal` ଓ `inject_signal_err` ସିଗ୍ନାଲ୍ ବିଟମ୍ୟାପ ଅନୁସାରେ ଲାଚ୍ ଡିଲିଭେରି ଓ ତୃଟ୍ଟି ପ୍ରଦାନ କରେ, କ୍ରମିକ୍ `await` ମଧ୍ୟରେ ଇଭେଣ୍ଟ ହରାଯାଏ ନାହିଁ, ସିଷ୍ଟମ୍ କଲ୍ ଓ ଆଟୋମିକ୍ ଇନଷ୍ଟ୍ରକ୍ସନ ଆବଶ୍ୟକ ନାହିଁ।
- ମାନୁଆଲ କ୍ଲକ: `MockClock` ଅପରେଟିଂ ସିଷ୍ଟମ ସମୟ ପଢ଼େ ନାହିଁ, ଟେଷ୍ଟ ଲୁପ୍ ଦ୍ୱାରା ଷ୍ଟେପ ଅନୁସାରେ ଆଗେଇ ନିଆଯାଏ, ଏବଂ ଡ୍ରାଇଭର ପ୍ରତ୍ୟେକ ଷ୍ଟେପରେ ସ୍ଥିର ଭାବରେ ଏକ ମିଲିସେକେଣ୍ଡ ଆଗେଇ ଥାଏ।
- ବୀଜ ପୁନଃଉତ୍ପାଦନଯୋଗ୍ୟ: ସମାନ `ChaosCfg` ବୀଜ ଏକ ହିଁ ଫଲ୍ଟ ସିକ୍ୱେନ୍ସ ଉତ୍ପାଦନ କରେ, କାଉଣ୍ଟର ଓ ସ୍ଲଟ ପୃଷ୍ଠା ପରିବର୍ତ୍ତନଗୁଡ଼ିକୁ ପ୍ରତ୍ୟେକ ଥର ତୁଳନା କରାଯାଇପାରେ।

## ଫାଇଲ ଲେଆଉଟ

| ଫାଇଲ                     | ବିଷୟବସ୍ତୁ                                                                           |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | ମଡ୍ୟୁଲ ଏକ୍ସପୋର୍ଟ, ସମସ୍ତ ସାର୍ବଜନୀନ ଇଣ୍ଟରଫେସ ପ୍ୟାକେଜ ମୂଳରୁ ଇମ୍ପୋର୍ଟ କରାଯାଏ।           |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` ଓ ସମ୍ଭାବ୍ୟ ଶ୍ରୋତ।                              |
| `src/clock.rs`           | `MockClock` ଏବଂ ପ୍ରତି ମିଲିସେକେଣ୍ଡ ପାଇଁ ନାନୋସେକେଣ୍ଡ ସ୍ଥିରାଙ୍କ।                       |
| `src/wake.rs`            | `MockWake`, ଥ୍ରେଡ୍-ଲୋକାଲ ୱେକ୍ ରେଜିଷ୍ଟ୍ରେସନ ଓ ଡ୍ରାଇଭର ଆଇଡି।                          |
| `src/signal.rs`          | `SignalState`, `MockSignal` ଓ ସିଗ୍ନାଲ୍ ସ୍ଲଟ୍ ଫ୍ରି-ଲିଷ୍ଟ।                                |
| `src/topo.rs`            | `MockTopo` ଏବଂ ସ୍ଥିର 12-ପ୍ରୋସେସର ଲେଆଉଟ।                                             |
| `src/fs/`                | `MockFs` ଶୁଦ୍ଧ-ମେମୋରି ଡିରେକ୍ଟୋରି ଗଛ ଓ `MockFile` ହ୍ୟାଣ୍ଡଲ୍‌ଗୁଡ଼ିକ।                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` ଓ `FsBulkDirDriver`ର ମେମୋରି କାର୍ଯ୍ୟାନ୍ୱୟନ।                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ଓ `MockUnboundSock`।         |
| `src/net_ext.rs`         | `NetExtDriver`ର ଟ୍ୟୁନିଂ, ପିକିଂ ଓ ହ୍ୟାସ୍ କରାଯାଇଥିବା ଡାଟାଗ୍ରାମ୍।                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`、`ShmDriver` ଓ `TtyDriver`ର ଅନୁକରଣ, ଏବଂ `MockSpawnRecord` / `MockShm` / `MockRawGuard`। |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`、`WatchDriver` ଓ `UdsHandlePassDriver`ର ଅନୁକରଣ। |
| `src/ext.rs`             | `ExtChaosCfg`、`ExtChaosStat` ଓ ଏକ୍ସଟେନ୍ସନ୍ ଫଲ୍ଟ ଇନ୍‌ଜେକ୍ସନ୍ ଗଣନା।                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, ଅପରେସନ କୂ ଓ ବିଭିନ୍ନ async ଟାସ୍କ।                        |
| `examples/mock_chaos.rs` | ସମ୍ପୂର୍ଣ୍ଣ ଡେମୋ: ଟୋପୋଲୋଜି, zero-copy, କ୍ୟାନସେଲ, ଫାଇଲ, ଲିଜ୍ ବଫର, ପେଜ ରିକ୍ଲେମ ଓ କ୍ଲକ। |

## ବ୍ୟବହାର ଓ ଇଣ୍ଟରଫେସ

```rust
//! single-thread ଉପରେ ନିର୍ଦ୍ଦିଷ୍ଟ chaos backend ଚାଳନା: ମୂଲ୍ୟକରି topology ଅନ୍ବେଷଣ, ଦ୍ୱି-ପର୍ଯ୍ୟାୟ ଜିରୋ-କୋପି ପ୍ରତିଦାନ,
//! କର୍ନେଲ୍ ବାଫର ଧାରଣ କରୁଥିବା ସମୟରେ future ବାତିଲ୍, ମୂଲ୍ୟକରି ଫାଇଲ୍‌କୁ stream କରି ମୂଲ୍ୟକରି socket ରେ ପଠେଇବା,
//! hosted receive buffer ଧାରଣ ଓ 4KB slot page ସଂକୋଚନ।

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

/// ପୁନରୁତ୍ପାଦନଯୋଗ୍ୟ ତ୍ରୁଟି ଶ୍ରୋତର ସୀନ୍ତ୍ର।
const SEED: u64 = 0x5eed_cafe;
/// ଜିରୋ-କୋପି ଦର୍ଶନର payload।
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// ମୂଲ୍ୟକରି ଫାଇଲ୍‌ରେ ଲେଖିବା ପାଇଁ payload।
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// hosted receive ରେ ପଠାଉଥିବା payload।
const MANAGED_TEXT: &[u8] = b"managed receive";
/// ଏକ ମୂଲ୍ୟକରି ମିଲିସେକେଣ୍ଡର ନାନୋସେକେଣ୍ଡ ସଂଖ୍ୟା।
const NS_PER_MS: u64 = 1_000_000;
/// ପେଜ୍ ସଂକୋଚନ ଦର୍ଶନରେ ଦାୟିତ୍ୱ ସୁପରିଦାନ slot ସଂଖ୍ୟା, ଦୁଇଟି 4KB ପେଜ୍ ଅତୀତ।
const BURST_CNT: usize = 130;

/// ଲୁପ୍ step ମଝିରେ `fut` poll କରି, ସମ୍ପୂରଣ ପର୍ଯ୍ୟନ୍ତ।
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

/// 12 ଟି CPU, ଦୁଇ node topology ଓ ଏକ core placement ଉଦ୍ଗାତନ କରେ।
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

/// ଦ୍ୱି-ପର୍ଯ୍ୟାୟ ଜିରୋ-କୋପି ପ୍ରତିଦାନ ସଂପାଦନ କରେ ଓ ସେହି ସମାନ buffer ହାତରେ ଫେରାଇ।
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ପ୍ରଥମ ପର୍ଯ୍ୟାୟ: କର୍ନେଲ୍ `MORE` ଦ୍ରୋପ କରେ ଓ buffer ଧାରଣ କରେ।
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ଦ୍ୱିତୀୟ ପର୍ଯ୍ୟାୟ: `NOTIF` future ଜାଗ୍ରତ କରେ ଓ ସେହି ସମାନ buffer ହାତରେ ଫେରାଇ।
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

/// କର୍ନେଲ୍ buffer ଧାରଣ କରୁଥିବା ସମୟରେ ଜିରୋ-କୋପି future ବାତିଲ୍।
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

  // future ଅଲ୍ପ, କିନ୍ତୁ slot ଆର buffer ଧାରଣ କରେ।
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

/// ମୂଲ୍ୟକରି ଫାଇଲ୍‌ରେ ଲେଖି, space ସଂରକ୍ଷଣ କରି, stream କରି ମୂଲ୍ୟକରି socket ରେ ପଠାଏ।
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

/// hosted receive buffer ଧାରଣ କରେ ଓ inject exhaust ସହିତ ସହିଷ୍ଣୁ।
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

/// କିଛି slot page ଭରି, ତା'ପରେ free page allocator କୁ ଫେରାଏ।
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
  // reclaim page ର ବିଳମ୍ବିତ ସମ୍ପୂରଣ ପହଞ୍ଚି ବାତିଲ୍ ହେବା ପର୍ଯ୍ୟନ୍ତ ଉପରାନ୍ତ।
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

/// ଦୁଇ clock ପଢ଼େଇ, driver time ହାତରେ ଅଗ୍ରସାର କରେ।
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

/// chaos engine ସଂଗୃହୀତ counter ଉଦ୍ଗାତନ କରେ।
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

ସମ୍ପୂର୍ଣ୍ଣ ଚାଲିପାରିବା ଡେମୋ ପାଇଁ [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) ଦେଖନ୍ତୁ।

## ଇଣ୍ଟରଫେସ

### ଡ୍ରାଇଭର ଓ ପ୍ଲାଟଫର୍ମ

`MockPlatform` `Platform` କୁ ଇମ୍ପ୍ଲିମେଣ୍ଟ କରେ: `probe_topo` `MockTopo` ଫେରାଏ, `new_driver` ଡ୍ରାଇଭର ଓ ୱେକ୍ ହ୍ୟାଣ୍ଡେଲ ଫେରାଏ; ସଂଯୁକ୍ତ ଟାଇପ୍ `Topo`, `Wake` ଓ `Driver` ଯଥାକ୍ରମେ `MockTopo`, `MockWake` ଓ `MockDriver`।

`MockDriver` ସମଗ୍ର ଟେଷ୍ଟ ଲୁପର ସ୍ଥିତି ଧାରଣ କରେ, ଏବଂ କେବଳ ଯେଉଁ ଥ୍ରେଡରେ ଏହା ସୃଷ୍ଟି ହୋଇଛି ସେହି ଥ୍ରେଡରେ ବ୍ୟବହାର କରାଯାଇପାରେ।

- `new` / `with_chaos` ରେ `DriverCfg` ଅନୁସାରେ ଏକ ଶାନ୍ତ ଡ୍ରାଇଭର ସୃଷ୍ଟି କରାଯାଏ, କିମ୍ବା ସ୍ପଷ୍ଟ କେଓସ୍ କନଫିଗରେସନ୍ ସହିତ ସୃଷ୍ଟି କରାଯାଏ; ଉଭୟ `Rc<Self>` ଏବଂ `MockWake` ଫେରାଏ। ଅବୈଧ `DriverCfg` ଜ୍ୟୋମିଟ୍ରି କୌଣସି ଡ୍ରାଇଭର ଅବସ୍ଥା ପଞ୍ଜୀକୃତ ହେବା ପୂର୍ବରୁ `InvalidInput` ଦ୍ୱାରା ପ୍ରତ୍ୟାଖ୍ୟାନ କରାଯାଏ।
- `tick`: ସ୍ଟେଜିଂ କ୍ୟୁକୁ ଇନ୍-ଫ୍ଲାଇଟ୍ ଲିଷ୍ଟକୁ ପଠାଏ ଏବଂ ଏକ ଷ୍ଟେପ ଆଗେଇ ନେଏ, ସେହି ଷ୍ଟେପରେ ସମ୍ପୂର୍ଣ୍ଣ ହୋଇଥିବା ଅପରେସନ ସଂଖ୍ୟା ଫେରାଏ।
- `advance_clock` / `now_ns`: ମାନୁଆଲ ଭାବରେ ଆଗେଇ ନେଏ କିମ୍ବା ସିମୁଲେଟେଡ ସମୟ ପଢ଼େ।
- `chaos_stat`: କାଉଣ୍ଟର ସ୍ନାପସଟ୍ ଫେରାଏ।
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: ଇନ୍-ଫ୍ଲାଇଟ୍ ସ୍ଲଟ ସଂଖ୍ୟା, 4KB ପୃଷ୍ଠା ସଂଖ୍ୟା, ଜେନେରେସନ ଆରମ୍ଭ ଓ ମୋଟ ରିକ୍ଲେମ ହୋଇଥିବା ପୃଷ୍ଠା ସଂଖ୍ୟା।
- `raw_wait_slot_cnt`: ମୌଳିକ ପ୍ରସ୍ତୁତ-ପ୍ରତୀକ୍ଷା ସ୍ଲଟ୍‌ର ସଂଖ୍ୟା; ଶୂନ୍ୟ ହେଲେ କୌଣସି ସ୍ଲଟ୍ ଲିକ୍ ହୋଇନାହିଁ ବୋଲି ବୁଝାଯାଏ।
- `tcp_pair` / `uds_pair`: ଏକ ଯୋଡ଼ି ସଂଯୁକ୍ତ ଷ୍ଟ୍ରିମ୍ ଏଣ୍ଡପଏଣ୍ଟ ସୃଷ୍ଟି କରେ।
- `set_direct_io`: unbuffered open ଗ୍ରହଣ କରିବା ନା ନକରି ଚୟନ କରେ।
- `take_wake_cnt` / `take_wake_record`: ସ୍ଥାନୀୟ ୱେକ୍ ରେକର୍ଡ ପଢ଼େ ଓ ଶୂନ୍ୟ କରେ; ଶେଷଟି ସହିତ ମାଲିକ ଥ୍ରେଡରେ `wake_from_core` ମାଧ୍ୟମରେ ସର୍ବଶେଷ ପଞ୍ଜୀକୃତ ଉତ୍ସ କୋର ମଧ୍ୟ ଫେରାଏ।
- `Clock` ଇମ୍ପ୍ଲିମେଣ୍ଟ କରେ: `now_ns` ସିମୁଲେଟେଡ କ୍ଲକକୁ ଫରୱାର୍ଡ କରେ।
- `IoDriver` ଅବକାରଣ: `flush_submit` ସ୍ଥାୟୀ କୂ ସ୍ଥାନାନ୍ତରଣ କରେ, `submit_wait` କେବଳ ଏକ virtual step ଅଗ୍ରସାର କରେ ଓ `timeout` ନାବାଦ କରେ, `reclaim_idle` ତୁରଂତ୍ free page ପୁନଃପ୍ରାପ୍ତି କରେ, `local_wake` ନିଜ loop ର wake handle ପ୍ରାପ୍ତ କରେ। mock ସତ୍ୟ ଥ୍ରେଡ୍ park କରେ ନାହିଁ: ନେଟୱର୍କ ଓ ଫାଇଲ୍ ଅବସ୍ଥା ଓନର ଥ୍ରେଡ୍‌ର ଅନ୍ତର୍ଭୁକ୍ତ, ଦୁଇ step ମଝିରେ ଅପରେସନ ସମ୍ପୂରଣ କରିବାର ବାହ୍ୟ ଉତ୍ସ ନାହିଁ; remote wakeup କେବଳ ଓନର ଥ୍ରେଡ୍‌କୁ `unpark` କରେ, ଦେଖିବା ପାଇଁ ସତ୍ୟ park ଆବଶ୍ୟକ। ସତ୍ୟ block ନିର୍ଦ୍ଦିଷ୍ଟତା ଭାଙ୍ଗେ ଓ Miri ଯାଞ୍ଚ କରିପାରେ ନାହିଁ, ତେଣୁ wait ଅର୍ଥ ଆମୋଦକ ପୁଲ୍ ସମ୍ପୂରଣ ଓ ପୁଣି ଅଗ୍ରସାର କରିବା ଆବଶ୍ୟକ, କର୍ନେଲ୍ `submit_wait` ର block ଅର୍ଥ ପରି ନୁହେଁ।
- ସେହି ସମୟରେ `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ଓ `FsDriver` ଇମ୍ପ୍ଲିମେଣ୍ଟ କରେ, ଏବଂ ଫାଇଲ୍ ଓ ସକେଟ୍ ଅନୁରୋଧଗୁଡ଼ିକୁ ସମାନ ଇନ୍-ଫ୍ଲାଇଟ୍ ଲିଷ୍ଟରେ ରଖେ।

### କାଓସ୍ କନଫିଗ ଓ କାଉଣ୍ଟିଂ

`ChaosCfg` ଫଲ୍ଟ ହାର ବର୍ଣ୍ଣନା କରେ; ପ୍ରତିଶତ ଫିଲ୍ଡଗୁଡ଼ିକ `with_*` ମେଥଡ ଦ୍ୱାରା ସେଟ୍ ହେଲାବେଳେ 100 କୁ ସୀମିତ କରାଯାଏ।

- `seed`: ପୁନଃଉତ୍ପାଦନଯୋଗ୍ୟ ରାଣ୍ଡମ ଷ୍ଟ୍ରିମର ବୀଜ।
- `reorder_pct`: କମ୍ପ୍ଲିସନ ଅଣକ୍ରମିତ ହେବାର ପ୍ରତିଶତ।
- `short_io_pct`: ଟ୍ରାନ୍ସଫର ଛୋଟ ହୋଇଯିବାର ପ୍ରତିଶତ।
- `short_max_len`: ଛୋଟ ଟ୍ରାନ୍ସଫରର ସର୍ବାଧିକ ବାଇଟ ସଂଖ୍ୟା।
- `enobufs_pct`: ମ୍ୟାନେଜଡ ବଫର ଆଲୋକେସନ ବିଫଳ ହେବାର ପ୍ରତିଶତ।
- `zc_notif_delay_max`：ଜିରୋ-କପି ନୋଟିଫିକେସନ୍ ପୂର୍ବରୁ ସର୍ବାଧିକ ବିଳମ୍ବ ଟିକ୍ ସଂଖ୍ୟା; ଟାଇପ୍ ଏହାକୁ ଅଶୂନ୍ୟ ବୋଲି ନିଶ୍ଚିତ କରେ।
- `stale_cqe_pct`: ବିଳମ୍ବିତ କମ୍ପ୍ଲିସନ ରଖିବାର ପ୍ରତିଶତ।
- `reclaim_every_tick`: ପ୍ରତି କେତେ ଟିକ୍ ପରେ ଥରେ ଖାଲି ପୃଷ୍ଠା ରିକ୍ଲେମ କରାଯିବ, ଶୂନ୍ୟ ଅର୍ଥ ବନ୍ଦ।
- `new`: ଶାନ୍ତ କନଫିଗ, କୌଣସି ଫଲ୍ଟ ଇଞ୍ଜେକ୍ଟ କରାଯାଏ ନାହିଁ; `Default` `new(0)` ସହିତ ସମାନ।
- `stress`: ଉଚ୍ଚ ତୀବ୍ରତା କନଫିଗ, ରିଅର୍ଡର 40%, ଛୋଟ ଟ୍ରାନ୍ସଫର 35%, ଛୋଟ ଟ୍ରାନ୍ସଫର ସୀମା 64 ବାଇଟ, ଏକ୍ସହସ୍ଟ 15%, ନୋଟିଫିକେସନ ବିଳମ୍ବ 3 ଟିକ୍, ଷ୍ଟେଲ 30%, ପ୍ରତି 16 ଟିକ୍ରେ ରିକ୍ଲେମ।
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ପ୍ରତ୍ୟେକଟି ସମ୍ବନ୍ଧିତ ଫିଲ୍ଡକୁ ଅଲଗା ଭାବରେ ଓଭରରାଇଡ୍ କରେ।

`ChaosStat` counter ସଂରକ୍ଷଣ କରେ: `submit_cnt` ସୁପରିଦାନ ସଂଖ୍ୟା, `complete_cnt` ସମ୍ପୂରଣ ସଂଖ୍ୟା, `reorder_cnt` ଅସଙ୍ଗତିକ ସଂଖ୍ୟା, `short_io_cnt` ସଂକ୍ଷିପ୍ତ ପରିବହନ ସଂଖ୍ୟା, `enobufs_cnt` exhaust ସଂଖ୍ୟା (pool exhaust ଓ inject exhaust ଉଭୟ ଗଣନା), `zc_more_cnt` `MORE` ସହିତ ପ୍ରଥମ ସମ୍ପୂରଣ ସଂଖ୍ୟା, `zc_notif_cnt` ସୂଚନା ସମ୍ପୂରଣ ସଂଖ୍ୟା, `cancel_cnt` in-flight ଟାସ୍କ ବାତିଲ୍ ସଂଖ୍ୟା, `orphan_drop_cnt` ମୁକ୍ତ orphan slot ସଂଖ୍ୟା (ସମ୍ପୂରଣ ସମୟରେ ମୁକ୍ତ orphan slot ଓ ବିଭିନ୍ନ ଥ୍ରେଡ୍ destruction ରେ ମୁକ୍ତ unadopted endpoint ଉଭୟ ଗଣନା), `stale_cqe_injected_cnt` inject କରାଯାଇଥିବା ବିଳମ୍ବିତ ସମ୍ପୂରଣ ସଂଖ୍ୟା, `stale_cqe_ignored_cnt` ବାତିଲ୍ ବିଳମ୍ବିତ ସମ୍ପୂରଣ ସଂଖ୍ୟା, `reclaim_page_cnt` ପୁନଃପ୍ରାପ୍ତ page ସଂଖ୍ୟା।

`is_enobufs` ତ୍ରୁଟି inject exhaust କି ନା ନୁହେଁ ତାହା ଚିହ୍ନିବା: category `OutOfMemory`, ଏବଂ system code inject marker `105` ସହିତ ସମାନ। ତ୍ରୁଟି ମୂଲ୍ୟ zero-allocation, pool exhaust ଓ inject exhaust ସମାନ ତ୍ରୁଟି ପ୍ରାପ୍ତ କରେ।

### ଟୋପୋଲୋଜି

`MockTopo` 2 ଟି NUMA (ଅଣ-ଏକୀକୃତ ମେମୋରୀ ଆକ୍ସେସ) ନୋଡ୍ ଅନୁକରଣ କରେ, ପ୍ରତ୍ୟେକ ନୋଡରେ 2 ଟି ପରଫରମାନ୍ସ କୋର ଓ 2 ଟି ଏଫିସିଏନ୍ସି କୋର ଅଛି, ପ୍ରତ୍ୟେକ ପରଫରମାନ୍ସ କୋର ସହିତ 2 ଟି ହାଇପରଥ୍ରେଡ୍ ସିବଲିଂ ଥାଏ, ମୋଟ 12 ଟି ଲଜିକାଲ ପ୍ରୋସେସର।

- `new` / `with_cpu_li` / `Default`: ଡିଫଲ୍ଟ ଲେଆଉଟ ନିର୍ମାଣ କରେ, କିମ୍ବା କଲର ଦ୍ୱାରା ଦିଆଯାଇଥିବା ପ୍ରୋସେସର ତାଲିକା ଅନୁସାରେ ନିର୍ମାଣ କରେ।
- `reset_pin`: ସାମ୍ପ୍ରତିକ ଥ୍ରେଡର CPU ପିନିଂ ରେକର୍ଡ ସଫା କରେ।
- `Topology`: `probe` ସ୍ଥିର ଲେଆଉଟ ଫେରାଏ, `allowed_cpu_li` ପ୍ରୋସେସର ତାଲିକା ଦିଏ, `pin_current` ସାମ୍ପ୍ରତିକ ପ୍ରୋସେସର ରେକର୍ଡ କରେ, `pin_verify` ରେକର୍ଡ ଯାଞ୍ଚ କରେ।

### ୱେକ୍

`MockWake` ହେଉଛି ଏକ କ୍ରସ୍-ଥ୍ରେଡ୍ ୱେକ୍ ହ୍ୟାଣ୍ଡେଲ, ଯାହା `RemoteWake` ଇମ୍ପ୍ଲିମେଣ୍ଟ କରେ।

- `wake` / `wake_from_core`: ମାଲିକ ଥ୍ରେଡରେ କାଉଣ୍ଟର ବଢ଼ାଏ, `wake_from_core` ଉତ୍ସ କୋର ମଧ୍ୟ ରେକର୍ଡ କରେ; ଅନ୍ୟ ଥ୍ରେଡରେ ଉଭୟ କେବଳ `Thread::unpark` କଲ କରେ, ରେଜିଷ୍ଟ୍ରେସନ ଟେବୁଲକୁ ପରିବର୍ତ୍ତନ କରେ ନାହିଁ।
- ଡ୍ରାଇଭର ନଷ୍ଟ ହେବା ପରେ ଆସିଥିବା ୱେକ୍ ରେଜିଷ୍ଟ୍ରେସନ ଏଣ୍ଟ୍ରି ପୁନଃନିର୍ମାଣ କରେ ନାହିଁ, ଏବଂ ଥ୍ରେଡ୍-ଲୋକାଲ ରେଜିଷ୍ଟ୍ରେସନ ଟେବୁଲରେ କିଛି ରହିଯାଏ ନାହିଁ।
- `MockDriver::take_wake_record` କାଉଣ୍ଟ ଓ ସର୍ବଶେଷ ଉତ୍ସ କୋର ପଢ଼େ ଏବଂ ଶୂନ୍ୟ କରେ; `take_wake_cnt` କେବଳ କାଉଣ୍ଟ ଫେରାଏ, ସେହିପରି ସେହି ରେକର୍ଡକୁ ଶୂନ୍ୟ କରେ।

### କ୍ଲକ

`MockClock` ହେଉଛି ଏକ ମୋନୋଟୋନିକ୍ କ୍ଲକ ଯାହା ଅପରେଟିଂ ସିଷ୍ଟମ ସମୟ ପଢ଼େ ନାହିଁ।

- `new`: ଶୂନ୍ୟ ସମୟରେ ରହେ।
- `now_ns` / `tick_cnt`: ସାମ୍ପ୍ରତିକ ନାନୋସେକେଣ୍ଡ ସଂଖ୍ୟା ଓ ନିଷ୍ପାଦିତ ଷ୍ଟେପ ସଂଖ୍ୟା।
- `advance` / `advance_ns`: ସମୟ ବ୍ୟବଧାନ କିମ୍ବା ନାନୋସେକେଣ୍ଡ ସଂଖ୍ୟା ଦ୍ୱାରା ଆଗେଇ ନେଏ, ସାଚୁରେଟିଂ ଆଡିସନ ସହିତ।
- `step_tick`: ଦିଆଯାଇଥିବା ନାନୋସେକେଣ୍ଡ ସଂଖ୍ୟା ଆଗେଇ ନେଏ ଏବଂ ଷ୍ଟେପ ସଂଖ୍ୟାକୁ ଏକ ବଢ଼ାଏ।
- `Clock::now_ns`: ଇନହେରେଣ୍ଟ ମେଥଡ ସହିତ ସମାନ ନାମ, ସେହି ସମାନ ପଠନକୁ ଫରୱାର୍ଡ କରେ।

### ଫାଇଲ ସିଷ୍ଟମ

`MockFs` ହେଉଛି `FsDriver` ପଛରେ ଥିବା ପ୍ୟୁର୍ ଇନ୍-ମେମୋରୀ ଇମ୍ପ୍ଲିମେଣ୍ଟେସନ: ରୁଟ୍ ଡିରେକ୍ଟରୀ `/`, ପାଥକୁ `/` ଓ `\` ଦ୍ୱାରା ବିଭାଜନ କରାଯାଏ ଏବଂ `.` ଓ `..` ସମାଧାନ କରାଯାଏ, ପ୍ରତ୍ୟେକ ଖୋଲାଯାଇଥିବା ଫାଇଲ ଏକ ହ୍ୟାଣ୍ଡେଲ ସହିତ ମେଳ ଖାଏ, ଡିରେକ୍ଟରୀ ତାଲିକା ନାମ ଅନୁସାରେ ସର୍ଟ ହୁଏ। `MockFile` ହେଉଛି ଏକ କ୍ରମାଙ୍କିତ ହ୍ୟାଣ୍ଡେଲ, ଯାହା `Debug` ଇମ୍ପ୍ଲିମେଣ୍ଟ କରେ।

- ଖୋଲିବାବେଳେ `direct`, `create`, `create_new` ଏବଂ `truncate` ଯାଞ୍ଚ କରାଯାଏ; ପିତା ପଥଟି ନିଶ୍ଚୟ ଏକ ଡିରେକ୍ଟୋରି ହେବା ଆବଶ୍ୟକ। ଏକକ ସୃଷ୍ଟି ସମୟରେ ପୂର୍ବରୁ ବ୍ୟବହୃତ ନାମ (ଲଟକିଥିବା ସିମ୍ବୋଲିକ୍ ଲିଙ୍କ୍ ସମେତ) ମିଳିଲେ `AlreadyExists` ଫେରାଏ ଏବଂ ଶେଷ ଅଂଶର ଲିଙ୍କ୍‌କୁ ଅନୁସରଣ କରାଯାଏନାହିଁ।
- କେବଳ ଆପେଣ୍ଡ୍ ମୋଡ୍‌ରେ ଖୋଲିଲେ ଲେଖନ ଅଧିକାର ମିଳେ; ଲେଖା ସବୁବେଳେ ଫାଇଲ୍‌ର ଶେଷରେ ହୁଏ। ନୂଆ ଫାଇଲ୍ ସୃଷ୍ଟିବେଳେ କଲର୍‌ର ପ୍ରଦାନ କରାଯାଇଥିବା ଅନୁମତି ବିଟ୍ ବ୍ୟବହୃତ ହୁଏ, ହୋଷ୍ଟର umask ପ୍ରୟୋଗ ହୁଏନାହିଁ; ପୁନଃଖୋଲିଲେ ପୂର୍ବ ଅନୁମତି ବଦଳେନାହିଁ।
- ପଠନ-ଲେଖନ ଅନୁମତି ଖୋଲିବା ସମୟରେ ନିର୍ଦ୍ଧାରିତ ମୋଡ୍ ଅନୁସାରେ ଯାଞ୍ଚ କରାଯାଏ; ଆପେଣ୍ଡ୍ ଲେଖା ଫାଇଲ୍‌ର ଶେଷରେ ହୁଏ; ଶୂନ୍ୟ ନୁହେଁ ଲେଖା ଫାଇଲ୍‌କୁ ଶୂନ୍ୟରେ ବିସ୍ତାର କରେ; ଶୂନ୍ୟ ଲେଖା ଶୂନ୍ୟ ଫେରାଏ, ଫାଇଲ୍‌ର ଲମ୍ବ ଏବଂ ଟାଇମ୍‌ଷ୍ଟାମ୍ପ ଅପରିବର୍ତ୍ତିତ ରହେ; `file_alloc` କେବଳ କ୍ଷମତା ଆରକ୍ଷିତ କରେ; `file_set_len` ଲମ୍ବ ସମନ୍ୱୟ କରେ; ଆଡ୍ରେସ୍ ସ୍ପେସ୍‌ର ସୀମା ଅତିକ୍ରମ କରୁଥିବା ଲମ୍ବ ପ୍ରତ୍ୟାଖ୍ୟାନ ହୁଏ, ଆରକ୍ଷଣ ବିଫଳ ହେଲେ ମେମୋରି ଅଭାବ ସୂଚନା ଫେରାଏ।
- ପଞ୍ଜୀକୃତ ମୌଳିକ ହ୍ୟାଣ୍ଡଲ୍‌ଗୁଡ଼ିକ ପଞ୍ଜୀକରଣ ସମୟର ଖୋଲା ମୋଡ୍ ଏବଂ inode ଜୀବନକାଳ ବଜାୟ ରଖେ; ସେଗୁଡ଼ିକୁ କେବଳ ଥରେ ଟେକ୍‌ଓଭର୍ କରାଯାଇପାରେ, ଟେକ୍‌ଓଭର୍ ପରେ ବନ୍ଦ କରିବା ଦ୍ୱାରା ପୂର୍ବ ରେଫରେନ୍ସ ମୁକ୍ତ ହୁଏ।
- ଡିରେକ୍ଟରୀ ଅପରେସନରେ ସୃଷ୍ଟି, ପୁନରାବୃତ୍ତି ସୃଷ୍ଟି, ଫାଇଲ ଡିଲିଟ, ଖାଲି ଡିରେକ୍ଟରୀ ଡିଲିଟ, ରିନେମ, ଡିରେକ୍ଟରୀ ସିଙ୍କ ଓ ତାଲିକାଭୁକ୍ତକରଣ ଅନ୍ତର୍ଭୁକ୍ତ; ରୁଟ୍ ଡିରେକ୍ଟରୀକୁ ଡିଲିଟ କିମ୍ବା ରିନେମ କରାଯାଇପାରିବ ନାହିଁ, ରିନେମ ସମୟରେ ଡିରେକ୍ଟରୀକୁ ତାହାର ନିଜ ସବଟ୍ରିକୁ ସ୍ଥାନାନ୍ତର କରାଯାଇପାରିବ ନାହିଁ।
- ପାଥ ବୈଧ UTF-8 ନ ହେବା, ରେଞ୍ଜ ଠିକଣା ସ୍ପେସରୁ ଓଭରଫ୍ଲୋ ହେବା, ଡିରେକ୍ଟରୀ ଖାଲି ନ ଥିବା ଆଦି ଅବସ୍ଥା ସମ୍ବନ୍ଧିତ `io::ErrorKind` କୁ ମ୍ୟାପ୍ କରାଯାଏ।

`FsDriver` ର ସମ୍ବନ୍ଧୀୟ ପ୍ରକାର `File` ହେଉଛି `MockFile`, ଉପାୟଗୁଡ଼ିକରେ ଅନ୍ତର୍ଭୁକ୍ତ `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ଏବଂ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।

`SendFileDriver` ର `send_file_raw` ସିମୁଲେଟେଡ ଫାଇଲରୁ ନିର୍ଦ୍ଦିଷ୍ଟ ରେଞ୍ଜ ପଢ଼େ ଏବଂ ଷ୍ଟ୍ରିମ୍ ଏଣ୍ଡପଏଣ୍ଟରେ ଲେଖେ, ଏବଂ ପ୍ରକୃତ ବାଇଟ ସଂଖ୍ୟା ଫେରାଏ।

### ବଫର ପୁଲ ଓ ସକେଟ୍

`MockBufPool` `NetDriver::buf_pool_new` ଦ୍ୱାରା ସୃଷ୍ଟି ହୁଏ, ଏବଂ ନିର୍ଦ୍ଦିଷ୍ଟ ସଂଖ୍ୟକ ଶୂନ-ଇନିସିଆଲାଇଜଡ ବ୍ଲକ ସଞ୍ଚୟ କରେ।

- `total_cap` / `buf_len` / `free_cnt`: ମୋଟ ବ୍ଲକ ସଂଖ୍ୟା, ପ୍ରତ୍ୟେକ ବ୍ଲକର ବାଇଟ ସଂଖ୍ୟା ଓ ସାମ୍ପ୍ରତିକ ମୁକ୍ତ ସଂଖ୍ୟା।
- block ପ୍ରାପ୍ତି ବିଫଳ `ENOBUFS` ରିପୋର୍ଟ କରେ, inject exhaust ମଧ୍ୟ ସମାନ ତ୍ରୁଟି ପାଥ୍ରେ ଯାଏ; `buf_acquire` ଓ ସମସ୍ତ managed receive ପାଥ୍ ସମାନ inject counter ସେୟାର କରେ, ତେଣୁ UDP managed receive ର pool exhaust mock ରେ ମଧ୍ୟ ଦେଖାଯାଏ।
- `MockManagedBuf` ହେଉଛି ଭାଡ଼ାରେ ନିଆଯାଇଥିବା ବ୍ଲକ: `as_slice` ଇନିସିଆଲାଇଜଡ ପ୍ରିଫିକ୍ସ ଦିଏ, `cap` ସମ୍ପୂର୍ଣ୍ଣ ବ୍ଲକ କ୍ଷମତା ଦିଏ, ଏବଂ `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ଓ `SetLen` ଇମ୍ପ୍ଲିମେଣ୍ଟ କରେ; ଡ୍ରପ୍ ସମୟରେ ବ୍ଲକକୁ ପୁଲକୁ ଫେରାଇଦିଏ।

`MockSock` driver ରେ ଚିହ୍ନଟ socket handle। `MockUnboundSock` driver ଦ୍ୱାରା ଖୋଲା କିନ୍ତୁ event loop କୁ ହାତରେ ଦିଆଯାଇନଥିବା handle; `sock_adopt` driver ଓ ଓନର ଥ୍ରେଡ୍ ଯାଞ୍ଚ କରେ, foreign handle `Unsupported` ରିପୋର୍ଟ କରେ; accept କରାଯାଇଥିବା କିନ୍ତୁ adopt ନହୋଇ handle ଯେ ନିଜ ଥ୍ରେଡ୍ ନୁହେଁ, endpoint number driver ର shared release queue ରେ ଲେଖାଯାଏ, driver next step ରେ ମୁକ୍ତ କରେ, `UnboundSock` ର `Send` ଓ linear ownership contract ସହ ମେଳ ଖାଏ।

`NetDriver` ର ମେଥଡଗୁଡ଼ିକ ହେଉଛି `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ଓ `sock_close`; ଷ୍ଟାଣ୍ଡାର୍ଡ ଲାଇବ୍ରେରୀ ସକେଟରୁ ନେଇଥିବା ଦୁଇଟି ମେଥଡ `Unsupported` ଫେରାଏ।

`TcpDriver` ରେ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ଏବଂ `tcp_shutdown` ଓଭରରାଇଡ୍ ହୁଏ; `tcp_connect_with` ପ୍ରଥମେ ସଂଯୋଗ କରି ତାପରେ ବଫର୍ ପଠାଏ। ୱାଇଲ୍ଡକାର୍ଡ ଲିସେନ୍‌ରେ ଗ୍ରହଣ କରାଯାଇଥିବା ସଂଯୋଗର ସ୍ଥାନୀୟ ଠିକଣା ଭାବେ କ୍ଲାଏଣ୍ଟ୍‌ର ଡାଏଲ୍-ଆଉଟ୍ ଲକ୍ଷ୍ୟ ବ୍ୟବହୃତ ହୁଏ; ଅସ୍ଥାୟୀ ପୋର୍ଟ ସମାପ୍ତ ହେଲେ ବାଇଣ୍ଡ୍‌ରେ `AddrInUse` ଫେରାଏ। `listen` କରାଯାଇନଥିବା ଷ୍ଟ୍ରିମ୍ ସକେଟ୍‌ରେ accept କଲେ `InvalidInput` ସହିତ ସମ୍ପୂର୍ଣ୍ଣ ହୁଏ।

`UdpDriver` `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`、`udp_recv_from`、`udp_recv_connected`、`udp_recv_meta_from`、`udp_recv_batch`、`udp_send_to`、`udp_send_connected`、`udp_send_batch` ଓ `udp_send_gso`କୁ କାର୍ଯ୍ୟାନ୍ୱିତ କରେ; ଏଥିସହ ନନ୍-ବ୍ଲକିଂ `try_recv_from`、`try_recv_connected`、`try_send_to`、`try_send_connected`、`try_recv_batch`、`try_send_batch` ଓ `try_send_gso` ମଧ୍ୟ ରହିଛି। `udp_recv_meta_from` ଓ ବ୍ୟାଚ୍ ପାଥ୍‌ଗୁଡ଼ିକ ସମାନ ମେଟାଡାଟା ରିପୋର୍ଟ କରେ: `len` ଗ୍ରହଣ ବଫର୍‌ର କ୍ଷମତାଠାରୁ ଅଧିକ ହୁଏ ନାହିଁ, `truncated` ଡାଟାଗ୍ରାମ୍ କାଟିଦିଆଯାଇଥିବା ସୂଚାଏ, ଏବଂ ସେଗମେଣ୍ଟ ଆକାର ଓ ECN ବିଟ୍‌ଗୁଡ଼ିକ ଅପରିବର୍ତ୍ତିତ ରହେ; ଡିଫଲ୍ଟ `udp_recv_managed_from` `buf_acquire` ମାଧ୍ୟମରେ ବ୍ଲକ୍ ଆଣେ ଏବଂ ଅନ୍ୟ ମ୍ୟାନେଜ୍ଡ ବ୍ଲକ୍ ଆଣିବା ସହ ସମାପ୍ତି-ଇନ୍‌ଜେକ୍ସନ୍‌କୁ ସେୟାର୍ କରେ। ଡିଫଲ୍ଟ ସେଗମେଣ୍ଟେଡ୍ ପେଲୋଡ୍ 1472 ବାଇଟ୍, ଡାଟାଗ୍ରାମ୍‌ର ଅସ୍ଥାୟୀ ପୋର୍ଟ 50000ରୁ ଆବଣ୍ଟିତ ହୁଏ, ଏବଂ ସେଗୁଡ଼ିକ ସମାପ୍ତ ହେଲେ ବାଇଣ୍ଡ୍ `AddrInUse` ରିପୋର୍ଟ କରେ।

`UdsDriver` ରେ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ଓ `uds_shutdown` ଅନ୍ତର୍ଭୁକ୍ତ; ପାଥ ଲିଷ୍ଟେନିଂ ଟେବୁଲ ସୁନିଶ୍ଚିତ କରେ ଯେ ସମାନ ପାଥ କେବଳ ଥରେ ବାଇଣ୍ଡ ହୋଇପାରେ, ଏବଂ ସ୍ଥାନୀୟ ଠିକଣା ଅନିର୍ଦ୍ଦିଷ୍ଟ ଠିକଣା ଦ୍ୱାରା ଦର୍ଶାଯାଏ।

### ପ୍ରସାରିତ Chaos ସିମୁଲେସନ୍

- `ExtChaosCfg` ଓ `ExtChaosStat`: ଅଲଗା ଭାବେ ଅଭିମୁଖୀ ଦିଗ ନିରୀକ୍ଷଣ ଅତିରିକ୍ତିତା (`watch_overflow_pct`), ବିହନୀୟ କ୍ରମ (`watch_reorder_pct`), ବାଇଟ୍ ଲକ୍ ସଂଘର୍ଷ (`lock_conflict_pct`), UDS ହ୍ୟାଣ୍ଡଲ୍ କ୍ୱୋଟା ସୀମା (`handle_quota_cap`), ଓ ନିୟନ୍ତ୍ରଣ ବାର୍ତ୍ତା କଟକ୍ରମଣ (`cmsg_trunc_pct`) ଅନ୍ତର୍ଭୁକ୍ତ କରେ।
- କଭରେଜ୍ କବଚା: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, ହାର୍ଡ ଲିଙ୍କ, ସଫ୍ଟ ଲିଙ୍କ, ରେଞ୍ଜ ଲକ୍, ସମୟ-ମୁହୂର୍ତ୍ତ ଓ ଭେକ୍ଟର ପଢ଼ା-ଲେଖା), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ଓ `TtyDriver`, ସମସ୍ତେ ସିଙ୍ଗଲ୍-କର୍ଣ୍ଣ ନିବ୍ହେ ସିସ୍ଟମ୍ କଲ୍ ରଖି Miri କଠୋର ପରୀକ୍ଷା ପାଇଁ ଅନୁକୂଳ।
- ସମ୍ପୃକ୍ତ ହ୍ୟାଣ୍ଡଲ୍‌ଗୁଡ଼ିକ：`MockDirWatch`、`MockMountWatch`、`MockShm`、`MockSignal`、`MockRawGuard`; `MockDriver::proc_record` ଏହି pidର `MockSpawnRecord` ଫେରାଏ, ଯେଉଁଥିରେ ପ୍ରୋଗ୍ରାମ୍, ଆର୍ଗୁମେଣ୍ଟ୍, ପରିବେଶ, କାର୍ଯ୍ୟ ଡିରେକ୍ଟୋରି, ଉତ୍ତରାଧିକାରରେ ମିଳିଥିବା ହ୍ୟାଣ୍ଡଲ୍, ପଠାଯାଇଥିବା ସିଗ୍ନାଲ୍ ଓ ସସ୍ପେଣ୍ଡ୍ ଅବସ୍ଥା ରେକର୍ଡ ହୁଏ।

## ପ୍ରଭାବ ଦରଜ ମୂଲ୍ୟାଙ୍କନ ବିବରଣୀ

${ ./bench/detail.md }
