# hio_macro

Prosessmakro-crate for hio som assemblerer `async fn` til direkte kjørte inngangspunkter eller tester.

Makroen analyserer attributter og funksjonssignaturer på kompileringsstadiet og utvider seg til en synkron innpakningsfunksjon: internt bevares det originale asynkrone funksjonslegemet, eksternt bygger den et kjørerutidsmiljø basert på kjerneantall og kjøringsmodus og driver det. Når attributtet eller signaturen er ugyldig, genereres `compile_error!` på posisjonen til den feilaktige tokenen.

## Hovedfunksjoner

- Ingen eksterne makrobibliotek: leksisk analyse og rekursiv nedadgående parsing bruker kun standardbiblioteket `proc_macro`, uten avhengighet av biblioteker som `syn` og `quote`.
- Parseren kan testes uavhengig: `src/parse/` abstraherer strekk og rå token med generiske typer, testene ligger i `tests/parse.rs` og kjører utenfor `proc_macro`-serveren.
- Attributtanalyse på kompileringsstadiet: `core_cnt`, `mode`, `mock` og `crate` verifiseres punkt for punkt; doble, ukjente eller ugyldige attributtposer rapporteres som feil på den tilsvarende tokenen.
- Enkelkjerne og symmetrisk multikjerne: `master` driver en future på en koordinerende kjerne og returnerer resultatet uendret; `each` kjører én future per kjerne og samler resultatene fra alle kjerner.
- Simulert drivertest: `mock = true` bruker istedenfor den deterministiske `hio_mock::MockDriver`, slik at tester kan kjøres uten å berøre operativsystemets planlegger.

## Filoppbygning

- `src/lib.rs`: de to attributtmakroinngangspunktene `main` og `test`, samt tokenbevaring, generering av kodefragmenter og utvidelseslogikk.
- `src/parse/`: ren Rust rekursiv nedadgående parser. `mod.rs` definerer tokenmodellen og felles hjelpefunksjoner, `attr.rs` parser attributtparameter, `item.rs` parser `async fn`; eksternt leveres attributtkonfigurasjonen `AttrCfg`, funksjonsbeskrivelsen `FnSpec` og feilen med strekk `ParseErr`.

## Bruk og grensesnitt

`#[hio::main]` og `#[hio::test]` reeksporteres av fasadecratet [hio](https://docs.rs/hio) under den standardaktive `macro`-funksjonaliteten; de kan også skrives direkte som `hio_macro::main` og `hio_macro::test`.

Begge kan kun benyttes på `async fn`, aksepter i det meste én kontekstparameter, og tillater ikke generiske parametere, `where`-setninger, `self`-mottaker, eller `const`, `unsafe` og `extern`-modifikatorer.

`#[hio::test]` legger automatisk til `#[test]` når den mangler, og beholder kalderens eksisterende attributter og synlighet, slik at `#[should_panic]` fortsatt gjelder.

### Attributtparameter

- `core_cnt = N`: et positivt heltall som angir antall kjerner, med støtte for desimalform og prefiksene `0x`, `0o`, `0b` samt understreker som tallseparator; brukes bare når `mode = "each"`. Hvis `N` skrives i `master`, gis det en feil.
- `core_cnt = "all"`: bruker alle logiske kjerner som plattformtopologien tillater. Brukes bare når `mode = "each"`. Hvis dette angis i `master`, gis det en feil.
- `core_cnt = "p_core"`: foretrekker ytelsekjerner; faller tilbake til alle tillat kjerner når det ikke finnes ytelsekjerner. `master` bruker kun dette for å bestemme bindingskjerne, kjerneantall er alltid 1.
- `mode = "master"`: standardmodus. En koordinerende kjerne driver én future og returnerer dens verdi uendret.
- `mode = "each"`: hver kjerne kjører én future, returnerer kjernenummer 0s verdi. Når returneringstypen er et direkte `Result<...>`, returneres feilen hvis noen kjerne returnerer `Err`; typealiaser gjenkjennes ikke.
- `mock = true` eller bare `mock`: kun for `#[hio::test]`, bruker `hio_mock::MockDriver` i stedet; test-cratet må avhenge direkte av [hio_mock](https://docs.rs/hio_mock). Kan ikke kombineres med `mode = "each"` eller `core_cnt`.
- `mock = false`: skru eksplicit av simulert driver, bruker plattformens kjørerutid.
- `crate = <identifikator>`: når `hio`-fasadecratet importeres med et alias, angir den faktiske identifikatoren.

### Enkelkjerneinngang

```rust
use std::io;

// Standard master-modus: en koordinerende kjerne driver future, returneringsverdien sendes ut uendret
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Symmetrisk multikjerne

```rust
use std::io;

use hio::CoreCtx;

// 4 kjerner kjører hver sin; returnerer kjernenummer 0s verdi, hvis noen kjerne feiler, feiler helheten
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Simulert drivertest

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Kjører på deterministisk driver, parameter er Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Test per kjerne

```rust
use hio::CoreCtx;

// Hver kjerne kjører sin; CoreCtx gir core_idx, cpu og driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
