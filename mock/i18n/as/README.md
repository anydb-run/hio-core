# hio_mock

hio-ৰ নিৰ্ধাৰণমূলক কেঅ’ছ বেকএণ্ডে একক-ক’ৰ ইভেণ্ট লুপৰ বাবে পুনৰুৎপাদনযোগ্য ফল্ট ইনজেকশন, সম্পূৰ্ণ মেম’ৰি-ভিত্তিক ফাইল চিষ্টেম আৰু নেটৱৰ্ক, লগতে হাতেৰে আগবঢ়োৱা ঘড়ী প্ৰদান কৰে। ই সমাপ্তি-ভিত্তিক অপাৰেচনৰ দাখিল, সমাপ্তি, বাতিলকৰণ আৰু পুনৰুদ্ধাৰ একেটা পৰীক্ষা-লুপৰ ভিতৰত ৰাখে, যাতে প্ৰকৃত কাৰ্ণেল অবিহনেও জিৰ’-কপি, বাফাৰ লিজ আৰু পৃষ্ঠা পুনৰুদ্ধাৰৰ পথসমূহ বাৰংবাৰ সত্যাপন কৰিব পাৰি।

## কাৰ্যক্ষমতা মূল্যায়ন

${ ./bench.md }

## মূল বৈশিষ্ট্য

- Single-core fault injection: সকলো operation একে thread ৰ driver ত queue হয়, seed অনুসৰি out-of-order completion, short transfer, managed buffer exhaustion আৰু late completion inject কৰে।
- Paged slab table: `PagedSlab` এ 4KB page ত 64 টা in-flight slot ধৰে; সম্পূৰ্ণ খালী page exponential moving average watermark অনুসৰি periodic reclaim বা manual reclaim ত মুকলি কৰা হয়; reclaim এ `gen_floor` বঢ়ায়, late completion এ reused slot নাপায়।
- দুই-পৰ্যায়ৰ জিৰ’-কপি: `tcp_send_zc`-এ প্ৰথমে `MORE` সংলগ্ন এটা সমাপ্তি পায়, বাফাৰটো এতিয়াও কাৰ্ণেলৰ অধীনত থাকে, পিছত `NOTIF`-এহে টাস্কটো জগাই একেটাই বাফাৰ ঘূৰাই দিয়ে; টাস্কটো পেলাই দিলে, `hio_slab::RawGuard` টোকেনে স্বত্ব স্লটতেই ৰাখে, জাননী আহিলেহে ইয়াক মুক্ত কৰে।
- ক্ষমতা সামঞ্জস্য: `cap()`-এ কেৱল প্ৰকৃততে কাৰ্যকৰী কৰা ক্ষমতাবোৰ ঘোষণা কৰে, মেম’ৰি নেটৱৰ্কত কাৰ্ণেল TLS বিৱৰক নাই, সেয়েহে `ktls` মিছা।
- পাৰ-মেম'ৰি বেকএণ্ড: `MockFs`-এ ডাইৰেক্টৰি ট্ৰি আৰু ফাইল কনটেণ্ট সংৰক্ষণ কৰে, `MockNet`-এ বাইট ৰিং ব্যৱহাৰ কৰি ষ্ট্ৰীম এণ্ডপইণ্ট সংযোগ কৰে, ডেটাগ্ৰামে বাল্ক প্ৰেৰণ-গ্ৰহণ, ছেগমেণ্টেড আনলোড, সংযুক্ত প্ৰেৰণ-গ্ৰহণ (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL আৰু এক্সপ্লিসিট কংজেষ্টন নটিফিকেচন বিট সমৰ্থন কৰে।
- মেম'ৰী-স্থিতিত সংকেত ইনজেচন: `SignalState`-ই স্ল'ট-ফ্ৰী-লিষ্টৰ জৰিয়তে `MockSignal` নিগজনাৰ সংৰক্ষণ কৰে, `inject_signal` আৰু `inject_signal_err`-ই সংকেত-বাইটম'পৰু অৱলম্বনকৰি ডেলিভাৰী আৰু ৰোগৰ সংকেত প্ৰদান কৰে, ক্ৰমিক `await`-ৰ মাজত কোনো ইভেন্ট নাগ'মে, কোনো চিষ্টেম-কল বা এটমিক ইনষ্টিউচনৰ প্ৰয়োজন নাই।
- Manual clock: `MockClock` এ OS time নপঢ়ে, test loop এ step অনুসৰি আগবঢ়ায়, driver প্ৰতি step ত fixed এ মিলিসেকেণ্ড আগবাঢ়ে।
- Seed reproducible: একে `ChaosCfg` seed এ একে fault sequence উৎপন্ন কৰে, counter আৰু slot/page পৰিৱৰ্তন step-by-step তুলনা কৰিব পাৰি।

