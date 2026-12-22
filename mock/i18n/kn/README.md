# hio_mock

hio ನ ನಿರ್ಣಯಾತ್ಮಕ ಕೆಯಾಸ್ ಬ್ಯಾಕ್‌ಎಂಡ್, ಏಕ-ಕೋರ್ ಈವೆಂಟ್ ಲೂಪ್‌ಗೆ ಮರುಉತ್ಪಾದಿಸಬಹುದಾದ ಫಾಲ್ಟ್ ಇಂಜೆಕ್ಷನ್, ಸಂಪೂರ್ಣ ಮೆಮೊರಿ-ಆಧಾರಿತ ಫೈಲ್‌ಸಿಸ್ಟಮ್ ಮತ್ತು ನೆಟ್‌ವರ್ಕ್, ಹಾಗೂ ಕೈಯಾರೆ ಮುಂದುವರಿಸಬಹುದಾದ ಗಡಿಯಾರವನ್ನು ಒದಗಿಸುತ್ತದೆ. ಇದು completion-ಆಧಾರಿತ ಕಾರ್ಯಾಚರಣೆಗಳ submission, completion, cancellation ಮತ್ತು reclamation ಅನ್ನು ಒಂದೇ ಟೆಸ್ಟ್ ಲೂಪ್‌ನಲ್ಲಿ ಇರಿಸುತ್ತದೆ; ಹೀಗೆ ನಿಜವಾದ ಕರ್ಣೆಲ್ ಇಲ್ಲದಿದ್ದರೂ ಶೂನ್ಯ-ನಕಲು, ಬಫರ್ ಲೀಸಿಂಗ್ ಮತ್ತು ಪುಟ ಮರುಸಂಗ್ರಹಣೆಯ ಮಾರ್ಗಗಳನ್ನು ಪದೇ ಪದೇ ಪರಿಶೀಲಿಸಬಹುದು.

## ಕಾರ್ಯಕ್ಷಮತೆ ಮೌಲ್ಯಮಾಪನ

${ ./bench.md }

## ಪ್ರಮುಖ ಲಕ್ಷಣಗಳು

