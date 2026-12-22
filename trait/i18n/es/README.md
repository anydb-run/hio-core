[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Capa de contrato puro del runtime de hio, que abarca la transferencia de buffers, scatter/gather, procesamiento por lotes de datos, topología de hardware, wake entre núcleos, así como interfaces de plataformas, protocolos y controladores de archivos.

Las llamadas al sistema de tipo completado aún requieren retener el buffer durante su ejecución, por lo que `IoBuf` descompone el buffer en un token de propiedad y la dirección y longitud necesarias por el kernel; al retornar la llamada, el token lo restaura.

Los tokens con el mismo layout reescriben el buffer de pila original; la descomposición y la restauración no generan asignaciones adicionales. Si el layout del token difiere, se usa una tabla de tokens independiente y se restauran los elementos ya descompuestos al expandir.

## Características principales

- Cero dependencias externas: solo la biblioteca estándar; errores y diagnósticos escritos a mano, para reenvío transparente desde capas superiores.
- Cero asignaciones adicionales por buffer individual: la descomposición de `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` y marcos de longitud fija personalizados solo transfiere la propiedad.
- Reescritura in situ de contenedores: `Vec<B>` y `Box<[B]>` reescriben el buffer de pila original cuando el token y el elemento comparten layout; solo con layout diferente se asigna una tabla de tokens por separado; un pánico a mitad de la descomposición restaura los tokens ya generados, sin fugas de elementos.
- Cero ramas de plataforma: no hay compilación condicional por plataforma; la detección, el anclaje de núcleos y el wake lo implementa cada backend de sistema.
- Exportación de un solo camino: todos los tipos públicos se importan directamente desde la raíz del crate, por ejemplo `hio_trait::UdpBatch`.
- Aserciones de layout en tiempo de compilación: `assert_size!` y `assert_align!` fijan el tamaño en bytes y la alineación de las estructuras clave.

## Uso e interfaces

```rust
use std::slice::from_raw_parts;

use hio_trait::{IoBuf, IoSliceRaw, IoVecBuf};

fn main() {
  // Read side: the kernel gets the address, the token keeps the owner alive.
  let text = String::from("hello");
  let (raw, head, len) = text.into_raw();
  // SAFETY: `head` covers `len` initialized bytes owned by `raw`.
  let seen = unsafe { from_raw_parts(head, len) };
  assert_eq!(seen, b"hello");
  // SAFETY: `raw` came from the matching `into_raw` call on a `String`.
  let text = unsafe { <String as IoBuf>::from_raw(raw) };
  assert_eq!(text, "hello");

  // Scatter/gather: one table entry per buffer, tokens stay on the stack.
  let buf_li = [b"GET ".to_vec(), b"/index HTTP/1.1\r\n\r\n".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: every entry stays valid while `raw` owns the element allocations.
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  assert_eq!(first, b"GET ");
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let _buf_li = unsafe { <[Vec<u8>; 2] as IoVecBuf>::from_raw(raw) };
}
```

Ver demostración completa en [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Interfaces

Los traits de buffer, scatter/gather y procesamiento por lotes son `unsafe`: el implementador debe garantizar que la dirección es estable durante el período de préstamo y que el token posee íntegramente la propiedad de la asignación.

### Transferencia de buffers

`IoBuf` buffer de solo lectura.

- `as_init`: prefijo inicializado.
- `buf_ptr` / `buf_len` / `is_empty`: dirección, longitud y comprobación de vacío del prefijo.
- `into_raw`: descompone en token de propiedad, dirección y longitud.
- `from_raw`: restaura el buffer a partir del token, aceptando tokens generados tanto por la ruta de lectura como de escritura.

`IoBufMut` buffer escribible, hereda de `IoBuf` y `SetLen`.

- `as_uninit`: vista no inicializada de toda la capacidad.
- `buf_mut_ptr` / `buf_cap`: dirección escribible y capacidad total.
- `into_raw_mut`: descompone en token, dirección escribible y capacidad total.

`SetLen` ajusta la longitud inicializada visible.

- `set_len`: la nueva longitud no debe exceder la capacidad; los bytes anteriores deben estar inicializados; un buffer sin capacidad restante mantiene visible toda la sección.

`IoBuf` se implementa para `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` y `&'static str`; `IoBufMut` y `SetLen` solo se implementan para las tres primeras.

### Scatter/Gather

`IoSliceRaw` y `IoSliceMutRaw` son elementos de tabla `#[repr(C)]` que corresponden a `iovec`, cada uno con la constante `EMPTY` de elemento vacío; el layout de `WSABUF` difiere y se requiere conversión campo a campo.

`IoVecBuf` vector de buffers de solo lectura.

- `vec_len` / `total_len`: número de elementos y suma de longitudes inicializadas.
- `into_raw_vec`: escribe `min(vec_len, dst_li.len())` elementos de tabla y devuelve la cantidad escrita.
- `from_raw`: restaura el contenedor a partir del token.

`IoVecBufMut` vector de buffers escribibles.

- `vec_len` / `total_cap`: número de elementos y suma de capacidades.
- `into_raw_mut_vec`: escribe `min(vec_len, dst_li.len())` elementos de tabla escribibles.
- `from_raw`: restaura el contenedor a partir del token.
- `set_vec_len`: distribuye la longitud total en orden; los elementos restantes se ponen a cero.

`[B; N]` coloca el token en pila; `Vec<B>` y `Box<[B]>` reescriben in situ cuando el token y el elemento comparten layout; solo con layout diferente se crea una tabla de tokens aparte.

### Procesamiento por lotes de datos

`UdpBatch` lote de datagramas enviados en una sola llamada.

- `batch_len` / `batch_cap`: cantidad actual de datagramas y número máximo de huecos.
- `into_raw_batch`: escribe simultáneamente los elementos de carga y las direcciones de destino; la cantidad escrita es el mínimo entre `batch_len`, la tabla de carga y la tabla de direcciones.
- `from_raw_batch`: restaura el lote a partir del token.

`UdpBatchMut` lote de datagramas recibidos en una sola llamada.

- `batch_len` / `batch_cap`: número de huecos y número máximo de huecos.
- `into_raw_mut_batch`: escribe elementos de carga escribibles.
- `from_raw_mut_batch`: restaura el lote a partir del token.
- `set_batch_len`: aplica los metadatos en orden; los huecos de cola sin reportar se ponen a cero; no modifica `batch_len`.

`UdpPktMeta` metadatos de finalización de un datagrama individual.

- `addr`: dirección de origen al recibir o de destino al enviar.
- `len`: longitud de la carga.
- `gso_seg`: tamaño en bytes del segmento reportado por la descarga en el lado de recepción; no es el número de segmentos.
- `ecn`: bit de notificación explícita de congestión del datagrama.

### Topología de hardware y anclaje de núcleos

`Topology` describe los núcleos lógicos disponibles para el proceso y selecciona el objetivo de anclaje según la estrategia de placement.

- `probe`: detecta la topología local.
- `allowed_cpu_li`: subconjunto de núcleos donde puede ejecutarse el proceso; ya refleja las restricciones de `cpuset` y `taskset` del contenedor.
- `select_core_li`: selecciona como máximo `cnt` núcleos según `Placement`; devuelve una tabla vacía si `cnt` es 0 o el conjunto disponible está vacío.
- `pin_current` / `pin_verify`: ancla el hilo actual al núcleo especificado y verifica mediante lectura.

`Placement` por defecto `PerfCoreFirst`: primero toma los hilos primarios de todos los núcleos de rendimiento, luego los de eficiencia energética y finalmente completa con los hermanos de SMT de ambos tipos; `Auto` rellena primero los núcleos físicos y luego usa los hermanos, sin distinguir núcleos grandes de pequeños; `PinList` mantiene el orden del llamante, descarta los IDs fuera del conjunto disponible y conserva solo la primera aparición de IDs duplicados.

`CpuInfo` registra `id`, `kind` (`Perf` / `Eff`), `numa` y `smt_group`; los hilos de un mismo núcleo físico comparten `smt_group`. `CoreId` y `NumaId` son los tipos de identificador correspondientes.

### Wake entre núcleos y tickets de destrucción

Cada núcleo posee en exclusiva su estado de tarea `!Send`; otros núcleos e hilos externos no pueden liberarlo. `DropTicket` solo devuelve el puntero y su función de liberación al núcleo creador, donde el hilo de ese núcleo lo ejecuta.

- `RemoteWake`: `wake` interrumpe el bucle de eventos del núcleo objetivo; `wake_from_core` por defecto reenvía a `wake`, pero el backend puede especializarse en una ruta de envío directo.
- `DropReturn::send_ticket`: el productor envía el ticket de vuelta al núcleo objetivo; si falla, recupera el ticket y puede reintentarlo o dejarlo para liberarlo cuando el núcleo propietario sea accesible.
- `WakeSink`: cola de tickets en el lado del núcleo objetivo; `drop_return` obtiene el manejador del productor, `drain_ticket_li` los ejecuta uno a uno y devuelve la cantidad, `has_pending` permite al bucle principal decidir si hay que vaciar; el closure debe ejecutar o retener el ticket, descartarlo supone una fuga de la asignación que protege.
- `DropTicket`: `new` (no seguro) envuelve un puntero y una función de liberación; `exec_on_owner` lo ejecuta en el núcleo propietario; no es `Copy` ni `Drop`, el mismo ticket no puede ejecutarse dos veces, descartarlo es una fuga explícita, no una liberación silenciosa en el hilo equivocado.

### Plataformas y red pública

`Platform` selecciona un backend a la vez y asocia `Topo`, `Wake` y `Driver`.

- `probe_topo`: detecta la topología de hardware.
- `new_driver`: crea el controlador del bucle de eventos y el manejador de wake según `DriverCfg`; el controlador se devuelve como `Rc` y permanece en el hilo que lo creó.

`IoDriver` lo impulsa un hilo de un solo núcleo.

- `flush_submit`: envía las operaciones en cola y devuelve la cantidad entregada al kernel; la cantidad por turno la determina `submit_all`.
- `submit_wait`: primero envía y luego espera la finalización; `None` espera hasta completar, un wake o una señal; `Some` limita la duración de la espera.
- `reclaim_idle`: gancho de recuperación en ociosidad, aproximadamente una vez por segundo, implementación vacía por defecto.
- `local_wake`: obtiene el manejador de wake de ese bucle.

`DriverCfg` describe las capacidades de los anillos, común a todos los backends.

- Por defecto `sq_cap` es 256, `cq_mult` es 2, `fixed_fd_cap` es 0 y `submit_all` es `true`.
- `cq_mult` es el multiplicador de huecos de la cola de finalización respecto a la de envío; un valor mayor que 1 absorbe finalizaciones que llegan cuando el bucle está ocupado.
- Si `fixed_fd_cap` es 0 se desactiva el registro fijo de descriptores; el backend vuelve a enviar descriptores operación a operación.
- Si `submit_all` es true, cada turno envía todas las operaciones en cola; si no, se envían por lotes.

`NetDriver` sobre `IoDriver` solo establece los manejadores y la piscina de buffers.

- Tipos asociados: `UnboundSock` (movible entre hilos), `Sock` y `BufPool` (retenidos por el controlador), y `ManagedBuf` (extraído de la piscina).
- `sock_open` / `sock_adopt`: el primero abre y configura un manejador no registrado en el hilo del controlador; el `UnboundSock` devuelto es movible entre hilos; el segundo lo asume en el hilo del núcleo objetivo, y cada manejador solo se asume una vez.
- `sock_from_std_tcp` / `sock_from_std_udp`: asume manejadores de la biblioteca estándar ya conectados o vinculados, sin reabrir el descriptor.
- `buf_pool_new`: crea una piscina de `buf_cap` buffers de `buf_len` bytes.
- `sock_close`: cierra el manejador y finaliza una vez que el kernel libera el descriptor.
- `sock_drop`：contrato de desestructuración síncrona; por defecto, descarta el descriptor directamente. La desestructuración en capas superiores lo libera en el hilo de llamada con cero asignaciones mediante él, sin encolar tareas ni exigir que el bucle de eventos esté en ejecución; el backend puede sobrescribirlo para devolver de inmediato la entrada del registro o el slot de disponibilidad.

`Domain` es `V4` / `V6`; `from_addr` obtiene la familia a partir de la dirección. `SockType` es `Stream` / `Dgram`. `SockCfg` describe las opciones al abrir: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` y `v6_only`; todas desactivadas o `None` por defecto, a criterio del sistema.

### Protocolos ortogonales y controlador de archivos

`TcpDriver` sobre `NetDriver` ofrece operaciones de flujo de bytes.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: devuelve un manejador no registrado y la dirección del extremo; el manejador se asumirá más tarde mediante `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: el segundo puede incluir el primer tramo de datos en el handshake; los backends que no puedan hacerlo lo envían tras completar la conexión.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: el último recupera un `ManagedBuf` directamente de la piscina y ya no devuelve el número de bytes.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: si el cero-copia no está disponible, cae a envío ordinario; devuelve los bytes entregados al kernel, sin garantizar que no se hayan copiado.
- `tcp_shutdown`: cierra por mitad o por completo según `Shutdown`.

`AsDriverSock<D>` expone el controlador y el manejador desde el wrapper de socket: `driver` devuelve `&Rc<D>` y `driver_sock` devuelve `&D::Sock`.

`KtlsKey` almacena el material de claves para la descarga de TLS en el kernel: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` y `seq`; `key_slice` / `iv_slice` solo devuelven los bytes válidos; `Debug` oculta las claves; la destrucción borra con escritura volatile. `KtlsVersion` es `Tls12` / `Tls13`, `KtlsCipher` es `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` ofrece descarga opcional: por defecto `ktls_raw_fd` devuelve `None` e `install_ktls` devuelve no soportado; `&T` y `&mut T` reenvían automáticamente.

`UdpDriver` ofrece tanto rutas asíncronas como no bloqueantes.

- `udp_bind` / `udp_connect` / `udp_local_addr`; tras conectar, pueden usarse llamadas más económicas de datagramas con conexión.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: el backend puede aceptarlas y luego ignorarlas; `gso_max_seg` es el número de bytes de carga por segmento; 1 indica no disponible.
- `udp_recv_from` / `udp_send_to`: un solo datagrama.
- `udp_recv_batch` / `udp_send_batch`: devuelven el número de datagramas, no el de bytes.
- `udp_send_gso`: parte en segmentos contiguos de `seg_size` bytes y devuelve el total de bytes de carga, no el número de segmentos.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: solo intentan una vez; únicamente `WouldBlock` o `EAGAIN` devuelve `None`.

`UdsDriver` unifica los flujos locales mediante rutas de archivo.

- `uds_bind`: crea y vincula un manejador de escucha, retido directamente por el controlador.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: envía y recibe de forma atómica listas de manejadores nativos junto con los mensajes.

`WatchDriver` y `MountWatchDriver` integran la supervisión del sistema y los cambios de montaje de volúmenes en un mismo bucle de eventos.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` y `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` y `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` y `TtyDriver` proporcionan contratos de creación de procesos y de modo de terminal multiplataforma, donde `ProcSignal` incluye `Interrupt`, `Terminate`, `Kill`, `Suspend` y `Resume`.

`FsDriver` sobre `IoDriver` ofrece operaciones de archivos y directorios.

- `direct_supported`: por defecto `false`; si es true, el llamante puede intentar `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: consume el manejador; usarlo después de cerrar es un error de compilación.
- `file_drop`：contrato de desestructuración síncrona; por defecto, descarta el descriptor directamente. Al desestructurar `File`, lo libera en el hilo de llamada con cero asignaciones mediante él; junto con `file_close` forma un doble carril; el backend puede sobrescribirlo para devolver de forma síncrona el descriptor y el estado de bloqueo.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` describe las opciones de apertura: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` y `mode`; por defecto no se solicita ningún permiso y `mode` es `0o666`. Si el backend no puede satisfacer `direct`, la apertura falla y no se bufferiza silenciosamente; `no_cache` puede ignorarse.

`SyncMode` es `Data`, `Barrier` y `Full`; el último es el más fuerte; si el dispositivo es más limitado, se ejecuta el refresco más fuerte posible y se reporta éxito. `Advise` es `DontNeed`, `Sequential` y `Random`.

`FileStat` incluye `size`, `is_file`, `is_dir` y `mtime_ns`; el tiempo de modificación es en nanosegundos con signo y puede ser anterior al epoch. `DirEntry` incluye `name`, `is_file` y `is_dir`; `name_str` devuelve `None` si el nombre no es UTF-8.

`AsDriverFile<D>` expone `driver` y `driver_file`. `SendFileDriver` requiere tanto `TcpDriver` como `FsDriver`; `send_file_raw` envía un intervalo de archivo al manejador de flujo y devuelve los bytes transferidos.

### Traits de flujo y ganchos de programación

Los traits de flujo solo prestan la propiedad; los future devueltos no llevan la restricción de `Send`, `use<..>` captura el préstamo con precisión, de modo que los tipos envoltorios pueden retener `&mut` a través de un `.await`.

`AsyncReadRent` lee en secuencia en su propio buffer.

- `read`: en caso de éxito, `Ok(n)` cae en `0..=buf_cap()`; el buffer tiene esos `n` bytes como prefijo inicializado; `Ok(0)` indica fin de entrada o que no se proporcionó capacidad.
- `read_vec`: escribe en orden a través de los elementos, equivalente a un `read` sobre el buffer concatenado.
- `&mut T` reenvía automáticamente.

`AsyncWriteRent` escribe en secuencia desde su propio buffer.

- `write`: una llamada envía como máximo una vez; un recuento corto es normal; `Ok(0)` indica buffer vacío o que el receptor ya no acepta.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` reenvía automáticamente.

`AsyncReadAtRent` lee en un desplazamiento con `&self`, sin avanzar el cursor del archivo; `&T` y `&mut T` reenvían.

`AsyncWriteAtRent` escribe en un desplazamiento con `&mut self`, en exclusión para evitar entrelazamiento; `&mut T` reenvía.

`AsyncReadManaged` presta una ventana de solo lectura, evitando copias byte a byte.

- `fill_buf`: devuelve una ventana lista para lectura inmediata; una ventana vacía indica fin de entrada; durante el préstamo el flujo no puede moverse.
- `consume`: retira `amt` bytes desde el inicio de la ventana anterior; no debe exceder la longitud de esa ventana; la implementación puede truncar o generar un pánico.
- `&mut T` reenvía automáticamente.

`LocalSpawn` encola una tarea envuelta en su núcleo; la tarea no es `Send`, puede capturar estado de un solo hilo como `Rc` y `RefCell`; `&T` y `Rc<T>` reenvían.

`Clock` lee nanosegundos monótonos desde su núcleo; el origen es arbitrario y solo comparable con lecturas del mismo reloj; `&T` y `Rc<T>` reenvían.

`ReclaimHook` se suscribe a la recuperación de baja frecuencia del bucle en ociosidad; `on_reclaim` recibe `now_ns` y el gancho decide cuánto estado liberar; el método toma `&self`, puede registrarse directamente como `Rc<dyn ReclaimHook>`; `&T` y `Rc<T>` reenvían.

### Errores y resultados

`BufResult<T, B>` es `(io::Result<T>, B)`; incluso en fallo devuelve el buffer junto al resultado, y se puede deconstruir directamente con `let (res, buf)`.

`TraitError` cubre `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` e `InvalidArg`, convertible a `io::Error`: `Io` se reenvía tal cual; los demás se mapean a `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` e `InvalidInput`.

`assert_size!` fija el tamaño en bytes en tiempo de compilación: `assert_size!(T, 64)` exige que sea exactamente 64; `assert_size!(T <= 24)` solo prohíbe exceder 24.

`assert_align!` fija la alineación en tiempo de compilación: `assert_align!(T, 64)` exige que la alineación sea exactamente 64 bytes.
