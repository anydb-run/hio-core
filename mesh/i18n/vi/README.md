# hio_mesh

Tầng liên lạc liên nhân của runtime hio, dành cho các runtime đa nhân dùng bộ nhớ chia sẻ và gắn chặt thread. Nó duy trì một kênh đơn sản xuất – đơn tiêu dùng có hướng cho mỗi cặp nhân, một hộp thư cho từng nhân mà các nhà sản xuất bên ngoài có thể ghi song song, và dùng mép ngủ để điều phối đánh thức liên nhân.

Trên kênh và hộp thư đến, cung cấp ba hệ thống con: `SockDispatcher` phân tán các socket chưa liên kết nhận được từ phía lắng nghe tới các lõi theo tải; `SpawnHub` tạo hộp thư đến theo lõi và chia thành worker và client, `SpawnClient::spawn_on` gửi các future `!Send` tới lõi chỉ định để thực thi; `Sharded<T>` giữ một bản dịch vụ `!Send` trên luồng riêng cho mỗi lõi và cung cấp điểm truy cập gọi liên lõi. `Sharded` sử dụng trực tiếp `SpawnInbox` và khe đánh thức `WakeSlot` bên trong mỗi phân mảnh, không qua `SpawnHub` hay `WakeMatrix`. Các đường dẫn này chỉ truyền quyền sở hữu, không chia sẻ trạng thái tác vụ.

## Đặc điểm cốt lõi

