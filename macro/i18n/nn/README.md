# hio_macro

Prosesmakro-crate for hio som set saman `async fn` til direkte kørbare inngangspunkt eller tester.

Makroen tolkar attributter og funksjonssignaturar i kompileringsfasen og utvidar dei til ein synkron vrapfunksjon: innsida beheld den opphavlege asynkrone funksjonslegamen, utsida bygger køretid basert på kjerneantall og utførsingsmodus og driv han. Når attributt eller signatur er ugyldig, genererer makroen `compile_error!` ved den aktuelle tokenen.

## Hovudeigenskapar

- Ingen eksterne makrobibliotek: leksisk analyse og rekursiv top-ned-analyse bruker berre standardbiblioteket `proc_macro`, utan avhengigheit av bibliotek som `syn`, `quote` m.m.
- Analyseren kan testast uavhengig: `src/parse/` abstraherer span og råe tokens med generisk abstraksjon, testa ligg i `tests/parse.rs` og kjører utan `proc_macro`-tjeneren.
- Attributtanalyse i kompileringsfasen: `core_cnt`, `mode`, `mock`, `crate` blir validera ein for ein; dubletterte, ukjende eller ulovlege attributtar feilklarar ved den respektive tokenen.
- Enkelkjern og symmetrisk fleirkjern: `master` driv ein future på éi koordinerande kjern og returnerer resultatet uendra; `each` kjører ein future per kjern og samlar resultat frå alle kjernar.
- Simulert drivertest: `mock = true` byter til deterministisk `hio_mock::MockDriver`, testa kan køyrast utan å røre operativsystemets planleggjaren.

## Filsamansetjing

- `src/lib.rs`: to attributtmakro-inngangspunkt, `main` og `test`, samt tokenbevaring, kodesnutte-emisjon og utvidingslogikk.
- `src/parse/`: rein Rust-rekursiv top-ned-analysator. `mod.rs` definerer tokenmodellen og felles hjelpemiddel, `attr.rs` parsar attributt-parametrar, `item.rs` parsar `async fn`; gjev ut attributtkonfigurasjon `AttrCfg`, funksjonsbeskriving `FnSpec` og feil med span `ParseErr`.

## Bruk og grensesnitt

`#[hio::main]` og `#[hio::test]` vert gjeneksporterte av fasadecraten [hio](https://docs.rs/hio) under den standardaktive `macro`-eigenskapen; dei kan òg skrivast direkte som `hio_macro::main` og `hio_macro::test`.

Begge kan berre dekorere `async fn`, tek i mot høgst éin kontekstparameter, og accepterer ikkje generiske parametrar, `where`-setningar, `self`-mottakar, eller `const`, `unsafe`, `extern`-modifikatorar.

`#[hio::test]` fyller på `#[test]` automatisk når det manglar, og beheld kallarens eksisterande attributtar og synlegheit, slik at `#[should_panic]` framleis verkar.

### Attributt-parametrar

- `core_cnt = N`: Talet på kjernar, eit positivt heiltal; støttar desimalt format, prefiksa `0x`, `0o`, `0b` og skiljing med understrek. Berre brukt når `mode = "each"`; å skrive `N` under `master` gir direkte feil.
- `core_cnt = "all"`: Brukar alle logiske kjernar som plattformtopologien tillèt. Berre brukt når `mode = "each"`; under `master` gir det direkte feil.
- `core_cnt = "p_core"`: prioriterer ytelseskjernar; utan ytelseskjernar fell det attende til alle tillatne kjernar. `master` brukar det berre for å velje knytt kjern, kjerneantall er alltid 1.
- `mode = "master"`: standardmodus. Éi koordinerande kjern driv ein future og returnerer returveien uendra.
- `mode = "each"`: kvar kjern kjører sin eigen future, returnerer verdien frå kjern 0. Når returtypen er bokstaveleg `Result<...>`, vert `Err` frå den første kjernen som gir `Err` returnert som den samla feilen; typealiasar gjer ikkje del i gjenkjenninga.
- `mock = true` eller berre `mock`: berre for `#[hio::test]`, byter til `hio_mock::MockDriver`, test-craten må vere direkte avhengig av [hio_mock](https://docs.rs/hio_mock). Kan ikkje brukast saman med `mode = "each"` eller `core_cnt`.
- `mock = false`: slå av simulert driv explicit, bruk plattformens køretid.
- `crate = <identifikator>`: når `hio`-fasadecraten blir importert med alias, angir ein den faktiske identifikatoren.

### Enkelkjern-inngangspunkt

```rust
use std::io;

// Standard master-modus: éi koordinerande kjern driv future, returveien sendst ut uendra.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Symmetrisk fleirkjern

```rust
use std::io;

use hio::CoreCtx;

// 4 kjernar kjører kvar sin; returnerer verdien frå kjern 0, om éin kjern feilar feilar det heile.
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Simulert drivertest

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Køyrast på deterministisk drivar, parameteren er Rc<MockDriver>.
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Test per kjern

```rust
use hio::CoreCtx;

// Kvar kjern kjører sin eigen; CoreCtx gjev core_idx, cpu og driver().
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
