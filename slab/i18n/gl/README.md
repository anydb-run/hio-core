# hio_slab

Capa base de baixa memoria do tempo de execución de hio; proporciona á bucle de eventos dun único núcleo cadeas de espera invasivas, ranuras en tránsito xestionadas por páxinas, chaves de

As chamadas de sistema de tipo completación manteñen o búfer e as estruturas da plataforma ata o retorno, pero a tarefa pode cancelarse antes; o planificador debe baleirar os activadores por orde de chegada primeira-saída primeira e deixar no espazo de usuario os eventos de flanco que o núcleo só notifica unha vez. Todas estas estruturas pertencen só a un núcleo e non se comparten entre fíos.

## Avaliación de rendemento

${ ./bench.md }

## Características principais

- Cadea de espera intrusiva: `LinkNode` ocupa 16 bytes e localízase mediante punteiros anterior e seguinte e un desprazamento fixo; a lista non posúe os elementos, `DrainGuard` usa un sentinela para implementar un baleirado FIFO seguro fronte a reentrada, e os retornos de chamada poden seguir encolando despois do sentinela.
- Slot en voo: `InFlightSlot` ten exactamente 64 bytes, `SlotCtx` está no desprazamento 0, e a estrutura de superposición da plataforma pode entregar directamente ao núcleo o enderezo do slot.
- Carga útil orfa: ao cancelar, as cargas útiles de tamaño non superior a 24 bytes e aliñamento non superior a 8 bytes gárdanse en liña, e o resto gárdase en caixa; ambas se liberan só cando chega a completación, e a destrución segue a cargo do núcleo propietario.
- Placa paginada: cada páxina ten 4 KB e admite 64 ranuras; `hio_trait::BitDir` integra o primeiro x do mapa de bits e usa unha chamada a `trailing_zeros` para localizar a páxina baleira e a ranura baleira.
- Recuperación adaptativa: `PagedSlab::reclaim_idle` usa `hio_trait::EwmaWatermark` para estimar o número de ranuras activas e só libera as páxinas cuxa máscara está completamente chea.
- Prevención de ABA: ao reciclar páxinas, avánzase `gen_floor` segundo as regras de rebordamento; as páxinas novas comezan co código actualizado, polo que as completacións atrasadas non coinciden con ranuras reutilizadas.
- Táboa de ranuras densa por xeracións: `GenSlab<T>` almacena valores de forma densa mediante `entry_li`; os índices baleiros encadean a propia ranura baleira como lista enlazada, e cando a carga útil é `u64`, cada ranura ocupa só 16 bytes; a resolución por clave é O(1). `iter` / `iter_mut` permiten iterar coa clave; ao chegar o código ao seu límite, reborda a 1, polo que as ranuras sempre poden reutilizarse. `reset` / `drain` conservan para cada índice unha próxima xeración independente, e as claves antigas quedan invalidadas durante a reconstrución.
- Táboa de ranuras plana: `Slab<T>` utiliza índices `u32` para o enderezamento, os valores guárdanse
- Táboa de ganchos débiles: `WeakHookList<T>` promove os ganchos débiles a un búfer de manípulos fortes reutilizables; nas xeracións estables non se realizan asignacións; `take_live` / `give_back` permiten executar as devolucións de chamada fóra do préstamo, e `has_reclaim` permite ao bucle de ociosidade determinar se aínda debe activar o despertar.
- Gardián de recuperación do búfer: `RawGuard` e os distintos gardiáns tipados están en `hio_trait` e reconstrúen a ficha ao destruírse ou restaurarse explicitamente; a propia táboa de ranuras non depende da implementación do contrato do búfer.
- Cola de traballo diferido: `DeferQueue<O, T>` usa `RefCell` para gardar os elementos pendentes de execución do núcleo actual; se o manípulo se destrúe mentres o bucle está prestado, o traballo de liberación adíase á seguinte xeración; para baleirala, extráese primeiro a cola enteira, e as devolucións de chamada poden reinserirse na cola.
- Chave de listaxe: `ReadyKey` comprime o índice da ranura e o identificador nunha palabra de 64 bits; `encode` / `decode` son a ABI compartida polo `udata` de epoll, o `udata` de kqueue e a chave de finalización; `GEN_MAX` e `READY_PER_SEG` fixan o límite superior dos identificadores e o número de ranuras por segmento.
- Táboa de ranuras de sinais: `SignalTable` reutiliza ranuras mediante `ReadyKey` de 8 bytes, mantén por núcleo a contaxe de arm por tipo de sinal e almacena en caché os sinais pendentes de entrega, os erros e os activadores; a liberación só require unha busca.
- Base portátil: compílase con `#![no_std]` + `alloc` e, agás `hio_trait`, non se introduce ningún tipo de bloqueo, atómico ou compartido entre núcleos; só Unix e Windows usan asignacións da plataforma e reserva de memoria virtual; os destinos sen sistema operativo recurren ao asignador global.
- Táboa de ranuras xeracional por páxinas: `PagedGenSlab<T>` almacena calquera valor `T` nun `[MaybeUninit<T>; 64]`, cun mapa de bits de ocupación `occ` de 64 bits e un mapa de bits de niveis `hole` (`BitDir`), evitando o sobrecoste do discriminador de `Option<T>`; `reclaim_idle` comparte con `PagedSlab` o nivel de auga EWMA, de modo que, tras cargas repentinas, consérvanse as páxinas en vez de activalas e desactivalas repetidamente.
- Disposición en tempo de compilación: as estruturas clave fixan o tamaño en bytes e o aliñamento con `assert_size!` e `assert_align!`.