## ফাইল লেআউট

| ফাইল                     | বিষয়বস্তু                                                                                           |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Module exports, public interfaces বোৰ package root ৰ পৰা import কৰা হয়।                             |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` আৰু যাদৃচ্ছিক স্ট্ৰিম।                              |
| `src/clock.rs`           | `MockClock` আৰু প্ৰতি মিলিসেকেণ্ডৰ nanosecond constant।                                              |
| `src/wake.rs`            | `MockWake`, thread-local wake registration আৰু driver id।                                            |
| `src/signal.rs`          | `SignalState`, `MockSignal` আৰু সংকেত-স্ল'ট ফ্ৰী-লিষ্ট।                                |
| `src/topo.rs`            | `MockTopo` আৰু fixed 12-processor layout।                                                            |
| `src/fs/`                | `MockFs`-ৰ পাৰ-মেম'ৰি ডাইৰেক্টৰি ট্ৰি আৰু `MockFile` হেণ্ডল।                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | `FsExtDriver` আৰু `FsBulkDirDriver`-ৰ মেম'ৰি ইমপ্লিমেনটেচন।                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` আৰু `MockUnboundSock`।                        |
| `src/net_ext.rs`         | `NetExtDriver`-ৰ টিউনিং, প্ৰ'বিং আৰু হেছেড ডেটাগ্ৰাম।                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` আৰু `TtyDriver`-ৰ মুকাক, লগতে `MockSpawnRecord` / `MockShm` / `MockRawGuard`। |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` আৰু `UdsHandlePassDriver`-ৰ মুকাক। |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` আৰু এক্সটেণ্ডেড ফল্ট ইনজেকচন কাউণ্ট।                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, অপাৰেচন শাৰী আৰু বিভিন্ন অসিংক্ৰোনাছ টাস্ক।                        |
| `examples/mock_chaos.rs` | সম্পূৰ্ণ demo: topology, zero-copy, cancellation, files, leased buffers, page reclamation আৰু clock। |

## ব্যৱহাৰ আৰু interface

