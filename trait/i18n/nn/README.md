[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Det reine kontraktlaget i hio-runtime, dekkjer bufferoverlevering, scatter-gather, databatchbehandling, hardwaretopologi, krysskjernevakking samt plattforms-, protokoll- og fildrivergrensesnitt.

Fullføringsstypte systemsjålar må halde bufferen medan dei er i gang; `IoBuf` spaltar derfor bufferen opp i ein eigedomstoken og adressa og lengda kjernen krev, og gjenopprettar ho frå tokenen når kallet returnerer.

Token med sama layout skriv om den opphavlege høgdbufferen direkte; nedbryting og gjenoppretting skaper ingen ekstra allokeringar. Ved ulik token-layout brukar ein ein eigen tokentabell og gjenopprettar dei allereie nedbrotne elementa ved utpaking.

## Sentrale eigenskapar

- Null ytre avhengigheiter: berre standardbiblioteket; feil og diagnostikk er handskrivne og kan transparent vidaregjast til øvringa.
- Enga buffer krev null ekstra allokering: nedbryting av `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` og eiga definerte fastlengde-rammar overlever berre eigedomen.
- Container skriv om plassen: `Vec<B>` og `Box<[B]>` skriv om den opphavlege høgdbufferen direkte når token og element har sama layout; ved ulik layout allokerer ein ein eigen tokentabell; panikk under nedbryting gjenopprettar dei allereie skapte tokena og lekkar ingen element.
- Null plattformgrener: ingen plattformkondisjonell kompilering; detektoring, kjernebinding og vakking handterer kvart sin backend.
- Enkelt paradepath: alle offentlege typar importast direkte frå crate-roten, til dømes `hio_trait::UdpBatch`.
- Kompileringsleggs påståingar: `assert_size!` og `assert_align!` brukast til å feste bytesize og utjamning for viktige strukturear.

## Bruk og grensesnitt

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

Fullstendig demonstrasjon: sjå [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Grensesnitt

Buffer-, scatter-gather- og batchbehandlingstrekk er alle `unsafe`: implementatorar må halde adressene stabile under leietida, og token må fullt eie allokeringa.

### Bufferoverlevering

`IoBuf`: berre-les-bar buffer.

- `as_init`: initialisert forspiss.
- `buf_ptr` / `buf_len` / `is_empty`: adressa, lengda og tomtest for forspissen.
- `into_raw`: spaltar opp i eigedomstoken, adresse og lengd.
- `from_raw`: gjenopprettar bufferen frå token og godtek token frå både les- og skrive-nedbrytingsvegar.

`IoBufMut`: skrivbar buffer, arvar `IoBuf` og `SetLen`.

- `as_uninit`: uinitialisert visning over heile kapasiteten.
- `buf_mut_ptr` / `buf_cap`: skrivbar adresse og total kapasitet.
- `into_raw_mut`: spaltar opp i token, skrivbar adresse og heil kapasitet.

`SetLen`: justerer den synlege initialiserte lengda.

- `set_len`: ny lengd må ikkje overstige kapasiteten; byte under må vere initialiserte; buffer utan gjøande kapasitet held heile segmentet synleg.

`IoBuf` er implementert for `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` og `&'static str`; `IoBufMut` og `SetLen` er berre implementerte for dei tre første.

### Scatter-gather

`IoSliceRaw` og `IoSliceMutRaw` er `#[repr(C)]`-tabellpostar som tilsvarar `iovec`, kvar med ein tom-tabellpost-konstant `EMPTY`; `WSABUF` har annan layout og krev fältvis konvertering.

`IoVecBuf`: berre-les-bar buffervektor.

- `vec_len` / `total_len`: elementtal og summen av initialiserte lengder.
- `into_raw_vec`: skriv `min(vec_len, dst_li.len())` tabellpostar og returnerer talet skrevne.
- `from_raw`: gjenopprettar containeren frå token.

`IoVecBufMut`: skrivbar buffervektor.

- `vec_len` / `total_cap`: elementtal og kapasitetssum.
- `into_raw_mut_vec`: skriv `min(vec_len, dst_li.len())` skrivbare tabellpostar.
- `from_raw`: gjenopprettar containeren frå token.
- `set_vec_len`: fordeler total lengd i rekkefølgd, og set dei etterfølgjande elementa til null.

`[B; N]` plasserer token på stacken; `Vec<B>` og `Box<[B]>` skriv om plassen når token og element har sama layout, ved ulik layout lagar ein ein eigen tokentabell.

### Databatchbehandling

`UdpBatch`: datagram-batch som sendast i eitt kall.

- `batch_len` / `batch_cap`: gjeldande datagramtal og maksimalt slissetal.
- `into_raw_batch`: skriv lasttabellpostar og mål-adressar samstundes; talet skrevne er minimum av `batch_len`, lasttabellen og adressetabellen.
- `from_raw_batch`: gjenopprettar batchen frå token.

`UdpBatchMut`: datagram-batch som mottakast i eitt kall.

- `batch_len` / `batch_cap`: slissetal og maksimalt slissetal.
- `into_raw_mut_batch`: skriv skrivbare lasttabellpostar.
- `from_raw_mut_batch`: gjenopprettar batchen frå token.
- `set_batch_len`: pålegg metadata i rekkefølgd, set uoppgjevne endeslisser til null, endrar ikkje `batch_len`.

`UdpPktMeta`: fullførings-metadata for eitt datagram.

- `addr`: kjeldadressa ved mottak eller måladressa ved sending.
- `len`: lastlengd.
- `gso_seg`: segmentbytesize rapportert frå mottaksavlasting, ikkje segmenttal.
- `ecn`: datagrammet sin eksplicit congestion notification-bit.

### Hardwaretopologi og kjernebinding

`Topology`: skildrar logiske kjarnar tilgjengelege for prosessen og vel kjernebindingsmål etter plasseringsstrategi.

- `probe`: detekterer lokal topologi.
- `allowed_cpu_li`: delmengd av kjarnar prosessen kan køyre på, med hald i container-`cpuset`- og `taskset`-restriksjonar.
- `select_core_li`: vel opptil `cnt` kjarnar etter `Placement`; returnerer tom tabell når `cnt` er 0 eller tilgjengeleg mengd er tom.
- `pin_current` / `pin_verify`: binder gjeldande tråd til spesifikk kjern og lesar att for verifisering.

`Placement` standard er `PerfCoreFirst`: først henta alle hovudtrådar frå ytelseskjarnar, så hovudtrådar frå effisienskjarnar, til slutt komplettere hypertrådsbrør på begge typar; `Auto` fyller fysiske kjarnar først og brukar brørkjarnar etter, utan å skilje store og litne; `PinList` held kallararen sin rekkefølgd, forkastar nummer utanfor tilgjengeleg mengd, og gjev berre første forekomst ved duplikate nummer.

`CpuInfo`: fører `id`, `kind` (`Perf` / `Eff`), `numa` og `smt_group`; trådar på same fysiske kjern deler `smt_group`. `CoreId` og `NumaId` er tilsvarande identifikationstypar.

### Krysskjernevakking og frigjæringsbilettar

Kvar kjern har eksklusive eigedom over eigen `!Send`-oppgåvestatus; andre kjarnar og ytre trådar kan ikkje frigje han. `DropTicket` sende berre peikaren og frigjevingsfunksjonen attende til skaparkjernen, der kjernetråden utfør han.

- `RemoteWake`: `wake` avbryt målkjernas hendingssyklus; `wake_from_core` vidareformulerer standard til `wake`, backend kan spesialisere direkte sending.
- `DropReturn::send_ticket`: produsesenten kastar bilettan attende til målkjernen; ved feil henta bilettan attende, kan prøvast att eller ventast til eigarkjernen er tilgjengeleg før frigjering.
- `WakeSink`: bilettkø på målkjernesida; `drop_return` henta produsesentens handler, `drain_ticket_li` utfører kvar bilett for seg og returnerer talet, `has_pending` gjev hovudsløyfa moglegheit til å avgere om det trengs drenering; lukka må utførast eller halde bilettan, forkasting lekkar allokeringa han vaktar.
- `DropTicket`: upassande `new` pakkar peikar og frigjevingsfunksjon, `exec_on_owner` utfør på eigarkjernen; er verken `Copy` eller `Drop`, same bilett kan ikkje utførast to gonger; forkasting er eksplicit lekkasje, ikkje stille frigjering i feil tråd.

### Plattform og felles nettverk

`Platform`: vel ein backend, knyt saman `Topo`, `Wake` og `Driver`.

- `probe_topo`: detekterer hardwaretopologi.
- `new_driver`: skaper hendingssykluskjørar og vakkingshandler etter `DriverCfg`; kjøraren returnerast som `Rc` og heldst i tråden som skapte han.

`IoDriver`: drivast av ein énkjernetråd.

- `flush_submit`: sender kødde operasjonar og returnerer talet kjernen får; kva for mykje som sendast kvar runde avgjer `submit_all`.
- `submit_wait`: sendar først og ventar deretter på fullføring; `None` ventar på fullføring, vakking eller signal, `Some` avgrens ventetida.
- `reclaim_idle`: tomgangsgjenhenting-krok, om lag eitt gong i sekundet; standard er tom implementasjon.
- `local_wake`: får vakkingshandler for denne syklussen.

`DriverCfg`: skildrar ringkapasitet, universelt over backends.

- Standard: `sq_cap` er 256, `cq_mult` er 2, `fixed_fd_cap` er 0, `submit_all` er `true`.
- `cq_mult` er multiplikator for fullføringskø i forhold til sendingkø; større enn 1 kan absorbere fullføringer som kjem når syklussen er oppteken.
- Når `fixed_fd_cap` er 0, lukkar det faste skrivebiletter-registrering, og backend fell attende til operasjon-for-operasjon skrivebiletter-sending.
- Når `submit_all` er sant, sendast alle kødde operasjonar kvar runde; elles sendast dei i partiar.

`NetDriver`: over `IoDriver` berre handler og bufferpool.

- Knytte typar: `UnboundSock` som kan flyttast mellom trådar, `Sock` og `BufPool` haldne av kjøraren, og `ManagedBuf` henta frå poolen.
- `sock_open` / `sock_adopt`: den førstnemnde opnar og konfigurerer uregistrert handler i kjøraren sin tråd, den returnerte `UnboundSock` kan flyttast mellom trådar; den sistnemnde overtek i målkjerntråden, kvar handler overtekstast berre eitt gong.
- `sock_from_std_tcp` / `sock_from_std_udp`: overtek standardbibliotek-handlar som er kopla eller bound, opnar ikkje skrivebiletter på nytt.
- `buf_pool_new`: skaper bufferpool med `buf_cap` bufferar på `buf_len` byte.
- `sock_close`: lukkar handleren og fullfører når kjernen har frigjeve skrivebiletter.
- `sock_drop`: Samestendande destruksjonsavtale; standard er å forkaste hankelen direkte. Destruksjon i det øvstade laget gjer bruk av han til å frigjere med nulltildeling på kallingstråden, set ikkje opp oppdrag i kø og krev ikkje at hendelseløkkja køyrer; bakenden kan overskrive for å straks levere tilbake registreringslista eller klar-plassen.

`Domain` er `V4` / `V6`, `from_addr` uttrekkjer familie frå adresse. `SockType` er `Stream` / `Dgram`. `SockCfg` skildrar opningsoptionar: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` og `v6_only`; standard er alle av eller `None`, avgjerst av systemet.

### Ortogonale protokoll og filkjørar

`TcpDriver`: over `NetDriver` gjev byte-stream-operasjonar.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: returnerer uregistrert handler og motpartadresse; handleren overtekstast seinare av `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: den sistnemnde kan bære fyrste lastsegment i handskuddet; backend som ikkje kan bære det, sender det etter koplinga er fullført.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: den sistnemnde hentar direkte `ManagedBuf` attende frå poolen og returnerer ikkje lengre bytetel.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: når null-copy er umogleg, fell attende til vanleg sending; returnerer talet på byte kjernen får, garanterer ikkje at det ikkje er kopiert.
- `tcp_shutdown`: halve stenging eller full stenging etter `Shutdown`.

`AsDriverSock<D>`: oppdagar kjørar og handler frå sokkett-pakking; `driver` returnerer `&Rc<D>`, `driver_sock` returnerer `&D::Sock`.

`KtlsKey`: lagrar nøkkelmateriale for kjern-TLS-avlasting: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` og `seq`; `key_slice` / `iv_slice` returnerer berre gyldige byte; `Debug` skjuler nøkkelen; øydelegging bruker volatile-skriving til nullstilling. `KtlsVersion` er `Tls12` / `Tls13`, `KtlsCipher` er `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd`: gjev valfrå avlasting; standard `ktls_raw_fd` returnerer `None`, `install_ktls` returnerer ikkje støtta; `&T` og `&mut T` vidareformulerer automatisk.

`UdpDriver`: gjev både asynkron og ikkje-blokerande veg.

- `udp_bind` / `udp_connect` / `udp_local_addr`; etter kopling kan ein bruka billigare kopla datagramkall.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend kan godkjenne og ignorere; `gso_max_seg` er lastbyte per segment, 1 tyder utilgjengeleg.
- `udp_recv_from` / `udp_send_to`: enkelt datagram.
- `udp_recv_batch` / `udp_send_batch`: returnerer datagramtal, ikkje bytetel.
- `udp_send_gso`: deler i samanhengjande segment etter `seg_size`; returnerer total lastbytesum, ikkje segmenttal.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: prøver berre eitt gong; berre `WouldBlock` eller `EAGAIN` gjev `None`.

`UdsDriver`: brukar stigar for å einifte lokale strømar.

- `uds_bind`: skaper og binder lyttande handler; heldast direkte av kjøraren.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Atomisk sending og mottaking av nativehåndtak-listar saman med meldingar.

`WatchDriver` og `MountWatchDriver` føyar systemovervaking og endringar i volumnounting inn i same hendingløkke.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` og `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` og `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` og `TtyDriver` gir tverplattformstøtte for prosessutlaging og terminalmodus, der `ProcSignal` dekkjer `Interrupt`, `Terminate`, `Kill`, `Suspend` og `Resume`.

`FsDriver`: over `IoDriver` gjev fil- og mappeoperasjonar.

- `direct_supported`: standard `false`; når sant, prøver kallararen `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: forbrukar handleren; bruk etter stenging er kompilieringsfeil.
- `file_drop`: Samestendande destruksjonsavtale; standard er å forkaste hankelen direkte. Når `File` blir destruert, gjer han bruk av han til å frigjere med nulltildeling på kallingstråden, og saman med `file_close` danner dei eit dobbeltspor; bakenden kan overskrive for å synkront levere tilbake deskriptoren og låsetilstanden.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt`: skildrar opningsoptionar: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` og `mode`; standard krev ingen retningar, `mode` standard er `0o666`. Når backend ikkje kan tilfredsstille `direct`, feilar opning, ikkje stille bufre; `no_cache` kan ignorere.

`SyncMode` er `Data`, `Barrier` og `Full`; sistnemnde er sterkast, når utstyret er svakare utførst den sterkaste oppdateringa som er mogleg og rapportert som lykke. `Advise` er `DontNeed`, `Sequential` og `Random`.

`FileStat`: inneheld `size`, `is_file`, `is_dir` og `mtime_ns`; endringstid er signerte nanosekund, kan vere før epoken. `DirEntry`: inneheld `name`, `is_file` og `is_dir`; `name_str` returnerer `None` når namnet ikkje er UTF-8.

`AsDriverFile<D>`: oppdagar `driver` og `driver_file`. `SendFileDriver`: krev både `TcpDriver` og `FsDriver`; `send_file_raw` sender filintervall til straumhandleren og returnerer overførte byte.

### Straumtrekk og skeduleringskrok

Straumtrekk leiar berre eigedom; dei returnerte future-ane har ingen `Send`-binding, `use<..>` fangar lånet presist, dermed kan pakkingstypar halde `&mut` over `.await`.

`AsyncReadRent`: les sekvensielt inn i eigen buffer.

- `read`: ved suksess fell `Ok(n)` i `0..=buf_cap()`; bufferen har desse `n` byte som initialisert forspiss. `Ok(0)` tyder slutt på inndata eller manglande kapasitet.
- `read_vec`: skriv over element i rekkefølgd; tilsvarar eitt `read` på samansette buffer.
- `&mut T` vidareformulerer automatisk.

`AsyncWriteRent`: skriv sekvensielt ut frå eigen buffer.

- `write`: eitt kall sender ikkje meir enn eitt gong; kort teljing er normalt. `Ok(0)` tyder tom buffer eller mottakar aksepterer ikkje meir.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` vidareformulerer automatisk.

`AsyncReadAtRent`: les med `&self` ved offset, flyttar ikkje filpeggen; `&T` og `&mut T` vidareformulerer.

`AsyncWriteAtRent`: skriv med `&mut self` ved offset, eksklusiv for å unngå innflating; `&mut T` vidareformulerer.

`AsyncReadManaged`: utlener berre-les fengje og unngår byte-for-byte kopiering.

- `fill_buf`: returnerer fengje som umiddelbart kan lesast; tomt fengje tyder slutt på inndata, strømen kan ikkje rørast medan lånet held.
- `consume`: retirer `amt` byte frå forspissen av førre fengje; må ikkje overstige fengjelen sin lengd, implementasjonen kan klippe eller panikk.
- `&mut T` vidareformulerer automatisk.

`LocalSpawn`: køyer ein pakka oppgåve på eigen kjern; oppgåva har ingen `Send`, kan fanga eintrådstilstand som `Rc` og `RefCell`; `&T` og `Rc<T>` vidareformulerer.

`Clock`: les monotone nanosekund frå eigen kjern; opphavspunktet er vilkårleg, kan berre samanliknast med lesingar frå same klokke; `&T` og `Rc<T>` vidareformulerer.

`ReclaimHook`: abonnerer på lågfrekvent tomgangsgjenhenting i syklussen; `on_reclaim` mottar `now_ns` og krokken avgir kva for mykje tilstand som skal frigjerast; metoden tek `&self`, kan registrerast direkte som `Rc<dyn ReclaimHook>`; `&T` og `Rc<T>` vidareformulerer.

### Feil og resultat

`BufResult<T, B>` er `(io::Result<T>, B)`; (returnerer bufferen samstundes med resultatet sjølv ved feil, kan destruerast direkte med `let (res, buf)`.

`TraitError`: dekkjer `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` og `InvalidArg`; kan konverterast til `io::Error`: `Io` vidaregjevst som det er, øvrig variantar mappast til høvesvis `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` og `InvalidInput`.

`assert_size!`: festa bytesize ved kompilering; `assert_size!(T, 64)` krev nøyaktig 64, `assert_size!(T <= 24)` gjev berre feil over 24.

`assert_align!`: festa utjamning ved kompilering; `assert_align!(T, 64)` krev utjamning nøyaktig 64 byte.
