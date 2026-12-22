# hio_macro

Procedural macro crate ng hio na nag-a-assemble ng `async fn` upang maging direktang tinatakbo na entry point o test.

Ang macro ay nag-a-parse ng mga attributes at function signatures sa compile time, at nag-e-expand sa isang synchronous wrapper function: sa loob, pinapanatili ang orihinal na async function body; sa labas, binubuo ang runtime batay sa bilang ng core at execution mode, at pinapatakbo ito. Kapag hindi valid ang attribute o signature, ginagawa ng macro ang `compile_error!` sa posisyon ng salabuhing token.

## Mga Pangunahing Katangian

- Hindi ibinubulong ang anumang external macro library: ang lexical analysis at recursive descent parsing ay gumagamit lamang ng standard library na `proc_macro`, walang dependency sa `syn`, `quote`, atbp.
- Maaaring i-test nang hiwalay ang parser: ang `src/parse/` ay gumagamit ng generics upang i-abstract ang spans at raw tokens; ang mga test ay nasa `tests/parse.rs`, at tinatawag nang walang kinalabanan ang `proc_macro` server.
- Compile-time attribute parsing: ang `core_cnt`, `mode`, `mock`, `crate` ay isina-isang validatin. Ang duplicate, unknown, o may hindi valid na halimulang attribute ay may error sa korespondeng token.
- Single-core at symmetric multi-core: ang `master` ay nagmamadla ng future sa isang coordinating core at binababalik ang result as-is; ang `each` ay nagpapatupad ng isang kopya ng future sa bawat core, at nakolektahan ang mga resulta mula sa bawat core.
- Mock driver testing: ang `mock = true` ay pumipili ng deterministic na `hio_mock::MockDriver`, kaya maaaring tumakbo ang test nang hindi pinapatakbo ang OS scheduler.

## Pagkakahanap ng mga File

- `src/lib.rs`: dalawang attribute macro entry point, `main` at `test`, at ang token preservation, code snippet emission, at expansion logic.
- `src/parse/`: isang pure Rust na recursive descent parser. Ang `mod.rs` ay nagdedalhan sa token model at shared helpers; ang `attr.rs` ay nag-a-parse ng mga attribute parameters; ang `item.rs` ay nag-a-parse ng `async fn`; sa labas, inilalabas ang attribute configuration na `AttrCfg`, function description na `FnSpec`, at may-span na error na `ParseErr`.

## Paggamit at Interface

Ang `#[hio::main]` at `#[hio::test]` ay re-exported ng [hio](https://docs.rs/hio) facade crate sa `macro` feature na naka-enable sa default; maaari ring direktang isulat ang `hio_macro::main`, `hio_macro::test`.

Pareho lamang silang makadekor sa `async fn`, tumatanggap ng hanggang isang context parameter lamang, at hindi tumatanggap ng generic parameters, `where` clauses, `self` receivers, o `const`, `unsafe`, `extern` modifiers.

Ang `#[hio::test]` ay awtomatikong nagdadagdag ng `#[test]` kapag wala ito, at pinapanatili ang mga umiiral na attributes at visibility ng caller, kaya patuloy na epektibo ang `#[should_panic]`.

### Mga Parametro ng Attribute

- `core_cnt = N`: Positibong integer na bilang ng core; sumusuporta sa decimal, `0x`, `0o`, `0b` prefix at underscore bilang separator; para lamang sa `mode = "each"`, pag-isusulat ang `N` sa ilalim ng `master`, agad na magdudulot ng error.
- `core_cnt = "all"`: Gumagamit ng lahat ng logical na core na pinahihintulutan ng topology ng platform. Para lamang sa `mode = "each"`, sa ilalim ng `master`, agad na magdudulot ng error.
- `core_cnt = "p_core"`: pinipilih muna ang performance cores; kapag walang performance core, bumabalik sa lahat ng pinapayag na cores. Ang `master` ay gumagamit nito lamang upang malaman ang bound core; ang core count ay palaging 1.
- `mode = "master"`: default mode. Isang coordinating core ang nagmamadla ng isang future, at binababalik ang return value nito as-is.
- `mode = "each"`: bawat core ay nagpapatupad ng isang kopya ng future, at binababalik ang halong core 0. Kapag ang return type ay literal na `Result<...>`, kahit isang core lang na bumalik `Err` ay ang buong resulta ay nagbabalik ng error na iyon; ang type alias ay hindi kinukunsidera sa pagkilala.
- `mock = true` o walang parameter na `mock`: para sa `#[hio::test]` lamang, pumipili ng `hio_mock::MockDriver`; ang test crate ay dapat direktang may dependency sa [hio_mock](https://docs.rs/hio_mock). Hindi maaaring gamitin nang sabay ang `mode = "each"` o `core_cnt`.
- `mock = false`: eksplisit na pinapadala ang mock driver, gumagamit ng platform runtime.
- `crate = <identifier>`: kapag ang `hio` facade crate ay imported gamit ang alias, ito ay nagpapakilala ng actual identifier.

### Single-Core Entry

```rust
use std::io;

// Default na master mode: isang coordinating core ang nagmamadla ng future; ang return value ay pinalabas as-is
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Symmetric Multi-Core

```rust
use std::io;

use hio::CoreCtx;

// 4 cores, bawat isa ay may sariling kopya; binababalik ang halong core 0, kahit isang core na may error ay ang buong resulta ay may error
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Mock Driver Test

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Tumutakbo sa deterministic driver; ang parameter ay Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Per-Core Test

```rust
use hio::CoreCtx;

// Bawat core ay may sariling kopya; ang CoreCtx ay nagbibigay ng core_idx, cpu, at driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