- ಏಕ-ಕರ್ಣ fault injection: ಎಲ್ಲಾ operations ಒಂದೇ thread ನ driver ನಲ್ಲಿ queue ಆಗಿ, seed ಪ್ರಕಾರ out-of-order completion, short transfer, managed buffer exhaustion ಮತ್ತು late completion ಇನ್‌ಜೆಕ್ಟ್ ಮಾಡಲಾಗುತ್ತದೆ.
- Paged slot table: `PagedSlab` 4KB pages ನಲ್ಲಿ 64 in-flight slots ಅನ್ನು ಹೊಂದಿರುತ್ತದೆ, ಸಂಪೂರ್ಣ ಖಾಲಿ pages exponential moving average water mark ಪ್ರಕಾರ periodic reclaim ಅಥವಾ manual reclaim ಸಮಯದಲ್ಲಿ release ಆಗುತ್ತವೆ; reclaim ಮಾಡುವಾಗ `gen_floor` ಏರುತ್ತದೆ, late completion ಗಳು reused slots ಗಳನ್ನು hit ಮಾಡುವುದಿಲ್ಲ.
- ಎರಡು-ಹಂತದ ಶೂನ್ಯ-ನಕಲು: `tcp_send_zc` ಮೊದಲು `MORE` ಹೊಂದಿರುವ completion ಅನ್ನು ಸ್ವೀಕರಿಸುತ್ತದೆ; ಬಫರ್ ಇನ್ನೂ ಕರ್ಣೆಲ್‌ನ ವಶದಲ್ಲಿರುತ್ತದೆ. ನಂತರ `NOTIF` ಕಾರ್ಯವನ್ನು ಎಬ್ಬಿಸಿ ಅದೇ ಬಫರ್ ಅನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ. ಕಾರ್ಯವನ್ನು ಕೈಬಿಟ್ಟಾಗ, `hio_slab::RawGuard` ಟೋಕನ್ ಮಾಲೀಕತ್ವವನ್ನು ಸ್ಲಾಟ್‌ನಲ್ಲೇ ಉಳಿಸುತ್ತದೆ ಮತ್ತು ಅಧಿಸೂಚನೆ ಬಂದಾಗ ಮಾತ್ರ ಅದನ್ನು ಬಿಡುಗಡೆ ಮಾಡುತ್ತದೆ.
- ಸಾಮರ್ಥ್ಯದ ಹೊಂದಾಣಿಕೆ: `cap()` ನಿಜವಾಗಿ ಅನುಷ್ಠಾನಗೊಂಡಿರುವ ಸಾಮರ್ಥ್ಯಗಳನ್ನು ಮಾತ್ರ ಘೋಷಿಸುತ್ತದೆ. ಮೆಮೊರಿ ನೆಟ್‌ವರ್ಕ್‌ನಲ್ಲಿ ಕರ್ಣೆಲ್ TLS ಡಿಸ್ಕ್ರಿಪ್ಟರ್‌ಗಳಿಲ್ಲ, ಆದ್ದರಿಂದ `ktls` false ಆಗಿರುತ್ತದೆ.
- ಶುದ್ಧ ಮೆಮೊರಿ ಬ್ಯಾಕೆಂಡ್: `MockFs` ಡೈರೆಕ್ಟರಿ ವೃಕ್ಷ ಮತ್ತು ಫೈಲ್ ವಿಷಯಗಳನ್ನು ಉಳಿಸುತ್ತದೆ; `MockNet` ಬೈಟ್ ರಿಂಗ್‌ಗಳ ಮೂಲಕ ಸ್ಟ್ರೀಮ್ ಅಂಚುಗಳನ್ನು ಸಂಪರ್ಕಿಸುತ್ತದೆ; ಡೇಟಾಗ್ರಾಂ‌ಗಳು ಸಮೂಹ ಪ್ರಸರಣ-ಸ್ವೀಕಾರ, ಸೆಗ್‌ಮೆಂಟೇಶನ್ ಅನ್‌ಲೋಡ್, ಸಂಪರ್ಕಿತ ಪ್ರಸರಣ-ಸ್ವೀಕಾರ (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL ಮತ್ತು ಸ್ಪಷ್ಟ ಸಂಕೋಚನ ಅಧಿಸೂಚನೆ ಬಿಟ್‌ಗಳನ್ನು ಬೆಂಬಲಿಸುತ್ತವೆ.
- ಆವರಣ ಸ್ಥಿತಿ ಸಿಗ್ನಲ್ ಮುಳಿಗೊಳಕೆ: `SignalState` ಸ್ಲಾಟ್ ಫ್ರೀ ಲಿಸ್ಟ್ ಬಳಸಿ `MockSignal` ವೀಕ್ಷಕಗಳನ್ನು ನಿರ್ವಹಿಸುತ್ತದೆ, `inject_signal` ಮತ್ತು `inject_signal_err` ಸಿಗ್ನಲ್ ಬಿಟ್‌ಮ್ಯಾಪ್ ಪ್ರಕಾರ ಲ್ಯಾಚ್ ಮಾಡಿದ ಪ್ರದಾನ ಮತ್ತು ದೋಷಗಳನ್ನು ಒದಗಿಸುತ್ತವೆ, ಅನುಕ್ರಮ `await` ಗಳ ನಡುವೆ ಘಟನೆ ನಷ್ಟವಿಲ್ಲ, ವ್ಯವಸ್ಥೆ ಕರನಗಳೂ ಪರಮಾಣು ಸೂಚನೆಗಳೂ ಅಗತ್ಯವಿಲ್ಲ.
- Manual clock: `MockClock` OS time ಓದು ಮಾಡುವುದಿಲ್ಲ, test loop ಪ್ರತೀ step ನಲ್ಲಿ forward ಮಾಡುತ್ತದೆ, driver ಪ್ರತೀ step ನಲ್ಲಿ fixed 1 millisecond forward ಆಗುತ್ತದೆ.
- Seed-reproducible: ಒಂದೇ `ChaosCfg` seed ಒಂದೇ fault sequence ಉತ್ಪಾದಿಸುತ್ತದೆ, counters ಮತ್ತು slot page changes ಪ್ರತಿ iteration ನಲ್ಲಿ compare ಮಾಡಬಹುದು.

## file layout

| file                     | content                                                                                      |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | module exports, ಎಲ್ಲಾ public interfaces package root ನಿಂದ import ಆಗುತ್ತವೆ.                   |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` ಮತ್ತು ಯಾದೃಚ್ಛಿಕ ಸ್ಟ್ರೀಮ್.                              |
| `src/clock.rs`           | `MockClock` ಮತ್ತು millisecond-ನಿಂದ nano constant.                                            |
| `src/wake.rs`            | `MockWake`, thread-local wake registration ಮತ್ತು driver number.                              |
| `src/signal.rs`          | `SignalState`, `MockSignal` ಮತ್ತು ಸಿಗ್ನಲ್ ಸ್ಲಾಟ್ ಫ್ರೀ ಲಿಸ್ಟ್.                                |
| `src/topo.rs`            | `MockTopo` ಮತ್ತು fixed 12-processor layout.                                                  |
| `src/fs/`                | `MockFs` ಶುದ್ಧ ಮೆಮೊರಿ ಡೈರೆಕ್ಟರಿ ವೃಕ್ಷ ಮತ್ತು `MockFile` ಹ್ಯಾಂಡಲ್‌ಗಳು.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | `FsExtDriver` ಮತ್ತು `FsBulkDirDriver`‌ಗಳ ಮೆಮೊರಿ ಅನುಷ್ಠಾನಗಳು.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ಮತ್ತು `MockUnboundSock`.              |
| `src/net_ext.rs`         | `NetExtDriver`‌ನ ಸೂಕ್ತೀಕರಣ, ಪೀಕಿಂಗ್ ಮತ್ತು ಹ್ಯಾಶ್ ಡೇಟಾಗ್ರಾಂ‌ಗಳು.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` ಮತ್ತು `TtyDriver` ಅನುಕರಣಗಳು, ಹಾಗೂ `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` ಮತ್ತು `UdsHandlePassDriver` ಅನುಕರಣಗಳು. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` ಮತ್ತು ವಿಸ್ತೃತ ದೋಷ-ಇಂಜೆಕ್ಷನ್ ಎಣಿಕೆಗಳು.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, ಕಾರ್ಯಾಚರಣೆಯ ಕ್ಯೂಗಳು ಮತ್ತು ವಿವಿಧ ಅಸಿಂಕ್ ಕಾರ್ಯಗಳು.                        |
| `examples/mock_chaos.rs` | complete demo: topology, zero-copy, cancel, files, leased buffers, page reclaim ಮತ್ತು clock. |

## usage ಮತ್ತು interface

```rust
//! ಏಕ ಥ್ರೆಡ್‌ನಲ್ಲಿ ನಿರ್ಣಯಾತ್ಮಕ ಕೆಯಾಸ್ ಬ್ಯಾಕ್‌ಎಂಡ್ ಅನ್ನು ಚಲಾಯಿಸುತ್ತದೆ: ಅನುಕರಿತ ಟೊಪೊಲೊಜಿಯನ್ನು ಪರಿಶೀಲಿಸಿ, ಎರಡು-ಹಂತದ ಶೂನ್ಯ-ನಕಲಿನಿಂದ ಕಳುಹಿಸಿ,
//! ಕರ್ಣೆಲ್ ಇನ್ನೂ ಬಫರ್ ಅನ್ನು ಹಿಡಿದಿರುವಾಗ future ಅನ್ನು ರದ್ದುಗೊಳಿಸಿ, ಅನುಕರಿತ ಫೈಲ್ ಅನ್ನು ಅನುಕರಿತ ಸಾಕೆಟ್‌ಗೆ ಸ್ಟ್ರೀಮ್ ಮಾಡಿ,
//! ನಿರ್ವಹಿತ ಸ್ವೀಕರಣದ ಬಫರ್‌ಗಳನ್ನು ಲೀಸ್ ಮಾಡಿ 4KB ಸ್ಲಾಟ್ ಪುಟಗಳನ್ನು ಕುಗ್ಗಿಸುತ್ತದೆ.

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

/// ಮರುಉತ್ಪಾದಿಸಬಹುದಾದ ಫಾಲ್ಟ್ ಸ್ಟ್ರೀಮ್‌ಗಾಗಿ ಸೀಡ್.
const SEED: u64 = 0x5eed_cafe;
/// ಶೂನ್ಯ-ನಕಲು ಡೆಮೊದ ಪೇಲೋಡ್.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// ಅನುಕರಿತ ಫೈಲ್‌ಗೆ ಬರೆಯುವ ಪೇಲೋಡ್.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// ನಿರ್ವಹಿತ ಸ್ವೀಕರಣಕ್ಕೆ ನೀಡುವ ಪೇಲೋಡ್.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// ಒಂದು ಅನುಕರಿತ ಮಿಲಿಸೆಕೆಂಡ್‌ನಲ್ಲಿರುವ ನ್ಯಾನೋಸೆಕೆಂಡ್‌ಗಳ ಸಂಖ್ಯೆ.
const NS_PER_MS: u64 = 1_000_000;
/// ಪುಟ-ಕುಗ್ಗಿಸುವ ಡೆಮೊದಲ್ಲಿ ಸಲ್ಲಿಸುವ ಸ್ಲಾಟ್‌ಗಳ ಸಂಖ್ಯೆ; ಎರಡು 4KB ಪುಟಗಳಿಗಿಂತ ಹೆಚ್ಚು.
const BURST_CNT: usize = 130;

/// ಪೂರ್ಣಗೊಳ್ಳುವವರೆಗೆ ಲೂಪ್ ಹೆಜ್ಜೆಗಳ ನಡುವೆ `fut` ಅನ್ನು ಪೋಲ್ ಮಾಡುತ್ತದೆ.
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

/// 12 CPUಗಳು, ಎರಡು ನೋಡ್‌ಗಳ ಟೊಪೊಲೊಜಿ ಮತ್ತು ಒಂದು ಕೋರ್ ಪ್ಲೇಸ್‌ಮೆಂಟ್ ಅನ್ನು ಮುದ್ರಿಸುತ್ತದೆ.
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

/// ಎರಡು-ಹಂತದ ಶೂನ್ಯ-ನಕಲು ಕಳುಹಿಸುವಿಕೆಯನ್ನು ನಿರ್ವಹಿಸಿ ಅದೇ ಬಫರ್ ಅನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ಮೊದಲ ಹಂತ: ಕರ್ಣೆಲ್ `MORE` ಅನ್ನು ತಲುಪಿಸುತ್ತದೆ ಮತ್ತು ಬಫರ್ ಅನ್ನು ತನ್ನ ಬಳಿಯೇ ಉಳಿಸುತ್ತದೆ.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ಎರಡನೆಯ ಹಂತ: `NOTIF` future ಅನ್ನು ಎಬ್ಬಿಸುತ್ತದೆ ಮತ್ತು ಅದೇ ಬಫರ್ ಅನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ.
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

/// ಕರ್ಣೆಲ್ ಇನ್ನೂ ಬಫರ್ ಅನ್ನು ಹಿಡಿದಿರುವಾಗ ಶೂನ್ಯ-ನಕಲು future ಅನ್ನು ಕೈಬಿಡುತ್ತದೆ.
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

  // future ಈಗ ಕಣ್ಮರೆಯಾಗಿದೆ, ಆದರೆ ಸ್ಲಾಟ್ ಇನ್ನೂ ಬಫರ್ ಅನ್ನು ಹಿಡಿದಿದೆ.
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

/// ಅನುಕರಿತ ಫೈಲ್‌ಗೆ ಬರೆಯುತ್ತದೆ, ಜಾಗವನ್ನು ಮುಂಗಡ ಕಾಯ್ದಿರಿಸುತ್ತದೆ ಮತ್ತು ಅದನ್ನು ಅನುಕರಿತ ಸಾಕೆಟ್‌ಗೆ ಸ್ಟ್ರೀಮ್ ಮಾಡುತ್ತದೆ.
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

/// ನಿರ್ವಹಿತ ಸ್ವೀಕರಣದ ಬಫರ್ ಅನ್ನು ಲೀಸ್ ಮಾಡುತ್ತದೆ ಮತ್ತು ಇಂಜೆಕ್ಟ್ ಮಾಡಿದ ಸಂಪನ್ಮೂಲ-ಶೋಷಣೆಯನ್ನು ಸಹಿಸುತ್ತದೆ.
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

/// ಹಲವು ಸ್ಲಾಟ್ ಪುಟಗಳನ್ನು ತುಂಬಿಸುತ್ತದೆ, ನಂತರ ಖಾಲಿ ಪುಟಗಳನ್ನು ಅಲೊಕೇಟರ್‌ಗೆ ಹಿಂತಿರುಗಿಸುತ್ತದೆ.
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
  // ಮರುಸಂಗ್ರಹಿಸಿದ ಪುಟಗಳ ತಡವಾದ completionಗಳು ಬಂದು ತ್ಯಜಿಸಲ್ಪಡುವವರೆಗೆ ಕಾಯುತ್ತದೆ.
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

/// ಎರಡು ಗಡಿಯಾರಗಳನ್ನು ಓದುತ್ತದೆ ಮತ್ತು ಡ್ರೈವರ್ ಸಮಯವನ್ನು ಕೈಯಾರೆ ಮುಂದುವರಿಸುತ್ತದೆ.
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

/// ಕೆಯಾಸ್ ಎಂಜಿನ್ ಸಂಗ್ರಹಿಸಿದ ಕೌಂಟರ್‌ಗಳನ್ನು ಮುದ್ರಿಸುತ್ತದೆ.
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

ಪೂರ್ಣವಾಗಿ ರನ್ ಮಾಡಬಹುದಾದ ಪ್ರದರ್ಶನ [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) ನಲ್ಲಿ ನೋಡಬಹುದು.

## interface

### driver ಮತ್ತು platform

`MockPlatform` `Platform` ಅನ್ನು implement ಮಾಡುತ್ತದೆ: `probe_topo` `MockTopo` return ಮಾಡುತ್ತದೆ, `new_driver` driver ಮತ್ತು wake handle return ಮಾಡುತ್ತದೆ; associated types `Topo`, `Wake` ಮತ್ತು `Driver` ರಿಸ್ಪೆಕ್ಟಿವ್ಲಿ `MockTopo`, `MockWake` ಮತ್ತು `MockDriver`.

`MockDriver` ಒಟ್ಟು test loop state ಅನ್ನು ಹೊಂದಿರುತ್ತದೆ, ಅದನ್ನು create ಮಾಡಿದ thread ನಲ್ಲಿ ಮಾತ್ರ ಬಳಸಬಹುದು.

- `new` / `with_chaos`: `DriverCfg` ಆಧಾರದ ಮೇಲೆ ಶಾಂತ ಡ್ರೈವರ್ ಅನ್ನು ರಚಿಸುತ್ತದೆ ಅಥವಾ ಸ್ಪಷ್ಟ ಕೆಲಹಾಳ ಸಂರಚನೆಯೊಂದಿಗೆ ರಚಿಸುತ್ತದೆ; ಎರಡೂ `Rc<Self>` ಮತ್ತು `MockWake` ಅನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತವೆ. ಅಸಾಧು `DriverCfg` ಜ್ಯಾಮಿತಿಯನ್ನು ಯಾವುದೇ ಡ್ರೈವರ್ ಸ್ಥಿತಿಯನ್ನು ನೋಂದಾಯಿಸುವ ಮೊದಲೇ `InvalidInput` ಮೂಲಕ ನಿರಾಕರಿಸಲಾಗುತ್ತದೆ.
- `tick`: pending queue ಅನ್ನು in-flight list ಗೆ move ಮಾಡಿ ಒಂದು step forward, ಉಪಯು step ನಲ್ಲಿ complete ಆದ operations count return ಮಾಡುತ್ತದೆ.
- `advance_clock` / `now_ns`: manual forward ಅಥವಾ simulated time ಓದು.
- `chaos_stat`: counters snapshot ಪಡೆಯಿರಿ.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: in-flight slot count, 4KB page count, generation floor ಮತ್ತು cumulative reclaimed page count.
- `raw_wait_slot_cnt`: ಮೂಲ ಸಿದ್ಧತೆ ಕಾಯುವ ಸ್ಲಾಟ್ಗಳ ಸಂಖ್ಯೆ; ಶೂನ್ಯವಾಗಿದ್ದರೆ ಯಾವುದೇ ಸ್ಲಾಟ್ ಸೋರಿಕೆ ಇಲ್ಲ ಎಂದರ್ಥ.
- `tcp_pair` / `uds_pair`: connected stream endpoints pair ಸೃಷ್ಟಿ.
- `set_direct_io`: ಬಫರ್‌ರಹಿತ ಓಪನ್‌ಗಳನ್ನು ಸ್ವೀಕರಿಸಬೇಕೋ ಬೇಡವೋ ಎಂಬುದನ್ನು ಆಯ್ಕೆ ಮಾಡುತ್ತದೆ.
- `take_wake_cnt` / `take_wake_record`: local wake records ಓದು ಮಾಡಿ zero ಮಾಡಿ; ಹಿಂದಿನ one ಇದ್ದರೂ owner thread ಮೂಲಕ `wake_from_core` ನಲ್ಲಿ register ಆದ ಕೊನೆಯ source core return ಮಾಡುತ್ತದೆ.
- `Clock` implement: `now_ns` simulated clock ಗೆ forward ಮಾಡುತ್ತದೆ.
- `IoDriver` ಅನುಷ್ಠಾನ: `flush_submit` ಸ್ಟೇಜಿಂಗ್ ಕ್ಯೂವನ್ನು ವರ್ಗಾಯಿಸುತ್ತದೆ, `submit_wait` ಒಂದು ವರ್ಚುವಲ್ ಹೆಜ್ಜೆಯನ್ನು ಮಾತ್ರ ಮುಂದುವರಿಸುತ್ತದೆ ಮತ್ತು `timeout` ಅನ್ನು ನಿರ್ಲಕ್ಷಿಸುತ್ತದೆ, `reclaim_idle` ಖಾಲಿ ಪುಟಗಳನ್ನು ತಕ್ಷಣ ಮರುಸಂಗ್ರಹಿಸುತ್ತದೆ, `local_wake` ಈ ಲೂಪ್‌ಗೆ ಸೂಚಿಸುವ ವೇಕ್ ಹ್ಯಾಂಡಲ್ ಅನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ. mock ನಿಜವಾದ ಥ್ರೆಡ್ ಅನ್ನು park ಮಾಡುವುದಿಲ್ಲ: ನೆಟ್‌ವರ್ಕ್ ಮತ್ತು ಫೈಲ್ ಸ್ಥಿತಿಗಳೆರಡೂ ಮಾಲೀಕ ಥ್ರೆಡ್‌ಗೆ ಸೇರಿವೆ; ಎರಡು ಹೆಜ್ಜೆಗಳ ನಡುವೆ ಕಾರ್ಯಾಚರಣೆಯನ್ನು ಪೂರ್ಣಗೊಳಿಸಬಹುದಾದ ಬಾಹ್ಯ ಮೂಲವಿರುವುದಿಲ್ಲ. ದೂರಸ್ಥ ವೇಕ್ ಮಾಲೀಕ ಥ್ರೆಡ್ ಅನ್ನು ಕೇವಲ `unpark` ಮಾಡುತ್ತದೆ; ಅದನ್ನು ಗಮನಿಸಲು ನಿಜವಾಗಿ park ಮಾಡಿರಬೇಕು. ನಿಜವಾದ ಬ್ಲಾಕಿಂಗ್ ನಿರ್ಣಯಾತ್ಮಕತೆಯನ್ನೂ ಹಾಳುಮಾಡುತ್ತದೆ ಮತ್ತು Miri ಪರಿಶೀಲಿಸಲೂ ಸಾಧ್ಯವಾಗದಂತೆ ಮಾಡುತ್ತದೆ. ಆದ್ದರಿಂದ ಕಾಯುವ ಸೆಮ್ಯಾಂಟಿಕ್ಸ್ ಕರೆದಾತನು completion ಅನ್ನು ಪೋಲ್ ಮಾಡಿ ಮತ್ತೆ ಮುಂದುವರಿಸುವುದನ್ನು ಬೇಡುತ್ತದೆ; ಅದನ್ನು ಕರ್ಣೆಲ್ `submit_wait` ನ ಬ್ಲಾಕಿಂಗ್ ಸೆಮ್ಯಾಂಟಿಕ್ಸ್ ಎಂದು ಅರ್ಥಮಾಡಿಕೊಳ್ಳಬಾರದು.
- `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ಮತ್ತು `FsDriver` ಅನ್ನು implement ಮಾಡಿ, file ಮತ್ತು socket requests ಅನ್ನು ಒಂದೇ in-flight list ನಲ್ಲಿ queue ಮಾಡುತ್ತದೆ.

### chaos config ಮತ್ತು counters

`ChaosCfg` fault rates ಅನ್ನು describe ಮಾಡುತ್ತದೆ, percentage fields `with_*` methods ಮೂಲಕ set ಮಾಡುವಾಗ 100ಕ್ಕೆ truncate ಆಗುತ್ತದೆ.

- `seed`: reproducible random stream ರ seed.
- `reorder_pct`: ಪೂರ್ಣಗೊಂಡ ಕ್ರಮಬದಲಾವಣೆಯ ಶೇಕಡಾ.
- `short_io_pct`: transfer truncated ಆಗುವ percentage.
- `short_max_len`: short transfer ಗೆ maximum bytes.
- `enobufs_pct`: ಆಡಳಿತದ ಬಫರ್ ಅಲೋಕೇಶನ್ ವಿಫಲವಾದ ಶೇಕಡಾ.
- `zc_notif_delay_max`: ಶೂನ್ಯ-ನಕಲು ಅಧಿಸೂಚನೆಯ ಮೊದಲು ಗರಿಷ್ಠ ವಿಳಂಬ ಟಿಕ್‌ಗಳ ಸಂಖ್ಯೆ; ಪ್ರಕಾರವು ಶೂನ್ಯವಲ್ಲದ ಮೌಲ್ಯವನ್ನು ಖಚಿತಪಡಿಸುತ್ತದೆ.
- `stale_cqe_pct`: ವಿಳಂಬಿತ ಪೂರ್ಣಗೊಳ್ಳಿಕೆಗಳು ಉಳಿದಿರುವ ಶೇಕಡಾ.
- `reclaim_every_tick`: ಪ್ರತಿ ticks ಇಡೀ idle page reclaim ಮಾಡಲು, zero ಎಂದು off ಇರುತ್ತದೆ.
- `new`: calm config, fault ಇನ್‌ಜೆಕ್ಟ್ ಮಾಡುವುದಿಲ್ಲ; `Default` `new(0)` ಗೆ equivalent.
- `stress`: high-intensity config, reorder 40%, short transfer 35%, short transfer limit 64 bytes, exhaustion 15%, notification delay 3 ticks, late 30%, ಪ್ರತಿ 16 ticks reclaim.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: individual fields ಅನ್ನು override.

`ChaosStat` ಈ ಕೌಂಟರ್‌ಗಳನ್ನು ಉಳಿಸುತ್ತದೆ: `submit_cnt` ಸಲ್ಲಿಸಲಾದವುಗಳ ಸಂಖ್ಯೆ, `complete_cnt` ಪೂರ್ಣಗೊಂಡವುಗಳ ಸಂಖ್ಯೆ, `reorder_cnt` ಕ್ರಮಬದಲಾಯನೆಗಳ ಸಂಖ್ಯೆ, `short_io_cnt` ಅಲ್ಪ ವರ್ಗಾವಣೆಗಳ ಸಂಖ್ಯೆ, `enobufs_cnt` ಸಂಪನ್ಮೂಲ-ಶೋಷಣೆಯ ಸಂಖ್ಯೆ (ಪೂಲ್ ಶೋಷಣೆ ಮತ್ತು ಇಂಜೆಕ್ಟ್ ಮಾಡಿದ ಶೋಷಣೆ ಎರಡನ್ನೂ ಲೆಕ್ಕಿಸುತ್ತದೆ), `zc_more_cnt` `MORE` ಹೊಂದಿರುವ ಮೊದಲ completionಗಳ ಸಂಖ್ಯೆ, `zc_notif_cnt` ಅಧಿಸೂಚನೆ completionಗಳ ಸಂಖ್ಯೆ, `cancel_cnt` ಪ್ರಗತಿಯಲ್ಲಿರುವಾಗ ಕೈಬಿಡಲಾದ ಕಾರ್ಯಗಳ ಸಂಖ್ಯೆ, `orphan_drop_cnt` ಬಿಡುಗಡೆಯಾದ ಅನಾಥ ಸ್ಲಾಟ್‌ಗಳ ಸಂಖ್ಯೆ (completion ಸಮಯದಲ್ಲಿ ಬಿಡುಗಡೆಯಾದ ಅನಾಥ ಸ್ಲಾಟ್‌ಗಳು ಮತ್ತು ಯಾವುದೇ ಥ್ರೆಡ್‌ನಲ್ಲಿ ನಾಶಗೊಂಡಾಗ ಬಿಡುಗಡೆಯಾದ, ಅಡಾಪ್ಟ್ ಆಗದ ಎಂಡ್‌ಪಾಯಿಂಟ್‌ಗಳೆರಡನ್ನೂ ಲೆಕ್ಕಿಸುತ್ತದೆ), `stale_cqe_injected_cnt` ಇಂಜೆಕ್ಟ್ ಮಾಡಿದ ತಡವಾದ completionಗಳ ಸಂಖ್ಯೆ, `stale_cqe_ignored_cnt` ತ್ಯಜಿಸಲಾದ ತಡವಾದ completionಗಳ ಸಂಖ್ಯೆ, `reclaim_page_cnt` ಮರುಸಂಗ್ರಹಿಸಿದ ಪುಟಗಳ ಸಂಖ್ಯೆ.

`is_enobufs` ದೋಷವು ಇಂಜೆಕ್ಟ್ ಮಾಡಿದ ಸಂಪನ್ಮೂಲ-ಶೋಷಣೆಯೇ ಎಂಬುದನ್ನು ನಿರ್ಣಯಿಸುತ್ತದೆ: ಅದರ ವರ್ಗೀಕರಣ `OutOfMemory` ಆಗಿರಬೇಕು ಮತ್ತು ಸಿಸ್ಟಮ್ ಕೋಡ್ ಇಂಜೆಕ್ಷನ್ ಗುರುತು `105` ಗೆ ಸಮಾನವಾಗಿರಬೇಕು. ದೋಷ ಮೌಲ್ಯವು ಶೂನ್ಯ-ಅಲೊಕೇಶನ್ ಆಗಿದೆ; ಪೂಲ್ ಶೋಷಣೆ ಮತ್ತು ಇಂಜೆಕ್ಟ್ ಮಾಡಿದ ಶೋಷಣೆ ಎರಡೂ ಒಂದೇ ದೋಷವನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತವೆ.

### topology

`MockTopo` 2 NUMA nodes ಅನ್ನು simulate ಮಾಡುತ್ತದೆ, ಪ್ರತೀ node ಗೆ 2 performance cores ಮತ್ತು 2 efficiency cores, ಪ್ರತೀ performance core ಗೆ 2 SMT siblings, ಒಟ್ಟು 12 logical processors.

- `new` / `with_cpu_li` / `Default`: default layout ಸೃಷ್ಟಿ, ಅಥವಾ caller ನೀಡಿದ processor list ಪ್ರಕಾರ ಸೃಷ್ಟಿ.
- `reset_pin`: current thread ನ pinning record clear ಮಾಡಿ.
- `Topology`: `probe` fixed layout return ಮಾಡುತ್ತದೆ, `allowed_cpu_li` processor list ನೀಡುತ್ತದೆ, `pin_current` current processor ನೋಂದಾಯಿಸುತ್ತದೆ, `pin_verify` record check ಮಾಡುತ್ತದೆ.

### wake

`MockWake` cross-thread wake handle, `RemoteWake` implement ಮಾಡುತ್ತದೆ.

- `wake` / `wake_from_core`: owner thread ನಲ್ಲಿ count increment ಮಾಡಿ, `wake_from_core` source core ನೋಂದಾಯಿಸುತ್ತದೆ; ಬೇರೆ thread ನಲ್ಲಿ ಎರಡೂ `Thread::unpark` ಕರೆಯುತ್ತವೆ, registration table ಬದಲಾಯಿಸುವುದಿಲ್ಲ.
- driver destruction ನಂತರ ಬರುವ wakes registration entry rebuild ಮಾಡುವುದಿಲ್ಲ, thread-local registration table linger ಆಗುವುದಿಲ್ಲ.
- `MockDriver::take_wake_record` count ಮತ್ತು recent source core ಓದು ಮಾಡಿ zero ಮಾಡುತ್ತದೆ; `take_wake_cnt` count ಮಾತ್ರ return ಮಾಡುತ್ತದೆ, ಅದೇ record zero ಮಾಡುತ್ತದೆ.

### clock

`MockClock` OS time ಓದು ಮಾಡದ monotonic clock.

- `new`: zero time ನಲ್ಲಿ stop.
- `now_ns` / `tick_cnt`: current nanoseconds ಮತ್ತು executed steps count.
- `advance` / `advance_ns`: time interval ಅಥವಾ nanoseconds ಪ್ರಕಾರ forward, saturating add.
- `step_tick`: given nanoseconds forward ಮಾಡಿ step count 1 increase ಮಾಡಿ.
- `Clock::now_ns`: inherent method ಕ್ಕೆ same name, same reading ಗೆ forward ಮಾಡುತ್ತದೆ.

### filesystem

`MockFs` `FsDriver` ಹಿಂದಿನ pure in-memory implementation: root directory `/`, paths `/` ಮತ್ತು `\` ಪ್ರಕಾರ split ಮಾಡಿ `.` ಮತ್ತು `..` resolve, ಪ್ರತೀ open file ಗೆ handle, directory listing name ಪ್ರಕಾರ sort. `MockFile` numbered handle, `Debug` implement.

- ತೆರೆಯುವಾಗ `direct`, `create`, `create_new` ಮತ್ತು `truncate` ಅನ್ನು ಪರಿಶೀಲಿಸಲಾಗುತ್ತದೆ; ಪಿತೃ ಪಥವು ಡೈರೆಕ್ಟರಿಯಾಗಿರಬೇಕು, ಏಕಸ್ವಾಮ್ಯ ರಚನೆಯಲ್ಲಿ ಈಗಾಗಲೇ ಆಕ್ರಮಿಸಲಾದ ಹೆಸರು (ತೂಗುತ್ತಿರುವ ಸಿಂಬಲ್ ಲಿಂಕ್‌ಗಳು ಸೇರಿದಂತೆ) ಎದುರಾದರೆ `AlreadyExists` ಅನ್ನು ಹಿಂತಿರುಗಿಸಲಾಗುತ್ತದೆ ಮತ್ತು ಅಂತಿಮ ಭಾಗದ ಲಿಂಕ್ ಅನ್ನು ಅನುಸರಿಸುವುದಿಲ್ಲ.
- ಕೇವಲ ಅಪೆಂಡ್ ಮೋಡ್‌ನಲ್ಲಿ ತೆರೆದರೆ ಬರವಣಿಗೆ ಅನುಮತಿಯನ್ನು ಪಡೆಯಲಾಗುತ್ತದೆ; ಬರವಣಿಗೆ ಯಾವಾಗಲೂ ಫೈಲ್‌ನ ಕೊನೆಯಲ್ಲಿ ಸಂಭವಿಸುತ್ತದೆ; ಹೊಸ ಫೈಲ್‌ಗಳಿಗೆ ಕರೆಗಾರರು ನೀಡಿದ ಅನುಮತಿ ಬಿಟ್‌ಗಳನ್ನು ಬಳಸಲಾಗುತ್ತದೆ, ಹೋಸ್ಟ್ umask ಅನ್ನು ಅನ್ವಯಿಸುವುದಿಲ್ಲ, ಮರುತೆರೆದಾಗ ಈಗಾಗಲೇ ಇರುವ ಅನುಮತಿಗಳಲ್ಲಿ ಬದಲಾವಣೆ ಮಾಡುವುದಿಲ್ಲ.
- ಓದು-ಬರವಣಿಗೆ ಅನುಮತಿಗಳನ್ನು ತೆರೆದ ಸಮಯದಲ್ಲಿನ ಮೋಡ್ ಆಧಾರದ ಮೇಲೆ ಪರಿಶೀಲಿಸಲಾಗುತ್ತದೆ; ಅಪೆಂಡ್ ಬರವಣಿಗೆ ಫೈಲ್‌ನ ಕೊನೆಯಲ್ಲಿ ಸಂಭವಿಸುತ್ತದೆ; ಶೂನ್ಯವಲ್ಲದ ಬರವಣಿಗೆ ಫೈಲ್‌ನ್ನು ಶೂನ್ಯದವರೆಗೆ ವಿಸ್ತರಿಸುತ್ತದೆ; ಶೂನ್ಯ ಬರವಣಿಗೆ ಶೂನ್ಯವನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ ಮತ್ತು ಉದ್ದ ಹಾಗೂ ಸಮಯಮುದ್ರೆ ಬದಲಾಗುವುದಿಲ್ಲ; `file_alloc` ಕೇವಲ ಸಾಮರ್ಥ್ಯವನ್ನು ಮೀಸಲಿಡುತ್ತದೆ; `file_set_len` ಉದ್ದವನ್ನು ಸರಿಹೊಂದಿಸುತ್ತದೆ; ವಿಳಾಸ ಪ್ರದೇಶದ ಮಿತಿಯನ್ನು ಮೀರಿದ ಉದ್ದವನ್ನು ನಿರಾಕರಿಸಲಾಗುತ್ತದೆ, ಮೀಸಲಿಡುವಿಕೆ ವಿಫಲವಾದರೆ ಮೆಮೊರಿ ಕೊರತೆ ತಪ್ಪು ಹಿಂತಿರುಗಿಸಲಾಗುತ್ತದೆ.
- ನೋಂದಾಯಿಸಲಾದ ಮೂಲ ಹ್ಯಾಂಡಲ್‌ಗಳು ನೋಂದಣಿಯ ಸಮಯದಲ್ಲಿನ ತೆರೆದ ಮೋಡ್ ಮತ್ತು inode ಅಸ್ತಿತ್ವವನ್ನು ಉಳಿಸಿಕೊಳ್ಳುತ್ತವೆ; ಅವುಗಳನ್ನು ಒಮ್ಮೆ ಮಾತ್ರ ವಹಿಸಿಕೊಳ್ಳಬಹುದು. ವಹಿಸಿಕೊಂಡ ನಂತರದ ಮುಚ್ಚುವಿಕೆ ಮೂಲ ರೆಫರ್‌ನ್ಸ್ ಅನ್ನು ಬಿಡುಗಡೆ ಮಾಡುತ್ತದೆ.
- directory operations: create, recursive create, file delete, empty dir delete, rename, dir sync ಮತ್ತು listing; root directory delete ಅಥವಾ rename ಮಾಡುವುದು ಸಾಧ್ಯವಿಲ್ಲ, rename directory ಅನ್ನು ಅದರ ಸ್ವಯಂ subtree ಗೆ move ಮಾಡುವುದು ಸಾಧ್ಯವಿಲ್ಲ.
- path valid UTF-8 ಅಲ್ಲದ, range overflow address space, directory non-empty ಮೊದಲಿನ conditions corresponding `io::ErrorKind` ಗೆ map.

`FsDriver` ನ ಸಂಬಂಧಿತ ಪ್ರಕಾರ `File` `MockFile` ಆಗಿದೆ. ಅದರ ವಿಧಾನಗಳು: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ಹಾಗೂ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver` ನ `send_file_raw` simulated file ನಿಂದ given range ಓದು ಮಾಡಿ stream endpoint ಗೆ write ಮಾಡಿ, actual bytes count return ಮಾಡುತ್ತದೆ.

### buffer pool ಮತ್ತು socket

`MockBufPool` `NetDriver::buf_pool_new` ನಿಂದ create, fixed count zero-initialized chunks ಅನ್ನು store.

- `total_cap` / `buf_len` / `free_cnt`: total chunk count, per-chunk bytes ಮತ್ತು current free count.
- ಬಫರ್ ಪಡೆಯುವಿಕೆ ವಿಫಲವಾದರೆ `ENOBUFS` ದೋಷವನ್ನು ನೀಡುತ್ತದೆ; ಇಂಜೆಕ್ಟ್ ಮಾಡಿದ ಸಂಪನ್ಮೂಲ-ಶೋಷಣೆಯೂ ಅದೇ ದೋಷಕ್ಕೆ ಬರುತ್ತದೆ. `buf_acquire` ಮತ್ತು ಎಲ್ಲಾ ನಿರ್ವಹಿತ ಸ್ವೀಕರಣದ ಮಾರ್ಗಗಳು ಒಂದೇ ಇಂಜೆಕ್ಷನ್ ಎಣಿಕೆಯನ್ನು ಹಂಚಿಕೊಳ್ಳುತ್ತವೆ; ಆದ್ದರಿಂದ UDP ನಿರ್ವಹಿತ ಪ್ಯಾಕೆಟ್ ಸ್ವೀಕರಣದ ಪೂಲ್ ಶೋಷಣೆಯೂ mock ನಲ್ಲಿ ಗೋಚರಿಸುತ್ತದೆ.
- `MockManagedBuf` leased chunk: `as_slice` initialized prefix, `cap` entire chunk capacity, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ಮತ್ತು `SetLen` implement; destructor chunk ಅನ್ನು pool ಗೆ ವಾಪಸ್ ಮಾಡುತ್ತದೆ.

`MockSock` ಡ್ರೈವರ್‌ನಲ್ಲಿ ನೋಂದಾಯಿಸಲಾದ ಸಾಕೆಟ್ ಹ್ಯಾಂಡಲ್ ಆಗಿದೆ. `MockUnboundSock` ಡ್ರೈವರ್ ತೆರೆದಿದ್ದರೂ ಇನ್ನೂ ಈವೆಂಟ್ ಲೂಪ್‌ಗೆ ನೀಡದ ಹ್ಯಾಂಡಲ್ ಆಗಿದೆ. `sock_adopt` ಡ್ರೈವರ್ ಮತ್ತು ಮಾಲೀಕ ಥ್ರೆಡ್ ಅನ್ನು ಪರಿಶೀಲಿಸುತ್ತದೆ; ಬಾಹ್ಯ ಹ್ಯಾಂಡಲ್‌ಗಳಿಗೆ `Unsupported` ದೋಷವನ್ನು ನೀಡುತ್ತದೆ. ಸ್ವೀಕರಿಸಲಾದ ಆದರೆ ಅಡಾಪ್ಟ್ ಆಗದ ಹ್ಯಾಂಡಲ್ ಈ ಥ್ರೆಡ್‌ನಲ್ಲೋ ಅಥವಾ ಬೇರೆ ಥ್ರೆಡ್‌ನಲ್ಲೋ ನಾಶಗೊಂಡರೂ, ಎಂಡ್‌ಪಾಯಿಂಟ್ ಸಂಖ್ಯೆಯನ್ನು ಡ್ರೈವರ್‌ನ ಹಂಚಿಕೊಂಡ ಬಿಡುಗಡೆ ಕ್ಯೂವಿಗೆ ಬರೆಯುತ್ತದೆ; ಡ್ರೈವರ್ ಅದನ್ನು ಮುಂದಿನ ಹೆಜ್ಜೆಯಲ್ಲಿ ಬಿಡುಗಡೆ ಮಾಡುತ್ತದೆ. ಇದು `UnboundSock` ನ `Send` ಮತ್ತು ರೇಖೀಯ ಮಾಲೀಕತ್ವದ ಒಪ್ಪಂದಗಳನ್ನು ಪಾಲಿಸುತ್ತದೆ.

`NetDriver` methods: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ಮತ್ತು `sock_close`, std library socket ನಿಂದ adopt ಮಾಡುವ ಎರಡು methods `Unsupported` return.

`TcpDriver` ಈ ಕೆಳಗಿನವುಗಳನ್ನು ಮರುಬರೆಯುತ್ತದೆ: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ಮತ್ತು `tcp_shutdown`; `tcp_connect_with` ಮೊದಲು ಸಂಪರ್ಕ ಸಾಧಿಸಿ ನಂತರ ಬಫರ್ ಅನ್ನು ಕಳುಹಿಸುತ್ತದೆ. ವೈಲ್ಡ್‌ಕಾರ್ಡ್ ಲಿಸ್ನಿಂಗ್ ಮೂಲಕ ಸ್ವೀಕರಿಸಿದ ಸಂಪರ್ಕಗಳು ಕ್ಲೈಂಟ್ ಕರೆ ಮಾಡಿದ ಗುರಿಯನ್ನು ಸ್ಥಳೀಯ ವಿಳಾಸವಾಗಿ ಬಳಸುತ್ತವೆ; ತಾತ್ಕಾಲಿಕ ಪೋರ್ಟ್‌ಗಳು ಸಂಪೂರ್ಣವಾದರೆ ಬೈಂಡ್ `AddrInUse` ತಪ್ಪು ನೀಡುತ್ತದೆ. `listen` ಕರೆಯದಿರುವ ಸ್ಟ್ರೀಮ್ ಸಾಕೆಟ್‌ನಲ್ಲಿ accept ಅನ್ನು ಕಾರ್ಯಗತಗೊಳಿಸಿದರೆ `InvalidInput` ಮೂಲಕ ಪೂರ್ಣಗೊಳಿಸಲಾಗುತ್ತದೆ.

`UdpDriver` ಈ ಕೆಳಗಿನವುಗಳನ್ನು ಮರುಬರೆಯುತ್ತದೆ: `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` ಮತ್ತು `udp_send_gso`; ಇದರ ಜೊತೆಗೆ ನಾನ್‌ಬ್ಲಾಕಿಂಗ್ `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` ಮತ್ತು `try_send_gso` ಗಳೂ ಇವೆ. `udp_recv_meta_from` ಮತ್ತು ಸಮೂಹ ಪಥಗಳು ಒಂದೇ ಮೆಟಾಡೇಟಾವನ್ನು ವರದಿ ಮಾಡುತ್ತವೆ: `len` ಸ್ವೀಕರಣ ಬಫರ್ ಸಾಮರ್ಥ್ಯವನ್ನು ಮೀರುವುದಿಲ್ಲ, `truncated` ಡೇಟಾಗ್ರಾಂ ಕಡಿತಗೊಂಡಿದೆ ಎಂದು ಗುರುತಿಸುತ್ತದೆ, ಸೆಗ್‌ಮೆಂಟ್ ಗಾತ್ರ ಮತ್ತು ECN ಬಿಟ್‌ಗಳು ಮೂಲ ರೂಪದಲ್ಲಿಯೇ ಉಳಿಯುತ್ತವೆ; ಡೀಫಾಲ್ಟ್ `udp_recv_managed_from` `buf_acquire` ಮೂಲಕ ಬ್ಲಾಕ್‌ಗಳನ್ನು ಪಡೆಯುತ್ತದೆ ಮತ್ತು ಇತರ ಆಡಳಿತದ ಬ್ಲಾಕ್-ಪಡೆತಗಳೊಂದಿಗೆ ಸಂಪೂರ್ಣತೆ ಇಂಜೆಕ್ಷನ್ ಅನ್ನು ಹಂಚಿಕೊಳ್ಳುತ್ತದೆ. ಡೀಫಾಲ್ಟ್ ಸೆಗ್‌ಮೆಂಟ್ ಲೋಡ್ 1472 ಬೈಟ್‌ಗಳು; ಡೇಟಾಗ್ರಾಂ ತಾತ್ಕಾಲಿಕ ಪೋರ್ಟ್‌ಗಳು 50000 ರಿಂದ ಹಂಚಿಕೆಯಾಗುತ್ತವೆ, ಸಂಪೂರ್ಣಗೊಂಡಾಗ ಬೈಂಡ್ `AddrInUse` ದೋಷವನ್ನು ವರದಿ ಮಾಡುತ್ತದೆ.

`UdsDriver` covers: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ಮತ್ತು `uds_shutdown`; path listening table same path one time ಮಾತ್ರ bind ಮಾಡಬಹುದು, local address unspecified address ನಿಂದ represent.

### ವಿಸ್ತೃತ ಚಾಸ್ ಅನುಕರಣೆ

- `ExtChaosCfg` ಮತ್ತು `ExtChaosStat`: ಕ್ರಮವಾಗಿ ಡೈರೆಕ್ಟರಿ ವೀಕ್ಷಣೆ ಓವರ್‌ಫ್ಲೋ (`watch_overflow_pct`), ಅಸ್ಥಿರ ಕ್ರಮ (`watch_reorder_pct`), ಬೈಟ್ ಲಾಕ್ ಘರ್ಷಣೆ (`lock_conflict_pct`), UDS ಹ್ಯಾಂಡಲ್ ಕ್ವಾಟಾ ಮಿತಿ (`handle_quota_cap`) ಮತ್ತು ನಿಯಂತ್ರಣ ಸಂದೇಶ ಕುರಚ್ಛೇದನ (`cmsg_trunc_pct`) ಮುಳಿಗೊಳಿಸುತ್ತವೆ.
- ಆವರಣ ವಿನಿಮೋಚನೆ: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, ಕಠೀರ್ಮ ಲಿಂಕ್, ಸೋಫ್ಟ್ ಲಿಂಕ್, ಸೂಚಿ ಲಾಕ್, ಸಮಯ ಮುದ್ರೆ ಮತ್ತು ವೆಕ್ಟರ್ ಓದು/ಬರಹ), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ಮತ್ತು `TtyDriver` — ಎಲ್ಲವೂ ಏಕ-ಕೋರ್, ವ್ಯವಸ್ಥೆ ಕರನಗಳಿಲ್ಲದೆ Miri ಕಠಿಣ ಪರಿಶೀಲನೆಗೆ ಹೊಂದಿಕೆಯಾಗುತ್ತವೆ.
- ಸಂಬಂಧಿತ ಹ್ಯಾಂಡಲ್‌ಗಳು: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` ಆ pid ಗೆ ಸಂಬಂಧಿಸಿದ `MockSpawnRecord` ಅನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ; ಅದು ಪ್ರೋಗ್ರಾಂ, ಪ್ಯಾರಾಮೀಟರ್‌ಗಳು, ಪರಿಸರ, ಕಾರ್ಯನಿರ್ವಹಣಾ ಡೈರೆಕ್ಟರಿ, ವಾರಸುದಾರ ಹ್ಯಾಂಡಲ್‌ಗಳು, ಸಾರಿಸಲಾದ ಸಂಕೇತಗಳು ಮತ್ತು ನಿಲ್ಲಿಸಿರುವ ಸ್ಥಿತಿಯನ್ನು ದಾಖಲಿಸುತ್ತದೆ.

## ಕಾರ್ಯಕ್ಷಮತೆ ಮೌಲ್ಯಮಾಪನದ ವಿವರಗಳು

${ ./bench/detail.md }
