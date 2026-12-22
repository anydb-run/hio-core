[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

De pure contractlaag van de hio-runtime, die bufferoverdracht, scatter-gather, datagrambatchverwerking, hardwaretopologie, intercore-wake-up evenals platform-, protocol- en bestandsdriverinterfaces dekt.

Zolang een completerende systeemoproep onderweg is, moet de buffer nog worden vastgehouden; daarom splitst `IoBuf` de buffer op in een eigenaarsjeton en het adres en de lengte die de kernel nodig heeft, en herstelt het jeton de buffer na het retourneren van de oproep.

Jetons met dezelfde layout schrijven de oorspronkelijke heapbuffer rechtstreeks om; opsplitting en herstel genereren geen extra toewijzingen. Bij een andere jeton-layout wordt in plaats daarvan een apart jetontabblad gebruikt, waarbij reeds opgesplitste elementen bij uitpakking worden hersteld.

## Kernfuncties

- Geen externe afhankelijkheden: uitsluitend de standaardbibliotheek; fouten en diagnostiek zijn handgeschreven en worden transparant doorgegeven aan de hogere lagen。
- Geen extra toewijzing per buffer: het opsplitsen van `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` en aangepaste vaste-lengte frames overdraagt slechts eigendom.
- In-place containerherwriting: `Vec<B>` en `Box<[B]>` schrijven de oorspronkelijke heapbuffer rechtstreegs om wanneer jeton en element dezelfde layout delen; alleen bij een andere layout wordt een apart jetontabblad toegewezen. Een panic halverwege het opsplitten herstelt reeds gegenereerde jetons en lekkt geen elementen.
- Geen platformtakken: er komt geen enkele platform-voorwaardelijke compilatie voor; detectie, corepinnen en wake-up worden elk geïmplementeerd door de respectievelijke systeembackend.
- Enkele paden-export: alle publieke typen worden rechtstreeks vanuit de categoort geïmporteerd, bijv. `hio_trait::UdpBatch`.
- Compile-time-layoutasserties: `assert_size!` en `assert_align!` dienen om de bytegrootte en uitlijning van sleutelstructuren vast te zetten.

## Gebruik en interfaces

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

Een volledige demonstratie vindt u in [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Interfaces

De buffer-, scatter-gather- en batchtraits zijn allen `unsafe`: implementatoren moeten garanderen dat adressen gedurende de leenperiode stabiel blijven en dat het jeton volledig het toewijzingeigendom vasthoudt.

### Bufferoverdracht

`IoBuf` leesschuine buffer.

- `as_init`: geïnitialiseerde prefix.
- `buf_ptr` / `buf_len` / `is_empty`: adres, lengte en leegtest van de prefix.
- `into_raw`: splitst op in eigenaarsjeton, adres en lengte.
- `from_raw`: herstelt de buffer uit een jeton en accepteert jetons uit zowel de lees- als de schrijf-splitsingspad.

`IoBufMut` schrijfbare buffer, erft van `IoBuf` en `SetLen`.

- `as_uninit`: ongeïnitialiseerde weergave van de volledige capaciteit.
- `buf_mut_ptr` / `buf_cap`: schrijfbaar adres en totale capaciteit.
- `into_raw_mut`: splitst op in jeton, schrijfbaar adres en volledige capaciteit.

`SetLen` past de zichtbare geïnitialiseerde lengte aan.

- `set_len`: de nieuwe lengte mag de capaciteit niet overschrijden en de bytes daaronder moeten al geïnitialiseerd zijn; buffers zonder resterende capaciteit houden het volledige segment zichtbaar.

`IoBuf` is geïmplementeerd voor `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` en `&'static str`; `IoBufMut` en `SetLen` zijn slechts geïmplementeerd voor de eerste drie.

### Scatter-gather

`IoSliceRaw` en `IoSliceMutRaw` zijn `#[repr(C)]`-tabelelementen die corresponderen met `iovec`; elk biedt een leeg-tabelconstant `EMPTY`. `WSABUF` heeft een andere layout en vereist veld-voor-veld-conversie.

`IoVecBuf` leesschuine buffervector.

- `vec_len` / `total_len`: aantal elementen en som van de geïnitialiseerde lengtes.
- `into_raw_vec`: schrijft `min(vec_len, dst_li.len())` tablelementen en geeft het geschreven aantal terug.
- `from_raw`: herstelt de container uit jetons.

`IoVecBufMut` schrijfbare buffervector.

- `vec_len` / `total_cap`: aantal elementen en som van de capaciteiten.
- `into_raw_mut_vec`: schrijft `min(vec_len, dst_li.len())` schrijfbare tablelementen.
- `from_raw`: herstelt de container uit jetons.
- `set_vec_len`: verdeelt de totaallengte in volgorde en zero't de daaropvolgende elementen.

`[B; N]` plaatst de jetons op de stack; `Vec<B>` en `Box<[B]>` schrijven in-place om wanneer jeton en element dezelfde layout delen, anders wordt een apart jetontabblad aangemaakt.

### Datagrambatchverwerking

`UdpBatch` datagrambatch die in één oproep wordt verzonden.

- `batch_len` / `batch_cap`: huidig aantal datagrams en maximaal aantal slots.
- `into_raw_batch`: schrijft gelijktijdig payload-elementen en bestemmingsadressen; het aantal geschreven elementen is de minimum van `batch_len`, de payloadtabel en de adressentabel.
- `from_raw_batch`: herstelt de batch uit jetons.

`UdpBatchMut` datagrambatch die in één oproep wordt ontvangen.

- `batch_len` / `batch_cap`: aantal slots en maximaal aantal slots.
- `into_raw_mut_batch`: schrijft schrijfbare payload-elementen.
- `from_raw_mut_batch`: herstelt de batch uit jetons.
- `set_batch_len`: past metadata in volgorde toe en zero't ongerapporteerde staartslots, zonder `batch_len` te wijzigen.

`UdpPktMeta` voltmakingsmetadata voor een enkel datagram.

- `addr`: bronadres bij ontvangst of bestemmingsadres bij verzending.
- `len`: payloadlengte.
- `gso_seg`: segmentbytegrootte zoals gerapporteerd door de ontvangstzijde-offload, niet het aantal segmenten.
- `ecn`: expliciete congestie-notificatiebit van het datagram。

### Hardwaretopologie en corepinnen

`Topology` beschrijft de logische kernels die voor het proces beschikbaar zijn en selecteert corepindobjectieven volgens een placeringsstrategie。

- `probe`: detecteert de lokale topologie。
- `allowed_cpu_li`: het subset van kernels waarop het proces mag draaien, reeds met inachtneming van container-`cpuset`- en `taskset`-restricties。
- `select_core_li`: selecteert op basis van `Placement` maximaal `cnt` kernels; geeft een lege tabel terug wanneer `cnt` gelijk is aan 0 of de beschikbare set leeg is。
- `pin_current` / `pin_verify`: pindt de huidige thread op een opgegeven kernel en leest ter controle terug。

`Placement` is standaard `PerfCoreFirst`: eerst de primaire threads van alle prestatiekernels, dan de primaire threads van alle efficiëntiekernels, tot slot de hyperthreading-broers van beide kerneltypen; `Auto` vult eerst fysieke kernels en gebruikt dan broerkernels, zonder groot/klein-kernelte onderscheid; `PinList` behoudt de volgorde van de aanroeper, verwijdert nummers buiten de beschikbare set en houdt van herhaalde nummers alleen de eerste voorkeur。

`CpuInfo` registreert `id`, `kind` (`Perf` / `Eff`), `numa` en `smt_group`; threads op dezelfde fysieke kernel delen `smt_group`. `CoreId` en `NumaId` zijn de bijbehorende identifier-typen。

### Intercore-wake-up en dropbiljetten

Elke kernel heeft exclusief eigendom van zijn eigen `!Send`-taakstatus; andere kernels en externe threads kunnen deze niet vrijgeven. `DropTicket` stuurt alleen de pointer en zijn vrijgavefunctie terug naar de aanmaakkernel, waar de thread van die kernel het uitvoert。

- `RemoteWake`: `wake` onderbreekt de eventloop van de doelkernel; `wake_from_core` forwardt standaard naar `wake`; backends kunnen een directe-zendpad specialiseren。
- `DropReturn::send_ticket`: de producent stuurt het billet terug naar de doelkernel; bij mislukken wordt het billet teruggenomen en kan het opnieuw worden geprobeerd of tot de eigenaarskernel bereikbaar is, alvorens het te vrijgeven。
- `WakeSink`: de billetwachtrij aan de zijde van de doelkernel; `drop_return` haalt de producerhandle op, `drain_ticket_li` voert biljetten een voor een uit en geeft het aantal terug, `has_pending` geeft de hoofdcyclus aan of er moet worden geleegd; de closure moet het biljet uitvoeren of vasthouden, verwerpen betekent een lek van de waargenomen toewijzing。
- `DropTicket`: een onveilige `new` die een pointer en een vrijgavefunctie verpakt; `exec_on_owner` voert uit op de eigenaarskernel; noch `Copy` noch `Drop` — hetzelfde biljet kan niet tweemaal worden uitgevoerd; verwerpen is een expliciete lek, in plaats van een stille vrijgave op de verkeerde thread。

### Platform en gedeelde netwerken

`Platform` selecteert een backend en koppelt `Topo`, `Wake` en `Driver` aan。

- `probe_topo`: detecteert de hardwaretopologie。
- `new_driver`: maakt de eventloop-driver en wake-handle aan op basis van `DriverCfg`; de driver wordt als `Rc` teruggegeven en blijft op de thread die hem heeft aangemaakt。

`IoDriver` wordt aangedreven door een enkele-kernel thread。

- `flush_submit`: dient gerangeerde operaties in en geeft het aantal terug dat aan de kernel is overgedragen; hoeveel per ronde wordt ingediend, wordt bepaald door `submit_all`。
- `submit_wait`: dient eerst in en wacht daarna op voltooiing; `None` wacht tot voltooiing, wake-up of signaal; `Some` begrenst de wachttijd。
- `reclaim_idle`: idle-herstelhoek, ongeveer één keer per seconde, standaard een no-op。
- `local_wake`: haalt de wake-handle van deze cyclus op。

`DriverCfg` beschrijft ringcapaciteit en is over backends heen algemeen。

- Standaardwaarden: `sq_cap` is 256, `cq_mult` is 2, `fixed_fd_cap` is 0, `submit_all` is `true`。
- `cq_mult` is de vermenigvuldiger van de voltooïingswachtrij t.o.v. de inschakelingswachtrij; groter dan 1 absorbeert voltooiingen die binnenkomen terwijl de cyclus bezet is。
- Wanneer `fixed_fd_cap` gelijk is aan 0, wordt vaste descriptorregistratie uitgeschakeld en valt de backend terug op per-operatie descriptorinschakeling。
- Wanneer `submit_all` waar is, worden alle gerangeerde operaties per ronde ingediend; anders in batches。

`NetDriver` voegt bovenop `IoDriver` alleen conventies voor handles en bufferpools toe。

- Gekoppelde typen: `UnboundSock` dat over threads heen verplaatst kan worden, `Sock` en `BufPool` die door de driver worden vastgehouden, en `ManagedBuf` uit de pool。
- `sock_open` / `sock_adopt`: de eerste opent en configureert een niet-geregistreerde handle op de thread van de driver; de teruggegeven `UnboundSock` kan over threads heen worden verplaatst. De tweede neemt over op de thread van de doelkernel; elke handle wordt slechts eenmaal overgenomen。
- `sock_from_std_tcp` / `sock_from_std_udp`: neemt reeds verbonden of gebonden standaardbibliotheek-handles over zonder de descriptor opnieuw te openen。
- `buf_pool_new`: maakt een bufferpool aan met `buf_cap` buffers van elk `buf_len` bytes。
- `sock_close`: sluit de handle af en is voltooid nadat de kernel de descriptor heeft vrijgegeven。
- `sock_drop`: synchron destructiecontract, standaard is de handle direct te verwerpen. Destructie op een hoger niveau gebruikt dit op de aanroepende draad om zonder allocaties vrij te geven, zet geen taken in de wachtrij en vereist niet dat de eventloop actief is; de backend kan dit overschrijven om het registratie-element of gereede slot onmiddellijk terug te geven.

`Domain` is `V4` / `V6`; `from_addr` leidt de gezin uit het adres af. `SockType` is `Stream` / `Dgram`. `SockCfg` beschrijft openopties: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` en `v6_only`; standaard allemaal uit of `None`, de aan het systeem overgelaten。

### Orthogonale protocol- en bestandsdrivers

`TcpDriver` biedt byte-streamoperaties bovenop `NetDriver`。

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`。
- `tcp_accept_unbound`: geeft een niet-geregistreerde handle en het tegenpartijadres terug; de handle wordt later overgenomen door `sock_adopt`。
- `tcp_connect` / `tcp_connect_with`: de laatste kan het eerste payloadsegment binnen de handshake meenemen; backends die dit niet kunnen, verzenden het na voltooiing van de verbinding。
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: de laatste haalt rechtstreeks een `ManagedBuf` uit de pool op en geeft geen byteaantal meer terug。
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: valt terug op reguliere verzending wanneer zero-copy niet beschikbaar is; geeft het aantal bytes terug dat aan de kernel is overgedragen, zonder te garanderen dat er geen kopie is gemaakt。
- `tcp_shutdown`: halverwege sluiten of volledig sluiten, afhankelijk van `Shutdown`。

`AsDriverSock<D>` exposeert de driver en de handle vanuit de socket-wrapper: `driver` geeft `&Rc<D>` terug, `driver_sock` geeft `&D::Sock` terug。

`KtlsKey` bewaart het sleutmateriaal voor kernel-TLS-offload: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` en `seq`; `key_slice` / `iv_slice` geven alleen de geldige bytes terug; `Debug` verbergt de sleutel; de afbreek gebruikt volatile-schrijven om te wissen. `KtlsVersion` is `Tls12` / `Tls13`, `KtlsCipher` is `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`。

`AsKtlsFd` biedt optionele offload: standaard geeft `ktls_raw_fd` `None` terug en `install_ktls` geeft niet-ondersteund; `&T` en `&mut T` worden automatisch doorgegeven。

`UdpDriver` biedt zowel een asynchrone als een niet-blokkerende pad。

- `udp_bind` / `udp_connect` / `udp_local_addr`; na verbinden zijn goedkopere verbonden-datagramoproepen beschikbaar。
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: de backend kan deze aanvaarden en negeren; `gso_max_seg` is het payload-byteaantal per segment, 1 betekent niet-beschikbaar。
- `udp_recv_from` / `udp_send_to`: enkel datagram。
- `udp_recv_batch` / `udp_send_batch`: geven het datagramaantal terug, niet het byteaantal。
- `udp_send_gso`: snijdt in opeenvolgende segmenten van `seg_size`; geeft het totale payload-byteaantal terug, niet het segmentaantal。
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: proberen slechts een keer; alleen `WouldBlock` of `EAGAIN` levert `None` op。

`UdsDriver` unifieert lokale streams via een pad。

- `uds_bind`: maakt een luisterhandle aan en bindt deze, direct vastgehouden door de driver。
- `uds_listen` / `uds_accept_unbound` / `uds_connect`。
- `uds_recv` / `uds_send` / `uds_shutdown`。
- `UdsHandlePassDriver`: het atomaal sturen en ontvangen van native handvattenlijsten, samen met de berichten.

`WatchDriver` en `MountWatchDriver` voegen systeemmonitoring en volume-montageveranderingen samen in dezelfde gebeurtenislus.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` en `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` en `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` en `TtyDriver` bieden een platsonafhankelijk contract voor procesafleiding en terminalmodus, waarbij `ProcSignal` `Interrupt`, `Terminate`, `Kill`, `Suspend` en `Resume` omvat.

`FsDriver` biedt bestand- en mapoperaties bovenop `IoDriver`。

- `direct_supported`: standaard `false`; wanneer waar, probeert de aanroeper `OpenOpt::direct`。
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`。
- `file_close`: consumeert de handle; gebruik na sluiten is een compiletime-fout。
- `file_drop`: synchron destructiecontract, standaard is de handle direct te verwerpen. Bij destructie van `File` wordt dit op de aanroepende draad gebruikt om zonder allocaties vrij te geven, vormt met `file_close` een dubbel spoor; de backend kan dit overschrijven om de descriptor en vergrendelingsstatus synchron terug te geven.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`。

`OpenOpt` beschrijft openopties: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` en `mode`; standaard worden geen rechten aangevraagd en is `mode` standaard `0o666`. Wanneer de backend `direct` niet kan voldoen, mislukt de opening — er wordt niet stilzwégend gebufferd; `no_cache` mag worden genegeerd。

`SyncMode` is `Data`, `Barrier` en `Full`; de laatste is de sterkste — wanneer het apparaat zwakker is, wordt de sterkst mogelijke flush uitgevoerd en wordt succes gemeld. `Advise` is `DontNeed`, `Sequential` en `Random`。

`FileStat` bevat `size`, `is_file`, `is_dir` en `mtime_ns`; de wijzigingstijd is in gesigneerde nanosecondes en kan voor de epoch liggen. `DirEntry` bevat `name`, `is_file` en `is_dir`; `name_str` geeft `None` terug wanneer de naam geen UTF-8 is。

`AsDriverFile<D>` exposeert `driver` en `driver_file`. `SendFileDriver` vereist zowel `TcpDriver` als `FsDriver`; `send_file_raw` stuurt een bestandsinterval naar een stream-handle en geeft het overgedragen byteaantal terug。

### Stroomtraits en schedulingshoeken

Stroomtraits lenen alleen eigendom; de teruggegeven futures hebben geen `Send`-beperking; `use<..>` vangt leningen precies op, zodat wrapper-typen `&mut` over `.await` heen kunnen vasthouden。

`AsyncReadRent` leest sequentieel in naar de eigen buffer。

- `read`: bij succes valt `Ok(n)` binnen `0..=buf_cap()` en heeft de buffer deze `n` bytes als geïnitialiseerde prefix; `Ok(0)` betekent einde invoer of geen capaciteit beschikbaar。
- `read_vec`: schrijft sequentieel over elementen, equivalent aan één `read` op de gearriveerde buffer。
- `&mut T` wordt automatisch doorgegeven。

`AsyncWriteRent` schrijft sequentieel uit de eigen buffer。

- `write`: per oproep maximaal één inschakeling; korte tellingen zijn normaal; `Ok(0)` betekent lege buffer of de ontvanger accepteert niet meer。
- `write_vec`, `flush`, `shutdown`。
- `&mut T` wordt automatisch doorgegeven。

`AsyncReadAtRent` leest op een offset via `&self` zonder de bestandscursor vooruit te schuiven; zowel `&T` als `&mut T` worden doorgegeven。

`AsyncWriteAtRent` schrijft op een offset via `&mut self`, exclusief om verstrengeling te voorkomen; `&mut T` wordt doorgegeven。

`AsyncReadManaged` leent een leesvenster, waardoor per-byte kopiëren wordt vermeden。

- `fill_buf`: geeft het onmiddellijk leesbare venster terug; een leeg venster betekent einde invoer; gedurende de lening kan de stroom niet vooruit。
- `consume`: retireert `amt` bytes van het begin van het vorige venster; mag de lengte van dat venster niet overschrijden; implementaties kunnen afknijpen of panicken。
- `&mut T` wordt automatisch doorgegeven。

`LocalSpawn` rangschikt een box-gergde taak op de eigenaarskernel; de taak is niet `Send` en kan single-thread-status zoals `Rc` en `RefCell` vastleggen; `&T` en `Rc<T>` worden doorgegeven。

`Clock` leest monotone nanosecondes van de eigenaarskernel; de oorsprong is willekeurig en waarden zijn alleen vergelijkbaar binnen dezelfde klok; `&T` en `Rc<T>` worden doorgegeven。

`ReclaimHook` abonneert zich op het laagfrequente idle-herstel van de cyclus; `on_reclaim` ontvangt `now_ns` en de haak bepaalt hoeveel status er wordt vrijgegeven; de methode neemt `&self` aan en kan rechtstreeks als `Rc<dyn ReclaimHook>` worden geregistreerd; `&T` en `Rc<T>` worden doorgegeven。

### Fouten en resultaten

`BufResult<T, B>` is `(io::Result<T>, B)`; zelfs bij falen wordt de buffer tegelijk teruggegeven, zodat direct `let (res, buf)` gedestructureerd kan worden。

`TraitError` dekt `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` en `InvalidArg` en is converterbaar naar `io::Error`: `Io` wordt zo doorgegeven, de overige varianten mappen respectievelijk naar `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` en `InvalidInput`。

`assert_size!` zet de bytegrootte vast op compiletime: `assert_size!(T, 64)` moet exact 64 zijn; `assert_size!(T <= 24)` verbiedt alleen meer dan 24。

`assert_align!` zet de uitlijning vast op compiletime: `assert_align!(T, 64)` vereist een uitlijning van exact 64 bytes。