## Control por características

- `std` (predeterminado): só retransmite `hio_trait/std`; o comportamento de compilación do anfitrión non cambia.
- Tras desactivar a característica predeterminada, a crate compílase con `#![no_std]` + `alloc` e pode reutilizarse en `target_os = "none"`; a reserva de memoria virtual da plataforma red

## Disposición dos ficheiros

- `src/lib.rs`: exportación de módulos; os tipos públicos impórtanse todos desde a raíz do crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` e `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` de 64 bytes, clave de xeración e contexto de carga útil orfa.
- `src/paged.rs`: páxinas de 4KB, mapas de bits de dous niveis e recuperación a nivel de páxina.
- `src/paged_gen.rs`: táboa de ranuras de xeracións paginadas de 64 ranuras `[MaybeUninit<T>; 64]` `PagedGenSlab<T>` e `SlabKey`.
- `src/gen_slab.rs`: táboa de ranuras densa de xeracións `GenSlab<T>`.
- `src/slab.rs`: táboa de ranuras plana `Slab<T>` con direccionamento por índice `u32`.
- `src/defer.rs`: cola de traballo diferido deste núcleo `DeferQueue` e comprobación de propietario `DeferOwner`.
- `src/weak_hook.rs`: táboa de ganchos débiles `WeakHookList` e limiar de capacidade baleira `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` e `READY_PER_SEG`.
- `src/signal.rs`: táboa de ranuras de subscrición de sinais `SignalTable` e resultados de sondeo `SignalPoll`.
- `src/waker.rs`: activador de ranura única `WakerSlot`, que mediante o `Cell<Option<Waker>>` totalmente seguro permite aos nós de espera na pila substituír e recuperar o activador fóra do préstamo.
- `src/weak_hook.rs`: rexistro de ganchos débiles `WeakHookList<T>`, compatible coa poda, o baleirado e a recuperación da capacidade baleira.
- `examples/slab_basic.rs`: demostración completa e executábel.

## Uso e interface

```rust
//! Demostración dos compoñentes básicos de `hio_slab`: cadeas de espera intrusivas e ranuras en tránsito paginadas.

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

/// Limite de órfans integrados cuxa carga supera os 24 bytes, feito `!Send` mediante `Rc`.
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

/// Esperador cun nó de enlace integrado nun desprazamento fixo.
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

