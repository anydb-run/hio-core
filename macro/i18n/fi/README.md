# hio_macro

hion prosessimakkrorake, joka kootaa `async fn`:stä suoraan suoritettavan käynnistyspisteen tai testin

Makro analysoi attribuutit ja funktion allekirjoituksen käännösajalla ja laajenee synkroniseksi kääreksi: sisäisesti säilyttää alkuperäisen asynkronisen koodikappaleen, ja ulkoisesti rakentaa ajonaajon ydinlukumäärän ja suoritustilan perusteella ja ohjaa sitä. Jos attribuutti tai allekirjoitus on virheellinen, makro tuottaa `compile_error!`-ilmoituksen kyseisen tokenin kohdalla

## Ominaispiirteet

- Ei ulkoisia makroluokkia: tokenianalyysi ja rekursiivinen laskeva analyysi käyttävät vain standardikirjaston `proc_macro`-moduulia eivätkä ole riippuvaisia `syn`, `quote` tai vastaavista kirjastoista
- Analyysi voidaan testata itsenäisesti: `src/parse/` abstrahoi leimat ja alkuperäiset tokenit geneerisesti, testit sijaitsevat tiedostossa `tests/parse.rs` ja ne ajetaan ilman `proc_macro`-palvelinta
- Attribuuttien analyysi käännösajalla: `core_cnt`, `mode`, `mock` ja `crate` tarkistetaan erikseen; toistuvat, tuntemattomat tai virheellisesti arvolleet attribuutit aiheuttavat virheen kyseisen tokenin kohdalla
- Yksiydin ja symmetrinen moniydin: `master` ajaa futuren yhdellä koordinoivalla ytimellä ja palauttaa tuloksen sellaisenaan; `each` ajaa jokaisella ytimellä oman futuren instanssin ja kokoaa ydintä tulokset
- Mock-ohjattavat testit: `mock = true` käyttää determinististä `hio_mock::MockDriver`-ohjaajaa, jolloin testit voidaan ajaa ilman käyttöjärjestelmän ajoitusta

## Tiedostorakenne

- `src/lib.rs`: kaksi attribuuttimakkroa, `main` ja `test`, sekä tokenien säilytys, koodikappaleiden generointi ja laajennuslogiikka
- `src/parse/`: puhtaan Rustin rekursiivinen laskeva analyysi. `mod.rs` määrittelee tokenimallin ja yhteiset apufunktiot, `attr.rs` analysoi attribuuttien parametrin, `item.rs` analysoi `async fn`:n; ulkoisina rajapintoina määritellään attribuutikonfiguraatio `AttrCfg`, funktio-kuvaus `FnSpec` ja leimien mukana kulkeva virhe `ParseErr`

## Käyttö ja rajapinnat

`#[hio::main]` ja `#[hio::test]` viedään uudelleen [hio](https://docs.rs/hio)-facaderakeista oletusominaisuuden `macro` alla; voi kirjoittaa myös suoraan `hio_macro::main`, `hio_macro::test`

Molemmat voivat muokata vain `async fn`:tä ja hyväksyvät enintään yhden kontekstiparametrin; geneerisiä parametreja, `where`-lausetta, `self`-vastaanottajaa eikä `const`, `unsafe`, `extern`-muokkauksia ei voida käyttää

`#[hio::test]` lisätään automaattisesti, jos `#[test]` puuttuu, ja säilyttää kutsujan aiemmat attribuutit ja näkyvyyden, jolloin `#[should_panic]` toimii edelleen

### Attribuuttiparametrit

- `core_cnt = N`：Positiivinen kokonaisluku ydinten lukumäärälle; tukee kymmenjärjestelmää sekä `0x`-, `0o`- ja `0b`-etuliitteitä ja alleviivauksia erotteina; käytetään vain, kun `mode = "each"`; kun `master`, arvon `N` kirjoittaminen aiheuttaa suoraan virheen.
- `core_cnt = "all"`：Käyttää kaikkia alustan topologian sallimia logisia ytimiä. Käytetään vain, kun `mode = "each"`; kun `master`, aiheuttaa suoraan virheen.
- `core_cnt = "p_core"`: käyttää ensisijaisesti suorituskyky-ytimiä; jos suorituskyky-ytimiä ei ole, palautuu kaikkien sallittujen ytimien käyttöön. `master` käyttää arvoa vain sitomaydin määrittämiseen, ydinmäärä on aina 1
- `mode = "master"`: oletusmoodi. Yksi koordinoiva ydin ajaa yhden futuren ja palauttaa sen paluuarvon sellaisenaan
- `mode = "each"`: jokainen ydin ajaa oman futurensa ja palauttaa ydin 0:n arvon. Jos palautustyyppi on kirjaimellinen `Result<...>`, jokin ydin palauttaa `Err`-arvon ja koko kutsu palauttaa virheen; tyyppialiaseita ei huomioida tunnistuksessa
- `mock = true` tai pelkkä `mock`: käytetään vain `#[hio::test]`:issä, vaihtaa ohjaimen `hio_mock::MockDriver`:iin, testirakkeen tulee riippua suoraan [hio_mock](https://docs.rs/hio_mock):sta. Ei voida käyttää yhdessä `mode = "each"`:in tai `core_cnt`:n kanssa
- `mock = false`: sulkee mock-ohjaimen eksplisiittisesti ja käyttää alustan ajonaajon
- `crate = <tunniste>`: jos `hio`-facaderake tuodaan aliaksena, määrää käytettävän tunnisteen

### Yksiydinen käynnistyspiste

```rust
use std::io;

// Oletus master-moodi: yksi koordinoiva ydin ajaa futuren, paluuarvo välitetään sellaisenaan
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Symmetrinen moniydin

```rust
use std::io;

use hio::CoreCtx;

// 4 ydintä ajaa oman instanssinsa; palauttaa ydin 0:n arvon, jos jokin ydin epäonnistuu koko kutsu epäonnistuu
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Mock-ohjattavat testit

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Ajetaan deterministisellä ohjaimella, parametri on Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Jokaisella ydintä testit

```rust
use hio::CoreCtx;

// Jokainen ydin ajaa oman instanssinsa; CoreCtx tarjoaa core_idx:n, cpu:n ja driver()-metodin
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
