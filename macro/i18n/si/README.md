# hio_macro

hio process macro crate එක; `async fn` එකක් සෘජුව run කරගත හැකි entry point හෝ test ලෙස assemble කරයි.

macro එක compile-time දී attributes සහ function signatures parse කර sync wrapper function ලෙස expand කරයි: internal දී original async function body එක preserve කරන අතර, external දී core count සහ execution mode අනුව runtime build කර ධාවනය කරයි. attribute හෝ signature අවලංගු වූ විට, macro එක error token position එකේදී `compile_error!` ජනනය කරයි.

## ප්‍රධාන ලක්ෂණ

- external macro libraries අවශ්‍ය නොවේ: lexical analysis සහ recursive descent parsing සඳහා standard library `proc_macro` පමණක් භාවිතා කරන අතර, `syn`, `quote` වැනි libraries වලට depend කර නොමැත.
- parser එක ඉවර වෙමින් test කළ හැක: `src/parse/` generic හරහා spans සහ raw tokens abstract කරයි; tests `tests/parse.rs` හි පවතී, `proc_macro` server නොමැතිව execute වේ.
- compile-time attribute parsing: `core_cnt`, `mode`, `mock`, `crate` එකින් එක validate කරන අතර, duplicate, unknown හෝ invalid value attributes සියල්ල corresponding token position එකේදී error වේ.
- single-core සහ SMP: `master` mode එක coordinated core එකකින් future drive කර original return value එක දෙයි; `each` mode එක සෑම core එකකම future එකක් run කර සියලු core results එකතු කරයි.
- mock driver test: `mock = true` වූ විට deterministic `hio_mock::MockDriver` භාවිතා කරයි; test OS scheduler එක ස්පර්ශ නොකර execute වේ.

## File layout

- `src/lib.rs`: `main` සහ `test` attribute macro entries දෙක, token preservation, code snippet emission සහ expansion logic.
- `src/parse/`: pure Rust recursive descent parser. `mod.rs` token model සහ shared helpers define කරයි; `attr.rs` attribute parameters parse කරයි; `item.rs` `async fn` parse කරයි; external API ලෙස `AttrCfg` (attribute config), `FnSpec` (function description), සහ span-annotated `ParseErr` ලබා දේ.

## Usage සහ interface

`#[hio::main]` සහ `#[hio::test]` [hio](https://docs.rs/hio) facade crate එකෙන් default-enabled `macro` feature යටතේ re-export වේ; `hio_macro::main`, `hio_macro::test` සෘජුව ලිවිය හැක.

දෙකම `async fn` පමණක් annotate කළ හැක; context parameter එකක් පමණක් allow කරන අතර, generic parameters, `where` clauses, `self` receiver, `const`, `unsafe`, `extern` modifiers පිළිගැනුණු නොමැත.

`#[hio::test]` `#[test]` නොමැති විට automatic ලෙස එකතු කරන අතර, caller වල existing attributes සහ visibility පවත්වා ගනී; එබැවින් `#[should_panic]` තවමත් effective වේ.

### Attribute parameters

- `core_cnt = N`：ධන පූර්ණ සංඛ්‍යාවක් වන කෝර් සංඛ්‍යාව, දශම, `0x`, `0o`, `0b` පූර්වප්‍රකාශක සහ අඩංකුව වෙන්කිරීම් සඳහා සහාය දක්වයි; `mode = "each"` සඳහා පමණක් භාවිතා කළ හැක, `master` යටතේ `N` ලියන්නේ නම් කෙළින්ම දෝෂයක් ඇති වේ.
- `core_cnt = "all"`：වේදිකා ටොපොලොජියට අනුකූලව භාවිතා කළ හැකි සියලුම තාර්කික කෝර් භාවිතා කරයි. `mode = "each"` සඳහා පමණක් භාවිතා කළ හැක, `master` යටතේ කෙළින්ම දෝෂයක් ඇති වේ.
- `core_cnt = "p_core"`: performance cores ප්‍රමුඛව භාවිතා කරයි; performance cores නොමැති විට allowed cores සියල්ලට fallback කරයි. `master` mode එක binding core තීරණය කිරීමට මිනිසි වේ; core count සෑම විටම 1 වේ.
- `mode = "master"`: default mode. coordinated core එකකින් future එකක් drive කර original return value එක දෙයි.
- `mode = "each"`: සෑම core එකකම future එකක් run කර core 0 හි value එක return කරයි. return type literal `Result<...>` වූ විට, යම් core එකක් `Err` return කළේ නම් සම්පූර්ණ result එකේදී error එක return වේ; type aliases recognition වලට include නොවේ.
- `mock = true` හෝ bare `mock`: `#[hio::test]` සඳහා පමණක්; `hio_mock::MockDriver` භාවිතා කරයි; test crate එක [hio_mock](https://docs.rs/hio_mock) එකට direct dependency විය යුතුයි. `mode = "each"` හෝ `core_cnt` එකට simultaneously භාවිතා කළ නොහැක.
- `mock = false`: mock driver explicit ලෙස disable කර platform runtime භාවිතා කරයි.
- `crate = <identifier>`: `hio` facade crate එක alias මගින් import කර ඇති විට, actual identifier එක සඳහන් කරයි.

### Single-core entry

```rust
use std::io;

// Default master mode: coordinated core එකකින් future drive කර return value original state එකෙන් පිටතට යයි
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Symmetric multi-core

```rust
use std::io;

use hio::CoreCtx;

// Cores 4 කින් එකක් එකක් run කරයි; core 0 හි value return කරයි, කුරුකි core එකක error එකක් නම් සම්පූර්ණ result error වේ
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### අනුකරණ ධාවක පරීක්ෂණය

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// deterministic driver මත execute වේ; parameter එක `Rc<MockDriver>` වේ
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Per-core test

```rust
use hio::CoreCtx;

// සෑම core එකකම future එකක් run කරයි; `CoreCtx` `core_idx`, `cpu` සහ `driver()` ලබා දේ
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
