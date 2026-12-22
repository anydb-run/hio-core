# hio_queue

Thành phần hàng đợi không khóa và bộ nhớ chia sẻ liên tiến trình của runtime hio. Nó cung cấp vòng có giới hạn, giao tiếp dung lượng 1, hàng đợi phân đoạn không giới hạn, cùng vòng và slab phân trang trên bản đồ bộ nhớ chia sẻ. Phía đánh thức cung cấp cờ ba trạng thái, hồi giảm nhận thức topo, chờ địa chỉ trong tiến trình, cùng trình điều khiển futex và wait-on-address liên tiến trình.

Chính bản thân hàng đợi chỉ dùng thao tác nguyên tử; dừng và đánh thức đi qua hệ thống gọi của nền tảng, trên các hệ thống không có nguyên thủy chờ địa chỉ thì lùi về bảng bucket biến điều kiện trong tiến trình. Các vòng, đơn slot và hàng đợi phân đoạn trong tiến trình đều hội tụ về giao diện `RawQueue`, bộ chọn và logic chờ không cần phân biệt loại hàng đợi cụ thể.

## Đánh giá hiệu năng

${ ./bench.md }

## Đặc điểm cốt lõi

- Cách ly cache line: `CachePad` căn theo cache line của kiến trúc đích (x86_64, aarch64, arm64ec, powerpc64 là 128 byte), con trỏ nhà sản xuất và người tiêu dùng nằm ở các dòng khác nhau, tránh giả chung (false sharing).
- Vòng có giới hạn: mảng slot của `SpscRing`, `MpscRing`, `MpmcRing` được bố trí theo dung lượng logic, số vé bỏ qua các vị trí cuối chưa dùng đến mỗi vòng, nhà sản xuất trên đường dẫn nhanh không đọc con trỏ người tiêu dùng. `SpscRing` và `LazySpscRing` hỗ trợ đẩy và rút hàng loạt, `MpscRing` hỗ trợ rút hàng loạt; `LazySpscRing` không phân bổ bộ nhớ slot trước lần ghi đầu tiên.
- Giao tiếp đơn slot: `OneSpsc` sử dụng một slot và từ trạng thái nguyên tử, `OneMpsc`, `OneMpmc` sử dụng hai slot và số vé; dung lượng logic cố định là 1, lưu trữ inline, không phân bổ bộ nhớ heap.
- Hàng đợi phân đoạn: dung lượng của `SpscSeg`, `MpscSeg`, `MpmcSeg` không giới hạn, tin nhắn được tổ chức theo khối, khối đã đọc xong vào hồ dự phòng, ở trạng thái ổn định không lặp lại gọi trình phân bổ.

  Mỗi slot trong khối mang trạng thái `WRITE`, `READ`, `DESTROY`, người đọc cuối cùng thu hồi cả khối.

  Nhà sản xuất dùng CAS để nhận số vé; nhà sản xuất nhận được slot khả dụng cuối cùng trong khối sẽ gắn khối kế tiếp trước khi ghi giá trị, do đó người tiêu dùng khi tìm khối kế tiếp sẽ không nhảy qua khối đã bị thu hồi.

  Người tiêu dùng của `MpscSeg` chỉ đọc các slot đã phát hành; người tiêu dùng của `MpmcSeg` trước tiên nhận số vé, sau đó chờ nhà sản xuất tương ứng ghi giá trị vào.

  MPMC không giới hạn còn có `MpmcShardSeg` chia làn theo luồng nhà sản xuất: mỗi làn là một hàng đợi phân đoạn độc lập, mỗi làn giữ nguyên bộ giao thức thu hồi đầy đủ, nhà sản xuất và người tiêu dùng không còn tranh giành cùng một hàng số vé, người tiêu dùng theo bitmap `used` chỉ quét các làn đã dùng.

  Các làn được gắn theo nhu cầu, mỗi làn chỉ đệm một số ít khối dự phòng; làn chưa dùng không phân bổ khối tin nhắn.
