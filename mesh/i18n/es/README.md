# hio_mesh

Capa de comunicación internúcleos del tiempo de ejecución hio, orientada a multinúcleos con memoria compartida y tiempos de ejecución con vínculo a hilo. Mantiene un canal direccional de un único productor y un único consumidor para cada par de núcleos, un buzón al que los productores externos pueden escribir de forma concurrente para cada núcleo, y coordina la activación internúcleos mediante aristas de suspensión.

Sobre los canales y bandejas de entrada se proporcionan tres subsistemas: `SockDispatcher` distribuye los sockets no vinculados recibidos en el lado de escucha hacia los distintos núcleos según la carga; `SpawnHub` crea bandejas de entrada por núcleo y las divide en worker y client, `SpawnClient::spawn_on` envía futuros `!Send` al núcleo especificado para su ejecución; `Sharded<T>` mantiene una instancia de servicio `!Send` en un hilo exclusivo por cada núcleo y ofrece una entrada para llamadas inter-núcleo. `Sharded` utiliza directamente el `SpawnInbox` y el hueco de despertar `WakeSlot` internos de cada fragmento, sin pasar por `SpawnHub` ni `WakeMatrix`. Todas estas rutas solo transfieren propiedad, no comparten estado de tareas.

## Características principales

- Matriz SPSC direccional de asignación perezosa: `MeshSpscMatrix::new(core_cnt, ring_cap)` solo asigna `core_cnt²` encabezados de `CachePad<LazySpscRing<T>>`; los arrays de ranuras se asignan en la primera escritura. Pares direccionales que no se comunican y la diagonal sin uso no ocupan memoria de ranuras. `CachePad` se alinea a 128 bytes en x86_64 y aarch64, de modo que pares direccionales adyacentes no compiten por líneas de caché. La matriz es `!Sync`; `split` extrae un `CoreEndpoint` único por núcleo; el endpoint es `Send` pero `!Sync`, lo que garantiza que cada anillo tenga un único hilo productor y un único hilo consumidor.
- Bandeja de entrada MPSC segmentada sin cajas: `MpscInbox<T>` guarda los valores directamente mediante `hio_queue::MpscSeg<T>`, no asigna memoria antes del primer encolo, el tráfico estable se reutiliza en bloques de 64 ranuras y se conservan dos bloques de respaldo, eliminando el empaquetado por mensaje. Al encolar, primero se ejecuta `pending_cnt.fetch_add(1, Release)` y luego se escribe el valor; la reconsulta en el borde de sueño no omite elementos en proceso de publicación; `try_pop` ejecuta `fetch_sub(1, Release)` tras extraer, y al encontrar un elemento con posición reservada pero no publicado hace retroceso en vez de giro vacío; `trim_spare` devuelve los bloques de respaldo. El manejador de productor `MpscPush<'_, T>` e `InboxTx<T>` implementan `Sync` para admitir escritura compartida por múltiples productores, y `InboxRx<T>` junto con `MpscInbox` ofrecen `recv_async` y `drain_async` sin sondeo mediante el hueco de despertar sin bloqueo de un solo byte `InboxWaker`.
- Activación por arista de suspensión: `CoreWakeGate<R>` coordina ambos lados mediante los cuatro estados `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING` y `CORE_NOTIFIED`; el automatismo reutiliza `hio_queue::SleepGate` y cierra la misma arista de Dekker que el ejecutor y los demás componentes hio. El productor publica primero el mensaje y, tras ejecutar `light_barrier`, lee el estado; solo la estrecha transición `CORE_SLEEPING -> CORE_PENDING` invoca `RemoteWake` para entrar en el kernel, y el backend marca `CORE_NOTIFIED` solo tras aceptarlo. Un productor que coincide con `CORE_PENDING` espera a que esa reclamación se resuelva y no trata una reclamación no entregada como notificada; si la activación falla, la arista retrocede a `CORE_SLEEPING` y el siguiente productor (o un reintento del llamador) reinicia la activación. El consumidor `prepare_sleep` entra primero en estado de suspensión (esta operación incluye una flush de búferes de escritura a nivel de proceso) y luego reconsulta la cola; solo se permite suspender si efectivamente no hay trabajo; tras retornar de la suspensión se invoca `finish_sleep`. `WakeMatrix<R>` guarda una puerta alineada a línea de caché independiente por cada núcleo; puede crearse de forma autónoma con `new` o compartir el `CoreState` del ejecutor mediante `new_with_state`.
- Ejecución remota de `!Send` future: las restricciones de `SpawnClient::spawn_on` son `F: AsyncFnOnce() -> T + Send + 'static` y `T: Send + 'static`; el entorno del cierre y la salida deben cruzar hilos, el future construido dentro del cierre en el núcleo destino puede ser `!Send` y puede retener `Rc`, `Cell`, `RefCell`. El núcleo destino ejecuta el cierre una vez que el hilo entra en `CoreContext` y programa el future con `try_spawn_local`; un panic es capturado y convertido en `MeshError::TaskPanicked`. El resultado se devuelve a través de `RemoteJoinHandle<T>`, un manejador basado en el canal monovalor sin bloqueo `hio_queue::Oneshot`; el núcleo destino publica el resultado sin bloqueo y se puede esperar en el núcleo original, en un tercer núcleo o en un executor externo; descartar el manejador solo libera la espera, no cancela la tarea. La tarea se encola antes de despertarse, por lo que `spawn_on` devuelve `(RemoteJoinHandle<T>, Result<()>)`: la capa externa solo indica que no se encoló y la interna reporta el resultado de despertar la tarea ya encolada. Ante un fallo de despertar se devuelve `MeshError::WakeFailed`, la tarea sigue en la bandeja de entrada, el manejador sigue siendo válido, el llamante reintenta el despertar con `SpawnClient::notify` y luego await el manejador como de costumbre para obtener el resultado, sin necesidad de reenviar y el resultado no se pierde.
- Contenedor de particiones simétricas: `Sharded<T>` construye una instancia de servicio `!Send` en un hilo exclusivo para cada núcleo; `invoke_on` / `invoke_on_all` / `map_reduce` realizan llamadas entre núcleos y agregan resultados; `stop` primero drena las tareas y luego recoge cada partición. `invoke_on` emite un solo despertar: tras escribir la tarea en el `SpawnInbox` de esa partición, el despertador raíz propio de la partición marca el Future destino y despierta el bucle a la vez; el bucle de la partición y la señal de parada comparten el mismo slot de despertar interno sin bloqueo `WakeSlot`; al reemplazar el despertador anterior solo se enlaza la caja vieja a la lista de jubilados y se libera cuando el slot se destruye. Los puntos de entrada de arranque son de tres niveles: `start_with` arranca con un parámetro unidad, `start_with_arg` recibe un parámetro por núcleo, `start_with_enter` instala tras establecer el driver una guarda de entrada que vive hasta la salida del hilo de trabajo, cubriendo `init` y todas las llamadas; `start_with_enter_tick` hace que el executor de la partición reutilice el tictac del temporizador del runtime del llamante. `core_cnt`, `stop` y `stop_blocking` consultan respectivamente el número de particiones y el cierre asíncrono o síncrono.
- Despacho de sockets: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fija el número de núcleos, la capacidad del anillo, la matriz de despertar y la política de selección; `split` entrega un `SockCorePort` por núcleo, junto con `Arc<CoreLoadTable>` y `Arc<WakeMatrix<R>>` compartidos. `CoreLoadTable` es un `AtomicU32` alineado a línea de caché por núcleo; `SelectPolicy::PowerOfTwo` realiza solo dos lecturas relajadas y elige el destino en tiempo constante, `RoundRobin` usa un cursor privado del puerto, `LeastLoaded` escanea linealmente; la fuente aleatoria es `fastrand::Rng`, con semilla proporcionada por el llamante. En cada despacho, primero `OwnedConnGuard::acquire` ocupa el slot de carga del destino; al llenarse el anillo, cancelarse o cerrarse, se revierte automáticamente al destruir el sobre. El núcleo destino obtiene un `AdoptedSock<S>` mediante `try_recv_from` o `drain_inbox`; durante la vida del socket el contador de carga se mantiene, tras liberarse el guardián se decrementa en uno el contador de ese núcleo, volviendo a cero si no quedan otras conexiones. `dispatch_to` entrega directamente al núcleo especificado, `try_recv_envelope_from` recupera un `SockEnvelope<S>` con su guardián; `new_from_remote_li` crea directamente un despachador usando los manejadores de despertar por núcleo, y `load_table` / `wake_gate` / `has_pending` permiten a los hilos de trabajo consultar su estado.

## Disposición de archivos

- `src/lib.rs`: declaraciones de módulos, reexportaciones en la raíz del crate, documentación a nivel de crate y restricciones globales de linter.
- `src/error.rs`: ramas de fallo de `MeshError` y el alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` y el endpoint por núcleo `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` y el mango de productor `MpscPush`.
- `src/wake.rs`: arista de cuatro estados de `CoreWakeGate` y `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` y `RemoteJoinHandle` basado en `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>` es un contenedor de fragmentación simétrica que incluye buzones de entrada por fragmento, ranuras de despertar, el proceso de inicialización, señales de detención y el ciclo de vida de los hilos de trabajo; el límite inferior de la pila de los hilos de trabajo coincide con el del tiempo de ejecución.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` y `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demostración completa de ejecución remota de futuros `!Send` y distribución de sockets por núcleo.

## Uso e interfaz

El siguiente ejemplo completo y ejecutable corresponde a `examples/spawn_dispatch.rs`:

```rust
//! Ejecuta un future `!Send` en un núcleo de trabajo y distribuye sockets entre los núcleos de la malla.

#![expect(
  clippy::disallowed_methods,
  reason = "the example dispatches with real threads and a std mpsc channel"
)]
use std::{
  cell::Cell,
  error::Error,
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::{IoResult, RemoteWake};

/// Núcleo de trabajo que recibe tareas derivadas a distancia.
const SPAWN_CORE: usize = 0;

/// Número de sockets entregados al distribuidor.
const CONN_CNT: usize = 16;

/// Número de núcleos cubiertos por el distribuidor.
const CORE_CNT: usize = 3;

/// Capacidad del anillo: acomoda cada socket distribuido sin revertir por colas llenas.
const RING_CAP: usize = CONN_CNT;

/// Presupuesto de trabajos y tareas que el hilo de trabajo procesa por ronda.
const BUDGET: usize = 32;

/// Socket lineal simulado: no es `Copy`, por lo que se mueve al distribuirlo como un descriptor real.
struct MockUnboundSock {
  /// Identificador único que sustituye al descriptor de archivo.
  fd_id: usize,
}

/// Dirección de par determinista derivada del identificador del socket.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Manejador de activación respaldado por un canal sin límite.
///
/// Una activación emitida entre la reconsulta de suspensión y el bloqueo permanece en la cola, por lo que
/// el hilo de trabajo no se bloqueará en una notificación ya ocurrida.
#[derive(Clone)]
struct ParkWake {
  /// Despierta un hilo de trabajo en espera.
  tx: Sender<()>,
}

impl ParkWake {
  /// Crea el extremo receptor mantenido por el hilo de trabajo y su manejador correspondiente.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Crea un manejador para un núcleo que nunca se bloquea.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Activador local que libera la espera de un hilo bloqueado.
struct ThreadWake {
  /// Hilo bloqueado en `block_on`.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Lanza `fut` en el hilo llamador hasta su finalización.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Drena los trabajos derivados y tareas locales de un solo núcleo hasta que `stop` se establezca.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ejecuta primero los trabajos en cola y, bajo la barrera total de la puerta de suspensión,
    // reconsulta el buzón y la cola local antes de permitir el bloqueo.
    let may_park = worker.run_step(BUDGET, || ctx.has_queued());
    ctx.drive_budget(BUDGET);
    if may_park {
      if !ctx.has_queued() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep();
    }
  }
}

/// Ejecuta un future `!Send` en `SPAWN_CORE` y espera el resultado.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // El resultado interno informa el resultado de despertar de las tareas ya encoladas; aunque sea necesario reintentar el despertar, el manejador sigue siendo válido.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Dos variables locales `Rc<Cell>` hacen que el future sea `!Send`; ambas se crean y usan únicamente
      // en el núcleo de trabajo, nunca en el hilo llamador.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Libera el hilo de trabajo bloqueado para que su bucle observe la bandera de parada.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribuye sockets simulados con selección pseudoaleatoria de potencia de dos y verifica la liberación de carga.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // El núcleo 0 actúa como aceptador: cada socket es elegido mediante la
  // política de potencia de dos y se transfiere a través del anillo direccional del núcleo destino.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Cada puerto drena los sockets dirigidos a su propio núcleo.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Descartar los sockets aceptados libera todas las guardas y pone la tabla de carga a cero.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Contexto de diseño

Existen dos enfoques habituales para la comunicación internúcleos: compartir una cola global o establecer un canal independiente para cada par de núcleos. La cola global requiere sincronización global y, a más núcleos, mayor es el contendido; los canales independientes limitan el contendido a un solo par, pero la memoria de ranuras para `core_cnt²` anillos puede superar con creces el volumen real de comunicación. `hio_mesh` conserva la naturaleza sin bloqueo de los canales independientes y difiere la asignación de ranuras hasta la primera escritura: el coste fijo es de `core_cnt²` cabeceras de anillo y `core_cnt` puertas de activación, y el coste real crece con las parejas direccionales activas. Las parejas de núcleos inactivas ni asignan ranuras ni generan contendido de línea de caché.

El diseño de la arista de suspensión aborda la asimetría de costes entre ambos lados. El productor ejecuta por cada mensaje un solo `light_barrier` y una sola lectura de estado; un destino en `CORE_RUNNING` o `CORE_NOTIFIED` no dispara una llamada al sistema. El consumidor ejecuta un solo `heavy_barrier` por cada bloqueo y cierra la ventana de activación perdida con la reconsulta de la cola tras entrar en suspensión. Solo un productor que reclama la transición de `CORE_SLEEPING` a `CORE_PENDING` invoca la activación del backend, que marca `CORE_NOTIFIED` tras aceptarla; si falla, retrocede a `CORE_SLEEPING` y la notificación de un productor posterior reanuda la activación. Un productor que coincide con una reclamación `CORE_PENDING` en curso espera a que se resuelva antes de decidir, de modo que no aparece una arista donde una reclamación «ya tomada pero nunca entregada» se trate como notificada. La puerta ocupa una línea de caché independiente por núcleo, por lo que una notificación de un productor no invalida el estado de suspensión de un núcleo vecino.

La colocación de sockets usa selección aleatoria cuadrática: se leen solo los contadores relajados de dos núcleos y se elige el menos cargado, sin necesidad de un bloqueo global ni de una instantánea atómica de todos los núcleos. Los contadores de `CoreLoadTable` son independientes entre sí y el resultado de la selección es una pista de colocación, no un punto de sincronización; la correcta exactitud la garantiza `OwnedConnGuard`, que revierte exactamente una reserva al desestructurarse el sobre cuando el anillo está lleno, se cancela o se cierra. El estado del selector permanece en el núcleo del puerto; `PowerOfTwo` y `RoundRobin` son de tiempo constante y `LeastLoaded` de barrido lineal.
