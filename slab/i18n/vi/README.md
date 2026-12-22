# hio_slab

Lớp nền bộ nhớ thấp của hio khi chạy, cung cấp chuỗi chờ xâm nhập cho vòng lặp sự kiện đơn nhân, các khe đang truyền được quản lý phân trang, khóa sẵn sàng chia sẻ ở backend cạnh, và bảng khe đăng ký tín hiệu.

Các lời gọi hệ thống kiểu hoàn thành giữ nguyên bộ đệm và cấu trúc nền tảng cho đến trước khi trả về, nhưng tác vụ có thể đã bị hủy trước đó; bộ lập lịch còn phải làm rỗng các trình đánh thức theo thứ tự FIFO, đồng thời giữ lại ở phía người dùng các sự kiện cạnh mà nhân chỉ báo cáo một lần. Tất cả các cấu trúc này chỉ thuộc về một nhân duy nhất, không chia sẻ giữa các luồng.

## Đánh giá hiệu năng

${ ./bench.md }

## Đặc điểm cốt lõi

- Chuỗi chờ xâm nhập: `LinkNode` chiếm 16 byte, được định vị bằng con trỏ trước/sau và độ lệch cố định; danh sách liên kết không sở hữu phần tử, `DrainGuard` dùng sentinel để triển khai xả FIFO an toàn tái nhập, callback có thể tiếp tục enqueue sau sentinel.
- Slot đang xử lý: `InFlightSlot` đúng 64 byte, `SlotCtx` nằm ở độ lệch 0, cấu trúc phủ của nền tảng có thể trao trực tiếp địa chỉ slot cho kernel.
- Payload mồ côi: payload có kích thước không quá 24 byte và căn chỉnh không quá 8 byte khi hủy được lưu nội tuyến, các payload còn lại được box; cả hai chỉ được giải phóng khi completion đến, destructor vẫn ở trên lõi sở hữu.
- Bảng phân trang: mỗi trang 4KB, chứa 64 khe, `hio_trait::BitDir` nhúng trực tiếp từ bitmap đầu tiên, mỗi lần dùng một `trailing_zeros` để tìm trang trống và khe trống.
- Thu hồi thích ứng: `PagedSlab::reclaim_idle` dùng `hio_trait::EwmaWatermark` để ước tính số khe đang hoạt động, chỉ giải phóng các trang có mặt nạ đã đầy hoàn toàn.
- Chống ABA: khi thu hồi trang, `gen_floor` được đẩy tiến theo quy tắc cuốn vòng; trang mới bắt đầu từ số hiệu đã cập nhật, nên các hoàn thành đến muộn sẽ không trùng khớp với khe được tái sử dụng.
- Bảng khe dày đặc theo thế hệ: `GenSlab<T>` dùng `entry_li` để lưu giá trị một cách dày đặc, các chỉ mục trống được nối thành danh sách liên kết ngay trong chính khe trống; khi tải là `u64`, mỗi khe chỉ chiếm 16 byte; phân tích khóa trong O(1). `iter` / `iter_mut` duyệt có kèm khóa; sau khi số hiệu đạt đỉnh sẽ cuốn vòng về 1, khe luôn có thể tái sử dụng; `reset` / `drain` giữ lại thế hệ tiếp theo riêng biệt cho mỗi chỉ mục, khi xây dựng lại các khóa cũ sẽ mất hiệu lực.
- Bảng khe phẳng: `Slab<T>` dùng chỉ mục `u32` để định vị, giá trị được lưu liên tục, chỉ mục trống được nối vào chính khe trống, khi chèn sẽ tái sử dụng lỗ trống gần nhất; handle không mang số hiệu, được giao cho chủ sở hữu đã có bảo vệ bằng đếm tham chiếu để sử dụng, ở trạng thái ổn định không phát sinh phân bổ.
- Bảng hook yếu: `WeakHookList<T>` nâng cấp các hook yếu lên bộ đệm handle mạnh có thể tái sử dụng, ở trạng thái ổn định không phân bổ trong mỗi vòng; `take_live` / `give_back` cho phép callback thực thi ngoài phạm vi mượn, `has_reclaim` giúp vòng lặp trống xác định xem có cần tiếp tục đánh thức hay không.
- Người bảo vệ khôi phục bộ đệm: `RawGuard` và các loại người bảo vệ có kiểu nằm trong `hio_trait`, tái tạo token khi hủy hoặc khôi phục tường minh; bản thân bảng khe không phụ thuộc vào việc triển khai hợp đồng bộ đệm.
- Hàng đợi công việc trì hoãn: `DeferQueue<O, T>` dùng `RefCell` để lưu các mục chờ thực thi của nhân này, khi handle bị hủy trong lúc vòng lặp đang được mượn, công việc giải phóng sẽ được xếp vào vòng tiếp theo; khi làm rỗng, hàng đợi được lấy ra toàn bộ trước, callback có thể đệ quy thêm mục vào hàng đợi.
- Khóa sẵn sàng: `ReadyKey` nén chỉ mục khe và số hiệu vào một từ 64 bit, `encode` / `decode` là ABI dùng chung với `udata` của epoll, `udata` của kqueue và khóa hoàn thành; `GEN_MAX` và `READY_PER_SEG` cố định giới hạn số hiệu và số khe trên mỗi đoạn.
- Bảng khe tín hiệu: `SignalTable` tái sử dụng khe bằng `ReadyKey` 8 byte, duy trì số đếm arm của nhân theo loại tín hiệu, đồng thời đệm các tín hiệu, lỗi và trình đánh thức cần gửi; khi giải phóng chỉ cần một lần tìm kiếm.
- Nền tảng đa nền tảng: biên dịch với `#![no_std]` + `alloc`, ngoài `hio_trait` không đưa vào bất kỳ khóa, nguyên tử hay kiểu chia sẻ liên nhân nào; chỉ Unix và Windows sử dụng phân bổ nền tảng và cấp phát bộ nhớ ảo, các mục tiêu không có hệ điều hành sẽ chuyển về bộ cấp phát toàn cục.
- Bảng khe đối tượng phân trang theo thế hệ: `PagedGenSlab<T>` dùng `[MaybeUninit<T>; 64]`, bitmap chiếm dụng 64 bit `occ` và bitmap phân cấp `hole` (`BitDir`) để lưu trữ bất kỳ giá trị `T` nào, loại bỏ chi phí phân biệt của `Option<T>`; `reclaim_idle` dùng chung mức nước EWMA với `PagedSlab`, sau tải đột biến sẽ giữ lại trang thay vì liên tục bật tắt ngay lập tức.
- Bố cục tại thời điểm biên dịch: các cấu trúc quan trọng được cố định kích thước byte và căn chỉnh bằng `assert_size!` và `assert_align!`.