- Cờ đánh thức: `AwakeFlag` duy trì ba trạng thái `IDLE`, `NOTIFIED`, `AWAKE`; `mark_notified` trả về ngay khi đối tượng đã thức, khi phát hiện lần đánh thức của bên khác vẫn chưa chốt thì chờ nhận hoàn tất trước, nếu thu hồi thì nhận lại và phát hệ thống gọi, `reset_to_idle` trả về lần đánh thức đang cạnh tranh với việc chìm vào giấc ngủ, tránh thất lạc tín hiệu đánh thức.
- Cổng ngủ thống nhất: `SleepGate` gom trạng thái cổng, đệm cache line và cặp `light_barrier` / `heavy_barrier` vào một nơi, dùng chung cho bộ chọn, lõi runtime và vòng UI. Trạng thái gồm `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: sau khi nhận thì dừng ở `PENDING`, đánh thức thành công mới đặt `SIGNALED`, thất bại thì lùi về `ARMED`, do đó phía thấy nhận chưa chốt sẽ đợi nó hoàn tất, chứ không coi đánh thức chưa đến nơi là đã thông báo. `AwakeFlag` rút bit `NOTIFIED` khi đánh thức thất bại, lần thử lại mới không bị chặn bởi đánh dấu trước đó của chính mình.
- Giao tiếp một lần: `oneshot` dùng một lần `fetch_or` để phát hành giá trị và đánh thức, bên nhận chỉ đọc một lần là lấy được; waker bất đồng bộ lưu inline, lặp lại polling không lặp lại clone, hỗ trợ polling bất đồng bộ, nhận không chặn, hủy bên nhận và đóng dựa trên drop.
- Hồi giảm và dừng: `Backoff` và `BackoffCfg` tiến theo hai mức ngân sách là spin, yield, giá trị mặc định chọn theo kiến trúc và số CPU khả dụng, `set_cfg` có thể ghi đè cấu hình toàn cục. Module `park` cung cấp `wait`, `wait_timeout`, `wake_one`, `wake_all` trong tiến trình, cùng `Doorbell` với rào chắn bất đối xứng ghép cặp.
- Giao diện hàng đợi thô: `RawQueue` thống nhất đẩy, rút, tra cứu độ dài và dung lượng; `RawSelectQueue` dùng `try_select` lấy token, `read_token` di chuyển phần tử, triển khai MPMC chiếm slot ở giai đoạn select.
- Vân tay bố cục phần đầu bộ nhớ chia sẻ được tính bằng FNV-1a nội bộ, vòng và slab chia sẻ không dùng thư viện băm; `ihash` chỉ dùng cho bộ đệm bảng chờ semaphore đặt tên trên Windows.
- Chờ liên tiến trình: `OsSharedPark` triển khai `SharedPark` của [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs), macOS dùng `os_sync_wait_on_address`, Linux dùng `FUTEX_WAIT_BITSET` với thời hạn đồng hồ đơn điệu. `ShmParkTable` và `ShmParkCtx` đặt bảng đếm chờ vào bản đồ chia sẻ, và quy đổi offset theo địa chỉ gốc của bản đồ.
- Vòng và slab bộ nhớ chia sẻ: `ShmSpscRing`, `ShmMpscRing` biểu diễn con trỏ nội bộ là offset byte so với địa chỉ gốc bản đồ, có thể gắn trên các địa chỉ ảo khác nhau của các tiến trình khác nhau; `ShmPagedSlab` dùng trang cố định, bitmap và seqlock theo thế hệ để cung cấp đọc ảnh chụp (snapshot).

## Điều khiển tính năng

- `default`: bật đồng thời `std` và `shm`.
- `std`: kéo theo bật `hio_trait/std`, `thiserror?/std`, `libc` và `ihash` (chỉ cho mục tiêu Windows). Thêm chờ địa chỉ trong tiến trình và cửa chuông (`park`, `Doorbell`, `OsSharedPark`), giao tiếp một lần `oneshot`, chuyển đổi `ShmError` sang `std::io::Error`, cùng dò cấu hình hồi giảm theo số CPU; bảng chờ semaphore đặt tên trên Windows dùng `ihash`.
- `shm`: đưa vào `thiserror`. Thêm mới `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` cùng `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: kèm theo bật `std`. Thêm bộ đếm backoff thread-local và bộ đếm đọc inflight (`spin_stat::Stats`, `take` cùng `record_*`), để công cụ đo gán nguyên nhân chờ về đúng thread; bộ đếm selector nằm ở `hio_chan::spin_stat`. Tắt mặc định, khi bật mỗi bước backoff thêm vài lệnh.

