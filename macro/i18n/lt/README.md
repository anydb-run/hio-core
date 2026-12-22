# hio_macro

hio procesinių makro crate, kuris „async fn" apgaubia tiesiogiai vykdomu įėjimu ar testu.

Makras kompiliacijos metu skaido atributus ir funkcijos signatūrą, plėsdamas į sinchroninę apvalkalinę funkciją: viduje išlaikoma originalioji asinchroninė funkcijos kūnas, išorėje pagal branduolių skaičių ir vykdymo režimą sukuriama vykdyklė ir ja valdoma. Jei atributas ar signatūra neteisinga, makras sugeneruoja „compile_error!" klaidingo žetono vietoje.

## Pagrindinės savybės

- Nenaudoja išorinių makro bibliotekų: leksinė analizė ir rekursyvus nusileidžiantis skaidymas naudoja tik standartinę „proc_macro" biblioteką, nepriklausydami nuo „syn", „quote" ir pan.
- Skaidykla testuojama nepriklausomai: „src/parse/" bendraisiais abstraktuoja span ir pradinius žetonus; testai yra „tests/parse.rs" ir vykdomi be „proc_macro" serverio.
- Kompiliacijos metu atributų skaidymas: „core_cnt", „mode", „mock", „crate" tikrinami po vieną; dublikuoti, nežinomi ar netinkamos reikšmės atributai signalizuoja klaidą atitinkamame žetone.
- Vieno branduolio ir simetriškų daugelio branduolių režimai: „master" viename koordinuojančiame branduolyje valdo „future" ir grąžina jo reikšmę nesikeitusią; „each" kiekvienam branduoliui paleidžia po vieną „future" kopiją, sumuojant visų branduolių rezultatus.
- Mock variklio testai: „mock = true" perjungia į deterministinį „hio_mock::MockDriver", testai gali vykdyti ne liečiant OS planuotoją.

## Failų išdėstymas

- „src/lib.rs": du atributinio makro įėjimai – „main" ir „test", bei žetonų išsaugojimas, kodinių fragmentų išsiuntimas ir platinimo logika.
- „src/parse/": gryno Rust rekursyvus nusileidžiantis skaidykla. „mod.rs" apibrėžia žetonų modelį ir bendrąsias pagalbininkes, „attr.rs" skaido atributų parametrus, „item.rs" skaido „async fn"; išorėje pateikia atributų konfigūraciją „AttrCfg", funkcijos aprašymą „FnSpec" ir su span klaidą „ParseErr".

## Naudojimas ir sąsaja

„#[hio::main]" ir „#[hio::test]" perkeliami [hio](https://docs.rs/hio) fasado crate pagal numatykinį „macro" funkcionalumą; galima tiesiogiai rašyti „hio_macro::main", „hio_macro::test".

Abu gali puošti tik „async fn", priima daugiausia vieną konteksto parametrą, nepriima bendrųjų parametrų, „where" sakinio, „self" gavėjo bei „const", „unsafe", „extern" priedų.

„#[hio::test]", kai trūksta „#[test]", jį automatiškai prideda ir išsaugo šaukiančiojo jau turimus atributus ir matomumą, todėl „#[should_panic]" ir toliau veikia.

### Atributų parametrai

- `core_cnt = N`：teigiamas sveikasis branduolių skaičius, palaikomi dešimtainis formatas, `0x`, `0o`, `0b` priešdėliai bei skaičių skaidymas apatiniais brūkšneliais; taikoma tik kai `mode = "each"`, o nurodžius `N` su `master` iškart sugeneruojama klaida.
- `core_cnt = "all"`：naudojami visi platformos topologijos leidžiami loginiai branduoliai. Taikoma tik kai `mode = "each"`, o naudojant `master` iškart sugeneruojama klaida.
- „core_cnt = "p_core"": prioritetu naudoja našumo branduolius; jei jų nėra – grįžtama prie visų leistinų branduolių. „master" jo naudoja tik nustatyti prisijungimo branduolį, branduolių skaičius visada lygus 1.
- „mode = "master"": numatykinis režimas. Vienas koordinuojantis branduolis valdo vieną „future" ir grąžina jo grąžinamąją reikšmę nesikeitusią.
- „mode = "each"": kiekvienas branduolis paleidžia vieną „future" kopiją, grąžinama 0 branduolio reikšmė. Kai grąžinamasis tipas yra tiesioginis „Result<...>", bet kuris branduolis, grąžinantis „Err", sukelia, kad visuma grąžo tą klaidą; tipų aliasiai atpažinime nedalyvauja.
- „mock = true" arba be reikšmės „mock": skirta tik „#[hio::test]", perjungia į „hio_mock::MockDriver", testavimo crate turi tiesiogiai priklausyti nuo [hio_mock](https://docs.rs/hio_mock). Nenaudotina kartu su „mode = "each"" ar „core_cnt".
- „mock = false": aiškiai išjungia mock variklį, naudoja platformos vykdyklę.
- „crate = <identifikatorius>": kai „hio" fasado crate importuojamas alikse, nurodomas faktinis identifikatorius.

### Vieno branduolio įėjimas

```rust
use std::io;

// Numatykinis master režimas: vienas koordinuojantis branduolis valdo future, grąžinama reikšmė perduodama nesikeitusi
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Simetriški daugelio branduolių

```rust
use std::io;

use hio::CoreCtx;

// 4 branduoliai paleidžia po vieną kopiją; grąžinama 0 branduolio reikšmė, jei kuris nors branduolis klaidina – visuma klaidina
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Mock variklio testai

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Vykdoma deterministiniu varikliu, parameteris yra Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Testai kiekvienam branduoliui

```rust
use hio::CoreCtx;

// Kiekvienas branduolis paleidžia vieną kopiją; CoreCtx pateikia core_idx, cpu ir driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
