# hio_mock

បាច់ក្បាច់ chaos ដែលមានលក្ខណៈដូចគ្នានិច្ចរបស់ hio ផ្តល់ជាការបញ្ចូល fault ដែលអាចធ្វើឡើងវិញ ប្រព័ន្ធវាយទិន្នន័យ និងបណ្តាញដែលដំណើរការលើ memory ទាំងស្រុង ព្រមទាំងនាឡិកាដែលអនុវត្តដោយដៃ សម្រាប់ event loop core តែមួយ។ វាដាក់ការ submit complete cancel និង reclaim របស់ប្រតិបត្តិការប្រភេទ completion ទាំងស្រុងក្នុង test loop តែមួយ ធ្វើឱ្យ paths របស់ zero-copy buffer lend និង page reclaim អាចត្រួតពិនិត្យឡើងវិញបាន ដោយគ្មាន kernel ពិត។

## ការវាស់វែងប្រសិទ្ធភាព

${ ./bench.md }

## លក្ខណៈពិសេសស្នូល

- ការបញ្ចូលកំហុសលើស្នូលតែមួយ៖ ប្រតិបត្តិការទាំងអស់តម្រង់ជួរនៅលើ driver របស់ thread តែមួយ ហើយបញ្ចូលតាម seed នូវការបញ្ចប់មិនតាមលំដាប់ ការផ្ទេរខ្លី ការអស់ managed buffer និងការបញ្ចប់យឺត។
- តារាង slot បែងចែកតាមទំព័រ៖ `PagedSlab` ផ្ទុក slot កំពុងដំណើរការ 64 ក្នុងទំព័រ 4KB ដោយទំព័រទំនេរទាំងស្រុងត្រូវបានដោះលែងតាមកម្រិតទឹក exponential moving average កំឡុងការប្រមូលឡើងវិញតាមកាលកំណត់ ឬដោយដៃ។ ការប្រមូលឡើងវិញដំឡើង `gen_floor` ដូច្នេះការបញ្ចប់យឺតនឹងមិនប៉ះ slot ដែលបានប្រើឡើងវិញទេ។
- ទស្សន៍ស័ព្ទ zero-copy ពីរជំហាន៖ `tcp_send_zc` ទទួលបាន completion ដែលមាន `MORE` ជាមុន ហើយ buffer នៅតែត្រូវបាន kernel រក្សាទុក បន្ទាប់មក `NOTIF` ទើប wake task ហើយប្តូរ buffer ដដែលវិញ; ពេល task ត្រូវបាន drop, token `hio_slab::RawGuard` រក្សា ownership នៅក្នុង slot ដដែល ហើយ release ទើបកើតឡើងពេល notification មកដល់។
- ការប្រកុំសមត្ថភាព៖ `cap()` ដាក់សញ្ញាសមត្ថភាពនៃការអនុវត្តពិតប៉ុណ្ណោះ បណ្តាញ memory គ្មាន kernel TLS descriptor ដូច្នេះ `ktls` ជាកុំ។
- ខាងក្រោយដែលប្រើតែអង្គចងចាំ៖ `MockFs` រក្សាទុកដើមឈើម្ចាស់ក្តូរី និងខ្លឹមសារឯកសារ `MockNet` ប្រើ ring បៃភ្ជាប់ចុងបញ្ចប់ស្ទ្រីម ប៉ាក់ទិន្នន័យគាំទ្រការផ្ញើ-ទទួលជាក្រុម ការផ្តល់ផ្ទុកបំបែក ការផ្ញើ-ទទួលតាមការភ្ជាប់ដែលមានស្រាប់ (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`) TTL និងប៊ីត ECN។
- សញ្ញាបញ្ចូលក្នុង memo: `SignalState` គ្រប់គ្រងការតាមដាន `MockSignal` តាមរយៈបញ្ជី slot សេរី, `inject_signal` និង `inject_signal_err` ធ្វើការ latch ការផ្ញើ និងកំហុសតាម signal bitmap, មិនបាត់ព្រឹត្តិការណ៍រវាង `await` ជាប់គ្នា, មិនចាំបាច់ការហៅប្រព័ន្ធ និងបទបញ្ជា atomic។
- នាឡិកាដោយដៃ៖ `MockClock` មិនអានពេលវេលារបស់ប្រព័ន្ធប្រតិបត្តិការទេ ហើយត្រូវរង្វិលសាកល្បងរុញតាមជំហានៗ; driver រុញទៅមុខថេរ 1 មិល្លីវិនាទីក្នុងមួយជំហាន។
- seed អាចបង្កើតឡើងវិញបាន៖ seed ដូចគ្នានៃ `ChaosCfg` បង្កើតលំដាប់កំហុសដូចគ្នា; counter និងការផ្លាស់ប្តូរ slot/page អាចប្រៀបធៀបបានម្តងមួយៗ។

## ប្លង់ឯកសារ

| ឯកសារ                    | មាតិកា                                                                                         |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | ការនាំចេញ module; public interface ទាំងអស់ត្រូវបាននាំចូលពី crate root។                         |
| `src/chaos.rs`           | `ChaosCfg` `ChaosStat` `is_enobufs` និង random stream។                              |
| `src/clock.rs`           | `MockClock` និង constant ណាណូវិនាទីក្នុងមួយមិល្លីវិនាទី។                                       |
| `src/wake.rs`            | `MockWake`, thread-local wake registration និង driver ID។                                      |
| `src/signal.rs`          | `SignalState`, `MockSignal` និងបញ្ជី slot សេរីសម្រាប់សញ្ញា។                                |
| `src/topo.rs`            | `MockTopo` និងប្លង់ 12 processor ថេរ។                                                          |
| `src/fs/`                | ដើមឈើម្ចាស់ក្តូរីដែលប្រើតែអង្គចងចាំរបស់ `MockFs` និងដៃចាប់ `MockFile`។                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | ការអនុវត្តតាមអង្គចងចាំរបស់ `FsExtDriver` និង `FsBulkDirDriver`។                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` និង `MockUnboundSock`។                  |
| `src/net_ext.rs`         | ការកែលម្អ ការស្ទាបស្ទង់ និងប៉ាក់ទិន្នន័យហាសរបស់ `NetExtDriver`。                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | ការក្លែងធ្វើរបស់ `ProcSpawnDriver`、`ShmDriver` និង `TtyDriver` ព្រមទាំង `MockSpawnRecord` / `MockShm` / `MockRawGuard`។ |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | ការក្លែងធ្វើរបស់ `MountWatchDriver`、`WatchDriver` និង `UdsHandlePassDriver`។ |
| `src/ext.rs`             | `ExtChaosCfg`、`ExtChaosStat` និងការរាប់ចំនួនចាក់បញ្ចូលកំហុសពង្រីក។                            |
| `src/driver/`            | `MockDriver` `MockPlatform` ជួររាលដាល និងប្រតិបត្តិការ async ក្នុងប្រភេទផ្សេងៗ។                        |
| `examples/mock_chaos.rs` | Demo ពេញលេញ៖ topology, zero-copy, cancellation, files, leased buffers, page reclaim និង clock។ |

## ការប្រើប្រាស់ និង interface

```rust
//! បញ្ជា chaos backend ដែលមានលក្ខណៈដូចគ្នានិច្ចលើ thread តែមួយ៖ ស្វែងរក simulated topology ប្រើ ទស្សន៍ស័ព្ទ zero-copy ពីរជំហានបញ្ជូន
//! cancel future ពេល kernel នៅតែរក្សា buffer ផ្ទេរ simulated file ជា stream ទៅ simulated socket
//! វិនិយោគ managed receive buffer ហើយ shrink 4KB slot page។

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

/// ពូនៃ fault stream ដែលអាចធ្វើឡើងវិញ។
const SEED: u64 = 0x5eed_cafe;
/// Payload សម្រាប់ការបង្ហាញ zero-copy។
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Payload សម្រាប់សរសេរទៅ simulated file។
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Payload សម្រាប់ផ្ញើទៅ managed receive។
const MANAGED_TEXT: &[u8] = b"managed receive";
/// ចំនួន nanosecond មួយ simulated millisecond។
const NS_PER_MS: u64 = 1_000_000;
/// ចំនួន slot ដែលបាន submit នៅក្នុងការបង្ហាញ page shrink លើសពី 4KB page ពីរ។
const BURST_CNT: usize = 130;

/// Poll `fut` រវាង loop step រហូតដល់ complete។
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

/// បោះពុម្ព topology 12 CPU 2 node និង core placement មួយដង។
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

/// អនុវត្ត ទស្សន៍ស័ព្ទ zero-copy ពីរជំហាន ហើយប្តូរ buffer ដដែលវិញ។
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ជំហានទីមួយ៖ kernel ផ្ញើ `MORE` ហើយរក្សា buffer។
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ជំហានទីពីរ៖ `NOTIF` wake future ហើយប្តូរ buffer ដដែលវិញ។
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

/// Drop zero-copy future ពេល kernel នៅតែរក្សា buffer។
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

  // Future បានបាត់បង់ហើយ ប៉ុន្តែ slot នៅតែរក្សា buffer។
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

/// សរសេរ simulated file បង់ពន្លឺ space ហើយ stream វាទៅ simulated socket។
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

/// វិនិយោគ managed receive buffer ហើយអត់ឱន injected exhaustion។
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

/// បំពេញ slot page មួយចំនួន រួចសម្រប idle page ទៅ allocator។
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
  // រង់ចាំ delayed completion របស់ reclaimed page មកដល់ហើយត្រូវបាន drop។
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

/// អាន clock ពីរ ហើយអនុវត្ត driver time ដោយដៃ។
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

/// បោះពុម្ព counter ដែល chaos engine បានប្រមូល។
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

ការបង្ហាញពេញលេញដែលអាចដំណើរការបាន សូមមើល [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs)។

## interface

### driver និង platform

`MockPlatform` អនុវត្ត `Platform`៖ `probe_topo` ត្រឡប់ `MockTopo` មកវិញ, `new_driver` ត្រឡប់ driver និង wake handle មកវិញ; associated type `Topo`, `Wake` និង `Driver` រៀងគ្នាជា `MockTopo`, `MockWake` និង `MockDriver`។

`MockDriver` កាន់ state នៃ test loop ទាំងមូល ហើយអាចប្រើបានតែនៅលើ thread ដែលបានបង្កើតវាប៉ុណ្ណោះ។

- `new` / `with_chaos`៖ បង្កើត driver ស្ងាត់យោងតាម `DriverCfg` ឬរួម chaos configuration ច្បាស់លាស់; ទាំងពីរត្រឡប់ `Rc<Self>` និង `MockWake`។ រូបធម៌ `DriverCfg` មិនសមរម័ ត្រូវបានបដិសេធដោយ `InvalidInput` មុនពេលចុះបញ្ជី driver state ណាមួយ។
- `tick`៖ បញ្ជូន staging queue ទៅ in-flight list ហើយរុញមួយជំហាន រួចត្រឡប់ចំនួនប្រតិបត្តិការដែលបានបញ្ចប់ក្នុងជំហាននេះ។
- `advance_clock` / `now_ns`៖ រុញដោយដៃ ឬអានពេលវេលាក្លែងធ្វើ។
- `chaos_stat`៖ យក snapshot របស់ counter។
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`៖ ចំនួន slot កំពុងដំណើរការ, ចំនួនទំព័រ 4KB, generation start និងចំនួនទំព័រដែលបានប្រមូលឡើងវិញសរុប។
- `raw_wait_slot_cnt`៖ ចំនួន slot រង់ចាំ ready ដើម ជាសូន្យមានន័យថាមិនមាន slot ជ្រៀត។
- `tcp_pair` / `uds_pair`៖ បង្កើតគូ stream endpoint ដែលបានតភ្ជាប់រួច។
- `set_direct_io`៖ ជ្រើសរើសថានឹងយកព្យាការណ៍ unbuffered open ដែរឬទេ។
- `take_wake_cnt` / `take_wake_record`៖ អាន និងសម្អាត wake record មូលដ្ឋាន; មុខងារទីពីរក៏ត្រឡប់ source core ដែលបានចុះបញ្ជីចុងក្រោយបង្អស់នៅលើ owner thread តាមរយៈ `wake_from_core` ផងដែរ។
- អនុវត្ត `Clock`៖ `now_ns` បញ្ជូនបន្តទៅនាឡិកាក្លែងធ្វើ។
- អនុវត្ត `IoDriver`៖ `flush_submit` ផ្ទេរ staging queue `submit_wait` គ្រាន់តែអនុវត្ត virtual step មួយ ហើយមិនគិតគូរ `timeout` `reclaim_idle` reclaim idle page ភ្លាម `local_wake` ត្រឡប់ wake handle ដែលច្បាស់លាង loop បច្ចុប្បន្ន។ Mock មិន park thread ពិត៖ ស្ថានភាពបណ្តាញ និងឯកសារទាំងអស់ស្ថិតនៅ owner thread រវាង step ពីរគ្មាន external source ណាដែលអាច complete ប្រតិបត្តិការបាន; remote wake គ្រាន់ `unpark` owner thread ត្រូវការ park ពិតទើបសង្កេតឃើញ។ Blocking ពិត នឹងបំផ្លាញ determinism ហើយធ្វើឱ្យ Miri មិនអាច check បាន ដូច្នេះ wait semantics ត្រូវការ caller poll completion ហើយអនុវត្តម្តងទៀត មិនអាចយល់តាម blocking semantics នៃ kernel `submit_wait` បាន។
- អនុវត្ត `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` និង `FsDriver` ក្នុងពេលដំណាលគ្នា ដោយដាក់ file request និង socket request ចូលក្នុង in-flight list តែមួយ។

### ការកំណត់ chaos និងការរាប់

`ChaosCfg` ពិពណ៌នាអំពីអត្រាកំហុស; field ភាគរយត្រូវបានកាត់ដល់ 100 នៅពេលកំណត់តាម method `with_*`។

- `seed`៖ seed សម្រាប់ random stream ដែលអាចបង្កើតឡើងវិញបាន។
- `reorder_pct`៖ ភាគរយនៃការបញ្ចប់មិនតាមលំដាប់។
- `short_io_pct`៖ ភាគរយនៃការផ្ទេរដែលត្រូវបានកាត់ខ្លី។
- `short_max_len`៖ ចំនួនបៃអតិបរមានៃការផ្ទេរខ្លី។
- `enobufs_pct`៖ ភាគរយនៃការបែងចែក managed buffer បរាជ័យ។
- `zc_notif_delay_max`៖ ចំនួន tick ពេលយឺតអតិបរមាមុនពេលការជូនដំណឹង zero-copy ដែលប្រភេទធានាថាមិនមែនសូន្យ។
- `stale_cqe_pct`៖ ភាគរយនៃការទុកការបញ្ចប់យឺតឲ្យនៅសល់។
- `reclaim_every_tick`៖ ប្រមូលទំព័រទំនេរឡើងវិញរៀងរាល់ប៉ុន្មាន tick; សូន្យមានន័យថាបិទ។
- `new`៖ ការកំណត់ស្ងប់ស្ងាត់ មិនបញ្ចូលកំហុស; `Default` ស្មើនឹង `new(0)`។
- `stress`៖ ការកំណត់អាំងតង់ស៊ីតេខ្ពស់៖ reorder 40%, short transfer 35%, ដែនកំណត់ short transfer 64 បៃ, exhaustion 15%, notification delay 3 tick, late 30%, និង reclaim រៀងរាល់ 16 tick។
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`៖ កំណត់ជំនួស field ដែលត្រូវគ្នាម្តងមួយៗ។

`ChaosStat` រក្សាទុក counter៖ `submit_cnt` ចំនួន submit `complete_cnt` ចំនួន complete `reorder_cnt` ចំនួន out-of-order `short_io_cnt` ចំនួន short transfer `enobufs_cnt` ចំនួន exhaustion (pool exhaustion និង injected exhaustion ទាំងពីរក៏រាប់ដែរ) `zc_more_cnt` ចំនួន initial completion ដែលមាន `MORE` `zc_notif_cnt` ចំនួន notification completion `cancel_cnt` ចំនួន in-flight task ដែលត្រូវបាន drop `orphan_drop_cnt` ចំនួន orphan slot ដែលត្រូវបាន release (orphan slot ដែល release ពេល complete និង unadopted endpoint ដែល release ពេល arbitrary thread destruct ទាំងពីរក៏រាប់ដែរ) `stale_cqe_injected_cnt` ចំនួន injected delayed completion `stale_cqe_ignored_cnt` ចំនួន delayed completion ដែលត្រូវបាន drop `reclaim_page_cnt` ចំនួន page ដែលបាន reclaim។

`is_enobufs` កំណត់ថា error ជា injected exhaustion ដែរឬទេ៖ បង្អ្រៀងជា `OutOfMemory` ហើយ system code ស្មើ injected marker `105`។ Error value zero-allocation គ្នា pool exhaustion និង injected exhaustion ត្រឡប់ error ដូចគ្នា។

### topology

`MockTopo` ក្លែងធ្វើថ្នាំង NUMA 2 ដោយថ្នាំងនីមួយៗមាន performance core 2 និង efficiency core 2, performance core នីមួយៗមាន SMT sibling 2, សរុប 12 logical processor។

- `new` / `with_cpu_li` / `Default`៖ បង្កើត layout លំនាំដើម ឬបង្កើតតាមបញ្ជី processor ដែលអ្នកហៅផ្តល់ឱ្យ។
- `reset_pin`៖ សម្អាតកំណត់ត្រាការភ្ជាប់ CPU របស់ thread បច្ចុប្បន្ន។
- `Topology`៖ `probe` ត្រឡប់ layout ថេរ, `allowed_cpu_li` ផ្តល់បញ្ជី processor, `pin_current` កត់ត្រា processor បច្ចុប្បន្ន, `pin_verify` ផ្ទៀងផ្ទាត់កំណត់ត្រា។

### ការរំញោច

`MockWake` ជា handle សម្រាប់រំញោចឆ្លង thread ហើយអនុវត្ត `RemoteWake`។

- `wake` / `wake_from_core`៖ នៅលើ owner thread វាបន្ថែម counter; `wake_from_core` ក៏កត់ត្រា source core ផងដែរ; នៅលើ thread ផ្សេង ទាំងពីរគ្រាន់តែហៅ `Thread::unpark` ហើយមិនសរសេរជាន់ registration table ទេ។
- ការរំញោចដែលមកដល់បន្ទាប់ពី driver ត្រូវបានបំផ្លាញ នឹងមិនបង្កើតឡើងវិញនូវ registration entry ទេ ហើយ registration table ក្នុង thread នឹងមិននៅសល់ដែរ។
- `MockDriver::take_wake_record` អាន និងសម្អាត counter ព្រមទាំង source core ចុងក្រោយ; `take_wake_cnt` គ្រាន់តែត្រឡប់ counter ប៉ុណ្ណោះ ហើយក៏សម្អាតកំណត់ត្រានោះដែរ។

### នាឡិកា

`MockClock` ជានាឡិកា monotonic ដែលមិនអានពេលវេលារបស់ប្រព័ន្ធប្រតិបត្តិការ។

- `new`៖ ឈប់នៅពេលសូន្យ។
- `now_ns` / `tick_cnt`៖ ចំនួនណាណូវិនាទីបច្ចុប្បន្ន និងចំនួនជំហានដែលបានអនុវត្ត។
- `advance` / `advance_ns`៖ រុញតាមចន្លោះពេល ឬតាមចំនួនណាណូវិនាទី ដោយបូកបែប saturating។
- `step_tick`៖ រុញតាមចំនួនណាណូវិនាទីដែលបានផ្តល់ ហើយបង្កើនចំនួនជំហានមួយ។
- `Clock::now_ns`៖ មានឈ្មោះដូច method ដើម ហើយបញ្ជូនបន្តទៅការអានដូចគ្នា។

### ប្រព័ន្ធឯកសារ

`MockFs` គឺជា implementation ក្នុងអង្គចងចាំសុទ្ធនៅពីក្រោយ `FsDriver`៖ root directory ជា `/`, path ត្រូវបានបំបែកតាម `/` និង `\` ហើយដោះស្រាយ `.` និង `..`, file ដែលបើកនីមួយៗត្រូវនឹង handle មួយ, ហើយ directory listing ត្រូវបានតម្រៀបតាមឈ្មោះ។ `MockFile` ជា handle ដែលមានលេខ ហើយអនុវត្ត `Debug`។

- ពិនិត្យ `direct` `create` `create_new` និង `truncate` នៅពេលបើក; parent path ត្រូវជាកាតាឡុគ; ការបង្កើតឯកជនដែលជួបឈ្មោះដែលមានស្រាប់ (រួមទាំង dangling symlink) ត្រឡប់ `AlreadyExists` ហើយមិន follow link ក្បួនចុងក្រោយ។
- បើកជា append-only ពោរពេញបានសិទ្ធិសរសេរ ការសរសេរតែងតែធ្លាក់ចុងឯកសារ; ឯកសារថ្មីប្រើ permission bits ដែល caller ផ្តល់ មិនអនុវត្ត umask ម្ចាស់កន្លែង ការបើកឡើងវិញមិនផ្លាស់ប្តូរ permissions ដែលមានស្រាប់។
- អាន/សរសេរពិនិត្យ permissions យោងតាម mode ពេលបើក; ការសរសេរ append ធ្លាក់ចុងឯកសារ; ការសរសេរមិនទទេ ពន្យល់ឯកសារដោយ zero; ការសរសេរទទេត្រឡប់សូន្យ ប្រវែង និង timestamp មិនផ្លាស់; `file_alloc` គ្រាន់រក្សា capacity; `file_set_len` បំលែងប្រវែង; ប្រវែងលើស address space ត្រូវបានបដិសេធ ការរក្សា capacity មិនជោគជ័យត្រឡប់ memory មិនគ្រប់។
- raw handle ដែលបានចុះបញ្ជី រក្សា open mode និង inode liveness ពេលចុះបញ្ជី អាចត្រូវបាន takeover ម្តងមួយគត់ ការបិទបន្ទាប់ពី takeover បោះបង់ reference ដើម។
- ប្រតិបត្តិការ directory គ្របដណ្តប់ create, recursive create, remove file, remove empty directory, rename, directory sync និង list; root directory មិនអាចលុប ឬ rename បានទេ ហើយ rename មិនអាចផ្លាស់ directory ចូលទៅក្នុង subtree របស់វាផ្ទាល់បានឡើយ។
- ករណីដូចជា path មិនមែន UTF-8 ត្រឹមត្រូវ, ជួរលើស address space, directory មិនទំនេរ ត្រូវបាន map ទៅ `io::ErrorKind` ដែលត្រូវគ្នា។

Associated type `File` នៃ `FsDriver` គឺជា `MockFile` វិធីសាស្ត្ររួមមាន `file_open` `file_read_at` `file_write_at` `file_sync` `file_set_len` `file_alloc` `file_advise` `file_stat` `file_close` ព្រមទាំង `fs_stat` `fs_mkdir` `fs_mkdir_all` `fs_unlink` `fs_rmdir` `fs_rename` `fs_sync_dir` `fs_read_dir`។

`send_file_raw` របស់ `SendFileDriver` អានជួរជាក់លាក់ពី mock file ហើយសរសេរទៅ stream endpoint រួចត្រឡប់ចំនួនបៃជាក់ស្តែង។

### buffer pool និង socket

`MockBufPool` ត្រូវបានបង្កើតដោយ `NetDriver::buf_pool_new` ហើយរក្សាទុកប្លុក zero-initialized ចំនួនថេរ។

- `total_cap` / `buf_len` / `free_cnt`៖ ចំនួនប្លុកសរុប, ចំនួនបៃក្នុងមួយប្លុក និងចំនួនទំនេរបច្ចុប្បន្ន។
- ការ acquire block បរាជ័យ គឺ `ENOBUFS` ហើយ injected exhaustion ក៏ដល់ error ដូចគ្នាដែរ; `buf_acquire` និង managed receive paths ទាំងអស់ចែករំវង់ injected count ដូចគ្នា ដូច្នេះ UDP managed receive pool exhaustion ក៏សង្កេតឃើញក្នុង mock ដែរ។
- `MockManagedBuf` គឺជាប្លុកដែលបានជួល៖ `as_slice` ផ្តល់ initialized prefix, `cap` ផ្តល់ capacity ពេញប្លុក, អនុវត្ត `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` និង `SetLen`; ពេល drop វាត្រឡប់ប្លុកទៅ pool វិញ។

`MockSock` គឺជា socket handle ដែលបានដាក់ក្នុង driver។ `MockUnboundSock` គឺជា handle ដែល driver បាន open ប៉ុន្តែមិនទាន់ hand off ទៅ event loop; `sock_adopt` ពិនិត្យ driver និង owner thread  handle ពីខាងក្រៅគឺ `Unsupported`; handle ដែលបាន accept ប៉ុន្តែមិន adopt នៅពេល destruct ទាំងក្នុង thread បច្ចុប្បន្ន ឬ thread ផ្សេង ឥតខ្ចះកត់ endpoint number ចូល shared release queue នៃ driver ហើយ driver នឹង release នៅ step បន្ទាប់ យោងតាម `Send` និង linear ownership contract នៃ `UnboundSock`។

method របស់ `NetDriver` រួមមាន `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` និង `sock_close`; method ពីរដែលយក socket ពី standard library មកគ្រប់គ្រង ត្រឡប់ `Unsupported`។

`TcpDriver` គ្របដណ្តប់ `tcp_bind` `tcp_listen` `tcp_local_addr` `tcp_peer_addr` `tcp_set_nodelay` `tcp_accept_unbound` `tcp_connect` `tcp_connect_with` `tcp_recv` `tcp_recv_managed` `tcp_recv_vec` `tcp_send` `tcp_send_zc` `tcp_send_vec` និង `tcp_shutdown`; `tcp_connect_with` connect មុន រួច send buffer បន្ទាប់។ ការ accept លើ wildcard listen ប្រើ target ដែល client dial ជា local address ពេល temporary port អស់ bind ឆ្លើយ `AddrInUse`។ ការ accept លើ stream socket ដែលមិនបាន invoke `listen` complete ដោយ `InvalidInput`។

`UdpDriver` ជំនួស `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`、`udp_recv_from`、`udp_recv_connected`、`udp_recv_meta_from`、`udp_recv_batch`、`udp_send_to`、`udp_send_connected`、`udp_send_batch` និង `udp_send_gso` ព្រមទាំងមុខងារ non-blocking `try_recv_from`、`try_recv_connected`、`try_send_to`、`try_send_connected`、`try_recv_batch`、`try_send_batch` និង `try_send_gso`។ `udp_recv_meta_from` និងផ្លូវ batch រាយការណ៍ metadata ដូចគ្នា៖ `len` មិនលើស capacity របស់ receive buffer `truncated` ចាក់សម្គាល់ថា datagram ត្រូវបានកាត់ ទំហំ segment និង ECN bit ត្រូវបានរក្សាដដែលៗ៖ `udp_recv_managed_from` លើកឯក យក block តាម `buf_acquire` ហើយចែករំលែកការចាក់បញ្ចូល exhaustion ជាមួយ managed block acquisition ផ្សេងទៀត។ Segment payload លើកឯកគឺ 1472 បៃ ephemeral port របស់ datagram ចាប់ផ្តើមចែកចេញពី 50000 ហើយនៅពេល exhaust ការ bind រាយការណ៍ `AddrInUse`។

`UdsDriver` គ្របដណ្តប់ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` និង `uds_shutdown`; តារាង path listening ធានាថា path ដូចគ្នាអាច bind បានតែម្តង ហើយ local address ត្រូវបានតំណាងដោយ unspecified address។

### ការក្លែងធ្វើ chaos ពង្រីក

- `ExtChaosCfg` និង `ExtChaosStat`: បញ្ចូល directory watch overflow (`watch_overflow_pct`), ការរើងលំដាប់ (`watch_reorder_pct`), ការប៉ះពាល់ byte lock (`lock_conflict_pct`), ដែន quota handle UDS (`handle_quota_cap`) និងការកាត់ control message (`cmsg_trunc_pct`)។
- កំណត់សម្លេង: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, hard link, soft link, range lock, ពេលវេលា និង vector អាន/សរសេរ), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` និង `TtyDriver`, ទាំងអស់រក្សា single-core មិនប្រើការហៅប្រព័ន្ធ និងសម្របសម្រាមនឹងការពិនិត្យ Miri តឹងរ៉ឹង។
- ដៃចាប់ដែលត្រូវគ្នា៖ `MockDirWatch`、`MockMountWatch`、`MockShm`、`MockSignal`、`MockRawGuard`៖ `MockDriver::proc_record` ប្រគល់ `MockSpawnRecord` សម្រាប់ pid នោះ កត់ត្រាកម្មវិធី ប៉ារ៉ាម៉ែត្រ បរិយាកាស មើលការងារ ដៃចាប់ដែលបានទទួល សញ្ញាដែលបានផ្តល់ និងស្ថានភាព pending។

## លម្អិតការវាស់វែងប្រសិទ្ធភាព

${ ./bench/detail.md }