```rust
//! একক থ্ৰেডত নিৰ্ধাৰণমূলক কেঅ’ছ বেকএণ্ড চলোৱা: অনুকৰিত টপ’লজি অনুসন্ধান কৰা, দুই-পৰ্যায়ৰ জিৰ’-কপি প্ৰেৰণ ব্যৱহাৰ কৰা,
//! কাৰ্ণেলে এতিয়াও বাফাৰ ধৰি ৰাখোঁতে future বাতিল কৰা, অনুকৰিত ফাইল অনুকৰিত চকেটলৈ স্ট্ৰিম কৰা,
//! পৰিচালিত গ্ৰহণ বাফাৰ লিজত লোৱা আৰু 4KB স্লট পৃষ্ঠা সংকোচন কৰা।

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

/// পুনৰুৎপাদনযোগ্য ফল্ট স্ট্ৰিমৰ বীজ।
const SEED: u64 = 0x5eed_cafe;
/// জিৰ’-কপি প্ৰদৰ্শনৰ পেল’ড।
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// অনুকৰিত ফাইলত লিখিবলগীয়া পেল’ড।
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// পৰিচালিত গ্ৰহণলৈ পঠিয়াবলগীয়া পেল’ড।
const MANAGED_TEXT: &[u8] = b"managed receive";
/// এটা অনুকৰিত মিলিছেকেণ্ডত নেন’ছেকেণ্ডৰ সংখ্যা।
const NS_PER_MS: u64 = 1_000_000;
/// পৃষ্ঠা সংকোচন প্ৰদৰ্শনত দাখিল কৰা স্লটৰ সংখ্যা, দুটা 4KB পৃষ্ঠাতকৈ অধিক।
const BURST_CNT: usize = 130;

/// লুপৰ খোজসমূহৰ মাজত সম্পূৰ্ণ নোহোৱালৈকে `fut` পোল কৰক।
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

/// 12টা CPU আৰু দুটা ন’ডৰ টপ’লজি তথা এবাৰ ক’ৰ স্থাপন প্ৰিণ্ট কৰক।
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

/// দুই-পৰ্যায়ৰ জিৰ’-কপি প্ৰেৰণ কৰক আৰু একেটাই বাফাৰ ঘূৰাই দিয়ক।
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // প্ৰথম পৰ্যায়: কাৰ্ণেলে `MORE` প্ৰেৰণ কৰে আৰু বাফাৰ ধৰি ৰাখে।
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // দ্বিতীয় পৰ্যায়: `NOTIF`-এ future জগায় আৰু একেটাই বাফাৰ ঘূৰাই দিয়ে।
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

/// কাৰ্ণেলে এতিয়াও বাফাৰ ধৰি ৰাখোঁতে জিৰ’-কপি future পেলাই দিয়ক।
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

  // future আৰু নাই, কিন্তু স্লটটোৱে এতিয়াও বাফাৰ ধৰি ৰাখিছে।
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

/// অনুকৰিত ফাইলত লিখক, ঠাই সংৰক্ষণ কৰক আৰু ইয়াক অনুকৰিত চকেটলৈ স্ট্ৰিম কৰক।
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

/// পৰিচালিত গ্ৰহণ বাফাৰ লিজত লওক আৰু ইনজেক্ট কৰা নিঃশেষণ সহ্য কৰক।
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

/// কেবাটাও স্লট পৃষ্ঠা ভৰাই, তাৰ পিছত খালী পৃষ্ঠাসমূহ এলোকেটৰলৈ ঘূৰাই দিয়ক।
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
  // পুনৰুদ্ধাৰ কৰা পৃষ্ঠাৰ বিলম্বিত সমাপ্তি উপস্থিত হৈ পেলাই দিয়া হোৱালৈ অপেক্ষা কৰক।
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

/// দুটা ঘড়ী পঢ়ক আৰু ড্ৰাইভাৰৰ সময় হাতেৰে আগবঢ়াওক।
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

/// কেঅ’ছ ইঞ্জিনে সংগ্ৰহ কৰা কাউণ্টাৰসমূহ প্ৰিণ্ট কৰক।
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

সম্পূৰ্ণ ৰাণেবল ডেম'ৰ [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) চাওক।

## Interface

### Driver আৰু Platform

`MockPlatform` এ `Platform` implement কৰে: `probe_topo` এ `MockTopo` ঘূৰাই দিয়ে, `new_driver` এ driver আৰু wake handle ঘূৰাই দিয়ে; associated type `Topo`, `Wake` আৰু `Driver` ক্ৰমে `MockTopo`, `MockWake` আৰু `MockDriver`।

`MockDriver` এ গোটেই test loop ৰ state ৰাখে, ইয়াক কেৱল সৃষ্টি কৰা thread ত ব্যৱহাৰ কৰিব পাৰি।

- `new` / `with_chaos` অনুসৰি `DriverCfg`-ৰ ভিত্তিত শান্ত ড্ৰাইভাৰ সৃষ্টি কৰে, অথবা স্পষ্ট কেওছ কনফিগাৰেচন সংযোগ কৰে; দুয়োটাই `Rc<Self>` আৰু `MockWake` ঘূৰাই দিয়ে। অবৈধ `DriverCfg` জ্যামিতি যিকোনো ড্ৰাইভাৰ অৱস্থা ৰেজিষ্টাৰ কৰাৰ আগতেই `InvalidInput`-ৰে প্ৰত্যাখ্যান কৰা হয়।
- `tick`: staging queue ক in-flight list লৈ পঠিয়াই এটা step আগবঢ়ায়, এই step ত সম্পূৰ্ণ হোৱা operation ৰ সংখ্যা ঘূৰাই দিয়ে।
- `advance_clock` / `now_ns`: manually আগবঢ়ায় বা simulated time পঢ়ে।
- `chaos_stat`: counter ৰ snapshot লয়।
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: in-flight slot সংখ্যা, 4KB page সংখ্যা, generation floor আৰু cumulative reclaimed page সংখ্যা।
- `raw_wait_slot_cnt`: প্ৰাথমিক ৰেডি-প্ৰতীক্ষা স্লটৰ সংখ্যা; শূন্য হ'লে স্লট লিক নাই বুলি বুজায়।
- `tcp_pair` / `uds_pair`: সংযুক্ত stream endpoint ৰ এযোৰ সৃষ্টি কৰে।
- `set_direct_io`: বাফাৰবিহীন খোলা গ্ৰহণ কৰিব নে নকৰিব বাছনি কৰে।
- `take_wake_cnt` / `take_wake_record`: local wake record পঢ়ি zero কৰে; দ্বিতীয়টোে owner thread ত `wake_from_core` ৰ জৰিয়তে registration হোৱা latest source core ঘূৰাই দিয়ে।
- `Clock` implement কৰে: `now_ns` simulated clock লৈ forward কৰে।
- `IoDriver` কাৰ্যকৰী কৰা: `flush_submit`-এ সাময়িক শাৰী স্থানান্তৰ কৰে, `submit_wait`-এ কেৱল এটা ভাৰ্চুৱেল খোজ আগবঢ়ায় আৰু `timeout` উপেক্ষা কৰে, `reclaim_idle`-এ লগে লগে খালী পৃষ্ঠা পুনৰুদ্ধাৰ কৰে, `local_wake`-এ এই লুপটোলৈ নির্দেশ কৰা ৱেকআপ হেণ্ডেল ঘূৰায়। mock-এ প্ৰকৃত থ্ৰেড park নকৰে: নেটৱৰ্ক আৰু ফাইলৰ অৱস্থা দুয়োটাই গৰাকী থ্ৰেডৰ অন্তৰ্গত, দুটা খোজৰ মাজত অপাৰেচন সম্পূৰ্ণ কৰিব পৰা কোনো বাহ্যিক উৎস নাই; দূৰৱৰ্তী ৱেকআপে কেৱল গৰাকী থ্ৰেড `unpark` কৰে, ইয়াক পৰ্যবেক্ষণ কৰিবলৈ সঁচাকৈয়ে park কৰাটো আৱশ্যক। প্ৰকৃত ব্লকিংয়ে নিৰ্ধাৰণযোগ্যতাও নষ্ট কৰে আৰু Miri-এ পৰীক্ষা কৰিব নোৱাৰা কৰি পেলায়, সেয়েহে অপেক্ষাৰ সিমাণ্টিক্সত আহ্বানকাৰীয়ে সমাপ্তি পোল কৰি পুনৰ আগবঢ়াব লাগে, ইয়াক কাৰ্ণেল `submit_wait`-ৰ ব্লকিং সিমাণ্টিক্সৰ দৰে বুজিব নালাগে।
- একেই সময়ে `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` আৰু `FsDriver` implement কৰে, file আৰু socket request বোৰ একে in-flight list ত ৰাখে।

### Chaos configuration আৰু counters

`ChaosCfg` এ fault rate বৰ্ণনা কৰে, percentage field বোৰ `with_*` method ৰে set কৰোঁতে 100 লৈ clamp কৰা হয়।

- `seed`: reproducible random stream ৰ seed।
- `reorder_pct`: completion out-of-order ৰ percentage।
- `short_io_pct`: transfer short হোৱাৰ percentage।
- `short_max_len`: short transfer ৰ maximum byte সংখ্যা।
- `enobufs_pct`: managed buffer allocation fail ৰ percentage।
- `zc_notif_delay_max`: জিৰ'-কপাই নটিফিকেচনৰ আগতে সৰ্বাধিক ডিলে টিকৰ সংখ্যা, টাইপে ন'ন-জেৰ' বুলি নিশ্চিত কৰে।
- `stale_cqe_pct`: late completion ৰাখি থোৱাৰ percentage।
- `reclaim_every_tick`: কিমান tick ৰ মূৰে মূৰে idle page reclaim কৰে, zero মানে বন্ধ।
- `new`: calm configuration, কোনো fault inject নকৰে; `Default` মানে `new(0)` ৰ সমতুল্য।
- `stress`: high-intensity configuration, reorder 40%, short transfer 35%, short transfer max 64 byte, exhaustion 15%, notification delay 3 tick, late 30%, প্ৰতি 16 tick ত reclaim।
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: সংশ্লিষ্ট field বোৰ এটাৰ পিছত এটা override কৰে।

`ChaosStat`-এ কাউণ্টাৰ সংৰক্ষণ কৰে: `submit_cnt` দাখিলৰ সংখ্যা, `complete_cnt` সমাপ্তিৰ সংখ্যা, `reorder_cnt` ক্ৰমবিভ্ৰষ্টতাৰ সংখ্যা, `short_io_cnt` চমু স্থানান্তৰৰ সংখ্যা, `enobufs_cnt` নিঃশেষণৰ সংখ্যা (পূল নিঃশেষণ আৰু ইনজেক্ট কৰা নিঃশেষণ দুয়ো গণনা কৰা হয়), `zc_more_cnt` `MORE` সংলগ্ন প্ৰথম সমাপ্তিৰ সংখ্যা, `zc_notif_cnt` জাননী সমাপ্তিৰ সংখ্যা, `cancel_cnt` চলমান টাস্ক পেলাই দিয়াৰ সংখ্যা, `orphan_drop_cnt` মুক্ত কৰা অনাথ স্লটৰ সংখ্যা (সমাপ্তিৰ সময়ত মুক্ত কৰা অনাথ স্লট আৰু যিকোনো থ্ৰেডত ডিস্ট্ৰাক্টৰ চলোতে মুক্ত কৰা দত্তক নলোৱা এণ্ডপইণ্ট দুয়ো গণনা কৰা হয়), `stale_cqe_injected_cnt` ইনজেক্ট কৰা বিলম্বিত সমাপ্তিৰ সংখ্যা, `stale_cqe_ignored_cnt` পেলাই দিয়া বিলম্বিত সমাপ্তিৰ সংখ্যা, `reclaim_page_cnt` পুনৰুদ্ধাৰ কৰা পৃষ্ঠাৰ সংখ্যা।

`is_enobufs`-এ ত্ৰুটিটো ইনজেক্ট কৰা নিঃশেষণ নেকি নির্ধাৰণ কৰে: শ্ৰেণীবিভাগ `OutOfMemory`, আৰু চিষ্টেম ক’ড ইনজেকশন চিহ্ন `105`-ৰ সমান। ত্ৰুটিৰ মানত কোনো আবণ্টন নহয়; পূল নিঃশেষণ আৰু ইনজেক্ট কৰা নিঃশেষণ দুয়োটাই একেটাই ত্ৰুটি ঘূৰায়।

### Topology

`MockTopo` এ 2 টা non-uniform memory access node simulate কৰে, প্ৰতিটো node ত 2 টা performance core আৰু 2 টা efficiency core থাকে, প্ৰতিটো performance core ত 2 টা hyperthread sibling থাকে, মুঠ 12 টা logical processor।

- `new` / `with_cpu_li` / `Default`: default layout construct কৰে, বা caller এ দিয়া processor list অনুসৰি construct কৰে।
- `reset_pin`: current thread ৰ CPU pinning record পৰিষ্কাৰ কৰে।
- `Topology`: `probe` এ fixed layout ঘূৰাই দিয়ে, `allowed_cpu_li` এ processor list দিয়ে, `pin_current` এ current processor record কৰে, `pin_verify` এ record পৰীক্ষা কৰে।

### Wake

`MockWake` হ'ল cross-thread wake handle, যি `RemoteWake` implement কৰে।

- `wake` / `wake_from_core`: owner thread ত count বঢ়ায়, `wake_from_core` এ source coreও record কৰে; অন্য thread ত দুয়োটাে কেৱল `Thread::unpark` call কৰে, registration table নসলে।
- Driver destroy হোৱাৰ পিছত অহা wake এ registration item পুনৰ নিৰ্মাণ নকৰে, thread-local registration table ত অৱশিষ্ট নাথাকে।
- `MockDriver::take_wake_record` এ count আৰু latest source core পঢ়ি zero কৰে; `take_wake_cnt` এ কেৱল count ঘূৰাই দিয়ে, সেই record টোও zero কৰে।

### Clock

`MockClock` হ'ল OS time নপঢ়া monotonic clock।

- `new`: zero time ত ৰয়।
- `now_ns` / `tick_cnt`: current nanosecond সংখ্যা আৰু executed step সংখ্যা।
- `advance` / `advance_ns`: time interval বা nanosecond সংখ্যা অনুসৰি আগবঢ়ায়, saturating addition কৰে।
- `step_tick`: দিয়া nanosecond সংখ্যা আগবঢ়ায় আৰু step count এ এক বঢ়ায়।
- `Clock::now_ns`: inherent method ৰ সৈতে একে নাম, একে reading লৈ forward কৰে।

### ফাইলচিস্টেম

`MockFs` হ'ল `FsDriver` ৰ পিছৰ purely in-memory implementation: root directory `/`, path বোৰ `/` আৰু `\` অনুসৰি split কৰি `.` আৰু `..` resolve কৰে, প্ৰতিটো open file ৰ বাবে এটা handle থাকে, directory list নাম অনুসৰি sorted। `MockFile` হ'ল number থকা handle, যি `Debug` implement কৰে।

- খোলাৰ সময়ত `direct`, `create`, `create_new` আৰু `truncate` পৰীক্ষা কৰা হয়; পিতৃ পথটো নিৰ্দেশিকা হ'বই লাগিব; একচেটিয়া সৃষ্টিত ইতিমধ্যে ব্যৱহৃত নাম (অস্থায়ী চিম্বলিক লিংককে ধৰি) পোৱা গ'লে `AlreadyExists` ঘূৰাই দিয়ে, আৰু শেষৰ লিংক অনুসৰণ নকৰে।
- কেৱল অধিক-মোডত খোলিলেই লেখাৰ অনুমতি পোৱা যায়; লেখা সদায় ফাইলৰ শেষত হয়; নতুন ফাইল সৃষ্টিত কলাৰে প্ৰেৰণ কৰা অনুমতি-বিট ব্যৱহাৰ কৰা হয়, হোষ্টৰ umask প্ৰয়োগ নকৰা হয়; পুনৰ খোলিলে পূৰ্বৰ অনুমতি সলনি নকৰে।
- পঢ়া-লেখাৰ অনুমতি খোলাৰ সময়ৰ মোড অনুসৰি পৰীক্ষা কৰা হয়; অধিক-লেখা ফাইলৰ শেষত হয়; শূন্য-নহয় লেখাই ফাইলক শূন্যলৈ সম্প্ৰসাৰিত কৰে; শূন্য লেখাই শূন্য ঘূৰাই দিয়ে, দৈৰ্ঘ্য আৰু টাইমষ্টেম্প অৱিকৃত থাকে; `file_alloc`-এ কেৱল ধাৰণক্ষমতা সংৰক্ষণ কৰে; `file_set_len`-এ দৈৰ্ঘ্য সলনি কৰে; ঠিকনা-স্থানৰ সীমা অতিক্ৰম কৰা দৈৰ্ঘ্য প্ৰত্যাখ্যান কৰা হয়, সংৰক্ষণ বিফল হ'লে মেমৰি অপৰ্যাপ্ত বুলি ঘূৰাই দিয়ে।
- ৰেজিষ্টাৰ কৰা প্ৰাথমিক হেণ্ডলে ৰেজিষ্ট্ৰেচনৰ সময়ৰ খোলা-মোড আৰু inode-ৰ জীৱনকাল বজাই ৰাখে; ইয়াক কেৱল এবাৰহে দখল কৰিব পাৰি, আৰু দখলৰ পিছত বন্ধ কৰিলে পূৰ্বৰ ৰেফাৰেন্স মুক্ত হয়।
- Directory operation বোৰে create, recursive create, file delete, empty directory delete, rename, directory sync আৰু list cover কৰে; root directory delete বা rename কৰিব নোৱাৰি, rename এ directory নিজৰ subtree লৈ স্থানান্তৰ কৰিব নোৱাৰি।
- Path valid UTF-8 নোহোৱা, range এ address space overflow কৰা, directory non-empty আদি অৱস্থা সংশ্লিষ্ট `io::ErrorKind` লৈ map কৰা হয়।

`FsDriver`-ৰ সংশ্লিষ্ট প্ৰকাৰ `File` হ’ল `MockFile`, ইয়াৰ পদ্ধতিসমূহৰ ভিতৰত আছে `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, লগতে `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।

`SendFileDriver` ৰ `send_file_raw` এ simulated file ৰ পৰা নিৰ্দিষ্ট range পঢ়ি stream endpoint লৈ লিখে, actual byte সংখ্যা ঘূৰাই দিয়ে।

### Buffer pool আৰু sockets

`MockBufPool` `NetDriver::buf_pool_new` ৰে সৃষ্টি কৰা হয়, ই fixed সংখ্যাৰ zero-initialized block সংৰক্ষণ কৰে।

- `total_cap` / `buf_len` / `free_cnt`: total block সংখ্যা, প্ৰতি block ৰ byte সংখ্যা আৰু current free সংখ্যা।
- ব্লক আহৰণ বিফল হ’লে `ENOBUFS` প্ৰতিবেদন কৰা হয়, ইনজেক্ট কৰা নিঃশেষণেও একেটাই ত্ৰুটিলৈ যায়; `buf_acquire` আৰু পৰিচালিত গ্ৰহণৰ প্ৰতিটো পথে একেটাই ইনজেকশন গণনা ভাগ-বতৰা কৰে, সেয়েহে UDP-ৰ পৰিচালিত পেকেট গ্ৰহণৰ পূল নিঃশেষণো mock-ত একেদৰে দৃশ্যমান।
- `MockManagedBuf` হ'ল leased block: `as_slice` এ initialized prefix দিয়ে, `cap` এ গোটেই block ৰ capacity দিয়ে, ই `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` আৰু `SetLen` implement কৰে; destructor ত block টো pool লৈ ঘূৰাই দিয়ে।

`MockSock` হ’ল ড্ৰাইভাৰত পঞ্জীভূক্ত চকেট হেণ্ডেল। `MockUnboundSock` হ’ল ড্ৰাইভাৰে খোলা কিন্তু এতিয়াও ইভেণ্ট লুপৰ হাতত নিদিয়া হেণ্ডেল; `sock_adopt`-এ ড্ৰাইভাৰ আৰু গৰাকী থ্ৰেড মিলাই চায়, বাহ্যিক হেণ্ডেলৰ ক্ষেত্ৰত `Unsupported` দিয়ে; গ্ৰহণ কৰা হ’লেও দত্তক নলোৱা হেণ্ডেল এই থ্ৰেডত হওক বা আন থ্ৰেডত হওক ধ্বংস হ’লে, এণ্ডপইণ্ট নম্বৰ ড্ৰাইভাৰৰ ভাগ-বতৰা কৰা মুক্তি শাৰীত লিখি দিয়ে, ড্ৰাইভাৰে পৰৱৰ্তী খোজত ইয়াক মুক্ত কৰে, যিয়ে `UnboundSock`-ৰ `Send` আৰু ৰৈখিক স্বত্বৰ চুক্তিৰ সৈতে মিলে।

`NetDriver` ৰ method বোৰৰ ভিতৰত `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` আৰু `sock_close` আছে, standard library socket ৰ পৰা takeover কৰা দুটা method এ `Unsupported` ঘূৰাই দিয়ে।

`TcpDriver`-এ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` আৰু `tcp_shutdown` অন্তৰ্ভুক্ত কৰে; `tcp_connect_with`-এ প্ৰথমে সংযোগ স্থাপন কৰি তাৰ পিছত বাফাৰ পঠিয়ায়। ৱাইল্ডকাৰ্ড লিছেনৰে গ্ৰহণ কৰা সংযোগত ক্লায়েণ্টৰ ডায়েল-লক্ষ্যক স্থানীয় ঠিকনা হিচাপে ব্যৱহাৰ কৰা হয়; অস্থায়ী প'ৰ্ট শেষ হৈ গ'লে বাইণ্ডিংত `AddrInUse` ৰিপ'ৰ্ট কৰা হয়। `listen` কৰা নোহোৱা ষ্ট্ৰীম ছকেটত accept চলালে `InvalidInput`-ৰে সম্পূৰ্ণ হয়।

