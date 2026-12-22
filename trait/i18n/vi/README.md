[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Tầng hợp đồng thuần của runtime hio, bao gồm chuyển giao vùng đệm, scatter-gather, xử lý dữ liệu theo lô, topology phần cứng, đánh thức xuyên lõi, cùng giao diện driver nền tảng, giao thức và tệp.

Trong giai đoạn syscall dạng completion đang thực hiện, vùng đệm vẫn phải được giữ, do đó `IoBuf` tách vùng đệm thành token sở hữu cùng địa chỉ, độ dài mà kernel cần; sau khi gọi trả về, token khôi phục lại vùng đệm.

Token cùng layout ghi đè trực tiếp lên vùng đệm heap gốc, giải tách và khôi phục không phát sinh phân bổ thêm; layout token khác thì chuyển sang bảng token độc lập, và khi mở rộng sẽ khôi phục các phần tử đã tách.

## Đặc điểm cốt lõi

- Không phụ thuộc bên ngoài: chỉ dùng thư viện chuẩn, lỗi và chẩn đoán viết tay, cho lớp trên chuyển tiếp minh bạch.
- Vùng đệm đơn không phát sinh phân bổ thêm: giải tách `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` và khung định độ dài tùy chỉnh chỉ chuyển giao quyền sở hữu.
- Container ghi đè tại chỗ: `Vec<B>` và `Box<[B]>` ghi đè trực tiếp vùng đệm heap gốc khi token và phần tử cùng layout, layout khác mới phân bổ bảng token riêng; panic giữa chừng khi giải tách sẽ khôi phục các token đã tạo, không rò rỉ phần tử.
- Không phân nhánh nền tảng: không có bất kỳ biên dịch theo điều kiện nền tảng nào; dò, bind lõi và đánh thức do backend hệ thống thực hiện.
- Xuất một đường dẫn duy nhất: toàn bộ loại công khai nhập trực tiếp từ gốc crate, ví dụ `hio_trait::UdpBatch`.
- Assert layout thời gian biên dịch: `assert_size!` và `assert_align!` dùng để cố định kích thước byte và căn chỉnh của các cấu trúc quan trọng.

## Sử dụng và giao diện

```rust
use std::slice::from_raw_parts;

use hio_trait::{IoBuf, IoSliceRaw, IoVecBuf};

fn main() {
  // Read side: the kernel gets the address, the token keeps the owner alive.
  let text = String::from("hello");
  let (raw, head, len) = text.into_raw();
  // SAFETY: `head` covers `len` initialized bytes owned by `raw`.
  let seen = unsafe { from_raw_parts(head, len) };
  assert_eq!(seen, b"hello");
  // SAFETY: `raw` came from the matching `into_raw` call on a `String`.
  let text = unsafe { <String as IoBuf>::from_raw(raw) };
  assert_eq!(text, "hello");

  // Scatter/gather: one table entry per buffer, tokens stay on the stack.
  let buf_li = [b"GET ".to_vec(), b"/index HTTP/1.1\r\n\r\n".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: every entry stays valid while `raw` owns the element allocations.
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  assert_eq!(first, b"GET ");
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let _buf_li = unsafe { <[Vec<u8>; 2] as IoVecBuf>::from_raw(raw) };
}
```

Xem demo đầy đủ tại [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Giao diện

Đặc trưng vùng đệm, scatter-gather và xử lý theo lô đều là `unsafe`: người thực hiện phải đảm bảo địa chỉ ổn định trong thời gian mượn, và token giữ trọn quyền sở hữu phân bổ.

### Chuyển giao vùng đệm

`IoBuf` vùng đệm chỉ đọc.

- `as_init`: tiền tố đã khởi tạo.
- `buf_ptr` / `buf_len` / `is_empty`: địa chỉ, độ dài và kiểm tra rỗng của tiền tố.
- `into_raw`: tách thành token sở hữu, địa chỉ và độ dài.
- `from_raw`: khôi phục vùng đệm từ token, đồng thời chấp nhận token từ cả hai đường tách đọc-ghi.

`IoBufMut` vùng đệm ghi được, kế thừa `IoBuf` và `SetLen`.

- `as_uninit`: view chưa khởi tạo của toàn bộ dung lượng.
- `buf_mut_ptr` / `buf_cap`: địa chỉ ghi được và tổng dung lượng.
- `into_raw_mut`: tách thành token, địa chỉ ghi được và toàn bộ dung lượng.

`SetLen` điều chỉnh độ dài đã khởi tạo được nhìn thấy.

- `set_len`: độ dài mới không được vượt quá dung lượng, các byte bên dưới phải đã khởi tạo; vùng đệm không còn dung lượng giữ nguyên toàn bộ nhìn thấy.

`IoBuf` được triển khai trên `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` và `&'static str`; `IoBufMut` và `SetLen` chỉ triển khai trên ba loại đầu.

### Scatter-gather

`IoSliceRaw` và `IoSliceMutRaw` là mục `#[repr(C)]` tương ứng `iovec`, mỗi loại cung cấp hằng số mục rỗng `EMPTY`; layout `WSABUF` khác, cần chuyển đổi từng trường.

`IoVecBuf` vector vùng đệm chỉ đọc.

- `vec_len` / `total_len`: số phần tử và tổng độ dài đã khởi tạo.
- `into_raw_vec`: ghi `min(vec_len, dst_li.len())` mục, trả về số mục đã ghi.
- `from_raw`: khôi phục container từ token.

`IoVecBufMut` vector vùng đệm ghi được.

- `vec_len` / `total_cap`: số phần tử và tổng dung lượng.
- `into_raw_mut_vec`: ghi `min(vec_len, dst_li.len())` mục ghi được.
- `from_raw`: khôi phục container từ token.
- `set_vec_len`: phân bổ tổng độ dài theo thứ tự, các phần tử sau để về 0.

`[B; N]` đặt token trên stack; `Vec<B>` và `Box<[B]>` ghi đè tại chỗ khi token và phần tử cùng layout, layout khác mới tạo bảng token riêng.

### Xử lý dữ liệu theo lô

`UdpBatch` lô datagram gửi trong một lần gọi.

- `batch_len` / `batch_cap`: số datagram hiện tại và số slot tối đa.
- `into_raw_batch`: đồng thời viết mục tải và địa chỉ đích, số mục ghi lấy min của `batch_len`, bảng tải và bảng địa chỉ.
- `from_raw_batch`: khôi phục lô từ token.

`UdpBatchMut` lô datagram nhận trong một lần gọi.

- `batch_len` / `batch_cap`: số slot và số slot tối đa.
- `into_raw_mut_batch`: viết mục tải ghi được.
- `from_raw_mut_batch`: khôi phục lô từ token.
- `set_batch_len`: áp dụng metadata theo thứ tự, các slot cuối chưa báo cáo để về 0, không thay đổi `batch_len`.

`UdpPktMeta` metadata hoàn thành của một datagram.

- `addr`: địa chỉ nguồn khi nhận hoặc địa chỉ đích khi gửi.
- `len`: độ dài payload.
- `gso_seg`: kích thước byte mỗi đoạn do offload phía nhận báo cáo, không phải số đoạn.
- `ecn`: bit thông báo tắc nghẽn tường minh (ECN) của datagram.

### Topology phần cứng và bind lõi

`Topology` mô tả các lõi logic khả dụng của tiến trình, và chọn đích bind lõi theo chiến lược đặt.

- `probe`: dò topology máy.
- `allowed_cpu_li`: tập con lõi mà tiến trình được chạy, đã phản ánh giới hạn `cpuset` và `taskset` của container.
- `select_core_li`: chọn tối đa `cnt` lõi theo `Placement`; khi `cnt` bằng 0 hoặc tập khả dụng rỗng thì trả về bảng rỗng.
- `pin_current` / `pin_verify`: bind thread hiện tại lên lõi chỉ định, và đọc lại để xác nhận.

`Placement` mặc định `PerfCoreFirst`: trước tiên lấy toàn bộ thread chính của lõi hiệu năng, sau đó lấy thread chính của lõi tiết kiệm điện, cuối cùng bổ sung anh em hyper-threading của hai loại lõi; `Auto` trải đầy lõi vật lý trước rồi dùng lõi anh em, không phân lõi lớn nhỏ; `PinList` giữ thứ tự người gọi, bỏ các số ngoài tập khả dụng, số trùng chỉ giữ lần xuất hiện đầu.

`CpuInfo` ghi `id`, `kind` (`Perf` / `Eff`), `numa` và `smt_group`; các thread cùng lõi vật lý chia sẻ `smt_group`. `CoreId` và `NumaId` là các loại định danh tương ứng.

### Đánh thức xuyên lõi và vé hủy

Mỗi lõi độc quyền trạng thái tác vụ `!Send` của mình, lõi khác và thread bên ngoài không thể giải phóng. `DropTicket` chỉ đưa con trỏ cùng hàm giải phóng về lõi tạo, thread lõi đó thực hiện.

- `RemoteWake`: `wake` ngắt event loop của lõi đích; `wake_from_core` mặc định chuyển tiếp đến `wake`, backend có thể chuyên hóa đường trực tiếp.
- `DropReturn::send_ticket`: producer gửi vé về lõi đích; thất bại thì thu hồi vé, có thể thử lại hoặc giữ đến khi lõi sở hữu khả dụng rồi giải phóng.
- `WakeSink`: hàng đợi vé phía lõi đích, `drop_return` lấy handle producer, `drain_ticket_li` thực hiện từng vé và trả về số lượng, `has_pending` cho event loop chính xác định có cần xả không; closure phải thực hiện hoặc giữ vé, bỏ rơi là rò rỉ phân bổ mà nó bảo vệ.
- `DropTicket`: `new` không an toàn bọc con trỏ và hàm giải phóng, `exec_on_owner` thực hiện trên lõi sở hữu; không `Copy` cũng không `Drop`, cùng một vé không thể thực hiện hai lần, bỏ rơi là rò rỉ tường minh, không phải giải phóng im lặng trên thread sai.

### Nền tảng và mạng công cộng

`Platform` chọn một backend, liên kết `Topo`, `Wake` và `Driver`.

- `probe_topo`: dò topology phần cứng.
- `new_driver`: tạo driver event loop và handle wake theo `DriverCfg`, driver trả về dạng `Rc` và giữ trên thread tạo.

`IoDriver` được điều khiển bởi thread đơn lõi.

- `flush_submit`: submit các thao tác trong hàng, trả về số lượng đưa cho kernel; mỗi vòng submit bao nhiêu do `submit_all` quyết định.
- `submit_wait`: submit trước rồi chờ hoàn thành, `None` chờ đến hoàn thành, đánh thức hoặc tín hiệu, `Some` giới hạn thời gian chờ.
- `reclaim_idle`: hook thu hồi nhàn rỗi, khoảng mỗi giây một lần, mặc định triển khai rỗng.
- `local_wake`: lấy handle wake của event loop này.

`DriverCfg` mô tả dung lượng vòng, dùng chung xuyên backend.

- Mặc định `sq_cap` là 256, `cq_mult` là 2, `fixed_fd_cap` là 0, `submit_all` là `true`.
- `cq_mult` là hệ số của completion queue so với submission queue, lớn hơn 1 có thể hấp thụ completion đến khi event loop đang bận.
- `fixed_fd_cap` bằng 0 thì tắt đăng ký cố định descriptor, backend chuyển về submit descriptor từng thao tác.
- `submit_all` đúng thì mỗi vòng submit toàn bộ thao tác trong hàng, không thì submit từng phần.

`NetDriver` trên `IoDriver` chỉ quy ước handle và pool vùng đệm.

- Loại liên kết: `UnboundSock` di chuyển được xuyên thread, `Sock` và `BufPool` do driver giữ, `ManagedBuf` lấy từ pool.
- `sock_open` / `sock_adopt`: trước mở và cấu hình handle chưa đăng ký trên thread driver, `UnboundSock` trả về có thể di chuyển xuyên thread; sau nhận trên thread lõi đích, mỗi handle chỉ nhận một lần.
- `sock_from_std_tcp` / `sock_from_std_udp`: nhận handle thư viện chuẩn đã kết nối hoặc đã bind, không mở lại descriptor.
- `buf_pool_new`: tạo pool gồm `buf_cap` vùng đệm mỗi `buf_len` byte.
- `sock_close`: đóng handle, hoàn thành sau khi kernel giải phóng descriptor.
- `sock_drop`: hợp đồng hủy đồng bộ, mặc định trực tiếp bỏ rơi handle. Tầng trên hủy bỏ qua nó để giải phóng không phân bổ ở luồng gọi, không xếp hàng tác vụ, cũng không yêu cầu vòng lặp sự kiện đang chạy; backend có thể ghi đè để trả lại ngay lập tức bảng đăng ký hoặc slot sẵn sàng.

`Domain` là `V4` / `V6`, `from_addr` lấy family từ địa chỉ. `SockType` là `Stream` / `Dgram`. `SockCfg` mô tả tùy chọn khi mở: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` và `v6_only`, mặc định toàn tắt hoặc `None`, hệ thống quyết định.

### Giao thức trực giao và driver tệp

`TcpDriver` trên `NetDriver` cung cấp thao tác byte stream.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: trả về handle chưa đăng ký và địa chỉ đối phương, handle sau đó được nhận bởi `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: sau có thể mang payload đoạn đầu trong handshake, backend không hỗ trợ sẽ gửi sau khi kết nối xong.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: cái cuối lấy trực tiếp `ManagedBuf` từ pool, không trả về số byte.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: khi zero-copy không khả dụng thì fallback gửi thường, trả về số byte đưa cho kernel, không cam kết chưa copy.
- `tcp_shutdown`: nửa đóng hoặc đóng hoàn toàn theo `Shutdown`.

`AsDriverSock<D>` từ wrapper socket phơi bày driver và handle: `driver` trả về `&Rc<D>`, `driver_sock` trả về `&D::Sock`.

`KtlsKey` giữ tài liệu khóa offload TLS kernel: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` và `seq`; `key_slice` / `iv_slice` chỉ trả về byte hiệu lực; `Debug` ẩn khóa; hủy bằng volatile write zero. `KtlsVersion` là `Tls12` / `Tls13`, `KtlsCipher` là `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` cung cấp offload tùy chọn: mặc định `ktls_raw_fd` trả về `None`, `install_ktls` trả về không hỗ trợ, `&T` và `&mut T` tự động chuyển tiếp.

`UdpDriver` đồng thời cung cấp hai đường async và non-blocking.

- `udp_bind` / `udp_connect` / `udp_local_addr`; sau khi kết nối có thể dùng gọi datagram connected rẻ hơn.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend có thể chấp nhận rồi bỏ qua; `gso_max_seg` là số byte payload mỗi đoạn, 1 nghĩa là không khả dụng.
- `udp_recv_from` / `udp_send_to`: một datagram đơn.
- `udp_recv_batch` / `udp_send_batch`: trả về số datagram, không phải số byte.
- `udp_send_gso`: cắt theo `seg_size` thành đoạn liên tiếp, trả về tổng byte payload, không phải số đoạn.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: chỉ thử một lần, chỉ `WouldBlock` hoặc `EAGAIN` trả về `None`.

`UdsDriver` dùng đường dẫn thống nhất stream local.

- `uds_bind`: tạo và bind handle listen, driver giữ trực tiếp.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Gửi và nhận danh sách handle native một cách nguyên tử cùng theo tin nhắn.

`WatchDriver` và `MountWatchDriver` gộp hoạt động theo dõi hệ thống và thay đổi gắn kết volume vào cùng một vòng lặp sự kiện.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` và `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` và `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` và `TtyDriver` cung cấp hợp đồng khởi tạo tiến trình và chế độ terminal xuyên nền tảng, trong đó `ProcSignal` bao gồm `Interrupt`, `Terminate`, `Kill`, `Suspend` và `Resume`.

`FsDriver` trên `IoDriver` cung cấp thao tác tệp và thư mục.

- `direct_supported`: mặc định `false`; đúng thì người gọi mới thử `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: tiêu thụ handle, dùng sau khi đóng là lỗi biên dịch.
- `file_drop`: hợp đồng hủy đồng bộ, mặc định trực tiếp bỏ rơi handle. Khi hủy bỏ `File`, qua nó để giải phóng không phân bổ ở luồng gọi, cùng `file_close` tạo thành cơ chế kép; backend có thể ghi đè để đồng bộ trả lại descriptor và trạng thái khóa.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` mô tả tùy chọn mở: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` và `mode`, mặc định không yêu cầu quyền nào, `mode` mặc định `0o666`. Backend không thỏa mãn `direct` thì mở thất bại, không im lặng buffer; `no_cache` có thể bị bỏ qua.

`SyncMode` là `Data`, `Barrier` và `Full`, cái sau mạnh nhất, thiết bị yếu hơn thì thực hiện flush mạnh nhất khả dụng và báo thành công. `Advise` là `DontNeed`, `Sequential` và `Random`.

`FileStat` chứa `size`, `is_file`, `is_dir` và `mtime_ns`, thời gian sửa đổi là nanôgiây có dấu, có thể trước epoch. `DirEntry` chứa `name`, `is_file` và `is_dir`, `name_str` trả về `None` khi tên không phải UTF-8.

`AsDriverFile<D>` phơi bày `driver` và `driver_file`. `SendFileDriver` đồng thời yêu cầu `TcpDriver` và `FsDriver`, `send_file_raw` gửi khoảng tệp đến stream handle, trả về số byte truyền.

### Đặc trưng stream và hook điều lịch

Đặc trưng stream chỉ mượn quyền sở hữu, future trả về đều không có ràng buộc `Send`, `use<..>` bắt chính xác mượn, do đó loại wrapper có thể giữ `&mut` xuyên `.await`.

`AsyncReadRent` đọc tuần tự vào vùng đệm sở hữu.

- `read`: thành công thì `Ok(n)` nằm trong `0..=buf_cap()`, vùng đệm với `n` byte này là tiền tố đã khởi tạo; `Ok(0)` nghĩa là hết input hoặc chưa cung cấp dung lượng.
- `read_vec`: ghi tuần tự xuyên phần tử, tương đương thực hiện một lần `read` trên vùng đệm ghép nối.
- `&mut T` tự động chuyển tiếp.

`AsyncWriteRent` ghi tuần tự từ vùng đệm sở hữu.

- `write`: một gọi tối đa một submit, đếm ngắn là bình thường; `Ok(0)` nghĩa là vùng đệm rỗng hoặc đầu nhận không còn chấp nhận.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` tự động chuyển tiếp.

`AsyncReadAtRent` đọc tại offset với `&self`, không đẩy con trỏ tệp; cả `&T` và `&mut T` đều chuyển tiếp.

`AsyncWriteAtRent` ghi tại offset với `&mut self`, độc quyền để tránh xen; `&mut T` chuyển tiếp.

`AsyncReadManaged` cho mượn cửa sổ chỉ đọc, tránh copy từng byte.

- `fill_buf`: trả về cửa sổ đọc được ngay, cửa sổ rỗng nghĩa là hết input, trong thời gian mượn stream không thể động nữa.
- `consume`: loại bỏ `amt` byte từ đầu cửa sổ trước; không được vượt quá độ dài cửa sổ đó, triển khai có thể cắt hoặc panic.
- `&mut T` tự động chuyển tiếp.

`LocalSpawn` đưa một tác vụ đóng gói vào hàng trên lõi sở hữu, tác vụ không `Send`, có thể bắt `Rc` và `RefCell` cùng trạng thái thread đơn; `&T` và `Rc<T>` chuyển tiếp.

`Clock` đọc nanôgiây monotonic từ lõi sở hữu, điểm gốc tùy ý, chỉ so sánh được với giá trị đọc cùng clock; `&T` và `Rc<T>` chuyển tiếp.

`ReclaimHook` đăng ký thu hồi nhàn rỗi tần suất thấp của event loop, `on_reclaim` nhận `now_ns` và hook quyết định giải phóng bao nhiêu trạng thái; phương thức nhận `&self`, có thể đăng ký trực tiếp bằng `Rc<dyn ReclaimHook>`; `&T` và `Rc<T>` chuyển tiếp.

### Lỗi và kết quả

`BufResult<T, B>` là `(io::Result<T>, B)`, ngay cả thất bại cũng trả về vùng đệm cùng, có thể giải cấu trúc trực tiếp `let (res, buf)`.

`TraitError` bao phủ `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` và `InvalidArg`, có thể chuyển thành `io::Error`: `Io` truyền qua nguyên vẹn, các biến thể khác lần lượt map đến `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` và `InvalidInput`.

`assert_size!` cố định kích thước byte tại thời điểm biên dịch: `assert_size!(T, 64)` chính xác bằng 64, `assert_size!(T <= 24)` chỉ cấm vượt 24.

`assert_align!` cố định căn chỉnh tại thời điểm biên dịch: `assert_align!(T, 64)` yêu cầu căn chỉnh đúng 64 byte.
