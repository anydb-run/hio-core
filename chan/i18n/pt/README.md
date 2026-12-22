# hio_chan

Biblioteca de canais do hio: o mesmo núcleo de fila sem bloqueio fornece simultaneamente endpoints bloqueantes e assíncronos.

O tipo estático é determinado na criação do canal; os endpoints podem ser convertidos com cópia zero. Os nós de espera para suspensão e despertar ficam fixados no futuro ou no quadro de pilha do chamador; a transmissão e recepção regulares não alocam memória em heap.

## Avaliação de Desempenho

${ ./bench.md }

## Características principais

- Nós de espera fixados na pilha: `SingleWait` é inlineado no núcleo do canal; `WaitNode` atua diretamente como campo de `RecvFut` e `SendFut`; a suspensão assíncrona e a suspensão bloqueante compartilham o mesmo conjunto de máquina de estados, e o caminho de espera não faz boxing.
- Tipos estáticos: `spsc`, `mpsc`, `mpmc` selecionam em tempo de compilação a implementação da fila, a cardinalidade de produção e consumo, e o registro de espera; `Single` e `Multi` indicam se a handle é clonável e compartilhável entre threads.
- Endpoints bloqueantes e assíncronos interconectados: as quatro combinações de construção cobrem envio/recepção bloqueante, assíncrona e híbrida; `into_async` e `into_blocking` transferem diretamente a propriedade do núcleo, sem copiar dados.
- Canal descartável de leitura/escrita atômica única: `oneshot` usa as flags de saída do remetente e do receptor, cada uma, para determinar a propriedade do núcleo; um ciclo concluído não executa operação atômica no lado receptor; `OneshotPool` reutiliza o núcleo para evitar alocações repetidas.
- Broadcast de fechamento: `NullQueue` não transporta mensagens, apenas faz broadcast de que todos os remetentes foram fechados; `CloseHandle` é clonável, e o receptor é despertado quando a última handle é liberada ou há um `close` explícito.
- Grupo de espera compacto: `WaitGroup` empacota o bit de espera, a contagem de guards e a contagem de proprietários em uma única palavra atômica de 64 bits; `guard` e a destruição do guard executam uma atualização atômica cada; `InlineWaitGroup` pode ser embutido diretamente.
- Primitivos de roteamento: `Select` registra eventos de chegada de até 64 canais por mapa de bits, conectando palavras de estouro sob demanda quando excedido, com suporte a espera síncrona e assíncrona; quando os slots ativos são do mesmo tipo, a varredura completa é executada dentro de uma função monomórfica. `TypedSelect` fixa o tipo do receptor na assinatura; em tempo de execução segue o mesmo roteamento round-robin de `Select`, usando os parâmetros de tipo apenas para rejeitar receptores de tipo diferente em tempo de compilação; `Multiplex` esvazia canais isomórficos conforme o peso de cada canal.
- Canal na mesma thread: `*_local_async` retorna endpoints `!Send`; o compilador garante que ambas as extremidades permaneçam na mesma thread, e o núcleo desativa todas as cercas de despertar entre núcleos.
- Escolha do protocolo de wake-up conforme plataforma e capacidade: na construção de endpoints entre threads, o protocolo é determinado por `barrier::light_barrier_free()` e pela capacidade; no Linux, o `membarrier` acelerado é registrado; no Windows, endpoints de grande capacidade e ilimitados usam um protocolo assimétrico de "caminho quente com zero barreiras de hardware + atualização única em nível de processo no lado estacionado"; capacidades pequenas (`cap <= ASYNC_SC_MAX_BOUND`, 256) e demais plataformas mantêm SC simétrico, veja `shared::async_sc_bounded`.
- Integração opcional com runtime: com `rt` habilitado, o despertar no mesmo núcleo entra em fila LIFO com 0 operações atômicas, os timeouts reutilizam a rodadura de temporização de 4 KB, e um hook de 1 Hz recupera blocos ociosos de filas segmentadas.

## Controle de recursos

