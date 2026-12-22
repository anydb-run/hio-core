# hio_macro

Crate macro brosesiadol hio, sy'n cyfansoddi `async fn` i bwyntiau mynediad neu brofion y gellir eu rhedeg yn uniongyrchol.

Mae'r macro yn dadansoddi nodosynion a llofnodion ffwynoliaeth ar y cyfuno, ac yn ehangu i ffwynoliaeth pwysgwr syngron: ar y tu mewn mae'n cadw corff y ffwynoliaeth asynchronol wreiddiol, ac ar y tu allan mae'n adeiladu amser rhedeg yn ôl nifer y criddau a'r modd gweithredu, ac yn ei gyrru. Pan fo nodosyn neu lofnod yn annilys, mae'r macro yn creu `compile_error!` ar y tochen gwallus.

## Nodweddau craidd

- Dim llyfrau macro allanol: nid yw dadansoddiad geirfa a darganfod disgyniadau cylchredol ond yn defnyddio `proc_macro` llyfrgell safonol, heb dibynnu ar `syn`, `quote` neu llyfrau tebyg.
- Gellir prawfio'r dadansoddydd yn annibynnol: mae `src/parse/` yn defnyddio cyffredineiddiadau i grefalu spannau a thoched argraffol, mae prawfion yn `tests/parse.rs`, ac yn gweithredu y tu allan i weinydd `proc_macro`.
- Dadansoddi nodosynion ar y cyfuno: `core_cnt`, `mode`, `mock`, `crate` yn cael eu gwirio un wrth un; mae nodosynion cyflogiadig, anhysbys neu o werth ddiryw yn gofyn am wall ar y tochen gyfatebol.
- Un-cridd a lluos-cridd cymerthynol: mae `master` yn cyrru ffythyr ar un cridd gydlynu ac yn dychwelyd y canlyniad fel y mae; mae `each` yn rhedeg un cop o'r ffythyr ar bob cridd, gan gasglu canlyniadau pob cridd.
- Profion gyda chyrru mock: mae `mock = true` yn newid i ddefnyddio `hio_mock::MockDriver` pennu, gan ganiatáu i brofion weithredu heb gyffwrdd â sefydlwr y system weithrediadol.

## Trefiliad ffeiliau

- `src/lib.rs`: dau bwynt mynediad macro nodosyniadol, `main` a `test`, yn ogystal â chadw tocynnau, darganfod sgwrsiau cod a lojig ehangu.
- `src/parse/`: dadansoddydd disgyniad cylchredol o Rust pur. Mae `mod.rs` yn diffinio model tochen a chynorthwïwyr cyffredinol, mae `attr.rs` yn dadansoddi paramedrau nodosynion, mae `item.rs` yn dadansoddi `async fn`; mae'n darparu cyfansoddiad nodosyn `AttrCfg`, disgrifiad ffwynoliaeth `FnSpec` a gwallau â spannau `ParseErr` allanol.

## Defnydd a rhyngwyneb

Mae `#[hio::main]` a `#[hio::test]` yn cael eu had-allbwyso gan crate ffasad [hio](https://docs.rs/hio) dan nodwedd `macro` sy'n cael ei hanaboli'n rhagosod; gellir hefyd ysgrifennu `hio_macro::main` a `hio_macro::test` yn uniongyrchol.

Gall y ddau addurno `async fn` yn unig, yn derbyn un parameter cyd-destun ar y mwyaf, ac yn cadw rhag derbyni paramedrau cyffredin, clauseb `where`, derbyniwyr `self`, a newidiadau `const`, `unsafe`, `extern`.

Mae `#[hio::test]` yn ychwanegu `#[test]` yn awtomatig pan fo ar goll, ac yn cadw nodosynion a gwelededd presennol y galwyr, felly mae `#[should_panic]` yn dal i weithio.

### Paramedrau nodosynion

- `core_cnt = N`：rhif o gronynnau cyfan positif, yn cefnodi rhifau degol, rhagflaenwyr `0x`, `0o`, `0b` a gwlau o danlinell; dim ond ar gyfer `mode = "each"`, ac os ysgrifennir `N` o dan `master` bydd camgymeriad yn syth.
- `core_cnt = "all"`：defnyddio'r holl gronynnau rhesymegol y mae topoleg y platfform yn eu caniatáu. Dim ond ar gyfer `mode = "each"`, ac os defnyddir o dan `master` bydd camgymeriad yn syth.
- `core_cnt = "p_core"`: yn mynuddio criddau perfformiad; pan na chaiff criddau perfformiad, yn ôl i'r holl griddau a gymerir. Mae `master` ond yn ei ddefnyddio i benderfynu'r cridd rhwymo, nifer y criddau yn aml 1.
- `mode = "master"`: y modd rhagosodedig. Mae un cridd cydlynu yn cyrru un ffythyr, ac yn dychwelyd ei werth dychwelyd fel y mae.
- `mode = "each"`: pob cridd yn rhedeg un cop o'r ffythyr, yn dychwelyd gwerth cridd 0. Pan fo math dychwelyd yn `Result<...>` llythrennol, unrhyw gridd yn dychwelyd `Err` yn achosi i'r cyfan dychwelyd yr gwall hwnnw; nid yw enwau math yn cael eu hadnabod.
- `mock = true` neu `mock` yn bwrw: ar gyfer `#[hio::test]` yn unig, yn newid i `hio_mock::MockDriver`, mae angen ar y crate prawf dibrin [hio_mock](https://docs.rs/hio_mock). Nid yw'n gallu cael ei ddefnyddio gyda `mode = "each"` neu `core_cnt` ar yr un pryd.
- `mock = false`: yn cau'r cyrru mock yn glir, yn defnyddio amser rhedeg y platfform.
- `crate = <dynodiwr>`: pan fo crate ffasad `hio` wedi'i fewnosod dan alws, nodi'r dynodiwr go iawn.

### Pwynt mynediad un-cridd

```rust
use std::io;

// Modd master rhagosodedig: mae un cridd cydlynu yn cyrru ffythyr, gwerth dychwelyd yn cael ei basio trwydd mi fel y mae
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Lluos-cridd cymerthynol

```rust
use std::io;

use hio::CoreCtx;

// 4 cridd yn rhedeg un cop ymhell; yn dychwelyd gwerth cridd 0, unrhyw wall cridd yn achosi gwall cyffredinol
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Profion cyrru mock

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Rhedeg ar gyrru pennu, paramedr yw Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Profion pob-cridd

```rust
use hio::CoreCtx;

// Pob cridd yn rhedeg un cop; mae CoreCtx yn darparu core_idx, cpu a driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
