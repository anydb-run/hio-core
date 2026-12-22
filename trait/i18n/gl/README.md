[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Capa de contratos pura do tempo de execución de hio, que cobre a pasaxe de búferes, scatter-gather, tratamento de datagramas por lotes, topoloxía de hardware, despertar entre núcleos, así como as interfaces de plataforma, protocolo e driver de ficheiros.

As chamadas de sistema de tipo completar requiren manter o búfer mentres están en voo, polo que `IoBuf` divide o búfer nun token de poseitor e na dirección e lonxitude que require o kernel, e despois de devolverse a chamada reconstrúeo dende o token.

Cando a disposición do token e do elemento é a mesma, reescríbese directamente no búfer heap orixinal; a descomposición e a reconstrución non xeran asignacións adicionais; cando a disposición difire, úsase unha táboa de tokens independente, e ao expandila restauranse os elementos xa descompostos.

## Características principais

- Cero dependencias externas: só biblioteca estándar, erros e diagnosis escritos á man, para reenvío transparente cara ás capas superiores.
- Cero asignacións adicionais nun único búfer: a descomposición de `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` e marcos de lonxitude fixa personalizada só transfire a posesión.
- Reescritura in situ de contedores: `Vec<B>` e `Box<[B]>` reescriben directamente o búfer heap orixinal cando token e elemento teñen a mesma disposición; só cando difire asignase unha táboa de tokens separada; un pánico a media de descomposición restaura os tokens xerados ata ese punto, sen fugas de elementos.
- Cero bifurcacións de plataforma: non hai ningunha compilación condicional de plataforma; a detección, o anclaxe a núcleo e o despertar implántanse en cada backend de sistema.
- Esportación por unha única ruta: todos os tipos públicos importanse directamente da raíz do crate, por exemplo `hio_trait::UdpBatch`.
- Asercións de disposición en tempo de compilación: `assert_size!` e `assert_align!` fixan o tamaño en bytes e o aliñamento de estruturas clave.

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

Para unha demostración completa ver [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Interfaces

As características de búfer, scatter-gather e tratamento por lotes son `unsafe`: a implementación debe garantir que a dirección é estable durante o período de préstamo e que o token posúe integralmente a posesión da asignación.

### Pasaxe de búferes

`IoBuf` é un búfer de só lectura.

- `as_init`: prefijo inicializado.
- `buf_ptr` / `buf_len` / `is_empty`: dirección, lonxitude e comprobación de baleiro do prefijo.
- `into_raw`: descompoñer en token de poseidor, dirección e lonxitude.
- `from_raw`: reconstruír o búfer dende o token, aceptando tokens procedentes das dúas vías de descomposición (lectura e escritura).

`IoBufMut` é un búfer escribible, herda de `IoBuf` e `SetLen`.

- `as_uninit`: vista non inicializada da capacidade total.
- `buf_mut_ptr` / `buf_cap`: dirección escribible e capacidade total.
- `into_raw_mut`: descompoñer en token, dirección escribible e capacidade total.

`SetLen` axusta a lonxitude inicializada visible.

- `set_len`: a nova lonxitude non pode exceder a capacidade; os bytes por debaixo deben estar inicializados; un búfer sen capacidade remanente permanece completamente visible.

`IoBuf` implántase en `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` e `&'static str`; `IoBufMut` e `SetLen` só se implantan nos tres primeiros.

### Scatter-gather

`IoSliceRaw` e `IoSliceMutRaw` son as entradas `#[repr(C)]` correspondentes a `iovec`, cada unha cunha constante de entrada baleira `EMPTY`; a disposición de `WSABUF` difire e require conversión campo a campo.

`IoVecBuf` é un vector de búferes de só lectura.

- `vec_len` / `total_len`: número de elementos e suma das lonxitudes inicializadas.
- `into_raw_vec`: escribe `min(vec_len, dst_li.len())` entradas e devolve o número escrito.
- `from_raw`: reconstruír o contedor dende o token.

`IoVecBufMut` é un vector de búferes escribible.

- `vec_len` / `total_cap`: número de elementos e suma das capacidades.
- `into_raw_mut_vec`: escribe `min(vec_len, dst_li.len())` entradas escribibles.
- `from_raw`: reconstruír o contedor dende o token.
- `set_vec_len`: asignar lonxitudes totais en orde e pór a cero os elementos subsequentes.

`[B; N]` pon o token na pila; `Vec<B>` e `Box<[B]>` reescriben in situ cando token e elemento teñen a mesma disposición; só cando difire créase unha táboa de tokens separada.

### Tratamento de datagramas por lotes

`UdpBatch` é un lote de datagramas enviados nunha única chamada.

- `batch_len` / `batch_cap`: número actual de datagramas e máximo de slots.
- `into_raw_batch`: escribe simultaneamente as entradas de carga e as enderezas de destino; o número escrito é o mínimo de `batch_len`, a táboa de carga e a táboa de enderezas.
- `from_raw_batch`: reconstruír o lote dende o token.

`UdpBatchMut` é un lote de datagramas recibidos nunha única chamada.

- `batch_len` / `batch_cap`: número de slots e máximo de slots.
- `into_raw_mut_batch`: escribir as entradas de carga escribibles.
- `from_raw_mut_batch`: reconstruír o lote dende o token.
- `set_batch_len`: aplicar metadatos en orde; os slots de cola non informados pórse a cero, sen cambiar `batch_len`.

`UdpPktMeta` son os metadatos de completación dun datagrama individual.

- `addr`: endereza orixe ao recibir ou endereza de destino ao enviar.
- `len`: lonxitude da carga.
- `gso_seg`: tamaño en bytes do segmento reportado pola descarga no lado de recepción; non é o número de segmentos.
- `ecn`: bit de notificación de congestión explícita do datagrama.

### Topoloxía de hardware e anclaxe a núcleo

`Topology` describe os núcleos lóxicos dispoñibles para o proceso e escolle o obxectivo de anclaxe segundo a estratexia de colocación.

- `probe`: detectar a topoloxía local.
- `allowed_cpu_li`: subconxunto de núcleos nos que o proceso pode executarse, xa reflectindo as restricións de `cpuset` e `taskset` do contedor.
- `select_core_li`: seleccionar ata `cnt` núcleos segundo `Placement`; se `cnt` é 0 ou o conxunto dispoñible está baleiro, devolver unha táboa baleira.
- `pin_current` / `pin_verify`: anclar o fío actual a un núcleo específico e verificar por lectura.

`Placement` por defecto `PerfCoreFirst`: primeiro tomar todos os fíos primarios dos núcleos de rendemento, despois os dos núcleos de eficiencia e por último completar coas irmás de superthread dos dous tipos; `Auto` enche primeiro os núcleos físicos e despois as irmás, sen distinguir núcleos grandes e pequenos; `PinList` mantén a orde do chamante, descarta os números fóra do conxunto dispoñible e das repeticións só conserva a primeira aparición.

`CpuInfo` rexistra `id`, `kind` (`Perf` / `Eff`), `numa` e `smt_group`; os fíos do mesmo núcleo físico comparten `smt_group`. `CoreId` e `NumaId` son os tipos de identificador correspondentes.

### Despertar entre núcleos e billetes de destrución

Cada núcleo ten o seu propio estado de tarefa `!Send` exclusivo; outros núcleos e fíos externos non poden liberalo. `DropTicket` só devolve a punteiro e a función de liberación ao núcleo creador, e é o fío dese núcleo o que a executa.

- `RemoteWake`: `wake` interrumpe o bucle de eventos do núcleo obxectivo; `wake_from_core` por defecto reenvía a `wake`, pero o backend pode especializalo para unha ruta de envío directo.
- `DropReturn::send_ticket`: o produtor envía o billete de volta ao núcleo obxectivo; en caso de fallo recupérase o billete, podendo reintentar ou gardalo ata que o núcleo propietario sexa alcanzable para liberalo.
- `WakeSink`: cola de billetes no lado do núcleo obxectivo; `drop_return` obtén o manexo do produtor, `drain_ticket_li` executa un por un e devolve a cantidade, `has_pending` permite ao bucle principal saber se hai que drenar; o pechado debe executar ou manter o billete — descartalo é unha fuga da asignación que garda.
- `DropTicket`: `new` non seguro envolve punteiro e función de liberación; `exec_on_owner` execútase no núcleo propietario; non é `Copy` nin ten `Drop`, un mesmo billete non se pode executar dúas veces, descartalo é unha fuga explícita e non unha liberación silenciosa no fío errado.

### Plataformas e rede pública

`Platform` escolle un backend, asociando `Topo`, `Wake` e `Driver`.

- `probe_topo`: detectar a topoloxía de hardware.
- `new_driver`: crear o driver do bucle de eventos e o manexo de despertar segundo `DriverCfg`; o driver devólvese en `Rc` e queda no fío que o creou.

`IoDriver` é impulsado por un fío dun só núcleo.

- `flush_submit`: enviar as operacións na cola, devolvendo a cantidade entregada ao kernel; `submit_all` determina cantas se envían por volta.
- `submit_wait`: enviar primeiro e despois esperar completación; `None` esperta ata completación, despertar ou sinaleira; `Some` limita a duración da espera.
- `reclaim_idle`: gancho de recuperación en ociosidade, aproximadamente unha vez por segundo, implementación baleira por defecto.
- `local_wake`: obter o manexo de despertar deste bucle.

`DriverCfg` describe as capacidades dos aneis, común a todos os backends.

- Por defecto `sq_cap` é 256, `cq_mult` é 2, `fixed_fd_cap` é 0 e `submit_all` é `true`.
- `cq_mult` é a proporción do anel de completación respecto ao de envío; un valor > 1 absorbe completacións que chegan cando o bucle está ocupado.
- Cando `fixed_fd_cap` é 0, desactívase o rexistro fixo de descriptores; o backend resbota ao envío de descriptores operación a operación.
- Cando `submit_all` é `true`, envíanse todas as operacións na cola en cada volta; en caso contrario, envíanse por lotes.

`NetDriver` sobre `IoDriver` só conven a manexos e piscina de búferes.

- Tipos asociados: `UnboundSock` que se pode mover entre fíos, `Sock` e `BufPool` que retén o driver, e `ManagedBuf` extraído da piscina.
- `sock_open` / `sock_adopt`: o primeiro abre e configura un manexo non rexistrado no fío do driver, e o `UnboundSock` devolto pódese mover entre fíos; o segundo recógeto no fío do núcleo obxectivo, cada manexo só se recolle unha vez.
- `sock_from_std_tcp` / `sock_from_std_udp`: recoller manexos da biblioteca estándar xa conectados ou ligados, sen reabrir o descriptor.
- `buf_pool_new`: crear unha piscina de `buf_cap` búferes de `buf_len` bytes.
- `sock_close`: pechar o manexo, completando despois de que o kernel libere o descriptor.
- `sock_drop`: contrato de destrución síncrona, por defecto descarta directamente o identificador. A destrución da capa superior emprégao para liberar sen asignacións no fío da chamada; non pon tarefas na cola nin require que o bucle de eventos estea en execución; o backend pode sobrecargar para devolver inmediatamente entradas do rexistro ou slots dispoñibles.

`Domain` é `V4` / `V6`, `from_addr` obtén a familia do enderezo. `SockType` é `Stream` / `Dgram`. `SockCfg` describe as opcións de apertura: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` e `v6_only`, todas desactivadas ou `None` por defecto, decididas polo sistema.

### Protocolos ortogonais e drivers de ficheiros

`TcpDriver` sobre `NetDriver` ofrece operacións de fluxo de bytes.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: devolver o manexo non rexistrado e o enderezo da parte oposta; o manexo recóllese máis tarde con `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: o segundo pode incluír a primeira carga no apertón de mans; os backends que non o poden envían no despois de completar a conexión.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: o último recupera directamente un `ManagedBuf` da piscina, sen devolver o número de bytes.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: cando a copia cero non está dispoñible, resbota ao envío normal, devolvendo os bytes entregados ao kernel, sen prometer que non se copiaron.
- `tcp_shutdown`: peche parcial segundo `Shutdown` ou peche total.

`AsDriverSock<D>` expón driver e manexo desde un encapsulamento de soquete: `driver` devolve `&Rc<D>`, `driver_sock` devolve `&D::Sock`.

`KtlsKey` garda o material de clave da descarga TLS no kernel: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` e `seq`; `key_slice` / `iv_slice` só devolven os bytes válidos; `Debug` oculta a clave; a destrución usa escrituras volátiles a cero. `KtlsVersion` é `Tls12` / `Tls13`, `KtlsCipher` é `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` ofrece descarga opcional: por defecto `ktls_raw_fd` devolve `None` e `install_ktls` devolve non soportado; `&T` e `&mut T` reenvían automaticamente.

`UdpDriver` ofrece tanto rutas asíncronas como non bloqueantes.

- `udp_bind` / `udp_connect` / `udp_local_addr`; tras a conexión pódense usar chamadas de datagramas conectados máis económicas.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: o backend pode aceptalos e ignoralos; `gso_max_seg` é bytes de carga por segmento, 1 indica non dispoñible.
- `udp_recv_from` / `udp_send_to`: datagrama individual.
- `udp_recv_batch` / `udp_send_batch`: devolven o número de datagramas, non bytes.
- `udp_send_gso`: cortar en segmentos contiguos de `seg_size`, devolver os bytes totais de carga, non o número de segmentos.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: só un intento, só devolven `None` en `WouldBlock` ou `EAGAIN`.

`UdsDriver` unifica os fluxos locais por camiño.

- `uds_bind`: crear e ligar o manexo de escoita, retido directamente polo driver.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: envía e recibe de forma atómica listas de manipuladores nativos xunto coas mensaxes.

`WatchDriver` e `MountWatchDriver` fusionan a monitorización do sistema e os cambios de montaxe de volumes nun mesmo bucle de eventos.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` e `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` e `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` e `TtyDriver` proporcionan contratos de xeración de procesos e modos de terminal multiplataforma, onde `ProcSignal` abrangue `Interrupt`, `Terminate`, `Kill`, `Suspend` e `Resume`.

`FsDriver` sobre `IoDriver` ofrece operacións de ficheiros e directorios.

- `direct_supported`: por defecto `false`; cando é `true`, o chamante intenta `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: consumir o manexo, usar despois de pechar é erro de compilación.
- `file_drop`: contrato de destrución síncrona, por defecto descarta directamente o identificador. A destrución de `File` emprégao para liberar sen asignacións no fío da chamada, formando con `file_close` un raión dobre; o backend pode sobrecargar para devolver de forma síncrona os descritores e o estado de bloqueos.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` describe as opcións de apertura: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` e `mode`; por defecto non se piden permisos, `mode` por defecto `0o666`. Cando o backend non pode satisfacer `direct`, a apertura falla, sen embotamento silencioso; `no_cache` pódese ignorar.

`SyncMode` é `Data`, `Barrier` e `Full`, o último é o máis forte; cando o dispositivo só permite menos, execúase a sincronización máis forte posible e repórtase éxito. `Advise` é `DontNeed`, `Sequential` e `Random`.

`FileStat` inclúe `size`, `is_file`, `is_dir` e `mtime_ns`; a modificación é en nanosegundos con signo, pode ser anterior á era. `DirEntry` inclúe `name`, `is_file` e `is_dir`; `name_str` devolve `None` cando o nome non é UTF-8.

`AsDriverFile<D>` expón `driver` e `driver_file`. `SendFileDriver` require tanto `TcpDriver` como `FsDriver`; `send_file_raw` envía un intervalo de ficheiro a un manexo de fluxo, devolvendo os bytes transferidos.

### Características de fluxo e ganchos de axenda

As características de fluxo só prestan a posesión; os futuros devoltos non teñen restrición `Send`; `use<..>` captura exactamente os préstamos, polo que os tipos encapsuladores poden manter `&mut` a través de `.await`.

`AsyncReadRent` le en secuencia a un búfer propio.

- `read`: en éxito, `Ok(n)` cae en `0..=buf_cap()`, o búfer ten estes `n` bytes como prefijo inicializado; `Ok(0)` indica fin de entrada ou capacidade non proporcionada.
- `read_vec`: escribe en secuencia entre elementos, equivalente a un `read` nun búfer empaquetado.
- `&mut T` reenvía automaticamente.

`AsyncWriteRent` escribe en secuencia dende un búfer propio.

- `write`: unha chamada envía como moito unha vez; un recuento curto é normal; `Ok(0)` indica búfer baleiro ou o receptor xa non acepta.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` reenvía automaticamente.

`AsyncReadAtRent` le en `&self` nun desprazamento, sen avanciar o cursor do ficheiro; `&T` e `&mut T` reenvían.

`AsyncWriteAtRent` escribe en `&mut self` nun desprazamento, exclusivo para evitar entrelazamento; `&mut T` reenvía.

`AsyncReadManaged` presta unha ventán de só lectura, evitando copia byte a byte.

- `fill_buf`: devolver a ventán inmediatamente lida; unha ventán baleira indica fin de entrada; durante o préstamo o fluxo non se pode mover máis.
- `consume`: retirar `amt` bytes desde a cabecera da ventán anterior; non pode exceder a lonxitude dese ventán; a implementación pode truncar ou pánico.
- `&mut T` reenvía automaticamente.

`LocalSpawn` encola unha tarefa encaixada no núcleo propietario; a tarefa non é `Send` e pode capturar estado dun só fío como `Rc` e `RefCell`; `&T` e `Rc<T>` reenvían.

`Clock` le nanosegundos monótonos do núcleo propietario; a orixe é arbitraria, só comparable con lecturas do mesmo relóx; `&T` e `Rc<T>` reenvían.

`ReclaimHook` inscríbese na recuperación de baixa frecuencia do bucle en ociosidade; `on_reclaim` recibe `now_ns` e o gancho decide canto estado liberar; os métodos toman `&self`, poden rexistrarse directamente como `Rc<dyn ReclaimHook>`; `&T` e `Rc<T>` reenvían.

### Erros e resultados

`BufResult<T, B>` é `(io::Result<T>, B)`; aínda en erro devolve o búfer xunto, e pódese desestructurar directamente con `let (res, buf)`.

`TraitError` cobre `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` e `InvalidArg`, e convértese a `io::Error`: `Io` pása tal cal, as demais variantes mapeanse a `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` e `InvalidInput` respectivamente.

`assert_size!` fixa en tempo de compilación o tamaño en bytes: `assert_size!(T, 64)` é exactamente 64; `assert_size!(T <= 24)` só prohibe superar 24.

`assert_align!` fixa en tempo de compilación o aliñamento: `assert_align!(T, 64)` require aliñamento exactamente de 64 bytes.
