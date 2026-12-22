# hio_slab

Capa base de baja memoria del tiempo de ejecución de hio, que proporciona una cadena de espera intrusiva para el bucle de eventos de un solo núcleo, ranuras en tránsito gestionadas por paginación, claves de listo compartidas en el backend de flanco y una tabla de ranuras de suscripción a señales.

Las llamadas al sistema de tipo completado retienen el búfer y la estructura de la plataforma hasta el retorno, pero la tarea puede cancelarse antes; el planificador también debe vaciar los despertadores en orden FIFO y dejar en el lado de usuario los eventos de flanco que el núcleo solo informa una vez. Todas estas estructuras pertenecen exclusivamente a un solo núcleo y no se comparten entre hilos.

## Evaluación del rendimiento

${ ./bench.md }

## Características principales

- Lista de espera intrusiva: `LinkNode` ocupa 16 bytes y se localiza mediante los punteros anterior y posterior y un desplazamiento fijo; la lista no posee los elementos, `DrainGuard` utiliza un centinela para vaciarla en orden FIFO de forma segura frente a la reentrada, y las devoluciones de llamada pueden seguir encolando elementos después del centinela.
- Ranuras en curso: `InFlightSlot` ocupa exactamente 64 bytes, `SlotCtx` está en el desplazamiento 0 y la estructura superpuesta de la plataforma puede entregar la dirección de la ranura directamente al kernel.
- Cargas útiles huérfanas: al cancelar, las cargas útiles de tamaño no superior a 24 bytes y alineación no superior a 8 bytes se almacenan en línea; el resto se asigna en el montón. Ambas se liberan solo cuando llega la finalización y la destrucción sigue realizándose en el núcleo propietario.
- Placas paginadas: cada página tiene 4 KB y alberga 64 ranuras; `hio_trait::BitDir` incluye el primer mapa de bits de forma inline y utiliza una sola llamada a `trailing_zeros` para encontrar la página vacía y la ranura libre.
- Reclamación adaptativa: `PagedSlab::reclaim_idle` usa `hio_trait::EwmaWatermark` para estimar el número de ranuras activas y solo libera las páginas cuya máscara está completamente llena.
- Prevención de ABA: al reclamar páginas, `gen_floor` se avanza según la regla de desbordamiento; las nuevas páginas parten del código actualizado, de modo que los completados tardíos no caen en ranuras reutilizadas.
- Tabla de ranuras densa por generaciones: `GenSlab<T>` almacena valores de forma densa mediante `entry_li`; los índices libres se encadenan en las propias ranuras vacías y, con una carga de `u64`, cada ranura ocupa solo 16 bytes. El acceso por clave es O(1). `iter` / `iter_mut` recorren con clave; al alcanzar el código máximo se desborda a 1, las ranuras siempre son reutilizables, y `reset` / `drain` conservan una próxima generación independiente por índice; al reconstruir, las claves antiguas quedan invalidadas.
- Tabla de ranuras plana: `Slab<T>` usa índices de `u32` para direccionar, los valores se almacenan de forma contigua, los índices libres se encadenan en las propias ranuras vacías y las inserciones reutilizan el hueco más reciente. Los manejadores no llevan código y se entregan al propietario ya protegido por un contador de referencias; en estado estable no se realizan asignaciones.
- Tabla de ganchos débiles: `WeakHookList<T>` actualiza los ganchos débiles a un búfer de manejadores fuertes reutilizable, sin asignar en el estado estable; `take_live` / `give_back` permite que los callbacks se ejecuten fuera del préstamo, y `has_reclaim` indica al bucle de inactividad si aún debe despertar.
- Guardias de recuperación de búfer: `RawGuard` y los guardias tipados se encuentran en `hio_trait` y reconstruyen el token durante la destrucción o la restauración explícita; la propia tabla de ranuras no depende de la implementación del contrato de búfer.
- Cola de trabajo diferido: `DeferQueue<O, T>` almacena con `RefCell` los elementos pendientes de ejecución en el núcleo; cuando se destruye un manejador durante el préstamo en el bucle, el trabajo de liberación se pospone a la siguiente ronda; al vaciarla, primero se extrae la cola completa y los callbacks pueden volver a encolarse de forma reentrante.
- Clave de listo: `ReadyKey` comprime el índice de la ranura y el identificador en una palabra de 64 bits; `encode` / `decode` comparten la ABI con `udata` de epoll, `udata` de kqueue y las claves de finalización; `GEN_MAX` y `READY_PER_SEG` fijan el límite superior de identificadores y el número de ranuras por segmento.
- Tabla de ranuras de señales: `SignalTable` reutiliza las ranuras mediante `ReadyKey` de 8 bytes, mantiene por núcleo el recuento de ARM por tipo de señal y almacena en caché las señales pendientes de entrega, los errores y los despertadores; la liberación solo requiere una búsqueda.
- Base portátil: se compila con `#![no_std]` + `alloc` y, salvo `hio_trait`, no introduce ningún tipo de bloqueo, atómico o compartido entre núcleos; solo Unix y Windows utilizan la asignación de la plataforma y la reserva de memoria virtual; los objetivos sin sistema operativo recurren al asignador global.
- Tabla de ranuras generacional paginada: `PagedGenSlab<T>` almacena cualquier valor `T` mediante `[MaybeUninit<T>; 64]`, un mapa de bits de ocupación de 64 bits `occ` y un mapa de bits jerárquico `hole` (`BitDir`), eliminando el coste del discriminador de `Option<T>`; `reclaim_idle` comparte con `PagedSlab` el umbral EWMA y, tras cargas repentinas, conserva las páginas en lugar de activarlas y desactivarlas repetidamente.
- Disposición en tiempo de compilación: `assert_size!` y `assert_align!` fijan el tamaño en bytes y la alineación de las estructuras clave.

