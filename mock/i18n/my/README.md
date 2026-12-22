# hio_mock

hio ၏ deterministic chaos backend - single-core event loop အတွက် reproducible fault injection, pure in-memory file system နှင့် network, manual advance clock ကိုပေးစွမ်းသည်။ completion-based operations ၏ submit, complete, cancel နှင့် reclaim ကို test loop တစ်ခုတည်းထဲတွင် ထားရှိစေပြီး zero-copy, buffer lease နှင့် page reclaim path များကို actual kernel မရှိဘဲ နောက်ထပ်စစ်ဆေးနိုင်သည်။

## Performance benchmark

${ ./bench.md }

## အဓိကအင်္ဂါရပ်များ

- single-core fault injection: operation အားလုံးသည် တစ် thread တည်း၏ driver တွင် queue ချထားပြီး၊ seed အရ out-of-order completion၊ short transfer၊ managed buffer exhaustion နှင့် late completion များကို ထည့်သွင်းသည်။
- paged slot table: `PagedSlab` သည် 4KB page တစ်ခုဖြင့် in-flight slot ၆၄ ကို သိမ်းဆည်းနိုင်ပြီး၊ လွတ်နေသော page များကို exponential moving average watermark အရ period-wise reclaim သို့မဟုတ် manual reclaim ပေါ်တွင် release လုပ်သည်။ reclaim တက်လာသောအခါ `gen_floor` တက်ပြီး၊ late completion များသည် reused slot မှိုမထိမည်။
- Two-phase zero-copy - `tcp_send_zc` သည် `MORE` ပါသော completion ပထမဆုံးရရှိသည်၊ buffer သည် kernel ကတွင်ရှိနေဆဲ၊ ထို့နောက် `NOTIF` သည် task ကို wakeup လုပ်ပြီး block တစ်ခုတည်းကို ပြန်လည်အပ်နှံသည်။ task ကို drop ဖြစ်သောအခါ၊ `hio_slab::RawGuard` token သည် ownership ကို slot တွင်ထားရှိပြီး၊ notification ရောက်မှ release လုပ်သည်။
- Capability alignment - `cap()` သည် actually implemented capabilities တို့ကိုသာ declare လုပ်သည်၊ in-memory network တွင် kernel TLS descriptor မရှိသဖြင့် `ktls` သည် false ဖြစ်သည်။
- အမှတ်ဉာဏ်တစ်ခုလုံးနောက်ခံစနစ် - `MockFs` သည် ဒေါက်ယာမှတ်စဉ်နှင့် ဖိုင်အကြောင်းအရာများကို သိမ်းဆည်းထားပြီး၊ `MockNet` သည် ဘိုက်စ်ပတ်ကွင်းများဖြင့် စတရီးမအဆုံးသတ်များကို ချိတ်ဆက်ပေးသည်။ ဒေတာဂရမ်များသည် အစုလိုက်ပို့/ရယုခြင်း၊ အပိုင်းလိုက် offload၊ ချိတ်ဆက်ပြီးသားပို့/ရယုခြင်း (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`)၊ TTL နှင့် ECN ဘစ်များကို ပံ့ပိုးပေးသည်။
- မီမိုရီအခြေခံ ဆီဂနယ်ဖြည့်တင်းခြင်း: `SignalState` သည် slot free list ဖြင့် `MockSignal` စောင့်ကြပ်ခြင်းကို ထိန်းသိမ်းပြီး၊ `inject_signal` နှင့် `inject_signal_err` မှာ ဆီဂနယ်ဘစ်မေးပုံအရ latch လက်ခံခြင်းနှင့် fault ကို ပေးပြီး၊ ဆက်တိုက် `await` အကြားတွင် event မပျောက်ဘဲ၊ syscall နှင့် atomic instruction မလိုအပ်ပါ။
- အလက်တိုက်နာရီ: `MockClock` သည် OS နာရီကို မဖတ်ဘဲ၊ test loop အရ step တိုင်းအလိုက် တက်သွားပြီး၊ step တစ်ခုချင်းစီ ၁ millisecond တိုးသည်။
- seed ပြန်လည်ထုတ်ယူနိုင်: တူသော `ChaosCfg` seed မှ တူသော fault sequence ကို ထုတ်ယူပြီး၊ counter နှင့် slot page change များကို step-by-step compare လုပ်နိုင်သည်။

## ဖိုင်စီစဉ်

| ဖိုင်                    | အကြောင်းအရာ                                                                             |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | module export၊ ဖွင့်ထားသော interface များအားလုံး package root ထဲမှ import လုပ်သည်။      |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` နှင့် random flow။                              |
| `src/clock.rs`           | `MockClock` နှင့် millisecond တစ်ခုချင်း၏ nanosecond constant။                          |
| `src/wake.rs`            | `MockWake`၊ thread-local wake registration နှင့် driver number။                         |
| `src/signal.rs`          | `SignalState`၊ `MockSignal` နှင့် ဆီဂနယ် slot free list။                                |
| `src/topo.rs`            | `MockTopo` နှင့် fixed 12-processor layout။                                             |
| `src/fs/`                | `MockFs` အမှတ်ဉာဏ်တစ်ခုလုံး ဒေါက်ယာမှတ်စဉ်နှင့် `MockFile` ဟန်းဒယ်များ။                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` နှင့် `FsBulkDirDriver` ၏ အမှတ်ဉာဏ်အကောင်အထည်ဖော်မှု။                     |
| `src/net.rs`             | `MockNet`၊ `MockBufPool`၊ `MockManagedBuf`၊ `MockSock` နှင့် `MockUnboundSock`။         |
| `src/net_ext.rs`         | `NetExtDriver` ၏ ချိန်ညှိမှု၊ စစ်ဆေးကြည့်ရှုမှုနှင့် ဟက်ရှ်ဒေတာဂရမ်များ။                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`၊ `ShmDriver` နှင့် `TtyDriver` အတုယူမှုများ၊ ထို့ပြင် `MockSpawnRecord` / `MockShm` / `MockRawGuard`။ |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`၊ `WatchDriver` နှင့် `UdsHandlePassDriver` အတုယူမှုများ။ |
| `src/ext.rs`             | `ExtChaosCfg`၊ `ExtChaosStat` နှင့် အပိုဆောင်းအပျက်အစီးထည့်သွင်းမှုအရေအတွက်များ။                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, operation queue နှင့် diverse async tasks။                        |
| `examples/mock_chaos.rs` | full demo: topology၊ zero-copy၊ cancel၊ file၊ buffer leasing၊ page reclaim နှင့် clock။ |

## အသုံးပြုမှုနှင့် interface

```rust
//! Single-threaded မှ deterministic chaos backend ကို drive လုပ်သည်။ Mock topology ကို probe လုပ်ပြီး two-phase zero-copy send ဖြင့်၊
//! kernel က buffer ကို holding ဖြစ်နေချိန်တွင် future ကို cancel လုပ်ပြီး mock file ကို mock socket သို့ stream ပို့မည်၊
//! managed receive buffer ကို lease လုပ်ပြီး 4KB slot page ကို shrink လုပ်မည်။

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

/// ပြန်လည်ထုတ်လုပ်နိုင်သော အပျက်အစီးစီးကြောင်းအတွက် အစေ့။
const SEED: u64 = 0x5eed_cafe;
/// ဘီးရိုကုပ်ပြသချက်အတွက် လုပ်ဆောင်ချက်။
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Mock file သို့ write လုပ်မည့် payload။
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Managed receive သို့ ပို့မည့် payload။
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Simulated millisecond တစ်ခုတွင် nanoseconds။
const NS_PER_MS: u64 = 1_000_000;
/// Page shrink demo တွင် submit လုပ်မည့် slot count - 4KB page (၂) ကျော်သည်။
const BURST_CNT: usize = 130;

/// Loop steps အကြားတွင် `fut` ကို poll လုပ်ပြီး complete ဖြစ်သည်ထိ။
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

/// CPU (၁၂), node (၂) topology နှင့် core placement တစ်ကြိမ်ကို print လုပ်မည်။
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

/// Two-phase zero-copy send ကို execute လုပ်ပြီး buffer တစ်ခုတည်းကို ပြန်လည်အပ်နှံမည်။
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Phase 1 - kernel သည် `MORE` ကို deliver လုပ်ပြီး buffer ကို retain လုပ်သည်။
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Phase 2 - `NOTIF` သည် future ကို wakeup လုပ်ပြီး buffer တစ်ခုတည်းကို ပြန်လည်အပ်နှံသည်။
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

/// Kernel က buffer ကို holding ဖြစ်နေချိန်တွင် zero-copy future ကို drop လုပ်မည်။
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

  // Future သည် ပျောက်ကုန်သော်လည်း slot သည် buffer ကို retain ဖြစ်နေဆဲ။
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

/// Mock file သို့ write လုပ်ပြီး space ကို reserve လုပ်ကာ mock socket သို့ stream ပို့မည်။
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

/// Managed receive buffer ကို lease လုပ်ပြီး injected exhaustion ကို tolerate လုပ်မည်။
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

/// Slot pages တစုံကို fill လုပ်ပြီး free page များကို allocator သို့ ပြန်လည်အပ်နှံမည်။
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
  // Reclaimed page ၏ late completion ကို arrive ဖြစ်ပြီး drop ခဲ့သည်ထိ wait လုပ်မည်။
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

/// Clock (၂) ကို read လုပ်ပြီး driver time ကို manual advance လုပ်မည်။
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

/// Chaos engine ကို collect လုပ်ထားသော counters များကို print လုပ်မည်။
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

အပြည့်အစုံလည်ပတ်နိုင်သော ပြသချက်ကို [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) တွင် တွေ့နိုင်သည်။

## Interface

### Driver နှင့် Platform

`MockPlatform` သည် `Platform` ကို implement လုပ်သည်: `probe_topo` သည် `MockTopo` ကို ပြန်အမ်းပြီး၊ `new_driver` သည် driver နှင့် wake handle ကို ပြန်အမ်းသည်။ associated type `Topo`၊ `Wake` နှင့် `Driver` များသည် `MockTopo`၊ `MockWake` နှင့် `MockDriver` အသီးသီး ဖြစ်သည်။

`MockDriver` သည် test loop ၏ state အားလုံးကို ထိန်းသိမ်းပြီး၊ create သည့် thread တွင်သာ အသုံးပြုနိုင်သည်။

- `new` / `with_chaos` - `DriverCfg` အရ quiet driver ကို ဖန်တီးသည်၊ သို့မဟုတ် explicit chaos config နှင့်အတူ ဖန်တီးသည်။ နှစ်မျိုးလုံးသည် `Rc<Self>` နှင့် `MockWake` ကို ပြန်ပေးသည်။ မသင့်လျော်သော `DriverCfg` geometry သည် driver state များကို မှတ်ပုံတင်မီ၍ `InvalidInput` ဖြင့် ငြင်းပယ်သည်။
- `tick`: pending queue ကို in-flight list ထဲသို့ move လုပ်ပြီး တစ် step ရွှေ့သည်၊ step ဤ step တွင် complete သော operation count ကို ပြန်အမ်းသည်။
- `advance_clock` / `now_ns`: manual advance သို့မဟုတ် mock time ကို ဖတ်သည်။
- `chaos_stat`: counter snapshot ကို ရယူသည်။
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: in-flight slot count၊ 4KB page count၊ generation floor နှင့် cumulative reclaimed page count။
- `raw_wait_slot_cnt` - raw ready wait slot အရေအတွက်ဖြစ်ပြီး၊ သုညဖြစ်ပါက slot leak မရှိကြောင်း ဆိုလိုသည်။
- `tcp_pair` / `uds_pair`: connected stream endpoint pair တစ်ခုကို create လုပ်သည်။
- `set_direct_io` - unbuffered open ကို accept လုပ်မည်/မလုပ်မည်ကို choose လုပ်သည်။
- `take_wake_cnt` / `take_wake_record`: local wake record ကို ဖတ်ပြီး ချေလိုက်သည်။ နောက်စာသည် နောက်ဆုံး owner thread မှ `wake_from_core` ဖြင့် register ချထားသော source core ကိုလည်း ပြန်အမ်းသည်။
- `Clock` ကို implement လုပ်သည်: `now_ns` သည် mock clock သို့ ဖေ့စ်ပို့သည်။
- `IoDriver` ကို implement လုပ်သည် - `flush_submit` သည် staging queue ကို move လုပ်သည်၊ `submit_wait` သည် virtual step တစ်ခုကိုသာ advance လုပ်ပြီး `timeout` ကို ignore လုပ်သည်၊ `reclaim_idle` သည် idle page များကို immediate reclaim လုပ်သည်၊ `local_wake` သည် current loop သို့ point လုပ်ထားသော wake handle ကို return လုပ်သည်။ mock သည် real thread ကို park မလုပ် - network နှင့် file state များသည် owner thread ကိုပါဝင်ပြီး၊ two steps အကြားတွင် operations ကို complete လုပ်နိုင်သော external source မရှိ။ Remote wakeup သည် owner thread ကို `unpark` လုပ်ရုံဖြစ်ပြီး၊ observe လုပ်ရန် actual park လုပ်ရမည်။ Real blocking သည် determinism ကိုပျက်စေပြီး Miri ကို check မရစေသောကြောင့်၊ waiting semantics သည် caller က complete လုပ်ပြီး advance လုပ်ရန် poll လုပ်ရမည် - kernel `submit_wait` ၏ blocking semantics အတိုင်း မကွယ်ချက်ဖြင့် နားလည်ရ။
- `NetDriver`၊ `TcpDriver`၊ `UdpDriver`၊ `UdsDriver`၊ `SendFileDriver` နှင့် `FsDriver` ကိုလည်း implement လုပ်ပြီး၊ file နှင့် socket request များကို တူသော in-flight list ထဲတွင် queue ချသည်။

### Chaos config နှင့် counters

`ChaosCfg` သည် fault rate များကို သားယူသည်၊ percentage field များသည် `with_*` method ဖြင့် set လုပ်သောအခါ 100 တွင် truncate လုပ်သည်။

- `seed`：ပြန်လည်ထုတ်လုပ်နိုင်သော ကျပန်းစီးကြောင်းအတွက် အစေ့။
- `reorder_pct`：အစဉ်လိုက်ပြောင်းလဲမှု ပြီးစီးမှု၏ ရာခိုင်နှုန်း။
- `short_io_pct`: transfer ဖြတ်သိမ်းခြင်း၏ percentage။
- `short_max_len`：တိုကြုံပို့ဆောင်မှုများအတွက် အများဆုံးဘိုက်အရေအတွက်။
- `enobufs_pct`：စီမံထားသော ဘိုက်ဘာများ အပ်နှံမှုပျက်ကွက်မှု၏ ရာခိုင်နှုန်း။
- `zc_notif_delay_max`：ဘီးရိုကုပ်အသိပေးမှုမတိုင်မီ အများဆုံးနှောင့်နှေးခြင်းအဆင့်အရေအတွက်၊ အမျိုးအစားအရ သုညမဟုတ်ကြောင်း အာမခံထားသည်။
- `stale_cqe_pct`: late completion ကို ထားခဲ့သော percentage။
- `reclaim_every_tick`: idle page reclaim လုပ်သည့် interval tick count၊ zero ဖြစ်လျှင် off ဖြစ်သည်။
- `new`: calm config၊ fault မထည့်သွင်း။ `Default` သည် `new(0)` နှင့် တူသည်။
- `stress`: high-intensity config၊ reorder 40%၊ short transfer 35%၊ short transfer cap 64 byte၊ exhaustion 15%၊ notification delay 3 tick၊ late 30%၊ 16 tick တိုင်း reclaim။
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: field တစ်ခုချင်းစီကို overwrite လုပ်သည်။

`ChaosStat` သည် counters များကို store လုပ်သည် - `submit_cnt` submit count၊ `complete_cnt` complete count၊ `reorder_cnt` out-of-order count၊ `short_io_cnt` short transfer count၊ `enobufs_cnt` exhaustion count (pool exhaustion နှင့် injected exhaustion နှစ်ခုလုံး include)，`zc_more_cnt` `MORE` ပါသော initial completion count၊ `zc_notif_cnt` notification completion count၊ `cancel_cnt` in-flight task များ drop ခဲ့သည့် count၊ `orphan_drop_cnt` released orphan slot count (completion တွင် release လုပ်သော orphan slot နှင့် arbitrary thread ဖြစ်သော destructor တွင် release လုပ်သော unadopted endpoints များ include)，`stale_cqe_injected_cnt` injected late completion count၊ `stale_cqe_ignored_cnt` dropped late completion count၊ `reclaim_page_cnt` reclaimed page count။

`is_enobufs` သည် error ကို injected exhaustion ဖြစ်/မဖြစ်ကို determine လုပ်သည် - classification သည် `OutOfMemory` ဖြစ်ပြီး system code သည် injected marker `105` နှင့် match လုပ်သည်။ Error value သည် zero allocation ဖြစ်ပြီး pool exhaustion နှင့် injected exhaustion တို့က error တစ်ခုတည်းကို return လုပ်သည်။

### Topology

`MockTopo` သည် NUMA node ၂ ခုကို simulate လုပ်ပြီး၊ node တစ်ခုစီတွင် performance core ၂ ခုနှင့် efficiency core ၂ ခု ရှိကာ၊ performance core တစ်ခုစီတွင် SMT sibling ၂ ခု ပါဝင်ပြီး၊ စုစုပေါင်း logical processor 12 ခု ရှိသည်။

- `new` / `with_cpu_li` / `Default`: default layout ကို construct လုပ်ပြီး၊ caller ၏ processor list အရ construct လုပ်သည်။
- `reset_pin`: current thread ၏ core binding record ကို clear လုပ်သည်။
- `Topology`: `probe` သည် fixed layout ကို ပြန်အမ်းပြီး၊ `allowed_cpu_li` သည် processor list ကို ပေးသည်၊ `pin_current` သည် current processor ကို record လုပ်ပြီး၊ `pin_verify` သည် record ကို verify လုပ်သည်။

### Wake

`MockWake` သည် cross-thread wake handle ဖြစ်ပြီး၊ `RemoteWake` ကို implement လုပ်သည်။

- `wake` / `wake_from_core`: owner thread တွင် count increment လုပ်ပြီး၊ `wake_from_core` သည် source core ကိုလည်း record လုပ်သည်။ different thread တွင် နှစ်မျိုးစလုံး `Thread::unpark` ကို call လုပ်ပြီးသာ၊ registration table ကို မပြင်သည်။
- Driver ကို drop လုပ်ပြီးနောက် တက်လာသော wake များသည် registration entry ကို မပြန် build လုပ်ဘဲ၊ thread-local registration table ကို မထိန်းထားမည်။
- `MockDriver::take_wake_record` သည် count နှင့် latest source core ကို ဖတ်ပြီး ချေလိုက်သည်။ `take_wake_cnt` သည် count သာ ပြန်အမ်းပြီး၊ record ကို ချေလိုက်သည်။

### Clock

`MockClock` သည် OS နာရီကို မဖတ်သော monotonic clock ဖြစ်သည်။

- `new`: zero time တွင် ရပ်နေသည်။
- `now_ns` / `tick_cnt`: current nanosecond count နှင့် executed step count။
- `advance` / `advance_ns`: time interval သို့မဟုတ် nanosecond count ဖြင့် advance လုပ်ပြီး၊ saturating add လုပ်သည်။
- `step_tick`: nanosecond count ပေးပြီး step count increment လုပ်သည်။
- `Clock::now_ns`: inherent method နှင့် နာမည်တူပြီး၊ same reading သို့ ဖေ့စ်ပို့သည်။

### Filesystem

`MockFs` သည် `FsDriver` ကို behind ထားသော in-memory implementation ဖြစ်သည်: root directory သည် `/` ဖြစ်ပြီး၊ path သည် `/` နှင့် `\` ဖြင့် split လုပ်ပြီး `.` နှင့် `..` ကို resolve လုပ်သည်၊ open file တစ်ခုစီသည် handle တစ်ခုနှင့် correspond လုပ်ပြီး၊ directory listing သည် name ဖြင့် sort လုပ်သည်။ `MockFile` သည် numbered handle ဖြစ်ပြီး၊ `Debug` ကို implement လုပ်သည်။

- ဖွင့်သည့်အခါ `direct`၊ `create`၊ `create_new` နှင့် `truncate` တို့ကို စစ်ဆေးသည်။ မိဘ path သည် directory ဖြစ်ရမည်။ exclusive create သည် အသုံးပြုနေသော နာမည် (dangling symlink များအပါအဝင်) နှင့် ကြုံတွေ့ပါက `AlreadyExists` ကို ပြန်ပေးပြီး၊ နောက်ဆုံး segment ရှိ link ကို follow မလုပ်ပေ။
- append-only ဖွင့်ခြင်းဖြင့်သာ write permission ကို ရရှိပြီး၊ write လုပ်မှုများသည် file ၏ နောက်ဆုံးတွင်သာ ဖြစ်ပေါ်သည်။ file အသစ်ဖန်တီးရာတွင် caller မှ ပေးသော permission bits ကို အသုံးပြုပြီး၊ host umask ကို အသုံးမပြုပေ။ ပြန်ဖွင့်ခြင်းသည် ရှိပြီးသား permission များကို မပြောင်းလဲပေ။
- read/write သည် ဖွင့်သည့်အချိန်က mode အရ permission ကို စစ်ဆေးသည်။ append write သည် file ၏ နောက်ဆုံးတွင် ဖြစ်ပေါ်သည်။ non-empty write သည် file ကို zero-extend လုပ်သည်။ empty write သည် သုညကို ပြန်ပေးပြီး၊ length နှင့် timestamp မပြောင်းလဲပေ။ `file_alloc` သည် capacity ကိုသာ reserve လုပ်သည်။ `file_set_len` သည် length ကို ပြောင်းလဲသည်။ address space ထက် ကျော်လွန်သော length ကို ငြင်းပယ်ပြီး၊ reserve မအောင်မြင်ပါက insufficient memory ကို ပြန်ပေးသည်။
- မှတ်ပုံတင်ထားသော raw handle သည် မှတ်ပုံတင်သည့်အချိန်က ဖွင့်ထားသော mode နှင့် inode liveness ကို ဆက်လက်ထိန်းသိမ်းထားသည်။ တစ်ကြိမ်သာ take over လုပ်နိုင်ပြီး၊ take over ပြီးနောက် close လုပ်ခြင်းက မူလ reference ကို release လုပ်သည်။
- Directory operations cover create၊ recursive create၊ file delete၊ empty directory delete၊ rename၊ directory sync နှင့် listing။ root directory ကို delete သို့ rename မလုပ်နိုင်၊ rename တွင် directory ကို ကိုယ်ပိုင် subtree ထဲသို့ move မလုပ်နိုင်။
- Path သည် valid UTF-8 မဟုတ်ခြင်း၊ address space overflow၊ directory non-empty စသည့် cases များသည် corresponding `io::ErrorKind` သို့ map လုပ်သည်။

`FsDriver` ၏ associated type `File` သည် `MockFile` ဖြစ်ပြီး၊ methods များတွင် `file_open`，`file_read_at`，`file_write_at`，`file_sync`，`file_set_len`，`file_alloc`，`file_advise`，`file_stat`၊ `file_close` နှင့် `fs_stat`，`fs_mkdir`，`fs_mkdir_all`，`fs_unlink`၊ `fs_rmdir`၊ `fs_rename`၊ `fs_sync_dir`၊ `fs_read_dir` များ ပါဝင်သည်။

`SendFileDriver` ၏ `send_file_raw` သည် mock file မှ specified range ကို read လုပ်ပြီး stream endpoint သို့ write လုပ်ကာ၊ actual byte count ကို ပြန်အမ်းသည်။

### Buffer pool နှင့် socket

`MockBufPool` သည် `NetDriver::buf_pool_new` ဖြင့် create လုပ်ပြီး၊ fixed count ၏ zero-initialized chunk များကို သိမ်းဆည်းသည်။

- `total_cap` / `buf_len` / `free_cnt`: chunk total count၊ chunk တစ်ခု၏ byte count နှင့် current free count။
- Block allocation fail ဖြစ်ပါက `ENOBUFS` ဖြစ်ပြီး၊ injected exhaustion တို့သည် error တစ်ခုတည်းသို့ ရောက်သည်။ `buf_acquire` နှင့် managed receive path များအားလုံးသည် injected counter တစ်ခုတည်းကို share လုပ်သောကြောင့် UDP managed receive ၏ pool exhaustion သည် mock တွင်လည်း visible ဖြစ်သည်။
- `MockManagedBuf` သည် leased chunk ဖြစ်သည်: `as_slice` သည် initialized prefix ကို ပေးပြီး၊ `cap` သည် chunk full capacity ကို ပေးကာ၊ `Deref`၊ `AsRef`၊ `Debug`၊ `IoBuf`၊ `IoBufMut` နှင့် `SetLen` ကို implement လုပ်သည်။ destructor တွင် chunk ကို pool သို့ ပြန်လွှတ်သည်။

`MockSock` သည် driver တွင် registered ဖြစ်နေသော socket handle ဖြစ်သည်။ `MockUnboundSock` သည် driver ကို open လုပ်ပြီး event loop သို့ handover မလုပ်သေးသော handle ဖြစ်သည်။ `sock_adopt` သည် driver နှင့် owner thread ကို verify လုပ်ပြီး၊ foreign handle သည် `Unsupported` ဖြစ်သည်။ Accepted သို့သော် unadopted handle သည် current thread ဖြစ်ဖြစ်၊ other thread ဖြစ်ဖြစ် destructor တွင် release ခဲ့လျှင် endpoint ID ကို driver ၏ shared release queue သို့ write လုပ်ပြီး driver ၏ next step တွင် release လုပ်သည် - `UnboundSock` ၏ `Send` နှင့် linear ownership contract နှင့် match လုပ်သည်။

`NetDriver` ၏ methods များတွင် `sock_open`၊ `sock_adopt`၊ `sock_from_std_tcp`၊ `sock_from_std_udp`၊ `buf_pool_new` နှင့် `sock_close` ပါဝင်ပြီး၊ standard library socket မှ adopt လုပ်သော method နှစ်ခုလုံး `Unsupported` ကို ပြန်အမ်းသည်။

`TcpDriver` သည် `tcp_bind`၊ `tcp_listen`၊ `tcp_local_addr`၊ `tcp_peer_addr`၊ `tcp_set_nodelay`၊ `tcp_accept_unbound`၊ `tcp_connect`၊ `tcp_connect_with`၊ `tcp_recv`၊ `tcp_recv_managed`၊ `tcp_recv_vec`၊ `tcp_send`၊ `tcp_send_zc`၊ `tcp_send_vec` နှင့် `tcp_shutdown` တို့ကို override လုပ်သည်။ `tcp_connect_with` သည် ဦးစွာ connect ပြီးနောက် buffer ကို send လုပ်သည်။ wildcard listen မှ accept လုပ်သော connection များသည် client dial target ကို local address အဖြစ် အသုံးပြုသည်။ temporary port များ ကုန်ဆုံးသွားပါက bind တွင် `AddrInUse` ကို ပြန်ပေးသည်။ `listen` ကို မခေါ်ဆိုထားသော stream socket ပေါ်တွင် accept လုပ်ခြင်းသည် `InvalidInput` ဖြင့် ပြီးဆုံးသည်။

`UdpDriver` သည် `udp_bind`၊ `udp_connect`၊ `udp_local_addr`၊ `set_gro`၊ `gso_max_seg`၊ `set_tos_ecn`၊ `set_ttl`၊ `dont_frag_ok`၊ `udp_recv_from`၊ `udp_recv_connected`၊ `udp_recv_meta_from`၊ `udp_recv_batch`၊ `udp_send_to`၊ `udp_send_connected`၊ `udp_send_batch` နှင့် `udp_send_gso` တို့ကို ဖုံးအုပ်ပြီး၊ ထို့ပြင် အချိန်မရွေးမလုပ်ဆောင်သော `try_recv_from`၊ `try_recv_connected`၊ `try_send_to`၊ `try_send_connected`၊ `try_recv_batch`၊ `try_send_batch` နှင့် `try_send_gso` တို့လည်း ရှိသည်။ `udp_recv_meta_from` နှင့် အစုလိုက်လမ်းကြောင်းတို့သည် တူညီသော မက်တာဒေတာတစ်စုံကို အစီရင်ခံသည်- `len` သည် လက်ခံဘိုက်ဘာ၏ စွမ်းဆောင်ရည်ထက် မကျော်လွန်ဘဲ၊ `truncated` သည် ဒေတာဂရမ်ကို ဖြတ်တောက်ခံထားရကြောင်း သတ်မှတ်ပြီး၊ အပိုင်းအရွယ်အစားနှင့် ECN ဘစ်များကို မူလအတိုင်း ထိန်းသိမ်းထားသည်။ ပုံမှန် `udp_recv_managed_from` သည် `buf_acquire` မှ ဘလောက်များကို ရယူပြီး အခြားစီမံထားသော ဘလောက်ယူမှုများနှင့်အတူ ကုန်ခွေမှုထည့်သွင်းမှုကို မျှဝေသည်။ ပုံမှန်အပိုင်းခွဲထားသော လုပ်ဆောင်ချက်သည် 1472 ဘိုက်ဖြစ်ပြီး၊ ဒေတာဂရမ်များအတွက် ယာယီပို့များကို 50000 မှ စတင်အပ်နှံသည်။ ကုန်ခွေသွားသည့်အခါ ချိတ်ဆက်မှုတွင် `AddrInUse` အမှားကို ပြန်ပို့သည်။

`UdsDriver` သည် `uds_bind`၊ `uds_listen`၊ `uds_accept_unbound`၊ `uds_connect`၊ `uds_recv`၊ `uds_send` နှင့် `uds_shutdown` ကို cover လုပ်သည်။ path listening table သည် same path ကို တစ်ကြိမ်သာ bind လုပ်နိုင်စေပြီး၊ local address သည် unspecified address ဖြင့် ပြမည်။

### ချဲ့ထွင်သော chaos simulation

- `ExtChaosCfg` နှင့် `ExtChaosStat`: အသီးအသီး directory watch overflow (`watch_overflow_pct`)၊ ပုံစန်မမှန်စီဆက်ခြင်း (`watch_reorder_pct`)၊ byte lock conflict (`lock_conflict_pct`)၊ UDS handle quota cap (`handle_quota_cap`) နှင့် control message truncation (`cmsg_trunc_pct`) ကို ဖြည့်တင်းသည်။
- ချုံ့ခတ် coverage: `WatchDriver`၊ `MountWatchDriver`၊ `FsExtDriver` (inode၊ hard link၊ soft link၊ range lock၊ timestamp နှင့် vector read/write)၊ `FsBulkDirDriver`၊ `NetExtDriver`၊ `UdsHandlePassDriver`၊ `ShmDriver`၊ `ProcSpawnDriver` နှင့် `TtyDriver`၊ အားလုံး single-core syscall မရှိသောနှင့် Miri strict check နှင့် လိုက်လျောပါ။
- သက်ဆိုင်ရာဟန်းဒယ်များ- `MockDirWatch`၊ `MockMountWatch`၊ `MockShm`၊ `MockSignal`၊ `MockRawGuard`။ `MockDriver::proc_record` သည် ယင်း pid ၏ `MockSpawnRecord` ကို ပြန်ပို့ပြီး၊ ပရိုဂရမ်၊ ပါရာမီတာများ၊ ပတ်ဝန်းကျင်၊ လုပ်ငန်းဒေါက်ယာ၊ မရယူသောဟန်းဒယ်များ၊ ပို့ပြီးသောအချက်ပြများနှင့် မရပ်တန့်သောအခြေအနေတို့ကို မှတ်တမ်းတင်သည်။

## စွမ်းဆောင်ရည်အကဲဖြတ်မှု အသေးစိတ်အချက်အလက်များ

${ ./bench/detail.md }
