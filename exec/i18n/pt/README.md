# hio_exec

O núcleo de agendamento mononúcleo do hio. Uma thread do sistema operacional detém exclusivamente um núcleo de execução; tarefas, filas de prontidão, rodas de temporização e pools de bloqueio pertencem a essa thread. O caminho quente do agendamento não usa locks nem emite instruções atômicas.

Oferece três coisas às camadas superiores: criar e despertar tarefas, despertar tarefas por prazo de expiração e delegar chamadas bloqueantes a threads fora do núcleo. Os eventos de conclusão são enviados pelo driver da parte chamadora, de modo que o mesmo núcleo pode rodar sobre drivers reais de plataforma ou sobre um backend de teste determinístico em memória pura.

## Avaliação de desempenho

${ ./bench.md }

## Características principais

- Contagem de referências com viés: o cabeçalho de tarefa de 56 bytes usa contagem simples na thread proprietária; apenas os despertadores clonados entre núcleos recorrem à contagem remota. Despertações locais, clonagens e liberações são leituras e gravações normais.
- Slots de tarefa paginados: cinco classes de tamanho de 128 a 2048 bytes, alinhadas a 16 bytes, fatiadas de páginas de 16 KiB; cada núcleo mantém um cache de blocos livres. Os caminhos quentes de derivação e conclusão não emitem instruções atômicas, e os endereços não mudam durante a vida útil da tarefa. Quando todos os blocos de uma página são devolvidos, a página é devolvida diretamente ao alocador global; classes de tamanho não usadas por um tique de 1 Hz consecutivo também empurram os blocos em cache de volta à página, de modo que núcleos ociosos não retêm memória por tempo prolongado. Futures com requisitos de alinhamento superiores a 16 bytes recuam para alocação independente na heap.
- Acordamento raiz com zero atômicas: o despertador do futuro raiz `block_on` coloca a contagem de referência e o bit de acordamento em unidades comuns da thread proprietária; acordamento local, clonagem e liberação não emitem instruções atômicas. Somente despertadores clonados para outras threads são promovidos a referências fortes e notificam o laço por meio de campos atômicos. O acordamento entre núcleos é emitido por um slot de gancho sem lock, sem mais locks a cada acordamento; ao receber o sinal de encerramento, primeiro aguarda a saída dos sinais entre núcleos em trânsito, em seguida converte as referências locais restantes em contagem de referência forte, e despertadores tardios são recuperados pela última thread que os libera.
- Laço de entrada única: o executor faz apenas uma entrada de contexto por rodada; ingressos de acordamento, avanço temporal e condução de tarefas reutilizam o mesmo estado de entrada. Rodadas sem temporizadores amostram o relógio de forma preguiçosa a cada 64 rodadas para reutilização; loops ociosos ou puramente locais não chamam mais o relógio a cada rodada.
- Espinhamento adaptativo dirigido por acordamento remoto: o orçamento de estadia só é resetado para `SHORT_SPIN_CNT` quando ingressos realmente retornaram entre núcleos ou o futuro raiz observou um acordamento remoto; a cada espinhamento sem trabalho, o valor é reduzido pela metade. Loops de I/O puramente mononúcleo, portanto, têm zero espinhamento antes da espera no kernel, e ainda assim capturam o próximo acordamento imediatamente subsequente em rajadas de produtores remotos.
- Tarefas não retêm referências: tarefas derivadas pelo contexto do núcleo registram apenas o identificador do contexto, o ponteiro da caixa de entrada e a geração; cada operação de criação e liberação economiza uma contagem de referência; ingressos entre núcleos caem diretamente naquela caixa de entrada, sem mais varredura do registro global. Caixas de entrada são reutilizadas por geração; ingressos expirados são devolvidos ao remetente, de modo que despertadores tardios não escrevem em novos contextos.
- Fila de prontidão sem alocação: um anel fixo de 2 KB permanece na cache de nível 1, acrescido de um slot de último desperto e uma lista de transbordo intrusiva que reutiliza campos do cabeçalho da tarefa; quando o pico passa, a fila retorna à sua ocupação fixa.
- Temporização de tempo constante: a roda de tempo de quatro níveis com 64 slots em bitmap ocupa 4 KB no total; o próximo prazo é calculado em uma única passada por rotação do bitmap e contagem de zeros no final, pulando todos os slots vazios; há ainda um `TimerSlot` independente, que pode ser recarregado e cancelado no local. `with_tick_ns` permite alterar a escala para 250 µs ou 500 µs, sem alterar o layout de quatro níveis com 64 slots nem a ocupação de 4 KB; a duração representável por uma volta completa da roda diminui conforme a escala. Prazos subescala seguem o caminho rápido de nanossegundos exatos: enquanto não expirarem, a lista encadeada permanece intacta; em cascata entre níveis, toda a lista de expirações é redistribuída em lote, mantendo a ordem FIFO dentro do mesmo slot. O cancelamento em lote recalcula apenas uma vez após remover o valor mínimo atual, evitando varreduras repetidas item a item.
- Relógio de parede preguiçoso e ganchos pós-despertar: `now_ns` / `now_ms` leem o relógio monotônico em cache do executor por rodada; `wall_clock_us` / `wall_clock_ms` usam calibração preguiçosa para evitar chamadas de sistema `clock_gettime` de alta frequência; `register_wake_hook` permite que pools de conexões ou máquinas de estado registrem callbacks de baixo custo por geração, a serem executados após o retorno do kernel ao despertar.
- Agendamento por grupos ponderados: os grupos auxiliares de agendamento são selecionados pelo menor tempo de execução virtual escalonado; a conversão de cotas passa a usar inversos fixos pré-calculados, de modo que a cobrança se resolve com uma multiplicação-acumulação e um deslocamento à direita, sem divisão inteira. A cada sondagem a cobrança é baseada no delta do relógio de parede, com um teto de uma fatia cooperativa por cobrança; o tempo em que a thread do núcleo é preempcionada pelo sistema operacional não é debitado ao grupo preempcionado. O bloqueio real dentro de uma sondagem também contabiliza apenas uma fatia, pois já monopoliza o núcleo inteiro — a tarefa bloqueada deveria ter sido entregue ao pool de bloqueio. Núcleos que nunca utilizam grupos auxiliares pulam completamente a reinicialização em ocioso.
- Recuperação de memória ociosa: o gancho de recuperação de 1 Hz avança com o laço; tabelas de slots, pools de buffers ou drivers podem usá-lo para devolver memória física ociosa, sem necessidade de tarefa de temporização dedicada; ganchos são armazenados em uma tabela de slots densa com gerações, e descadastro e verificação de atividade têm tempo constante; o instantâneo do tique reutiliza o mesmo buffer, sem alocação durante a execução estável; as classes de tamanho ociosas da tabela de slots de tarefas também se conectam a esse tique, e o tempo da próxima recuperação só é incluído no limite de estadia quando efetivamente há blocos em cache.
- Pool de bloqueio com inicialização preguiçosa: a primeira tarefa de bloqueio cria as threads de trabalho; após o tempo limite de ociosidade, as threads encerram por conta própria; núcleos que não usam a capacidade de bloqueio não deixam threads residuais; resultados são devolvidos por um canal de valor único sem lock; o lado que espera faz polling sem lock; cancelamento e encerramento do pool se resolvem em erros explícitos.
- Encerramento ordenado: o executor primeiro fecha o despertador raiz, depois cancela tarefas ativas, esvazia a roda de tempo, junta as threads de trabalho e, por último, libera o driver; despertações tardias apenas atingirão o sinal já fechado.
- Trilha dupla `no_std` + `alloc`: o recurso padrão `std` fornece relógio do sistema, pool de threads de bloqueio e conversão de erros da biblioteca padrão; com os recursos padrão desativados, o núcleo de agendamento, a roda de temporização e a caixa de entrada de ingressos compilam completamente; o estado local passa a ser sustentado por uma interface unificada de slots; plataformas bare-metal podem usar `register_bare_tls_hook` para registrar um callback de "identificador do núcleo atual + ponteiro de slot por núcleo"; quando não registrado, recorre ao slot estático embutido do núcleo 0.

