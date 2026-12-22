# hio_mock

hio ਦਾ ਨਿਰਪੇਖ ਚਾਓਸ ਬੈਕਐਂਡ, ਇੱਕਲੇ-ਕੋਰ ਈਵੰਟ ਲੂਪ ਲਈ ਦੁਹਰਾਉਣਯੋਗ ਫੋਲਟ ਇੰਜੈਕਸ਼ਨ, ਸ਼ੁੱਧ-ਮੈਮੋਰੀ ਫਾਈਲ ਸਿਸਟਮ ਅਤੇ ਨੈੱਟਵਰਕ, ਅਤੇ ਮੈਨੁਅਲ-ਤੌਰ 'ਤੇ-ਅੱਗੇ-ਵਧਾਇਆ ਕਲੌਕ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। ਇਹ ਕੰਪਲੀਸ਼ਨ-ਟਾਈਪ ਐਪਰੇਸ਼ਨਾਂ ਦਾ ਸਬਮਿੱਟ, ਕੰਪਲੀਸ਼ਨ, ਕੈਂਸਲ ਅਤੇ ਰੀਕਲਮ ਇੱਕੋ ਟੈਸਟ-ਲੂਪ ਵਿੱਚ ਰੱਖਦਾ ਹੈ, ਤਾਂ ਜੋ ਜ਼ੀਰੋ-ਕੋਪੀ, ਬਫਰ-ਲੋਂਅ ਅਤੇ ਪੇਜ-ਰੀਕਲਮ ਵਰਗੇ ਮਾਰਗ ਬਿਨਾਂ ਅਸਲੀ ਕਰਨਲ ਦੇ ਬਾਰੇ-ਬਾਰ ਜਾਂਚੇ ਜਾ ਸਕਣ।

## ਪ੍ਰਫਾਰਮਾਂਸ ਮੁਲਾਂਕਣ

${ ./bench.md }

## ਕੋਰ ਫ਼ੀਚਰ

