# hio_mock

hio හි නිශ්චිත චාවුස් පසුපස, තනි-නියුක්ලියස් සිද්ධි චක්‍රයට නැවත නිර්මාණය කළ හැකි දෝෂ එනිජ්ජා, සුදු මතක ගොනු පද්ධතිය සහ ජාලය, සහ හස්තකර්මයෙන් ධාවනය කරන ඔත්තල් සපයයි. එය සම්පූර්ණ-පද්ධති මාන්‍ය ක්‍රියාකාරීතවල්වල සැලැලීම, සම්පූර්ණ කිරීම, අහෝසි කිරීම සහ නැවත ලබා ගැනීම එකම පරීක්ෂා චක්‍රය තුළ තබයි, ශුන්ය-පිපිල්, බෆර ආයෝජනය සහ පිටුව නැවත ලබා ගැනීම යන මාර්ග සත්‍ය කෙරෆල් නොමැතිව නැවත නැවත සත්‍යාපනය කළ හැකි වේ.

## කාර්යසාධන අගයනය

${ ./bench.md }

## මූලික ලක්ෂණ

- එක නියුක්ලියස් දෝෂ ඉන්ජෙක්ෂනය: සියලුම සංචාලන එකම ට්‍රෙඩ් එකේ ධාවකයේ පෙරළයට සවි කරයි, බීජයෙන් අවපෝර්ණ සම්පූර්ණ, කෙටි සම්ප්‍රේෂණ, විධායක බෆර් හානිය සහ පසුබැසි සම්පූර්ණ ඉන්ජෙක්ට් කරයි.
- පිට බලකාය: `PagedSlab` 4KB පිට වලින් ඉතිරි බලකායන් 64 ගනී, සම්පූර්ණයෙන් හිස් පිට ඝාතීය ගතික මධ්‍යන්‍ය ඉඩ පරිමාණයෙන් පරිච්ඡා ප්‍රතිකරණ හෝ අත්පත් ප්‍රතිකරණයේදී මුද්දයි; ප්‍රතිකරණය `gen_floor` ඉහළ ගනී, පසුබැසි සම්පූර්ණ නැවත භාවිතා වන බලකාය වලට ගොට නොයයි.
- දෙදෙනාගේ ශුන්ය-පිපිලීම: `tcp_send_zc` මුලින්ම `MORE` සහිත සම්පූර්ණ කිරීමක් ලබා ගනී, බෆරය තවමත් කෙරෆල් විසින් පවත්වා ගනී, ඉන්පසු `NOTIF` කාර්යය ඉතා දළ කර එකම කුඩා කොටසට ආපසු ලබා දෙයි; කාර්යය ඉවත් කරන විට, `hio_slab::RawGuard` ටෝකනය හැකියාව ස්ලොට් තුළ රඳවා ගනී, දැනුම් දීම ලැබුණු විට විමුක්ත වේ.
- හැකියාව ගැලපුම: `cap()` සත්‍ය සම්පූර්ණ කළ හැකියාවන් පමණක් ප්‍රකාශ කරයි, මතක ජාලය සතුව කෙරෆල් TLS විස්තරයක් නොමැති නිසා `ktls` අතරමිනි.
- පූර්ණ මතක පසුපස: `MockFs` ඩිරෙක්ටරි ගතික සහ ගොනු අන්තර්ගත සුරකින; `MockNet` බයිට වළල්ල මගින් ප්‍රවාහ අවසන්-කර්ත සම්බන්ධ කරන; දත්ත-පාරිග්‍රහවලට කාල-ප්‍රායෝගික යවන්න/ලබාගන්න, ප්‍රතිච්ඡාදන ඉවත්-කිරීම, සම්බන්ධිත යවන්න/ලබාගන්න (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL සහ විෂේෂ ප්‍රත්යස්ත-වාර්තා අංක සපයයි.
- මූල්‍යතාවයේ සංඥා අන්තර්ගත කිරීම: `SignalState` ධාවන ස්ථාන සරණ ලැයිස්තුවක් මගින් `MockSignal` නිරීක්ෂණය පවත්වා ගනී, `inject_signal` සහ `inject_signal_err` සංඥා භිතතියට අනුව ලොක්ස් සුරැකීමේ භාර දීම හා අවහස්ථාය අන්තර්ගත කරයි, අඛණ්ඩ `await` අතර සිදුවීම් අහිමි නොවන අතර, පද්ධතිය ප්‍රයෝජන හා පරමාණුක ආදේශ අවශ්‍ය නොවේ.
- අත්පත් කාලය: `MockClock` මෙහෙයුම් පද්ධතියේ කාලය ටිකා නොකරයි, පරීක්ෂා පෙරළය පියවරෙන් ප්‍රගන් කරයි, ධාවකයේ සෑම පියවරකම ස්ථිරයෙන් මිලිතත්තක් ඉදිරියට යයි.
- බීජය නැවතනු ලබන: එකම `ChaosCfg` බීජයෙන් එකම දෝෂ අනුඛේතියක් ඇති වේ, ගණක සහ බලකාය පිට වෙනස්කම් පියවරෙන් සසඳා බලන්න හැකිය.

## ගොනු ව්‍යුහය

| ගොනුව                    | අන්තර්ගතය                                                                                 |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | මොඩියුල නිෂ්කාශනය, විවෘත අතුරු මුහුණත භාණ්ඩ පිට මුල්ය වාහනයෙන්.                           |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` සහ ස්ටිනෝ භායා.                              |
| `src/clock.rs`           | `MockClock` සහ සෑම මිලිතත්තකම නැනෝ තත්ත අස්ථාවර.                                          |
| `src/wake.rs`            | `MockWake`, ට්‍රෙඩ්-ස්ථානීය බුදි ලියාපදිංචිය සහ ධාවක අංක.                                 |
| `src/signal.rs`          | `SignalState`, `MockSignal` සහ සංඥා ධාවන ස්ථාන සරණ ලැයිස්තුව.                                |
| `src/topo.rs`            | `MockTopo` සහ ස්ථිර 12 සැලකුම්කරු ව්‍යුහය.                                                |
| `src/fs/`                | `MockFs` පූර්ණ මතක ඩිරෙක්ටරි ගතික සහ `MockFile` හැන්ඩල්.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | `FsExtDriver` සහ `FsBulkDirDriver` හි මතක ක්‍රියාත්මක-කිරීම.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` සහ `MockUnboundSock`.              |
| `src/net_ext.rs`         | `NetExtDriver` හි විනිමය, උස්මැටි සහ හැශ්‍ය දත්ත පණිවිඩ。                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`、`ShmDriver` සහ `TtyDriver` අනුකරණය, එමෙන්ම `MockSpawnRecord` / `MockShm` / `MockRawGuard`。 |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`、`WatchDriver` සහ `UdsHandlePassDriver` අනුකරණය。 |
| `src/ext.rs`             | `ExtChaosCfg`、`ExtChaosStat` සහ විස්තාර දෝෂ ඇලවුම් ගණන්දර්ශක.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, මාන්‍ය කෘයාලයි සහ විවිධ අසමාන කාර්ය.                        |
| `examples/mock_chaos.rs` | සම්පූර්ණ ප්‍රදර්ශනය: භූගෝලය, බිස්-කොපි, අනුහාර, ගොනු, උරුම් බෆර්, පිට ප්‍රතිකරණය සහ කාලය. |

## භාවිතය සහ අතුරු මුහුණත

```rust
//! තනි ට්‍රෙඩයක් මත නිශ්චිත චාවුස් පසුපස ධාවනය කරයි: සිමියු ජාලය සොයා ගනී, දෙදෙනාගේ ශුන්ය-පිපිලීම යැවීම භාවිතා කරයි,
//! කෙරෆල් තවමත් බෆරය පවත්වාගෙන යන විට උතුරු අනුහස් කිරීම, සිමියු ගොනුව ස්ට්‍රීම් ලෙස සිමියු සොකටයට යවයි,
//! පවත්වා ගත් භායා ලබා ගැනීම් සහ 4KB ස්ලොට් පිටුව අසීරු කරයි.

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

/// නැවත නිර්මාණය කළ හැකි දෝෂ භායා ජීව.
const SEED: u64 = 0x5eed_cafe;
/// ශුන්ය-පිපිලීම ආකෘති දර්ශනයේ ප්‍රමාණය.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// සිමියු ගොනුවට ලියන ප්‍රමාණය.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// පවත්වා ගත් භායා ලබා ගැනීමට යවන ප්‍රමාණය.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// සිමියු මිලිසෙකක් සඳහා භායා ගණන.
const NS_PER_MS: u64 = 1_000_000;
/// පිටුව අසීරු ආකෘති දර්ශනයේ සැලැූ ස්ලොට් ගණන, හතරක් 4KB පිටුව වලට වඩා.
const BURST_CNT: usize = 130;

/// චක්‍ර පියවර අතරේ `fut` ස්කෘති කරයි, සම්පූර්ණ වන තුරු.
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

/// CPU 12ක්, නෝඩ් 2ක ජාලය සහ එකම නියුක්ලියස් තැන්දහිමි අඳිණිණි.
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

/// දෙදෙනාගේ ශුන්ය-පිපිලීම යැවීම සිදු කර එකම බෆරය ආපසු ලබා දෙයි.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // පළමු අවධිය: කෙරෆල් `MORE` යවයි සහ බෆරය රඳවා ගනී.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // දෙවන අවධිය: `NOTIF` උතුරු ඉතා දළ කර එකම බෆරය ආපසු ලබා දෙයි.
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

/// කෙරෆල් තවමත් බෆරය පවත්වාගෙන යන විට ශුන්ය-පිපිලීම උතුරු ඉවත් කරයි.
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

  // උතුරු මැකී ගියු, නමුත් ස්ලොට් තවමත් බෆරය පවත්වාගනී.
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

/// සිමියු ගොනුවට ලියයි, අවකාශය ලබා දෙයි සහ එය සිමියු සොකටයට ස්ට්‍රීම් ලෙස යවයි.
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

/// පවත්වා ගත් භායා ලබා ගැනීම ලබා ගනී සහ එනිජ්ජා කළ ආන්ද්‍රික ආයෝජනය ආගනී.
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

/// කිහිපයක් ස්ලොට් පිටු වැසුණු පසු, නිදහස් පිටු වෙන්කර දෙන පිටුවට ආපසු යවයි.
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
  // නැවත ලබා ගත් පිටු වැඩුණු සම්පූර්ණ කිරීම් ලැබී ඉවත් වන තුරු මැරී.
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

/// ඔත්තල් දෙකක් කියවයි සහ ධාවක කාලය හස්තකර්මයෙන් ධාවනය කරයි.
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

/// චාවුස් ඉන්ජිනේ ගනුදෙනු කරන ගණක ඩීනිමිටි ඇරිණිණි.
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

පූර්ණ ව්‍යාප්ත කළ හැකි දර්ශනය [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) වල බලන්න.

## අතුරු මුහුණත

### ධාවකය සහ වේදිකාව

`MockPlatform` `Platform` ක්‍රියාත්මක කරයි: `probe_topo` `MockTopo` ආපසු ලබා දේ, `new_driver` ධාවකය සහ බුදි හැතල් ආපසු ලබා දේ; සම්බන්ධ වර්ග `Topo`, `Wake` සහ `Driver` පිළිවෙලින් `MockTopo`, `MockWake` සහ `MockDriver`.

`MockDriver` සම්පූර්ණ පරීක්ෂා පෙරළ තත්ත්වය රඳවා ගනී, එය උරණා කළ ට්‍රෙඩ් එකේ මිස නොව භාවිතා කළ නොහැක.

- `new` / `with_chaos`：`DriverCfg` අනුව ස්ථාවර ඩ්‍රයිවරයක් නිර්මාණය කරයි, නැතහොත් පැහැදිලි කැලඹීම් සැකසුමක් ද එක් කරයි; දෙකම `Rc<Self>` සහ `MockWake` ආපසු ලබා දෙයි. අවලංගු `DriverCfg` ජ්‍යාමිතිය, ඕනෑම ඩ්‍රයිවර් තත්ත්වයක් ලියාපදිංචි කිරීමට පෙර `InvalidInput` මඟින් ප්‍රතික්ෂේප කරයි.
- `tick`: අවකාලීන පෙරළය ඉතිරි ලැස්ට් එකට යවයි සහ එක් පියවරක් ප්‍රගන් කරයි, මෙම පියවරේදී සම්පූර්ණ වූ සංචාලන ගණන ආපසු ලබා දේ.
- `advance_clock` / `now_ns`: අත්පත් ප්‍රගන්ය හෝ අනුකරණ කාලය කියවයි.
- `chaos_stat`: ගණක ස්නැප්ෂොට් එක ලබා ගනී.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: ඉතිරි බලකාය ගණන, 4KB පිට ගණන, ජන නිර්ධාතූ සහ සංචිත ප්‍රතිකරණ පිට ගණන.
- `raw_wait_slot_cnt`：මුල් සූදානම් බලා සිටීමේ ස්ලොට් සංඛ්‍යාවයි; ශුන්‍ය වූ විට ස්ලොට් කිසිවක් අතුරුදන් නොවීය යන්න දැක්වේ.
- `tcp_pair` / `uds_pair`: සම්බන්ධ වූ ස්‍රාව අග්‍ර දෙකක් නිර්මාණය කරයි.
- `set_direct_io`: අවුද් අවුද් විවෘත කිරීම් පිළිගනීද යන්න තෝරා ගනී.
- `take_wake_cnt` / `take_wake_record`: ස්ථානීය බුදි ලියාමැටි කියවා ශුන්‍ය කරයි; අනෙක් එක අවසන් වරට අයිතිකරු ට්‍රෙඩ් මගින් `wake_from_core` මගින් ලියාපදිංචි කරන මුල ප්‍රභව කෝර් එක ද එකවර ආපසු ලබා දේ.
- `Clock` ක්‍රියාත්මක කරයි: `now_ns` අනුකරණ කාලයට යවයි.
- `IoDriver` ක්‍රියාත්මක කිරීම: `flush_submit` තහවුරු කළ කෘයාලයි මාරු කරයි, `submit_wait` එකම නිශ්චිත පියවර ධාවනය කර `timeout` නොසලකා සිදු කරයි, `reclaim_idle` ක්ෂණිකව නිදහස් පිටු නැවත ලබා ගනී, `local_wake` මෙම චක්‍රයට අවුද් දැනුම් දීමේ හැසිරවීමක් ආපසු දෙයි. mock සත්‍ය ට්‍රෙඩ් පාවතා නොකරයි: ජාල සහ ගොනු තත්ත්වය සියලුම ප්‍රාප්තික ට්‍රෙඩයට අයත් වේ, පියවර දෙක අතර මාන්‍ය සම්පූර්ණ කිරීමට හැකි බාහිර මූලාංශයක් නොමැත; දුරස්ථ දැනුම් දීම ප්‍රාප්තික ට්‍රෙඩයට `unpark` පමණක් සිදු කරයි, නිරීක්ෂණය කිරීමට සත්‍ය park අවශ්‍යයි. සත්‍ය ආර්තනතාව නිශ්චිතතාවය බිඳ දමයි සහ Miri පරීක්ෂා කිරීමට බැරි කරයි, නිසා රැඳීමේ අර්ථය අදිත්තා සම්පූර්ණය ස්කෘති කර නැවත ධාවනය කිරීම භාවිතා කළ යුතුය, කෙරෆල් `submit_wait` ආර්තනතාවේ අර්ථය ලෙස නොව.
- `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` සහ `FsDriver` ද එකවර ක්‍රියාත්මක කරයි, ගොනු සහ සොකට් ඉල්ලීම් එකම ඉතිරි ලැස්ට් එකට යවයි.

### චෝස් වින්‍යාසය සහ ගණක

`ChaosCfg` දෝෂ භාගය විස්තර කරයි, ප්‍රතිශත ක්ෂේත්‍ර `with_*` ක්‍රියාමාර්ග මගින් සැකසූ විට 100 දක්වා කපයි.

- `seed`: නැවතනු ලබන අහම්බ අනුඛේතියේ බීජය.
- `reorder_pct`: සම්පූර්ණ අවපෝර්ණ ප්‍රතිශතය.
- `short_io_pct`: සම්ප්‍රේෂණ කපා හරින ප්‍රතිශතය.
- `short_max_len`: කෙටි සම්ප්‍රේෂණයේ උපරිම බයිට ගණන.
- `enobufs_pct`: විධායක බෆර් ආධාරණය අසාර්ථක වන ප්‍රතිශතය.
- `zc_notif_delay_max`：ශූන්‍ය කොපි නිවේදනයට පෙර උපරිම වහිපීන තාල සංඛ්‍යාව, වර්ගය මගින් ශූන්‍ය නොවන බව සහතික වේ.
- `stale_cqe_pct`: පසුබැසි සම්පූර්ණ අත්තිනි වන ප්‍රතිශතය.
- `reclaim_every_tick`: සෑම කීයක් වන පියවරකදී හිස් පිට ප්‍රතිකරණය කරයිද, ශුන්‍ය නම් අක්‍රීයයි.
- `new`: සැනසිම වින්‍යාසය, දෝෂ ඉන්ජෙක්ට් නොකරයි; `Default` `new(0)` ට සමාන වේ.
- `stress`: ඉහළ තීව්‍රත්වයේ වින්‍යාසය, අවපෝර්ණ 40%, කෙටි සම්ප්‍රේෂණ 35%, කෙටි සම්ප්‍රේෂණ උපරිම 64 බයිට, හානිය 15%, දැනුම් විලම්බය පියවර 3, පසුබැසි 30%, පියවර 16 කදී ප්‍රතිකරණය.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: එකින් එක අදාළ ක්ෂේත්‍ර ආවරණ කරයි.

`ChaosStat` ගණක ඩීනිමිටි තබා ගනී: `submit_cnt` සැලැූ ගණන, `complete_cnt` සම්පූර්ණ කළ ගණන, `reorder_cnt` අනුපිළිවෙලින් නොවන ගණන, `short_io_cnt` කෙටි සම්ප්‍රේෂණ ගණන, `enobufs_cnt` ආන්ද්‍රික සිදුවීම් ගණන (පුළුඟි ආන්ද්‍රික සහ එනිජ්ජා ආන්ද්‍රික දෙකම ගණනයට ඇතුළත්), `zc_more_cnt` `MORE` සහිත මුල් සම්පූර්ණ කිරීම් ගණන, `zc_notif_cnt` දැනුම් දීමේ සම්පූර්ණ කිරීම් ගණන, `cancel_cnt` ගමනේ අතරේ ඉවත් කළ කාර්ය ගණන, `orphan_drop_cnt` විමුක්ත කළ මුදුනු ස්ලොට් ගණන (සම්පූර්ණ කිරීම් විට විමුක්ත කළ මුදුනු ස්ලොට් සහ ඕනෑම ට්‍රෙඩය විසුරුනු විට විමුක්ත කළ මුදුනු අග්‍ර දෙකම ගණනයට ඇතුළත්), `stale_cqe_injected_cnt` එනිජ්ජා කළ වැඩුණු සම්පූර්ණ කිරීම් ගණන, `stale_cqe_ignored_cnt` ඉවත් කළ වැඩුණු සම්පූර්ණ කිරීම් ගණන, `reclaim_page_cnt` නැවත ලබා ගත් පිටු ගණන.

`is_enobufs` දෝෂය එනිජ්ජා කළ ආන්ද්‍රික ද යන්න තීරණය කරයි: `OutOfMemory` ලෙස වර්ගීකරණය කර, පද්ධතියේ කේතය එනිජ්ජා සලකුණ `105` වෙයි. දෝෂය අගය ශුන්ය වෙන්කර දීම, පුළුඟි ආන්ද්‍රික සහ එනිජ්ජා ආන්ද්‍රික එකම දෝෂය ආපසු දෙයි.

### භූගෝලය

`MockTopo` NUMA නොගෙන 2 නෝඩ් අනුකරණය කරයි, සෑම නෝඩයකම ප්‍රායෝගික කොර් 2 සහ ඉන්-ඊෆිෂියන්ටි කොර් 2 ඇත, සෑම ප්‍රායෝගික කොර් එකකම සුපර්-ථ්‍රෙඩ් එකතුකම් 2 ඇත, සම්පූර්ණයෙන් තාර්කික සැලකුම්කරු 12.

- `new` / `with_cpu_li` / `Default`: අපරිවර්තන ව්‍යුහය නිර්මාණය කරයි, හෝ ටිකකරු ලබා දෙන සැලකුම්කරු ලැස්ට් එකෙන් නිර්මාණය කරයි.
- `reset_pin`: දෘශ්‍ය ට්‍රෙඩ් එකේ අදාළ බන්ධනය ලියාමැටි මකයි.
- `Topology`: `probe` ස්ථිර ව්‍යුහය ආපසු ලබා දේ, `allowed_cpu_li` සැලකුම්කරු ලැස්ට් එක දක්වයි, `pin_current` දෘශ්‍ය සැලකුම්කරු ලියාපදිංචි කරයි, `pin_verify` ලියාමැටි සත්‍යාපනය කරයි.

### බුදිකිරීම

`MockWake` ට්‍රෙඩ්-අතුරු බුදි හැතල් එකකි, `RemoteWake` ක්‍රියාත්මක කරයි.

- `wake` / `wake_from_core`: අයිතිකරු ට්‍රෙඩ් එකේ ගණක එකතු කරයි, `wake_from_core` මුල ප්‍රභව කෝර් එක ද ලියාපදිංචි කරයි; අනෙක් ට්‍රෙඩ් එකක දෙදෙනාම `Thread::unpark` ක්‍රියාමාර්ගය පමණක් හඹයි, ලියාපදිංචි ලැස්ට් එක වෙනස් නොකරයි.
- ධාවකය විනාශ වූ පසුව එන බුදි ලියාපදිංචි ව්‍යුහය නැවත නිර්මාණය නොකරයි, ට්‍රෙඩ්-ස්ථානීය ලියාපදිංචි ලැස්ට් එක රැඳ නොවේ.
- `MockDriver::take_wake_record` ගණක සහ අවසාන මුල ප්‍රභව කෝර් කියවා ශුන්‍ය කරයි; `take_wake_cnt` ගණක පමණක් ආපසු ලබා දේ, එලෙසම ලියාමැටි ශුන්‍ය කරයි.

### කාලය

`MockClock` මෙහෙයුම් පද්ධතියේ කාලය ටිකා නොකරන මොනෝටෝනික කාලයකි.

- `new`: ශුන්‍ය අවස්ථාවේදී නවතා ගනී.
- `now_ns` / `tick_cnt`: දෘශ්‍ය නැනෝ තත්ත සහ සිදු වූ පියවර ගණන.
- `advance` / `advance_ns`: කාල අන්තරය හෝ නැනෝ තත්ත සංඛ්‍යාවෙන් ප්‍රගන් කරයි, සංතෘප්ත එකතු කිරීම.
- `step_tick`: දෘශ්‍ය නැනෝ තත්ත සංඛ්‍යාවක් ප්‍රගන් කරයි සහ පියවර ගණන එකක් එකතු කරයි.
- `Clock::now_ns`: නිසි ක්‍රියාමාර්ගය සමාන නාමයක්, එම කියවීමට යවයි.

### ගොනු පද්ධතිය

`MockFs` `FsDriver` හි පසුපිට පිරිසිදු මතක ක්‍රියාත්මකයයි: මුල් නිර්දිතය `/`, පාඨමාර්ග `/` සහ `\` වලින් බෙදයි සහ `.` සහ `..` විසඳයි, විවෘත ගොනු එකක් සෑම හැතල් එකක් සමඟ සම්බන්ධ වේ, නිර්දිත ලැස්ට් නාම අනුව සකසයි. `MockFile` අංක සහිත හැතල් එකකි, `Debug` ක්‍රියාත්මක කරයි.

- තිරනා විට `direct`、`create`、`create_new` සහ `truncate` පරීක්ෂා කරයි; මව් පථය ඩිරෙක්ටරියක් විය යුතුය. අනන්‍ය නිර්මාණයකදී දැනටමත් භාවිතයේ පවතින නමක් (අතරමඟ සිටින සිම්බොලික් සබැඳි ඇතුළුව) හමු වුවහොත් `AlreadyExists` ආපසු ලබා දෙයි; අවසාන කොටසේ සබැඳියක් අනුගමනය නොකරයි.
- එක් කිරීම සඳහා පමණක් තිරනා විට ලේඛන අයිතිය ලැබේ; ලේඛනය සෑම විටම ගොනුවේ අවසානයට සිදු වේ; නව ගොනුවක් නිර්මාණය කිරීමේදී කැඳවුම්කරු සපයන අවසර බිටු භාවිත කරන අතර, පෝෂකයේ umask යොදන්නේ නැත; නැවත තිරනා විට තිබූ අවසර වෙනස් නොවේ.
- කියවීම සහ ලේඛනය සඳහා තිරනා විට තෝරාගත් ආකාරය අනුව අවසර පරීක්ෂා කරයි; එක් කිරීමෙන් ලේඛනය ගොනුවේ අවසානයට සිදු වේ; ශුන්‍ය නොවන ලේඛනයක් ගොනුව ශුන්‍යයෙන් පුරවා විස්තාරණය කරයි; ශුන්‍ය ලේඛනයක් ශුන්‍යය ආපසු ලබා දෙන අතර, දිග සහ කාල මුද්‍රාව නොවෙනස්ව පවතී; `file_alloc` ධාරිතාව පමණක් වෙන් කරයි; `file_set_len` දිග සකසයි; ලිපිකාණ්ඩ අවකාශය ඉක්මවන දිග ප්‍රතික්ෂේප වන අතර, වෙන් කිරීම අසාර්ථක වුවහොත් මතක හිඟයක් ආපසු ලබා දෙයි.
- ලියාපදිංචි කරන ලද මුල් හැන්ඩ්ල්, ලියාපදිංචි කළ විට තිබූ තිරනා ආකාරය සහ inode ජීවත් පවතින තුරුම පවත්වා ගනී; එය එක් වරක් පමණක් අත්පත් කරගත හැකි අතර, අත්පත් කරගැනීමෙන් පසු සම්පූර්ණ කිරීම මඟින් මුල් ඉන්නේක්ෂණය නිදහස් කරයි.
- නිර්දිත ක්‍රියාමාර්ග නිර්මාණය, පරිමාණ-පෘනේ නිර්මාණය, ගොනු මකා දැමීම, හිස් නිර්දිත මකා දැමීම, නැමුණු වෙනස් කිරීම, නිර්දිත සමමුග්ධාව සහ ලැස්ට් ඇතුළත වේ; මුල් නිර්දිත මකා නොදැමිය හැකි හෝ නැමුණු වෙනස් නොකළ හැක, නැමුණු වෙනස් නැමුණු තම පුත්‍ර වර්ෂාවට ගෙනයාම නොවේ.
- පාඨමාර්ගය නීතියක UTF-8 නොවන විට, පරාසය ලාංචික භාරය පත් වන විට, නිර්දිත හිස් නොවන විට අදාළ `io::ErrorKind` වලට සම්බන්ධ කරයි.

`FsDriver` හි සම්බන්ධිත වර්ගය `File` `MockFile` වේ, ක්‍රියා `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, සහ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver` හි `send_file_raw` අනුකරණ ගොනුවෙන් නිශ්චිත පරාසය කියවා ස්‍රාව අග්‍රයට ලියයි, සැබෂ බයිට ගණන ආපසු ලබා දේ.

### බෆර් පූලය සහ සොකට්

`MockBufPool` `NetDriver::buf_pool_new` මගින් නිර්මාණය වේ, නීතියක රිසමාන ශුන්‍ය-ආරම්භක ඛණ්ඩ ගණනක් ගබඩා කරයි.

- `total_cap` / `buf_len` / `free_cnt`: ඛණ්ඩ සම්පූර්ණ ගණන, සෑම ඛණ්ඩයකම බයිට ගණන සහ දෘශ්‍ය හිස් ගණන.
- කුඩා කොටස ලබා ගැනීම අසාර්ථක වුවද `ENOBUFS` වාර්තා කරයි, එනිජ්ජා ආන්ද්‍රික ද එකම දෝෂයට යයි; `buf_acquire` සහ පවත්වා ගත් භායා ලබා ගැනීමේ සියලුම මාර්ග එකම එනිජ්ජා ගණක ඩීනිමිටි පිළීවෙල කරයි, නිසා UDP පවත්වා ගත් භායා ලබා ගැනීමේ පුළුඟි ආන්ද්‍රික mock වලදී ද සෑහෙන පෙනේ.
- `MockManagedBuf` උරුම් කළ ඛණ්ඩයකි: `as_slice` ආරම්භක අගයලි ඉදිරිපස දක්වයි, `cap` සම්පූර්ණ ඛණ්ඩ ඉඩකඩ දක්වයි, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` සහ `SetLen` ක්‍රියාත්මක කරයි; විනාශ වන විට ඛණ්ඩ පූලයට ආපසු දේ.

`MockSock` ධාවකයට ලියා ඇති සොකට් හැසිරවීමකි. `MockUnboundSock` ධාවකය විවෘත කළ නමුත් සිද්ධි චක්‍රයට ආපසු නොලබා දුන් හැසිරවීමකි; `sock_adopt` ධාවකය සහ ප්‍රාප්තික ට්‍රෙඩය තහවුරු කරයි, බාහිර හැසිරවීම් `Unsupported` වාර්තා කරයි; පිළිගත් නමුත් මුදුනු නොකළ හැසිරවීම් මෙම ට්‍රෙඩයේ හෝ වෙනත් ට්‍රෙඩයේ විසුරුනු විට, අග්‍ර අංකය ධාවකයේ බෙදාහැරුණු විමුක්ත කෘයාලයි වෙත ලියයි, ධාවකයේ ඊළඟ පියවරේ විමුක්ත කෙරේ, `UnboundSock` හි `Send` සහ රේඛීය හැකියා ගැලපුමට අනුව.

`NetDriver` හි ක්‍රියාමාර්ග ඇතුළත `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` සහ `sock_close`, ප්‍රායෝගික සොකට් වලින් උරුම් කරන ක්‍රියාමාර්ග දෙක `Unsupported` ආපසු ලබා දේ.

`TcpDriver` විසින් `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` සහ `tcp_shutdown` ආවරණය කරයි; `tcp_connect_with` පළමුව සම්බන්ධ වී පසුව බෆරය යවයි. වයිල්ඩ්කාඩ් සවන්දීමකින් පිළිගන්නා සම්බන්ධතාවල ස්ථානීය ලිපිනය ලෙස පාරිභෝගිකයා ක්‍රමාංකනය කරන ඉලක්කය භාවිත කරයි; තාවකාලික පෝට් අවසන් වූ විට බයින්ඩ් කිරීම `AddrInUse` වාර්තා කරයි. `listen` කැඳවීමක් නොකළ ස්ට්‍රීම් සොකට් එකක accept ක්‍රියාත්මක කළහොත් `InvalidInput` සමඟ සම්පූර්ණ වේ.

`UdpDriver` ආවරණය කරන්නේ `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`、`udp_recv_from`、`udp_recv_connected`、`udp_recv_meta_from`、`udp_recv_batch`、`udp_send_to`、`udp_send_connected`、`udp_send_batch` සහ `udp_send_gso` වලට, එසේම අ-අහීන `try_recv_from`、`try_recv_connected`、`try_send_to`、`try_send_connected`、`try_recv_batch`、`try_send_batch` සහ `try_send_gso` වලට. `udp_recv_meta_from` සහ බැච් මාර්ග එකම දත්ත වාර්තා කරයි: `len` ලැබුණු බෆරයේ ධාරිතාව ඉක්මවා නොයා, `truncated` පැකට් ආකෘති කළ බව ලකුණු කරයි, කොටසේ ප්‍රමාණය සහ ECN පිට් මුල් ආකාරයෙන් රඳි; මූලික `udp_recv_managed_from` `buf_acquire` මගින් බ්ලොක් ලබා ගනී, අන්ය කළමනාකරණ බ්ලොක් ලැබීම් සමඟ සිඟවීම ඇලවුම බෙදා ගනී. මූලික කොටස් ප්‍රතිපූර්ණය බයිට් 1472 වන අතර, පැකට් තාත්කාලික ප්‍රවේශ 50000 සිට බෙදා හරින අතර, සිඟවන විට බයිඞ් `AddrInUse` වාර්තා කරයි.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` සහ `uds_shutdown` ආවරණ කරයි; පාඨමාර්ග අනුඛේතිය එකම පාඨමාර්ගයට එක් වරක් පමණක් බන්ධනය කළ හැකි බව තහවුරු කරයි, ස්ථානීය ලෙකනය අනිශ්චිත ලෙකනයෙන් නිරූපණය කරයි.

### අර්වඪ සිමියුලය ප්‍රසාරණය

- `ExtChaosCfg` සහ `ExtChaosStat`: වලාවලීන් අධීක්ෂණය අධිපූරණය (`watch_overflow_pct`), අවිවිධාන ගෝඩාමය (`watch_reorder_pct`), බයිට ලොක් ගැටුම (`lock_conflict_pct`), UDS හැන්ඩල් කූටා ඉහළම මාත්‍රාව (`handle_quota_cap`), ආණ්ඩු පණිවිඩ කපාදැමීම (`cmsg_trunc_pct`) වෙන වෙනම අන්තර්ගත කිරීම.
- ආවරණ ගුප්‍රේෂණය: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, ඉවහල් කොන්, මෘදු කොන්, පරාස ලොක්, කාල මුද්‍රණ හා දෛශික කියවීම/ලියවීම), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` සහ `TtyDriver`, සියල්ලම තනි-නියුක්ලියස් පද්ධතිය ප්‍රයෝජන නොවන ආකාරයට පවතින අතර Miri දැඩි පරීක්ෂණවලට උර්ණාත්මක වේ.
- අදාළ හැන්ඩ්ල්: `MockDirWatch`、`MockMountWatch`、`MockShm`、`MockSignal`、`MockRawGuard`; `MockDriver::proc_record` pid එකේ `MockSpawnRecord` ආපසු ලබා දෙන අතර, වැඩසටහන, පරාමිතී, පරිසර, වැඩ ගූඩි, උරث හැන්ඩ්ල්, ඉදිරිපත් කළ සංඥා සහ ලං තත්ත්වය සටහන් කරයි.

## කාර්යසාධන අගයනය විස්තර

${ ./bench/detail.md }
