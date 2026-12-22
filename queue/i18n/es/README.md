# hio_queue

Componentes de colas sin bloqueo y memoria compartida entre procesos en el tiempo de ejecución de hio. Ofrece anillos acotados, entrega con capacidad 1, colas segmentadas no acotadas, así como anillos y slabs paginados sobre mapeos de memoria compartida. El lado del despertar proporciona banderas de tres estados, retroceso sensible a la topología, espera de direcciones dentro del proceso, además de futexes y wait-on-address entre procesos.

Las colas en sí solo emplean operaciones atómicas; el estacionamiento y el despertar recorren llamadas al sistema de la plataforma y, en sistemas sin primitivas de espera de direcciones, recurren a una tabla de cubos de variables de condición dentro del proceso. Las colas de anillo, de ranura única y segmentadas dentro del proceso convergen de forma unificada en la interfaz `RawQueue`, de modo que el selector y la lógica de espera no necesitan distinguir el tipo concreto de cola.

## Evaluación de rendimiento

${ ./bench.md }

## Características principales

- Aislamiento de línea de caché: `CachePad` se alinea a la línea de caché de la arquitectura de destino (128 bytes en x86_64, aarch64, arm64ec, powerpc64); los cursores de productor y consumidor se ubican en líneas distintas para evitar false sharing.
- Anillos acotados: los arrays de slots de `SpscRing`, `MpscRing` y `MpmcRing` se disponen según la capacidad lógica; los ticket numbers omiten las posiciones de cola no utilizadas en cada vuelta; el productor no lee el cursor del consumidor en el camino rápido. `SpscRing` y `LazySpscRing` admiten empuje y extracción por lotes; `MpscRing` admite extracción por lotes; `LazySpscRing` no asigna memoria de slots hasta la primera escritura.
- Handoff de un solo slot: `OneSpsc` utiliza un slot y una palabra de estado atómica; `OneMpsc` y `OneMpmc` utilizan doble slot y ticket numbers; la capacidad lógica es fija en 1, el almacenamiento es inline y no se asigna memoria en el heap.
- Colas segmentadas: `SpscSeg`, `MpscSeg` y `MpmcSeg` no tienen límite de capacidad; los mensajes se organizan por bloques, y los bloques ya leídos pasan a un pool de reserva, de modo que en estado estable no se llama repetidamente al asignador.

  Cada ranura dentro de un bloque lleva los estados `WRITE`, `READ` y `DESTROY`, y el último lector recupera el bloque completo.

  Los productores utilizan CAS para reclamar un número de boleto; el productor que reclama la última ranura disponible del bloque instala el bloque siguiente antes de escribir el valor, de modo que el consumidor, al buscar el bloque siguiente, no se salte un bloque ya recuperado.

  Los consumidores de `MpscSeg` solo leen las ranuras ya publicadas; los consumidores de `MpmcSeg` primero reclaman un número de boleto y luego esperan a que el productor correspondiente escriba el valor.

  El MPMC no acotado cuenta además con `MpmcShardSeg`, que divide el tráfico por hilos de productor: cada carril es una cola segmentada independiente que conserva su propio protocolo completo de recuperación; los productores y consumidores ya no compiten por la misma línea de números de boleto, y los consumidores escanean únicamente los carriles utilizados mediante un mapa de bits `used`.

  Los carriles se instalan bajo demanda y cada uno almacena en caché solo unos pocos bloques de reserva; los carriles no utilizados no asignan bloques de mensajes.
