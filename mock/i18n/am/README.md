# hio_mock

hio ወጥ ጭረት ታክፊያ፣ ለአንድ-ነጠብጣብ ክፍል ሞገድ ውጤታማ ተገኝነት ያለው የጉዳት ጥቅል፣ ፀጥ ታንያት ምስጠራ ሥርዓት ከአካባቢ ማጣቀሻ፣ እንዲሁም በእጅ ሙሉታት ሰዓት ይሰጣል። የጨረሻ-ሆኖት ተግባሮችን አቅርቦት፣ ጨረሻ፣ ማቋረጥ እና ማግኔታት በአንድ የሙከራ ስርክ ውስጥ ያሳስባቸዋል፣ ዜሮ-ኮፒ፣ ቅቤት ማስተላለፊያ እና ገጽ ማግኔታት እነዚህን መንገዶች ከታዋቂ ክፍል ያለ በድግሙ ማረጋገጫ ያስችላል።

## ፍጥነት ማስተጋገጫ

${ ./bench.md }

## ዋና ባህሪያት

- የነጠላ-ኮር ብልሽት መርፌ፡ ሁሉም ኦፕሬሽኖች በአንድ ክር ድራይቨር ላይ ይሰለፋሉ፤ እንደ ዘሩ የተዘበራረቀ ማጠናቀቅ፣ አጭር ማስተላለፍ፣ የተያዘ ቋት ማሟጠጥ እና የዘገየ ማጠናቀቅ ይወጋሉ።
- የገጽ-ክፍፍል ስሎት ሠንጠረዥ፡ `PagedSlab` በ4KB ገጽ 64 በበረራ ላይ ያሉ ስሎቶችን ይይዛል፤ ሙሉ ባዶ ገጾች በኤክስፖኔንሻል ሚውቪንግ አቭሬጅ የውሃ መጠን መሰረት በየጊዜው ወይም በእጅ በሚመለሱበት ጊዜ ይለቀቃሉ፤ መመለሱ `gen_floor`ን ያነሳል፣ የዘገዩ ማጠናቀቂያዎች እንደገና ጥቅም ላይ የዋለን ስሎት አይመቱም።
- ሁለት-ደረጃ ዜሮ-ኮፒ፡ `tcp_send_zc` ቀድሞ `MORE` ያላቀቀ ጨረሻ ይረከባል፣ ቅቤቱ አሁንም ከክፍል በጊዜ ይቆያል፣ ከዚያም `NOTIF` ጉዳዮቹን በማፈነያ ስርጭት ተመሳሳይ ቦታ ይመልሳል፤ ጉዳዮቹ ሲፈረግ፣ `hio_slab::RawGuard` ትኬስ ባለቤትነት በአሰሪያ ውስጥ ይቆያል፣ ማዋቀሪያ ሲደርስ ብቻ ይረጋጋ።
- ተስማሚነት፡ `cap()` ዋናው አካል ያሳያው ብቻ ይገልጻል፣ ታንያት አካባቢ ክፍል TLS ማብራሪያ የለውም፣ ስለዚህ `ktls` ፈጸማ ነው።
- የሙሉ በሙሉ በማህደረ ትውስታ የሚሠራ ቤክኔንድ፦ `MockFs` የመሐል ሥርዓትንና የፋይል ይዘትን ይቀምጣል፤ `MockNet` ደግሞ በባይቶ ዙር ወረዳዎች የፍሰት መጨረሻዎችን ያገናኛል። የዳታግራም ድጋፍ የቡድን ልኬትና ቅበላ፣ በክፍል የመውጣት፣ የተገናኘ ልኬትና ቅበላ (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`)፣ TTL እና ግልጽ የጫና ማሳወቂያ ቢትን ያካትታል።
- የቤተ-ሙቆ-ስቴት ሰገራ-ማስገባት፦ `SignalState` የስጋ-ፍሪ-ሊስትን በመጠቀም `MockSignal` ግንኙነትን ያስጠብቃል፣ `inject_signal` እና `inject_signal_err` በሰገራ-ቢት-ማፕ መሰረት ማስገባትንና ችግሮችን ያጠብቃሉ፣ ተከታታይ `await`ዎች መካከል ክስተቶች አይቆጠቡም፣ የስርወታ-ማዘዣ ወይም የኤቶም-ትእዛዞች አያስፈልጉም።
- በእጅ የሚቆጣጠር ሰዓት፡ `MockClock` የአሠራሽ ስርዓት ሰዓትን አያነብም፣ በሙከራ ዑደት በደረጃ ይንቀሳቀሳል፣ ድራይቨሩ በየደረጃው በቋሚነት አንድ ሚሊሰከንድ ይራመዳል።
- ዘር መደጋገም ይቻላል፡ ተመሳሳይ `ChaosCfg` ዘር አንድ አይነት የብልሽት ቅደም ተከተል ይፈጥራል፣ ቆጣሪዎች እና የስሎት ገጽ ለውጦች በየጊዜው ሊነጻጸሩ ይችላሉ።

## የፋይል አቀማመጥ

| ፋይል                      | ይዘት                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | የሞዱል ወደ ውጭ መላክ፣ ሁሉም ይፋዊ በይነገጾች ከጥቅል ስር ይገባሉ።                                 |
| `src/chaos.rs`           | `ChaosCfg`፣ `ChaosStat`፣ `is_enobufs` እና ጭረት ስርጭት።                              |
| `src/clock.rs`           | `MockClock` እና በየሚሊሰከንዱ ያለው የናኖሰከንድ ቋሚ።                                      |
| `src/wake.rs`            | `MockWake`፣ በክር አካባቢ ያለ የመቀስቀስ ምዝገባ እና የድራይቨር ቁጥር።                           |
| `src/signal.rs`          | `SignalState`፣ `MockSignal` እና የሰገራ-ስጋ ፍሪ-ሊስት።                                |
| `src/topo.rs`            | `MockTopo` እና ቋሚው የ12 ፕሮሰሰሮች አቀማመጥ።                                          |
| `src/fs/`                | `MockFs` የሙሉ በሙሉ በማህደረ ትውስታ የመሐል ሥርዓት እና የ`MockFile` ሃንድል።                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | የ`FsExtDriver` እና የ`FsBulkDirDriver` በማህደረ ትውስታ የተገነዘበው ትግበራ።                     |
| `src/net.rs`             | `MockNet`、`MockBufPool`、`MockManagedBuf`、`MockSock` እና `MockUnboundSock`። |
| `src/net_ext.rs`         | የ`NetExtDriver` ማሻሻያ፣ ምርመራ እና የሃሽ ዳታግራም።                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | የ`ProcSpawnDriver`፣ `ShmDriver` እና `TtyDriver` ማስመሰል፣ እንዲሁም `MockSpawnRecord` / `MockShm` / `MockRawGuard`። |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | የ`MountWatchDriver`፣ `WatchDriver` እና `UdsHandlePassDriver` ማስመሰል። |
| `src/ext.rs`             | `ExtChaosCfg`፣ `ExtChaosStat` እና የተስፋፋ የስህተት ማስገቢያ መቆጠሪያዎች።                            |
| `src/driver/`            | `MockDriver`፣ `MockPlatform`፣ የተግባር መንገድ እና የተለያዩ አሲንክሮናስ ጉዳዮች።                        |
| `examples/mock_chaos.rs` | ሙሉ ማሳያ፡ ቶፖሎጂ፣ ዜሮ-ቅዳጅ፣ መሰረዝ፣ ፋይል፣ የተበደረ ቋት፣ ገጽ መመለስ እና ሰዓት።                   |

## አጠቃቀም እና በይነገጽ

```rust
//! በአንድ-ነጠብጣብ ላይ ወጥ ጭረት ታክፊያን ማንቃት፡ ሞክ ቅርጽ መለየት፣ በሁለት-ደረጃ ዜሮ-ኮፒ ስርጭት፣
//! ክፍል ቅቤት ሲያዝ ሆከር ማቋረጥ፣ ሞክ ፋይልን በስርጭት ወደ ሞክ ሶኬት ማስተላለፊያ፣
//! የተመላለሰ ተቀባይ ቅቤት ማግኘት እና 4KB አሰሪያ ገጾችን መተኛ።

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

/// ተገኝነት ያለው የጉዳት ስርጭት መነሻ።
const SEED: u64 = 0x5eed_cafe;
/// ዜሮ-ኮፒ ማሳያ ማስገባሽ።
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// ወደ ሞክ ፋይል መጻጠፊያ ማስገባሽ።
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// ወደ የተመላለሰ ተቀባይ ማስገባሽ።
const MANAGED_TEXT: &[u8] = b"managed receive";
/// አንድ ሞክ ሚሊ-ሰከንድ የናኖ-ሰከንድ ብዛት።
const NS_PER_MS: u64 = 1_000_000;
/// በገጽ መተኛ ማሳያ ውስጥ የተገቡ የአሰሪያ ብዛት፣ ከሁለት 4KB ገጾች ይበልጣል።
const BURST_CNT: usize = 130;

/// በስርክ ስርጭት መካከል `fut`ን እስከ ጨረሻ ድረስ መፈትሻ።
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

/// 12 CPU፣ ሁለት ነጥቦች ቅርጽ እና አንድ ፊርማ ሰጥታ ማተም።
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

/// ሁለት-ደረጃ ዜሮ-ኮፒ ስርጭት ማካሄድ እና ተመሳሳይ ቅቤት መመለስ።
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // የመጀመሪያ ደረጃ፡ ክፍል `MORE` ሲላክ ቅቤቱን ያቆያል።
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ሁለተኛ ደረጃ፡ `NOTIF` ሆከርን በማፈነያ ስርጭት ተመሳሳይ ቅቤትን ይመልሳል።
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

/// ክፍል ቅቤት ሲያዝ ዜሮ-ኮፒ ሆከርን ማስፈራገት።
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

  // ሆከሩ ሥርዝ ነው፣ ግን አሰሪያው ቅቤቱን ይይዛል።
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

/// ወደ ሞክ ፋይል መጻጠፍ፣ ቦታ መስጠት እና በስርጭት ወደ ሞክ ሶኬት ማስተላለፊያ።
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

/// የተመላለሰ ተቀባይ ቅቤት ማግኘት እና የተገባ ቅብሎትን ማፍታት።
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

/// አንዳንድ አሰሪያ ገጾችን ሙሉ በሙሉ ማሟላት፣ ከዚያ ባዶ ገጾችን ወደ ሳጥን ተመጣጣኝ መመለስ።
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
  // የተሸጋገረ ጨረሻ ወደ ገጽ ማግኔታት ሲደርስና ሲፈረግ ጠብቅ።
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

/// ሁለት ሰዓቶችን በማነብባ እና በእጅ የገንታን ጊዜ ማዳመጥ።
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

/// የጭረት ኢንጂን የሰብስበው ቁጥሮችን ማተም።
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

ሙሉ በሙሉ ሊሠራ የሚችል ምሳሌን [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) ይመልከቱ።

## በይነገጽ

### ድራይቨር እና ፕላትፎርም

`MockPlatform` `Platform`ን ይተገብራል፡ `probe_topo` `MockTopo`ን ይመልሳል፣ `new_driver` ድራይቨርን እና የመቀስቀሻ ሃንድልን ይመልሳል፤ ተያያዥ ዓይነቶች `Topo`፣ `Wake` እና `Driver` በቅደም ተከተል `MockTopo`፣ `MockWake` እና `MockDriver` ናቸው።

`MockDriver` ሙሉ የሙከራ ዑደቱን ሁኔታ ይይዛል፣ በተፈጠረበት ክር ላይ ብቻ መጠቀም ይችላል።

- `new` / `with_chaos`፡ በ `DriverCfg` የሰላም መንከስ ይፈጥራል፣ ወይም በግልጽ የቅጽል ቅዱስ ይጨምራል፤ ሁለቱም `Rc<Self>` እና `MockWake` ይመልሳሉ። አልግ ያልሆነ የ `DriverCfg` ጂኦሜትሪ ከማንኛውም የመንከስ ሁኔታ መመዝገብ ለፊት በ `InvalidInput` ይጣል።
- `tick`፡ በመጠባበቂያ ላይ ያለውን ወረፋ ወደ በበረራ ላይ ወደሚገኘው ዝርዝር ያስገባል እና አንድ ደረጃ ያራምዳል፣ በዚህ ደረጃ የተጠናቀቁትን ኦፕሬሽኖች ብዛት ይመልሳል።
- `advance_clock` / `now_ns`፡ በእጅ ያራምዱ ወይም የተማሰለውን ጊዜ ያንብቡ።
- `chaos_stat`፡ የቆጣሪውን ቅጽበታዊ ምስል ይመልሳል።
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`፡ በበረራ ላይ ያሉ ስሎቶች ብዛት፣ የ4KB ገጾች ብዛት፣ የትውልድ መነሻ እና በአጠቃላይ የተመለሱ ገጾች።
- `raw_wait_slot_cnt`፡ መጀመሪያዊ የተዘጋጀ የጠብቃ ሶት ብዛት፤ ዜሮ መሆኑ ምንም የሶት ፍሰት የለም ማለት ነው።
- `tcp_pair` / `uds_pair`፡ አንድ ጥንድ የተገናኙ የጅረት መጨረሻ ነጥቦችን ይፈጥራል።
- `set_direct_io`፡ ብዙ ጊዜ ያለ ቅቤት ክፈት ተቀባይነት ይምረጣል።
- `take_wake_cnt` / `take_wake_record`፡ የአካባቢውን የመቀስቀስ መዝገቦች ያንብቡ እና ወደ ዜሮ ያስተካክሉ፤ ሁለተኛው ደግሞ በባለቤት ክር ላይ በ`wake_from_core` የተመዘገበውን የመጨረሻ የመነሻ ኮር ይመልሳል።
- `Clock`ን ይተገብራል፡ `now_ns` ወደ ሲሙሌትድ ሰዓት ይተላለፋል።
- `IoDriver` ሲጀምር፡ `flush_submit` ታንያት መንገድ ያንቀሳቅሳል፣ `submit_wait` አንድ ታንያት ስርጭት ብቻ ያሳድጋል እና `timeout`ን ይጠፋል፣ `reclaim_idle` ባዶ ገጾችን ቅን በአቅም ይመልሳል፣ `local_wake` ወደ ይህ ስርክ የሚያመለክት ማፈነያ ስርጭት ይመልሳል። mock ታዋቂ ነጠብጣብ ጭረት አይሰጥም፡ አካባቢ እና ፋይል ሁኔታ የጊዜ ባለቤት ነጠብጣብ ነው፣ ከሁለት ስርጭቶች መካከል ተግባሮችን ማጠናቅቅ የሚችል ውጫዊ ምንጭ የለም፤ ነጠብጣብ ማፈነያ `unpark` ጊዜ ባለቤት ነጠብጣብ ብቻ ያካሂዳል፣ ታዋቂ ማስተዋወቂያ ለማድረግ ታዋቂ ጭረት ያስፈልጋል። ታዋቂ መቆየት ወጥን ይሰነብናል እና Miri ማረጋገጫ ይከሸጣል፣ ስለዚህ ጠብቅ ትርጉም ጠቀሚያ ተግባራትን በመፈትሻ መጨረስ እና እንደገና ማስፈልጋት ያስፈልጋል፣ ከክፍል `submit_wait` መቆየት ትርጉም ጋር በጣም አይመሳሰልም።
- በተመሳሳይም `NetDriver`፣ `TcpDriver`፣ `UdpDriver`፣ `UdsDriver`፣ `SendFileDriver` እና `FsDriver`ን ይተገብራል፣ የፋይል እና የሶኬት ጥያቄዎችን ወደ አንድ በበረራ ላይ ዝርዝር ይሰልፋል።

### የካዎስ ውቅር እና ቆጠራ

`ChaosCfg` የብልሽት መጠኖችን ይገልጻል፤ የመቶኛ መስኮች በ`with_*` ዘዴዎች ሲቀናበሩ ወደ 100 ይቆራረጣሉ።

- `seed`፡ ሊደገም የሚችል የዘፈቀደ ፍሰት ዘር።
- `reorder_pct`፡ ማጠናቀቂያዎች የሚዘበራረቁበት መቶኛ።
- `short_io_pct`፡ ማስተላለፎች የሚቆረጡበት መቶኛ።
- `short_max_len`፡ የአጭር ማስተላለፍ ከፍተኛ ባይት ብዛት።
- `enobufs_pct`፡ የተያዘ ቋት የመመደብ ውድቀት መቶኛ።
- `zc_notif_delay_max`፦ ከዜሮ-ኮፒ ማሳወቂያ በፊት የሚፈቀደው ከፍተኛ የዘግይታ ምት ብዛት፤ ዓይነቱ ዜሮ እንዳይሆን ይረጋገጣል።
- `stale_cqe_pct`፡ የዘገዩ ማጠናቀቂያዎችን የመተው መቶኛ።
- `reclaim_every_tick`፡ በየስንት ቲክ አንድ ጊዜ ባዶ ገጾች ይመለሳሉ፤ ዜሮ ማለት ጠፍቷል ማለት ነው።
- `new`፡ ፀጥታ ያለው ውቅር፣ ብልሽት አይወጭም፤ `Default` ከ`new(0)` ጋር እኩል ነው።
- `stress`፡ ከፍተኛ ጥንካሬ ውቅር፣ መዘበራረቅ 40%፣ አጭር ማስተላለፍ 35%፣ የአጭር ማስተላለፍ ጣሪያ 64 ባይት፣ ማሟጠጥ 15%፣ የማሳወቂያ መዘግየት 3 ቲክ፣ የዘገየ 30%፣ በየ16 ቲክ መመለስ።
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`፡ ተዛማጁን መስክ አንድ በአንድ ይሽራሉ።

`ChaosStat` ቁጥሮችን ይይዛል፡ `submit_cnt` የአቅርቦት ብዛት፣ `complete_cnt` የጨረሻ ብዛት፣ `reorder_cnt` የጥገና ብዛት፣ `short_io_cnt` የአጭር ማስተላለፊያ ብዛት፣ `enobufs_cnt` የቅብሎት ብዛት (የሳጥን ቅብሎት እና የተገባ ቅብሎት ሁለቱም ይቆጠራሉ)፣ `zc_more_cnt` `MORE` ያላቀቀ የመጀመሪያ ጨረሻ ብዛት፣ `zc_notif_cnt` የማዋቀሪያ ጨረሻ ብዛት፣ `cancel_cnt` በመንገድ ላይ ያሉ ጉዳዮች የፈረጉ ብዛት፣ `orphan_drop_cnt` የተፈረጉ የባዶ አሰሪያ ብዛት (በጨረሻ ጊዜ የተፈረጉ የባዶ አሰሪያዎች እና በማንኛውም ነጠብጣብ ማፈላ ጊዜ የተፈረጉ ያልተመላለሱ ስርጭት ነጥቦች ሁሉም ይቆጠራሉ)፣ `stale_cqe_injected_cnt` የተገቡ የተሸጋገሩ ጨረሻ ብዛት፣ `stale_cqe_ignored_cnt` የተፈረጉ የተሸጋገሩ ጨረሻ ብዛት፣ `reclaim_page_cnt` የተመለሰ ገጽ ብዛት።

`is_enobufs` ገጢያው የተገባ ቅብሎት መሆኑን ይወስናል፡ በ `OutOfMemory` ይፍለግል፣ እና የሥርዓት ኮዱ ከተገባ ምልክታ `105` ጋር ይሳመናል። የገጢያ ዋጋ ዜሮ ማስገባሽ ነው፣ የሳጥን ቅብሎት እና የተገባ ቅብሎት ተመሳሳይ ገጢያ ይመልሳሉ።

### ቶፖሎጂ

`MockTopo` 2 የNUMA ኖዶችን ያስመስላል፣ እያንዳንዱ ኖድ 2 የአፈጻጸም ኮሮች እና 2 የብቃት ኮሮች አሉት፣ እያንዳንዱ የአፈጻጸም ኮር 2 የሃይፐርትሬዲንግ ወንድሞች አሉት፣ በአጠቃላይ 12 ሎጂካል ፕሮሰሰሮች።

- `new` / `with_cpu_li` / `Default`፡ ነባሪውን አቀማመጥ ይገነባል፣ ወይም በጠሪው ከተሰጠው የፕሮሰሰሮች ዝርዝር መሰረት ይገነባል።
- `reset_pin`፡ የአሁኑ ክር የኮር ማሰሪያ መዝገቦችን ያጸዳል።
- `Topology`፡ `probe` ቋሚውን አቀማመጥ ይመልሳል፣ `allowed_cpu_li` የፕሮሰሰሮች ዝርዝር ይሰጣል፣ `pin_current` የአሁኑን ፕሮሰሰር ይመዘግባል፣ `pin_verify` መዝገቡን ያረጋግጣል።

### መቀስቀስ

`MockWake` በክሮች መካከል የሚደረግ የመቀስቀስ ሃንድል ነው፣ `RemoteWake`ን ይተገብራል።

- `wake` / `wake_from_core`፡ በባለቤት ክር ላይ ቆጣሪውን ይጨምራሉ፣ `wake_from_core` ተጨማሪም የመነሻ ኮርን ይመዘግባል፤ በሌላ ክር ላይ ሁለቱም `Thread::unpark` ብቻ ይጠራሉ፣ የምዝገባ ሠንጠረዡን አይለውጡም።
- ድራይቨሩ ከተወደመ በኋላ የሚደርሱ መቀስቀሶች የምዝገባ ግብዓቶችን አይገነቡም፣ በክር አካባቢ ያለው የምዝገባ ሠንጠረዥ አይቀርም።
- `MockDriver::take_wake_record` ቆጣሪውን እና የመጨረሻውን የመነሻ ኮር ያነባል እና ወደ ዜሮ ያስተካክላል፤ `take_wake_cnt` ቆጣሪውን ብቻ ይመልሳል፣ እንዲሁም ያንን መዝገብ ወደ ዜሮ ያስተካክላል።

### ሰዓት

`MockClock` የአሠራሽ ስርዓት ሰዓትን የማያነብ ሞኖቶኒክ ሰዓት ነው።

- `new`፡ በዜሮ ቅጽበት ላይ ይቆማል።
- `now_ns` / `tick_cnt`፡ የአሁኑ ናኖሰከንድ ብዛት እና የተፈጸሙት ደረጃዎች ብዛት።
- `advance` / `advance_ns`፡ በጊዜ ክፍተት ወይም በናኖሰከንድ ብዛት ያራምዳሉ፣ በሳቹሬሽን ይደማሩ።
- `step_tick`፡ የተሰጠውን የናኖሰከንድ ብዛት ያራምዳል እና የደረጃ ቆጣሪውን በአንድ ይጨምራል።
- `Clock::now_ns`፡ ከመጀመሪያው ዘዴ ጋር ተመሳሳይ ስም አለው፣ ወደ ተመሳሳዩ ንባብ ይተላለፋል።

### የፋይል ሲስተም

`MockFs` ከ`FsDriver` ጀርባ ያለ ንጹህ በማህደረ ትውስታ የተተገበረ ነው፡ ስር ዳይሬክተሪው `/` ነው፣ መንገዶች በ`/` እና `\` ይከፋፈላሉ እና `.` እና `..` ይጠፋሉ፣ እያንዳንዱ የተከፈተ ፋይል ከአንድ ሃንድል ጋር ይዛመዳል፣ የዳይሬክተሪ ዝርዝር በስም ይደረደራል። `MockFile` ቁጥር ያለው ሃንድል ነው፣ `Debug`ን ይተገብራል።

- በክፈት ጊዜ `direct`፣ `create`፣ `create_new` እና `truncate` ይመርቃሉ፤ የረገጫ መንገድ ዳይሬክቶሪ መሆን አለበት፤ ወሰን የተረጫ ፍጠራ ከጠፋ ስም (ያልተጣበቀ ሲሚቦሊክ ሊንክ ጨምሮ) ጋር ቢገናኝ `AlreadyExists` ይመልሳል፣ የመጨረሻ ክፍል ሊንክን አይከተልም።
- በተጨማሪ ለመጻጻፍ ሁኔታ ሲከፈት ጽሕፈት መብት ወዲያውኑ ይሰጣል፤ መጻጻፍ ሁልጊዜ የፋይል መጨረሻ ላይ ይወርዳል፤ አዲስ ፋይል ሲፈጠር የተደውሉትን ጽሕፈት ምልክቶች ይጠቀማል፣ የማድረቅ umask አይተገባም፣ እንደገና መክፈት የነበሩ መብቶችን አይቀይርም።
- የፊት/የጽሕፈት መብቶች በክፈታ ጊዜ ሁነታ መሰረት ይረጋገጛሉ፤ በተጨማሪ መጻጻፍ የፋይል መጨረሻ ላይ ይወርዳል፤ ባዶ ያልሆነ መጻጻፍ ፋይሉን በአጣዳፊ ይጨምራል፤ ባዶ መጻጻፍ ዜሮ ይመልሳል፣ ርዝመትና ጊዜ ማርኬት አይቀየርም፤ `file_alloc` አቅምን ብቻ ይያዛል፤ `file_set_len` ርዝመትን ያስተካክላል፤ ከአድራሻ ክፍተት ያለፈ ርዝመት ይውዳል፣ የያዝ ሽግግር ማንኩቺ አልቦ ይመልሳል።
- የተመዘገቡ ግብራዊ ሹገሎች በመዝገብ ጊዜ ያነበሩትን ሁነታና የinode ተጠቃሚነት ይጠብቃሉ፤ ለአንድ ጊዜ ብቻ ሊወሰድ ይችላል፣ ከውሰድ በኋላ መዝጋት የመጀመሪያውን ማውጫ ይለቀቃል።
- የዳይሬክተሪ ሥራዎች መፍጠር፣ በሪከርሲቭ መፍጠር፣ ፋይል መሰረዝ፣ ባዶ ዳይሬክተሪ መሰረዝ፣ መልሶ መሰየም፣ ዳይሬክተሪ ማመሳሰል እና መዘርዘርን ይሸፍናሉ፤ ስር ዳይሬክተሪው ሊሰረዝ ወይም ሊሰየም አይችልም፣ መልሶ መሰየም ዳይሬክተሪን ወደ ራሱ ንዑስ ዛፍ ውስጥ ማንቀሳቀስ አይችልም።
- መንገዱ ትክክለኛ UTF-8 ካልሆነ፣ ክልሉ የአድራሻ ቦታውን ካለጠፋ፣ ዳይሬክተሪው ባዶ ካልሆነ እና ሌሎች ሁኔታዎች ወደሚዛመዱት `io::ErrorKind` ይቀየራሉ።

`FsDriver` አባል አይነት `File` `MockFile` ነው፣ ዘዴዎች `file_open`፣ `file_read_at`፣ `file_write_at`፣ `file_sync`፣ `file_set_len`፣ `file_alloc`፣ `file_advise`፣ `file_stat`፣ `file_close`፣ እንዲሁም `fs_stat`፣ `fs_mkdir`፣ `fs_mkdir_all`፣ `fs_unlink`፣ `fs_rmdir`፣ `fs_rename`፣ `fs_sync_dir`፣ `fs_read_dir` ያጠቃል።

`SendFileDriver` የ`send_file_raw` ዘዴ ከሲሙሌትድ ፋይል የተሰጠውን ክልል አንብቦ ወደ ጅረት መጨረሻ ነጥብ ይጽፋል፣ ትክክለኛውን የባይት ብዛት ይመልሳል።

### የቋት ገንዳ እና ሶኬት

`MockBufPool` በ`NetDriver::buf_pool_new` ይፈጠራል፣ ቋሚ ብዛት ያላቸውን በዜሮ የተጀመሩ ብሎኮች ያስቀምጣል።

- `total_cap` / `buf_len` / `free_cnt`፡ አጠቃላይ የብሎክ ብዛት፣ የእያንዳንዱ ብሎክ ባይት ብዛት እና አሁን ያለው ነፃ ብዛት።
- የቅቤት መቅረጽ `ENOBUFS` ይገልጻል፣ የተገባ ቅብሎትም ተመሳሳይ ገጢያ ይደርሳል፤ `buf_acquire` እና ሁሉም የተመላለሰ ተቀባይ መንገዶች ተመሳሳይ የተገባ ቁጥር ይያዛሉ፣ ስለዚህ UDP የተመላለሰ ተቀባይ የሳጥን ቅብሎት በmock ውስጥ እንዲገኝ ስለሚችል ተመሳሳይ ነው።
- `MockManagedBuf` የተከራየ ብሎክ ነው፡ `as_slice` የተጀመረውን ቅድመ ክፍል ይሰጣል፣ `cap` የሙሉ ብሎኩን አቅም ይሰጣል፣ `Deref`፣ `AsRef`፣ `Debug`፣ `IoBuf`፣ `IoBufMut` እና `SetLen`ን ይተገብራል፤ በመጥፋት ጊዜ ብሎኩን ወደ ገንዳው ይመልሳል።

`MockSock` በገንታ ላይ የተመዝገበ ሶኬት ስርጭት ነው። `MockUnboundSock` ገንታው ይክፈታል ግን እስከ አሁን ድረስ ወደ ክፍል ሞገድ ውጤታማ አልተሰጠም ስርጭት ነው፤ `sock_adopt` ገንታውን ከጊዜ ባለቤት ነጠብጣብ ጋር ይፃፃላል፣ ውጫዊ ስርጭት `Unsupported` ይገልጻል፤ ተቀባይነት አለው ግን ያልተመላለሰ ስርጭት በዚህ ነጠብጣብ ወይም በሌላ ነጠብጣብ ሲፈራግ፣ የስርጭት ነጥብ ቁጥር ወደ ገንታው ተጋላጭ ማስተላለፊያ መንገድ ይጻፍ፣ ገንታው በቀጣዩ ስርጭት ይፈራግ፣ ከ `UnboundSock` `Send` እና ርዝማኔ ባለቤትነት ውርርድ ጋር ይስማማል።

`NetDriver` ዘዴዎቹ `sock_open`፣ `sock_adopt`፣ `sock_from_std_tcp`፣ `sock_from_std_udp`፣ `buf_pool_new` እና `sock_close` ናቸው፤ ከስታንዳርድ ላይብረሪ ሶኬቶች የሚረከቡት ሁለቱ ዘዴዎች `Unsupported` ይመልሳሉ።

`TcpDriver` የ`tcp_bind`፣ `tcp_listen`፣ `tcp_local_addr`፣ `tcp_peer_addr`፣ `tcp_set_nodelay`፣ `tcp_accept_unbound`፣ `tcp_connect`፣ `tcp_connect_with`፣ `tcp_recv`፣ `tcp_recv_managed`፣ `tcp_recv_vec`፣ `tcp_send`፣ `tcp_send_zc`፣ `tcp_send_vec` እና `tcp_shutdown`ን ያጣጥማል፤ `tcp_connect_with` በመጀመሪያ ግንኙነቱን ይፈጽማል ከዚያ ማስገኛ ቦታ ይላካል። በአጠቃላይ ስማት የተቀበሉ ግንኙነቶች ከደውሏ ግብዝ ጎታ ግንብ ተነስቶ ይሆናል፣ ጊዜያዊ ፖርቶች ሲያልቁ ማከል `AddrInUse` ይገልጻል። ከፊት `listen` ስልጠን ሳይደረግ በትክክል ሁነታ ላይ `accept` መስራት `InvalidInput` በማጠናቀቅ ይጠናል።

`UdpDriver` የ`udp_bind`፣ `udp_connect`፣ `udp_local_addr`፣ `set_gro`፣ `gso_max_seg`፣ `set_tos_ecn`፣ `set_ttl`፣ `dont_frag_ok`፣ `udp_recv_from`፣ `udp_recv_connected`፣ `udp_recv_meta_from`፣ `udp_recv_batch`፣ `udp_send_to`፣ `udp_send_connected`፣ `udp_send_batch` እና `udp_send_gso`ን ይሸፍናል፤ እንዲሁም ያለመጠበቅ የሚሠሩት `try_recv_from`፣ `try_recv_connected`፣ `try_send_to`፣ `try_send_connected`፣ `try_recv_batch`፣ `try_send_batch` እና `try_send_gso` አሉ። `udp_recv_meta_from` እና የቡድን መንገድ ሪፖርቶች ተመሳሳይ የመታወቂያ መረጃን ይሰጣሉ፦ `len` ከቅበላ ቡፈር አቅም አይበልጥም፣ `truncated` ዳታግራሙ ተቆርጦ እንደሆነ ያመለክታል፣ የክፍል መጠኖች እና ECN ቢቶችም እንደቀሩ ይጠበቃሉ። መነሻው `udp_recv_managed_from` በ`buf_acquire` ብሎክ ይወስዳል፤ ከሌሎች በማስተዳደር የሚወሰዱ ብሎኮች ጋር ሲያልቁ ማስገቢያ ይኖራል። መነሻው የክፍል ጭነት 1472 ባይቶች ሲሆን፣ የዳታግራም ጊዜያዊ የፖርት ቁጥሮች ከ50000 ጀምረው ይሰጣሉ፤ ሲያልቁ በመያያዝ ላይ `AddrInUse` ይገለጻል።

`UdsDriver` `uds_bind`፣ `uds_listen`፣ `uds_accept_unbound`፣ `uds_connect`፣ `uds_recv`፣ `uds_send` እና `uds_shutdown`ን ይሸፍናል፤ የመንገድ ማዳመጫ ሠንጠረዡ አንድ ዓይነት መንገድ አንድ ጊዜ ብቻ እንዲታሰር ያረጋግጣል፣ የአካባቢ አድራሻ ያልተወሰነ አድራሻ ሆኖ ይወከላል።

### የኮሳስ-ምሳሌ ማራዘብ

- `ExtChaosCfg` እና `ExtChaosStat`፦ በቀጥላ የመጋገሪያ-ግንኙነት-ጭማሪ (`watch_overflow_pct`)፣ ቅጥር-ተቃጣቢነት (`watch_reorder_pct`)፣ የባት-ቆጣሪ ተቃጣቢነት (`lock_conflict_pct`)፣ የUDS ግንኙነት-ክፍሊያ ሻፋ (`handle_quota_cap`) እና የመቆጣጠሪያ መልዕክት ምብር (`cmsg_trunc_pct`)ን ያስገባሉ።
- የሚሸፍን ንግግር፦ `WatchDriver`፣ `MountWatchDriver`፣ `FsExtDriver` (inode፣ የቋሚ-ገጽ፣ የመለወጥ-ገጽ፣ ክልል-ቆጣሪ፣ ጊዜ-ድረ-ቅጽ እና ቬክተር-ነጥብ-ማጣቀስ)፣ `FsBulkDirDriver`፣ `NetExtDriver`፣ `UdsHandlePassDriver`፣ `ShmDriver`፣ `ProcSpawnDriver` እና `TtyDriver`፣ ሁሉም ነጻ-ወጣ-ነጻ-ማዘዣ-ዘግይነት ጠብቆ Miri ጠቃቹ ፈተናን ይስማማሉ።
- ተዛማጅ ሃንድሎች፦ `MockDirWatch`፣ `MockMountWatch`፣ `MockShm`፣ `MockSignal`፣ `MockRawGuard`፤ `MockDriver::proc_record` የዚህን pid የሚወክል `MockSpawnRecord` ይመልሳል፤ ይህም ፕሮግራሙን፣ መለኪያዎቹን፣ አካባቢውን፣ የሥራ መሐልን፣ የተወራረዱ ሃንድሎችን፣ የተላኩ ምልክቶችን እና የተሰቀሉ ሁኔታዎችን ይመዘግባል።

## ፍጥነት ማስተጋገጫ ዝርዝር

${ ./bench/detail.md }
