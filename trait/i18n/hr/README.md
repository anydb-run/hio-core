[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Čisti sloj ugovora za hio runtime, pokriva prijenos međuspremika, rasipanje i sakupljanje, obradu zalega podataka, hardversku topologiju, buđenje između jezgri te sučelja platforme, protokola i datotečnog drajvera.

Pozivi sustava s rezultatom i dalje zahtijevaju držanje međuspremika tijekom izvršenja, pa `IoBuf` rastavlja međuspremnik na vlasnički token i adresu i duljinu koje jezgra traži, a nakon povratka poziva token ga obnavlja.

Tokeni iste rasporedi izravno prepisuju stogovni međuspremnik, rastavljanje i obnova ne stvaraju dodatne alokacije; ako je raspored tokena različit, koristi se zasebna tablica tokena te se rastavljene elemente obnavlja pri odmotavanju.

## Glavne značajke

- Nula vanjskih ovisnosti: samo standardna knjižnica, pogreške i dijagnostika su ručno napisane za prozirno posredovanje gornjim slojevima.
- Nula dodatnih alokacija za pojedinačni međuspremnik: rastavljanje `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` i prilagođenih fiksnih okvira samo prebacuje vlasništvo.
- In-place pisanje spremnika: `Vec<B>` i `Box<[B]>` izravno prepisuju stogovni međuspremnik kada token i elementi imaju istu rasporedu, tek kod različite rasporedi se alokira zasebna tablica tokena; panika i odmotavanje u sredini rastavljanja obnavlja već generirane tokene bez curenja elemenata.
- Nula platformskih grananja: nema nikakvog uvjetnog kompiliranja po platformi, detekciju, vezanje na jezgru i buđenje ostvaruje svaki sustavski backend.
- Jedna putanja izvoza: svi javni tipovi uvoze se izravno iz korijena cratea, npr. `hio_trait::UdpBatch`.
- Kompilacijske tvrdnje o rasporedu: `assert_size!` i `assert_align!` služe za fiksiranje bajtnih dimenzija i poravnanja ključnih struktura.

## Upotreba i sučelje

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

Potpuni primjer pogledajte u [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Sučelje

Traitovi za međuspremnik, rasipanje-sakupljanje i obradu zalega su svi `unsafe`: implementator mora osigurati da adresa ostane stabilna tijekom razdoblja pozajmice i da token u potpunosti drži vlasništvo nad alokacijom.

### Prijenos međuspremika

`IoBuf` međuspremnik samo za čitanje.

- `as_init`: inicijalizirani prefiks.
- `buf_ptr` / `buf_len` / `is_empty`: adresa, duljina i provjera praznosti prefiksa.
- `into_raw`: rastavlja na vlasnički token, adresu i duljinu.
- `from_raw`: obnavlja međuspremnik iz tokena, prihvaća tokene iz obje putanje rastavljanja za čitanje i pisanje.

`IoBufMut` upisiv međuspremnik, nasljeđuje `IoBuf` i `SetLen`.

- `as_uninit`: neinicijalizirani prikaz cijelog kapaciteta.
- `buf_mut_ptr` / `buf_cap`: upisiva adresa i ukupni kapacitet.
- `into_raw_mut`: rastavlja na token, upisivu adresu i ukupni kapacitet.

`SetLen` prilagođava vidljivu inicijaliziranu duljinu.

- `set_len`: nova duljina ne smije prekoračiti kapacitet, bajti ispod nje moraju biti inicijalizirani; međuspremnik bez preostalog kapaciteta ostaje u potpunosti vidljiv.

`IoBuf` implementiran je za `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` i `&'static str`; `IoBufMut` i `SetLen` implementirani su samo za prva tri.

### Rasipanje i sakupljanje

`IoSliceRaw` i `IoSliceMutRaw` su `#[repr(C)]` stavke tablice odgovarajuće `iovec` strukturi, svaka osigurava praznu stalnu stavku `EMPTY`; raspored `WSABUF` je drugačiji i zahtijeva polje-po-polje pretvorbu.

`IoVecBuf` vektor međuspremika za čitanje.

- `vec_len` / `total_len`: broj elemenata i zbroj inicijaliziranih duljina.
- `into_raw_vec`: upisuje `min(vec_len, dst_li.len())` stavki i vraća broj upisanih.
- `from_raw`: obnavlja spremnik iz tokena.

`IoVecBufMut` upisiv vektor međuspremika.

- `vec_len` / `total_cap`: broj elemenata i zbroj kapaciteta.
- `into_raw_mut_vec`: upisuje `min(vec_len, dst_li.len())` upisivih stavki.
- `from_raw`: obnavlja spremnik iz tokena.
- `set_vec_len`: raspodjeljuje ukupnu duljinu redom, preostale elemente postavlja na nulu.

`[B; N]` smješta token na stack; `Vec<B>` i `Box<[B]>` izravno prepisuju na mjestu kada token i elementi imaju istu rasporedu, tek kod različite rasporedi se izrađuje zasebna tablica tokena.

### Obrada zalega podataka

`UdpBatch` zalog datagrama za slanje u jednom pozivu.

- `batch_len` / `batch_cap`: trenutni broj datagrama i maksimalan broj mjesta.
- `into_raw_batch`: istodobno upisuje stavke opterećenja i odredišne adrese, broj upisanih je minimum od `batch_len`, tablice opterećenja i tablice adresa.
- `from_raw_batch`: obnavlja zalog iz tokena.

`UdpBatchMut` zalog datagrama za primanje u jednom pozivu.

- `batch_len` / `batch_cap`: broj mjesta i maksimalan broj mjesta.
- `into_raw_mut_batch`: upisuje upisive stavke opterećenja.
- `from_raw_mut_batch`: obnavlja zalog iz tokena.
- `set_batch_len`: redom primjenjuje metapodatke, nestrađala repna mjesta postavlja na nulu, ne mijenja `batch_len`.

`UdpPktMeta` metapodaci o dovršetku pojedinog datagrama.

- `addr`: izvorna adresa pri primanju ili odredišna adresa pri slanju.
- `len`: duljina opterećenja.
- `gso_seg`: veličina segmenata u bajtovima koju offload prijemnik javlja, nije broj segmenata.
- `ecn`: bit eksplicitne obavijesti o gušenju datagrama.

### Hardverska topologija i vezanje na jezgru

`Topology` opisuje logičke jezgre dostupne procesu te prema strategiji smještaja bira ciljeve za vezanje na jezgru.

- `probe`: otkriva lokalnu topologiju.
- `allowed_cpu_li`: podskup jezgri na kojima proces može raditi, već odražava ograničenja `cpuset` i `taskset` kontejnera.
- `select_core_li`: prema `Placement` odabire najviše `cnt` jezgri; ako je `cnt` 0 ili je skup dostupnih prazan, vraća praznu tablicu.
- `pin_current` / `pin_verify`: veže trenutnu nit na navedenu jezgru i čita natrag za provjeru.

`Placement` zadano `PerfCoreFirst`: prvo uzima sve glavne nitke jezgri za izvedbu, zatim glavne nitke jezgri za učinkovitost, naposljetku dopunjuje SMT braću obje vrste jezgri; `Auto` prvo popuni fizičke jezgre pa koristi braću, ne razlikuje velike i male jezgre; `PinList` čuva redoslijed pozivatelja, odbacuje brojeve izvan dostupnog skupa, ponovljene brojeve zadržava samo prvi put.

`CpuInfo` bilježi `id`, `kind` (`Perf` / `Eff`), `numa` i `smt_group`; nitke iste fizičke jezgre dijele `smt_group`. `CoreId` i `NumaId` su odgovarajući identifikacijski tipovi.

### Buđenje između jezgri i kartice uništenja

Svaka jezgra isključivo drži vlastito `!Send` stanje zadatka, jezgre i vanjske nitke na drugim jezgrama ga ne mogu osloboditi. `DropTicket` samo vraća pokazivač i njegovu funkciju oslobađanja natrag na jezgru kreacije, a njezina nit ga izvršava.

- `RemoteWake`: `wake` prekida petlju događaja ciljne jezgre; `wake_from_core` zadano posreduje u `wake`, backend može specializirati izravnu putu.
- `DropReturn::send_ticket`: proizvođač vraća karticu na ciljanu jezgru; pri neuspjehu uzima je natrag, može ponoviti ili je zadržati do dostupnosti vlasničke jezgre za oslobađanje.
- `WakeSink`: redovni spremnik kartica na strani ciljne jezgre, `drop_return` uzima proizvoditeljev ručak, `drain_ticket_li` izvršava karticu po karticu i vraća broj, `has_pending` glavnoj petlji govori treba li praznjenje; zatvorena funkcija mora izvršiti ili zadržati karticu, odbacivanje je curenje alokacije koju štiti.
- `DropTicket`: nesiguran `new` omotač pokazivača i funkcije oslobađanja, `exec_on_owner` izvršava se na vlasničkoj jezgri; ni `Copy` ni `Drop`, ista kartica se ne može izvršiti dvaput, odbacivanje je eksplicitno curenje, a ne tiho oslobađanje na pogrešnoj niti.

### Platforma i zajedničko mrežno

`Platform` odabire backend jednom te povezuje `Topo`, `Wake` i `Driver`.

- `probe_topo`: otkriva hardversku topologiju.
- `new_driver`: prema `DriverCfg` stvara drajver petlje događaja i ručak buđenja, drajver se vraća kao `Rc` i ostaje u niti koja ga je stvorila.

`IoDriver` pokreće nit jedne jezgre.

- `flush_submit`: upućuje čekajuće operacije, vraća broj predan jezgri; koliko se po krugu upućuje određuje `submit_all`.
- `submit_wait`: prvo uputi pa čeka dovršetak, `None` čeka dovršetak, buđenje ili signal, `Some` ograničava trajanje čekanja.
- `reclaim_idle`: hak za oporavak u mirovanju, otprilike jednom u sekundi, zadano prazna implementacija.
- `local_wake`: dobiva ručak buđenja za tu petlju.

`DriverCfg` opisuje kapacitete prstena, ujednačeno za sve backende.

- Zadano `sq_cap` je 256, `cq_mult` je 2, `fixed_fd_cap` je 0, `submit_all` je `true`.
- `cq_mult` je umnožak redova dovršetka u odnosu na red upućivanja, veći od 1 upija dovršetke koji stignu dok je petlja opterećena.
- Ako je `fixed_fd_cap` 0, onemogućena je fiksna registracija deskriptora, backend se vraća na upućivanje deskriptora po operaciji.
- Ako je `submit_all` istinito, svaki krug upućuje sve čekajuće operacije, inače ih upućuje u lotovima.

`NetDriver` iznad `IoDriver` samo definira ručke i bazen međuspremika.

- Povezani tipovi: `UnboundSock` koji se može premjestiti između nitiju, `Sock` i `BufPool` koje drži drajver, `ManagedBuf` izbačen iz bazena.
- `sock_open` / `sock_adopt`: prvi otvara i konfigurira neprijavljeni ručak u niti drajvera, vraćeni `UnboundSock` može se premjestiti između nitiju; drugi preuzima u niti ciljne jezgre, svaki ručak se preuzima samo jednom.
- `sock_from_std_tcp` / `sock_from_std_udp`: preuzimaju već povezane ili vezane standardne ručke, ne otvaraju deskriptor ponovno.
- `buf_pool_new`: stvara bazen s `buf_cap` međuspremika od `buf_len` bajtova.
- `sock_close`: zatvara ručak i dovršava se nakon što jezgra oslobodi deskriptor.
- `sock_drop`: sinkroni ugovor destrukcije, prema zadanim postavkama izravno odbacuje handle. Destrukcija višeg sloja preko njega oslobađa resurse u niti pozivatelja bez alokacija, ne stavlja zadatke u red čekanja niti zahtijeva da petlja događaja bude pokrenuta; backend ga može nadjačati kako bi odmah vratio registracijske unose ili slotove spremnosti.

`Domain` je `V4` / `V6`, `from_addr` određuje obitelj iz adrese. `SockType` je `Stream` / `Dgram`. `SockCfg` opisuje opcije pri otvaranju: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` i `v6_only`, zadano sve isključeno ili `None`, sustav odlučuje.

### Ortogonalni protokoli i datotečni drajver

`TcpDriver` iznad `NetDriver` osigurava operacije bajtnog toka.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: vraća neprijavljeni ručak i adresu partnera, ručak se kasnije preuzima pomoću `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: drugi može u ručkom potresu prenijeti prvi dio opterećenja, backendi koji to ne mogu šalju ga nakon dovršetka povezivanja.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: zadnji izravno uzima `ManagedBuf` iz bazena, više ne vraća broj bajtova.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: kada kopiranje nultog nije dostupno, vraća se na obično slanje, vraća broj bajtova predan jezgri, ne obećava da se nije kopiralo.
- `tcp_shutdown`: pola ili cijelo zatvaranje prema `Shutdown`.

`AsDriverSock<D>` iz omotača soketa izlaže drajver i ručak: `driver` vraća `&Rc<D>`, `driver_sock` vraća `&D::Sock`.

`KtlsKey` čuva ključni materijal za TLS offload u jezgri: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` i `seq`; `key_slice` / `iv_slice` vraćaju samo valjane bajtove; `Debug` skriva ključ; uništenje nulira volatile pisanjem. `KtlsVersion` je `Tls12` / `Tls13`, `KtlsCipher` je `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` osigurava opcionalni offload: zadano `ktls_raw_fd` vraća `None`, `install_ktls` vraća nepodržano, `&T` i `&mut T` automatski posreduju.

`UdpDriver` istovremeno nudi asinkronu i neblokirajuću put.

- `udp_bind` / `udp_connect` / `udp_local_addr`; nakon povezivanja dostupni su jeftiniji pozivi povezanih datagrama.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend ih može prihvatiti i ignorirati; `gso_max_seg` je broj bajtova opterećenja po segmentu, 1 označava nedostupnost.
- `udp_recv_from` / `udp_send_to`: pojedinačni datagram.
- `udp_recv_batch` / `udp_send_batch`: vraćaju broj datagrama, ne bajtova.
- `udp_send_gso`: dijeli na `seg_size` uzastopne segmente, vraća ukupan broj bajtova opterećenja, ne broj segmenata.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: pokušava samo jednom, samo `WouldBlock` ili `EAGAIN` vraća `None`.

`UdsDriver` putem staze ujedinjuje lokalne tokove.

- `uds_bind`: stvara i veže ručak za poslušanje, drajver ga izravno drži.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: atomsko slanje i primanje popisa nativnih ručki uz poruku.

`WatchDriver` i `MountWatchDriver` integriraju nadzor sustava i promjene montaže u istu petlju događaja.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` i `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` i `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` i `TtyDriver` pružaju međuplatformski ugovor za pokretanje procesa i terminalski način rada, pri čemu `ProcSignal` obuhvaća `Interrupt`, `Terminate`, `Kill`, `Suspend` i `Resume`.

`FsDriver` iznad `IoDriver` osigurava datotečne i direktorijske operacije.

- `direct_supported`: zadano `false`; ako je istinito, pozivatelj pokušava `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: troši ručak, korištenje nakon zatvaranja je greška kompajlera.
- `file_drop`: sinkroni ugovor destrukcije, prema zadanim postavkama izravno odbacuje handle. Prilikom destrukcije objekta `File` preko njega se resursi oslobađaju u niti pozivatelja bez alokacija, a zajedno s `file_close` tvori dvostruki mehanizam; backend ga može nadjačati kako bi sinkrono vratio deskriptore i stanje zaključavanja.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` opisuje opcije otvaranja: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` i `mode`, zadano se ne traže nikakve dopuste, `mode` zadano `0o666`. Ako backend ne može ispuniti `direct`, otvaranje ne uspije, neće se tiho bufrirati; `no_cache` može se ignorirati.

`SyncMode` je `Data`, `Barrier` i `Full`, zadnji je najjači, ako je uređaj slabiji, izvršava se najbolje dostupno svršavanje i javlja uspjeh. `Advise` je `DontNeed`, `Sequential` i `Random`.

`FileStat` sadrži `size`, `is_file`, `is_dir` i `mtime_ns`, vrijeme izmjene je predznačene nanosekunde, može biti prije epohe. `DirEntry` sadrži `name`, `is_file` i `is_dir`, `name_str` vraća `None` ako ime nije UTF-8.

`AsDriverFile<D>` izlaže `driver` i `driver_file`. `SendFileDriver` traži i `TcpDriver` i `FsDriver`, `send_file_raw` šalje interval datoteke na ručak toka, vraća broj prenesenih bajtova.

### Traitovi toka i hakovi raspoređivanja

Traitovi toka samo pozajmljuju vlasništvo, vraćeni futureovi nemaju `Send` ograničenje, `use<..>` točno hvata pozajmicu, pa omotni tipovi mogu preko `.await` zadržavati `&mut`.

`AsyncReadRent` redom čita u vlastiti međuspremnik.

- `read`: pri uspjehu `Ok(n)` je u rasponu `0..=buf_cap()`, međuspremnik ima te `n` bajtova kao inicijalizirani prefiks; `Ok(0)` znači kraj ulaza ili nedostupni kapacitet.
- `read_vec`: redom piše preko elemenata, ekvivalentno jednom `read` na spojenom međuspremniku.
- `&mut T` automatski posreduje.

`AsyncWriteRent` redom piše iz vlastitog međuspremika.

- `write`: jedan poziv najviše jednom upućuje, kraći broj je normalan; `Ok(0)` znači prazan međuspremnik ili primatelj više ne prihvaća.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` automatski posreduje.

`AsyncReadAtRent` čita na pomaku pomoću `&self`, ne pomakne kursor datoteke; `&T` i `&mut T` oba posreduju.

`AsyncWriteAtRent` piše na pomaku pomoću `&mut self`, isključivo da se izbjegne isprepletanje; `&mut T` posreduje.

`AsyncReadManaged` pozajmljuje prozor samo za čitanje, izbjegavajući bajt-po-bajt kopiranje.

- `fill_buf`: vraća odmah čitljiv prozor, prazan prozor znači kraj ulaza, tok se ne smije dirati dok traje pozajmica.
- `consume`: povlači `amt` bajtova s vrha prethodnog prozora; smije prekoračiti duljinu tog prozora, implementacija može rezati ili izazvati paniku.
- `&mut T` automatski posreduje.

`LocalSpawn` u red na vlastitoj jezgri stavlja pakirani zadatak, zadatak nema `Send`, može hvatati jednonitno stanje poput `Rc` i `RefCell`; `&T` i `Rc<T>` posreduju.

`Clock` čita monotone nanosekunde s vlastite jezgre, ishodište je poljubno, uspoređuje se samo s čitanjima istog sata; `&T` i `Rc<T>` posreduju.

`ReclaimHook` pretplati se na nisko-utjecajni oporavak u mirovanju petlje, `on_reclaim` prima `now_ns` i hak određuje koliko stanja osloboditi; metoda prima `&self`, može se izravno registrirati kao `Rc<dyn ReclaimHook>`; `&T` i `Rc<T>` posreduju.

### Pogreške i rezultati

`BufResult<T, B>` je `(io::Result<T>, B)`, čak i pri neuspjehu vraća međuspremnik, može se izravno dekonstruirati kao `let (res, buf)`.

`TraitError` pokriva `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` i `InvalidArg`, može se pretvoriti u `io::Error`: `Io` se proslijeđuje nepromijenjeno, ostale varijante se redom mapiraju na `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` i `InvalidInput`.

`assert_size!` fiksira bajtnu dimenziju na razini kompajlera: `assert_size!(T, 64)` točno iznosi 64, `assert_size!(T <= 24)` zabranjuje samo više od 24.

`assert_align!` fiksira poravnanje na razini kompajlera: `assert_align!(T, 64)` zahtijeva poravnanje točno 64 bajta.
