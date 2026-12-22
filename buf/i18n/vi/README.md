# hio_buf

Tầng cơ sở bộ đệm của runtime hio, cung cấp bộ lưu trữ căn chỉnh, hiển thị chặt chẽ, sở hữu cục bộ phi nguyên tử, pool khối trang căn chỉnh trang, cùng bộ tổ hợp đọc/ghi không cần đóng hộp cho vòng sự kiện đơn nhân.

Các cuộc gọi đọc/ghi dạng hoàn tất, trong khi kernel giữ bộ đệm, không gian người dùng không được giữ trỏ độc quyền; sau khi trả về, bộ đệm phải được trả lại nguyên trạng. `hio_buf` đóng cứng các ràng buộc này thành kiểu: địa chỉ ổn định trong vòng đời, quyền sở hữu chuyển giao toàn bộ rồi tái xây dựng, thất bại hoặc hủy đều không rò rỉ phân bổ.

## Đánh giá hiệu năng

${ ./bench.md }

## Đặc điểm cốt lõi

- Giao nhận không để lại alias: token giữ toàn bộ quyền sở hữu, trong khi kernel sử dụng không có tham chiếu lơ lửng.
- Địa chỉ ổn định: tải inline được nâng lên khối chia sẻ trước khi giao cho kernel; di chuyển token không làm con trỏ vô hiệu.
- Bản xem gọn: dịch chuyển lưu bằng `u32`, cắt lặp không phân bổ thêm.
- Đếm phi nguyên tử: trong đơn nhân dùng số nguyên thường để duy trì số chủ sở hữu, tiết kiệm chỉ lệnh nguyên tử.
- Sở hữu khả biến chặt chẽ: `LocalBufMut` dùng `Backing` có đánh dấu để nén "phân bổ trần" và "đầu chia sẻ" vào trong 32 byte, thu hồi phía trước không còn cần trường địa chỉ gốc riêng.
- Đóng băng phân bổ đơn: `LocalBufMut::with_shared_cap` phân bổ trực tiếp đầu và tải, sau đó `freeze` chỉ chuyển giao đầu có sẵn, loại bỏ phân bổ thứ hai.
- Thống kê khối hoạt động: `BufPool::total_live_block_cnt` tổng hợp số khối đang dùng của năm lớp kích cỡ.
- Pool zero-copy: đóng băng chỉ chuyển giao quyền sở hữu, khối được trả về khi chế độ xem cuối cùng bị giải phóng, phần đầu được đệm trong pool để tái sử dụng, ở trạng thái ổn định đóng băng không phân bổ.
- Pool handle gọn: `PooledBuf` và `ManagedBuf` cố định 24 byte, độ dài cùng cấp bậc, cờ slot được nén vào một `u32` duy nhất.
- Thu hồi trạng thái rảnh: dựa vào mức cao hoạt động để quyết định hủy ánh xạ hoặc bỏ trang cư trú tại chỗ.
- Thống nhất kích thước trang: `page_byte` đọc trang cơ sở tiến trình, `io_align` lấy giá trị lớn hơn giữa trang cơ sở và `ALIGN_4K`, `page_round_up` / `page_round_down` phục vụ ánh xạ khối trang và khoảng thu hồi; trang 16 KiB của Apple Silicon không bị coi là 4 KiB.
- Thất bại không mất vùng đệm: bộ tổ hợp trả lại lỗi cùng vùng đệm.
- Mặc định `no_std` + `alloc`: biên dịch được ngay cả trên mục tiêu không hệ điều hành, `std` chỉ bổ sung chuyển đổi lỗi thư viện chuẩn.

## Bố cục tệp

