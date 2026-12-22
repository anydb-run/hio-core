# hio_queue

Componentes de fila sem bloqueio e memória compartilhada entre processos do tempo de execução hio. Oferece anel limitado, passagem de capacidade 1, fila segmentada ilimitada, além de anel e slab paginado sobre mapeamento de memória compartilhada. O lado do despertar fornece sinalizadores de três estados, recuo sensível à topologia, espera por endereço dentro do processo, bem como drivers de futex e wait-on-address entre processos.

A fila em si usa apenas operações atômicas; a pausa e o despertar recorrem a chamadas de sistema da plataforma, e em sistemas sem primitivas de espera por endereço, recorre-se a uma tabela de buckets de variáveis de condição dentro do processo. As filas de anel, de um único slot e segmentadas dentro do processo convergem para a interface `RawQueue`, de modo que o seletor e a lógica de espera não precisam distinguir o tipo específico de fila.

## Avaliação de desempenho

${ ./bench.md }

## Características principais

- Isolamento de linha de cache: o `CachePad` alinha à linha de cache da arquitetura de destino (x86_64, aarch64, arm64ec, powerpc64: 128 bytes), com cursores de produtor e consumidor em linhas distintas, evitando falsa partilha.
- Anéis de capacidade finita: os arrays de slots de `SpscRing`, `MpscRing` e `MpmcRing` são dimensionados pela capacidade lógica; os tickets pulam posições de cauda não utilizadas a cada volta; o produtor não lê o cursor do consumidor no caminho rápido. `SpscRing` e `LazySpscRing` suportam push e pop em lote; `MpscRing` suporta pop em lote. `LazySpscRing` não aloca memória de slots antes da primeira escrita.
- Handoff de slot único: `OneSpsc` usa um slot e uma palavra de estado atômica; `OneMpsc` e `OneMpmc` usam dois slots e tickets. A capacidade lógica é fixa em 1, com armazenamento inline e sem alocação de memória na heap.
- Fila segmentada: `SpscSeg`, `MpscSeg` e `MpmcSeg` não têm limite de capacidade; as mensagens são organizadas em blocos, e os blocos já lidos entram em um pool de reserva, evitando chamadas repetidas ao alocador em estado estável.

  Cada slot dentro de um bloco possui os estados `WRITE`, `READ` e `DESTROY`; o último leitor recupera o bloco inteiro.

  O produtor usa CAS para reivindicar um número de ticket; o produtor que reivindica o último slot disponível do bloco instala o bloco seguinte antes de escrever o valor, de modo que o consumidor não pule blocos já recuperados ao procurar o próximo bloco.

  Os consumidores de `MpscSeg` leem apenas os slots já publicados; os consumidores de `MpmcSeg` primeiro reivindicam um ticket e depois aguardam que o produtor correspondente escreva o valor.

  O MPMC ilimitado também conta com `MpmcShardSeg`, que divide as filas por threads de produtor: cada faixa é uma fila segmentada independente, mantendo seu próprio protocolo completo de recuperação; produtores e consumidores não disputam mais a mesma linha de tickets, e os consumidores escaneiam apenas as faixas usadas com base no bitmap `used`.

  As faixas são instaladas sob demanda, e cada uma armazena em cache apenas alguns blocos de reserva; faixas não utilizadas não recebem blocos de mensagens.
