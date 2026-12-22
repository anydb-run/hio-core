# hio_slab

Camada de base de baixa memória do runtime do hio, que fornece à cadeia de espera intrusiva, aos slots em trânsito gerenciados por paginação, às chaves de prontidão compartilhadas no backend de borda e à tabela de slots de assinatura de sinal para o loop de eventos de núcleo único.

As chamadas de sistema completadas mantêm o buffer e as estruturas da plataforma até o retorno, mas a tarefa pode ser cancelada antes; o escalonador ainda precisa esvaziar os despertadores em ordem FIFO e manter no lado do usuário os eventos de borda que o kernel relata apenas uma vez. Todas essas estruturas pertencem a um único núcleo e não são compartilhadas entre threads.

## Avaliação de desempenho

${ ./bench.md }

## Características principais

- Lista de espera intrusiva: `LinkNode` ocupa 16 bytes, posicionado por ponteiros anterior e posterior com deslocamento fixo; a lista não possui elementos, e `DrainGuard` implementa drenagem FIFO segura a reentrância via sentinela, permitindo que callbacks enfileirem após a sentinela.
- Slots em voo: `InFlightSlot` tem exatamente 64 bytes; `SlotCtx` está no deslocamento 0, e a estrutura de sobreposição da plataforma pode passar o endereço do slot diretamente ao kernel.
- Carga órfã: ao cancelar, cargas com tamanho não superior a 24 bytes e alinhamento não superior a 8 bytes são armazenadas inline; as demais são emboxed; ambas só são liberadas na chegada da completion, e a destruição permanece no núcleo proprietário.
- Paged slab: each page is 4 KB, holding 64 slots; `hio_trait::BitDir` inlines the first bitmap word, each using one `trailing_zeros` call to find an empty page and an empty slot.
- Adaptive reclamation: `PagedSlab::reclaim_idle` uses `hio_trait::EwmaWatermark` to estimate the active slot count, releasing only pages whose mask is fully populated.
- ABA prevention: when reclaiming pages, advance `gen_floor` per the wraparound rule; new pages start from a newer generation, so late completions will not hit a reused slot.
- Generational dense slot table: `GenSlab<T>` stores values densely via `entry_li`; free indices are linked into the empty slot itself, so with a `u64` payload each slot occupies only 16 bytes; O(1) lookup by key. `iter` / `iter_mut` iterate with keys; when the generation reaches its cap it wraps back to 1, slots remain permanently reusable, and `reset` / `drain` keeps an independent next generation per index, invalidating old keys on rebuild.
- Flat slot table: `Slab<T>` uses `u32` indices for addressing; values are stored contiguously, free indices are linked into the empty slot itself, and insertion reuses the nearest hole; handles carry no generation and are handed to owners already protected by reference counting, with no allocation in steady state.
- Weak hook table: `WeakHookList<T>` upgrades weak hooks into a reused strong handle buffer, with no allocation in steady-state rounds; `take_live` / `give_back` lets callbacks execute outside the borrow, and `has_reclaim` lets the idle loop decide whether to still wake up.
- Buffer recovery guards: `RawGuard` and the typed guards live in `hio_trait`, rebuilding tokens on drop or explicit restoration; the slot table itself does not depend on the buffer contract implementation.
- Deferred work queue: `DeferQueue<O, T>` uses `RefCell` to store per-core pending items; when a handle is dropped while the loop is borrowed, the release work is scheduled for the next round; draining takes the whole queue first, and callbacks can re-entrantly enqueue.
- Ready key: `ReadyKey` packs the slot index and generation into a single 64-bit word; `encode` / `decode` is the ABI shared by epoll `udata`, kqueue `udata` and completion keys; `GEN_MAX` and `READY_PER_SEG` fix the generation cap and the number of slots per segment.
- Signal slot table: `SignalTable` reuses slots via an 8-byte `ReadyKey`, maintains per-core arm counts by signal type, and caches pending signals, errors and wakers; release requires only one lookup.
- Portable base: compiles with `#![no_std]` + `alloc`, introducing no locks, atomics or cross-core shared types beyond `hio_trait`; only Unix and Windows use platform allocation and virtual memory commit, while OS-less targets fall back to the global allocator.
- Paged generational object slot table: `PagedGenSlab<T>` stores arbitrary values `T` in `[MaybeUninit<T>; 64]` with a 64-bit occupancy bitmap `occ` and a hierarchical bitmap `hole` (`BitDir`), avoiding the `Option<T>` discriminant overhead; `reclaim_idle` shares the EWMA watermark with `PagedSlab`, retaining pages after bursts instead of toggling immediately.
- Layout em tempo de compilação: estruturas-chave têm tamanho em bytes e alinhamento fixados por `assert_size!` e `assert_align!`.