- Compilação padrão (sem features): canais, endpoints bloqueantes e assíncronos, roteamento, grupos de espera, canais de uso único e broadcast de fechamento
- `rt` (não padrão): introduz o [hio_exec](https://docs.rs/hio_exec); adiciona `send_timeout` e `recv_timeout` a endpoints assíncronos, além de `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` e o gatilho de wake-up da UI
- `spin-stats` (não padrão): contadores de seletor locais de thread (`spin_stat::Stats`, `take` e `record_*`) com encaminhamento para `hio_queue/spin-stats`; o roteador registra o número de sondagens de slot por thread; quando desativado por padrão, o custo de contagem é zero

O módulo `rt` é `pub(crate)` em si, não é exposto externamente; quando habilitado, apenas `TrimSpare` é exportado pela raiz do crate; o portão de despertar de UI é exportado via módulo `ui_wake` e `ChanUiGate`.

Endpoints assíncronos não dependem de `rt`: `send` e `recv` geram futures sem boxing; `send_with_timer` e `recv_with_timer` aceitam qualquer future de temporização.

## Layout de arquivos

- `src/lib.rs`: declarações de módulos, reexportação de tipos de endpoints e erros, além dos traits unificados `BlockTx`, `BlockRx`, `AsyncTxOp` e `AsyncRxOp`.
- `src/error.rs`: tipos de erro para operações de canal e timeouts.
- `src/block_tx.rs`: remetentes bloqueantes `Tx`, `MTx` e `WeakTx`.
- `src/block_rx.rs`: receptores bloqueantes `Rx`, `MRx`, `WeakRx` e vistas de iterador.
- `src/async_tx.rs`: remetentes assíncronos `AsyncTx`, `MAsyncTx` e future de envio sem boxing `SendFut`.
- `src/async_rx.rs`: receptores assíncronos `AsyncRx`, `MAsyncRx` e future de recepção sem boxing `RecvFut`.
- `src/local.rs`: endpoints da mesma thread `LocalTx`, `LocalRx` e futures `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: construtores de um produtor/um consumidor, além dos aliases de tipo `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: construtor para múltiplos produtores e um consumidor, além dos aliases de tipo `Ring`, `One`, `Seg`, `SegFifo` e `Null`.
- `src/mpmc.rs`: construtor para múltiplos produtores e múltiplos consumidores, além dos aliases de tipo `Ring`, `One`, `Seg`, `SegFifo` e `Null`.
- `src/flavor.rs`: definições de tipos estáticos `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: núcleo `ChanShared`, com isolamento da fila e da contagem de referência fria em linhas de cache de 128 bytes.
- `src/wait/`: registro de espera `WaitReg`, nó de bloqueio `BlockNode`, nó assíncrono `WaitNode` que pode ser fixado no futuro e `SingleWait` inline.
- `src/wait_multi.rs`: registro de múltiplos espera `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` e `SelectRx`, incluindo entrada assíncrona e implementação de slot.
- `src/typed.rs`: cascas de tipo isomórficas `TypedSelect` e `TypedToken` para `Select`, fixando o receptor em tempo de compilação via parâmetros de tipo.
- `src/sel_state.rs`: bitmap de chegada sem bloqueio e estado de espera compartilhados por `Select` e `Multiplex`.
- `src/mux.rs`: `Multiplex`, `Mux` e `DEFAULT_WEIGHT` para drenagem em lote ponderada.
- `src/oneshot.rs`: canal descartável `OneshotTx`, `OneshotRx` e pool de núcleos `OneshotPool`.
- `src/null.rs`: fila de broadcast de fechamento sem buffer `NullQueue` e `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` e `WaitGuard`.
- `src/stream.rs`: auxiliares de corrida com temporização e estados de polling reutilizáveis de `AsyncStream` e `AsyncSink`.
- `src/rt.rs`: módulo privado sob o recurso `rt`, fornece `TrimSpare` e gancho de reutilização de blocos ociosos; apenas `TrimSpare` é exportado pela raiz do crate.
- `src/ui_wake.rs`: `ChanUiGate`, um portão de despertar unilateral da UI sob a feature `rt`, que reutiliza o `SleepGate` de [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: módulo de contagem de seletor local de thread sob a feature `spin-stats` (`Stats`, `take` e `record_*`).
- `examples/basic.rs`: demonstração completa de roteamento bloqueante e conversão de bloqueante para assíncrono.
- `examples/typed_select.rs`: demonstração de roteamento bloqueante com `TypedSelect` para canais do mesmo tipo.
- `examples/mem_audit.rs`: contabiliza a memória residente de canais ociosos, reportando eventos de alocação em três categorias: após construção, após envio único e após drenagem.

## Uso e interfaces

O exemplo completo a seguir corresponde a `examples/basic.rs`:

```rust
//! Demonstração de hio_chan com mistura de bloqueante e assíncrono, roteamento com Select e timeouts de rt.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. MPSC bloqueante com Select multicanal entre threads do sistema operacional.
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. Produtor bloqueante -> receptor assíncrono hio_exec, com timeout da rodadura de 4 KB.
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

A demonstração exibe duas linhas: `blocking select received: ["alpha", "beta"]` (a ordem depende da sequência dos dois threads de produtor) e `hybrid async value: 42`. O segundo segmento requer o recurso `rt` habilitado.

### Construtores

`hio_chan::spsc`, `mpsc` e `mpmc` exportam individualmente as seguintes funções:

- `bounded_block(cap)`: anel limitado, com remetente bloqueante e receptor bloqueante.
- `bounded_async(cap)`: anel limitado, com remetente assíncrono e receptor assíncrono.
- `bounded_block_async(cap)`: anel limitado, com remetente bloqueante e receptor assíncrono.
- `bounded_async_block(cap)`: anel limitado, com remetente assíncrono e receptor bloqueante.
- `one_block()`, `one_async()`: fila de passagem com capacidade 1.
- `unbounded_block()`, `unbounded_async()`: fila segmentada ilimitada.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: variante FIFO global da fila segmentada ilimitada (`SegFifo`), que garante a ordem de recepção por número de bilhete para todos os produtores, mesmo após mover uma handle entre threads, ao custo de múltiplos produtores compartilharem uma linha de bilhete. Disponível em `mpmc` e `mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: canais na mesma thread de `spsc` e `mpsc`, retornando `LocalTx` e `LocalRx`.
- `mpsc` e `mpmc` possuem ainda `null_block()`, `null_async()`: canal de broadcast de fechamento, retornando `CloseHandle` e o receptor.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` e `new::<F, S, R>()`: constroem pontos de extremidade a partir de `Flavor` personalizado; `build_sc` impõe o protocolo de despertar em ambas as extremidades.

Os construtores retornam aliases de pares de extremidades: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` e `AsyncBlockPair<F>`; `spsc` e `mpsc` possuem também `LocalPair<F>` da mesma thread.

O `Seg` de `mpsc::unbounded_block()`, `mpsc::unbounded_async()` e `mpsc::unbounded_local_async()` é uma fila ilimitada por pistas separadas por thread de produtor: o envio dentro da mesma thread de produtor é estritamente FIFO, mas não há garantia de ordem entre produtores diferentes. A separação em pistas é baseada em thread, não na handle de envio; portanto, ao mover uma handle `MTx` ou `MAsyncTx` para outra thread, as mensagens anteriores daquela handle podem ser recebidas depois das mensagens enviadas pela nova thread. Para manter a ordem de uma única handle após mover entre threads, fixe a handle em uma thread para envio, ou sincronize o envio manualmente.

Quando a ordem global é necessária, use `mpsc::unbounded_block_fifo()` ou `mpsc::unbounded_async_fifo()` (`SegFifo`): este mantém uma única cadeia de bilhetes, o receptor vê as mensagens de todos os produtores na ordem de envio, e a movimentação de handles entre threads não desordena; o custo é que múltiplos produtores disputam a mesma linha de cache de bilhete a cada mensagem, e a throughput diminui com o número de produtores. Priorizando throughput e dependendo apenas da ordem dentro de uma thread, use o `Seg` padrão.

O `Seg` de `mpmc::unbounded_block()` e `mpmc::unbounded_async()` também é por pistas separadas por thread de produtor: 16 pistas independentes `MpmcSeg` cada uma lida com múltiplos produtores e consumidores, e os consumidores varrem as pistas em rotação. FIFO dentro da mesma thread de produtor, sem ordem entre produtores diferentes; o efeito de mover handles entre threads é o mesmo que em `mpsc`. Para ordem de handle única entre threads ou ordem global por bilhete, use `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), que retorna a uma única cadeia `tail`/`head`, ao custo de todas as threads disputarem a mesma linha de bilhete.

As 16 pistas dos dois `Seg` padrão são instaladas sob demanda, cada uma cacheando apenas 1/2 blocos de reserva; um canal vazio ocupa cerca de 1,2 KB (MPSC) e 0,9 KB (MPMC), enquanto `SegFifo` de pista única ocupa cerca de 2,0 KB e 1,4 KB (carga `u64`). Pistas não usadas não alocam blocos de mensagem; a pista de produtor só instala a casca e aloca o primeiro bloco no primeiro envio (com `u64`, a casca é de 512 bytes, o bloco de 2072/1024 bytes); o consumidor varre pelo bitmap `used`, e um único produtor em pista de número alto só é sondado uma vez. Com muitos canais e poucas threads de envio, prefira `Ring` ou `SegFifo`.

### Endpoints bloqueantes

`Tx` e `MTx` oferecem `try_send`, `send`, `send_timeout`, `send_batch` e `send_batch_vec`; `Rx` e `MRx` oferecem `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

Ambas as extremidades oferecem consultas de estado `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`, e `into_async` converte para endpoint assíncrono. `downgrade` de `MTx` e `MRx` retorna `WeakTx` e `WeakRx`; handles fracas não estendem a vida do canal.

### Endpoints assíncronos

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` oferecem `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, bem como `send_with_timer`, `recv_with_timer`. Com `rt` habilitado, há ainda `send_timeout`, `recv_timeout`, `bind_ui_wake` e `register_reclaim`. `downgrade` em `MAsyncTx` e `MAsyncRx` produz `WeakAsyncTx` e `WeakAsyncRx`; alças fracas não estendem a vida útil do canal.

`AsyncTx` e `AsyncRx` usam um registro de slot de espera único; `send`, `recv` e suas variantes temporizadas tomam emprestado exclusivamente `&mut self`, de modo que um mesmo endpoint só pode ter um future pendente. `MAsyncTx` e `MAsyncRx` usam um registro de múltiplos esperadores, ainda com `&self`, permitindo esperas concorrentes.

`AsyncStream` e `AsyncSink` tomam emprestado exclusivamente `AsyncRx` e `AsyncTx`, respectivamente, no momento da construção (`new(&mut rx)` e `new(&mut tx)`), preservando o estado do future entre sondagens para que o loop `select` possa sondar repetidamente a recepção e o envio.

### Canais na mesma thread

Quando ambas as extremidades são usadas na mesma thread, as cercas do protocolo de despertar são apenas custo. Construtores como `spsc::bounded_local_async` e `mpsc::bounded_local_async` retornam `LocalTx` e `LocalRx`, cujo `PhantomData<Rc<()>>` faz com que o endpoint e os futures gerados por `send` e `recv` sejam `!Send`; o compilador rejeita movimentação entre threads e o núcleo, em consequência, pula `sc_fence`, `light_barrier` e a cerca da borda de park.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Na mesma thread, envio e recepção podem ser não bloqueantes diretamente; alternando, nunca suspende.
tx.try_send(1).expect("há espaço");
assert_eq!(rx.try_recv().expect("já enfileirado"), 1);

// Quando o anel está cheio, o future de send registra um despertar e espera que a extremidade oposta na mesma thread faça o dequeue.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` oferece `try_send`, `send`, `try_send_batch` e consultas de estado; `LocalRx` oferece `try_recv`, `recv`, `try_recv_batch` e consultas de estado. O `LocalTx` de `mpsc` pode ser `clone` dentro da mesma thread; o de `spsc` não é clonável.