- Ma trận SPSC có hướng phân bổ lười: `MeshSpscMatrix::new(core_cnt, ring_cap)` chỉ phân bổ `core_cnt²` đầu `CachePad<LazySpscRing<T>>`, mảng ô được phân bổ khi ghi lần đầu. Các cặp định hướng chưa liên lạc và đường chéo chưa dùng không chiếm bộ nhớ ô. `CachePad` căn theo 128 byte trên x86_64 và aarch64, các cặp định hướng kề không tranh cạnh dòng cache lẫn nhau. Ma trận là `!Sync`, `split` tách ra mỗi lõi một `CoreEndpoint` duy nhất; endpoint `Send` nhưng `!Sync`, đảm bảo mỗi vòng chỉ có một thread sản xuất và một thread tiêu dùng.
- Hộp thư đến MPSC phân mảnh không đóng gói: `MpscInbox<T>` lưu giá trị trực tiếp bằng `hio_queue::MpscSeg<T>`, không cấp phát trước lần enqueue đầu; với lưu lượng ổn định, tái sử dụng theo khối 64 khe và giữ hai khối dự phòng, không còn đóng gói từng thông điệp. Khi enqueue, trước tiên thực hiện `pending_cnt.fetch_add(1, Release)` rồi mới ghi giá trị; việc kiểm tra lại ở cạnh ngủ sẽ không bỏ sót phần tử đang được phát; `try_pop` sau khi lấy ra thực hiện `fetch_sub(1, Release)`, gặp phần tử đã chiếm chỗ nhưng chưa phát thì lùi lại thay vì quay vòng, `trim_spare` có thể trả lại khối dự phòng. Handle producer `MpscPush<'_, T>` và `InboxTx<T>` triển khai `Sync` để hỗ trợ nhiều producer chia sẻ ghi; `InboxRx<T>` và `MpscInbox` cung cấp `recv_async` và `drain_async` không cần poll thông qua khe đánh thức không khóa một byte `InboxWaker`.
- Đánh thức theo mép ngủ: `CoreWakeGate<R>` điều phối hai phía bằng bốn trạng thái `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`, máy trạng thái tái sử dụng `hio_queue::SleepGate`, khép cùng một mép Dekker với trình thực thi và các thành phần hio khác. Nhà sản xuất trước tiên công bố tin nhắn, sau khi thực hiện `light_barrier` thì đọc trạng thái; chỉ mép hẹp `CORE_SLEEPING -> CORE_PENDING` mới gọi `RemoteWake` vào nhân, chỉ sau khi phía sau chấp nhận mới đặt `CORE_NOTIFIED`. Nhà sản xuất gặp `CORE_PENDING` sẽ chờ lần xác nhận này hoàn tất, không coi xác nhận chưa giao đến là đã thông báo; nếu đánh thức thất bại thì lui mép về `CORE_SLEEPING`, nhà sản xuất tiếp theo (hoặc phía gọi thử lại) sẽ phát hành lại lần đánh thức. Người tiêu dùng `prepare_sleep` trước tiên chuyển sang trạng thái ngủ (thao tác này tự kèm làm mới bộ đệm ghi toàn tiến trình), rồi kiểm tra lại hàng đợi, chỉ cho phép treo khi thực sự không có việc; sau khi treo trả về thì gọi `finish_sleep`. `WakeMatrix<R>` lưu một cổng căn hàng bộ nhớ đệm độc lập cho mỗi nhân, có thể dùng `new` để xây trạng thái độc lập, hoặc dùng `new_with_state` để chia sẻ `CoreState` của trình thực thi.
- Thực thi từ xa future `!Send`: ràng buộc của `SpawnClient::spawn_on` là `F: AsyncFnOnce() -> T + Send + 'static` và `T: Send + 'static`, môi trường closure và đầu ra cần truyền qua luồng; future do closure xây dựng trên lõi mục tiêu có thể là `!Send`, có thể giữ `Rc`, `Cell`, `RefCell`. Lõi mục tiêu thực thi closure sau khi luồng vào `CoreContext`, và dùng `try_spawn_local` để điều phối future; panic được bắt và chuyển thành `MeshError::TaskPanicked`. Kết quả trả về qua `RemoteJoinHandle<T>`, handle này dựa trên kênh một giá trị không khóa `hio_queue::Oneshot`, lõi mục tiêu không khóa khi phát kết quả, có thể chờ từ lõi gốc, lõi thứ ba hoặc executor bên ngoài; hủy handle chỉ giải phóng việc chờ, không hủy tác vụ. Tác vụ được enqueue trước rồi mới đánh thức, do đó `spawn_on` trả về `(RemoteJoinHandle<T>, Result<()>)`: lớp ngoài chỉ biểu thị chưa enqueue, lớp trong báo cáo kết quả đánh thức của tác vụ đã enqueue. Khi đánh thức thất bại, trả về `MeshError::WakeFailed`, tác vụ vẫn ở trong hộp thư đến, handle vẫn hợp lệ; bên gọi dùng `SpawnClient::notify` thử lại đánh thức rồi await handle như bình thường để lấy kết quả, không cần gửi lại, kết quả cũng không bị mất.
- Container phân mảnh đối xứng: `Sharded<T>` xây dựng một bản dịch vụ `!Send` trên luồng riêng cho mỗi lõi, `invoke_on` / `invoke_on_all` / `map_reduce` gọi liên lõi và gom kết quả, `stop` trước tiên làm rỗng tác vụ rồi thu hồi từng cái một. `invoke_on` chỉ gửi một lần đánh thức: sau khi tác vụ ghi vào `SpawnInbox` của phân mảnh đó, bộ đánh thức gốc của chính phân mảnh đồng thời đánh dấu Future mục tiêu và đánh thức vòng lặp; vòng lặp của phân mảnh và tín hiệu dừng dùng chung một khe đánh thức không khóa nội bộ `WakeSlot`, khi thay bộ đánh thức cũ chỉ treo hộp cũ vào danh sách nghỉ hưu, đợi khe bị hủy cấu trúc mới giải phóng. Điểm vào khởi tạo có ba cấp: `start_with` khởi tạo với tham số đơn vị, `start_with_arg` nhận tham số cho mỗi lõi, `start_with_enter` cài guard vào sau khi driver được thiết lập, tồn tại cùng luồng làm việc đến khi thoát, ghi đè `init` và toàn bộ lệnh gọi; `start_with_enter_tick` khiến executor của phân mảnh dùng chung thang thời gian timer của bên gọi. `core_cnt`, `stop` và `stop_blocking` lần lượt truy vấn số phân mảnh và đóng bất đồng bộ hoặc đồng bộ.
- Phân phối socket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` cố định số lõi, dung lượng vòng, ma trận đánh thức và chính sách chọn; `split` trả về cho mỗi lõi một `SockCorePort`, một `Arc<CoreLoadTable>` chia sẻ và một `Arc<WakeMatrix<R>>`. `CoreLoadTable` gồm một `AtomicU32` căn chỉnh theo dòng cache cho mỗi lõi; `SelectPolicy::PowerOfTwo` chỉ thực hiện hai lần đọc relaxed và chọn mục tiêu trong thời gian hằng số, `RoundRobin` dùng con trỏ riêng của cổng, `LeastLoaded` quét tuyến tính; nguồn ngẫu nhiên là `fastrand::Rng`, seed do bên gọi cung cấp. Mỗi lần phân phối trước tiên dùng `OwnedConnGuard::acquire` chiếm khe tải mục tiêu; khi vòng đầy, bị hủy hoặc đóng, tự động hoàn tác khi envelope bị hủy cấu trúc. Lõi mục tiêu lấy `AdoptedSock<S>` qua `try_recv_from` hoặc `drain_inbox`, số đếm tải được giữ trong suốt thời gian socket còn tồn tại; sau khi guard giải phóng, số đếm của lõi đó giảm một, về không nếu không còn kết nối nào khác. `dispatch_to` gửi trực tiếp tới lõi chỉ định, `try_recv_envelope_from` lấy lại `SockEnvelope<S>` kèm guard; `new_from_remote_li` tạo dispatcher trực tiếp bằng handle đánh thức của mỗi lõi, `load_table` / `wake_gate` / `has_pending` cho luồng làm việc truy vấn.

## Bố cục tệp

- `src/lib.rs`: khai báo mô-đun, xuất lại từ gốc crate, tài liệu cấp crate và ràng buộc lint toàn cục.
- `src/error.rs`: các nhánh lỗi của `MeshError` và bí danh `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` và endpoint mỗi lõi `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` và câu xử lý nhà sản xuất `MpscPush`.
- `src/wake.rs`: mép bốn trạng thái của `CoreWakeGate` và `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` và `RemoteJoinHandle` dựa trên `hio_queue::Oneshot`.
- `src/sharded/`: container phân mảnh đối xứng `Sharded<T>`, bao gồm hộp thư đến, khe đánh thức, quy trình bắt tay khởi tạo, tín hiệu dừng và vòng đời luồng làm việc của mỗi phân mảnh; giới hạn dưới ngăn xếp luồng làm việc nhất quán với thời gian chạy.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` và `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demo đầy đủ về thực thi từ xa `!Send` future và phân phát socket theo lõi.

## Sử dụng và giao diện

Ví dụ chạy được đầy đủ dưới đây tương ứng với `examples/spawn_dispatch.rs`:

```rust
//! Chạy future `!Send` trên nhân công việc và phân phối socket giữa các nhân trong mesh.