- Flags de despertar: `AwakeFlag` mantém os três estados `IDLE`, `NOTIFIED` e `AWAKE`. `mark_notified` retorna diretamente quando o alvo já está desperto; ao detectar um despertar de outro ainda em trânsito, aguarda a consolidação da reivindicação; se a reivindicação for revogada, reivindica novamente e inicia a chamada de sistema. `reset_to_idle` retorna o despertar em competição com o sono, evitando perda de despertar.
- Portal de sono unificado: `SleepGate` agrupa o estado de controle, o preenchimento de linha de cache e o par `light_barrier` / `heavy_barrier` num único ponto, compartilhado por seletor, núcleo do runtime e loop de UI. Os estados são `IDLE`, `ARMED`, `PENDING` e `SIGNALED`: após a reivindicação, o estado fica primeiro em `PENDING`; só passa a `SIGNALED` se o despertar for bem-sucedido; em falha, retrocede para `ARMED`. Assim, a parte que avistar uma reivindicação em trânsito aguardará sua consolidação, em vez de tratar um despertar não entregue como notificado. `AwakeFlag` revoga o bit `NOTIFIED` em caso de falha de despertar, para que a repetição não seja bloqueada pela própria marca anterior.
- Passagem única: `oneshot` usa uma única operação `fetch_or` para publicar o valor e despertar; o lado receptor o obtém com uma única leitura. Os wakers assíncronos são armazenados inline, e a reconsulta não gera clones repetidos; suporta consulta assíncrona, recepção não bloqueante, cancelamento pelo receptor e fechamento baseado em drop.
- Backoff e park: `Backoff` e `BackoffCfg` avançam em duas etapas de orçamento — giro e cessão —; os valores padrão são selecionados por arquitetura e número de CPUs disponíveis; `set_cfg` pode sobrescrever a configuração global. O módulo `park` oferece `wait`, `wait_timeout`, `wake_one`, `wake_all` intra-processo, além de `Doorbell` com barreira assimétrica pareada.
- Interface de fila bruta: `RawQueue` unifica push, pop e consulta de comprimento e capacidade; `RawSelectQueue` usa `try_select` para obter o token e `read_token` para mover o elemento; a implementação MPMC reserva o slot na fase de select.
- A impressão digital do layout do cabeçalho de memória compartilhada é calculada por FNV-1a local; anéis e slabs compartilhados não utilizam biblioteca de hash. `ihash` é usado apenas no cache da tabela de espera de semáforos nomeados no Windows.
- Espera entre processos: `OsSharedPark` implementa o `SharedPark` de [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); no macOS, usa `os_sync_wait_on_address`, e no Linux, `FUTEX_WAIT_BITSET` com um limite de tempo de relógio monotônico. `ShmParkTable` e `ShmParkCtx` colocam a tabela de contagem de esperas no mapeamento compartilhado e convertem offsets com base no endereço base do mapeamento.
- Anéis e slabs de memória compartilhada: `ShmSpscRing` e `ShmMpscRing` representam ponteiros internos como deslocamentos em bytes relativos ao endereço base do mapeamento, permitindo anexação em endereços virtuais distintos entre processos. `ShmPagedSlab` fornece leitura de snapshot com páginas fixas, mapa de bits e seqlock de geração.

## Controle por recurso

- `default`: ativa simultaneamente `std` e `shm`.
- `std`: ativa também `hio_trait/std`, `thiserror?/std`, `libc` e (apenas para alvos Windows) `ihash`. Adiciona espera por endereço dentro do processo e doorbell (`park`, `Doorbell`, `OsSharedPark`), passagem única com `oneshot`, conversão de `ShmError` para `std::io::Error` e configuração de recuo detectada pelo número de CPUs; a tabela de espera de semáforos nomeados do Windows usa `ihash`.
- `shm`: introduz `thiserror`. Adiciona `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` e `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: ativa também `std`. Adiciona recuo por thread e contadores de leitura inflight (`spin_stat::Stats`, `take` e `record_*`), permitindo que ferramentas de medição atribuam esperas a threads; os contadores do seletor ficam em `hio_chan::spin_stat`. Desativado por padrão; ao ser ativado, cada passo de recuo adiciona algumas instruções.

Quando `std` é desativado (`--no-default-features`), todo o pacote é compilado com `#![no_std]` + `alloc`: o anel dentro do processo, a fila de um único slot, a fila segmentada, `Backoff`, `AwakeFlag` e `ShmParkTable`/`ShmParkCtx` permanecem disponíveis; a fase de cedência do recuo degrada-se para `core::hint::spin_loop()`, e a barreira usa `fence` puramente de hardware. `park`, `Doorbell`, `OsSharedPark` e a conversão para `std::io::Error` são removidos. Se `shm` também for desativado, são removidos ainda o anel de memória compartilhada, o slab de memória compartilhada, `ShmError` e a dependência de `thiserror`; nesse caso, a árvore de dependências não inclui `std`, `libc` nem `windows-sys`.

