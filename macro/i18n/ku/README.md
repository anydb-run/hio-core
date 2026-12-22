# hio_macro

Crate a makroyê pêvajoyî yê hio; `async fn`-an dike navçe an test ku rasterast tên çalakkirin.

Makro di dema kompîlê de taybetmendiyan û îmzeya fonksiyonê analîz dike, vedige fonksiyonekî pakêkî senkron: navxweyî laşê fonksiyona asayîn a orînal tê parastin, derve li gorî hejmarê lêçîyan û moda çalakiyê runtime tê avakirin û lîstina wê tê kirin. Dema taybetmendî an îmze ne-asa bin, makro li cihê nîşana xetayê `compile_error!` çêdike.

## Sifata bingehîn

- Tu kitiha makroyên derve nayê bikaranîn: analîza leksîkî û parçebûna dûvçûna rekursîf tenê kitiha standard a `proc_macro` bikar tîne, serbixwebûn ji `syn`, `quote` û kitiha din.
- Analîzker dikare bi serbixweyî were testkirin: `src/parse/` bi jenerîkî span û nîşanên xav dike abstraksyon, test li `tests/parse.rs` ne, derve ji servera `proc_macro` tên çalakkirin.
- Parçebûna taybetmendiyan di dema kompîlê de: `core_cnt`, `mode`, `mock`, `crate` ji nîşankirinê heta dawî tên kontrolkirin; taybetmendiyên dubare, nenas an qîmeta ne-asa li nîşana têkildar xetayê raporkirine.
- Lêçiya yek û multi-lêçî sîmetrîk: `master` li yek lêçiya koordîneyê future-ê dikişîne û encamê wekî xwe vedigerîne; `each` ji bo her lêçiyê yek kopya future-ê bi kar tîne, encamên hemû lêçîyan kom dike.
- Têketina ajandera mock: `mock = true` ajandera diyarker a `hio_mock::MockDriver` bikar tîne, test dikarin bêyî ketina schedulerê sîstema xebatê tên çalakkirin.

## Sazandina pelan

- `src/lib.rs`: du navçeyên makroyên taybetmendiyê `main` û `test`, û jî parastina nîşanan, belavkirina qatên kodê û mantîka veguherandinê.
- `src/parse/`: analîzkerê dûvçûna rekursîf a paqij a Rust. `mod.rs` modela nîşanan û alîkariyên hevpar pênase dike, `attr.rs` parametreyên taybetmendiyan analîz dike, `item.rs` `async fn`-an analîz dike; derve rêvebirina taybetmendiyan `AttrCfg`, danasîna fonksiyonê `FnSpec` û xetayên bi spanê `ParseErr` dide.

## Bikaranîn û navber

`#[hio::main]` û `#[hio::test]` ji crate-ê peyamdarê [hio](https://docs.rs/hio) di bin taybêtiya `macro` ya bi awayekî xweser ve hatî çalakirin ve tên weşandina nû; dikare rasterast `hio_macro::main`, `hio_macro::test` jî were nivîsîn.

Her du tenê `async fn`-an dihundirin, herî zêde yek parametera kontekstê qebûl dikin, parametreyên jenerîk, nûmeta `where`, wergira `self`, û guherînên `const`, `unsafe`, `extern` qebûl nakin.

`#[hio::test]` dema `#[test]` tune be, bi xwe ve zêde dike, û taybetmendiyan û dîtbariya ji alî weşînerê ve jî diparêze, lewma `#[should_panic]` hîn jî bi kar e.

### Parametreyên taybetmendiyê

- `core_cnt = N`: hejmara kerên pozîtîf, piştgiriya pêşgavên desî, `0x`, `0o`, `0b` û veqetandina bi xêza jêrî heye; tenê ji bo `mode = "each"` tê bikaranîn, li `master` de nivîsandina `N` rasterast xeletî dide.
- `core_cnt = "all"`: hemû kerên lojîkî yên ku topolojiya platformê destûrê dide bikar tîne. Tenê ji bo `mode = "each"` tê bikaranîn, li `master` de rasterast xeletî dide.
- `core_cnt = "p_core"`: pêşî lêçiyên performansê bikar tîne; dema lêçiya performansê tune be, vedigere hemû lêçiyên destûdar. `master` tenê ji wê dibe ku lêçiya girêdayî diyar bike, hejmara lêçîyan her dem 1 e.
- `mode = "master"`: moda xweser. Yek lêçiya koordîneyê yek future-ê dikişîne, qîmeta vedanê wekî xwe vedigerîne.
- `mode = "each"`: her lêçî yek kopya future-ê bi kar tîne, qîmeta lêçiya 0-ê vedigerîne. Dema tipa vedanê `Result<...>` ya rasterast be, her lêçî ku `Err` vegere, hemû ew xetayê vedigerîne; alyasên tipê di naskirinê de nayên bikaranîn.
- `mock = true` an tenê `mock`: tenê ji bo `#[hio::test]`, ajandera `hio_mock::MockDriver` bikar tîne, crate-ê testê divê rasterast ser [hio_mock](https://docs.rs/hio_mock) be. Nikare bi `mode = "each"` an `core_cnt` re bi awayekî heman were bikaranîn.
- `mock = false`: bi awayekî zelal ajandera mockê diqetîne, runtime-ê platformê bikar tîne.
- `crate = <nîşanker>`: dema crate-ê peyamdarê `hio` bi alyasê were werbestandin, nîşankerê rastî diyar dike.

### Navçeya lêçiya yek

```rust
use std::io;

// Moda xweser a master: lêçiya koordîneyê future-ê dikişîne, qîmeta vedanê wekî xwe derdikeve
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Multi-lêçî sîmetrîk

```rust
use std::io;

use hio::CoreCtx;

// 4 lêçî her yek kopya future-ê bi kar tîne; qîmeta lêçiya 0-ê vedigerîne, her lêçî ku xetayê bike, hemû xetayê bike
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Têketina ajandera mock

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Li ser ajandera diyarker tê çalakkirin, parameterekî Rc<MockDriver> e
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Testa her lêçiyê

```rust
use hio::CoreCtx;

// Her lêçî yek kopya bi kar tîne; CoreCtx core_idx, cpu û driver() peyda dike
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
