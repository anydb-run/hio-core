# hio_macro

hio को procedural macro crate, जुन `async fn` लाई सिधै चलाउन सकिने entry point वा test मा संयोजन गर्छ।

macro ले संकलनकालमा attribute र function signature parse गरेर synchronous wrapper function मा expand गर्छ: भित्रमा मूल async function body सुरक्षित रहन्छ, बाहिर core संख्या र execution mode अनुसार runtime निर्माण गरेर सञ्चालन गर्छ। attribute वा signature अवैध हुँदा, macro ले त्रुटि भएको token को स्थानमा `compile_error!` उत्पन्न गर्छ।

## मुख्य विशेषताहरू

- बाहिरी macro library प्रयोग हुँदैन: lexical analysis र recursive descent parsing का लागि मात्र standard library `proc_macro` प्रयोग गरिन्छ, `syn`, `quote` जस्ता library मा निर्भरता हुँदैन।
- Parser लाई स्वतन्त्र रूपमा test गर्न सकिन्छ: `src/parse/` मा generics द्वारा span र raw token को abstraction गरिएको छ, test `tests/parse.rs` मा अवस्थित छ, र `proc_macro` server बिना सञ्चालन हुन्छ।
- संकलनकाल attribute parsing: `core_cnt`, `mode`, `mock`, `crate` लाई वस्तुनिष्ठ validate गरिन्छ; दोहोरो, अज्ञात, वा अवैध मान भएका attribute सबै संबंधित token मा त्रुटि देखाउँछन्।
- Single-core र symmetric multi-core: `master` ले एक coordinating core मा future सञ्चालन गरेर नतिजा मूल्याकृति फिर्ता गर्छ; `each` ले प्रत्येक core मा future को एक instance चलाएर सबै core को नतिजा संकलन गर्छ।
- Mock driver test: `mock = true` मा deterministic `hio_mock::MockDriver` प्रयोग हुन्छ, test OS scheduler मा छुने बिना सञ्चालन गर्न सकिन्छ।

## फाइल संरचना

- `src/lib.rs`: `main` र `test` – दुईवटा attribute macro entry point, साथै token preservation, code fragment emission र expansion logic।
- `src/parse/`: शुद्ध Rust recursive descent parser। `mod.rs` ले token model र shared helpers परिभाषित गर्छ, `attr.rs` ले attribute parameters parse गर्छ, `item.rs` ले `async fn` parse गर्छ; बाहिर attribute configuration `AttrCfg`, function description `FnSpec`, र span सहितको त्रुटि `ParseErr` प्रदान गर्छ।

## प्रयोग र interface

`#[hio::main]` र `#[hio::test]` लाई [hio](https://docs.rs/hio) façade crate ले default मा enabled `macro` feature तहत re-export गर्छ; सिधै `hio_macro::main`, `hio_macro::test` लेख्न पनि सकिन्छ।

दुवैले `async fn` मा मात्र decorate गर्न सक्छन्, बढीमा एक context parameter स्वीकार गर्छन्, generic parameters, `where` clause, `self` receiver, र `const`, `unsafe`, `extern` modifiers स्वीकार गर्दैनन्।

`#[hio::test]` ले `#[test]` नभएको अवस्थामा स्वतः थप्छ, र caller को पहिले नै रहेका attribute र visibility रहन दिन्छ, त्यसैले `#[should_panic]` पनि लागू रहन्छ।

### Attribute parameters

- `core_cnt = N`: धनात्मक पूर्णाङ्क कोर सङ्ख्या; दशांश, `0x`, `0o`, `0b` उपसर्ग र अन्डरस्कोर छुट्याउने समर्थन गर्छ; केवल `mode = "each"` मा प्रयोग हुन्छ, `master` मा `N` लेख्दा सिधै त्रुटि आउँछ।
- `core_cnt = "all"`: प्लेटफर्म टोपोलोजीले अनुमति दिने सबै लजिकल कोर प्रयोग गर्छ। केवल `mode = "each"` मा प्रयोग हुन्छ, `master` मा सिधै त्रुटि आउँछ।
- `core_cnt = "p_core"`: performance core लाई प्राथमिकता दिइन्छ; performance core नभएमा सबै allowed core मा फिर्ता। `master` ले यसलाई bound core निर्धारण गर्न मात्र प्रयोग गर्छ, core संख्या सधैं 1 रहन्छ।
- `mode = "master"`: default mode। एक coordinating core ले एक future सञ्चालन गर्छ, यसको return value मूल्याकृति फिर्ता गर्छ।
- `mode = "each"`: प्रत्येक core ले future को एक instance चलाउँछ, core 0 को मान फिर्ता गर्छ। Return type literal `Result<...>` भए, कुनै पनि core ले `Err` फिर्ता गर्दा समग्रले सोही त्रुटि फिर्ता गर्छ; type alias पहिचानमा सम्मिलित हुँदैन।
- `mock = true` वा केवल `mock`: `#[hio::test]` मा मात्र, `hio_mock::MockDriver` प्रयोग गर्ने, test crate ले सिधै [hio_mock](https://docs.rs/hio_mock) मा निर्भर गर्नुपर्छ। `mode = "each"` वा `core_cnt` सँग एकसाथ प्रयोग गर्न मिल्दैन।
- `mock = false`: mock driver स्पष्ट रूपमा निष्क्रिय, platform runtime प्रयोग गर्ने।
- `crate = <identifier>`: `hio` façade crate लाई alias import गर्दा, वास्तविक identifier निर्दिष्ट गर्ने।

### Single-core entry point

```rust
use std::io;

// default master mode: एक coordinating core ले future सञ्चालन गर्छ, return value मूल्याकृति बाहिर पठाइन्छ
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

// 4 core को प्रत्येकमा एक instance; core 0 को मान फिर्ता, कुनै core ले त्रुटि देखाएमा समग्र त्रुटि
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### सिमुलेसन ड्राइभर परीक्षण

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// deterministic driver मा सञ्चालन, parameter `Rc<MockDriver>`
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Per-core test

```rust
use hio::CoreCtx;

// प्रत्येक core मा एक instance; `CoreCtx` ले `core_idx`, `cpu`, र `driver()` प्रदान गर्छ
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
