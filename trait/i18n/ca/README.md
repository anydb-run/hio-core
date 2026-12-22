[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Capa de contracte pura del runtime de hio, que cobreix el traspàs de búfers, dispersió-agrupació, processament de lots de datagrames, topologia de maquinari, despertar entre nuclis, i interfícies de controladors de plataforma, protocol i fitxer.

Durant el trajecte d'una trucada de sistema de tipus complet, cal tenir el búfer, per la qual cosa `IoBuf` desa la part del búfer en un testimoni de propietat juntament amb la adreça i la longitud que necessita el nucli; quan la trucada retorna, el testimoni el restaura.

Quan el testimoni té el mateix disposició, es reescriu directament el búfer de pila original; el desmuntatge i la restauració no generen cap assignació addicional. Quan el disposició del testimoni és diferent, s'utilitza una taula de testimonis independent i, en desplegar-se, es restauren els elements ja desmuntats.

## Característiques principals

- Sense dependències externes: només la biblioteca estàndard; els errors i el diagnòstic s'escriuen a mà i es retransmeten de forma transparent cap a les capes superiors.
- Cap assignació addicional per a un sol búfer: el desmuntatge de `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` i trames de longitud fixa personalitzada només transfereix la propietat.
- Reescriptura in situ de contenidors: `Vec<B>` i `Box<[B]>` reescriuen directament el búfer de pila original quan el testimoni i l'element comparteixen disposició; només en disposició diferent s'assigna una taula de testimonis independent. Si es produeix un pànic durant el desmuntatge, es restableixen els testimonis ja generats sense filtrar elements.
- Cap bifurcació de plataforma: no hi ha cap compilació condicional per plataforma; la detecció, l'associació al nucli i el despertar els implementa el backend de cada sistema.
- Exportació per a un únic camí: tots els tipus públics s'importen directament de l'arrel del crate, per exemple `hio_trait::UdpBatch`.
- Asseccions de disposició en temps de compilació: `assert_size!` i `assert_align!` s'utilitzen per fixar la mida en bytes i l'alineació de les estructures clau.

## Ús i interfície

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

Vegeu la demostració completa a [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Interfície

Les traits de búfer, dispersió-agrupació i lot són `unsafe`: el implementador ha de garantir que l'adreça és estable durant el període de préstec i que el testimoni manté la propietat completa de la memòria assignada.

### Traspàs de búfers

`IoBuf` és un búfer de només lectura.

- `as_init`: el prefix inicialitzat.
- `buf_ptr` / `buf_len` / `is_empty`: adreça, longitud i comprovació de buidor del prefix.
- `into_raw`: desmunta en testimoni de propietat, adreça i longitud.
- `from_raw`: restaura el búfer a partir del testimoni i accepta testimonis generats tant pel camí de desmuntatge en lectura com en escriptura.

`IoBufMut` és un búfer escripturable, hereda de `IoBuf` i `SetLen`.

- `as_uninit`: vista sense inicialitzar de la capacitat total.
- `buf_mut_ptr` / `buf_cap`: adreça escripturable i capacitat total.
- `into_raw_mut`: desmunta en testimoni, adreça escripturable i capacitat total.

`SetLen` ajusta la longitud inicialitzada visible.

- `set_len`: la nova longitud no ha de superar la capacitat; els bytes per sota han d'estar inicialitzats; un búfer sense capacitat residual manté visible el seu conjunt complet.

`IoBuf` està implementat per a `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` i `&'static str`; `IoBufMut` i `SetLen` només per a les tres primeres.

### Dispersió-agrupació

`IoSliceRaw` i `IoSliceMutRaw` són entrades de taula `#[repr(C)]` corresponents a `iovec`, cadascuna amb una constant d'entrada buida `EMPTY`; `WSABUF` té un disposició diferent i cal convertir-lo camp per camp.

`IoVecBuf` és un vector de búfers de només lectura.

- `vec_len` / `total_len`: nombre d'elements i suma de les longituds inicialitzades.
- `into_raw_vec`: escriu `min(vec_len, dst_li.len())` entrades de taula i retorna la quantitat escrita.
- `from_raw`: restaura el contenidor a partir del testimoni.

`IoVecBufMut` és un vector de búfers escripturables.

- `vec_len` / `total_cap`: nombre d'elements i suma de les capacitats.
- `into_raw_mut_vec`: escriu `min(vec_len, dst_li.len())` entrades de taula escripturables.
- `from_raw`: restaura el contenidor a partir del testimoni.
- `set_vec_len`: reparteix la longitud total per ordre, posant a zero els elements posteriors.

`[B; N]` col·loca el testimoni a la pila; `Vec<B>` i `Box<[B]>` reescriuen in situ quan el testimoni i l'element comparteixen disposició, i només en disposició diferent creen una taula de testimonis independent.

### Processament de lots de datagrames

`UdpBatch` és un lot de datagrames enviats en una sola trucada.

- `batch_len` / `batch_cap`: nombre actual de datagrames i nombre màxim de ranures.
- `into_raw_batch`: escriu simultàniament les entrades de taula de càrrega i les adreces de destinació; la quantitat escrita és el mínim entre `batch_len`, la taula de càrregues i la taula d'adreces.
- `from_raw_batch`: restaura el lot a partir del testimoni.

`UdpBatchMut` és un lot de datagrames rebuts en una sola trucada.

- `batch_len` / `batch_cap`: nombre de ranures i nombre màxim de ranures.
- `into_raw_mut_batch`: escriu entrades de taula de càrrega escripturables.
- `from_raw_mut_batch`: restaura el lot a partir del testimoni.
- `set_batch_len`: aplica les metadades per ordre; les ranures de cua no reportades es posen a zero, sense alterar `batch_len`.

`UdpPktMeta` són les metadades de completació d'un únic datagrama.

- `addr`: adreça d'origen en rebre o adreça de destí en enviar.
- `len`: longitud de la càrrega.
- `gso_seg`: mida en bytes del segment reportada per la descàrrega al costat de rebuda, no el nombre de segments.
- `ecn`: bit de notificació explícita de congestió del datagrama.

### Topologia de maquinari i associació al nucli

`Topology` descriu els nuclis lògics disponibles per al procés i selecciona els objectius d'associació segons l'estratègia de col·locació.

- `probe`: detecta la topologia local.
- `allowed_cpu_li`: subconjunt de nuclis on pot executar-se el procés, que ja reflecteix les restriccions de `cpuset` i `taskset` del contenidor.
- `select_core_li`: selecciona com a màxim `cnt` nuclis segons `Placement`; si `cnt` és 0 o el conjunt disponible és buit, retorna una llista buida.
- `pin_current` / `pin_verify`: associa el fil actual al nucli designat i verifica en tornar a llegir.

El predeterminat de `Placement` és `PerfCoreFirst`: primer pren els fils primaris de tots els nuclis de rendiment, després els de nuclis d'eficiència i finalment compleix amb els germans d'hipernomcliment de les dues classes; `Auto` omple primer els nuclis físics i després els germans, sense diferenciar entre nuclis grans i petits; `PinList` manté l'ordre del crident, descarta els números fora del conjunt disponible i dels duplicats només en reté la primera aparició.

`CpuInfo` registra `id`, `kind` (`Perf` / `Eff`), `numa` i `smt_group`; els fils del mateix nucli físic comparteixen `smt_group`. `CoreId` i `NumaId` són els tipus d'identificador corresponents.

### Despertar entre nuclis i títols de destrucció

Cada nucli té exclusivament el seu estat de tasca `!Send`; un nucli diferent o un fil extern no pot alliberar-lo. `DropTicket` només retorna el punter i la seva funció d'alliberament al nucli creador, on el fil d'aquell nucli l'executa.

- `RemoteWake`: `wake` interrumple el bucle d'esdeveniments del nucli objectiu; `wake_from_core` per defecte retransmet a `wake`, però el backend pot especialitzar un camí d'enviament directe.
- `DropReturn::send_ticket`: el productor retorna el títol al nucli objectiu; en cas d'error, el recull i pot tornar-ho a intentar o deixar-lo per alliberar-lo quan el nucli propietari sigui accessible.
- `WakeSink`: cua de títols al costat del nucli objectiu; `drop_return` obté el manipol del productor, `drain_ticket_li` els executa un per un i retorna el nombre, `has_pending` permet al bucle principal decidir si cal dronar-los; el tancament ha d'executar-se o mantenir el títol; descartar-lo és filtrar l'assignació que vigila.
- `DropTicket`: un `new` no segur que encapsula un punter i una funció d'alliberament; `exec_on_owner` s'executa al nucli propietari; no és `Copy` ni `Drop`, el mateix títol no pot executar-se dues vegades, i descartar-lo és una filtració explícita, no un alliberament silenciosament en un fil equivocat.

### Plataforma i xarxa comuna

`Platform` selecciona un cop un backend i associa `Topo`, `Wake` i `Driver`.

- `probe_topo`: detecta la topologia de maquinari.
- `new_driver`: crea el conductor del bucle d'esdeveniments i el manipol de despertar segons `DriverCfg`; el conductor es retorna com a `Rc` i roman al fil que el va crear.

`IoDriver` és conduït per un fil de nucli únic.

- `flush_submit`: envia les operacions en cua i retorna el nombre lliurat al nucli; el nombre per ronda el determina `submit_all`.
- `submit_wait`: primer envia i després espera la completació; `None` espera fins a completació, despertar o senyal; `Some` limita la durada de l'espera.
- `reclaim_idle`: ganxo de recollida inactiva, aproximadament un cop per segon, amb implementació buida per defecte.
- `local_wake`: obté el manipol de despertar d'aquest bucle.

`DriverCfg` descriu la capacitat de l'ani i és comú a tots els backends.

- Per defecte, `sq_cap` és 256, `cq_mult` és 2, `fixed_fd_cap` és 0 i `submit_all` és `true`.
- `cq_mult` és el multiplicador de la cua de completació respecte a la cua d'enviament; valors superiors a 1 absorbeixen completacions que arriben quan el bucle està ocupat.
- Quan `fixed_fd_cap` és 0, es desactiva el registre fix de descriptors i el backend torna a enviar descriptors operació a operació.
- Quan `submit_all` és cert, cada ronda envia totes les operacions en cua; altrament, s'envien per lots.

`NetDriver` sobre `IoDriver` només convenç manipols i pool de búfers.

- Tipus associats: `UnboundSock` que es pot moure entre fils, `Sock` i `BufPool` que manté el conductor, i `ManagedBuf` que es tret del pool.
- `sock_open` / `sock_adopt`: el primer obre i configura un manipol no registrat al fil on resideix el conductor, i el `UnboundSock` retornat es pot moure entre fils; el segon el rep al fil del nucli objectiu, i cada manipol només es pot acceptar un cop.
- `sock_from_std_tcp` / `sock_from_std_udp`: accepten manipols de la biblioteca estàndard ja connectats o vinculats, sense reobrir el descriptor.
- `buf_pool_new`: crea un pool de búfers de `buf_cap` búfers de `buf_len` bytes.
- `sock_close`: tanca el manipol i finalitza quan el nucli ha alliberat el descriptor.
- `sock_drop`: contracte de destrucció síncrona; per defecte, descarta directament l’identificador. La destrucció de nivell superior l’allibera a través seu al fil que fa la crida, sense cap assignació de memòria, sense posar tasques en cua i sense exigir que el bucle d’esdeveniments estigui en execució; el rerefons el pot sobreescriure per retornar immediatament l’entrada del registre o la ranura de disponibilitat.

`Domain` és `V4` / `V6`, `from_addr` extreu la família de l'adreça. `SockType` és `Stream` / `Dgram`. `SockCfg` descriu les opcions d'obertura: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` i `v6_only`; per defecte totes en desactivades o `None`, el decideix el sistema.

### Controladors de protocol orthogonal i fitxer

`TcpDriver` sobre `NetDriver` ofereix operacions de flux de bytes.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: retorna un manipol no registrat i l'adreça del peer, el manipol s'acceptarà més tard amb `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: el segon pot incloure el primer segment de càrrega dins del compromís; els backends que no ho puguin el faran després de completar la connexió.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: l'últim recupera directament un `ManagedBuf` del pool i ja no retorna el nombre de bytes.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: quan la còpia zero no és disponible, torna a l'enviament normal; retorna el nombre de bytes lliurats al nucli, sense garantir que no s'hagin copiat.
- `tcp_shutdown`: tanca a meitat o del tot segons `Shutdown`.

`AsDriverSock<D>` exposeix el conductor i el manipol des d'un envoltador de sòcol: `driver` retorna `&Rc<D>`, `driver_sock` retorna `&D::Sock`.

`KtlsKey` emmagatzema el material de claus de la descàrrega TLS al nucli: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` i `seq`; `key_slice` / `iv_slice` només retornen els bytes vàlids; `Debug` amaga la clau; la destrucció es fa amb escriptures volàtils a zero. `KtlsVersion` és `Tls12` / `Tls13`, `KtlsCipher` és `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` ofereix descàrrega opcional: per defecte `ktls_raw_fd` retorna `None`, `install_ktls` retorna no suportat; `&T` i `&mut T` retransmeten automàticament.

`UdpDriver` ofereix simultàniament un camí asíncron i un no bloquejant.

- `udp_bind` / `udp_connect` / `udp_local_addr`; un cop connectat, es poden usar trucades de datagrames connectats més econòmiques.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: el backend pot acceptar-los i ignorar-los; `gso_max_seg` és el nombre de bytes de càrrega per segment, 1 indica que no està disponible.
- `udp_recv_from` / `udp_send_to`: un únic datagrama.
- `udp_recv_batch` / `udp_send_batch`: retornen el nombre de datagrames, no de bytes.
- `udp_send_gso`: talla en segments contigus segons `seg_size` i retorna el total de bytes de càrrega, no el nombre de segments.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: només s'intenten un cop; només `WouldBlock` o `EAGAIN` retornen `None`.

`UdsDriver` unifica els fluxos locals mitjançant camins.

- `uds_bind`: crea i vincula un manipol d'escolta, que el conductor manté directament.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`：De forma atòmica, envia i rep llistes de manilles natives amb el missatge.

`WatchDriver` i `MountWatchDriver` integren la monitorització del sistema i els canvis de muntatge de volums en el mateix bucle d'esdeveniments.

- `WatchDriver`：`dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` i `raw_fd_wait`.
- `MountWatchDriver`：`mount_watch_open`/`mount_watch_next`/`mount_watch_close` i `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` i `TtyDriver` proporcionen el contracte de derivació de processos i de mode de terminal entre plataformes, on `ProcSignal` inclou `Interrupt`, `Terminate`, `Kill`, `Suspend` i `Resume`.

`FsDriver` sobre `IoDriver` ofereix operacions de fitxers i directoris.

- `direct_supported`: per defecte és `false`; quan és cert, el crident intentarà `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: consumeix el manipol; usar-lo després de tancar-lo és un error de compilació.
- `file_drop`: contracte de destrucció síncrona; per defecte, descarta directament l’identificador. Quan es destrueix `File`, l’allibera a través seu al fil que fa la crida, sense cap assignació de memòria, i forma una doble via amb `file_close`; el rerefons el pot sobreescriure per retornar de manera síncrona el descriptor i l’estat del bloqueig.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` descriu les opcions d'obertura: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` i `mode`; per defecte no sol·licita cap permís i `mode` és `0o666`. Si el backend no pot satisfer `direct`, l'obertura falla i no es fa cap emmagatzematge intermedi silenciós; `no_cache` es pot ignorar.

`SyncMode` és `Data`, `Barrier` i `Full`; l'últim és el més fort, si el dispositiu és més feble s'executa el refresc més fort disponible i es reporta èxit. `Advise` és `DontNeed`, `Sequential` i `Random`.

`FileStat` conté `size`, `is_file`, `is_dir` i `mtime_ns`; la data de modificació és en nanosegons signats i pot precedir l'època. `DirEntry` conté `name`, `is_file` i `is_dir`; `name_str` retorna `None` si el nom no és UTF-8.

`AsDriverFile<D>` exposeix `driver` i `driver_file`. `SendFileDriver` requereix tant `TcpDriver` com `FsDriver`; `send_file_raw` envia un interval de fitxer al manipol de flux i retorna el nombre de bytes transferits.

### Traits de flux i ganxos d'agendament

Les traits de flux només presten propietat; els futurs retornats no tenen cap restricció `Send`, `use<..>` captura el préstec amb exactitud, de manera que els tipus envoltadors poden mantenir `&mut` a través d'un `.await`.

`AsyncReadRent` llegeix en seqüència cap a un búfer propi.

- `read`: en èxit, `Ok(n)` cau dins de `0..=buf_cap()`; el búfer rep aquests `n` bytes com a prefix inicialitzat; `Ok(0)` indica final de l'entrada o capacitat no proporcionada.
- `read_vec`: escriu per ordre entre elements, equivalent a fer una sola `read` sobre el búfer concatenat.
- `&mut T` retransmet automàticament.

`AsyncWriteRent` escriu en seqüència des d'un búfer propi.

- `write`: una trucada envia com a màxim un cop; un recompte curt és normal; `Ok(0)` indica que el búfer està buit o que el receptor ja no n'accepta.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` retransmet automàticament.

`AsyncReadAtRent` llegeix amb `&self` a una desviació, sense avançar el cursor del fitxer; `&T` i `&mut T` retransmeten.

`AsyncWriteAtRent` escriu amb `&mut self` a una desviació, exclusivament per evitar entrecreuament; `&mut T` retransmet.

`AsyncReadManaged` presta una finestra de només lectura per evitar la còpia byte a byte.

- `fill_buf`: retorna una finestra lligurable immediatament; una finestra buida indica final de l'entrada; durant el préstec, el flux no es pot moure.
- `consume`: retira `amt` bytes des del cap de la finestra anterior; no pot superar la longitud d'aquesta finestra; la implementació pot truncar o panicar.
- `&mut T` retransmet automàticament.

`LocalSpawn` enfileu una tasca empescada al nucli propietari; la tasca no porta `Send` i pot capturar estat de fil únic com `Rc` i `RefCell`; `&T` i `Rc<T>` retransmeten.

`Clock` llegeix nanosegons monòtons des del nucli propietari; l'origen és arbitrari i només es pot comparar amb lectures del mateix rellotge; `&T` i `Rc<T>` retransmeten.

`ReclaimHook` subscriu la recollida inactiva de baixa freqüència del bucle; `on_reclaim` rep `now_ns` i el ganxo decideix quants estats alliberar; els mètodes prenen `&self` i es poden registrar directament com a `Rc<dyn ReclaimHook>`; `&T` i `Rc<T>` retransmeten.

### Errors i resultats

`BufResult<T, B>` és `(io::Result<T>, B)`; fins i tot en cas d'error, el búfer es retorna juntament, i es pot descompondre directament amb `let (res, buf)`.

`TraitError` cobreix `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` i `InvalidArg`; es pot convertir a `io::Error`: `Io` es retransmet tal qual, i les altres variants es mapegen a `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` i `InvalidInput`.

`assert_size!` fixa la mida en bytes en temps de compilació: `assert_size!(T, 64)` exigeix exactament 64, `assert_size!(T <= 24)` només prohibeix superar 24.

`assert_align!` fixa l'alineació en temps de compilació: `assert_align!(T, 64)` exigeix una alineació exactament de 64 bytes.