Khi tắt `std` (`--no-default-features`), cả gói biên bằng `#![no_std]` + `alloc`: ring trong tiến trình, hàng đợi đơn slot, hàng đợi phân đoạn, `Backoff`, `AwakeFlag` cùng `ShmParkTable`/`ShmParkCtx` vẫn dùng được; pha yield của backoff suy thoái thành `core::hint::spin_loop()`, hàng rào dùng fence phần cứng thuần; `park`, `Doorbell`, `OsSharedPark` cùng chuyển đổi `std::io::Error` bị loại. Tắt thêm `shm` còn loại ring bộ nhớ chia sẻ, slab bộ nhớ chia sẻ, `ShmError` cùng phụ thuộc `thiserror`, lúc đó cây phụ thuộc không chứa `std`, `libc` hay `windows-sys`.

## Bố cục tệp

Chỉ các module được tham chiếu bằng đường dẫn từ bên ngoài giữ `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); các module còn lại là riêng tư, mục công khai được xuất phẳng từ gốc crate.

- `src/lib.rs`: khai báo module, điều khiển tính năng và xuất công khai.
- `src/raw.rs`: trait `RawQueue` và `RawSelectQueue`.
- `src/pad.rs`: bao đệm căn chỉnh cache line `CachePad`.
- `src/lap.rs`: phép toán số phiếu và ánh xạ slot cho ring hữu hạn.
- `src/heap.rs`: gom batch thu hồi heap dưới glibc, tránh mỗi lần giải phóng kích hoạt một `malloc_trim`.
- `src/shm_util.rs`: công cụ hỗ trợ căn chỉnh, tính toán bố cục và kiểm tra ranh giới cho vùng chia sẻ.
- `src/spsc_ring.rs`: ring SPSC hữu hạn và biến thể phân bổ lười.
- `src/mpsc_ring.rs`: ring MPSC hữu hạn.
- `src/mpmc_ring.rs`: ring MPMC hữu hạn.
- `src/turn_ring.rs`: ring phiếu dùng chung giữa `MpscRing` và `MpmcRing`, loại nội bộ, không xuất ra bên ngoài.
- `src/seg_spare.rs`: pool khối dự phòng `SparePool` và giao thức khối `SpareBlock` cho hàng đợi phân đoạn, loại nội bộ.
- `src/one.rs`: hàng đợi SPSC, MPSC, MPMC dung lượng 1.
- `src/seg_spsc.rs`: hàng đợi SPSC phân đoạn vô hạn.
- `src/seg_mpsc.rs`: hàng đợi MPSC phân đoạn vô hạn, một chuỗi phiếu duy nhất, FIFO toàn cục xuyên các producer.
- `src/seg_shard.rs`: cơ chế lane dùng chung cho hàng đợi MPSC và MPMC chia shard: cache lane thread, bảng cài đặt lười, cạnh tranh cài đặt lần đầu, thu hồi khối dự phòng, quét bitmap và tháo dỡ (tính năng `std`).
- `src/seg_mpsc_shard.rs`: biến thể MPSC vô hạn chia shard theo thread producer, mỗi lane một `MpscSeg` độc lập, FIFO trong cùng thread, không theo thứ tự xuyên thread (tính năng `std`).
- `src/seg_mpmc.rs`: hàng đợi MPMC phân đoạn vô hạn, một chuỗi phiếu duy nhất, FIFO toàn cục xuyên các producer.
- `src/seg_mpmc_shard.rs`: biến thể MPMC vô hạn chia shard theo thread producer, mỗi lane một `MpmcSeg` độc lập, consumer quét toàn bộ lane; FIFO trong cùng thread, không theo thứ tự xuyên thread (tính năng `std`).
- `src/awake.rs`: cờ đánh thức ba trạng thái.
- `src/sleep_gate.rs`: cổng ngủ `SleepGate`, bao gồm trạng thái đang nhận việc trong luồng `PENDING`.
- `src/oneshot.rs`: giao nhận giá trị đơn một lần `OneshotTx`, `OneshotRx` và `oneshot` (tính năng `std`).
- `src/backoff.rs`: backoff quay và yield.
- `src/park.rs`: chờ địa chỉ trong tiến trình, đánh thức và cổng doorbell (tính năng `std`).
- `src/barrier.rs`: hàng rào bộ nhớ tại ranh giới đánh thức, chia bốn nhóm.
  - Ghép không đối xứng: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Linux đăng ký `membarrier` Expedited nên đường nóng không có fence phần cứng; Windows dùng `compiler_fence` kèm đường lạnh `FlushProcessWriteBuffers`; `light_barrier_free` báo nửa nhẹ cục bộ có miễn fence phần cứng hay không, để người gọi chọn một trong hai giao thức.
  - SC đối xứng: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Công cụ hỗ trợ dò sau RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Fence parking: `park_fence`.
- `src/park_shared.rs`: driver `SharedPark` xuyên tiến trình (tính năng `std`) và bảng chờ chia sẻ dùng được không cần `std`.
- `src/shm_ring.rs`: ring SPSC và MPSC bộ nhớ chia sẻ (tính năng `shm`).
- `src/shm_slab.rs`: slab phân trang bộ nhớ chia sẻ (tính năng `shm`).
- `src/spin_stat.rs`: bộ đếm backoff thread-local và đọc inflight (tính năng `spin-stats`).
- `src/error.rs`: `ShmError` (tính năng `shm`).

## Sử dụng và giao diện

Các hàng đợi vòng, đơn slot và phân đoạn trong tiến trình đều triển khai `hio_queue::RawQueue`. Phương thức đẩy và lấy ở đầu cuối đều là `unsafe`: bên gọi phải đảm bảo mỗi hàng đợi chỉ có số lượng nhà sản xuất và người tiêu dùng được cho phép, SPSC một nhà sản xuất một người tiêu dùng, MPSC nhiều nhà sản xuất một người tiêu dùng, MPMC tùy ý. `len`, `cap`, `is_empty` và `is_full` là con trỏ chỉ đọc, có thể chia sẻ an toàn. `MultiProducer` và `MultiConsumer` đánh dấu hàng đợi cho phép nhiều nhà sản xuất hoặc người tiêu dùng, kênh cấp cao dựa vào đó để hạn chế nhân bản tay nắm đầu cuối. `LazySpscRing` chỉ triển khai `RawQueue`; các hàng đợi vòng có giới hạn, đơn slot và phân đoạn còn lại đồng thời triển khai `RawSelectQueue`, phục vụ bộ chọn thực hiện lấy dữ liệu hai giai đoạn.

### Vòng có giới hạn

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Ví dụ này là nhà sản xuất và người tiêu dùng duy nhất.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Phiên bản đầy đủ có thể chạy được xem tại `examples/queue_basic.rs` (đồng thời minh họa giao tiếp đơn slot và hàng đợi phân đoạn).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` tạo hàng đợi có dung lượng logic là `cap`.

