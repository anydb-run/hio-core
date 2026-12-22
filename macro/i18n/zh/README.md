# hio_macro

hio 的过程宏 crate，把 `async fn` 装配成可直接运行的入口或测试。

宏在编译期解析属性与函数签名，展开为同步包装函数：内部保留原异步函数体，外部按核心数与执行模式构建运行时并驱动它。属性或签名不合法时，宏在出错的词元位置生成 `compile_error!`。

## 核心特点

- 不引入外部宏库：词法分析与递归下降解析只使用标准库 `proc_macro`，不依赖 `syn`、`quote` 等库。
- 解析器可独立测试：`src/parse/` 以泛型抽象跨度与原始词元，测试位于 `tests/parse.rs`，脱离 `proc_macro` 服务器运行。
- 编译期属性解析：`core_cnt`、`mode`、`mock`、`crate` 逐项校验，重复、未知或取值非法的属性都在对应词元上报错。
- 单核与对称多核：`master` 在一个协调核心上驱动 future 并原样返回结果；`each` 为每个核心各跑一份 future，汇总各核心结果。
- 模拟驱动测试：`mock = true` 改用确定性 `hio_mock::MockDriver`，测试可在不触碰操作系统调度器的情况下运行。

## 文件布局

- `src/lib.rs`：`main` 与 `test` 两个属性宏入口，以及词元保留、代码片段发射与展开逻辑。
- `src/parse/`：纯 Rust 递归下降解析器。`mod.rs` 定义词元模型与共用辅助，`attr.rs` 解析属性参数，`item.rs` 解析 `async fn`；对外给出属性配置 `AttrCfg`、函数描述 `FnSpec` 与带跨度的错误 `ParseErr`。

## 使用与接口

`#[hio::main]` 与 `#[hio::test]` 由 [hio](https://docs.rs/hio) 门面 crate 在默认启用的 `macro` 特性下重导出；也可直接写 `hio_macro::main`、`hio_macro::test`。

两者都只能修饰 `async fn`，至多接受一个上下文参数，不接受泛型参数、`where` 子句、`self` 接收者，以及 `const`、`unsafe`、`extern` 修饰。

`#[hio::test]` 在缺少 `#[test]` 时自动补上，并保留调用方已有的属性与可见性，因此 `#[should_panic]` 仍然生效。

### 属性参数

- `core_cnt = N`：正整数核心数，支持十进制、`0x`、`0o`、`0b` 前缀与下划线分隔；仅用于 `mode = "each"`，`master` 下写 `N` 直接报错。
- `core_cnt = "all"`：使用平台拓扑允许的全部逻辑核心。仅用于 `mode = "each"`，`master` 下直接报错。
- `core_cnt = "p_core"`：优先使用性能核；没有性能核时退回全部允许核心。`master` 只用它决定绑定核，核心数始终为 1。
- `mode = "master"`：默认模式。一个协调核心驱动一个 future，原样返回其返回值。
- `mode = "each"`：每个核心各跑一份 future，全部成功时返回 0 号核心的值。返回类型路径以 `Result` 结尾时，按核心顺序返回首个错误。`Result<T, E>` 与 `Result::<T, E>` 都能识别，也支持原始标识符 `r#Result`。宏不解析类型别名。
- `mock = true` 或裸写 `mock`：仅用于 `#[hio::test]`，改用 `hio_mock::MockDriver`，测试 crate 需直接依赖 [hio_mock](https://docs.rs/hio_mock)。不能与 `mode = "each"` 或 `core_cnt` 同时使用。
- `mock = false`：显式关闭模拟驱动，使用平台运行时。
- `crate = <标识符>`：`hio` 门面 crate 以别名导入时，指定实际标识符。

### 单核入口

```rust
use std::io;

// 默认 master 模式：一个协调核心驱动 future，返回值原样传出
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### 对称多核

```rust
use std::io;

use hio::CoreCtx;

// 4 个核心各跑一份；返回 0 号核心的值，任一核心出错则整体出错
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### 模拟驱动测试

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// 在确定性驱动上运行，参数为 Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### 每核测试

```rust
use hio::CoreCtx;

// 每个核心各跑一份；CoreCtx 提供 core_idx、cpu 与 driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
