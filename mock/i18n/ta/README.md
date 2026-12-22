# hio_mock

hio-வின் தீர்மானிக்கக்கூடிய chaos பின்முனை, ஒற்றை-கோர் event loop-க்கு மீள்செயல்படுத்தக்கூடிய fault injection, தூய in-memory filesystem மற்றும் network, மேலும் manual-ஆக நகர்த்தப்படும் clock ஆகியவற்றை வழங்குகிறது. இது completion-type operations-இன் submit, complete, cancel, reclaim ஆகியவற்றை ஒரே test loop-ல் இணைக்கிறது; zero-copy, buffer rental, page reclaim ஆகிய பாதைகளை உண்மையான kernel இல்லாமல் மீண்டும் மீண்டும் verify செய்ய இது அனுமதிக்கிறது.

## செயல்திறன் மதிப்பீடு

${ ./bench.md }

## முக்கியமான சிறப்புகள்

- ஒற்றை-கருவி பிழை செலுத்துதல்: அனைத்து செயல்களும் ஒரே கர்ணத்தின் இயக்கியில் வரிசைபடுத்தப்படுகின்றன; விதை அடிப்படையில் ஒழுங்கு-செய்யாத முடிவுகள், குறுகிய பரிமாற்றங்கள், மேலாளர்-குவிப்பு நிரப்பமின்மை, தாமதமான முடிவுகள் செலுத்தப்படுகின்றன.
- பக்க-பிரிவு பள்ள அட்டவணை: `PagedSlab` 4KB பக்கத்தில் 64 இயங்கு-பள்ளங்களை உள்ளடக்கி; முழுமையாக காலியான பக்கங்கள் அடுக்குத்தொகை-சராசரி-கண்ணி (EWMA) அடிப்படையில் சுழி-மீட்பு அல்லது கைமுறை மீட்பு நிகழும்போது விடுவிக்கப்படுகின்றன; மீட்பு `gen_floor` ஐ உயர்த்தி, தாமதமான முடிவுகள் மீள்பயன்படுத்தப்பட்ட பள்ளத்தை எட்டாது.
- இரு-நிலை zero-copy: `tcp_send_zc` முதலில் `MORE` கொண்ட completion-ஐ பெறுகிறது, buffer இன்னும் kernel-இல் உள்ளது; பின்னர் `NOTIF` தான் task-ஐ wake செய்து அதே block-ஐ திருப்பித் தருகிறது. task தள்ளுபடி செய்யப்படும்போது, `hio_slab::RawGuard` token ownership-ஐ slot-இல் வைத்திருக்கிறது; notification வந்தால் மட்டுமே release செய்யப்படுகிறது.
- Capability alignment: `cap()` உண்மையான implementation-இன் capabilities மட்டுமே அறிவிக்கிறது; in-memory network-இல் kernel TLS descriptor இல்லை, எனவே `ktls` false.
- முழு நினைவகப் பின்னணி: `MockFs` கோப்புறை மரத்தையும் கோப்பு உள்ளடக்கங்களையும் சேமிக்கிறது; `MockNet` பைட்டு வளையத்தைக் கொண்டு ஸ்ட்ரீம் முனைகளை இணைக்கிறது. தரவுச் செய்திகள் தொகுதியாக அனுப்புதல்/பெறுதல், பிரித்து வெளியேற்றுதல், இணைக்கப்பட்ட நிலையில் அனுப்புதல்/பெறுதல் (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL மற்றும் வெளிப்படையான கூட்ட நெரிசல் அறிவிப்பு பிட்களை ஆதரிக்கின்றன.
- நினைவு-நிலை சிக்னல் செலுத்தல்: `SignalState` ஸ்லாட் இலவசப் பட்டியல் மூலம் `MockSignal` கண்காணிப்பை பராமரிக்கிறது; `inject_signal` மற்றும் `inject_signal_err` சிக்னல் பிட்மேப் அடிப்படையில் லாட்ச் செய்தல் மற்றும் தவறுகளைச் செயல்படுத்துகின்றன; தொடர் `await` களுக்கிடையே நிகழ்வு இழப்பு இல்லை; அமைப்பு அழைப்புகளும் அணு நேரடியுமே தேவையில்லை.
- கைமுறை கடிகாரம்: `MockClock` இயக்க-அமைப்பு நேரத்தைப் படிக்காது, சோதனை வளையம் படிவாரி நகர்த்துகிறது; இயக்கி ஒவ்வொரு படியும் நிலையான ஒரு மில்லிவினாடி நகர்கிறது.
- விதை மீள்வோக்கம்: ஒரே `ChaosCfg` விதை ஒரே பிழை-வரிசையை உருவாக்கும்; எண்ணிக்கைகள் மற்றும் பள்ள-பக்க மாற்றங்கள் முன்னோக்கியாக ஒப்பிட முடியும்.

## கோப்பு அமைப்பு

| கோப்பு                   | உள்ளடக்கம்                                                                                     |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | தொகுதி ஏற்றுமதி, பொதுமை இடைமுகங்கள் அனைத்தும் தொகுதி வேருடைய உள்ளீடுகள்.                       |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` மற்றும் random stream.                              |
| `src/clock.rs`           | `MockClock` மற்றும் ஒவ்வொரு மில்லிவினாடிக்கு நானோ வினாடி மாறிலி.                               |
| `src/wake.rs`            | `MockWake`, கர்ண-உள்ளூர் எழுப்புதல் பதிவு மற்றும் இயக்க எண்.                                   |
| `src/signal.rs`          | `SignalState`, `MockSignal` மற்றும் சிக்னல் ஸ்லாட் இலவசப் பட்டியல்.                                |
| `src/topo.rs`            | `MockTopo` மற்றும் நிலையான 12 கருவி அமைப்பு.                                                   |
| `src/fs/`                | `MockFs` முழு நினைவகக் கோப்புறை மரம் மற்றும் `MockFile` கையாள்கள்.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` மற்றும் `FsBulkDirDriver` இன் நினைவகச் செயலாக்கங்கள்.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` மற்றும் `MockUnboundSock`.              |
| `src/net_ext.rs`         | `NetExtDriver` இன் டிணிக், முன்சோதனை மற்றும் பகுப்பு டேட்டாகிராம்கள்.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`、`ShmDriver` மற்றும் `TtyDriver` உருவகப்படுத்தல்கள்; மேலும் `MockSpawnRecord` / `MockShm` / `MockRawGuard` உண்டு. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`、`WatchDriver` மற்றும் `UdsHandlePassDriver` உருவகப்படுத்தல்கள். |
| `src/ext.rs`             | `ExtChaosCfg`、`ExtChaosStat` மற்றும் விரிவாக்க பிழை உட்செலுத்தல் எண்ணிகள்.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, operation queue மற்றும் பல்வேறு async tasks.                        |
| `examples/mock_chaos.rs` | முழுமையான விளக்கம்: வடிவம், சுழி-நகர்வு, ரத்து, கோப்பு, வாடகை-குவிப்பு, பக்க மீட்பு, கடிகாரம். |

## பயன்பாடு மற்றும் இடைமுகம்

```rust
//! single-thread-இல் deterministic chaos பின்முனையை drive செய்கிறது: mock topology-ஐ probe செய்கிறது, two-phase zero-copy send பயன்படுத்துகிறது,
//! kernel இன்னும் buffer-ஐ hold செய்து கொண்டிருக்கும்போது future-ஐ cancel செய்கிறது, mock file-ஐ mock socket-க்கு stream செய்கிறது,
//! managed receive buffer-ஐ lease செய்து 4KB slot page-ஐ shrink செய்கிறது.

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

/// Reproducible fault stream-இன் seed.
const SEED: u64 = 0x5eed_cafe;
/// Zero-copy demo-இன் payload.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Mock file-க்கு write செய்யப்படும் payload.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Managed receive-க்கு send செய்யப்படும் payload.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// ஒரு mock millisecond-இன் nanoseconds.
const NS_PER_MS: u64 = 1_000_000;
/// Page shrink demo-இல் commit செய்யப்படும் slot count, இரண்டு 4KB pages-ஐ விட அதிகம்.
const BURST_CNT: usize = 130;

/// loop step-இன் இடையே `fut`-ஐ poll செய்கிறது, முடிவரை.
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

/// 12 CPU, 2 nodes topology மற்றும் ஒரு core placement-ஐ print செய்கிறது.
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

/// Two-phase zero-copy send-ஐ execute செய்து அதே buffer block-ஐ திருப்பித் தருகிறது.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Phase 1: kernel `MORE`-ஐ submit செய்து buffer-ஐ hold செய்கிறது.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Phase 2: `NOTIF` future-ஐ wake செய்து அதே buffer block-ஐ திருப்பித் தருகிறது.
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

/// Kernel இன்னும் buffer-ஐ hold செய்து கொண்டிருக்கும்போது zero-copy future-ஐ drop செய்கிறது.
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

  // future இல்லை, ஆனால் slot இன்னும் buffer-ஐ hold செய்கிறது.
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

/// Mock file-க்கு write, space reserve, அதை mock socket-க்கு stream செய்கிறது.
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

/// Managed receive buffer-ஐ lease செய்து injected exhaustion-ஐ tolerate செய்கிறது.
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

/// சில slot pages-ஐ fill செய்து, idle page-ஐ allocator-க்கு திருப்பித் தருகிறது.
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
  // Reclaim page-இன் late completion வந்து drop செய்யப்படும் வரை காத்திருக்கிறது.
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

/// இரண்டு clock-களை read செய்து driver time-ஐ manually advance செய்கிறது.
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

/// Chaos engine குவிக்கின்ற counters-ஐ print செய்கிறது.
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

முழுமையான இயக்கக்கூடிய விளக்கக்காட்சிக்கு [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) காண்க.

## இடைமுகம்

### இயக்கி மற்றும் தளம்

`MockPlatform` `Platform` ஐ செயல்படுத்துகிறது: `probe_topo` `MockTopo` ஐ திருப்பித் தரும், `new_driver` இயக்கி மற்றும் எழுப்புதல் கைப்படியைத் திருப்பித் தரும்; தொடர்புடைய வகைகள் `Topo`, `Wake` மற்றும் `Driver` முறையே `MockTopo`, `MockWake` மற்றும் `MockDriver` ஆகும்.

`MockDriver` முழு சோதனை வளையத்தின் நிலையை வைத்திருக்கிறது; இதை அதை உருவாக்கிய கர்ணத்தில் மட்டுமே பயன்படுத்த முடியும்.

- `new` / `with_chaos`-இல் `DriverCfg` அடிப்படையில் அமைதியான டிரைவரை உருவாக்குகிறார் அல்லது வெளிப்படையான கேயோஸ் அமைப்பைச் சேர்க்கிறார்; இரண்டும் `Rc<Self>` மற்றும் `MockWake`-ஐத் திருப்பித் தருகின்றன. செல்லாத `DriverCfg` அமைப்பு, எந்த டிரைவர் நிலையும் பதிவுசெய்யப்படுவதற்கு முன் `InvalidInput` மூலம் நிராகரிக்கப்படும்.
- `tick`: இடைநிறுத்தப்பட்ட வரிசையை இயங்கு-பட்டியலில் செலுத்தி ஒரு படியை நகர்த்த, இந்தப் படியில் முடிவடையும் செயல் எண்ணிக்கையைத் திருப்பித் தரும்.
- `advance_clock` / `now_ns`: கைமுறையாக நகர்த்த அல்லது மாதிரி நேரத்தைப் படிக்க.
- `chaos_stat`: எண்ணிக்கைகள் நகல்களைப் பெற.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: இயங்கு பள்ள எண்ணிக்கை, 4KB பக்க எண்ணிக்கை, ஊர்வளக் கீழ்க்கோடு, பரிமாண மீட்ட பக்க எண்ணிக்கை.
- `raw_wait_slot_cnt`: மூல தயார்நிலை காத்திருப்பு ஸ்லாட் எண்ணிக்கை; பூஜ்யமாக இருந்தால் எந்த ஸ்லாட் கசிவும் இல்லை என்பதைக் குறிக்கிறது.
- `tcp_pair` / `uds_pair`: இணைக்கப்பட்ட புள்ளி-முனை இரட்டையை உருவாக்க.
- `set_direct_io`: buffered-இல்லாத open-ஐ ஏற்க வேண்டுமா என்பதை தேர்வு செய்கிறது.
- `take_wake_cnt` / `take_wake_record`: உள்ளூர் எழுப்புதல் பதிவுகளைப் படித்துப் பூஜ்ஜியம்; பின்னி மீதமுள்ள சமீபகால சொந்த-கர்ணத்தில் `wake_from_core` வழியாக பதிவு செய்த வரும் கருவியையும் திருப்பித் தரும்.
- `Clock` ஐ செயல்படுத்துகிறது: `now_ns` மாதிரி கடிகாரத்திற்கு முன்னோக்கிச் செலுத்துகிறது.
- `IoDriver` implement செய்கிறது: `flush_submit` staged queue-ஐ move செய்கிறது, `submit_wait` ஒரு virtual step மட்டுமே advance செய்து `timeout`-ஐ ignore செய்கிறது, `reclaim_idle` idle pages-ஐ உடனடியாக reclaim செய்கிறது, `local_wake` இந்த loop-ஐக் குறிக்கும் wake handle-ஐ return செய்கிறது. mock உண்மையான thread-ஐ park செய்வதில்லை: network மற்றும் file state-கள் owner thread-உடையவை; இரண்டு steps இடையே operations-ஐ complete செய்யக்கூடிய external source இல்லை; remote wake owner thread-ஐ `unpark` செய்வதோடே முடிகிறது, observe செய்ய உண்மையாக park செய்தால்தான் முடியும். உண்மையான blocking determinism-ஐ சிதைத்து Miri check செய்ய முடியாமல் வைத்திருக்கும்; எனவே wait semantics caller poll செய்து மீண்டும் advance செய்ய வேண்டும், kernel `submit_wait`-இன் blocking semantics-ஆக கருதக்கூடாது.
- அதே சமயம் `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` மற்றும் `FsDriver` ஐ செயல்படுத்துகிறது, கோப்பு மற்றும் சாக்கெட் கோரிக்கைகளை ஒரே இயங்கு-பட்டியலில் வரிசைப்படுத்துகிறது.

### விலகல் அமைப்பு மற்றும் எண்ணிக்கைகள்

`ChaosCfg` பிழை விகிதத்தை விவரிக்கிறது; சதவீத புலங்கள் `with_*` முறைகள் மூலம் அமைக்கப்படும்போது 100 வரை கிள்ளப்படுகின்றன.

- `seed`: மீள்வோக்க விரும்பி-வளையத்தின் விதை.
- `reorder_pct`: முடிவு ஒழுங்கு-செய்யாமை சதவீதம்.
- `short_io_pct`: பரிமாற்றம் சுருக்கப்படும் சதவீதம்.
- `short_max_len`: குறுகிய பரிமாற்றத்தின் அதிகபட்ச துண்மி எண்ணிக்கை.
- `enobufs_pct`: மேலாளர்-குவிப்பு ஒதுக்கல் தோல்வி சதவீதம்.
- `zc_notif_delay_max`: பூஜ்ஜிய-நகர்வு அறிவிப்புக்கு முன் அதிகபட்ச தாமத டிக்க்களின் எண்ணிக்கை; வகையால் பூஜ்ஜியமற்றது உறுதிக்கப்பட்டது.
- `stale_cqe_pct`: தாமதமான முடிவுகள் விடப்படும் சதவீதம்.
- `reclaim_every_tick`: ஒவ்வொரு சில படிகளில் ஒரு முறை மூடப்பட்ட பக்கங்களை மீட்க; பூஜ்ஜியம் என்பது இயக்கமற்றது.
- `new`: அமைதி அமைப்பு, பிழைகள் செலுத்தாது; `Default` என்பது `new(0)` க்குச் சமம்.
- `stress`: உயர்-மறுதாக்கம் அமைப்பு, ஒழுங்கு-செய்யாமை 40%, குறுகிய பரிமாற்றம் 35%, குறுகிய-பரிமாற்ற வரம்பு 64 துண்மி, நிரப்பமின்மை 15%, அறிவிப்பு தாமதம் 3 படிகள், தாமதம் 30%, 16 படிகளில் ஒரு முறை மீட்பு.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ஒவ்வொரு புலத்தையும் தனித்தனியாக மேலும் எழுத.

`ChaosStat` counters-ஐ சேமிக்கிறது: `submit_cnt` submit count, `complete_cnt` complete count, `reorder_cnt` out-of-order count, `short_io_cnt` short transfer count, `enobufs_cnt` exhaustion count (pool exhaustion மற்றும் injected exhaustion இரண்டும் include), `zc_more_cnt` `MORE` கொண்ட initial completion count, `zc_notif_cnt` notification completion count, `cancel_cnt` in-flight tasks drop count, `orphan_drop_cnt` freed orphan slot count (completion-இல் freed orphan slots மற்றும் எந்த thread destructor-இலும் freed unadopted endpoints இரண்டும் include), `stale_cqe_injected_cnt` injected late completion count, `stale_cqe_ignored_cnt` dropped late completion count, `reclaim_page_cnt` reclaimed page count.

`is_enobufs` injected exhaustion ஆகையா என்பதை ஆராய்கிறது: `OutOfMemory` ஆக classify செய்யப்பட்டு, system code injected marker `105`-க்கு சமம். Error value zero-allocation; pool exhaustion மற்றும் injected exhaustion ஒரே error-ஐ return செய்கிறது.

### வடிவம்

`MockTopo` 2 ஒருங்கமைவு-அற்ற நினைவடிவு அணுக்களை மாதிரி காட்டுகிறது; ஒவ்வொரு அணுவும் 2 செயல்பாட்டு கருவிகள் மற்றும் 2 ஆற்றல்-செயல்பாட்டு கருவிகளைக் கொண்டு, ஒவ்வொரு செயல்பாட்டு கருவியும் 2 மேல்நூல் சகோதரர்களைக் கொண்டு, மொத்தம் 12 செயல்பாட்டு கருவிகள்.

- `new` / `with_cpu_li` / `Default`: இயல்பு அமைப்பை உருவாக்கு, அல்லது அழைப்பாளர் தரும் கருவி பட்டியலின் படி உருவாக்கு.
- `reset_pin`: தற்போதைய கர்ணத்தின் கருவி-பிணைப்பு பதிவை அழி.
- `Topology`: `probe` நிலையான அமைப்பைத் திருப்பித் தரும், `allowed_cpu_li` கருவி பட்டியலைத் தரும், `pin_current` தற்போதைய கருவியைப் பதிவு, `pin_verify` பதிவைச் சரிபார்க்க.

### எழுப்புதல்

`MockWake` கர்ணங்களுக்கு-இடையேயான எழுப்புதல் கைப்பிடி, `RemoteWake` ஐ செயல்படுத்துகிறது.

- `wake` / `wake_from_core`: சொந்த கர்ணத்தில் எண்ணிக்கையைச் சேர்க்கிறது, `wake_from_core` வரும் கருவியையும் பதிவு செய்கிறது; மற்ற கர்ணத்தில் இரண்டும் `Thread::unpark` ஐ மட்டுமே அழைக்கும், பதிவு அட்டவணையை மாற்றாது.
- இயக்கி அழிக்கப்பட்ட பிறகும் வரும் எழுப்புதல்கள் பதிவு நிரையை மீண்டும் உருவாக்காது, கர்ண-உள்ளூர் பதிவு அட்டவணை தங்காது.
- `MockDriver::take_wake_record` எண்ணிக்கை மற்றும் சமீபகால வரும் கருவியைப் படித்துப் பூஜ்ஜியமாக்குகிறது; `take_wake_cnt` எண்ணிக்கை மட்டும் திருப்பித் தரும், அதேபோல் பதிவைப் பூஜ்ஜியமாக்கும்.

### கடிகாரம்

`MockClock` இயக்க-அமைப்பு நேரத்தைப் படிக்காத ஒரு-திசை கடிகாரம்.

- `new`: பூஜ்ஜிய நேரத்தில் நிற்க.
- `now_ns` / `tick_cnt`: தற்போதைய நானோ வினாடி எண்ணிக்கை மற்றும் நிறைவுற்ற படி எண்ணிக்கை.
- `advance` / `advance_ns`: நேர இடைவெளி அல்லது நானோ வினாடி எண்ணிக்கையால் நகர்த்த, நிரப்பு-சேர்ப்பு (saturating add).
- `step_tick`: தரப்பட்ட நானோ வினாடி எண்ணிக்கை நகர்த்தி படி எண்ணிக்கையை ஒன்று அதிகரி.
- `Clock::now_ns`: உள்ளார்ந்த முறையுடன் ஒரே பெயர், அதே படிப்பை முன்னோக்கிச் செலுத்துகிறது.

### கோப்பு-அமைப்பு

`MockFs` `FsDriver` பின்னிலுள்ள தூய நினைவடிவில் செயல்பாடு: வேர்க் கோப்புறை `/`, பாதைகள் `/` மற்றும் `\` மூலம் பிரிக்கப்பட்டு `.` மற்றும் `..` நீக்கப்படுகின்றன, ஒவ்வொரு திறக்கப்பட்ட கோப்பும் ஒரு கைப்படியுடன் தொடர்புடையது, கோப்புறை பட்டியல் பெயர் வரிசையில் அமையும். `MockFile` எண்-குறிக்கப்பட்ட கைப்பிடி, `Debug` ஐ செயல்படுத்துகிறது.

- திறக்கும்போது `direct`, `create`, `create_new` மற்றும் `truncate` ஆகியவை சரிபார்க்கப்படுகின்றன; தாய் பாதை ஒரு கோவையாக இருக்க வேண்டும், தனித்து உருவாக்கம் ஏற்கனவே பயன்படுத்தப்படுகிற பெயரைச் சந்தித்தால் (தொங்கு சின்னமுனை இணைப்புகள் உட்பட) `AlreadyExists` திருப்பித் தரப்படும், மேலும் இறுதிப் பகுதியின் இணைப்பைப் பின்தொடராது.
- கூடுதல் எழுதுதல் பயன்முறையில் மட்டும் திறந்தால் எழுதும் அனுமதி கிடைக்கும்; எழுதுதல் எப்போதும் கோப்பின் முனையில் நிகழ்கிறது; புதிய கோப்பு உருவாக்கப்படும்போது அழைப்பாளர் அனுப்பிய அனுமதிப் பிட்கள் பயன்படுத்தப்படும், தொகுப்பு umask பயன்படுத்தப்படாது, மறுதிறப்பதால் ஏற்கனவே உள்ள அனுமதிகள் மாறாது.
- படிதல் மற்றும் எழுதுதல் ஆகியவை திறந்தபோதைய பயன்முறை அனுமதிகளின்படி சரிபார்க்கப்படுகின்றன; கூடுதல் எழுதுதல் கோப்பின் முனையில் நிகழ்கிறது; அகப்படாத எழுதுதல் கோப்பை பூஜ்ஜிய விரிவாக்கம் செய்யும்; காலி எழுதுதல் பூஜ்ஜியத்தைத் திருப்பித் தரும், நீளமும் கால முத்திரையும் மாறாது; `file_alloc` கொள்ளளவை மட்டுமே முன்பதிவு செய்யும்; `file_set_len` நீளத்தைச் சரிசெய்யும்; முகவர் வெளிப்பகுதியை மீறும் நீளம் நிராகரிக்கப்படும், முன்பதிவு தோல்வியடந்தால் நினைவகம் போதுமானதாக இல்லை என்பதைத் திருப்பித் தரும்.
- பதிவுசெய்யப்பட்ட மூல ஹேண்டில்கள் பதிவுசெய்யப்பட்டபோது இருந்த திறப்புப் பயன்முறையையும் inode-ன் இயக்க நிலையையும் தக்கவைத்துக்கொள்ளும்; அவை ஒருமுறை மட்டுமே கைப்பற்றப்பட முடியும்; கைப்பற்றப்பட்ட பிறகு மூடுதல் முந்தைய குறிப்பை விடுவிக்கும்.
- கோப்புறை செயல்கள் உருவாக்குதல், மடக்கை-உருவாக்குதல், கோப்பு அழிதல், காலி-கோப்புறை அழிதல், பெயர் மாற்றுதல், கோப்புறை ஒத்திசைதல், பட்டியலிடுதல் ஆகியவற்றை உள்ளடக்குகின்றன; வேர்க் கோப்புறை அழிக்கவோ பெயர் மாற்றவோ முடியாது, பெயர் மாற்று ஒரு கோப்புறையை அதன் சொந்த மரத்திற்குள் நகர்த்த முடியாது.
- பாதை சரியான UTF-8 அல்ல, வீச்சு முகவரி-வெளியைக் கடக்கிறது, கோப்புறை காலியல்ல, போன்ற நிலைகள் தகுந்த `io::ErrorKind` க்கு வரைபடப்படுகின்றன.

`FsDriver`-இன் associated type `File` `MockFile`; methods: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, மேலும் `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver` இன் `send_file_raw` மாதிரி கோப்பிலிருந்து தரப்பட்ட தலைவீச்சைப் படித்து புள்ளி-முனையில் எழுதுகிறது, உண்மையான துண்மி எண்ணிக்கையைத் திருப்பித் தரும்.

### குவிப்பு-கோப்பு மற்றும் சாக்கெட்

`MockBufPool` `NetDriver::buf_pool_new` மூலம் உருவாக்கப்படுகிறது, நிலையான எண்ணிக்கையான சுழி-தொடக்கப் பிளோக்குகளைச் சேமிக்கிறது.

- `total_cap` / `buf_len` / `free_cnt`: மொத்த பிளோக்கு எண், ஒவ்வொரு பிளோக்கின் துண்மி எண்ணிக்கை மற்றும் தற்போதைய காலி எண்.
- Block fetch failure `ENOBUFS` அறிவிக்கிறது; injected exhaustion ஒரே error-க்கு போகிறது. `buf_acquire` மற்றும் managed receive paths-கள் ஒரே injection count-ஐ share செய்கின்றன; எனவே UDP managed receive-இன் pool exhaustion mock-இலும் காணக்கூடியது.
- `MockManagedBuf` வாடகை-கொடுத்த பிளோக்கு: `as_slice` தொடக்ககுறியீட்டை அளிக்கிறது, `cap` முழு பிளோக்கு அளவை அளிக்கிறது; `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` மற்றும் `SetLen` ஐ செயல்படுத்துகிறது; அழிப்பில் பிளோக்கைக் குவிப்பு-கோப்பிற்கு மீட்டெடுக்கிறது.

`MockSock` driver-இல் registered socket handle. `MockUnboundSock` driver ஆன open செய்து event loop-க்கு handover செய்யாத handle; `sock_adopt` driver மற்றும் owner thread-ஐ verify செய்கிறது, external handle `Unsupported` அறிவிக்கிறது; accepted ஆனால் unadopted handle, owner thread-இலும் அல்லது வேறு thread-இலும் drop செய்யப்பட்டால், endpoint number-ஐ driver-இன் shared release queue-க்கு write செய்கிறது, driver மீண்டும் ஒரு step-இல் release செய்யும்; இது `UnboundSock`-இன் `Send` மற்றும் linear ownership contract-களுக்கு தகுதியானது.

`NetDriver` இன் முறைகள் `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` மற்றும் `sock_close`; இரண்டு நேர்மறை-சூத்திர சாக்கெட் மீட்பு முறைகள் `Unsupported` திருப்பித் தரும்.

`TcpDriver` ஆனது `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` மற்றும் `tcp_shutdown` ஆகியவற்றை மறுசெயலாக்கம் செய்கிறது; `tcp_connect_with` முதலில் இணைந்த பிறகு பஃப்ரை அனுப்பும். வைல்ட்கார்ட் காத்திருப்பில் ஏற்றுக்கொள்ளப்படும் இணைப்புகளுக்கு, கிளையண்ட் டயலில் இலக்கம் உள்ளூர் முகவரியாகப் பயன்படுத்தப்படும்; தற்காலிக போர்டுகள் தீர்ந்தால் பைண்ட் செய்யும்போது `AddrInUse` தெரிவிக்கப்படும். `listen` அழைக்கப்படாத ஸ்ட்ரீம் சாக்கெட்டில் accept செயல்படுத்தப்பட்டால் `InvalidInput` மூலம் நிறைவடையும்.

`UdpDriver` பின்வருவனவற்றைச் செயல்படுத்துகிறது: `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`、`udp_recv_from`、`udp_recv_connected`、`udp_recv_meta_from`、`udp_recv_batch`、`udp_send_to`、`udp_send_connected`、`udp_send_batch` மற்றும் `udp_send_gso`; மேலும் தடைசெய்யப்படாத `try_recv_from`、`try_recv_connected`、`try_send_to`、`try_send_connected`、`try_recv_batch`、`try_send_batch` மற்றும் `try_send_gso` உண்டு. `udp_recv_meta_from` மற்றும் தொகுதிப் பாதைகள் ஒரே மெட்டாடேட்டாவை அறிவிக்கின்றன: `len` பெறும் பஃபர் கொள்ளளவை மீறாது; `truncated` டேட்டாகிராம் வெட்டப்பட்டதைக் குறிக்கிறது; துண்டு அளவு மற்றும் ECN பிட்கள் அப்படியே பாதுகாக்கப்படுகின்றன; இயல்புநிலை `udp_recv_managed_from` `buf_acquire` மூலம் துண்டுகளை எடுக்கிறது, மற்ற மேலாண்மை துண்டு பெறுதல்களுடன் தீர்வு உட்செலுத்தலைப் பகிர்கிறது. இயல்புநிலைப் பிரிப்பு சுமை 1472 பைட்டுகள்; டேட்டாகிராம் தற்காலிக துறைகள் 50000-இலிருந்து ஒதுக்கீடு செய்யப்படுகின்றன; தீர்ந்தால் இணைப்பு `AddrInUse` பிழையை வெளியிடுகிறது.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` மற்றும் `uds_shutdown` ஐ உள்ளடக்குகிறது; பாதை-காத்திருப்பு அட்டவணை ஒரே பாதையை ஒரு முறை மட்டுமே இணைக்கக் கட்டுப்படுத்துகிறது, உள்ளூர் முகவரி குறிக்கப்படாத முகவரியால் விவரிக்கப்படுகிறது.

### விரிவாக்கப்பட்ட சூசலை சிமுலேஷன்

- `ExtChaosCfg` மற்றும் `ExtChaosStat`: தனித்தனியாக டைரக்டரி கண்காணிப்பு மிகவெள்ளல் (`watch_overflow_pct`), குறுக்குத்தொடர் மாற்றம் (`watch_reorder_pct`), பைட் லாக் முரண்பாடு (`lock_conflict_pct`), UDS ஹேண்டில் குவோட்டா மேல்வரம்பு (`handle_quota_cap`), கட்டுப்பாட்டு செய்தி துண்டிப்பு (`cmsg_trunc_pct`) ஆகியவற்றைச் செலுத்துகிறது.
- கவர்ப்பு உடன்படிமை: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, கடின இணைப்பு, மென் இணைப்பு, வரம்பு லாக், நேரமுத்திரை மற்றும் திசையன் படி-எழுது), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` மற்றும் `TtyDriver` — எல்லாம் தனி-கோர், அமைப்பு-அழைப்பு இல்லாத நிலையைக் கையாள்கிறது; Miri கண்டிப்பான சோதனைகளுக்கும் ஏற்றதாக உள்ளது.
- தொடர்புடைய கையாளிகள்: `MockDirWatch`、`MockMountWatch`、`MockShm`、`MockSignal`、`MockRawGuard`; `MockDriver::proc_record` அந்த pid-க்குரிய `MockSpawnRecord`-ஐத் திருப்பித் தருகிறது; நிரல், அர்க்குகள், சூழல், வேலைநெறிப்பு, பரம்பரைக் கையாளிகள், அனுப்பப்பட்ட சிக்னல்கள் மற்றும் நிலைத்த தரவு ஆகியவற்றைப் பதிவு செய்கிறது.

## செயல்திறன் மதிப்பீடு விவரங்கள்

${ ./bench/detail.md }
