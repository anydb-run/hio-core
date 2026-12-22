# hio_macro

hio کے proc-macro crate کا تعارف: `async fn` کو براہِ راست قابلِ عمل entry point یا test میں تیار کرتا ہے۔

مکرو کومپائل ٹائم پر attributes اور function signatures کو parse کرتا ہے اور انہیں synchronous wrapper function میں expand کرتا ہے: اندر سے original async function body محفوظ رہتی ہے، باہر سے cores کی تعداد اور execution mode کے مطابق runtime تیار کی جاتی ہے اور اسی کو drive کیا جاتا ہے۔ اگر attribute یا signature غیرِ قانونی ہو تو مکرو غلطی والے token کے مقام پر `compile_error!` produce کرتا ہے۔

## بنیادی خصوصیات

- کوئی خارجی macro library شامل نہیں کی جاتی: lexical analysis اور recursive descent parsing صرف standard library کے `proc_macro` سے کی جاتی ہے، `syn`، `quote` وغیرہ libraries پر انحصار نہیں۔
- Parser کو الگ سے test کیا جا سکتا ہے: `src/parse/` میں spans اور raw tokens کو generic طریقے سے abstract کیا گیا ہے، tests `tests/parse.rs` میں ہیں، اور `proc_macro` server کے بغیر چلائی جاتی ہیں۔
- کومپائل ٹائم attribute parsing: `core_cnt`، `mode`، `mock`، `crate` ایک ایک کر کے validate کیے جاتے ہیں؛ دہرائے جانے والے، نامعلوم، یا غیرِ قانونی قدر والے attributes اپنے متعلقہ token پر error رپورٹ کرتے ہیں۔
- Single core اور symmetric multi-core: `master` ایک coordinating core پر future drive کرke نتیجہ براہِ راست return کرتا ہے؛ `each` ہر core پر future کا ایک کاپی چلاتا ہے اور تمام cores کے نتائج جمع کرتا ہے۔
- Mock driver test: `mock = true` کے ساتھ deterministic `hio_mock::MockDriver` استعمال ہوتا ہے، tests operating system scheduler کو چھوئے بغیر چلائی جا سکتی ہیں۔

## فائل کی ترتیب

- `src/lib.rs`: `main` اور `test` دونوں attribute macro entries، token retention، code snippet emission اور expansion کی منطق۔
- `src/parse/`: خالص Rust recursive descent parser۔ `mod.rs` token model اور مشترکہ helpers کی تعریف کرتا ہے، `attr.rs` attribute parameters کو parse کرتا ہے، `item.rs` `async fn` کو parse کرتا ہے؛ باہر کے لیے attribute configuration `AttrCfg`، function کی تفصیل `FnSpec` اور span کے ساتھ `ParseErr` فراہم کی جاتی ہے۔

## استعمال اور interface

`#[hio::main]` اور `#[hio::test]` [hio](https://docs.rs/hio) facade crate کے ذریعے default میں enabled `macro` feature کے تحت re-export کیے جاتے ہیں؛ براہِ راست `hio_macro::main`، `hio_macro::test` بھی لکھا جا سکتا ہے۔

دونوں صرف `async fn` کو decorate کر سکتے ہیں، زیادہ سے زیادہ ایک context parameter قبول کرتے ہیں، generic parameters، `where` clauses، `self` receiver، اور `const`، `unsafe`، `extern` modifiers کی اجازت نہیں۔

`#[hio::test]` جب `#[test]` موجود نہ ہو تو خود بخود add کر دیتا ہے، اور caller کے پہلے سے موجود attributes اور visibility کو برقرار رکھتا ہے، اس لیے `#[should_panic]` بھی مؤثر رہتا ہے۔

### Attribute parameters

- `core_cnt = N`：کرینلز کی مثبت صحیح تعداد، دہشدری، `0x`، `0o`، `0b` prefixes اور underline separator کی حمایت کرتا ہے؛ صرف `mode = "each"` میں استعمال ہوتا ہے، `master` میں `N` لکھنے سے براہِ راست error آتا ہے۔
- `core_cnt = "all"`：پلیٹ فارم ٹوپولوجی کے ذریعے اجازت یافتہ تمام logical cores کا استعمال کرتا ہے۔ صرف `mode = "each"` میں استعمال ہوتا ہے، `master` میں براہِ راست error آتا ہے۔
- `core_cnt = "p_core"`: performance cores کو ترجیح دی جاتی ہے؛ اگر performance cores موجود نہ ہوں تو تمام allowed cores استعمال ہوتے ہیں۔ `master` صرف اس سے binding core decide کرتا ہے، cores کی تعداد ہمیشہ 1 رہتی ہے۔
- `mode = "master"`: default mode۔ ایک coordinating core ایک future drive کرتا ہے اور اس کی return value براہِ راست واپس آتی ہے۔
- `mode = "each"`: ہر core future کا ایک کاپی چلاتا ہے، core نمبر 0 کی return value واپس آتی ہے۔ اگر return type literal `Result<...>` ہو تو کسی بھی core کے `Err` return کرنے پر پورا function وہ error return کرتا ہے؛ type aliases پہچان میں شامل نہیں ہوتے۔
- `mock = true` یا بس `mock` لکھنا: صرف `#[hio::test]` کے لیے، `hio_mock::MockDriver` استعمال ہوتا ہے، test کرنے والے crate کا [hio_mock](https://docs.rs/hio_mock) سے براہِ راست dependency ہونا ضروری ہے۔ `mode = "each"` یا `core_cnt` کے ساتھ ساتھ استعمال نہیں کیا جا سکتا۔
- `mock = false`: mock driver کو صریحاً بند کر کے platform runtime استعمال کرنے کے لیے۔
- `crate = <identifier>`: جب `hio` facade crate کو alias کے ساتھ import کیا گیا ہو تو actual identifier مقرر کرنے کے لیے۔

### Single core entry

```rust
use std::io;

// default master mode: ایک coordinating core future drive کرتا ہے، return value براہِ راست خارج ہوتی ہے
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

// 4 cores میں سے ہر ایک پر ایک کاپی چلتی ہے؛ core نمبر 0 کی return value واپس آتی ہے، کسی بھی core کی غلطی پر پورا function غلطی return کرتا ہے
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### سیمیولیٹڈ ڈرائیور ٹیسٹ

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// deterministic driver پر چلتا ہے، parameter `Rc<MockDriver>` ہوتی ہے
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### ہر core کا test

```rust
use hio::CoreCtx;

// ہر core پر ایک کاپی چلتی ہے؛ `CoreCtx` میں `core_idx`، `cpu` اور `driver()` موجود ہیں
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
