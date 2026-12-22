# hio_macro

Crate ya makro ya mchakato wa hio, inayounda `async fn` kuwa kuingio kinachoelekezwa moja kwa moja au jaribio.

Makro inachambua sifa na ishara ya kazi wakati wa kukusanya, na kuitolea kama kazi ya nguzo ya usawa: ndani inahifadhi mwili wa asili wa kazi ya asili, nje inajenga runtime kulingana na idadi ya core na mtindo wa utekelezaji, ikiiendesha. Ikiwa sifa au ishara si sahihi, makro inatengeneza `compile_error!` mahali ambapo kosa lilifungukiwa.

## Sifa Kuu

- Haitumii maktaba za makro za nje: uchambuzi wa sarufi na uchambuzi wa kujirudia wa kudumba hutumia kitu cha msingi `proc_macro` pekee, hakitegemei maktaba kama `syn`, `quote`.
- Kichanganuzi kinaweza kupimwa peke yake: `src/parse/` inatumia generics kufafanua span na vitokacho vya msingi, majaribu yako `tests/parse.rs`, yanaendeshwa bila seva ya `proc_macro`.
- Uchambuzi wa sifa wakati wa kukusanya: `core_cnt`, `mode`, `mock`, `crate` zinathibitishwa kila moja; sifa zilizorudiwa, zisizojulikana, au zenye thamani isiyo halali zinaonyeshwa kama kosa kwenye vitokacho vinavyofaa.
- Core moja na multicore sawa: `master` inachanganya future kwenye core moja ya ushirikiano na kurudi matokeo kama yalivyo; `each` inajeka future moja kwa kila core, kisha kuwasilisha matokeo ya core zote.
- Majaribu ya muongozeo wa mfano: `mock = true` inabadilisha kuwa `hio_mock::MockDriver` ya uhakikisho, majaribu yanaendeshwa bila kugusa mpanga wa mizunguko ya mfumo wa operesheni.

## Muundo wa Faili

- `src/lib.rs`: viungio vya sifa-makro viwili `main` na `test`, pamoja na uhifadhi wa vitokacho, kutolea vipande vya msimulizi na mantiki ya utoleaji.
- `src/parse/`: kichanganuzi tulivu cha Rust cha kujirudia wa kudumba. `mod.rs` inafafanua muundo wa vitokacho na msaada wa pamoja, `attr.rs` inachambua parameters ya sifa, `item.rs` inachambua `async fn`; nje inatoa mipangilio ya sifa `AttrCfg`, maelezo ya kazi `FnSpec` na kosa lenye span `ParseErr`.

## Matumizi na Interface

`#[hio::main]` na `#[hio::test]` zinatolewa upya na crate ya facade [hio](https://docs.rs/hio) chini ya sifa ya `macro` inayowashwa kwa wazi; pia unaweza kuandika moja kwa moja `hio_macro::main`, `hio_macro::test`.

Zote mbili zinaweza tu kumwepa `async fn`, zinakubali hadi parameter moja ya muktadha, hazikubali parameters ya generics, sheria ya `where`, mpokea wa `self`, wala sifa za `const`, `unsafe`, `extern`.

`#[hio::test]` inajiwekeza `#[test]` inapokosa, na kuhifadhi sifa na uwazi ambazo mtumiaji tayari ana, hivyo `#[should_panic]` bado inafanya kazi.

### Parameters ya Sifa

- `core_cnt = N`: Idadi ya viini lazima iwe namba kamili chanya; inakubaliana na vigezo vya desimali, `0x`, `0o`, `0b` na alini kama vitengeneo; hutumiwa pekee kwa `mode = "each"`, kuandika `N` chini ya `master` husababisha hitilafu moja kwa moja.
- `core_cnt = "all"`: Kutumia viini vyote vya kimantiki vinavyoruhusiwa na topolojia ya jukwaa. Hutumiwa pekee kwa `mode = "each"`, chini ya `master` husababisha hitilafu moja kwa moja.
- `core_cnt = "p_core"`: inayapendelea core vya ufanisi; inapokuwepo core vya ufanisi inarudi core zote vilivyoruhusiwa. `master` inaitumia tu kuthamini core kilichoimbwa, idadi ya core daima ni 1.
- `mode = "master"`: mtindo wa awali. Core moja ya ushirikiano inachanganya future moja, kurudi thamani yake kama ilivyo.
- `mode = "each"`: kila core inajeka future moja, kurudi thamani ya core ya namba 0. Aina inayorudi ikiwa ya moja kwa moja `Result<...>`, core yoyote inarudi `Err` yote itarudi kosa hiyo; jina la aina halisirikishwi katika kutambua.
- `mock = true` au kuandika `mock` peke yake: kwa `#[hio::test]` pekee, inabadilisha kuwa `hio_mock::MockDriver`, crate ya majaribu inahitaji kutegemea [hio_mock](https://docs.rs/hio_mock) moja kwa moja. Haiwezi kutumika pamoja na `mode = "each"` au `core_cnt`.
- `mock = false`: kuzima kwa wazi muongozeo wa mfano, kutumia runtime ya jukwaa.
- `crate = <kielelezo>`: `hio` crate ya facade inapoingizwa kwa jina tofauti, kwa kuthibitisha kielelezo halisi.

### Kuingio cha Core Moja

```rust
use std::io;

// Mtindo wa awali wa master: core moja ya ushirikiano inachanganya future, thamani inayorudi inatolewa kama ilivyo
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Multicore Sawa

```rust
use std::io;

use hio::CoreCtx;

// Core 4 kila inajeka future moja; inarudi thamani ya core ya namba 0, core yoyote itakaposita yote itasita
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Majaribu ya Muongozeo wa Mfano

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Inaendeshwa kwenye muongozeo wa uhakikisho, parameter ni Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Majaribu kwa Core

```rust
use hio::CoreCtx;

// Kila core inajeka future moja; CoreCtx inatoa core_idx, cpu na driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
