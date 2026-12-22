# hio_macro

hio ର procedural macro crate, ଯାହା `async fn` କୁ ସିଧାସଳଖ ଚଲାଯିବାର entry point କିମ୍ବା test ଭାବରେ ଗଠନ କରେ।

macro compile-time ରେ attribute ଓ function signature parse କରି, ସିଙ୍କ୍‌ରନସ୍ wrapper function ରେ expand କରେ: ଭିତରେ ମୂଳ async function body ରହେ, ବାହାରରେ core ସଂଖ୍ୟା ଓ execution mode ଅନୁସାରେ runtime build କରି ତାକୁ drive କରେ। attribute କିମ୍ବା signature ଅବୱହନୀୟ ହେଲେ, macro ତ୍ରୁଟି ଥିବା token position ରେ `compile_error!` generate କରେ।

## ମୁଖ୍ୟ ବିଶେଷତ୍ୱ

- କୌଣସି external macro library ନାହିଁ: lexical analysis ଓ recursive descent parsing କେବଳ standard library `proc_macro` ବ୍ୟବହାର କରେ, `syn`, `quote` ଇତ୍ୟାଦି library ଉପରେ ନିର୍ଭରଶୀଳ ନୁହେଁ।
- parser କୁ ଅଧିକାରିକ ଭାବରେ test କରାଯାଇପାରେ: `src/parse/` ରେ generic ଦ୍ୱାରା span ଓ raw token abstract କରାଯାଏ, test `tests/parse.rs` ରେ ଅଛି, `proc_macro` server ବିହୀନ ଅବସ୍ଥାରେ ଚାଲେ।
- compile-time attribute parsing: `core_cnt`, `mode`, `mock`, `crate` — ପ୍ରତିଟିକୁ validate କରାଯାଏ; duplicate, unknown କିମ୍ବା ଅବୱହନୀୟ value ବିଶିଷ୍ଟ attribute ସମ୍ବନ୍ଧୀତ token ରେ error ଦେଖାଯାଏ।
- single-core ଓ symmetric multi-core: `master` mode ଏକ coordinating core ରେ future drive କରି ତାହାର result ସିଧାସଳଖ return କରେ; `each` mode ପ୍ରତ୍ୟେକ core ରେ future ର ଏକ copy ଚଲାଏ, ସମସ୍ତ core ର result ସଂକଳନ କରେ।
- mock driver test: `mock = true` ରେ deterministic `hio_mock::MockDriver` ବ୍ୟବହାର ହୁଏ, test OS scheduler ଛୁଇଁନାହିଁ ଚଲାଯାଏ।

## file layout

- `src/lib.rs`: `main` ଓ `test` — ଦୁଇଟି attribute macro entry point, ତଦ୍‌ସହିତ token preservation, code snippet emission ଓ expansion logic।
- `src/parse/`: pure Rust recursive descent parser। `mod.rs` ରେ token model ଓ shared utility define କରେ, `attr.rs` attribute parameter parse କରେ, `item.rs` `async fn` parse କରେ; externally `AttrCfg` (attribute config), `FnSpec` (function description) ଓ span-attached error `ParseErr` ଦିଏ।

## ବ୍ୟବହାର ଓ interface