Endpoints na mesma thread não oferecem envio/recepção bloqueante, `into_blocking`, handles fracas, registro em `Select` nem `register_reclaim`: essas interfaces transfeririam o núcleo para outra thread ou introduziriam uma fronteira entre threads, o que conflita com a premissa de sem cercas.

### Protocolo de despertar

Endpoints entre threads possuem duas rotas de fechamento de arestas de Dekker; na construção, uma delas é escolhida com base na plataforma e na capacidade (`shared::async_sc` / `shared::async_sc_bounded`; endpoints bloqueantes e assíncronos seguem a mesma regra, apenas a construção mista fixa o endpoint bloqueante como a extremidade assimétrica):

- Assimétrico: no caminho quente, o produtor executa apenas `light_barrier`; quando o Linux registrou `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (ou no Windows), isso equivale a `compiler_fence`, ou seja, zero cercas de hardware por mensagem; o lado do park paga um único `heavy_barrier` de nível de processo (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- SC simétrico: as duas extremidades executam cada uma um `fence(SeqCst)` entre publicação e sondagem, cerca de 7,5 ns por mensagem, mas o park não exige atualização de nível de processo.

Esquemas assimétricos economizam duas barreiras por mensagem; o custo só aparece no momento em que realmente estaciona. Com taxa de estacionamento baixa, é mais rápido (cenários de throughput, −25% a −44%), mas com estacionamento denso, perde por 1,5–1,6× (forma ping-pong com capacidade 1). Portanto, o padrão para endpoints delimitados é: `cap <= ASYNC_SC_MAX_BOUND` (256) segue SC; `cap > 256` e endpoints ilimitados seguem o protocolo assimétrico padrão da plataforma; `Multiplex` escolhe o lado conforme a capacidade de cada fluxo. Cenários `chan/rt_*_park` trazem uma linha de contraste `_asym`, cenários `chan/rt_*_b100` trazem uma linha de contraste `_sc`, e `./tool/benchGuard.js` usa a mediana dessas razões para vigiar as duas pontas dessa regra.

### Roteamento

`Select::new(mode)` cria um seletor; `add` retorna `Result<usize, SelectError>`, trazendo o número do slot em caso de sucesso. `remove` cancela o registro, e `active_cnt` contabiliza os canais registrados. Um mesmo endpoint de recepção ocupa no máximo um slot no seletor; endpoints de recepção de espera única (SPSC/MPSC) só podem estar vinculados a um seletor por vez. A violação de qualquer uma dessas restrições retorna `SelectError::AlreadySelected`, mantendo a vinculação anterior. Endpoints de recepção de múltiplos esperadores (MPMC) podem ser compartilhados por vários seletores. O seletor registra no máximo `sel_state::SLOT_CAP` slots; se esse limite for ultrapassado, `add` retorna `SelectError::Full`. Um `add` recusado não altera o bitmap de prontidão, e o custo do registro é independente do número de canais já registrados.

Espera bloqueante usa `try_select`, `select`, `select_timeout`; espera assíncrona usa `select_async`, `select_with_timer`, e `select_timeout_async` sob `rt` reutiliza a rodadura de temporização. `Rr`, `Rand`, `Bias` de `SelectMode` determinam a ordem de varredura quando múltiplos canais ficam prontos simultaneamente.

`SelectToken::slot_idx` lê o número do slot; `recv` retira a mensagem do receptor correspondente; se o token for destruído sem consumo, libera o slot pré-reservado.

`state` retorna o `sel_state::SelState` compartilhado entre o seletor e os canais; outras threads podem usá-lo para observar o estado de espera (`is_waiting_sc`), uma vez que o próprio seletor não é compartilhado entre threads.

Quando vários receptores têm o mesmo tipo, é possível usar `TypedSelect`: ele fixa o tipo do receptor na assinatura e, em tempo de execução, é um `Select` que usa `SelectMode::Rr`; slot, bitmap, varredura de tipos idênticos e protocolo de wake-up são idênticos; o parâmetro de tipo apenas rejeita, em tempo de compilação, receptores de tipos diferentes. A interface é a mesma de `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer` e, com `rt`, também `select_timeout_async`. `TypedToken::slot_idx` informa o slot; `recv(&R)` retira a mensagem.

A demonstração a seguir corresponde a `examples/typed_select.rs`:

```rust
//! Demonstra o uso de `TypedSelect` com tipo fixo em canais da mesma categoria.

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` cria um multiplexador de múltiplos fluxos isomórficos; `bounded_tx` e `bounded_tx_with_weight` conectam o remetente e retornam `MTx`. Drenagem bloqueante usa `try_recv`, `recv`, `recv_timeout`; drenagem assíncrona usa `recv_async`, `recv_with_timer`, e `recv_timeout_async` sob `rt` reutiliza a rodadura de temporização. Cada canal drene no máximo `weight` mensagens por rodada; `DEFAULT_WEIGHT` é 128.

### Canais descartáveis

`oneshot::channel()` retorna `(OneshotTx, OneshotRx)`. O remetente só pode chamar `send(self, val)` uma vez; o receptor lê de forma bloqueante com `try_recv`, `recv` e `recv_timeout`, ou pode ser usado diretamente como `Future` ou aguardar assincronamente com `recv_with_timer`; com `rt` ativado, também ficam disponíveis `recv_timeout_async` e `bind_ui_wake`.

`OneshotPool::new(cap)` mantém em cache no máximo `cap` núcleos; `channel()` pega um e devolve ao concluir, e solicitações subsequentes reutilizam preferencialmente o núcleo em cache.

### Broadcast de fechamento

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` retornam `CloseHandle` e o receptor.