#![expect(
  clippy::disallowed_methods,
  reason = "the example dispatches with real threads and a std mpsc channel"
)]
use std::{
  cell::Cell,
  error::Error,
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::{IoResult, RemoteWake};

/// Nhân công việc nhận từ việc sinh từ xa.
const SPAWN_CORE: usize = 0;

/// Số socket giao cho bộ phân phối.
const CONN_CNT: usize = 16;

/// Số nhân mà bộ phân phối bao phủ.
const CORE_CNT: usize = 3;

/// Dung lượng vòng: mỗi socket được phân phối đều chứa được, không hoàn tác do hàng đầy.
const RING_CAP: usize = CONN_CNT;

/// Ngân sách việc và tác vụ mà luồng công việc xử lý mỗi vòng.
const BUDGET: usize = 32;

/// Socket tuyến tính mô phỏng: không `Copy`, do đó khi phân phối sẽ di chuyển như mô tả thực.
struct MockUnboundSock {
  /// Định danh duy nhất thay thế bộ mô tả tệp.
  fd_id: usize,
}

/// Địa chỉ đối tác xác định được suy ra từ định danh socket.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Câu xử lý đánh thức được hỗ trợ bởi kênh không giới hạn.
///
/// Lệnh đánh thức phát ra giữa việc kiểm tra lại khi ngủ và việc treo sẽ ở lại hàng đợi, do đó
/// luồng công việc sẽ không bị chặn trên thông báo đã xảy ra.
#[derive(Clone)]
struct ParkWake {
  /// Đánh thức luồng công việc đã treo.
  tx: Sender<()>,
}

impl ParkWake {
  /// Tạo đầu nhận do luồng công việc giữ và câu xử lý tương ứng.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Tạo câu xử lý cho nhân không bao giờ treo.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Bộ đánh thức tác vụ cục bộ để gỡ treo luồng chờ.
struct ThreadWake {
  /// Luồng bị chặn trong `block_on`.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Điều khiển `fut` trên luồng gọi cho đến khi hoàn tất.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Xả hết việc sinh và tác vụ cục bộ cho một nhân, cho đến khi `stop` được đặt.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` trước tiên chạy việc đã xếp hàng, rồi dưới rào cản toàn bộ của cổng ngủ
    // kiểm tra lại hộp thư và hàng đợi cục bộ, sau đó mới cho phép treo.
    let may_park = worker.run_step(BUDGET, || ctx.has_queued());
    ctx.drive_budget(BUDGET);
    if may_park {
      if !ctx.has_queued() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep();
    }
  }
}

/// Chạy future `!Send` trên `SPAWN_CORE` và chờ kết quả.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Lớp trong báo cáo kết quả đánh thức của tác vụ đã enqueue; ngay cả khi
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Hai biến cục bộ `Rc<Cell>` làm future này thành `!Send`; cả hai đều chỉ
      // được tạo và sử dụng trên nhân công việc, tuyệt đối không trên luồng gọi.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Giải phóng luồng công việc đã treo, để vòng lặp của nó quan sát cờ dừng.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Phân phối socket mô phỏng bằng chọn ngẫu nhiên bậc hai và kiểm tra giải phóng tải.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Nhân 0 đóng vai người nhận: mỗi socket được chọn bằng
  // chiến lược ngẫu nhiên bậc hai, và di chuyển qua vòng có hướng của nhân đích.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Mỗi cổng xả hết socket gửi đến nhân của chính nó.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Thả socket đã nhận để giải phóng toàn bộ vệ sĩ và đưa bảng tải về zero.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Bối cảnh thiết kế

Liên lạc liên nhân có hai cách tiếp cận phổ biến: chia sẻ một hàng đợi toàn cục, hoặc xây dựng kênh độc lập cho mỗi cặp nhân. Hàng đợi toàn cục đòi hỏi đồng bộ toàn cục, càng nhiều nhân thì xung đột càng nặng; kênh độc lập giới hạn xung đột giữa một cặp nhân, nhưng bộ nhớ ô cho `core_cnt²` vòng có thể vượt xa lượng liên lạc thực tế. `hio_mesh` giữ tính chất không khóa của kênh độc lập, đồng thời trì hoãn cấp phát ô cho đến lần ghi đầu tiên: chi phí cố định chỉ có `core_cnt²` đầu vòng và `core_cnt` cổng đánh thức, chi phí thực tế tăng theo các cặp định hướng đang hoạt động. Cặp nhân nhàn rỗi vừa không cấp phát ô, vừa không gây xung đột hàng bộ nhớ đệm.

Thiết kế mép ngủ nhắm vào sự bất đối xứng chi phí hai phía. Nhà sản xuất trên mỗi tin nhắn chỉ thực hiện một lần `light_barrier` và một lần đọc trạng thái, đích `CORE_RUNNING` hoặc `CORE_NOTIFIED` không kích hoạt hệ thống gọi; người tiêu dùng mỗi lần treo chỉ thực hiện một lần `heavy_barrier`, và dùng bước kiểm tra lại hàng đợi sau khi vào trạng thái ngủ để bịt kín cửa sổ đánh thức bị mất. Chỉ nhà sản xuất xác nhận từ `CORE_SLEEPING` sang `CORE_PENDING` mới gọi đánh thức phía sau, chỉ sau khi phía sau chấp nhận mới công bố `CORE_NOTIFIED`; thất bại thì lui về `CORE_SLEEPING`, thông báo của nhà sản xuất tiếp theo sẽ phát hành lại lần đánh thức này. Nhà sản xuất gặp xác nhận đang trong hành trình `CORE_PENDING` sẽ chờ nó hoàn tất rồi mới quyết định, do đó không tồn tại mép mà "đã xác nhận nhưng chưa bao giờ giao đến" lại bị coi là đã thông báo. Cổng được điền riêng hàng bộ nhớ đệm theo từng nhân, thông báo của một nhà sản xuất sẽ không làm vô hiệu hóa trạng thái ngủ của nhân lân cận.

Đặt socket dùng chọn ngẫu nhiên bậc hai: mỗi lần chỉ đọc bộ đếm lỏng của hai lõi và chọn cái nhẹ hơn, không cần khóa toàn cục, cũng không cần ảnh atomics của tất cả lõi. Bộ đếm của `CoreLoadTable` độc lập từng lõi, kết quả chọn chỉ là gợi ý đặt chứ không phải điểm đồng bộ; tính đúng đắn thực sự do `OwnedConnGuard` đảm bảo, vòng đầy, hủy và đóng đều hoàn tác chính xác một lần chiếm khi bì thư hủy cấu. Trạng thái bộ chọn theo cổng ở lại lõi hiện tại, `PowerOfTwo` và `RoundRobin` thời gian hằng, `LeastLoaded` quét tuyến tính.