## Layout de arquivos

Apenas as implementações referenciadas externamente por caminho mantêm `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); os demais módulos são privados, e os itens públicos são exportados de forma plana a partir da raiz do crate.

- `src/lib.rs`: declarações de módulos, controle de recursos e exportações públicas.
- `src/raw.rs`: traits `RawQueue` e `RawSelectQueue`.
- `src/pad.rs`: wrapper de alinhamento de linha de cache `CachePad`.
- `src/lap.rs`: aritmética de tickets e mapeamento de slots dos anéis de capacidade finita.
- `src/heap.rs`: reduz a granularidade da recuperação de heap no glibc, evitando que cada liberação acione uma chamada a `malloc_trim`.
- `src/shm_util.rs`: auxilia no alinhamento, cálculo de layout e verificação de limites da região compartilhada.
- `src/spsc_ring.rs`: anel SPSC de capacidade finita e variante de alocação preguiçosa.
- `src/mpsc_ring.rs`: anel MPSC de capacidade finita.
- `src/mpmc_ring.rs`: anel MPMC de capacidade finita.
- `src/turn_ring.rs`: anel de tickets compartilhado por `MpscRing` e `MpmcRing`; tipo interno, não exportado externamente.
- `src/seg_spare.rs`: pool de blocos de reserva `SparePool` e protocolo de blocos `SpareBlock` para filas segmentadas; tipo interno.
- `src/one.rs`: filas SPSC, MPSC e MPMC de capacidade 1.
- `src/seg_spsc.rs`: fila segmentada SPSC ilimitada.
- `src/seg_mpsc.rs`: fila segmentada MPSC ilimitada, cadeia de ticket única, FIFO global entre produtores.
- `src/seg_shard.rs`: mecanismo de faixas compartilhado por filas segmentadas MPSC e MPMC: cache de faixas por thread, tabela de instalação preguiçosa, disputa na primeira instalação, recuperação de blocos de reserva, escaneamento de bitmap e destruição (recurso `std`).
- `src/seg_mpsc_shard.rs`: variante MPSC ilimitada dividida por threads de produtor; cada faixa é uma `MpscSeg` independente, com FIFO dentro do mesmo thread e ordem não garantida entre threads (recurso `std`).
- `src/seg_mpmc.rs`: fila segmentada MPMC ilimitada, cadeia de ticket única, FIFO global entre produtores.
- `src/seg_mpmc_shard.rs`: variante MPMC ilimitada dividida por threads de produtor; cada faixa é uma `MpmcSeg` independente, e os consumidores escaneiam todas as faixas; com FIFO dentro do mesmo thread e ordem não garantida entre threads (recurso `std`).
- `src/awake.rs`: flag de despertar de três estados.
- `src/sleep_gate.rs`: portal de sono `SleepGate`, incluindo o estado de reivindicação em trânsito `PENDING`.
- `src/oneshot.rs`: handoff de valor único de uso único `OneshotTx`, `OneshotRx` e `oneshot` (recurso `std`).
- `src/backoff.rs`: backoff de giro e cessão.
- `src/park.rs`: espera de endereço, despertar e doorbell intra-processo (recurso `std`).
- `src/barrier.rs`: barreiras de memória para os limites de despertar, divididas em quatro grupos.
  - Emparelhamento assimétrico: `light_barrier`, `heavy_barrier` e `light_barrier_free`. Ao registrar o `membarrier` expedited no Linux, o caminho quente não utiliza barreiras de hardware; no Windows, recorre-se a `compiler_fence` mais o caminho frio `FlushProcessWriteBuffers`; `light_barrier_free` informa se a barreira leve local é isenta de hardware, permitindo que o chamador escolha entre os dois protocolos.
  - SC simétrico: `sc_fence`, `sc_edge` e `sc_fence_after_rmw`.
  - Auxílio à sondagem após RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8` e `sc_probe_u8`.
  - Barreira de estacionamento: `park_fence`.
