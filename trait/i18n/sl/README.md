[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Čista pogodbeni sloj za hio runtime, ki pokriva prenos baferov, razočlanjeno zbiranje, obdelavo skupin podatkov, topologijo strojvja, prekledno jedrsko budjenje ter vmesnike platform, protokолов in datotečnih gonilnikov.

Dokončani sistemski klici morajo med potovanjem še vedno imeti bafer, zato `IoBuf` razcepi bafer v žeton lastnika in naslov ter dolžino, ki jih zahteva jedro; po vrnitvi klica se bafer iz žetona ponovno sestavi.

Žetoni z enako razporeditvijo neposredno prepisujejo izvirni kopninski bafer; razcep in sestava ne ustvarita dodatnih dodelitev. Pri različni razporeditvi žetonov se uporabi ločena tabela žetonov, ob razvpolšanju pa se povrnejo že razcepljeni elementi.

## Ključne lastnosti

- Niti ene zunanje odvisnosti: samo standardna knjižnica, napake in diagnostika so ročno napisane za prozoren prenos v nadrejenih slojih.
- En sam bafer: nič dodatnih dodelitev; razcep `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` in po meri določenih fiksne dolžine okvirov prenes samo lastništvo.
- Prenapis kontejnerja na mestu: `Vec<B>` in `Box<[B]>` pri enaki razporeditvi žetona in elementa neposredno prepisujeta izvirni kopninski bafer; ločeno se dodeli tabela žetonov le pri različni razporeditvi. Panika med razcepom povrne že ustvarjene žetone, elementi se ne izgubijo.
- Niti ene platformne veje: ni pogojnega preizklopa po platformi; zaznavanje, vezanje na jedro in budjenje implementira vsak sistemski backend.
- Enotna pot izvoza: vse javne tipe je mogoče neposredno uvoziti s korena crate, npr. `hio_trait::UdpBatch`.
- Preverjanje razporeditve ob prevajanju: `assert_size!` in `assert_align!` za določitev bajtnega размера in poravnave ključnih struktur.

## Uporaba in vmesniki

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

Celoten prikaz glejte v [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Vmesniki

Lastnosti baferov, razočlanjenega zbiranja in skupinske obdelave so vse `unsafe`: izvajalec mora zagotoviti stabilnost naslova za življenjsko dobo posoja ter da žeton v celoti poseduje lastništvo dodelitve.

### Prenos baferov

`IoBuf` le za branje bafer.

- `as_init`: inicializiran predponni del.
- `buf_ptr` / `buf_len` / `is_empty`: naslov, dolžina in preverjanje praznosti predpone.
- `into_raw`: razcep v žeton lastnika, naslov in dolžino.
- `from_raw`: sestavi bafer iz žetona; sprejme žetone s poti razcepa za branje in za pisanje.

`IoBufMut` bafer za pisanje, deduje `IoBuf` in `SetLen`.

- `as_uninit`: neinicijaliziran pogled na celotno zmogljivost.
- `buf_mut_ptr` / `buf_cap`: zapišljiv naslov in skupna zmogljivost.
- `into_raw_mut`: razcep v žeton, zapišljiv naslov in celotno zmogljivost.

`SetLen` prilagodi vidno inicializirano dolžino.

- `set_len`: nova dolžina ne sme presegati zmogljivosti; bajti pod njo morajo biti inicializirani. Bafer brez preostale zmogljivosti ostane v celoti viden.

`IoBuf` je implementiran za `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` in `&'static str`; `IoBufMut` in `SetLen` le za prve tri.

### Razočlanjeno zbiranje

`IoSliceRaw` in `IoSliceMutRaw` sta vnosova `#[repr(C)]`, ustreznima `iovec`, vsak s konstanto praznega vnosa `EMPTY`; `WSABUF` ima drugačno razporeditev in zahteva pretvorbo polje za poljem.

`IoVecBuf` vektor baferov le za branje.

- `vec_len` / `total_len`: število elementov in vsota inicializiranih dolžin.
- `into_raw_vec`: zapiše `min(vec_len, dst_li.len())` vnosov in vrne pisano množino.
- `from_raw`: sestavi kontejner iz žetona.

`IoVecBufMut` vektor baferov za pisanje.

- `vec_len` / `total_cap`: število elementov in vsota zmogljivosti.
- `into_raw_mut_vec`: zapiše `min(vec_len, dst_li.len())` zapišljivih vnosov.
- `from_raw`: sestavi kontejner iz žetona.
- `set_vec_len`: razporedi skupno dolžino po vrsti, slednje elemente postavi na nič.

`[B; N]` žeton postavi na kolobok; `Vec<B>` in `Box<[B]>` pri enaki razporeditvi žetona in elementa prepisujeta na mestu, drugačna razporeditev ustvari ločeno tabelo žetonov.

### Obdelava skupin podatkov

`UdpBatch` skupina datagramov, poslanih v eni klici.

- `batch_len` / `batch_cap`: trenutno število datagramov in največje število predalov.
- `into_raw_batch`: sočasno zapiše nosilce in ciljne naslove; pisana množina je minimum `batch_len`, tabele nosilcev in tabele naslovov.
- `from_raw_batch`: sestavi skupino iz žetona.

`UdpBatchMut` skupina datagramov, prejetih v eni klici.

- `batch_len` / `batch_cap`: število predalov in največje število predalov.
- `into_raw_mut_batch`: zapiše zapišljive vnoze nosilcev.
- `from_raw_mut_batch`: sestavi skupino iz žetona.
- `set_batch_len`: po vrsti uporabi metapodatke, neporočene zaključne predale postavi na nič, `batch_len` se ne spremeni.

`UdpPktMeta` končevalni metapodatki za posamezen datagram.

- `addr`: vireni naslov ob prejemu ali ciljni naslov ob pošiljanju.
- `len`: dolžina nosilca.
- `gso_seg`: bajtna velikost odseka, poročena z oddaljenim prenosom na strani prejema, ne število odsekov.
- `ecn`: bit eksplicitnega obveščanja o kongestiji datagrama.

### Topologija strojvja in vezanje na jedro

`Topology` opiše logična jedra, na voljo procesu, in po strategiji postavitve izbere cilje vezanja.

- `probe`: zazna lokalno topologijo.
- `allowed_cpu_li`: podmnožica jeder, na katerih lahko proces teče; že upošteva omejitve `cpuset` in `taskset` kontejnerja.
- `select_core_li`: po `Placement` izbere največ `cnt` jeder; če je `cnt` enako 0 ali je množica na voljo prazna, vrne prazen seznam.
- `pin_current` / `pin_verify`: veže trenutno niti na določeno jedro in preveri z ponovnim branjem.

`Placement` privzeto `PerfCoreFirst`: najprej vzame vse primarne nitje jeder za zmogljivost, nato primarne nitje jeder za učinkovitost, na koncu dopolni SMT brate obeh vrst; `Auto` najprej zapolni fizična jedra, nato uporabi bratska jedra, brez ločitve velikih in malih; `PinList` ohrani vrstni red kličočega, odvrže številke zunaj množice na voljo, podvojene številke zadrži samo prvi pojav.

`CpuInfo` zabeleži `id`, `kind` (`Perf` / `Eff`), `numa` in `smt_group`; nitje istega fizičnega jedra delijo `smt_group`. `CoreId` in `NumaId` sta ustreznji identifikacijski tipi.

### Prekledno jedrsko budjenje in razgradni žetoni

Vsako jedro izključno poseduje svoje `!Send` stanje naloge; druga jedra in zunanje niti ga ne morejo sprostiti. `DropTicket` pošlje samo kazalnik in njegovo sprostitveno funkcijo nazaj v jedro, ki ga je ustvarilo; izvede ga nit tistega jedra.

- `RemoteWake`: `wake` prekliče dogodkovno zanko ciljnega jedra; `wake_from_core` privzeto posreduje na `wake`, backend lahko specijalizira neposredno pot pošiljanja.
- `DropReturn::send_ticket`: proizvajalec pošlje žeton nazaj v ciljno jedro; ob neuspehu se žeton vrne in ga je mogoče ponoviti ali zadržati, dokler ni na voljo lastniško jedro.
- `WakeSink`: vrsta žetonov na strani ciljnega jedra; `drop_return` pridobi ročaj proizvajalca, `drain_ticket_li` izvede vsak žeton in vrne število, `has_pending` omogoča glavni zanki preveriti, ali je potrebno izprazniti; zapora mora izvesti ali zadržati žeton — če ga odvrže, se izgubi zaščitena dodelitev.
- `DropTicket`: nevarna funkcija `new` ovije kazalnik in sprostitveno funkcijo; `exec_on_owner` izvede na lastniškem jedru. Ni niti `Copy` niti `Drop` — isti žeton ni mogoče izvesti dvakrat; odvrženje je izrecni uhod, ne tiho sproščanje v napačni niti.

### Platforma in skupna omrežja

`Platform` enkrat izbere backend in poveže `Topo`, `Wake` in `Driver`.

- `probe_topo`: zazna topologijo strojvja.
- `new_driver`: po `DriverCfg` ustvari gonilnik dogodkovne zanke in ročaj budjenja; gonilnik se vrne kot `Rc` in ostane na niti, ki ga je ustvarila.

`IoDriver` poganja nit enega jedra.

- `flush_submit`: odda čakajoče operacije in vrne število, izročeno jedru; koliko se odda v vsakem krogu določi `submit_all`.
- `submit_wait`: najprej odda, nato čaka na dokončanje; `None` čaka do dokončanja, budjenja ali signala; `Some` omeji trajanje čakanja.
- `reclaim_idle`: kljukica za predelavo prostega časa, približno enkrat na sekundo, privzeto prazna izvedba.
- `local_wake`: pridobi ročaj budjenja za to zanko.

`DriverCfg` opiše zmogljivosti obročev, skupno za vse backende.

- Privzeto `sq_cap` je 256, `cq_mult` je 2, `fixed_fd_cap` je 0, `submit_all` je `true`.
- `cq_mult` je razmerje vrste dokončanja glede na vrsto oddaje; vrednosti večje od 1 absorbirajo dokončanja, ki pritičejo, ko je zanka zasedena.
- Kadar `fixed_fd_cap` znaša 0, se ugasne trdno registriranje deskriptorjev; backend se izroča oddajanju deskriptorjev po operaciji.
- Kadar je `submit_all` resnično, se vsak krog odda vse čakajoče operacije; sicer se oddajajo v skupinah.

`NetDriver` nad `IoDriver` določa le ročaje in bazene baferov.

- Povezani tipi: `UnboundSock` premakljiv med niti, `Sock` in `BufPool` posedovana s strani gonilnika ter `ManagedBuf` iz bazena.
- `sock_open` / `sock_adopt`: prva odpre in konfigurira neregistriran ročaj na niti gonilnika; vrni `UnboundSock` je premakljiv med niti. Druga prevzame na niti ciljnega jedra; vsak ročaj se prevzame le enkrat.
- `sock_from_std_tcp` / `sock_from_std_udp`: prevzame že vzpostavljen ali vezan ročaj standardne knjižnice, ne ponovno odpre deskriptorja.
- `buf_pool_new`: ustvari bazen `buf_cap` baferov, vsak `buf_len` bajtov.
- `sock_close`: zapre ročaj in se dokonča, ko jedro sprosti deskriptor.
- `sock_drop`: sinhrona pogodba uničenja, privzeto neposredno zavrže ročico. Uničenje višje plasti prek nje sprošča na kličalni niti brez alokacij, ne vrsti nalog in ne zahteva, da zanka dogodkov teče; backend lahko prepiše, da takoj vrne registr ali pripravljen predal.

`Domain` je `V4` / `V6`; `from_addr` iz naslova izloži družino. `SockType` je `Stream` / `Dgram`. `SockCfg` opiše možnosti odpiranja: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` in `v6_only` — vse privzeto izklopljene ali `None`, odloča sistem.

### Pravokotni protokoli in datotečni gonilniki

`TcpDriver` nad `NetDriver` ponuja operacije na bajtnem toku.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: vrne neregistriran ročaj in naslov oddaljenega konca; ročaj kasneje prevzame `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: drugi lahko prvega odsek nosilca vnese v ročno potrditev; backendi, ki tega ne morejo, ga pošljejo po vzpostavitvi povezave.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: zadnji neposredno iz bazena vzame `ManagedBuf` in ne vrača več števila bajtov.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: kadar ni na voljo pošiljanje brez kopiranja, se izroča navadnemu pošiljanju; vrne število bajtov, izročeno jedru, ne zagotavlja pa, da ni kopiranja.
- `tcp_shutdown`: polovično ali popolno zapiranje po `Shutdown`.

`AsDriverSock<D>` iz ovoja ovojnice izpostavi gonilnik in ročaj: `driver` vrne `&Rc<D>`, `driver_sock` vrne `&D::Sock`.

`KtlsKey` shrani ključni material za jedrski TLS oddaljeni prenos: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` in `seq`; `key_slice` / `iv_slice` vrneta samo veljavne bajte; `Debug` skrije ključ; razgradnja s pomočjo volatile pisanja ponuli. `KtlsVersion` je `Tls12` / `Tls13`, `KtlsCipher` je `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` ponuja izbirni oddaljeni prenos: privzeto `ktls_raw_fd` vrne `None`, `install_ktls` vrne niso podprto; `&T` in `&mut T` samodejno posredujeta.

`UdpDriver` ponuja tako asinkrono kot neblokirajočo pot.

- `udp_bind` / `udp_connect` / `udp_local_addr`; po vzpostavitvi povezave so na voljo cenejši klici datagramov s povezavo.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend lahko sprejme in ignora; `gso_max_seg` je bajtna velikost nosilca na odsek, 1 pomeni ni na voljo.
- `udp_recv_from` / `udp_send_to`: posamezen datagram.
- `udp_recv_batch` / `udp_send_batch`: vrne število datagramov, ne število bajtov.
- `udp_send_gso`: razdeli v zvezne odseke po `seg_size`; vrne skupno število bajtov nosilca, ne število odsekov.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: poskusi enkrat; samo `WouldBlock` ali `EAGAIN` vrne `None`.

`UdsDriver` z potjo združi lokalne toke.

- `uds_bind`: ustvari in veže poslušalni ročaj, ki ga neposredno poseduje gonilnik.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: atomično pošiljanje in prejemanje seznamov izvirnih ročkov skupaj s sporočili.

`WatchDriver` in `MountWatchDriver` združita spremljanje sistema in spremembe montaže volumnov v isti zanki dogodkov.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` in `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` in `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` in `TtyDriver` zagotovita medplatformske pogodbi za izpeljavo procesov in terminalski način, pri čemer `ProcSignal` vključuje `Interrupt`, `Terminate`, `Kill`, `Suspend` in `Resume`.

`FsDriver` nad `IoDriver` ponuja operacije datotek in imenikov.

- `direct_supported`: privzeto `false`; ko je resnično, kličoči lahko poskusi `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: porabi ročaj; uporaba po zaprtju je napaka ob prevajanju.
- `file_drop`: sinhrona pogodba uničenja, privzeto neposredno zavrže ročico. Uničenje `File` prek nje sprošča na kličalni niti brez alokacij, skupaj z `file_close` tvorita dvojni tir; backend lahko prepiše, da sinhrono vrne opisnik in stanje zaklepa.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` opiše možnosti odpiranja: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` in `mode`; privzeto nobene dovoljenja se ne zahtevajo, `mode` privzeto `0o666`. Ko backend ne more izpolniti `direct`, se odpiranje konča z napako — ne bo tiho predpomnilnika; `no_cache` se lahko ignorira.

`SyncMode` je `Data`, `Barrier` in `Full`; zadnji je najmočnejši — ko naprava podpira manj, se izvede najmočnejše na voljo osveževanje in poroča uspeh. `Advise` je `DontNeed`, `Sequential` in `Random`.

`FileStat` vsebuje `size`, `is_file`, `is_dir` in `mtime_ns`; čas spremembe je s predznakom v nanosekundah, morda pred epoko. `DirEntry` vsebuje `name`, `is_file` in `is_dir`; `name_str` vrne `None`, če ime ni UTF-8.

`AsDriverFile<D>` izpostavi `driver` in `driver_file`. `SendFileDriver` zahteva hkrati `TcpDriver` in `FsDriver`; `send_file_raw` pošlje datotečni obseg v ročaj toka in vrne preneseno število bajtov.

### Lastnosti tokov in razporeditvene kljukice

Lastnosti tokov samo posodobijo lastništvo; vrnjene future niso vezane s `Send`, `use<..>` natančno ujamе posoje, zato ovjni tipi lahko čez `.await` zadržijo `&mut`.

`AsyncReadRent` po vrsti bere v lastni bafer.

- `read`: ob uspehu `Ok(n)` pade v `0..=buf_cap()`, bafer ima te `n` bajte kot inicializiran predponni del; `Ok(0)` pomeni konec vnosa ali ni bilo na voljo zmogljivosti.
- `read_vec`: po vrsti zapiše čez elemente, ekvivalentno enemu `read` na združenem baferju.
- `&mut T` samodejno posreduje.

`AsyncWriteRent` po vrsti piše iz lastnega baferja.

- `write`: en klic največ eno oddajo; krajši odštevek je normalen; `Ok(0)` pomeni prazen bafer ali prejemnik več ne sprejema.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` samodejno posreduje.

`AsyncReadAtRent` bere na odmiku prek `&self` brez premika kazalnika datoteke; tako `&T` kot `&mut T` posredujeta.

`AsyncWriteAtRent` piše na odmiku prek `&mut self`, izključno, da prepreči prepletanje; `&mut T` posreduje.

`AsyncReadManaged` izposodi samo-berljivo okno in izogiba bajtnemu kopiranju.

- `fill_buf`: vrne okno, takoj pripravljeno za branje; prazno okno pomeni konec vnosa; med posojanjem tok ni na voljo.
- `consume`: umakne `amt` bajtov iz glave prejšnjega okna; ne sme presegati dolžine tega okna — izvedba lahko krajša ali sproži paniko.
- `&mut T` samodejno posreduje.

`LocalSpawn` na pripadajočem jedru vrstava razširjeno nalogo; naloga nima `Send` in lahko ujame enonitno stanje, npr. `Rc` in `RefCell`; `&T` in `Rc<T>` posredujeta.

`Clock` na pripadajočem jedru bere monotone nanosekunde; izhodišče je poljubno, primerjati je mogoče le odčitke istega ura; `&T` in `Rc<T>` posredujeta.

`ReclaimHook` se naroči na nizkocelotno predelavo prostega časa v zanki; `on_reclaim` prejme `now_ns` in kljukica odloči, kolikšno stanje se sproti; metode sprejmejo `&self`, zato se lahko neposredno prijavi kot `Rc<dyn ReclaimHook>`; `&T` in `Rc<T>` posredujeta.

### Napake in rezultati

`BufResult<T, B>` je `(io::Result<T>, B)`; tudi ob neuspehu se bafer vrne skupaj z rezultatom, neposredno razčlenljivo z `let (res, buf)`.

`TraitError` pokrije `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` in `InvalidArg`; pretvorljiv v `io::Error`: `Io` se prenese nespremenjeno, ostale različice se preslikajo v `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` in `InvalidInput`.

`assert_size!` ob prevajanju določi bajtni razmerje: `assert_size!(T, 64)` zahteva točno 64; `assert_size!(T <= 24)` samo prepove preseganje 24.

`assert_align!` ob prevajanju določi poravnavo: `assert_align!(T, 64)` zahteva poravnavo natanko 64 bajtov.
