# hio_mock

El backend de caos determinista de hio, orientado al bucle de eventos mononúcleo, ofrece inyección de fallos reproducible, sistema de archivos y red en memoria pura, y un reloj de avance manual. Coloca el envío, la completación, la cancelación y la recuperación de operaciones de tipo completación en el mismo bucle de pruebas, de modo que las rutas de copia cero, préstamo de búferes y recuperación de páginas puedan verificarse repetidamente sin un kernel real.

## Evaluación de rendimiento

${ ./bench.md }

## Características principales

- Inyección de fallos de un solo núcleo: todas las operaciones se encolan en el driver de un mismo hilo; según la semilla se inyectan finalizaciones desordenadas, transferencias cortas, agotamiento de buffers gestionados y finalizaciones tardías.
- Tabla de ranuras paginadas: `PagedSlab` aloja 64 ranuras en tránsito en páginas de 4 KB; las páginas completamente vacías se liberan durante la recuperación periódica o manual según un nivel de agua de media móvil exponencial; la recuperación eleva `gen_floor`, por lo que las finalizaciones tardías no afectan ranuras reutilizadas.
- Copia cero de dos fases: `tcp_send_zc` primero recibe una completación con `MORE`, el búfer sigue retenido por el kernel; luego `NOTIF` despierta la tarea y devuelve el mismo bloque; cuando la tarea se descarta, el token de `hio_slab::RawGuard` deja la propiedad en la ranura y solo se libera al llegar la notificación.
- Alineación de capacidades: `cap()` solo declara las capacidades de las implementaciones reales; la red en memoria no dispone de descriptor TLS del kernel, por lo que `ktls` es falso.
- Backend puramente en memoria: `MockFs` almacena el árbol de directorios y el contenido de los archivos, `MockNet` conecta los extremos de flujos mediante un anillo de bytes, y los datagramas admiten envío y recepción por lotes, descarga segmentada, envío y recepción con conexión establecida (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL y bits de notificación de congestión explícita.
- Inyección de señales en estado de memoria: `SignalState` gestiona las escuchas de `MockSignal` mediante una lista de slots libres; `inject_signal` e `inject_signal_err` latchingean la entrega y los fallos según la máscara de señales, sin pérdida de eventos entre `await` consecutivos y sin necesidad de llamadas al sistema ni instrucciones atómicas.
- Reloj manual: `MockClock` no lee la hora del sistema operativo; el bucle de prueba lo avanza paso a paso y el driver avanza un milisegundo fijo por paso.
- Semilla reproducible: la misma semilla de `ChaosCfg` produce la misma secuencia de fallos; los contadores y los cambios de ranuras y páginas pueden compararse paso a paso.

## Distribución de archivos

| Archivo                  | Contenido                                                                                                                   |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Exportación de módulos; todas las interfaces públicas se importan desde la raíz del paquete.                                |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` y flujos aleatorios.                              |
| `src/clock.rs`           | `MockClock` y la constante de nanosegundos por milisegundo.                                                                 |
| `src/wake.rs`            | `MockWake`, registro de despertar local al hilo y numeración del driver.                                                    |
| `src/signal.rs`          | `SignalState`, `MockSignal` y lista de slots libres de señales.                                |
| `src/topo.rs`            | `MockTopo` y el fijo layout de 12 procesadores.                                                                             |
| `src/fs/`                | Árbol de directorios puramente en memoria de `MockFs` y manejadores de `MockFile`.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Implementaciones en memoria de `FsExtDriver` y `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` y `MockUnboundSock`.                                                 |
| `src/net_ext.rs`         | Ajustes, inspección y datagramas de dispersión de `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simulación de `ProcSpawnDriver`, `ShmDriver` y `TtyDriver`, así como `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simulación de `MountWatchDriver`, `WatchDriver` y `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` y contadores de inyección de fallos extendidos.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, cola de operaciones y diversas tareas asíncronas.                        |
| `examples/mock_chaos.rs` | Demostración completa: topología, cero copias, cancelación, archivos, préstamo de buffers, recuperación de páginas y reloj. |

## Uso e interfaces

```rust
//! Conduce el backend de caos determinista en un solo hilo: explora la topología simulada, emplea envío de copia cero de dos fases,
//! cancela el futuro mientras el kernel aún retiene el búfer, envía el archivo simulado por streaming al socket simulado,
//! arrienda un búfer de recepción gestionado y contrae páginas de ranuras de 4 KB.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its scenario report to stdout"
)]

