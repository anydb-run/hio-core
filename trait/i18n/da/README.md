[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Et rent kontraktlag for hio-runtime, der dækker overdragelse af buffere, scatter/gather, batchbehandling af datagrammer, hardwaretopologi, vækning på tværs af kerner samt interfaces til platforme, protokoller og fildrivere.

Bufferen skal stadig holdes, mens færdiggørelsesbaserede systemkald er undervejs. `IoBuf` opdeler derfor bufferen i et ejer-token samt den adresse og længde, kernen har brug for, og tokenet gendanner bufferen, når kaldet returnerer.

Tokens med samme layout overskriver direkte den oprindelige heapbuffer, og opdeling og gendannelse medfører ingen ekstra allokeringer. Hvis tokenlayoutet er anderledes, bruges i stedet en separat tokentabel, og de opdelte elementer gendannes under unwinding.

## Vigtigste egenskaber

- Ingen eksterne afhængigheder: Kun standardbiblioteket anvendes, og fejl og diagnostik er skrevet i hånden, så de øvre lag kan videresende dem transparent.
- Ingen ekstra allokeringer for en enkelt buffer: Opdeling af `Vec<u8>`、`Box<[u8]>`、`Box<[u8; N]>`、`String` og brugerdefinerede rammer med fast længde overdrager kun ejerskabet.
- Containere overskrives på stedet: `Vec<B>` og `Box<[B]>` overskriver direkte den oprindelige heapbuffer, når token og element har samme layout; kun ved forskellige layouts allokeres en separat tokentabel. Hvis en panik udløser unwinding midt i opdelingen, gendannes de allerede oprettede tokens, uden at elementer lækkes.
- Ingen platformsgrene: Der forekommer ingen platformsafhængig betinget kompilering; detektion, kernefastlåsning og vækning implementeres af de enkelte systemers backends.
- Én eksportvej: Alle offentlige typer importeres direkte fra crate-roden, for eksempel `hio_trait::UdpBatch`.
- Layoutkontroller på kompileringstidspunktet: `assert_size!` og `assert_align!` fastlægger størrelsen i byte og justeringen af kritiske strukturer.

## Brug og interfaces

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

Se [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs) for en komplet demonstration.

## Interfaces

Traits til buffere, scatter/gather og batchbehandling er alle `unsafe`: Implementøren skal garantere, at adresserne er stabile, mens lånet varer, og at tokenet har det fulde ejerskab af allokeringen.

### Overdragelse af buffere

`IoBuf` er en skrivebeskyttet buffer.

- `as_init`: Det initialiserede præfiks.
- `buf_ptr` / `buf_len` / `is_empty`: Præfiksets adresse og længde samt kontrol af, om det er tomt.
- `into_raw`: Opdeler bufferen i ejer-token, adresse og længde.
- `from_raw`: Gendanner bufferen fra et token og accepterer tokens fra både læse- og skrivevejenes opdeling.

`IoBufMut` er en skrivbar buffer, der arver fra `IoBuf` og `SetLen`.

- `as_uninit`: En uinitialiseret visning af hele kapaciteten.
- `buf_mut_ptr` / `buf_cap`: Den skrivbare adresse og den samlede kapacitet.
- `into_raw_mut`: Opdeler bufferen i token, skrivbar adresse og hele kapaciteten.

`SetLen` justerer den synlige, initialiserede længde.

- `set_len`: Den nye længde må ikke overstige kapaciteten, og bytene under den skal være initialiserede. En buffer uden resterende kapacitet forbliver synlig i sin helhed.

`IoBuf` implementeres for `Vec<u8>`、`Box<[u8]>`、`Box<[u8; N]>`、`String`、`&'static [u8]` og `&'static str`; `IoBufMut` og `SetLen` implementeres kun for de første tre.

### Scatter/gather

`IoSliceRaw` og `IoSliceMutRaw` er `#[repr(C)]`-poster svarende til `iovec`, og hver indeholder konstanten `EMPTY` for en tom post. `WSABUF` har et andet layout og skal konverteres felt for felt.

`IoVecBuf` er en vektor af skrivebeskyttede buffere.

- `vec_len` / `total_len`: Antallet af elementer og summen af de initialiserede længder.
- `into_raw_vec`: Skriver `min(vec_len, dst_li.len())` poster og returnerer antallet af skrevne poster.
- `from_raw`: Gendanner containeren fra tokens.

`IoVecBufMut` er en vektor af skrivbare buffere.

- `vec_len` / `total_cap`: Antallet af elementer og summen af kapaciteterne.
- `into_raw_mut_vec`: Skriver `min(vec_len, dst_li.len())` skrivbare poster.
- `from_raw`: Gendanner containeren fra tokens.
- `set_vec_len`: Fordeler den samlede længde i rækkefølge og sætter efterfølgende elementer til nul.

`[B; N]` placerer tokens på stakken. `Vec<B>` og `Box<[B]>` overskriver på stedet, når token og element har samme layout; kun ved forskellige layouts oprettes en separat tokentabel.

### Batchbehandling af datagrammer

`UdpBatch` er en batch datagrammer, der sendes med ét kald.

- `batch_len` / `batch_cap`: Det aktuelle antal datagrammer og det maksimale antal pladser.
- `into_raw_batch`: Skriver både nyttelastposter og destinationsadresser. Antallet af skrevne poster er minimum af `batch_len`, nyttelasttabellen og adressetabellen.
- `from_raw_batch`: Gendanner batchen fra tokens.

`UdpBatchMut` er en batch datagrammer, der modtages med ét kald.

- `batch_len` / `batch_cap`: Antallet af pladser og det maksimale antal pladser.
- `into_raw_mut_batch`: Skriver skrivbare nyttelastposter.
- `from_raw_mut_batch`: Gendanner batchen fra tokens.
- `set_batch_len`: Anvender metadata i rækkefølge og nulstiller slutpladser, der ikke er rapporteret, uden at ændre `batch_len`.

`UdpPktMeta` indeholder færdiggørelsesmetadata for ét datagram.

- `addr`: Kildeadressen ved modtagelse eller destinationsadressen ved afsendelse.
- `len`: Nyttelastens længde.
- `gso_seg`: Den segmentstørrelse i byte, som modtageoffload rapporterer, ikke antallet af segmenter.
- `ecn`: Datagrammets bit for eksplicit overbelastningsmeddelelse.

### Hardwaretopologi og kernefastlåsning

`Topology` beskriver de logiske kerner, som processen kan bruge, og vælger mål for kernefastlåsning efter en placeringstrategi.

- `probe`: Registrerer den lokale maskines topologi.
- `allowed_cpu_li`: Den delmængde af kerner, som processen må køre på, med containerens `cpuset`- og `taskset`-begrænsninger afspejlet.
- `select_core_li`: Vælger højst `cnt` kerner efter `Placement`. Returnerer en tom liste, hvis `cnt` er 0, eller den tilgængelige mængde er tom.
- `pin_current` / `pin_verify`: Fastlåser den aktuelle tråd til den angivne kerne og verificerer det ved at læse tilstanden tilbage.

`Placement` er som standard `PerfCoreFirst`: Først tages hovedtrådene på alle ydelseskerner, derefter hovedtrådene på effektivitetskerner og til sidst suppleres med hyperthreading-søskende på begge kernetyper. `Auto` fylder først de fysiske kerner ud, før søskendekernerne bruges, og skelner ikke mellem store og små kerner. `PinList` bevarer kalderens rækkefølge, kasserer numre uden for den tilladte mængde og beholder kun første forekomst af gentagne numre.

`CpuInfo` registrerer `id`、`kind`（`Perf` / `Eff`）、`numa` og `smt_group`. Tråde på samme fysiske kerne deler `smt_group`. `CoreId` og `NumaId` er de tilsvarende identifikationstyper.

### Vækning på tværs af kerner og destruktionsbilletter

Hver kerne har ene adgang til sin egen `!Send`-opgavetilstand, som andre kerner og eksterne tråde ikke kan frigive. `DropTicket` sender kun pointeren og dens frigivelsesfunktion tilbage til oprettelseskernen, hvis tråd udfører frigivelsen.

- `RemoteWake`: `wake` afbryder målkernens hændelsesløkke. `wake_from_core` videresender som standard til `wake`, men en backend kan specialisere den til at bruge en direkte vej.
- `DropReturn::send_ticket`: Producenten sender billetten tilbage til målkernen. Ved fejl tages billetten tilbage, så forsøget kan gentages, eller frigivelsen kan udsættes, til ejerkernen kan nås.
- `WakeSink`: Billetkøen på målkernens side. `drop_return` henter producentens handle, `drain_ticket_li` udfører billetterne én ad gangen og returnerer antallet, og `has_pending` lader hovedløk
- `DropTicket`: Den usikre `new` indkapsler en pointer og en frigivelsesfunktion, og `exec_on_owner` udfører den på ejerkernen. Den er hverken `Copy` eller `Drop`; samme billet kan ikke udføres to gange. At kassere den er en eksplicit lækage, ikke en stille frigivelse på den forkerte tråd.

### Platform og fælles netværksfunktioner

`Platform` vælger én backend og knytter `Topo`, `Wake` og `Driver` til den.

- `probe_topo`: Registrerer hardwaretopologien.
- `new_driver`: Opretter en hændelsesløkkedriver og en vækkehandle ud fra `DriverCfg`. Driveren returneres som en `Rc` og bliver på den tråd, der oprettede den.

`IoDriver` drives af en tråd på én kerne.

- `flush_submit`: Submitter operationer i kø og returnerer antallet, der er overgivet til kernen. `submit_all` bestemmer, hvor mange der submitteres i hver runde.
- `submit_wait`: Submitter først og venter derefter på færdiggørelse. `None` venter, til der sker en færdiggørelse, en vækning eller et signal, mens `Some` begrænser ventetiden.
- `reclaim_idle`: En hook til geninding under inaktivitet, som køres cirka én gang i sekundet og som standard har en tom implementering.
- `local_wake`: Henter løkkens vækkehandle.

`DriverCfg` beskriver ringkapaciteter og er fælles på tværs af backends.

- Som standard er `sq_cap` 256, `cq_mult` 2, `fixed_fd_cap` 0 og `submit_all` `true`.
- `cq_mult` er færdiggørelseskøens størrelse i forhold til submissionskøen. En værdi over 1 kan absorbere færdiggørelser, der ankommer, mens løkken er travlt optaget.
- Når `fixed_fd_cap` er 0, deaktiveres fast registrering af deskriptorer, og backenden falder tilbage på at submitte deskriptoren for hver operation.
- Når `submit_all` er sand, submitteres alle operationer i kø i hver runde; ellers submitteres de i batches.

`NetDriver` bygger på `IoDriver` og fastlægger kun handles og bufferpools.

- Associerede typer: `UnboundSock`, som kan flyttes på tværs af tråde, `Sock` og `BufPool`, som driveren ejer, samt `ManagedBuf`, som hentes fra poolen.
- `sock_open` / `sock_adopt`: Den første åbner og konfigurerer en uregistreret handle på driverens tråd, og den returnerede `UnboundSock` kan flyttes på tværs af tråde. Den sidste overtager handlen på målkernens tråd, og hver handle overtages kun én gang.
- `sock_from_std_tcp` / `sock_from_std_udp`: Overtager allerede forbundne eller bundne handles fra standardbiblioteket uden at genåbne deskriptoren.
- `buf_pool_new`: Opretter en bufferpool med `buf_cap` buffere på hver `buf_len` byte.
- `sock_close`: Lukker handlen og færdiggøres, efter at kernen har frigivet deskriptoren.
- `sock_drop`: Synchron dekonstruktionskontrakt, kaster standardmæssigt håndtaget væk. Overliggende dekonstruktion frigør det i kaldestråden med nul allokering via denne, køer ikke opgaver, og kræver heller ikke at eventloopet kører; bagenden kan overskrive for at straks returnere registreringslisten eller klarpladserne.

`Domain` er `V4` / `V6`, og `from_addr` udleder familien fra adressen. `SockType` er `Stream` / `Dgram`. `SockCfg` beskriver valgmulighederne ved åbning: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` og `v6_only`. Som standard er alle slået fra eller sat til `None`, så systemet bestemmer.

### Ortogonale protokoller og fildrivere

`TcpDriver` bygger på `NetDriver` og tilbyder bytestreamoperationer.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: Returnerer en uregistreret handle og modpartens adresse. Handlen overtages senere af `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: Den sidste kan medtage den første nyttelast i handshaket. Backends, der ikke kan det, sender den, efter at forbindelsen er oprettet.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: Den sidste henter en `ManagedBuf` direkte fra poolen og returnerer ikke længere et byteantal.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: Hvis zero-copy ikke er tilgængelig, falder den tilbage på almindelig afsendelse. Den returnerer antallet af byte overgivet til kernen og garanterer ikke, at der ikke er kopieret.
- `tcp_shutdown`: Lukker halvt eller helt alt efter `Shutdown`.

`AsDriverSock<D>` eksponerer driveren og handlen fra en socket-wrapper: `driver` returnerer `&Rc<D>`, og `driver_sock` returnerer `&D::Sock`.

`KtlsKey` indeholder nøglemateriale til TLS-offload i kernen: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` og `seq`. `key_slice` / `iv_slice` returnerer kun de gyldige byte, `Debug` skjuler nøglerne, og destruktoren nulstiller dem med volatile-skrivninger. `KtlsVersion` er `Tls12` / `Tls13`, og `KtlsCipher` er `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` tilbyder valgfri offload: Som standard returnerer `ktls_raw_fd` `None`, og `install_ktls` returnerer, at funktionen ikke understøttes. `&T` og `&mut T` videresender automatisk.

`UdpDriver` tilbyder både en asynkron og en ikke-blokerende vej.

- `udp_bind` / `udp_connect` / `udp_local_addr`; efter tilslutning kan de billigere datagramkald for forbundne sockets bruges.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: En backend kan acceptere kaldet og derefter ignorere det. `gso_max_seg` er antallet af nyttelastbyte pr. segment, og 1 betyder, at funktionen ikke er tilgængelig.
- `udp_recv_from` / `udp_send_to`: Ét datagram.
- `udp_recv_batch` / `udp_send_batch`: Returnerer antallet af datagrammer, ikke antallet af byte.
- `udp_send_gso`: Opdeler nyttelasten i sammenhængende segmenter efter `seg_size` og returnerer det samlede antal nyttelastbyte, ikke antallet af segmenter.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: Forsøger kun én gang, og kun `WouldBlock` eller `EAGAIN` giver `None`.

`UdsDriver` samler lokale streams via stier.

- `uds_bind`: Opretter og binder en lyttende handle, som driveren ejer direkte.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Atomar send og modtag af native håndteringslister sammen med beskeder.

`WatchDriver` og `MountWatchDriver` integrerer systemovervågning og volumenmount-ændringer i samme begivenhedssløjfe.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` og `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` og `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` og `TtyDriver` leverer tværsplatforms procesoprettelse og terminalmodekontrakter, hvor `ProcSignal` omfatter `Interrupt`, `Terminate`, `Kill`, `Suspend` og `Resume`.

`FsDriver` bygger på `IoDriver` og tilbyder fil- og mappeoperationer.

- `direct_supported`: Som standard `false`; kun når den er sand, bør kalderen forsøge at bruge `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: Forbruger handlen, og enhver brug efter lukning er en kompileringsfejl.
- `file_drop`: Synchron dekonstruktionskontrakt, kaster standardmæssigt håndtaget væk. Når `File` destrueres, frigøres det i kaldestråden med nul allokering via denne, hvilket sammen med `file_close` danner et dobbeltspor; bagenden kan overskrive for at synkront returnere deskriptorer og låsestatus.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` beskriver åbningsvalgmulighederne: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` og `mode`. Som standard anmodes der ikke om nogen tilladelser, og `mode` er `0o666`. Hvis backenden ikke kan opfylde `direct`, mislykkes åbningen uden stille buffering; `no_cache` må ignoreres.

`SyncMode` er `Data`, `Barrier` og `Full`, hvor den sidste er stærkest. Hvis enheden er svagere, udføres den stærkeste tilgængelige synkronisering, og der rapporteres succes. `Advise` er `DontNeed`, `Sequential` og `Random`.

`FileStat` indeholder `size`, `is_file`, `is_dir` og `mtime_ns`. Ændringstidspunktet angives i nanosekunder med fortegn og kan ligge før epoken. `DirEntry` indeholder `name`, `is_file` og `is_dir`, og `name_str` returnerer `None`, hvis navnet ikke er UTF-8.

`AsDriverFile<D>` eksponerer `driver` og `driver_file`. `SendFileDriver` kræver både `TcpDriver` og `FsDriver`, og `send_file_raw` sender et filinterval til en stream-handle og returnerer antallet af overførte byte.

### Stream-traits og planlægningshooks

Stream-traits lejer kun ejerskab. De returnerede futures har ingen `Send`-begrænsning, og `use<..>` fanger lån præcist, så wrapper-typer kan holde `&mut` hen over `.await`.

`AsyncReadRent` læser sekventielt ind i sine egne buffere.

- `read`: Ved succes ligger `Ok(n)` inden for `0..=buf_cap()`, og bufferen har disse `n` byte som sit initialiserede præfiks. `Ok(0)` betyder, at inputtet er slut, eller at der ikke blev stillet kapacitet til rådighed.
- `read_vec`: Skriver sekventielt på tværs af elementer, svarende til én `read` på den sammensatte buffer.
- `&mut T` videresender automatisk.

`AsyncWriteRent` skriver sekventielt fra sine egne buffere.

- `write`: Ét kald medfører højst én submission, og et kort tællerresultat er normalt. `Ok(0)` betyder, at bufferen er tom, eller at modtageren ikke længere accepterer data.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` videresender automatisk.

`AsyncReadAtRent` læser ved en offset med `&self` uden at fremrykke filmarkøren. Både `&T` og `&mut T` videresender.

`AsyncWriteAtRent` skriver ved en offset med `&mut self` og har eksklusiv adgang for at undgå sammenfletning af skrivninger. `&mut T` videresender.

`AsyncReadManaged` udlåner skrivebeskyttede vinduer og undgår kopiering byte for byte.

- `fill_buf`: Returnerer et vindue, der kan læses med det samme. Et tomt vindue betyder, at inputtet er slut, og streamen må ikke flyttes, mens lånet varer.
- `consume`: Fjerner `amt` byte fra begyndelsen af det forrige vindue. Antallet må ikke overstige vinduets længde, men en implementering må afkorte det eller panikke.
- `&mut T` videresender automatisk.

`LocalSpawn` sætter en boxet opgave i kø på dens kerne. Opgaven er ikke `Send` og kan fange enkelttrådet tilstand som `Rc` og `RefCell`. `&T` og `Rc<T>` videresender.

`Clock` læser monotoniske nanosekunder fra dens kerne. Nulpunktet er vilkårligt, og aflæsninger må kun sammenlignes med aflæsninger fra samme ur. `&T` og `Rc<T>` videresender.

`ReclaimHook` abonnerer på løkkens lavfrekvente geninding under inaktivitet. `on_reclaim` modtager `now_ns`, og hooken bestemmer, hvor meget tilstand der skal frigives. Metoden tager `&self`, så den kan registreres direkte som `Rc<dyn ReclaimHook>`. `&T` og `Rc<T>` videresender.

### Fejl og resultater

`BufResult<T, B>` er `(io::Result<T>, B)`. Bufferen returneres også ved fejl, og resultatet kan destruktureres direkte med `let (res, buf)`.

`TraitError` dækker `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` og `InvalidArg` og kan konverteres til `io::Error`: `Io` videregives uændret, mens de øvrige varianter afbildes til henholdsvis `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` og `InvalidInput`.

`assert_size!` fastlægger størrelsen i byte på kompileringstidspunktet: `assert_size!(T, 64)` kræver præcis 64, mens `assert_size!(T <= 24)` kun forbyder størrelser over 24.

`assert_align!` fastlægger justeringen på kompileringstidspunktet: `assert_align!(T, 64)` kræver en justering på præcis 64 byte.