// SEGURIDADE: `node` mantén ese desprazamento de bytes durante toda a vida de `Waiter`,
// e cada esperador enlazado está nun `Box` fixo, sen movemento.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Cadea intrusiva: os esperadores fixos entran pola cola, os gardiáns baleiran en orde FIFO,
  // e ao destruír, retírase o centinela da cadea.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SEGURIDADE: os esperadores empaquetados permanecen fixos durante todo o baleirado,
    // e só se enlazan unha vez nesta cadea.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SEGURIDADE: o centinela permanece fixo mentres o gardián vive, inicialmente non enlazado,
  // e ao destruírse o gardián, a lista non está empréstadase.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SEGURIDADE: o esperador extraído segue sendo posuído por `waiter_li`, cuxa vida é máis longa ca a do bucle,
    // e manténo fixo.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Ranuras en tránsito: a ranura independente demostra `arm`; a táboa de ranuras paginadas emite claves con protección de xeración,
  // e recupera as páxinas completamente baleiras.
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

  // O future descartado entrega unha carga maior ca o buffer en liña. A fenda empaquétao,
  // Só se libera cando chega a completación do núcleo.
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

Para unha demostración completa, ver [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs)。

## Interface

### Lista encadeada intrusiva

`LinkTarget` indica o desprazamento en bytes `NODE_OFFSET` do `LinkNode` incorporado; unha vez que un valor entra na lista debe manter un enderezo fixo, e a demostración consegue isto cun `Box` fixado (pin).

`IntrusiveList<T>` non posúe os elementos, só reescribe os punteiros dos nodos.

- `new` / `is_empty`: crear unha lista baleira e comprobar se está baleira.
- `push_back` / `push_front`: engadir á cola ou á cabeza da lista; o chamador garante que o destino é fixo e que non está encadeado noutra lista.
- `peek_front`: le o obxectivo na cabeca da cadea sen desligalo.
- `pop_front` / `pop_back`: desencadear e devolver o destino.
- `remove`: desencadear un destino especificado en tempo constante; se non está na lista, devolve `false`.
- `detach_all`: tomar toda a lista en tempo constante e deixar baleira a lista orixinal.

`DrainGuard::new` coloca un sentinela na cola da lista, e `pop_next` devolve sucesivamente os elementos anteriores ao sentinela; cando o garda se destrúe, retírase o sentinela. Durante o baleirado, os retornos de chamada só poden usar `push_back` ou `remove`; os elementos novos quedan despois do sentinela e non alongan esta quenda.

### Slots en voo

`SlotState` é `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` e `OrphanNotif`.

`InFlightSlot` ten un tamaño fixo de 64 bytes, e o estado e a marca de orfo van comprimidos no mesmo byte.

- `new`: crea un slot libre coa xeración especificada.
- `arm`: o slot pasa de libre a `Submitted` e rexistra o tipo de operación e as marcas auxiliares.
- `register_waker` / `complete` / `complete_notif`: rexistrar o espertador e aplicar a completación; nas operacións en dúas fases, primeiro entrase en `PendingNotif` e, cando chega a segunda fase de completación, só entón se esperta.
- `take_result`: despois da completación, extrae o código de resultado e o indicador de completación.
- `abandon`: entrega a carga cando a tarefa se descarta; as cargas de tamaño non superior a 24 bytes e aliñamento non superior a 8 bytes gárdanse en liña, o resto empaquétase e só se destrúe cando chega a completación. Devolve `(liberable de inmediato, waker aparcado)`; o waker devólvese ao chamante para destruílo fóra do préstamo.
- `abandon_keep_ctx`: cando o núcleo aínda retén a estrutura de superposición de contexto, só cambia o estado sen escribir a carga; devolve igualmente `(liberable de inmediato, waker aparcado)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: ler o estado, as marcas e a xeración.
- `ctx_raw_ptr` / `raw_ctx_ptr`: obtén o enderezo bruto do contexto; `gen_raw` le o número de xeración sen formar unha referencia.

`SlotCtx` é unha unión de 32 bytes, e o desprazamento 0 coincide co enderezo da fenda. A escritura da carga, a destrución e a vista de superposición da plataforma fánse todas internamente en `InFlightSlot`.

- `is_inline`: determina se a carga se pode gardar en liña.

`SlotKey` componse de `idx` e `r#gen`; `encode` / `decode` converten entre unha palabra de 64 bits e a clave. `CompleteAction` é `None`, `Wake` e `ReleaseSlot`.

