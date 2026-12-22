# hio_macro

El crate de macros de procés de hio, que munta `async fn` com a punt d'entrada o prova executables directament.

El macro analitza les propietats i les signadures de funció en temps de compilació i s'expandeix en una funció embolcalladora síncrona: internament conserva el cos de la funció asíncrona original, i externament construeix el runtime segons el nombre de nuclis i el mode d'execució, i el fa servir. Si les propietats o la signadura no són vàlides, el macro genera `compile_error!` a la posició del token en què s'ha produït l'error.

## Característiques principals

- No s'incorporen biblioteques externes de macros: l'anàlisi lexical i l'analisi recursiva descendent utilitzen només la biblioteca estàndard `proc_macro`, sense dependre de biblioteques com `syn`, `quote`, etc.
- L'analitzador es pot testejar de forma independent: `src/parse/` abstrau les spans i els tokens cruss mitjançant genèrics; les proves es troben a `tests/parse.rs` i s'executen fora del servidor `proc_macro`.
- Anàlisi de propietats en temps de compilació: `core_cnt`, `mode`, `mock`, `crate` es validen un a un; les propietats duplicades, desconegudes o amb valors no vàlids generen un error al token corresponent.
- Nucli únic i multinucli simètric: `master` impulsa el future en un nucli coordinador i retorna el resultat tal com és; `each` executa una instància de future per nucli i agregua els resultats de cada nucli.
- Proves amb motor simulat: `mock = true` fa servir el `hio_mock::MockDriver` determinista, de manera que les proves es poden executar sense tocar el planificador del sistema operatiu.

## Disposició dels fitxers

- `src/lib.rs`: les dues entrades de macros de propietat, `main` i `test`, així com la preservació de tokens, l'emissió de fragments de codi i la lògica d'expansió.
- `src/parse/`: analitzador recursiu descendent en Rust pur. `mod.rs` defineix el model de tokens i els auxiliars compartits, `attr.rs` analitza els paràmetres de propietats, `item.rs` analitza `async fn`; cap a l'exterior s'exposa la configuració de propietats `AttrCfg`, la descripció de funció `FnSpec` i l'error amb span `ParseErr`.

## Ús i interfície

`#[hio::main]` i `#[hio::test]` es reexporten pel crate de façana [hio](https://docs.rs/hio) sota la característica `macro` activada per defecte; també es poden escriure directament `hio_macro::main`, `hio_macro::test`.

Ambdós només poden modificar `async fn`, accepten com a màxim un paràmetre de context i no accepten paràmetres genèrics, clàusules `where`, receptors `self`, ni modificadors `const`, `unsafe`, `extern`.

`#[hio::test]` afegeix automàticament `#[test]` quan falta, i conserva les propietats i la visibilitat existents del cridador, de manera que `#[should_panic]` continua sent vàlid.

### Paràmetres de propietat

- `core_cnt = N`: nombre positiu de nuclis; admet prefixos decimal, `0x`, `0o` i `0b`, així com separadors amb guionets baixos; només es pot utilitzar amb `mode = "each"`; si s'escriu `N` en mode `master`, es genera un error directament.
- `core_cnt = "all"`: utilitza tots els nuclis lògics permesos per la topologia de la plataforma. Només es pot utilitzar amb `mode = "each"`; en mode `master`, es genera un error directament.
- `core_cnt = "p_core"`: prioritza els nuclis de rendiment; si no n'hi ha, retrocedeix a tots els nuclis permesos. `master` només l'utilitza per decidir el nucli de vinculació, i el nombre de nuclis és sempre 1.
- `mode = "master"`: mode predeterminat. Un nucli coordinador impulsa un future i en retorna el valor tal com és.
- `mode = "each"`: cada nucli executa una instància de future i es retorna el valor del nucli 0. Quan el tipus de retorn és el tipus literal `Result<...>`, si qualsevol nucli retorna `Err`, es retorna aquest error globalment; els àlies de tipus no es tenen en compte per al reconeixement.
- `mock = true` o simplement `mock`: només per a `#[hio::test]`, canvia a `hio_mock::MockDriver`; el crate de proves ha de dependre directament de [hio_mock](https://docs.rs/hio_mock). No es pot utilitzar alhora amb `mode = "each"` o `core_cnt`.
- `mock = false`: desactiva explícitament el motor simulat i utilitza el runtime de la plataforma.
- `crate = <identificador>`: quan el crate de façana `hio` s'importa com a àlies, especifica l'identificador real.

### Punt d'entrada de nucli únic

```rust
use std::io;

// Mode master predeterminat: un nucli coordinador impulsa el future i el valor de retorn es transmet tal com és
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Multinucli simètric

```rust
use std::io;

use hio::CoreCtx;

// 4 nuclis, cadascú executa una instància; retorna el valor del nucli 0, si algun nucli falla el resultat global falla
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Prova amb motor simulat

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// S'executa sobre un motor determinista; el paràmetre és Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Prova per nucli

```rust
use hio::CoreCtx;

// Cada nucli executa una instància; CoreCtx ofereix core_idx, cpu i driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