## Kiểm soát tính năng

- `std` (mặc định): chỉ chuyển tiếp `hio_trait/std`, hành vi xây dựng của máy chủ không thay đổi.
- Sau khi tắt tính năng mặc định, crate được biên dịch với `#![no_std]` + `alloc`, có thể tái sử dụng trên `target_os = "none"`; việc cấp phát bộ nhớ ảo nền tảng sẽ chuyển về bộ cấp phát toàn cục.

## Bố cục tệp

- `src/lib.rs`: xuất module, mọi kiểu công khai đều được import từ gốc crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` và `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64 byte, key thế hệ và ngữ cảnh payload mồ côi.
- `src/paged.rs`: trang 4KB, bitmap hai cấp và thu hồi cấp trang.
- `src/paged_gen.rs`: bảng khe phân trang theo thế hệ `PagedGenSlab<T>` với 64 khe `[MaybeUninit<T>; 64]` và `SlabKey`.
- `src/gen_slab.rs`: bảng khe dày đặc theo thế hệ `GenSlab<T>`.
- `src/slab.rs`: bảng khe phẳng `Slab<T>` định vị bằng chỉ mục `u32`.
- `src/defer.rs`: hàng đợi công việc trì hoãn của nhân `DeferQueue` và `DeferOwner` xác định chủ sở hữu.
- `src/weak_hook.rs`: bảng hook yếu `WeakHookList` và ngưỡng dung lượng trống `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` và `READY_PER_SEG`.
- `src/signal.rs`: bảng khe đăng ký tín hiệu `SignalTable` và kết quả thăm dò `SignalPoll`.
- `src/waker.rs`: trình đánh thức một khe `WakerSlot`, dùng `Cell<Option<Waker>>` hoàn toàn an toàn để các nút chờ trên ngăn xếp thay thế và lấy lại trình đánh thức ngoài phạm vi mượn.
- `src/weak_hook.rs`: bảng đăng ký hook yếu `WeakHookList<T>`, hỗ trợ cắt bỏ, làm rỗng và thu hồi dung lượng trống.
- `examples/slab_basic.rs`: ví dụ minh họa đầy đủ có thể chạy được.

