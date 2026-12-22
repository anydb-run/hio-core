# hio_macro

hio procesu makro crate, kas `async fn` saliek tieši izpildāmos ienākumpunktus vai testus.

Makros kompilācijas laikā parsē atribūtus un funkcijas parakstu, izvirzot to sinhronā apvalka funkcijā: iekšpusē saglabā sākotnējo asinhrono funkcijas ķermeni, ārpusē pēc kodolu skaita un izpildes režima uzbūvē un vada izpildes vidi. Ja atribūti vai paraksts ir nederīgi, makros kļūdainā tokena pozīcijā ģenerē `compile_error!`.

## Galvenās īpašības

- Nelieto ārējas makro bibliotēkas: leksiskā analīze un rekuršās nolaišanas parsēšana izmanto tikai standarta bibliotēku `proc_macro`, neatsavērzot no `syn`, `quote` un citām bibliotēkām.
- Parsētāju var testēt neatkarīgi: `src/parse/` ar ģeneriskiem tipiem abstrahē apjomus un sākotnējos tokenus, testi atrodas `tests/parse.rs`, izpildoties ārpus `proc_macro` servera.
- Kompilācijas laika atribūtu parsēšana: `core_cnt`, `mode`, `mock`, `crate` tiek pārbaudīti viena pēc otras; dublējumi, nezināmie vai nevērtas atribūti atzīmē kļūdas pie attiecīgajiem tokeniem.
- Vienkodols un simetriski daudzkodolu: `master` uz viena koordinējošā kodola vadīšana future un rezultāta atgriešana nemainītā veidā; `each` katram kodolam izpilda savu future instanci, apkopojot visu kodolu rezultātus.
- Imitēta vadītāja testēšana: `mock = true` pārslēdz uz deterministisku `hio_mock::MockDriver`, ļaujot testiem izpildīties, neaizkļaujot operētsistēmas plānotāju.

## Failu izkārtojums

- `src/lib.rs`: `main` un `test` atribūtu makro ienākumpunkti, kā arī tokenu saglabāšana, koda fragmentu izziemošana un izvēršanas loġika.
- `src/parse/`: tīra Rust rekuršās nolaišanas parsētājs. `mod.rs` definē tokenu modeli un kopīgos palīgus, `attr.rs` parsē atribūtu argumentus, `item.rs` parsē `async fn`; uz āru sniedz atribūtu konfigurāciju `AttrCfg`, funkcijas aprakstu `FnSpec` un kļūdu ar apjomu `ParseErr`.

## Lietošana un interfeiss

`#[hio::main]` un `#[hio::test]` tiek pāreksportēti no [hio](https://docs.rs/hio) fasādes crate ar noklusējuma ieslēgto `macro` iestadi; var arī tieši rakstīt `hio_macro::main`, `hio_macro::test`.

Abi var apzīmēt tikai `async fn`, pieņemot visbiežāk vienu konteksta argumentu; netiek pieņemti ģeneriskie parametri, `where` klauzulas, `self` saņēmēji, kā arī `const`, `unsafe`, `extern` modificētāji.

`#[hio::test]` automāti pievieno `#[test]`, ja tas nav norādīts, un saglabā izsaucejamā esošos atribūtus un redzamību, tāpēc `#[should_panic]` joprojām darbojas.

### Atribūtu argumenti

- `core_cnt = N`: pozitīvs vesels kodu skaits, atbalsta decimālo sistēmu, `0x`, `0o`, `0b` prefiksus un apakšsvītras kā atdalītājus; izmantojams tikai ar `mode = "each"` — `master` režīmā `N` norāde rada kļūdu.
- `core_cnt = "all"`: izmanto visus loģiskos kodus, ko ļauj platformas topoloģija. Izmantojams tikai ar `mode = "each"` — `master` režīmā rada kļūdu.
- `core_cnt = "p_core"`: prioritāti iegūst veiktspējas kodoli; ja veiktspējas kodoli nav, atgriežas pie visiem atļautajiem kodoliem. `master` to izmanto tikai, lai noteiktu saistīto kodolu, kodolu skaits vienmēr ir 1.
- `mode = "master"`: noklusētā režīma. Viens koordinējošais kodols vadīšana vienu future un atgriež tā atgriezto vērtību nemainītā veidā.
- `mode = "each"`: katrs kodols izpilda savu future instanci, atgriežot 0. kodola vērtību. Ja atgriešanas tips ir literāls `Result<...>`, jebkura kodola `Err` atgriešana izraisa kļūdu visā kopumā; tipa pseidonozīmes nav ņemtas vērā atpazīšanā.
- `mock = true` vai vienkārši `mock`: tikai `#[hio::test]` lietošanai, pārslēdz uz `hio_mock::MockDriver`; testu crate ir tieši jāatkarīgas no [hio_mock](https://docs.rs/hio_mock). Nedrīkst izmantot kopā ar `mode = "each"` vai `core_cnt`.
- `mock = false`: eksplicīti izslēdz imitēto vadītāju, izmanto platformas izpildes vidi.
- `crate = <identifikators>`: ja `hio` fasādes crate ir ievadīta ar pseidonozīmu, norāda faktiskā identifikatora.

### Vienkodola ienākumpunkts

```rust
use std::io;

// Noklusētais master režīms: viens koordinējošais kodols vadīšana future, atgriešanas vērtība iztēsta nemainītā veidā
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Simetriski daudzkodolu

```rust
use std::io;

use hio::CoreCtx;

// 4 kodoli katrs izpilda savu instanci; atgriež 0. kodola vērtību, jebkura kodola kļūda izraisa kļūdu visā kopumā
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Imitēta vadītāja testēšana

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Izpildās uz deterministiska vadītāja, arguments ir Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Testi katram kodolam

```rust
use hio::CoreCtx;

// Katrs kodols izpilda savu instanci; CoreCtx sniedz core_idx, cpu un driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