- Banderas de activación: `AwakeFlag` mantiene tres estados: `IDLE`, `NOTIFIED` y `AWAKE`. `mark_notified` retorna directamente si el destino ya está despierto; si detecta que otra activación aún está en tránsito, espera primero a que la reclamación se concrete; si se revoca, reclama nuevamente y emite la llamada al sistema. `reset_to_idle` devuelve la activación que compite con el sueño, evitando la pérdida de activaciones.
- Puerta de sueño unificada: `SleepGate` agrupa el estado de control de acceso, el relleno de línea de caché y el par `light_barrier` / `heavy_barrier` en un solo lugar, compartido entre el selector, el núcleo del runtime y el bucle de UI. Los estados son `IDLE`, `ARMED`, `PENDING` y `SIGNALED`: tras la reclamación se detiene primero en `PENDING`; solo se marca `SIGNALED` si la activación es exitosa; en caso de fracaso retrocede a `ARMED`. Por tanto, la parte que observa una reclamación en tránsito espera a que se concrete, en lugar de tratar una activación no entregada como ya notificada. `AwakeFlag` retira el bit `NOTIFIED` cuando la activación falla, de modo que los reintentos no se vean bloqueados por la propia marca anterior.
- Entrega única: `oneshot` utiliza un único `fetch_or` para publicar el valor y despertar; el receptor puede obtenerlo con una sola lectura. Los despertadores asíncronos se almacenan en línea y no se clonan al reintentar; admite sondeo asíncrono, recepción no bloqueante, cancelación por parte del receptor y cierre basado en `drop`.
- Reanudación y estacionamiento: `Backoff` y `BackoffCfg` avanzan según presupuestos de dos niveles (spín y cesión de CPU); los valores por defecto se eligen según arquitectura y número de CPUs disponibles; `set_cfg` permite sobrescribir la configuración global. El módulo `park` proporciona `wait`, `wait_timeout`, `wake_one`, `wake_all` intra-proceso, así como `Doorbell` con barreras de par asimétricas.
- Interfaz de cola cruda: `RawQueue` unifica operaciones de empuje, extracción, consulta de longitud y capacidad; `RawSelectQueue` usa `try_select` para obtener tokens y `read_token` para mover elementos; las implementaciones MPMC reservan el slot en la fase de selección.
- La huella de layout de la cabecera de memoria compartida se calcula con FNV-1a local; los anillos compartidos y slabs no utilizan ninguna librería de hash. `ihash` solo se emplea en la caché de la tabla de espera de semáforos nombrados en Windows.
- Espera entre procesos: `OsSharedPark` implementa `SharedPark` de [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs). macOS utiliza `os_sync_wait_on_address`, mientras que Linux emplea `FUTEX_WAIT_BITSET` y un plazo basado en un reloj monótono. `ShmParkTable` y `ShmParkCtx` colocan la tabla de recuentos de espera en el mapeo compartido y calculan los desplazamientos a partir de la dirección base del mapeo.
- Anillos y slabs de memoria compartida: `ShmSpscRing` y `ShmMpscRing` representan los punteros internos como offsets de bytes relativos a la base del mapeo, permitiendo la adjunción en distintas direcciones virtuales de distintos procesos. `ShmPagedSlab` ofrece lectura por instantánea mediante páginas fijas, mapas de bits y seqlock generacional.

## Control por funciones

- `default`: activa simultáneamente `std` y `shm`.
- `std`: activa además `hio_trait/std`, `thiserror?/std`, `libc` e `ihash` (solo para objetivos Windows). Añade espera de direcciones dentro del proceso y timbre (`park`, `Doorbell`, `OsSharedPark`), entrega única con `oneshot`, conversión de `ShmError` a `std::io::Error`, y configuración de retroceso detectada según el número de CPU; en Windows, la tabla de espera de semáforos con nombre utiliza `ihash`.
- `shm`: introduce `thiserror`. Añade `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` y `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: activa además `std`. Añade retroceso por hilo y contadores de lectura en curso (`spin_stat::Stats`, `take` y `record_*`), para que las herramientas de medición puedan atribuir las esperas a hilos concretos; los contadores del selector se encuentran en `hio_chan::spin_stat`. Está desactivado por defecto; al activarlo, cada paso de retroceso añade unas cuantas instrucciones más.

Al desactivar `std` (`--no-default-features`), todo el paquete se compila con `#![no_std]` + `alloc`: las colas de anillo y de ranura única dentro del proceso, las colas segmentadas, `Backoff`, `AwakeFlag` y `ShmParkTable`/`ShmParkCtx` siguen estando disponibles; la fase de cesión del retroceso se degrada a `core::hint::spin_loop()`, y las barreras emplean barreras de hardware puras `fence`. Se eliminan `park`, `Doorbell`, `OsSharedPark` y la conversión a `std::io::Error`. Si además se desactiva `shm`, se eliminan también los anillos de memoria compartida, los slabs de memoria compartida, `ShmError` y la dependencia de `thiserror`; en ese caso, el árbol de dependencias no incluye `std`, `libc` ni `windows-sys`.