- ਸਿੰਗਲ-ਕੋਰ ਫ਼ੌਲਟ ਇਨਜੈਕਸ਼ਨ: ਸਾਰੇ ਓਪਰੇਸ਼ਨ ਉਸੇ ਥ੍ਰੈਡ ਦੇ ਡ੍ਰਾਈਵਰ 'ਤੇ ਲਾਈਨ ਵਿੱਚ ਲੱਗਦੇ ਹਨ, ਸੀਡ ਅਨੁਸਾਰ ਆਊਟ-ਆਫ਼-ਆਰਡਰ ਕੰਪਲੀਸ਼ਨ, ਛੋਟੇ ਟ੍ਰਾਂਸਫ਼ਰ, ਮੈਨੇਜਡ ਬਾਫ਼ਰ ਐਕਸਹੌਸ਼ਟਨ ਤੇ ਦੇਰੀ-ਵਾਲੇ ਕੰਪਲੀਸ਼ਨ ਇਨਜੈਕਟ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।
- ਪੇਜਡ ਸਲਾਟ ਟੇਬਲ: `PagedSlab` 4KB ਪੇਜਾਂ ਵਿੱਚ 64 ਇਨ-ਫ਼ਲਾਈਟ ਸਲਾਟਾਂ ਨੂੰ ਰੱਖਦੀ ਹੈ; ਪੂਰੀ-ਖਾਲੀ ਪੇਜਾਂ ਦਾ ਰਿਲੀਜ਼ ਇੱਕ ਐਕਸਪੋਨੈਂਸ਼ੀਅਲ ਮੋਵਿੰਗ ਐਵਰੇਜ ਵਾਟਰਮਾਰਕ ਅਨੁਸਾਰ ਪੀਰੀਓਡਿਕ ਜਾਂ ਮੈਨੁਅਲ ਰਿਕਲੇਮੇਸ਼ਨ ਦੌਰਾਨ ਹੁੰਦਾ ਹੈ; ਰਿਕਲੇਮੇਸ਼ਨ `gen_floor` ਨੂੰ ਉੱਪਰ ਲੈ ਜਾਂਦੀ ਹੈ, ਦੇਰੀ-ਵਾਲੇ ਕੰਪਲੀਸ਼ਨ ਰੀਊਜ਼ਡ ਸਲਾਟਾਂ ਨੂੰ ਹਿੱਟ ਨਹੀਂ ਕਰਦੇ।
- ਦੋ-ਪੜਾਵਾਂ ਵਾਲਾ ਜ਼ੀਰੋ-ਕੋਪੀ: `tcp_send_zc` ਪਹਿਲਾਂ `MORE` ਵਾਲਾ ਕੰਪਲੀਸ਼ਨ ਪ੍ਰਾਪਤ ਕਰਦਾ ਹੈ, ਬਫਰ ਅਜੇ ਕਰਨਲ ਕੋਲ ਰੱਖਿਆ ਹੋਇਆ ਹੈ, ਫਿਰ `NOTIF` ਟਾਸਕ ਨੂੰ ਜਗਾਉਂਦਾ ਹੈ ਅਤੇ ਉਹੀ ਬਲੌਕ ਵਾਪਸ ਕਰਦਾ ਹੈ; ਜਦੋਂ ਟਾਸਕ ਸੁਟਿਆ ਜਾਂਦਾ ਹੈ, `hio_slab::RawGuard` ਟੋਕਨ ਮਾਲਕੀ ਸਲਾਟ ਵਿੱਚ ਛੱਡ ਦਿੰਦਾ ਹੈ, ਸੂਚਨਾ ਪਹੁੰਚਣ 'ਤੇ ਹੀ ਛਾੜਦਾ ਹੈ।
- ਸਮਰੱਥਾ-ਸੰਰੇਖਣ: `cap()` ਸਿਰਫ਼ ਅਸਲੀ ਅਮਲੀਕਾਰੀ ਦੀਆਂ ਸਮਰੱਥਾਵਾਂ ਦਾ ਦਾਅਵਾ ਕਰਦੀ ਹੈ, ਮੈਮੋਰੀ-ਨੈੱਟਵਰਕ ਵਿੱਚ ਕਰਨਲ TLS ਵਿਵਰਣਕਾਰ ਨਹੀਂ ਹੈ, ਇਸ ਲਈ `ktls` ਜੈਸ਼ ਹੈ।
- ਪੂਰੀ ਤਰ੍ਹਾਂ ਮੈਮੋਰੀ-ਅਧਾਰਿਤ ਬੈਕਐਂਡ: `MockFs` ਡਾਇਰੈਕਟਰੀ-ਟ੍ਰੀ ਅਤੇ ਫ਼ਾਈਲ ਸਮੱਗਰੀ ਸੰਭਾਲਦਾ ਹੈ, `MockNet` ਬਾਈਟ ਰਿੰਗ ਰਾਹੀਂ ਸਟ੍ਰੀਮ ਐਂਡਪੁਆਇੰਟਾਂ ਨੂੰ ਜੋੜਦਾ ਹੈ; ਡੇਟਾਗ੍ਰਾਮ ਬੈਚ ਭੇਜਣ-ਪ੍ਰਾਪਤ ਕਰਨ, ਸੈਗਮੈਂਟੇਸ਼ਨ ਔਫ਼ਲੋਡ, ਕਨੈਕਟ ਕੀਤੇ ਭੇਜਣ-ਪ੍ਰਾਪਤ ਕਰਨ (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL ਅਤੇ ਸਪਸ਼ਟ ਕੰਜੈਸ਼ਨ ਨੋਟੀਫਿਕੇਸ਼ਨ ਬਿੱਟ ਦਾ ਸਮਰਥਨ ਕਰਦੇ ਹਨ।
- ਮੈਮੋਰੀ-ਸਟੇਟ ਸਿਗਨਲ ਇੰਜੈਕਸ਼ਨ: `SignalState` ਸਲਾਟ ਫ੍ਰੀ-ਲਿਸਟ ਰਾਹੀਂ `MockSignal` ਮਾਨੀਟਰਿੰਗ ਕਾਇਮ ਰੱਖਦਾ ਹੈ, `inject_signal` ਤੇ `inject_signal_err` ਸਿਗਨਲ ਬਿਟਮੈਪ ਅਨੁਸਾਰ ਲੈਂਚ ਡਿਲੀਵਰੀ ਤੇ ਫ਼ੋਲਟਿਅੂਜ਼ ਨਿਸ਼ਚਿਤ ਕਰਦੇ ਹਨ, ਲਗਾਤਾਰ `await` ਦੇ ਵਿਚਕਾਰ ਕੋਈ ਈਵੈਂਟ ਗੁਆਚਦਾ ਨਹੀਂ, ਸਿਸਟਮ ਕਾਲਾਂ ਤੇ ਐਟਮਿਕ ਇੰਸਟ੍ਰਕਸ਼ਨਾਂ ਦੀ ਲੋੜ ਨਹੀਂ।
- ਮੈਨੁਅਲ ਕਲੌਕ: `MockClock` ਓਪਰੇਟਿੰਗ ਸਿਸਟਮ ਦਾ ਸਮਾਂ ਨਹੀਂ ਪੜ੍ਹਦਾ; ਟੈਸਟ ਲੂਪ ਕਦਮ-ਦਰ-ਕਦਮ ਅੱਗੇ ਵਧਾਉਂਦਾ ਹੈ, ਹਰ ਕਦਮ ਤੈਅ ਇਕ ਮਿਲੀਸਿਕੰਡ ਅੱਗੇ ਵਧਾਉਂਦਾ ਹੈ।
- ਸੀਡ ਰੀਪ੍ਰੋਡੁਸੀਭਲਿਟੀ: ਉਹੀ `ChaosCfg` ਸੀਡ ਉਹੀ ਫ਼ੌਲਟ ਸੀਕੁਐਂਸ ਪੈਦਾ ਕਰਦਾ ਹੈ; ਕਾਊਂਟਰ ਤੇ ਸਲਾਟ ਪੇਜ ਬਦਲਾਅ ਕਦਮ-ਦਰ-ਕਦਮ ਤੁਲਨਾ ਕੀਤੇ ਜਾ ਸਕਦੇ ਹਨ।

## ਫਾਈਲ ਲੇਆਊਟ

| ਫਾਈਲ                     | ਸਮੱਗਰੀ                                                                             |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | ਮੋਡਿਊਲ ਐਕਸਪੋਰਟ; ਪਬਲਿਕ ਇੰਟਰਫ਼ੇਸ ਫ਼ਰਮ ਪੈਕ ਰੂਟ ਤੋਂ ਇੰਪੋਰਟ।                            |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` ਅਤੇ ਰੈਂਡਮ-ਸਟ੍ਰੀਮ।                              |
| `src/clock.rs`           | `MockClock` ਤੇ ਪ੍ਰਤੀ-ਮਿਲੀਸਿਕੰਡ ਨਾਨੋਸਿਕੰਡ ਕਾਂਸਟੈਂਟ।                                 |
| `src/wake.rs`            | `MockWake`, ਥ੍ਰੈਡ-ਲੋਕਲ ਵੇਕ ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਤੇ ਡ੍ਰਾਈਵਰ ਨੰਬਰ।                            |
| `src/signal.rs`          | `SignalState`, `MockSignal` ਤੇ ਸਿਗਨਲ ਸਲਾਟ ਫ੍ਰੀ-ਲਿਸਟ।                                |
| `src/topo.rs`            | `MockTopo` ਤੇ ਤੈਅ 12 ਪ੍ਰੋਸੈਸਰ ਲੇਆਊਟ।                                               |
| `src/fs/`                | `MockFs` ਦਾ ਪੂਰੀ ਤਰ੍ਹਾਂ ਮੈਮੋਰੀ-ਅਧਾਰਿਤ ਡਾਇਰੈਕਟਰੀ-ਟ੍ਰੀ ਅਤੇ `MockFile` ਹੈਂਡਲ।                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` ਅਤੇ `FsBulkDirDriver` ਦੇ ਮੈਮੋਰੀ ਕਾਰਜਾਨਵਯਨ।                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ਤੇ `MockUnboundSock`।       |
| `src/net_ext.rs`         | `NetExtDriver` ਦੀ ਟਿਊਨਿੰਗ, ਪੀਕਿੰਗ ਅਤੇ ਹੈਸ਼ ਕੀਤੇ ਡੇਟਾਗ੍ਰਾਮ।                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`、`ShmDriver` ਅਤੇ `TtyDriver` ਦਾ ਅਨੁਕਰਣ, ਨਾਲ ਹੀ `MockSpawnRecord` / `MockShm` / `MockRawGuard`। |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`、`WatchDriver` ਅਤੇ `UdsHandlePassDriver` ਦਾ ਅਨੁਕਰਣ। |
| `src/ext.rs`             | `ExtChaosCfg`、`ExtChaosStat` ਅਤੇ ਐਕਸਟੈਂਸ਼ਨ ਫਾਲਟ-ਇੰਜੈਕਸ਼ਨ ਕਾਊਂਟਰ।                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, ਐਪਰੇਸ਼ਨ-ਕਤਾਰ ਅਤੇ ਤਕਰਾਰੀ ਅਸੈਂਕਰਨਸ ਟਾਸਕ।                        |
| `examples/mock_chaos.rs` | ਪੂਰਾ ਡਿਮੋ: ਟੌਪੋਲੋਜੀ, ਜ਼ੀਰੋ-ਕੋਪੀ, ਕੈਂਸਲ, ਫਾਈਲ, ਲੀਜ਼ਡ ਬਾਫ਼ਰ, ਪੇਜ ਰਿਕਲੇਮੇਸ਼ਨ ਤੇ ਕਲੌਕ। |

## ਵਰਤੋਂ ਤੇ ਇੰਟਰਫ਼ੇਸ

```rust
//! ਇੱਕਲੇ-ਥ੍ਰੇਡ 'ਤੇ ਨਿਰਪੇਖ ਚਾਓਸ ਬੈਕਐਂਡ ਚਲਾਉਣਾ: ਮੋਕ ਟੋਪੋਲੋਜੀ ਦੀ ਪਛਾਣ, ਦੋ-ਪੜਾਵਾਂ ਵਾਲੇ ਜ਼ੀਰੋ-ਕੋਪੀ ਭੇਜਣ,
//! ਕਰਨਲ ਬਫਰ ਰੱਖਦੇ ਹੋਏ ਫਿਊਚਰ ਰੱਦ ਕਰਨਾ, ਮੋਕ ਫਾਈਲ ਨੂੰ ਮੋਕ ਸੌਕਟ ਵਿੱਚ ਸਟ੍ਰੀਮ ਕਰਨਾ,
//! ਮੈਨੇਜਡ-ਰਿਸਿਥ ਬਫਰ ਲੁੱਥਣਾ ਅਤੇ 4KB ਸਲਾਟ-ਪੇਜ ਘਟਾਉਣਾ।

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

/// ਦੁਹਰਾਉਣਯੋਗ ਫੋਲਟ-ਸਟ੍ਰੀਮ ਦਾ ਬੀਜ।
const SEED: u64 = 0x5eed_cafe;
/// ਜ਼ੀਰੋ-ਕੋਪੀ ਦਰਸਾਵਾਰੀ ਦਾ ਲੋਡ।
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// ਮੋਕ ਫਾਈਲ ਵਿੱਚ ਲਿਖਣ ਲਈ ਲੋਡ।
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// ਮੈਨੇਜਡ-ਰਿਸਿਥ ਵਿੱਚ ਭੇਜਣ ਲਈ ਲੋਡ।
const MANAGED_TEXT: &[u8] = b"managed receive";
/// ਇੱਕ ਮੋਕ ਮਿਲੀਸੈਕੰਡ ਦੇ ਨਾਨੋਸੈਕੰਡ ਗਿਣਤੀ।
const NS_PER_MS: u64 = 1_000_000;
/// ਪੇਜ-ਸੰਕੁਚਨ ਦਰਸਾਵਾਰੀ ਵਿੱਚ ਸਬਮਿੱਟ ਕੀਤੇ ਸਲਾਟਾਂ ਦੀ ਗਿਣਤੀ, ਦੋ 4KB ਪੇਜ ਤੋਂ ਵੱਧ।
const BURST_CNT: usize = 130;

/// ਲੂਪ ਸਟੈਪਾਂ ਵਿੱਚਕਾਰ `fut` ਦੀ ਪਾਲਣ ਕਰਨੀ, ਪੂਰਤਾ ਤੱਕ।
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

/// 12 CPU, ਦੋ ਨੋਡਾਂ ਵਾਲੀ ਟੋਪੋਲੋਜੀ ਅਤੇ ਇੱਕ ਕੋਰ-ਪਲੇਸਮੈਂਟ ਮੁੱਤਰ ਕਰਨਾ।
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

/// ਦੋ-ਪੜਾਵਾਂ ਵਾਲਾ ਜ਼ੀਰੋ-ਕੋਪੀ ਭੇਜਣ ਅਦਾ ਕਰਨਾ ਅਤੇ ਉਹੀ ਬਲੌਕ ਬਫਰ ਵਾਪਸ ਕਰਨਾ।
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ਪਹਿਲਾ ਪੜਾਅ: ਕਰਨਲ `MORE` ਭੇਜਦਾ ਹੈ ਅਤੇ ਬਫਰ ਰੱਖਦਾ ਹੈ।
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ਦੂਜਾ ਪੜਾਅ: `NOTIF` ਫਿਊਚਰ ਨੂੰ ਜਗਾਉਂਦਾ ਹੈ ਅਤੇ ਉਹੀ ਬਲੌਕ ਬਫਰ ਵਾਪਸ ਕਰਦਾ ਹੈ।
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

/// ਕਰਨਲ ਬਫਰ ਰੱਖਦੇ ਹੋਏ ਜ਼ੀਰੋ-ਕੋਪੀ ਫਿਊਚਰ ਸੁਟਣਾ।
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

  // ਫਿਊਚਰ ਖ਼ਤਮ ਹੋ ਚੁੱਕਾ ਹੈ, ਪਰ ਸਲਾਟ ਅਜੇ ਬਫਰ ਰੱਖ ਰਿਹਾ ਹੈ।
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

/// ਮੋਕ ਫਾਈਲ ਵਿੱਚ ਲਿਖਣਾ, ਥਾਂ ਰਿਜ਼ਰਵ ਕਰਨੀ ਅਤੇ ਉਸਨੂੰ ਮੋਕ ਸੌਕਟ ਵਿੱਚ ਸਟ੍ਰੀਮ ਕਰਨਾ।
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

/// ਮੈਨੇਜਡ-ਰਿਸਿਥ ਬਫਰ ਲੁੱਥਣਾ ਅਤੇ ਇੰਜੈਕਟ ਕੀਤੀ ਖ਼ਾਲੀਸ਼ੀ ਬਾਖ਼ ਦੇਣੀ।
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

/// ਕੁਝ ਸਲਾਟ-ਪੇਜ ਭਰਨਾ, ਫਿਰ ਖਾਲੀ ਪੇਜ ਐਲਾਕੇਟਰ ਨੂੰ ਵਾਪਸ ਕਰਨਾ।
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
  // ਰੀਕਲਮਡ ਪੇਜ ਦੇ ਧੀੜੇ ਕੰਪਲੀਸ਼ਨ ਦੇ ਪਹੁੰਚਣ ਅਤੇ ਸੁਟੇ ਜਾਣ ਦਾ ਇੰਤਜ਼ਾਰ ਕਰਨਾ।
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

/// ਦੋ ਕਲੌਕ ਪੜ੍ਹਨਾ ਅਤੇ ਮੈਨੁਅਲ ਤੌਰ 'ਤੇ ਡ੍ਰਾਈਵਰ-ਸਮਾਂ ਅੱਗੇ ਵਧਾਉਣਾ।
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

/// ਚਾਓਸ-ਇੰਜਣ ਵੱਲੋਂ ਇਕੱਠੇ ਕੀਤੇ ਗਏ ਕਾਊਂਟਰ ਮੁੱਤਰ ਕਰਨਾ।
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

ਪੂਰਾ ਚੱਲਣਯੋਗ ਪ੍ਰਦਰਸ਼ਨ [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) ਵਿੱਚ ਦੇਖੋ।

## ਇੰਟਰਫ਼ੇਸ

### ਡ੍ਰਾਈਵਰ ਤੇ ਪਲਾਟਫ਼ਾਰਮ

`MockPlatform` `Platform` ਨੂੰ ਅਮਲ ਵਿੱਚ ਲਾਉਂਦਾ ਹੈ: `probe_topo` `MockTopo` ਵਾਪਸ ਕਰਦਾ ਹੈ, `new_driver` ਡ੍ਰਾਈਵਰ ਤੇ ਵੇਕ ਹੈਂਡਲ ਵਾਪਸ ਕਰਦਾ ਹੈ; ਅਸੋਸੀਏਟਡ ਟਾਈਪ `Topo`, `Wake` ਤੇ `Driver` ਕ੍ਰਮਵਾਰ `MockTopo`, `MockWake` ਤੇ `MockDriver` ਹਨ।

`MockDriver` ਪੂਰੇ ਟੈਸਟ ਲੂਪ ਦੀ ਸਥਿਤੀ ਸੰਭਾਲਦਾ ਹੈ; ਇਸ ਨੂੰ ਸਿਰਫ਼ ਉਸ ਥ੍ਰੈਡ 'ਤੇ ਵਰਤਿਆ ਜਾ ਸਕਦਾ ਹੈ ਜਿਸ ਨੇ ਇਸ ਨੂੰ ਬਣਾਇਆ।

- `new` / `with_chaos`: `DriverCfg` ਅਨੁਸਾਰ ਸ਼ਾਂਤ ਡਰਾਈਵਰ ਬਣਾਓ, ਜਾਂ ਸਪਸ਼ਟ ਕੇਓਸ ਕੌਨਫ਼ਿਗਰੇਸ਼ਨ ਨਾਲ ਬਣਾਓ; ਦੋਵੇਂ `Rc<Self>` ਅਤੇ `MockWake` ਵਾਪਸ ਕਰਦੇ ਹਨ। ਅਵੈਧ `DriverCfg` ਜਿਓਮੈਟਰੀ ਕਿਸੇ ਵੀ ਡਰਾਈਵਰ ਸਥਿਤੀ ਦੇ ਰਜਿਸਟਰ ਹੋਣ ਤੋਂ ਪਹਿਲਾਂ ਹੀ `InvalidInput` ਨਾਲ ਰੱਦ ਕੀਤੀ ਜਾਂਦੀ ਹੈ।
- `tick`: ਸਟੇਜਡ ਕੁਇਊ ਨੂੰ ਇਨ-ਫ਼ਲਾਈਟ ਲਿਸਟ ਵਿੱਚ ਭੇਜਦਾ ਹੈ ਤੇ ਇੱਕ ਕਦਮ ਅੱਗੇ ਵਧਾਉਂਦਾ ਹੈ; ਇਸ ਕਦਮ ਵਿੱਚ ਕੰਪਲੀਟ ਹੋਏ ਓਪਰੇਸ਼ਨਾਂ ਦੀ ਗਿਣਤੀ ਵਾਪਸ ਕਰਦਾ ਹੈ।
- `advance_clock` / `now_ns`: ਮੈਨੁਅਲੀ ਅੱਗੇ ਵਧਾਉਂਦਾ ਜਾਂ ਸਿਮੂਲੇਟਡ ਸਮਾਂ ਪੜ੍ਹਦਾ ਹੈ।
- `chaos_stat`: ਕਾਊਂਟਰ ਸਨਾਪਸ਼ਾਟ ਲੈਂਦਾ ਹੈ।
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: ਇਨ-ਫ਼ਲਾਈਟ ਸਲਾਟਾਂ ਦੀ ਗਿਣਤੀ, 4KB ਪੇਜਾਂ ਦੀ ਗਿਣਤੀ, ਜੈਨੇਰੇਸ਼ਨ ਫ਼ਲੋਰ ਤੇ ਕੁੱਲ ਰਿਕਲੇਮਡ ਪੇਜਾਂ ਦੀ ਗਿਣਤੀ।
- `raw_wait_slot_cnt`: ਮੂਲ ਤੌਰ 'ਤੇ ਤਿਆਰ ਉਡੀਕ ਸਲਾਟਾਂ ਦੀ ਗਿਣਤੀ; ਸਿਫ਼ਰ ਦਾ ਅਰਥ ਹੈ ਕਿ ਕੋਈ ਸਲਾਟ ਲੀਕ ਨਹੀਂ ਹੋਇਆ।
- `tcp_pair` / `uds_pair`: ਇੱਕ ਜੋੜਾ ਕਨੈਕਟਡ ਸਟ੍ਰਿਮ ਐਂਡਪੁਆਇੰਟਸ ਬਣਾਉਂਦਾ ਹੈ।
- `set_direct_io`: ਬਿਨਾਂ-ਬਫਰ ਖੋਲ੍ਹਣ ਦੀ ਘੋਲੀ ਛਡਣ ਦਾ ਚੋਣ।
- `take_wake_cnt` / `take_wake_record`: ਲੋਕਲ ਵੇਕ ਰਿਕਾਰਡ ਪੜ੍ਹਕੇ ਜ਼ੀਰੋ ਕਰਦਾ ਹੈ; ਦੂਜਾ ਹਾਲਤਕਾਰਤਾ ਵਿੱਚ ਸਿਰਫ਼ ਕਾਊਂਟ ਵਾਪਸ ਕਰਦਾ ਹੈ, ਪਹਿਲਾਂ ਦਾ `take_wake_record` ਇਸ ਤੋਂ ਇਲਾਵਾ ਅਖੀਰੀ ਵਾਰ ਓਨਰ ਥ੍ਰੈਡ ਰਾਹੀਂ `wake_from_core` ਰਜਿਸਟਰ ਹੋਣ ਵਾਲੀ ਸੋਰਸ ਕੋਰ ਵੀ ਵਾਪਸ ਕਰਦਾ ਹੈ।
- `Clock` ਅਮਲ ਵਿੱਚ ਲਾਉਂਦਾ ਹੈ: `now_ns` ਸਿਮੂਲੇਟਡ ਕਲੌਕ ਤੇ ਫ਼ਾਰਵਰਡ ਕਰਦਾ ਹੈ।
- `IoDriver` ਅਮਲੀਕਾਰੀ ਕਰਨਾ: `flush_submit` ਸੰਕਾਲਿਤ ਕਤਾਰ ਨੂੰ ਤਬਦੀਲ ਕਰਦਾ ਹੈ, `submit_wait` ਸਿਰਫ਼ ਇੱਕ ਮਾਸ਼ਿਕ ਸਟੈਪ ਅੱਗੇ ਵਧਾਉਂਦਾ ਹੈ ਅਤੇ `timeout` ਨੂੰ ਮਾਨੂਸਾ ਕਰਦਾ ਹੈ, `reclaim_idle` ਟੁਰੰਤ ਖਾਲੀ ਪੇਜ ਰੀਕਲਮ ਕਰਦਾ ਹੈ, `local_wake` ਇਸ ਲੂਪ ਵੱਲ ਸੂਚੀ ਦੇਣ ਵਾਲਾ ਵੇਕ-ਹੈਂਡਲ ਵਾਪਸ ਕਰਦਾ ਹੈ। ਮੋਕ ਅਸਲੀ ਥ੍ਰੇਡ ਪਾਰਕ ਨਹੀਂ ਕਰਦਾ: ਨੈੱਟਵਰਕ ਅਤੇ ਫਾਈਲ ਅਵਸਥਾਵਾਂ ਮਾਲਿਕ ਥ੍ਰੇਡ ਦੇ ਹਨ, ਦੋ ਕਦਮਾਂ ਵਿੱਚਕਾਰ ਐਪਰੇਸ਼ਨ ਪੂਰੀ ਕਰਨ ਵਾਲਾ ਕੋਈ ਬਾਹਰੀ ਸਰੋਤ ਨਹੀਂ ਹੈ; ਰਿਮੋਟ ਵੇਕ ਸਿਰਫ਼ ਮਾਲਿਕ ਥ੍ਰੇਡ ਨੂੰ `unpark` ਕਰਦਾ ਹੈ, ਨਿਰੀਖਣ ਲਈ ਅਸਲੀ ਪਾਰਕ ਕਰਨਾ ਪਰਵਰਤਾ ਹੈ। ਅਸਲੀ ਬਲਾਕਿੰਗ ਨਿਰਪੇਖਤਾ ਨੂੰ ਢਾਹੇਗੀ ਅਤੇ Miri ਦੀ ਜਾਂਚ ਅਸਮਰੱਥ ਬਣਾਵੇਗੀ, ਇਸ ਲਈ ਰਹਿਣ-ਸਮੇਂ ਦਾ ਅਰਥ ਆਹਣੀ ਵੱਲੋਂ ਕੰਪਲੀਸ਼ਨ ਦੀ ਪਾਲਣ ਅਤੇ ਮੁੜ-ਅੱਗੇ-ਵਧਾਉਣ ਦੀ ਮੰਗ ਕਰਦਾ ਹੈ, ਕਰਨਲ `submit_wait` ਦੀ ਬਲਾਕਿੰਗ-ਸਮੇਂ ਵਜੋਂ ਸਮਝਿਆ ਨਹੀਂ ਜਾ ਸਕਦਾ।
- ਇੱਕੋ ਸਮੇਂ `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ਤੇ `FsDriver` ਅਮਲ ਵਿੱਚ ਲਾਉਂਦਾ ਹੈ; ਫਾਈਲ ਤੇ ਸਾਕੇਟ ਰਿਕੁਐਸਟਾਂ ਨੂੰ ਉਸੇ ਇਨ-ਫ਼ਲਾਈਟ ਲਿਸਟ ਵਿੱਚ ਲਾਈਨ ਵਿੱਚ ਲਗਾਉਂਦਾ ਹੈ।

### ਚੋਸ ਕਾਨਫ਼ਿਗ ਤੇ ਕਾਊਂਟ

`ChaosCfg` ਫ਼ੌਲਟ ਰੇਟ ਦਾ ਵੇਰਣਨ ਕਰਦਾ ਹੈ; ਪ੍ਰਸੈਂਟੇਜ ਫ਼ੀਲਡਾਂ `with_*` ਮੈਥਡਾਂ ਰਾਹੀਂ ਸੈੱਟ ਕਰਨ 'ਤੇ 100 ਤੱਕ ਟ੍ਰਿੰਕ ਕੀਤੀਆਂ ਜਾਂਦੀਆਂ ਹਨ।

- `seed`: ਰੀਪ੍ਰੋਡੁਸੀਭਲ ਰੈਂਡਮ ਸਟ੍ਰੀਮ ਦਾ ਸੀਡ।
- `reorder_pct`: ਕੰਪਲੀਸ਼ਨ ਰੀਆਰਡਰ ਦੇ ਪ੍ਰਸੈਂਟ।
- `short_io_pct`: ਟ੍ਰਾਂਸਫ਼ਰ ਟ੍ਰੰਕੇਟਿਡ ਹੋਣ ਦੇ ਪ੍ਰਸੈਂਟ।
- `short_max_len`: ਛੋਟੇ ਟ੍ਰਾਂਸਫ਼ਰ ਦਾ ਵੱਧੋ-ਵੱਧ ਬਾਈਟਾਂ।
- `enobufs_pct`: ਮੈਨੇਜਡ ਬਾਫ਼ਰ ਅਲੌਕੇਸ਼ਨ ਫ਼ੇਲ ਦੇ ਪ੍ਰਸੈਂਟ।
- `zc_notif_delay_max`: ਜ਼ੀਰੋ-ਕਾਪੀ ਨੋਟੀਫਿਕੇਸ਼ਨ ਤੋਂ ਪਹਿਲਾਂ ਦੀ ਅਧਿਕਤਮ ਦੇਰੀ-ਟਿਕਾਂ ਦੀ ਗਿਣਤੀ; ਟਾਈਪ ਇਹ ਯਕੀਨੀ ਬਣਾਉਂਦੀ ਹੈ ਕਿ ਇਹ ਜ਼ੀਰੋ ਨਹੀਂ ਹੈ।
- `stale_cqe_pct`: ਦੇਰੀ-ਵਾਲੇ ਕੰਪਲੀਸ਼ਨ ਛੱਡਣ ਦੇ ਪ੍ਰਸੈਂਟ।
- `reclaim_every_tick`: ਹਰ ਕਿੰਨੇ ਟਿੱਕ 'ਤੇ ਆਇਡਲ ਪੇਜ ਰਿਕਲੇਮ ਕਰਨਾ ਹੈ; ਜ਼ੀਰੋ ਦਾ ਮਤਲਬ ਬੰਦ।
- `new`: ਸ਼ਾਂਤ ਕਾਨਫ਼ਿਗ, ਕੋਈ ਫ਼ੌਲਟ ਇਨਜੈਕਟ ਨਹੀਂ; `Default` `new(0)` ਦੇ ਬਰਾਬਰ।
- `stress`: ਉੱਚ-ਤਣਾਅ ਕਾਨਫ਼ਿਗ — ਰੀਆਰਡਰ 40%, ਛੋਟਾ ਟ੍ਰਾਂਸਫ਼ਰ 35%, ਛੋਟੇ ਟ੍ਰਾਂਸਫ਼ਰ ਲੀਮਿਟ 64 ਬਾਈਟ, ਐਕਸਹੌਸ਼ਟਨ 15%, ਨੋਟੀਫ਼ਿਕੇਸ਼ਨ ਡੇਲੀ 3 ਟਿੱਕ, ਦੇਰੀ-ਵਾਲੇ 30%, ਹਰ 16 ਟਿੱਕ 'ਤੇ ਰਿਕਲੇਮ।
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ਹਰ ਫ਼ੀਲਡ ਵਿਅਕਤੀਗਤ ਤੌਰ 'ਤੇ ਓਵਰਰਾਈਡ।

`ChaosStat` ਕਾਊਂਟਰ ਸੰਭਾਲਦਾ ਹੈ: `submit_cnt` ਸਬਮਿੱਟ ਗਿਣਤੀ, `complete_cnt` ਕੰਪਲੀਸ਼ਨ ਗਿਣਤੀ, `reorder_cnt` ਅਨੁਕ੍ਮਿਤ ਗਿਣਤੀ, `short_io_cnt` ਛੋਟੀ-ਟ੍ਰਾਂਸਫ਼ਰ ਗਿਣਤੀ, `enobufs_cnt` ਖ਼ਾਲੀਸ਼ੀ ਗਿਣਤੀ (ਪੂਲ ਖ਼ਾਲੀਸ਼ੀ ਅਤੇ ਇੰਜੈਕਟ ਕੀਤੀ ਖ਼ਾਲੀਸ਼ੀ ਦੋਵੇਂ ਗਿਣਤੀ ਵਿੱਚ ਸ਼ਾਮਲ), `zc_more_cnt` `MORE` ਵਾਲੇ ਪਹਿਲੇ ਕੰਪਲੀਸ਼ਨ ਗਿਣਤੀ, `zc_notif_cnt` ਸੂਚਨਾ-ਕੰਪਲੀਸ਼ਨ ਗਿਣਤੀ, `cancel_cnt` ਚਾਲੂ ਟਾਸਕ ਸੁਟੇ ਗਿਣਤੀ, `orphan_drop_cnt` ਆਰਫ਼ਨ ਸਲਾਟ ਰਿਲੀਜ਼ ਗਿਣਤੀ (ਕੰਪਲੀਸ਼ਨ 'ਤੇ ਛੁਡੇ ਆਰਫ਼ਨ ਸਲਾਟ ਅਤੇ ਕਿਸੇ ਵੀ ਥ੍ਰੇਡ ਦੇ ਵਿਹਰਣ 'ਤੇ ਛੁਡੇ ਅ-ਅਪਣਾਏ ਏੰਡਪੁਆਇੰਟ ਦੋਵੇਂ ਗਿਣਤੀ ਵਿੱਚ ਸ਼ਾਮਲ), `stale_cqe_injected_cnt` ਇੰਜੈਕਟ ਕੀਤੇ ਧੀੜੇ ਕੰਪਲੀਸ਼ਨ ਗਿਣਤੀ, `stale_cqe_ignored_cnt` ਸੁਟੇ ਧੀੜੇ ਕੰਪਲੀਸ਼ਨ ਗਿਣਤੀ, `reclaim_page_cnt` ਰੀਕਲਮਡ ਪੇਜ ਗਿਣਤੀ।

`is_enobufs` ਇਹ ਜਾਣਦਾ ਹੈ ਕਿ ਖ਼ਤਾ ਕੀ ਇੰਜੈਕਟ ਕੀਤੀ ਖ਼ਾਲੀਸ਼ੀ ਹੈ: `OutOfMemory` ਵਜੋਂ ਵਰਗੀਕ੍ਰਿਤ, ਅਤੇ ਸਿਸਟਮ-ਕੋਡ ਇੰਜੈਕਸ਼ਨ ਮਾਰਕਰ `105` ਦੇ ਬਰਾਬਰ ਹੈ। ਖ਼ਤਾ-ਮੁੱਲ ਜ਼ੀਰੋ-ਐਲਾਕੇਸ਼ਨ ਹੈ, ਪੂਲ ਖ਼ਾਲੀਸ਼ੀ ਅਤੇ ਇੰਜੈਕਟ ਕੀਤੀ ਖ਼ਾਲੀਸ਼ੀ ਉਹੀ ਖ਼ਤਾ ਵਾਪਸ ਕਰਦੇ ਹਨ।

### ਟੌਪੋਲੋਜੀ

`MockTopo` 2 NUNM (NON-UNIFORM MEMORY ACCESS) ਨੋਡ ਦਾ ਸਿਮੂਲੇਸ਼ਨ ਕਰਦਾ ਹੈ; ਹਰ ਨੋਡ 'ਤੇ 2 ਪ੍ਰਿਫ਼ਾਰਮੈਂਸ ਕੋਰ ਤੇ 2 ਐਨਰਜੀ-ਐਫ਼ਿਸ਼ੀਐਂਟ ਕੋਰ ਹਨ, ਹਰ ਪ੍ਰਿਫ਼ਾਰਮੈਂਸ ਕੋਰ ਨਾਲ 2 ਹੈਰਟ-ਥ੍ਰੈਡ ਬ੍ਰਦਰ, ਕੁੱਲ 12 ਲੌਜਿਕਲ ਪ੍ਰੋਸੈਸਰ।

- `new` / `with_cpu_li` / `Default`: ਡਿਫ਼ੌਲਟ ਲੇਆਊਟ ਬਣਾਉਂਦਾ ਹੈ, ਜਾਂ ਕਾਲਰ ਦੁਆਰਾ ਦਿੱਤੇ ਗਏ ਪ੍ਰੋਸੈਸਰ ਲਿਸਟ ਅਨੁਸਾਰ ਬਣਾਉਂਦਾ ਹੈ।
- `reset_pin`: ਕਰੰਟ ਥ੍ਰੈਡ ਦਾ ਕੋਰ-ਪਿੰਨ ਰਿਕਾਰਡ ਸਾਫ਼ ਕਰਦਾ ਹੈ।
- `Topology`: `probe` ਤੈਅ ਲੇਆਊਟ ਵਾਪਸ ਕਰਦਾ ਹੈ, `allowed_cpu_li` ਪ੍ਰੋਸੈਸਰ ਲਿਸਟ ਦਿੰਦਾ ਹੈ, `pin_current` ਕਰੰਟ ਪ੍ਰੋਸੈਸਰ ਰਿਕਾਰਡ ਕਰਦਾ ਹੈ, `pin_verify` ਰਿਕਾਰਡ ਦੀ ਜਾਂਚ ਕਰਦਾ ਹੈ।

### ਵੇਕ

`MockWake` ਕ੍ਰਾਸ-ਥ੍ਰੈਡ ਵੇਕ ਹੈਂਡਲ ਹੈ; ਇਹ `RemoteWake` ਅਮਲ ਵਿੱਚ ਲਾਉਂਦਾ ਹੈ।

- `wake` / `wake_from_core`: ਓਨਰ ਥ੍ਰੈਡ 'ਤੇ ਕਾਊਂਟ ਵਧਾਉਂਦਾ ਹੈ; `wake_from_core` ਸੋਰਸ ਕੋਰ ਵੀ ਰਿਕਾਰਡ ਕਰਦਾ ਹੈ; ਦੂਜੇ ਥ੍ਰੈਡ 'ਤੇ ਦੋਵੇਂ ਸਿਰਫ਼ `Thread::unpark` ਕਾਲ ਕਰਦੇ ਹਨ, ਰਜਿਸਟ੍ਰੀ ਨਹੀਂ ਬਦਲਦੇ।
- ਡ੍ਰਾਈਵਰ ਖਤਮ ਹੋਣ ਤੋਂ ਬਾਅਦ ਆਉਣ ਵਾਲੇ ਵੇਕ ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਐਂਟਰੀ ਦੁਬਾਰਾ ਨਹੀਂ ਬਣਾਉਂਦੇ; ਥ੍ਰੈਡ-ਲੋਕਲ ਰਜਿਸਟ੍ਰੀ ਰਿਹਾ ਹੋਈ ਨਹੀਂ।
- `MockDriver::take_wake_record` ਕਾਊਂਟ ਤੇ ਅਖੀਰੀ ਸੋਰਸ ਕੋਰ ਪੜ੍ਹਕੇ ਜ਼ੀਰੋ ਕਰਦਾ ਹੈ; `take_wake_cnt` ਸਿਰਫ਼ ਕਾਊਂਟ ਵਾਪਸ ਕਰਦਾ ਹੈ, ਉਹੀ ਰਿਕਾਰਡ ਜ਼ੀਰੋ ਕਰਦਾ ਹੈ।

### ਕਲੌਕ

`MockClock` ਇੱਕ ਮਨੋਟੋਨਿਕ ਕਲੌਕ ਹੈ ਜੋ ਓਪਰੇਟਿੰਗ ਸਿਸਟਮ ਦਾ ਸਮਾਂ ਨਹੀਂ ਪੜ੍ਹਦਾ।

- `new`: ਜ਼ੀਰੋ ਟਾਈਮ 'ਤੇ ਰੁਕਦਾ ਹੈ।
- `now_ns` / `tick_cnt`: ਕਰੰਟ ਨਾਨੋਸਿਕੰਡ ਤੇ ਚੱਲੇ ਕਦਮਾਂ ਦੀ ਗਿਣਤੀ।
- `advance` / `advance_ns`: ਸਮਾਂ-ਅੰਤਰ ਜਾਂ ਨਾਨੋਸਿਕੰਡ ਅਨੁਸਾਰ ਅੱਗੇ ਵਧਾਉਂਦਾ ਹੈ; ਸੈਚੁਰੇਟਿਡ ਐਡਿਸ਼ਨ।
- `step_tick`: ਦਿੱਤੇ ਨਾਨੋਸਿਕੰਡ ਅੰਤਰ ਅੱਗੇ ਵਧਾਉਂਦਾ ਹੈ ਤੇ ਕਦਮਾਂ ਦੀ ਗਿਣਤੀ ਵਧਾਉਂਦਾ ਹੈ।
- `Clock::now_ns`: ਅੰਤਰੀ ਮੈਥਡ ਦੇ ਨਾਮ ਸਮਾਨ; ਉਹੀ ਰਿਡਿੰਗ ਤੇ ਫ਼ਾਰਵਰਡ ਕਰਦਾ ਹੈ।

### ਫਾਈਲ ਸਿਸਟਮ

`MockFs` `FsDriver` ਦੇ ਪਿੱਛੇ ਦਾ ਪਿਊਰ ਇਨ-ਮੈਮੋਰੀ ਅੰਦਾਜ਼ ਹੈ: ਰੂਟ ਡਾਇਰੈਕਟਰੀ `/` ਹੈ; ਪਾਥ `/` ਤੇ `\` ਨਾਲ ਕਟੇ ਜਾਂਦੇ ਹਨ ਤੇ `.` ਤੇ `..` ਹੱਲ ਹੁੰਦੇ ਹਨ; ਹਰ ਖੋਲ੍ਹੀ ਗਈ ਫਾਈਲ ਇੱਕ ਹੈਂਡਲ ਨਾਲ ਜੁੜਦੀ ਹੈ; ਡਾਇਰੈਕਟਰੀ ਲਿਸਟ ਨਾਮ ਅਨੁਸਾਰ ਸੋਰਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। `MockFile` ਨੰਬਰਡ ਹੈਂਡਲ ਹੈ; ਇਹ `Debug` ਅਮਲ ਵਿੱਚ ਲਾਉਂਦਾ ਹੈ।

- ਖੋਲ੍ਹਣ ਵੇਲੇ `direct`、`create`、`create_new` ਅਤੇ `truncate` ਦੀ ਜਾਂਚ ਕਰੋ; ਪਿਤਾ ਪਥ ਨੂੰ ਡਾਇਰੈਕਟਰੀ ਹੋਣਾ ਚਾਹੀਦਾ ਹੈ; ਏਕਾਧਿਕਾਰੀ ਸਿਰਜਣਾ ਵੇਲੇ ਪਹਿਲਾਂ ਹੀ ਵਰਤੇ ਜਾ ਰਹੇ ਨਾਮ (ਲਟਕਦੇ ਸਿੰਬੋਲਿਕ ਲਿੰਕ ਸਮੇਤ) ਮਿਲਣ 'ਤੇ `AlreadyExists` ਵਾਪਸ ਕਰੋ, ਅਤੇ ਅੰਤਿਮ ਹਿੱਸੇ ਦੇ ਲਿੰਕ ਦੀ ਪਾਲਣਾ ਨਾ ਕਰੋ।
- ਕੇਵਲ ਐਪੈਂਡ ਲਈ ਖੋਲ੍ਹਣ 'ਤੇ ਹੀ ਲਿਖਣ ਦੀ ਆਗਿਆ ਮਿਲ ਜਾਂਦੀ ਹੈ, ਅਤੇ ਲਿਖਤ ਹਮੇਸ਼ਾ ਫ਼ਾਈਲ ਦੇ ਅੰਤ 'ਤੇ ਹੁੰਦੀ ਹੈ; ਨਵੀਂ ਫ਼ਾਈਲ ਕਾਲ ਕਰਨ ਵਾਲੇ ਵੱਲੋਂ ਦਿੱਤੇ ਆਗਿਆ-ਬਿੱਟ ਵਰਤਦੀ ਹੈ, ਹੋਸਟ umask ਲਾਗੂ ਨਹੀਂ ਹੁੰਦੀ, ਅਤੇ ਮੁੜ ਖੋਲ੍ਹਣ ਨਾਲ ਮੌਜੂਦਾ ਆਗਿਆਵਾਂ ਨਹੀਂ ਬਦਲਦੀਆਂ।
- ਪੜ੍ਹਨ-ਲਿਖਣ ਦੀਆਂ ਆਗਿਆਵਾਂ ਖੋਲ੍ਹਣ ਵੇਲੇ ਦੇ ਮੋਡ ਅਨੁਸਾਰ ਜਾਂਚੀਆਂ ਜਾਂਦੀਆਂ ਹਨ; ਐਪੈਂਡ ਲਿਖਤ ਫ਼ਾਈਲ ਦੇ ਅੰਤ 'ਤੇ ਹੁੰਦੀ ਹੈ; ਗੈਰ-ਖਾਲੀ ਲਿਖਤ ਫ਼ਾਈਲ ਨੂੰ ਸਿਫ਼ਰ-ਵਿਸਤਾਰ ਕਰਦੀ ਹੈ; ਖਾਲੀ ਲਿਖਤ ਸਿਫ਼ਰ ਵਾਪਸ ਕਰਦੀ ਹੈ ਅਤੇ ਲੰਬਾਈ ਤੇ ਟਾਈਮਸਟੈਂਪ ਨਹੀਂ ਬਦਲਦੇ; `file_alloc` ਕੇਵਲ ਸਮਰੱਥਾ ਰਿਜ਼ਰਵ ਕਰਦਾ ਹੈ; `file_set_len` ਲੰਬਾਈ ਬਦਲਦਾ ਹੈ; ਐਡਰੈੱਸ ਸਪੇਸ ਤੋਂ ਵੱਧ ਲੰਬਾਈ ਰੱਦ ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਅਤੇ ਰਿਜ਼ਰਵੇਸ਼ਨ ਅਸਫਲ ਹੋਣ 'ਤੇ ਮੈਮੋਰੀ ਦੀ ਘਾਟ ਵਾਪਸ ਕੀਤੀ ਜਾਂਦੀ ਹੈ।
- ਰਜਿਸਟਰ ਕੀਤੇ ਮੂਲ ਹੈਂਡਲ ਰਜਿਸਟਰੇਸ਼ਨ ਵੇਲੇ ਦਾ ਖੋਲ੍ਹਣ ਮੋਡ ਅਤੇ inode ਜੀਵਿਤ ਰੱਖਦੇ ਹਨ; ਇਨ੍ਹਾਂ ਨੂੰ ਕੇਵਲ ਇੱਕ ਵਾਰ ਹੀ ਸੰਭਾਲਿਆ ਜਾ ਸਕਦਾ ਹੈ, ਅਤੇ ਸੰਭਾਲਣ ਤੋਂ ਬਾਅਦ ਬੰਦ ਕਰਨ 'ਤੇ ਮੂਲ ਰੈਫ਼ਰੈਂਸ ਛੱਡ ਦਿੱਤਾ ਜਾਂਦਾ ਹੈ।
- ਡਾਇਰੈਕਟਰੀ ਓਪਰੇਸ਼ਨ ਕ੍ਰਿਏਟ, ਰੀਕੁਰਸੀਵ ਕ੍ਰਿਏਟ, ਫਾਈਲ ਡਿਲੀਟ, ਖਾਲੀ ਡਾਇਰੈਕਟਰੀ ਡਿਲੀਟ, ਰੀਨੇਮ, ਡਾਇਰੈਕਟਰੀ ਸਿੰਕ ਤੇ ਲਿਸਟ ਕਵਰ ਕਰਦੇ ਹਨ; ਰੂਟ ਡਾਇਰੈਕਟਰੀ ਨੂੰ ਡਿਲੀਟ ਜਾਂ ਰੀਨੇਮ ਨਹੀਂ ਕੀਤਾ ਜਾ ਸਕਦਾ; ਰੀਨੇਮ ਡਾਇਰੈਕਟਰੀ ਨੂੰ ਆਪਣੇ ਭਾਜ਼ ਟ੍ਰੀ ਵਿੱਚ ਨਹੀਂ ਘੋਲ ਸਕਦਾ।
- ਪਾਥ ਜੇ ਸਹੀ UTF-8 ਨਾ ਹੋਵੇ, ਰੇਂਜ ਐਡਰੈਸ ਸਪੇਸ ਤੋਂ ਬਾਹਰ ਹੋਵੇ, ਡਾਇਰੈਕਟਰੀ ਖਾਲੀ ਨਾ ਹੋਵੇ — ਇਹ ਸਾਰੇ ਐਸੇ `io::ErrorKind` ਤੇ ਮੈਪ ਹੁੰਦੇ ਹਨ।

`FsDriver` ਦਾ ਸੰਬੰਧੀ ਟਾਈਪ `File` ਹੁੰਦਾ ਹੈ `MockFile`, ਵਿਧਾਵਾਂ ਸ਼ਾਮਲ ਹਨ `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ਅਤੇ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।

`SendFileDriver` ਦਾ `send_file_raw` ਸਿਮੂਲੇਟਡ ਫਾਈਲ ਤੋਂ ਦਿੱਤਾ ਅੰਤਰ ਪੜ੍ਹਕੇ ਸਟ੍ਰਿਮ ਐਂਡਪੁਆਇੰਟ 'ਤੇ ਲਿਖਦਾ ਹੈ; ਅਸਲ ਬਾਈਟਾਂ ਵਾਪਸ ਕਰਦਾ ਹੈ।

### ਬਾਫ਼ਰ ਪੂਲ ਤੇ ਸਾਕੇਟ

`MockBufPool` `NetDriver::buf_pool_new` ਦੁਆਰਾ ਬਣਾਇਆ ਜਾਂਦਾ ਹੈ; ਇਹ ਤੈਅ ਗਿਣਤੀ ਦੇ ਜ਼ੀਰੋ-ਇਨੀਸ਼ੀਅਲਾਈਜ਼ਡ ਚੰਕ ਸੰਭਾਲਦਾ ਹੈ।

- `total_cap` / `buf_len` / `free_cnt`: ਕੁੱਲ ਚੰਕ, ਹਰ ਚੰਕ ਦੇ ਬਾਈਟ ਤੇ ਕਰੰਟ ਖਾਲੀ ਚੰਕਾਂ ਦੀ ਗਿਣਤੀ।
- ਬਲਾਕ-ਪ੍ਰਾਪਤੀ ਵਿੱਚ ਅਸਫਲਤਾ `ENOBUFS` ਦੱਸਦੀ ਹੈ, ਇੰਜੈਕਟ ਕੀਤੀ ਖ਼ਾਲੀਸ਼ੀ ਵੀ ਉਸੇ ਖ਼ਤੇ 'ਤੇ ਪਹੁੰਚਦੀ ਹੈ; `buf_acquire` ਅਤੇ ਹਰ ਮੈਨੇਜਡ-ਰਿਸਿਥ ਮਾਰਗ ਇੱਕੋ ਇੰਜੈਕਸ਼ਨ ਕਾਊਂਟਰ ਸਾਂਝਾ ਕਰਦੇ ਹਨ, ਇਸ ਲਈ UDP ਮੈਨੇਜਡ-ਰਿਸਿਥ ਦੀ ਪੂਲ ਖ਼ਾਲੀਸ਼ੀ ਮੋਕ ਵਿੱਚ ਵੀ ਦਿਖਦੀ ਹੈ।
- `MockManagedBuf` ਕਿਰਾਏ 'ਤੇ ਦਿੱਤਾ ਚੰਕ ਹੈ: `as_slice` ਇਨੀਸ਼ੀਅਲਾਈਜ਼ਡ ਪ੍ਰਿਫ਼ਿਕਸ ਦਿੰਦਾ ਹੈ, `cap` ਪੂਰੇ ਚੰਕ ਦੀ ਕੈਪੈਸਿਟੀ ਦਿੰਦਾ ਹੈ; ਇਹ `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ਤੇ `SetLen` ਅਮਲ ਵਿੱਚ ਲਾਉਂਦਾ ਹੈ; ਡੈਸਟ੍ਰਕਟ 'ਤੇ ਚੰਕ ਪੂਲ ਨੂੰ ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।

`MockSock` ਡ੍ਰਾਈਵਰ 'ਤੇ ਨਿਵਾਸਿਤ ਸੌਕਟ ਹੈਂਡਲ ਹੈ। `MockUnboundSock` ਡ੍ਰਾਈਵਰ ਦੁਆਰਾ ਖੋਲ੍ਹਿਆ ਪਰ ਈਵੰਟ-ਲੂਪ ਨੂੰ ਹੋਰੇ ਨਹੀਂ ਦਿੱਤਾ ਗਿਆ ਹੈਂਡਲ ਹੈ; `sock_adopt` ਡ੍ਰਾਈਵਰ ਅਤੇ ਮਾਲਿਕ-ਥ੍ਰੇਡ ਦੀ ਜਾਂਚ ਕਰਦਾ ਹੈ, ਬਾਹਰੀ ਹੈਂਡਲ ਲਈ `Unsupported` ਦੱਸਦਾ ਹੈ; ਘੋਲੇ ਪਰ ਅਪਣਾਏ ਨਾ ਹੋਏ ਹੈਂਡਲ, ਭਾਵੇਂ ਇਸ ਥ੍ਰੇਡ ਵਿੱਚ ਜਾਂ ਦੂਜੇ ਥ੍ਰੇਡ ਵਿੱਚ ਵਿਹਰਣ, ਏੰਡਪੁਆਇੰਟ ਨੰਬਰ ਡ੍ਰਾਈਵਰ ਦੀ ਸਾਂਝੀ ਰਿਲੀਜ਼-ਕਤਾਰ ਵਿੱਚ ਲਿਖਦੇ ਹਨ, ਡ੍ਰਾਈਵਰ ਅਗਲੇ ਕਦਮ ਵਿੱਚ ਰਿਲੀਜ਼ ਕਰਦਾ ਹੈ, ਜੋ `UnboundSock` ਦਾ `Send` ਅਤੇ ਲੀਨੀਅਰ-ਮਾਲਕੀ ਸਮਮੋਹ ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਹੈ।

`NetDriver` ਦੀਆਂ ਮੈਥਡਾਂ `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ਤੇ `sock_close` ਹਨ; ਦੋ ਸਟੈਂਡਰਡ-ਲਿਬਰੇਰੀ ਸਾਕੇਟ ਤੋਂ ਅਪਾਊਜ਼ ਕਰਨ ਵਾਲੀਆਂ ਮੈਥਡਾਂ `Unsupported` ਵਾਪਸ ਕਰਦੀਆਂ ਹਨ।

`TcpDriver` `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` ਅਤੇ `tcp_shutdown` ਨੂੰ ਓਵਰਰਾਈਡ ਕਰਦਾ ਹੈ; `tcp_connect_with` ਪਹਿਲਾਂ ਕਨੈਕਟ ਕਰਦਾ ਹੈ, ਫਿਰ ਬਫ਼ਰ ਭੇਜਦਾ ਹੈ। ਵਾਈਲਡਕਾਰਡ ਲਿਸਨ ਦੁਆਰਾ ਸਵੀਕਾਰ ਕੀਤੇ ਕਨੈਕਸ਼ਨਾਂ ਲਈ ਕਲਾਇੰਟ ਵੱਲੋਂ ਡਾਇਲ ਕੀਤੇ ਨਿਸ਼ਾਨੇ ਨੂੰ ਸਥਾਨਕ ਐਡਰੈੱਸ ਮੰਨਿਆ ਜਾਂਦਾ ਹੈ; ਅਸਥਾਈ ਪੋਰਟ ਖ਼ਤਮ ਹੋਣ 'ਤੇ ਬਾਈਂਡ `AddrInUse` ਦੀ ਗਲਤੀ ਦਿੰਦਾ ਹੈ। `listen` ਕਾਲ ਕੀਤੇ ਬਿਨਾਂ ਸਟ੍ਰੀਮ ਸਾਕੇਟ 'ਤੇ accept ਕਰਨ 'ਤੇ `InvalidInput` ਨਾਲ ਪੂਰਾ ਹੁੰਦਾ ਹੈ।

`UdpDriver` `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`、`udp_recv_from`、`udp_recv_connected`、`udp_recv_meta_from`、`udp_recv_batch`、`udp_send_to`、`udp_send_connected`、`udp_send_batch` ਅਤੇ `udp_send_gso` ਨੂੰ ਕਵਰ ਕਰਦਾ ਹੈ; ਇਸ ਤੋਂ ਇਲਾਵਾ ਗੈਰ-ਬਲਾਕਿੰਗ `try_recv_from`、`try_recv_connected`、`try_send_to`、`try_send_connected`、`try_recv_batch`、`try_send_batch` ਅਤੇ `try_send_gso` ਵੀ ਹਨ। `udp_recv_meta_from` ਅਤੇ ਬੈਚ ਪਥ ਇੱਕੋ ਮੈਟਾਡੇਟਾ ਰਿਪੋਰਟ ਕਰਦੇ ਹਨ: `len` ਰਿਸੀਵ ਬਫ਼ਰ ਦੀ ਸਮਰੱਥਾ ਤੋਂ ਵੱਧ ਨਹੀਂ ਹੁੰਦਾ, `truncated` ਡੇਟਾਗ੍ਰਾਮ ਦੇ ਕੱਟੇ ਜਾਣ ਦਾ ਸੰਕੇਤ ਦਿੰਦਾ ਹੈ, ਅਤੇ ਸੈਗਮੈਂਟ ਆਕਾਰ ਤੇ ECN ਬਿੱਟਾਂ ਨੂੰ ਜਿਉਂ ਦਾ ਤਿਉਂ ਰੱਖਿਆ ਜਾਂਦਾ ਹੈ; ਡਿਫ਼ਾਲਟ `udp_recv_managed_from` `buf_acquire` ਰਾਹੀਂ ਬਲਾਕ ਲੈਂਦਾ ਹੈ ਅਤੇ ਹੋਰ ਮੈਨੇਜਡ ਬਲਾਕ-ਐਕਵਾਇਰਾਂ ਨਾਲ ਸਮਾਪਤੀ-ਇੰਜੈਕਸ਼ਨ ਸਾਂਝਾ ਕਰਦਾ ਹੈ। ਡਿਫ਼ਾਲਟ ਸੈਗਮੈਂਟੇਸ਼ਨ ਪੇਲੋਡ 1472 ਬਾਈਟ ਹੈ, ਡੇਟਾਗ੍ਰਾਮਾਂ ਲਈ ਅਸਥਾਈ ਪੋਰਟ 50000 ਤੋਂ ਅਲਾਟ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, ਅਤੇ ਸਮਾਪਤ ਹੋਣ ’ਤੇ ਬਾਈਂਡ `AddrInUse` ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ।

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ਤੇ `uds_shutdown` ਕਵਰ ਕਰਦਾ ਹੈ; ਪਾਥ ਲਿਸਟਨ ਟੇਬਲ ਯਕੀਨੀ ਬਣਾਉਂਦੀ ਹੈ ਕਿ ਉਹੀ ਪਾਥ ਸਿਰਫ਼ ਇੱਕ ਵਾਰ ਬਾਈਂਡ ਹੋ ਸਕਦਾ ਹੈ; ਲੋਕਲ ਐਡਰੈਸ ਅਣ-ਚੁਣਿਆ ਐਡਰੈਸ ਨਾਲ ਦਰਸਾਇਆ ਜਾਂਦਾ ਹੈ।

### ਵਿਸਥਾਰਤ ਚੇਅਸ ਸਿਮੂਲੇਸ਼ਨ

- `ExtChaosCfg` ਤੇ `ExtChaosStat`: ਅਲੱਗ-ਅਲੱਗ ਡਾਇਰੈਕਟਰੀ ਮਾਨੀਟਰਿੰਗ ਓਵਰਫਲੋ (`watch_overflow_pct`), ਗੜਬੜ ਕ੍ਰਮ (`watch_reorder_pct`), ਬਾਈਟ ਲਾਕ ਕਨਫਲਿਕਟ (`lock_conflict_pct`), UDS ਹੈਂਡਲ ਕੁਆਟਾ ਸੀਮਾ (`handle_quota_cap`) ਤੇ ਕੰਟਰੋਲ ਮੈਸੇਜ਼ ਟਰੰਕੇਸ਼ਨ (`cmsg_trunc_pct`) ਇੰਜੈਕਟ ਕਰਦੇ ਹਨ।
- ਕਵਰੇਜ਼ ਚਾਰਟ: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, ਹਾਰਡ-ਲਿੰਕ, ਸੌਫਟ-ਲਿੰਕ, ਰੇਂਜ ਲਾਕ, ਸਮਾਂ-ਮੋਹਰ ਤੇ ਵੈਕਟਰ ਪੜ੍ਹ-ਲਿਖਾਅ), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ਤੇ `TtyDriver`, ਸਾਰੇ ਸਿੰਗਲ-ਕੋਰ ਬਿਨਾ ਸਿਸਟਮ ਕਾਲਾਂ ਦੇ ਰਹਿੰਦੇ ਹਨ ਤੇ Miri ਦੀਆਂ ਕਡਾਵਰੀ ਚੈੱਕਾਂ ਨਾਲ ਅਨੁਕੂਲ ਹਨ।
- ਸੰਬੰਧਿਤ ਹੈਂਡਲ: `MockDirWatch`、`MockMountWatch`、`MockShm`、`MockSignal`、`MockRawGuard`; `MockDriver::proc_record` ਉਸ pid ਦਾ `MockSpawnRecord` ਵਾਪਸ ਕਰਦਾ ਹੈ, ਜਿਸ ਵਿੱਚ ਪ੍ਰੋਗਰਾਮ, ਆਰਗਿਊਮੈਂਟ, ਐਨਵਾਇਰਨਮੈਂਟ, ਵਰਕਿੰਗ ਡਾਇਰੈਕਟਰੀ, ਵਿਰਾਸਤੀ ਹੈਂਡਲ, ਡਿਲੀਵਰ ਕੀਤੇ ਸਿਗਨਲ ਅਤੇ ਮੁਅੱਤਲੀ ਸਥਿਤੀ ਦਰਜ ਹੁੰਦੇ ਹਨ।

## ਪ੍ਰਫਾਰਮਾਂਸ ਮੁਲਾਂਕਣ ਵਿਸਤਾਰ

${ ./bench/detail.md }
