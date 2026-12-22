# hio_macro

Crate i makroprocesit për hio, që mblidh `async fn` në hyrje ose testë që ekzekutohen drejtpërdrejt.

Makroi analizon atributet dhe nënshkrimet e funksioneve në kohën e përpilimit dhe i zgjeron në një funksion zërs sinkron: brenda ruaj trupin origjinal asinkron të funksionit, jashtë ndërton runtime-in sipas numrit të bërtheve dhe modelit të ekzekutimit dhe e drejton atë. Kur atributet ose nënshkrimi janë të pavlefshëm, makroi gjeneron `compile_error!` në pozicionin e token-it të gabuar.

## Vetitë kryesore

- Nuk fut librari makro të jashtme: analiza leksikore dhe analiza me zbritje rekursive përdorin vetëm librarinë standarde `proc_macro`, pa varësi ndaj librarisë `syn`, `quote` etj.
- Analizuesi mund të testohet pavarësisht: `src/parse/` i abstrakton span-at dhe token-at e ngjeshëm me gjeneralitet, testet ndodhen në `tests/parse.rs` dhe ekzekutohen jashtë serverit `proc_macro`.
- Analiza e atributeve në kohën e përpilimit: `core_cnt`, `mode`, `mock`, `crate` verifikohen një nga një; atributet e dubluara, të panjohura ose me vlera të pavlefshme raportojnë gabim te token-i përkatës.
- Bërthe e vetme dhe shumë bërthe simetrike: `master` drejton një future në një bërthe koordinatorse dhe kthen rezultatin siç është; `each` ekzekuton një kopje të futures-it në çdo bërthe, duke mbledhur rezultinet e secilës bërthe.
- Teste me drejtues simulues: `mock = true` kalon në `hio_mock::MockDriver` deterministik, testet mund të ekzekutohen pa prekur planifikuesin e sistemit operacional.

## Struktura e skedarëve

- `src/lib.rs`: dy hyrjet e makrove të atributit `main` dhe `test`, si dhe logjika e ruajtjes së token-ave, emetimi i fraganëve të kodit dhe zgjerimi.
- `src/parse/`: analizues i pastër Rust me zbritje rekursive. `mod.rs` përcakton modelin e token-ave dhe ndihmëset e përbashkëta, `attr.rs` analizon parametrat e atributave, `item.rs` analizon `async fn`; jashtë ofron konfigurimin e atributit `AttrCfg`, përshkrimin e funksionit `FnSpec` dhe gabimin me span `ParseErr`.

## Përdorimi dhe ndërfaqja

`#[hio::main]` dhe `#[hio::test]` re-eksportohen nga crate-i fasadë [hio](https://docs.rs/hio) nën veçorinë `macro` e aktivizuar si parashikim; mund të shkruhen edhe direkt `hio_macro::main`, `hio_macro::test`.

Të dyja mund të dekorojnë vetëm `async fn`, pranojnë deri në një parametr konteksti, nuk pranojnë parametra gjeneralë, frazat `where`, marrësit `self`, asyhtu edhe moderatorët `const`, `unsafe`, `extern`.

`#[hio::test]` e shton automatikisht `#[test]` kur mungon dhe ruaj atributet si dhe dukshmërinë ekzistuese të thirrësit, prandaj `#[should_panic]` vazhdon të vlejë.

### Parametrat e atributit

- `core_cnt = N`: numri i bërthamave, numër i plotë pozitiv; mbështet paraqitjet dhjetore, paraqitjet `0x`, `0o`, `0b` dhe ndarjen me nënvizë; përdoret vetëm kur `mode = "each"`; në `master`, shkruarja e `N` jep gabim direkt.
- `core_cnt = "all"`: përdor të gjitha bërthamat logjike që lejon topologjia e platformës. Përdoret vetëm kur `mode = "each"`; në `master`, jep gabim direkt.
- `core_cnt = "p_core"`: preferon bërthet e performancës; kur nuk ka bërthe performancës, kthehet te të gjitha bërthet e lejuara. `master` e përdor vetëm për të përcaktuar bërthën e lidhur, numri i bërtheve është gjithmonë 1.
- `mode = "master"`: modeli i parashikuar. Një bërthe koordinatorse drejton një future dhe kthen vlerën e tij të kthimit siç është.
- `mode = "each"`: çdo bërthe ekzekuton një kopje të futures-it, kthen vlerën e bërthës 0. Kur tipi i kthimit është literal `Result<...>`, çdo bërthe që kthen `Err` bën që tërësia të kthet atë gabim; alias-et e tipeve nuk përfshihen në njohje.
- `mock = true` ose `mock` i shkruar vetëm: vetëm për `#[hio::test]`, kalon në `hio_mock::MockDriver`, crate-i i testit duhet të varet direkt nga [hio_mock](https://docs.rs/hio_mock). Nuk mund të përdoret njëkohësisht me `mode = "each"` ose `core_cnt`.
- `mock = false`: çmuesht e fik drejtuesin simulues, përdor runtime-in e platformës.
- `crate = <identifikues>`: kur crate-i fasadë `hio` importohet me alias, përcakton identifikuesin real.

### Hyrje me një bërthe

```rust
use std::io;

// Model i parashikuar master: një bërthe koordinatorse drejton futures, vlera e kthimit kalon siç është
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Shumë bërthe simetrike

```rust
use std::io;

use hio::CoreCtx;

// 4 bërthe, secila ekzekuton një kopje; kthen vlerën e bërthës 0, çdo gabim te ndonjë bërthe shkakton gabim tërësor
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Teste me drejtues simulues

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Ekzekutohet mbi një drejtues deterministik, parametri është Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Teste për secilën bërthe

```rust
use hio::CoreCtx;

// Çdo bërthe ekzekuton një kopje; CoreCtx ofron core_idx, cpu dhe driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