`#[hio::main]` ଓ `#[hio::test]` [hio](https://docs.rs/hio) facade crate ଦ୍ୱାରା default ରେ enable ହୋଇଥିବା `macro` feature ରେ re-export ହୁଏ; ସିଧାସଳଖ `hio_macro::main`, `hio_macro::test` ମଧ୍ୟ ଲେଖାଯାଇପାରେ।

ଦୁଇଟି ମିଳି `async fn` କୁ କେବଳ modify କରିପାରେ, ଅଧିକିମଷ୍ଟରେ ଗୋଟିଏ context parameter ଗ୍ରହଣ କରେ; generic parameter, `where` clause, `self` receiver, ଏବଂ `const`, `unsafe`, `extern` modifier ଗ୍ରହଣ କରେ ନାହିଁ।

`#[hio::test]` ଯଦି `#[test]` ନଥାଏ, ସେମିତି auto-add କରେ, ଓ caller ର existing attribute ଓ visibility ରଖିଦିଏ, ତେଣୁ `#[should_panic]` ମଧ୍ୟ effective ରହେ।

### attribute parameter

- `core_cnt = N` : ଧନାତ୍ମକ ପୂର୍ଣ୍ଣସଂଖ୍ୟା କୋର୍ ସଂଖ୍ୟା, ଦଶମିକ, `0x`, `0o`, `0b` ପ୍ରିଫିକ୍ସ ଏବଂ ଅଣ୍ଡରସ୍କୋର୍ ବିଭାଜକ ସମର୍ଥିତ; କେବଳ `mode = "each"` ପାଇଁ ବ୍ୟବହୃତ, `master` ଅଧୀନରେ `N` ଲେଖିଲେ ସିଧାସଳଖ ତ୍ରୁଟି ଦେଖାଯାଏ।
- `core_cnt = "all"` : ପ୍ଲାଟଫର୍ମ ଟପୋଲୋଜି ଦ୍ୱାରା ଅନୁମୋଦିତ ସମସ୍ତ ଲଜିକାଲ୍ କୋର୍ ବ୍ୟବହାର କରନ୍ତୁ। କେବଳ `mode = "each"` ପାଇଁ ବ୍ୟବହୃତ, `master` ଅଧୀନରେ ସିଧାସଳଖ ତ୍ରୁଟି ଦେଖାଯାଏ।
- `core_cnt = "p_core"`: performance core ପ୍ରଥାମିକତା ଦିଏ; performance core ନଥିଲେ allow ହୋଇଥିବା ସମସ୍ତ core କୁ fallback କରେ। `master` କେବଳ binding core ନିର୍ଦ୍ଧାରଣ ପାଇଁ ଏହା ବ୍ୟବହାର କରେ, core ସଂଖ୍ୟା ସର୍ବଦା 1।
- `mode = "master"`: default mode। ଏକ coordinating core ଏକ future drive କରେ, ତାହାର return value ସିଧାସଳଖ ଦିଏ।
- `mode = "each"`: ପ୍ରତ୍ୟେକ core future ର ଏକ copy ଚଲାଏ, core 0 ର value return କରେ। return type literal `Result<...>` ହେଲେ, କୌଣସି core `Err` return କଲେ ସମସ୍ତର error return ହୁଏ; type alias identification ରେ ସାମ୍ବଳିତ ନୁହେଁ।
- `mock = true` କିମ୍ବା bare `mock`: କେବଳ `#[hio::test]` ପାଇଁ, `hio_mock::MockDriver` ବ୍ୟବହାର ହୁଏ, test crate କୁ [hio_mock](https://docs.rs/hio_mock) କୁ direct dependency ଭାବରେ ରଖିବାକୁ ପଡ଼ିବ। `mode = "each"` କିମ୍ବା `core_cnt` ସହିତ ଏକସାଥେ ବ୍ୟବହାର କରାଯାଇବ ନାହିଁ।
- `mock = false`: mock driver explicit ଭାବରେ disable କରେ, platform runtime ବ୍ୟବହାର କରେ।
- `crate = <identifier>`: `hio` facade crate alias ଦ୍ୱାରା import ହେଲେ, actual identifier ନିର୍ଦ୍ଧାରଣ କରେ।

### single-core entry

```rust
use std::io;

// default master mode: ଏକ coordinating core future drive କରେ, return value ସିଧାସଳଖ ବାହାରକୁ ଦିଏ
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### symmetric multi-core

```rust
use std::io;

use hio::CoreCtx;

// 4 core ପ୍ରତ୍ୟେକ ଏକ copy ଚଲାଏ; core 0 ର value return ହୁଏ, କୌଣସି core ରେ error ହେଲେ ସମସ୍ତର error
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### ସିମୁଲେସନ୍ ଡ୍ରାଇଭର୍ ପରୀକ୍ଷଣ

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// deterministic driver ରେ ଚାଲେ, parameter ହେଉଛି Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### per-core test

```rust
use hio::CoreCtx;

// ପ୍ରତ୍ୟେକ core ଏକ copy ଚଲାଏ; CoreCtx core_idx, cpu ଓ driver() ଦେଏ
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