- `src/park_shared.rs`: driver de `SharedPark` inter-processo (recurso `std`) e tabela de espera compartilhada disponível sem `std`.
- `src/shm_ring.rs`: anéis SPSC e MPSC de memória compartilhada (recurso `shm`).
- `src/shm_slab.rs`: slab paginada de memória compartilhada (recurso `shm`).
- `src/spin_stat.rs`: contadores de thread-local para backoff e leituras em andamento (recurso `spin-stats`).
- `src/error.rs`: `ShmError` (recurso `shm`).

## Uso e interfaces

Anéis intra-processo, filas de um único slot e filas segmentadas implementam todas `hio_queue::RawQueue`. Os métodos de inserção e remoção de extremidade são `unsafe`: o chamador deve garantir que cada fila tenha apenas o número permitido de produtores e consumidores — SPSC um produtor e um consumidor, MPSC múltiplos produtores e um consumidor, MPMC qualquer número. `len`, `cap`, `is_empty` e `is_full` são cursores somente leitura, seguros para compartilhamento. Os marcadores `MultiProducer` e `MultiConsumer` indicam que a fila permite múltiplos produtores ou consumidores, e os canais de nível superior usam isso para limitar a clonagem de handles de extremidade. `LazySpscRing` implementa apenas `RawQueue`; os demais anéis limitados, filas de um único slot e filas segmentadas implementam também `RawSelectQueue`, para que o seletor realize a leitura em duas fases.

### Anéis de capacidade finita

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: este exemplo é o único produtor e consumidor.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

A versão completa e executável está em `examples/queue_basic.rs` (que também demonstra a entrega de um único slot e filas segmentadas).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` e `MpmcRing::new(cap)` criam filas com capacidade lógica `cap`.

`SpscRing` e `LazySpscRing` fornecem `unsafe push_batch` e `unsafe pop_batch`; `MpscRing` fornece `unsafe pop_batch` (o chamador deve ser o único consumidor). O `unsafe pop_batch_mapped` do SPSC avança o cursor do consumidor mesmo se o closure de mapeamento entrar em panic; os slots já extraídos não serão lidos novamente. O closure de mapeamento não deve retornar ao mesmo anel. `LazySpscRing` não aloca o array de slots antes da primeira escrita; `is_allocated` informa esse estado.

`MpscRing` e `MpmcRing` compartilham o anel interno de turnos `TurnRing`, que localiza os slots pelo número de turno. Eles usam o carimbo de slot `Release` para publicar elementos e contam com barreiras assimétricas (barreira leve para o produtor, barreira pesada para o lado em espera), combinadas com a sondagem de filas vazias do seletor. O lado consumidor do `MpscRing` escreve apenas em sua própria palavra de cache, sem CAS.

### Handoff de slot único e filas segmentadas

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: este exemplo é o único produtor e consumidor.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` e `OneMpmc::new()` não recebem capacidade; a capacidade lógica é fixa em 1, com estado e slot inline na estrutura.

`SpscSeg::new()`, `MpscSeg::new()` e `MpmcSeg::new()` criam filas ilimitadas. `push` não retorna falha, mas é `unsafe`, e o chamador deve ser o único produtor; `try_pop` igualmente exige um único consumidor. `trim_spare` libera blocos do pool reserva e retorna a quantidade.

### Despertar, backoff e park

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Lado do envio: retorna true quando o alvo já está desperto, sem chamada de sistema; se um despertar em trânsito não estiver consolidado, inicia a própria chamada de sistema
let already_awake = flag.mark_notified();
// Loop do alvo: publica IDLE e retorna se há um despertar em competição
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

A versão completa e executável está em `examples/wake_backoff.rs`.