`UdpDriver`-এ `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` আৰু `udp_send_gso` কাভাৰ কৰে, ইয়াৰোপৰি নন-ব্লকিং `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` আৰু `try_send_gso` আছে। `udp_recv_meta_from` আৰু বাল্ক পাথে একেটা মেটাডেটা ৰিপ'ৰ্ট কৰে: `len` গ্ৰহণ বাফাৰৰ ক্ষমতাতকৈ বেছি নহয়, `truncated`-এ ডেটাগ্ৰাম ট্ৰিউমেট কৰা সূচায়, ছেগমেণ্ট সাইজ আৰু ECN বিটসমূহ প্ৰেৰিত ৰূপতে ৰখা থাকে; ডিফ'ল্ট `udp_recv_managed_from`-এ `buf_acquire` ৰ জৰিয়তে ব্লক লয়, আৰু অন্যান্য মেনেজড ব্লক-একুইৰেৰ সৈতে এক্সজ'ষ্ট'শন ইনজেকচন ভাগ কৰে। ডিফ'ল্ট ছেগমেণ্টেড পেইল'ড 1472 বাইট; ডেটাগ্ৰামৰ এপ'ৰেণ্ট প'ৰ্ট 50000 ৰ পৰা বণ্টন কৰা হয়, শেষ হ'লে বাউণ্ডে `AddrInUse` ৰিপ'ৰ্ট কৰে।