## Feature gates

- `std` (default): merely forwards `hio_trait/std`; host build behavior is unchanged.
- With default features disabled, the crate compiles as `#![no_std]` + `alloc` and is reusable on `target_os = "none"`; platform virtual memory commit degrades to the global allocator.

## Layout de arquivos

- `src/lib.rs`: exportação de módulos; todos os tipos públicos são importados da raiz da crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` e `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` de 64 bytes, chave de código e contexto de carga órfã.
- `src/paged.rs`: páginas de 4 KB, bitmap de dois níveis e reciclagem por página.
- `src/paged_gen.rs`: 64-slot `[MaybeUninit<T>; 64]` paged generational slot table `PagedGenSlab<T>` and `SlabKey`.
- `src/gen_slab.rs`: generational dense slot table `GenSlab<T>`.
- `src/slab.rs`: flat slot table `Slab<T>` with `u32` index addressing.
- `src/defer.rs`: per-core deferred work queue `DeferQueue` and owner determination `DeferOwner`.
- `src/weak_hook.rs`: weak hook table `WeakHookList` and idle capacity threshold `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` and `READY_PER_SEG`.
- `src/signal.rs`: signal subscription slot table `SignalTable` and poll result `SignalPoll`.
- `src/waker.rs`: single-slot waker `WakerSlot`, using a purely safe `Cell<Option<Waker>>` so stack waiting nodes can swap and retrieve the waker outside the borrow.
- `src/weak_hook.rs`: `WeakHookList<T>` weak hook registry, supporting pruning, draining and idle capacity reclamation.
- `examples/slab_basic.rs`: demonstração completa e executável.

## Uso e interface

```rust
//! Exercises the basic building blocks of `hio_slab`: intrusive wait lists and paged in-flight slots.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::Waker,
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  SLOT_PER_PAGE, SlotState,
};

/// Inline orphan cap for payloads exceeding 24 bytes, and makes it `!Send` via `Rc`.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// A waiter with an embedded link node at a fixed offset.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// SAFETY: the `node` of `Waiter` maintains this byte offset for its entire lifetime,
// and each linked waiter is placed in a fixed `Box` and will not be moved.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Intrusive list: fixed waiters are enqueued from the tail, the guard drains in FIFO order,
  // and unlinks the sentinel from the list on drop.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: boxed waiters remain fixed for the entire draining period,
    // and are linked into this list exactly once.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: the sentinel remains fixed while the guard is alive, initially unlinked,
  // and the list is not borrowed when the guard is dropped.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: popped waiters are still held by `waiter_li`, whose lifetime outlives the loop,
    // keeping them fixed.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight slots: standalone slots demonstrate `arm`; the paged slot table issues keys with generational protection,
  // and reclaims fully idle pages.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // Um future descartado entrega uma carga que excede o buffer inline. A slot a empacota,
  // liberando-a apenas quando a conclusão do kernel chegar.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    let (released, displaced) = slot.abandon(orphan);
    assert!(!released);
    drop(displaced);
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.live_page_cnt() * 4096, 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );
}
```

Para uma demonstração completa, consulte [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Interface

### Lista intrusiva

`LinkTarget` especifica o deslocamento em bytes do `LinkNode` embutido via `NODE_OFFSET`; uma vez que um valor entra na lista, ele deve manter endereço fixo — a demonstração usa `Box` com pin para isso.

`IntrusiveList<T>` não possui elementos; apenas reescreve ponteiros de nós.

- `new` / `is_empty`: cria lista vazia e verifica se está vazia.
- `push_back` / `push_front`: insere na cauda ou na cabeça; o chamador garante que o alvo é fixo e não está em outra lista.
- `peek_front`: lê o alvo no início da cadeia sem removê-la.
- `pop_front` / `pop_back`: remove e retorna o alvo.
- `remove`: remove o alvo especificado em tempo constante; retorna `false` se não está na lista.
- `detach_all`: retira a lista inteira em tempo constante, deixando a original vazia.

`DrainGuard::new` pendura a sentinela no fim da lista; `pop_next` retorna em sequência os elementos antes da sentinela; a destruição do guard remove a sentinela. Durante a drenagem, callbacks só podem `push_back` ou `remove`; novos elementos caem após a sentinela e não estendem a rodada atual.

### Slots em voo

`SlotState` é `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` e `OrphanNotif`.

`InFlightSlot` tem 64 bytes fixos; estado e marcador de órfão são empacotados no mesmo byte.

- `new`: cria slot livre com o código especificado.
- `arm`: o slot passa de livre para `Submitted`, registrando o tipo de operação e o marcador auxiliar.
- `register_waker` / `complete` / `complete_notif`: registra o waker e aplica a completion; operações em duas fases primeiro entram em `PendingNotif`, e a segunda fase só desperta na completion.
- `take_result`: após a completion, extrai o código de resultado e a flag de completado.
- `abandon`: transfere a carga quando a tarefa é descartada; cargas com no máximo 24 bytes e alinhamento de no máximo 8 bytes são armazenadas inline, as demais são empacotadas e só destruídas quando a conclusão chegar. Retorna `(pode ser liberado imediatamente, despertador estacionado)`, o despertador é devolvido ao chamador para destruição fora do empréstimo.
- `abandon_keep_ctx`: quando o kernel ainda detém a estrutura de sobreposição do contexto, altera apenas o estado sem escrever na carga; também retorna `(pode ser liberado imediatamente, despertador estacionado)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: lê estado, marcador e código.
- `ctx_raw_ptr` / `raw_ctx_ptr`: obtêm o endereço bruto do contexto; `gen_raw` lê o código substituto sem formar referência.

