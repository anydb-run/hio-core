# hio_mock

ຕົວຫຼັງ chaos ທີ່ກຳນົດໄດ້ແບບຄົບຖ້ວນຂອງ hio ເປັນ loop ວົງເຫດການແບບແຖບດຽວ ທີ່ໃຫ້ການອີ່ມຂໍ້ເສຍທີ່ເກີດຊຶ່ງກັນໄດ້, ໄຟລ໌ສີສະເທັດ ແລະ ເຊື່ອມຕໍ່ແບບເມມໍຣີຈິງ, ແລະ ເວລາທີ່ຂັບຍ້າຍດ້ວຍມື. ມັນນຳການ submit, complete, cancel ແລະ reclaim ຂອງການປະຕິບັດແບບຄັ້ງສຳເລັດ ໃສ່ໃນ loop ທົດສອບດຽວກັນ ເຮັດໃຫ້ເສັ້ນທາງ zero-copy, ແຕ່ງ buffer ແລະ ດຶງຟ້ອງ page ສາມາດກວດສອບຊຶ່ງກັນໄດ້ໂດຍບໍ່ມີ kernel ຈິງ.

## ການວັດແທກປະສິດທິພາບ

${ ./bench.md }

## ຄຸນສົມບັດຫຼັກ

- ການຖ່າຍໂອນຂໍ້ຜິດພາດແບບແກະນໜຶ່ງ: ປະຕິບັດການທັງໝົດຖືກຈັດຖານໃນ driver ຂອງເທິດດຶງດູດດຶນ, ຖ່າຍໂອນຂໍ້ຜິດພາດຕາມ seed: ສຳເລັດບໍ່ຕາມລຳດັບ, ສົ່ງຂໍ້ມູນສັ້ນ, ບັບເບີທີ່ຈັດການຈົບ, ແລະ ສຳເລັດຊ້າ.
- ຕາຕະລາງ slot ແບບ page: `PagedSlab` ລວມ slot ໃນການປະມູນ 64 ໃນ page ໂຕ້ນ 4KB; page ທີ່ຫວ່າງໂຕ້ນຈະຖືກປ່ຽນຫຼັກຕາມລະດັບນ້ຳແບບ EMA ໃນການປ່ຽນຫຼັກຕາມກຳລັງ ຫຼື ດ້ວຍມື; ການປ່ຽນຫຼັກຈະຍຶດ `gen_floor` ຂຶ້ນ, ສຳເລັດຊ້າຈະບໍ່ຕົກໃສ່ slot ທີ່ໃຊ້ຊ້າງ.
- Zero-copy ແບບສອງຂັ້ນ: `tcp_send_zc` ຈະຮັບ complete ທີ່ມີ `MORE` ກ່ອນ, buffer ຍັງຖືໂດຍ kernel, ຈາກນັ້ນ `NOTIF` ຈຶ່ງມາເຕືອນ task ແລະ ຍອມກັບ buffer ເສັ້ນດຽວກັນ; ເມື່ອ task ຖືກຕັດອອກ, ໂທກັນ `hio_slab::RawGuard` ຈະຖອຍ ownership ໃສ່ໃນ slot, ເວລາ notification ຮອດຊຶ່ງປ່ອຍ.
- ຄວາມສາມາດຕັ້ງໄວ້ເທົ່າກັນ: `cap()` ສະແດງແຕ່ຄວາມສາມາດທີ່ມີຈິງ, ເມມໍຣີ-ເຊື່ອມຕໍ່ບໍ່ມີ kernel TLS descriptor, ດັ່ງນັ້ນ `ktls` ແມ່ນບໍ່ແມ່ນຈິງ.
- ໜ່ວຍເກັບຂໍ້ມູນພາຍໃນ RAM ລ້ວນ: `MockFs` ຈະບັນທຶກໂຄງສ້າງຕົ້ນໄມ້ໄດເລັດອຣີ ແລະ ເນື້ອໃນໄຟລ໌, `MockNet` ໃຊ້ວົງແຫວນບາຍຕ໌ເພື່ອເຊື່ອມຕໍ່ຈຸດສິ້ນສຸດສະຕຣີມ, ແພັກເກັດຂໍ້ຄວາມສາມາດສົ່ງ-ຮັບເປັນກຸ່ມ, ປົດຖອນແບບແບ່ງສ່ວນ, ສົ່ງ-ຮັບຜ່ານການເຊື່ອມຕໍ່ທີ່ສ້າງແລ້ວໄດ້ (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), ພ້ອມທັງ TTL ແລະ ບິດແຈ້ງການຄວາມແອັດແບບຊັດເຈນ.
- ການຮອດສັນຍານໃນສະຖານະເນື້ອຄວາມ: `SignalState` ຄຸ້ມຄອງການຟັງ `MockSignal` ດ້ວຍ free list ຂອງ slot, `inject_signal` ແລະ `inject_signal_err` ຈັບການໂຈດ ແລະ ຄວາມຜິດພາດຕາມ bitmap ສັນຍານ, ບໍ່ສູນເສຍເຫດລະຫວ່າງ `await` ຕໍ່ເນື່ອງກັນ, ບໍ່ຕ້ອງການການເອີ້ດລະບົບ ແລະ ຄຳສັ່ງ atomic.
- ໂມງແບບເດີນຕາມມື: `MockClock` ບໍ່ອ່ານເວລາຂອງລະບົບປະຕິບັດການ, ຖືກເດີນໂດຍວົງຈອນທົດສອບຕາມຂັ້ນ, driver ແຕ່ລະຂັ້ນໄປຂາງຟິກສ໌ 1 ມິນລິເວດ.
- seed ເຮັດຊ້າງໄດ້: seed ດຶງດູດດຶງຂອງ `ChaosCfg` ຈະສ້າງລຳລັດຂໍ້ຜິດພາດດຶງດູດດຶງ, ຕົວເລກຄຳນວນ ແລະ ການປ່ຽນແປງຂອງ slot/page ສາມາດປຽບທຽບໄດ້ແຕ່ລະຄັ້ງ.