`new` de `AwakeFlag` retorna o estado `AWAKE`; `set_awake` limpa a notificação pendente; `reset_to_idle` publica `IDLE` antes do sono. `mark_notified` registra o despertar e informa se esta chamada precisa de sistema: retorna verdadeiro quando o alvo está desperto; apenas o bit `NOTIFIED` indica que a chamada de outro remetente ainda está em trânsito — faz giro limitado com cessão até consolidar; se o alvo passar a `AWAKE`, considera-se entregue; se a reivindicação for revogada, reivindica novamente e retorna falso, cabendo ao chamador iniciar a chamada de sistema.

`BackoffCfg::new(spin_limit, yield_limit)` especifica o orçamento; `Backoff::new` usa a configuração global atual; `with_cfg` usa uma configuração explícita; `with_profile` recebe a profundidade de giro e cessão derivada de `HardwareProfile`; `for_selector_wait` é usado para espera bloqueante do seletor. `spin`, `snooze` e `yield_now` avançam a sequência; `is_done` reporta esgotamento do orçamento; `reset` recomeça. `set_cfg` sobrescreve a configuração em nível de processo; `active_cfg` retorna a configuração vigente.

No módulo `hio_queue::park`, `wait`, `wait_timeout`, `wake_one` e `wake_all` operam sobre `AtomicU32`. `Doorbell` oferece `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` e `park_until`.

### Interface de fila bruta

`RawQueue` define `Item` e `IS_BOUNDED` e fornece os seguintes métodos:

- `unsafe try_push_ptr`: move um elemento a partir de um ponteiro; em sucesso, a propriedade é transferida à fila.
- `unsafe try_push` e `unsafe try_push_one`: inserem o valor; em caso de falha, retornam o valor original. O chamador deve ser um produtor permitido pela fila. `try_push_one` realiza apenas uma sondagem: se o anel estiver cheio, falha imediatamente, sem executar o spin de tolerância a anel cheio do remetente bloqueante, permitindo que remetentes assíncronos e `try_send` gerenciem seu próprio orçamento de novas tentativas.
- `unsafe try_pop` e `unsafe try_pop_final`: removem um elemento; o chamador deve ser um consumidor permitido pela fila, sendo a segunda variante usada para verificação adicional nos caminhos de espera e seleção.
- `len`, `cap`, `is_empty`, `is_full`: consulta de comprimento e capacidade; em filas ilimitadas, `cap` retorna `None`.

`RawSelectQueue` adiciona `Token` e `CLAIM_ON_SELECT` e oferece:

- `unsafe try_select`: tenta selecionar o próximo elemento legível e retorna um token; se `CLAIM_ON_SELECT` for true, também reserva o slot.
- `unsafe read_token`: extrai o elemento pelo token.
- `unsafe drop_token`: descarta o token de slot não lido; deve ser chamado quando `CLAIM_ON_SELECT` é true.

`CLAIM_ON_SELECT` é true para `MpmcRing`, `OneMpmc`, `MpmcSeg` e `MpmcShardSeg`; nas demais implementações, é false.

`CachePad<T>` alinha o valor a uma linha de cache; é construído com `CachePad::new` e expõe o valor diretamente por meio de campos públicos.

### Espera inter-processo

`OsSharedPark` implementa `wait_u32`, `wake_one` e `wake_all` de `hio_trait::SharedPark`. No macOS, resolve `os_sync_wait_on_address` por meio de `dlsym`; no Linux, usa `FUTEX_WAIT_BITSET` com um limite de tempo de relógio monotônico; no Miri, usa uma tabela intra-processo. Em outros sistemas, retorna `Unsupported`. A tabela intra-processo divide os endereços em buckets por hash; `wake_one` desperta todo o bucket, e os demais aguardantes dentro do bucket verificam novamente seus próprios valores antes de voltar a esperar, de modo que endereços conflitantes não perdem o despertar.