## Control de características

- `std` (predeterminado): solo retransmite `hio_trait/std`, sin alterar el comportamiento de compilación del anfitrión.
- Tras desactivar la característica predeterminada, el crate se compila con `#![no_std]` + `alloc` y puede reutilizarse en `target_os = "none"`; la reserva de memoria virtual de la plataforma retrocede al asignador global.

## Disposición de los archivos

- `src/lib.rs`: exportaciones de módulos; todos los tipos públicos se importan desde la raíz del crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` y `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` de 64 bytes, claves de generación y contexto de carga útil huérfana.
- `src/paged.rs`: páginas de 4 KB, mapa de bits de dos niveles y recuperación a nivel de página.
- `src/paged_gen.rs`: tabla de ranuras generacionales paginadas de 64 ranuras `[MaybeUninit<T>; 64]` `PagedGenSlab<T>` y `SlabKey`.
- `src/gen_slab.rs`: tabla de ranuras densas generacionales `GenSlab<T>`.
- `src/slab.rs`: tabla de ranuras plana `Slab<T>` indexada por `u32`.
- `src/defer.rs`: cola de trabajo diferido del núcleo actual `DeferQueue` y determinación de propietario `DeferOwner`.
- `src/weak_hook.rs`: lista de ganchos débiles `WeakHookList` y umbral de capacidad ociosa `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` y `READY_PER_SEG`.
- `src/signal.rs`: tabla de ranuras de suscripción a señales `SignalTable` y resultado de sondeo `SignalPoll`.
- `src/waker.rs`: despertador de ranura única `WakerSlot` que, mediante un `Cell<Option<Waker>>` completamente seguro, permite a los nodos de espera en pila sustituir y recuperar el despertador fuera del préstamo.
- `src/weak_hook.rs`: registro de ganchos débiles `WeakHookList<T>` con soporte para poda, vaciado y recuperación de capacidad ociosa.
- `examples/slab_basic.rs`: demostración completa y ejecutable.

## Uso e interfaces

```rust
//! Ejercicio de los componentes básicos de `hio_slab`: cadena de espera intrusiva y ranuras en tránsito paginadas.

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

/// Límite de huérfanos en línea con carga superior a 24 bytes; se hace `!Send` mediante `Rc`.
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

/// Esperador que incrusta un nodo enlazado en un desplazamiento fijo.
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