## ໂຄງສ້າງໄຟ

| ໄຟ                       | ພາບ                                                                                      |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | ການສະແດງ module, ຮາດເທດທັງໝົດນຳຈາກຂວາ package.                                           |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` ແລະ ໂຕ້ຫຼວງສຸ່ມ.                              |
| `src/clock.rs`           | `MockClock` ແລະ ຄ່າຄົງທີ່ນາໆວິວິນາທີຕໍ່ມິນລິເວດ.                                         |
| `src/wake.rs`            | `MockWake`, ການລົງທະບຽນການຕື່ນແບບເທິດ local ແລະ ໂຕເລກ driver.                            |
| `src/signal.rs`          | `SignalState`, `MockSignal` ແລະ ລາຍການສະຖານທີ່ປິ່ນປົວສັນຍານ.                                |
| `src/topo.rs`            | `MockTopo` ແລະ ໂຄງສ້າງ 12 ໂປຣເຊສເຊີທີ່ແນ່ນອນ.                                            |
| `src/fs/`                | `MockFs` ໂຄງສ້າງຕົ້ນໄມ້ໄດເລັດອຣີໃນ RAM ລ້ວນ ແລະ ຫຼັກຈັບ `MockFile`.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | ການຈັດເຮັດໃນ RAM ຂອງ `FsExtDriver` ແລະ `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ແລະ `MockUnboundSock`.            |
| `src/net_ext.rs`         | ການປັບຄ່າ, ການສອດແນມ ແລະ ແພັກເກັດຂໍ້ຄວາມແບບແຜ່ກະຈາຍຂອງ `NetExtDriver`.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | ການຈຳລອງ `ProcSpawnDriver`, `ShmDriver` ແລະ `TtyDriver`, ພ້ອມທັງ `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | ການຈຳລອງ `MountWatchDriver`, `WatchDriver` ແລະ `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` ແລະ ຕົວນັບການສັກເຂົ້າຂໍ້ຜິດພາດແບບຂະຫຍາຍ.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, ເວລາ queue ແລະ ການປະຕິບັດ async ທຸກປະເພດ.                        |
| `examples/mock_chaos.rs` | ວຽກສະແດງທັງໝົດ: topology, zero-copy, ຍົກເລີກ, ໄຟ, ບັບເບຍທີ່ໃຊ້ຄອງ, ການຮັບກັບເຊີ ແລະ ໂມງ. |

## ການໃຊ້ ແລະ ຮາດເທດ

```rust
//! ຂັບຕົວຫຼັງ chaos ທີ່ກຳນົດໄດ້ແບບຄົບຖ້ວນໃນແຖບດຽວ: ຖ່າຍເບົ່ງ topology, ນຳ two-phase zero-copy send,
//! ບັກລະ future ເມື່ອ kernel ຍັງຖື buffer, ຍອມ mock file stream ໄປສູ່ mock socket,
//! ແຕ່ງ managed receive buffer ແລະ ຫຼຸດ 4KB slot page.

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