`ShmParkTable<BUCKET>` é uma tabela de contagem de esperas localizada no cabeçalho da região compartilhada, contendo `magic`, `region_hash` e `wait_cnt_li`; `init_in_place(region_hash)` conclui a inicialização. Em cada palavra de bucket, os 16 bits superiores armazenam a epoch rotativa, enquanto os 16 bits inferiores armazenam a contagem de esperas da epoch atual. No Windows, a espera entre processos rotaciona entre 16 semáforos nomeados com base em `epoch & 15`; endereços diferentes dentro do mesmo bucket não roubam despertares uns dos outros.

`ShmParkCtx::new(table, base_addr)` vincula a tabela de esperas ao endereço base mapeado do processo atual; `rel_offset` converte o endereço atômico para um deslocamento dentro do mapeamento. No Windows, esse contexto detém os handles dos semáforos nomeados abertos para a espera entre processos e os fecha uniformemente com `CloseHandle` na destruição do contexto, sem mais caches permanentes em nível de processo.

### Anéis de memória compartilhada e estruturas paginadas

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

A versão completa e executável está em `examples/shm_ring.rs`.

O endereço base da área compartilhada de `ShmSpscRing` e `ShmMpscRing` deve ter alinhamento mínimo de 128 bytes; `ShmRingHdr`, `ShmProducerLine` e `ShmConsumerLine` ficam, respectivamente, nos deslocamentos 0, 128 e 256. O tipo de elemento dos dois anéis exige `Copy`; `ShmPagedSlab` exige `ShmPlain`, isto é, um tipo `Copy` sem padding, sem ponteiros e com qualquer padrão de bits válido — escalares e arrays já estão implementados. `usize` e `isize` são usados com a mesma largura de palavra em ambas as pontas; ao compartilhar entre arquiteturas, é necessário usar tipos de largura fixa.

Estruturas personalizadas com `#[repr(C)]` podem implementar a trait manualmente desde que os campos não tenham padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Os campos são dispostos de forma compacta sem padding; todos os padrões de bits dos inteiros são válidos.
unsafe impl ShmPlain for Row {}
```

Construção e anexação:

- `required_byte_len(cap)` retorna o número exato de bytes.
- `init_in_slice` inicializa em fatia gravável.
- `unsafe init_raw` inicializa em ponteiro de mapeamento bruto.
- `unsafe attach_raw` e `unsafe attach_shm` anexam em mapeamento já inicializado; `attach_shm` recebe `hio_trait::ShmRegion`.

`ShmSpscRing` oferece `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` e `cap`. `ShmMpscRing` oferece `try_push`, `try_pop`, `len`, `is_empty` e `cap`.

O anel SPSC isola o estado de produtor e consumidor, adequado para um anel por PID de processo de trabalho. O anel MPSC pressupõe confiança mútua entre produtores: se um produtor falhar após reivindicar `tail` mas antes de publicar `slot.turn`, o consumidor ficará parado naquele slot incompleto.

`ShmPagedSlab<T: ShmPlain>` aloca slots dentro de uma região fixa pré-mapeada e fornece `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` e `for_each_live`.

Se o closure de `update` fizer panic, o slot é restaurado ao estado `TAG_LIVE` anterior à atualização; o payload não é alterado e o handle antigo permanece válido. Slots já alocados corrigem bits do bitmap que foram limpos erroneamente por um `free` tardio.

Uma falha do lado escritor no meio de `alloc` ou `update` deixa o slot permanentemente em estado de escrita: `free`, `update` e `try_read_snapshot` falharão para ele, e o slot não será mais alocado. As fronteiras de falha do lado do anel estão documentadas no módulo `src/shm_ring.rs`; as do lado do slab correspondem a este item.

Os estados dos slots são marcados por `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` e `TAG_RETIRED`; ao atingir `SHM_GEN_MAX`, eles são aposentados permanentemente. `ShmHandle` empacota o número da página, o número do slot e a geração, e fornece `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` e `from_u64`.

`ShmError` inclui `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` e `SlabFull`. `ShmSlabHdr` é a estrutura de cabeçalho do slab exportada; a estrutura de slot não é exportada.

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }
