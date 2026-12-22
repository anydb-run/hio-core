# hio_macro

Crate de macros procédurales pour hio, qui assemble `async fn` en points d'entrée ou tests directement exécutables.

Les macros analysent les attributs et les signatures de fonctions à la compilation, puis se déploient en fonctions enveloppe synchrones : le corps de la fonction asynchrone d'origine est conservé à l'intérieur, tandis qu'à l'extérieur, le temps d'exécution est construit et piloté selon le nombre de cœurs et le mode d'exécution. En cas d'attribut ou de signature invalide, la macro génère `compile_error!` à la position du jeton fautif.

## Caractéristiques principales

- Aucune bibliothèque de macros externe : l'analyse lexicale et l'analyse en descente récursive n'utilisent que la bibliothèque standard `proc_macro`, sans dépendre de `syn`, `quote` ou d'autres bibliothèques.
- L'analyseur est testable de manière indépendante : `src/parse/` abstrait les portées et les jetons bruts au moyen de generics, les tests sont situés dans `tests/parse.rs` et s'exécutent hors du serveur `proc_macro`.
- Analyse des attributs à la compilation : `core_cnt`, `mode`, `mock`, `crate` sont vérifiés individuellement ; les attributs dupliqués, inconnus ou aux valeurs invalides déclenchent une erreur au jeton correspondant.
- Monocœur et multicœur symétrique : `master` pilote le future sur un cœur coordinateur et renvoie le résultat en l'état ; `each` exécute une instance du future sur chaque cœur et agrège les résultats de tous les cœurs.
- Tests avec pilote simulé : `mock = true` remplace le pilote par le déterministe `hio_mock::MockDriver`, permettant d'exécuter les tests sans toucher à l'ordonnanceur du système d'exploitation.

## Organisation des fichiers

- `src/lib.rs` : entrées des deux macros d'attribut `main` et `test`, ainsi que la logique de conservation des jetons, d'émission de fragments de code et de déploiement.
- `src/parse/` : analyseur en descente récursive en Rust pur. `mod.rs` définit le modèle de jetons et les utilitaires communs, `attr.rs` analyse les paramètres d'attributs, `item.rs` analyse `async fn` ; l'API publique expose la configuration d'attributs `AttrCfg`, la description de fonction `FnSpec` et l'erreur avec portée `ParseErr`.

## Utilisation et interface

`#[hio::main]` et `#[hio::test]` sont réexportés par le crate façade [hio](https://docs.rs/hio) sous la fonctionnalité `macro` activée par défaut ; on peut aussi écrire directement `hio_macro::main` et `hio_macro::test`.

Les deux ne peuvent qualifier que des `async fn` et acceptent au plus un paramètre de contexte ; les paramètres génériques, les clauses `where`, le récepteur `self`, ainsi que les modificateurs `const`, `unsafe` et `extern` ne sont pas acceptés.

`#[hio::test]` ajoute automatiquement `#[test]` s'il est absent et conserve les attributs ainsi que la visibilité déjà présents côté appelant, de sorte que `#[should_panic]` reste effectif.

### Paramètres d'attribut

- `core_cnt = N` : nombre de cœurs entier strictement positif ; admet les préfixes `0x`, `0o` et `0b` ainsi que les tirets bas comme séparateurs ; uniquement valable en `mode = "each"` ; écrire `N` en mode `master` provoque directement une erreur.
- `core_cnt = "all"` : utilise l'ensemble des cœurs logiques autorisés par la topologie de la plateforme. Uniquement valable en `mode = "each"` ; en mode `master`, cela provoque directement une erreur.
- `core_cnt = "p_core"` : privilégie les cœurs de performance ; en l'absence de cœurs de performance, retombe sur l'ensemble des cœurs autorisés. `master` ne l'utilise que pour déterminer le cœur de liaison ; le nombre de cœurs reste 1.
- `mode = "master"` : mode par défaut. Un cœur coordinateur pilote un future et renvoie sa valeur de retour en l'état.
- `mode = "each"` : chaque cœur exécute sa propre instance du future, et la valeur du cœur 0 est renvoyée. Si le type de retour est littéralement `Result<...>`, tout `Err` renvoyé par un cœur entraîne le renvoi de cette erreur au niveau global ; les alias de type ne sont pas reconnus.
- `mock = true` ou simplement `mock` : réservé à `#[hio::test]`, remplace le pilote par `hio_mock::MockDriver` ; le crate de test doit dépendre directement de [hio_mock](https://docs.rs/hio_mock). Incompatible avec `mode = "each"` ou `core_cnt`.
- `mock = false` : désactive explicitement le pilote simulé et utilise le temps d'exécution de la plateforme.
- `crate = <identifiant>` : lorsque le crate façade `hio` est importé sous un alias, spécifie l'identifiant effectif.

### Point d'entrée monocœur

```rust
use std::io;

// Mode master par défaut : un cœur coordinateur pilote le future, la valeur de retour est transmise en l'état
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Multicœur symétrique

```rust
use std::io;

use hio::CoreCtx;

// 4 cœurs, chacun exécute sa propre instance ; la valeur du cœur 0 est renvoyée, tout échec d'un cœur entraîne un échec global
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Test avec pilote simulé

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Exécuté sur un pilote déterministe, le paramètre est Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Test par cœur

```rust
use hio::CoreCtx;

// Chaque cœur exécute sa propre instance ; CoreCtx fournit core_idx, cpu et driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