`SlotCtx` é uma união de 32 bytes, com deslocamento 0 coincidindo com o endereço do slot. A gravação da carga útil, a destruição e a vista de sobreposição da plataforma são todas concluídas internamente por `InFlightSlot`.

- `is_inline`: determina se a carga útil pode ser armazenada inline.

`SlotKey` é composto por `idx` e `r#gen`; `encode` / `decode` converte entre palavra de 64 bits e chave. `CompleteAction` é `None`, `Wake` e `ReleaseSlot`.

### Slab paginada

`PagedSlab` gerencia 64 slots em voo em páginas de 4 KB; `SLOT_PER_PAGE` é o número de slots por página; `Page` é o tipo de layout da página, assercionado em tempo de compilação como 4096 bytes com alinhamento 4096.

- `new` / `with_min_keep_page`: cria a tabela e define o número mínimo de páginas a manter.
- `alloc` / `free` / `free_take_waker`: alocam um slot já carregado e retornam a chave, ou liberam pela chave; o caminho de cancelamento usa `free_take_waker` para recuperar o waker estacionado e destruí-lo fora do empréstimo. Após a liberação, a geração avança com wrap-around, e o slot sempre retorna ao bitmap de livres.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: obtém ponteiro bruto, visão compartilhada ou visão exclusiva pela chave; chaves expiradas retornam `None`.
- `reclaim_idle`: recebe relógio monotônico em nanos, libera páginas totalmente vazias conforme a meta EWMA e retorna o número de páginas.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: contagem de slots ativos, contagem de páginas ativas e ponto de partida da geração para novas páginas.

### Tabela de slots de objetos por geração paginada

`PagedGenSlab<T>` gerencia objetos arbitrários `T` usando `[MaybeUninit<T>; 64]` em conjunto com o bitmap `occ`, o guardião de destruição `Page::drop` e o bitmap hierárquico `hole` (`BitDir`), liberando automaticamente páginas totalmente vazias durante a coleta em nível de página.