- `src/lib.rs`: xuất mô-đun, mọi kiểu công khai được import từ gốc crate.
- `src/error.rs`: `BufError` và chuyển đổi sang `io::Error`.
- `src/sys.rs`: gọi hệ thống riêng và bộ đệm kích thước trang, gợi ý trang lớn, ánh xạ và giải phóng khối trang, từ bỏ trang cư trú.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` và `AlignedBuf`.
- `src/slice.rs`: `Slice` cùng đặc trưng mở rộng cắt cho phía đọc/ghi `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` và các token `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` và `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` và `ManagedBuf`, phục vụ bộ đệm nhận được quản lý cho backend mạng; `new` phân tích `buf_len` thành lớp kích cỡ và đệm khi khởi tạo, `acquire` trực tiếp mượn khối ở hạng đó, vượt quá hạng tối đa thì báo không hỗ trợ.
- `src/comb.rs`: bốn đặc trưng bộ tổ hợp, cùng `copy_managed` và `copy_managed_pooled`.
- `examples/buf_basic.rs`: demo chạy được hoàn chỉnh.

## Sử dụng và giao diện

```rust
//! ! Duyệt qua lõi `hio_buf`: bộ lưu trữ căn chỉnh và hiển thị chặt chẽ, sở hữu cục bộ phi nguyên tử,
//! ! pool khối trang căn chỉnh trang, cùng bộ tổ hợp dòng dạng cho mượn,
//! ! tất cả được điều khiển bởi bộ thực thi đơn giản một tệp trên truyền tải mô phỏng phân mảnh.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// Đưa `fut` đến hoàn tất trên luồng hiện tại.
///
/// Mỗi truyền tải mô phỏng bên dưới đều kết thúc mà không chờ đánh thức, một vòng lặp bận là đủ.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Nguồn phân mảnh: một lần `read` giao ra tối đa `frag` byte.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    // SAFETY: Phép sao chép dưới đây khởi tạo đúng phạm vi `0..take`, và `set_len` công bố cùng phạm vi đó.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: Từ `pos` trong tải, có `take` byte có thể đọc,
    // bộ đệm đích giữ `buf_cap()` byte có thể ghi.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: Bản sao phía trên vừa khởi tạo đúng `take` byte đầu.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// Đích phân mảnh: một lần `write` nhận tối đa `frag` byte.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: Sau tách, mỗi bộ đệm tự có ứng với một mục hợp lệ,
      // `take` vẫn nằm trong khoảng đọc được đó.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` là token duy nhất chưa được hoàn nguyên trong lần gọi này.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Nguồn được quản lý: `fill_buf` mượn cửa sổ tối đa `frag` byte.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // Bộ lưu trữ căn chỉnh và hiển thị chặt chẽ. `slice_mut` mở cửa sổ ghi được,
  // `read_exact` lấp đầy nó, `into_inner` trả lại chủ sở hữu, sau đó `slice`
  // đọc tiền tố đã khởi tạo, không cần phân bổ lần hai.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Hai bộ đệm tự có được hợp nhất thành một vector phân tán - gom, dùng cho một lần gọi.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, cnt, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(cnt, 12);
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Chủ sở hữu cục bộ. Tiền tố đóng băng và phần đuôi đóng băng chia sẻ cùng một lần phân bổ,
  // lát cắt không sinh bản sao, khối được thu hồi khi trở thành chủ sở hữu duy nhất.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // Pool khối trang. Lấy một khối ở hạng nhỏ nhất phù hợp, lấp đầy bằng đọc phân mảnh và đóng băng không sao chép;
  // khi hiển thị đóng băng bị hủy, khối được trả về, vùng trang khối nhàn rỗi được giải ánh xạ ở lần tỉa kế tiếp.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // Bộ tổ hợp dạng cho mượn. `read_exact` lấp đầy nguồn phân mảnh, `write_all` xả cạn đích phân mảnh,
  // `copy_managed_pooled` cho cửa sổ của trình đọc được quản lý đi qua cùng một khối hồ sơ.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