`SpscRing` và `LazySpscRing` cung cấp `unsafe push_batch` và `unsafe pop_batch`, `MpscRing` cung cấp `unsafe pop_batch` (bên gọi phải là người tiêu dùng duy nhất). `unsafe pop_batch_mapped` của SPSC vẫn tăng con trỏ người tiêu dùng khi closure ánh xạ panic, slot đã lấy ra sẽ không được đọc lại; closure ánh xạ không được gọi ngược cùng một vòng. `LazySpscRing` không phân bổ mảng slot trước lần ghi đầu tiên, `is_allocated` báo cáo trạng thái này.

`MpscRing` và `MpmcRing` dùng chung vòng số vé nội bộ `TurnRing`, định vị slot theo số vé, dùng dấu đóng slot `Release` để công bố phần tử và phối hợp rào chắn bất đối xứng (rào chắn nhẹ phía nhà sản xuất, rào chắn nặng phía chờ), ghép nối với dò hàng đợi rỗng của bộ chọn; phía tiêu dùng của `MpscRing` chỉ ghi từ đệm của mình, không thực hiện CAS.

### Giao tiếp đơn slot và hàng đợi phân đoạn

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Ví dụ này là nhà sản xuất và người tiêu dùng duy nhất.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` không nhận dung lượng, dung lượng logic cố định là 1, trạng thái và slot được nhúng trực tiếp trong struct.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` tạo hàng đợi không giới hạn. `push` không trả về thất bại, nhưng là `unsafe`, bên gọi phải là nhà sản xuất duy nhất; `try_pop` cũng yêu cầu người tiêu dùng duy nhất. `trim_spare` giải phóng khối trong pool dự phòng và trả về số lượng.

### Đánh thức, lui lại và đỗ

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Bên gửi: trả về true khi đích đã tỉnh, không cần gọi hệ thống; nếu đánh thức đang trên đường chưa xác định thì tự khởi tạo gọi hệ thống
let already_awake = flag.mark_notified();
// Vòng lặp đích: công bố IDLE, trả về có tồn tại đánh thức cạnh tranh hay không
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Phiên bản đầy đủ có thể chạy được xem tại `examples/wake_backoff.rs`.

