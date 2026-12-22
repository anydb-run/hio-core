# hio_macro

hio च्या प्रक्रिया-मॅक्रो crate, जो `async fn` ला प्रत्यक्ष चालवता येणारा प्रवेशबिंदू किंवा परीक्षा म्हणून साठा करतो.

मॅक्रो कम्पायल वेळी गुणधर्म आणि फंक्शन इंगित शोधतो, सिंक्रोनस रॅपर फंक्शनमध्ये विस्तारित करतो: आतला मूळ असिंक फंक्शन बॉडी टिकवून, बाहेर core संख्या आणि कार्यरूपनुसार runtime तयार करून चालवतो. गुणधर्म किंवा इंगित वैध नसल्यास, मॅक्रो चूक झालेल्या टोकन स्थानावर `compile_error!` तयार करतो.

## मुख्य वैशिष्ट्ये

- बाह्य मॅक्रो लाइब्रेरी आणत नाही: शब्दव्याकरणीय विश्लेषण आणि recursive descent parsing फक्त standard library च्या `proc_macro` वापरतो, `syn`, `quote` इत्यादी library वर अवलंबून नसते.
- parser स्वतंत्रपणे test करता येतो: `src/parse/` मध्ये generic द्वारे span आणि raw token abstract केले आहेत, tests `tests/parse.rs` मध्ये आहेत, `proc_macro` server वरून बाहेर चालते.
- कम्पायल वेळी गुणधर्म parsing: `core_cnt`, `mode`, `mock`, `crate` प्रत्येक तपासले जातात; दुपटी, अज्ञात किंवा अवैध मूल्यातले गुणधर्म त्यांच्या संबंधित टोकन वर चूक दाखवतात.
- एक core आणि सममित बहु-core: `master` एका समन्वयक core वर future चालवून निष्काष तसाच परत देतो; `each` प्रत्येक core वर future च्या एका प्रत चालवतो, सर्व core चे निष्काष एकत्र करतो.
- mock driver tests: `mock = true` ने deterministic `hio_mock::MockDriver` वापरतो, tests OS scheduler ला स्पर्श न करता चालवता येतात.

## फाइल रचना

- `src/lib.rs`: `main` आणि `test` हे दोन attribute macro प्रवेशबिंदू, तसेच token संवधान, कोड टुकळी उत्सर्जन आणि विस्तारण लॉजिक.
- `src/parse/`: शुद्ध Rust recursive descent parser. `mod.rs` टोकन model आणि सामायिक मदत करणारे define करतो, `attr.rs` गुणधर्म parameters parse करतो, `item.rs` `async fn` parse करतो; बाहेर attribute configuration `AttrCfg`, फंक्शन वर्णन `FnSpec` आणि span ठेवणारी चूक `ParseErr` देतो.

## वापर आणि interface

`#[hio::main]` आणि `#[hio::test]` [hio](https://docs.rs/hio) facade crate ने default सक्रिय `macro` feature खाली re-export करतात; थेट `hio_macro::main`, `hio_macro::test` लिहिता येते.

दोन्ही फक्त `async fn` ला annotate करतात, जास्त फक्त एक context parameter घेतात, generic parameters, `where` clauses, `self` receiver, तसेच `const`, `unsafe`, `extern` modifiers स्वीकारत नाहीत.

`#[hio::test]` मध्ये `#[test]` नसल्यास आपोआप जोडतो, आणि चालवणाऱ्याकडे आधीच असलेले गुणधर्म आणि दृश्यता ठेवतो, त्यामुळे `#[should_panic]` सुरूच राहते.

### गुणधर्म parameters

- `core_cnt = N`：धन पूर्णांक कोर संख्या; दशांश, `0x`, `0o`, `0b` उपसर्ग आणि अंडरस्कोर विभाजकांचा आधार; फक्त `mode = "each"` मध्ये वापरला जातो, `master` मध्ये `N` लिहिल्यास थेट त्रुटी येते.
- `core_cnt = "all"`：प्लॅटफॉर्म टोपोलॉजीमध्ये अनुमत सर्व तार्किक कोर वापरले जातात. फक्त `mode = "each"` मध्ये वापरला जातो, `master` मध्ये थेट त्रुटी येते.
- `core_cnt = "p_core"`: performance core सुरुवातीला वापरतो; performance core नसल्यास सर्व परवानगी दिलेल्या core वर परततो. `master` फक्त binding core ठरवण्यासाठी ते वापरतो, core संख्या सदैव 1 असते.
- `mode = "master"`: default mode. एक समन्वयक core एक future चालवतो, त्याचा परतावलेला मूल्य तसाच परत देतो.
- `mode = "each"`: प्रत्येक core future च्या एका प्रत चालवतो, core 0 चे मूल्य परत देतो. परतावलेल्या प्रकार literal `Result<...>` असल्यास, कोणताही core `Err` परत दिल्यास संपूर्ण त्या चुकीचा परतावा देतो; type alias या ओळखीत सहभागी होत नाहीत.
- `mock = true` किंवा फक्त `mock`: फक्त `#[hio::test]` साठी वापरले जाते, `hio_mock::MockDriver` वापरतो, test crate ला [hio_mock](https://docs.rs/hio_mock) वर थेट dependency हवे असते. `mode = "each"` किंवा `core_cnt` शी एकाच वेळी वापरता येत नाही.
- `mock = false`: mock driver स्पष्टपणे बंद करतो, platform runtime वापरतो.
- `crate = <identifier>`: `hio` facade crate alias ने import केल्यास, खऱ्या identifier ठरवतो.

### एक core प्रवेशबिंदू

```rust
use std::io;

// default master mode: एक समन्वयक core future चालवतो, परतावलेले मूल्य तसेच बाहेर जाते
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### सममित बहु-core

```rust
use std::io;

use hio::CoreCtx;

// 4 core प्रत्येकी एक प्रत चालवतात; core 0 चे मूल्य परत देतात, कोणताही core चुकीत असल्यास संपूर्ण चुकते
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### सिम्युलेशन ड्राइव्हर चाचणी

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// deterministic driver वर चालवले जाते, parameter Rc<MockDriver> आहे
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### per-core tests

```rust
use hio::CoreCtx;

// प्रत्येक core प्रत्येकी एक प्रत चालवतो; CoreCtx core_idx, cpu आणि driver() देतो
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
