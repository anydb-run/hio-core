# hio_macro

hio protseduraalsete makrote crate, mis paigutab `async fn` otse käivitatuks sisepunktiks või testiks.

Makro määrab kompileerimisel atribuudid ja funktsiooni signatuuri ning laiendab selle sünkroonseks ümbrikfunktsiooniks: sisespool säilib originaalne asünkroonse funktsiooni keha, väljaspool ehitatakse tuumade arvu ja käitumisrežiimi järgi ajaveerg ning juhitakse seda. Atribuutide või signatuuri kehtetuuse korral genereerib makro vea kohas `compile_error!`.

## Põhiomadused

- Ei kasuta väliste makroteekide: sõnastusanalüüs ja rekessiivne laskumine toetuvad ainult standardteekile `proc_macro`, sõltumata `syn`ist, `quote`st jm teekidest.
- Parserit saab iseseisvalt testida: `src/parse/` abstraktseerib ulatuse ja toor-tokeni üldistatult, testid asuvad `tests/parse.rs`-is ning jooksevad väljaspool `proc_macro` serverit.
- Kompileerimisel atribuutide analüüs: `core_cnt`, `mode`, `mock`, `crate` kontrollitakse üksikute kaupa; dubleerunud, tundmatud või kehtetute väärtustega atribuudid annavad vea vastava tokeni kohal.
- Ühe tuuma ja sümmeetriline mitme tuuma: `master` juhib futuure ühel koordineerival tuumal ja tagastab tulemuse muutumatuna; `each` jookseb igas tuumas futuure ühe koopia ning kokku liidab kõikide tuumade tulemused.
- Mock-juhi testid: `mock = true` vahetab deterministlikule `hio_mock::MockDriver`-ile, testid saavad jooksutada operatiivsüsteemi skaleerijat puudutamatult.

## Failide paigutus

- `src/lib.rs`: kaks atribuudimakro sisepunkti – `main` ja `test` –, tokenite säilitamine, koodisilude väljastamine ja laiendamisloogika.
- `src/parse/`: puhas Rusti rekessiivne laskumine parser. `mod.rs` määratleb tokeni mudeli ja ühised abivahendid, `attr.rs` analüüsib atribuudi argumente, `item.rs` analüüsib `async fn`-i; väljapoole pakutakse atribuudi seadistust `AttrCfg`, funktsiooni kirjeldust `FnSpec` ja ulatusega vea `ParseErr`.

## Kasutamine ja liides

`#[hio::main]` ja `#[hio::test]` eksporditakse uuesti [hio](https://docs.rs/hio) fassaadikratest vaikimisi aktiveeritud `macro` omaduse all; saab kirjutada ka otse `hio_macro::main` ja `hio_macro::test`.

Mõlemad saavad dekorreerida ainult `async fn`-i, aktsepteerivad maksimaalselt ühe konteksti argumendi, ei aktsepteeri üldistatud parameetreid, `where` lauseid, `self` vastuvõtjat ega `const`, `unsafe`, `extern` modifikaatoreid.

`#[hio::test]` lisab puudumisel automaatselt `#[test]`-i ning säilitab kutsuja olemasolevad atribuudid ja nähtavuse, seega `#[should_panic]` kehtib endiselt.

### Atribuudi parameetrid

- `core_cnt = N`：positiivne täisarv, tuumade arv; toetab kümnend-, `0x`-, `0o`- ja `0b`-eesliiteid ning alljoonega eraldajaid; kasutatakse ainult `mode = "each"` režiimis, `master` režiimis põhjustab `N` kirjutamine otse vea.
- `core_cnt = "all"`：kasutab platvormi topoloogia lubatud kõiki loogilisi tuumasid. Kasutatakse ainult `mode = "each"` režiimis, `master` režiimis põhjustab see otse vea.
- `core_cnt = "p_core"`: eelistab jõudlustuumasid; puudumisel taganeb kõigi lubatud tuumadeni. `master` kasutab seda ainult sidumistuuma määramiseks, tuumade arv jääb alati 1.
- `mode = "master"`: vaikerežiim. Üks koordineeriv tuum juhib ühte futuure ja tagastab selle tagastusväärtuse muutumatuna.
- `mode = "each"`: iga tuum jookseb futuure ühe koopia; tagastatakse tuum 0 väärtus. Kui tagastustüüp on sõna `Result<...>`, annab iga tuuma `Err`-tagastamine kogu veaks; tüüpaliasid ei tunnistata.
- `mock = true` või paljas `mock`: ainult `#[hio::test]` jaoks, vahetab `hio_mock::MockDriver`-ile; testikrate peab otseselt sõltuma [hio_mock](https://docs.rs/hio_mock)-st. Ei saa kasutada koos `mode = "each"` või `core_cnt`-ga.
- `mock = false`: puudutavalt keelab mock-juhi, kasutab platvormi ajaveergu.
- `crate = <identifikaator>`: kui `hio` fassaadikrate importitakse aliasi all, määratle tegelik identifikaator.

### Ühe tuuma sisepunkt

```rust
use std::io;

// Vaikerežiim master: üks koordineeriv tuum juhib futuure, tagastusväärtus edastatakse muutumatuna
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Sümmeetriline mitme tuuma

```rust
use std::io;

use hio::CoreCtx;

// 4 tuuma igaüks jookseb ühe koopia; tagastatakse tuum 0 väärtus, iga tuuma viga muudab kogu veaks
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Mock-juhi testid

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Jooksutatakse deterministlikul juhil, parameetrina Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Iga tuuma test

```rust
use hio::CoreCtx;

// Iga tuum jookseb ühe koopia; CoreCtx pakub core_idx, cpu ja driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
