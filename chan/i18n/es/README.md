# hio_chan

Biblioteca de canales de hio: el mismo núcleo de cola sin bloqueo proporciona simultáneamente endpoints bloqueantes y asíncronos.

El tipo estático se determina al crear el canal; los endpoints pueden cambiar de dirección sin copia. Los nodos de espera para suspender y despertar se fijas en futuros o en el marco de pila del llamador; el envío y recepción convencionales no asignan memoria en el montículo.

## Evaluación de rendimiento

${ ./bench.md }

## Características principales

- Nodos de espera fijos en pila: `SingleWait` está en línea en el núcleo del canal; `WaitNode` actúa directamente como campo de `RecvFut` y `SendFut`. La suspensión asíncrona y la suspensión bloqueante comparten la misma máquina de estados; la ruta de espera no realiza empaquetado (boxing).
- Tipo estático: `spsc`, `mpsc` y `mpmc` seleccionan en tiempo de compilación la implementación de cola, la cardinalidad de producción y consumo y el registro de espera; `Single` y `Multi` indican si el handle puede clonarse y compartirse entre hilos.
- Endpoints bloqueantes y asíncronos interconectables: las cuatro combinaciones de construcción cubren envío/recepción bloqueante, asíncrona y mixta; `into_async` y `into_blocking` transfieren directamente la propiedad del núcleo sin copiar datos.
- Canal de uso único con una sola operación atómica de lectura-escritura: `oneshot` usa los flags de salida del remitente y del receptor para determinar la propiedad del núcleo; una ronda completada no involucra operaciones atómicas en el receptor; `OneshotPool` reutiliza núcleos para evitar asignaciones repetidas.
- Broadcast de cierre: `NullQueue` no transporta mensajes, solo difunde que todos los remitentes se han cerrado; `CloseHandle` es clonable y despierta al receptor cuando se libera el último handle o se llama explícitamente `close`.
- Grupo de espera compacto: `WaitGroup` empaca el bit de espera, el número de guardas y el contador de propietario en una sola palabra atómica de 64 bits; `guard` y la destrucción de la guardia ejecutan cada una una actualización atómica; `InlineWaitGroup` puede incrustarse directamente.
- Primitiva de enrutado: `Select` registra en un mapa de bits los eventos de llegada de hasta 64 canales; al superarse ese límite, enlaza palabras de desbordación bajo demanda y admite esperas bloqueantes y asíncronas; cuando los slots activos son de tipo uniforme, el barrido de la ronda completa se resuelve dentro de una función monomórfica. `TypedSelect` fija el tipo del receptor en su firma y en tiempo de ejecución recorre el mismo enrutado por turno rotativo de `Select`; los parámetros de tipo solo sirven para rechazar en tiempo de compilación receptores de tipo ajeno. `Multiplex` drena los canales isomorfos según el peso asignado a cada uno.
- Canales de mismo hilo: `*_local_async` devuelve endpoints `!Send`; el compilador garantiza que ambos extremos permanecen en el mismo hilo, por lo que el núcleo desactiva todas las vallas de despertar entre núcleos.
- Seleccione el protocolo de activación según la plataforma y la capacidad: al construir endpoints entre hilos, el protocolo se decide en función de `barrier::light_barrier_free()` y la capacidad; Linux registra la aceleración `membarrier`, en Windows los endpoints de gran capacidad y sin límite usan un protocolo asimétrico de «cero barreras de hardware en la ruta caliente + una actualización a nivel de proceso en el lado inactivo», mientras que las capacidades pequeñas (`cap <= ASYNC_SC_MAX_BOUND`, 256) y las demás plataformas mantienen el SC simétrico, ver `shared::async_sc_bounded`.
- Integración de runtime opcional: con `rt` habilitado, el despertar intranúcleo entra en cola LIFO con 0 operaciones atómicas, los timeouts reutilizan la rueda de temporización de 4 KB y un hook a 1 Hz recupera los bloques libres de las colas segmentadas.

## Control por características

