[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio exekuzio-runtimearen huts kontratu-geruza, buferen trukea, banaketa-biltzea, datuen artxibo-kudeaketa, tresnari-topologia, nukleo arteko esnateak, eta plataforma, protokolo eta fitxategi-eragile interfazeak estaltzen ditu.

Amaitutako sistema-deiak ibiliko dauden bitartean buferak mantendu behar dira, beraz `IoBuf` buferak jabe-token eta nukleoak behar duen helbide eta luzera bihurtzen ditu, deialdia itzulutakoan toketaz berreskuratzen da.

Bereizmen bera duten tokiek zuzenean jatorrizko pila-buferak idazten dituzte, deskonposaketa eta berreskurtatzeak ez du banaketa gehigarri sortzen; bereizmenak ez badira berdinak, token-taula bereizia erabiltzen da, eta hedatzean deskonposatutako elementuak berreskuratzen dira.

## Ezaugarri nuklearrak

- Dependentzia kanpo batarik ez: liburutegi estandarra soilik, erroreak eta diagnostikak eskuz idatzita, goiko geruak zehazki aurreratzeko.
- Bufer bakarrarentzat banaketa gehigarri bat ere ez: `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` eta marra finko propioen deskonposaketa jabetza trukatu besterik ez du.
- Kontainerak lekuan-ekidazten: `Vec<B>` eta `Box<[B]>` tokenak eta elementuak bereizmen berdinak izatean zuzenean jatorrizko pila-buferak idazten dira, bereizmen desberdinetan soilik token-taula bereizia banatzen da; deskonposaketa erdibidean panikoa gertatzen bada sortutako tokenak berreskuratzen dira, elementurik ez da galtzen.
- Plataforma banatzaile bat ere ez: plataforma-kodekuntza inongo ez da agertzen, detekzioa, nukleora lotzea eta esnatea sistema bakoitzaren atzeko-atalak exekutatzen du.
- Bide bakarreko esportazioa: mota publiko guztiak crate erraiz zuzenean inportatzen dira, adibidez `hio_trait::UdpBatch`.
- Kodekuntza-uneko bereizmen-assertzioak: `assert_size!` eta `assert_align!` egitura nagusien byte-tamaina eta lerrokatzea finkatzeko erabiltzen dira.

## Erabilerak eta interfazeak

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

Adibide osoa [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs)-en ikus dezakezu.

## Interfazeak

Buferak, banaketa-biltzea eta artxibo-kudeaketa ezaugarriak `unsafe` dira: inplementatzaileak helbideak mailegu-aldian egonkorak izatea bermatu behar du, eta tokenak banaketa-jabetza osoa mantentzen du.

### Buferen trukea

`IoBuf` irakurketa soilako bufera.

- `as_init`: hasieratutako aurrekari-prefixoa.
- `buf_ptr` / `buf_len` / `is_empty`: aurrekariaren helbidea, luzera eta huts-proba.
- `into_raw`: jabe-token, helbide eta luzeratan deskonposatzen du.
- `from_raw`: toketatik buferak berreskuratzen du, irakurketa eta idazketa bide bien deskonposaketa-ibilbideetan sortutako toketak onartzen ditu aldi berean.

`IoBufMut` idazketa-bufera, `IoBuf` eta `SetLen` jasotzen ditu.

- `as_uninit`: gaitasun osoko hasieratu gabeko ikuspegia.
- `buf_mut_ptr` / `buf_cap`: idazketa-helbidea eta gaitasun osoa.
- `into_raw_mut`: token, idazketa-helbide eta gaitasun osotan deskonposatzen du.

`SetLen` ikusgarri den hasieratutako luzera doitzeko.

- `set_len`: berriko luzerak ez du gaitasuna gainditu behar, azpiko byteak hasieratuak izan behar dira; gaitasun gehigarririk ez duen buferak zatia osorik mantentzen du ikusgarri.

`IoBuf` `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` eta `&'static str`-en gainean inplementatzen da; `IoBufMut` eta `SetLen` lehen hiruengan soilik inplementatzen dira.

### Banaketa-biltzea

`IoSliceRaw` eta `IoSliceMutRaw` `iovec` baten `#[repr(C)]` taula-elementuak dira, bakoitzak `EMPTY` taula-elementu konstante hutsa ematen du; `WSABUF` bereizmen desberdina du, eremu-zehazka bihurketa behar du.

`IoVecBuf` irakurketa soilako bufer-bektorea.

- `vec_len` / `total_len`: elementu kopurua eta hasieratutako luzeren batura.
- `into_raw_vec`: `min(vec_len, dst_li.len())` taula-elementu idazten ditu, idaztutako kopurua itzultzen du.
- `from_raw`: toketatik kontainerra berreskuratzen du.

`IoVecBufMut` idazketa bufer-bektorea.

- `vec_len` / `total_cap`: elementu kopurua eta gaitasun batura.
- `into_raw_mut_vec`: `min(vec_len, dst_li.len())` idazketa-taula-elementu idazten ditu.
- `from_raw`: toketatik kontainerra berreskuratzen du.
- `set_vec_len`: ordena jarraian luzera osoa banatzen du, jarraiko elementuak zerora ezartzen ditu.

`[B; N]` toketaz pila gainean jartzen du; `Vec<B>` eta `Box<[B]>` toketa eta elementuak bereizmen berdinak izatean lekuan-ekidazten dira, bereizmen desberdinetan soilik token-taula berria sortzen du.

### Datuen artxibo-kudeaketa

`UdpBatch` deialdi bakarrean bidaltzeko datagrama-artxiboa.

- `batch_len` / `batch_cap`: uneko datagrama kopurua eta hutsune kopuru maximoa.
- `into_raw_batch`: karga-taula-elementuak eta helburu-helbideak aldi berean idazten ditu, idaztutako kopurua `batch_len`, karga-taula eta helbide-taula hiruena arteko minimoa da.
- `from_raw_batch`: toketatik artxiboa berreskuratzen du.

`UdpBatchMut` deialdi bakarrean jasotzeko datagrama-artxiboa.

- `batch_len` / `batch_cap`: hutsune-kopurua eta hutsune kopuru maximoa.
- `into_raw_mut_batch`: idazketa karga-taula-elementuak idazten ditu.
- `from_raw_mut_batch`: toketatik artxiboa berreskuratzen du.
- `set_batch_len`: metadatuak ordena jarraian aplikatzen ditu, eman gabeko amaiera-hutsuneak zerora ezartzen ditu, `batch_len` ez da aldatzen.

`UdpPktMeta` datagrama baten osaketa-metadatuak.

- `addr`: jasotzean iturri-helbidea edo bidatzean helburu-helbidea.
- `len`: kargaren luzera.
- `gso_seg`: jaso-ealdeko kargada-urratsak emandako segmentuaren byte-tamaina, ez segmentu kopurua.
- `ecn`: datagramaren eskuarki-estekako jakinarazpen bita.

### Tresnari-topologia eta nukleora lotzea

`Topology` prozesu-eragiketa erabilgarri dauden nuklo-logikoak deskribatzen ditu, eta kokapen-estrategiaren arabera nukleora lotzeko helburua aukeratzen du.

- `probe`: lokaleko topologia detektatu.
- `allowed_cpu_li`: prozesuak exekuta ditzaketen nuklo-multzoa, kontaineraren `cpuset` eta `taskset` murrizketak ere barne.
- `select_core_li`: `Placement`-en arabera gehienez `cnt` nuklo aukeratu; `cnt` 0 bada edo erabilgarri multzoa hutsa bada, taula hutsa itzultzen du.
- `pin_current` / `pin_verify`: uneko hileta nuklo zehatz batera lotzen du, eta irakurketa-egiaztapena egiten du.

`Placement` lehenetsia `PerfCoreFirst`: lehen behar-nuklo nagusien hileta guztiak hartu, gero eraginkorra-nuklo nagusienak, azkenik bi nuklo moten hiperthreading anaia osatzen du; `Auto` lehen nuklo fisikoak betetzen du eta gero anaia-nukloak erabiltzen ditu, nuklo handiak eta txikiak bereizi gabe; `PinList` deitzailearen ordena mantentzen du, erabilgarri multzoa kanpoko zenbakiak baztertzen ditu, errepideko zenbakiak lehen agerpena bakarrik mantentzen ditu.

`CpuInfo` `id`, `kind` (`Perf` / `Eff`), `numa` eta `smt_group` erregistratzen ditu; nuklo fisiko bereko hiletak `smt_group` partekatzen dute. `CoreId` eta `NumaId` daudenei dagokien identifikatzaile-motak dira.

### Nukleo arteko esnateak eta deseraikitze-letroiak

Nuklo bakoitzak bere `!Send` lana-egoera bereziki du, beste nukloek eta kanpoko hiletek ezin dute askatu. `DropTicket` erakuslea eta bere askatze-funtzioa sortu-nukloari baino ez igorren, nukloaren hiletxiak exekutatzen du.

- `RemoteWake`: `wake` helburu-nukloaren gertaera-zikloa eteten du; `wake_from_core` lehenetsita `wake`-ra aurreratzen du, atzeko-atalak zuzeneko bidali-bidea erabiliteke bereizi.
- `DropReturn::send_ticket`: ekoiztailak letraa helburu-nukloari itzultzen dio; akatsenean letraa berreskuratzen du, berriz saia daiteke edo jabe-nukloa erabilgarri denean askatzeko utzi.
- `WakeSink`: helburu-nuklo aldeko letra-ilargia, `drop_return` ekoiztailaren erakuskorea hartzen du, `drain_ticket_li` letraz letraz exekutatzen du eta kopurua itzultzen du, `has_pending` nagusiko zikloak behar bada ken dezakeen ematen du; iturriak letraa exekutu edo mantendu behar du, baztertzeak defendatzen duen banaketa galtzea erakartzen du.
- `DropTicket`: `unsafe` `new` erakuslea eta askatze-funtzioa biltzen du, `exec_on_owner` jabe-nukloan exekutatzen du; ez da `Copy` eta ez `Drop`, letra berezia ezin da bikoizten exekutatu, baztertzea da zuzeneko galera, ez hileta okorrean isildasunez askatzea.

### Plataformak eta sare orokorra

`Platform` atzeko-atal bakarra hautatzen du, `Topo`, `Wake` eta `Driver` lotzen ditu.

- `probe_topo`: tresnari-topologia detektatu.
- `new_driver`: `DriverCfg`-ren arabera gertaera-ziklo-eragilea eta esnate-erakuskorea sortzen ditu, eragilea `Rc` gisa itzultzen du eta sortu duen hiletan geratzen da.

`IoDriver` nuklo bakarreko hiletxiak eragiten du.

- `flush_submit`: ilaratutako eragiriak bidaltzen ditu, nukleari eman dizkion kopurua itzultzen du; ziklo bakoitzean zenbat bidaltzen du `submit_all`-k erabakitzen du.
- `submit_wait`: lehen bidaltzen du eta gero bukaera itxaroten du, `None` bukaera, esnate edo seinala arte itxaroten du, `Some` itxaron denbira mugatzen du.
- `reclaim_idle`: hutsune berreskuratze hook-a, segundoko behin inguru, lehenetsia huts inplementazioa da.
- `local_wake`: zikloaren esnate-erakuskorea hartzeko.

`DriverCfg` eraztun gaitasuna deskribatzen du, atzeko-atal guztien artean orokorra.

- `sq_cap` lehenetsia 256, `cq_mult` 2, `fixed_fd_cap` 0, `submit_all` `true`.
- `cq_mult` bukaera ilara bidalketa ilararen arteko biderkatzailea da, 1 baino handiagoa bada zikloa bizituta dagoenean iristen diren bukatzeak xurgatzeko balio du.
- `fixed_fd_cap` 0 bada deskritore finko erregistroa itzaten du, atzeko-atalak eragiri-bakarrik deskritoreak bidaltzeko itzul daiteke.
- `submit_all` egia denean ziklo bakoitzean ilaratutako eragiri guztiak bidaltzen dira, bestela talaka bidaltzen dira.

`NetDriver` `IoDriver`-ren gainetik erakuskoriak eta bufer-pila bakarrik zehazten ditu.

- Lotutako motak: hileta artean mugitzen den `UnboundSock`, eragileak duen `Sock` eta `BufPool`, pilatik ateratzen den `ManagedBuf`.
- `sock_open` / `sock_adopt`: lehenak eragilearen hiletxean erregistratu gabeko erakuskorea irekitzen eta konfiguratzen du, itzultzen den `UnboundSock` hileta artean mugitzeko balio du; bigarrena helburu-nukloaren hiletxean hartzen du, erakuskora bakoitza behin bakarrik hartzen da.
- `sock_from_std_tcp` / `sock_from_std_udp`: konektatu edo lotutako liburutegi estandarraren erakuskoriak hartzen du, deskritorea ez du berriz irekitzen.
- `buf_pool_new`: `buf_cap` bufer sortzen ditu `buf_len` byte bakoitza.
- `sock_close`: erakuskorea itxi, eta nukleoak deskritorea askatzean amaitzen du.
- `sock_drop`: desegin kontratu sinkronikoa, lehenetsizuz atxikidia zuzenean baztertzen. Maila goiko deseginak horren bidez deitu-helburuan asegipenik gabe askatzen du, ez du zereginak ilara jartzen, ez du gertaeren zikloa martxan egotea eskatzen; atzeko planoak gainidaz dezake berehala erregistroa edo prest dauden hutsuneak itzultzeko.

`Domain` `V4` / `V6` da, `from_addr` helbidetik familia hartzen du。`SockType` `Stream` / `Dgram` da。`SockCfg` irekierako aukerak deskribatzen ditu: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` eta `v6_only`, lehenetsi guztiak itzalita edo `None`, sistemak erabakitzen du。

### Protokolo zuzenak eta fitxategi-eragileak

`TcpDriver` `NetDriver`-ren gainetik byte-lerro eragiriak ematen ditu.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`。
- `tcp_accept_unbound`: erregistratu gabeko erakuskorea eta aurkako helbidea itzultzen ditu, erakuskorea gero `sock_adopt`-ek hartzen du.
- `tcp_connect` / `tcp_connect_with`: bigarrena eskuradik lehenengo karga zatia eramango du, ezin badu atzeko-atalak konektatzean bidaltzen du.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: azkena zuzenean pila bidea `ManagedBuf` berreskuratzen du, byte kopurua ez du itzultzen.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: zero-copy erabilgarria ez denean ohiko bidaliari itzultzen da, nukleari emandako byte kopurua itzultzen du, kopiatu gabe izatea ez da konprometitzen.
- `tcp_shutdown`: `Shutdown`-ren arabera erdiez edo guztiz itxi.

`AsDriverSock<D>` socket bultuaren bidez eragilea eta erakuskorea erakusten du: `driver` `&Rc<D>` itzultzen du, `driver_sock` `&D::Sock` itzultzen du.

`KtlsKey` nukleoak TLS offloading-eko gakoen materiala gordetzen du: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` eta `seq`; `key_slice` / `iv_slice` baliodun byteak soilik itzultzen ditu; `Debug` gakoa ezkutatzen du; deseraikitzean volatile idazketarekin zerotzatzen du. `KtlsVersion` `Tls12` / `Tls13`, `KtlsCipher` `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` aukerako offloading ematen du: lehenetsita `ktls_raw_fd` `None` itzultzen du, `install_ktls` eutsi gabea ematen du, `&T` eta `&mut T` automatikoki aurreratzen dira.

`UdpDriver` asinkrono eta blokeo-gabe bi bide ematen ditu aldi berean.

- `udp_bind` / `udp_connect` / `udp_local_addr`; konektatzean erabiltze erosoagoa den datagrama konektatutako deialdiak erabil daitezke.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: atzeko-atalak onartu gabe baztertu ditzake; `gso_max_seg` segmentu bakoitzeko karga byte kopurua da, 1 erabilgarri ez dela esan nahi.
- `udp_recv_from` / `udp_send_to`: datagrama bakarra.
- `udp_recv_batch` / `udp_send_batch`: datagrama kopurua itzultzen du, byte kopurua ez.
- `udp_send_gso`: `seg_size` arabera jarraian segmentutan zatitzen du, karga totalaren byte kopurua itzultzen du, ez segmentu kopurua.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: behin bakarrik saiatzen dira, `WouldBlock` edo `EAGAIN` balu soilik `None` itzultzen dute.

`UdsDriver` bidearen bidez tokiko itsurak bateratzen ditu.

- `uds_bind`: entzun-erakuskorea sortzen eta lotzen du, zuzenean eragileak mantentzen du.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: mezuekin atomikoki bidatu eta jasotako eskuarnasa natiboen zerrenda.

`WatchDriver` eta `MountWatchDriver` sistemaren monitorizazioa eta muntaketa-aldaketak gertaera-ilo berean integratzen dituzte.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` eta `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` eta `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` eta `TtyDriver` plataforma arteko prozesu-sortaketa eta terminal-modu itunak eskaintzen dituzte, non `ProcSignal` `Interrupt`, `Terminate`, `Kill`, `Suspend` eta `Resume` barne hartzen dituen.

`FsDriver` `IoDriver`-ren gainetik fitxategi eta direktorio eragiriak ematen ditu.

- `direct_supported`: lehenetsia `false`; egia denean deitzaileak `OpenOpt::direct` saiatzen du.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: erakuskorea kontsumitzen du, itxita berriro erabiltzea kodekuntza-akatsa da.
- `file_drop`: desegin kontratu sinkronikoa, lehenetsizuz atxikidia zuzenean baztertzen. `File` deseginatzen denean, horren bidez deitu-helburuan asegipenik gabe askatzen du, `file_close`-rekin bi ibilbide osatzen du; atzeko planoak gainidaz dezake sinkronikoki deskribatzaileak eta blokeo-egoera itzultzeko.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` irekiera aukerak deskribatzen ditu: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` eta `mode`, lehenetsi ez du bereziki baimenik eskatzen, `mode` lehenetsia `0o666`. Atzeko-atalak `direct` betez ezin badu, irekierak akatsa egingo du, ez du isildasunean buferatzen; `no_cache` baztertu daiteke.

`SyncMode` `Data`, `Barrier` eta `Full` da, azkenak indartsuena, tresnari ahulagoa bada lortzen den indartsuen berrizkaria exekutatzen du eta arrakastak ematen du. `Advise` `DontNeed`, `Sequential` eta `Random` da.

`FileStat` `size`, `is_file`, `is_dir` eta `mtime_ns` ditu, aldaketa-denbora zeinu-dun nanosegundotan da, gertaera baino lehen egon daiteke. `DirEntry` `name`, `is_file` eta `is_dir` ditu, `name_str` izena UTF-8 ez denean `None` itzultzen du.

`AsDriverFile<D>` `driver` eta `driver_file` erakusten ditu. `SendFileDriver` `TcpDriver` eta `FsDriver` aldi berean eskatzen ditu, `send_file_raw` fitxategi tarte bat itsuro erakuskorari bidaltzen dio, transferitu den byte kopurua itzultzen du.

### Itsuro ezaugarriak eta programazio hook-ak

Itsuro ezaugarriak jabetza soilik mailegatzen dute, itzultzen den futurik ez du `Send` murrizketarik, `use<..>` zehaztasunez mailegua harrapatzen du, beraz bultu-motak `.await`-en zehar `&mut` mantendu dezakete.

`AsyncReadRent` bere buferetan jarraian irakur

- `read`: arrakastan `Ok(n)` `0..=buf_cap()` tartean dago, buferak `n` byte hauek hasieratutako aurrekari gisa ditu; `Ok(0)` sarrera amaiera edo gaitasunik ez ematea adierazten du。
- `read_vec`: elementuen artean ordena jarraian idazten du, konkatatutako bufer baten gainean `read` bakarra egitearen baliokidea da。
- `&mut T` automatikoki aurreratzen du。

`AsyncWriteRent` bere buferetatik jarraian idazten du。

- `write`: deialdi bakoitzean gehienez bidalketa bakarra, kopuru txikia normala da; `Ok(0)` bufer hutsa edo jaso-aldeak ez duela berriro onartzen adierazten du。
- `write_vec`, `flush`, `shutdown`。
- `&mut T` automatikoki aurreratzen du。

`AsyncReadAtRent` `&self`-rekin desplazamenduan irakurten du, fitxategi-kurtsorea ez du aurreratzen; `&T` eta `&mut T` biek aurreratzen dute。

`AsyncWriteAtRent` `&mut self`-rekin desplazamenduan idazten du, esklusiboa ezteitzeko; `&mut T` aurreratzen du。

`AsyncReadManaged` irakurketa soilako leihoa maileguan ematen du, byte-z-erako kopia saihesteko。

- `fill_buf`: berehala irakurtzeko leihoa itzultzen du, leiho hutsak sarrera amaiera adierazten du, mailegu-aldian itsurra ezin da berriz mugitu。
- `consume`: aurreko leihoaren burutik `amt` byte erretiratzen ditu; ez du leihoaren luzera gainditu behar, inplementazioak mozketa edo panika egin dezake。
- `&mut T` automatikoki aurreratzen du。

`LocalSpawn` bere nukloan kaxa-lana bat ilaratzen du, lanak `Send` murrizketarik ez du, `Rc` eta `RefCell` bezalako hileta bakarreko egoerak harrapatu ditzake; `&T` eta `Rc<T>` aurreratzen dituzte。

`Clock` bere nuklotik monotono nanosegundoak irakurten ditu, jatorria ausarta da, erloju bereko irakurketekin soilik konpara daiteke; `&T` eta `Rc<T>` aurreratzen dituzte。

`ReclaimHook` zikloaren maika hutsune berreskuratzea harpikatzen du, `on_reclaim` `now_ns` jaso eta hook-ak zenbat egoera askatuko den erabakitzen du; metodoak `&self` hartzen du, `Rc<dyn ReclaimHook>`-rekin zuzenean izena eman daiteke; `&T` eta `Rc<T>` aurreratzen dituzte。

### Akatsak eta emaitzak

`BufResult<T, B>` `(io::Result<T>, B)` da, akatsak baditu ere buferak batera itzultzen ditu, `let (res, buf)` zuzenean desegon daiteke。

`TraitError` `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` eta `InvalidArg` estaltzen ditu, `io::Error` bihur daiteke: `Io` bezala pasatzen da, beste bariantzak `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` eta `InvalidInput` bihurtzen dira。

`assert_size!` kodekuntza-uneko byte-tamaina finkatzen du: `assert_size!(T, 64)` 64 zehazki da, `assert_size!(T <= 24)` 24 gainditzeko debekatzen du soilik。

`assert_align!` kodekuntza-uneko lerrokatzea finkatzen du: `assert_align!(T, 64)` 64 byte-ko lerrokatze zehatza eskatzen du。