### Lousa paginada

`PagedSlab` xestiona 64 slots en voo con páxinas de 4KB, `SLOT_PER_PAGE` é o número de slots por páxina, `Page` é o tipo de disposición da páxina, e as asercións en tempo de compilación fixan 4096 bytes e aliñamento 4096.

- `new` / `with_min_keep_page`: crear a táboa e estabelecer o número mínimo de páxinas que se conservan.
- `alloc` / `free` / `free_take_waker`: asigna unha fenda cargada e devolve a chave, ou libera por chave; o camiño de cancelación usa `free_take_waker` para recuperar o waker aparcado e destruílo fóra do préstamo. Tras a liberación, o número de xeración avanza por rebobinado e a fenda sempre volta ao mapa de bits de libres.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: obter por clave un punteiro bruto, unha vista compartida ou unha vista exclusiva; as claves caducadas devolven `None`.
- `reclaim_idle`: recibe un reloxo monótono en nanosegundos, libera páxinas completamente baleiras segundo o obxectivo EWMA e devolve o número de páxinas.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: número de fendas activas, número de páxinas activas e inicio do número de xeración das novas páxinas.

### Táboa de fendas de obxectos xeracionais por páxinas

`PagedGenSlab<T>` xestiona calquera obxecto `T` mediante `[MaybeUninit<T>; 64]` xunto co mapa de bits `occ`, a garda de destrución de `Page::drop` e o mapa de bits xerárquico `hole` (`BitDir`), e coa recuperación a nivel de páxina libéranse automaticamente as páxinas totalmente baleiras.