- `new`: cria uma tabela vazia.
- `insert` / `try_insert_with`: alocam um slot e geram a chave de proteção por geração `SlabKey`; a segunda suporta vincular recursos externos a uma chave predefinida durante a construção e, em caso de falha, desfazer tudo sem vazamento.
- `remove` / `get` / `get_mut`: verificam a geração pela chave e, em seguida, removem ou emprestam o valor; chaves de gerações anteriores retornam `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: liberam páginas totalmente vazias que excedem a demanda suavizada com base no nível EWMA e avançam `gen_floor` seguindo a regra de wrap-around para evitar ABA; a segunda variante também notifica o chamador sobre os índices das páginas devolvidas.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: percorrem os valores ativos e consultam a escala e a contagem de páginas subjacentes.

### Tabela de slots densa por geração

`GenSlab<T>` armazena valores densamente por índice, encadeando os índices livres no próprio slot vazio; a busca realiza apenas uma verificação do limite superior da geração e uma comparação de estado.

- `new` / `with_gen` / `with_gen_max`: cria uma tabela, permitindo definir o limite inferior de geração ou o limite superior de recirculação para novos slots; se o limite inferior ou superior estiver fora de `1..=GEN_MAX`, ou se o limite inferior for maior que o superior, ocorre um panic no ponto de chamada; chamadas com constantes geram erro em tempo de compilação.
- `insert` / `remove`: insere um valor e sua chave, ou recupera um valor pela chave; quando o identificador de geração da chave não corresponde, `remove` retorna `None`.
- `get` / `get_mut` / `contains`: resolve para um valor ativo com base na chave; tanto chaves expiradas quanto índices fora da tabela retornam `None`.
- `iter` / `iter_mut`: itera sobre os valores ativos, incluindo as chaves.
- `len` / `is_empty` / `slot_cnt`: quantidade de valores ativos, verificação de vazios e número de slots alocados.
- `reset` / `drain`: limpa e libera o array de slots, registrando para cada índice uma próxima geração independente (usada por índice; a parte final não reconstruída é mantida até que o respectivo índice seja reconstruído); as chaves ainda válidas antes da redefinição perdem a validade na primeira reconstrução do índice correspondente.

O identificador de geração recircula para 1 ao atingir `GEN_MAX`; os slots podem sempre ser reutilizados, sem vazamentos por esgotamento das gerações.

### Tabela de slots plana

`Slab<T>` armazena valores de forma densa por índices `u32`, encadeando os índices ociosos no próprio slot vazio; os handles não carregam identificador de geração, e a contagem de referências do próprio proprietário garante a segurança na reutilização.

- `new`: cria uma tabela vazia.
- `insert` / `remove`: associa um valor e retorna o índice, ou recupera o valor; índices inválidos retornam `None`.
- `get` / `get_mut`: resolve para um valor ativo com base no índice.
- `clear`: libera todos os valores e devolve os slots para a lista de ociosos.
- `len` / `is_empty` / `slot_cnt`: quantidade de valores ativos, verificação de vazios e número de slots alocados.

### Fila de trabalho adiada

`DeferOwner` determina o proprietário de um item da fila: `Weak<T>` torna-se inválido quando a contagem forte chega a zero, `Rc<T>` permanece sempre ativo, e `()` indica que não há distinção de proprietário; `is_alive` / `same_owner` são usados para poda e esvaziamento.

`DeferQueue<O, T>` armazena `(proprietário, item)` e espelha o estado não vazio com `Cell<bool>`, permitindo verificar se a fila está vazia sem tomar emprestado seu conteúdo.

- `new`: cria uma fila vazia sem alocação.
- `push`: adiciona um item para o proprietário especificado.
- `is_empty` / `len`: verifica se a fila está vazia e obtém a quantidade real de itens.
- `retain_other`：Descarta os itens do proprietário especificado, mantendo os itens de outros loops na mesma thread, para uso durante o fechamento do loop.
- `drain_with`：Remove toda a fila e executa o callback em cada item dos proprietários ativos; dentro do callback, é possível fazer `push` novamente, e os novos itens ficam para a próxima rodada.
- `take_all`：Remove todos os itens (incluindo os cujos proprietários já expiraram).

### Tabela de hooks fracos

`WeakHookList<T: ?Sized>` registra hooks com `Weak`, suporta `Weak<dyn Trait>` e não estende a vida útil do proprietário; o buffer de handles fortes é reutilizado entre rodadas e só é liberado quando a lista está vazia e a capacidade excede `IDLE_CAP` (8).

- `new`：Cria uma tabela vazia sem alocação.
- `register` / `register_rc`：registram respectivamente a partir de `Weak<T>` ou `&Rc<T>`.
- `is_empty` / `len`：quantidade de registros, incluindo os já expirados.
- `take_live` / `give_back`: promove o hook ativo para o buffer temporário e o devolve após o empréstimo; o callback pode reentrar no loop com segurança entre essas duas etapas.
- `drain_with`: conclui internamente a promoção, a execução e a devolução; o callback não pode reentrar durante esse período.
- `has_reclaim` (exige `T: ReclaimHook`): indica se algum hook ativo ainda retém memória recuperável, para que o loop de ociosidade decida se continua a agendar a recuperação.
- `has_idle_capacity` / `reclaim_idle`: informa e libera o excesso de buffer de acordo com `IDLE_CAP`; `has_idle_capacity_with` e `reclaim_idle_with` aceitam um limiar personalizado.
- `clear`: descarta todos os hooks e buffers.

### Chaves de prontidão

`ReadyKey` é composta por `idx` e `r#gen`; `encode` / `decode` realizam a conversão entre uma palavra de 64 bits e a chave, constituindo a ABI compartilhada pelo `udata` do epoll, pelo `udata` do kqueue e pela chave de conclusão.

- `new`: empacota o índice do slot e o código de geração.
- `encode` / `decode`: realizam a conversão entre `u64` e a chave, com o código de geração posicionado nos 32 bits superiores.
- `GEN_MAX`: limite máximo do código de geração (2³¹ − 1); ao atingi-lo, o valor reinicia em 1 e as entregas continuam, sem desativar os slots.
- `READY_PER_SEG`: 64 slots de prontidão por segmento, para uso quando o backend aloca seu próprio array de slots.

`SignalTable` armazena os slots de assinatura de sinais; `open` / `release` / `poll_next` / `clear_waker` usam uniformemente um `ReadyKey` de 8 bytes; `release` realiza a verificação e a liberação em uma única busca; `poll_next` primeiro entrega os sinais em cache, depois os erros, e por fim registra o despertador e retorna `Pending`.

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }
