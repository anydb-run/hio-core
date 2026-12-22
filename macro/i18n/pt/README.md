# hio_macro

Crate de macros de processo do hio que monta `async fn` em pontos de entrada ou testes diretamente executáveis.

A macro analisa atributos e assinaturas de função em tempo de compilação e se expande em funções sincronas de encapsulamento: internamente preserva o corpo da função assíncrona original; externamente, constrói e dirige o runtime conforme o número de núcleos e o modo de execução. Quando um atributo ou a assinatura é inválida, a macro gera `compile_error!` na posição do token em erro.

## Características principais

- Sem dependências de bibliotecas externas de macros: a análise léxica e o parser descendente recursivo usam apenas a biblioteca padrão `proc_macro`, sem depender de `syn`, `quote` etc.
- O parser pode ser testado isoladamente: `src/parse/` abstrai spans e tokens brutos de forma genérica; os testes estão em `tests/parse.rs` e rodam fora do servidor `proc_macro`.
- Análise de atributos em tempo de compilação: `core_cnt`, `mode`, `mock`, `crate` são validados item a item; atributos duplicados, desconhecidos ou com valores inválidos geram erro no token correspondente.
- Unicore e multicore simétrico: `master` dirige um future em um núcleo coordenador e retorna o resultado como está; `each` executa uma instância do future em cada núcleo e agrega os resultados de todos.
- Testes com driver simulado: `mock = true` substitui o driver real pelo determinístico `hio_mock::MockDriver`, permitindo que testes sejam executados sem acionar o agendador do sistema operacional.

## Layout de arquivos

- `src/lib.rs`: entradas das duas macros de atributo, `main` e `test`, além da lógica de preservação de tokens, emissão de fragmentos de código e expansão.
- `src/parse/`: parser descendente recursivo em Rust puro. `mod.rs` define o modelo de tokens e auxiliares comuns; `attr.rs` analisa parâmetros de atributos; `item.rs` analisa `async fn`. Expõe publicamente a configuração de atributos `AttrCfg`, a descrição da função `FnSpec` e o erro com span `ParseErr`.

## Uso e interface

`#[hio::main]` e `#[hio::test]` são re-exportados pelo crate fachada [hio](https://docs.rs/hio) sob o feature `macro` (habilitado por padrão); também podem ser escritos diretamente como `hio_macro::main`, `hio_macro::test`.

Ambas apenas qualificam `async fn`, aceitam no máximo um parâmetro de contexto e não aceitam parâmetros genéricos, cláusulas `where`, receptor `self`, nem qualificadores `const`, `unsafe` ou `extern`.

`#[hio::test]` insere automaticamente `#[test]` quando ausente, preservando os atributos e a visibilidade já existentes do chamador, de modo que `#[should_panic]` continua valendo.

### Parâmetros de atributos

- `core_cnt = N`: número de núcleos inteiro positivo; suporta prefixos decimal, `0x`, `0o` e `0b` e separadores de sublinhado; aplicável apenas em `mode = "each"`; em `master`, escrever `N` gera erro.
- `core_cnt = "all"`: utiliza todos os núcleos lógicos permitidos pela topologia da plataforma. Aplicável apenas em `mode = "each"`; em `master`, gera erro.
- `core_cnt = "p_core"`: dá prioridade aos núcleos de desempenho; na ausência de núcleos de desempenho, recorre a todos os núcleos permitidos. No modo `master`, é usado apenas para decidir o núcleo de binding; o número de núcleos permanece 1.
- `mode = "master"`: modo padrão. Um núcleo coordenador dirige um future e retorna seu valor de retorno como está.
- `mode = "each"`: cada núcleo executa uma instância do future; retorna o valor do núcleo 0. Quando o tipo de retorno é literalmente `Result<...>`, se qualquer núcleo retorna `Err`, o resultado global é esse erro; aliases de tipo não são reconhecidos.
- `mock = true` ou apenas `mock`: exclusivo para `#[hio::test]`; substitui o driver por `hio_mock::MockDriver`. O crate de teste deve ter dependência direta de [hio_mock](https://docs.rs/hio_mock). Não pode ser usado junto com `mode = "each"` ou `core_cnt`.
- `mock = false`: desativa explicitamente o driver simulado, usando o runtime da plataforma.
- `crate = <identificador>`: quando o crate fachada `hio` é importado com alias, especifica o identificador real.

### Entrada de núcleo único

```rust
use std::io;

// Modo master padrão: um núcleo coordenador dirige o future; o valor de retorno é propagado como está
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Multicore simétrico

```rust
use std::io;

use hio::CoreCtx;

// Cada um dos 4 núcleos executa uma instância; retorna o valor do núcleo 0 — se qualquer núcleo falhar, o resultado global falha
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Teste com driver simulado

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Executado em driver determinístico; o parâmetro é Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Teste por núcleo

```rust
use hio::CoreCtx;

// Cada núcleo executa uma instância; CoreCtx fornece core_idx, cpu e driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
