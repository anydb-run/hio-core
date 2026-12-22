# hio_mock

แบ็กเอนด์เคอสแบบกำหนดผลลัพธ์ได้แน่นอนของ hio สำหรับ event loop แบบคอร์เดียว ให้การฉีดข้อขัดข้องที่ทำซ้ำได้ ระบบไฟล์และเครือข่ายในหน่วยความจำล้วน และนาฬิกาที่เลื่อนด้วยตนเอง โดยนำการส่ง การเสร็จสิ้น การยกเลิก และการคืนทรัพยากรของ operation แบบ completion มาไว้ในลูปทดสอบเดียวกัน ทำให้สามารถตรวจสอบเส้นทาง zero-copy การยืมบัฟเฟอร์ และการคืนหน้าหน่วยความจำซ้ำได้โดยไม่ต้องใช้เคอร์เนลจริง.

## การประเมินประสิทธิภาพ

${ ./bench.md }

## จุดเด่นหลัก

- การฉีดความล้มเหลวแบบคอร์เดียว: การดำเนินการทั้งหมดเข้าคิวในไดรเวอร์บนเธรดเดียวกัน ใช้ seed ฉีดความผิดปกติในเชิงลำดับของการ complete การโอนสั้น (short transfer) การหมด managed buffer และการ complete ล่าช้า
- ตารางสล็อตแบบแบ่งหน้า: `PagedSlab` ใช้หน้าขนาด 4KB รองรับสล็อตที่กำลังดำเนินการ 64 สล็อต; หน้าว่างทั้งหมดจะถูกปล่อยเมื่อระดับน้ำแบบ EMA (exponential moving average) ถึงเกณฑ์ ทั้งในการ reclaim ตามรอบหรือ reclaim ด้วยตนเอง; การ reclaim จะยก `gen_floor` ขึ้น การ complete ล่าช้าจึงไม่ชนสล็อตที่ถูกใช้ใหม่
- zero-copy แบบสองขั้น: `tcp_send_zc` ได้รับ completion ที่มี `MORE` ก่อน โดยบัฟเฟอร์ยังคงอยู่ในการครอบครองของเคอร์เนล จากนั้น `NOTIF` จึงปลุก task และคืนบัฟเฟอร์ก้อนเดิม เมื่อ task ถูกทิ้ง โทเคน `hio_slab::RawGuard` จะคงความเป็นเจ้าของไว้ในสล็อต และจะปล่อยเมื่อ notification มาถึงเท่านั้น.
- การประกาศความสามารถให้ตรงกับการ implement จริง: `cap()` ประกาศเฉพาะความสามารถที่ implement จริงเท่านั้น เครือข่ายในหน่วยความจำไม่มี descriptor ของ TLS ในเคอร์เนล ดังนั้น `ktls` จึงเป็นเท็จ.
- แบ็กเอนด์ที่ใช้หน่วยความจำล้วน: `MockFs` เก็บโครงสร้างต้นไม้ไดเรกทอรีและเนื้อหาไฟล์ ส่วน `MockNet` ใช้วงแหวนไบต์เชื่อมต่อเอนด์พอยต์สตรีม ดาต้าแกรมรองรับการส่ง-รับแบบกลุ่ม การ offload แบบแบ่งส่วน การส่ง-รับผ่านสายที่เชื่อมต่ออยู่ (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`) รวมถึง TTL และบิตแจ้งความแอชัดแจ้ง。
- การ inject สัญญาณใน memory state: `SignalState` ใช้ free-list ของสล็อตในการจัดการการ listen ของ `MockSignal` โดย `inject_signal` และ `inject_signal_err` จะ latch การส่งและข้อผิดพลาดตาม signal bitmap ไม่สูญเสียเหตุการณ์ระหว่าง `await` ที่ติดกัน โดยไม่จำเป็นต้องใช้ system call หรือคำสั่ง atomic。
- นาฬิกาแบบผลักด้วยตนเอง: `MockClock` ไม่อ่านเวลาของระบบปฏิบัติการ ลูปทดสอบผลักทีละขั้น แต่ละขั้นของไดรเวอร์ขยับไป 1 มิลลิวินาทีคงที่
- Seed เรียกผลซ้ำได้: `ChaosCfg` seed เดียวกันสร้างลำดับความผิดปกติชุดเดียวกัน ตัวนับและการเปลี่ยนแปลงของสล็อต/หน้าเทียบได้ทีละครั้ง

## การจัดวางไฟล์

| ไฟล์                     | เนื้อหา                                                                                        |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Module exports; อินเทอร์เฟซสาธารณะทั้งหมด import จากรากของ package                             |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` และสตรีมสุ่ม                              |
| `src/clock.rs`           | `MockClock` และค่าคงที่นาโนวิวิิทีต่อมิลลิวินาที                                               |
| `src/wake.rs`            | `MockWake`, การลงทะเบียน wake แบบ thread-local และ driver ID                                   |
| `src/signal.rs`          | `SignalState`, `MockSignal` และ free-list ของสล็อตสัญญาณ。                                |
| `src/topo.rs`            | `MockTopo` และโครงสร้าง 12 processor แบบคงที่                                                  |
| `src/fs/`                | `MockFs` โครงสร้างต้นไม้ไดเรกทอรีในหน่วยความจำล้วนและแฮนเดิล `MockFile`。                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | การ implement ในหน่วยความจำของ `FsExtDriver` และ `FsBulkDirDriver`                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` และ `MockUnboundSock`                   |
| `src/net_ext.rs`         | การปรับแต่ง การตรวจสอบ และการแฮช datagram ของ `NetExtDriver`                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | การจำลอง `ProcSpawnDriver`、`ShmDriver` และ `TtyDriver` รวมถึง `MockSpawnRecord` / `MockShm` / `MockRawGuard` |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | การจำลอง `MountWatchDriver`、`WatchDriver` และ `UdsHandlePassDriver` |
| `src/ext.rs`             | `ExtChaosCfg`、`ExtChaosStat` และตัวนับการฉีดความล้มเหลวส่วนขยาย                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, คิว operation และ task แอซิงโครนัสประเภทต่าง ๆ                        |
| `examples/mock_chaos.rs` | การสาธิตครบถ้วน: topology, zero-copy, cancel, file, buffer leasing, page reclamation และนาฬิกา |

## การใช้งานและอินเทอร์เฟซ

```rust
//! ขับแบ็กเอนด์เคอสแบบกำหนดผลลัพธ์ได้แน่นอนบนเธรดเดียว: สำรวจโทโพโลยีจำลอง ส่งแบบ zero-copy สองขั้น
//! ยกเลิก future ขณะที่เคอร์เนลยังถือบัฟเฟอร์อยู่ สตรีมไฟล์จำลองเข้าสู่ซ็อกเก็ตจำลอง
//! เช่าบัฟเฟอร์รับแบบ managed และหดหน้าสล็อตขนาด 4KB.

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

/// ซีดสำหรับสตรีมข้อขัดข้องที่ทำซ้ำได้.
const SEED: u64 = 0x5eed_cafe;
/// เพย์โหลดสำหรับการสาธิต zero-copy.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// เพย์โหลดสำหรับเขียนลงไฟล์จำลอง.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// เพย์โหลดสำหรับส่งเข้าสู่การรับแบบ managed.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// จำนวนนาโนวินาทีในหนึ่งมิลลิวินาทีจำลอง.
const NS_PER_MS: u64 = 1_000_000;
/// จำนวนสล็อตที่ส่งในการสาธิตการหดหน้า ซึ่งเกินสองหน้าขนาด 4KB.
const BURST_CNT: usize = 130;

/// โพล `fut` ระหว่างการก้าวลูปจนเสร็จสิ้น.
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

/// พิมพ์โทโพโลยีของ CPU 12 ตัว สองโหนด และการวางบนคอร์หนึ่งครั้ง.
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

/// ส่งแบบ zero-copy สองขั้นและคืนบัฟเฟอร์ก้อนเดิม.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ขั้นแรก: เคอร์เนลส่ง `MORE` และเก็บบัฟเฟอร์ไว้.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ขั้นที่สอง: `NOTIF` ปลุก future และคืนบัฟเฟอร์ก้อนเดิม.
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

/// ทิ้ง future แบบ zero-copy ขณะที่เคอร์เนลยังถือบัฟเฟอร์อยู่.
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

  // future หายไปแล้ว แต่สล็อตยังถือบัฟเฟอร์อยู่.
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

/// เขียนไฟล์จำลอง จองพื้นที่ล่วงหน้า และสตรีมไฟล์นั้นเข้าสู่ซ็อกเก็ตจำลอง.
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

/// เช่าบัฟเฟอร์รับแบบ managed และรองรับการฉีดสภาวะทรัพยากรหมด.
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

/// เติมหน้าสล็อตหลายหน้าให้เต็ม แล้วคืนหน้าว่างให้ตัวจัดสรร.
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
  // รอให้ completion ที่มาช้าของหน้าที่ถูกคืนมาถึงและถูกทิ้ง.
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

/// อ่านนาฬิกาสองตัวและเลื่อนเวลาของไดรเวอร์ด้วยตนเอง.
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

/// พิมพ์ตัวนับที่เอนจินเคอสรวบรวมไว้.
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

ดูตัวอย่างที่ทำงานได้สมบูรณ์ที่ [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs)

## อินเทอร์เฟซ

### ไดรเวอร์และแพลตฟอร์ม

`MockPlatform` implement `Platform`: `probe_topo` คืน `MockTopo`, `new_driver` คืนไดรเวอร์และ wake handle; associated type `Topo`, `Wake` และ `Driver` คือ `MockTopo`, `MockWake` และ `MockDriver` ตามลำดับ

`MockDriver` ถือสถานะของลูปทดสอบทั้งหมด ใช้ได้เฉพาะบนเธรดที่สร้างขึ้นเท่านั้น

- `new` / `with_chaos`：สร้างไดรเวอร์แบบสงบตาม `DriverCfg` หรือสร้างพร้อมการกำหนดค่าความโกลาหลที่ระบุอย่างชัดเจน ทั้งสองแบบจะคืนค่า `Rc<Self>` และ `MockWake` หาก `DriverCfg` ไม่ถูกต้อง จะปฏิเสธด้วย `InvalidInput` ก่อนที่จะลงทะเบียนสถานะไดรเวอร์ใดๆ
- `tick`: ส่งคิวที่เก็บชั่วคราวไปยังรายการที่กำลังดำเนินการและดำเนินการต่อหนึ่งขั้น คืนค่าจำนวนการดำเนินการที่เสร็จสมบูรณ์ในขั้นตอนนี้
- `advance_clock` / `now_ns`: ผลักหรืออ่านเวลาจำลองด้วยตนเอง
- `chaos_stat`: รับ snapshot ของตัวนับ
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: จำนวนสล็อตที่กำลังดำเนินการ จำนวนหน้า 4KB จุดเริ่มต้นของรหัส และจำนวนหน้าที่กู้คืนสะสม
- `raw_wait_slot_cnt`：จำนวนช่องรอการพร้อมใช้งานดิบ หากเป็นศูนย์แสดงว่าไม่มีช่องรั่วไหล
- `tcp_pair` / `uds_pair`: สร้างคู่ endpoint แบบ stream ที่เชื่อมต่อแล้ว
- `set_direct_io`: เลือกว่าจะยอมรับการเปิดแบบไม่ใช้บัฟเฟอร์หรือไม่.
- `take_wake_cnt` / `take_wake_record`: อ่านและล้าง wake record แบบ local; ตัวหลังคืน source core ที่ลงทะเบียนล่าสุดผ่าน `wake_from_core` บน owner thread ด้วย
- implement `Clock`: `now_ns` ฟอร์เวิร์ดไปนาฬิกาจำลอง
- การ implement `IoDriver`: `flush_submit` ย้ายคิวพักชั่วคราว `submit_wait` เลื่อนไปเพียงหนึ่งก้าวเสมือนและละเว้น `timeout` `reclaim_idle` คืนหน้าว่างทันที และ `local_wake` คืน wake handle ที่ชี้ไปยังลูปนี้. mock ไม่ park เธรดจริง: สถานะเครือข่ายและไฟล์เป็นของเธรดเจ้าของ และไม่มีแหล่งภายนอกที่ทำให้ operation เสร็จได้ระหว่างสองก้าว การปลุกจากระยะไกลจะ `unpark` เฉพาะเธรดเจ้าของ จึงต้อง park จริงจึงจะสังเกตได้. การบล็อกจริงยังทำลายความเป็น deterministic และทำให้ Miri ตรวจสอบไม่ได้ ดังนั้น semantics ของการรอจึงกำหนดให้ผู้เรียกโพล completion แล้วเลื่อนต่ออีกครั้ง ไม่ควรตีความตาม semantics แบบบล็อกของ `submit_wait` ในเคอร์เนล.
- พร้อมกันนี้ยัง implement `NetDriver`、`TcpDriver`、`UdpDriver`、`UdsDriver`、`SendFileDriver` และ `FsDriver` โดยจัดเรียงคำขอไฟล์และซ็อกเก็ตลงในรายการที่กำลังดำเนินการเดียวกัน

### Chaos Config และตัวนับ

`ChaosCfg` บรรยายอัตราความผิดปกติ; ฟิลด์แบบเปอร์เซ็นต์เมื่อตั้งผ่าน `with_*` จะถูก cap ที่ 100

- `seed`: seed ของ random stream ที่เรียกผลซ้ำได้
- `reorder_pct`: สัดส่วน (%) ของการ complete ที่สลับลำดับ
- `short_io_pct`: สัดส่วน (%) ของการโอนที่ถูกตัดสั้น
- `short_max_len`: จำนวนไบต์สูงสุดของการโอนสั้น
- `enobufs_pct`: สัดส่วน (%) ที่ managed buffer allocation ล้มเหลว
- `zc_notif_delay_max`: จำนวนจังหวะหน่วงสูงสุดก่อนการแจ้งเตือนแบบ zero-copy ซึ่งประเภทข้อมูลรับประกันว่าไม่เป็นศูนย์
- `stale_cqe_pct`: สัดส่วน (%) ของ stale completion ที่ทิ้งไว้
- `reclaim_every_tick`: ทุกกี่ tick ที่ reclaim หน้าว่าง; ศูนย์หมายถึงปิด
- `new`: การตั้งค่าแบบ calm ไม่ฉีดความผิดปกติ; `Default` เท่ากับ `new(0)`
- `stress`: การตั้งค่าแบบแรง — reorder 40%, short transfer 35%, short_max_len 64 ไบต์, exhaustion 15%, notification delay 3 tick, stale 30%, reclaim ทุก 16 tick
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: override ฟิลด์ที่เกี่ยวทีละรายการ

`ChaosStat` เก็บตัวนับ: `submit_cnt` จำนวนการส่ง `complete_cnt` จำนวน completion `reorder_cnt` จำนวนการเรียงลำดับใหม่ `short_io_cnt` จำนวนการถ่ายโอนที่สั้นกว่าปกติ `enobufs_cnt` จำนวนครั้งที่ทรัพยากรหมด (นับทั้งพูลหมดและการฉีดสภาวะหมด) `zc_more_cnt` จำนวน completion ครั้งแรกที่มี `MORE` `zc_notif_cnt` จำนวน completion แบบ notification `cancel_cnt` จำนวน task ที่อยู่ระหว่างดำเนินการและถูกทิ้ง `orphan_drop_cnt` จำนวนสล็อตกำพร้าที่ถูกปล่อย (นับทั้งสล็อตกำพร้าที่ปล่อยเมื่อเสร็จสิ้น และ endpoint ที่ยังไม่ได้ adopt ซึ่งปล่อยเมื่อทำลายบนเธรดใดก็ได้) `stale_cqe_injected_cnt` จำนวน completion ที่มาช้าซึ่งถูกฉีด `stale_cqe_ignored_cnt` จำนวน completion ที่มาช้าซึ่งถูกทิ้ง และ `reclaim_page_cnt` จำนวนหน้าที่คืนแล้ว.

`is_enobufs` ตรวจสอบว่าข้อผิดพลาดเป็นสภาวะทรัพยากรหมดจากการฉีดหรือไม่: จัดประเภทเป็น `OutOfMemory` และรหัสระบบเท่ากับเครื่องหมายการฉีด `105`. ค่าข้อผิดพลาดไม่มีการจัดสรรหน่วยความจำ และทั้งพูลหมดกับการฉีดสภาวะหมดจะคืนข้อผิดพลาดเดียวกัน.

### Topology

`MockTopo` จำลอง 2 NUMA node แต่ละ node มี 2 performance core และ 2 efficiency core แต่ละ performance core มี 2 SMT siblings รวม 12 logical processor

- `new` / `with_cpu_li` / `Default`: สร้าง default layout หรือสร้างจากรายการ processor ที่ caller ระบุ
- `reset_pin`: ล้าง record core affinity ของเธรดปัจจุบัน
- `Topology`: `probe` คืน layout คงที่, `allowed_cpu_li` ระบุรายการ processor, `pin_current` record processor ปัจจุบัน, `pin_verify` ตรวจ record

### Wake

`MockWake` คือ cross-thread wake handle implement `RemoteWake`

- `wake` / `wake_from_core`: เพิ่มตัวนับบน owner thread; `wake_from_core` ยัง record source core ด้วย; บนเธรดอื่นทั้งสองเรียก `Thread::unpark` เท่านั้น ไม่แก้ไข registry
- Wake ที่เข้ามาหลังไดรเวอร์ถูกทำลายไม่สร้าง registry entry ใหม่; registry แบบ thread-local ไม่ค้างอยู่
- `MockDriver::take_wake_record` อ่านและล้างตัวนับกับ source core ล่าสุด; `take_wake_cnt` คืนเฉพาะตัวนับและล้าง record นั้นเช่นกัน

### นาฬิกา

`MockClock` คือ monotonic clock ที่ไม่อ่านเวลาของระบบปฏิบัติการ

- `new`: อยู่ตรงจุดศูนย์
- `now_ns` / `tick_cnt`: จำนวนนาโนวิวิิทีปัจจุบันและจำนวนขั้นที่ดำเนินแล้ว
- `advance` / `advance_ns`: ผลักตาม interval เวลาหรือจำนวนนาโนวิวิิที แบบ saturating add
- `step_tick`: ผลักตามจำนวนนาโนวิวิิทีที่กำหนดแล้วเพิ่ม tick count หนึ่ง
- `Clock::now_ns`: ใช้ชื่อกับ inherent method เดียวกัน ฟอร์เวิร์ดไปอ่านค่าเดียวกัน

### ระบบไฟล์

`MockFs` คือ pure in-memory implementation อยู่เบื้องหลัง `FsDriver`: root คือ `/`, path แยกด้วย `/` กับ `\` และ resolve `.` กับ `..`, แต่ละไฟล์ที่ open มี handle หนึ่ง รายการ directory เรียงตามชื่อ; `MockFile` คือ handle แบบมีลำดับ implement `Debug`

- เมื่อเปิดไฟล์ จะตรวจสอบ `direct`, `create`, `create_new` และ `truncate`；โฟลเดอร์ต้นทางต้องเป็นไดเรกทอรี การสร้างแบบเอกสิทธิ์จะคืนค่า `AlreadyExists` หากพบชื่อที่ถูกใช้งานอยู่ (รวมถึง symbolic link ที่ค้างอยู่) และจะไม่ติดตาม symbolic link ที่อยู่ส่วนท้าย
- การเปิดแบบเพิ่มข้อมูลเพียงอย่างเดียวจะได้รับสิทธิ์ในการเขียน และการเขียนจะเกิดขึ้นที่ท้ายไฟล์เสมอ；ไฟล์ที่สร้างใหม่จะใช้บิตสิทธิ์ที่ผู้เรียกส่งมา โดยไม่นำ umask ของโฮสต์มาปรับใช้ การเปิดซ้ำจะไม่เปลี่ยนแปลงสิทธิ์ที่มีอยู่เดิม
- การอ่านและเขียนจะตรวจสอบสิทธิ์ตามโหมดที่ระบุเมื่อเปิดไฟล์；การเขียนแบบเพิ่มข้อมูลจะเกิดขึ้นที่ท้ายไฟล์；การเขียนที่ไม่ใช่ข้อมูลว่างจะทำให้ไฟล์ขยายขนาดเป็นศูนย์；การเขียนข้อมูลว่างจะคืนค่าศูนย์ โดยความยาวและเวลาที่แก้ไขล่าสุดไม่เปลี่ยนแปลง；`file_alloc` จะสำรองพื้นที่ไว้เท่านั้น；`file_set_len` จะปรับความยาวของไฟล์；ความยาวที่เกินพื้นที่ที่อยู่จะถูกปฏิเสธ และการสำรองพื้นที่ล้มเหลวจะคืนค่าหน่วยความจำไม่เพียงพอ
- แฮนเดิลดิบที่ลงทะเบียนไว้จะคงโหมดการเปิดและ inode ที่ยังมีชีวิตอยู่ตามตอนที่ลงทะเบียน สามารถถูกควบคุมได้เพียงครั้งเดียวเท่านั้น การปิดหลังจากควบคุมแล้วจะปลดปล่อยการอ้างอิงเดิม
- การดำเนินงาน directory ครอบคลุม create, recursive create, delete file, delete empty directory, rename, directory sync และ list; root directory ไม่สามารถ delete หรือ rename ได้ rename ไม่สามารถย้าย directory เข้าไปใน subtree ของตัวเองได้
- กรณี path ไม่ใช่ UTF-8 ที่ถูกต้อง, range ข้าม address space, directory ไม่ว่าง ฯลฯ mapping ไป `io::ErrorKind` ที่เหมาะสม

associated type `File` ของ `FsDriver` คือ `MockFile` โดยมีเมธอด `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` รวมถึง `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` ของ `SendFileDriver` อ่านช่วงที่ระบุจากไฟล์จำลองแล้วเขียนเข้า stream endpoint คืนจำนวนไบต์จริง

### Buffer Pool และ Socket

`MockBufPool` สร้างโดย `NetDriver::buf_pool_new` อนุรักษ์ chunk ที่ zero-initialize จำนวนคงที่

- `total_cap` / `buf_len` / `free_cnt`: จำนวน chunk ทั้งหมด, จำนวนไบต์ต่อ chunk และจำนวนว่างปัจจุบัน
- หากขอบล็อกไม่สำเร็จจะรายงาน `ENOBUFS` และการฉีดสภาวะทรัพยากรหมดก็นำไปสู่ข้อผิดพลาดเดียวกัน `buf_acquire` และเส้นทางการรับแบบ managed ทุกเส้นใช้ตัวนับการฉีดร่วมกัน ดังนั้นสภาวะพูลหมดของการรับแพ็กเก็ต UDP แบบ managed จึงมองเห็นได้ใน mock เช่นกัน.
- `MockManagedBuf` คือ chunk ที่ถูกยืม: `as_slice` ให้ initialized prefix, `cap` ให้ capacity ทั้งหมด, implement `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` และ `SetLen`; ตอน drop คืน chunk ให้ pool

`MockSock` คือซ็อกเก็ตแฮนดิลที่ลงทะเบียนไว้กับไดรเวอร์. `MockUnboundSock` คือแฮนดิลที่ไดรเวอร์เปิดไว้แต่ยังไม่ได้ส่งให้ event loop `sock_adopt` ตรวจสอบไดรเวอร์และเธรดเจ้าของ โดยแฮนดิลจากภายนอกจะรายงาน `Unsupported` ไม่ว่าแฮนดิลที่รับแล้วแต่ยังไม่ได้ adopt จะถูกทำลายบนเธรดนี้หรือเธรดอื่น ก็จะเขียนหมายเลข endpoint ลงในคิวปล่อยที่ใช้ร่วมกันของไดรเวอร์ เพื่อให้ไดรเวอร์ปล่อยในก้าวถัดไป ซึ่งสอดคล้องกับสัญญา `Send` และความเป็นเจ้าของเชิงเส้นของ `UnboundSock`.

Methods ของ `NetDriver` ได้แก่ `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` และ `sock_close`; methods สองที่รับจาก std socket คืน `Unsupported`

`TcpDriver` จะเขียนทับ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` และ `tcp_shutdown`；`tcp_connect_with` จะเชื่อมต่อก่อนแล้วจึงส่งบัฟเฟอร์。การรับการเชื่อมต่อที่มาจากการฟังแบบ wildcard จะใช้เป้าหมายที่ไคลเอนต์โทรออกเป็นที่อยู่ท้องถิ่น หากพอร์ตชั่วคราวหมด จะคืนค่า `AddrInUse`。เมื่อทำการ accept บน socket แบบ stream ที่ยังไม่ได้เรียก `listen` จะเสร็จสิ้นด้วย `InvalidInput`

`UdpDriver` เขียนทับ `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`、`udp_recv_from`、`udp_recv_connected`、`udp_recv_meta_from`、`udp_recv_batch`、`udp_send_to`、`udp_send_connected`、`udp_send_batch` และ `udp_send_gso` นอกจากนี้ยังมีแบบ non-blocking คือ `try_recv_from`、`try_recv_connected`、`try_send_to`、`try_send_connected`、`try_recv_batch`、`try_send_batch` และ `try_send_gso` `udp_recv_meta_from` และช่องทางแบบแบตช์จะรายงาน metadata ชุดเดียวกัน: `len` ไม่เกินความจุของบัฟเฟอร์รับ `truncated` ระบุว่า datagram ถูกตัดขนาด ส่วนขนาดของเซกเมนต์และบิต ECN จะคงเดิม `udp_recv_managed_from` เริ่มต้นจะรับบล็อกผ่าน `buf_acquire` และใช้ร่วมกับการรับบล็อกแบบ managed อื่นๆ เมื่อหมดจะทำการฉีดค่า โหลดที่แบ่งส่วนเริ่มต้นคือ 1472 ไบต์ พอร์ตชั่วคราวของ datagram เริ่มจัดสรรจาก 50000 เมื่อหมดจะรายงาน `AddrInUse` ขณะ bind

`UdsDriver` ครอบคลุม `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` และ `uds_shutdown`; path listen table รับรองว่า path เดียว bind ได้ครั้งเดียว; local address ใช้ unspecified address

### ขยายการจำลองความโกลาหล

- `ExtChaosCfg` และ `ExtChaosStat`: inject การ overflow ของ directory watch (`watch_overflow_pct`), การสลับลำดับ (`watch_reorder_pct`), ความขัดแย้งของ byte lock (`lock_conflict_pct`), ขีดจำกัด quota ของ UDS handle (`handle_quota_cap`) และการตัดข้อความควบคุม (`cmsg_trunc_pct`)。
- สัญญาการครอบคลุม: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, hard link, soft link, range lock, timestamp และการอ่าน/เขียนแบบ vector), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` และ `TtyDriver` ทั้งหมดคงไว้เป็น single-core โดยไม่มี system call และรองรับการตรวจสอบเข้มงวดของ Miri。
- handle ที่สอดคล้องกัน: `MockDirWatch`、`MockMountWatch`、`MockShm`、`MockSignal`、`MockRawGuard`；`MockDriver::proc_record` คืนค่า `MockSpawnRecord` ของ pid นั้น ซึ่งบันทึกโปรแกรม พารามิเตอร์ สภาพแวดล้อม ไดเรกทอรีทำงาน handle ที่สืบทอดมา สัญญาณที่ส่งแล้ว และสถานะการระงับ

## รายละเอียดการประเมินประสิทธิภาพ

${ ./bench/detail.md }
