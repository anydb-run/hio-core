# hio_macro

Crate di macro procedurale di hio, che assembla le `async fn` in entry point o test eseguibili direttamente.

La macro analizza attributi e firme delle funzioni in fase di compilazione, espandendole in una funzione wrapper sincrona: internamente conserva il corpo della funzione asincrona originale, esternamente costruisce e guida il runtime in base al numero di core e alla modalità di esecuzione. Se un attributo o una firma non sono validi, la macro genera `compile_error!` nella posizione del token errato.

## Caratteristiche principali

- Non introduce librerie macro esterne: l'analisi lessicale e la parsing a discesa ricorsiva utilizzano esclusivamente la libreria standard `proc_macro`, senza dipendere da `syn`, `quote` o altre librerie analoghe.
- Il parser è testabile in modo indipendente: `src/parse/` astrae span e token grezzi tramite generici; i test si trovano in `tests/parse.rs` e vengono eseguiti senza il server `proc_macro`.
- Analisi degli attributi in fase di compilazione: `core_cnt`, `mode`, `mock`, `crate` vengono verificati uno per uno; attributi duplicati, sconosciuti o con valori non validi producono un errore sul token corrispondente.
- Single-core e multi-core simmetrico: `master` guida il future su un core coordinatore e ne restituisce il risultato inalterato; `each` esegue una copia del future su ogni core e aggrega i risultati di tutti i core.
- Test con driver simulato: `mock = true` sostituisce il driver con il deterministico `hio_mock::MockDriver`, consentendo ai test di essere eseguiti senza interagire con lo scheduler del sistema operativo.

## Struttura dei file

- `src/lib.rs`: gli entry point delle due macro di attributo `main` e `test`, oltre alla logica di conservazione dei token, emissione di frammenti di codice ed espansione.
- `src/parse/`: parser a discesa ricorsiva in Rust puro. `mod.rs` definisce il modello dei token e gli helper condivisi, `attr.rs` analizza i parametri degli attributi, `item.rs` analizza le `async fn`; verso l'esterno espone la configurazione degli attributi `AttrCfg`, la descrizione della funzione `FnSpec` e l'errore con span `ParseErr`.

## Utilizzo e interfaccia

`#[hio::main]` e `#[hio::test]` vengono ri-esportati dal crate di facciata [hio](https://docs.rs/hio) sotto la feature `macro`, abilitata di default; è anche possibile scrivere direttamente `hio_macro::main`, `hio_macro::test`.

Entrambi possono decorare solo `async fn`, accettano al massimo un parametro di contesto e non ammettono parametri generici, clausole `where`, riceventi `self`, né modificatori `const`, `unsafe` o `extern`.

`#[hio::test]` aggiunge automaticamente `#[test]` se assente e conserva gli attributi e la visibilità già presenti nel chiamante, quindi `#[should_panic]` rimane effettivo.

### Parametri degli attributi

- `core_cnt = N`: numero di core intero positivo; supporta i prefissi decimali, `0x`, `0o`, `0b` e i separatori di sottolineatura; utilizzabile solo con `mode = "each"`: specificare `N` in modalità `master` genera un errore.
- `core_cnt = "all"`: utilizza tutti i core logici consentiti dalla topologia della piattaforma. Utilizzabile solo con `mode = "each"`: specificare in modalità `master` genera un errore.
- `core_cnt = "p_core"`: dà priorità ai core di performance; in assenza di core di performance ricade su tutti i core consentiti. `master` lo usa solo per determinare il core a cui legarsi; il numero di core resta sempre 1.
- `mode = "master"`: modalità predefinita. Un core coordinatore guida un future e ne restituisce il valore di ritorno inalterato.
- `mode = "each"`: ogni core esegue una copia del future; viene restituito il valore del core 0. Se il tipo di ritorno è un letterale `Result<...>`, il primo core che restituisce `Err` fa sì che l'intero risultato sia quell'errore; gli alias di tipo non vengono riconosciuti.
- `mock = true` oppure `mock` senza valore: esclusivamente per `#[hio::test]`; sostituisce il driver con `hio_mock::MockDriver`. Il crate di test deve dipendere direttamente da [hio_mock](https://docs.rs/hio_mock). Non è compatibile con `mode = "each"` né con `core_cnt`.
- `mock = false`: disattiva esplicitamente il driver simulato, utilizzando il runtime della piattaforma.
- `crate = <identificatore>`: quando il crate di facciata `hio` è importato con un alias, specifica l'identificatore effettivo.

### Entry point single-core

```rust
use std::io;

// Modalità master predefinita: un core coordinatore guida il future, il valore di ritorno viene restituito inalterato
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Multi-core simmetrico

```rust
use std::io;

use hio::CoreCtx;

// 4 core, ciascuno esegue una copia; restituisce il valore del core 0, se un core produce un errore l'intero risultato è in errore
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Test con driver simulato

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Eseguito su un driver deterministico, il parametro è `Rc<MockDriver>`
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Test per core

```rust
use hio::CoreCtx;

// Ogni core esegue una copia; `CoreCtx` mette a disposizione `core_idx`, `cpu` e `driver()`
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
