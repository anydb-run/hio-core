# hio_mock

Backend hỗn loạn tất định của hio cung cấp cho vòng lặp sự kiện đơn nhân khả năng tiêm lỗi có thể tái hiện, hệ thống tệp và mạng hoàn toàn trong bộ nhớ, cùng đồng hồ được đẩy tiến thủ công. Nó đặt việc gửi, hoàn tất, hủy và thu hồi các thao tác dựa trên cơ chế hoàn tất trong cùng một vòng lặp kiểm thử, nhờ đó các đường đi như zero-copy, thuê bộ đệm và thu hồi trang có thể được kiểm chứng lặp đi lặp lại mà không cần kernel thật.

## Đánh giá hiệu năng

${ ./bench.md }

## Tính năng lõi

- Tiêm lỗi đơn nhân: tất cả thao tác được xếp hàng trên driver cùng một thread, tiêm theo seed: hoàn thành lộn xộn, truyền ngắn, cạn buffer quản lý và hoàn thành muộn.
- Bảng slot phân trang: `PagedSlab` dùng trang 4KB chứa 64 slot đang xử lý; trang trống hoàn toàn được giải phóng theo mức trung bình di chuyển mũ khi thu hồi định kỳ hoặc thủ công; thu hồi nâng `gen_floor`, hoàn thành muộn sẽ không chạm slot tái sử dụng.
- Zero-copy hai giai đoạn: `tcp_send_zc` trước tiên nhận một lần hoàn tất kèm `MORE`, bộ đệm vẫn do kernel giữ, sau đó `NOTIF` mới đánh thức tác vụ và trả lại cùng một khối; khi tác vụ bị drop, token `hio_slab::RawGuard` giữ quyền sở hữu trong slot và chỉ giải phóng khi thông báo đến.
- Đối chiếu năng lực: `cap()` chỉ khai báo những khả năng được triển khai thực sự; mạng trong bộ nhớ không có bộ mô tả TLS của kernel, nên `ktls` là false.
- Backend thuần bộ nhớ: `MockFs` lưu trữ cây thư mục và nội dung tệp, `MockNet` dùng vòng đệm byte để kết nối các điểm cuối luồng; datagram hỗ trợ gửi nhận hàng loạt, giải tải phân đoạn, gửi nhận khi đã kết nối (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL và bit thông báo tắc nghẽn tường minh.
- Chèn tín hiệu ở trạng thái bộ nhớ: `SignalState` dùng danh sách tự do slot để duy trì theo dõi `MockSignal`, `inject_signal` và `inject_signal_err` cố định gửi và sự cố theo bitmap tín hiệu, không mất sự kiện giữa các lệnh `await` liên tiếp, không cần gọi hệ thống và lệnh nguyên tử.
- Đồng hồ thủ công: `MockClock` không đọc thời gian hệ điều hành, được vòng lặp thử nghiệm đẩy theo bước, driver cố định tiến một mili-giây mỗi bước.
- Seed tái lập: cùng một seed `ChaosCfg` tạo cùng một chuỗi lỗi, bộ đếm và thay đổi trang slot có thể so khớp từng lần.

## Bố cục tệp

| Tệp                      | Nội dung                                                                                |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Xuất module, toàn bộ API công khai đều import từ gốc package.                           |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` và luồng ngẫu nhiên.                              |
| `src/clock.rs`           | `MockClock` và hằng nano-giây cho mỗi mili-giây.                                        |
| `src/wake.rs`            | `MockWake`, đăng ký đánh thức thread-local và số driver.                                |
| `src/signal.rs`          | `SignalState`, `MockSignal` và danh sách tự do slot tín hiệu.                                |
| `src/topo.rs`            | `MockTopo` và bố cục 12 bộ xử lý cố định.                                               |
| `src/fs/`                | Cây thư mục thuần bộ nhớ `MockFs` và handle `MockFile`.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Triển khai trong bộ nhớ của `FsExtDriver` và `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` và `MockUnboundSock`.            |
| `src/net_ext.rs`         | Điều chỉnh, thăm dò và băm datagram của `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Mô phỏng `ProcSpawnDriver`, `ShmDriver` và `TtyDriver`, cùng với `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Mô phỏng `MountWatchDriver`, `WatchDriver` và `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` và bộ đếm chèn lỗi mở rộng.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, hàng đợi thao tác và các loại tác vụ bất đồng bộ.                        |
| `examples/mock_chaos.rs` | Demo đầy đủ: topology, không sao chép, hủy, tệp, thuê buffer, thu hồi trang và đồng hồ. |

## Sử dụng và API

```rust
//! Điều khiển backend hỗn loạn tất định trên một luồng: thăm dò topo mô phỏng, gửi bằng zero-copy hai giai đoạn,
//! hủy future khi kernel vẫn đang giữ bộ đệm, truyền luồng tệp mô phỏng vào socket mô phỏng,
//! thuê bộ đệm nhận có quản lý và thu nhỏ các trang slot 4KB.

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

/// Hạt giống cho luồng lỗi có thể tái hiện.
const SEED: u64 = 0x5eed_cafe;
/// Payload của bản demo zero-copy.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Payload ghi vào tệp mô phỏng.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Payload đưa vào quá trình nhận có quản lý.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Số nano giây trong một mili giây mô phỏng.
const NS_PER_MS: u64 = 1_000_000;
/// Số slot được gửi trong bản demo thu nhỏ trang, vượt quá hai trang 4KB.
const BURST_CNT: usize = 130;

/// Poll `fut` giữa các bước chạy vòng lặp cho đến khi hoàn tất.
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

/// In topo gồm 12 CPU, hai node và một lần gán lõi.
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

/// Thực hiện gửi zero-copy hai giai đoạn và trả lại cùng một bộ đệm.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Giai đoạn một: kernel gửi `MORE` và giữ lại bộ đệm.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Giai đoạn hai: `NOTIF` đánh thức future và trả lại cùng một bộ đệm.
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

/// Drop future zero-copy khi kernel vẫn đang giữ bộ đệm.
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

  // Future đã biến mất, nhưng slot vẫn giữ bộ đệm.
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

/// Ghi vào tệp mô phỏng, dành trước không gian và truyền luồng tệp đó vào socket mô phỏng.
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

/// Thuê bộ đệm nhận có quản lý và chấp nhận tình trạng cạn kiệt được tiêm.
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

/// Lấp đầy một số trang slot, rồi trả các trang trống về bộ cấp phát.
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
  // Chờ các lần hoàn tất muộn của trang đã thu hồi đến và bị loại bỏ.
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

/// Đọc hai đồng hồ và đẩy tiến thủ công thởi gian của driver.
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

/// In các bộ đếm do engine hỗn loạn thu thập.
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

Xem bản demo đầy đủ có thể chạy tại [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## API

### Driver và Platform

`MockPlatform` implement `Platform`: `probe_topo` trả về `MockTopo`, `new_driver` trả về driver và handle đánh thức; các kiểu liên kết `Topo`, `Wake` và `Driver` lần lượt là `MockTopo`, `MockWake` và `MockDriver`.

`MockDriver` giữ trạng thái toàn bộ vòng lặp thử nghiệm, chỉ dùng được trên thread tạo ra nó.

- `new` / `with_chaos`: tạo driver tĩnh theo `DriverCfg`, hoặc kèm cấu hình hỗn loạn tường minh; cả hai đều trả về `Rc<Self>` và `MockWake`. Geometric `DriverCfg` không hợp lệ sẽ bị từ chối bằng `InvalidInput` ngay trước khi bất kỳ trạng thái driver nào được đăng ký.
- `tick`: chuyển hàng đợi tạm vào danh sách đang xử lý và đẩy một bước, trả về số thao tác hoàn thành trong bước này.
- `advance_clock` / `now_ns`: đẩy hoặc đọc thời gian mô phỏng thủ công.
- `chaos_stat`: lấy snapshot bộ đếm.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: số slot đang xử lý, số trang 4KB, mốc hệ số thế hệ và tổng số trang đã thu hồi.
- `raw_wait_slot_cnt`: số khe chờ sẵn thô, bằng không có nghĩa là không có khe nào bị rò rỉ.
- `tcp_pair` / `uds_pair`: tạo một cặp endpoint stream đã kết nối.
- `set_direct_io`: chọn có chấp nhận thao tác mở không dùng bộ đệm hay không.
- `take_wake_cnt` / `take_wake_record`: đọc và đặt về không bản ghi đánh thức cục bộ; phương thức sau đồng thời trả về lõi nguồn gần nhất được đăng ký trên thread sở hữu qua `wake_from_core`.
- Implement `Clock`: `now_ns` chuyển tiếp tới đồng hồ mô phỏng.
- Triển khai `IoDriver`: `flush_submit` dời hàng đợi tạm, `submit_wait` chỉ đẩy tiến một bước ảo và bỏ qua `timeout`, `reclaim_idle` thu hồi ngay các trang trống, `local_wake` trả về handle đánh thức trỏ tới vòng lặp này. mock không park luồng thật: trạng thái mạng và tệp đều thuộc luồng sở hữu, giữa hai bước không có nguồn bên ngoài nào có thể hoàn tất thao tác; việc đánh thức từ xa chỉ `unpark` luồng sở hữu và chỉ có thể quan sát khi thực sự park. Chặn thật còn phá vỡ tính tất định và khiến Miri không thể kiểm tra, vì vậy ngữ nghĩa chờ yêu cầu phía gọi poll việc hoàn tất rồi đẩy tiến lại, không thể hiểu theo ngữ nghĩa chặn của `submit_wait` trong kernel.
- Cùng lúc implement `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` và `FsDriver`, đưa yêu cầu tệp và socket vào cùng một danh sách đang xử lý.

### Cấu hình hỗn độn và bộ đếm

`ChaosCfg` mô tả tỷ lệ lỗi, các trường phần trăm được cắt ở 100 khi đặt qua phương thức `with_*`.

- `seed`: hạt giống cho luồng ngẫu nhiên tái lập được.
- `reorder_pct`: phần trăm hoàn thành lộn xộn.
- `short_io_pct`: phần trăm truyền bị cắt ngắn.
- `short_max_len`: số byte tối đa của truyền ngắn.
- `enobufs_pct`: phần trăm phân bổ buffer quản lý thất bại.
- `zc_notif_delay_max`: số nhịp trễ tối đa trước khi thông báo zero-copy, kiểu đảm bảo khác không.
- `stale_cqe_pct`: phần trăm để lại hoàn thành muộn.
- `reclaim_every_tick`: thu hồi trang nhàn mỗi bao nhiêu beat, không có nghĩa là tắt.
- `new`: cấu hình êm ru, không tiêm lỗi; `Default` tương đương `new(0)`.
- `stress`: cấu hình cường độ cao, lộn xộn 40%, truyền ngắn 35%, giới hạn truyền ngắn 64 byte, cạn 15%, trễ thông báo 3 beat, muộn 30%, thu hồi mỗi 16 beat.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ghi đè từng trường tương ứng.

`ChaosStat` lưu các bộ đếm: `submit_cnt` số lần gửi, `complete_cnt` số lần hoàn tất, `reorder_cnt` số lần đảo thứ tự, `short_io_cnt` số lượt truyền ngắn, `enobufs_cnt` số lần cạn kiệt (tính cả cạn pool và cạn kiệt được tiêm), `zc_more_cnt` số lần hoàn tất đầu tiên kèm `MORE`, `zc_notif_cnt` số lần hoàn tất thông báo, `cancel_cnt` số tác vụ đang xử lý bị drop, `orphan_drop_cnt` số slot mồ côi được giải phóng (tính cả slot mồ côi được giải phóng khi hoàn tất và endpoint chưa được adopt được giải phóng khi hủy trên luồng bất kỳ), `stale_cqe_injected_cnt` số lần hoàn tất muộn được tiêm, `stale_cqe_ignored_cnt` số lần hoàn tất muộn bị loại bỏ, `reclaim_page_cnt` số trang được thu hồi.

`is_enobufs` kiểm tra lỗi có phải là tình trạng cạn kiệt được tiêm hay không: được phân loại là `OutOfMemory` và mã hệ thống bằng mã đánh dấu tiêm `105`. Giá trị lỗi không cần cấp phát; cạn pool và cạn kiệt được tiêm trả về cùng một lỗi.

### Topology

`MockTopo` mô phỏng 2 node truy cập bộ nhớ không nhất quán, mỗi node có 2 lõi hiệu năng và 2 lõi hiệu quả năng lượng, mỗi lõi hiệu năng kèm 2 anh em siêu luồng, tổng cộng 12 bộ xử lý logic.

- `new` / `with_cpu_li` / `Default`: xây bố cục mặc định, hoặc theo danh sách bộ xử lý do người gọi cung cấp.
- `reset_pin`: xóa bản ghi ghim lõi của thread hiện tại.
- `Topology`: `probe` trả về bố cục cố định, `allowed_cpu_li` cho danh sách bộ xử lý, `pin_current` ghi lại bộ xử lý hiện tại, `pin_verify` đối chiếu bản ghi.

### Đánh thức

`MockWake` là handle đánh thức liên thread, implement `RemoteWake`.

- `wake` / `wake_from_core`: trên thread sở hữu thì cộng dồn bộ đếm, `wake_from_core` còn ghi nhận lõi nguồn; trên thread khác cả hai chỉ gọi `Thread::unpark`, không sửa bảng đăng ký.
- Yêu cầu đánh thức đến sau khi driver bị hủy sẽ không tạo lại mục đăng ký, bảng đăng ký thread-local không bị giữ lại.
- `MockDriver::take_wake_record` đọc và đặt về không bộ đếm cùng lõi nguồn gần nhất; `take_wake_cnt` chỉ trả về bộ đếm, cũng sẽ đặt về không bản ghi này.

### Đồng hồ

`MockClock` là đồng hồ đơn điệu không đọc thời gian hệ điều hành.

- `new`: dừng tại thời điểm không.
- `now_ns` / `tick_cnt`: số nano-giây hiện tại và số bước đã thực hiện.
- `advance` / `advance_ns`: đẩy theo khoảng thời gian hoặc số nano-giây, cộng bão hòa.
- `step_tick`: đẩy số nano-giây cho trước và cộng một vào số bước.
- `Clock::now_ns`: cùng tên phương thức inherent, chuyển tiếp tới cùng một giá trị đọc.

### Hệ thống tệp

`MockFs` là implement thuần bộ nhớ phía sau `FsDriver`: thư mục gốc là `/`, đường dẫn tách theo `/` và `\` và giải quyết `.` với `..`, mỗi tệp mở ứng với một handle, danh sách thư mục sắp theo tên. `MockFile` là handle có số, implement `Debug`.

- khi mở, kiểm tra `direct`, `create`, `create_new` và `truncate`; đường dẫn cha phải là thư mục, tạo độc quyền gặp tên đã chiếm dụng (bao gồm cả liên kết tượng trưng còn treo) sẽ trả về `AlreadyExists`, và không đi theo liên kết ở phần cuối.
- chỉ mở ở chế độ ghi thêm cũng có được quyền ghi, việc ghi luôn được đặt ở cuối tệp; tệp mới tạo sử dụng các bit quyền do bên gọi truyền vào, không áp dụng umask của máy chủ, mở lại không thay đổi quyền hiện có.
- đọc/ghi kiểm tra quyền theo chế độ khi mở; ghi thêm được đặt ở cuối tệp; ghi không rỗng sẽ mở rộng tệp bằng zero; ghi rỗng trả về 0, độ dài và dấu thời gian không đổi; `file_alloc` chỉ đặt trước dung lượng; `file_set_len` điều chỉnh độ dài; độ dài vượt không gian địa chỉ sẽ bị từ chối, đặt trước thất bại trả về lỗi không đủ bộ nhớ.
- các handle thô đã đăng ký giữ nguyên chế độ mở và inode còn tồn tại như lúc đăng ký, chỉ có thể được tiếp quản một lần, việc đóng sau khi tiếp quản sẽ giải phóng tham chiếu ban đầu.
- Thao tác thư mục bao gồm tạo, tạo đệ quy, xóa tệp, xóa thư mục rỗng, đổi tên, đồng bộ thư mục và liệt kê; thư mục gốc không thể xóa hay đổi tên, đổi tên không được di chuyển thư mục vào chính cây con của nó.
- Đường dẫn không phải UTF-8 hợp lệ, khoảng vượt không gian địa chỉ, thư mục không rỗng v.v. được ánh xạ sang `io::ErrorKind` tương ứng.

Kiểu liên kết `File` của `FsDriver` là `MockFile`; các phương thức gồm `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, cùng `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` của `SendFileDriver` đọc khoảng chỉ định từ tệp mô phỏng và ghi vào endpoint stream, trả về số byte thực tế.

### Pool buffer và socket

`MockBufPool` do `NetDriver::buf_pool_new` tạo ra, giữ một số lượng cố định các khối khởi tạo bằng không.

- `total_cap` / `buf_len` / `free_cnt`: tổng số khối, số byte mỗi khối và số khối trống hiện tại.
- Việc lấy khối thất bại báo `ENOBUFS`, tình trạng cạn kiệt được tiêm cũng dẫn đến cùng lỗi này; `buf_acquire` và các đường nhận có quản lý dùng chung một bộ đếm tiêm, vì vậy tình trạng cạn pool khi nhận gói UDP có quản lý cũng có thể quan sát trong mock.
- `MockManagedBuf` là khối đã cho thuê: `as_slice` cho phần đầu đã khởi tạo, `cap` cho dung lượng toàn khối, implement `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` và `SetLen`; khi hủy trả khối về pool.

`MockSock` là handle socket được đăng ký với driver. `MockUnboundSock` là handle do driver mở nhưng chưa bàn giao cho vòng lặp sự kiện; `sock_adopt` kiểm tra driver và luồng sở hữu, handle từ bên ngoài báo `Unsupported`; dù bị hủy trên luồng này hay luồng khác, handle đã được chấp nhận nhưng chưa được adopt đều ghi số hiệu endpoint vào hàng đợi giải phóng dùng chung của driver, để driver giải phóng ở bước tiếp theo, phù hợp với hợp đồng `Send` và quyền sở hữu tuyến tính của `UnboundSock`.

Các phương thức của `NetDriver` gồm `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` và `sock_close`, hai phương thức tiếp quản từ socket chuẩn thư viện trả về `Unsupported`.

`TcpDriver` ghi đè `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` và `tcp_shutdown`; `tcp_connect_with` kết nối trước rồi mới gửi vùng đệm. Các kết nối được chấp nhận khi lắng nghe bằng ký tự đại diện sẽ dùng đích mà máy khách gọi đến làm địa chỉ cục bộ, khi cạn cổng tạm thời thì liên kết sẽ báo `AddrInUse`. Thực hiện accept trên socket luồng chưa gọi `listen` sẽ hoàn tất bằng `InvalidInput`.

`UdpDriver` ghi đè `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` và `udp_send_gso`; ngoài ra còn có các phương thức không chặn `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` và `try_send_gso`. `udp_recv_meta_from` và đường hàng loạt báo cáo cùng một bộ siêu dữ liệu: `len` không vượt quá dung lượng bộ đệm nhận, `truncated` đánh dấu datagram bị cắt ngắn, kích thước phân đoạn và bit ECN được giữ nguyên; `udp_recv_managed_from` mặc định lấy khối qua `buf_acquire`, dùng chung cơ chế chèn cạn kiệt với các lần lấy khối được quản lý khác. Tải phân đoạn mặc định là 1472 byte, cổng tạm thời của datagram được cấp phát từ 50000; khi cạn kiệt, lệnh bind báo `AddrInUse`.

`UdsDriver` bao phủ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` và `uds_shutdown`; bảng listen đường bảo đảm cùng đường chỉ bind một lần, địa chỉ cục bộ dùng địa chỉ chưa chỉ định.

### Mô phỏng hỗn loạn mở rộng

- `ExtChaosCfg` và `ExtChaosStat`: lần lượt chèn tràn theo dõi thư mục (`watch_overflow_pct`), xáo trộn thứ tự (`watch_reorder_pct`), xung đột khóa byte (`lock_conflict_pct`), giới hạn định mức handle UDS (`handle_quota_cap`) và cắt ngắn tin nhắn điều khiển (`cmsg_trunc_pct`).
- Hợp đồng che phủ: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, liên kết cứng, liên kết mềm, khóa phạm vi, dấu thời gian và đọc/ghi vector), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` và `TtyDriver`, tất cả duy trì đơn nhân không gọi hệ thống và thích ứng kiểm tra nghiêm ngặt Miri.
- Các handle tương ứng: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` trả về `MockSpawnRecord` của pid đó, ghi lại chương trình, tham số, môi trường, thư mục làm việc, handle kế thừa, các tín hiệu đã gửi và trạng thái treo.

## Chi tiết đánh giá hiệu năng

${ ./bench/detail.md }
