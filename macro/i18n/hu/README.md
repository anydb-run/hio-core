# hio_macro

Az hio proc-makró crate-ja, amely az `async fn`-eket közvetlenül futtatható belépési pontra vagy tesztre szereli.

A makró fordítási időben elemzi az attribútumokat és a függvény aláírását, majd szinkron burkoló függvényként bontja ki: a belsejében az eredeti aszinkron függésvárat marad, a külsejében a magok számát és a végrehajtási módot figyelembe véve hozza létre és hajtja le a futtatót. Érvénytelen attribútum vagy aláírás esetén a makró a hibás token helyén `compile_error!`-t generál.

## Fő jellemzők

- Nincs külső makróbibliothèque: a lexikás elemzés és a rekurzív leszálló parszer csak a sztdlib `proc_macro`-ját használja, nem függ a `syn`-tól, `quote`-tól és hasonlóktól.
- A parszer önállóan tesztelhető: az `src/parse/` generikusokkal abstraheálja a spanokat és a nyers tokeneket; a tesztek a `tests/parse.rs`-ben találhatók, és a `proc_macro` szerver nélkül futnak.
- Fordítási idejű attribútum-értelmezés: a `core_cnt`, a `mode`, a `mock` és a `crate` attribútumok egyenként ellenőrzésre kerülnek; az ismétlődő, ismeretlen vagy érvénytelen értékű attribútumok a megfelelő tokennél hibával jelentkeznek.
- Egy mag és szimmetrikus többmag: a `master` egy koordináló magon hajtja a future-t, és a visszaértéket változatlanul adja; az `each` minden magon egy-egy future-példányt futtat, és összesíti a magok eredményeit.
- Simulált meghajtós teszt: a `mock = true` determinisztikus `hio_mock::MockDriver`-t használ, így a tesztek az operációs rendszer ütemezőjét nem érintve futtathatók.

## Fájl-elrendezés

- `src/lib.rs`: a `main` és a `test` attribútum-makró belépési pontjai, valamint a token-tárolás, a kódrészlet-kibocsátás és a bontás logikája.
- `src/parse/`: tiszta Rust rekurzív leszálló parszer. A `mod.rs` definiálja a token-modellt és a közös segédfüggvényeket; az `attr.rs` az attribútum-paramétereket elemzi, az `item.rs` az `async fn`-eket; kifelé az `AttrCfg` attribútumkonfigurációt, a `FnSpec` függvényleírást és a spanos `ParseErr` hibát adja.

## Használat és interfész

A `#[hio::main]` és a `#[hio::test]` a [hio](https://docs.rs/hio) facád crate által, az alapértelmezetten engedélyezett `macro` feature alatt kerül újrakivitatalakításra; közvetlenül is megírható: `hio_macro::main`, `hio_macro::test`.

Mindkettő csak `async fn`-t módosíthat, legfeljebb egy kontextus-paramétert fogad el, és nem elfogadja a generikus paramétereket, a `where` mondatot, a `self` fogadót, valamint a `const`, `unsafe`, `extern` módosítókat.

A `#[hio::test]` hiányzó `#[test]` esetén automatikusan pótolja, és megőrzi a hívó meglévő attribútumait és láthatóságát, így a `#[should_panic]` továbbra is érvényben marad.

### Attribútum-paraméterek

- `core_cnt = N`: pozitív egész magok száma; támogatott a tízes számrendszer, a `0x`, `0o`, `0b` prefixek és az alulvonallal való szétválasztás; kizárólag `mode = "each"` esetén használható, `master` módban az `N` megadása közvetlenül hibát eredményez.
- `core_cnt = "all"`: a platform topológiája által engedélyezett összes logikai mag használata. Kizárólag `mode = "each"` esetén használható, `master` módban közvetlenül hibát eredményez.
- `core_cnt = "p_core"`: először a teljesítménymagokat részesíti előnyben; ha nincs teljesítménymag, az összes engedélyezett magra esik vissza. A `master` csak a kötés magjának meghatározásához használja; a magszám mindig 1.
- `mode = "master"`: alapértelmezett mód. Egy koordináló mag hajtja a future-t, és a visszaértéket változatlanul adja.
- `mode = "each"`: minden mag egy-egy future-példányt futtat, a 0. mag értékét adja vissza. Ha a visszatérési típus szó szerint `Result<...>`, akkor bármely mag `Err`-t visszatérítése esetén az egész hiba. A típusaliaszok nem vesznek részt a felismerésben.
- `mock = true` vagy mező nélkül `mock`: csak a `#[hio::test]`-nél használható, `hio_mock::MockDriver`-t vált be; a teszt crate-nek közvetlen függőségnek kell lennie az [hio_mock](https://docs.rs/hio_mock) kódbázisra. Nem használható egyszerre `mode = "each"` vagy `core_cnt` mellett.
- `mock = false`: explicit módon kikapcsolja a simulált meghajtót, a platform futtatóját használja.
- `crate = <azonosító>`: ha a `hio` facád crate-t álnéven importálják, a tényleges azonosítót adja meg.

### Egymagos belépési pont

```rust
use std::io;

// Alapértelmezett master mód: egy koordináló mag hajtja a future-t, a visszaérték változatlanul adódik
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Szimmetrikus többmag

```rust
use std::io;

use hio::CoreCtx;

// 4 mag mindegyike egy-egy példányt futtat; a 0. mag értékét adja vissza, bármely mag hiba esetén az egész hiba
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Simulált meghajtós teszt

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Determinisztikus meghajtón fut, a paraméter Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Magonkénti teszt

```rust
use hio::CoreCtx;

// Minden mag egy-egy példányt futtat; a CoreCtx biztosítja a core_idx, cpu és driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