use core::num::NonZeroU32;
use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IntoPathView, IoDriver, NetDriver, OpenOpt, Placement,
  Platform, SendFileDriver, TcpDriver, Topology,
};

/// Semilla del flujo de fallos reproducible.
const SEED: u64 = 0x5eed_cafe;
/// Carga para la demostración de copia cero.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Carga para escribir en el archivo simulado.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Carga para la recepción gestionada.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nanosegundos equivalentes a un milisegundo simulado.
const NS_PER_MS: u64 = 1_000_000;
/// Número de ranuras enviadas en la demostración de contracción de páginas, superior a dos páginas de 4 KB.
const BURST_CNT: usize = 130;

/// Consulta `fut` entre pasos del bucle hasta que complete.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// Imprime la topología de 12 CPU y dos nodos junto con una colocación de núcleo.
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// Ejecuta un envío de copia cero de dos fases y devuelve el mismo búfer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Fase uno: el kernel entrega `MORE` y retiene el búfer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Fase dos: `NOTIF` despierta el futuro y devuelve el mismo búfer.
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// Descarta el futuro de copia cero mientras el kernel aún retiene el búfer.
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // El futuro ya no existe, pero la ranura aún retiene el búfer.
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// Escribe en el archivo simulado, reserva espacio y lo envía por streaming al socket simulado.
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(
    driver,
    driver.file_open(Path::new("/mock.bin").into_path_view(), opt),
  )
  .expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// Arrienda un búfer de recepción gestionado y tolera un agotamiento inyectado.
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// Llena varias páginas de ranuras y luego devuelve las páginas libres al asignador.
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // Espera a que lleguen y se descarten completaciones tardías de páginas recuperadas.
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// Lee dos relojes y avanza manualmente el tiempo del driver.
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// Imprime los contadores recopilados por el motor de caos.
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(NonZeroU32::new(2).unwrap())
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

