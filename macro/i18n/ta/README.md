# hio_macro

hio-வின் செயல்முறை மெக்ரோ crate; `async fn`-ஐ நேரடியாக இயக்கக்கூடிய நுழைவாயிலாகவோ அல்லது மூலோபயோகமாகவோ அமைக்கிறது.

மெக்ரோ, compile-time இல் attributes-ஐயும் function signatures-ஐயும் parse செய்து, synchronous wrapper function-ஆக expand செய்கிறது: உள்ளே மூல async function body-ஐ வைத்திருப்பதுடன், வெளியே core எண்ணிக்கையும் execution mode-யும் அடிப்படையில் runtime உருவாக்கி அதை இயக்குகிறது. Attribute அல்லது signature சரியற்றது என்றால், மெக்ரோ பிழை அடைந்த token இடத்தில் `compile_error!` உருவாக்குகிறது.

## முக்கிய அம்சங்கள்

- வெளி மெக்ரோ நூலகங்களை உருவாக்காது: lexical analysis-வும் recursive descent parsing-யும் standard library `proc_macro`-யை மட்டுமே பயன்படுத்துகிறது; `syn`, `quote` போன்ற நூலகங்களைச் சார்ந்திருப்பது இல்லை.
- Parser தனித்தனியாக test செய்யப்படலாம்: `src/parse/` generics மூலம் span மற்றும் raw tokens-ஐ abstract செய்கிறது; tests `tests/parse.rs`-ல் உள்ளன, `proc_macro` server-இல் இல்லாமல் இயங்குகின்றன.
- Compile-time attribute parsing: `core_cnt`, `mode`, `mock`, `crate` ஒவ்வொன்றும் validate செய்யப்படுகின்றன; மீண்டும் வரும், அறியப்படாதவோ அல்லது தவறான மதிப்பு உள்ளவோ attributes-கள், தொடர்புடைய token இடத்தில் error தருகின்றன.
- Single core மற்றும் symmetric multi-core: `master` ஒரு coordinating core-ல் future-ஐ இயக்கி முடிவை அப்படியே திருப்பித் தருகிறது; `each` ஒவ்வொரு core-க்கும் ஒரு future copy இயக்கி, அனைத்து core முடிவுகளையும் summarize செய்கிறது.
- Mock driver tests: `mock = true` என்பது deterministic `hio_mock::MockDriver`-ஐ பயன்படுத்துகிறது; tests OS scheduler-ஐ தொடாமல் இயங்கலாம்.

## கோப்பு அமைப்பு

- `src/lib.rs`: `main` மற்றும் `test` ஆகிய இரண்டு attribute macro entry points, மற்றும் token preservation, code fragment emission, மற்றும் expansion logic.
- `src/parse/`: pure Rust recursive descent parser. `mod.rs` token model-உம் shared helpers-உம் define செய்கிறது; `attr.rs` attribute arguments-ஐ parse செய்கிறது; `item.rs` `async fn`-ஐ parse செய்கிறது; வெளியே attribute config `AttrCfg`, function description `FnSpec`, மற்றும் span-உடைய error `ParseErr` அளிக்கிறது.

## பயன்பாடு மற்றும் interface

`#[hio::main]` மற்றும் `#[hio::test]` ஆகியவை [hio](https://docs.rs/hio) facade crate, default-இல் enabled `macro` feature மூலம் re-export செய்யப்படுகின்றன; நேரடியாக `hio_macro::main`, `hio_macro::test` எனவும் எழுதலாம்.

இரண்டும் `async fn`-ஐ மட்டுமே decorate செய்யலாம்; அதிகபட்சம் ஒரு context parameter ஏற்கிறது; generic parameters, `where` clause, `self` receiver, மற்றும் `const`, `unsafe`, `extern` modifiers ஏற்கப்படுவதில்லை.

`#[hio::test]` `#[test]` இல்லாதபோது தானாகச் சேர்க்கிறது, அழைப்பவரின் ஏற்கனவே உள்ள attributes-களையும் visibility-யும் வைத்திருக்கிறது, எனவே `#[should_panic]` இன்னும் செயல்படுகிறது.

### Attribute arguments

- `core_cnt = N`：நேர் முழு எண் மையங்களின் எண்ணிக்கை; பதின்ம, `0x`, `0o`, `0b` முன்னொட்டுகள் மற்றும் கீழ்க்கோடுப் பிரிப்புகள் ஆதரிக்கப்படுகின்றன; `mode = "each"`-க்கு மட்டுமே பயன்படுத்தப்படுகிறது, `master`-இல் `N` என்று எழுதினால் நேரடியாகப் பிழை ஏற்படும்.
- `core_cnt = "all"`：தளத்தின் இடவியல் அமைப்பு அனுமதிக்கும் அனைத்து தர்க்க மையங்களையும் பயன்படுத்துகிறது. `mode = "each"`-க்கு மட்டுமே பயன்படுத்தப்படுகிறது, `master`-இல் நேரடியாகப் பிழை ஏற்படும்.
- `core_cnt = "p_core"`: performance cores-ஐ முன்னுரிமையுடன் பயன்படுத்துகிறது; performance cores இல்லையென்றால் அனைத்து அனுமதிக்கப்பட்ட cores-க்கு திரும்புகிறது. `master` இதை binding core-ஐ முடிவு செய்ய மட்டுமே பயன்படுத்துகிறது; core எண்ணிக்கை எப்போதும் 1.
- `mode = "master"`: default mode. ஒரு coordinating core ஒரு future-ஐ இயக்கி, அதன் return value-ஐ அப்படியே திருப்பித் தருகிறது.
- `mode = "each"`: ஒவ்வொரு core-யும் ஒரு future copy இயக்குகிறது, 0-ஆவது core-யின் மதிப்பை திருப்பித் தருகிறது. Return type literal `Result<...>` எனில், ஏதேனும் core `Err` திருப்பித் தந்தால் மொத்தம் அந்த error-ஐ திருப்பித் தரும்; type aliases identification இல்லை.
- `mock = true` அல்லது `mock` மட்டும்: `#[hio::test]`-க்கு மட்டுமே, `hio_mock::MockDriver` பயன்படுத்துகிறது; test crate [hio_mock](https://docs.rs/hio_mock) நேரடியாக depend செய்ய வேண்டும். `mode = "each"` அல்லது `core_cnt`-உடன் சேர்த்துப் பயன்படுத்த முடியாது.
- `mock = false`: mock driver-ஐ express-ஆக disable செய்கிறது, platform runtime பயன்படுத்துகிறது.
- `crate = <identifier>`: `hio` facade crate alias மூலம் import செய்யப்படும்போது, உண்மையான identifier-ஐ குறிப்பிடுகிறது.

### Single core entry

```rust
use std::io;

// default master mode: ஒரு coordinating core future-ஐ இயக்குகிறது, return value அப்படியே வெளியேற்றப்படுகிறது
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

// 4 cores ஒவ்வொன்றும் ஒரு copy இயக்குகிறது; 0-ஆவது core-யின் மதிப்பு திருப்பித் தரப்படுகிறது, ஏதேனும் core பிழைபட்டால் மொத்தம் பிழை
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### உருவக ஓட்டிச் சோதனை

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// deterministic driver-ல் இயங்குகிறது, parameter Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Per-core tests

```rust
use hio::CoreCtx;

// ஒவ்வொரு core-யும் ஒரு copy இயக்குகிறது; CoreCtx core_idx, cpu மற்றும் driver() கொடுக்கிறது
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