`UdsDriver` এ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` আৰু `uds_shutdown` cover কৰে; path listen table এ নিশ্চিত কৰে যে একে path এ কেৱল এবাৰ bind কৰিব পাৰি, local address unspecified address ৰে বুজোৱা হয়।

### ছ'ছ সিমুলেশ্যন সম্প্ৰসাৱন

- `ExtChaosCfg` আৰু `ExtChaosStat`: প্ৰতিটোৱেই পৃথকভাৱে ডিৰেক্টৰী নিগজনাৰ'ৰ ওভাৰফ্ল' (`watch_overflow_pct`), বিৰোধাভাৱ (`watch_reorder_pct`), বাইট-ল'ক সংঘাত (`lock_conflict_pct`), UDS হেণ্ডল-কোটাত সীমা (`handle_quota_cap`) আৰু নিয়ন্ত্ৰণ-বাৰ্তা ত্ৰুটন (`cmsg_trunc_pct`) ইনজেচন কৰে।
- কনট্ৰেক্ট কভাৰেজ: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, হাৰ্ড-লিঙ্ক, ছফ্ট-লিঙ্ক, ৰেঞ্জ-ল'ক, টাইমষ্টেম্প আৰু ভেক্টৰ লিখ-পঢ়া), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` আৰু `TtyDriver`, সকলোবোৰে এক-কোৰ, চিষ্টেম-কলহীন অৱস্থাত ৰাখি Miri কঠোৰ পৰীক্ষাৰ সৈতে মানি লৈছে।
- সংলগ্ন হেণ্ডল: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record`-এ এই pid ৰ `MockSpawnRecord` ঘূৰাই দিয়ে, য'ত প্ৰ'গ্ৰাম, পেৰামিটাৰ, পৰিৱেশ, ৱ'ৰ্কিং ডাইৰেক্টৰি, ইনহাৰিটেড হেণ্ডল, ডেলিভাৰ কৰা সংকেত আৰু পেন্ডিং অৱস্থা ৰেকৰ্ড কৰা থাকে।

## কাৰ্যক্ষমতা মূল্যায়নৰ সবিশেষ

${ ./bench/detail.md }
