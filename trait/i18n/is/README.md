[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Hrein samningslager hio-keyrsluskerfis, sem hefur umsjón við bufraflutning, skaut og safn, gagnapakka-vinnslu, hagnámargerð, kjarnahlutskipta vöknun, og vaeðis-, samskipta- og skráarhneykla-tilgangi.

Kreppukallir þurfa samt að halbuðu bufnum á meðan þeir eru í gangi, þess vegga skilur `IoBuf` bufinn í eigandavottorð og heimild sem kjarnið þurfa (heitur og lengd) og vottorðið endurmyndar bufinn þegar kallinn skrifast til baks.

Vottorð með sömu röðun endurskrifa upprunalega haubufina beint; skipting og endurmyndun skapa enga aukaúthöfnun. Þegar vottorðshöpun er önnur, er beint sjálfstæðri vottorðataflu og lið sem skipt var er endurheimt við upplausn。

## Mikvæstu eiginleikar

- Engar ytri hásköpunir: aðeins staðallibrary, villur og greiningar handskrifaðar, efri lögum gefinn gegnsæll áframflutningur。
- Engin aukaúthöfnun fyrir einn buf: skipting á `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` og sjálfskipuðum fastlengdarfönum flytur einungis eigandahlut.
- Í stað endurskrift: `Vec<B>` og `Box<[B]>` endurskrifa upprunalega haubufina beint þegar vottorð og lið eru með sömu röðun; aukið vottorðatafla er aðeins úthöfnuð þegar röðun er önnur; kvillaupplausn skiptingar endurheimtir þegar þegar skapað vottorð, engin liðsgufa.
- Engin vaeðigreining: engin staðla-afhendingar-urritun fyrir neitt vaeði; rannsókn, kjarnaspeningur og vöknun eru hönnun hvert kerfislýsandi bakenda.
- Ett stefnusafnaður: allir opinberar tegundir eru innihalin beint úr rót crate, t.d. `hio_trait::UdpBatch`.
- Ritunartíma röðunarskrif: `assert_size!` og `assert_align!` fest fastlengd og jöfnun lykilhagna.

## Notkun og innihald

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

Fullkunnur sýning: [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Innihald

Buf-, skaut-safn- og pakka-aðferðir eru allar `unsafe`: útfærslar verða að tryggja að heitir séu stöðugir undir lántíma og að vottorð eigi fullkomlega eigandahlut á úthöfnun.

### Bufraflutningur

`IoBuf` aðeins-lagnafni.

- `as_init`: stillt fyrrihluti.
- `buf_ptr` / `buf_len` / `is_empty`: heitur, lengd og auðkunn fyrrihluta.
- `into_raw`: skipt í eigandavottorð, heitur og lengd.
- `from_raw`: endurmyndar buf úr vottorði, tekur við vottorðum frá bæði les- og skrifa-skiftunarleiðum.

`IoBufMut` skrifanlegur buf, arfar eftir `IoBuf` og `SetLen`.

- `as_uninit`: óstillt sýni yfir alla rúmgötuna.
- `buf_mut_ptr` / `buf_cap`: skrifanlegur heitur og heildarrúmgæti.
- `into_raw_mut`: skipt í vottorð, skrifanlegan heit og heildarrúmgæti.

`SetLen` stillir sýnilega stillta lengd.

- `set_len`: ný lengd má ekki fara yfir rúmgæti; byltir undir henni þurfa að vera stillt; buf án auka rúmgætis heldur heildina sýnilega.

`IoBuf` útfært fyrir `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` og `&'static str`; `IoBufMut` og `SetLen` einungis fyrir fyrstu þrjú.

### Skaut og safn

`IoSliceRaw` og `IoSliceMutRaw` eru `#[repr(C)]` lið sem svara til `iovec`, hvert með auðliðfastann `EMPTY`; `WSAFBUF` hefur aðra röðun og krefst reitafyrir-reitaviðvinnslu。

`IoVecBuf` aðeins-lagna bufhvirla。

- `vec_len` / `total_len`: fjöldi liða og summa stillta lengda。
- `into_raw_vec`: skrifar `min(vec_len, dst_li.len())` liði, skilar fjölda skrifaðra。
- `from_raw`: endurmyndar hleðslu úr vottorði。

`IoVecBufMut` skrifanleg bufhvirla。

- `vec_len` / `total_cap`: fjöldi liða og summa rúmgætis。
- `into_raw_mut_vec`: skrifar `min(vec_len, dst_li.len())` skrifanlegu lið。
- `from_raw`: endurmyndar hleðslu úr vottorði。
- `set_vec_len`: dreifir heildarlengd í röð, lið í kappið stillt á núll。

`[B; N]` setur vottorð á hlaup; `Vec<B>` og `Box<[B]>` endurskrifa í stað þegar vottorð og lið eiga sömu röðun, annars er ný vottorðatafla byggð。

### Gagnpakka-vinnsla

`UdpBatch` gagnapakki sem sendur í einu kalli。

- `batch_len` / `batch_cap`: gjörlegur fjöldi gagnpakka og hámarksfjöldi slóða。
- `into_raw_batch`: skrifar bæði hleðslulið og markheita samstundis; skrifaður fjöldi er minnasti af `batch_len`, hleðslutöflu og heitatöflu。
- `from_raw_batch`: endurmyndar pakka úr vottorði。

`UdpBatchMut` gagnapakki sem tekur við í einu kalli。

- `batch_len` / `batch_cap`: fjöldi slóða og hámarksfjöldi slóða。
- `into_raw_mut_batch`: skrifar skrifanlegu hleðslulið。
- `from_raw_mut_batch`: endurmyndar pakka úr vottorði。
- `set_batch_len`: bætir við gögnum í röð, óskilgreindir slóðir aftan á stillt á núll; `batch_len` breytist ekki。

`UdpPktMeta` lokagögn fyrir einn gagnpakka。

- `addr`: upprunalegur heitur við móttöku eða markheiti við sendingu。
- `len`: lengd hleðslu。
- `gso_seg`: byltar stærð skiptis sem móttakulið skýrir, ekki fjöldi skipta。
- `ecn`: skýr samþjötkunartilkynning bít gagnpakka。

### Hagnámargerð og kjarnaspeningur

`Topology` lýsir stýrðum kjörnum sem aðgengileg eru ferli og velur kjarnaspenningu markmið samkvæmt setningarstefnu。

- `probe`: greinir staðbundiða mæling。
- `allowed_cpu_li`: hlutur kjarna sem ferlið getur keyrt á, endurspeglar þegar `cpuset` og `taskset` takmarkanir í límmun。
- `select_core_li`: velur í hámarki `cnt` kjarna samkvæmt `Placement`; skilar tómri töflu þegar `cnt` er 0 eða viðbúið er tómt。
- `pin_current` / `pin_verify`: festir núverandi þráð á tilgreindan kjarna og les aftur til staðfestingar。

`Placement` sjálfgefin er `PerfCoreFirst`: tekur fyrst aðalgreininga á afköðunarkjörnum, síðan á virknotkunarkjörnum og að lokum fyllir SMT-bræður beggja tegunda; `Auto` fyllir einkenniskjarna fyrst síðan bræðukjarna, greinir ekki stóra/líkla; `PinList` heldur kalliðröð, hendir heit af öðrum en viðbuiðnum, tvíræðir heitir halda fyrsta skilgreiningu。

`CpuInfo` skráir `id`, `kind` (`Perf` / `Eff`), `numa` og `smt_group`; þræðir á sama einkenniskjarna deila `smt_group`. `CoreId` og `NumaId` eru samsvarandi kennitergundir。

### Kjarnahlutskipt vöknun og niðurlausningartíö

Hver kjarni eiginleikar sinna `!Send` verktöflun; annir kjarnar og ytri þræðir geta ekki eytt henni. `DropTicket` sendir einungis vísi og eyðsluaðgerð til baka á búskapakjarnann, þar kjarnarþráðurinn keyrir hana。

- `RemoteWake`: `wake` truflar atburðarspila markkjarna; `wake_from_core` framan á `wake` sjálfgefið; bakenda getur sérstökvað bein-sendingu leið。
- `DropReturn::send_ticket`: framleiðandi sendir tíö beint á markkjarnann; við skort tekur tíö aftur, má reyna aftur eða biða þar til eigandakjarni er aðgengilegur。
- `WakeSink`: tíóreiða á markkjarna hlið; `drop_return` tekur framleiðanda handfang, `drain_ticket_li` keyrir hvert tíö til baka og skilar fjölda, `has_pending` gefur meginhringjar að skila að nauðsynleg er hringra; skilgreiðsla verður að keyra eða halda tíö—göfgur skiptar úthöfnun sem hennar vörðar。
- `DropTicket`: óöryggið `new` skref vísi og eyðsluaðgerð; `exec_on_owner` keyrir á eigandakjarna; hvorki `Copy` né `Drop`—sama tíö getur ekki keyrt tvisvar, skiptur er greinileg gufa, ekki hljóðlaus eyðsla á röngum þráði。

### Væði og almennt net

`Platform` velur bakenda einu sinni, tengir `Topo`, `Wake` og `Driver`。

- `probe_topo`: greinir mæling mælinga。
- `new_driver`: býr til atburðaspila hneykla og vöknun handfang samkvæmt `DriverCfg`; hneykllinn skilaður sem `Rc` og haldist á þráðinum sem gerði hann。

`IoDriver` er keyrt af ein-kjarna þráði。

- `flush_submit`: sendir biðrar atriðir, skilar fjölda send í kjarna; hve mikið hver hring er ráðist af `submit_all`。
- `submit_wait`: sendir fyrst síðan bíður eftir loki; `None` bíður eftir lokum, vöknun eða boð; `Some` takmarkar bíðtíma。
- `reclaim_idle`: þýðingur eyðsluhreinsun, u.þ. einu sinni á sekúndu, sjálfgefin tóm útfærsla。
- `local_wake`: tekur vöknun handfang þessa hringjar。

`DriverCfg` lýsir hringjarúmgæti, sameiginlegt fyrir alla bakenda。

- Sjálfgefin: `sq_cap` er 256, `cq_mult` er 2, `fixed_fd_cap` er 0, `submit_all` er `true`。
- `cq_mult` er hlutfall loka- vs. sendingarreiðu; meira en 1 getur tekið við lokum sem kjarnast í hringnum er upptekinn。
- Þegar `fixed_fd_cap` er 0 er fast skýringa skráslu lokað; bakenda hringst aftur í skýringasendingu per atrið。
- Þegar `submit_all` er satt sendast allir biðrar atriðir hver hring; annars sendir í hlutum。

`NetDriver` ofan á `IoDriver` leggur einungis til handfanga og bufhöfn。

- Tengd tegundir: `UnboundSock` (færar milli þræða), `Sock` og `BufPool` (haldin af hneykli), `ManagedBuf` (tekinn úr höfn)。
- `sock_open` / `sock_adopt`: fyrra opnar og stillir óskráðan handfang á hneyklaþráð; skilaður `UnboundSock` er færanlegur milli þræða; serra tekur við á markkjarna þráði; hver handfangur tekur einu sinni。
- `sock_from_std_tcp` / `sock_from_std_udp`: tekur við staðallibrary handfanga sem er lokið tengdum eða bundnum, opnir ekki aftur skýring。
- `buf_pool_new`: býr til bufhöfn með `buf_cap` bufum af `buf_len` byltum hver。
- `sock_close`: lokar handfanga, lokið þegar kjarninn hefur falið skýringu。
- `sock_drop`：Samtímis niðurskurðarsamningur, í grunnsetningu er handfangið beint falið. Efri niðurskurður losar handfangið án aukaunar í kallþráðnum í gegnum það, setur ekki verkefni í biðröð og þarf ekki að atburðahringurinn sé í gangi; bakendið getur yfirskrifað það til að skila skráningarskráningunni eða tilbúnum slóðum strax.

`Domain` er `V4` / `V6`; `from_addr` ákvarðar fjölskyldu af heita. `SockType` er `Stream` / `Dgram`. `SockCfg` lýsir opnunarmöguleikum: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` og `v6_only`; sjálfgefinn allir lokaðir eða `None`, ákveðið af kerfi。

### Rétthólfar samskiptamælingar og skráarhneyklar

`TcpDriver` ofan á `NetDriver` veitir byltstreymu atriði。

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`。
- `tcp_accept_unbound`: skilar óskráðum handfanga og mótafara heita; handfangur er síðar tekinn við með `sock_adopt`。
- `tcp_connect` / `tcp_connect_with`: serra getur sent fyrsta hleðsluskil í handfögnun; bakendar sem geta ekki sent senda eftir tengingu lokið。
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: síðasta tekur beint `ManagedBuf` úr höfn og skilar ekki lengur byltafjölda。
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: þegar núllskráning er óvirk hringst aftur í venjulega sending; skilar byltum send í kjarna, ekki lofar um ó-skrun。
- `tcp_shutdown`: hálf-lokun eða full lokun samkvæmt `Shutdown`。

`AsDriverSock<D>` sýnir hneykla og handfang úr samskiptamunapökkunni: `driver` skilar `&Rc<D>`, `driver_sock` skilar `&D::Sock`。

`KtlsKey` varðbergir kjarna TLS aflutnings lykilágæti: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` og `seq`; `key_slice` / `iv_slice` skilar einungis gildum byltum; `Debug` felur lykil; niðurlausn nullegur með volatile skrift. `KtlsVersion` er `Tls12` / `Tls13`, `KtlsCipher` er `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`。

`AsKtlsFd` veitir valfrjálsan aflutning: `ktls_raw_fd` skilar `None` sjálfgefið, `install_ktls` skilar óstyrt; `&T` og `&mut T` framan sjálfkrafa。

`UdpDriver` veitir bæði ókallaða og ókreppulega leiðir。

- `udp_bind` / `udp_connect` / `udp_local_addr`; eftir tengingu eru ódýrari tengd gagnpakka kallið tiltæk。
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: bakendar geta tekið við og hunsað; `gso_max_seg` er byltafjöldi per skipti, 1 merkir óvirkt。
- `udp_recv_from` / `udp_send_to`: einn gagnpakki。
- `udp_recv_batch` / `udp_send_batch`: skilar fjölda gagnpakka, ekki byltafjölda。
- `udp_send_gso`: skiptir í samfellt skipti af `seg_size`, skilar heild byltum hleðslu, ekki skiptafjölda。
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: ein reynsla; aðeins `WouldBlock` eða `EAGAIN` skilar `None`。

`UdsDriver` sameinar staðbundnar streymur með slóð。

- `uds_bind`: býr til og binder hlýðandi handfang, haldinn beint af hneykli。
- `uds_listen` / `uds_accept_unbound` / `uds_connect`。
- `uds_recv` / `uds_send` / `uds_shutdown`。
- `UdsHandlePassDriver`: Atómleg sending og móttöka á upprunalegum handföngulista með skilaboðunum.

`WatchDriver` og `MountWatchDriver` sameina kerfiseftirvögnun og breytingar á vólumantögn í sama atburðahring.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` og `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` og `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` og `TtyDriver` veita fjölborðslaugar samninga fyrir ferlisbúning og lokaforritsmyndir, þar sem `ProcSignal` nær yfir `Interrupt`, `Terminate`, `Kill`, `Suspend` og `Resume`.

`FsDriver` ofan á `IoDriver` veitir skráa og munnstaða atriði。

- `direct_supported`: sjálfgefið `false`; þegar satt kallar reiðskilandi `OpenOpt::direct`。
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`。
- `file_close`: neytir handfanga, notkun eftir lokun er ritunarvilla。
- `file_drop`：Samtímis niðurskurðarsamningur, í grunnsetningu er handfangið beint falið. Þegar `File` er niðurskúrað er handfangið losað án aukaunar í kallþráðnum í gegnum það, sem myndar tvíspor með `file_close`; bakendið getur yfirskrifað það til að skila lýsingu og læsingarástandi samtímis.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`。

`OpenOpt` lýsir opnunarmöguleikum: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` og `mode`; sjálfgefinn biður enga heimild, `mode` sjálfgefið `0o666`. Ef bakendi getur ekki uppfyllt `direct` virkjar opnunarvilla, engin hljóðlaus vöðrun; `no_cache` getur verið hunsað。

`SyncMode` er `Data`, `Barrier` og `Full`; síðasti er styrklegstur—þegar tækið er veikara keyrir styrklegasta fáanlegri vöðrun og skilar sigri. `Advise` er `DontNeed`, `Sequential` og `Random`。

`FileStat` inniheldur `size`, `is_file`, `is_dir` og `mtime_ns`; uppfærslutími er merkur sekúndum, kann vera fyrir tíma aldar. `DirEntry` inniheldur `name`, `is_file` og `is_dir`; `name_str` skilar `None` þegar heiti er ekki UTF-8。

`AsDriverFile<D>` sýnir `driver` og `driver_file`. `SendFileDriver` krefst bæði `TcpDriver` og `FsDriver`; `send_file_raw` sendir skráarsvið í streymuhandfang, skilar sendum byltum。

### Streymaeðki og skipunakrókar

Streymaeðki lána einungis eigandahlut; skiluðir framtíðir ber enga `Send` takmörkun; `use<..>` gripar nákvæmlega lán, þannig pökkunartegundir geta haldið `&mut` yfir `.await`。

`AsyncReadRent` les í röð í eigin bufra。

- `read`: við sigurför `Ok(n)` fellur í `0..=buf_cap()`, bufri hefur þessar `n` byltir sem stillt fyrrihluti; `Ok(0)` merkir inntaksloka eða engin rúmgæti veitt。
- `read_vec`: skrifar í röð yfir liði, jafngilt við eina `read` á sameindri bufri。
- `&mut T` framan sjálfkrafa。

`AsyncWriteRent` skrifar í röð frá eigin bufri。

- `write`: í hámarki ein sending per kalli; skammur talning er eðlileg; `Ok(0)` merkir tóm bufra eða móttakandi tekur ekki við lengur。
- `write_vec`, `flush`, `shutdown`。
- `&mut T` framan sjálfkrafa。

`AsyncReadAtRent` les á afli með `&self` án þess að hreyfa skráaspyrki; bæði `&T` og `&mut T` framhald。

`AsyncWriteAtRent` skrifar á afli með `&mut self`, einkalegi til að forðast samfærslu; `&mut T` framan。

`AsyncReadManaged` lánar aðeins-lagt glugga, forðar bylt-til-bylts skrun。

- `fill_buf`: skilar glugga tilbúinn að lesa; tómur gluggi merkir inntaksloka, streymi hreyfist ekki meir á meðan lán er。
- `consume`: hleypir `amt` byltum frá haus síðasta glugga; má ekki fara yfir lengd gluggans, útfærsla getur stytt eða kveðið til kvilla。
- `&mut T` framan sjálfkrafa。

`LocalSpawn` raðar safnað verk á heimkjarna; verkið ber ekki `Send` og getur gripið einþráðsstöðu eins og `Rc` og `RefCell`; `&T` og `Rc<T>` framhald。

`Clock` les vaxandi náttúðum frá heimkjarna; upphafspunktur valfrjáls, samanburður aðeins við sömu klukkulestur; `&T` og `Rc<T>` framhald。

`ReclaimHook` skrást í hringjarar lágspennu vöðrun; `on_reclaim` tekur við `now_ns` og hálkan ákvarðar hversu mikið verktöflu er látið; aðferðir taka `&self`, skráanlegt beint sem `Rc<dyn ReclaimHook>`; `&T` og `Rc<T>` framhald。

### Villir og niðurstöður

`BufResult<T, B>` er `(io::Result<T>, B)`; jafnvel við villa skilur bufra samt; getur líkt og `let (res, buf)` þegarþrot。

`TraitError` hefur umsjón `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` og `InvalidArg`; getur breyst í `io::Error`: `Io` fram sem er, aðrar tegundir samsvara `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` og `InvalidInput` í særi röð。

`assert_size!` festir byltastærð á ritunartíma: `assert_size!(T, 64)` skilar nákvæmlega 64; `assert_size!(T <= 24)` bannar aðeins yfir 24。

`assert_align!` festir jöfnun á ritunartíma: `assert_align!(T, 64)` krefst jöfnunar nákvæmlega 64 byltum。
