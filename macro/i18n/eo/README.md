# hio_macro

La proceza makro-karguo de hio, kiu kongruas `async fn` je rekte rulumata enirejo aŭ testo.

La makro analizas la atributojn kaj funkciajn subskribojn en kompila periodo kaj plivastigas ilin en sinkronan envolvan funkcion: interne la originala asinkrona funkcikorpo konserviĝas, eksterne la rulumtempo konstruiĝas laŭ la kerna nombro kaj la ekzekuta reĝimo kaj oni kondukas ĝin. Kiam atributoj aŭ subskriboj ne estas validaj, la makro generas `compile_error!` je la pozicio de la erara vorteto.

## Esencaj trajtoj

- Neniuj eksteraj makrobibliotekoj: la leksika analizo kaj rekursiva desenda analizo uzas nur la standardan bibliotekon `proc_macro`, sen dependeeco de `syn`, `quote` kaj aliaj bibliotekoj.
- La analizilo estas sendepende testabile: `src/parse/` abstraktas la spanojn kaj krudajn vortetojn per ĝeneraligitaj tipoj; la testoj troviĝas en `tests/parse.rs` kaj funkcias for de la `proc_macro` servilo.
- Atributa analizo en kompila periodo: `core_cnt`, `mode`, `mock`, `crate` estas kontrolataj laŭvorte; duplikaj, nekonataj aŭ nevalidaj atributvaloj raportas eraron je la koresponda vorteto.
- Unukerna kaj simetria multikerna: `master` kondukas la estontecon sur unu kordona kerno kaj revenas la rezulton neŝanĝite; `each` rulas po unu estonto-kopio por ĉiu kerno kaj kongruas la rezultojn de ĉiuj kerno.
- Simula kondukilo-testado: `mock = true` ŝanĝas al determinisma `hio_mock::MockDriver`, tiel ke la testoj povas funkcii sen tuŝi la operacisisteman planilon.

## Dosieraj aranĝo

- `src/lib.rs`: du atributaj makro-enejoj `main` kaj `test`, kiel ankaŭ la logiko de vorteto-konservo, kodopeco-eltiro kaj plivastigo.
- `src/parse/`: pura Rusta rekursiva desenda analizilo. `mod.rs` difinas la vortetan modelon kaj komunajn helpojn, `attr.rs` analizas la atributajn parameterojn, `item.rs` analizas `async fn`; eksteren ĝi provizas la atributan agordon `AttrCfg`, la funkcian priskribon `FnSpec` kaj la spanan eraron `ParseErr`.

## Uzado kaj interfaco

`#[hio::main]` kaj `#[hio::test]` estas reeksportataj de la [hio](https://docs.rs/hio) fasada karguo sub la per defaŭlto aktivigita `macro` trajto; oni povas ankaŭ rekte skribi `hio_macro::main` kaj `hio_macro::test`.

Ambaŭ ornamaĵas nur `async fn`, akceptas al plej unu kuntekstan parameteron, kaj ne akceptas ĝeneraligitajn parameterojn, `where`-subfrazojn, `self`-ricevontojn, nek `const`, `unsafe`, `extern` ornamaĵojn.

`#[hio::test]` aŭtomate aldonas `#[test]` kiam ĝi mankas, kaj konservas la ekzistantajn atributojn kaj videblecon de la vokanto, do `#[should_panic]` restas valida.

### Atributaj parametroj

- `core_cnt = N`：entjera nombro de kernoj, subtenante dekuman notacion, la antaŭsignojn `0x`, `0o`, `0b` kaj strekojn por apartigo; uzata nur kiam `mode = "each"`; en reĝimo `master` skribi `N` rekte kaŭzas eraron.
- `core_cnt = "all"`：uzas ĉiujn logikajn kernojn permesatajn de la platforma topologio. Uzata nur kiam `mode = "each"`; en reĝimo `master` rekte kaŭzas eraron.
- `core_cnt = "p_core"`: preferas rindajn kernojn; kiam ne ekzistas rindaj kerno, revenas al ĉiuj permesitaj kerno. `master` uzas ĝin nur por determini la ligilan keron; la kerna nombro restos 1.
- `mode = "master"`: la defaŭlta reĝimo. Unu kordona kerno kondukas unu estontecon kaj revenas ĝian revaloron neŝanĝite.
- `mode = "each"`: ĉiu kerno rulas propran estonto-kopion kaj revenas la valoron de kerno 0. Kiam la revena tipo estas la litera `Result<...>`, iu ajn kerno, kiu revenas `Err`, faras ke la tuta rezulto reveru tiun eraron; tipaj aliasoj ne partoprenas en la rekono.
- `mock = true` aŭ sola `mock`: nur por `#[hio::test]`, ŝanĝas al `hio_mock::MockDriver`; la testa karguo devas rekte dependi de [hio_mock](https://docs.rs/hio_mock). Ne povas uzi kun `mode = "each"` aŭ `core_cnt` samtempe.
- `mock = false`: eksplicite malebligas la simulan kondukilon kaj uzas la platforman rulumtempon.
- `crate = <identifikilo>`: kiam la `hio` fasada karguo importas per aliaso, specifas la realan identifikilon.

### Unukerna enirejo

```rust
use std::io;

// Defaŭlta master-reĝimo: unu kordona kerno kondukas la estontecon, la revaloro forpasiiĝas neŝanĝite
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Simetria multikerno

```rust
use std::io;

use hio::CoreCtx;

// 4 kerno rulas po unu kopio; revenas la valoron de kerno 0, se iu kerno eraras, la tuta rezulto eraras
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Simula kondukilo-testado

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Rulumas sur determinisma kondukilo; la parametro estas Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Po-kerne testado

```rust
use hio::CoreCtx;

// Ĉiu kerno rulas propran kopion; CoreCtx provizas core_idx, cpu kaj driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