## Estructura de archivos

Solo las implementaciones referidas externamente por su ruta conservan `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); el resto de los módulos son privados, y los elementos públicos se exportan de forma plana desde la raíz del crate.

- `src/lib.rs`: declaraciones de módulos, control por funciones y exportaciones públicas.
- `src/raw.rs`: traits `RawQueue` y `RawSelectQueue`.
- `src/pad.rs`: envoltura de alineación de línea de caché `CachePad`.
- `src/lap.rs`: aritmética de ticket numbers y mapeo de slots para anillos acotados.
- `src/heap.rs`: reduce la agrupación de la recuperación del montón bajo glibc para evitar que cada liberación active un `malloc_trim`.
- `src/shm_util.rs`: ayuda para la alineación, el cálculo del diseño y la verificación de límites en el área compartida.
- `src/spsc_ring.rs`: anillo SPSC acotado y su variante de asignación perezosa.
- `src/mpsc_ring.rs`: anillo MPSC acotado.
- `src/mpmc_ring.rs`: anillo MPMC acotado.
- `src/turn_ring.rs`: anillo de números de boleto compartido por `MpscRing` y `MpmcRing`; es un tipo interno y no se exporta.
- `src/seg_spare.rs`: pool de bloques de reserva `SparePool` y protocolo de bloques `SpareBlock` para las colas segmentadas; son tipos internos.
- `src/one.rs`: colas SPSC, MPSC y MPMC de capacidad 1.
- `src/seg_spsc.rs`: cola segmentada SPSC sin límite.
- `src/seg_mpsc.rs`: cola segmentada MPSC sin límite, cadena única de ticket numbers, FIFO global entre productores.
- `src/seg_shard.rs`: mecanismo de carriles compartido por las colas divididas de MPSC y MPMC: caché de carriles por hilo, tabla de instalación perezosa, contienda en la primera instalación, recuperación de bloques de reserva, escaneo con mapa de bits y destrucción (con la característica `std`).
- `src/seg_mpsc_shard.rs`: variante dividida por hilos de productor para MPSC no acotado; cada carril es una `MpscSeg` independiente, con orden FIFO dentro del mismo hilo y desorden entre hilos (con la característica `std`).
- `src/seg_mpmc.rs`: cola segmentada MPMC sin límite, cadena única de ticket numbers, FIFO global entre productores.
- `src/seg_mpmc_shard.rs`: variante dividida por hilos de productor para MPMC no acotado; cada carril es una `MpmcSeg` independiente, y los consumidores escanean todos los carriles; con orden FIFO dentro del mismo hilo y desorden entre hilos (con la característica `std`).
- `src/awake.rs`: bandera de activación de tres estados.
- `src/sleep_gate.rs`: puerta de sueño `SleepGate`, que incluye el estado de reclamación en tránsito `PENDING`.
- `src/oneshot.rs`: handoff unidireccional de un solo valor: `OneshotTx`, `OneshotRx` y `oneshot` (función `std`).
- `src/backoff.rs`: reanudación por spín y cesión.
- `src/park.rs`: espera de direcciones, activación y timbre intra-proceso (función `std`).
- `src/barrier.rs`: barreras de memoria en los límites de despertar, divididas en cuatro grupos.
  - Emparejamiento asimétrico: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Al registrar `membarrier` expedited en Linux, la ruta caliente carece de barreras de hardware; Windows usa `compiler_fence` más `FlushProcessWriteBuffers` en la ruta fría; `light_barrier_free` informa si la mitad ligera local está exenta de barreras de hardware, para que el llamante elija entre ambos protocolos.
  - Simétrico SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Auxiliares de sondeo posteriores a RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Barrera de aparcamiento: `park_fence`.
- `src/park_shared.rs`: controlador `SharedPark` entre procesos (función `std`) y tabla de espera compartida disponible sin `std`.
- `src/shm_ring.rs`: anillos SPSC y MPSC de memoria compartida (función `shm`).
- `src/shm_slab.rs`: slab paginado de memoria compartida (función `shm`).
- `src/spin_stat.rs`: retroceso local a hilo y contador de lecturas en vuelo (feature `spin-stats`).
- `src/error.rs`: `ShmError` (función `shm`).

## Uso e interfaz

Los anillos, monohuecos y colas segmentadas intra-proceso implementan `hio_queue::RawQueue`. Los métodos de extremo push y pop son `unsafe`: el llamante debe garantizar que cada cola tenga el número permitido de productores y consumidores: SPSC un productor y un consumidor, MPSC varios productores y un consumidor, MPMC cualquiera. `len`, `cap`, `is_empty` e `is_full` son cursores de solo lectura, seguros para compartir. `MultiProducer` y `MultiConsumer` marcan colas que admiten múltiples productores o consumidores; el canal de alto nivel usa esto para limitar la clonación de descriptores de extremo. `LazySpscRing` solo implementa `RawQueue`; los demás anillos acotados, monohuecos y colas segmentadas implementan también `RawSelectQueue`, para la extracción en dos fases del selector.

### Anillos acotados

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Este ejemplo es el único productor y consumidor.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

La versión completa ejecutable está en `examples/queue_basic.rs` (también demuestra la entrega monohueco y la cola segmentada).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` y `MpmcRing::new(cap)` crean colas con capacidad lógica `cap`.