Para una demostración completa y ejecutable, véase [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Interfaces

### Driver y plataforma

`MockPlatform` implementa `Platform`: `probe_topo` devuelve `MockTopo`, `new_driver` devuelve el driver y el manejador de despertar; los tipos asociados `Topo`, `Wake` y `Driver` son respectivamente `MockTopo`, `MockWake` y `MockDriver`.

`MockDriver` mantiene el estado de todo el bucle de prueba; solo puede usarse en el hilo que lo creó.

- `new` / `with_chaos`: crea un controlador estable según `DriverCfg`, o con una configuración explícita de caos; ambos devuelven `Rc<Self>` y `MockWake`. Un `DriverCfg` con geometría inválida se rechaza con `InvalidInput` antes de registrar cualquier estado del controlador.
- `tick`: transfiere la cola temporal a la lista de en tránsito y avanza un paso; devuelve la cantidad de operaciones completadas en ese paso.
- `advance_clock` / `now_ns`: avanza o lee el tiempo simulado manualmente.
- `chaos_stat`: recupera una instantánea de los contadores.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: número de ranuras en tránsito, páginas de 4 KB, piso de generación y páginas recuperadas acumuladas.
- `raw_wait_slot_cnt`: número original de ranuras de espera de preparación; un valor de cero indica que no hay fugas de ranuras.
- `tcp_pair` / `uds_pair`: crea un par de extremos de flujo ya conectados.
- `set_direct_io`: elige si aceptar una apertura sin búfer.
- `take_wake_cnt` / `take_wake_record`: lee y pone en cero el registro local de despertares; el segundo devuelve además el núcleo de origen de la última entrada registrada en el hilo propietario mediante `wake_from_core`.
- Implementa `Clock`: `now_ns` reenvía al reloj simulado.
- Implementación de `IoDriver`: `flush_submit` vacía la cola de espera, `submit_wait` solo avanza un paso virtual e ignora el `timeout`, `reclaim_idle` recupera de inmediato las páginas ociosas, y `local_wake` devuelve un manejador de despertar que apunta al bucle local. El mock no park hilos reales: el estado de red y de archivos pertenece al hilo propietario, y entre dos pasos no existe ninguna fuente externa capaz de completar una operación; el despertar remoto solo unpark al hilo propietario y requiere un park real para ser observable. El bloqueo real además rompería la determinación e impediría la verificación con Miri, por lo que la semántica de espera exige que el llamador consulte la completación y vuelva a avanzar, y no debe interpretarse según la semántica de bloqueo del `submit_wait` del kernel.
- Implementa además `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` y `FsDriver`, encolando peticiones de archivos y sockets en la misma lista de en tránsito.

### Configuración y contadores de caos

`ChaosCfg` describe las tasas de fallo; los campos porcentuales se recortan a 100 al configurarse mediante los métodos `with_*`.

- `seed`: semilla del flujo de aleatoriedad reproducible.
- `reorder_pct`: porcentaje de finalizaciones desordenadas.
- `short_io_pct`: porcentaje de transferencias truncadas.
- `short_max_len`: longitud máxima en bytes de las transferencias cortas.
- `enobufs_pct`: porcentaje de fallos en la asignación de buffers gestionados.
- `zc_notif_delay_max`: número máximo de intervalos de retardo antes de la notificación de copia cero; su tipo garantiza un valor no nulo.
- `stale_cqe_pct`: porcentaje de finalizaciones tardías que se dejan pendientes.
- `reclaim_every_tick`: frecuencia de recuperación de páginas inactivas en latidos; cero la desactiva.
- `new`: configuración en reposo sin inyección de fallos; `Default` es equivalente a `new(0)`.
- `stress`: configuración de alta intensidad: 40 % de desorden, 35 % de transferencias cortas, límite de transferencia corta de 64 bytes, 15 % de agotamiento, retardo de notificación de 3 latidos, 30 % de tardías y recuperación cada 16 latidos.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: sobrescribe cada campo individualmente.

`ChaosStat` guarda contadores: `submit_cnt` número de envíos, `complete_cnt` número de completaciones, `reorder_cnt` número de reordenes, `short_io_cnt` número de transferencias cortas, `enobufs_cnt` número de agotamientos (se cuentan tanto el agotamiento de la piscina como el inyectado), `zc_more_cnt` número de primeras completaciones con `MORE`, `zc_notif_cnt` número de completaciones de notificación, `cancel_cnt` número de tareas en vuelo descartadas, `orphan_drop_cnt` número de ranuras huérfanas liberadas (se cuentan tanto las huérfanas liberadas al completar como los extremos no adoptados liberados al destruirse en cualquier hilo), `stale_cqe_injected_cnt` número de completaciones tardías inyectadas, `stale_cqe_ignored_cnt` número de completaciones tardías descartadas, `reclaim_page_cnt` número de páginas recuperadas.

`is_enobufs` determina si un error es un agotamiento inyectado: clasificado como `OutOfMemory` y cuyo código de sistema coincide con la marca inyectada `105`. El valor de error es de cero asignaciones; el agotamiento de la piscina y el inyectado devuelven el mismo error.

### Topología

`MockTopo` simula 2 nodos de acceso de memoria no uniforme; cada nodo tiene 2 núcleos de rendimiento y 2 de eficiencia energética, y cada núcleo de rendimiento lleva 2 hermanos de superhilos, para un total de 12 procesadores lógicos.

- `new` / `with_cpu_li` / `Default`: construye el layout por defecto o según la lista de procesadores aportada por el llamador.
- `reset_pin`: borra el registro de fijación de núcleo del hilo actual.
- `Topology`: `probe` devuelve el layout fijo, `allowed_cpu_li` proporciona la lista de procesadores, `pin_current` registra el procesador actual y `pin_verify` verifica el registro.

### Despertar

`MockWake` es un manejador de despertar entre hilos; implementa `RemoteWake`.

- `wake` / `wake_from_core`: en el hilo propietario incrementan el contador; `wake_from_core` además registra el núcleo de origen. En cualquier otro hilo ambos solo llaman a `Thread::unpark` y no modifican el registro.
- Los despertares que llegan tras la destrucción del driver no recrean la entrada del registro; el registro local al hilo no se retiene.
- `MockDriver::take_wake_record` lee y pone en cero el contador y el último núcleo de origen; `take_wake_cnt` solo devuelve el contador, pero también lo pone en cero.

### Reloj

`MockClock` es un reloj monótono que no lee la hora del sistema operativo.

- `new`: queda detenido en el momento cero.
- `now_ns` / `tick_cnt`: nanosegundos actuales y pasos ejecutados.
- `advance` / `advance_ns`: avanza por intervalo de tiempo o nanosegundos, con suma saturada.
- `step_tick`: avanza los nanosegundos indicados e incrementa el contador de pasos en uno.
- `Clock::now_ns`: mismo nombre que el método propio; reenvía a la misma lectura.

### Sistema de archivos

`MockFs` es la implementación en memoria pura detrás de `FsDriver`: la raíz es `/`, las rutas se dividen por `/` y `\` y se resuelven `.` y `..`, cada archivo abierto corresponde a un manejador y los listados de directorio van ordenados por nombre. `MockFile` es un manejador numerado que implementa `Debug`.

- Al abrir, se comprueban `direct`, `create`, `create_new` y `truncate`; la ruta padre debe ser un directorio; la creación exclusiva devuelve `AlreadyExists` si el nombre ya está ocupado (incluidos enlaces simbólicos colgantes), sin seguir el enlace del último segmento.
- Abrir en modo solo de anexado otorga permisos de escritura; las escrituras siempre se sitúan al final del archivo; los archivos nuevos utilizan los bits de permiso proporcionados por el llamador, sin aplicar la umask del sistema anfitrión; reabrir no modifica los permisos existentes.
- Las lecturas y escrituras comprueban permisos según el modo de apertura; las escrituras de anexado se sitúan al final del archivo; las escrituras no vacías expanden el archivo rellenando con ceros; las escrituras vacías devuelven cero, sin alterar la longitud ni la marca de tiempo; `file_alloc` solo reserva capacidad; `file_set_len` ajusta la longitud; se rechazan las longitudes que exceden el espacio de direcciones y los fallos de reserva devuelven falta de memoria.
- Los descriptores originales registrados conservan el modo de apertura y el inode vivos desde el momento del registro; solo pueden ser asumidos una vez, y el cierre posterior a la asunción libera la referencia original.
- Las operaciones de directorio cubren creación, creación recursiva, eliminación de archivos, eliminación de directorios vacíos, renombrado, sincronización de directorio y listado; la raíz no puede eliminarse ni renombrarse, y el renombrado no permite mover un directorio dentro de su propio subárbol.
- Situaciones como rutas no válidas en UTF-8, rangos que desbordan el espacio de direcciones y directorios no vacíos se mapean a los correspondientes `io::ErrorKind`.

El tipo asociado `File` de `FsDriver` es `MockFile`; los métodos incluyen `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, así como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

El `send_file_raw` de `SendFileDriver` lee el intervalo indicado del archivo simulado y lo escribe en el extremo de flujo, devolviendo el número de bytes reales.

### Pool de buffers y sockets

`MockBufPool` se crea mediante `NetDriver::buf_pool_new` y almacena un número fijo de bloques inicializados a cero.

- `total_cap` / `buf_len` / `free_cnt`: número total de bloques, bytes por bloque y bloques libres actuales.
- El fallo de obtención de bloque informa `ENOBUFS`; el agotamiento inyectado también llega al mismo error; `buf_acquire` y las rutas de recepción gestionada comparten el mismo contador de inyección, por lo que el agotamiento de la piscina en la recepción gestionada UDP también es visible en el mock.
- `MockManagedBuf` es un bloque prestado: `as_slice` devuelve el prefijo inicializado, `cap` da la capacidad total del bloque; implementa `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` y `SetLen`; al destruirse, devuelve el bloque al pool.

`MockSock` es un manejador de socket registrado en el driver. `MockUnboundSock` es un manejador abierto por el driver pero aún no entregado al bucle de eventos; `sock_adopt` verifica la coherencia del driver y del hilo propietario, y un manejador ajeno informa `Unsupported`; un manejador aceptado pero no adoptado, al destruirse ya sea en el hilo local u otro, escribe el número de extremo en la cola de liberación compartida del driver, que lo libera en el siguiente paso, cumpliendo el contrato de `Send` y propiedad lineal de `UnboundSock`.

Los métodos de `NetDriver` son `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` y `sock_close`; los dos métodos de adopción desde sockets de la biblioteca estándar devuelven `Unsupported`.

`TcpDriver` sobrescribe `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` y `tcp_shutdown`; `tcp_connect_with` primero se conecta y luego envía el búfer. Las conexiones aceptadas mediante escucha comodín utilizan el destino de la llamada del cliente como dirección local; cuando se agotan los puertos temporales, la vinculación reporta `AddrInUse`. Ejecutar accept en un socket de flujo sin haber llamado antes a `listen` finaliza con `InvalidInput`.

`UdpDriver` sobrescribe `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` y `udp_send_gso`; además, ofrece las versiones no bloqueantes `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` y `try_send_gso`. `udp_recv_meta_from` y la ruta por lotes informan los mismos metadatos: `len` no supera la capacidad del búfer de recepción, `truncated` indica que el datagrama fue recortado, y el tamaño de segmento y los bits ECN se conservan tal cual; `udp_recv_managed_from` por defecto obtiene bloques mediante `buf_acquire` y comparte la inyección de agotamiento con otras obtenciones gestionadas. La carga segmentada predeterminada es de 1472 bytes; los puertos temporales de datagramas se asignan a partir de 50000 y, al agotarse, el enlazado genera `AddrInUse`.

`UdsDriver` cubre `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` y `uds_shutdown`; la tabla de rutas en escucha garantiza que una misma ruta solo puede vincularse una vez, y la dirección local se representa con la dirección no especificada.

### Extensión de la simulación de caos

- `ExtChaosCfg` y `ExtChaosStat`: inyectan respectivamente desbordamiento de observación de directorios (`watch_overflow_pct`), desorden (`watch_reorder_pct`), conflictos de bloqueo por bytes (`lock_conflict_pct`), límite de cuota de manejadores UDS (`handle_quota_cap`) y truncamiento de mensajes de control (`cmsg_trunc_pct`).
- Contrato de cobertura: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, enlaces duros, enlaces blandos, bloqueos por rango, marcas de tiempo y lecturas/escrituras vectoriales), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` y `TtyDriver`, todos en un solo núcleo, sin llamadas al sistema y adaptados a las comprobaciones estrictas de Miri.
- Manejadores correspondientes: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` devuelve el `MockSpawnRecord` de dicho pid, que registra el programa, los argumentos, el entorno, el directorio de trabajo, los manejadores heredados, las señales entregadas y el estado de suspensión.

## Detalles de la evaluación de rendimiento

${ ./bench/detail.md }
