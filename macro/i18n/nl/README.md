# hio_macro

een proc-macro-crate voor hio die `async fn` assembleert tot direct uitvoerbare entrypoints of tests.

De macro analyseert attributen en functiesignaturen op compileertijd en ontvouwt ze tot een synchrone wrapperfunctie: intern behoudt ze de oorspronkelijke async-functiebody, extern bouwt ze de runtime op basis van het aantal kernen en de uitvoeringsmodus en stuurt deze aan. Wanneer een attribuut of signature ongeldig is, genereert de macro een `compile_error!` op de positie van het fouttoken.

## Kernfuncties

- Geen externe macro-bibliotheken: de lexicale analyse en de recursive-descent-parsering maken uitsluitend gebruik van de standaardlibrary `proc_macro`, zonder afhankelijkheid van bibliotheken zoals `syn` of `quote`.
- De parser is onafhankelijk testbaar: `src/parse/` abstrahiert spans en ruwe tokens via generici; de tests staan in `tests/parse.rs` en draaien zonder de `proc_macro`-server.
- Compilertijd-attributenanalyse: `core_cnt`, `mode`, `mock`, `crate` worden een voor een gevalideerd; dubbleer, onbekende of ongeldige waarden geven een fout op het desbetreffende token.
- Enkelcore en symmetrische multicore: `master` stuurt een future aan op één coördinerende kern en geeft het resultaat ongewijzigd terug; `each` voert per kern een kopie van de future uit en aggregatieert de resultaten van alle kernen.
- Mock-driver-testen: `mock = true` schakelt over naar de deterministische `hio_mock::MockDriver`, zodat tests kunnen draaien zonder de OS-scheduler aan te raken.

## Bestandsindeling

- `src/lib.rs`: de entrypoints voor de `main`- en `test`-attributmactro's, plus tokenbehoud, code-fragmentuitgift en ontvouwllogica.
- `src/parse/`: een pure-Rust recursive-descent-parser. `mod.rs` definieert het tokenmodel en gedeelde hulpen; `attr.rs` parseert attribuutargumenten; `item.rs` parseert `async fn`. Naar buiten worden de attributconfiguratie `AttrCfg`, de functieomschrijving `FnSpec` en de fout met span `ParseErr` aangeboden.

## Gebruik en interface

`#[hio::main]` en `#[hio::test]` worden door de [hio](https://docs.rs/hio)-facade-crate heruitgevoerd onder de `macro`-feature (standaard ingeschakeld); je kunt ook direct `hio_macro::main` en `hio_macro::test` schrijven.

Beide kunnen alleen een `async fn` versieren en accepteren hoogstens één contextparameter; generische parameters, `where`-clauses, `self`-ontvangers en de modificatoren `const`, `unsafe` en `extern` worden niet geaccepteerd.

`#[hio::test]` voegt automatisch `#[test]` toe wanneer deze ontbreekt en behoudt de reeds aanwezige attributen en zichtbaarheid van de aanroeper, dus `#[should_panic]` blijft van toepassing.

### Attribuutargumenten

- `core_cnt = N`: positief geheel aantal cores, met ondersteuning voor decimale, `0x`, `0o` en `0b`-prefixen en underscores als scheidingsteken; alleen geldig bij `mode = "each"`, bij `master` leidt het opgeven van `N` direct tot een fout.
- `core_cnt = "all"`: gebruikt alle logische cores die door de platformtopologie worden toegestaan. Alleen geldig bij `mode = "each"`, bij `master` leidt dit direct tot een fout.
- `core_cnt = "p_core"`: prefereer prestatiekernen; zonder prestatiekernen valt terug op alle toegestane kernen. `master` gebruikt dit alleen om de gekoppelde kern te bepalen; het kernaantal blijft 1。
- `mode = "master"`: de standaardmodus. Een coördinerende kern stuurt een future aan en geeft de terugkeerwaarde ongewijzigd terug.
- `mode = "each"`: elke kern voert een kopie van de future uit en de waarde van kern 0 wordt teruggegeven. Is het terkeertype letterlijk `Result<...>`, dan zorgt een `Err` van willekeurige kern voor het teruggeven van die fout; typealiases worden niet herkend.
- `mock = true` of kaal `mock`: uitsluitend voor `#[hio::test]`; schakelt over op `hio_mock::MockDriver` en de test-crate moet direct afhankelijk zijn van [hio_mock](https://docs.rs/hio_mock). Niet te combineren met `mode = "each"` of `core_cnt`.
- `mock = false`: schakelt de mock-driver expliciet uit en gebruikt de platformruntime.
- `crate = <identificeer>`: wanneer de `hio`-facade-crate onder een alias is geïmporteerd, geef hier de werkelijke identificeer op.

### Enkelt-kerninvoer

```rust
use std::io;

// Standaard master-modus: één coördinerende kern stuurt de future aan; de terugkeerwaarde gaat ongewijzigd door
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Symmetrische multicore

```rust
use std::io;

use hio::CoreCtx;

// 4 kernen voeren elk een kopie uit; de waarde van kern 0 wordt teruggegeven; als een willekeurige kern een fout geeft, faalt het geheel
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Mock-driver-test

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Draait op een deterministische driver; de parameter is Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Per-kern-test

```rust
use hio::CoreCtx;

// Elke kern voert een kopie uit; CoreCtx biedt core_idx, cpu en driver() aan
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
