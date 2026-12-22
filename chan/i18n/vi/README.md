# hio_chan

Thư viện kênh của hio: cùng một lõi hàng đợi không khóa đồng thời cung cấp điểm cuối chặn và điểm cuối bất đồng bộ.

Loại tĩnh được xác định khi tạo kênh; điểm cuối có thể chuyển hướng mà không sao chép. Nút chờ cho treo và đánh thức được cố định trên future hoặc khung ngăn xếp người gọi; gửi/nhận thường không phân bổ bộ nhớ đống.

## Đánh giá hiệu năng

${ ./bench.md }

## Đặc điểm cốt lõi

- Nút chờ cố định trên ngăn xếp: `SingleWait` được nhúng nội tuyến trong lõi kênh, `WaitNode` trực tiếp là trường của `RecvFut`, `SendFut`; treo bất đồng bộ và treo chặn dùng chung cùng một máy trạng thái, đường chờ không đóng hộp.
- Loại tĩnh: `spsc`, `mpsc`, `mpmc` chọn triển khai hàng đợi, cơ số sản xuất và tiêu thụ cùng bảng đăng ký chờ ở thời gian biên dịch; `Single` và `Multi` đánh dấu xem xử lý có thể nhân bản và chia sẻ liên luồng hay không.
- Điểm cuối chặn và bất đồng bộ tương tác: bốn tổ hợp xây dựng bao phủ gửi/nhận chặn, gửi/nhận bất đồng bộ và hỗn hợp; `into_async`, `into_blocking` chuyển quyền sở hữu lõi trực tiếp, không sao chép dữ liệu.
- Kênh dùng một lần với một lần đọc-đổi-viết nguyên tử: `oneshot` dùng cờ thoát riêng của bên gửi và bên nhận để xác định quyền sở hữu lõi, một vòng hoàn thành không có thao tác nguyên tử ở phía nhận; `OneshotPool` tái sử dụng lõi để tránh phân bổ lặp lại.
- Phát tin đóng: `NullQueue` không mang tin nhắn, chỉ phát tin rằng tất cả bên gửi đã đóng; `CloseHandle` có thể nhân bản, đánh thức bên nhận khi xử lý cuối cùng được giải phóng hoặc `close` tường minh.
- Nhóm chờ gọn: `WaitGroup` đóng gói bit chờ, số lượng guard và bộ đếm người sở hữu vào một từ nguyên tử 64 bit, `guard` và bộ hủy guard mỗi cái thực hiện một cập nhật nguyên tử; `InlineWaitGroup` có thể nhúng trực tiếp.
- Nguyên thủy định tuyến: `Select` dùng bitmap để đăng ký sự kiện đến của tối đa 64 kênh, vượt mức thì gắn thêm từ tràn theo nhu cầu, hỗ trợ chờ blocking và chờ bất đồng bộ; khi các slot hoạt động cùng kiểu, quét toàn vòng được hoàn tất trong một hàm đơn thái. `TypedSelect` cố định kiểu đầu nhận trong chữ ký, vào runtime thực hiện định tuyến luân chuyển giống `Select`, chỉ dùng tham số kiểu để từ chối đầu nhận khác loại ở thời biên dịch; `Multiplex` xả cạn các kênh đồng cấu theo trọng số từng kênh.
- Kênh cùng luồng: `*_local_async` trả về điểm cuối `!Send`, trình biên dịch đảm bảo cả hai đầu ở cùng một luồng, lõi vì vậy tắt tất cả hàng rào đánh thức liên lõi.
- Chọn giao thức đánh thức theo nền tảng và dung lượng: khi xây dựng điểm cuối đa luồng, giao thức được xác định dựa trên `barrier::light_barrier_free()` và dung lượng. Linux đã đăng ký tăng tốc `membarrier`; trên Windows, các điểm cuối dung lượng lớn và không giới hạn dùng giao thức bất đối xứng "nhiệt đường rào chắn phần cứng bằng không + một lần làm mới cấp tiến trình ở phía dừng"; dung lượng nhỏ (`cap <= ASYNC_SC_MAX_BOUND`, 256) và các nền tảng còn lại giữ SC đối xứng, xem `shared::async_sc_bounded`.
- Tích hợp thời gian chạy tùy chọn: kích hoạt `rt`, đánh thức cùng lõi vào hàng LIFO với 0 nguyên tử, hết thời gian tái sử dụng bánh răng định thời 4KB, và móc 1Hz thu hồi khối nhàn rỗi của hàng đợi phân đoạn.

