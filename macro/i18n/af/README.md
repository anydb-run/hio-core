# hio_macro

hio se proseduremakro-crate, wat `async fn` saamstel as 'n direk uitvoerbare ingangspunt of toets.

Die makro ontleed eienskappe en funksie-handtekeninge op koppeltyd en vou uit na 'n sinchrone verpakkingsfunksie: intern word die oorspronklike asinkrone funksieliggaam behou, en ekster word 'n runtime gebou en gedryf volgens die aantal kerne en die uitvoeringsmodus. As eienskappe of handtekenings ongeldig is, genereer die makro 'n `compile_error!` by die posisie van die foutelement.

## Kernkenmerke

- Geen eksterne makro-biblioteek word ingevoer nie: leksiese ontleeding en rekursiewe daal-ontleed gebruik slegs die standaardbiblioteek `proc_macro`, sonder afhanklikheid van biblioteke soos `syn`, `quote` ens.
- Die ontleder kan onafhanklik getoets word: `src/parse/` gebruik generiese abstraksie vir spans en ruwe elemente; toetse is in `tests/parse.rs` en loop sonder die `proc_macro`-bediener.
- Koppeltyd eienskaponpleed: `core_cnt`, `mode`, `mock`, `crate` word item-voor-item geverifieer; herhalende, onbekende of ongeldige eienskappe word as fout by die betrokke element gemeld.
- Enkelkern en simmetriese meervoudige kerne: `master` dryf 'n future op een koördineerkern en keer die resultaat soos dit is terug; `each` loop een future per kern en voeg die resultate van alle kerne saam.
- Gesimuleerde bestuurder-toetse: `mock = true` gebruik 'n deterministiese `hio_mock::MockDriver`, sodat toetse geloop kan word sonder om die bedryfstelsel-sekwensieerder te raak.

## Lêerindeling

- `src/lib.rs`: twee eienskapsmakro-ingangspunte, `main` en `test`, asook element-preservering, kodestuk-uitsending en uitvoulogica.
- `src/parse/`: 'n suiwer Rust rekursiewe daal-ontleder. `mod.rs` definieer die elementmodel en gedeelde hulpstukke, `attr.rs` ontleed eienskapparameters, `item.rs` ontleed `async fn`; dit stel buite-eien eienskapkonfigurasie `AttrCfg`, funksie-opskrywing `FnSpec` en fout met spans `ParseErr` beskikbaar.

## Gebruik en koppelvlak

`#[hio::main]` en `#[hio::test]` word deur die [hio](https://docs.rs/hio) fasade-crate onder die voorafaktiveerde `macro`-kenmerk heruitgestuur; jy kan ook direk `hio_macro::main` of `hio_macro::test` skryf.

Beide kan slegs `async fn` versier, aanvaar hoogstens een kontekstparameter, en aanvaar geen generiese parameters, `where`-klausules, `self`-ontvangers, of `const`, `unsafe`, `extern`-versierings nie.

`#[hio::test]` voeg outomaties `#[test]` by as dit ontbreek, en behou die bestaande eienskappe en sigbaarheid van die aanroper, dus bly `#[should_panic]` steeds van toepassing.

### Eienskapparameters

- `core_cnt = N`: positiewe heelgetal vir die aantal kerne; ondersteun desimale, `0x`, `0o`, `0b`-voorvoegsels en onderstrep-skeiders; slegs vir `mode = "each"`; onder `master` word `N` direk as 'n fout behandel.
- `core_cnt = "all"`: Gebruik alle logiese kerne wat deur die platformtopologie toegelaat word. Slegs vir `mode = "each"`; onder `master` word dit direk as 'n fout behandel.
- `core_cnt = "p_core"`: gee voorrang aan prestatiekerns; sonder prestatiekerns val dit terug op alle toegelate kerne. `master` gebruik dit slegs om die gebonde kern te besluit; die aantal kerne bly altyd 1.
- `mode = "master"`: die verstekmodus. Een koördineerkern dryf een future en keer sy terugwaarde soos dit is terug.
- `mode = "each"`: elke kern loop sy eie future en keer die waarde van kern 0 terug. As die terugtipes letterlik `Result<...>` is, kan enige kern wat `Err` terugkeer die hele resultaat daardie fout; tipesaliase neem nie deel aan herkenning nie.
- `mock = true` of kaal `mock`: slegs vir `#[hio::test]`, gebruik `hio_mock::MockDriver` daarteenoor; die toets-crate moet direk op [hio_mock](https://docs.rs/hio_mock) steun. Kan nie saam met `mode = "each"` of `core_cnt` gebruik word nie.
- `mock = false`: sluit gesimuleerde bestuurder uitdruklik af, gebruik die platform-runtime.
- `crate = <identifiseerder>`: spesifiseer die werklike identifiseerder wanneer die `hio`-fasade-crate onder 'n alias ingevoer word.

### Enkelkern-ingangspunt

```rust
use std::io;

// Verstek master-modus: een koördineerkern dryf 'n future, terugwaarde word soos dit is oorhandig
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Simmetriese meervoudige kerne

```rust
use std::io;

use hio::CoreCtx;

// 4 kerne loop elkeen 'n future; keer kern 0 se waarde terug, enige kern se fout veroorsaak 'n algehele fout
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Gesimuleerde bestuurder-toetse

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Loop op 'n deterministiese bestuurder, parameter is Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Per-kern-toetse

```rust
use hio::CoreCtx;

// Elke kern loop sy eie future; CoreCtx verskaf core_idx, cpu en driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