`SpscRing` y `LazySpscRing` ofrecen `unsafe push_batch` e `unsafe pop_batch`; `MpscRing` ofrece `unsafe pop_batch` (el llamante debe ser el único consumidor). `unsafe pop_batch_mapped` de SPSC avanza el cursor del consumidor incluso si el closure de mapeo entra en pánico; los huecos ya extraídos no se vuelven a leer; el closure de mapeo no debe llamar de vuelta al mismo anillo. `LazySpscRing` no asigna el array de huecos hasta la primera escritura; `is_allocated` informa de ese estado.

`MpscRing` y `MpmcRing` comparten el anillo interno de turnos `TurnRing`, ubican huecos por número de turno, publican elementos con marca de hueco `Release` y barreras asimétricas (barrera ligera del productor, barrera pesada del lado de aparcamiento), y se emparejan con el sondeo de cola vacía del selector; el extremo de consumo de `MpscRing` solo escribe su propia palabra en caché, sin CAS.

### Handoff de un solo slot y colas segmentadas

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Este ejemplo es el único productor y consumidor.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` y `OneMpmc::new()` no aceptan capacidad; la capacidad lógica es fija en 1, y el estado y el slot son inline en la estructura.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` crean colas sin límite. `push` no devuelve fallo, pero es `unsafe`; el llamante debe ser el único productor. `try_pop` exige igualmente un único consumidor. `trim_spare` libera bloques de la piscina de reserva y devuelve la cantidad.

### Activación, reanudación y estacionamiento

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Lado emisor: si el destino ya está despierto, devuelve true sin llamada al sistema; si una activación en tránsito aún no se ha concretado, emite la llamada al sistema por cuenta propia
let already_awake = flag.mark_notified();
// Bucle del destino: publica IDLE y devuelve si existe una activación en competencia
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

La versión completa ejecutable está en `examples/wake_backoff.rs`.