- `new`: crea unha táboa baleira.
- `insert` / `try_insert_with`: asigna unha fenda e xera unha chave de protección xeracional `SlabKey`; a segunda soporta ligar recursos externos cunha chave preestablecida durante a construción e revogación sen fugas en caso de fallo.
- `remove` / `get` / `get_mut`: despois de comprobar a xeración pola chave, extrae ou presta o valor; unha chave de xeración obsoleta devolve `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: libera páxinas totalmente baleiras que superan a demanda suavizada segundo o nivel EWMA, avanza `gen_floor` segundo a regra de rebobinado para evitar o problema ABA; a segunda notifica ademais ao chamante os subíndices das páxinas devoltas.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: percorre valores activos, consulta a magnitude e o número de páxinas subxacentes.

### Táboa de fendas xeracional densa

`GenSlab<T>` almacena valores densamente por subíndice; os índices libres enlázanse na propia fenda baleira e a consulta fai só unha comprobación do límite de xeración e unha comparación de estado.

- `new` / `with_gen` / `with_gen_max`: crea a táboa; permite establecer o límite inferior de xeración ou o límite de rebobinado para fendas novas; se o límite inferior ou superior non está dentro de `1..=GEN_MAX` ou se o inferior supera o superior, panica no punto de chamada; as chamadas con constantes dan erro en tempo de compilación.
- `insert` / `remove`: inserta e devolve o valor e a chave, ou recupera o valor por chave; cando o número de xeración da chave non coincide, `remove` devolve `None`.
- `get` / `get_mut` / `contains`: resólvense a un valor activo por chave; unha chave caducada ou un subíndice fóra da táboa devolven `None`.
- `iter` / `iter_mut`: percorre valores activos con chave.
- `len` / `is_empty` / `slot_cnt`: cantidade de valores activos, comprobación de baleiro e número de fendas asignadas.
- `reset` / `drain`: baleira e libera o array de fendas e rexistra para cada índice un proximo número de xeración independente (úsose por índice; a cola non reconstruída consérvase ata a reconstrución dese índice); as chaves aína válidas antes da reinicialización invalidanse na primeira reconstrución do índice correspondente.

Cando o número de xeración chega a `GEN_MAX`, rebobina a 1; as fendas son sempre reutilizables e non hai fugas por esgotamento de xeracións.

### Táboa de fendas aplanada

`Slab<T>` almacena valores densamente por subíndice `u32`; os índices libres enlázanse na propia fenda baleira. O manexo non leva número de xeración; a seguridade da reutilización garántese polo recuento de referencias do propio propietario.

- `new`: crea unha táboa baleira.
- `insert` / `remove`: liga o valor e devolve o subíndice, ou recupera o valor por subíndice; un subíndice caducado devolve `None`.
- `get` / `get_mut`: resólvense a un valor activo por subíndice.
- `clear`: libera todos os valores e devolve as fendas ao conxunto de libres.
- `len` / `is_empty` / `slot_cnt`: cantidade de valores activos, comprobación de baleiro e número de fendas asignadas.

### Cola de tarefas adiadas

`DeferOwner` determina o propietario de cada elemento da cola: `Weak<T>` invalidase cando o recuento forte chega a cero, `Rc<T>` está sempre vivo, `()` indica que non se distingue propietario; `is_alive` / `same_owner` úsanse para poda e baleirado.

`DeferQueue<O, T>` almacena `(propietario, elemento)` e espella o estado de non baleiro mediante `Cell<bool>`; a comprobación de baleiro non presta a cola.

- `new`: crea unha cola baleira sen asignación.
- `push`: engade un elemento para o propietario indicado.
- `is_empty` / `len`: se a cola está baleira e o número real de elementos.
- `retain_other`: descarta os elementos do propietario indicado e conserva os elementos doutros bucles no mesmo fío, para o peche do bucle.
- `drain_with`: retira a cola integrais e executa o callback elemento a elemento para os propietarios vivos; dentro do callback pode chamarse `push` de novo e os novos elementos quedan para a seguinte rolda.
- `take_all`: retira todos os elementos (incluíndo os cuxo propietario caducou).

### Táboa de ganchos débiles

`WeakHookList<T: ?Sized>` rexistra ganchos mediante `Weak` e soporta `Weak<dyn Trait>`; non prolonga a vida do propietario. O buffer de manexos fortes reutilízase entre roldas e só se libera cando a lista está baleira e a capacidade supera `IDLE_CAP` (8).

- `new`: crea unha táboa baleira sen asignación.
- `register` / `register_rc`: rexistran desde `Weak<T>` ou `&Rc<T>` respectivamente.
- `is_empty` / `len`: cantidade rexistrada, incluíndo elementos caducados.
- `take_live` / `give_back`：ascende os ganchos activos ao búfer temporal e devólveos ao rematar o préstamo; a función de retorno pode reentrar de maneira segura no bucle entre estes dous pasos.
- `drain_with`：realiza internamente a ascensión, a execución e a devolución; non se permite reentrar durante a función de retorno.
- `has_reclaim` (esixe `T: ReclaimHook`): algún gancho activo aínda conserva memoria recuperable, para que o bucle de inactividade decida se continúa programando a recuperación.
- `has_idle_capacity` / `reclaim_idle`: informa e libera o exceso de búfer segundo `IDLE_CAP`; `has_idle_capacity_with` e `reclaim_idle_with` aceptan un limiar personalizado.
- `clear`: descarta todos os ganchos e búferes.

### Claves de preparación

`ReadyKey` compónse de `idx` e `r#gen`; `encode` / `decode` realizan a conversión entre unha palabra de 64 bits e a clave, e constitúen a ABI compartida por `udata` de epoll, `udata` de kqueue e as claves de finalización.

- `new`: empaqueta o índice da ranhura e a xeración.
- `encode` / `decode`: realizan a conversión entre `u64` e a clave, sitúan a xeración nos 32 bits superiores.
- `GEN_MAX`: límite superior da xeración (2³¹ − 1); ao alcanzalo, rebórrase a 1 e continúan as entregas, a ranhura non se inactiva.
- `READY_PER_SEG`: 64 ranhuras de preparación por segmento, destinadas ao uso dos backend que distribúan por si mesmos os arrays de ranhuras.

`SignalTable` almacena as ranhuras de subscrición de sinais; `open` / `release` / `poll_next` / `clear_waker` empregan uniformemente un `ReadyKey` de 8 bytes; `release` efectúa nunha soa busca a verificación e a liberación, `poll_next` entrega primeiro os sinais en caché, despois os erros e, finalmente, rexistra o despertador e retorna `Pending`.

## Detalles da avaliación de rendemento

${ ./bench/detail.md }
