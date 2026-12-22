# hio_macro

hio 的過程宏 crate，把 `async fn` 裝配成可直接運行的入口或測試。

宏在編譯期解析屬性與函數簽名，展開為同步包裝函數：內部保留原異步函數體，外部按核心數與執行模式構建運行時並驅動它。屬性或簽名不合法時，宏在出錯的詞元位置生成 `compile_error!`。

## 核心特點

- 不引入外部宏庫：詞法分析與遞迴下降解析只使用標準庫 `proc_macro`，不依賴 `syn`、`quote` 等庫。
- 解析器可獨立測試：`src/parse/` 以泛型抽象跨度與原始詞元，測試位於 `tests/parse.rs`，脫離 `proc_macro` 伺服器運行。
- 編譯期屬性解析：`core_cnt`、`mode`、`mock`、`crate` 逐項校驗，重複、未知或取值非法的屬性都在對應詞元上報錯。
- 單核與對稱多核：`master` 在一個協調核心上驅動 future 並原樣返回結果；`each` 為每個核心各跑一份 future，匯總各核心結果。
- 模擬驅動測試：`mock = true` 改用確定性 `hio_mock::MockDriver`，測試可在不觸碰作業系統調度器的情況下運行。

## 文件布局

- `src/lib.rs`：`main` 與 `test` 兩個屬性宏入口，以及詞元保留、程式碼片段發射與展開邏輯。
- `src/parse/`：純 Rust 遞迴下降解析器。`mod.rs` 定義詞元模型與共用輔助，`attr.rs` 解析屬性參數，`item.rs` 解析 `async fn`；對外給出屬性配置 `AttrCfg`、函數描述 `FnSpec` 與帶跨度的錯誤 `ParseErr`。

## 使用與介面

`#[hio::main]` 與 `#[hio::test]` 由 [hio](https://docs.rs/hio) 門面 crate 在預設啟用的 `macro` 特性下重匯出；也可直接寫 `hio_macro::main`、`hio_macro::test`。

兩者都只能修飾 `async fn`，至多接受一個上下文參數，不接受泛型參數、`where` 子句、`self` 接收者，以及 `const`、`unsafe`、`extern` 修飾。

`#[hio::test]` 在缺少 `#[test]` 時自動補上，並保留呼叫方已有的屬性與可見性，因此 `#[should_panic]` 仍然生效。

### 屬性參數

- `core_cnt = N`：正整數核心數，支援十進制、`0x`、`0o`、`0b` 前綴與底線分隔；僅用於 `mode = "each"`，`master` 下寫 `N` 直接報錯。
- `core_cnt = "all"`：使用平台拓撲允許的全部邏輯核心。僅用於 `mode = "each"`，`master` 下直接報錯。
- `core_cnt = "p_core"`：優先使用效能核；沒有效能核時退回全部允許核心。`master` 只用它決定綁定核，核心數始終為 1。
- `mode = "master"`：預設模式。一個協調核心驅動一個 future，原樣返回其返回值。
- `mode = "each"`：每個核心各跑一份 future，返回 0 號核心的值。返回類型為字面 `Result<...>` 時，任一核心返回 `Err` 即整體返回該錯誤；類型別名不參與識別。
- `mock = true` 或裸寫 `mock`：僅用於 `#[hio::test]`，改用 `hio_mock::MockDriver`，測試 crate 需直接依賴 [hio_mock](https://docs.rs/hio_mock)。不能與 `mode = "each"` 或 `core_cnt` 同時使用。
- `mock = false`：顯式關閉模擬驅動，使用平台運行時。
- `crate = <標識符>`：`hio` 門面 crate 以別名匯入時，指定實際標識符。

### 單核入口

```rust
use std::io;

// 預設 master 模式：一個協調核心驅動 future，返回值原樣傳出
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### 對稱多核

```rust
use std::io;

use hio::CoreCtx;

// 4 個核心各跑一份；返回 0 號核心的值，任一核心出錯則整體出錯
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### 模擬驅動測試

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// 在確定性驅動上運行，參數為 Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### 每核測試

```rust
use hio::CoreCtx;

// 每個核心各跑一份；CoreCtx 提供 core_idx、cpu 與 driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