El constructor `new` de `AwakeFlag` devuelve estado `AWAKE`; `set_awake` borra la notificación pendiente; `reset_to_idle` publica `IDLE` antes de dormir. `mark_notified` registra la activación e indica si esta vez es necesaria una llamada al sistema: si el destino está despierto, devuelve verdadero; si solo está el bit `NOTIFIED`, significa que la llamada de otro emisor aún está en tránsito: primero se hace spín acotado y cesión hasta que se concrete; si el destino pasa a `AWAKE`, se considera entregado; si la reclamación se revoca, se reclama de nuevo y se devuelve falso, para que el llamador emita la llamada al sistema.

`BackoffCfg::new(spin_limit, yield_limit)` especifica los presupuestos; `Backoff::new` usa la configuración global actual; `with_cfg` usa una configuración explícita; `with_profile` recibe profundidades de spín y cesión deducidas de `HardwareProfile`; `for_selector_wait` se usa para la espera bloqueante del selector. `spin`, `snooze` y `yield_now` avanzan la secuencia; `is_done` informa del agotamiento del presupuesto; `reset` reinicia. `set_cfg` sobrescribe la configuración a nivel de proceso; `active_cfg` devuelve la configuración en vigor.

Las funciones `wait`, `wait_timeout`, `wake_one` y `wake_all` del módulo `hio_queue::park` operan sobre `AtomicU32`. `Doorbell` ofrece `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` y `park_until`.

### Interfaz de cola cruda

`RawQueue` define `Item` e `IS_BOUNDED` y ofrece los siguientes métodos:

- `unsafe try_push_ptr`: mueve un elemento desde un puntero; en caso de éxito, la propiedad transfiere a la cola.
- `unsafe try_push`, `unsafe try_push_one`: empujan por valor; en fallo devuelven el valor original; el llamante debe ser un productor permitido por la cola. `try_push_one` solo sondea una vez: un anillo lleno falla inmediatamente, sin ejecutar el giro de gracia del extremo bloqueante; esto permite que el envío asíncrono y `try_send` gestionen su propio presupuesto de reintentos.
- `unsafe try_pop`, `unsafe try_pop_final`: extraen un elemento; el llamante debe ser un consumidor permitido por la cola; el último se usa para revalidar en la ruta de espera y selección.
- `len`, `cap`, `is_empty`, `is_full`: consultan longitud y capacidad; en colas sin límite, `cap` devuelve `None`.

`RawSelectQueue` añade `Token` y `CLAIM_ON_SELECT`, y ofrece:

- `unsafe try_select`: intenta seleccionar el siguiente elemento legible y devuelve un token; cuando `CLAIM_ON_SELECT` es true, también reclama el hueco.
- `unsafe read_token`: extrae el elemento según el token.
- `unsafe drop_token`: descarta un token de slot no leído; es obligatorio llamarlo cuando `CLAIM_ON_SELECT` es true.

`MpmcRing`, `OneMpmc`, `MpmcSeg` y `MpmcShardSeg` tienen `CLAIM_ON_SELECT` en true; el resto de implementaciones, en false.

`CachePad<T>` alinea el valor a línea de caché; `CachePad::new` lo construye; el campo público contiene directamente el valor interno.

### Espera entre procesos

`OsSharedPark` implementa `wait_u32`, `wake_one` y `wake_all` de `hio_trait::SharedPark`. macOS resuelve `os_sync_wait_on_address` mediante `dlsym`; Linux usa `FUTEX_WAIT_BITSET` con hora límite en reloj monótono; Miri usa una tabla intra-proceso; en otros sistemas devuelve `Unsupported`. La tabla intra-proceso se particiona por hash de dirección; `wake_one` despierta a todo el balde; los demás esperadores del balde revalidan su valor y se reaparcan; direcciones en conflicto no pierden el despertar.

`ShmParkTable<BUCKET>` es la tabla de conteo de esperas ubicada en la cabecera de la zona compartida; contiene `magic`, `region_hash` y `wait_cnt_li`; `init_in_place(region_hash)` completa la inicialización. En cada balde, la palabra coloca el epoch de rotación en los 16 bits superiores y el conteo de esperas del epoch actual en los 16 bits inferiores. En Windows, la espera entre procesos rota por `epoch & 15` entre 16 semáforos con nombre; dentro de un mismo balde, direcciones distintas no se sustraen el despertar mutuamente.

