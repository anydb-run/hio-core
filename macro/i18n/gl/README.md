# hio_macro

Crate de macros de proceso de hio que ensambla `async fn` nun punto de entrada ou test directamente executable.

A macro analisa en tempo de compilación os atributos e a sinatura da función, e expándese a unha función envoltura síncrona: internamente conserva o corpo da función asíncrona orixinal, e externamente constrúe e impulsa o tempo de execución segundo o número de núcleos e o modo de execución. Cando os atributos ou a sinatura non sexan válidos, a macro xera un `compile_error!` na posición do token erroado.

## Características principais

- Non introduce bibliotecas externas de macros: a análise léxica e o analise recursivo de descenso utilizan exclusivamente a biblioteca estándar `proc_macro`, sen depender de bibliotecas como `syn`, `quote`, etc.
- O analizador pode probarse de forma independente: `src/parse/` abstraen a través de xenéricos os tramos e os tokens brutos; as probas están en `tests/parse.rs` e executanse sen o servidor `proc_macro`.
- Análise de atributos en tempo de compilación: `core_cnt`, `mode`, `mock`, `crate` verifícanse individualmente; atributos duplicados, descoñecidos ou cun valor non válido xeran erro no token correspondente.
- Núcleo único e multnúcleo simétrico: `master` impulsa o future nun núcleo coordinador e devolve o resultado tal cal; `each` executa unha copia do future en cada núcleo e xunta os resultados de todos os núcleos.
- Probos con condutor simulado: con `mock = true`, empregase un `hio_mock::MockDriver` determinista, permitindo executar as probas sen interactuar co planificador do sistema operativo.

## Disposición dos ficheiros

- `src/lib.rs`: entradas das dúas macros de atributo `main` e `test`, así como a lóxica de conservación de tokens, emisión de fragmentos de código e expansión.
- `src/parse/`: analizador recursivo de descenso en Rust puro. `mod.rs` define o modelo de tokens e as axudas comúns; `attr.rs` analiza os parámetros de atributos; `item.rs` analiza `async fn`; expón cara ao exterior a configuración de atributos `AttrCfg`, a descrición da función `FnSpec` e o erro cun tramo `ParseErr`.

## Uso e interface

`#[hio::main]` e `#[hio::test]` reexportanse desde a crate fachada [hio](https://docs.rs/hio) coa característica `macro` activada por defecto; tamén se poden escribir directamente como `hio_macro::main`, `hio_macro::test`.

Ambas só poden modificar `async fn`, aceptan no máis un parámetro de contexto e non admiten parámetros xenéricos, cláusulas `where`, receptor `self`, nin modificadores `const`, `unsafe`, `extern`.

`#[hio::test]` engade automaticamente `#[test]` cando este falta, e conserva os atributos e a visibilidade xa presentes no chamador, polo que `#[should_panic]` segue a ter efecto.

### Parámetros de atributo

- `core_cnt = N`：Número de núcleos enteiro positivo; admite prefixos decimal, `0x`, `0o` e `0b` e separación con subliñado; úsase só con `mode = "each"`; en `master`, escribir `N` produce un erro directamente.
- `core_cnt = "all"`: Utiliza todos os núcleos lóxicos permitidos pola topoloxía da plataforma. Úsase só con `mode = "each"`; en `master` produce un erro directamente.
- `core_cnt = "p_core"`: prefire os núcleos de rendemento; en ausencia de núcleos de rendemento, recae en todos os núcleos permitidos. `master` só o usa para determinar o núcleo de asociación; o número de núcleos é sempre 1.
- `mode = "master"`: modo predeterminado. Un núcleo coordinador impulsa un future e devolve o seu valor de retorno tal cal.
- `mode = "each"`: cada núcleo executa unha copia do future; devólvese o valor do núcleo 0. Se o tipo de retorno é literalmente `Result<...>`, calquera `Err` nalgún núcleo fai que o conxunto devolva ese erro; os alias de tipo non participan no recoñecemento.
- `mock = true` ou `mock` sen valor: só para `#[hio::test]`; emprega `hio_mock::MockDriver` en vez do condutor real, e a crate de probas debe depender directamente de [hio_mock](https://docs.rs/hio_mock). Non se pode combinar con `mode = "each"` nin con `core_cnt`.
- `mock = false`: desactiva explicitamente o condutor simulado e emprega o tempo de execución da plataforma.
- `crate = <identificador>`: cando a crate fachada `hio` se importa cun alias, especifícase o identificador real.

### Punto de entrada de núcleo único

```rust
use std::io;

// Modo master predeterminado: un núcleo coordinador impulsa o future e o valor de retorno sae tal cal
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Multnúcleo simétrico

```rust
use std::io;

use hio::CoreCtx;

// 4 núcleos executan cada un unha copia; devólvese o valor do núcleo 0; se calquera núcleo falla, o conxunto falla
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Probos con condutor simulado

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Execútase nun condutor determinista, co parámetro Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Proba por núcleo

```rust
use hio::CoreCtx;

// Cada núcleo executa unha copia; CoreCtx proporciona core_idx, cpu e driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