Xem demo đầy đủ có thể chạy tại [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Giao diện

### Bộ nhớ có căn chỉnh

Địa chỉ bắt đầu của `AlignedBuf` được căn chỉnh theo `ALIGN_4K` (4096 byte), cấu trúc chiếm 24 byte, dùng để đọc/ghi trực tiếp; nó độc quyền toàn bộ phân bổ, có thể di chuyển xuyên luồng, nhưng không chia sẻ byte có thể ghi.

- `try_with_cap` / `with_cap`: phân bổ `cap` byte, độ dài hiển thị bằng không; khi bố cục không thể biểu diễn, hàm trước trả về `BufError::CapOverflow`, hàm sau hoảng loạn (panic) trực tiếp.
- `with_zeroed`: phân bổ `cap` byte và khởi tạo bằng không, độ dài hiển thị bằng sức chứa.
- `from_slice`: phân bổ và sao chép `src`, độ dài hiển thị bằng độ dài lát cắt.
- `cap` / `len` / `is_empty`: sức chứa, độ dài hiển thị và kiểm tra rỗng.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: địa chỉ byte đầu và tiền tố hiển thị.
- `clear` / `truncate` / `set_len`: ẩn toàn bộ byte, cắt ngắn, điều chỉnh độ dài hiển thị; `set_len` là `unsafe`, bên gọi phải đảm bảo độ dài mới không vượt quá dung lượng.

Giá trị rỗng dùng con trỏ lơ lửng có địa chỉ `ALIGN_4K`, lát cắt độ dài không vẫn hợp lệ; `Deref`, `AsRef` và `AsMut` đều trỏ đến tiền tố hiển thị. Token `IoBuf` gồm địa chỉ, sức chứa và độ dài, `IoBufMut` còn trao toàn bộ sức chứa cho kernel.

### Bản xem gọn

`Slice<B>` lưu `start..end` phía trên bộ đệm tầng dưới, hai bộ dịch được nén thành `u32`, `Slice<Vec<u8>>` trên mục tiêu 64-bit chính xác 32 byte, trên mục tiêu 32-bit 20 byte, cắt lần nữa không phân bổ.

- `Slice::new` / `new_mut`: kiểm tra phạm vi theo tiền tố đã khởi tạo và sức chứa có thể ghi tương ứng; vượt giới hạn trả về `BufError::SliceOutOfBound`, khi dịch chuyển cuối không chứa được trong `u32` thì trả về `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: lấy lại hoặc mượn chủ sở hữu, hai hàm sau thoát khỏi bản xem.
- `start` / `end` / `range`: dịch chuyển tuyệt đối của bản xem trong vùng đệm nền.
- `flatten`: hợp nhất hai lớp hiển thị thành một lớp, bộ dịch tính theo bộ đệm ngoài cùng.
- `IoBufExt::try_slice` / `slice`: cắt bản xem cho từng vùng đệm chỉ đọc, `slice` hoảng loạn khi vượt giới hạn.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: cắt bản xem có thể ghi cho từng vùng đệm có thể ghi.

`Slice` triển khai `IoBuf`, `IoBufMut` và `SetLen`: khi tháo rời, di chuyển địa chỉ nền về điểm bắt đầu hiển thị, token giữ toàn bộ phân bổ, khi tái dựng thì theo token tái tạo cùng một bản xem.

### Vecto hai đoạn

`IoPair<A, B>` là bộ đôi của hai vùng đệm, trường công khai, một lần gọi có thể gửi hai đoạn.

- `new` / `into_inner`: bọc và lấy lại hai chủ sở hữu.
- `IoVecBuf`: `vec_len` luôn bằng 2, `total_len` là tổng hai độ dài đã khởi tạo, `into_raw_vec` ghi tối đa hai mục.
- `IoVecBufMut`: `total_cap` là tổng hai sức chứa, `into_raw_mut_vec` ghi tối đa hai mục có thể ghi, `set_vec_len` trước hết lấp đầy đoạn một rồi phân bổ đoạn hai.

Tháo rời vùng đệm thứ nhất trước, token do guard giữ; khi tháo rời thứ hai hoảng loạn, guard khôi phục vùng đệm thứ nhất, không rò rỉ cũng không giải phóng trùng.

### Chủ sở hữu địa phương

`LocalBuf` và `LocalBufMut` chỉ thuộc một nhân, bộ đếm tham chiếu đặt trong `Cell<u32>`, kiểu được đánh dấu không `Send` cũng không `Sync`.

`LocalBuf` có ba phương thức lưu trữ: dữ liệu không vượt quá `INLINE_CAP` (23 byte) được đặt ngay trong giá trị; dữ liệu tĩnh sử dụng lát cắt mượn `&'static [u8]`; dữ liệu lớn hơn được đặt trong khối dùng chung. Khối dùng chung có hai loại tiêu đề: khối thông thường đặt `RcShared` 16 byte và dữ liệu trong cùng một vùng cấp phát, còn tiêu đề tách rời `DetachedShared` được cấp phát riêng và trỏ tới một khối thô có kích thước chính xác. Chỉ `LocalBuf` triển khai `Clone`: dữ liệu nội tuyến được sao chép từng byte, dữ liệu tĩnh được dùng chung, còn khối dùng chung thì tăng bộ đếm tham chiếu lên một.

`LocalBuf` triển khai `Deref<Target = [u8]>` và `AsRef<[u8]>`, còn `LocalBufMut` bổ sung thêm `DerefMut` và `AsMut<[u8]>`.

- `INLINE_CAP`: giới hạn trên của dữ liệu nội tuyến, là hằng số 23.
- `new` / `from_static`: giá trị rỗng không phân bổ, tải tĩnh không sao chép.
- `copy_from_slice`: sao chép tải vào giá trị inline hoặc khối chung thường.
- `from_vec`: tải không vượt quá `INLINE_CAP` được sao chép inline; tải lớn hơn trực tiếp tiếp quản phân bổ heap của `Vec`, không sao chép cũng không phân bổ lại; vector rỗng được xử lý theo sao chép thường và tự giải phóng.
- `len` / `is_empty` / `as_slice`: byte hiển thị.
- `slice`: tải inline sao chép thành giá trị inline mới; tải tĩnh và khối chia sẻ chia sẻ không sao chép (zero-copy), khối chia sẻ tăng thêm một trước rồi di chuyển con trỏ.
- `split_to` / `split_off`: tại vị trí chỉ định chia đôi byte hiển thị, khối chia sẻ chỉ tăng tham chiếu và di chuyển con trỏ, tải inline sao chép tại chỗ.
- `try_into_mut`: chỉ thành công khi tải là khối chung thường hoặc khối đầu tách rời và `ref_cnt == 1`; inline, tĩnh, vẫn còn chủ sở hữu khác, và khối pool đều trả về nguyên trạng. Khối đầu tách rời đồng thời tách khỏi đầu, khôi phục thành bộ đệm có thể ghi không đầu theo địa chỉ cơ sở và dung lượng gốc. Khi thành công `len > 0` từ `ptr` đến cuối khối đều có thể ghi, `len == 0` trực tiếp thu hồi tiền tố.

`IoBuf::into_raw` của `LocalBuf` nâng tải inline khác rỗng lên khối chia sẻ trước, di chuyển token không làm địa chỉ giao cho kernel vô hiệu; inline rỗng trả về địa chỉ lơ lửng độ dài không. Token `LocalRaw` giữ nguyên giá trị gốc, `from_raw` lấy lại trực tiếp.

`LocalBufMut` không có đường dẫn inline, cũng không thực hiện `Clone`: `with_cap` khi `cap > 0` trực tiếp phân bổ khối trần không đầu đúng `cap` byte, không thêm bất kỳ đầu nào, nên yêu cầu 4 KiB trúng đúng lớp kích thước 4 KiB của bộ phân bổ; `cap == 0` cũng không phân bổ như `new`. Giải phóng độc quyền trực tiếp giải phóng khối trần.

- `new` / `with_cap` / `with_shared_cap`: tạo giá trị rỗng, cấp phát một khối thô có đúng `cap` byte, hoặc cấp phát cả tiêu đề dùng chung và dữ liệu trong một lần để lần gọi `freeze` tiếp theo có thể chuyển giao trực tiếp.
- `len` / `cap` / `is_empty` / `remaining_mut`: độ dài hiển thị, sức chứa, kiểm tra rỗng và phần còn lại có thể ghi.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: đọc/ghi byte hiển thị và điều chỉnh độ dài, `set_len` là `unsafe`.
- `clear`: ẩn tất cả byte, và khi là chủ sở hữu duy nhất thì đưa tiền tố trống ở đầu khối vào dung lượng; khối đầu tách rời đồng thời tách khỏi đầu, khôi phục về trạng thái không đầu.
- `reserve`: khi dung lượng còn lại đủ thì không phân bổ; là chủ sở hữu duy nhất và cả khối đủ dùng thì dời tiền tố về đầu khối và thu hồi tiền tố; nếu không thì phân bổ khối trần mới, dung lượng lấy giá trị lớn nhất của `len + additional`, `GROW_MIN` (64) và hai lần dung lượng cũ, sau đó sao chép tiền tố.
- `put_slice` / `put_u8`: đảm bảo không gian trước rồi thêm.
- `split_to_frozen` / `freeze`: đóng băng `at` byte đầu hoặc toàn bộ thành `LocalBuf` chỉ đọc, dùng chung cùng một khối với giá trị có thể thay đổi và phạm vi không chồng nhau; khối không đầu khi chia sẻ lần đầu được bổ sung đầu tách rời, `freeze` đối với tải không vượt quá `INLINE_CAP` chuyển sang sao chép inline và giải phóng khối trần.

`LocalMutRaw` là token giao cho kernel; `into_raw` của `LocalBufMut` giao tiền tố hiển thị, `into_raw_mut` giao toàn bộ sức chứa.

### Kích thước trang và căn chỉnh

`ALIGN_4K` (4096) chỉ là căn chỉnh tối thiểu cho I/O trực tiếp, không bằng trang cơ sở kernel: trang cơ sở của Apple Silicon là 16 KiB, một số arm64 Linux là 64 KiB. Chiều dài ánh xạ của `PageArena`, khoảng thu hồi của `discard_range` cũng như dịch chuyển `F_NOCACHE`/ghi trực tiếp của backend đều phải tính theo trang cơ sở.

- `page_byte`: trang cơ sở của tiến trình hiện tại, trên Unix do `sysconf(_SC_PAGESIZE)` phân tích; khi `feature = "std"` dùng `OnceLock` chỉ đệm một lần, build `no_std + alloc` tra cứu mỗi lần, không dùng `OnceLock`; Windows, Miri và máy trần lùi về `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`, I/O trực tiếp và truyền tải không bộ đệm cấp descriptor đều dùng cùng mức độ hạt này.
- `page_round_up` / `page_round_down`: làm tròn chiều dài lên/xuống đến trang cơ sở nguyên; khi làm tròn lên bị tràn thì bão hòa đến `usize::MAX`, khi cần phân bổ vẫn bị kiểm tra layout từ chối.
- `PageArena`: `try_new` làm tròn dung lượng lên đến trang cơ sở nguyên, `len` luôn là bội số nguyên của trang cơ sở; `discard_range` chỉ co lại trong đến trang cơ sở nguyên, khoảng vượt trang không làm hỏng dữ liệu con trang vẫn sống.

### Hồ sơ khối trang

`SizeClass` là năm cấp kích thước khối, `CLASS_CNT` bằng 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` tương ứng 1, 2, 4, 16 và 64 KB.
- `block_per_arena`: ba cấp đầu mỗi vùng khối trang có 64 khối, `K16` có 32 khối, `K64` có 16 khối.
- `arena_byte_len`: kích thước khối nhân số khối, luôn là bội số nguyên của 4KB.
- `for_size`: cấp nhỏ nhất chứa được kích thước đó, bằng không hoặc vượt 64 KB trả về `None`.

`PoolCfg` mô tả chính sách thu hồi, `new` mặc định không giữ vùng khối trang, thu hồi sau hai nhịp rảnh liên tiếp.

- `with_min_keep_arena` / `min_keep_arena`: số vùng khối trang tối thiểu giữ lại khi mỗi cấp ở trạng thái rảnh.
- `with_idle_tick_min` / `idle_tick_min`: bao nhiêu nhịp rảnh liên tiếp trước khi cho phép thu hồi.

`BufPool` trong lõi đơn giữ năm cấp vùng khối trang, mỗi vùng khối trang ánh xạ trực tiếp từ kernel, trạng thái khối nén vào bitmap `u64`: các bit khả dụng của 64 vùng khối trang đầu được inline trên bucket, phần dư đặt vào bitmap bổ sung. Phân bổ và trả về là đường dẫn nóng inline; khi trả về chỉ có vùng khối trang chuyển từ đầy sang có khối trống mới ghi bit khả dụng, các trường hợp khác không chạm bitmap. Trạng thái bucket đặt trong `UnsafeCell`, mỗi thao tác chỉ lấy một lần mượn độc quyền trong cùng một gọi và kết thúc ngay, vừa không phát sinh xung đột mượn, vừa không trả chi phí kiểm tra thời gian chạy của `RefCell`; `handle_cnt` đặt ở trường đầu của cấu trúc, chia sẻ dòng cache đầu với đếm `Rc` và trường nóng của bucket đầu, đường dẫn trả về đọc nó trước, sau đó quyết định có chạm trạng thái trống hay không.

- `new` / `with_cfg` / `cfg`: tạo hồ sơ và đọc hoặc đặt chính sách.
- `alloc` / `alloc_for`: cho mượn khối theo cấp chỉ định hoặc kích thước nhỏ nhất chứa được, hàm sau trả về `None` với kích thước không và siêu lớn.
- `trim_idle_rss`: nhận giá trị nanô-giây đơn điệu, ước tính mức cao bằng trung bình trượt có trọng số mũ nguyên (EWMA), hủy ánh xạ vùng khối trang nhàn rỗi hoặc loại bỏ tại chỗ các trang thường trú, đồng thời giải phóng các phần đầu đóng băng được đệm, trả về số lượng đã thu hồi.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: số khối đang hoạt động của một cấp hoặc toàn bộ các cấp, số vùng khối trang đã ánh xạ và số byte đã ánh xạ.
- Nhân bản chỉ tăng bộ đếm tay nắm; khi tay nắm cuối cùng được giải phóng, vùng khối trang rảnh hoàn toàn hủy ánh xạ ngay, vùng khối trang bận tự giải phóng khi khối cuối cùng được trả về.
- `PoolInner` triển khai `ReclaimHook`, `on_reclaim` của `BufPool` chuyển tiếp đến `trim_idle_rss`; tiêu chí của `has_reclaim` nhất quán với lượng dư ổn định của `trim_idle_rss`, các vùng trang được giữ ổn định và đã loại bỏ trang thường trú không được tính là có thể thu hồi, vòng lặp nhàn rỗi có thể ngủ sâu.
- `reclaim_weak`: trả về `Weak<dyn ReclaimHook>` liên kết trạng thái pool chia sẻ. Móc cựa sống cùng vùng khối trang, trình điều khiển đăng ký móc thu hồi không cần giữ thêm `Rc<BufPool>` chỉ tồn tại cho `Weak`.

`PooledBuf` là khối có thể ghi được cho mượn, hủy, đóng băng hoặc giải phóng token đều trả khối về vùng khối trang.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: độ dài hiển thị, kích thước khối, cấp và điều chỉnh độ dài.
- `as_slice` / `as_mut_slice` / `set_len`: byte hiển thị và điều chỉnh độ dài `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: chế độ xem chưa khởi tạo của toàn bộ khối cùng địa chỉ byte đầu, không bị `len` cắt ngắn; bên gọi giữ headroom/tailroom vẫn có thể truy cập trực tiếp bất kỳ độ lệch nào khi `len` bằng không, không cần tự lưu địa chỉ cơ sở. `as_uninit_mut` là phương thức `unsafe`, bên gọi phải đảm bảo tiền tố hiển thị luôn ở trạng thái đã khởi tạo.
- `open_mut`: Mở rộng độ dài hiển thị đến `offset + need` theo nhu cầu và trả về lát cắt có thể ghi, bỏ qua việc đặt zero lặp trên các khối đã khởi tạo toàn bộ; chỉ khi từng làm hỏng ngữ nghĩa toàn khối qua view chưa khởi tạo mới đặt zero vùng chưa ghi ở phần đuôi theo nhu cầu.
- `freeze`: đóng băng các byte hiển thị thành `LocalBuf`, thay phần đầu bằng header khối có callback giải phóng tùy chỉnh; header được lấy từ bộ đệm trong pool, khi chế độ xem cuối cùng hủy cấu trúc sẽ trả về và đệm lại, ở trạng thái ổn định cả đóng băng lẫn giải phóng đều không phân bổ. Ngay cả khi toàn bộ pool handle đã giải phóng, khối vẫn được trả về đúng vùng khối trang, giá trị rỗng trả về trực tiếp.
- Triển khai `IoBuf`, `IoBufMut` và `SetLen`; token `PooledRaw` giữ toàn bộ khối.

### Bộ tổ hợp

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` và `WriteAtRentExt` được triển khai tự động cho mọi luồng tương ứng, trả về `impl Future` gốc, không đóng gói (boxing).

- `read_exact`: điền đầy `0..buf_cap()`; lượt đầu trực tiếp đưa buffer cho stream, không bọc `Slice`, điền đầy là trả về, chỉ đọc một phần hoặc `Interrupted` mới vào vòng lặp tiếp tục; dung lượng bằng không thành công ngay, vượt quá `u32::MAX` bị từ chối trước khi giao; nguồn kết thúc sớm báo `UnexpectedEof`, stream thu nhỏ buffer báo `InvalidData`.
- `write_all`: ghi ra toàn bộ tiền tố đã khởi tạo; lượt đầu cũng trực tiếp giao buffer, ghi xong một lần là trả về; bên nhận không chấp nhận byte nào báo `WriteZero`.
- `write_vec_all`: ghi xong toàn vector theo `total_len`, sau ghi một phần, con trỏ bên trong ẩn các byte đã chấp nhận, vòng tiếp theo tiếp tục từ vị trí đúng; trả về `(kết quả, số byte đã chấp nhận, vector gốc)`, thất bại vẫn cho tiền tố đã ghi, bên gọi dựa vào đó để xác định có thể phát lại cả đoạn hay không.
- `write_pair_all`: thông qua `IoPair` nộp một lần hai đoạn vùng đệm; nếu lớp truyền tải chưa chấp nhận bất kỳ byte nào và từ chối ghi phân tán-tập hợp bằng `Unsupported`, sẽ tự động chuyển về hai lần `write_all` tuần tự và hoàn trả nguyên vẹn hai vùng đệm.
- `read_exact_at`: đọc có định vị liên tục từ `off` với `&self`, dịch chuyển tiến cùng tiến độ; tổng dịch chuyển vượt `u64` báo `BufError::OffsetOverflow`.
- `write_all_at`: ghi toàn bộ tiền tố đã khởi tạo tại vị trí chỉ định thông qua `&self`, cho phép ghi đồng thời vào các đoạn không giao nhau trên cùng một handle.

Khi các phương thức gặp lỗi, vùng đệm được trả lại cùng lỗi.

### Sao chép có quản lý

`copy_managed` và `copy_managed_pooled` ghi cửa sổ mỗi lần cho mượn của bộ đọc có quản lý vào đầu ra, trước tiên sao chép cửa sổ vào vùng đệm tạm, rồi `consume` loại bỏ, sau đó mới gửi ghi, do đó đầu ra không mượn vòng đệm của bộ đọc.

- Cả hai dùng chung cùng một vòng lặp: chỉ thu nhận lại khi dung lượng đệm tạm không đủ cho cửa sổ hiện tại, không thì tái sử dụng; cửa sổ trước tiên sao chép thô vào đệm tạm và `set_len`, sau đó `consume` giải nhiệm.
- `copy_managed`: vòng đầu phân bổ đệm tạm `LocalBufMut` không đầu cố định 64 KB.
- `copy_managed_pooled`: vòng đầu lấy từ hồ sơ khối nhỏ nhất chứa được theo kích thước cửa sổ, cửa sổ lớn dần tối đa lên `K64`, vượt mọi cấp báo `InvalidInput`; khối đệm tạm từ hồ sơ, thất bại hoặc hủy bỏ trả về ngay.
- Cả hai đều trả về tổng số byte đầu ra chấp nhận, đếm vượt `u64` báo `InvalidData`.

Khác biệt giữa hai chỉ ở nguồn vùng đệm tạm: hàm trước tự tạo khối heap, hàm sau tái sử dụng khối hồ sơ.

### Đặc tính và cổng biên dịch

Mặc định bật `std`; tắt thì biên dịch bằng `#![no_std]` + `alloc`, có thể dùng trên các mục tiêu không hệ điều hành như `aarch64-unknown-none`, `x86_64-unknown-none`.

- `default = ["std"]`: giữ hành vi máy chủ không đổi.
- `std`: chỉ thêm chuyển đổi cho `std::io::Error`, đồng thời pass-through `hio_trait/std` và `thiserror/std`.
- Phụ thuộc `libc` của Unix tắt đặc tính mặc định, build `#![no_std]` với `--no-default-features` nhờ đó khả dụng.

Không có `std`, `BufError` vẫn chuyển được sang `hio_trait::IoError`, chỉ chuyển đổi sang `std::io::Error` bị cổng hóa. Phân bổ khối trang trên mục tiêu máy trần đi qua `alloc_zeroed` của bộ phân bổ toàn cục, giải phóng qua `dealloc`, `discard_chunk` trả về `false`.

### Lỗi

`BufError` có ba biến thể `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` và `OffsetOverflow { off, delta }`. Khi bật `std`, chuyển đổi sang `io::Error` thống nhất ánh xạ đến `InvalidInput`; mọi tổ hợp đặc tính đều chuyển được sang `hio_trait::IoError`.

## Chi tiết đánh giá hiệu năng

${ ./bench/detail.md }