`ShmParkCtx::new(table, base_addr)` vincula la tabla de esperas con la dirección base de mapeo del proceso actual; `rel_offset` convierte una dirección atómica en un desplazamiento dentro del mapeo. En Windows, este contexto retiene los descriptores de semáforos con nombre abiertos para la espera entre procesos; al destruirse el contexto, se llama `CloseHandle` de forma unificada; ya no hay caché permanente a nivel de proceso.

### Anillos y estructuras paginadas de memoria compartida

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

La versión completa ejecutable está en `examples/shm_ring.rs`.

La dirección base del área compartida de `ShmSpscRing` y `ShmMpscRing` debe estar alineada al menos a 128 bytes; `ShmRingHdr`, `ShmProducerLine` y `ShmConsumerLine` se sitúan en los desplazamientos 0, 128 y 256, respectivamente. El tipo de elemento de ambos anillos debe implementar `Copy`. `ShmPagedSlab` requiere `ShmPlain`, es decir, un tipo `Copy` sin relleno, sin punteros y válido para cualquier patrón de bits; ya se han implementado los escalares y los arrays. `usize` e `isize` se utilizan con el mismo ancho de palabra en ambas partes; para el uso compartido entre arquitecturas distintas, deben sustituirse por tipos de ancho fijo.

Las estructuras personalizadas con `#[repr(C)]` pueden implementarse por cuenta propia siempre que sus campos no contengan relleno:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SEGURIDAD: Los campos están dispuestos de forma compacta, sin relleno, y todos los patrones de bits de los enteros son válidos.
unsafe impl ShmPlain for Row {}
```

Construcción y adjunción:

- `required_byte_len(cap)` devuelve el número exacto de bytes.
- `init_in_slice` inicializa dentro de una rebanada (slice) legible y escribible.
- `unsafe init_raw` inicializa sobre un puntero de mapeo crudo.
- `unsafe attach_raw` y `unsafe attach_shm` adjuntan sobre un mapeo ya inicializado; `attach_shm` recibe un `hio_trait::ShmRegion`.

`ShmSpscRing` ofrece `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` y `cap`. `ShmMpscRing` ofrece `try_push`, `try_pop`, `len`, `is_empty` y `cap`.

El anillo SPSC aísla el estado del productor y del consumidor, ideal para que cada PID de proceso de trabajo use un anillo. El anillo MPSC supone confianza mutua entre productores: si un productor se bloquea tras reclamar `tail` pero antes de publicar `slot.turn`, el consumidor se detendrá en ese slot incompleto.

`ShmPagedSlab<T: ShmPlain>` asigna ranuras dentro de un área preasignada y fija, y proporciona `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` y `for_each_live`.

Si el closure de `update` provoca un panic, la ranura recupera su estado `TAG_LIVE` anterior a la actualización; la carga útil no se modifica y el identificador antiguo sigue siendo válido. Las ranuras ya asignadas reparan los bits del mapa de bits que un `free` tardío haya borrado por error.

Si el lado que escribe falla durante `alloc` o `update`, la ranura quedará permanentemente en estado de escritura: `free`, `update` y `try_read_snapshot` fallarán siempre con ella, y ya no volverá a asignarse. Los límites de fallo del lado del anillo se describen en la documentación del módulo de `src/shm_ring.rs`; este punto corresponde al lado del slab.

El estado de las ranuras se indica mediante `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` y `TAG_RETIRED`. Cuando la generación alcanza `SHM_GEN_MAX`, la ranura se retira de forma permanente. `ShmHandle` empaqueta el número de página, el número de ranura y la generación, y proporciona `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` y `from_u64`.

`ShmError` incluye `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` y `SlabFull`. `ShmSlabHdr` es la estructura de encabezado del slab que se exporta; la estructura de las ranuras no se exporta externamente.

## Detalle de la evaluación de rendimiento

${ ./bench/detail.md }