`CloseHandle` pode ser clonado; `tx_cnt` retorna o número de handles restantes, e `close` consome explicitamente o handle atual. O método `is_closed` do handle de envio indica se todos os endpoints de recepção já foram encerrados. Quando o último handle é liberado, o `recv` do endpoint de recepção retorna um erro de fechamento.

### Grupos de espera

`WaitGroup::new`, `with_data` e `with_threshold` criam grupos de espera; `guard` gera um `WaitGuard` que decrementa a contagem na destruição; `set_threshold` ajusta dinamicamente o limiar de wake-up; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` e `wait_async` permitem consultar e aguardar; com `rt` ativado, há também `bind_ui_wake`.

`InlineWaitGroup` define o limiar por genérico de constante; oferece `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` e pode ser embutido diretamente em structs.

### Medição de memória

`examples/mem_audit.rs` instala um alocador contador e imprime para cada tipo de canal três eventos precisos de alocação em heap: após construção, após envio de uma mensagem e blocos de reserva ainda retidos após a drenagem.

```sh
cargo run -p hio_chan --example mem_audit
```

A parte inline é impressa separadamente via `size_of`. Anéis limitados e blocos de mensagem são predominantemente heap; handles e arrays de pistas são predominantemente inline.

### Operações e erros unificados

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` permitem que código genérico trate endpoints da mesma categoria de forma unificada.

Erros são diferenciados por operação: `TrySendErr` tem `Full`, `Closed`; `SendErr` indica que todos os receptores foram fechados; `SendTimeoutErr` tem `Timeout`, `Closed`; `TryRecvErr` tem `Empty`, `Closed`; `RecvErr` indica que todos os remetentes foram fechados; `RecvTimeoutErr` tem `Timeout`, `Closed`. Erros de falha de envio permitem recuperar a mensagem via `into_inner`.

## Detalhes da Avaliação de Desempenho

${ ./bench/detail.md }
