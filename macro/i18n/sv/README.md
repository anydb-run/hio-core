# hio_macro

En processmakro-crate för hio som omvandlar `async fn` till en direkt körbar startpunkt eller ett direkt körbart test.

Makrot tolkar attribut och funktionssignatur vid kompilering och expanderar till en synkron omslagsfunktion: den ursprungliga asynkrona funktionskroppen behålls internt, medan en runtime externt byggs upp och drivs utifrån antal kärnor och exekveringsläge. Om ett attribut eller en signatur är ogiltig genererar makrot `compile_error!` vid den felaktiga tokenen.

## Centrala egenskaper

- Inga externa makrobibliotek: den lexikala analysen och parsningen med rekursiv nedstigning använder endast standardbibliotekets `proc_macro`, utan beroenden till `syn`, `quote` eller andra bibliotek.
- Parsern kan testas separat: `src/parse/` använder generiska abstraktioner för spann och råa token; testerna finns i `tests/parse.rs` och körs oberoende av `proc_macro`-servern.
- Attributparsning vid kompilering: `core_cnt`, `mode`, `mock` och `crate` valideras ett i taget; dubbletter, okända attribut och attribut med ogiltiga värden ger fel vid motsvarande token.
- Enkelkärnigt och symmetriskt flerkärnigt läge: `master` driver en future på en koordineringskärna och returnerar resultatet oförändrat; `each` kör en instans av future:n på varje kärna och sammanställer resultaten från samtliga kärnor.
- Test med simulerad drivrutin: `mock = true` använder i stället den deterministiska `hio_mock::MockDriver`, så att testerna kan köras utan att gå via operativsystemets schemaläggare.

## Filstruktur

- `src/lib.rs`: ingångarna för attributmakrona `main` och `test`, samt logik för att bevara token, generera kodfragment och expandera makron.
- `src/parse/`: en parser för rekursiv nedstigning skriven enbart i Rust. `mod.rs` definierar tokenmodellen och gemensamma hjälpfunktioner, `attr.rs` tolkar attributparametrar och `item.rs` tolkar `async fn`; externt exponeras attributkonfigurationen `AttrCfg`, funktionsbeskrivningen `FnSpec` och felet `ParseErr` med spann.

## Användning och gränssnitt

`#[hio::main]` och `#[hio::test]` återexporteras av fasad-crate:n [hio](https://docs.rs/hio) med feature:n `macro`, som är aktiverad som standard; det går även att skriva `hio_macro::main` och `hio_macro::test` direkt.

Båda kan endast användas på `async fn`, accepterar högst en kontextparameter och tillåter inte generiska parametrar, `where`-satser, `self`-mottagare eller modifierarna `const`, `unsafe` och `extern`.

`#[hio::test]` lägger automatiskt till `#[test]` om det saknas och bevarar anroparens befintliga attribut och synlighet, så `#[should_panic]` fortsätter att gälla.

### Attributparametrar

- `core_cnt = N`: Positivt heltal som anger antalet kärnor; stödjer decimala värden, prefixen `0x`, `0o` och `0b`, samt understreck som separator. Används endast med `mode = "each"`; att ange `N` under `master` ger ett fel direkt.
- `core_cnt = "all"`: Använder alla logiska kärnor som plattformstopologin tillåter. Används endast med `mode = "each"`; under `master` ger det ett fel direkt.
- `core_cnt = "p_core"`: prioriterar prestandakärnor; om inga prestandakärnor finns används alla tillåtna kärnor i stället. `master` använder värdet endast för att avgöra vilken kärna som ska bindas, och antalet kärnor är alltid 1.
- `mode = "master"`: standardläget. En koordineringskärna driver en future och returnerar dess returvärde oförändrat.
- `mode = "each"`: kör en future per kärna och returnerar värdet från kärna 0. Om returtypen anges bokstavligen som `Result<...>` och någon kärna returnerar `Err` returneras det felet som slutresultat; typaliaser beaktas inte vid identifieringen.
- `mock = true` eller bara `mock`: endast för `#[hio::test]`; använder i stället `hio_mock::MockDriver`, och test-crate:n måste ha ett direkt beroende till [hio_mock](https://docs.rs/hio_mock). Kan inte användas samtidigt som `mode = "each"` eller `core_cnt`.
- `mock = false`: stänger uttryckligen av den simulerade drivrutinen och använder plattformens runtime.
- `crate = <identifierare>`: anger den faktiska identifieraren när fasad-crate:n `hio` importeras under ett alias.

### Enkelkärnig startpunkt

```rust
use std::io;

// Standardläget master: en koordineringskärna driver future:n och skickar vidare dess returvärde oförändrat
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Symmetriskt flerkärnigt läge

```rust
use std::io;

use hio::CoreCtx;

// Var och en av de 4 kärnorna kör en future; värdet från kärna 0 returneras, och ett fel på någon kärna ger fel för hela körningen
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Test med simulerad drivrutin

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Körs med en deterministisk drivrutin; parametern är Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Test per kärna

```rust
use hio::CoreCtx;

// Varje kärna kör en egen instans; CoreCtx tillhandahåller core_idx, cpu och driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
