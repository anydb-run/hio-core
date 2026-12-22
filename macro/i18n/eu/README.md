# hio_macro

hio-ren prozedura-makro crate-a, `async fn`-ak zuzenean exekutzeko sarrera edo proba gisa prestatzen dituena.

Makroak konpilazio unean ezaugarriak eta funktzio sinadurak parseatzen ditu, sinkrono itzuli-funtzio gisa zabaltzen du: barruan jatorrizko asinkrono funktzio gorputza mantentzen da, kanpoan nukleo kopuruaren eta exekuzio moduaren arabera runtime-a eraikitzen eta gidatzen da. Ezaugarriak edo sinadura balioezak badira, makroak akatsa agertzen den token posizioan `compile_error!` sortzen du.

## Ezaugarri nagusiak

- Ez da kanpoko makro libururik sartzen: analisi lexikoa eta deskentsio errekurtsiboa estandarraren `proc_macro` erabiliz soilik egiten dira, `syn` edo `quote` bezalako liburretan ez da oinarritzen.
- Parseatzailea modu independentean probatu daiteke: `src/parse/`-ek jatorrizko generikoak erabiltzen ditu spanak eta token jatorrizkoak abstraitzeko; probak `tests/parse.rs`-en daude, eta `proc_macro` zerbitzaritik kanpo exekutatzen dira.
- Konpilazio unean ezaugarriak parseatzen: `core_cnt`, `mode`, `mock`, `crate` bakoitia bakandik balioztatzen da; errepikatuak, ezezagunak edo balio balioezinak dituzten ezaugarriek token dagokinean akatsa ematen dute.
- Nukleo bakarra eta nukleo simetrikoko asko: `master`-rek funtse bat nukleo koordenatzaile bakarrean gidatzen du eta emaitza jatorrizki itzultzen du; `each`-ek nukleo bakoitzak funtse bat exekutatzen du, nukleo guztien emaitzak bilduz.
- Simulazio-gidapen probak: `mock = true` deterministikoki `hio_mock::MockDriver` erabiltzen du; probak sistema eragilearen eskatzailea ukitu gabe exekuta daitezke.

## Fitxategi antolaketa

- `src/lib.rs`: `main` eta `test` bi ezaugarri-makro sarrera, eta token gordaketa, kode-zati igorpena eta zabalkunde logika.
- `src/parse/`: Rust garbiko deskentsio errekurtsiboko parseatzailea. `mod.rs`-ek token modeloak eta laguntzaile komunenak definitzen ditu; `attr.rs`-ek ezaugarri-argumentuak parseatzen ditu; `item.rs`-ek `async fn` parseatzen du; kanpora ezaugarri konfigurazioa `AttrCfg`, funktzio deskribapena `FnSpec` eta span duen akatsa `ParseErr` ematen ditu.

## Erabilera eta interfazea

`#[hio::main]` eta `#[hio::test]` [hio](https://docs.rs/hio) facada crate-ak `macro` ezaugarri lehenetsitik aktibo egonda berretortzen ditu; zuzenean ere `hio_macro::main` eta `hio_macro::test` idatz daitezke.

Biak `async fn`-ak soilik dekoratu ditzakete; gehienez testuinguruko argudio bakarra onartzen dute, eta ez dute jatorrizko argudiak, `where` klausulak, `self` jasoari edo `const`, `unsafe`, `extern` dekorazioak onartzen.

`#[hio::test]`-ak `#[test]` falta bada automatikoki gehitzen du, eta deileko ezaugarriak eta ikusgarritasuna mantentzen ditu, beraz `#[should_panic]` indarrean mantentzen da.

### Ezaugarri-argumentuak

- `core_cnt = N`：Nukleo kopuru zenbaki oso positiboa da; hamartarra, `0x`, `0o` eta `0b` aurrizkiak eta azpimarrak bereizle gisa onartzen dira; `mode = "each"` moduan bakarrik erabil daiteke, eta `master` moduan `N` idazteak zuzenean errorea eragin du.
- `core_cnt = "all"`：Plataformaren topologiak onartzen dituen nukleo logiko guztiak erabiltzen dira. `mode = "each"` moduan bakarrik erabil daiteke, eta `master` moduan zuzenean errorea eragin du.
- `core_cnt = "p_core"`: errendimendu nukleoak lehenetsita erabiltzen dira; errendimendu nuklorik ez badago, baimendutako nukleo guztietara itzultzen da. `master`-k nukleo lotura erabakitzean soilik erabiltzen du; nukleo kopurua beti 1 da.
- `mode = "master"`: modu lehenetsia. Nukleo koordenatzaile batek funtse bat gidatzen du eta bere itzulera balioa jatorrizki itzultzen du.
- `mode = "each"`: nukleo bakoitzak funtse bat exekutatzen du, 0 nukleoaren balioa itzultzen da. Itzulera mota literalki `Result<...>` bada, nukleo batek `Err` itzultzen duenean, orokortasunak akats hori itzultzen du; mota aliasek ez dute ezagutza-prozesuan parte hartzen.
- `mock = true` edo `mock` bakarka: `#[hio::test]`-rako soilik; `hio_mock::MockDriver` erabiltzen du; proba crate-ak zuzenean [hio_mock](https://docs.rs/hio_mock)-en oinarritu behar du. `mode = "each"` edo `core_cnt`-rekin batera ezin erabili.
- `mock = false`: simulazio-gidapena explicitoki desaktibatzen du, plataforma runtime-a erabiliz.
- `crate = <identifikatzailea>`: `hio` facada crate-ak izen berezi gisa inportatzen denean, benetako identifikatzailea adierazten du.

### Sarrera nukleo bakarrekoa

```rust
use std::io;

// Lehenetsitako master modua: nukleo koordenatzaile batek funtse bat gidatzen du, itzulera balioa jatorrizki pasatzen da
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Nukleo simetrikoko asko

```rust
use std::io;

use hio::CoreCtx;

// 4 nukleok banaka funtse bat exekutatzen dute; 0 nukleoaren balioa itzultzen da, nukleo batek akatsa egiten badu orokortasuna akatsarekin itzultzen da
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Simulazio-gidapen probak

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Gidapen deterministiko batean exekutatzen da, parametroa Rc<MockDriver> da
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Nukleo bakoitzeko probak

```rust
use hio::CoreCtx;

// Nukleo bakoitzak funtse bat exekutatzen du; CoreCtx-ek core_idx, cpu eta driver() ematen ditu
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