- Compilación por defecto (sin características): canales, endpoints bloqueantes y asíncronos, enrutamiento, grupos de espera, canales de un solo uso y difusión de cierre
- `rt` (no por defecto): introduce [hio_exec](https://docs.rs/hio_exec); añade `send_timeout` y `recv_timeout` a los endpoints asíncronos, además de `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` y la puerta de activación de la IU
- `spin-stats` (no por defecto): contadores locales por hilo del selector (`spin_stat::Stats`, `take` y `record_*`) y reenvío de `hio_queue/spin-stats`; el enrutador registra por hilo el número de sondeos de ranura; cuando está desactivado por defecto, el coste de conteo es nulo

El módulo `rt` es `pub(crate)` en sí mismo y no se expone externamente; una vez habilitado, solo se exporta `TrimSpare` a través de la raíz del crate, mientras que la puerta de activación de UI se exporta mediante el módulo `ui_wake` y `ChanUiGate`.

Los endpoints asíncronos no dependen de `rt`: `send` y `recv` generan futuros sin empaquetado; `send_with_timer` y `recv_with_timer` aceptan cualquier futuro con temporización.

## Estructura de archivos

- `src/lib.rs`: declaración de módulos, reexportación de tipos de endpoint y de error, y el trait unificado `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: tipos de error para operaciones de canal y timeouts.
- `src/block_tx.rs`: extremos de envío bloqueantes `Tx`, `MTx` y `WeakTx`.
- `src/block_rx.rs`: extremos de recepción bloqueantes `Rx`, `MRx`, `WeakRx` y vistas de iterador.
- `src/async_tx.rs`: extremos de envío asíncronos `AsyncTx`, `MAsyncTx` y el futuro de envío sin empaquetado `SendFut`.
- `src/async_rx.rs`: extremos de recepción asíncronos `AsyncRx`, `MAsyncRx` y el futuro de recepción sin empaquetado `RecvFut`.
- `src/local.rs`: endpoints de mismo hilo `LocalTx`, `LocalRx` y los futuros `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: constructores de un solo productor / un solo consumidor, y los alias de tipo `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: constructor para múltiples productores y un único consumidor, además de alias de tipo para `Ring`, `One`, `Seg`, `SegFifo` y `Null`.
- `src/mpmc.rs`: constructor para múltiples productores y múltiples consumidores, además de alias de tipo para `Ring`, `One`, `Seg`, `SegFifo` y `Null`.
- `src/flavor.rs`: definiciones de tipos estáticos `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: núcleo `ChanShared` que aísla la cola y el recuento de referencias en frío mediante una línea de caché de 128 bytes.
- `src/wait/`: registro de espera `WaitReg`, nodo de bloqueo `BlockNode`, nodo asíncrono que puede fijarse en un futuro `WaitNode` y `SingleWait` en línea.
- `src/wait_multi.rs`: registro de múltiples esperadores `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` y `SelectRx`, que incluyen entrada asíncrona e implementación de ranuras.
- `src/typed.rs`: cáscaras de tipo homogéneo de `Select`, `TypedSelect` y `TypedToken`, que fijan el tipo del receptor en tiempo de compilación mediante parámetros de tipo.
- `src/sel_state.rs`: mapa de bits de llegada sin bloqueo y estado de espera compartidos entre `Select` y `Multiplex`.
- `src/mux.rs`: `Multiplex`, `Mux` y `DEFAULT_WEIGHT` para vaciado por lotes ponderados.
- `src/oneshot.rs`: canal de uso único `OneshotTx`, `OneshotRx` y el pool de núcleos `OneshotPool`.
- `src/null.rs`: cola de broadcast de cierre sin colchón `NullQueue` y `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` y `WaitGuard`.
- `src/stream.rs`: auxiliares para carreras con temporización y estado de sondeo reutilizable de `AsyncStream` y `AsyncSink`.
- `src/rt.rs`: módulo privado bajo la característica `rt`; proporciona `TrimSpare` y ganchos de recuperación de bloques inactivos. Solo se exporta `TrimSpare` a través de la raíz del crate.
- `src/ui_wake.rs`: `ChanUiGate`, puerta unilateral de activación de la interfaz de usuario bajo la característica `rt`, que reutiliza `SleepGate` de [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: módulo de conteo local por hilo del selector bajo la característica `spin-stats` (`Stats`, `take` y `record_*`).
- `examples/basic.rs`: demostración completa de enrutamiento bloqueante y conversión de bloqueante a asíncrono.
- `examples/typed_select.rs`: demostración de enrutamiento bloqueante con `TypedSelect` para canales homotípicos.
- `examples/mem_audit.rs`: contabiliza la memoria residente de canales inactivos e informa de eventos de asignación en tres categorías: tras la construcción, tras un envío único y tras el vaciado.

## Uso e interfaz

El siguiente ejemplo completo corresponde a `examples/basic.rs`:

```rust
//! Demuestra hio_chan mixto bloqueante/asíncrono, enrutamiento Select y timeouts de rt.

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
  // 1. MPSC bloqueante y Select multicanal entre hilos del sistema operativo.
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

  // 2. Productor bloqueante -> receptor asíncrono hio_exec, con timeout de rueda de temporización de 4 KB.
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

La demostración imprime dos líneas: `blocking select received: ["alpha", "beta"]` (el orden depende del orden de los dos hilos productores) y `hybrid async value: 42`. El segundo segmento requiere habilitar la característica `rt`.

### Constructores

`hio_chan::spsc`, `mpsc` y `mpmc` exportan respectivamente las siguientes funciones:

- `bounded_block(cap)`: anillo acotado con extremo de envío bloqueante y extremo de recepción bloqueante.
- `bounded_async(cap)`: anillo acotado con extremo de envío asíncrono y extremo de recepción asíncrono.
- `bounded_block_async(cap)`: anillo acotado con extremo de envío bloqueante y extremo de recepción asíncrono.
- `bounded_async_block(cap)`: anillo acotado con extremo de envío asíncrono y extremo de recepción bloqueante.
- `one_block()`, `one_async()`: cola de entrega con capacidad 1.
- `unbounded_block()`, `unbounded_async()`: cola segmentada sin límite.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: variante FIFO global de la cola segmentada sin límite (`SegFifo`), que garantiza el orden de recepción mediante números de ticket para todos los productores y también tras mover un handle a otro hilo; el coste es que varios productores comparten una línea de caché de tickets. `mpmc` y `mpsc` la proporcionan ambas.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: canales de mismo hilo para `spsc` y `mpsc`; devuelven `LocalTx` y `LocalRx`.
- `mpsc` y `mpmc` ofrecen además `null_block()` y `null_async()`: canal de broadcast de cierre que devuelve `CloseHandle` y el extremo de recepción.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` y `new::<F, S, R>()`: construyen extremos a partir de un `Flavor` personalizado; `build_sc` fuerza el protocolo de activación en ambos extremos.

Los constructores devuelven alias de pares de extremos: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` y `AsyncBlockPair<F>`; `spsc` y `mpsc` incluyen además `LocalPair<F>` del mismo hilo.

La `Seg` de `mpsc::unbounded_block()`, `mpsc::unbounded_async()` y `mpsc::unbounded_local_async()` es una cola sin límite particionada por hilo de productor: los envíos dentro del mismo hilo de productor son estrictamente FIFO, pero entre productores distintos no hay garantía de orden. La partición se basa en el hilo, no en el handle de envío; por tanto, tras mover un handle `MTx` o `MAsyncTx` a otro hilo, los mensajes previos de ese handle pueden recibirse después de los emitidos por el nuevo hilo. Si se necesita mantener el orden de un solo handle tras el movimiento entre hilos, fije dicho handle en un solo hilo para el envío o sincronice los envíos por su cuenta.

Cualquiera que requiera orden global, use en su lugar `mpsc::unbounded_block_fifo()` o `mpsc::unbounded_async_fifo()` (`SegFifo`): mantiene una cadena de tickets única, el receptor ve los mensajes de todos los productores en orden de envío y no hay desorden aunque se mueva un handle entre hilos; el coste es que cada mensaje enviado por los múltiples productores contienda por la misma línea de caché de tickets, y el throughput desciende con el número de productores. Priorice el throughput y dependa solo del orden intrahilo: use `Seg` por defecto.

La `Seg` de `mpmc::unbounded_block()` y `mpmc::unbounded_async()` también se particiona por hilo de productor: 16 carriles independientes `MpmcSeg` manejan cada uno múltiples productores y múltiples consumidores, y los consumidores barren los carriles en rotación. Dentro de un mismo hilo de productor el orden es FIFO; entre distintos productores no hay orden. El efecto de mover un handle entre hilos es el mismo que en `mpsc`. Si se necesita orden entre hilos de un solo handle o orden global por tickets, use `mpmc::unbounded_block_fifo()` y `mpmc::unbounded_async_fifo()` (`SegFifo`), que vuelve a una única cadena `tail`/`head`; el coste es que todos los hilos contenden por la misma línea de caché de tickets.

Los 16 carriles de las dos `Seg` por defecto se instalan bajo demanda; cada uno cachea solo 1/2 bloques de reserva. Un canal vacío ocupa en memoria residente ~1,2 KB (MPSC) y 0,9 KB (MPMC); el `SegFifo` de carril único, ~2,0 KB y 1,4 KB (carga `u64`). Los carriles en desuso no asignan bloques de mensaje; cada carril de productor instala su envoltorio y asigna el primer bloque solo en el primer envío (para `u64`: envoltorio 512 bytes, bloque 2072/1024 bytes). Los consumidores barren según el mapa de bits `used`; un productor solitario en un carril de alto número solo sondea uno. Con muchos canales y pocos hilos de envío, prefiera `Ring` o `SegFifo`.

### Endpoints bloqueantes

`Tx` y `MTx` ofrecen `try_send`, `send`, `send_timeout`, `send_batch` y `send_batch_vec`; `Rx` y `MRx` ofrecen `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` y `iter`.

Ambos extremos disponen de consultas de estado: `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`; `into_async` convierte en endpoint asíncrono. `downgrade` de `MTx` y `MRx` produce `WeakTx` y `WeakRx`; los handles débiles no prolongan la vida del canal.

### Endpoints asíncronos

`AsyncTx`, `MAsyncTx`, `AsyncRx` y `MAsyncRx` ofrecen `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, así como `send_with_timer` y `recv_with_timer`. Tras habilitar `rt`, además se incluyen `send_timeout`, `recv_timeout`, `bind_ui_wake` y `register_reclaim`. El método `downgrade` de `MAsyncTx` y `MAsyncRx` produce `WeakAsyncTx` y `WeakAsyncRx`; los handles débiles no extienden la vida del canal.

`AsyncTx` y `AsyncRx` emplean un registro de una única ranura de espera; `send`, `recv` y sus variantes temporizadas toman en préstamo de forma exclusiva `&mut self`, por lo que un mismo punto final solo puede tener un future pendiente. `MAsyncTx` y `MAsyncRx` emplean un registro de múltiples esperadores y siguen usando `&self`, lo que permite esperar de forma concurrente.

`AsyncStream` y `AsyncSink` toman en préstamo de forma exclusiva, respectivamente, `AsyncRx` y `AsyncTx` durante su construcción (`new(&mut rx)` y `new(&mut tx)`), y guardan el estado de los futures entre ciclos para que el bucle select pueda sondear repetidamente la recepción y el envío.

### Canales de mismo hilo

Cuando ambos extremos se usan en el mismo hilo, las vallas del protocolo de despertar solo suponen un coste. Constructores como `spsc::bounded_local_async` y `mpsc::bounded_local_async` devuelven `LocalTx` y `LocalRx`; su `PhantomData<Rc<()>>` hace que los endpoints y los futuros generados por `send` y `recv` sean `!Send`, el compilador rechaza el movimiento entre hilos y el núcleo omite `sc_fence`, `light_barrier` y las vallas del flanco de espera.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Dentro del mismo hilo se puede enviar/recibir sin bloqueo de forma directa; al alternar, nunca se suspende.
tx.try_send(1).expect("hay hueco");
assert_eq!(rx.try_recv().expect("en cola"), 1);

// Con el anillo lleno, el futuro de send registra el despertar y espera a que el extremo del mismo hilo saque un elemento.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` ofrece `try_send`, `send`, `try_send_batch` y consultas de estado; `LocalRx` ofrece `try_recv`, `recv`, `try_recv_batch` y consultas de estado. `LocalTx` de `mpsc` puede clonarse dentro del mismo hilo; el de `spsc` no es clonable.

Los endpoints de mismo hilo no ofrecen envío/recepción bloqueante, `into_blocking`, handles débiles, registro en `Select` ni `register_reclaim`: esas interfaces transferirían el núcleo a otro hilo o introducirían un límite entre hilos, lo cual contradice el presupuesto de exención de vallas.

### Protocolo de despertar

Los puntos finales entre hilos disponen de dos rutas de cierre mediante aristas de Dekker. Durante la construcción se elige una de las dos según la plataforma y la capacidad (`shared::async_sc` / `shared::async_sc_bounded`). Los puntos finales bloqueantes y asíncronos siguen la misma regla; solo la construcción mixta fija el punto final bloqueante en la rama asimétrica:

- Asimétrico: en la ruta caliente el productor solo ejecuta `light_barrier`; cuando Linux tiene registrado `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (o en Windows) equivale a `compiler_fence`, es decir, cero vallas de hardware por mensaje; el lado de espera paga una sola `heavy_barrier` a nivel de proceso (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Simétrico SC: cada extremo ejecuta una `fence(SeqCst)` entre publicación y sondeo; ~7,5 ns por mensaje, pero el lado de espera no necesita actualización a nivel de proceso.

El esquema asimétrico ahorra dos barreras por mensaje; el coste solo se paga en las esperas reales. Con una tasa de espera baja es más rápido (escenarios de throughput −25 % a −44 %), pero con esperas densas pierde un factor de 1,5–1,6 (forma ping-pong con capacidad 1). Por tanto, el valor por defecto para los extremos acotados es: `cap <= ASYNC_SC_MAX_BOUND` (256) usa SC; `cap > 256` y los extremos sin acotar usan el protocolo asimétrico por defecto de la plataforma; `Multiplex` elige el lado según la capacidad de cada flujo. Los escenarios `chan/rt_*_park` incluyen filas de control con sufijo `_asym`, los escenarios `chan/rt_*_b100` incluyen filas de control con sufijo `_sc`, y `./tool/benchGuard.js` vigila ambos extremos de esta regla con sus ratios medianos.

### Enrutamiento

`Select::new(mode)` crea un selector, y `add` devuelve `Result<usize, SelectError>`, incluyendo el número de ranura en caso de éxito; `remove` anula el registro, mientras que `active_cnt` contabiliza los canales registrados. Un mismo punto final de recepción puede ocupar como máximo una ranura en el selector, y un punto final de recepción de un único esperador (SPSC/MPSC) solo puede estar vinculado a un selector a la vez. Incumplir cualquiera de estas restricciones devuelve `SelectError::AlreadySelected`, sin modificar la vinculación previa. Los puntos finales de recepción de múltiples esperadores (MPMC) pueden ser compartidos por varios selectores. Un selector puede registrar como máximo `sel_state::SLOT_CAP` ranuras; si se supera este límite, `add` devuelve `SelectError::Full`. Las llamadas a `add` rechazadas no modifican el mapa de bits de disponibilidad, y el coste del registro es independiente del número de canales ya registrados.

La espera bloqueante usa `try_select`, `select` y `select_timeout`; la asíncrona usa `select_async` y `select_with_timer`, y `select_timeout_async` (bajo `rt`) reutiliza la rueda de temporización. `Rr`, `Rand` y `Bias` de `SelectMode` determinan el orden de barrido cuando varios canales están listos a la vez.

`SelectToken::slot_idx` lee el número de slot; `recv` extrae el mensaje del extremo de recepción correspondiente; si el token se destruye sin consumirse, libera el slot preasignado.

`state` devuelve el `sel_state::SelState` que el selector comparte con los distintos canales; otros hilos pueden usarlo para observar el estado de espera (`is_waiting_sc`), ya que el selector en sí no se comparte entre hilos.

Cuando varios receptores son del mismo tipo, se puede usar `TypedSelect`: fija el tipo de receptor en la firma y, en tiempo de ejecución, es un `Select` que sigue `SelectMode::Rr`; las ranuras, el mapa de bits, el escaneo entre tipos iguales y el protocolo de activación son exactamente los mismos. El parámetro de tipo solo sirve para rechazar en tiempo de compilación receptores de tipos distintos. La interfaz es idéntica a la de `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; con `rt` se añade `select_timeout_async`. `TypedToken::slot_idx` proporciona la ranura y `recv(&R)` extrae el mensaje.

La siguiente demostración corresponde a `examples/typed_select.rs`:

```rust
//! Ejemplo de uso de `TypedSelect` con un tipo fijo en canales del mismo tipo.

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

`Multiplex::new()` crea un multiplexor de flujos homomórficos; `bounded_tx` y `bounded_tx_with_weight` enlazan extremos de envío y devuelven `MTx`. El vaciado bloqueante usa `try_recv`, `recv` y `recv_timeout`; el asíncrono usa `recv_async` y `recv_with_timer`; `recv_timeout_async` (bajo `rt`) reutiliza la rueda de temporización. Cada canal vacía como máximo `weight` mensajes por ronda; `DEFAULT_WEIGHT` es 128.

### Canales de uso único

`oneshot::channel()` devuelve `(OneshotTx, OneshotRx)`. El emisor solo puede llamar a `send(self, val)` una vez; el receptor puede leer de forma bloqueante con `try_recv`, `recv` o `recv_timeout`, o actuar directamente como `Future` o llamar a `recv_with_timer` para esperar de forma asíncrona. Con `rt` activado, se ofrecen `recv_timeout_async` y `bind_ui_wake`.

`OneshotPool::new(cap)` cachea hasta `cap` núcleos; `channel()` toma uno y lo devuelve al completarse; las peticiones posteriores reutilizan primero los núcleos en caché.

### Broadcast de cierre

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()` y `mpmc::null_async()` devuelven `CloseHandle` y el extremo de recepción.

`CloseHandle` se puede clonar; `tx_cnt` devuelve el número de handles restantes, y `close` consume explícitamente el handle actual. `is_closed` en el handle del emisor indica si todos los puntos finales de recepción han salido. Cuando se libera el último handle, `recv` en el punto final de recepción devuelve un error de cierre.

### Grupos de espera

`WaitGroup::new`, `with_data` y `with_threshold` crean grupos de espera; `guard` genera un `WaitGuard` cuyo desestructurador decrementa el contador; `set_threshold` ajusta dinámicamente el umbral de activación; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` y `wait_async` permiten consultar y esperar; con `rt` activado, se dispone además de `bind_ui_wake`.

`InlineWaitGroup` define el umbral como tipo de constante genérica y ofrece `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; puede incrustarse directamente en un struct.

### Medición de memoria

`examples/mem_audit.rs` instala un asignador contador e imprime tres eventos exactos de asignación en el montículo por tipo de canal: tras la construcción, tras el envío de un solo mensaje y los bloques de reserva aún retenidos tras el vaciado.

```sh
cargo run -p hio_chan --example mem_audit
```

La parte en línea se imprime aparte con `size_of`. Los anillos acotados y los bloques de mensaje son predominantemente en el montículo; los handles y las matrices de carriles, predominantemente en línea.

### Operaciones unificadas y errores

`BlockTx`, `BlockRx`, `AsyncTxOp` y `AsyncRxOp` permiten a código genérico tratar endpoints del mismo tipo de forma unificada.

Los errores se distinguen por operación: `TrySendErr` tiene `Full` y `Closed`; `SendErr` indica que todos los receptores están cerrados; `SendTimeoutErr` tiene `Timeout` y `Closed`; `TryRecvErr` tiene `Empty` y `Closed`; `RecvErr` indica que todos los remitentes están cerrados; `RecvTimeoutErr` tiene `Timeout` y `Closed`. Todos los errores de fallo de envío permiten recuperar el mensaje mediante `into_inner`.

## Detalle de la evaluación de rendimiento

${ ./bench/detail.md }
