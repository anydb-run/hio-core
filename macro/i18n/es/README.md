# hio_macro

Crate de macros de procedimiento de hio que ensambla `async fn` en un punto de entrada o prueba directamente ejecutable.

La macro analiza atributos y firmas de función en tiempo de compilación y se expande en una función envolvente síncrona: internamente se conserva el cuerpo de la función asíncrona original, y externamente se construye y conduce el runtime según el número de núcleos y el modo de ejecución. Si los atributos o la firma no son válidos, la macro genera `compile_error!` en la posición del token erróneo.

## Características principales

- No se introducen bibliotecas externas de macros: el análisis léxico y el análisis descendente recursivo utilizan únicamente `proc_macro` de la biblioteca estándar, sin depender de bibliotecas como `syn` o `quote`.
- El parser se puede probar de forma independiente: `src/parse/` abstrahe spans y tokens crudos mediante genéricos; las pruebas están en `tests/parse.rs` y se ejecutan fuera del servidor `proc_macro`.
- Análisis de atributos en tiempo de compilación: `core_cnt`, `mode`, `mock` y `crate` se validan individualmente; los atributos duplicados, desconocidos o con valores inválidos generan errores en el token correspondiente.
- Unicore y multiprocesador simétrico: `master` conduce un future en un núcleo coordinador y devuelve el resultado tal cual; `each` ejecuta una copia del future en cada núcleo y agrega los resultados de todos.
- Pruebas con driver simulado: `mock = true` cambia a `hio_mock::MockDriver` determinístico, permitiendo ejecutar las pruebas sin interactuar con el planificador del sistema operativo.

## Estructura de archivos

- `src/lib.rs`: entradas de las dos macros de atributo `main` y `test`, así como la lógica de retención de tokens, emisión de fragmentos de código y expansión.
- `src/parse/`: parser descendente recursivo en Rust puro. `mod.rs` define el modelo de tokens y utilidades compartidas, `attr.rs` analiza parámetros de atributos y `item.rs` analiza `async fn`; expone externamente la configuración de atributos `AttrCfg`, la descripción de función `FnSpec` y el error con span `ParseErr`.

## Uso e interfaz

`#[hio::main]` y `#[hio::test]` se reexportan desde el crate de fachada [hio](https://docs.rs/hio) bajo la funcionalidad `macro` (habilitada por defecto); también se pueden escribir directamente `hio_macro::main` y `hio_macro::test`.

Ambas solo pueden modificar `async fn`, aceptan como máximo un parámetro de contexto, y no admiten parámetros genéricos, cláusulas `where`, receptor `self`, ni modificadores `const`, `unsafe` o `extern`.

`#[hio::test]` añade `#[test]` automáticamente si no está presente y conserva los atributos y la visibilidad existentes del llamador, por lo que `#[should_panic]` sigue siendo efectivo.

### Parámetros de atributos

- `core_cnt = N`: Número de núcleos, entero positivo; admite prefijos decimal, `0x`, `0o` y `0b`, así como separadores de guion bajo. Solo se usa en `mode = "each"`; si se escribe `N` en `master`, se genera un error directamente.
- `core_cnt = "all"`: Utiliza todos los núcleos lógicos permitidos por la topología de la plataforma. Solo se usa en `mode = "each"`; en `master` se genera un error directamente.
- `core_cnt = "p_core"`: prefiere los núcleos de rendimiento; si no hay núcleos de rendimiento, se retrocede a todos los núcleos permitidos. `master` solo lo usa para determinar el núcleo de enlazado; el número de núcleos siempre es 1.
- `mode = "master"`: modo predeterminado. Un núcleo coordinador conduce un future y devuelve su valor tal cual.
- `mode = "each"`: cada núcleo ejecuta su propia copia del future y se devuelve el valor del núcleo 0. Si el tipo de retorno es `Result<...>` literal, cualquier núcleo que devuelva `Err` hace que el resultado global sea ese error; los alias de tipo no participan en el reconocimiento.
- `mock = true` o simplemente `mock`: solo se usa en `#[hio::test]`, cambia a `hio_mock::MockDriver`; el crate de pruebas debe depender directamente de [hio_mock](https://docs.rs/hio_mock). No se puede combinar con `mode = "each"` ni con `core_cnt`.
- `mock = false`: deshabilita explícitamente el driver simulado y utiliza el runtime de la plataforma.
- `crate = <identificador>`: cuando el crate de fachada `hio` se importa con un alias, especifica el identificador real.

### Punto de entrada de un solo núcleo

```rust
use std::io;

// Modo master predeterminado: un núcleo coordinador conduce el future y el valor de retorno se devuelve tal cual
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Multiprocesador simétrico

```rust
use std::io;

use hio::CoreCtx;

// 4 núcleos, cada uno ejecuta su propia copia; se devuelve el valor del núcleo 0 y si algún núcleo falla, el resultado global es un error
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Pruebas con driver simulado

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Se ejecuta en un driver determinístico; el parámetro es Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Pruebas por núcleo

```rust
use hio::CoreCtx;

// Cada núcleo ejecuta su propia copia; CoreCtx proporciona core_idx, cpu y driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
