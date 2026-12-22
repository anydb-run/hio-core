[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Ren kontraktlags for hio-løpetidsmiljøet, dekkende bufferhåndover, sprøyt-/samling-I/O, bæjeprocesseiring, hardwaretopologi, mellomkjern-oppvåkning samt plattformer-, protokoll- og fildrivergrensesnitt.

Følgende systemkall krever fortsatt bufferen mens de er i gang, derfor splitter `IoBuf` bufferen i eiertokens og kjernets krav om adresse og lengde, og gjenoppretter den fra tokens etter at kallet returnerer.

Tokens med samme layout skriver direkte over den opprinnelige heapbufferen, og splitt og gjenopprettelse skaper ingen ekstra allokeringer; ved ulik tokenlayout brukes en uavhengig tokentabell, og ved unwind gjenopprettes allerede splittede elementer.

## Kjerneegenskaper

- Null eksterne avhengigheter: kun standardbibliotek, feil og diagnostikk håndskrevet, transparent fremmet til øverste lag.
- Null ekstra allokering for en enkelt buffer: splitt av `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` og egendefinerte fastlengde-rammer overfører kun eierskap.
- Plassering i plassen for containere: `Vec<B>` og `Box<[B]>` skriver direkte over den opprinnelige heapbufferen når token og element har samme layout; uavhengig tokentabell allokeres kun ved ulik layout; en midt-splitt-unwind gjenoppretter allerede produserte tokens og lekkerr ingen elementer.
- Null plattformgrener: ingen betinget kompilering per plattform; utforsking, kjerneping og oppvåkning implementeres av hver systembackend.
- Enkelstieksport: alle offentlige typer importeres direkte fra crate-roten, f.eks. `hio_trait::UdpBatch`.
- Kompile-tids layout-assertioner: `assert_size!` og `assert_align!` låser fast byte-størrelse og justering for nøkkelstrukturer.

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

Full demo: se [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Grensesnitt

Buffer-, sprøyt-/samlings- og bæjetrekk er alle `unsafe`: implementører må garantere at adresser er stabile for levestyrken til lånet, og at tokens fullt eier allokasjonen.

### Bufferhåndover

`IoBuf` skrive-les-bufre.

- `as_init`: initialiserte prefiks.
- `buf_ptr` / `buf_len` / `is_empty`: adresse, lengde og tomtest for prefikset.
- `into_raw`: splitter i eiertoken, adresse og lengde.
- `from_raw`: gjenoppretter bufferen fra token; aksepterer tokens fra både lese- og skrive-splittstier.

`IoBufMut` skrivebar buffer, arver fra `IoBuf` og `SetLen`.

- `as_uninit`: uinitialisert visning av hele kapasiteten.
- `buf_mut_ptr` / `buf_cap`: skrivebar adresse og total kapasitet.
- `into_raw_mut`: splitter i token, skrivebar adresse og full kapasitet.

`SetLen` justerer den synlige initialiserte lengden.

- `set_len`: ny lengde må ikke overstige kapasiteten; byte under den må være initialisert; buffer uten gjenstående kapasitet holder hele spenningen synlig.

`IoBuf` er implementert for `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` og `&'static str`; `IoBufMut` og `SetLen` er kun implementert for de tre første.

### Sprøyt- og samlings-I/O

`IoSliceRaw` og `IoSliceMutRaw` er `#[repr(C)]`-poster som tilsvarer `iovec`, hver med en tom-post-konstant `EMPTY`; `WSABUF` har en annen layout og krever felt-til-felt-omformering.

`IoVecBuf` skrive-les buffervektor.

- `vec_len` / `total_len`: antall elementer og sum av initialiserte lengder.
- `into_raw_vec`: skriver `min(vec_len, dst_li.len())` poster og returnerer antall skrevet.
- `from_raw`: gjenoppretter containeren fra token.

`IoVecBufMut` skrivebar buffervektor.

- `vec_len` / `total_cap`: antall elementer og sum av kapasiteter.
- `into_raw_mut_vec`: skriver `min(vec_len, dst_li.len())` skrivebare poster.
- `from_raw`: gjenoppretter containeren fra token.
- `set_vec_len`: fordeler total lengde sekvensielt; påfølgende elementer settes til null.

`[B; N]` plasserer tokens på staken; `Vec<B>` og `Box<[B]>` skriver i plassen når token og element har samme layout, ellers bygges en separat tokentabell.

### Bæjeprocesseiring

`UdpBatch` bære av datagram sendt i ett kall.

- `batch_len` / `batch_cap`: gjeldende antall datagram og maksimal antall plasser.
- `into_raw_batch`: skriver lasteposter og destinasjonsadresser samtidig; skriveantall er min av `batch_len`, lastetabellen og addrestabellen.
- `from_raw_batch`: gjenoppretter bære fra token.

`UdpBatchMut` bære av datagram mottatt i ett kall.

- `batch_len` / `batch_cap`: antall plasser og maksimal antall plasser.
- `into_raw_mut_batch`: skriver skrivebare lasteposter.
- `from_raw_mut_batch`: gjenoppretter bære fra token.
- `set_batch_len`: pålegger metadata sekvensielt; uberedskappede ende-plasser settes til null; endrer ikke `batch_len`.

`UdpPktMeta` fullføringsmetadata for et enkelt datagram.

- `addr`: kildeadresse ved mottak eller destinasjonsadresse ved sending.
- `len`: lastlengde.
- `gso_seg`: segment-bytestørrelse rapportert av mottaks-side offload, ikke segmentantall.
- `ecn`: eksplisitt kongestjonsvarsling-bit for datagrammet.

### Hardwaretopologi og kjerneping

`Topology` beskriver de logiske kjernene prosessen kan benytte og velger pinging-destinasjoner etter plasseringsstrategi.

- `probe`: utforsker lokal topologi.
- `allowed_cpu_li`: delmengd av kjerner prosessen kan kjøre på, reflekterer container-`cpuset`- og `taskset`-begrensninger.
- `select_core_li`: velger opptil `cnt` kjerner etter `Placement`; returnerer tom liste når `cnt` er 0 eller tilgjengelige mengde er tom.
- `pin_current` / `pin_verify`: pinner gjeldende tråd til angitt kjerner og verifiserer ved å lese tilbake.

`Placement` standard er `PerfCoreFirst`: først alle perf-kjernes hovedtråder, deretter eff-kjernes hovedtråder, til slutt SMT-slekninger for begge kjernetyper; `Auto` fyller fysiske kjerner først før slekning-kjerner uten å skille store/små; `PinList` beholder kallerens rekkefølge, forkaster numre utenfor tilgjengelige mengde, og beholder kun første forekomst av duplikater.

`CpuInfo` registrerer `id`, `kind` (`Perf` / `Eff`), `numa` og `smt_group`; tråder på samme fysiske kjerner deler `smt_group`. `CoreId` og `NumaId` er de tilsvarende identifikasjonstypene.

### Mellomkjern-oppvåkning og destruksjonsbillett

Hver kjerner eier eksklusivt sin egen `!Send` oppgavetilstand; andre kjerner og eksterne tråder kan ikke frigjøre den. `DropTicket` sender kun pekeren og dens frigjøringsfunksjon tilbake til oppretting-kjernen, som kjernens tråd utfører.

- `RemoteWake`: `wake` avbryter mål-kjernens hendelsesløkke; `wake_from_core` videresender til `wake` som standard, backends kan spesialisere til en direkte-sendingstier.
- `DropReturn::send_ticket`: produsenten sender billetten tilbake til mål-kjernen; ved feil hentes billetten tilbake, kan gjentas eller beholde til eier-kjernen er nåbar for å frigjøre.
- `WakeSink`: billett-kø på mål-kjernens side; `drop_return` henter produsentens hendel, `drain_ticket_li` utfører én per gang og returnerer antall, `has_pending` lar hovedløkken sjekke om tømming trengs; lukingen må utføre eller beholde billetten, å kaste den lekkerr allokasjonen den ivaretar.
- `DropTicket`: usikker `new` som pakker peker og frigjøringsfunksjon; `exec_on_owner` utføres på eier-kjernen; verken `Copy` eller `Drop`, samme billett kan ikke utføres to ganger; å kaste er en eksplicit leak og ikke en stille frigjøring på feil tråd.

### Plattform og felles nettverk

`Platform` velger én backend, assosierer `Topo`, `Wake` og `Driver`.

- `probe_topo`: utforsker hardwaretopologi.
- `new_driver`: oppretter hendelsesløkkedriver og wake-hendel etter `DriverCfg`; driveren returneres som `Rc` og forblir på tråden som opprettet den.

`IoDriver` drives av en enkeltkjern-tråd.

- `flush_submit`: sender oppgavede operasjoner, returnerer antall overlevert til kjernen; hvor mange som sendes per runde avgjøres av `submit_all`.
- `submit_wait`: sender først, deretter venter på fullføring; `None` venter til fullført, oppvåkning eller signal; `Some` begrenser ventetid.
- `reclaim_idle`: idle-gjenvinningshook, omtrent en gang per sekund, standard er en tom implementasjon.
- `local_wake`: henter wake-hendelen for denne løkka.

`DriverCfg` beskriver ringkapasitet, felles for alle backends.

- Standard `sq_cap` er 256, `cq_mult` er 2, `fixed_fd_cap` er 0, `submit_all` er `true`.
- `cq_mult` er multiplikatoren for fullføringskø i forhold til sendekø; verdier over 1 absorberer fullføringer som ankommer mens løkka er opptatt.
- Når `fixed_fd_cap` er 0, deaktiveres fast deskriptor-registrering; backenden faller tilbake til per-operasjon deskriptorsending.
- Når `submit_all` er sant sendes alle oppgavede operasjoner hver runde; ellers sendes de i partier.

`NetDriver` over `IoDriver` spesifiserer kun hendler og bufferpuler.

- Assosierte typer: `UnboundSock` som kan flyttes mellom tråder, drivereiden `Sock` og `BufPool`, og `ManagedBuf` hentet fra pulen.
- `sock_open` / `sock_adopt`: den første åpner og konfigurerer en uregistrert hendel på drivertens tråd; den returnerte `UnboundSock` kan flyttes mellom tråder; den siste overtas på mål-kjernens tråd, hver hendel overtas kun én gang.
- `sock_from_std_tcp` / `sock_from_std_udp`: overtar allerede koblet eller bundet standardbibliotek-hendler uten å gjenåpne deskriptorer.
- `buf_pool_new`: oppretter en bufferpulj med `buf_cap` buffere à `buf_len` byte.
- `sock_close`: lukker hendelen, fullfører når kjernen har frigjort deskriptoren.
- `sock_drop`: synkron destruksjonsavtale, standard: kaster hendelen direkte. Øverlagsdestruksjon frigjør via denne med nullallokering i kallertråden, køer ingen oppgaver og krever ikke at hendelsessyklusen kjører; backenden kan overskrive for å umiddelbart returnere registrertabellen eller klarslots.

`Domain` er `V4` / `V6`, `from_addr` utleder familien fra adressen. `SockType` er `Stream` / `Dgram`. `SockCfg` beskriver opptilvalige alternativer: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` og `v6_only`, alle standard av eller `None`, overlatt til systemet.

### Ortogonale protokoller og fildriver

`TcpDriver` over `NetDriver` tilbyr byte-strømsoperasjoner.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: returnerer en uregistrert hendel og motpartens adresse; hendelen overtas senere via `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: den siste kan bære første lastsegment i håndskuddet; backends som ikke kan gjøre det sender det etter at koblingen er fullført.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: den siste henter direkte en `ManagedBuf` fra pulen og returnerer ikke lenger byteantall.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: faller tilbake til ordinær sending når zero-copy er utilgjengelig; returnerer byteantall overlevert til kjernen, garanterer ikke at kopiering unngis.
- `tcp_shutdown`: halv- eller full-lukk etter `Shutdown`.

`AsDriverSock<D>` eksponerer driveren og hendelen fra sokkeltvingen: `driver` returnerer `&Rc<D>`, `driver_sock` returnerer `&D::Sock`.

`KtlsKey` lagrer kjernens TLS-offload nøkkelmateriale: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` og `seq`; `key_slice` / `iv_slice` returnerer kun gyldige byte; `Debug` skjuler nøkkelen; destruksjon nullstiller med volatile-skriving. `KtlsVersion` er `Tls12` / `Tls13`, `KtlsCipher` er `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` tilbyr valgfri offload: standard `ktls_raw_fd` returnerer `None`, `install_ktls` returnerer ikke støttet; `&T` og `&mut T` videresender automatisk.

`UdpDriver` tilbyr både asynkrone og ikke-blokkerende stier.

- `udp_bind` / `udp_connect` / `udp_local_addr`; etter kobling kan billigere datagram-koblingskall benyttes.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backends kan akseptere og ignorere; `gso_max_seg` er lastbyte per segment, 1 betyr utilgjengelig.
- `udp_recv_from` / `udp_send_to`: enkelt datagram.
- `udp_recv_batch` / `udp_send_batch`: returnerer datagramantall, ikke byteantall.
- `udp_send_gso`: deler i sammenthengende segmenter på `seg_size`, returnerer totalt lastbyteantall, ikke segmentantall.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: prøver én gang, returnerer `None` kun for `WouldBlock` eller `EAGAIN`.

`UdsDriver` uniformerer lokale strømmer via stier.

- `uds_bind`: oppretter og binder en lyttehendel, holdt direkte av driveren.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Sender og mottar atomart lister over native handles sammen med meldingen.

`WatchDriver` og `MountWatchDriver` slår sammen systemovervåking og endringer i volummontering i samme hendelsesløkke.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` og `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` og `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` og `TtyDriver` gir plattformuavhengige avtaler for prosessavledning og terminalmodus, der `ProcSignal` dekker `Interrupt`, `Terminate`, `Kill`, `Suspend` og `Resume`.

`FsDriver` over `IoDriver` tilbyr fil- og katalogoperasjoner.

- `direct_supported`: standard er `false`; når sant kan kalleren forsøke `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: forbruker hendelen; bruk etter lukking er en kompiloter.
- `file_drop`: synkron destruksjonsavtale, standard: kaster hendelen direkte. Ved destruksjon av `File` frigjør den via denne med nullallokering i kallertråden, og utgjør et dobbeltspor sammen med `file_close`; backenden kan overskrive for synkront å returnere deskriptor og låsetilstand.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` beskriver opptilvalige alternativer: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` og `mode`; standard ber om ingen tilganger, `mode` er standard `0o666`. Når backenden ikke kan oppfylle `direct` feiler åpningen i stedet for å stille buffere; `no_cache` kan ignoreres.

`SyncMode` er `Data`, `Barrier` og `Full`; sistnevnte er sterkest; når enheten er svakere utføres den sterkeste tilgjengelige flush og rapporteres som suksess. `Advise` er `DontNeed`, `Sequential` og `Random`.

`FileStat` inneholder `size`, `is_file`, `is_dir` og `mtime_ns`; endringstidspunkt er signede nanosekunder, kan ligge før epoken. `DirEntry` inneholder `name`, `is_file` og `is_dir`; `name_str` returnerer `None` når navnet ikke er UTF-8.

`AsDriverFile<D>` eksponerer `driver` og `driver_file`. `SendFileDriver` krever både `TcpDriver` og `FsDriver`; `send_file_raw` sender et filintervall til en strømhendel, returnerer overførte byte.

### Strømtrekk og planleggingshooks

Strømtrekk leier kun eierskap; returnerte futurer bærer ingen `Send`-betrang, og `use<..>` fanger låner nøyaktig, så vingtetyper kan beholde `&mut` tvers gjennom `.await`.

`AsyncReadRent` leser sekvensielt inn i en eid buffer.

- `read`: ved suksess ligger `Ok(n)` i `0..=buf_cap()`; bufferen har disse `n` byte som initialisert prefiks; `Ok(0)` betyr slutt på input eller ingen kapasitet.
- `read_vec`: skriver sekvensielt tvers over elementer, ekвивalente med én `read` på den konkatererte bufferen.
- `&mut T` videresender automatisk.

`AsyncWriteRent` skriver sekvensielt ut fra en eid buffer.

- `write`: opptil én sending per kall, korte tellere er normale; `Ok(0)` betyr tom buffer eller mottaker aksepterer ikke lenger.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` videresender automatisk.

`AsyncReadAtRent` leser ved en forskyvning med `&self` uten å avansere filpekeren; både `&T` og `&mut T` videresender.

`AsyncWriteAtRent` skriver ved en for

`AsyncReadManaged` låner ut et kun-les-vindu for å unngå byte-for-byte-kopiering.

- `fill_buf`: returnerer et umiddelbart lesbart vindu; tomt vindu betyr slutt på inndata; under låneperioden kan strømmen ikke lenger flyttes.
- `consume`: trekker `amt` byte fra forgangsvinduets start; må ikke overstige vinduets lengde; implementasjonen kan kutte eller panikkere.
- `&mut T` videresender automatisk.

`LocalSpawn` setter en boksoppgave i kø på tilhørte kjernen; oppgaven er ikke `Send` og kan fange en-tråd-tilstand som `Rc` og `RefCell`; `&T` og `Rc<T>` videresender.

`Clock` leser monotone nanosekunder fra tilhørte kjernen; nullpunktet er vilkårlig, kan kun sammenlignes med lesninger fra samme clock; `&T` og `Rc<T>` videresender.

`ReclaimHook` abonnerer på løkkens lavfrekvens idle-gjenvinning; `on_reclaim` mottar `now_ns` og hooken avgjør hvor mye tilstand som frigjøres; metoden tar `&self` og kan registreres direkte som `Rc<dyn ReclaimHook>`; `&T` og `Rc<T>` videresender.

### Feil og resultater

`BufResult<T, B>` er `(io::Result<T>, B)`; selv ved feil returneres bufferen sammen, og kan dekonstrueres direkte med `let (res, buf)`.

`TraitError` dekker `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` og `InvalidArg`; kan konverteres til `io::Error`: `Io` videregis uendret, øvrige varianter mapper henholdsvis til `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` og `InvalidInput`.

`assert_size!` låser byte-størrelse på kompiletids: `assert_size!(T, 64)` krever nøyaktig 64, `assert_size!(T <= 24)` forbyr kun å overstige 24.

`assert_align!` låser justering på kompiletids: `assert_align!(T, 64)` krever justering på akkurat 64 byte.