// SAFETY: durante toda la vida de `Waiter`, `node` mantiene dicho desplazamiento de byte,
// y cada esperador enlazado se coloca en un `Box` fijo, sin moverse.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Cadena intrusiva: los esperadores fijos se encolan desde la cola; el guardián la drena en orden FIFO,
  // y al destruir, se retira el centinela de la cadena.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: el esperador encajado permanece fijo durante todo el vaciado,
    // y solo se enlaza a esta cadena una vez.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: el centinela permanece fijo mientras el guardián esté vivo, inicialmente no enlazado,
  // y la lista enlazada no está prestada al destruir el guardián.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: El esperador expulsado sigue siendo retenido por `waiter_li`, cuyo ciclo de vida es más largo que el del bucle,
    // y lo mantiene fijo.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Ranuras en tránsito: la ranura independiente demuestra `arm`; la tabla de ranuras paginadas emite claves con protección generacional,
  // y recupera las páginas totalmente libres.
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

  // Un future descartado entrega una carga útil mayor que el búfer inline. El slot la empaqueta,
  // y solo la libera cuando llega la finalización del kernel.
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

Para una demostración completa, véase [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Interfaz

### Lista intrusiva

`LinkTarget` indica el desplazamiento en bytes `NODE_OFFSET` del `LinkNode` incrustado; una vez enlazado, el valor debe mantener una dirección fija, lo que la demostración consigue con `Box` y pin.

`IntrusiveList<T>` no posee los elementos, solo modifica los punteros de los nodos.

- `new` / `is_empty`: crear una lista vacía y comprobar si está vacía.
- `push_back` / `push_front`: enlazar al final o al principio; el llamador garantiza que el destino está fijado y no está enlazado a otra lista.
- `peek_front`: lee el objetivo al inicio de la cadena sin extraerlo.
- `pop_front` / `pop_back`: desenlazar y devolver el destino.
- `remove`: retira el destino especificado en tiempo constante y devuelve `false` si no está enlazado.
- `detach_all`: toma toda la lista en tiempo constante y deja vacía la lista original.

`DrainGuard::new` coloca un centinela al final de la lista y `pop_next` devuelve sucesivamente los elementos anteriores al centinela; al destruirse el guardia, se retira el centinela. Durante el vaciado, las devoluciones de llamada solo pueden usar `push_back` o `remove`; los elementos nuevos quedan después del centinela y no prolongan la ronda actual.

### Ranuras en curso

`SlotState` puede ser `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` u `OrphanNotif`.

`InFlightSlot` tiene un tamaño fijo de 64 bytes, con el estado y la marca de huérfana comprimidos en el mismo byte.

- `new`: crea una ranura libre con la generación especificada.
- `arm`: la ranura pasa de libre a `Submitted` y registra el tipo de operación y las marcas auxiliares.
- `register_waker` / `complete` / `complete_notif`: registran el waker y aplican la finalización; las operaciones en dos fases pasan primero a `PendingNotif` y se despiertan al completarse la segunda fase.
- `take_result`: extrae el código de resultado y las marcas de finalización una vez completada la operación.
- `abandon`: transfiere la carga útil cuando se descarta la tarea; las cargas de hasta 24 bytes y con alineación de hasta 8 bytes se almacenan inline, el resto se empaqueta y solo se destruye al llegar la finalización. Devuelve `(liberable_inmediatamente, despertador_pausado)`; el despertador se devuelve al llamador para su destrucción fuera del préstamo.
- `abandon_keep_ctx`: cuando el kernel aún conserva la estructura de contexto de cobertura, solo modifica el estado sin escribir en la carga útil; también devuelve `(liberable_inmediatamente, despertador_pausado)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: leen el estado, las marcas y la generación.
- `ctx_raw_ptr` / `raw_ctx_ptr`: obtienen la dirección bruta del contexto; `gen_raw` lee el número de generación sin formar una referencia.

`SlotCtx` es una unión de 32 bytes cuyo desplazamiento 0 coincide con la dirección del slot. La escritura de la carga útil, su destrucción y la vista de cobertura de la plataforma se gestionan íntegramente desde el interior de `InFlightSlot`.

- `is_inline`: determina si la carga útil puede almacenarse inline.

`SlotKey` está formada por `idx` y `r#gen`; `encode` / `decode` convierten entre una palabra de 64 bits y la clave. `CompleteAction` puede ser `None`, `Wake` o `ReleaseSlot`.

### Slab paginado

`PagedSlab` gestiona 64 ranuras en curso en páginas de 4 KB; `SLOT_PER_PAGE` es el número de ranuras por página y `Page` es el tipo de disposición de página, con aserciones en tiempo de compilación de 4096 bytes de tamaño y una alineación de 4096.

- `new` / `with_min_keep_page`: crean la tabla y establecen el número mínimo de páginas que deben conservarse.
- `alloc` / `free` / `free_take_waker`: asigna un slot ya cargado y devuelve su clave, o lo libera mediante la clave; en la ruta de cancelación, `free_take_waker` recupera el despertador pausado para destruirlo fuera del préstamo. Tras la liberación, el número de generación avanza por rebobinado y el slot siempre vuelve al mapa de bits de espacios libres.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: obtienen mediante la clave un puntero sin procesar, una vista compartida o una vista exclusiva; las claves obsoletas devuelven `None`.
- `reclaim_idle`: recibe un reloj monotónico en nanosegundos, libera páginas completamente vacías según el objetivo de la EWMA y devuelve el número de páginas.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: número de slots activos, número de páginas activas y punto de partida de la generación de nuevas páginas.

### Tabla de slots de objetos generacionales paginados

`PagedGenSlab<T>` gestiona objetos arbitrarios `T` mediante `[MaybeUninit<T>; 64]` junto con el mapa de bits `occ`, el guardián de destrucción `Page::drop` y el mapa de bits jerárquico `hole` (`BitDir`); además, libera automáticamente las páginas completamente vacías durante la recolección a nivel de página.

- `new`: crea una tabla vacía.
- `insert` / `try_insert_with`: asigna un slot y genera una clave de protección generacional `SlabKey`; esta última permite vincular recursos externos a una clave predefinida durante la construcción y revertir la operación sin fugas en caso de fallo.
- `remove` / `get` / `get_mut`: tras verificar la generación mediante la clave, elimina o toma prestado el valor; las claves de generaciones anteriores devuelven `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: libera las páginas completamente vacías que superan la demanda suavizada según el EWMA y avanza `gen_floor` siguiendo las reglas de rebobinado para evitar el problema ABA; la segunda variante además notifica al llamador los índices de las páginas devueltas.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: recorre los valores activos y consulta la escala, la capacidad y el número de páginas subyacentes.

### Tabla de slots densa por generaciones

`GenSlab<T>` almacena los valores de forma densa según su índice; los índices libres se encadenan entre los propios slots vacíos, y la búsqueda solo realiza una comprobación del límite de generación y una comparación de estado.

- `new` / `with_gen` / `with_gen_max`: crea una tabla y permite establecer el límite inferior generacional de los nuevos slots o su límite de rebobinado; si el límite inferior o superior no está en `1..=GEN_MAX`, o si el inferior supera al superior, se produce un panic en el punto de llamada; en llamadas constantes, el error se detecta en tiempo de compilación.
- `insert` / `remove`: inserta un valor y devuelve su clave, o recupera el valor mediante la clave; si la generación de la clave no coincide, `remove` devuelve `None`.
- `get` / `get_mut` / `contains`: resuelve una clave hasta un valor activo; tanto las claves caducadas como los índices fuera de la tabla devuelven `None`.
- `iter` / `iter_mut`: recorre los valores activos junto con sus claves.
- `len` / `is_empty` / `slot_cnt`: número de valores activos, comprobación de vaciedad y cantidad de slots asignados.
- `reset` / `drain`: vacía y libera el array de slots, registrando además para cada índice la siguiente generación independiente (se utiliza la del índice; la cola no reconstruida se conserva hasta que se reconstruya dicho índice). Las claves que seguían siendo válidas antes del reinicio quedan invalidadas en la primera reconstrucción del índice correspondiente.

Cuando la generación alcanza `GEN_MAX`, vuelve a 1; los slots siempre pueden reutilizarse y no se producen fugas por agotamiento de las generaciones.

### Tabla de slots plana

`Slab<T>` almacena los valores de forma densa mediante índices `u32`; los índices libres se encadenan entre los propios slots vacíos. Los manejadores no incluyen generación, y el recuento de referencias del propio propietario garantiza la seguridad al reutilizarlos.

- `new`: crea una tabla vacía.
- `insert` / `remove`: vincula un valor y devuelve su índice, o recupera el valor mediante este; los índices inválidos devuelven `None`.
- `get` / `get_mut`: resuelve un índice hasta un valor activo.
- `clear`: libera todos los valores y devuelve los slots a la lista de espacios libres.
- `len` / `is_empty` / `slot_cnt`: número de valores activos, comprobación de vaciedad y cantidad de slots asignados.

### Cola de trabajo diferida

`DeferOwner` determina a qué propietario pertenece un elemento de la cola: `Weak<T>` queda inválido cuando el recuento de referencias fuertes llega a cero, `Rc<T>` permanece siempre activo y `()` indica que no se distingue entre propietarios; `is_alive` / `same_owner` se utilizan para eliminar y vaciar elementos.

`DeferQueue<O, T>` almacena `(propietario, elemento)` y replica el estado de no vaciedad mediante `Cell<bool>`, de modo que comprobar si está vacía no requiere tomar prestada la cola.

- `new`: crea una cola vacía sin asignar memoria.
- `push`: añade un elemento para el propietario especificado.
- `is_empty` / `len`: comprueba si la cola está vacía y obtiene el número real de elementos.
- `retain_other`: descarta los elementos del propietario especificado y conserva los de otros bucles del mismo hilo, lo que resulta útil al cerrar un bucle.
- `drain_with`: extrae toda la cola y ejecuta una función de devolución de llamada para cada elemento cuyo propietario siga activo; dentro de la devolución de llamada se puede volver a llamar a `push`, y los nuevos elementos quedan para la siguiente iteración.
- `take_all`: extrae todos los elementos, incluidos aquellos cuyos propietarios ya no son válidos.

### Tabla de ganchos débiles

`WeakHookList<T: ?Sized>` registra ganchos mediante `Weak` y admite `Weak<dyn Trait>` sin prolongar la vida del propietario; el búfer de manejadores fuertes se reutiliza entre iteraciones y solo se libera cuando la lista está vacía y su capacidad supera `IDLE_CAP` (8).

- `new`: crea una tabla vacía sin asignar memoria.
- `register` / `register_rc`: registra ganchos desde `Weak<T>` o `&Rc<T>`, respectivamente.
- `is_empty` / `len`: devuelve el número de registros, incluidos los ya inválidos.
- `take_live` / `give_back`: eleva los ganchos activos al búfer temporal y los devuelve al finalizar el préstamo; el callback puede reingresar al bucle de forma segura entre estos dos pasos.
- `drain_with`: completa internamente la elevación, la ejecución y la devolución; durante el callback no se permite reingresar.
- `has_reclaim` (requiere `T: ReclaimHook`): indica si algún gancho activo todavía conserva memoria recuperable, para que el bucle de inactividad decida si continúa programando la recuperación.
- `has_idle_capacity` / `reclaim_idle`: informa y libera el exceso de búfer según `IDLE_CAP`; `has_idle_capacity_with` y `reclaim_idle_with` aceptan un umbral personalizado.
- `clear`: descarta todos los ganchos y búferes.

### Claves de listo

`ReadyKey` se compone de `idx` y `r#gen`; `encode` / `decode` realizan la conversión entre una palabra de 64 bits y la clave, y constituyen la ABI compartida por el `udata` de epoll, el `udata` de kqueue y las claves de finalización.

- `new`: empaqueta el índice de ranura y el identificador.
- `encode` / `decode`: realizan la conversión entre `u64` y la clave, colocando el identificador en los 32 bits superiores.
- `GEN_MAX`: límite superior del identificador (2³¹ − 1); al alcanzarlo, vuelve a 1 y continúa entregando sin retirar la ranura.
- `READY_PER_SEG`: 64 ranuras listas por segmento, para su uso cuando el backend asigne por sí mismo un arreglo de ranuras.

`SignalTable` almacena las ranuras de suscripción a señales; `open` / `release` / `poll_next` / `clear_waker` utilizan uniformemente un `ReadyKey` de 8 bytes; `release` completa la verificación y la liberación con una única búsqueda; `poll_next` primero entrega las señales en caché, luego los errores, y finalmente registra el despertador y devuelve `Pending`.

## Detalles de la evaluación de rendimiento

${ ./bench/detail.md }