## Sử dụng và giao diện

```rust
//! Minh họa các thành phần cơ bản của `hio_slab`: chuỗi chờ xâm nhập và khe đang truyền được phân trang.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::Waker,
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  SLOT_PER_PAGE, SlotState,
};

/// Giới hạn trên cho các orphan nhúng có tải vượt quá 24 byte, và dùng `Rc` để khiến chúng không `Send`.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// Người chờ nhúng trực tiếp nút liên kết tại một độ lệch cố định.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// AN TOÀN: Trong toàn bộ vòng đời của `Waiter`, `node` luôn duy trì độ lệch byte đó,
// và mỗi người chờ đã được liên kết đều nằm trong một `Box` cố định, không di chuyển.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Chuỗi xâm nhập: các người chờ cố định được đưa vào từ phía cuối, người bảo vệ làm rỗng theo thứ tự FIFO,
  // khi hủy sẽ tháo sentinel ra khỏi chuỗi.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // AN TOÀN: Các người chờ được đóng hộp vẫn giữ nguyên vị trí cố định trong suốt quá trình làm rỗng,
    // và chỉ được liên kết vào chuỗi này một lần.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // AN TOÀN: Sentinel giữ nguyên vị trí cố định trong suốt thời gian người bảo vệ còn tồn tại, ban đầu chưa được liên kết,
  // và khi người bảo vệ hủy, chuỗi liên kết không bị mượn.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // AN TOÀN: Người chờ đã bị pop ra vẫn được `waiter_li` giữ, vòng đời của nó dài hơn vòng lặp,
    // và giữ cho nó luôn ở vị trí cố định.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Khe đang truyền: khe độc lập minh họa `arm`; bảng khe phân trang cấp phát khóa được bảo vệ theo thế hệ,
  // và thu hồi các trang hoàn toàn trống.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // Future bị loại bỏ giao ra tải lớn hơn bộ đệm nội tuyến. Lỗ đóng gói nó,
  // chỉ giải phóng khi sự kiện hoàn tất của lõi đến nơi.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    let (released, displaced) = slot.abandon(orphan);
    assert!(!released);
    drop(displaced);
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.live_page_cnt() * 4096, 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );
}
```

