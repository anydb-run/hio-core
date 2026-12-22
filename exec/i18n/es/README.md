# hio_exec

Núcleo de planificación de un solo núcleo de hio. Un hilo del sistema operativo posee en exclusiva un núcleo de ejecución; las tareas, las colas de listos, la rueda de temporización y el pool de bloqueo pertenecen a dicho hilo. La ruta caliente de planificación no toma bloqueos ni emite instrucciones atómicas.

Ofrece a los niveles superiores tres cosas: crear y despertar tareas, despertar tareas según fecha límite y delegar llamadas bloqueantes en hilos fuera del núcleo. Los eventos de finalización los empuja el driver del llamante, de modo que el mismo núcleo puede ejecutarse sobre drivers reales de plataforma o sobre un backend de pruebas determinista en memoria pura.

## Pruebas de rendimiento

${ ./bench.md }

## Características principales

- Conteo de referencias con sesgo: la cabecera de tarea de 56 bytes utiliza un contador ordinario en el hilo propietario; solo los despertadores clonados entre núcleos usan el contador remoto. El despertar local, el clonado y la liberación son lecturas y escrituras ordinarias.
- Rastros de tareas paginados: cinco clases de tamaño de 128 a 2048 bytes se particionan de páginas de 16 KiB con alineación de 16 bytes; cada núcleo cachea bloques libres. Las rutas calientes de creación y finalización no emiten instrucciones atómicas, y las direcciones permanecen inmutables durante la vida de la tarea. Cuando todos los bloques de una página son devueltos, la página se entrega directamente al asignador global. Una clase de tamaño que no se usa durante un ciclo completo de 1 Hz también descarga los bloques cacheados de vuelta a la página, de modo que los núcleos ociosos no retengan memoria a largo plazo. Los futures con requisitos de alineación superiores a 16 bytes recurren a asignación independiente en el montón.
- Despertar raíz sin atómicas: el despertador del future raíz de `block_on` guarda el recuento de referencias y el bit de despertar en unidades ordinarias del hilo propietario. El despertar local, el clonado y la liberación no emiten instrucciones atómicas; solo los despertadores clonados a otros hilos se promueven a referencias fuertes y notifican mediante campos atómicos. Los despertares entre núcleos se emiten a través de un único slot de gancho sin bloqueo; ya no se toma bloqueo por cada despertar. Al recibir la señal de apagado, primero se drenan las señales inter-core en tránsito y luego las referencias locales supervivientes se convierten a recuento de referencias fuertes; los despertadores tardíos los recoge el último hilo que los libera.
- Bucle de entrada única: el executor realiza solo una entrada de contexto por iteración; los tiques de despertar, el avance del tiempo y la conducción de tareas reutilizan el mismo estado de entrada. En iteraciones sin temporizadores, el reloj de recolección se muestrea de forma perezosa cada 64 iteraciones. Los bucles ociosos o puramente locales ya no invocan el reloj en cada iteración.
- Spinning adaptativo impulsado por despertar remoto: el presupuesto de espera solo se reinicia a `SHORT_SPIN_CNT` cuando realmente fluyen tiques inter-core o cuando el future raíz observa un despertar remoto. Cada ciclo de spinning que no encuentra trabajo reduce el presupuesto a la mitad. Los bucles de E/S de un solo núcleo quedan así sin spinning antes de la espera en kernel, y ante una ráfaga del productor remoto pueden capturar el siguiente despertar de inmediato.
- Las tareas no portan referencias: las tareas creadas a través del contexto de un núcleo registran únicamente el identificador del contexto, el puntero al buzones y la generación; con ello se ahorra un recuento de referencia tanto en la creación como en la destrucción. Los tiques inter-core caen directamente en el buzones correspondiente; ya no se recorre el registro global. Los buzones se reutilizan por generación y los tiques caducados se devuelven al emisor, de modo que un despertador tardío nunca escribe en un contexto nuevo.
- Cola de listos sin asignación: un anillo fijo de 2 KB reside permanentemente en caché L1, junto a un slot de último despertar y una lista intrusiva de desbordamiento que reutiliza campos de la cabecera de tarea. Tras la punta de demanda, la cola regresa a su ocupación fija.
- Temporización en tiempo constante: la rueda de tiempo de mapa de bits de cuatro niveles y 64 ranuras ocupa en total 4 KB. El próximo plazo se calcula en un solo paso mediante rotación del mapa de bits y recuento de ceros finales, saltando todas las ranuras vacías. Además se ofrece un `TimerSlot` independiente que puede reinstalarse y cancelarse in situ. `with_tick_ns` permite cambiar la escala a 250 µs o 500 µs; la disposición de cuatro niveles con 64 ranuras y el uso de 4 KB permanecen inalterados, mientras que la duración máxima representable por una vuelta completa se reduce al acortar la escala. Los plazos subescalados siguen una vía rápida de nanosegundos precisos: mientras no venzan, la lista enlazada no se modifica; al propagarse entre niveles, toda la lista de vencidos se redistribuye por lotes, manteniendo el orden FIFO dentro de cada ranura. La cancelación por lotes solo recalcula una vez tras extraer el valor mínimo actual, evitando un escaneo individual elemento a elemento.
- Reloj de pared perezoso y ganchos post-despertar: `now_ns` / `now_ms` leen el reloj monótono almacenado en caché por el ejecutor de cada vuelta; `wall_clock_us` / `wall_clock_ms` emplean calibración perezosa para evitar llamadas de sistema `clock_gettime` de alta frecuencia. `register_wake_hook` permite que pools de conexiones o máquinas de estados registren callbacks de bajo coste, organizados por generación, para ejecutarlos tras el retorno del kernel al despertar.
- Programación por grupos ponderados: los grupos de programación auxiliares se seleccionan según el tiempo de ejecución virtual escalado mínimo. La conversión de cuotas utiliza recíprocos fijos precalculados: basta una multiplicación-acumulación y un desplazamiento a la derecha para contabilizar, sin recurrir a división entera. Cada sondeo factura según la diferencia del reloj de pared, con un corte cooperativo como límite superior por factura; el tiempo en que un hilo de núcleo es interrumpido por el sistema operativo no se imputa al grupo interrumpido. Un bloqueo real dentro de `poll` también se contabiliza como un solo corte, ya que el hilo ocupa de forma exclusiva todo el núcleo y la tarea bloqueada debería haberse delegado al pool de bloqueos. Los núcleos que nunca usan grupos auxiliares omiten por completo la reanudación en estado inactivo.
- Recogida de memoria ociosa: un gancho de recogida a 1 Hz avanza con el bucle; las tablas de slots, los pools de búferes o los controladores pueden devolver memoria física ociosa a través de él sin necesidad de una tarea de temporización dedicada. Los ganchos viven en una tabla de slots densa con marcas de generación; el registro y la comprobación de actividad son de tiempo constante. La instantánea del tick reutiliza el mismo búfer, de modo que en régimen estable no se realiza ninguna asignación. Las clases de tamaño ociosas de la tabla de slots de tareas también se enganchan a este tick, y el tiempo de la próxima recogida solo entra en el límite de espera cuando efectivamente hay bloques cacheados.
- Pool de bloqueo con inicio perezoso: solo la primera tarea de bloqueo crea el hilo de trabajo; tras el tiempo de espera de ociosidad, el hilo termina por sí mismo. Los núcleos que no usaron la capacidad de bloqueo no dejan hilos residuales. El resultado se devuelve por un canal de un solo valor sin bloqueo; la parte que espera realiza polling sin tomar bloqueo, y tanto la cancelación como el cierre del pool se convierten en errores explícitos.
- Apagado ordenado: el ejecutor cierra primero el despertador raíz, luego cancela las tareas activas, vacía la rueda de tiempo, reúne los hilos de trabajo y, al final, libera el driver. Los despertares tardíos solo encontrarán una señal ya cerrada.
- Doble vía `no_std` + `alloc`: la función predeterminada `std` proporciona el reloj del sistema, el pool de hilos de bloqueo y la conversión de errores de la biblioteca estándar. Con las funciones predeterminadas desactivadas, el núcleo de planificación, la rueda de temporización y los buzones de tiques se compilan por completo; el estado local lo porta una interfaz de slot unificada. Las plataformas a desnudo pueden registrar mediante `register_bare_tls_hook` una devolución de llamada de «identificador del núcleo actual + puntero al slot por núcleo»; si no hay registro, se recurre al slot estático integrado del núcleo 0.

