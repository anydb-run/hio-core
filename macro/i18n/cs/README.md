# hio_macro

Procesní makro crate hio, které seskupí `async fn` do přímo spustitelného vstupu nebo testu.

Makro v době kompilace analyzuje atributy a signaturu funkce a rozvine se na synchronní obalovou funkci: uvnitř se zachová původní asynchronní tělo funkce, zvenku se podle počtu jader a režimu provedení sestaví a ovládá runtime. Když jsou atributy nebo signatura neplatné, makro vygeneruje `compile_error!` na pozici chybného tokenu.

## Hlavní vlastnosti

- Neuvádí se žádné externí makro knihovny: lexikální analýza a rekurzivně sestupná syntaktická analýza používají pouze standardní knihovnu `proc_macro`, bez závislosti na knihovnách jako `syn`, `quote` atd.
- Analyzátor lze testovat nezávisle: `src/parse/` abstrahuje rozsah a původní tokeny pomocí obecných typů, testy jsou v `tests/parse.rs` a běží mimo server `proc_macro`.
- Analyza atributů v době kompilace: `core_cnt`, `mode`, `mock`, `crate` se kontrolují položka po položce; duplicitní, neznámé nebo s neplatnou hodnotou atributy vyvolají chybu na příslušném tokenu.
- Jednojádrový a symetrický vícejádrový: `master` ovládá future na jednom koordinujícím jádru a vrací výsledek beze změny; `each` spustí po jednom future na každém jádru a agreguje výsledky všech jader.
- Testy se simulovaným řidičem: `mock = true` přepne na deterministický `hio_mock::MockDriver`, testy lze spustit bez interakce se schedulers operačního systému.

## Uspořádání souborů

- `src/lib.rs`: vstupy dvou atributových maker `main` a `test`, včetně logiky uchovávání tokenů, emitování úryvků kódu a rozvíjení.
- `src/parse/`: čistě Rustový rekurzivně sestupný analyzátor. `mod.rs` definuje model tokenů a sdílené pomocné funkce, `attr.rs` analyzuje parametry atributů, `item.rs` analyzuje `async fn`; navenek poskytuje konfiguraci atributů `AttrCfg`, popis funkce `FnSpec` a chybu s rozsahem `ParseErr`.

## Použití a rozhraní

`#[hio::main]` a `#[hio::test]` jsou přeexportovány facade crate [hio](https://docs.rs/hio) pod výchozí povolenou funkcí `macro`; lze je také psát přímo jako `hio_macro::main`, `hio_macro::test`.

Oba mohou modifikovat pouze `async fn`, přijímají maximálně jeden kontextový parametr; nepříjímají obecné parametry, `where` větu, přijímatele `self` ani modifikátory `const`, `unsafe`, `extern`.

`#[hio::test]` automaticky doplní `#[test]`, pokud chybí, a zachová existující atributy a viditelnost volajícího, takže `#[should_panic]` nadále platí.

### Parametry atributů

- `core_cnt = N`: kladné celé číslo jáder, podporuje desetinný zápis i prefixy `0x`, `0o`, `0b` a oddělovače ve formě podtržítek; platí pouze pro `mode = "each"`, v režimu `master` zadání `N` přímo způsobí chybu.
- `core_cnt = "all"`: použije všechna logická jádra, která topologie platformy umožňuje. Platí pouze pro `mode = "each"`, v režimu `master` přímo způsobí chybu.
- `core_cnt = "p_core"`: přednostní použití výkonových jader; při jejich absenci se vrátí ke všem povoleným jádram. `master` používá jen k rozhodnutí o přiřazeném jádru, počet jader je vždy 1.
- `mode = "master"`: výchozí režim. Jedno koordinující jádro ovládá jeden future a vrací jeho návratovou hodnotu beze změny.
- `mode = "each"`: každé jádro spustí jeden future, vrací se hodnota z jádra č. 0. Je-li návratový typ doslovně `Result<...>`, pokud jakékoliv jádro vrátí `Err`, celá funkce vrátí tuto chybu; typové aliasy se do rozpoznávání nepočítají.
- `mock = true` nebo jen `mock`: pouze pro `#[hio::test]`, přepíná na `hio_mock::MockDriver`, testovací crate musí mít přímou závislost na [hio_mock](https://docs.rs/hio_mock). Nelze použít současně s `mode = "each"` ani s `core_cnt`.
- `mock = false`: explicitně vypne simulovaný řidič, použije se runtime platformy.
- `crate = <identifikátor>`: když se facade crate `hio` importuje pod aliasem, určuje skutečný identifikátor.

### Jednojádrový vstup

```rust
use std::io;

// Výchozí režim master: jedno koordinující jádro ovládá future, návratová hodnota se předává beze změny
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Symetrický vícejádrový

```rust
use std::io;

use hio::CoreCtx;

// 4 jádra, každé spustí jeden future; vrátí se hodnota z jádra č. 0, chyba libovolného jádra způsobí chybu celku
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Test se simulovaným řidičem

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Běží na deterministickém řidiči, parametr je Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Test na jádro

```rust
use hio::CoreCtx;

// Každé jádro spustí jeden future; CoreCtx poskytuje core_idx, cpu a driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