`new` của `AwakeFlag` trả về trạng thái `AWAKE`; `set_awake` xóa thông báo chờ, `reset_to_idle` công bố `IDLE` trước khi vào giấc. `mark_notified` ghi nhận đánh thức và báo cáo lần này có cần gọi hệ thống không: đích tỉnh táo thì trả về đúng; chỉ có bit `NOTIFIED` nghĩa là gọi của bên gửi khác vẫn đang trên đường, trước tiên thực hiện vòng lặp hữu hạn kèm nhường để chờ nó xác định, nếu đích chuyển sang `AWAKE` thì coi là đã giao, nếu nhận quyền bị rút lại thì nhận quyền lại và trả về sai, do bên gọi khởi tạo gọi hệ thống.

`BackoffCfg::new(spin_limit, yield_limit)` chỉ định ngân sách; `Backoff::new` sử dụng cấu hình toàn cục hiện tại, `with_cfg` sử dụng cấu hình tường minh, `with_profile` nhận độ sâu spin và yield suy ra từ `HardwareProfile`, `for_selector_wait` dùng cho chờ chặn của bộ chọn. `spin`, `snooze`, `yield_now` đẩy tiến trình chuỗi, `is_done` báo cáo ngân sách cạn, `reset` bắt đầu lại. `set_cfg` ghi đè cấu hình cấp tiến trình, `active_cfg` trả về cấu hình đang hiệu lực.

Mô-đun `hio_queue::park` có `wait`, `wait_timeout`, `wake_one`, `wake_all` thao tác trên `AtomicU32`. `Doorbell` cung cấp `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` và `park_until`.

### Giao diện hàng đợi thô

`RawQueue` định nghĩa `Item` và `IS_BOUNDED`, và cung cấp các phương thức sau:

- `unsafe try_push_ptr`: di chuyển một phần tử từ con trỏ, thành công thì quyền sở hữu chuyển cho hàng đợi.
- `unsafe try_push`, `unsafe try_push_one`: đẩy theo giá trị, thất bại thì trả về giá trị gốc; bên gọi phải là nhà sản xuất được phép của hàng đợi đó. `try_push_one` chỉ dò một lần: vòng đầy thì thất bại ngay, không chạy spin khoan dung vòng đầy phía gửi đồng bộ, để gửi bất đồng bộ và `try_send` tự quản lý ngân sách thử lại.
- `unsafe try_pop`, `unsafe try_pop_final`: lấy phần tử ra; bên gọi phải là người tiêu dùng được phép của hàng đợi đó, cái sau phục vụ con đường chờ và chọn xem lại.
- `len`, `cap`, `is_empty`, `is_full`: truy vấn độ dài và dung lượng, `cap` của hàng đợi không giới hạn trả về `None`.

`RawSelectQueue` thêm `Token` và `CLAIM_ON_SELECT`, và cung cấp:

- `unsafe try_select`: thử chọn phần tử đọc được tiếp theo và trả về token; khi `CLAIM_ON_SELECT` là true thì đồng thời chiếm slot.
- `unsafe read_token`: lấy phần tử ra theo token.
- `unsafe drop_token`: bỏ token chiếm chỗ chưa được đọc; phải gọi khi `CLAIM_ON_SELECT` là true.

`MpmcRing`, `OneMpmc`, `MpmcSeg` và `MpmcShardSeg` có `CLAIM_ON_SELECT` là true, các triển khai còn lại là false.

`CachePad<T>` căn chỉnh giá trị theo dòng cache, xây dựng bằng `CachePad::new`, trường công khai trực tiếp mang giá trị bên trong.

### Đợi liên tiến trình

`OsSharedPark` triển khai `wait_u32`, `wake_one` và `wake_all` của `hio_trait::SharedPark`. macOS phân giải `os_sync_wait_on_address` qua `dlsym`, Linux dùng `FUTEX_WAIT_BITSET` và thời hạn theo đồng hồ đơn điệu, Miri dùng bảng nội tiến trình; các hệ thống khác trả về `Unsupported`. Bảng nội tiến trình phân bucket theo băm địa chỉ, `wake_one` đánh thức toàn bộ bucket, các bên chờ khác trong bucket kiểm tra lại giá trị của mình rồi dừng lại, địa chỉ xung đột sẽ không mất tín hiệu đánh thức.