## Estructura de archivos

- `src/lib.rs`: descripción general a nivel de paquete y exportación de interfaces públicas.
- `src/task/`: encabezados de tarea, recuento de referencias con sesgo, máquinas de estados y manejadores de tareas primitivos.
- `src/slab.rs`: cachés de ranuras de tareas por clase de tamaño y núcleo, fragmentación en bloques de 16 KiB y reciclaje a nivel de página.
- `src/tls.rs`: ranuras unificadas para el estado local de núcleo, datos locales del hilo anfitrión y callbacks de ranuras en modo bare-metal.
- `src/cold_mutex.rs`: exclusión mutua para rutas frías: `Mutex` del anfitrión o bloqueo de autoespera de un solo byte en modo bare-metal.
- `src/portable.rs`: convergencia ante pánico, terminación por desbordamiento del recuento de referencias y retroceso mediante desalojo.
- `src/waker.rs`: tablas de despertar de doble vía, despertadores prestados y buzones de tickets entre núcleos.
- `src/queue/`: anillo de listas listas, listas enlazadas de desbordamiento, presupuesto cooperativo y contexto de núcleo.
- `src/sched/`: Preemptivo cooperativo por intervalos de tiempo y colas de equidad ponderada (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: Rueda de temporización, primitivas de suspensión y tiempo de espera, temporización periódica, `TimerSlot` recargable in situ, gancho de recuperación a 1 Hz (`ReclaimSlot`) y gancho posterior a la reanudación.
- `src/blocking.rs`: pool de hilos de bloqueo creados bajo demanda y que se retiran al quedar inactivos (solo `std`).
- `src/blocking_job.rs`: Unidad de borrado de tipos para tareas bloqueantes, ranura de valor único para resultados y `BlockingHandle` (solo `std`).
- `src/stack.rs`: Cálculo del límite inferior de la pila de los hilos de trabajo (`worker_stack_byte`, solo `std`).
- `src/exec/`: bucle del ejecutor, reloj del sistema y secuencia de cierre.
- `src/step.rs`: Puente de impulsión no bloqueante por pasos para el bucle de eventos del host (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: `CoreState` con puerta de control de flancos para el estado de suspensión de tres estados del núcleo y `TaskWakeRef`, manejador de reanudación directa sin operaciones atómicas.
- `src/ui_wake.rs`: Puente de reanudación de la IU del host `UiWakeBridge` con fusión de flancos entre hilos.
- `src/join.rs`: manejadores de unión de tareas y extensión de resultados.
- `src/comb.rs`: `join`, `try_join`, `select` y `Either` sin asignaciones.
- `src/error.rs`: causas de fallo de las tareas.
- `examples/exec_loop.rs`: demostración completa: creación de tareas derivadas, desalojo, temporización, bloqueo y limpieza al cerrar.

## Uso e interfaz

```rust
//! Conducir un `Executor` sobre un backend mock determinista: crear tareas,
//! ceder de forma cooperativa, esperar sleep, interval y timeout, offload un
//! cierre de bloqueo, montar un gancho de recogida a 1 Hz y demostrar que al destruir el executor
//! las tareas en segundo plano se cancelan.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Recuenta los ticks de recogida recibidos.
struct TickHook {
  /// Número de ticks recibidos.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Establece una bandera cuando el future que lo retiene se descarta.
struct DropProbe {
  /// Bandera compartida con el hilo principal.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Valor de demostración recolectado.
struct Summary {
  /// Salida de la tarea creada, leída a través de `JoinResultExt`.
  joined: u32,
  /// Salida de una tarea creada a través de la entrada libre.
  nested: u32,
  /// Salida del cierre de bloqueo offloadado.
  offloaded: u32,
  /// Número de ticks de recogida recibidos durante el sueño del future raíz.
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
    // La tarea creada cede tres veces antes de producir su valor.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // La entrada libre apunta al contexto en el que el hilo actual ha entrado.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // El cierre de bloqueo se ejecuta fuera del núcleo y el resultado se devuelve a través del bucle.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Un tick por período, proporcionado por la misma rueda de temporización de 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // El sleep interno supera el vencimiento, por lo que la carrera expira primero.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // La tarea cancelada informa de la cancelación en lugar del valor de retorno.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Tras que el reloj simulado supere un intervalo, se dispara el gancho de 1 Hz.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // La tarea de segundo plano reside aquí; descartar el executor la cancela.
    // El explorador lo captura el future, por lo que una tarea no consultada igualmente lo descarta.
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

La demostración completa está en `examples/exec_loop.rs` y se ejecuta sobre el backend de pruebas determinista.

## Interfaz

### Ejecutor

`Executor<D, C = SystemClock>` se vincula por defecto al reloj del sistema en `std` y combina un contexto de núcleo con un controlador; en entornos bare metal `not(feature = "std")`, al no existir reloj del sistema, `Executor<D, C>` debe recibir explícitamente el tipo de reloj. Una única implementación genérica admite ambos modelos de compilación; el orden de bucle y cierre se escribe una sola vez.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: Construyen el ejecutor con el reloj del sistema (por defecto o con un intervalo de rueda especificado), con el propio reloj del controlador o con un reloj arbitrario; `new` y `with_tick_ns` solo están disponibles en `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: Devuelven el controlador, el contexto del núcleo, el manejador de reanudación del bucle, entran en el contexto, o acceden a la puerta de control de flancos de suspensión `CoreState` de ese núcleo.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: Crean tareas en el grupo por defecto o en un `SchedGroup` especificado, y establecen o leen la cuota del grupo de planificación.
- `spawn_blocking`, `set_blocking_cfg`: Envían clausuras bloqueantes y establecen su configuración antes de crear la piscina; ambos solo existen en `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: Instalan o leen el presupuesto de sondeo; `PollBudget` se divide en presupuesto para tareas cooperativas y presupuesto para sondeo ocupado en modo usuario. `from_mode` mapea `PollMode::BusyPoll` a una ventana de giro que no supera `MAX_BUSY_POLL_US` (50 µs), mientras que las demás estrategias de espera conservan el presupuesto de interrupciones; `set_backoff_from_profile` escribe en la configuración global de retroceso las profundidades de giro y de cesión del perfil de hardware.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: Añaden o eliminan ganchos de recuperación a 1 Hz o devoluciones de llamada de reanudación activadas tras el regreso de una espera bloqueante.
- `set_ui_wake`, `clear_ui_wake`: Instalan o desinstalan `UiWakeBridge` para fusionar las reanudaciones remotas con la activación del bucle de eventos de la IU del host, y recargan automáticamente el latch de flancos al inicio de cada `poll_step`.
- `block_on`: conduce el future raíz. Cada iteración primero vacía los tiques inter-core, avanza la rueda de temporización y el tick de recogida, y ejecuta un presupuesto cooperativo. La vía rápida de un solo núcleo entra directamente en la siguiente iteración si la cola local, los tiques pendientes o el despertar raíz aún tienen trabajo; solo espera cuando los tres están vacíos. Sin temporizadores y con `has_dirty_reclaim()` del driver en falso, se pasa `None` para un bloqueo infinito; en caso contrario se espera de forma acotada según el vencimiento más próximo. La comprobación de cola local vacía solo lee el recuento de longitud; no recorre el anillo de listos. Una iteración en la que la rueda no tiene vencimientos, no tiene ganchos de recogida y el driver no está sucio omite la lectura del reloj; la lectura queda detenida en la posición del último avance. Los vencimientos relativos y ticks periódicos montados con posterioridad primero refrescan esa lectura con el reloj y luego la resuelven a tiempo absoluto. La reentrada dentro de un future conducido por sí mismo devuelve un error directamente.
- `poll_step`: Avanza una ronda del presupuesto local de forma no bloqueante; el recorte de E/S estrictamente usa `Duration::ZERO` para no bloquear el hilo que llama, y devuelve `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` para que el bucle de eventos de la IU del host programe la siguiente planificación.
- Implementa `Clock` y `LocalSpawn`; la destrucción cierra señales, cancela tareas, reúne hilos de trabajo y libera el driver en un orden fijo.

`SystemClock` usa `Instant` como origen; su lectura son nanosegundos monótonos que excluyen el tiempo de suspensión del sistema. Solo se proporciona bajo `std`. A desnudo, el llamador pasa su propio `Clock` a través de `with_clock`.

### Contexto de núcleo y tareas

`CoreContext` mantiene la cola de listos, la tabla de tareas activas, la rueda de tiempo, el buzón de tickets inter-núcleo y el pool de bloqueo.

- `new`, `with_now_ns`: crear desde cero o con una lectura dada.
- `enter`: Entra en el contexto hasta que se destruye `CoreGuard`; `spawn` y `spawn_in` crean tareas en el grupo por defecto o en un grupo especificado; `set_group_share` y `group_share` leen y escriben la cuota del grupo.
- `drive_budget`, `drive_until_idle`, `drain_remote`: ejecutar un ciclo de presupuesto cooperativo, hasta que quede inactivo, o procesar solo tickets remotos.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: Avanzan y consultan la línea temporal; `next_deadline_ns` lee los valores en caché que se refrescan en cada montaje, anulación y avance; la consulta en sí no toma prestada la rueda de temporización.
- `next_slab_reclaim_ns`: El siguiente intervalo de 1 Hz para la recuperación de ranuras de tarea en estado ocioso; solo devuelve un valor cuando hay bloques en caché; si la lectura ya alcanzó `u64::MAX` y un intervalo adicional provocaría desbordamiento, devuelve `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` solo existen bajo `std`.

La cola de listas se controla mediante `CoreContext::drive_budget` y `has_queued`. `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` y `clear` son detalles internos de la disposición del crate. `drive_budget` devuelve un `DriveStat { polled, has_more }`. `COOP_BUDGET` es el presupuesto cooperativo público; la capacidad del anillo, el límite máximo de extracciones LIFO consecutivas y las formas fijas son constantes internas del crate, sin nombres expuestos externamente.

- Puntos de entrada libres: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` permiten despachar tareas al contexto actual de entrada y consultar o ajustar el peso del grupo.
- Cesión y preemción colaborativas: `yield_now` devuelve `YieldNow` para ceder una vez y delegar la reordenación en el extremo FIFO; `maybe_yield` devuelve `MaybeYield` y solo cede cuando el quantum de tiempo se agota; `need_preempt`, `preempt_slice_ns` y `set_preempt_slice_ns` leen y configuran el quantum de tiempo colaborativo por núcleo (por defecto, `DEFAULT_PREEMPT_SLICE_NS`).
- Grupos de planificación ponderados: `SchedGroup` (que incluye `DEFAULT`, `from_raw`, `as_u8` e `index`) identifica el número de grupo, con un límite de `MAX_SCHED_GROUP` y una ponderación por defecto de `DEFAULT_SHARE`.
- Combinadores sin asignación: `join`, `try_join`, `select` y `Either` realizan sondeo concurrente o carrera con un número fijo de operandos en la pila del llamador.
- Descriptores de tarea: `RawTask` ofrece planificación, cancelación, activación y conexión a nivel de tarea; `TaskSched` es el contrato de planificación asociado a la tarea; `TaskHdr` es un encabezado de tarea fijo de 56 bytes; `current_owner_id` devuelve el identificador del propietario del hilo actual.

La tarea de unión que espera un `JoinHandle<T>` se programa por notificación de finalización en el extremo FIFO, no en el slot de último despertar: las tareas hermanas de una que acaba de completarse suelen terminar en la misma iteración; ejecutar primero la parte unidora solo haría que volviera a bloquearse. `JoinHandle<T>` implementa `Future<Output = ExecResult<T>>`; bajo `std` ese alias es `io::Result<T>` y a desnudo es `hio_trait::IoResult<T>` independiente de asignación. Ofrece `is_finished`, `cancel`, `detach` y `abort`. `JoinResultExt` añade al resultado `exec_error`, `is_cancelled`, `is_panicked` y `unwrap_or_cancel`, permitiendo tratar la cancelación y el pánico de forma diferenciada.

### Temporización

`TimerWheel` es una rueda de tiempo de mapa de bits de cuatro niveles. `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` y `next_deadline_ns` cubren la instalación, desactivación, avance y consulta. `SLOT_CNT` y `WHEEL_SPAN` son constantes internas de disposición del crate; `NS_PER_TICK` es la escala predeterminada pública y `NS_PER_TICK_NZ` es su forma `NonZeroU64` para constructores de escala. `tick_ns` y `span_ns` informan de la escala en ejecución y de la duración máxima representable. `WHEEL_SPAN` siempre se cuenta en unidades de escala (2²⁴ ticks), por lo que `span_ns = WHEEL_SPAN × tick_ns`: con 1 ms por defecto, abarca unos 4,7 h; con 250 µs, unos 70 min; con 125 µs, unos 35 min.

`sleep` y `sleep_until` devuelven `Sleep` que incrusta un `TimerNode`, sin asignar memoria; el nodo se inicializa in situ durante el primer sondeo, por lo que el futuro interno ya está listo. Un `Timeout` que nunca se sondea solo escribe la descripción del plazo límite y no construye el nodo; `node` devuelve `None` antes de su primer sondeo. `timeout` y `timeout_at` devuelven `Timeout<F>` y reportan el tiempo transcurrido mediante `Elapsed`; `interval` devuelve `Interval`, y `tick` avanza por períodos, omitiendo los ticks acumulados. `Deadline` acepta un `Instant` (solo en `std`) o un valor en nanosegundos. `TimerSlot` es una ranura de temporizador reutilizable que permite `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` y `poll_elapsed` in situ; recargarla con el mismo plazo límite es una operación nula.

`now_ns`, `now_ms`, `try_now_ns` y `try_now_ms` leen el reloj monotónico al entrar en el contexto; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` y `try_set_wall_clock_us` (solo en `std`) leen y escriben el reloj de pared de Unix calibrado de forma perezosa.

`register_reclaim`, `try_register_reclaim` y `unregister_reclaim` gestionan los ganchos de reclamación de 1 Hz en el contexto de entrada, con un período de `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` informa el número de nodos disparados y de ganchos ejecutados en un solo avance. `ReclaimId` registra el contexto propietario y la clave de ranura con generación, y es `!Send`; `ReclaimSlot` gestiona el registro idempotente y el deregistro en el destructor mediante RAII en el struct anfitrión. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` y `WakeHookId` gestionan los callbacks de bajo coste que se ejecutan de inmediato tras la vuelta del bloqueo del kernel.

`WeakReclaim<T>` registra tras degradar `Rc<T>` a referencia débil; el latido de reclaim no extiende la vida útil del propietario: cada latido solo intenta la promoción una vez, si el propietario ya ha sido liberado pasa a ser una operación nula, `is_alive` y `has_reclaim` devuelven `false`, y el bucle inactivo se detiene indefinidamente en consecuencia. `new` envuelve al propietario; `is_alive` verifica directamente si sigue vivo.

Una vez avanzado el reloj hasta `u64::MAX`, no existe el siguiente tic: la consulta de la hora límite de reclamación devuelve `None` y el disparado también se trata como sin límite; el bucle no gira vacío con timeout nulo y los ganchos no se repiten en cada iteración.

### Pool de bloqueo

El pool de bloqueo en su conjunto vive bajo la función `std`. `BlockingPool` crea su primer hilo de trabajo en la primera llamada a `spawn`; los hilos inactivos más allá de `idle_timeout` terminan por sí mismos.

- `new(cfg)`, `with_wake(cfg, wake)`: crean el pool según la configuración; el segundo incorpora una fuente de despertar para el bucle.
- `spawn`: envía el cierre y devuelve `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: consultar contadores o cerrar el pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: límite predeterminado `DEFAULT_MAX_THREAD`, inactividad predeterminada `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` es un gancho que cada hilo de trabajo ejecuta una única vez antes de su primera tarea, predeterminado a no hacer nada; la plataforma puede utilizarlo para establecer el vínculo a núcleos de eficiencia o la QoS en segundo plano.
- `BlockingHandle` implementa `Future<Output = io::Result<R>>` y ofrece `is_finished`, `cancel` y `abort`; descartar el manejador cancela la tarea.
- `spawn_blocking`, `try_spawn_blocking` y `worker_stack_byte`: envían un closure al contexto de entrada actual, o calculan el umbral mínimo de la pila de los hilos de trabajo (al menos 8 MiB, en respuesta a `RUST_MIN_STACK`).

### Despertar inter-núcleo y errores

- `WakeDrainQueue` y `WakeReturn`: `WakeDrainQueue` es la bandeja de entrada de tickets en el lado del hilo propietario; `set_remote_wake` instala la fuente de activación en bucle; `WakeReturn` es el descriptor de productor que se entrega al hilo remoto. Los tickets inter-núcleo caen directamente sobre el puntero de bandeja de entrada del registro de la tarea, sin pasar por ningún registro ni adquirir ningún bloqueo; la bandeja se reutiliza por generación, los tickets con generación no coincidente se devuelven al remitente tal cual, y al destruir el contexto regresan al pool de reutilización intra-proceso.
- `CoreState` y `TaskWakeRef`: `CoreState` encapsula la puerta de flanco de sueño inter-hilos y exporta las cuatro constantes de estado `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` y `CORE_PENDING`; `TaskWakeRef` es un descriptor de activación directa de 8 bytes con cero operaciones atómicas: construcción, activación y liberación en el hilo propietario, todas con cero operaciones atómicas.
- `UiWakeBridge`: consolida las señales de activación inter-hilos en torno al `UiWakeAdapter` de la plataforma y proporciona `new`, `adapter`, `is_armed` y `rearm_latch`.
- `BareCoreTlsSlot` y `register_bare_tls_hook`: solo se proporcionan bajo `not(feature = "std")`, para publicar ranuras TLS estáticas por núcleo y callbacks en plataformas bare-metal.
- `ExecError`：distingue entre cancelación de tarea, pánico de tarea, falta de ejecutor y ejecutor ya cerrado; en `std` se convierte a `std::io::Error`, y en entornos bare metal a `hio_trait::IoError`, codificando además la causa específica en el campo de código del sistema original, de modo que `JoinResultExt` sigue pudiendo distinguir entre cancelación y pánico. `TaskWakeRef` mantiene un manejador atómico de 8 bytes, y `TaskHdr` mantiene 56 bytes; ambos están fijados mediante `assert_size!` en tiempo de compilación.

## Detalle de las pruebas de rendimiento

${ ./bench/detail.md }