/// Seed ຂອງເສັ້ນຂໍ້ເສຍທີ່ກຳນົດໄດ້.
const SEED: u64 = 0x5eed_cafe;
/// Payload ຂອງ zero-copy demo.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Payload ຂອງຂຽນ mock file.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Payload ຂອງຍອມ managed receive.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// ເມືອນຊຶ່ງເປັນ nanosecond.
const NS_PER_MS: u64 = 1_000_000;
/// ຈຳນວນ slot ທີ່ submit ໃນ page shrink demo, ຫຼາຍກວ່າ 4KB page ສອງ.
const BURST_CNT: usize = 130;

/// ວັດ `fut` ວນ່ງ loop step ຈົນກວ່າ complete.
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

/// ຜຸງ topology 12 CPU, ວົງສອງ ແລະ core placement ເທື່ອໜຶ່ງ.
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

/// ເຮັດ two-phase zero-copy send ແລະ ຍອມກັບ buffer ເສັ້ນດຽວ.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ຂັ້ນໜຶ່ງ: kernel submit `MORE` ແລະ ຖື buffer ໄວ້.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ຂັ້ນສອງ: `NOTIF` ເຕືອນ future ແລະ ຍອມກັບ buffer ເສັ້ນດຽວ.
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

/// ຕັດ zero-copy future ອອກເມື່ອ kernel ຍັງຖື buffer.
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

  // future ໄວມີແລ້ວ, ແຕ່ slot ຍັງຖື buffer.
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

/// ຂຽນ mock file, reserve space ແລະ ຍອມ stream ໄປສູ່ mock socket.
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

/// ແຕ່ງ managed receive buffer ແລະ ຖື injection exhaustion ໄວ້.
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

/// ຖອມ slot page ຫຼາຍ, ແລ້ວຍອມ idle page ກັບ allocator.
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
  // ລໍ late complete ທີ່ດຶງຟ້ອງ page ຮອດ ແລະ ຖືກຕັດອອກ.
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

/// ອ່ານ clock ສອງ ແລະ ຂັບຍ້າຍ driver time ດ້ວຍມື.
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

/// ຜຸງ counter ທີ່ chaos engine ສະໝ່ຽກ.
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