## Estrutura de arquivos

- `src/lib.rs`: visão geral do pacote e exportação das interfaces públicas.
- `src/task/`: cabeçalhos de tarefa, contagem de referências com bias, máquinas de estado e handles brutos de tarefa.
- `src/slab.rs`: caches de slots de tarefa por classe de tamanho e núcleo, fragmentação em blocos de 16 KiB e reciclagem ao nível da página.
- `src/tls.rs`: slots unificados para estado local do núcleo, dados locais da thread hospedeira e callbacks de slots em modo nu.
- `src/cold_mutex.rs`: exclusão mútua para caminhos frios: `Mutex` do hospedeiro ou spinlock de um byte em modo nu.
- `src/portable.rs`: convergência em pânico, terminação por overflow de contagem de referências e recuo por yield.
- `src/waker.rs`: tabela de despertar de dois caminhos, wakers emprestados e caixas de entrada de tickets entre núcleos.
- `src/queue/`: anel de prontos, lista encadeada de overflow, orçamento cooperativo e contexto do núcleo.
- `src/sched/`: Preemptão cooperativa por fatias de tempo e filas de justiça ponderada (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: Roda de tempo, primitivas de sono e timeout, temporização periódica, `TimerSlot` recarregável no local, gancho de recuperação de 1 Hz (`ReclaimSlot`) e gancho pós-despertar.
- `src/blocking.rs`: pool de threads bloqueantes criado sob demanda e encerrado em ocioso (somente `std`).
- `src/blocking_job.rs`: Unidade de apagamento de tipo para tarefas bloqueantes, slot de valor único para resultados e `BlockingHandle` (apenas `std`).
- `src/stack.rs`: Cálculo do limite inferior da pilha de threads de trabalho (`worker_stack_byte`, apenas `std`).
- `src/exec/`: ciclo do executor, relógio do sistema e sequência de desligamento.
- `src/step.rs`: Ponte de execução não bloqueante em passos para o loop de eventos do host (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: `CoreState` com portão de borda para sono nuclear de três estados e `TaskWakeRef`, manipulador de despertar direto sem operações atômicas.
- `src/ui_wake.rs`: Ponte `UiWakeBridge` para despertar da UI do host, com fusão de bordas entre threads.
- `src/join.rs`: handles de junção de tarefas e extensão de resultados.
- `src/comb.rs`: `join`, `try_join`, `select` e `Either` sem alocação.
- `src/error.rs`: motivos de falha das tarefas.
- `examples/exec_loop.rs`: demonstração completa: criação de tarefas derivadas, yield, temporização, bloqueio e limpeza no desligamento.

## Uso e interface

```rust
//! Conduz um `Executor` em um backend mock determinístico: derivar tarefas,
//! ceder cooperativamente, aguardar sleep, interval e timeout, descarregar um
//! closure de bloqueio, montar um gancho de recuperação de 1 Hz e demonstrar, na destruição do executor,
//! a tarefa em segundo plano sendo cancelada.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Conta o número de tiques de recuperação recebidos.
struct TickHook {
  /// Número de tiques recebidos.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Define uma flag quando o futuro que o detém é descartado.
struct DropProbe {
  /// Flag compartilhada com a thread principal.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Valor coletado para demonstração.
struct Summary {
  /// Saída da tarefa derivada, lida via `JoinResultExt`.
  joined: u32,
  /// Saída de tarefa derivada por uma entrada livre.
  nested: u32,
  /// Saída da closure de bloqueio descarregada.
  offloaded: u32,
  /// Número de tiques de recuperação recebidos durante o sono do futuro raiz.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // A tarefa derivada cede três vezes antes de produzir o valor.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // A entrada livre aponta para o contexto em que a thread atual entrou.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // A closure de bloqueio executa fora do núcleo e retorna o resultado pelo laço.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Um tique por período, fornecido pela mesma roda de temporização de 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // O sleep interno excede o prazo, portanto a corrida expira primeiro.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A tarefa cancelada relata cancelamento em vez do valor de retorno.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Após o relógio simulado ultrapassar um intervalo, o gancho de 1 Hz é disparado.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A tarefa em segundo plano estaciona aqui; descartar o executor a cancela.
    // O probe é capturado pelo futuro, de modo que uma tarefa não polida ainda assim o descarta.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

Para a demonstração completa, consulte `examples/exec_loop.rs`, executada em um backend de teste determinístico.

## Interface

### Executor

`Executor<D, C = SystemClock>` vincula-se por padrão ao relógio do sistema em `std`, combinando um contexto de núcleo com um driver; em bare-metal (`not(feature = "std")`), sem relógio do sistema, `Executor<D, C>` deve receber explicitamente o tipo de relógio. Uma única implementação genérica suporta ambos os builds, com a sequência de loop e desligamento escrita apenas uma vez.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: Constroem, respectivamente, com o relógio do sistema (padrão ou com intervalo de tick especificado), com o próprio relógio do driver ou com qualquer relógio; `new` e `with_tick_ns` estão disponíveis apenas em `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: Recuperam o driver, o contexto do núcleo, o manipulador de despertar do loop, entram no contexto ou obtêm o portão de borda de sono `CoreState` desse núcleo.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: Criam tarefas no grupo padrão ou em um `SchedGroup` especificado, e definem ou leem a cota do grupo de agendamento.
- `spawn_blocking`, `set_blocking_cfg`: Enfileiram closures bloqueantes e definem sua configuração antes da criação do pool; ambos existem apenas em `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: Instalam ou leem o orçamento de polling; `PollBudget` divide-se em orçamento para tarefas cooperativas e para polling ocupado em modo de usuário; `from_mode` mapeia `PollMode::BusyPoll` para uma janela de spin que não excede `MAX_BUSY_POLL_US` (50 µs), mantendo o orçamento de interrupção para demais estratégias de espera; `set_backoff_from_profile` grava a profundidade de spin e de yield do perfil de hardware na configuração global de recuo.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: Adicionam ou removem ganchos de recuperação de 1 Hz ou callbacks de despertar acionados após o retorno de esperas bloqueantes.
- `set_ui_wake`, `clear_ui_wake`: Instalam ou desinstalam a `UiWakeBridge`, fundindo despertares remotos para acionar o loop de eventos da UI do host e recarregando automaticamente o latch de borda no início de cada `poll_step`.
- `block_on`: conduz o futuro raiz. A cada rodada, primeiro limpa ingressos entre núcleos, avança a roda de temporização e o tique de recuperação, e executa uma rodada do orçamento cooperativo; o caminho rápido mononúcleo avança diretamente para a próxima rodada enquanto a fila local, ingressos pendentes ou acordamento raiz ainda têm trabalho; somente quando os três estão vazios espera. Sem temporizadores e com `has_dirty_reclaim()` do driver falso, `None` é passado para bloqueio infinito; caso contrário, espera limitada pelo prazo mais próximo. O julgamento de fila local vazia lê apenas a contagem de comprimento, sem varrer o anel de prontidão. Rodadas em que a roda de temporização não tem prazos, não tem ganchos de recuperação e o driver não está sujo pulam a leitura do relógio; a leitura permanece no ponto do último avanço; prazos relativos e tiques periódicos montados posteriormente primeiro atualizam essa leitura com o relógio e depois a resolvem em tempo absoluto. Reentrar dentro de um futuro conduzido por si mesmo resulta em erro direto.
- `poll_step`: Avança uma rodada local de forma não bloqueante, utilizando estritamente `Duration::ZERO` para a colheita de I/O sem bloquear a thread chamadora; retorna `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` para que o loop de eventos da UI do host agende a próxima execução.
- Implementa `Clock` e `LocalSpawn`; a destruição encerra sinais, cancela tarefas, junta as threads de trabalho e libera o driver em ordem fixa.

`SystemClock` usa `Instant` como origem; as leituras são nanossegundos monótonos, excluindo tempo de hibernação do sistema; disponível apenas sob `std`. Em bare-metal, o chamador fornece seu próprio `Clock` via `with_clock`.

### Contexto de núcleo e tarefas

`CoreContext` mantém a fila de prontidão, a tabela de tarefas ativas, a roda de tempo, a caixa de entrada de bilhetes entre núcleos e o pool de bloqueio.

- `new`, `with_now_ns`: criam a partir de zero ou a partir de uma leitura fornecida.
- `enter`: Entra no contexto até a destruição do `CoreGuard`; `spawn` e `spawn_in` criam tarefas no grupo padrão ou em um grupo especificado; `set_group_share` e `group_share` leem e escrevem a cota do grupo.
- `drive_budget`, `drive_until_idle`, `drain_remote`: executam um ciclo de orçamento de cooperação, rodam até a ociosidade, ou processam apenas bilhetes remotos.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: Avançam e consultam a linha do tempo; `next_deadline_ns` lê o cache atualizado a cada montagem, remoção e avanço, sem tomar emprestada a roda de tempo na consulta.
- `next_slab_reclaim_ns`: Próximo tick de 1 Hz para recuperação de slots de tarefas ociosos, retornado apenas quando há blocos em cache; se a leitura já atingiu `u64::MAX` e um novo tick causaria estouro, retorna `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` existem apenas em `std`.

A fila de prontos é acionada por `CoreContext::drive_budget` e `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` e `clear` são detalhes de layout internos ao crate. `drive_budget` retorna `DriveStat { polled, has_more }`. `COOP_BUDGET` é o orçamento cooperativo público; a capacidade do anel, o limite de retiradas LIFO consecutivas e as formas fixas são constantes de layout internas ao crate, sem nomes expostos externamente.

- Pontos de entrada livres: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` destinam-se a despachar tarefas e consultar ou ajustar o peso do grupo no contexto atualmente acessado.
- Ceder e preemptar colaborativamente: `yield_now` retorna `YieldNow` para ceder uma vez e entregar a reordenação ao lado FIFO; `maybe_yield` retorna `MaybeYield`, cedendo apenas quando o quantum de tempo se esgota; `need_preempt`, `preempt_slice_ns` e `set_preempt_slice_ns` leem e configuram o quantum de tempo colaborativo de cada núcleo (padrão `DEFAULT_PREEMPT_SLICE_NS`).
- Grupos de agendamento ponderados: `SchedGroup` (incluindo `DEFAULT`, `from_raw`, `as_u8` e `index`) identifica o número do grupo, com limite máximo `MAX_SCHED_GROUP` e peso padrão `DEFAULT_SHARE`.
- Combinadores sem alocação: `join`, `try_join`, `select` e `Either` realizam sondagem concorrente ou corrida com número fixo de operandos na pilha do chamador.
- Handles de tarefa: `RawTask` fornece agendamento, cancelamento, despertar e conexão no nível da tarefa; `TaskSched` é o contrato de agendamento associado à tarefa; `TaskHdr` é um cabeçalho de tarefa fixo de 56 bytes; `current_owner_id` retorna o identificador do proprietário da thread atual.

Tarefas de junção que esperam `JoinHandle<T>` são enfileiradas na extremidade FIFO pela notificação de conclusão em vez do slot de acordamento mais recente: tarefas do mesmo nível que acabaram de completar geralmente terminam na mesma rodada; executar a parte que junta primeiro apenas a faria bloquear novamente. `JoinHandle<T>` implementa `Future<Output = ExecResult<T>>`; sob `std` esse alias é `io::Result<T>`; em bare-metal é `hio_trait::IoResult<T>` independente de alocação; fornece `is_finished`, `cancel`, `detach` e `abort`. `JoinResultExt` fornece no resultado `exec_error`, `is_cancelled`, `is_panicked` e `unwrap_or_cancel`, permitindo tratamento diferenciado de cancelamento e pânico.

### Cronometragem

`TimerWheel` é uma roda de tempo de quatro níveis baseada em bitmap. `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` e `next_deadline_ns` cobrem montagem, desativação, avanço e consulta; `SLOT_CNT` e `WHEEL_SPAN` são constantes de layout internas ao crate, `NS_PER_TICK` é a escala padrão pública e `NS_PER_TICK_NZ` é sua forma `NonZeroU64` para uso por construtores de escala; `tick_ns` e `span_ns` informam a escala de execução e a maior duração representável. `WHEEL_SPAN` é sempre contado em unidades de escala (2²⁴ ticks), de modo que `span_ns = WHEEL_SPAN × tick_ns`: com a escala padrão de 1 ms, cerca de 4,7 h; a 250 µs, cerca de 70 min; a 125 µs, cerca de 35 min.

`sleep` e `sleep_until` retornam `Sleep` com `TimerNode` incorporado, sem alocação de memória; o nó é inicializado no local na primeira sondagem, de modo que o future interno já está pronto. `Timeout`, que nunca é sondado, apenas grava a descrição do prazo sem construir um nó; `node` retorna `None` antes da primeira sondagem. `timeout` e `timeout_at` retornam `Timeout<F>`, reportando o tempo decorrido como `Elapsed`; `interval` retorna `Interval`, e `tick` avança por período, pulando os ticks acumulados. `Deadline` aceita um `Instant` (apenas `std`) ou uma leitura em nanossegundos. `TimerSlot` é um slot de temporizador reutilizável que pode ser repetidamente `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` e `poll_elapsed` no local; recarregá-lo para o mesmo prazo resulta em uma operação nula.

`now_ns`, `now_ms`, `try_now_ns` e `try_now_ms` leem o relógio monotônico no momento da entrada no contexto; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` e `try_set_wall_clock_us` (apenas `std`) leem e escrevem o relógio de parede Unix calibrado de forma preguiçosa.

`register_reclaim`, `try_register_reclaim` e `unregister_reclaim` gerenciam o hook de recuperação de 1 Hz no contexto de entrada, com período `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` reporta o número de nós acionados e de hooks executados em uma única progressão. `ReclaimId` registra o contexto proprietário e a chave do slot com geração, sendo `!Send`; `ReclaimSlot` gerencia de forma idempotente o registro e a desregistro no destrutor dentro da estrutura hospedeira por meio de RAII. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` e `WakeHookId` gerenciam callbacks de baixo custo executados imediatamente após o retorno de um bloqueio no kernel.

`WeakReclaim<T>` rebaixa `Rc<T>` para referência fraca antes de registrar; o batimento de reclusão não estende a vida útil do proprietário: cada batimento tenta apenas uma atualização, quando o proprietário já foi liberado torna-se uma operação nula, `is_alive` e `has_reclaim` retornam `false`, e o loop ocioso permanece estacionado indefinidamente com base nisso. `new` envolve o proprietário, `is_alive` verifica a atividade diretamente.

Após o relógio avançar para `u64::MAX`, não há próximo tick: a consulta do prazo de recuperação retorna `None`, e os gatilhos também são tratados como sem prazo; o loop não entra em rotação vazia com prazo zero, e os hooks não são executados repetidamente a cada ciclo.

### Pool de bloqueio

O pool de bloqueio como um todo reside sob o recurso `std`. `BlockingPool` cria a primeira thread de trabalho apenas no primeiro `spawn`; threads ociosas por mais de `idle_timeout` encerram por conta própria.

- `new(cfg)`, `with_wake(cfg, wake)`: cria o pool conforme a configuração; o último adiciona uma fonte de despertar do loop.
- `spawn`: submete o closure e retorna `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observam contagens ou encerram o pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: o limite padrão é `DEFAULT_MAX_THREAD` e o tempo de inatividade padrão é `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` é um hook executado uma vez por cada thread de trabalho antes da primeira tarefa, sem operação por padrão; a plataforma pode usá-lo para definir a vinculação a núcleos de eficiência energética ou QoS em segundo plano.
- `BlockingHandle` implementa `Future<Output = io::Result<R>>`, oferecendo `is_finished`, `cancel` e `abort`; descartar o handle cancela a tarefa.
- `spawn_blocking`, `try_spawn_blocking` e `worker_stack_byte`: enviam um closure para o contexto de entrada atual ou calculam a base da pilha da thread de trabalho (mínimo de 8 MiB, em resposta a `RUST_MIN_STACK`).

### Despertação entre núcleos e erros

- `WakeDrainQueue` e `WakeReturn`: `WakeDrainQueue` é uma caixa de entrada de tickets do lado da thread proprietária; `set_remote_wake` instala uma fonte de despertar em loop; `WakeReturn` é o handle de produtor entregue à thread remota. Os tickets entre núcleos vão diretamente para o ponteiro da caixa de entrada registrado na tarefa, sem passar por nenhum registro nem adquirir bloqueios; a caixa de entrada é reutilizada por geração, e tickets com geração incompatível são devolvidos ao remetente; quando o contexto é destruído, os tickets retornam ao pool de reutilização do processo.
- `CoreState` e `TaskWakeRef`: `CoreState` encapsula o controle de gate de borda de sono entre threads e exporta as quatro constantes de estado `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` e `CORE_PENDING`; `TaskWakeRef` é um handle de despertar direto e não atômico de 8 bytes, cuja construção, despertar e liberação na thread proprietária são todos não atômicos.
- `UiWakeBridge`: agrega sinais de despertar entre threads em torno do `UiWakeAdapter` da plataforma, fornecendo `new`, `adapter`, `is_armed` e `rearm_latch`.
- `BareCoreTlsSlot` e `register_bare_tls_hook`: disponíveis apenas quando `not(feature = "std")`, usados em plataformas bare-metal para expor slots estáticos por núcleo e callbacks.
- `ExecError`: distingue entre cancelação de tarefa, pânico de tarefa, ausência de executor e executor já fechado; no ambiente `std`, converte-se para `std::io::Error`, enquanto em bare-metal converte-se para `hio_trait::IoError`, codificando a causa específica no campo de código do sistema original, de modo que o `JoinResultExt` ainda consiga distinguir entre cancelação e pânico. O `TaskWakeRef` mantém um manipulador atômico de 8 bytes, e o `TaskHdr` mantém 56 bytes; ambos são fixados em tempo de compilação por `assert_size!`.

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }
