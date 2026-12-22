# hio_macro

Procesni makro crate za hio, koji pretvara `async fn` u izravno pokrenjivi ulaz ili test.

Makro u fazi kompilacije analizira atribute i potpis funkcije te se razvija u sinkroni omotač: unutra zadržava tijelo izvorne asinkrone funkcije, a izvana gradi runtime prema broju jezgri i načinu izvršenja te ga pokreće. Kada atributi ili potpis nisu valjani, makro na položaju greške u tokenu generira `compile_error!`.

## Ključne značajke

- Bez vanjskih makro knjižnica: leksička analiza i rekurzivni spusti parser koriste isključivo standardnu knjižnicu `proc_macro`, bez ovisnosti o knjižnicama poput `syn` ili `quote`.
- Parser je moguće testirati neovisno: `src/parse/` generički apstrahira raspone i sirove tokene, testovi se nalaze u `tests/parse.rs` i pokreću se van `proc_macro` poslužnika.
- Analiza atributa u fazi kompilacije: `core_cnt`, `mode`, `mock`, `crate` — svaki se pojedinačno provjerava; duplicirani, nepoznati ili nevaljani atributi izazivaju grešku na odgovarajućem tokenu.
- Jednojezgrena i simetrična višejegrena konfiguracija: `master` pokreće future na jednoj koordinacijskoj jezgri i vraća rezultat nepromijenjen; `each` pokreće po jedan future na svakoj jezgri i zbraja rezultate s svih jezgri.
- Test s simuliranim pokretanjem: `mock = true` prebacuje na deterministički `hio_mock::MockDriver`, testovi se mogu pokretati bez dodirivanja upravitelja operativnog sustava.

## Raspored datoteka

- `src/lib.rs`: ulazi za dva atributna makra — `main` i `test` — te logika zadržavanja tokena, emitiranja kodnih fragmenata i razvijanja.
- `src/parse/`: čist Rust rekurzivni spusti parser. `mod.rs` definira model tokena i zajedničke pomoćnike, `attr.rs` analizira parametre atributa, `item.rs` analizira `async fn`; prema van izlaže atributnu postavku `AttrCfg`, opis funkcije `FnSpec` i pogrešku s rasponom `ParseErr`.

## Korištenje i sučelja

`#[hio::main]` i `#[hio::test]` preusmjerava fasoni crate [hio](https://docs.rs/hio) pod značajkom `macro` koja je zadano uključena; može se izravno napisati i `hio_macro::main`, `hio_macro::test`.

Oba mogu dekorirati isključivo `async fn`, prihvaćaju najviše jedan kontekstni parametar, ne prihvaćaju generičke parametre, `where` klauzulu, `self` primaoca niti ukrase `const`, `unsafe` i `extern`.

`#[hio::test]` automatski dopunjuje `#[test]` ako nedostaje te zadržava postojeće atribute i vidljivost pozivača, pa `#[should_panic]` i dalje vrijedi.

### Parametri atributa

- `core_cnt = N`: pozitivni cijeli broj jezgri, podržani decimalni, `0x`, `0o` i `0b` prefiksi te razdvajanje donjom crtom; koristi se isključivo za `mode = "each"`, unos `N` u načinu `master` izravno uzrokuje pogrešku.
- `core_cnt = "all"`: koristi sva logička jezgra dopuštena topologijom platforme. Koristi se isključivo za `mode = "each"`, u načinu `master` izravno uzrokuje pogrešku.
- `core_cnt = "p_core"`: prednost daju jezgrama za performansu; ako ih nema, koristi se svih dopuštenih jezgri. `master` koristi ga samo za određivanje vezane jezgre, broj jezgri je uvijek 1.
- `mode = "master"`: zadani način. Jedna koordinacijska jezgra pokreće jedan future i vraća njegovu vrijednost nepromijenjenu.
- `mode = "each"`: svaka jezgra pokreće svoju instancu futurea, vraća se vrijednost s jezgre 0. Ako je tip povratne vrijednosti doslovno napisan kao `Result<...>`, `Err` s bilo koje jezgre povlaća povrat te greške za cijelu operaciju; tipovni aliasi se ne prepoznaju.
- `mock = true` ili samo `mock`: isključivo za `#[hio::test]`, koristi se `hio_mock::MockDriver`; test crate mora izravno ovisiti o [hio_mock](https://docs.rs/hio_mock). Ne može se koristiti zajedno s `mode = "each"` ili `core_cnt`.
- `mock = false`: izričito isključuje simulirano pokretanje i koristi platformski runtime.
- `crate = <identifikator>`: kad se fasoni crate `hio` uveze pod aliasom, ovime se navodi stvarni identifikator.

### Ulaz za jednu jezgru

```rust
use std::io;

// Zadani master način: jedna koordinacijska jezgra pokreće future, povratna vrijednost se prenosi nepromijenjena
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Simetrična višejegrena

```rust
use std::io;

use hio::CoreCtx;

// 4 jezgre, svaka pokreće svoju instancu; vraća se vrijednost s jezgre 0, greška na bilo kojoj jezgri povlaća ukupnu grešku
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Test s simuliranim pokretanjem

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Radi na determinističkom pokretaču, parametar je Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Test po jezgri

```rust
use hio::CoreCtx;

// Svaka jezgra pokreće svoju instancu; CoreCtx osim core_idx i cpu pruža driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
