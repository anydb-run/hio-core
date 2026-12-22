[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio runtime se suiwer kontraklaag, wat buffer-oorgawe, verstrooi-versamel, data-batchverwerking, hardeware-topologie, kruiskern-wekking asook platform-, protokol- en lêerdrywerskoppelingen dek.

Voltooi-tipe stelseloproeppe moet tydens die in-vlug-fase steeds die buffer hou; `IoBuf` breek daarom die buffer op in 'n eienaarskap-teiken en die adres en lengte wat die kern benodig, en die teiken word na die oproep se terugkeer gebruik om die buffer te herstel.

Gelyke-uitlegteikens skryf die oorspronklike stapeelbuffer direk oor; ontleding en herstelling produseer geen addisionele toewysings nie. Wanneer teiken-uitleg verskil, word 'n onafhanklike teikenstel gebruik, en tydens ontwin word reeds-ontlede elemente herstel.

## Kernkenmerke

- Nul eksterne hawings: slegs die stelselbibliotek, foute en diagnostiek handgeskryf, vir deursigtige vervoer na hoër lae.
- Enkele buffer, nul addisionele toewysing: `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` en geslote vaste-lengte-rame word slegs gesplit deur eienaarskap oor te dra.
- Houers word op plekke herskryf: `Vec<B>` en `Box<[B]>` skryf die oorspronklike stapeelbuffer direk oor wanneer teiken en element dieselfde uitleg het; 'n aparte teikenstel word slegs by verskillende uitleg toegewys. 'n Halfpad-paniek-ontwin herstel reeds-gegenereerde teikens en verloor geen elemente nie.
- Nul platform-takke: geen platform-kondisionele kompillasie nie; ondersoek, vasbind en wekking word deur die verskillende stelsel-agtersieste geïmplementeer.
- Enkelpad-eksport: alle openbare tipes word direk vanaf die krate-wortel geïmporteer, byvoorbeeld `hio_trait::UdpBatch`.
- Kompilasietyd-uitleg-beklemtonings: `assert_size!` en `assert_align!` word gebruik om sleutelstrukture se bytegrootte en aanlynning vas te sit.

## Gebruik en skoppelingen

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

Volledige demo: sien [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Skoppelingen

Buffer, verstrooi-versamel en batch-funksies is almal `unsafe`: implementerders moet verseker dat adressen gedurende die leningperiode stabil bly en dat teikens die volledige toewysingseienaarskap hou.

### Buffer-oorgawe

`IoBuf` slegs-lees buffer.

- `as_init`: geïnïtialiseerde voorstring.
- `buf_ptr` / `buf_len` / `is_empty`: die voorstring se adres, lengte en leeg-toets.
- `into_raw`: breek op in eienaarskap-teiken, adres en lengte.
- `from_raw`: herstel buffer van teiken; aanvaar teikens van beide lees- en skryf-ontledingspae.

`IoBufMut` skryfbare buffer, erf `IoBuf` en `SetLen`.

- `as_uninit`: ongeïnïtialiseerde sigting van die volle kapasiteit.
- `buf_mut_ptr` / `buf_cap`: skryfbare adres en totaalkapasiteit.
- `into_raw_mut`: breek op in teiken, skryfbare adres en volle kapasiteit.

`SetLen` pas die sigbare geïnïtialiseerde lengte aan.

- `set_len`: nuwe lengte mag nie kapasiteit oorskry nie; bye daaronder moet reeds geïnïtialiseer wees; buffers sonder resieende kapasiteit bly in die volle sigbare reikwye.

`IoBuf` word geïmplementeer op `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` en `&'static str`; `IoBufMut` en `SetLen` word slegs op die eerste drie geïmplementeer.

### Verstrooi-versamel

`IoSliceRaw` en `IoSliceMutRaw` is die ooreenstemmende `iovec`-`#[repr(C)]`-tabelle, elkeen bied 'n leë tabelkonstante `EMPTY`; `WSABUF` se uitleg verskil en vereis veld-tot-veld konversie.

`IoVecBuf` slegs-lees buffervektor.

- `vec_len` / `total_len`: elementaantal en som van geïnïtialiseerde lengtes.
- `into_raw_vec`: skryf `min(vec_len, dst_li.len())` tabelle in, retour die ingeskrewe aantal.
- `from_raw`: herstel houers van teiken.

`IoVecBufMut` skryfbare buffervektor.

- `vec_len` / `total_cap`: elementaantal en som van kapasiteite.
- `into_raw_mut_vec`: skryf `min(vec_len, dst_li.len())` skryfbare tabelle in.
- `from_raw`: herstel houers van teiken.
- `set_vec_len`: wy totaallengte volgorde-gebaseerd toe, oorblywende elemente word genul.

`[B; N]` plaas teikens op die stak; `Vec<B>` en `Box<[B]>` skryf op plekke oor wanneer teiken en element dieselfde uitleg het, anders word 'n aparte teikenstel geskep.

### Data-batchverwerking

`UdpBatch` datagrambatch vir 'n enkele oproep se stuur.

- `batch_len` / `batch_cap`: huidige datagramaantal en maksimale sokkellig.
- `into_raw_batch`: skryf laai-tabelle en bestemmingsadresse gelyktydig; skryf-aantal is die minimum van `batch_len`, laaibord en adresbord.
- `from_raw_batch`: herstel batch van teiken.

`UdpBatchMut` datagrambatch vir 'n enkele oproep se ontvang.

- `batch_len` / `batch_cap`: sokkellig-aantal en maksimale sokkellig-aantal.
- `into_raw_mut_batch`: skryf skryfbare laai-tabelle in.
- `from_raw_mut_batch`: herstel batch van teiken.
- `set_batch_len`: pas metadata volgorde-gebaseerd toe; ongewaarskooide staa-sokkellig word genul; `batch_len` verander nie.

`UdpPktMeta` individuele datagram se voltooi-metadata.

- `addr`: bronadres by ontvang of bestemmingsadres by stuur.
- `len`: laai-lengte.
- `gso_seg`: ontvangsontlaaiing se gemelde segment-bytetalle, nie segmentaantal nie.
- `ecn`: datagram se eksplisiete benoudingskennisgewing-biet.

### Hardeware-topologie en vasbind

`Topology` beskryf die logiese kerne beskikbaar vir die prosessus en kies vasbind-doelwitte volgens plaasstrategie.

- `probe`: ondersoek plaaslike topologie.
- `allowed_cpu_li`: subset van kerne waarop die prosessus kan loop; reflekteer reeds konteiner-`cpuset`- en `taskset`-beperkings.
- `select_core_li`: kies tot `cnt` kerne volgens `Placement`; as `cnt` gelyk 0 is of die beskikbare stel leë is, word 'n leë tabel geretourneer.
- `pin_current` / `pin_verify`: vasbind die huidige draad aan die gespesifiseerde kern en herskryf om te verifieer.

`Placement` is standaard `PerfCoreFirst`: eers alle prestatiekern-ooftroe, dan doeltreffendheidskern-ooftroe, dan word superdraad-broergetalle van beide kern-tipes aangevul; `Auto` vul eers fisiese kerne dan broerkerne, sonder groot-klein-kern-aftreding; `PinList` behou die oproeper se volgorde, gooi nommers buite die beskikbare stel weg en hou slegs die eerste voorkoms van dubbele nommers.

`CpuInfo` registreer `id`, `kind` (`Perf` / `Eff`), `numa` en `smt_group`; draede van dieselfde fisiese kern deel `smt_group`. `CoreId` en `NumaId` is die ooreenstemmende identifiseertipes.

### Kruiskern-wekking en veldingsteikens

Elke kern hou sy eie `!Send`-taaktoestand; ander kerne en eksterne draede kan dit nie veld nie. `DropTicket` stuur slegs die wyser en sy veldingsfunksie terug na die skep-kern, waar die kerndraad dit uitvoer.

- `RemoteWake`: `wake` onderbreek die teikenkern se gelewelsiklus; `wake_from_core` stuur standaard oor na `wake`, die agtersiste kan 'n direk-pad spesifiseer.
- `DropReturn::send_ticket`: die producer stuur die teiken terug na die teikenkern; by mislukking word die teiken teruggehaal, kan herpoog of wag tot die eienaarskern bereikbaar is voordat dit veld word.
- `WakeSink`: teikenkern-kant se teikenwerges; `drop_return` kry die producer-handvatsel, `drain_ticket_li` voer stuk-vir-stuk uit en retour die aantal, `has_pending` help die hooflus bepalen of uitgespoel moet word; die sluiting moet die teiken uitvoer of hou, weggooi is 'n duidelike lek van die bestuurde toewysing.
- `DropTicket`: onveilige `new` pak 'n wyser en veldingsfunksie; `exec_on_owner` word op die eienaarskern uitgevoer; nie `Copy` nog `Drop` nie; dieselfde teiken kan nie tweemae uitvoer nie; weggooi is 'n duidelike lek, nie 'n stille velding op die verkeerde draad nie.

### Platform en openbare netwerk

`Platform` kies 'n agtersiste en assosieer `Topo`, `Wake` en `Driver`.

- `probe_topo`: ondersoek hardeware-topologie.
- `new_driver`: skep 'n gelewelsiklus-drywer en wekking-handvatsel volgens `DriverCfg`; die drywer word as `Rc` geretourneer en bly in die draad wat dit geskep het.

`IoDriver` word deur 'n enkeldraad gedryf.

- `flush_submit`: indien gerang-skuif handelinge en retour die aantal aan die kern oorgedra; `submit_all` bepaal hoeveel per siklus ingedi word.
- `submit_wait`: eers indien dan wag vir voltooiing; `None` wag tot voltooi, wek of sein; `Some` beperk die wagtyd.
- `reclaim_idle`: luide herwin-herkoppel, ongeveer een keer per sekonde; standaard 'n leë implementasie.
- `local_wake`: kry hierdie siklus se wekking-handvatsel.

`DriverCfg` beskryf ringkapasiteit; universeel oor agtersieste.

- Standaard `sq_cap` 256, `cq_mult` 2, `fixed_fd_cap` 0, `submit_all` `true`.
- `cq_mult` is die verhouding van die voltooiwerges tot die indieningswerges; groter as 1 kan voltooiings opvaang wat tydens besige siklusse aankom.
- `fixed_fd_cap` 0 sluit skrywer-vasregistering toe; die agtersiste val terug op per-handeling skrywerindiening.
- `submit_all` waar beteken dat alle gerang-skuif handelinge per siklus ingedi word; anders word hie-inde ingedi.

`NetDriver` bo `IoDriver` stip slegs handvatsels en bufferpoele.

- Assosierte tipes: `UnboundSock` wat oor draede beweeg kan, die drywer se `Sock` en `BufPool`, en `ManagedBuf` wat uit die poel gehaal word.
- `sock_open` / `sock_adopt`: die eerste open en konfigureer 'n ongeneer handvatsel op die drywer-draad; die geretourneerde `UnboundSock` kan oor draede beweeg. Die laaste neem op die teikenkern-draad oor; elke handvatsel word slegs een keer oorgeneem.
- `sock_from_std_tcp` / `sock_from_std_udp`: neem reeds-verbond of reeds-gebonde stelselbibliotek-handvatsels oor sonder om die skrywer te heropen.
- `buf_pool_new`: skep 'n bufferpoel van `buf_cap` buffers, elk `buf_len` bye.
- `sock_close`: sluit die handvatsel; voltooi nadat die kern die skrywer veld het.
- `sock_drop`: Sinchroniese dekonstruksiekontrakt, wat per verstel direk die hendel weggooi. Hoërvlakdekonstruksie stel dit in die roepingdraad met nul-toewysing vry, plaas nie take in 'n spoor nie en vereis nie dat die gebeurtenislus aktief is nie; die agterkant kan dit oorskryf om onmiddellik die register of gereedsspoor terug te gee.

`Domain` is `V4` / `V6`; `from_addr` kry die familie van die adres. `SockType` is `Stream` / `Dgram`. `SockCfg` beskryf open-opsies: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` en `v6_only`; standaard almal af of `None`, die stelsel besluit.

### Ortogonale protokolle en lêerdrywers

`TcpDriver` bied bo `NetDriver` bitystroom-bedingings.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: retour 'n ongeneer handvatsel en die teenpartner-adres; die handvatsel word later deur `sock_adopt` oorgeneem.
- `tcp_connect` / `tcp_connect_with`: die laaste kan die eerste laaifragment in die handdruk dra; agtersieste wat dit nie kan dra nie, stuur dit na die verbonding voltooi.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: die laaste haal direk 'n `ManagedBuf` uit die poel en retour nie meer bytetalle nie.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: wanneer nul-koopie onbeskikbaar is, word teruggevallen op gewone stuur; retour die byte wat aan die kern oorgedra is, sonder belofte dat niks gekopieer is nie.
- `tcp_shutdown`: per `Shutdown` half- of heel-sluiter.

`AsDriverSock<D>` bloot die drywer en handvatsel van die sokkel-wikkel: `driver` retour `&Rc<D>`, `driver_sock` retour `&D::Sock`.

`KtlsKey` bewaar kern-TLS-ontlaaiing-sleutelmateriaal: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` en `seq`; `key_slice` / `iv_slice` retour slegs geldige bye; `Debug` verberg sleutels; ontbinding gebruik 'n volatile skryf om nul te stel. `KtlsVersion` is `Tls12` / `Tls13`, `KtlsCipher` is `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` bied opsionele ontlaaiing: standaard `ktls_raw_fd` retour `None`, `install_ktls` retour nie-ondersteun; `&T` en `&mut T` word outomaties oorgestuur.

`UdpDriver` bied gelyktyd asinkron en nie-blokkerende pae.

- `udp_bind` / `udp_connect` / `udp_local_addr`; na verbonding is goedkoper verbond-datagram-oproepe beskikbaar.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: die agtersiste kan aanvaar dan ignoreer; `gso_max_seg` is die per-segment laai-bytetalle; 1 beteken onbeskikbaar.
- `udp_recv_from` / `udp_send_to`: 'n enkele datagram.
- `udp_recv_batch` / `udp_send_batch`: retour datagramaantal, nie bytetalle nie.
- `udp_send_gso`: skoor per `seg_size` in kontinue segmente; retour totale laai-bytetalle, nie segmentaantal nie.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: probeer slegs een keer; slegs `WouldBlock` of `EAGAIN` retour `None`.

`UdsDriver` gebruik 'n pad om plaaslike strome te verenig.

- `uds_bind`: skep en bind 'n luisterhandvatsel, direk deur die drywer gehou.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Stuur en ontvang atoomies inheemse handvattelyste saam met boodskappe.

`WatchDriver` en `MountWatchDriver` voeg stelselmonitoring en volume-montasveranderings saam in dieselfde gebeurtenislus.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` en `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` en `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` en `TtyDriver` bied krusplatform-proseskweking en terminale-moduskontrakte, waarin `ProcSignal` `Interrupt`, `Terminate`, `Kill`, `Suspend` en `Resume` dek.

`FsDriver` bied bo `IoDriver` lêer- en gidsbedingings.

- `direct_supported`: standaard `false`; wanneer waar, probeer die oproeper `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: verbruik die handvatsel; gebruik na sluiting is 'n kompilaasiefout.
- `file_drop`: Sinchroniese dekonstruksiekontrakt, wat per verstel direk die hendel weggooi. Tydens `File`-dekonstruksie word dit in die roepingdraad met nul-toewysing vrygestel en vorm dit 'n dubbelbaan saam met `file_close`; die agterkant kan dit oorskryf om sinchronies die deskriptor en slottoestand terug te gee.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` beskryf open-opsies: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` en `mode`; standaard word geen toestemming gevra nie, `mode` is standaard `0o666`. As die agtersiste `direct` nie kan voldoen nie, faal open; daar is geen stille buffer nie; `no_cache` kan genegeer word.

`SyncMode` is `Data`, `Barrier` en `Full`; die laaste is die sterkste. As die toestellering swaker is, word die sterkste beskikbare verversing uitgevoer en sukses gerapporteer. `Advise` is `DontNeed`, `Sequential` en `Random`.

`FileStat` bevat `size`, `is_file`, `is_dir` en `mtime_ns`; tyd van wysiging is geteken nanosekondes en kan voor die epook wees. `DirEntry` bevat `name`, `is_file` en `is_dir`; `name_str` retour `None` wanneer die naam nie UTF-8 is nie.

`AsDriverFile<D>` bloot `driver` en `driver_file`. `SendFileDriver` vereis gelyktyd `TcpDriver` en `FsDriver`; `send_file_raw` stuur 'n lêer-interval na 'n stroom-handvatsel en retour die oorgedra bytetalle.

### Stroom-funksies en skedulerings-herkoppels

Stroom-funksiesleen eienaarskap leen; geretourneerde futures dra almal nie 'n `Send`-beperking nie; `use<..>` vang lenings presies op, daarom kan wikkeltipes `&mut` oor `.await` hou.

`AsyncReadRent` lees leesaansleë in 'n eie buffer.

- `read`: by sukses val `Ok(n)` binne `0..=buf_cap()`; die buffer het hierdie `n` bye as 'n geïnïtialiseerde voorstring. `Ok(0)` beteken invoer is voltooi of geen kapasiteit is nie voorsien nie.
- `read_vec`: skryf oor elemente volgorde-gebaseerd; ekwivalent aan 'n `read` op die gekoppelde buffer.
- `&mut T` word outomaties oorgestuur.

`AsyncWriteRent` skryf leesaansleë uit 'n eie buffer.

- `write`: 'n enkele oproep beteken tot een indiening; 'n kort telling is normaal. `Ok(0)` beteken die buffer is leeg of die ontvangkant aanvaar nie meer nie.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` word outomaties oorgestuur.

`AsyncReadAtRent` lees by 'n verskuiwing met `&self` en skuif die lêerkurs nie; `&T` en `&mut T` word beide oorgestuur.

`AsyncWriteAtRent` skryf by 'n verskuiwing met `&mut self`, uitsluitlik om kruis te vermy; `&mut T` word oorgestuur.

`AsyncReadManaged` leen 'n slegs-lees-venster en vermy per-bye kopieer.

- `fill_buf`: retour 'n onmiddellik-leesbare venster; 'n leë venster beteken invoer is voltooi; gedurende die lening kan die stroom nie beweeg nie.
- `consume`: ontslaag `amt` bye van die vorige venster se kop; mag nie die vensterlengte oorskry nie; die implementasie kan afknip of paniek.
- `&mut T` word outomaties oorgestuur.

`LocalSpawn` rang 'n geboksde taak op die eienaarskern; die taak dra nie `Send` nie en kan `Rc` en `RefCell` ens. enkeldraad-toestand vang; `&T` en `Rc<T>` word oorgestuur.

`Clock` lees monotoon nanosekondes vanaf die eienaarskern; die oorspronk is willekeurig en leesings kan slegs met dieselfde klok se leesings vergeleek word; `&T` en `Rc<T>` word oorgestuur.

`ReclaimHook` intek op die siklus se lae-frekwensie luide herwinning; `on_reclaim` kry `now_ns` en die herkoppel bepaal hoeveel toestand veld word; metodes kry `&self` en kan direk as `Rc<dyn ReclaimHook>` geregistreer word; `&T` en `Rc<T>` word oorgestuur.

### Foute en resultate

`BufResult<T, B>` is `(io::Result<T>, B)`; selfs by mislukking word die buffer saam geretourneer; kan direk met `let (res, buf)` dekonstrueer word.

`TraitError` dek `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` en `InvalidArg`; kan na `io::Error` omgeskakel word: `Io` word soos-is deurgestuur, die ander variënte word onderskeids na `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` en `InvalidInput` gekaart.

`assert_size!` sit bytegrootte by kompilasietyd vas: `assert_size!(T, 64)` beteken presies 64 gelyk; `assert_size!(T <= 24)` verbied slegs bo 24.

`assert_align!` sit aanlynning by kompilasietyd vas: `assert_align!(T, 64` vereis dat aanlynning presies 64 bye is.
