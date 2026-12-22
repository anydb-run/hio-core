# hio_macro

hio ၏ process macro crate၊ `async fn` ကို တိုက်ရိုက် ခြေခံလုပ်နိုင်သော entry point သို့မဟုတ် test အဖြစ် တည်ဆောက်ပေးသည်။

macro သည် compile-time တွင် attributes နှင့် function signature ကို parse လုပ်ပြီး synchronous wrapper function အဖြစ် expand လုပ်သည်။ အတွင်းဘက်တွင် မူရင်း async function body ကို ထိန်းသိမ်းထားပြီး၊ အပြင်ဘက်တွင် core အရေအတွက်နှင့် execution mode အလိုက် runtime တည်ဆောက်ကာ drive လုပ်သည်။ attribute သို့မဟုတ် signature မှားယွင်းပါက macro သည် error ဖြစ်နေသော token တည်နေရာတွင် `compile_error!` generate လုပ်သည်။

## အဓိက ဂုဏ်သတ္တိများ

- external macro library မသုံးပါ။ lexical analysis နှင့် recursive descent parsing သည် standard library `proc_macro` ကိုသာ အသုံးပြုပြီး `syn`၊ `quote` စသည့် library များကို depend လုပ်မထားပါ။
- parser သည် independent test လုပ်နိုင်သည် - `src/parse/` သည် generic ဖြင့် span နှင့် raw token ကို abstract လုပ်ထားပြီး၊ tests မှာ `tests/parse.rs` တွင် ရှိကာ `proc_macro` server မှ သီးသန့် run လုပ်နိုင်သည်။
- compile-time attribute parsing - `core_cnt`၊ `mode`၊ `mock`၊ `crate` တစ်ခုချင်းစီကို validate လုပ်ပြီး၊ duplicate၊ unknown သို့မဟုတ် value မှားယွင်းသည့် attribute များကို သက်ဆိုင်ရာ token တွင် error report လုပ်သည်။
- single core နှင့် symmetric multi-core - `master` သည် coordinating core တစ်ခုတွင် future ကို drive လုပ်ပြီး result ကို မူရင်းအတိုင်း return လုပ်သည်။ `each` သည် core တစ်ခုစီတွင် future တစ်ခုစီ run လုပ်ပြီး core များရဲ့ result များကို combine လုပ်သည်။
- mock-driven test - `mock = true` သည် deterministic `hio_mock::MockDriver` ကို အသုံးပြုပြီး၊ tests သည် OS scheduler ကို မထိတွေ့ဘဲ run လုပ်နိုင်သည်။

## File layout

- `src/lib.rs` - `main` နှင့် `test` attribute macro entries နှစ်ခု၊ token preservation၊ code snippet emission နှင့် expansion logic။
- `src/parse/` - pure Rust recursive descent parser။ `mod.rs` သည် token model နှင့် common helpers ကို define လုပ်ပြီး၊ `attr.rs` သည် attribute parameters ကို parse လုပ်၊ `item.rs` သည် `async fn` ကို parse လုပ်သည်။ externally `AttrCfg` (attribute config)၊ `FnSpec` (function description) နှင့် span ပါသော `ParseErr` ကို export လုပ်သည်။

## အသုံးပြုမှုနှင့် အင်တာဖေ့စ်

