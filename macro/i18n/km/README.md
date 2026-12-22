# hio_macro

hio procedural macro crate, ដែលបំលែង `async fn` ជា entry point ឬ test ដែលអាច run ភ្លាម។

Macro វិភាគ attribute និង function signature នៅ compile time, រួច expand ទៅជា sync wrapper function: ខាងក្នុងរក្សា body នៃ async function ដើម, ខាងក្រៅ build runtime តាម core count និង execution mode រួច drive វា។ នៅពេល attribute ឬ signature មិនត្រឹមត្រូវ, macro បង្កើត `compile_error!` នៅទីតាំង token ដែលមានកំហុស។

## លក្ខណៈសំខាន់

- មិន introduce ខាងក្រៅ macro library ទេ: lexical analysis និង recursive descent parsing ប្រើតែ std `proc_macro`, មិន depend `syn`, `quote` ជាដើម។
- Parser អាច test ដោយឯករាជ្យ: `src/parse/` abstract span និង raw token ដោយ generics, tests ស្ថិតនៅ `tests/parse.rs`, ដំណើរការឯករាជ្យពី `proc_macro` server។
- Compile-time attribute parsing: `core_cnt`, `mode`, `mock`, `crate` ពិនិត្យមួយមួយ, attribute ដែល duplicate, unknown ឬ value មិនត្រឹមត្រូវ ទាំងអស់ report error នៅ token ដែលតំណាង។
- Single-core និង symmetric multi-core: `master` drive future លើ coordinating core មួយ រួច return លទ្ធផលដូចដើម; `each` ដំណើរការ future មួយកំណត់សម្រាប់ core នីមួយៗ, aggregate លទ្ធផល core នីមួយៗ។
- Mock driver តេស្ត: `mock = true` ប្តូរទៅ deterministic `hio_mock::MockDriver`, តេស្តអាច run ដោយមិនប៉ះ OS scheduler។

## រចនាសម្ព័ន្ធ ឯកសារ

- `src/lib.rs`: ចំណុចចូល attribute macro ពីរ គឺ `main` និង `test`, រួមទាំង token retention, code snippet emission និង expansion logic។
- `src/parse/`: recursive descent parser អនុវត្តសុទ្ធតែ Rust។ `mod.rs` កំណត់ token model និង shared helpers, `attr.rs` វិភាគ attribute parameters, `item.rs` វិភាគ `async fn`; បញ្ចេញឱ្យខាងក្រៅជា attribute config `AttrCfg`, function description `FnSpec` និង error ដែលមាន span `ParseErr`។

## ការប្រើប្រាស់ និងចែង

`#[hio::main]` និង `#[hio::test]` ត្រូវបាន [hio](https://docs.rs/hio) facade crate re-export ក្រោម feature `macro` ដែល enable តាមលក្ខណៈដើម; ក៏អាចសរសេរ `hio_macro::main`, `hio_macro::test` ដោយផ្ទាល់បាន។

ទាំងពីរអាច decorate `async fn` បានតែ, ទទួល context parameter តែមួយ មិនទទួល generic parameters, `where` clause, `self` receiver, ក៏មិនទទួល `const`, `unsafe`, `extern` ឡើយ។

`#[hio::test]` ដាក់ `#[test]` ដោយស្វ័យប្រវែងនៅពេលមិនមាន, រក្សា attributes និង visibility ដែល caller មានស្រាប់ ដូច្នេះ `#[should_panic]` នៅតែមានឥទ្ធិពល។

### តាមមករលក្ខណៈ

- `core_cnt = N`៖ ចំនួនកូរជាចំនួនគត់វិជ្ជមាន គាំទ្រប្រូហ្វិកទសភាគ `0x`、`0o`、`0b` និងខ្សែបំបែកអង្កត់ផ្ចិត; ប្រើបានតែនៅ `mode = "each"` ប៉ុណ្ណោះ បើសរសេរ `N` នៅក្រោម `master` នឹងរាយកំហុសភ្លាម។
- `core_cnt = "all"`៖ ប្រើកូរឡូជីកទាំងអស់ដែលតូប៉ូឡូស៊ីវេទិកាអនុញ្ញាត។ ប្រើបានតែនៅ `mode = "each"` ប៉ុណ្ណោះ បើប្រើនៅក្រោម `master` នឹងរាយកំហុសភ្លាម។
- `core_cnt = "p_core"`: អំពើព្រៃ performance core; បើគ្មាន performance core ត្រឡប់ទៅ core ដែលអនុញ្ញាតទាំងអស់។ `master` ប្រើវាតែមកកំណត់ bound core, ចំនួន core នៅតែ 1 ជានិច្ច។
- `mode = "master"`: របៀបតាមលក្ខណៈដើម។ Coordinating core មួយ drive future មួយ, return តម្លៃដូចដើម។
- `mode = "each"`: core នីមួយៗដំណើរការ future មួយកំណត់, return តម្លៃ core លេខ 0។ នៅពេល return type ជា literal `Result<...>`, core ណាមួយ return `Err` គឺ overall return កំហុសនោះ; type alias មិនចូលរួមក្នុង recognition។
- `mock = true` ឬសរសេរ `mock` ដាច់ដោយឯក: ប្រើសម្រាប់ `#[hio::test]` ប៉ុណ្ណោះ, ប្តូរទៅប្រើ `hio_mock::MockDriver`, test crate ត្រូវ depend [hio_mock](https://docs.rs/hio_mock) ដោយផ្ទាល់។ មិនអាចប្រើជាមួយ `mode = "each"` ឬ `core_cnt` ក្នុងពេលតែមួយ។
- `mock = false`: បិទ mock driver ដោយ explicit, ប្រើ platform runtime។
- `crate = <identifier>`: នៅពេល `hio` facade crate ត្រូវបាន import ដោយ alias, កំណត់ identifier ពិតប្រាកដ។

### ចំណុចចូលតួរតែមួយ

```rust
use std::io;

// របៀប master តាមលក្ខណៈទូទៅ៖ តួរសម្របសម្រួលមួយ ជំរុញ future តម្លៃត្រឡប់ត្រូវបានផ្ទេរដូចដើម
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### ពហុតួរស៊ីមេត្រិក

```rust
use std::io;

use hio::CoreCtx;

// តួរ 4 ដំណើរការមួយកំណត់នីមួយៗ ត្រឡប់តម្លៃតួរលេខ 0 តួរណាមួយកំហុស នោះទាំងអស់កំហុស
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### តេស្តដំណើរកម្មបិទស្និទ្ធ

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// ដំណើរការលើដំណើរកម្មកំណត់ តាមមករជាកំណត់ Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### តេស្តក្នុងតួរនីមួយៗ

```rust
use hio::CoreCtx;

// តួរនីមួយៗដំណើរការមួយកំណត់ ។ CoreCtx ផ្តល់ core_idx, cpu និង driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
