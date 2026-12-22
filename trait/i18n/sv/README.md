[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Den rena kontraktslagret för hio-runtime, omfattande buffertillförsel, scatter-gather, databatchning, hårdvarutopologi, väckning mellan kärnor samt plattform-, protokoll- och fildrivargränssnitt.

Fulltäckande systemanrop kräver att buffern hålls kvar under anropet, därför `IoBuf` delar upp buffern i en ägarjätte plus den adress och längd som kärnan kräver; efter retur återställs buffern via jättet.

Jätte med samma layout skriver om den ursprungliga heap-buffern direkt; nedbrytning och återställning ger inga extra allokeringar; vid skiljande jattelayout används en separat jättabell, och vid expandering återställs de redan nedbrutna elementen.

## Centrala egenskaper

- Noll externa beroenden: endast standardbibliotek, fel och diagnostik skrivs för hand, för transparent vidarebefordran till överliggande lager.
- Enstaka buffertilldelning ger noll extra allokeringar: nedbrytning av `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` och anpassade fixbreddsrammar överför bara ägarskap.
- Inomplattsförändring av containrar: `Vec<B>` och `Box<[B]>` skriver om den ursprungliga heap-buffern direkt när jätte och element delar layout; vid skiljande layout allokeras en separat jättabell; panikexpansion under nedbrytning återställer redan genererade jättar och läcker inga element.
- Noll plattformsgrener: inga villkorsbaserade plattformscompilationer förekommer; detektering, kärnbinding och väckning implementeras av respektive systembackend.
- Enstaka exportväg: alla publika typer importeras direkt från crate-roten, t.ex. `hio_trait::UdpBatch`.
- Kompileringstidslayoutassertioner: `assert_size!` och `assert_align!` används för att fixa byteformat och alignment för viktiga strukturer.

## Användning och gränssnitt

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

Komplett demo: [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Gränssnitt

Buffert-, scatter-gather- och batchegenskaper är alla `unsafe`: implementerare måste garantera att adresser är stabila under lånperioden och att jättet fullt innehåller allokeringsägarskapet.

### Buffertillförsel

`IoBuf` skrivskyddad buffert.

- `as_init`: initierat prefix.
- `buf_ptr` / `buf_len` / `is_empty`: adress, längd och tomlägeskontroll för prefixet.
- `into_raw`: nedbryts i ägarjätte, adress och längd.
- `from_raw`: återställer buffern från jätte, accepterar jättar från både läs- och skriv-nedbrytningsvägar.

`IoBufMut` skrivbar buffert, ärver `IoBuf` och `SetLen`.

- `as_uninit`: oinitierad vy över hela kapaciteten.
- `buf_mut_ptr` / `buf_cap`: skrivbar adress och total kapacitet.
- `into_raw_mut`: nedbryts i jätte, skrivbar adress och hel kapacitet.

`SetLen` justerar det synliga initierade längdet.

- `set_len`: ny längd får inte överstiga kapaciteten; tillhörande byte måste vara initierade; buffert utan återstående kapacitet behåller sin fullt synliga längd.

`IoBuf` implementeras för `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` och `&'static str`; `IoBufMut` och `SetLen` implementeras enbart för de tre första.

### Scatter-gather

`IoSliceRaw` och `IoSliceMutRaw` är `#[repr(C)]`-poster som motsvarar `iovec`, var och en med en tom-postkonstant `EMPTY`; `WSABUF` har annan layout och kräver fältvis konvertering.

`IoVecBuf` skrivskyddad buffervektor.

- `vec_len` / `total_len`: antalet element och summan av initierade längder.
- `into_raw_vec`: skriver `min(vec_len, dst_li.len())` poster, returnerar antalet skrivna.
- `from_raw`: återställer containern från jätte.

`IoVecBufMut` skrivbar buffervektor.

- `vec_len` / `total_cap`: antalet element och summa kapacitet.
- `into_raw_mut_vec`: skriver `min(vec_len, dst_li.len())` skrivbara poster.
- `from_raw`: återställer containern från jätte.
- `set_vec_len`: fördelar total längd i ordning, sätter följande element till noll.

`[B; N]` placerar jättet på stacken; `Vec<B>` och `Box<[B]>` skriver om in situ när jätte och element delar layout, vid skiljande layout skapas en separat jättabell.

### Databatchning

`UdpBatch` en batch av datapaket som skickas i ett anrop.

- `batch_len` / `batch_cap`: aktuellt antal datapaket och maximalt antal slotar.
- `into_raw_batch`: skriver samtidigt lastposter och destinationsadresser, antalet skrivna är min(`batch_len`, lasttabell, adresstabell).
- `from_raw_batch`: återställer batchen från jätte.

`UdpBatchMut` en batch av datapaket som tas emot i ett anrop.

- `batch_len` / `batch_cap`: antal slotar och maximalt antal slotar.
- `into_raw_mut_batch`: skriver skrivbara lastposter.
- `from_raw_mut_batch`: återställer batchen från jätte.
- `set_batch_len`: tillämpar metadata i ordning, sätter ej rapporterade ändslotar till noll, ändrar inte `batch_len`.

`UdpPktMeta` slutförande-metadata för ett enskilt datapaket.

- `addr`: källadress vid mottagning eller destinationsadress vid sändning.
- `len`: lastlängd.
- `gso_seg`: segmentbytesstorlek rapporterad av mottagarsidans avlastning, inte segmentantal.
- `ecn`: explicit congestion notification-bit i datapaketet.

### Hårdvarutopologi och kärnbinding

`Topology` beskriver de logiska kärnor tillgängliga för processen och väljer kärnbundningmål enligt placeringsstrategi.

- `probe`: detekterar maskinens topologi.
- `allowed_cpu_li`: delmängd av kärnor där processen kan köras, speglar behållningsgränser för `cpuset` och `taskset`.
- `select_core_li`: väljer högst `cnt` kärnor enligt `Placement`; returnerar tom lista om `cnt` är 0 eller tillgänglig samling är tom.
- `pin_current` / `pin_verify`: binder nuvarande tråd till angiven kärna och verifierar via lästest.

`Placement` standard `PerfCoreFirst`: tar först huvudtrådarna i alla prestandakärnor, sedan huvudtrådarna i energieffektivkärnor, slutligen kompletterar med SMT-syskondiarna i båda typerna; `Auto` fyller först fysiska kärnor och använder sedan syskondiarna, utan skiljande mellan stora/lilla kärnor; `PinList` bevarar anroparens ordning, kastar numrer utanför tillgänglig samling, dubbletter behåller bara första förekomsten.

`CpuInfo` registrerar `id`, `kind` (`Perf` / `Eff`), `numa` och `smt_group`; trådar i samma fysiska kärna delar `smt_group`. `CoreId` och `NumaId` är de motsvarande identifieringstyperna.

### Väckning mellan kärnor och släppkvittenser

Varje kärna exklusive äger sin `!Send` uppgiftstillstånd; andra kärnor och externa trådar kan inte släppa det. `DropTicket` skickar bara pekaren och dess släppfunktion tillbaka till skaparkärnan, där kärntråden utför det.

- `RemoteWake`: `wake` avbryter målkärnans eventloop; `wake_from_core` vidarebefordrar standard till `wake`, backen kan specialisera till direktväg.
- `DropReturn::send_ticket`: producenten skickar kvittot tillbaka till målkärnan; vid misslyckande tas kvittot åter, kan försökas igen eller sparas för släpp när ägarkärnan är nåbar.
- `WakeSink`: kvittokö på målkärnasida, `drop_return` hämtar producent­hanterare, `drain_ticket_li` utför kvitton ett i taget och returnerar antalet, `has_pending` för huvudloopen att avgöra om töjning krävs; closuren måste antingen utföra eller hålla kvar kvittot, att släppa det läcker den allokering det skyddar.
- `DropTicket`: osäker `new` som kapslar pekare och släppfunktion, `exec_on_owner` utför på ägarkärna; varken `Copy` eller `Drop`, samma kvitto kan inte utföras två gånger, att släppa är en explicit läck, inte ett tyst släpp i fel tråd.

### Plattform och gemensamt nätverk

`Platform` fixar en backend, kopplar `Topo`, `Wake` och `Driver`.

- `probe_topo`: detekterar hårdvarutopologin.
- `new_driver`: skapar eventloop­drivare och väcknings­hanterare enligt `DriverCfg`, drivaren returneras som `Rc` och stannar i skapandetråden.

`IoDriver` drivs av en kärntråd.

- `flush_submit`: skickar köade operationer, returnerar antalet som överlämnats till kärnan; hur många per rond avgörs av `submit_all`.
- `submit_wait`: skickar först och väntar sedan på slutförande, `None` väntar tills slutfört, väckt eller signal, `Some` sätter en väntetid.
- `reclaim_idle`: idle­återvinnings­hook, ungefär en gång per sekund, standard tomt.
- `local_wake`: hämtar loopens väcknings­hanterare.

`DriverCfg` beskriver ringkapacitet, backend­oberoende.

- Standard `sq_cap` är 256, `cq_mult` är 2, `fixed_fd_cap` är 0, `submit_all` är `true`.
- `cq_mult` är kompletteringskön i förhållande till inskickningen, större än 1 absorberar kompletteringar som anländer medan loopet är upptaget.
- När `fixed_fd_cap` är 0 stängs fast descriptor­registrering, backen återgår till per­operation descriptor­inskick.
- När `submit_all` är sann skickas alla köade operationer per rond, annars i partier.

`NetDriver` lägger på `IoDriver` bara hanterare och buffertank­avtal.

- Relaterade typer: `UnboundSock` som kan flyttas mellan trådar, drivarens `Sock` och `BufPool`, respektive `ManagedBuf` hämtad ur tanken.
- `sock_open` / `sock_adopt`: den förstnämnda öppnar och konfigurerar en ej registrerad hanterare i drivarens tråd, returnerade `UnboundSock` kan flyttas mellan trådar; den sistnämnda tar över i målkärntråden, varje hanterare tas över en gång.
- `sock_from_std_tcp` / `sock_from_std_udp`: tar över anslutna eller bundna standard­bibliotekshanterare utan att återöppna deskriptor.
- `buf_pool_new`: skapar en buffertank med `buf_cap` buffar à `buf_len` byte.
- `sock_close`: stänger hanteraren, slutför först när kärnan har släppt deskriptorn.
- `sock_drop`: kontrakt för synkron destruktion, där handtaget som standard kasseras direkt. Vid destruktion i överliggande lager används det för frigöring i den anropande tråden utan några minnesallokeringar, utan att köa uppgifter och utan att kräva att händelseloopen körs; serverdelen kan åsidosätta beteendet för att omedelbart återlämna registreringsposter eller beredskapsplatser.

`Domain` är `V4` / `V6`, `from_addr` bestämmer familj ur adressen. `SockType` är `Stream` / `Dgram`. `SockCfg` beskriver öppnings­alternativ: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` och `v6_only`; standard alla avstängda eller `None`, avgöras av systemet.

### Ortogonala protokoll och fildrivare

`TcpDriver` lägger på `NetDriver` byte­ström­operationer.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: returnerar ej registrerad hanterare och motpartens adress, hanteraren tas senare över via `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: den sistnämnda kan inkludera första lastsegmentet i handskakket; backar som ej kan bära det sänder det efter anslutningen.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: den sistnämnda hämtar en `ManagedBuf` direkt ur tanken, returnerar ej byteantal.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: faller tillbaka till vanlig sändning när zero­copy ej är tillgänglig, returnerar byteantal som överlämnats till kärnan, garanterar ej icke­kopiering.
- `tcp_shutdown`: stänger delvis eller helt enligt `Shutdown`.

`AsDriverSock<D>` exponerar drivare och hanterare ur socket­kapslingen: `driver` returnerar `&Rc<D>`, `driver_sock` returnerar `&D::Sock`.

`KtlsKey` lagrar kärnans TLS­avlastningens nyckelmateriel: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` och `seq`; `key_slice` / `iv_slice` returnerar endast gällande byte; `Debug` döljer nyckeln; destruktion nollställer via volatile­skrivning. `KtlsVersion` är `Tls12` / `Tls13`, `KtlsCipher` är `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` tillhandahåller valfri avlastning: standard `ktls_raw_fd` returnerar `None`, `install_ktls` returnerar icke­stöd, `&T` och `&mut T` vidarebefordras automatiskt.

`UdpDriver` tillhandahåller både asynkron och icke­blockerande väg.

- `udp_bind` / `udp_connect` / `udp_local_addr`; efter anslutning kan de billigare anslutna data­anrop användas.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backen får acceptera men ignorera; `gso_max_seg` är bytes per segment, 1 betyder otillgänglig.
- `udp_recv_from` / `udp_send_to`: enskilt datapaket.
- `udp_recv_batch` / `udp_send_batch`: returnerar datapaket­antal, ej byteantal.
- `udp_send_gso`: delar upp i sekventiella segment à `seg_size`, returnerar totala lastbyte, ej segmentantal.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: försöcker en gång, returnerar `None` enbart vid `WouldBlock` eller `EAGAIN`.

`UdsDriver` unificerar lokala strömar via sökvägar.

- `uds_bind`: skapar och binder lyssnandohanterare, hållen direkt av drivaren.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Skickar och mottar atomart listor över inhemska handtag tillsammans med meddelanden.

`WatchDriver` och `MountWatchDriver` integrerar systemövervakning och volymmonteringsändringar i samma händelselöop.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` och `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` och `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` och `TtyDriver` tillhandahåller ett plattformsoberoende kontrakt för processuppstart och terminalläge, där `ProcSignal` omfattar `Interrupt`, `Terminate`, `Kill`, `Suspend` och `Resume`.

`FsDriver` lägger på `IoDriver` fil- och katalog­operationer.

- `direct_supported`: standard `false`; när sann försöker anroparen `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: konsumerar hanteraren, användning efter stängning är ett kompilations­fel.
- `file_drop`: kontrakt för synkron destruktion, där handtaget som standard kasseras direkt. När `File` destrueras används det för frigöring i den anropande tråden utan några minnesallokeringar och utgör tillsammans med `file_close` ett tvåspårigt upplägg; serverdelen kan åsidosätta beteendet för att synkront återlämna deskriptorn och låstillståndet.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` beskriver öppnings­alternativ: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` och `mode`; standard begärs inga behörigheter, `mode` standard `0o666`. Om backen ej kan uppfylla `direct` misslyckas öppnandet, ingen tyst buffring; `no_cache` kan ignoreras.

`SyncMode` är `Data`, `Barrier` och `Full`, sistnämnd starkast; vid svagare enhet utförs den starkaste tillgängliga flush och rapporteras som lyckad. `Advise` är `DontNeed`, `Sequential` och `Random`.

`FileStat` innehåller `size`, `is_file`, `is_dir` och `mtime_ns`; ändringstid i signerade nanosekunder, kan ligga före epochen. `DirEntry` innehåller `name`, `is_file` och `is_dir`; `name_str` returnerar `None` om namnet ej är UTF-8.

`AsDriverFile<D>` exponerar `driver` och `driver_file`. `SendFileDriver` kräver både `TcpDriver` och `FsDriver`, `send_file_raw` skickar ett fil­intervall till en ström­hanterare, returnerar överförda byte.

### Ström­egenskaper och schemaläggning­hakar

Ström­egenskaper lånar bara ägarskap, returnerade future har ingen `Send`­begränsning, `use<..>` fångar lån exakt, så kapslings­typer kan hålla `&mut` över `.await`.

`AsyncReadRent` läser sekventiellt i egen buffert.

- `read`: vid framgång `Ok(n)` ligger i `0..=buf_cap()`, buffern har dessa `n` byte som initierat prefix; `Ok(0)` betyder slut på inmatning eller ingen kapacitet.
- `read_vec`: skriver sekventiellt över element, ekvivalent med en `read` på den sammankopplade buffern.
- `&mut T` vidarebefordras automatiskt.

`AsyncWriteRent` skriver sekventiellt ur egen buffert.

- `write`: ett anrop ger högst en inskickning, korträkning normal; `Ok(0)` betyder tom buffert eller att mottagaren inte längre accepterar.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` vidarebefordras automatiskt.

`AsyncReadAtRent` läser vid offset med `&self`, flyttar ej fil­pekare; både `&T` och `&mut T` vidarebefordras.

`AsyncWriteAtRent` skriver vid offset med `&mut self`, exklusiv för att undvika flätning; `&mut T` vidarebefordras.

`AsyncReadManaged` lånar ut en skriv­skyddad vy, undviker byte­vis kopiering.

- `fill_buf`: returnerar omedelbart läsbar vy, tom vy betyder slut på inmatning, strömen frös under lånet.
- `consume`: pensionerar `amt` byte från föregående vys start; får ej överstiga vylängden, implementation kan avskära eller panikera.
- `&mut T` vidarebefordras automatiskt.

`LocalSpawn` köar en inpackad uppgift i ägarkärnan, uppgiften saknar `Send`, kan fånga enkeltrådstillstånd som `Rc` och `RefCell`; `&T` och `Rc<T>` vidarebefordras.

`Clock` läser monotona nanosekunder från ägarkärnan, origo valfri, kan bara jämföras mot läsningar från samma klocka; `&T` och `Rc<T>` vidarebefordras.

`ReclaimHook` prenumererar på loopens lågfrekvens­idle­återvinning, `on_reclaim` tar emot `now_ns` och hooken bestämmer hur mycket tillstånd som släpps; metoden tar `&self`, kan registreras direkt som `Rc<dyn ReclaimHook>`; `&T` och `Rc<T>` vidarebefordras.

### Fel och resultat

`BufResult<T, B>` är `(io::Result<T>, B)`, returnerar buffern även vid misslyckande, kan direkt dekonstrueras med `let (res, buf)`.

`TraitError` täcker `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` och `InvalidArg`, kan konverteras till `io::Error`: `Io` passerar genom oförändrat, övriga varianter mappas till `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` och `InvalidInput` respektive.

`assert_size!` fixar byteformat vid kompilering: `assert_size!(T, 64)` exakt 64, `assert_size!(T <= 24)` förbjuder endast över 24.

`assert_align!` fixar alignment vid kompilering: `assert_align!(T, 64)` kräver alignment exakt 64 byte.