`ShmParkTable<BUCKET>` là bảng đếm chờ nằm ở đầu vùng chia sẻ, chứa `magic`, `region_hash` và `wait_cnt_li`, `init_in_place(region_hash)` hoàn tất khởi tạo. Mỗi từ của bucket đặt epoch luân phiên ở 16 bit cao, số lượng chờ của epoch hiện tại ở 16 bit thấp. Việc đợi liên tiến trình trên Windows luân phiên 16 semaphore có tên theo `epoch & 15`, các địa chỉ khác nhau trong cùng một bucket không đánh thức trộm lẫn nhau.

`ShmParkCtx::new(table, base_addr)` liên kết bảng chờ với địa chỉ cơ sở ánh xạ của tiến trình hiện tại, `rel_offset` đổi địa chỉ nguyên tử thành độ lệch trong vùng ánh xạ. Dưới Windows, ngữ cảnh này giữ các handle semaphore có tên đã mở cho việc đợi liên tiến trình, gọi `CloseHandle` thống nhất khi ngữ cảnh bị hủy, không còn bộ đệm vĩnh viễn ở cấp tiến trình.

### Vòng lặp bộ nhớ chia sẻ và cấu trúc phân trang

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

Xem phiên bản đầy đủ có thể chạy được tại `examples/shm_ring.rs`.

Địa chỉ cơ sở vùng chia sẻ của `ShmSpscRing` và `ShmMpscRing` được căn chỉnh ít nhất 128 byte, `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` lần lượt nằm ở độ lệch 0, 128, 256. Kiểu phần tử của hai vòng lặp yêu cầu `Copy`; `ShmPagedSlab` yêu cầu `ShmPlain`, tức kiểu `Copy` không có padding, không có con trỏ và mọi mẫu bit đều hợp lệ, các kiểu vô hướng và mảng đã được triển khai. `usize` và `isize` được dùng với cùng độ rộng từ theo cả hai phía, khi chia sẻ giữa các kiến trúc khác nhau phải chuyển sang kiểu có độ rộng cố định.

Struct tùy chỉnh `#[repr(C)]` có thể tự triển khai khi các trường không có padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Các trường được sắp xếp liền kề không có padding, mọi mẫu bit của số nguyên đều hợp lệ.
unsafe impl ShmPlain for Row {}
```

Xây dựng và đính kèm:

- `required_byte_len(cap)` trả về số byte chính xác.
- `init_in_slice` khởi tạo trong một slice có thể ghi.
- `unsafe init_raw` khởi tạo trên con trỏ ánh xạ thô.
- `unsafe attach_raw` và `unsafe attach_shm` đính kèm trên vùng ánh xạ đã khởi tạo; `attach_shm` nhận `hio_trait::ShmRegion`.

`ShmSpscRing` cung cấp `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` cung cấp `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

Vòng lặp SPSC tách biệt trạng thái nhà sản xuất và người tiêu dùng, phù hợp để mỗi tiến trình công việc theo PID dùng một vòng lặp. Vòng lặp MPSC giả định các nhà sản xuất tin cậy lẫn nhau: khi nhà sản xuất sập sau khi nhận `tail` nhưng trước khi công bố `slot.turn`, người tiêu dùng sẽ kẹt ở slot chưa hoàn thành đó.

`ShmPagedSlab<T: ShmPlain>` cấp phát slot trong vùng ánh xạ trước cố định, cung cấp `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` và `for_each_live`.

Khi closure của `update` panic, slot được khôi phục về trạng thái `TAG_LIVE` trước khi cập nhật, payload không bị ghi đè, handle cũ vẫn có hiệu lực. Các slot đã cấp phát sẽ sửa lại các bit trong bitmap bị xóa nhầm bởi lệnh `free` đến muộn.

Nếu bên ghi sập giữa chừng khi gọi `alloc` hoặc `update`, slot đó sẽ vĩnh viễn ở trạng thái đang ghi: `free`, `update` và `try_read_snapshot` đều thất bại với nó, slot này cũng không được cấp phát lại. Ranh giới sập ở phía vòng lặp được ghi trong tài liệu mô-đun của `src/shm_ring.rs`, phía slab chính là mục này.

Trạng thái slot được đánh dấu bằng `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED`, khi thế hệ đạt `SHM_GEN_MAX` sẽ nghỉ hưu vĩnh viễn. `ShmHandle` đóng gói số trang, số slot và thế hệ, cung cấp `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` và `from_u64`.

`ShmError` bao gồm `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` và `SlabFull`. `ShmSlabHdr` là cấu trúc đầu slab được xuất ra; cấu trúc slot không được xuất ra bên ngoài.

## Chi tiết đánh giá hiệu năng

${ ./bench/detail.md }
