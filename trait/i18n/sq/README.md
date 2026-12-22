[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Shtresa e pastër e kontratës për kohën e ekzekutimit hio, që merr parasysh dorëzimin e buferëve, shpërndarjen-mbledhjen, përpunimin në grupe të të dhënave, topologjinë e harduerit, zgjegjen mes-boje, si dhe ndërfaqet e platformës, protokollit dhe drejtuesit të skedarëve.

Thirrjet e sistemit të llojit përfundues kërkojnë ende zotërimin e buferit gjatë kohës së ecjes, prandaj `IoBuf` e ndan buferin në një letër zotërimi dhe adresën/gjatësinë e kërkuar nga bërthama, dhe pas kthimit të thirrjes letra e rikthen atë.

Letrat me të njëjftin vendosje rishkruajnë drejtpërsëdrejtë buferin origjinal të grumbullit; ndarja dhe rikthimi nuk krijojnë ndarje shtesë; kur vendosja e letërs është e ndryshme, përdoret tabela e pavarur e letrave, dhe elementët e ndarë rikthehen gjatë zhvillimit.

## Karakteristika kryesore

- Varësi zero të jashtme: vetëm biblioteka standarde, gabimet dhe diagnostikat e shkuara me dorë, për transferim transparent te shtresat e sipërme.
- Ndarje zero shtesë për një bufer individual: ndarja e `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` dhe kornizave me gjatësi fikse vetëm transferon zotërimin.
- Rishkrim në vend për kontejnerët: `Vec<B>` dhe `Box<[B]>` rishkruajnë drejtpërsëdrejtë buferin origjinal të grumbullit kur letra dhe elementi kanë të njëjftin vendosje; me vendosje të ndryshme ndahet tabela e letrave veçmas; zbarkimi i panikut në mes të ndarjes rikthen letrat e prodhuara, pa rrjedhje elementesh.
- Dallime zero të platformës: nuk shfaqet asnjë kompilim i kushtëzuar i platformës; zbulimi, fiksimi në boje dhe zgjella realizohen nga backend-i i secilit sistem.
- Eksport me një rrugë: të gjitha llojet publike importohen direkt nga rrënjja e crate, p.sh. `hio_trait::UdpBatch`.
- Asertione vendosjeje në kohën e kompilimit: `assert_size!` dhe `assert_align!` përdoren për të fiksuar madhësinë në bajte dhe rreshtimin e strukturave kryesore.

## Përdorimi dhe ndërfaqja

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

Demonstrimi i plotë shihet te [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Ndërfaqja

Treguesit e buferëve, shpërndarjes-mbledhjes dhe përpunimit në grupe janë gjithë `unsafe`: zbatuesit duhet të garantojnë që adresat janë të qëndrueshme gjatë periudhës së huazimit, dhe se letrat zotërojnë plotësisht të drejtën e ndarjes.

### Dorëzimi i buferëve

`IoBuf` bufer vetëm-për-lexim.

- `as_init`: para i inicializuar.
- `buf_ptr` / `buf_len` / `is_empty`: adresa, gjatësia dhe kontrolli i boshësisë së parës.
- `into_raw`: ndahet në letër zotërimi, adresë dhe gjatësi.
- `from_raw`: rikthen buferin nga letra, duke pranuar letrat e prodhuara nga dy rrugët e ndarjes për lexim-shkrim.

`IoBufMut` bufer me shkrim, trashëgon `IoBuf` dhe `SetLen`.

- `as_uninit`: pamje jo-inicializuese për kapacitetin e plotë.
- `buf_mut_ptr` / `buf_cap`: adresa e shkrueshme dhe kapaciteti i përgjithshëm.
- `into_raw_mut`: ndahet në letër, adresë të shkrueshme dhe kapacitet i plotë.

`SetLen` rregullon gjatësinë e inicializuar të dukshme.

- `set_len`: gjatësia e re nuk duhet të kalojë kapacitetin, bajtet nën të duhet të jenë inicializuar; buferët pa kapacitet të mbetur mbajnë segmentin e plotë të dukshëm.

`IoBuf` realizohet në `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` dhe `&'static str`; `IoBufMut` dhe `SetLen` vetëm në tre të parat.

### Shpërndarje-mbledhje

`IoSliceRaw` dhe `IoSliceMutRaw` janë elementë `#[repr(C)]` që korrespondojnë me `iovec`, secili ofron konstantin `EMPTY` për element të zbrazët; `WSABUF` ka vendosje të ndryshme, kërkon konvertim fushë-për-fushë.

`IoVecBuf` vektor buferësh vetëm-për-lexim.

- `vec_len` / `total_len`: numri i elementëve dhe shuma e gjatësive të inicializuara.
- `into_raw_vec`: shkruan `min(vec_len, dst_li.len())` elementë, kthen numrin e shkruar.
- `from_raw`: rikthen kontejnerin nga letra.

`IoVecBufMut` vektor buferësh me shkrim.

- `vec_len` / `total_cap`: numri i elementëve dhe shuma e kapaciteteve.
- `into_raw_mut_vec`: shkruan `min(vec_len, dst_li.len())` elementë të shkrueshëm.
- `from_raw`: rikthen kontejnerin nga letra.
- `set_vec_len`: ndan gjatësinë totale me radhë, elementët pasues çilohen në zero.

`[B; N]` vendos letrat në stak; `Vec<B>` dhe `Box<[B]>` rishkruajnë në vend kur letra dhe elementi kanë të njëjftin vendosje, me vendosje të ndryshme krijohet tabela e letrave.

### Përpunimi në grupe i të dhënave

`UdpBatch` grup i datagramave të dërguar me një thirrje të vetme.

- `batch_len` / `batch_cap`: numri aktual i datagramave dhe numri maksimal i vendeve.
- `into_raw_batch`: shkruan njëkohësisht elementët e ngarkesës dhe adresat e destinimit, numri i shkruar është vlera më e vogël e `batch_len`, tabelës së ngarkesës dhe tabelës së adresave.
- `from_raw_batch`: rikthen grupin nga letra.

`UdpBatchMut` grup i datagramave të pranuar me një thirrje të vetme.

- `batch_len` / `batch_cap`: numri i vendeve dhe numri maksimal i vendeve.
- `into_raw_mut_batch`: shkruan elementët e ngarkesës të shkrueshëm.
- `from_raw_mut_batch`: rikthen grupin nga letra.
- `set_batch_len`: aplikon metadatat me radhë, vendet e fundit të pa raportuara çilohen në zero, nuk ndryshon `batch_len`.

`UdpPktMeta` metadatat e përfundimit për një datagram individual.

- `addr`: adresa e burimit kur pranohet ose adresa e destinimit kur dërgohet.
- `len`: gjatësia e ngarkesës.
- `gso_seg`: madhësia në bajte e segmentit që raportohet nga çarja në anën e pranimit, jo numri i segmenteve.
- `ecn`: biti i njoftimit të eksplikut të kongestionit të datagramit.

### Topologia e harduerit dhe fiksimi në boje

`Topology` përshkruan bojat logjike të disponueshme për procesin dhe zgjedh objektivat e fiksimit në boje sipas strategjisë së vendosjes.

- `probe`: zbulo topologjinë e makinës lokale.
- `allowed_cpu_li`: nënmultësi bojat ku procesi mund të ekzekutojë, refleton kufizimet e `cpuset` dhe `taskset` të kontejnerit.
- `select_core_li`: zgjedh deri në `cnt` bojat sipas `Placement`; kur `cnt` është 0 ose bashkësia e disponueshme është bosh, kthen tabelë bosh.
- `pin_current` / `pin_verify`: fikson gjurmën aktuale në bojën e caktuar dhe e verifikon me lexim të passhëm.

`Placement` parazdefault `PerfCoreFirst`: fillon me gjurmët kryesore të të gjitha bojatve performancë, pastaj gjurmët kryesore të bojatve efikësieje, dhe në fund plotëson vëllezërit e hipe-rrjedhshëm të të dy llojeve bojat; `Auto` mbush fillimisht bojat fizike pastaj përdor bojat vëlla, pa dallim bojat të mëdha/të vogla; `PinList` mban renditjen e thirrësit, hedh numrat jashtë bashkësisë së disponueshme, numrat e përsëritur lë vetëm paraqitjen e parë.

`CpuInfo` regjistron `id`, `kind` (`Perf` / `Eff`), `numa` dhe `smt_group`; gjurmët e së njëjtës boje fizike ndajnë `smt_group`. `CoreId` dhe `NumaId` janë llojet korrespondente identifikimi.

### Zgjegja mes-boje dhe biletat e zbrastjes

Çdo boje zoteron ekskluzivisht gjendjen e detyrës `!Send` të vet, bojat e tjera dhe gjurmët e jashtme nuk mund ta zbrasin atë. `DropTicket` vetëm i kthen treguesin dhe funksionin e zbrastjes te boja krijuese, e cila ekzekutohet nga gjurma e asaj boje.

- `RemoteWake`: `wake` ndërpret cikelin e ngjarjeve të bojesë destinimi; `wake_from_core` parazdefault transferon te `wake`, backend-i mund të specializojë rrugën e dërgimit të drejtpërdrejtë.
- `DropReturn::send_ticket`: prodhuesi e kthen biletën te boja destinimi; në dështim biletën e merr përsëri, mund të ripërpunohet ose të lihet deri kur boja pronare të jetë e arritshme për t'u zbrastur.
- `WakeSink`: radha e biletave në anën e bojesë destinimi, `drop_return` merr dorëzën e prodhuesit, `drain_ticket_li` ekzekuton një nga një dhe kthen numrin, `has_pending` i shton cikkelin kryesor të vendosë nëse duhet të zbrazet; kapja duhet të ekzekutojë ose të mbajë biletën, rrëzimi = rrjedhje e ndarjes që mban.
- `DropTicket`: `new` jo-e sigurtë mbështjell treguesin dhe funksionin e zbrastjes, `exec_on_owner` ekzekutohet në bojanë pronare; as `Copy` as `Drop`, e njëjta biletë nuk mund të ekzekutohet dy herë, rrëzimi është rrjedhje ekspliktike, jo zbrastje heshtjeje në gjurmen e gabuar.

### Platforma dhe rrjeti i përbashkët

`Platform` përzgjedh një backend, lidh `Topo`, `Wake` dhe `Driver`.

- `probe_topo`: zbulo topologjinë e harduerit.
- `new_driver`: krijon drejtuesin e cikelit të ngjarjeve dhe dorëzën e zgjegjes sipas `DriverCfg`, drejtuesi kthehet si `Rc` dhe mbetet në gjurmen që e krijoi.

`IoDriver` drejtohet nga një gjurmë me një boje.

- `flush_submit`: dërgon operacionet e radhës, kthen numrin e dorëzuar te bërthama; sa çdo rrotullim dërgohet përcaktohet nga `submit_all`.
- `submit_wait`: fillimisht dërgon pastaj pret përfundimin, `None` pret deri në përfundim, zgjeggje ose sinjal, `Some` kufizon kohën e pritjes.
- `reclaim_idle`: grepi i rikuperimit të boshësisë, rreth një herë në sekondë, parazdefault zbatim bosh.
- `local_wake`: merr dorëzën e zgjegjes për këtë cikël.

`DriverCfg` përshkruan kapacitetin e unazës, i përbashkët midis backend-eve.

- Parazdefault `sq_cap` është 256, `cq_mult` është 2, `fixed_fd_cap` është 0, `submit_all` është `true`.
- `cq_mult` është shumëzuesi i radhës së përfundimeve në raport me radhën e dërgimeve, më i madh se 1 mund të thith përfundimet që mbërrijnë kur cikkeli është i mbushur.
- Kur `fixed_fd_cap` është 0, regjistrimi i fiksuar i deskriptorëve mbyllet, backend-i kthehet te dërgimi i deskriptorëve operacion-për-operacion.
- Kur `submit_all` është e vërtetë, çdo rrotullim dërgon të gjithë operacionet e radhës, përndryshe dërgohen me grupe.

`NetDriver` mbi `IoDriver` vetëm përcakton dorëzat dhe grupin e buferëve.

- Llojet asocuese: `UnboundSock` i lëvizshëm midis gjurmëve, `Sock` dhe `BufPool` që mban drejtuesi, dhe `ManagedBuf` i marrur nga grupi.
- `sock_open` / `sock_adopt`: e para hyn dhe konfiguron dorëzën e pa regjistruar në gjurmen ku ndodhet drejtuesi, `UnboundSock` e kthyer mund të lëvizet midis gjurmëve; e dyta e merr mbi dorë në gjurmen e bojesë destinimi, çdo dorëzë merr vetëm një herë.
- `sock_from_std_tcp` / `sock_from_std_udp`: merr mbi dorë dorëzat e bibliotekës standarde të lidhura ose të lidhura me port, pa ri-hurje deskriptor.
- `buf_pool_new`: krijon grup buferësh me `buf_cap` bufera nga `buf_len` bajta.
- `sock_close`: mbyll dorëzën, përfundon pas lëshimit të deskriptorit nga bërthama.
- `sock_drop`: kontrakti i shkatërruesit sinkron; domazhdi hedh drejtpërdrejt krahën. Shkatërruesi i shtresës së sipërme, përmes tij, e lëshon në thëllajën thirrëse pa allokim, nuk radhit detyra dhe as nuk kërkon që qarku i ngjarjeve të jetë në funksion; backend-et mund ta mbivendosin për të kthyer menjëherë regjistret ose sllokat gati.

`Domain` është `V4` / `V6`, `from_addr` merr familjen nga adresa. `SockType` është `Stream` / `Dgram`. `SockCfg` përshkron opsionet kur hapet: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` dhe `v6_only`, parazdefault të gjitha të fiksuara ose `None`, vendoset nga sistemi.

### Protokollat ortogonale dhe drejtuesi i skedarëve

`TcpDriver` mbi `NetDriver` ofron operacione të rrjedhës bajtesh.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: kthen dorëzën e pa regjistruar dhe adresën e kundërshtarit, dorëza merr mbi dorë më vonë nga `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: e dyta mund të mbajë segmentin e parë të ngarkesës brenda dorëzimit, backend-et që nuk mund e dërgojnë pas përfundimit të lidhjes.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: i fundi merr direkt `ManagedBuf` nga grupi, nuk kthen më numrin e bajteve.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: kur kopjimi zero nuk është i disponueshëm, kthehet te dërgimi i rregullt, kthen numrin e bajteve të dorëzuara te bërthama, nuk garanton pa kopjim.
- `tcp_shutdown`: mbyllje gjysmë ose plotë sipas `Shutdown`.

`AsDriverSock<D>` ekspozon drejtuesin dhe dorëzën nga mbështjella e soketës: `driver` kthen `&Rc<D>`, `driver_sock` kthen `&D::Sock`.

`KtlsKey` ruan materialin e kyçeve për offload-in e TLS në bërthamë: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` dhe `seq`; `key_slice` / `iv_slice` kthejnë vetëm bajtet e vlefshme; `Debug` fsheh kyçin; zbrastja e zerozon me shkrim volatile. `KtlsVersion` është `Tls12` / `Tls13`, `KtlsCipher` është `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` ofron çarje opsionale: parazdefault `ktls_raw_fd` kthen `None`, `install_ktls` kthen jo-të mbështetur, `&T` dhe `&mut T` transferohen automatikisht.

`UdpDriver` ofron njëkohësisht dy rrugë: asinkrone dhe jo-blokuese.

- `udp_bind` / `udp_connect` / `udp_local_addr`; pas lidhjes mund të përdoren thirrjet më të lira të datagramave të lidhura.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend-i mund t'i pranojë dhe t'i injorojë; `gso_max_seg` është numri i bajteve të ngarkesës për segment, 1 do të thotë e padisponueshme.
- `udp_recv_from` / `udp_send_to`: datagram individual.
- `udp_recv_batch` / `udp_send_batch`: kthejnë numrin e datagramave, jo numrin e bajteve.
- `udp_send_gso`: ndan në segmente të vazhduesme sipas `seg_size`, kthen numrin total të bajteve të ngarkesës, jo numrin e segmenteve.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: provo vetëm një herë, vetëm `WouldBlock` ose `EAGAIN` kthen `None`.

`UdsDriver` unifikon rrjedhët lokale me shtigje.

- `uds_bind`: krijon dhe lidh dorëzën e dëgjimit, mbahet direkt nga drejtuesi.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Dërgon dhe merr atomikisht listën e teqeve natyrore bashkë me mesazhet.

`WatchDriver` dhe `MountWatchDriver` integrojnë vëllimin e sistemit dhe ndryshimet e montimit të vëllimeve në të njëjtin cikël ngjarjesh.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` dhe `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` dhe `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` dhe `TtyDriver` ofrojnë marrëveshje për zhvendje procesesh dhe mënyra terminali midis platformave, ku `ProcSignal` përfshin `Interrupt`, `Terminate`, `Kill`, `Suspend` dhe `Resume`.

`FsDriver` mbi `IoDriver` ofron operacione skedarësh dhe direktorish.

- `direct_supported`: parazdefault `false`; kur është e vërtetë, thirrësi provon `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: konsumon dorëzën, përdorimi pas mbylljes është gabim kompilimi.
- `file_drop`: kontrakti i shkatërruesit sinkron; domazhdi hedh drejtpërdrejt krahën. Kur `File` shkatërrohet, përmes tij lëshohet në thëllajën thirrëse pa allokim, duke formuar dy shtiga me `file_close`; backend-et mund ta mbivendosin për të kthyer sinkronisht descriptorët dhe gjendjen e kyçjes.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` përshkron opsionet e hapjes: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` dhe `mode`, parazdefault nuk kërkon asnjë të drejtë, `mode` parazdefault `0o666`. Kur backend-i nuk mund ta plotësojë `direct`, hapja dështon, nuk bufferizon heshturisht; `no_cache` mund të injorohet.

`SyncMode` është `Data`, `Barrier` dhe `Full`, e fundit më e forta, kur cila është më e dobët ekzekuton rifreskimin më të fortë të arritshëm dhe raporton sukses. `Advise` është `DontNeed`, `Sequential` dhe `Random`.

`FileStat` përmban `size`, `is_file`, `is_dir` dhe `mtime_ns`, koha e ndryshimit është nanosekonda me shenjë, mund të jetë para epokës. `DirEntry` përmban `name`, `is_file` dhe `is_dir`, `name_str` kthen `None` kur emri nuk është UTF-8.

`AsDriverFile<D>` ekspozon `driver` dhe `driver_file`. `SendFileDriver` kërkon njëkohësisht `TcpDriver` dhe `FsDriver`, `send_file_raw` dërgon intervalin e skedarit te dorëza e rrjedhës, kthen numrin e bajteve të transferuar.

### Treguesit e rrjedhës dhe kanalet e shpërndarjes

Treguesit e rrjedhës vetëm huazojnë zotërimin, futures-t e kthyer nuk kanë vlerësim `Send`, `use<..>` kap huazimin me saktësi, prandaj llojet mbështellëse mund të mbajnë `&mut` përmes `.await`.

`AsyncReadRent` lexon me radhë në buferin e vet.

- `read`: kur ka sukses, `Ok(n)` bie në `0..=buf_cap()`, buferi me këto `n` bajta si para i inicializuar; `Ok(0)` do të thotë fund i hyrjes ose kapacitet i papërcaktuar.
- `read_vec`: shkruan me radhë përmes elementëve, e barabartë me një `read` mbi buferin e bashkuar.
- `&mut T` transferohet automatikisht.

`AsyncWriteRent` shkruan me radhë nga buferi i vet.

- `write`: çdo thirrje dërgon deri në një herë, numër i shkurtër është normal; `Ok(0)` do të thotë bufer bosh ose pranuesi nuk pranon më.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` transferohet automatikisht.

`AsyncReadAtRent` lexon në ofset me `&self`, nuk lëviz kursorin e skedarit; `&T` dhe `&mut T` transferohen të dyja.

`AsyncWriteAtRent` shkruan në ofset me `&mut self`, ekskluziv për të shmangur kryqëzimin; `&mut T` transferohet.

`AsyncReadManaged` huazon dritare vetëm-për-lexim, shmang kopjimin bajt-për-bajt.

- `fill_buf`: kthen dritaren e lexueshme menjëherë, dritare bosh do të thotë fund i hyrjes, gjatë huazimit rrjedha nuk mund të lëvizet.
- `consume`: tërheq `amt` bajta nga koka e dritares së fundit; nuk duhet të kalojë gjatësinë e asaj dritare, zbatimi mund ta ndysë ose të shkaktojë panik.
- `&mut T` transferohet automatikisht.

`LocalSpawn` shton në radhë një detyrë e mbështjellë te boja e përkatshme, detyra nuk ka `Send`, mund të kapë gjendje me një gjurmë si `Rc` dhe `RefCell`; `&T` dhe `Rc<T>` transferohen.

`Clock` lexon nanosekonda monotone nga boja e përkatshme, origjina çfarëdo, mund të krahasohet vetëm me leximet e së njëjtës orë; `&T` dhe `Rc<T>` transferohen.

`ReclaimHook` abonohet te rimëkmbja e boshësisë me frekuencë të ulët e cikelit, `on_reclaim` merr `now_ns` dhe kanali vendos sa gjendje të lirohet; metodat marrin `&self`, mund të regjistrohet direkt si `Rc<dyn ReclaimHook>`; `&T` dhe `Rc<T>` transferohen.

### Gabimet dhe rezultatet

`BufResult<T, B>` është `(io::Result<T>, B)`, edhe në dështim buferi kthehet bashkë, mund të çmontohet direkt me `let (res, buf)`.

`TraitError` merr parasysh `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` dhe `InvalidArg`, mund të konvertohet në `io::Error`: `Io` kalon siç është, variantët e tjerë mapohen në `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` dhe `InvalidInput`.

`assert_size!` fikson madhësinë në bajte në kohën e kompilimit: `assert_size!(T, 64)` saktësisht 64, `assert_size!(T <= 24)` vetëm ndal mbi 24.

`assert_align!` fikson rreshtimin në kohën e kompilimit: `assert_align!(T, 64)` kërkon rreshtim saktësisht 64 bajta.
