# hio_macro

hio's procedurmakro-crate, der omskriver `async fn` til direkte kørbare indgange eller tests.

Makroen parserer attributter og funktionsignaturer på compile-tid og udvides til en synkron wrapper-funktion: internt bevares den oprindelige asynkrone funktionskrop, eksternt konstrueres et runtime baseret på antallet af kerner og udføringsmode, som derefter driveres. Er attributter eller signatur ugyldige, genererer makroen `compile_error!` på den fejlende tokens position.

## Kerneegenskaber

- Indfører ingen eksterne makrobiblioteker: leksisk analyse og rekursiv nedstigning-parsing anvender udelukkende standardbiblioteket `proc_macro` og er uafhængig af biblioteker som `syn` og `quote`.
- Parseren kan testes uafhængigt: `src/parse/` abstraherer spans og rå tokens generisk, tests ligger i `tests/parse.rs` og kører uden for `proc_macro`-serveren.
- Attribut-parsing på compile-tid: `core_cnt`, `mode`, `mock` og `crate` valideres enkeltvis; gentagne, ukendte eller ugyldige attributter rapporteres ved det pågældende token.
- Enkeltkerne og symmetrisk mangekerne: `master` driver en future på en koordinerende kerne og returnerer resultatet uændret; `each` kører en instans af futuren pr. kerne og aggregerer resultaterne fra alle kerner.
- Simuleret driver-test: `mock = true` skifter til den deterministiske `hio_mock::MockDriver`, så tests kan køres uden at involvere operativsystemets scheduler.

## Filstruktur

- `src/lib.rs`: to attributmakro-indgange, `main` og `test`, samt token-bevarelse, udsendelse af kodefragmenter og udvidelseslogik.
- `src/parse/`: en ren Rust rekursiv nedstigning-parser. `mod.rs` definerer token-modellen og fælles hjælpefunktioner, `attr.rs` parser attributparametre, `item.rs` parser `async fn`; eksternt eksponeres attributkonfigurationen `AttrCfg`, funktionsbeskrivelsen `FnSpec` og span-bærende fejl `ParseErr`.

## Anvendelse og interface

`#[hio::main]` og `#[hio::test]` geneksporteres af [hio](https://docs.rs/hio) facade-crate under den som standard aktiverede `macro`-feature; man kan også skrive `hio_macro::main` og `hio_macro::test` direkte.

Begge kan kun dekorere `async fn`, accepterer i højest én kontekstparameter, og accepterer ikke generiske parametre, `where`-klausuler, `self`-modtager samt `const`, `unsafe` eller `extern`-dekorationer.

`#[hio::test]` tilføjer automatisk `#[test]`, hvis den mangler, og bevarer kalderens eksisterende attributter og synlighed, så `#[should_panic]` fortsat gælder.

### Attributparametre

- Et positivt heltal for antallet af kerner, der understøtter decimal notation samt præfikserne `0x`, `0o`, `0b` og understregning som separator; bruges udelukkende ved `mode = "each"`. Indtastning af `N` under `master` medfører fejl.
- Bruger alle logiske kerner, som platformstopologien tillader. Bruges udelukkende ved `mode = "each"`. Under `master` medfører det fejl.
- `core_cnt = "p_core"`: foretrækker performance-kerner; hvis ingen performance-kerner er tilgængelige, falder tilbage til alle tilladte kerner. `master` bruger det kun til at beslutte bindingskernen, kernetallet er altid 1.
- `mode = "master"`: standardmode. En koordinerende kerne driver en future og returnerer dens returnværdi uændret.
- `mode = "each"`: hver kerne kører en instans af futuren, og værdien fra kerne 0 returneres. Hvis returntypen er det direkte `Result<...>`, returneres den pågældende fejl for hele operationen, hvis nogen kerne returnerer `Err`; typealiaser deltager ikke i genkendelsen.
- `mock = true` eller blot `mock`: bruges udelukkende til `#[hio::test]`, skifter til `hio_mock::MockDriver`, test-cratet skal have en direkte afhængighed af [hio_mock](https://docs.rs/hio_mock). Kan ikke bruges sammen med `mode = "each"` eller `core_cnt`.
- `mock = false`: slukker eksplicit for den simulerede driver og bruger platform-runtime.
- `crate = <identifikator>`: angiver den faktiske identifikator, når `hio` facade-cratet importeres under et alias.

### Enkeltkerne-indgang

```rust
use std::io;

// Standard master-mode: en koordinerende kerne driver futuren, returnværdien sendes ud uændret
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Symmetrisk mangekerne

```rust
use std::io;

use hio::CoreCtx;

// 4 kerner kører hver sin instans; værdien fra kerne 0 returneres, hvis nogen kerne fejler, fejler helheden
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Simuleret driver-test

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Kører på en deterministisk driver, parameter er Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Pr. kerne-test

```rust
use hio::CoreCtx;

// Hver kerne kører sin instans; CoreCtx giver core_idx, cpu og driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
