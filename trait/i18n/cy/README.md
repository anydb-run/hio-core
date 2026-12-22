[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Haen gwfrdfeydd pur y rhedegyn hio, yn cwmpasu trosglwyddiad bffwrdd, gwasgaru-gasglu, prosesu bach data, tobyddraeth gwydrau, golygu rhwng-groen, a rhyngwynebau platfform, protocol a chydraddolion ffeil.

Rhaid cadw'r bffwrdd tra bod galw system cwblhollol ar y ffordd, felly mae `IoBuf` yn torri'r bffwrdd i ddefnyddio tocyn perchen a'r cyfeiriad a'r hyd sydd eu hangen ar y niwcl; ar ôl i'r galw ddychwelyd, mae'r tocyn yn hadlu'r bffwrdd.

Mae tocynnau yn un ffiniau yn ailysgrifennu'r bffwrdd bwl gwreiddiol yn uniongyrchol; nid yw torri na hadlu'n creu dosbarthiad ychwanegol; pan fo ffiniau'r tocyn wahanol, mae'n droi at ddefnyddio tabl tocynnau annibynnol, ac yn adfer elfennau wedi'u torri ar y pryd yn ymestyn.

## Nodweddion craidd

- Dim dibyniaeth allanol: llyfrgell safonol yn unig; mae gwallau a chanfodion wedi'u llennu â llaw, ar gael i haennoau uchaf eu cyfrannu hyderus.
- Dim dosbarthiad ychwanegol ar gyfer bffwrdd unigol: mae torri `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` a fframiau hyd-sefydlydd personol dim ond yn trosglwyddo berchen.
- Ailysgrifennu mewn lle ar gyfer cymwysiadau: mae `Vec<B>` a `Box<[B]>` yn ailysgrifennu'r bffwrdd bwl gwreiddiol yn uniongyrchol pan fo ffiniau'r tocyn ac elfen yn gyfnewidiol; dim ond pan fo gwahanol y caiff tabl tocynnau ar wahân ei gadw; os panicaiddo torri yn y canol, adferir tocynnau wedi'u cynhyrchu, heb elfennau goll.
- Dim canghennau platfform: nid yw unrhyw gyflwr cyflwyno platfformol yn ymddangos; mae archwilio, peniwbio croen a golygu wedi'u gweithredu gan ochrau cael y system.
- Allbwn lôn unigol：mae pob math cyhoeddus yn cael ei fewnosod o gwreudd y crate yn uniongyrchol, er enghraifft `hio_trait::UdpBatch`。
- Datgynhyrchion ffiniau cyfnod cyflwyno：mae `assert_size!` a `assert_align!` yn cael eu defnyddio i sefydlu maint bytedau a lliniad structiau allweddol。

## Defnydd a Rhyngwyneb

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

Gweld dangosiant cyflawn yn [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs)。

## Rhyngwyneb

Mae nodweddion bffwrdd, gwasgaru-gasglu a phrosesu bach oll yn `unsafe`: rhaid i'w gweithredwr sicrhau bod cyfeiriadau'n sefydlog o fewn terfyn y priniad, a bod y tocyn yn dal berchen llawn ar y dosbarthiad.

### Trosglwyddiad Bffwrdd

`IoBuf` bffwrdd darllenol yn unig.

- `as_init`: rhagosbar wedi'i dechrau.
- `buf_ptr` / `buf_len` / `is_empty`: cyfeiriad, hyd a phenderfyniad gwag y rhagosbar.
- `into_raw`: torri i ddefnyddio tocyn perchen, cyfeiriad a hyd.
- `from_raw`: hadlu'r bffwrdd trwy'r tocyn; yn derbyn tocynnau a gynhyrchir gan y ddau lôn torri (darllen a sgrifennu).

`IoBufMut` bffwrdd sgrifennadwy, yn etifeddu `IoBuf` a `SetLen`。

- `as_uninit`: golygfa andechrau ar y cyfanswm gwerthiant.
- `buf_mut_ptr` / `buf_cap`: cyfeiriad sgrifennadwy a chyfanswm gwerthiant.
- `into_raw_mut`: torri i ddefnyddio tocyn, cyfeiriad sgrifennadwy a chyfanswm gwerthiant.

`SetLen` yn newid hyd gweladwy'r ran wedi'i dechrau.

- `set_len`: ni all yr hyd newydd orrhain y gwerthiant; rhaid i'r bytedau o dan hynny fod wedi'u dechrau; mae bffwrdd heb gwerthiant ar gael yn cadw'r cyfan yn weledadwy.

Mae `IoBuf` wedi'i osod ar `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` a `&'static str`; mae `IoBufMut` a `SetLen` wedi'u osod ar y tri chynharaf yn unig.

### Gwasgaru-Gasglu

Mae `IoSliceRaw` a `IoSliceMutRaw` yn eitemau tabl `#[repr(C)]` cyfatebol i `iovec`, pob un yn darparu cysonyn eitem wag `EMPTY`; mae gweithrediad `WSABUF` wahanol, angen ei drawsnewid maes-wa-maes.

`IoVecBuf` fector bffwrdd darllenol.

- `vec_len` / `total_len`: nifer yr elfennau a swm hydau wedi'u dechrau.
- `into_raw_vec`: ysgrifennu `min(vec_len, dst_li.len())` o eitemau tabl, gan dychwelyd nifer y gennyn ysgrifenedig.
- `from_raw`: hadlu'r cymhwysiad trwy'r tocyn.

`IoVecBufMut` fector bffwrdd sgrifennadwy.

- `vec_len` / `total_cap`: nifer yr elfennau a swm y gwerthiant.
- `into_raw_mut_vec`: ysgrifennu `min(vec_len, dst_li.len())` o eitemau sgrifennadwy.
- `from_raw`: hadlu'r cymhwysiad trwy'r tocyn.
- `set_vec_len`: dosbarthu'r hyd cyffredinol yn drefn, gan osod yr elfennau dilynol yn sero.

Mae `[B; N]` yn gosod y tocyn ar y stack; mae `Vec<B>` a `Box<[B]>` yn ailysgrifennu mewn lle pan fo ffiniau'r tocyn ac elfen yn gyfnewidiol, dim ond pan fo gwahanol y caiff tabl tocynnau ar wahân ei adeiladu.

### Prosesu Bach Data

`UdpBatch` bach datagramau i'w hanfon mewn un galw.

- `batch_len` / `batch_cap`: nifer datagramau presennol a nifer mwyaf sleoedd.
- `into_raw_batch`: ysgrifennu eitemau llwyth a chyfnerchiadau at yr un pryd; nifer y gennyn ysgrifenedig yw gwerth lleiaf `batch_len`, y tabl llwyth a'r tabl cyfnerchiadau.
- `from_raw_batch`: hadlu'r bach trwy'r tocyn.

`UdpBatchMut` bach datagramau i'w derbyn mewn un galw.

- `batch_len` / `batch_cap`: nifer sleoedd a nifer mwyaf sleoedd.
- `into_raw_mut_batch`: ysgrifennu eitemau llwyth sgrifennadwy.
- `from_raw_mut_batch`: hadlu'r bach trwy'r tocyn.
- `set_batch_len`：gweithredu metadata yn drefnol, gan osod sleoedd gwaith di-rholedig yn sero, heb newid `batch_len`。

`UdpPktMeta` metadata gorffen ar gyfer datagram unigol.

- `addr`: cyfeiriad ffynhonnell ar dderbyn neu gyfeiriad cyfnerchiad ar anfon.
- `len`: hyd y llwyth.
- `gso_seg`: maint bytedau segment a hysbysir gan ddatgargrau'r ochr derbyn, nid nifer segmentau.
- `ecn`: bit hysbysu cwbans glir y datagram.

### Tobyddraeth Gwydrau a Pheniwbio Croen

`Topology` yn disgrifio croennau rhyngweithiol sydd ar gael i broses, ac yn dewis targed peniwbio yn ôl strategaeth lleoli.

- `probe`: archwilio tobyddraeth y peiriant lleol.
- `allowed_cpu_li`: is-set o groennau gall y broses yrru, yn adlewyrchu cyfyngiadau `cpuset` a `taskset` y cysyn.
- `select_core_li`: dewis hyd at `cnt` o groennau yn ôl `Placement`; os yw `cnt` yn 0 neu os yw'r set ar gael yn wag, dychwelyd tabl wag.
- `pin_current` / `pin_verify`: peniwbio'r gwreidd presennol at groen benodol, a darllen trys am gadarnhau.

Mae rhagosodedig `Placement` yn `PerfCoreFirst`: yn gymryd gweddïau prif groennau perfformiad yn gyntaf, yna gweddïau prif groennau effeithlonrwydd, ac yn olaf yn llenwi hynafiaid uwch-gweiddio'r ddau deulu o groennau; mae `Auto` yn llenwi croennau ffisegol yn gyntaf ac yna defnyddio croennau cefyn, heb wahanu croen fawr a choch; mae `PinList` yn cadw drefn y galwyydd, yn gollwng rhifau y tu allan i'r set ar gael, ac ar gyfer rhifau a ailadroddir, yn cadw'r digwyddiad cyntaf yn unig.

`CpuInfo` yn cofnodi `id`, `kind` (`Perf` / `Eff`), `numa` a `smt_group`; mae gweddïau un croen ffisegol yr un yn rhannu `smt_group`. Mae `CoreId` a `NumaId` yn mathau adnabod cyfatebol.

### Golygu Rhwng-Groen a Thiciau Difodi

Mae pob croen yn berchen yn unig ar ei statw tasg `!Send` ei hun; ni all groen arall na gwreidd allanol ei rhyddhau. Mae `DropTicket` yn dychwelyd y pointer a'i ffwythiant rhyddhau at y groen a'i chreuodd yn unig, i gael ei gweithredu gan wredd y groen honno.

- `RemoteWake`: mae `wake` yn torri gylch digwyddiadau'r groen targed; mae `wake_from_core` yn cyfrannu at `wake` yn rhagosodedig, gall yr ochr gael eu pethau'n arbwygol drostyffro lôn uniongyrchol.
- `DropReturn::send_ticket`: mae'r cynhyrchydd yn lansio'r ticiedd yn ôl at y groen targed; os metha, tynnu'r ticiedd yn ôl, a chail ceisio eto neu gadw ei ryddhau nes bod y groen berchen ar gael.
- `WakeSink`: trefn ticiedd ar ochr y groen targed; mae `drop_return` yn cymryd deilwedd y cynhyrchydd, mae `drain_ticket_li` yn gweithredu ticiedd-wa-ticiedd ac yn dychwelyd nifer, a mae `has_pending` yn galluogi i'r prif gylch benderfynu a oes angen gollwng; rhaid i'r clogau weithredu neu gadw'r ticiedd, a gollwng yn golygu gollyngiad y dosbarthiad a chadw.
- `DropTicket`: mae `new` anddiol yn pascio pointer a ffwythiant rhyddhau; mae `exec_on_owner` yn gweithredu ar y groen berchen; nid yw'n `Copy` nac yn `Drop`, ni all yr un ticiedd weithredu dwis, a gollwng yw gollwng glir, nid rhyddhau'n dawel ar y gwreidd anghywir.

### Platfform a Rhwydwaith Cyffredin

`Platform` yn dewis ochr gael unwaith, yn cysylltu `Topo`, `Wake` a `Driver`。

- `probe_topo`: archwilio tobyddraeth gwydrau.
- `new_driver`: creu cyrdder gylch digwyddiadau a deilwedd golygu yn ôl `DriverCfg`; mae'r cyrdder yn cael ei dychwelyd fel `Rc` ac yn aros ar y gwreidd a'i chreodd.

`IoDriver` wedi'i llygu gan wredd croen unigol.

- `flush_submit`: cyflwyno gweithrediadau mewn trefn, gan dychwelyd nifer a roddir i'r niwcl; mae `submit_all` yn pennu faint i gyflwyno pob gylch.
- `submit_wait`: cyflwyno yn gyntaf a gwrando'n ddiwedd; mae `None` yn aros tan gorffen, golygu neu signal; mae `Some` yn cyfyngu hyd yr aros.
- `reclaim_idle`: croch dychweliad gwag, tua unwaith yr eiliad, gweithrediad wag yn rhagosodedig.
- `local_wake`: cymryd deilwedd golygu'r gylch honno.

`DriverCfg` yn disgrifio gwerthiant y cloc, cyffredin rhwng ochrau cael.

- Yn rhagosodedig mae `sq_cap` yn 256, `cq_mult` yn 2, `fixed_fd_cap` yn 0, a `submit_all` yn `true`。
- `cq_mult` yw cyfrad y trefn gorffen o'i chymharu â'r trefn cyflwyno; mwy na 1 yn galluogi amsugno gweithrediadau wedi gorffen sydd yn cyrraedd pan fo'r gylch yn brysur.
- Pan fo `fixed_fd_cap` yn 0, cau cyfrifiad sefydlog disgrifwyr; mae'r ochr gael yn dychwelyd at gyflwyno disgrifwyr weithred-wa-weithred.
- Pan fo `submit_all` yn wir, cyflwyno pob gweithrediad mewn trefn yn y gylch honno; os na, cyflwyno mewn bach.

`NetDriver` ar frig `IoDriver` yn dim ond pennu deilwedd a phool bffwrdd.

- Mathau cysylltiedig：`UnboundSock` sy'n gallu symud rhwng gweddïau, `Sock` a `BufPool` a'u cadw gan y cyrdder, a `ManagedBuf` a dderifir o'r poel。
- `sock_open` / `sock_adopt`: mae'r cyntaf yn agor a chyflwyno deilwdd heb ei gofrestru ar y gwreidd lle mae'r cyrdder; mae'r `UnboundSock` a ddychwylir yn gallu symud rhwng gweddïau; mae'r ail yn cymryd drosodd ar y gwreidd targed croen; dim ond unwaith i bob deilwdd gael ei gymryd drosodd.
- `sock_from_std_tcp` / `sock_from_std_udp`: cymryd drosodd deilwddau llyfrgell safonol sydd wedi'u cysylltu neu paratoi, heb ail-agor disgrifwyr.
- `buf_pool_new`: creu poel bffwrdd o `buf_cap` bffwrdd, pob un `buf_len` byted.
- `sock_close`: cau deilwdd, gan orffen ar ôl i'r niwcl ryddhau'r disgrifwyr.
- `sock_drop`: cyferiad difodol synchrôn, ar rhagosodiad disgyn y delweddu yn uniongyrchol. Mae difodiad y haen uwch yn trwyddo'r delweddu ar y llinell galw gyda sero adnabod, heb darparu tasgau i'r ciw, ac heb orfod i'r cylch digwyddiadau fod ar waith; gellir i'r cefn-derfyn ddrosysgrifennu er dychwelyd cofnod y gofrestr neu slot barod yn syth.

`Domain` yn `V4` / `V6`; mae `from_addr` yn cymryd y deulu o'r cyfeiriad. Mae `SockType` yn `Stream` / `Dgram`. Mae `SockCfg` yn disgrifio opsiynau agor: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` a `v6_only`; yn rhagosodedig pob un i ffwr neu `None`, i'r system benderfynu.

### Protocolau Oherwyddol a Chyrddion Ffeil

`TcpDriver` ar frig `NetDriver` yn darparu gweithrediadau llif bytedau.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`。
- `tcp_accept_unbound`: dychwelyd deilwdd heb ei gofrestru ac cyfeiriad y terfyn gwrthwynebol; caiff y deilwdd ei gymryd drosodd yn ddiweddarach gan `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: mae'r ail yn gallu cymryd y segment llwyth cyntaf ym mhŵs y cysylltu; mae ochrau cael na all cymryd yn anfon ar ôl cysylltu.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: mae'r diwethaf yn cymryd `ManagedBuf` yn union o'r poel, heb dychwelyd nifer bytedau eto.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: pan fo copïo sero ddim ar gael, dychwelyd at anfon arferol; dychwelyd nifer bytedau a roddir i'r niwcl, heb addas bod heb gopiwo.
- `tcp_shutdown`: cau hanner neu llawn yn ôl `Shutdown`.

`AsDriverSock<D>` yn datgelu cyrdder a deilwdd o fas siet：mae `driver` yn dychwelyd `&Rc<D>`, a mae `driver_sock` yn dychwelyd `&D::Sock`。

`KtlsKey` yn cadw deunydd allwedd datgargrau TLS y niwcl：`version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` a `seq`；mae `key_slice` / `iv_slice` yn dychwelyd bytedau dilys yn unig；mae `Debug` yn cuddio'r allwedd；mae gwrthdaro'n defnyddio ysgrifennu hwadferth i sero。Mae `KtlsVersion` yn `Tls12` / `Tls13`, a `KtlsCipher` yn `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`。

`AsKtlsFd` yn darparu trefol dewisol: yn rhagosodedig mae `ktls_raw_fd` yn dychwelyd `None`, a mae `install_ktls` yn dychwelyd heb ei gymryd; mae `&T` a `&mut T` yn cyfrannu'n awtomatig.

`UdpDriver` yn darparu llwybr asyncron a llwybr heb-rhoedi ar yr un pryd.

- `udp_bind` / `udp_connect` / `udp_local_addr`; ar ôl cysylltu, gellir defnyddio galwadau datagram cysylltu sy'n llai costus.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: gall yr ochr gael eu derbyn ac eu diystyru; mae `gso_max_seg` yn nifer bytedau llwyth yr segment, ac mae 1 yn golygu ddim ar gael.
- `udp_recv_from` / `udp_send_to`: datagram unigol.
- `udp_recv_batch` / `udp_send_batch`: dychwelyd nifer datagramau, nid nifer bytedau.
- `udp_send_gso`: torri i segmentau cynnil yn ôl `seg_size`; dychwelyd cyfanswm bytedau llwyth, nid nifer segmentau.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`：dim ond ceisio unwaith, dim ond `WouldBlock` neu `EAGAIN` yn dychwelyd `None`。

`UdsDriver` yn unffurfio llifau lleol trwy lôn.

- `uds_bind`: creu a pharatoi deilwdd gwrando, wedi'i gadw gan y cyrdder yn uniongyrchol.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`。
- `uds_recv` / `uds_send` / `uds_shutdown`。
- `UdsHandlePassDriver`：Anfon a derbyn rhestrau dynwys naidol yn atomig gyda phob neges.

`WatchDriver` a `MountWatchDriver` yn integru monitro system a newidiadau gosod cylchdir mewn un cylch digwyddiadau.

- `WatchDriver`：`dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` a `raw_fd_wait`.
- `MountWatchDriver`：`mount_watch_open`/`mount_watch_next`/`mount_watch_close` a `mount_list`（`Mounted`/`Unmounted`/`Remounted`/`Overflow`）.

`ProcSpawnDriver` a `TtyDriver` yn darparu cyfernodau croes-llwyfan ar geni proses a moddau terfynol, lle mae `ProcSignal` yn cynnwys `Interrupt`, `Terminate`, `Kill`, `Suspend` a `Resume`.

`FsDriver` ar frig `IoDriver` yn darparu gweithrediadau ffeil a chymwysiadau.

- `direct_supported`：yn rhagosodedig `false`；pan fo'n wir, mae'r galwyydd yn ceisio `OpenOpt::direct`。
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`。
- `file_close`: defnyddio deilwdd; defnyddio ar ôl cau yw gwall cyflwyno.
- `file_drop`: cyferiad difodol synchrôn, ar rhagosodiad disgyn y delweddu yn uniongyrchol. Wrth i `File` gael ei difodi, mae'n trwyddo'r delweddu ar y llinell galw gyda sero adnabod, gan ffurfio dull ddwy-lôn gyda `file_close`; gellir i'r cefn-derfyn ddrosysgrifennu er dychwelyd y disgrifydd a sefyllfa'r clo yn synchrôn.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`。

`OpenOpt` yn disgrifio opsiynau agor：`read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` a `mode`, yn rhagosodedig dim hawliau wedi'u hofynnu, mae `mode` yn rhagosodedig `0o666`。Pan fo'r ochr gael yn methu gyda `direct`, mae agor yn methu; dim bffwrddu'n dawel；gall `no_cache` ei diystyru。

`SyncMode` yn `Data`, `Barrier` a `Full`; mae'r diwethaf yn cryfaf, pan fo'r dyfais yn wanach, gweithredu'r adfer cryfaf ar gael a hysbysu llwyddiant。Mae `Advise` yn `DontNeed`, `Sequential` a `Random`。

Mae `FileStat` yn cynnwys `size`, `is_file`, `is_dir` a `mtime_ns`; mae amser newid yn nanosecondiau â arwydd, yn gallu bod yn gynharaf na'r oes。Mae `DirEntry` yn cynnwys `name`, `is_file` a `is_dir`; mae `name_str` yn dychwelyd `None` os yw'r enw yn an-UTF-8。

Mae `AsDriverFile<D>` yn defnyddio `driver` a `driver_file`. Mae `SendFileDriver` yn gofyn am `TcpDriver` a `FsDriver` ar yr un pryd; mae `send_file_raw` yn anfon interval ffeil at deilwdd llif, gan dychwelyd nifer bytedau a glirir.

### Nodweddion Llif a Chrochiadau Trefnu

Nid yw nodweddion llif ond yn prinio berchen; nid yw'r dyfodolweddau a ddychwylir yn cario cyfyngiadau `Send`; mae `use<..>` yn dal priniau'n fanwl, felly gall mathau pasc gadw `&mut` ar draws `.await`。

`AsyncReadRent` yn darllen yn drefnol i bffwrdd perthnawn.

- `read`: ar lwyddiant, mae `Ok(n)` yn `0..=buf_cap()`; mae'r bffwrdd yn cael y `n` byted hyn fel rhagosbar wedi'i dechrau; mae `Ok(0)` yn goly bod y mewnlun wedi gorffen nad yw cyfranwedd wedi paratoi.
- `read_vec`：ysgrifennu yn drefnol dros elfennau, yn gyfwerth â pherfformio `read` unwaith ar y bffwrdd cymhlyg。
- `&mut T` yn cyfrannu'n awtomatig.

`AsyncWriteRent` yn ysgrifennu yn drefnol o bffwrdd perthnawn.

- `write`: dim ond un cyflwyno am galw; mae cyfrif byr ardal yn aml; mae `Ok(0)` yn goly bod y bffwrdd yn wag neu nad yw'r derfyn yn derbyn mwy.
- `write_vec`、`flush`、`shutdown`。
- `&mut T` yn cyfrannu'n awtomatig.

`AsyncReadAtRent` yn darllen gan `&self` ar gam, heb symud cursor y ffeil; mae `&T` a `&mut T` cyfrannu.

`AsyncWriteAtRent` yn ysgrifennu gan `&mut self` ar gam, yn unig i atal cymhlethu; mae `&mut T` yn cyfrannu.

`AsyncReadManaged` yn prinio ffenestr darllenol, yn osgoi copïo byted-wa-byted.

- `fill_buf`: dychwelyd ffenestr darllenadwy ar unwaith; mae ffenestr wag yn goly bod y mewnlun wedi gorffen; nid yw'r llif yn gallu symud yn ystod y priniad.
- `consume`: tynnu `amt` byted o ben y ffenestr ddiwethaf; ni all orrhain hyd y ffenestr honno; gall gweithrediad torri neu banciaidd.
- `&mut T` yn cyfrannu'n awtomatig.

`LocalSpawn` yn trefnu tasg pasc wedi'i bacio ar y groen perthynol; nid yw'r tasg yn cario `Send`, ac mae'n gallu dal cyflymiau gwreidd-unigol fel `Rc` a `RefCell`；mae `&T` a `Rc<T>` yn cyfrannu。

`Clock` yn darllen nanosecondiau monotonaidd o'i groen perthynol; gellir dewis y tarddiad yn rhydd, ac dim ond gellir eu cymharu â chlyrau'r un cloc；mae `&T` a `Rc<T>` yn cyfrannu。

`ReclaimHook` yn tanysgrifio adfer gwag amledd-isel y gylch; mae `on_reclaim` yn derbyn `now_ns` ac yn penderfynu faint o gyflwr i'w ryddhau；mae'r dull yn cymryd `&self`, gellir ei gofrestru'n uniongyrchol fel `Rc<dyn ReclaimHook>`；mae `&T` a `Rc<T>` yn cyfrannu。

### Gwallau a Chanlyniadau

`BufResult<T, B>` yn `(io::Result<T>, B)`; er gwaethaf methiant, mae'n dychwelyd y bffwrdd ynghyd ag ef; gellir deconstrwio'n uniongyrchol â `let (res, buf)`。

`TraitError` yn cwmpasu `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` a `InvalidArg`; gellir ei drawsnewid i `io::Error`：mae `Io` yn pasio trwydd mi fel y mae, mae'r amryddlwyon eraill yn mapio yn unigol at `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` a `InvalidInput`。

`assert_size!` yn sefydlu maint bytedau ar y cyfnod cyflwyno：mae `assert_size!(T, 64)` yn union 64, ac `assert_size!(T <= 24)` dim ond yn cyhwrthwynebu mwy na 24。

`assert_align!` yn sefydlu aliniad ar y cyfnod cyflwyno：mae `assert_align!(T, 64)` yn gofyn aliniad o 64 byted yn union。
