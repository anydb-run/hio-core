# hio_mock

hio نىڭ بېكىت تەسسىر خاوس كەينى، يەككە يادرولىق ۋاقىئەت ھالقاتى ئۈچۈن قايتا ياراتقىلىق خاتالىق كىرگۈزۈش، پۇرۇق يادرو فايل سىستېمىسى ۋە توردىن، شۇنداقلا قول بىلەن ئىلگىرلىتىلىدىغان سائەتنى تەمىنلەيدۇ. ئۇ تاماملىنىش تىپىدىكى ھەرىكەتلەرنىڭ يوللانما، تاماملىنىش، بىكار قىلىش ۋە قايتۇرۇلۇش مۇھىملىرىنى بىر خىل تەستى ھالقاتىدا ئىجرا قىلىدۇ، بۇ بىلەن نۆل كاپىيە، بۇففېر يىرتىلما ۋە بېنا قايتۇرۇلۇش يوللىرى ھەقىقىي كەرنى يوق دەلىلدە تەكرارلاپ تەكشۈرۈلۈشى مۇمكىن بولىدۇ.

## ئېففاكتىپلىق باھالاش

${ ./bench.md }

## ئاساسىي ئالاھىدىلىكلەر

- يەككە يادرو ئىنازات كىرگۈزۈش: بارلىق ھەرىكلەر بىر خىل ئېلېمېنتنىڭ ھەرىكلەتكۈچىدە نوپۇزغا قويۇلۇپ، كۆزى بويىچە تارتىشقىچە تاماملىنىش، قىسقا يەتكۈزۈش، باشقۇرۇلغان بۇفر تۈگەش ۋە كېچىككەن تاماملىنىش كىرگۈزۈلىدۇ.
- بېك ۋەزىمىسى: `PagedSlab` 4KB بېك ئارقىلىق 64 داۋاملىق ۋەزىمىسىنى ساقلايدۇ، پۈتۈنلىك قۇر بېكلار ئۇسسىپلېنتس ھەرىكەت ئوتتۇرىچە سەۋىيىسىگە ئاساسەن پېرىئودىك كېتىلۈشتە ياكى قول بىلەن كېتىلۈشتە ئازاد قىلىنىدۇ؛ كېتىلۈش `gen_floor` نى كۆتۈرۈپ، كېچىككەن تاماملىنىش قايتا ئىشلىتىلگەن ۋەزىمىسىگە تەسىر كۆرسەتمەيدۇ.
- ئىككى باسقۇچلۇق نۆل كاپىيە: `tcp_send_zc` ئالدى بىلەن `MORE` بار تاماملىنىشنى ئالىدۇ، بۇففېر يەنىلا كەرنى قولىدا، ئاندىن `NOTIF` ۋەزىپىنى ئاۋازلاپ يەنە شۇ بىر بىلەكنى قايتۇرىدۇ؛ ۋەزىپە تاشلانغاندا، `hio_slab::RawGuard` ئېتىكا مۇلكىيەتنى سىپىمدا قالدىرىدۇ، ئۇقتۇرۇش كەلگەندەلا قويىدۇ.
- ئىمكىنىيەت ماسلىشىش: `cap()` پەقەت ھەقىقىي ئىجرا كۆزەتتىكى ئىمكىنىيەتلەرنى داۋاللايدۇ، يادرو تورىدا كەرنى TLS تەسۋىرى يوق، شۇڭا `ktls` يالغان.
- ساپ ئىچكى ساقلىغۇچ ئارقا قىسمى: `MockFs` مۇندەرىجە دەرەخى ۋە ھۆججەت مەزمۇنىنى ساقلايدۇ، `MockNet` بولسا بايتلىق ھالقا ئارقىلىق ئېقىم ئۇچلىرىنى تۇتاشتۇرىدۇ؛ سانلىق مەلۇمات پاكېتلىرى توپلاملىق يوللاش-قوبۇل قىلىش، بۆلەكلەرگە ئايرىپ يۆتكەش (GSO)، تۇتاشقان ھالەتتە يوللاش-قوبۇل قىلىش (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`)، TTL ۋە ئاشكارا قىستىلىش ئۇقتۇرۇش (ECN) بىتلىرىنى قوللايدۇ.
- ھافىزا ھالىتىدىكى سىگنال كىرگۈزۈش: `SignalState` ساقلاش ئورۇنلىرىنىڭ ئەركىن تىزىملىكى ئارقىلىق `MockSignal` كۆزىتىشىنى ساقلايدۇ، `inject_signal` ۋە `inject_signal_err` سىگنال بىت رەسىمى بويىچە لاچەك يەتكۈزۈش ۋە خاتالىق كىرگۈزۈشنى ئېلىپ بېرىدۇ، ئۇدا `await` لار ئارىسىدا ۋاقىيا يوقىمايدۇ، سىستېما قارغۇشى ۋە ئاتوملۇق بۇيرۇق كېرەك ئەمەس.
- قول بىلەن سۈرۈلۈپ ئىلگىرىلىتىلىدىغان ۋاقىت: `MockClock` ئوپېراتسىيە سىستېمىسى ۋاقىتىنى ئوقۇمايدۇ، تېست ھەل قىلىش داۋرى قەدەم-قەدەم ئىلگىرىلىتىدۇ، ھەرىكلەتكۈچى ھەر قەدەمدە بىر مىللىسېكۇنت بېكىتلىك ئىلگىرىلىشىدۇ.
- كۆز قايتا ھاسىل قىلغۇدەك: ئوخشاش `ChaosCfg` كۆزى ئوخشاش بىر ئىنازات زەنجىرىنى ھاسىل قىلىدۇ، سانلىق ۋە ۋەزىمى بېك ئۆزگىرىشلىرى بىر-بىرىمەن سېلىشتۇرۇلۇشى مۇمكىن.

## ھۆججەت تەقسىماتى

| ھۆججەت                   | مەزمۇن                                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | مودۇل ئېلان قىلىش، ئوچۇق ئارائاللىقلىق ھەممىسى پاكېت يىلتىزىدىن كىرىملىنىدۇ.                    |
| `src/chaos.rs`           | `ChaosCfg`، `ChaosStat`، `is_enobufs` ۋە خالىقان ئاقار.                              |
| `src/clock.rs`           | `MockClock` ۋە ھەر مىللىسېكۇنتنىڭ نانوسېكۇنت تۇراقلىق قىممىتى.                                  |
| `src/wake.rs`            | `MockWake`، ئېلېمېنت يەرلىك ئويغىتىش تىزىملىتىشى ۋە ھەرىكلەتكۈچى نومۇرى.                        |
| `src/signal.rs`          | `SignalState`، `MockSignal` ۋە سىگنال ساقلاش ئورۇنلىرىنىڭ ئەركىن تىزىملىكى.                                |
| `src/topo.rs`            | `MockTopo` ۋە بېكىتلىك 12 پروتسېسسور تەقسىماتى.                                                 |
| `src/fs/`                | `MockFs` ساپ ئىچكى ساقلىغۇچ مۇندەرىجە دەرەخى ۋە `MockFile` تۇتقۇچلىرى.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` ۋە `FsBulkDirDriver` نىڭ ئىچكى ساقلىغۇچتىكى ئەمەلگە ئاشۇرۇلۇشى.                     |
| `src/net.rs`             | `MockNet`، `MockBufPool`، `MockManagedBuf`، `MockSock` ۋە `MockUnboundSock`.                    |
| `src/net_ext.rs`         | `NetExtDriver` نىڭ تەڭشەش، نازارەت قىلىش ۋە سانلىق مەلۇمات پاكېتلىرىنى ھاشلاش ئىقتىدارلىرى.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`、`ShmDriver` ۋە `TtyDriver` تەقلىدلىرى، شۇنداقلا `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`、`WatchDriver` ۋە `UdsHandlePassDriver` تەقلىدلىرى. |
| `src/ext.rs`             | `ExtChaosCfg`、`ExtChaosStat` ۋە كېڭەيتىلگەن خاتالىق قوشۇش سانلىرى.                            |
| `src/driver/`            | `MockDriver`، `MockPlatform`، ھەرىكەت ھالقاتى ۋە مۇختەلىي ئاسىنخرون ۋەزىپىلەر.                        |
| `examples/mock_chaos.rs` | تولۇق كۆرسىتىش: توپولوگىيە، نۆل كوپىيە، بىكار قىلىش، ھۆججەت، ئىجارە بۇفر، بېك كېتىلۈش ۋە ۋاقىت. |

## ئىشلىتىش ۋە ئارائاللىقلىق

```rust
//! يەككە تىرېددا بېكىت تەسسىر خاوس كەينىنى ھەرىكلەندۈرۈش: سىمۇلياتسىيە بوشلۇقىنى تەكشۈرۈش، ئىككى باسقۇچلۇق نۆل كاپىيە بىلەن يوللاش،
//! كەرنى يەنىلا بۇففېرنى قولىدا تۇتقاندا future نى بىكار قىلىش، سىمۇلياتسىيە فايلنى ئاقار شەكىلدە سىمۇلياتسىيە سوكېتقا يوللاش،
//! قوغدىلانغان قوبۇل بۇففېرىنى يىرتىپ 4KB سىپىم بېنىنى تارقاتىش.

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

/// قايتا ياراتقىلىق خاتالىق ئاقارىنىڭ دۇچىسى.
const SEED: u64 = 0x5eed_cafe;
/// نۆل كاپىيە كۆرسىتىش ئۈچۈن يۈك.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// سىمۇلياتسىيە فايلغا يېزىلىدىغان يۈك.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// قوغدىلانغان قوبۇلغا يوللىنىدىغان يۈك.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// بىر سىمۇلياتسىيە مىللىسېكۇنتىنىڭ نانوئېھىسى.
const NS_PER_MS: u64 = 1_000_000;
/// بېنا تارقاتىش كۆرسىتىشىدە يوللانغان سىپىم سانى، ئىككى 4KB بېنىدىن ئاشىدۇ.
const BURST_CNT: usize = 130;

/// ھالقات قەدىملىرى ئارا `fut` نى سوراپ، تاماملىنىغۇنچە داۋاملاشتۇرىدۇ.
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

/// 12 يادرولۇق، ئىككى تۈركۈملىك بوشلۇقنى ۋە بىر يادرۇ پىلاسلەشنى باسما.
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

/// ئىككى باسقۇچلۇق نۆل كاپىيە يوللاشنى ئىجرا قىلىپ يەنە شۇ بىر بۇففېرنى قايتۇرىدۇ.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // بىرىنچى باسقۇچ: كەرنى `MORE` نى يېتىپ بۇففېرنى قولىدا ساقلايدۇ.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ئىككىنچى باسقۇچ: `NOTIF` future نى ئاۋازلاپ يەنە شۇ بۇففېرنى قايتۇرىدۇ.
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

/// كەرنى يەنىلا بۇففېرنى قولىدا تۇتقاندا نۆل كاپىيە future نى تاشلاش.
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

  // future يوق بولدى، ئەمما سىپىم يەنىلا بۇففېرنى قولىدا.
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

/// سىمۇلياتسىيە فايلغا يېزىش، بوشلۇق رېزېرۋ قىلىش ۋە ئۇنى سىمۇلياتسىيە سوكېتقا ئاقار شەكىلدە يوللاش.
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

/// قوغدىلانغان قوبۇل بۇففېرىنى يىرتىپ كىرگۈزۈلگەن تۈگەشنى سىتاقلاش.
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

/// بىر نەچچە بېنا سىپىمىنى تولدۇرۇپ، بوش بېنالارنى تەقسىملىگۈچكە قايتۇرۇش.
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
  // قايتۇرۇلغان بېنىڭ كېچىككەن تاماملىنىشى كەلگەندە تاشلىنىشىنى كۈتۈش.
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

/// ئىككى سائەتنى ئوقۇپ، ھەرىكلەندۈرگۈچ ۋاقىتنى قول بىلەن ئىلگىرلىتىش.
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

/// خاوس مۇھرىكى يىغقان سانلىق مەلۇماتلارنى باسما.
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

تولۇق ئىجرا قىلىشقا بولىدىغان كۆرگەزمە [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) دىن كۆرۈۋېلىشقا بولىدۇ.

## ئارائاللىقلىق

### ھەرىكلەتكۈچى ۋە پلاتفورما

`MockPlatform` `Platform` نى ئەمەلگە ئاسرايدۇ: `probe_topo` `MockTopo` قايتۇرىدۇ، `new_driver` ھەرىكلەتكۈچى ۋە ئويغىتىش ۋەزىپىسىنى قايتۇرىدۇ؛ مۇناسىۋەتلىك تىپ `Topo`، `Wake` ۋە `Driver` ماساۋەتتە `MockTopo`، `MockWake` ۋە `MockDriver` بولىدۇ.

`MockDriver` پۈتۈن تېست ھەل قىلىش داۋرىنىڭ ھالىتىنى تۇتۇپ تۇرىدۇ، پەقەت ئۇنى يارىتىن ئېلېمېنتتا ئىشلىتىلىدۇ.

- `new` / `with_chaos`: `DriverCfg` بويىچە تىنچ ھەيدەتكۈچ يارىتىدۇ، ياكى ئاشكارا خائوس تەڭشەكلىرى بىلەن بىرلىكتە يارىتىدۇ؛ ھەر ئىككىسى `Rc<Self>` ۋە `MockWake` قايتۇرىدۇ. نۆۋەنچە `DriverCfg` ھېچقانداق ھەيدەتكۈچ ھالىتىنى تىزىمغا ئالدۇرۇشتىن بۇرۇنلا `InvalidInput` ئارقىلىق رەت قىلىنىدۇ.
- `tick`: ئۈنۈم نوپۇزىنى داۋاملىق تىزىملىكىگە قويۇپ بىر قەدەم ئىلگىرىلىتىدۇ، بۇ قەدەمدە تاماملانغان ھەرىكەت سانىنى قايتۇرىدۇ.
- `advance_clock` / `now_ns`: قول بىلەن ئىلگىرىلىتىش ياكى سىمۇللياتسىيە ۋاقىتىنى ئوقۇش.
- `chaos_stat`: سانلىق ئۈنۈمىنىڭ تۈرمۈكچە كۆپىنى ئېلىش.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: داۋاملىق ۋەزىمى سانى، 4KB بېك سانى، بۇلۇق باشلىنىش نۇقتىسى ۋە جەمئىي كېتىلگەن بېك سانى.
- `raw_wait_slot_cnt`: ئەسلىدىكى تەييارلىنىش ساقلاش ئورنى سانى؛ نۆل بولسا ھېچقانداق ساقلاش ئورنى سىزىپ كەتمىگەنلىكىنى بىلدۈرىدۇ.
- `tcp_pair` / `uds_pair`: جۇپتلاشقان ئىككى ئاقىم ئۇچىنى يارىتىش.
- `set_direct_io` بۇففېرسىز ئېچىلۇشنى قوبۇل قىلىشمىغانىنى تاللايدۇ.
- `take_wake_cnt` / `take_wake_record`: يەرلىك ئويغىتىش تىزىملىتىشىنى ئوقۇپ نۆلگە قايتۇرىدۇ؛ ئىككىنچىسى يەنە ئەڭ يېقىنقى ھوقۇق ئىگى ئېلېمېنتتا `wake_from_core` ئارقىلىق تىزىملىتىلگەن مەنبە يادروسىنى قايتۇرىدۇ.
- `Clock` نى ئەمەلگە ئاسرايدۇ: `now_ns` سىمۇللياتسىيە ۋاقىتقا يۆنىلىدۇ.
- `IoDriver` نى ئىجرا قىلىش: `flush_submit` ۋاقىتلىق ھالقاتنى يۆتكەيدۇ، `submit_wait` پەقەت بىر ۋىرتۇئال قەدەمنى ئىلگىرلىتىپ `timeout` نى يادىسىدىن چىقىرىدۇ، `reclaim_idle` بوش بېنالارنى دەرھال قايتۇرىدۇ، `local_wake` بۇ ھالقاتقا كۆرسىتىدىغان ئاۋازلىق قولتا تەمىنلەيدۇ. mock ھەقىقىي تىرېدنى توختاتمايدۇ: تور ۋە فايل ھالىتى مۇلكىيەتچى تىرېدگە تەۋە، ئىككى قەدەم ئارا ھەرىكەتنى تاماملايدىغان تاشقى مەنبە يوق؛ يىراق ئاۋازلاش پەقەت مۇلكىيەتچى تىرېدنى `unpark` قىلىدۇ، ھەقىقىي كۆزەتۈش ئۈچۈن ھەقىقىي park قىلىش كېرەك. ھەقىقىي توختاش بېكىت تەسسىرلىكنى بۇزۇپ Miri تەكشۈرۈشنى مۇمكىن ئەمەل قىلىدۇ، شۇڭا كۈتۈش ئۇقۇمى قوشۇن تەرەپنىڭ تاماملىنىشنى سوراپ يەنە ئىلگىرلىتىشى كېرەك، كەرنى `submit_wait` نىڭ توختاش ئۇقۇمى بويىچە چۈشىنىش بولمايدۇ.
- بىرلا ۋاقىتتا `NetDriver`، `TcpDriver`، `UdpDriver`، `UdsDriver`، `SendFileDriver` ۋە `FsDriver` نىمۇ ئەمەلگە ئاسرايدۇ، ھۆججەت ۋە سوكتى تەلىپلىرىنى ئوخشاش داۋاملىق تىزىملىككە نوپۇزغا قويىدۇ.

### خەتەرلىك تەنپىلىك ۋە سانلىق

`ChaosCfg` ئىنازات نىسبىتىنى تەسۋىرلايدۇ، پىرىسېنت تەرەپلىرى `with_*` ئۇسۇلى بىلەن تەڭشەلگەندە 100 گە قىسىلىدۇ.

- `seed`: قايتا ھاسىل قىلغۇدەك تاسادىپىي ئاقىمنىڭ كۆزى.
- `reorder_pct`: تارتىشقىچە تاماملىنىشنىڭ پىرىسېنتى.
- `short_io_pct`: يەتكۈزۈش قىسقارتىلغان پىرىسېنتى.
- `short_max_len`: قىسقا يەتكۈزۈشنىڭ ئەڭ چوڭ بېيت سانى.
- `enobufs_pct`: باشقۇرۇلغان بۇفر تەقسىملىنىشىدە مەغلۇب بولغان پىرىسېنتى.
- `zc_notif_delay_max`: نۆل كۆچۈرۈش ئۇقتۇرۇشىدىن بۇرۇنقى ئەڭ ئۇزۇن كېچىكتۈرۈش زەربە سانى؛ تىپى نۆل ئەمەسلىكىگە كاپالەتلىك قىلىنغان.
- `stale_cqe_pct`: كېچىككەن تاماملىنىش قالدۇرۇلغان پىرىسېنتى.
- `reclaim_every_tick`: ھەر قانچە سەن-سەندە بىر قېتىم دەلىك بېكلارنى كېتىدۇ، نۆل ئېتىۋېتىشنى بىلدۈرىدۇ.
- `new`: تىنچ تەنپىلىك، ئىنازات كىرگۈزۈلمەيدۇ؛ `Default` `new(0)` بىلەن تەڭ.
- `stress`: يۇقىرى كۈچلۈك تەنپىلىك، تارتىشقىچە 40%، قىسقا يەتكۈزۈش 35%، قىسقا يەتكۈزۈش چەكلىمىسى 64 بېيت، تۈگەش 15%، ئۇقتۇرۇش كېچىكىش 3 سەن-سەن، كېچىكىش 30%، ھەر 16 سەن-سەندە كېتىدۇ.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ھەر بىرى ماس تەرەپلىكنى يەرلىك ئۆزگەرتىدۇ.

`ChaosStat` سانلىق مەلۇمات ساقچىسى ساقلايدۇ: `submit_cnt` يوللانما سانى،`complete_cnt` تاماملىنىش سانى،`reorder_cnt` تەرتىپسىز تاماملىنىش سانى،`short_io_cnt` قىسقا يەتكۈزۈش سانى،`enobufs_cnt` تۈگەش قېتىملىرى (ھەۋز تۈگەش بىلەن كىرگۈزۈلگەن تۈگەش ھەممىسى سىپىملىنىدۇ)،`zc_more_cnt` `MORE` بار بىرىنچى تاماملىنىش سانى،`zc_notif_cnt` ئۇقتۇرۇش تاماملىنىش سانى،`cancel_cnt` يولىدىكى ۋەزىپىلەرنىڭ تاشلىنىش سانى，`orphan_drop_cnt` قويۇپ بېرىلگەن يەتەرلىك سىپىم سانى (تاماملىنىشتا قويۇپ بېرىلگەن يەتەرلىك سىپىملەر ۋە ھەر قانداق تىرېدتا يېيىلىشتا قويۇپ بېرىلگەن ئەللىنمىگەن ئۇچلار ھەممىسى سىپىملىنىدۇ)，`stale_cqe_injected_cnt` كىرگۈزۈلگەن كېچىككەن تاماملىنىش سانى，`stale_cqe_ignored_cnt` تاشلانغان كېچىككەن تاماملىنىش سانى،`reclaim_page_cnt` قايتۇرۇلغان بېنا سانى.

`is_enobufs` خاتالىق كىرگۈزۈلگەن تۈگەشمۇ يوق دەپ جۇۋاپلىيدۇ: `OutOfMemory` دەپ تۈرلىنىدۇ، ۋە سىستېما كودى كىرگۈزۈلگەن بەلگە `105` غە تەڭ. خاتالىق قىممىتى نۆل يادرو ئېرىشىدۇ، ھەۋز تۈگەش بىلەن كىرگۈزۈلگەن تۈگەش بىر خىل خاتالىقنى قايتۇرىدۇ.

### توپولوگىيە

`MockTopo` 2 بىر تەڭ ئەمەس مەلۇمات ئېھتىياجى تۈگۈنىنى سىمۇللياتسىيە قىلىدۇ، ھەر بىر تۈگۈندە 2 پېرىنسىپ يادروسى ۋە 2 ئېنېرگىيە ئۈنۈمى يادروسى بار، ھەر بىر پېرىنسىپ يادروسىدا 2 ھېپېرتىرىدلىق ۋەت ۋارىس بار، جەمئىي 12 لوگىك پروتسېسسور.

- `new` / `with_cpu_li` / `Default`: بوش تەقسىماتنى قۇرىدۇ، ياكى چاقىرىغۇچى تەمىنلىگەن پروتسېسسور تىزىملىكى بويىچە قۇرىدۇ.
- `reset_pin`: ھازىرقى ئېلېمېنتنىڭ يادروغا باغلىنىش تىزىملىتىشىنى تازىلايدۇ.
- `Topology`: `probe` بېكىتلىك تەقسىماتنى قايتۇرىدۇ، `allowed_cpu_li` پروتسېسسور تىزىملىكىنى بېرىدۇ، `pin_current` ھازىرقى پروتسېسسورنى تىزىملىتىدۇ، `pin_verify` تىزىملىتىشنى تەكشۈرىدۇ.

### ئويغىتىش

`MockWake` ئېلېمېنت ئارىلىق ئويغىتىش ۋەزىپىسى، `RemoteWake` نى ئەمەلگە ئاسرايدۇ.

- `wake` / `wake_from_core`: ھوقۇق ئىگى ئېلېمېنتتا سانلىقنى قوشۇپ ئۆتىدۇ، `wake_from_core` يەنە مەنبە يادروسىنى تىزىملىتىدۇ؛ باشقا ئېلېمېنتتا ھەر ئىككىسى پەقەت `Thread::unpark` نى چاقىرىدۇ، تىزىملىتىش جەدۋىلىنى ئۆزگەرتەلمەيدۇ.
- ھەرىكلەتكۈچى تۈگىتىلگەندىن كېيىن كەلگەن ئويغىتىش تىزىملىتىش بېرىنى قايتا قۇرمىغۇ، ئېلېمېنت يەرلىك تىزىملىتىش جەدۋىلى قالمايدۇ.
- `MockDriver::take_wake_record` سانلىق ۋە ئەڭ يېقىنقى مەنبە يادروسىنى ئوقۇپ نۆلگە قايتۇرىدۇ؛ `take_wake_cnt` پەقەت سانلىقنى قايتۇرىدۇ، بۇ تىزىملىتىشمۇ نۆلگە قايتۇرۇلىدۇ.

### ۋاقىت

`MockClock` ئوپېراتسىيە سىستېمىسى ۋاقىتىنى ئوقۇمايدىغان بىر تەرەپلىك ۋاقىت سېسېمىسى.

- `new`: نۆل ۋاقىتتا توختىيدۇ.
- `now_ns` / `tick_cnt`: ھازىرقى نانوسېكۇنت سانى ۋە ئىجرا قىلىنغان قەدەم سانى.
- `advance` / `advance_ns`: ۋاقىت ئارىلىقى ياكى نانوسېكۇنت سانى بويىچە ئىلگىرىلىتىدۇ، تويۇنچە قوشىدۇ.
- `step_tick`: بېرىلگەن نانوسېكۇنت سانىغا ئىلگىرىلىتىپ قەدەم سانىنى بىر ئاشۇرىدۇ.
- `Clock::now_ns`: تەبىئىي ئۇسۇل بىلەن ئوخشاش ئىسىم، ئوخشاش ئوقۇمغا يۆنىلىدۇ.

### خاتىرىت سىستېمىسى

`MockFs` `FsDriver` نىڭ سىرتىدىكى سۇپىك خاتىرىت ئىجرائىسى: يىلتىز مۇنبىر `/`، يول `/` ۋە `\` بويىچە پارچىلىنىپ `.` ۋە `..` يۆتكىلىدۇ، ھەر بىر ئېچىلغان ھۆججەت بىر ۋەزىپىگە ماس كېلىدۇ، مۇنبىر تىزىملىكى ئاتالغۇ بويىچە تەرتىپلىنىدۇ. `MockFile` نومۇرلۇق ۋەزىپە، `Debug` نى ئەمەلگە ئاسرايدۇ.

- ئاچقاندا `direct`، `create`، `create_new` ۋە `truncate` نى تەكشۈرىدۇ؛ ئاتا يولى چوقۇم قىسقۇچ بولۇشى كېرەك؛ مۇستەقىل يارىتىشتا ئاللىقاچان ئىشلىتىلگەن نامغا (ئاسما سىمۋوللۇق ئۇلانمىلارنىمۇ ئۆز ئىچىگە ئالغاندا) يولۇقسا `AlreadyExists` قايتۇرىدۇ، ھەمدە ئاخىرقى بۆلەكتىكى ئۇلانمىنى ئەگەشمەيدۇ.
- پەقەت قوشۇپ يېزىش ھالىتىدە ئاچقاندىلا يېزىش ھوقۇقىغا ئېرىشىدۇ؛ يېزىش ھەمىشە ھۆججەتنىڭ ئاخىرىغا ئورۇنلىشىدۇ؛ يېڭى ھۆججەت يارىتىشتا چاقىرغۇچى ئۆتكۈزگەن ھوقۇق بىتلىرى ئىشلىتىلىدۇ، مېزبان umaskى قوللىنىلمايدۇ؛ قايتا ئېچىش مەۋجۇت ھوقۇقلارنى ئۆزگەرتمەيدۇ.
- ئوقۇش-يېزىش ھوقۇقى ئاچقان ۋاقىتتىكى ھالەت بويىچە تەكشۈرۈلىدۇ؛ قوشۇپ يېزىش ھۆججەتنىڭ ئاخىرىغا ئورۇنلىشىدۇ؛ بوش بولمىغان يېزىش ھۆججەتنى نۆلگە كېڭەيتىدۇ؛ بوش يېزىش نۆلنى قايتۇرىدۇ، ئۇزۇنلۇق ۋە ۋاقىت مۇھرى ئۆزگەرمەيدۇ؛ `file_alloc` پەقەت سىغىم ئالدىن ساقلايدۇ؛ `file_set_len` ئۇزۇنلۇقنى تەڭشەيدۇ؛ ئادرېس بوشلۇقىدىن ئېشىپ كەتكەن ئۇزۇنلۇق رەت قىلىنىدۇ، ئالدىن ساقلاش مەغلۇپ بولسا ئىچكى ساقلىغۇچ يېتەرسىزلىكى قايتۇرۇلىدۇ.
- تىزىمغا ئېلىنغان ئەسلى قولىپ تىزىمغا ئېلىنغان ۋاقىتتىكى ئاچىش ھالىتى ۋە inode نىڭ ھاياتلىقىنى ساقلايدۇ؛ پەقەت بىر قېتىملا قاپلىغۇچىغا ئۆتكۈزۈلەلەيدۇ؛ قاپلىغۇچقا ئۆتكۈزۈلگەندىن كېيىن يېپىلىشى ئەسلىدىكى پايدىلىنىشنى قويۇۋېتىدۇ.
- مۇنبىر ھەرىكلەرى يارىتىش، رېكرېسىۋ يارىتىش، ھۆججەت ئۆچۈرۈش، قۇر مۇنبىر ئۆچۈرۈش، قايتا ئاتالاش، مۇنبىر ماسلىشىش ۋە تىزىملىنىشنى كۆپلىىدۇ؛ يىلتىز مۇنبىر ئۆچۈرۈشمۇ ياكى قايتا ئاتالاشمۇ بولمايدۇ، قايتا ئاتالاش مۇنبىرنى ئۆزىنىڭ ئاستى تۈگىنىگە يۆتكەيمەس.
- يول رەسمىي UTF-8 ئەمەسلىكى، دائىرە ئادرېس بوشلۇقىدىن ئېشىپ كېتىش، مۇنبىر قۇر بولماسلىقى قاتارلىق ئەھۋاللار ماس `io::ErrorKind` غا ئايلاندۇرۇلىدۇ.

`FsDriver` نىڭ ئالاقىدار تىپى `File` بولۇپ `MockFile`، ئۇسۇللىرى ئارىسىدا `file_open`،`file_read_at`،`file_write_at`،`file_sync`，`file_set_len`،`file_alloc`،`file_advise`،`file_stat`，`file_close`،شۇنداقلا `fs_stat`،`fs_mkdir`，`fs_mkdir_all`،`fs_unlink`，`fs_rmdir`，`fs_rename`،`fs_sync_dir`，`fs_read_dir` بار.

`SendFileDriver` نىڭ `send_file_raw` سىمۇللياتسىيە ھۆججىتىدىن بەلگىلەنگەن ئارىلىقنى ئوقۇپ ئاقىم ئۇچىغا يېزىدۇ، ھەقىقىي بېيت سانىنى قايتۇرىدۇ.

### بۇفر ئامبارى ۋە سوكتى

`MockBufPool` `NetDriver::buf_pool_new` تەرىپىدىن يارىتىلىدۇ، بېكىتلىك ساندىكى نۆل تۇنجى قېتىملىق بۆلەكلەرنى ساقلايدۇ.

- `total_cap` / `buf_len` / `free_cnt`: بۆلەك جەمئىي سانى، ھەر بۆلەكنىڭ بېيت سانى ۋە ھازىرقى بوش سانى.
- بىلەك ئېلىش مەغلۇپ بولسا `ENOBUFS` خاتالىقى بېرىلىدۇ، كىرگۈزۈلگەن تۈگەشمۇ بىر خىل خاتالىققا يېتىدۇ؛`buf_acquire` ۋە ھەر قىسىم قوغدىلانغان قوبۇل يوللىرى بىر خىل كىرگۈزۈلگەن تۈگەش سانلىق مەلۇماتىنى ئورتاق ئىشلىتىدۇ، شۇڭا UDP قوغدىلانغان قوبۇل پاكېتىنىڭ ھەۋز تۈگەشى mock دا مۇ ئىشەنچىلىك كۆرۈنىدۇ.
- `MockManagedBuf` ئىجارە بېرىلگەن بۆلەك: `as_slice` تەييارلانغان ئالدى قىسمىنى بېرىدۇ، `cap` پۈتۈن بۆلەكنىڭ سىغىمىنى بېرىدۇ، `Deref`، `AsRef`، `Debug`، `IoBuf`، `IoBufMut` ۋە `SetLen` نى ئەمەلگە ئاسرايدۇ؛ تۈگىتىلگەندە بۆلەكنى ئامبارغا قايتۇرىدۇ.

`MockSock` ھەرىكلەندۈرگۈچكە تىزىلغان سوكېت قولتا. `MockUnboundSock` ھەرىكلەندۈرگۈچ ئاچقان ئەمما ۋاقىئەت ھالقاتىغا تاپشۇرۇلمىغان قولتا؛`sock_adopt` ھەرىكلەندۈرگۈچ بىلەن مۇلكىيەتچى تىرېدنى تەكشۈرىدۇ، تاشقى قولتا `Unsupported` خاتالىقى بېرىدۇ؛ قوبۇل قىلىنغان ئەمما ئالماپ بولمىغان قولتا مۇلكىيەتچى تىرېددا ياكى باشقا تىرېدتا يېيىلىشتا، ئۇچ نومۇرى ھەرىكلەندۈرگۈچنىڭ ئورتاق قويۇپ بېرىش ھالقاتىغا يېزىلىدۇ، ھەرىكلەندۈرگۈچ كېيىنكى قەدەمدە قويۇپ بېرىدۇ، بۇ `UnboundSock` نىڭ `Send` ۋە سىزىقلىق مۇلكىيەت كېلىشىمىگە ماس كېلىدۇ.

`NetDriver` نىڭ ئۇسۇللىرى: `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new` ۋە `sock_close`، ستاندارد كۇتۇپخانا سوكتىدىن ئالماشتۇرۇش ئۇسۇللىرى ھەر ئىككىسى `Unsupported` قايتۇرىدۇ.

`TcpDriver` `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` ۋە `tcp_shutdown` نى قاپلايدۇ؛ `tcp_connect_with` ئالدى بىلەن ئۇلىنىپ، ئاندىن بۇفېرنى يوللايدۇ. ۋىلدكارت بىلەن ئاڭلاش ئارقىلىق قوبۇل قىلىنغان ئۇلىنىشلاردا خېرىدارنىڭ قاقما نىشانى يەرلىك ئادرېس قىلىنىدۇ؛ ۋاقىتلىق پورتلار تۈگەپ قالسا باغلاش `AddrInUse` قايتۇرىدۇ. `listen` چاقىرىلمىغان ئېقىم سوكتىدا accept ئىجرا قىلىنسا `InvalidInput` ئارقىلىق تاماملىنىدۇ.

`UdpDriver` `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`、`udp_recv_from`、`udp_recv_connected`、`udp_recv_meta_from`、`udp_recv_batch`、`udp_send_to`、`udp_send_connected`、`udp_send_batch` ۋە `udp_send_gso` نى قاپلايدۇ؛ شۇنداقلا توسالغۇسىز `try_recv_from`、`try_recv_connected`、`try_send_to`、`try_send_connected`、`try_recv_batch`、`try_send_batch` ۋە `try_send_gso` مۇ بار. `udp_recv_meta_from` ۋە توپلاملىق يول بىر خىل مېتا-سانلىق مەلۇماتنى بېرىدۇ: `len` قوبۇل قىلىش بوفېرىنىڭ سىغىمىدىن ئېشىپ كەتمەيدۇ، `truncated` سانلىق مەلۇمات پاكېتىنىڭ قىسقارتىلغانلىقىنى بەلگىلەيدۇ، بۆلەك چوڭلۇقى ۋە ECN بىتلىرى ئەسلى ھالىتىدە ساقلىنىدۇ؛ كۆڭۈلدىكى `udp_recv_managed_from` `buf_acquire` ئارقىلىق بۆلەك ئالىدۇ ۋە باشقا باشقۇرۇلغان بۆلەك ئېلىش جەريانلىرى بىلەن تۈگەش ئېنفۇزىيەسىنى ئورتاق ئىشلىتىدۇ. كۆڭۈلدىكى بۆلەك يۈكى 1472 بايت، سانلىق مەلۇمات پاكېتلىرىنىڭ ۋاقىتلىق پورتلىرى 50000 دىن باشلاپ تەقسىملەنىدۇ، تۈگەپ قالسا باغلاش `AddrInUse` خاتالىقىنى قايتۇرىدۇ.

`UdsDriver` تۆۋەندىكىلەرنى كۆپلىىدۇ: `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` ۋە `uds_shutdown`؛ يول كۈزۈتمە تىزىملىكى ئوخشاش يول بىر قېتىملا باغلانالايدىغانلىقىنى كاپالەتلەندۈرىدۇ، يەرلىك ئادرېس بېكىتىلمىگەن ئادرېس بىلەن ئىپادىلىنىدۇ.

### كېڭەيتىلگەن ھاوسىپىل سىمۇلياتسىيە

- `ExtChaosCfg` ۋە `ExtChaosStat`: مۇنبىر كۆزىتىشى ئېشىپ چىقىش (`watch_overflow_pct`)، تەرتىپ بۇزۇلۇش (`watch_reorder_pct`)، بېيت قۇلۇپ زىددىيىتى (`lock_conflict_pct`)، UDS قولدەك چەكلىمە يوقۇمى (`handle_quota_cap`) ۋە كونترول خەت-خات بۇلغىمى (`cmsg_trunc_pct`) كىرگۈزۈلۈيدۇ.
- قاپلاش كېلىشىملىرى: `WatchDriver`، `MountWatchDriver`، `FsExtDriver` (inode، قاتتىق كۆزىلىش، يۇمشاق كۆزىلىش، دائىرە قۇلۇپى، ۋاقىت بەلگىسى ۋە ۋېكتور ئوقۇش-يېزىش)، `FsBulkDirDriver`، `NetExtDriver`، `UdsHandlePassDriver`، `ShmDriver`، `ProcSpawnDriver` ۋە `TtyDriver`، ھەممىسى بىر يادرو سىستېما قارغۇسىز ھالەتتە بولۇپ Miri قاتتىق تەكشۈرۈشىگە ماسلاشتۇرۇلغان.
- ماس تۇتقۇچلار: `MockDirWatch`、`MockMountWatch`、`MockShm`、`MockSignal`、`MockRawGuard`؛ `MockDriver::proc_record` بۇ pid نىڭ `MockSpawnRecord` ىنى قايتۇرىدۇ، پروگرامما، پارامېتىرلار، مۇھىت، خىزمەت مۇندەرىجىسى، ۋارىسلىق تۇتقۇچلار، يەتكۈزۈلگەن سىگناللار ۋە تۇتۇپ تۇرۇلغان ھالەت خاتىرىلىنىدۇ.

## ئېففاكتىپلىق باھالاش تەپسىلاتى

${ ./bench/detail.md }
