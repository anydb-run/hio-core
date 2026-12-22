# hio_mock

hio-এর নির্ধারিত কাইয়াস ব্যাকএন্ড, একক-কোর ইভেন্ট লুপের জন্য পুনরূত্পাদনযোগ্য ফল্ট ইনজেকশন, পিউর মেমোরি ফাইল সিস্টেম ও নেটওয়ার্ক, এবং ম্যানুয়ালি এগিয়ে নেওয়া ক্লক প্রদান করে। এটি কমপ্লিশন-ভিত্তিক অপারেশনের সাবমিশন, কমপ্লিশন, বাতিল ও রিক্ল্যামকে একটাই টেস্ট লুপে রাখে, যাতে জিরো-কপি, বুফার লিজিং ও পেজ রিক্ল্যামের মতো পথগুলি প্রকৃত কোর ছাড়াই বারবার যাচাই করা যায়।

## পারফরম্যান্স মূল্যায়ন

${ ./bench.md }

## মূল বৈশিষ্ট্য

- সিঙ্গেল-কোর ফল্ট ইনজেকশন: সব অপারেশন একই থ্রেডের ড্রাইভারে কিউ হয়, সিড অনুযায়ী আন-অর্ডার্ড কমপ্লিশন, শর্ট ট্রান্সফার, ম্যানেজড বফার এক্সহাউস্টশন ও লেট কমপ্লিশন ইনজেক্ট করা হয়।
- পেজড স্লট টেবিল: `PagedSlab` ৪KB পেজে ৬৪টি ইন-ফ্লাইট স্লট ধারণ করে, সম্পূর্ণ খালি পেজ এক্সপোনেনশিয়াল মুভিং অ্যাভারেজ ওয়াটারমার্ক অনুযায়ী পর্যায়কালীন রিক্লাম বা ম্যান্যুয়াল রিক্লামে মুক্ত হয়; রিক্লাম `gen_floor` বাড়ায়, লেট কমপ্লিশন রিইউজড স্লট হিট করে না।
- দুই-ধাপের জিরো-কপি: `tcp_send_zc` প্রথমে `MORE` সহ কমপ্লিশন পায়, বুফারটি এখনও কোর ধরে রাখে, এরপর `NOTIF` টাস্ক রুপকরণ করে এবং একই বুফার ফেরত দেয়; টাস্ক ফেলে দেওয়া হলে `hio_slab::RawGuard` টোকেন মালিকানা স্লটে রাখে, নোটিফিকেশন এলে তবেই মুক্তি দেয়।
- সক্ষমতা মেলে: `cap()` কেবল প্রকৃত বাস্তবায়নের সক্ষমতা ঘোষণা করে, মেমোরি নেটওয়ার্কে কোর TLS ডেস্ক্রিপ্টর নেই, তাই `ktls` মিথ্যা।
- নিছক-মেমোরি ব্যাকএন্ড: `MockFs` ডিরেক্টরি গাছ ও ফাইলের বিষয়বস্তু সংরক্ষণ করে, `MockNet` বাইট-রিং দিয়ে স্ট্রিম এন্ডপয়েন্ট সংযুক্ত করে; ডেটাগ্রামে ব্যাচ রিসিভ/সেন্ড, সেগমেন্টেশন আনলোড, সংযুক্ত রিসিভ/সেন্ড (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL এবং এক্সপ্লিসিট কংজেশন নোটিফিকেশন বিট সমর্থিত।
- মেমোরি-স্টেট সিগন্যাল ইনজেকশন: `SignalState` স্লট ফ্রি-লিস্টে `MockSignal` মনিটরিং রক্ষণাবেক্ষণ করে; `inject_signal` ও `inject_signal_err` সিগন্যাল বিটম্যাপ অনুসারে ল্যাচ ডেলিভারি ও ফল্ট সম্পন্ন করে; পরপর `await`-এর মাঝে কোনো ইভেন্ট হারায় না; সিস্টেম কল বা অ্যাটমিক ইনস্ট্রাকশনের প্রয়োজন নেই।
- ম্যান্যুয়াল ক্লক: `MockClock` অপারেটিং সিস্টেমের সময় পড়ে না, টেস্ট লুপ ধাপে ধাপে এগিয়ে দেয়, প্রতিটি স্টেপে নির্দিষ্ট ১ মিলিসেকেন্ড এগোয়।
- সিড পুনরুৎপাদনযোগ্য: একই `ChaosCfg` সিড একই ফল্ট সিকোয়েন্স তৈরি করে, কাউন্টার ও স্লট-পেজ পরিবর্তন প্রতিবার তুলনা করা যায়।

## ফাইল লেআউট

| ফাইল                     | বিষয়বস্তু                                                                         |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | মডিউল এক্সপোর্ট, পাবলিক ইন্টারফেস সবকিছু প্যাকেট রুট থেকে ইমপোর্ট হয়।             |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` ও র‍্যান্ডম স্ট্রিম।                              |
| `src/clock.rs`           | `MockClock` ও প্রতি মিলিসেকেন্ডের ন্যানোসেকেন্ড কনস্ট্যান্ট।                       |
| `src/wake.rs`            | `MockWake`, থ্রেড-লোকাল ওয়েক রেজিস্ট্রেশন ও ড্রাইভার আইডি।                        |
| `src/signal.rs`          | `SignalState`, `MockSignal` এবং সিগন্যাল স্লট ফ্রি-লিস্ট।                                |
| `src/topo.rs`            | `MockTopo` ও নির্দিষ্ট ১২ প্রসেসর লেআউট।                                           |
| `src/fs/`                | `MockFs` নিছক-মেমোরি ডিরেক্টরি গাছ ও `MockFile` হ্যান্ডল।                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` ও `FsBulkDirDriver`-এর মেমোরি বাস্তবায়ন।                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ও `MockUnboundSock`।        |
| `src/net_ext.rs`         | `NetExtDriver`-এর টিউনিং, পিক ও হ্যাশড ডেটাগ্রাম।                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`、`ShmDriver` ও `TtyDriver` সিমুলেশন, সাথে `MockSpawnRecord` / `MockShm` / `MockRawGuard`। |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`、`WatchDriver` ও `UdsHandlePassDriver` সিমুলেশন। |
| `src/ext.rs`             | `ExtChaosCfg`、`ExtChaosStat` এবং এক্সটেনশন ফল্ট-ইনজেকশন গণনা।                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, অপারেশন কুই ও বিভিন্ন অ্যাসিনক টাস্ক।                        |
| `examples/mock_chaos.rs` | সম্পূর্ণ ডেমো: টপোলজি, জিরো-কপি, ক্যানসেলেশন, ফাইল, লিজড বফার, পেজ রিক্লাম ও ক্লক। |

## ব্যবহার ও ইন্টারফেস

```rust
//! একক-থ্রেডে নির্ধারিত কাইয়াস ব্যাকএন্ড চালানো: সিমুলেটেড টপোলজি সনাক্ত করা, দুই-ধাপের জিরো-কপি প্রেরণ,
//! কোর বুফার ধরে রাখা অবস্থায় ফিউচার বাতিল, সিমুলেটেড ফাইল স্ট্রিম করে সিমুলেটেড সকেটে পাঠানো,
//! ম্যানেজড রিসিভ বুফার লিজ নেওয়া এবং 4KB স্লট পেজ সংকোচন।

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

/// পুনরূত্পাদনযোগ্য ফল্ট স্ট্রিমের সিড।
const SEED: u64 = 0x5eed_cafe;
/// জিরো-কপি ডেমোর পেলোড।
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// সিমুলেটেড ফাইলে লেখার পেলোড।
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// ম্যানেজড রিসিভে পাঠানোর পেলোড।
const MANAGED_TEXT: &[u8] = b"managed receive";
/// একটি সিমুলেটেড মিলিসেকেন্ডের ন্যানোসেকেন্ড সংখ্যা।
const NS_PER_MS: u64 = 1_000_000;
/// পেজ সংকোচন ডেমোতে সাবমিট করা স্লট সংখ্যা, দুটি 4KB পেজের চেয়ে বেশি।
const BURST_CNT: usize = 130;

/// লুপ স্টেপের মাঝে `fut` পলিং করা, যতক্ষণ না সম্পন্ন হয়।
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

/// ১২টি CPU, দুটি নোডের টপোলজি ও একটি কোর প্লেসমেন্ট প্রদর্শন।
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

/// দুই-ধাপের জিরো-কপি প্রেরণ সম্পন্ন করে এবং একই বুফার ফেরত দেয়।
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // প্রথম ধাপ: কোর `MORE` ডেলিভারি করে এবং বুফার ধরে রাখে।
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // দ্বিতীয় ধাপ: `NOTIF` ফিউচার রুপকরণ করে এবং একই বুফার ফেরত দেয়।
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

/// কোর বুফার ধরে রাখা অবস্থায় জিরো-কপি ফিউচার ফেলে দেওয়া।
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

  // ফিউচার নেই, কিন্তু স্লটটি এখনও বুফার ধরে রাখে।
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

/// সিমুলেটেড ফাইলে লেখা, স্থান বরাদ্দ এবং সিমুলেটেড সকেটে স্ট্রিম করে পাঠানো।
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

/// ম্যানেজড রিসিভ বুফার লিজ নেওয়া এবং ইনজেক্ট করা এক্সহাস্টেশন সহ্য করা।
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

/// কয়েকটি স্লট পেজ ভরনো এবং তারপর মুক্ত পেজ অ্যালোকেরেটরে ফেরত দেওয়া।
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
  // রিক্ল্যাম পেজের দেরিয়ে কমপ্লিশনের আগমনের অপেক্ষা এবং তা ফেলে দেওয়া।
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

/// দুটি ক্লক পড়া এবং ম্যানুয়ালি ড্রাইভার সময় এগিয়ে নেওয়া।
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

/// কাইয়াস ইঞ্জিন সংগৃহীত কাউন্টার প্রদর্শন।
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

সম্পূর্ণ চালু-যোগ্য ডেমো দেখুন [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs)।

## ইন্টারফেস

### ড্রাইভার ও প্ল্যাটফর্ম

`MockPlatform` `Platform` ইমপ্লিমেন্ট করে: `probe_topo` `MockTopo` রিটার্ন করে, `new_driver` ড্রাইভার ও ওয়েক হ্যান্ডেল রিটার্ন করে; অ্যাসোসিয়েটেড টাইপ `Topo`, `Wake` ও `Driver` যথাক্রমে `MockTopo`, `MockWake` ও `MockDriver`।

`MockDriver` পুরো টেস্ট লুপের অবস্থা ধরে রাখে, কেবল যে থ্রেডে তৈরি হয়েছে সেখানে ব্যবহার করা যায়।

- `new` / `with_chaos`: `DriverCfg` অনুযায়ী একটি শান্ত ড্রাইভার তৈরি করে, অথবা স্পষ্ট ক্যাওস কনফিগারেশনসহ তৈরি করে; উভয়েরই `Rc<Self>` এবং `MockWake` ফেরত দেয়। অবৈধ `DriverCfg` জ্যামিতিক কোনো ড্রাইভার স্টেট নিবন্ধনের আগেই `InvalidInput` দিয়ে প্রত্যাখ্যান করা হয়।
- `tick`: স্টেজড কিউকে ইন-ফ্লাইট লিস্টে পাঠায় ও একটি স্টেপ এগিয়ে দেয়, এই স্টেপে সম্পন্ন অপারেশন সংখ্যা রিটার্ন করে।
- `advance_clock` / `now_ns`: ম্যান্যুয়ালি এগিয়ে দেয় অথবা সিমুলেটেড সময় পড়ে।
- `chaos_stat`: কাউন্টার স্ন্যাপশট খুঁজে আনে।
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: ইন-ফ্লাইট স্লট সংখ্যা, ৪KB পেজ সংখ্যা, জেনারেশন ফ্লোর ও মোট রিক্লাম করা পেজ সংখ্যা।
- `raw_wait_slot_cnt`: প্রাথমিক প্রস্তুত অপেক্ষা-স্লটের সংখ্যা; শূন্য মানে কোনো স্লট লিক হয়নি।
- `tcp_pair` / `uds_pair`: একটি সংযুক্ত স্ট্রিম এন্ডপয়েন্ট জোড়া তৈরি করে।
- `set_direct_io`: আনবুফার্ড ওপেন গ্রহণ করব কি না নির্বাচন।
- `take_wake_cnt` / `take_wake_record`: লোকাল ওয়েক রেকর্ড পড়ে ও শূন্য করে; পরটিকে সাম্প্রতিকবার মালিক থ্রেডে `wake_from_core`-এর মাধ্যমে রেজিস্ট্রেশন করা সোর্স কোরও একসঙ্গে রিটার্ন করে।
- `Clock` ইমপ্লিমেন্ট করে: `now_ns` সিমুলেটেড ক্লকে ফরওয়ার্ড করে।
- `IoDriver` বাস্তবায়ন: `flush_submit` স্টেজড কুই স্থানান্তর করে, `submit_wait` কেবল একটি ভার্চুয়াল স্টেপ এগিয়ে দেয় এবং `timeout` উপেক্ষা করে, `reclaim_idle` মুক্ত পেজ তাৎক্ষণিক রিক্ল্যাম করে, `local_wake` বর্তমান লুপের দিকে ইঙ্গিতকারী ওয়েক হ্যান্ডল ফেরত দেয়। মক প্রকৃত থ্রেড park করে না: নেটওয়ার্ক ও ফাইল অবস্থা মালিক থ্রেডের, দুই স্টেপের মাঝে অপারেশন সম্পন্ন করার কোনো বাইরের উৎস নেই; রিমোট ওয়েক শুধু মালিক থ্রেড `unpark` করে, পর্যবেক্ষণ করতে প্রকৃত park প্রয়োজন। প্রকৃত ব্লকিং নির্ধারিততা নষ্ট করবে এবং Miri যাচাই করতে পারবে না, তাই অপেক্ষার সর্ম্যাতি কলারকে কমপ্লিশন পলিং করে আবার এগিয়ে দিতে হবে, কোর `submit_wait`-এর ব্লকিং সর্ম্যাতির মতো বোঝা যাবে না।
- একসাথে `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ও `FsDriver` ইমপ্লিমেন্ট করে, ফাইল ও সকেট রিকোয়েস্ট একই ইন-ফ্লাইট লিস্টে কিউ করে।

### চাওস কনফিগ ও কাউন্ট

`ChaosCfg` ফল্ট রেট বর্ণনা করে, পারসেন্টেজ ফিল্ড `with_*` মেথোড দিয়ে সেট করার সময় ১০০-এ ট্রাক করে।

- `seed`: পুনরুৎপাদনযোগ্য র‍্যান্ডম স্ট্রিমের সিড।
- `reorder_pct`: কমপ্লিশন আন-অর্ডারের শতাংশ।
- `short_io_pct`: ট্রান্সফার কাটা যাবার শতাংশ।
- `short_max_len`: শর্ট ট্রান্সফারের সর্বোচ্চ বাইট সংখ্যা।
- `enobufs_pct`: ম্যানেজড বফার অ্যালাকেশন ব্যর্থতার শতাংশ।
- `zc_notif_delay_max`: জিরো-কপি নোটিফিকেশনের পূর্বের সর্বোচ্চ বিলম্ব টিকসংখ্যা, টাইপ নিশ্চয়তা অনুযায়ী অ-শূন্য।
- `stale_cqe_pct`: লেট কমপ্লিশন রেখে যাওয়ার শতাংশ।
- `reclaim_every_tick`: কত টিক পরপর একবার অবাক্ত পেজ রিক্লাম হবে, শূন্য মানে বন্ধ।
- `new`: শান্ত কনফিগ, কোনো ফল্ট ইনজেক্ট করা হয় না; `Default` হলো `new(0)`-এর সমতুল্য।
- `stress`: উচ্চ-ইন্টেনসিটি কনফিগ, আন-অর্ডার ৪০%, শর্ট ট্রান্সফার ৩৫%, শর্ট ট্রান্সফার সর্বোচ্চ ৬৪ বাইট, এক্সহাউস্টশন ১৫%, নোটিফিকেশন ডিলে ৩ টিক, লেট ৩০%, প্রতি ১৬ টিকে রিক্লাম।
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: প্রতিটি নির্দিষ্ট ফিল্ড আলাদাভাবে ওভাররাইড করে।

`ChaosStat` কাউন্টার সংরক্ষণ করে: `submit_cnt` সাবমিশন সংখ্যা, `complete_cnt` কমপ্লিশন সংখ্যা, `reorder_cnt` রিঅর্ডার সংখ্যা, `short_io_cnt` শর্ট ট্রান্সফার সংখ্যা, `enobufs_cnt` এক্সহাস্টেশন সংখ্যা (পুল এক্সহাস্টেশন ও ইনজেক্টড এক্সহাস্টেশন উভয়ই গণনায়), `zc_more_cnt` `MORE` সহ প্রথম কমপ্লিশন সংখ্যা, `zc_notif_cnt` নোটিফিকেশন কমপ্লিশন সংখ্যা, `cancel_cnt` ইন-ফ্লাইট টাস্ক ফেলে দেওয়া সংখ্যা, `orphan_drop_cnt` মুক্তিপ্রাপ্ত অরফান স্লট সংখ্যা (কমপ্লিশনে মুক্তিপ্রাপ্ত অরফান স্লট ও যেকোনো থ্রেডে ডিসপজিশনে মুক্তিপ্রাপ্ত অবলিখিত এন্ডপয়েন্ট উভয়ই গণনায়), `stale_cqe_injected_cnt` ইনজেক্ট করা লেট কমপ্লিশন সংখ্যা, `stale_cqe_ignored_cnt` ফেলে দেওয়া লেট কমপ্লিশন সংখ্যা, `reclaim_page_cnt` রিক্ল্যাম পেজ সংখ্যা।

`is_enobufs` ত্রুটিটি ইনজেক্টড এক্সহাস্টেশন কি না নির্ধারণ করে: শ্রেণি `OutOfMemory`, এবং সিস্টেম কোড ইনজেকশন মার্কার `105`-এর সমান। ত্রুটির মান শূন্য-অ্যালাকেশন, পুল এক্সহাস্টেশন ও ইনজেক্টড এক্সহাস্টেশন একই ত্রুটি ফেরত দেয়।

### টপোলজি

`MockTopo` ২টি নন-কনসিস্টেন্ট মেমরি অ্যাকসেস নোড সিমুলেট করে, প্রতিটি নোডে ২টি পারফরম্যান্স কোর ও ২টি ইফিসিয়েন্সি কোর, প্রতিটি পারফরম্যান্স কোরে ২টি হাইপারথ্রিডিং ব্রাদার, মোট ১২টি লজিক্যাল প্রসেসর।

- `new` / `with_cpu_li` / `Default`: ডিফল্ট লেআউট তৈরি করে, অথবা কলারের দেওয়া প্রসেসর লিস্ট অনুযায়ী তৈরি করে।
- `reset_pin`: বর্তমান থ্রেডের কোর-পিন রেকর্ড মুছে ফেলে।
- `Topology`: `probe` নির্দিষ্ট লেআউট রিটার্ন করে, `allowed_cpu_li` প্রসেসর লিস্ট দেয়, `pin_current` বর্তমান প্রসেসর রেকর্ড করে, `pin_verify` রেকর্ড যাচাই করে।

### ওয়েক

`MockWake` ক্রস-থ্রেড ওয়েক হ্যান্ডেল, `RemoteWake` ইমপ্লিমেন্ট করে।

- `wake` / `wake_from_core`: মালিক থ্রেডে কাউন্ট বাড়ায়, `wake_from_core` সোর্স কোরও রেকর্ড করে; অন্য থ্রেডে দুটোই শুধু `Thread::unpark` কল করে, রেজিস্টার টেবিল বদলায় না।
- ড্রাইভার ধ্বংসের পরে পৌঁছানো ওয়েক রেজিস্ট্রেশন আইটেম পুনতৈরি করে না, থ্রেড-লোকাল রেজিস্টার টেবিল জমে রাখে না।
- `MockDriver::take_wake_record` কাউন্ট ও সাম্প্রতিক সোর্স কোর পড়ে ও শূন্য করে; `take_wake_cnt` শুধু কাউন্ট রিটার্ন করে, একইভাবে রেকর্ডটিও শূন্য করে।

### ক্লক

`MockClock` এমন একটি মনোটনিক ক্লক যা অপারেটিং সিস্টেমের সময় পড়ে না।

- `new`: শূন্য মুহূর্তে থেমে থাকে।
- `now_ns` / `tick_cnt`: বর্তমান ন্যানোসেকেন্ড সংখ্যা ও সম্পন্ন স্টেপ সংখ্যা।
- `advance` / `advance_ns`: সময়-ব্যবধি বা ন্যানোসেকেন্ড সংখ্যা অনুযায়ী এগিয়ে দেয়, স্যাচুরেটেড যোগ করে।
- `step_tick`: নির্দিষ্ট ন্যানোসেকেন্ড এগিয়ে দেয় ও স্টেপ সংখ্যা একটি বাড়ায়।
- `Clock::now_ns`: ইনহেরিটেড মেথোডের নাম একই, একই রিডিংয়ে ফরওয়ার্ড করে।

### ফাইল সিস্টেম

`MockFs` হলো `FsDriver`-এর পেছনের প্রসিউরে মেমোরি ইমপ্লিমেন্টেশন: রুট ডিরেক্টরি `/`, প্যাথ `/` ও `\` দিয়ে বিভাজন ও `.` ও `..` রিডিজলভন করা হয়, প্রতিটি খোলা ফাইলের একটি হ্যান্ডেল আছে, ডিরেক্টরি লিস্ট নাম অনুযায়ী সাজানো। `MockFile` সংখ্যাত হ্যান্ডেল, `Debug` ইমপ্লিমেন্ট করে।

- খোলার সময় `direct`, `create`, `create_new` এবং `truncate` পরীক্ষা করা হয়; পিতৃপথ অবশ্যই একটি ডিরেক্টরি হতে হবে; একচেটিয়া তৈরির সময় ইতিমধ্যে ব্যবহৃত নাম (অস্থায়ী সিমবলিক লিংকসহ) পাওয়া গেলে `AlreadyExists` ফেরত দেওয়া হয়, এবং শেষ সেকশনের লিংক অনুসরণ করা হয় না।
- শুধুমাত্র অ্যাপেন্ড মোডে খুললেই লেখার অনুমতি পাওয়া যায়; লেখা সবসময় ফাইলের শেষে সংঘটিত হয়; নতুন ফাইলের ক্ষেত্রে কলার প্রদত্ত অনুমতি-বিট ব্যবহার করা হয়, হোস্টের umask প্রয়োগ করা হয় না; পুনরায় খোললে বিদ্যমান অনুমতি পরিবর্তিত হয় না।
- পড়া-লেখার অনুমতি খোলার সময় নির্ধারিত মোড অনুসারে পরীক্ষা করা হয়; অ্যাপেন্ড লেখা ফাইলের শেষে সংঘটিত হয়; শূন্য নয় এমন লেখা ফাইলকে শূন্য দিয়ে প্রসারিত করে; শূন্য লেখা শূন্য ফেরত দেয়, দৈর্ঘ্য ও টাইমস্ট্যাম্প অপরিবর্তিত থাকে; `file_alloc` শুধুমাত্র ক্ষমতা সংরক্ষণ করে; `file_set_len` দৈর্ঘ্য পরিবর্তন করে; ঠিকানা-স্থানের সীমা অতিক্রমকারী দৈর্ঘ্য প্রত্যাখ্যান করা হয়, সংরক্ষণ ব্যর্থ হলে মেমোরি অপর্যাপ্ততা ফেরত দেওয়া হয়।
- নিবন্ধিত প্রাথমিক হ্যান্ডলগুলো নিবন্ধনের সময়ের খোলার মোড এবং inode-এর জীবনকাল বজায় রাখে; প্রতিটি হ্যান্ডলকে কেবল একবারই দখল করা যায়, দখলের পর বন্ধ করলে মূল রেফারেন্স মুক্ত হয়।
- ডিরেক্টরি অপারেশন ক্রিয়েট, রেকার্সিভ ক্রিয়েট, ফাইল ডিলিট, খালি ডিরেক্টরি ডিলিট, রিনেম, ডিরেক্টরি সিংক ও লিস্ট করতে পারে; রুট ডিরেক্টরি ডিলিট বা রিনেম করা যায় না, রিনেমে ডিরেক্টরিকে নিজের সাব-ট্রিতে সরানো যাবে না।
- প্যাথ বৈধ UTF-8 না হওয়া, রেঞ্জ ঠিকানা-স্পেসে ওভারফ্লো, ডিরেক্টরি খালি না হওয়া ইত্যাদি অবস্থা সংশ্লিষ্ট `io::ErrorKind`-এ ম্যাপ হয়।

`FsDriver`-এর সংশ্লিষ্ট টাইপ `File` হলো `MockFile`, পদ্ধতিতে রয়েছে `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, এবং `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।

`SendFileDriver`-এর `send_file_raw` সিমুলেটেড ফাইল থেকে নির্দিষ্ট রেঞ্জ পড়ে স্ট্রিম এন্ডপয়েন্টে লেখে, প্রকৃত বাইট সংখ্যা রিটার্ন করে।

### বফার পুল ও সকেট

`MockBufPool` `NetDriver::buf_pool_new` দিয়ে তৈরি, নির্দিষ্ট সংখ্যক জিরো-ইনিশিয়ালাইজড চংক সংরক্ষণ করে।

- `total_cap` / `buf_len` / `free_cnt`: মোট চংক সংখ্যা, প্রতি চংকের বাইট সংখ্যা ও বর্তমান ফ্রি সংখ্যা।
- ব্লক সংগ্রহ ব্যর্থ হলে `ENOBUFS` রিপোর্ট হয়, ইনজেক্টড এক্সহাস্টেশনও একই ত্রুতিতে যায়; `buf_acquire` ও প্রতিটি ম্যানেজড রিসিভ পথ একই ইনজেকশন কাউন্ট ভাগ করে, তাই UDP ম্যানেজড রিসিভের পুল এক্সহাস্টেশন মকেও দৃশ্যমান।
- `MockManagedBuf` লিজড চংক: `as_slice` ইনিশিয়ালাইজড প্রিফিক্স দেয়, `cap` পুরো চংকের ক্যাপাসিটি দেয়, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ও `SetLen` ইমপ্লিমেন্ট করে; ডিসপোজালে চংক পুলে ফেরত দেয়।

`MockSock` হলো ড্রাইভারে পঞ্জিকৃত সকেট হ্যান্ডল। `MockUnboundSock` হলো ড্রাইভার খোলা কিন্তু ইভেন্ট লুপে দেওয়া হয়নি এমন হ্যান্ডল; `sock_adopt` ড্রাইভার ও মালিক থ্রেড যাচাই করে, বিদেশি হ্যান্ডলের জন্য `Unsupported` রিপোর্ট; গৃহীত কিন্তু অবলিখিত হ্যান্ডল নিজের থ্রেডে না অন্য থ্রেডে ডিসপজই হোক, এন্ডপয়েন্ট নম্বর ড্রাইভারের শেয়ারড রিলিজ কুয়েতে লেখে, ড্রাইভার পরের ধাপে রিলিজ করে, যা `UnboundSock`-এর `Send` ও রৈখিক মালিকানা চুক্তির সাথে মিলে যায়।

`NetDriver`-এর মেথড: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ও `sock_close`, স্ট্যান্ডার্ড লাইব্রেরি সকেট থেকে অ্যাডাপ্ট করার দুটি মেথড `Unsupported` রিটার্ন করে।

`TcpDriver`-এ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` এবং `tcp_shutdown` ওভাররাইড করা হয়েছে; `tcp_connect_with` প্রথমে সংযোগ স্থাপন করে, তারপর বাফার পাঠায়। ওয়াইল্ডকার্ড লিসেনে গৃহীত সংযোগগুলোর স্থানীয় ঠিকানা হিসেবে ক্লায়েন্টের ডায়াল করা লক্ষ্য ঠিকানা ব্যবহার করা হয়; অস্থায়ী পোর্ট শেষ হয়ে গেলে বাইন্ডিংয়ে `AddrInUse` রিপোর্ট করা হয়। `listen` কল না করা স্ট্রিম সকেটে `accept` নির্বাহ করলে `InvalidInput` দিয়ে সম্পন্ন হয়।

`UdpDriver`-এ `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`、`udp_recv_from`、`udp_recv_connected`、`udp_recv_meta_from`、`udp_recv_batch`、`udp_send_to`、`udp_send_connected`、`udp_send_batch` ও `udp_send_gso` কভার করা হয়েছে, সাথে নন-ব্লকিং `try_recv_from`、`try_recv_connected`、`try_send_to`、`try_send_connected`、`try_recv_batch`、`try_send_batch` ও `try_send_gso`। `udp_recv_meta_from` ও ব্যাচ পাথ একই মেটাডেটা রিপোর্ট করে: `len` রিসিভ বাফারের ধারণক্ষমার বেশি নয়, `truncated` ডেটাগ্রাম কাটা যাওয়ার চিহ্ন, সেগমেন্ট সাইজ ও ECN বিট অপরিবর্তিত; ডিফল্ট `udp_recv_managed_from` `buf_acquire`-এর মাধ্যমে ব্লক নেয় এবং অন্যান্য ম্যানেজড ব্লক-অ্যাক্ভিউর-এর সাথে শেষ-হওয়ার ইনজেকশন ভাগ করে। ডিফল্ট সেগমেন্টেড লোড 1472 বাইট, ডেটাগ্রামের অস্থায়ী পোর্ট 50000 থেকে বরাদ্দ হয়, শেষ হয়ে গেলে বাইন্ডিংয়ে `AddrInUse` রিপোর্ট হয়।

`UdsDriver`-এ আছে `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ও `uds_shutdown`; প্যাথ লিসেনার টেবিল নিশ্চিত করে একই প্যাথ শুধু একবার বন্ড হবে, লোকাল ঠিকানা অন-স্পেসিফাইড ঠিকানা দিয়ে বোঝায়।

### চাওস সিমুলেশন সম্প্রসারণ

- `ExtChaosCfg` ও `ExtChaosStat`: যথাক্রম ডিরেক্টরি ওয়াচিং ওভারফ্লো (`watch_overflow_pct`), রিঅর্ডারিং (`watch_reorder_pct`), বাইট-লক কনফ্লিক্ট (`lock_conflict_pct`), UDS হ্যান্ডল কোটা সীমা (`handle_quota_cap`) এবং কন্ট্রোল মেসেজ ট্রাঙ্কেশন (`cmsg_trunc_pct`) ইনজেক্ট করে।
- কাভারেজ চুক্তি: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (ইনোড, হার্ড লিঙ্ক, সফট লিঙ্ক, রেঞ্জ লক, টাইমস্ট্যাম্প ও ভেক্টর রিড/রাইট), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` এবং `TtyDriver` — সবই সিঙ্গেল-কোর ও সিস্টেম-কল-মুক্ত রাখা হয়েছে এবং Miri-র কঠোর প্যাটার্ন চেকের সাথে উপযোগী।
- সংশ্লিষ্ট হ্যান্ডল: `MockDirWatch`、`MockMountWatch`、`MockShm`、`MockSignal`、`MockRawGuard`; `MockDriver::proc_record` ওই pid-এর `MockSpawnRecord` ফেরত দেয়, যেখানে প্রোগ্রাম, আর্গুমেন্ট, পরিবেশ, কার্যকরী ডিরেক্টরি, উত্তরাধিকারসূত্রে পাওয়া হ্যান্ডল, প্রেরিত সিগন্যাল ও সাসপেন্ডের অবস্থা রেকর্ড থাকে।

## পারফরম্যান্স মূল্যায়নের বিস্তারিত

${ ./bench/detail.md }
