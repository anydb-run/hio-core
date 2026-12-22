# hio_mock

hio નું નિર્ધિસ્ત ચૌસ બેકએન્ડ, એક-કોર ઇવેન્ટ લૂપ માટે પ્રમાણિત નુકસાન ઇન્જેક્શન, શુદ્ધ મેમરી ફાઇલ સિસ્ટમ અને નેટવર્ક, સાથે મેન્યુઅલ ધપ્સના ક્લોક પૂરા પાડે છે. તે કંપ્લેશન-આધારિત ઓપરેશનના સબ્મિટ, કંપ્લિશન, કેન્સલેશન અને રિક્લેમેશન ને એક જ ટેસ્ટ લૂપમાં રાખે છે, જેથી ઝીરો-કોપિ, બફર લીન અને પેજ રિક્લેમેશન જેવા પાથ વાસ્તવિક કિર્નલ વિના વારંવાર ચકાસી શકાય.

## પ્રદર્શન મૂલ્યાંકન

${ ./bench.md }

## મુખ્ય લક્ષણો

- એક-કોર ખલેષ-ઇનજેક્શન: બધી ક્રિયાઓ એ જ થ્રેડના ડ્રાઇવર પર ક્રમાંવિત કરવામાં આવે છે, બીજ મુજબ અવ્યવસ્થિત પૂર્ણતા, ટૂંકા ટ્રાન્સફર, મેનેજ્ડ-બફર અમલવાવ અને મેડ પૂર્ણતા ઇનજેક્ટ કરવામાં આવે છે.
- પેજ્ડ-સ્લેબ ટેબલ: `PagedSlab` 4KB પેજમાં 64 કૉન્કિયરન્ટ સ્લૉટ ધરાવે છે; સંપૂર્ણ ખાલી પેજ એક્સપોનન્શિયલ મુવિંગ-એવરેજ વૉટરમાર્ક મુજબ પેરિોડિક રિક્લેમમેન્ટ અથવા મેન્યુઅલ રિક્લેમમેન્ટ સમયે મુક્ત થાય છે; રિક્લેમ `gen_floor` ઊંચું કરે છે, જેથી મેડ પૂર્ણતા પુનઃ-વાપરવામાં આવેલા સ્લૉટ ન ખોંચે.
- બે-પગામું ઝીરો-કોપિ: `tcp_send_zc` પહેલાં `MORE` સાથે કંપ્લિશન પ્રાપ્ત કરે છે, બફર અપાર કિર્નલ દ્વારા ધરાવવામાં આવે છે, ત્યારબાદ `NOTIF` કાર્યને જગાડે છે અને એ જ ટુકડો પાછો પાડે છે; કાર્ય નકામું ગણાય ત્યારે, `hio_slab::RawGuard` ટોકન સંપાદનને સ્લોટમાં રાખે છે, સૂચના પહોંચ્યા બાદ જ મુક્ત કરે છે.
- ક્ષમતા ગોઠવણ: `cap()` ફક્ત વાસ્તવિક અમલની ક્ષમતા જ દર્શાવે છે, મેમરી નેટવર્કમાં કિર્નલ TLS ડિસ્ક્રિપ્ટર નથી, તેથી `ktls` ખોટું છે.
- શુદ્ધ-મેમરી બેકએન્ડ: `MockFs` ડિરેક્ટરી ટ્રી અને ફાઇલની સામગ્રી સંગ્રહિત કરે છે, `MockNet` બાઇટ રિંગથી સ્ટ્રીમ એન્ડપોઇન્ટ્સને જોડે છે, ડેટાગ્રામ્સ બેચ રીસિવ/સેન્ડ, સેગમેન્ટેડ અનલોડિંગ, કનેક્ટેડ સેન્ડ/રીસિવ (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL અને એક્સ્પ્લિસિટ કન્જેશન નોટિફિકેશન બિટ્સ સપોર્ટ કરે છે.
- મેમરી-સ્ટેટ સિગ્નલ ઇન્જેક્શન: `SignalState` સ્લોટ ફ્રી-લિસ્ટ વાપરીને `MockSignal` મોનિટરિંગ જાળવે છે, `inject_signal` અને `inject_signal_err` સિગ્નલ બિટમેપ પ્રમાણે લેન્ચ ડિલિવરી અને ફોલ્ટ કરે છે, અવિરત `await` વચ્ચે ઇવેન્ટ્સ ગુમ નથી થતા, સિસ્ટમ કૉલ્સ કે એટોમિક ઇન્સ્ટ્રક્શનની જરૂર નથી.
- મેન્યુઅલ ઘડિયાળ: `MockClock` ઓપરેટિંગ-સિસ્ટમ સમય વાંચતો નથી; ટેસ્ટ-લૂપ દર-પગલે આગળ વધાવે છે, ડ્રાઇવર દર-પગલે બેસી રીતે એક મિલિસેકન્ડ આગળ વધે છે.
- બીજ પ્રતિનિધિત: એ જ `ChaosCfg` બીજ એ જ ખલેષ-ક્રમ ઉત્પન્ન કરે છે; કાઉન્ટર અને સ્લૉટ-પેજ પરિવર્તન દર-પગલે સરખાવી શકાય.

## ફાઇલ-વ્યવસ્થા

| ફાઇલ                     | સંતરણ                                                                              |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | મૌલ્યુ-એક્સપોર્ટ; પબ્લિક ઇન્ટરફેસ બધું પેક-રૂટમાંથી ઇમ્પોર્ટ થાય છે.               |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` અને રેન્ડમ સ્ટ્રીમ.                              |
| `src/clock.rs`           | `MockClock` અને દર-મિલિસેકન્ડના નેનોસેકન્ડ-નિયતાંક.                                |
| `src/wake.rs`            | `MockWake`, થ્રેડ-લોકલ વેક-રજિસ્ટ્રેશન અને ડ્રાઇવર-નંબર.                           |
| `src/signal.rs`          | `SignalState`, `MockSignal` અને સિગ્નલ સ્લોટ ફ્રી-લિસ્ટ.                                |
| `src/topo.rs`            | `MockTopo` અને નિર્ધારિત 12-પ્રોસેસર લેઆઉટ.                                        |
| `src/fs/`                | `MockFs` શુદ્ધ-મેમરી ડિરેક્ટરી ટ્રી અને `MockFile` હેન્ડલ્સ.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` અને `FsBulkDirDriver` ના મેમરી અમલીકરણ.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` અને `MockUnboundSock`.      |
| `src/net_ext.rs`         | `NetExtDriver` નું ટ્યુનિંગ, પીકિંગ અને હેશ કરેલ ડેટાગ્રામ્સ.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` અને `TtyDriver` નું અનુકરણ, તેમજ `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` અને `UdsHandlePassDriver` નું અનુકરણ. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` અને એક્સ્ટેન્શન ફૉલ્ટ-ઇન્જેક્શન કાઉન્ટર્સ.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, ઓપરેશન ક્યૂ અને વિવિધ એસિન્ક ટાસ્ક.                        |
| `examples/mock_chaos.rs` | સંપૂર્ણ પ્રદર્શન: ટોપોલોજી, શૂન્ય-કૉપી, રદ, ફાઇલ, લોન-બફર, પેજ-રિક્લેમ અને ઘડિયાળ. |

## વાપરવું અને ઇન્ટરફેસ

```rust
//! એક થ્રેડ પર નિર્ધિસ્ત ચૌસ બેકએન્ડ ડ્રાઇવ કરો: મોક ટોપોલોજી શોધો, બે-પગામું ઝીરો-કોપિ સેન્ડ વાપરો,
//! કિર્નલ હજી બફર ધરાવે ત્યારે future રદ કરો, મોક ફાઇલને મોક સોકેટમાં સ્ટ્રીમ કરો,
//! મેનેજ્ડ રિસિવ બફર લીન કરો અને 4KB સ્લોટ પેજ સંકોચિત કરો.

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

/// પ્રમાણિત નુકસાન સ્ટ્રીમનો બીજ.
const SEED: u64 = 0x5eed_cafe;
/// ઝીરો-કોપિ ડેમોનો લોડ.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// મોક ફાઇલમાં લખવાનો લોડ.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// મેનેજ્ડ રિસિવમાં મોકલવાનો લોડ.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// એક મોક મિલીસેકન્ડના નેનોસેકન્ડ.
const NS_PER_MS: u64 = 1_000_000;
/// પેજ સંકોચન ડેમોમાં સબ્મિટ થયેલા સ્લોટની સંખ્યા, બે 4KB પેજથી વધુ.
const BURST_CNT: usize = 130;

/// લૂપ સ્ટેપ વચ્ચે `fut` પોલ કરો, પૂર્ણ થાય ત્યાં સુધી.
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

/// 12 CPU, બે નોડની ટોપોલોજી અને એક કોર પ્લેસમેન્ટ છાપો.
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

/// બે-પગામું ઝીરો-કોપિ સેન્ડ ચલાવો અને એ જ બફર પાછો લાવો.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // પહેલું તબક્કું: કિર્નલ `MORE` મોકલે છે અને બફર રાખે છે.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // બીજું તબક્કું: `NOTIF` future જગાડે છે અને એ જ બફર પાછો પાડે છે.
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

/// કિર્નલ હજી બફર ધરાવે ત્યારે ઝીરો-કોપિ future નકામું ગણો.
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

  // future ગાયબ છે, પણ સ્લોટ હજી બફર ધરાવે છે.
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

/// મોક ફાઇલમાં લખો, સ્પેસ રિઝર્વ કરો અને તેને મોક સોકેટમાં સ્ટ્રીમ કરો.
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

/// મેનેજ્ડ રિસિવ બફર લીન કરો અને ઇન્જેક્ટેડ ઇક્સૉસ્ટિયુશન સહન કરો.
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

/// કેટલાક સ્લોટ પેજ ભરો, પછી ખાલી પેજને એલોકેટરને પાછો આપો.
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
  // રિક્લેમ્ડ પેજનું વલ્ક કંપ્લિશન આવે અને નકામું ગણાય તેની અપેક્ષા રાખો.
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

/// બે ક્લોક વાંચો અને ડ્રાઇવર સમય મેન્યુઅલ ધપ્સ કરો.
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

/// ચૌસ ઇન્જનના સંગ્રહિત કાઉન્ટર છાપો.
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

સંપૂર્ણ રીતે ચાલવાય તેવું ડેમો [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) માં જુઓ.

## ઇન્ટરફેસ

### ડ્રાઇવર અને પ્લેટફોર્મ

`MockPlatform` `Platform` અમલ કરે છે: `probe_topo` `MockTopo` પરત કરે છે, `new_driver` ડ્રાઇવર અને વેક-હૈન્ડલ પરત કરે છે; સંબંધિત પ્રકાર `Topo`, `Wake` અને `Driver` અનુક્રમે `MockTopo`, `MockWake` અને `MockDriver` છે.

`MockDriver` આખા ટેસ્ટ-લૂપની સ્થિતિ ધરાવે છે, ફક્ત તેને બનાવનારા થ્રેડ પર જ વાપરી શકાય.

- `new` / `with_chaos`：`DriverCfg` મુજબ શાંત ડ્રાઇવર બનાવે, અથવા સ્પષ્ટ ચોસ ગોઠવણ સાથે; બંને `Rc<Self>` અને `MockWake` પરત કરે છે. અમાન્ય `DriverCfg` ભૂમિતિ કોઈપણ ડ્રાઇવર સ્થિતિ નોંધાય તે પહેલાં જ `InvalidInput` દ્વારા અસ્વીકૃત થાય છે.
- `tick`: સ્ટેન્ડિંગ-કિયુઅરને કૉન્કિયરન્ટ-લિસ્ટમાં મૂકે છે અને એક પગલું આગળ વધાવે છે, આ પગલામાં પૂર્ણ થયેલી ક્રિયાઓની સંખ્યા પરત કરે છે.
- `advance_clock` / `now_ns`: મેન્યુઅલ આગળ વધાવે અથવા સિમ્યુલેટેડ સમય વાંચે.
- `chaos_stat`: કાઉન્ટર-સ્નેપશોટ લે.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: કૉન્કિયરન્ટ-સ્લૉટ સંખ્યા, 4KB-પેજ સંખ્યા, જનરેશન-ફ્લોર અને કુલ રિક્લેમ-કરાયેલા પેજ.
- `raw_wait_slot_cnt`：પ્રાથમિક તૈયારી-પ્રતીક્ષા સ્લોટની સંખ્યા; શૂન્ય હોય તો કોઈ સ્લોટ લીક થયું નથી એવું સૂચવે છે.
- `tcp_pair` / `uds_pair`: જોડાયેલ સ્ટ્રીમ-એન્ડપોઇન્ટનું એક જોડ બનાવ.
- `set_direct_io`: બફરલેસ ઓપન ક્ષમતું લેવાનું પસંદ કરો.
- `take_wake_cnt` / `take_wake_record`: લોકલ વેક-રેકોર્ડ વાંચીને શૂન્ય કરો; પછીનું ફંક્શન માલિક-થ્રેડ પર `wake_from_core` દ્વારા રજિસ્ટર કરાયેલો સૌથી અંતિમ સોર્સ-કોર પણ પરત કરે છે.
- `Clock` અમલ કરે: `now_ns` સિમ્યુલેટેડ-ક્લોક પર અગ્રણ કરે.
- `IoDriver` અમલ કરે છે: `flush_submit` સ્ટેશન્ડ ક્યૂ ખસેડે છે, `submit_wait` ફક્ત એક વર્ચ્યુઅલ સ્ટેપ ધપ્સ કરે છે અને `timeout` ને અવહેલ કરે છે, `reclaim_idle` ખાલી પેજ તાત્કાલિક રિક્લેમ કરે છે, `local_wake` આ લૂપ તરફ સૂચકિત વેક હૅન્ડલ પાછો આપે છે. મોક વાસ્તવિક થ્રેડને પાર્ક કરતું નથી: નેટવર્ક અને ફાઇલ સ્ટેટ બંને મુલ્કી થ્રેડની છે, બે પગલાં વચ્ચે ઓપરેશન પૂર્ણ કરી શકે તેવો બાહ્ય સ્રોત નથી; રિમોટ વેક ફક્ત મુલ્કી થ્રેડને `unpark` કરે છે, નિરીક્ષણ માટે વાસ્તવિક પાર્કિંગ જરૂરી છે. વાસ્તવિક બ્લોકિંગ નિર્ધિસ્તતા પણ નષ્ટ કરે છે અને Miri ચકાસણી અસંભવ બનાવે છે, તેથી રાહ સેમેન્ટિક્સ કૉલર પહેં કંપ્લિશન પોલ કરવા અને ફરી ધપ્સ કરવાની અપેક્ષા રાખે છે, કિર્નલ `submit_wait` ના બ્લોકિંગ સેમેન્ટિક્સ પ્રમાણે સમજી ન શકાય.
- એકસાથે `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` અને `FsDriver` અમલ કરે છે; ફાઇલ અને સોકેટ વિનંતીઓ એ જ કૉન્કિયરન્ટ-લિસ્ટમાં ક્રમાંવિત કરે છે.

### ઘુમાવડા-સેટિંગ અને કાઉન્ટર

`ChaosCfg` ખલેષ-દરનું વર્ણન કરે છે; ટકાવારી-ફીલ્ડ `with_*` મેટહોડથી સેટ કરતી વખતે 100 સુધી કાપવામાં આવે છે.

- `seed`: પ્રતિનિધિત રેન્ડમ-સ્ટ્રીમનું બીજ.
- `reorder_pct`: પૂર્ણતા-અવ્યવસ્થિતનું ટકાવાર.
- `short_io_pct`: ટ્રાન્સફર કાપવામાં આવેલું ટકાવાર.
- `short_max_len`: ટૂંકા ટ્રાન્સફરનું મહત્તમ બાઇટ.
- `enobufs_pct`: મેનેજ્ડ-બફર આલૉકેશન નિષ્ફળનું ટકાવાર.
- `zc_notif_delay_max`: ઝીરો-કોપી નોટિફિકેશન પહેલાં મહત્તમ વિલંબ ટિક્સની સંખ્યા, ટાઇપ ખાતરી આપે છે કે તે શૂન્ય નથી.
- `stale_cqe_pct`: મેડ પૂર્ણતા છોડવાનું ટકાવાર.
- `reclaim_every_tick`: દર કેટલા ટિક ખાલી પેજ રિક્લેમ કરવા, શૂન્ય એટલે બંધ.
- `new`: શાંત સેટિંગ, ખલેષ ઇનજેક્ટ નથી; `Default` એટલે `new(0)` સમાન.
- `stress`: ઉચ્ચ-દબાવ સેટિંગ, અવ્યવસ્થિત 40%, ટૂંકો ટ્રાન્સફર 35%, ટૂંકા ટ્રાન્સફર મર્યાદા 64 બાઇટ, અમલવાવ 15%, નોટિફિકેશન-ડિલે 3 ટિક, મેડ 30%, દર 16 ટિક રિક્લેમ.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: દર-ફીલ્ડ માટે અલગ-અલગ ઓવરરાઇટ.

`ChaosStat` કાઉન્ટર સાચવે છે: `submit_cnt` સબ્મિશન સંખ્યા, `complete_cnt` કંપ્લિશન સંખ્યા, `reorder_cnt` રિઓર્ડર સંખ્યા, `short_io_cnt` ટૂંકા ટ્રાન્સફર સંખ્યા, `enobufs_cnt` ઇક્સૉસ્ટિયુશન ઘટનાઓ (પૂલ ઇક્સૉસ્ટિયુશન અને ઇન્જેક્ટેડ ઇક્સૉસ્ટિયુશન બંને ગણાય), `zc_more_cnt` `MORE` સાથેનું પ્રથમ કંપ્લિશન સંખ્યા, `zc_notif_cnt` નોટિફિકેશન કંપ્લિશન સંખ્યા, `cancel_cnt` ઇન-ફ્લાઇટ ટાસ્ક નકામા ગણાય તેની સંખ્યા, `orphan_drop_cnt` મુક્ત થયેલા ઓરફન સ્લોટ સંખ્યા (કંપ્લિશન વખતે મુક્ત થયેલા ઓરફન સ્લોટ અને કોઈપણ થ્રેડ ડિસ્પોઝલ વખતે મુક્ત થયેલા અસ્વીકારિત એન્ડપોઇન્ટ બંને ગણાય), `stale_cqe_injected_cnt` ઇન્જેક્ટેડ વલ્ક કંપ્લિશન સંખ્યા, `stale_cqe_ignored_cnt` નકામા ગણાયેલા વલ્ક કંપ્લિશન સંખ્યા, `reclaim_page_cnt` રિક્લેમ્ડ પેજ સંખ્યા.

`is_enobufs` નક્કી કરે છે કે ભૂલ ઇન્જેક્ટેડ ઇક્સૉસ્ટિયુશન છે કે નહીં: `OutOfMemory` શ્રેણીમાં, અને સિસ્ટમ કોડ ઇન્જેક્શન માર્કર `105` બરાબર હોવો જોઈએ. ભૂલ વેલ્યુ ઝીરો એલોકેશન છે, પૂલ ઇક્સૉસ્ટિયુશન અને ઇન્જેક્ટેડ ઇક્સૉસ્ટિયુશન એ જ ભૂલ પાછો આપે છે.

### ટોપોલોજી

`MockTopo` 2 નોન-યુનિફોર્મ-મેમોરી-એક્સેસ નોડની મોડેલ કરે છે; દરેક નોડમાં 2 પર્ફોર્મન્સ-કોર અને 2 એફિશિયન્સી-કોર, દરેક પર્ફોર્મન્સ-કોર પર 2 હાઇપર-થ્રેડ-બ્રધર, કુલ 12 લૉજિકલ-પ્રોસેસર.

- `new` / `with_cpu_li` / `Default`: ડિફૉલ્ટ-લેઆઉટ બનાવો, અથવા કૉલર-આપેલ પ્રોસેસર-લિસ્ટ મુજબ બનાવો.
- `reset_pin`: વર્તમાન થ્રેડનું કોર-બાંધન-રેકોર્ડ શૂન્ય કરો.
- `Topology`: `probe` નિર્ધારિત-લેઆઉટ પરત કરે છે, `allowed_cpu_li` પ્રોસેસર-લિસ્ટ આપે છે, `pin_current` વર્તમાન પ્રોસેસર નોંધે છે, `pin_verify` નોંધ ચકાસે છે.

### વેક

`MockWake` ક્રોસ-થ્રેડ વેક-હૈન્ડલ છે, `RemoteWake` અમલ કરે છે.

- `wake` / `wake_from_core`: માલિક-થ્રેડ પર કાઉન્ટ વધારે, `wake_from_core` સોર્સ-કોર પણ નોંધે છે; અન્ય થ્રેડ પર બંને ફક્ત `Thread::unpark` કૉલ કરે છે, રજિસ્ટ્રેશન-ટેબલ બદલે નથી.
- ડ્રાઇવર વ્યવહારુ-બનાયેલા પછી આવતી વેક રજિસ્ટ્રેશન-આઇટમ પુનઃ-બનાવતી નથી; થ્રેડ-લોકલ રજિસ્ટ્રેશન-ટેબલ રડતી નથી.
- `MockDriver::take_wake_record` કાઉન્ટ અને સૌથી અંતિમ સોર્સ-કોર વાંચીને શૂન્ય કરે છે; `take_wake_cnt` ફક્ત કાઉન્ટ પરત કરે છે, એ જ રેકોર્ડ શૂન્ય કરે છે.

### ઘડિયાળ

`MockClock` ઓપરેટિંગ-સિસ્ટમ સમય વાંચતો નથી એવો મોનોટૉનિક-ક્લોક છે.

- `new`: શૂન્ય-સમયે રૂકેલું.
- `now_ns` / `tick_cnt`: વર્તમાન નેનોસેકન્ડ-સંખ્યા અને ચલાવેલા-પગલાં.
- `advance` / `advance_ns`: સમય-અંતર અથવા નેનોસેકન્ડ-સંખ્યા મુજબ આગળ વધારો, સચર-સરવાળો.
- `step_tick`: આપેલા નેનોસેકન્ડ આગળ વધારો અને પગલાં-સંખ્યા એક વધારો.
- `Clock::now_ns`: સ્વ-પ્રકૃતિ-મેટહોડના અમુદ, એ જ વાંચન પર અગ્રણ.

### ફાઇલ-સિસ્ટમ

`MockFs` `FsDriver` પાછળનું શુદ્ધ-યાદશક્તિ અમલ છે: મૂળ-ડાયરેક્ટરી `/`, પાથ `/` અને `\` વડે કાપીને `.` અને `..` ઉકેલવામાં આવે છે; દરેક ખુલેલી ફાઇલ એક હૈન્ડલને અનુરૂપ છે, ડાયરેક્ટરી-લિસ્ટ નામ મુજબ ક્રમબદ્ધ. `MockFile` નંબરવાળો હૈન્ડલ છે, `Debug` અમલ કરે છે.

- ખોલતી વખતે `direct`, `create`, `create_new` અને `truncate` તપાસવામાં આવે છે; પિતા પાથ ડિરેક્ટરી હોવો જોઈએ. અનન્ય સર્જનમાં પહેલેથી વપરાતા નામ (લટકતા સિમ્બોલિક લિંક સહિત) મળે તો `AlreadyExists` પરત કરવામાં આવે છે, અને અંતિમ ભાગના લિંકને અનુસરવામાં આવતું નથી.
- કેવળ એપ્પેન્ડ મોડમાં ખોલવાથી જ લેખન અધિકાર મળે છે; લેખન હંમેશાં ફાઇલના અંતે થાય છે. નવી ફાઇલ માટે કૉલ કરનારા દ્વારા પસાર કરાયેલા પરવાનગી-બિટ્સનો ઉપયોગ થાય છે અને હોસ્ટની umask લાગુ પડતી નથી; ફરી ખોલવાથી પહેલેથી રહેલી પરવાનગીઓ બદલાતી નથી.
- વાચન-લેખન માટે ખોલતી વખતે નક્કી થયેલા મોડ મુજબ પરવાનગીઓ તપાસવામાં આવે છે; એપ્પેન્ડ લેખન ફાઇલના અંતે થાય છે; ખાલી ન હોય તેવું લેખન ફાઇલને શૂન્યથી વિસ્તારે છે; ખાલી લેખન શૂન્ય પરત કરે છે અને લંબાઈ તથા સમય-મુદ્રા અપરિવર્તિત રહે છે; `file_alloc` માત્ર ક્ષમતા અગાઉથી અનામત રાખે છે; `file_set_len` લંબાઈ સમાયોજિત કરે છે; સરનામાં-અવકાશથી વધારે લંબાઈ નકારી કાઢવામાં આવે છે અને અનામત નિષ્ફળ જાય તો મેમરી અપૂર્તિની ભૂલ પરત કરવામાં આવે છે.
- પંજીકૃત મૂળ હેન્ડલ પંજીકરણ વખતનો ખોલવાનો મોડ અને inode ની જીવંતતા જાળવે છે; તેને માત્ર એક વાર સંભાળમાં લઈ શકાય છે અને સંભાળમાં લીધા પછી બંધ કરવાથી મૂળ રેફરન્સ મુક્ત થાય છે.
- ડાયરેક્ટરી-ક્રિયાઓ નિર્માણ, રેકર્સિવ-નિર્માણ, ફાઇલ-ડિલીશન, ખાલી-ડાયરેક્ટરી-ડિલીશન, રીનેમ, ડાયરેક્ટરી-સિંક અને લિસ્ટિંગને કવર કરે છે; મૂળ-ડાયરેક્ટરીને ડિલીટ કે રીનેમ કરી શકાય નહીં, રીનેમ વડે ડાયરેક્ટરીને પોતાની જ ધારીમાં ખસેડી શકાય નહીં.
- પાથ વાજબી UTF-8 ન હોવા, રેન્જ એડ્રેસ-સ્પેસમાં ઓવરફ્લો હોવા, ડાયરેક્ટરી ખાલી ન હોવા જેવા કિસ્સાઓ અનુરૂપ `io::ErrorKind` પર નકશાંકિત થાય છે.

`FsDriver` નો રિલેટેડ ટાઇપ `File` એ `MockFile` છે, પદ્ધતિઓમાં `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, સાથે `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` શામેલ છે.

`SendFileDriver` ની `send_file_raw` મોક-ફાઇલમાંથી અપાયેલો અંતરવાળો ભાગ વાંચીને સ્ટ્રીમ-એન્ડપોઇન્ટમાં લખે છે, વાસ્તવિક બાઇટ-સંખ્યા પરત કરે છે.

### બફર-પૂલ અને સોકેટ

`MockBufPool` `NetDriver::buf_pool_new` વડે બનાવવામાં આવે છે, નિર્ધારિત સંખ્યાના શૂન્ય-ઇનિશિયલાઇઝ्ड બ્લૉક સાચવે છે.

- `total_cap` / `buf_len` / `free_cnt`: કુલ-બ્લૉક-સંખ્યા, દર-બ્લૉક બાઇટ-સંખ્યા અને વર્તમાન-મુક્ત-સંખ્યા.
- બ્લોક પ્રાપ્તિ નિષ્ફળ થાય ત્યારે `ENOBUFS` રિપોર્ટ થાય છે, ઇન્જેક્ટેડ ઇક્સૉસ્ટિયુશન પણ એ જ ભૂલે પહોંચે છે; `buf_acquire` અને દરેક મેનેજ્ડ રિસિવ પાથ એક જ ઇન્જેક્શન કાઉન્ટ શેર કરે છે, તેથી UDP મેનેજ્ડ રિસિવનું પૂલ ઇક્સૉસ્ટિયુશન મોકમાં પણ દૃશ્યમન છે.
- `MockManagedBuf` લોન-આપેલો બ્લૉક છે: `as_slice` ઇનિશિયલાઇઝ्ड પ્રેફિક્સ આપે છે, `cap` બ્લૉક-ક્ષમતા આપે છે; `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` અને `SetLen` અમલ કરે છે; ડિસ્ટ્રક્શન સમયે બ્લૉક પૂલ પાછો મુકે છે.

`MockSock` ડ્રાઇવર પર નોંધાયેલ સોકેટ હૅન્ડલ છે. `MockUnboundSock` એવો હૅન્ડલ છે જે ડ્રાઇવરે ખોલ્યો છે પણ હજી ઇવેન્ટ લૂપને વહીંચાયો નથી; `sock_adopt` ડ્રાઇવર અને મુલ્કી થ્રેડની ચકાસણી કરે છે, બાહ્ય હૅન્ડલ માટે `Unsupported` રિપોર્ટ થાય છે; સ્વીકારેલું પણ અસ્વીકારિત હૅન્ડલ, આ થ્રેડમાં કે અન્ય થ્રેડમાં ડિસ્પોઝ થાય, તે એન્ડપોઇન્ટ નંબર ડ્રાઇવરના શેર્ડ ફ્રી ક્યૂમાં લખે છે, જે ડ્રાઇવરના આગલા પગલે મુક્ત કરે છે, `UnboundSock` ની `Send` અને લિનિયર ઓનરશિપ કન્ધાર પ્રમાણે.

`NetDriver` ની મેટહોડમાં `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` અને `sock_close` સામેલ છે; સ્ટેન્ડર્ડ-લાઇબ્રેરી સોકેટમાંથી હસ્તાંતરિત કરનારા બંને મેટહોડ `Unsupported` પરત કરે છે.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` અને `tcp_shutdown` નું ઓવરરાઇટ કરે છે; `tcp_connect_with` પહેલાં કનેક્શન સ્થાપિત કરે છે અને પછી બફર મોકલે છે. વાઇલ્ડકાર્ડ લિસન દ્વારા સ્વીકારાયેલા કનેક્શન માટે ક્લાઇન્ટના ડાયલ કરેલા લક્ષ્યને સ્થાનિક સરનામાં તરીકે ઉપયોગમાં લેવામાં આવે છે; તાત્કાલિક પોર્ટો સમાપ્ત થઈ જાય ત્યારે બાઇન્ડ પર `AddrInUse` ભૂલ આવે છે. `listen` કૉલ કર્યા વગરના સ્ટ્રીમ સોકેટ પર accept કરવાથી `InvalidInput` સાથે પૂર્ણ થાય છે.

`UdpDriver` નીચેના ઓવરરાઇટ કરે છે: `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` અને `udp_send_gso`; ઉપરાંત નોન-બ્લોકિંગ `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` અને `try_send_gso` પણ છે. `udp_recv_meta_from` અને બેચ પાથ એક જ મેટાડેટા રિપોર્ટ કરે છે: `len` રિસિવિંગ બફરની ક્ષમતાથી વધુ નથી, `truncated` ડેટાગ્રામ કાપેલું હોવાનો સંકેત આપે છે, સેગમેન્ટ કદ અને ECN બિટ્સ જરૂરિયાત મુજબ જાળવાય છે; ડિફૉલ્ટ `udp_recv_managed_from` `buf_acquire` દ્વારા બ્લોક મેળવે છે અને અન્ય મેનેજ્ડ બ્લોક-એલોકેશન સાથે ટાઇટ-ઇન્જેક્શન શેર કરે છે. ડિફૉલ્ટ સેગમેન્ટેડ લોડ 1472 બાઇટ છે, ડેટાગ્રામ અસ્થાયી પોર્ટ્સ 50000 થી એલોકેટ થાય છે, ખૂટી જાય ત્યારે બાઇન્ડ `AddrInUse` રિપોર્ટ કરે છે.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` અને `uds_shutdown` કવર કરે છે; પાથ-લિસ્ટન-ટેબલ વડે એ જ પાથ ફક્ત એક વાર બાઇન્ડ થઈ શકે છે, લોકલ-એડ્રેસ અન-સ્પેસિફાઇડ એડ્રેસથી દર્શાવવામાં આવે છે.

### વિસ્તૃત ચોસ સિમ્યુલેશન

- `ExtChaosCfg` અને `ExtChaosStat`: વ્યક્તિગત રીતે ડાયરેક્ટરી વોચ ઓવરફ્લો (`watch_overflow_pct`), રીઓર્ડરિંગ (`watch_reorder_pct`), બાઇટ લૉક કન્ફ્લિક્ટ (`lock_conflict_pct`), UDS હેન્ડલ ક્વોટા સીમા (`handle_quota_cap`) અને કંટ્રોલ મેસેજ ટ્રંકેશન (`cmsg_trunc_pct`) ઇન્જેક્ટ કરે છે.
- કવરેજ કરાર: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, હાર્ડ લિંક, સિમ્બોલિક લિંક, રેન્જ લૉક, ટાઇમસ્ટેમ અને વેક્ટર રિડ/રાઇટ), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` અને `TtyDriver`, બધા સિંગલ-કોર સિસ્ટમ કૉલ વગર રહે છે અને Miri સખત ચેક માટે અનુકૂળ છે.
- સંબંધિત હેન્ડલ્સ: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` અનુકૂળ pid માટેનો `MockSpawnRecord` પાછો આપે છે, જેમાં પ્રોગ્રામ, આર્ગ્યુમેન્ટ્સ, એન્વાયરનમેન્ટ, વર્કિંગ ડિરેક્ટરી, વારસામાં મળેલા હેન્ડલ્સ, પહેલેથી મોકલાયેલા સિગ્નલ્સ અને પેન્ડિંગ સ્થિતિ નોંધાયેલી છે.

## પ્રદર્શન મૂલ્યાંકન વિગત

${ ./bench/detail.md }
