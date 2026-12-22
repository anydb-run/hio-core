# hio_macro

A procedural-macro crate for hio that assembles `async fn` into a directly runnable entry point or test.

The macro parses attributes and function signatures at compile time and expands into a synchronous wrapper: internally it preserves the original async body, externally it builds a runtime based on core count and execution mode and drives it. When an attribute or signature is invalid, the macro emits `compile_error!` at the offending token.

## Core Features

- No external macro libraries: lexical analysis and recursive-descent parsing rely solely on the standard-library `proc_macro`; no dependency on `syn`, `quote`, or similar crates.
- The parser is independently testable: `src/parse/` abstracts spans and raw tokens through generics; tests live in `tests/parse.rs` and run without the `proc_macro` server.
- Compile-time attribute parsing: `core_cnt`, `mode`, `mock`, and `crate` are validated individually; duplicate, unknown, or invalid-value attributes produce errors at the corresponding token.
- Single-core and symmetric multiprocessing: `master` drives the future on one coordinating core and returns the result as-is; `each` runs one copy of the future per core and aggregates results across all cores.
- Mock-driven testing: `mock = true` switches to the deterministic `hio_mock::MockDriver`, allowing tests to run without touching the OS scheduler.

## File Layout

- `src/lib.rs`: the two attribute-macro entry points for `main` and `test`, plus token preservation, code-snippet emission, and expansion logic.
- `src/parse/`: a pure-Rust recursive-descent parser. `mod.rs` defines the token model and shared helpers; `attr.rs` parses attribute arguments; `item.rs` parses `async fn`; the public API exposes the attribute config `AttrCfg`, the function description `FnSpec`, and spanned errors `ParseErr`.

## Usage & Interface

`#[hio::main]` and `#[hio::test]` are re-exported by the [hio](https://docs.rs/hio) facade crate under the `macro` feature (enabled by default); you can also write `hio_macro::main` or `hio_macro::test` directly.

Both may only annotate `async fn`, accept at most one context parameter, and reject generic parameters, `where` clauses, `self` receivers, and `const`, `unsafe`, or `extern` modifiers.

`#[hio::test]` automatically adds `#[test]` when it is missing, preserves the caller's existing attributes and visibility, so `#[should_panic]` still takes effect.

### Attribute Arguments

- `core_cnt = N`: positive integer number of cores; supports decimal, `0x`, `0o`, and `0b` prefixes and underscore separators; only for `mode = "each"`; under `master`, specifying `N` directly raises an error.
- `core_cnt = "all"`: use all logical cores allowed by the platform topology. Only for `mode = "each"`; under `master`, it directly raises an error.
- `core_cnt = "p_core"`: prefer performance cores; fall back to all permitted cores when none are available. In `master` mode it only determines the pinned core; the core count stays 1.
- `mode = "master"`: the default mode. A single coordinating core drives the future and returns its value as-is.
- `mode = "each"`: Runs one future per core and returns the value from core 0 when all succeed. If the return type path ends with `Result`, it returns the first error in core order. Both `Result<T, E>` and `Result::<T, E>` are recognized, and the raw identifier `r#Result` is also supported. The macro does not resolve type aliases.
- `mock = true` or bare `mock`: exclusive to `#[hio::test]`; switches to `hio_mock::MockDriver`; the test crate must directly depend on [hio_mock](https://docs.rs/hio_mock). Cannot be combined with `mode = "each"` or `core_cnt`.
- `mock = false`: explicitly disables the mock driver and uses the platform runtime.
- `crate = <identifier>`: specifies the actual identifier when the `hio` facade crate is imported under an alias.

### Single-Core Entry

```rust
use std::io;

// Default master mode: one coordinating core drives the future; the return value passes through unchanged
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Symmetric Multiprocessing

```rust
use std::io;

use hio::CoreCtx;

// 4 cores each run one copy; returns core 0's value; any core error makes the whole result an error
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Mock-Driven Test

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Runs on a deterministic driver; the parameter is Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Per-Core Test

```rust
use hio::CoreCtx;

// Each core runs one copy; CoreCtx provides core_idx, cpu, and driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
