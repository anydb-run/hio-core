# hio_macro

Procedurálny makro crate pre hio, ktorý zostavuje `async fn` do priamo spustiteľného vstupného bodu alebo testu.

Makro počas kompilácie parsuje atribúty a signatúru funkcie, rozvinie sa na synchronnú obalovaciu funkciu: vnútro si zachováva pôvodné asynchrónne telo funkcie, vonkajšia časť vytvorí runtime podľa počtu jadier a režimu vykonávania a riadi ho. Ak sú atribúty alebo signatúra neplatné, makro vygeneruje `compile_error!` na pozícii chybného tokenu.

## Hlavné vlastnosti

- Nepoužíva externé makro knižnice: lexická analýza a rekurzívny zostupný parser používajú iba štandardnú knižnicu `proc_macro`, bez závislosti na knižniciach ako `syn`, `quote`.
- Parser je testovateľný nezávisle: `src/parse/` abstrahuje spany a pôvodné tokeny pomocou generík, testy sa nachádzajú v `tests/parse.rs` a spúšťajú sa mimo `proc_macro` servera.
- Kompilačné parsovanie atribútov: `core_cnt`, `mode`, `mock`, `crate` sa overujú po jednotlivých položkách; duplicitné, neznáme alebo neplatné atribúty hlásia chybu na príslušnom tokene.
- Jednojadrový a symetrický viacjadrový režim: `master` riadi future na jednom súradniacom jadre a vráti výsledok bez zmeny; `each` spustí jednu inštanciu future na každom jadre a zloží výsledky všetkých jadier.
- Testovanie s mock riadiacou vrstvou: `mock = true` prepne na deterministický `hio_mock::MockDriver`, testy sa dajú spustiť bez zásahu do plánovača operačného systému.

## Struktúra súborov

- `src/lib.rs`: dve vstupné body atribútových makier `main` a `test`, ako aj logika zachovávania tokenov, emisie úryvkov kódu a rozvinúvania.
- `src/parse/`: čistý rekurzívny zostupný parser v Ruste. `mod.rs` definuje tokenový model a zdieľané helpery, `attr.rs` parsuje parametre atribútov, `item.rs` parsuje `async fn`; navonok poskytuje atribútovú konfiguráciu `AttrCfg`, popis funkcie `FnSpec` a chybu so spanom `ParseErr`.

## Použitie a rozhranie

`#[hio::main]` a `#[hio::test]` sa preexportujú cez façádový crate [hio](https://docs.rs/hio) pod štandardne povoleným feature `macro`; je možné ich použiť priamo ako `hio_macro::main`, `hio_macro::test`.

Obidve môžu modifikovať iba `async fn`, akceptujú najviac jeden kontextový parameter; nepripúšťajú generic parametre, `where` klauzulu, prijímateľa `self` ani modifikátory `const`, `unsafe`, `extern`.

`#[hio::test]` automaticky doplní `#[test]`, ak chýba, a zachová existujúce atribúty a viditeľnosť volajúcej strany, takže `#[should_panic]` stále funguje.

### Parametre atribútov

- `core_cnt = N`: kladný celočíselný počet jadier, podporované sú desiatkové, `0x`, `0o`, `0b` prefixy a oddelovače podčiarkovníka; používa sa iba pri `mode = "each"`, zapísanie `N` v režime `master` spôsobí priamo chybu.
- `core_cnt = "all"`: použije všetky logické jadrá povolené topológiou platformy. Používa sa iba pri `mode = "each"`, v režime `master` spôsobí priamo chybu.
- `core_cnt = "p_core"`: prioritne používa výkonové jadrá; ak výkonové jadrá neexistujú, spadá na všetky povolené jadrá. `master` ho používa iba na určenie viazaného jadra, počet jadier je vždy 1.
- `mode = "master"`: predvolený režim. Jedno súradniace jadro riadi jeden future a vráti jeho návratovú hodnotu bez zmeny.
- `mode = "each"`: každé jadro spustí jednu inštanciu future, vráti sa hodnota jadra č. 0. Ak je návratový typ doslovný `Result<...>`, akékoľvek jadro vrátajúce `Err` spôsobí vrátenie tej chyby ako celku; typové aliasy sa do rozoznávania nezapájajú.
- `mock = true` alebo samotné `mock`: slúži iba pre `#[hio::test]`, prepne na `hio_mock::MockDriver`, testovací crate musí priamo závisieť od [hio_mock](https://docs.rs/hio_mock). Není možné použiť spolu s `mode = "each"` ani s `core_cnt`.
- `mock = false`: explicitne vypne mock riadiacu vrstvu, použije sa runtime platformy.
- `crate = <identifikátor>`: ak sa façádový crate `hio` importuje pod aliasom, určuje skutočný identifikátor.

### Vstupný bod pre jedno jadro

```rust
use std::io;

// Predvolený režim master: jedno súradniace jadro riadi future, návratová hodnota sa prenesie bez zmeny
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Symetrické viacjadré

```rust
use std::io;

use hio::CoreCtx;

// 4 jadrá spustí po jednej inštancii; vráti sa hodnota jadra č. 0, ak akékoľvek jadro zlyhá, celý výraz zlyhá
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Testovanie s mock riadiacou vrstvou

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Vykonáva sa na deterministickom riadiacom prvku, parameter je Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Test na jadro

```rust
use hio::CoreCtx;

// Každé jadro spustí jednu inštanciu; CoreCtx poskytuje core_idx, cpu a driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