Xem demo đầy đủ tại [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Giao diện

### Danh sách liên kết xâm nhập

`LinkTarget` chỉ ra độ lệch byte `NODE_OFFSET` của `LinkNode` được nhúng; một khi giá trị đã vào danh sách thì phải giữ địa chỉ cố định, ví dụ minh họa dùng `Box` kết hợp pin để thực hiện.

`IntrusiveList<T>` không sở hữu phần tử, chỉ ghi lại con trỏ nút.

- `new` / `is_empty`: tạo danh sách trống và kiểm tra rỗng.
- `push_back` / `push_front`: đưa vào danh sách ở đuôi hoặc đầu; bên gọi đảm bảo target cố định và chưa được liên kết vào danh sách khác.
- `peek_front`: đọc mục đích đầu chuỗi mà không tháo khỏi chuỗi.
- `pop_front` / `pop_back`: tách khỏi danh sách và trả về target.
- `remove`: tách target được chỉ định trong thời gian hằng số, trả về `false` nếu chưa được đưa vào danh sách.
- `detach_all`: lấy toàn bộ danh sách trong thời gian hằng số, danh sách gốc được làm trống.

`DrainGuard::new` gắn sentinel vào cuối danh sách, `pop_next` lần lượt trả về các phần tử trước sentinel; khi guard bị hủy thì tháo sentinel. Trong thời gian xả, callback chỉ có thể `push_back` hoặc `remove`; phần tử mới rơi vào sau sentinel nên không kéo dài lượt này.

### Slot đang xử lý

`SlotState` gồm `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` và `OrphanNotif`.

`InFlightSlot` cố định 64 byte, trạng thái và cờ orphan được nén chung trong một byte.

- `new`: tạo slot rảnh với thế hệ được chỉ định.
- `arm`: đưa slot từ rảnh sang `Submitted`, ghi lại loại thao tác và cờ phụ.
- `register_waker` / `complete` / `complete_notif`: đăng ký waker, áp dụng hoàn tất; thao tác hai giai đoạn trước tiên chuyển vào `PendingNotif`, giai đoạn thứ hai hoàn tất rồi mới wake.
- `take_result`: sau khi hoàn tất, lấy ra mã kết quả và cờ hoàn tất.
- `abandon`: khi tác vụ bị loại bỏ thì chuyển giao tải; tải có kích thước không vượt 24 byte và căn chỉnh không vượt 8 byte được lưu nội tuyến, phần còn lại đóng gói, chỉ hủy khi sự kiện hoàn tất đến nơi. Trả về `(có thể giải phóng ngay, trình đánh thức tạm giữ)`, trình đánh thức được trả về cho bên gọi để hủy ngoài phạm vi mượn.
- `abandon_keep_ctx`: khi lõi vẫn giữ cấu trúc phủ ngữ cảnh thì chỉ đổi trạng thái, không ghi tải; cũng trả về `(có thể giải phóng ngay, trình đánh thức tạm giữ)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: đọc trạng thái, cờ và thế hệ.
- `ctx_raw_ptr` / `raw_ctx_ptr`: lấy địa chỉ thô của ngữ cảnh; `gen_raw` đọc mã thế hệ mà không tạo tham chiếu.

`SlotCtx` là union 32 byte, offset 0 trùng với địa chỉ lỗ. Ghi tải, hủy và view phủ nền tảng đều được `InFlightSlot` thực hiện bên trong.

- `is_inline`: xác định tải có thể lưu nội tuyến hay không.

`SlotKey` gồm `idx` và `r#gen`; `encode` / `decode` chuyển đổi giữa word 64 bit và key. `CompleteAction` là `None`, `Wake` và `ReleaseSlot`.

### Bảng phân trang

`PagedSlab` quản lý 64 slot đang xử lý theo trang 4KB; `SLOT_PER_PAGE` là số slot mỗi trang; `Page` là kiểu bố cục trang, được assert tại thời điểm biên dịch là 4096 byte và căn chỉnh 4096.

- `new` / `with_min_keep_page`: tạo bảng và đặt số trang tối thiểu cần giữ lại.
- `alloc` / `free` / `free_take_waker`: phân bổ lỗ đã nạp và trả về khóa, hoặc giải phóng theo khóa; đường dẫn hủy dùng `free_take_waker` lấy lại trình đánh thức tạm giữ, hủy ngoài phạm vi mượn. Sau khi giải phóng, mã thế hệ trôi vòng, vị trí lỗ luôn quay về bản đồ bit trống.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: lấy con trỏ thô, view chia sẻ hoặc view độc quyền theo key; key hết hạn trả về `None`.
- `reclaim_idle`: nhận đồng hồ nanosecond đơn điệu, giải phóng các trang trống hoàn toàn theo mục tiêu EWMA và trả về số trang.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: số lỗ đang sống, số trang đang sống và điểm khởi đầu mã thế hệ của trang mới.

### Bảng lỗ đối tượng thế hệ phân trang

`PagedGenSlab<T>` dùng `[MaybeUninit<T>; 64]` kết hợp bản đồ bit `occ`, vệ binh hủy `Page::drop` và bản đồ bit phân cấp `hole` (`BitDir`) để quản lý bất kỳ đối tượng `T` nào, và tự động giải phóng trang rỗng hoàn toàn theo thu hồi cấp trang.

- `new`: tạo bảng trống.
- `insert` / `try_insert_with`: phân bổ lỗ và tạo khóa bảo vệ thế hệ `SlabKey`; cái sau hỗ trợ liên kết tài nguyên bên ngoài theo khóa dự đặt trong khi xây dựng và con lốc không rò rỉ khi thất bại.
- `remove` / `get` / `get_mut`: sau khi kiểm tra thế hệ theo khóa thì dời ra hoặc mượn giá trị, khóa thế hệ cũ trả về `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: giải phóng trang rỗng hoàn toàn vượt nhu cầu mượt theo mực nước EWMA, đẩy tiến `gen_floor` theo quy tắc vòng để chống ABA, cái sau thêm thông báo chỉ số trang đã hoàn trả cho bên gọi.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: duyệt giá trị sống, truy vấn quy mô và số trang nền.

### Bảng lỗ đặc thế hệ

`GenSlab<T>` lưu giá trị đặc theo chỉ số, chỉ mục trống xâu vào chính lỗ trống, tra cứu chỉ thực hiện một lần kiểm tra cận trên mã thế hệ và một lần so sánh trạng thái.

- `new` / `with_gen` / `with_gen_max`: tạo bảng, có thể đặt cận dưới thế hệ hoặc cận trên vòng của lỗ mới; cận dưới hoặc cận trên không nằm trong `1..=GEN_MAX`, cận dưới cao hơn cận trên thì panic tại điểm gọi, gọi hằng số báo lỗi thời điểm biên dịch.
- `insert` / `remove`: chèn và trả về giá trị cùng khóa, hoặc lấy lại giá trị theo khóa; khi mã thế hệ của khóa không khớp thì `remove` trả về `None`.
- `get` / `get_mut` / `contains`: phân giải theo khóa đến giá trị sống; khóa hết hạn và chỉ số ngoài bảng đều trả về `None`.
- `iter` / `iter_mut`: duyệt giá trị sống kèm khóa.
- `len` / `is_empty` / `slot_cnt`: số giá trị sống, kiểm tra rỗng và số lỗ đã phân bổ.
- `reset` / `drain`: xóa sạch và giải phóng mảng lỗ, đồng thời ghi nhận thế hệ tiếp theo độc lập cho mỗi chỉ số (lấy theo chỉ số, phần đuôi chưa tái tạo giữ lại đến khi chỉ số đó được tái tạo), khóa vẫn hợp lệ trước khi đặt lại sẽ hết hạn khi chỉ số tương ứng được tái tạo lần đầu.

Mã thế hệ đạt `GEN_MAX` rồi vòng về 1, vị trí lỗ luôn có thể tái sử dụng, không rò rỉ do thế hệ cạn kiệt.

### Bảng lỗ phẳng

`Slab<T>` lưu giá trị đặc theo chỉ số `u32`, chỉ mục trống xâu vào chính lỗ trống; tay cầm không mang mã thế hệ, do bộ đếm tham chiếu của chính chủ sở hữu đảm bảo an toàn tái sử dụng.

- `new`: tạo bảng trống.
- `insert` / `remove`: liên kết giá trị và trả về chỉ số, hoặc lấy lại giá trị theo chỉ số; chỉ số hết hạn trả về `None`.
- `get` / `get_mut`: phân giải theo chỉ số đến giá trị sống.
- `clear`: giải phóng toàn bộ giá trị và trả các lỗ về bảng trống.
- `len` / `is_empty` / `slot_cnt`: số giá trị sống, kiểm tra rỗng và số lỗ đã phân bổ.

### Hàng đợi công việc trì hoãn

`DeferOwner` xác định chủ sở hữu của mục trong hàng đợi: `Weak<T>` hết hạn khi bộ đếm mạnh về không, `Rc<T>` luôn sống, `()` nghĩa là không phân biệt chủ sở hữu; `is_alive` / `same_owner` dùng cho cắt bỏ và xả cạn.

`DeferQueue<O, T>` lưu `(chủ sở hữu, mục)`, dùng `Cell<bool>` phản ánh trạng thái không rỗng, kiểm tra rỗng không mượn hàng đợi.

- `new`: tạo hàng đợi trống không phân bổ bộ nhớ.
- `push`: thêm một mục cho chủ sở hữu chỉ định.
- `is_empty` / `len`: hàng đợi có rỗng hay không và số mục thực.
- `retain_other`: loại bỏ mục của chủ sở hữu chỉ định, giữ lại mục của các vòng lặp khác trên cùng luồng, dùng khi vòng lặp đóng.
- `drain_with`: lấy ra toàn bộ hàng đợi, thực thi callback cho từng mục của chủ sở hữu còn sống; trong callback có thể `push` thêm, mục mới giữ đến vòng sau.
- `take_all`: lấy đi toàn bộ mục (kể cả mục mà chủ sở hữu đã hết hạn).

### Bảng hook yếu

`WeakHookList<T: ?Sized>` đăng ký hook bằng `Weak`, hỗ trợ `Weak<dyn Trait>`, không kéo dài tuổi thọ của chủ sở hữu; vùng đệm tay cầm mạnh tái sử dụng xuyên vòng, chỉ giải phóng khi danh sách rỗng và sức chứa vượt `IDLE_CAP` (8).

- `new`: tạo bảng trống không phân bổ bộ nhớ.
- `register` / `register_rc`: lần lượt đăng ký từ `Weak<T>` hoặc `&Rc<T>`.
- `is_empty` / `len`: số lượng đã đăng ký, bao gồm cả mục đã hết hạn.
- `take_live` / `give_back`: Nâng cấp hook đang hoạt động vào vùng đệm tạm, và trả lại sau khi kết thúc mượn; callback có thể tái nhập vòng lặp một cách an toàn giữa hai bước này.
- `drain_with`: Hoàn tất việc nâng cấp, thực thi và trả lại bên trong; không được tái nhập trong suốt thời gian callback.
- `has_reclaim` (yêu cầu `T: ReclaimHook`): Bất kỳ hook đang hoạt động nào vẫn giữ bộ nhớ có thể thu hồi, để vòng lặp rảnh rỗi quyết định có tiếp tục sắp xếp thu hồi hay không.
- `has_idle_capacity` / `reclaim_idle`: Báo cáo và giải phóng vùng đệm dư thừa theo `IDLE_CAP`; `has_idle_capacity_with` và `reclaim_idle_with` chấp nhận ngưỡng tùy chỉnh.
- `clear`: Loại bỏ tất cả hook và vùng đệm.

### Khóa sẵn sàng

`ReadyKey` bao gồm `idx` và `r#gen`; `encode` / `decode` chuyển đổi giữa từ 64 bit và khóa, là ABI dùng chung cho `udata` của epoll, `udata` của kqueue và khóa hoàn tất.

- `new`: Đóng gói chỉ số khe và mã hiệu.
- `encode` / `decode`: Chuyển đổi giữa `u64` và khóa, mã hiệu đặt ở 32 bit cao.
- `GEN_MAX`: Giới hạn trên của mã hiệu (2³¹ − 1); khi đạt đến sẽ quay về 1 để tiếp tục giao, khe không bị loại bỏ.
- `READY_PER_SEG`: Mỗi đoạn 64 khe sẵn sàng, dùng khi backend tự phân bổ mảng khe.

`SignalTable` lưu giữ các khe đăng ký tín hiệu; `open` / `release` / `poll_next` / `clear_waker` đều sử dụng `ReadyKey` 8 byte; `release` thực hiện kiểm tra và giải phóng trong một lần tra cứu; `poll_next` trước tiên giao tín hiệu đã lưu trong bộ đệm, sau đó giao lỗi, cuối cùng đăng ký trình đánh thức và trả về `Pending`.

## Chi tiết đánh giá hiệu năng

${ ./bench/detail.md }