`#[hio::main]` နှင့် `#[hio::test]` များသည် [hio](https://docs.rs/hio) facade crate မှ default enable ခဲ့သော `macro` feature အောက်တွင် re-export လုပ်ထားသည်။ တိုက်ရိုက် `hio_macro::main`၊ `hio_macro::test` နဲ့လည်း ရေးနိုင်သည်။

နှစ်ခုလုံးသည် `async fn` ကိုသာ annotate လုပ်နိုင်ပြီး၊ context parameter တစ်ခုထိသာ အတည်မဖြစ်၊ generic parameters၊ `where` clauses၊ `self` receiver၊ `const`၊ `unsafe`၊ `extern` modifiers မရပါ။

`#[hio::test]` သည် `#[test]` မရှိပါက auto-add လုပ်ပြီး၊ caller ရဲ့ existing attributes နှင့် visibility ကို maintain လုပ်သည်၊ ထို့ကြောင့် `#[should_panic]` သည် effective ဖြစ်နေဆဲဖြစ်သည်။

### Attribute parameters

- `core_cnt = N`：အပေါင်းပြည့် ကိုရ့်အရေအတွက်။ ဒသမ၊ `0x`၊ `0o`၊ `0b` ဦးစွာများနှင့် အောက်ချက်ဖြင့် ခွဲထားသော ပုံစံများကို ထောက်ပံ့သည်။ `mode = "each"` တွင်သာ အသုံးပြုပြီး၊ `master` အောက်တွင် `N` ဟု ရေးလျှင် တိုက်ရိုက် အမှားပေါ်မည်။
- `core_cnt = "all"`：ပလက်ဖောင်း တိုပိုလိုဂျီ ခွင့်ပြုသော လောဂစ် ကိုရ့်အားလုံးကို အသုံးပြုသည်။ `mode = "each"` တွင်သာ အသုံးပြုပြီး၊ `master` အောက်တွင် တိုက်ရိုက် အမှားပေါ်မည်။
- `core_cnt = "p_core"` - performance core များကို prioritize လုပ်ပြီး၊ performance core မရှိပါက allow လုပ်ထားသော core များအားလုံးသို့ fallback လုပ်သည်။ `master` သည် binding core ဆုံးဖြတ်ရန်သာ အသုံးပြုပြီး core count သည် 1 ဖြစ်နေဆဲဖြစ်သည်။
- `mode = "master"` - default mode။ coordinating core တစ်ခုက future တစ်ခုကို drive လုပ်ပြီး return value ကို မူရင်းအတိုင်း return လုပ်သည်။
- `mode = "each"` - core တစ်ခုစီတွင် future တစ်ခုစီ run လုပ်ပြီး core 0 ၏ value ကို return လုပ်သည်။ return type သည် literal `Result<...>` ဖြစ်ပါက၊ core တစ်ခုခုက `Err` return ခဲ့လျှင် overall သည် ထို error ကို return လုပ်သည်။ type alias များသည် recognition တွင် ပါဝင်မည်မဟုတ်ပါ။
- `mock = true` သို့မဟုတ် bare `mock` - `#[hio::test]` အတွက်သာ၊ `hio_mock::MockDriver` ကို အသုံးပြုပြီး၊ test crate သည် [hio_mock](https://docs.rs/hio_mock) ကို directly depend လုပ်ရသည်။ `mode = "each"` သို့မဟုတ် `core_cnt` နှင့် simultaneously အသုံးပြု၍မရပါ။
- `mock = false` - mock driver ကို explicitly disable လုပ်ပြီး platform runtime ကို အသုံးပြုသည်။
- `crate = <identifier>` - `hio` facade crate ကို alias ဖြင့် import လုပ်ထားပါက၊ actual identifier ကို specify လုပ်သည်။

### Single-core entry

```rust
use std::io;

// ပုံမှန် master မုဒ် - ကိုординаဇာစ် ကိုရ့်တစ်ခုက future ကို မောင်းနှင်ပြီး၊ ပြန်လာတန်ဖိုးကို မူလအတိုင်း ပြန်ပို့သည်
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

// ကိုရ့် ၄ ခုတွင် တစ်ခုစီ လည်ပတ်သည်။ ၀ နံပါတ် ကိုရ့်၏ တန်ဖိုးကို ပြန်ပို့ပြီး၊ ကိုရ့်တစ်ခုခု အမှားဖြစ်ပါက အားလုံး အမှားဖြစ်မည်
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### မီကာ မောင်းနှင်မှု စမ်းသပ်မှု

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// သေချာသည့် မောင်းနှင်သူပေါ်တွင် လည်ပတ်ပြီး၊ ပါရာမီတာမှာ Rc<MockDriver> ဖြစ်သည်
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Per-core test

```rust
use hio::CoreCtx;

// ကိုရ့်တစ်ခုစီတွင် တစ်ခုစီ လည်ပတ်သည်။ CoreCtx က core_idx၊ cpu နှင့် driver() ကို ပံ့ပိုးပေးသည်
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
