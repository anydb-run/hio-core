# hio_macro

Crate de macro procedurale hio, care asamblează `async fn` în intrări sau teste gata de rulat.

Macro-ul analizează atributele și semnătura funcției la compilare și se dezvăluie într-o funcție de ambalaj sincron: intern se păstrează corpul funcției asincrone originale, extern se construiește runtime-ul în funcție de numărul de nuclee și modul de execuție, apoi îl conduce. Dacă atributele sau semnătura nu sunt valide, macro-ul generează `compile_error!` la poziția tokenului cu eroare.

## Puncte cheie

- Nu introduce biblioteci externe de macro: analiza lexicală și parsarea recursiv-descendentă folosesc exclusiv `proc_macro` din standard library, fără dependențe de `syn`, `quote` etc.
- Parser-ul poate fi testat independent: `src/parse/` abstractizează generic span-urile și token-urile brute, testele se află în `tests/parse.rs` și rulează fără serverul `proc_macro`.
- Parsarea atribute la compilare: `core_cnt`, `mode`, `mock`, `crate` sunt validate unul câte unul; atributele duplicate, necunoscute sau cu valori nevalide declanșează erori la tokenul corespunzător.
- Nucleu unic și multi-nuclee simetric: `master` conduce un future pe un nucleu de coordonare și returnează rezultatul neschimbat; `each` rulează câte o instanță de future pe fiecare nucleu, agregând rezultatele tuturor nucleelelor.
- Testare cu driver simulat: `mock = true` folosește `hio_mock::MockDriver` determinist, testele pot rula fără a interagia cu agendatorul de procesoare al sistemului de operări.

## Structura fișierelor

- `src/lib.rs`: cele două intrări ale macro-urilor de atribut `main` și `test`, precum și logica de reținere a token-urilor, emiterea fragmentelor de cod și de dezvoltare.
- `src/parse/`: parser recursiv-descendent în Rust pur. `mod.rs` definește modelul de tokeni și auxiliarele comune, `attr.rs` analizează parametrii de atribut, `item.rs` analizează `async fn`; expune configurația de atribute `AttrCfg`, descrierea funcției `FnSpec` și eroarea cu span `ParseErr`.

## Utilizare și interfață

`#[hio::main]` și `#[hio::test]` sunt reexportate de crate-ul de facadă [hio](https://docs.rs/hio) sub feature-ul `macro` activat implicit; se pot scrie direct `hio_macro::main`, `hio_macro::test`.

Ambele pot decora doar `async fn`, acceptă cel mult un parametru de context, nu acceptă parametri generici, clauze `where`, primitor `self`, nici modificatoarele `const`, `unsafe`, `extern`.

`#[hio::test]` completează automat `#[test]` când lipsește, păstrând atributele și vizibilitatea deja existente ale apelantului, deci `#[should_panic]` rămâne în vigoare.

### Parametri de atribut

- `core_cnt = N`: număr de nuclee, un întreg pozitiv, care acceptă prefixele zecimale, `0x`, `0o`, `0b` și separatorii cu underscore; utilizat doar în `mode = "each"`; specificarea lui `N` în modul `master` va genera direct o eroare.
- `core_cnt = "all"`: utilizează toate nucleele logice permise de topologia platformei. Utilizat doar în `mode = "each"`; specificarea sa în modul `master` va genera direct o eroare.
- `core_cnt = "p_core"`: preferă nucleele de performanță; în lipsa acestora revine la toate nucleele permise. `master` îl folosește doar pentru a decide nucleul de legare, numărul de nuclee rămâne mereu 1.
- `mode = "master"`: modul implicit. Un nucleu de coordonare conduce un future și returnează valoarea sa neschimbată.
- `mode = "each"`: fiecare nucleu rulează o instanță de future, se returnează valoarea de pe nucleul 0. Dacă tipul de returnare este literal `Result<...>`, oricare nucleu care returnează `Err` face ca întregul să returneze acea eroare; aliasurile de tip nu sunt recunoscute.
- `mock = true` sau pur și simplu `mock`: exclusiv pentru `#[hio::test]`, folosește `hio_mock::MockDriver`, crate-ul de test trebuie să depindă direct de [hio_mock](https://docs.rs/hio_mock). Nu poate fi folosit simultan cu `mode = "each"` sau `core_cnt`.
- `mock = false`: dezactivează explicit driverul simulat, se folosește runtime-ul platformei.
- `crate = <identificator>`: când crate-ul de facadă `hio` este importat sub un alias, specifică identificatorul real.

### Intrare pe nucleu unic

```rust
use std::io;

// modul master implicit: un nucleu de coordonare conduce future, valoarea de returnare iese neschimbată
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Multi-nuclee simetric

```rust
use std::io;

use hio::CoreCtx;

// 4 nuclee, fiecare rulează o instanță; se returnează valoarea de pe nucleul 0, orice eroare pe un nucleu face ca întregul să eșueze
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Testare cu driver simulat

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// rulează pe un driver determinist, parametrul este Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Test pe nucleu

```rust
use hio::CoreCtx;

// fiecare nucleu rulează o instanță; CoreCtx oferă core_idx, cpu și driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