## Cổng đặc trưng

- Xây dựng mặc định (trống tính năng): kênh, điểm cuối chặn và bất đồng bộ, chọn đường, nhóm chờ, kênh một lần và phát đóng.
- `rt` (không mặc định): tích hợp [hio_exec](https://docs.rs/hio_exec); bổ sung cho điểm cuối bất đồng bộ `send_timeout`, `recv_timeout`, cùng `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` và cổng đánh thức UI.
- `spin-stats` (không mặc định): bộ đếm bộ chọn cục bộ luồng (`spin_stat::Stats`, `take` và `record_*`), đồng thời chuyển tiếp `hio_queue/spin-stats`; bộ chọn đường ghi số lần dò khe theo từng luồng; khi tắt mặc định, chi phí đếm bằng không.

Mô-đun `rt` bản thân có phạm vi `pub(crate)`, không phơi bày ra bên ngoài; khi kích hoạt, chỉ xuất `TrimSpare` qua gốc crate, cổng đánh thức UI được xuất qua mô-đun `ui_wake` và `ChanUiGate`.

Điểm cuối bất đồng bộ không phụ thuộc `rt`: `send`, `recv` tạo future không đóng hộp, `send_with_timer`, `recv_with_timer` chấp nhận future định thời bất kỳ.

## Bố cục tệp

- `src/lib.rs`: khai báo module, xuất lại kiểu điểm cuối và lỗi, cùng trait thống nhất `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: kiểu lỗi cho thao tác kênh và hết thời gian.
- `src/block_tx.rs`: bên gửi chặn `Tx`, `MTx` và `WeakTx`.
- `src/block_rx.rs`: bên nhận chặn `Rx`, `MRx`, `WeakRx` và tầm nhìn lặp.
- `src/async_tx.rs`: bên gửi bất đồng bộ `AsyncTx`, `MAsyncTx` và future gửi không đóng hộp `SendFut`.
- `src/async_rx.rs`: bên nhận bất đồng bộ `AsyncRx`, `MAsyncRx` và future nhận không đóng hộp `RecvFut`.
- `src/local.rs`: điểm cuối cùng luồng `LocalTx`, `LocalRx` và future `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: cấu tạo viên một sản xuất một tiêu thụ, cùng biệt danh loại `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: bộ khởi tạo đa nhà sản xuất – đơn người tiêu dùng, cùng các bí danh loại `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/mpmc.rs`: bộ khởi tạo đa nhà sản xuất – đa người tiêu dùng, cùng các bí danh loại `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/flavor.rs`: định nghĩa loại tĩnh `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: lõi `ChanShared`, cách ly hàng đợi và bộ đếm tham chiếu lạnh bằng dòng đệm 128 byte.
- `src/wait/`: bảng đăng ký chờ `WaitReg`, nút chặn `BlockNode`, nút bất đồng bộ có thể ghim vào Future `WaitNode` và `SingleWait` nạp trong.
- `src/wait_multi.rs`: bảng đăng ký đa người chờ `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` và `SelectRx`, bao gồm lối vào bất đồng bộ và triển khai slot.
- `src/typed.rs`: vỏ kiểu đồng nhất `TypedSelect` và `TypedToken` của `Select`, dùng tham số kiểu để cố định đầu nhận ở thời biên dịch.
- `src/sel_state.rs`: bản đồ bit đến không khóa và trạng thái chờ dùng chung bởi `Select` và `Multiplex`.
- `src/mux.rs`: `Multiplex`, `Mux` và `DEFAULT_WEIGHT` cho xả trống theo lô có trọng số.
- `src/oneshot.rs`: kênh dùng một lần `OneshotTx`, `OneshotRx` và bể lõi `OneshotPool`.
- `src/null.rs`: hàng đợi phát tin đóng không đệm `NullQueue` và `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` và `WaitGuard`.
- `src/stream.rs`: trợ giúp chạy đua định thời và trạng thái tra vấn tái sử dụng của `AsyncStream`, `AsyncSink`.
- `src/rt.rs`: mô-đun riêng tư dưới tính năng `rt`, cung cấp `TrimSpare` và móc thu hồi khối nhàn rỗi, chỉ xuất `TrimSpare` qua gốc crate.
- `src/ui_wake.rs`: `ChanUiGate` — cổng đánh thức UI một chiều dưới đặc tính `rt`, tái sử dụng `SleepGate` của [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: mô-đun đếm bộ chọn cục bộ luồng dưới tính năng `spin-stats` (`Stats`, `take` và `record_*`).
- `examples/basic.rs`: demo đầy đủ định tuyến chặn và chuyển chặn sang bất đồng bộ.
- `examples/typed_select.rs`: demo định tuyến chặn với `TypedSelect` kênh đồng dạng.
- `examples/mem_audit.rs`: kiểm kê bộ nhớ thường trú của kênh nhàn rỗi, báo cáo sự kiện phân bổ theo ba mục: sau khi xây dựng, sau một lần gửi và sau khi xả trống.

## Sử dụng và giao diện

Ví dụ đầy đủ sau tương ứng với `examples/basic.rs`:

```rust
//! Demo hio_chan hỗn hợp chặn và bất đồng bộ, định tuyến Select và hết thời gian rt.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. MPSC chặn và Select đa kênh vượt luồng hệ điều hành.
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. Nhà sản xuất chặn -> bên nhận hio_exec bất đồng bộ, kèm hết thời gian bánh răng định thời 4KB.
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

Demo in ra hai dòng: `blocking select received: ["alpha", "beta"]` (thứ tự phụ thuộc vào trình tự hai luồng sản xuất) và `hybrid async value: 42`. Đoạn hai cần kích hoạt đặc trưng `rt`.

### Cấu tạo viên

`hio_chan::spsc`, `mpsc`, `mpmc` mỗi cái xuất các hàm sau:

- `bounded_block(cap)`: vòng chặn, bên gửi chặn và bên nhận chặn.
- `bounded_async(cap)`: vòng chặn, bên gửi bất đồng bộ và bên nhận bất đồng bộ.
- `bounded_block_async(cap)`: vòng chặn, bên gửi chặn và bên nhận bất đồng bộ.
- `bounded_async_block(cap)`: vòng chặn, bên gửi bất đồng bộ và bên nhận chặn.
- `one_block()`, `one_async()`: hàng đợi bàn giao dung lượng 1.
- `unbounded_block()`, `unbounded_async()`: hàng đợi phân đoạn không chặn.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: biến thể FIFO toàn cục của hàng đợi phân đoạn không chặn (`SegFifo`), dùng số vé đảm bảo thứ tự nhận vượt tất cả nhà sản xuất và sau khi xử lý chuyển qua luồng, giá là nhiều nhà sản xuất dùng chung một dòng vé. Cả `mpmc` và `mpsc` đều cung cấp.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: kênh cùng luồng của `spsc` và `mpsc`, trả về `LocalTx` và `LocalRx`.
- `mpsc` và `mpmc` có thêm `null_block()`, `null_async()`: kênh phát tin đóng, trả về `CloseHandle` và bên nhận.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` và `new::<F, S, R>()`: xây dựng điểm cuối từ `Flavor` tùy chỉnh; `build_sc` buộc áp dụng giao thức đánh thức ở cả hai đầu.

Hàm dựng trả về alias cho cặp điểm cuối: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` và `AsyncBlockPair<F>`; `spsc` và `mpsc` ngoài ra còn có `LocalPair<F>` cùng luồng.

`Seg` của `mpsc::unbounded_block()`, `mpsc::unbounded_async()` và `mpsc::unbounded_local_async()` là hàng đợi không chặn phân theo luồng sản xuất: gửi trong cùng một luồng sản xuất là nghiêm ngặt FIFO, không đảm bảo thứ tự giữa các nhà sản xuất khác nhau. Phân đường dựa trên luồng chứ không phải xử lý gửi, vì vậy khi chuyển một xử lý `MTx`, `MAsyncTx` sang luồng khác, tin trước đó của xử lý đó có thể nhận muộn hơn tin từ luồng mới. Cần giữ thứ tự đơn xử lý sau khi chuyển luồng thì giữ xử lý đó gửi trên một luồng, hoặc tự đồng bộ gửi.

Cần thứ tự toàn cục thì dùng `mpsc::unbounded_block_fifo()` hoặc `mpsc::unbounded_async_fifo()` (`SegFifo`): nó giữ chuỗi vé đơn, bên nhận thấy tin của tất cả nhà sản xuất theo thứ tự gửi, chuyển xử lý qua luồng không làm xáo trộn; giá là mỗi nhà sản xuất gửi một tin phải tranh cạnh cùng một dòng đệm vé, thông lượng giảm theo số nhà sản xuất. Ưu tiên thông lượng và chỉ cần thứ tự trong đơn luồng thì dùng `Seg` mặc định.

`Seg` của `mpmc::unbounded_block()`, `mpmc::unbounded_async()` cũng phân theo luồng sản xuất: 16 làn `MpmcSeg` độc lập mỗi cái xử lý nhiều nhà sản xuất và tiêu thụ, người tiêu thụ quét luân phiên giữa các làn. FIFO trong cùng luồng sản xuất, không thứ tự giữa các nhà sản xuất khác nhau; tác dụng chuyển xử lý qua luồng giống `mpsc`. Cần thứ tự đơn xử lý qua luồng hoặc thứ tự vé toàn cục thì dùng `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), quay lại chuỗi `tail`/`head` đơn, giá là tất cả luồng tranh cạnh cùng một dòng vé.

16 làn của hai `Seg` mặc định được cài theo nhu cầu, mỗi làn chỉ đệm 1/2 khối dự phòng, kênh nhàn rỗi thường trú khoảng 1.2 KB (MPSC) và 0.9 KB (MPMC), làn đơn `SegFifo` khoảng 2.0 KB và 1.4 KB (tải `u64`). Làn chưa dùng không phân bổ khối tin, mỗi làn sản xuất chỉ cài vỏ và phân bổ khối đầu tiên khi gửi lần đầu (dưới `u64` vỏ 512 byte, khối 2072/1024 byte); người tiêu thụ quét theo bản đồ bit `used`, một nhà sản xuất rơi vào làn số cao cũng chỉ dò một lần. Nhiều kênh, ít luồng gửi thì ưu tiên `Ring` hoặc `SegFifo`.

### Điểm cuối chặn

`Tx`, `MTx` cung cấp `try_send`, `send`, `send_timeout`, `send_batch` và `send_batch_vec`; `Rx`, `MRx` cung cấp `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

Cả hai đầu đều có truy vấn trạng thái `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`, `into_async` chuyển sang điểm cuối bất đồng bộ. `downgrade` của `MTx`, `MRx` cho `WeakTx`, `WeakRx`, xử lý yếu không kéo dài tuổi thọ kênh.

### Điểm cuối bất đồng bộ

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` cung cấp `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, cùng `send_with_timer`, `recv_with_timer`. Khi kích hoạt `rt`, thêm `send_timeout`, `recv_timeout`, `bind_ui_wake` và `register_reclaim`. `downgrade` của `MAsyncTx`, `MAsyncRx` trả về `WeakAsyncTx`, `WeakAsyncRx`; xử lý yếu không kéo dài vòng đời kênh.

`AsyncTx`, `AsyncRx` dùng bảng đăng ký một khe chờ duy nhất; `send`, `recv` và các biến thể hẹn giờ của chúng mượn độc quyền `&mut self`, do đó cùng một điểm cuối chỉ có thể có một future đang treo; `MAsyncTx`, `MAsyncRx` dùng bảng đăng ký nhiều người chờ, vẫn là `&self`, có thể chờ đồng thời.

`AsyncStream`, `AsyncSink` khi khởi tạo lần lượt mượn độc quyền `AsyncRx`, `AsyncTx` (`new(&mut rx)`, `new(&mut tx)`), lưu trạng thái future xuyên vòng thăm dò để vòng lặp select có thể thăm dò gửi/nhận lặp lại.

### Kênh cùng luồng

Khi cả hai đầu dùng trên cùng một luồng, hàng rào của giao thức đánh thức chỉ là chi phí. Cấu tạo viên như `spsc::bounded_local_async`, `mpsc::bounded_local_async` trả về `LocalTx`, `LocalRx`; `PhantomData<Rc<()>>` của chúng khiến điểm cuối và future do `send`, `recv` tạo ra đều là `!Send`, trình biên dịch từ chối chuyển qua luồng, lõi theo đó bỏ qua `sc_fence`, `light_barrier` và hàng rào cạnh dừng.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Trong cùng luồng, gửi/nhận không chặn trực tiếp, luân phiên thì không bao giờ treo.
tx.try_send(1).expect("có chỗ trống");
assert_eq!(rx.try_recv().expect("đã vào hàng"), 1);

// Vòng đầy thì future send đăng ký đánh thức, chờ đối phương cùng luồng xuất hàng.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` cung cấp `try_send`, `send`, `try_send_batch` và truy vấn trạng thái, `LocalRx` cung cấp `try_recv`, `recv`, `try_recv_batch` và truy vấn trạng thái. `LocalTx` của `mpsc` có thể `clone` trong cùng luồng, `spsc` không thể nhân bản.

Điểm cuối cùng luồng không cung cấp gửi/nhận chặn, `into_blocking`, xử lý yếu, đăng ký `Select` và `register_reclaim`: các giao diện này sẽ giao lõi cho luồng khác hoặc giới thiệu ranh giới liên luồng, xung đột với tiền đề miễn hàng rào.

### Giao thức đánh thức

Các điểm cuối xuyên luồng có hai đường đóng cạnh Dekker; khi khởi tạo sẽ chọn một trong hai tùy theo nền tảng và dung lượng (`shared::async_sc` / `shared::async_sc_bounded`); điểm cuối chặn và điểm cuối bất đồng bộ tuân theo cùng một quy tắc, chỉ khi khởi tạo hỗn hợp mới cố định phía chặn là đường bất đối xứng:

- Bất đối xứng: trên đường nóng, nhà sản xuất chỉ thực thi `light_barrier`; khi Linux đã đăng ký `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (hoặc Windows) thì đó là `compiler_fence`, tức zero hàng rào phần cứng mỗi tin; phía dừng trả một lần `heavy_barrier` cấp tiến trình (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- SC đối xứng: hai đầu mỗi bên thực thi một lần `fence(SeqCst)` giữa xuất bản và dò, khoảng 7.5 ns mỗi tin, nhưng dừng không cần làm mới cấp tiến trình.

Phương án bất đối xứng tiết kiệm hai hàng rào mỗi tin nhắn, chi phí chỉ phát sinh khi thực sự dừng. Khi tỷ lệ dừng thấp, nó nhanh hơn (kịch bản thông lượng −25% −44%), nhưng khi dừng dày đặc thì lại thua 1,5–1,6 lần (dạng ping-pong dung lượng 1). Do đó, giá trị mặc định cho điểm cuối có giới hạn là: `cap <= ASYNC_SC_MAX_BOUND` (256) thì dùng SC, `cap > 256` và điểm cuối không giới hạn thì dùng giao thức bất đối xứng mặc định của nền tảng; `Multiplex` mỗi luồng chọn phía theo dung lượng của chính nó. Kịch bản `chan/rt_*_park` có hàng đối chứng `_asym`, kịch bản `chan/rt_*_b100` có hàng đối chứng `_sc`, `./tool/benchGuard.js` dùng tỷ số trung vị của chúng để bảo vệ hai đầu của quy tắc này.

### Định tuyến

`Select::new(mode)` tạo bộ chọn, `add` trả về `Result<usize, SelectError>`, khi thành công sẽ kèm số khe cắm; `remove` hủy đăng ký, `active_cnt` thống kê số kênh đã đăng ký. Cùng một đầu nhận chỉ chiếm tối đa một khe trong bộ chọn; đầu nhận một người chờ (SPSC/MPSC) tại một thời điểm chỉ có thể liên kết với một bộ chọn; vi phạm bất kỳ ràng buộc nào sẽ trả về `SelectError::AlreadySelected`, liên kết hiện có vẫn giữ nguyên. Đầu nhận nhiều người chờ (MPMC) có thể được nhiều bộ chọn chia sẻ. Bộ chọn đăng ký tối đa `sel_state::SLOT_CAP` khe cắm, nếu vượt quá, `add` trả về `SelectError::Full`; lệnh `add` bị từ chối không làm thay đổi bitmap sẵn sàng, chi phí đăng ký không phụ thuộc số kênh đã đăng ký.

Chờ chặn dùng `try_select`, `select`, `select_timeout`; chờ bất đồng bộ dùng `select_async`, `select_with_timer`, `select_timeout_async` tái sử dụng bánh răng định thời dưới `rt`. `Rr`, `Rand`, `Bias` của `SelectMode` quyết định thứ tự quét khi nhiều kênh cùng sẵn sàng.

`SelectToken::slot_idx` đọc số khe, `recv` lấy tin từ bên nhận tương ứng; token chưa tiêu thụ mà hủy thì giải phóng khe đã giữ.

`state` trả về `sel_state::SelState` được bộ chọn và các kênh chia sẻ; luồng khác có thể dùng nó để quan sát trạng thái chờ (`is_waiting_sc`), vì bản thân bộ chọn không xuyên luồng.

Khi nhiều đầu nhận cùng kiểu, có thể dùng `TypedSelect`: nó cố định kiểu đầu nhận trong chữ ký, lúc chạy chỉ là `Select` theo `SelectMode::Rr`; khe, bitmap, quét cùng kiểu và giao thức đánh thức hoàn toàn trùng khớp; tham số kiểu chỉ đảm nhiệm từ chối đầu nhận khác loại ở thời điểm biên dịch. Giao diện giống `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; dưới `rt` thêm `select_timeout_async`. `TypedToken::slot_idx` trả về khe, `recv(&R)` lấy tin nhắn.

Demo sau tương ứng với `examples/typed_select.rs`:

```rust
//! Minh họa sử dụng `TypedSelect` có kiểu cố định trên cùng loại kênh.

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` tạo bộ ghép đa luồng đồng cấu, `bounded_tx`, `bounded_tx_with_weight` gắn bên gửi và trả về `MTx`. Xả chặn dùng `try_recv`, `recv`, `recv_timeout`; xả bất đồng bộ dùng `recv_async`, `recv_with_timer`, `recv_timeout_async` tái sử dụng bánh răng định thời dưới `rt`. Mỗi kênh mỗi vòng tối đa xả số tin bằng trọng số, `DEFAULT_WEIGHT` là 128.

### Kênh dùng một lần

`oneshot::channel()` trả về `(OneshotTx, OneshotRx)`. Đầu gửi `send(self, val)` chỉ gọi được một lần; đầu nhận dùng `try_recv`, `recv`, `recv_timeout` để chặn đọc, hoặc dùng trực tiếp làm `Future` hay gọi `recv_with_timer` chờ bất đồng bộ; khi bật `rt` có thêm `recv_timeout_async` và `bind_ui_wake`.

`OneshotPool::new(cap)` đệm tối đa `cap` lõi, `channel()` lấy dùng và trả lại khi hoàn thành, yêu cầu sau ưu tiên tái sử dụng lõi đã đệm.

### Phát tin đóng

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` trả về `CloseHandle` và bên nhận.

`CloseHandle` có thể nhân bản, `tx_cnt` trả về số handle còn lại, `close` tiêu thụ rõ ràng handle hiện tại; `is_closed` của handle phía gửi báo cáo xem tất cả đầu nhận đã thoát chưa. Khi handle cuối cùng được giải phóng, `recv` của đầu nhận sẽ trả về lỗi đã đóng.

### Nhóm chờ

`WaitGroup::new`, `with_data`, `with_threshold` tạo nhóm chờ; `guard` sinh ra `WaitGuard`, khi bảo vệ hủy thì bộ đếm giảm một; `set_threshold` điều chỉnh động ngưỡng đánh thức; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` dùng truy vấn và chờ; khi bật `rt` thêm `bind_ui_wake`.

`InlineWaitGroup` cho ngưỡng bằng generic hằng, cung cấp `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`, bản thân có thể nhúng trong struct.

### Đo bộ nhớ

`examples/mem_audit.rs` cài bộ phân bổ đếm, in ba sự kiện phân bổ đống chính xác cho mỗi loại kênh: sau khi xây dựng, sau khi gửi một tin, và khối dự phòng vẫn giữ sau khi xả trống.

```sh
cargo run -p hio_chan --example mem_audit
```

Phần nội tuyến in riêng bằng `size_of`. Vòng chặn và khối tin chủ yếu là phần đống, xử lý và mảng làn phân đường chủ yếu là phần nội tuyến.

### Thao tác thống nhất và lỗi

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` cho phép mã generic xử lý thống nhất các điểm cuối cùng lớp.

Lỗi phân biệt theo thao tác: `TrySendErr` có `Full`, `Closed`; `SendErr` nghĩa là tất cả bên nhận đã đóng; `SendTimeoutErr` có `Timeout`, `Closed`; `TryRecvErr` có `Empty`, `Closed`; `RecvErr` nghĩa là tất cả bên gửi đã đóng; `RecvTimeoutErr` có `Timeout`, `Closed`. Mọi lỗi gửi thất bại đều có thể lấy lại tin qua `into_inner`.

## Chi tiết đánh giá hiệu năng

${ ./bench/detail.md }