ສາມາດເບິ່ງຕົວຢ່າງທີ່ເຮັດວຽກໄດ້ຢ່າງຄົບຖ້ວນໄດ້ທີ່ [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## ຮາດເທດ

### Driver ແລະ Platform

`MockPlatform` ເຮັດ `Platform`: `probe_topo` ຍ້ອງຫຼັກ `MockTopo`, `new_driver` ຍ້ອງຫຼັກ driver ແລະ handle ຕື່ນ; ໂທກັນສຳແໜບ `Topo`, `Wake` ແລະ `Driver` ແມ່ນ `MockTopo`, `MockWake` ແລະ `MockDriver` ຕາມລຳດັບ.

`MockDriver` ລູກຄົມສະຖານະທັງໝົດຂອງວົງຈອນທົດສອບ, ສາມາດໃຊ້ໄດ້ສະເພາະເທິດທີ່ສ້າງມັນ.

- `new` / `with_chaos`: ສ້າງໄດຣເວີແບບສະຫງົບຕາມ `DriverCfg`, ຫຼື ສ້າງພ້ອມການກຳນົດຄ່າຄວາມວຸ່ນວາຍແບບຊັດເຈນ; ທັງສອງແບບຈະສົ່ງຄືນ `Rc<Self>` ແລະ `MockWake`. ເລຂາຄະນິດ `DriverCfg` ທີ່ບໍ່ຖືກຕ້ອງຈະຖືກປະຕິເສດດ້ວຍ `InvalidInput` ກ່ອນທີ່ຈະລົງທະບຽນສະຖານະໄດຣເວີໃດໆ.
- `tick`: ບ້າງວົງຈອນທີ່ຈັດຖານໄປໃນລາຍການໃນການປະມູນ ແລະ ເດີນຂັ້ນໜຶ່ງ, ຍ້ອງຫຼັກຈຳນວນປະຕິບັດການທີ່ສຳເລັດໃນຂັ້ນນີ້.
- `advance_clock` / `now_ns`: ເດີນໂມງຕາມມື ຫຼື ອ່ານເວລາແບບ simulation.
- `chaos_stat`: ຍ້ອງຫຼັກ snapshot ຂອງຕົວເລກຄຳນວນ.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: ຈຳນວນ slot ໃນການປະມູນ, ຈຳນວນ page 4KB, ຈຸດເລີ່ມຕົ້ນ generation ແລະ ຈຳນວນ page ທີ່ຮັບກັບແລ້ວ.
- `raw_wait_slot_cnt`: ຈຳນວນຊ່ອງລໍຖ້າແບບດັງເດີມ; ຖ້າເປັນສູນໝາຍຄວາມວ່າບໍ່ມີຊ່ອງຫຼຸດໄປ.
- `tcp_pair` / `uds_pair`: ສ້າງຄູ່ stream endpoints ທີ່ເຊື່ອມຕໍ່ແລ້ວ.
- `set_direct_io`: ເລືອກວ່າຈະຮັບ open ແບບບໍ່ມີ buffer ຫຼືບໍ່.
- `take_wake_cnt` / `take_wake_record`: ອ່ານ ແລະ ຕັ້ງສູນລາຍການຕື່ນທີ່ເທິດແບບ local; ສ່ວນຫຼັງຍ້ອງຫຼັກແຮກທີ່ມາສຸດທ້າຍທີ່ຕົກລົງຜ່ານ `wake_from_core` ໃນເທິດເຈົ້າຂອງ.
- ເຮັດ `Clock`: `now_ns` ເຊື່ອມຕໍ່ໄປຫາໂມງແບບ simulation.
- ປະຕິບັດ `IoDriver`: `flush_submit` ຍ້າຍ staging queue, `submit_wait` ຂັບຍ້າຍ virtual step ໜຶ່ງ ແລະ ເປົ່າ `timeout`, `reclaim_idle` ດຶງຟ້ອງ idle page ລ້າ, `local_wake` ຍອມ wake handle ທີ່ຊີ້ loop ນີ້. mock ບໍ່ park ແຖບຈິງ: ເຊື່ອມຕໍ່ ແລະ ໄຟລ໌ສະຖານແມ່ນຂອງ owner thread, ລະຫວ່າງສອງ step ບໍ່ມີແຫຼ່ງນອກທີ່ຈະເຮັດ complete; ຫ່າງ wake ທີ່ມາຈາກຂ້າງນອກ ເຮັດ `unpark` ແຖບ owner ບໍ່ໄດ້, ຕ້ອງ park ຈິງ ຈຶ່ງສັງເກດໄດ້. blocking ຈິງຍັງຈະທຳປ່ວນ determinism ແລະ ເຮັດໃຫ້ Miri ບໍ່ສາມາດກວດສອບໄດ້, ດັ່ງນັ້ນ wait semantics ຕ້ອງໃຫ້ caller ວັດ complete ແລະ ຂັບຍ້າຍອີກຄັ້ງ, ບໍ່ສາມາດເຂົ້າໃຈຕາມ blocking semantics ຂອງ kernel `submit_wait`.
- ຍັງເຮັດ `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ແລະ `FsDriver`, ນຳຄວາມຕ້ອງການໄຟ ແລະ socket ໄປຈັດຖານໃນລາຍການໃນການປະມູນດຶງດູດດຶນ.

### ການຕັ້ງຄ່າ chaos ແລະ ຕົວເລກຄຳນວນ

`ChaosCfg` ເປັນການອະທິບາຍອັດຕາຂໍ້ຜິດພາດ, ເກນເປີເຊັນຕ໌ຖືກຕັດໃຫ້ບໍ່ເກີນ 100 ເມື່ອຕັ້ງຜ່ານເມທັດ `with_*`.

- `seed`: seed ຂອງລຳລັບສຸກທີ່ເຮັດຊ້າງໄດ້.
- `reorder_pct`: ເປີເຊັນຕ໌ຂອງການສຳເລັດບໍ່ຕາມລຳດັບ.
- `short_io_pct`: ເປີເຊັນຕ໌ຂອງການສົ່ງທີ່ຖືກຕັດສັ້ນ.
- `short_max_len`: ຈຳນວນ byte ສູງສຸດຂອງການສົ່ງສັ້ນ.
- `enobufs_pct`: ເປີເຊັນຕ໌ຂອງການຈັດບັບເບີທີ່ຈັດການລົ້ມເຫລວ.
- `zc_notif_delay_max`: ຈຳນວນຈັບເວລາລ່າຊ້າສູງສຸດກ່ອນການແຈ້ງແບບ zero-copy, ຕຳແໜ່ງພຶດຕິກຳຮັບປະກັນວ່າເປັນຄ່າທີ່ບໍ່ແມ່ນສູນ.
- `stale_cqe_pct`: ເປີເຊັນຕ໌ຂອງການຖືກຍອດຄວາມສຳເລັດຊ້າໄວ້.
- `reclaim_every_tick`: ຈຳນວນ tick ທີ່ຈະຮັບກັບ page ທີ່ຫວ່າງໄພ້ຜິ່ນ, ເກນສູນໝາຍເຖິງປິດ.
- `new`: ການຕັ້ງຄ່າແບບງົບງາມ, ບໍ່ຖ່າຍໂອນຂໍ້ຜິດພາດ; `Default` ສະເໜ່ກັບ `new(0)`.
- `stress`: ການຕັ້ງຄ່າແບບແຮງ, ສຳເລັດບໍ່ຕາມລຳດັບ 40%, ສົ່ງສັ້ນ 35%, ຊ້ອນສົ່ງສັ້ນ 64 byte, ຈົບ 15%, ຄວາມຊ້າແຈ້ງເຕືອນ 3 ທ້ຽມ, ຊ້າ 30%, ຮັບກັບທຸກ 16 ທ້ຽມ.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ຕັດແທນແຕ່ລະເກນຕາມລຳດັບ.

`ChaosStat` ຫຼັກໄວ້ counter: `submit_cnt` ຈຳນວນ submit, `complete_cnt` ຈຳນວນ complete, `reorder_cnt` ຈຳນວນ ສັບສຸນ, `short_io_cnt` ຈຳນວນ short transfer, `enobufs_cnt` ຈຳນວນ exhaust (pool exhaust ແລະ injection exhaust ຕ້ອງນັບ), `zc_more_cnt` ຈຳນວນ first complete ທີ່ມີ `MORE`, `zc_notif_cnt` ຈຳນວນ notification complete, `cancel_cnt` ຈຳນວນ in-flight task ທີ່ຖືກຕັດອອກ, `orphan_drop_cnt` ຈຳນວນ orphan slot ທີ່ຖືກປ່ອຍ (orphan slot ທີ່ປ່ອຍເວລາ complete ແລະ unowned endpoint ທີ່ປ່ອຍເວລາ drop ໃນ thread ໃດກໍ່ໄດ້ ຕ້ອງນັບ), `stale_cqe_injected_cnt` ຈຳນວນ late complete ທີ່ inject, `stale_cqe_ignored_cnt` ຈຳນວນ late complete ທີ່ຖືກຕັດອອກ, `reclaim_page_cnt` ຈຳນວນ page ທີ່ດຶງຟ້ອງ.

`is_enobufs` ກວດວ່າ error ແມ່ນ injection exhaust ຫຼືບໍ່: ສຳປະເຟນ `OutOfMemory` ແລະ system code ເທົ່າກັບ injection marker `105`. Error value ຜອນ zero allocation, pool exhaust ແລະ injection exhaust ຍອມ error ເທົ່າກັນ.

### ຕັ້ງແບບ

`MockTopo` ສ້າງແບບປະເມີນ 2 ໂຊດ NUMA, ທຸກໂຊດມີ 2 ກີນ performance ແລະ 2 ກີນ efficiency, ທຸກກີນ performance ມີ 2 ເພີ່ນ SMT, ລວມ 12 ໂປຣເຊສເຊີ logic.

- `new` / `with_cpu_li` / `Default`: ສ້າງ layout ເດີມ, ຫຼື ສ້າງຕາມລາຍການບອກເລກ processor ທີ່ເອກະສານການເອີ້ນນຳມາ.
- `reset_pin`: ຕັ້ງສູນລາຍການປູກ core ຂອງເທິດປັດຈຸບັນ.
- `Topology`: `probe` ຍ້ອງຫຼັກ layout ທີ່ແນ່ນອນ, `allowed_cpu_li` ໃຫ້ລາຍການບອກເລກ processor, `pin_current` ບັນທຶກ processor ປັດຈຸບັນ, `pin_verify` ກວດສອບລາຍການ.

### ການຕື່ນ

`MockWake` ແມ່ນ handle ຕື່ນທີ່ຊ້ອນເທິດ, ເຮັດ `RemoteWake`.

- `wake` / `wake_from_core`: ໃນເທິດເຈົ້າຂອງ ສ້າງຕົວເລກຂຶ້ນ, `wake_from_core` ຍັງບັນທຶກ core ແຫຼ່ງ; ໃນເທິດອື່ນທັງສອງສະແດງເພື່ອຕີງ `Thread::unpark` ເທົ່ານັ້ນ, ບໍ່ປັບແປງຕາຕະລາງລົງທະບຽນ.
- ການຕື່ນທີ່ຮອດຫຼັງຈາກ driver ຖືກລະເລີ່ນ ຈະບໍ່ສ້າງລາຍການລົງທະບຽນໃໝ່, ຕາຕະລາງລົງທະບຽນແບບເທິດ local ຈະບໍ່ຄ້າງເວັ້ນ.
- `MockDriver::take_wake_record` ອ່ານ ແລະ ຕັ້ງສູນຕົວເລກ ກັບ core ແຫຼ່ງສຸດທ້າຍ; `take_wake_cnt` ຍ້ອງຫຼັກຕົວເລກເທົ່ານັ້ນ, ກໍ່ຕັ້ງສູນລາຍການນີ້ພ້ອມ.

### ໂມງ

`MockClock` ແມ່ນໂມງ monotonic ທີ່ບໍ່ອ່ານເວລາຂອງລະບົບປະຕິບັດການ.

- `new`: ຢຸດຢູ່ຈຸດເວລາສູນ.
- `now_ns` / `tick_cnt`: ຈຳນວນນາໆວິວິນາທີປັດຈຸບັນ ແລະ ຈຳນວນຂັ້ນທີ່ດຳເນີນແລ້ວ.
- `advance` / `advance_ns`: ເດີນຕາມຊ່ວງເວລາ ຫຼື ຈຳນວນນາໆວິວິນາທີ, ບວກແບບ saturating.
- `step_tick`: ເດີນຕາມຈຳນວນນາໆວິວິນາທີທີ່ກຳນົດ ແລ້ວເພີ່ມຂັ້ນໜຶ່ງ.
- `Clock::now_ns`: ມີຊື່ດຶນກັບເມທັດມີພາກ, ເຊື່ອມຕໍ່ໄປຫາຄ່າອ່ານດຶນຕໍ່.

### ລະບົບໄຟລ໌

`MockFs` ແມ່ນການປະຕິບັດແບບເນີ້ນເຊີແຕ່ຢູ່ຫຼັງ `FsDriver`: ບ້ານຫຼັກເປັນ `/`, ເສັ້ນທາງຕັດຕາມ `/` ແລະ `\` ແລະ ຄຳນວນ `.` ແລະ `..`, ໄຟທີ່ເປີດແຕ່ລະໄຟກ່ຽວຂ້າມກັບ handle ໜຶ່ງ, ລາຍການບ້ານຈັດຕາມຊື່. `MockFile` ແມ່ນ handle ທີ່ມີໂຕເລກ, ເຮັດ `Debug`.

- ເມື່ອເປີດຈະກວດສອບ `direct`, `create`, `create_new` ແລະ `truncate`; ແທ້ງທອດຕ້ອງເປັນໄດເຣັກທໍຼີ, ການສ້າງແບບສິດພິເສດຈະສົ່ງຄືນ `AlreadyExists` ຫາກຊື່ຖືກໃຊ້ແລ້ວ (ລວມທັງ symbolic link ທີ່ຂາດເຊື່ອມ), ແລະ ຈະບໍ່ຕິດຕາມ symbolic link ຢູ່ທ້າຍແທ້ງ.
- ການເປີດແບບຕໍ່ເພີ່ມພຽງຢ່າງດຽວກໍຈະໄດ້ຮັບສິດຂຽນ, ແລະ ການຂຽນຈະຢູ່ຕອນທ້າຍໄຟລ໌ສະເໝີ; ໄຟລ໌ໃໝ່ຈະໃຊ້ບິດສິດທີ່ຜູ້ເອີ້ນສົ່ງມາ, ບໍ່ນຳ umask ຂອງເຄື່ອງແມ່ສູນມາໃຊ້, ແລະ ການເປີດຄືນໃໝ່ຈະບໍ່ປ່ຽນສິດທີ່ມີຢູ່ແລ້ວ.
- ການອ່ານ-ຂຽນຈະກວດສອບສິດຕາມໂໄຜືນທີ່ເປີດໄວ້; ການຂຽນແບບຕໍ່ເພີ່ມຈະຢູ່ຕອນທ້າຍໄຟລ໌; ການຂຽນທີ່ບໍ່ແມ່ນຂໍ້ຄວາມວ່າງຈະຂະຫຍາຍໄຟລ໌ດ້ວຍສູນ; ການຂຽນວ່າງຈະສົ່ງຄືນສູນ, ຄວາມຍາວ ແລະ ປ້ອມເວລາບໍ່ປ່ຽນແປງ; `file_alloc` ຈະສຳຮອງພຽງພື້ນທີ່; `file_set_len` ຈະປັບຄວາມຍາວ; ຄວາມຍາວທີ່ເກີນຂອບເຂດ address space ຈະຖືກປະຕິເສດ, ຫາກສຳຮອງລົ້ມເຫຼືອຈະສົ່ງຄືນໜ້ວຍຄວາມຈຳບໍ່ພຽງພໍ.
- ເຮນເດິນດັງເດີມທີ່ລົງທະບຽນແລ້ວຈະຮັກສາໂໄຜືນການເປີດ ແລະ ການມີຢູ່ຂອງ inode ໃນຕອນລົງທະບຽນໄວ້, ສາມາດຮັບເອົາໄດ້ພຽງຄັ້ງດຽວ
- ປະຕິບັດການບ້ານຄຸມການສ້າງ, ສ້າງແບບ recursive, ລຶບໄຟ, ລຶບບ້ານຫວ່າງ, ປ່ຽນຊື່, sync ບ້ານ ແລະ ເວົ້າເບິ່ງ; ບ້ານຫຼັກບໍ່ສາມາດລຶບ ຫຼື ປ່ຽນຊື່, ປ່ຽນຊື່ບໍ່ສາມາດຍ້າງບ້ານເຂົ້າ subtree ຂອງຕົນເອງ.
- ເສັ້ນທາງບໍ່ແມ່ນ UTF-8 ທີ່ຖືກຕ້ອງ, ອຸດທາງ overflow address space, ບ້ານບໍ່ຫວ່າງ ແລະ ສະຖານະການອື່ນໆ ສະທ້ອນເປັນ `io::ErrorKind` ທີ່ກົງກັນ.

ແປະເພດກໍ່ຕໍ່ຂອງ `FsDriver` `File` ແມ່ນ `MockFile`, ວິທີມີ `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ແລະ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` ຂອງ `SendFileDriver` ອ່ານຈາກໄຟ simulation ເຂດທີ່ກຳນົດ ແລ້ວຂຽນເຂົ້າ stream endpoint, ຍ້ອງຫຼັກຈຳນວນ byte ທີ່ຈິງ.

### ພູດບັບເບຍ ແລະ socket

`MockBufPool` ຖືກສ້າງໂດຍ `NetDriver::buf_pool_new`, ບັນທຶກ slab ແບບ zero-initialized ຈຳນວນແນ່ນອນ.

- `total_cap` / `buf_len` / `free_cnt`: ຈຳນວນ slab ທັງໝົດ, ຈຳນວນ byte ຕໍ່ slab ແລະ ຈຳນວນຫວ່າງປັດຈຸບັນ.
- ເກັບ block ແລ້ງລົງ ຜຸງ `ENOBUFS`, injection exhaust ກໍ່ຜຸງ error ເທົ່າກັນ; `buf_acquire` ແລະ managed receive paths ເບຣ່ນ inject counter ເຮັດກັນ, ດັ່ງນັ້ນ UDP managed receive pool exhaust ຈິງໃນ mock ກໍ່ສັງເກດໄດ້.
- `MockManagedBuf` ແມ່ນ slab ທີ່ໃຊ້ຄອງ: `as_slice` ຍ້ອງຫຼັກ prefix ທີ່ initialize ແລ້ວ, `cap` ຍ້ອງຫຼັກຂະໜາດ slab ທັງໝົດ, ເຮັດ `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ແລະ `SetLen`; ເມື່ອ drop ຈະຄຸ້ມ slab ກັບ pool.

`MockSock` ແມ່ນ socket handle ທີ່ດັງຂຶ້ນໃນ driver. `MockUnboundSock` ແມ່ນ handle ທີ່ driver open ແຕ່ຍັງບໍ່ຍອມ event loop; `sock_adopt` ກວດ driver ແລະ owner thread, ຕາຍ handle ຜຸງ `Unsupported`; ຕາຍ handle ທີ່ accept ແລ້ວແຕ່ບໍ່ adopt ບໍ່ວ່າໃນ thread ນີ້ ຫຼື thread ອື່ນ drop, ຈະຂຽນ endpoint number ໃສ່ shared release queue ຂອງ driver, ໃຫ້ driver ຄັ້ງນຳປ່ອຍ, ເປີດປະຕິບັດຕາມ `UnboundSock` ເຮັດ `Send` ແລະ linear ownership contract.

ເມທັດຂອງ `NetDriver` ມີ `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ແລະ `sock_close`, ເມທັດສອງທີ່ຮັບເອົາ socket ຈາກ std library ຍ້ອງຫຼັກ `Unsupported`.

`TcpDriver` ປອກກາບ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ແລະ `tcp_shutdown`; `tcp_connect_with` ເຊື່ມຕໍ່ກ່ອນ ແລ້ວຈຶ່ງສົ່ງ buffer. ການເຊື່ມຕໍ່ທີ່ຮັບຈາກ wildcard listen ໃຊ້ຈຸດເປົ້າໝາຍທີ່ client ຖະກາດເປັນຈຸດທີ່ຕັ້ງທາງທ້ອງຖິ່ນ, ເມື່ອ ephemeral port ສຸດໝົດ ການ bind ນຳສະເໜີ `AddrInUse`. ການດຳເນີນ accept ທີ່ stream socket ທີ່ຍັງບໍ່ໄດ້ເອີ້ງ `listen` ຈະສຳເລັດດ້ວຍ `InvalidInput`.

`UdpDriver` ກວມຄອບ `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` ແລະ `udp_send_gso`; ນອກຈາກນີ້ຍັງມີ `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` ແລະ `try_send_gso` ແບບບໍ່ຂັດຂວາງ. `udp_recv_meta_from` ແລະ ເສັ້ນທາງແບບກຸ່ມຈະລາຍງານຂໍ້ມູນເຊີງໂຄ້ງຊຸດດຽວກັນ: `len` ບໍ່ເກີນຂະໜາດບັບເຟີຮັບ, `truncated` ບອກວ່າແພັກເກັດຂໍ້ຄວາມຖືກຕັດ, ຂະໜາດສ່ວນ ແລະ ບິດ ECN ຍັງຄົງຮັກສາຄ່າເດີມ; `udp_recv_managed_from` ແບບປົກກະຕິຈະເອົາບລັອກຈາກ `buf_acquire` ແລະ ແບ່ງປັນການສັກເຂົ້າເມື່ອໃຊ້ຈົນໝົດຮ່ວມກັບການເອົາບລັອກແບບຄຸ້ມຄອງອື່ນໆ. ຂະໜາດພາກສ່ວນໂດຍປົກກະຕິແມ່ນ 1472 ໄບຕ໌, ພອດຊົ່ວຄາວຂອງແພັກເກັດຂໍ້ຄວາມຈະຖືກຈັດສັນເລີ່ມຈາກ 50000, ເມື່ອໃຊ້ຈົນໝົດ ການຜູກຈະລາຍງານ `AddrInUse`.

`UdsDriver` ປຸກປາມ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ແລະ `uds_shutdown`; ຕາຕະລາງ listen ທາງເສັ້ນທາງພັນແນ່ວ່າເສັ້ນທາງດຶນ bind ໄດ້ຄັ້ງດຶນ, ລະບຸທີ່ປັດຈຸບັນໃຊ້ unaddressed address ສະທ້ອນ.

### ການຂະຫຍາຍການຈຳລອງຄອບສ໌

- `ExtChaosCfg` ແລະ `ExtChaosStat`: ເຊື່ອມຕໍ່ການເຫມາະຂອງການຟັງດິເຣັກຕໍຣີ (`watch_overflow_pct`), ການຈັດຮຽນງາມຂັ້ນຕອນ (`watch_reorder_pct`), ການຊື່ນຂອງລອກບາຍັດ (`lock_conflict_pct`), ຂີດເນື້ອທີ່ quota ຂອງ UDS handle (`handle_quota_cap`) ແລະ ການຕັດສັນຍານຄວບຄຸມ (`cmsg_trunc_pct`).
- ອະດີຕະພາບ: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, ລິ້ນຖືມ່າຍ, ລິ້ນຫຼາ, ລອກຂະໜາດ, ເວລາສະແດງ ແລະ ການອ່ານຂຽນ vector), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ແລະ `TtyDriver`, ທັງໝົດຮັກສາ single-core ບໍ່ມີການເອີ້ດລະບົບ ແລະ ປັບໃຫ້ເໝາະກັບ Miri ການກວດສອບເຂັ້ມງວດ.
- ຫຼັກຈັບທີ່ກົງກັນ: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` ຈະສົ່ງຄືນ `MockSpawnRecord` ຂອງ pid ນັ້ນ, ເຊິ່ງບັນທຶກໂປຣແກຣມ, ພາຣາມິເຕີ, ສະພາບແວດລ້ອມ, ໄດເລັດອຣີເຮັດວຽກ, ຫຼັກຈັບທີ່ສືບທອດ, ເຄື່ອງໝາຍທີ່ສົ່ງໄປແລ້ວ ແລະ ສະຖານະການຈັດຮອບ.

## ລາຍລະອຽດການວັດແທກປະສິດທິພາບ

${ ./bench/detail.md }
