# hio_macro

crate macro quy trình của hio, đóng gói `async fn` thành điểm vào hoặc test chạy được trực tiếp.

Macro phân tích thuộc tính và chữ ký hàm ở giai đoạn biên dịch, triển khai thành hàm bọc đồng bộ: bên trong giữ nguyên thân hàm bất đồng bộ gốc, bên ngoài xây dựng runtime và điều khiển nó theo số nhân và chế độ thực thi. Khi thuộc tính hoặc chữ ký không hợp lệ, macro sinh `compile_error!` tại vị trí token có lỗi.

## Đặc điểm cốt lõi

- Không đưa vào thư viện macro bên ngoài: phân tích từ vựng và phân tích tự hồi quy chỉ dùng thư viện chuẩn `proc_macro`, không phụ thuộc các thư viện như `syn`, `quote`.
- Parser có thể test độc lập: `src/parse/` trừu tượng hóa span và token gốc bằng generic, test nằm ở `tests/parse.rs`, chạy độc lập khỏi máy chủ `proc_macro`.
- Phân tích thuộc tính ở giai đoạn biên dịch: `core_cnt`, `mode`, `mock`, `crate` được xác nhận từng mục, các thuộc tính trùng lặp, không xác định hoặc giá trị không hợp lệ đều báo lỗi tại token tương ứng.
- Đơn nhân và đa nhân đối xứng: `master` điều khiển future trên một nhân điều phối và trả về nguyên kết quả; `each` chạy một bản future cho mỗi nhân, tổng hợp kết quả từ các nhân.
- Test driver mô phỏng: `mock = true` chuyển sang `hio_mock::MockDriver` xác định, test có thể chạy mà không đụng đến bộ lịch trình của hệ điều hành.

## Bố cục tệp

- `src/lib.rs`: hai lối vào macro thuộc tính `main` và `test`, cùng logic giữ token, phát đoạn mã và triển khai.
- `src/parse/`: parser tự hồi quy thuần Rust. `mod.rs` định nghĩa mô hình token và hàm phụ dùng chung, `attr.rs` phân tích tham số thuộc tính, `item.rs` phân tích `async fn`; cung cấp ra ngoài cấu hình thuộc tính `AttrCfg`, mô tả hàm `FnSpec` và lỗi kèm span `ParseErr`.

## Sử dụng và giao diện

`#[hio::main]` và `#[hio::test]` được crate facade [hio](https://docs.rs/hio) tái xuất dưới đặc tính `macro` được bật mặc định; cũng có thể viết trực tiếp `hio_macro::main`, `hio_macro::test`.

Cả hai chỉ có thể trang trí `async fn`, nhận tối đa một tham số ngữ cảnh, không chấp nhận tham số generic, mệnh đề `where`, người nhận `self`, cũng như các từ khóa trang trí `const`, `unsafe`, `extern`.

`#[hio::test]` tự động bổ sung khi thiếu `#[test]`, và giữ nguyên các thuộc tính cùng khả năng nhìn thấy có sẵn của người gọi, do đó `#[should_panic]` vẫn có hiệu lực.

### Tham số thuộc tính

- `core_cnt = N`: Số lõi là số nguyên dương, hỗ trợ tiền tố thập phân, `0x`, `0o`, `0b` và dấu phân cách gạch dưới; chỉ dùng cho `mode = "each"`, nếu viết `N` ở chế độ `master` sẽ báo lỗi trực tiếp.
- `core_cnt = "all"`: Sử dụng tất cả các lõi logic mà cấu trúc nền tảng cho phép. Chỉ dùng cho `mode = "each"`, nếu dùng ở chế độ `master` sẽ báo lỗi trực tiếp.
- `core_cnt = "p_core"`: ưu tiên dùng nhân hiệu năng; khi không có nhân hiệu năng thì dùng lại toàn bộ nhân cho phép. `master` chỉ dùng nó để quyết định nhân gắn, số nhân luôn là 1.
- `mode = "master"`: chế độ mặc định. Một nhân điều phối điều khiển một future, trả về giá trị trả về nguyên vẹn.
- `mode = "each"`: mỗi nhân chạy một bản future, trả về giá trị của nhân 0. Khi kiểu trả về là `Result<...>` trực tiếp, bất kỳ nhân nào trả về `Err` sẽ khiến toàn bộ trả về lỗi đó; alias kiểu không được nhận diện.
- `mock = true` hoặc viết trần `mock`: chỉ dùng cho `#[hio::test]`, chuyển sang `hio_mock::MockDriver`, crate test cần trực tiếp phụ thuộc [hio_mock](https://docs.rs/hio_mock). Không thể dùng đồng thời với `mode = "each"` hoặc `core_cnt`.
- `mock = false`: tắt driver mô phỏng rõ ràng, sử dụng runtime của nền tảng.
- `crate = <định_danh>`: khi crate facade `hio` được import với alias, chỉ định định danh thực tế.

### Điểm vào đơn nhân

```rust
use std::io;

// Chế độ master mặc định: một nhân điều phối điều khiển future, giá trị trả về được truyền ra nguyên vẹn
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Đa nhân đối xứng

```rust
use std::io;

use hio::CoreCtx;

// 4 nhân, mỗi nhân chạy một bản; trả về giá trị của nhân 0, bất kỳ nhân nào lỗi thì toàn bộ lỗi
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Test driver mô phỏng

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Chạy trên driver xác định, tham số là Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Test theo từng nhân

```rust
use hio::CoreCtx;

// Mỗi nhân chạy một bản; CoreCtx cung cấp core_idx, cpu và driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
