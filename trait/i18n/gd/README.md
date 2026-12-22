[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Sreath chonrachta glan airson ruith-ama hio, a' còmhdach seachdadh bùis, sgaoileadh is cruinneachadh, pròiseasadh batadan dàta, topos inneisail, ùghail eadar-chriosag, agus eadar-aghaidhean crioch, conbhallachd is draibhear faidhle.

Feumaidh bùs a bhith air a chumail fad na gairm siostam crìochnachaidh; mar sin sguarar `IoBuf` e gu tainm-seilbh ri seòladh is fad a dh'fheumas an t-àile, agus aithnichear an bùs leis a' chinm nuair a thilleas a' ghairm.

Nuair a tha cuspair a' chinm co-ionann ris an eileamaid, sgrìobhaidh iad an bùs duilleach tùsaidil anns an àite; chan eil an sgaradh is an t-atharrachadh a' gineadh rèiteachadh a bharrachd. Nuair a tha cuspair eadar-dhealaichte, cleachdar clàr tainmean neo-eisimeileach, agus aithnichear na h-eileamaidean a chaidh a sgaradh nuair a bhrosnaichear.

## Prìomh fheartan

- Gun eisimeileachd bhon taobh a-muigh: leabharlann stannardach a-mhàin; mearainn is deuchainnean sgrìobhte le làimh, air an cur air adhart gu soilleir aig ìre nas àirde.
- Gun rèiteachadh a bharrachd airson bùs aon: sgaradh `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` is frèaman stèidhichte de mheud sònraichte a' seachdadh seilbh a-mhàin.
- Sgrìobhadh anns an àite ann an coitcheann: `Vec<B>` is `Box<[B]>` a' sgrìobhadh bùs duilleach tùsaidil anns an àite nuair a tha cuspair a' chinm co-ionann ris an eileamaid; rèiteachadh clàr tainmean sònraichte nuair a tha cuspair eadar-dhealaichte; brosnachadh meadh-an-earrann a' tilleadh na tainmean a chaidh a ghineadh, gun sgaoileadh eileamaidean.
- Gun earrannan crioch: chan eil cùiseachd ùghail a' nochdadh; sgrùdadh, ceangal criosag is ùghail air an dèanamh le cùl-fhilleadh gach siostaim.
- Tasgladh aon-shlighe: thèid a h-uile seòrsa foillseachail a thogail a-steach gu dìreach bho fhrèam an crate, mar eisimpleir `hio_trait::UdpBatch`.
- Dearbhaidhean cuspair aig ùine ùghail: `assert_size!` is `assert_align!` airson meud baid is co-thaobh phrìomh structaran a stèidheadh.

## Cleachdadh is eadar-aghaidhean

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

Faodaidh tu an taisbeanadh slàn a lorg aig [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Eadar-aghaidhean

Tha feartan bùis, sgaoileadh-cruinneachaidh is pròiseasadh batadan uile `unsafe`: feumaidh an cruinneach seasmhachd an t-seòlaidh fad an t-airgid a dhèanamh cinnteach, is gun tèid tainm slàn a chumail le seilbh air an rèiteachadh.

### Seachdadh bùis

`IoBuf` bùs leughaidh a-mhàin.

- `as_init`: ro-rèiteachadh stèidhte.
- `buf_ptr` / `buf_len` / `is_empty`: seòladh, fad is deuchainn fhalachd air an ro-rèiteachadh.
- `into_raw`: sgaradh gu tainm-seilbh, seòladh is fad.
- `from_raw`: ath-atharrachadh a' bhùis bhon tainm; a' gabhail tainmean bho shlighean sgarradh leughaidh is sgrìobhaidh.

`IoBufMut` bùs sgrìobhaidh, a' gabhail ri `IoBuf` is `SetLen`.

- `as_uninit`: sealladh neo-stèidhte air a' choileanaidh slàn.
- `buf_mut_ptr` / `buf_cap`: seòladh sgrìobhaidh is toirt a-mach iomlan.
- `into_raw_mut`: sgaradh gu tainm, seòladh sgrìobhaidh is toirt a-mach iomlan.

`SetLen` ag atharrachadh an fhad stèidhte a tha fosgailte.

- `set_len`: chan fhaigh an fad ùr thar na comas; feumaidh na baid gan seachd a bhith stèidhte; bùs gun chomas a bharrachd a' cumail a' phaisg iomlan fosgailte.

Tha `IoBuf` air a chruinneach air `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` is `&'static str`; tha `IoBufMut` is `SetLen` air an trì chiad fheadhainn a-mhàin.

### Sgaoileadh is cruinneachadh

`IoSliceRaw` is `IoSliceMutRaw` na h-aonadan `#[repr(C)]` a tha freagairteach ri `iovec`, a' toirt aonad fhalach cunbhalach `EMPTY` gach fear; tha cuspair `WSABUF` eadar-dhealaichte, feumar atharrachadh reul air reul.

`IoVecBuf` beagan bùis leughaidh a-mhàin.

- `vec_len` / `total_len`: àireamh eileamaidean is suim fhad stèidhte.
- `into_raw_vec`: a' sgrìobhadh `min(vec_len, dst_li.len())` aonad, a' tilleadh an àireamh a chaidh a sgrìobhadh.
- `from_raw`: ath-atharrachadh a' choitcheann bhon tainm.

`IoVecBufMut` beagan bùis sgrìobhaidh.

- `vec_len` / `total_cap`: àireamh eileamaidean is suim comas.
- `into_raw_mut_vec`: a' sgrìobhadh `min(vec_len, dst_li.len())` aonad sgrìobhaidh.
- `from_raw`: ath-atharrachadh a' choitcheann bhon tainm.
- `set_vec_len`: sgaoileadh an fhad iomlan gu h-òrdugh, a' cur eileamaidean an dèidh gu neoni.

`[B; N]` a' cur tainmean air an stacadh; `Vec<B>` is `Box<[B]>` a' sgrìobhadh anns an àite nuair a tha cuspair co-ionann, clàr tainmean eile nuair a tha cuspair eadar-dhealaichte.

### Pròiseasadh batadan

`UdpBatch` batad dàtagram a chaidh a chur ann an aon ghairm.

- `batch_len` / `batch_cap`: àireamh dàtagram làithreach is àireamh mhòr as motha de shùb.
- `into_raw_batch`: a' sgrìobhadh aonadan ìsg is seòladh-aman aig an aon àm; àireamh sgrìobhaidh = as lugha de `batch_len`, àireamh aonadan ìsg, is àireamh aonadan seòlaidh.
- `from_raw_batch`: ath-atharrachadh a' bhatad bhon tainm.

`UdpBatchMut` batad dàtagram a chaidh a ghabhail ann an aon ghairm.

- `batch_len` / `batch_cap`: àireamh sùb is àireamh mhòr as motha de shùb.
- `into_raw_mut_batch`: a' sgrìobhadh aonadan ìsg sgrìobhaidh.
- `from_raw_mut_batch`: ath-atharrachadh a' bhatad bhon tainm.
- `set_batch_len`: a' cur meata-dàta a-steach gu h-òrdugh; sùb cinn nach deach aithris a chur gu neoni; chan atharraich `batch_len`.

`UdpPktMeta` meata-dàta crìochnachaidh airson aon dàtagram.

- `addr`: seòladh tùis nuair a thathar a' gabhail no seòladh-aman nuair a thathar a' cur.
- `len`: fad an ìsg.
- `gso_seg`: meud baid gach earrann a chaidh aithris le luchd a-mhach taobh-gabhaidh, chan e àireamh earrannan.
- `ecn`: bit fiosraigh sgòthan soilleir air an dàtagram.

### Topos inneisail is ceangal criosag

`Topology` a' toirt sgrìobhadh crìosagan-loigh a tha fosgailte don phròiseas, is a' taghadh targaid ceangail a-rèir innleachd suidheachaidh.

- `probe`: sgrùdadh topos an t-ionaid.
- `allowed_cpu_li`: fo-sheata crìosag a faodaidh am pròiseas a ruith, a' nochdadh crìochan `cpuset` is `taskset` a' chonainair.
- `select_core_li`: taghadh suas ri `cnt` crìosag a-rèir `Placement`; a' tilleadh sreang fhalach nuair a tha `cnt` 0 no an t-seata fosgailte falach.
- `pin_current` / `pin_verify`: ceangal an t-sreanga làithrich ri crìosag sònraichte, is leughadh-tille gus dearbhadh.

`Placement` le àbhaist `PerfCoreFirst`: sreangan phrìomh chrìosagan fòirime an toiseach, an uair sin sreangan phrìomh chrìosagan èifeachdais, agus mu dheireadh a' lìonadh bràithrean SMT air an dà sheòrsa; `Auto`: a' lìonadh crìosagan fiosaigeach an toiseach an uair sin a' cleachdadh bràithrean, gun eadar-dhealachadh mòr-beag; `PinList`: a' cumail òrdugh an gairmiche, a' cur air falbh àireamhan taobh a-muigh an seata fosgailte, ath-aireamhan a' cumail a' chiad chruinneachadh a-mhàin.

`CpuInfo` a' toirt sgrìobhadh `id`, `kind` (`Perf` / `Eff`), `numa` is `smt_group`; sreangan air an aon chrìosag fhiosaigeach a' roinn `smt_group`. `CoreId` is `NumaId` nan seòrsan comharr freagarrach.

### Ùghail eadar-chriosag is tiogaid fuasglaidh

Tha gach crìosag a' cumail staid-obrach `!Send` sònraichte dhi fhèin; chan urrainn do chrìosag eile no do shreang à-muigh a fuasgladh. Tha `DropTicket` a' cur a' phointir is a fhuasglair air ais don chrìosag-rùin, agus tha sreang an chrìosag sin a' ruith e.

- `RemoteWake`: `wake` a' briseadh cearcall tachartasan an chrìosag-ghnìomh; `wake_from_core` a' cur air adhart gu `wake` mar àbhaist, faodaidh cùl-fhilleadh slighe cur dhìreach a shònraachadh.
- `DropReturn::send_ticket`: a' cur tiogaid air ais don chrìosag-ghnìomh; nuair a theip, thèid a thogail air ais, faodar ath-shuidheachadh no feitheamh gus an urrainn don chrìosag-innse a ruigh an uair sin a fuasgladh.
- `WakeSink`: cuairt tiogaidan air taobh a' chrìosag-ghnìomh; `drop_return` a' gabhail làimhseachadh an toradair, `drain_ticket_li` a' ruith gach tè gu h-oir agus a' tilleadh an àireamh, `has_pending` a' toirt seachad don phrìomh chearcall a chleachdadh gus faicinn a bheil sguir a dhìth; feumaidh an clòs a ruith no tiogaid a chumail, ma thèid a chall bidh e a' sgaoileadh an rèiteachaidh a bha fo bheachd.
- `DropTicket`: `new` neo-sheasmhach a' cuanachadh pointir is fuasglair, `exec_on_owner` a' ruith air an chrìosag-innse; chan eil e `Copy` no `Drop`, chan urrainn tiogaid aon a bhith air a ruith dà thuras, ma thèid a chall 's e sgaoileadh soilleir a th' ann, chan e fuasgladh ciste air an sreang ceàrr.

### Crioch is lìonraidh choitcheann

`Platform` a' taghadh cùl-fhilleadh aon uair, a' ceangal `Topo`, `Wake` is `Driver`.

- `probe_topo`: sgrùdadh topos inneisail.
- `new_driver`: a' cruthachadh draibhear cearcall tachartasan is làimhseachadh ùghail a-rèir `DriverCfg`, a' tilleadh an draibhair le `Rc` is a' fàgail anns an sreang a chruthaich e.

`IoDriver` air a bhrosnachadh le sreang aon chriosag.

- `flush_submit`: a' cur seachad obair chruach, a' tilleadh an àireamh a chaidh a chur don àile; tha `submit_all` a' co-dhùnadh dè an ìre a chur seachad gach cearcall.
- `submit_wait`: a' cur seachad an toiseach an uair sin a' feitheamh airson crìochnachadh; `None` a' feitheamh gus crìochnachadh, ùghail no comharra; `Some` a' cur crìoch air fad an fheitheamh.
- `reclaim_idle`: càr-chuain sgaoilidh saor, mu aon uair gach diog, àbhaist folamh.
- `local_wake`: a' faighinn làimhseachadh ùghail a' chearcall sin.

`DriverCfg` a' toirt sgrìobhadh comas an chuibhle, coitcheann thar cùl-fhilleadh.

- Le àbhaist `sq_cap` 256, `cq_mult` 2, `fixed_fd_cap` 0, `submit_all` `true`.
- `cq_mult` 's e iolrach an t-sreata crìochnachaidh an aghaidh an t-sreata cur seachad; nas motha na 1 a' gabhail crìochnachadh a th' ann nuair a tha an cearcall truaillte.
- Nuair a tha `fixed_fd_cap` 0, thathar a' dùnadh clàraichte stèidhichte tuairisgeul, a' dol air ais aig a' chùl-fhilleadh a chur seachad tuairisgeul gach obair.
- Nuair a tha `submit_all` fìor, thathar a' cur seachad gach obair chruach gach cearcall; ma tha e ceàrr, thathar a' cur seachad ann an batadan.

`NetDriver` air cùl `IoDriver` a' cumail aonachadh làimhseachaidh is puinnsean bùis a-mhàin.

- Seòrsan co-cheangailte: `UnboundSock` a dh'fhaodas a bhith air a ghluasad eadar sreangan, `Sock` is `BufPool` air an cumail le an draibhear, `ManagedBuf` a thathar a' toirt a-mach às a' phuinnsean.
- `sock_open` / `sock_adopt`: a' chiad fear a' fosgladh is a' rèiteach làimhseachadh neo-chlàraichte air an sreang far a bheil an draibhear, a' tilleadh `UnboundSock` a dh'fhaodas a bhith air a ghluasad eadar sreangan; a' dhàrna fear a' gabhail ris air an sreang crìosag-ghnìomh, gach làimhseachadh a ghabhail aon uair a-mhàin.
- `sock_from_std_tcp` / `sock_from_std_udp`: a' gabhail ris làimhseachad leabharlann stannardach ceangailte no ceàrnach, gun tuairisgeul a dh'fhosgladh a-rithist.
- `buf_pool_new`: a' cruthachadh puinnsean bùis le `buf_cap` bùs `buf_len` baid.
- `sock_close`: a' dùnadh an làimhseachaidh, agus a' crìochnachadh às deidh an àile a bhualadh an tuairisgeul.
- `sock_drop`：conradh sguraidh shionchronach; mar as àbhaist, thèid an làmh a sguradh gu dìreach。Thèid an sguradh uachdaranach tro e ann an t-snàithean-gairm gun dhàil, gun còrdadh tasg, is chan eil e a' feum cearcall-tachartais a bhith a' ruith; faodaidh an cùl-ghnèach e a thar-sgrìobhadh gus an clàr-tasglainn no na bùrnachan-deiseil a thilleadh sa bhad。

`Domain` 's e `V4` / `V6` a th' ann, `from_addr` a' gabhail teaghlach bhon t-seòladh. `SockType` 's e `Stream` / `Dgram`. `SockCfg` a' toirt sgrìobhadh roghainnean nuair a thathar a' fosgladh: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` is `v6_only`; àbhaist uile dhùinte no `None`, le siostam a' co-dhùnadh.

### Conbhallachd chomharraichte is draibhear faidhle

`TcpDriver` air cùl `NetDriver` a' toirmheas obair sreath baid.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: a' tilleadh làimhseachadh neo-chlàraichte is seòladh an eileamaid eile, a ghabhaidh `sock_adopt` a-mach nas fhaide air adhart.
- `tcp_connect` / `tcp_connect_with`: a' dhàrna fear a' ghabhail ìsg a' chiad earrainn san làmh-labhairt; ma chan urrainn, cuiridh an cùl-fhilleadh e seachad às deidh ceangal.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: an tè mu dheireadh a' togail `ManagedBuf` gu dìreach às a' phuinnsean, gan tilleadh àireamh baid a-mhàin.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: nuair nach eil copaidh neoni ri fhaighinn, dol air ais gu cur àbhaisteach, a' tilleadh an àireamh baid a chaidh don àile, gun dhearbhadh nach eil copaidh air a dhèanamh.
- `tcp_shutdown`: dùnadh leathair no slàn a-rèir `Shutdown`.

`AsDriverSock<D>` a' nochdadh draibhear is làimhseachadh à bhaca-socaid: `driver` a' tilleadh `&Rc<D>`, `driver_sock` a' tilleadh `&D::Sock`.

`KtlsKey` a' cur nan stuthan eiche le luchd a-mhach TLS àile: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` is `seq`; `key_slice` / `iv_slice` a' tilleadh na baid dhligheach a-mhàin; `Debug` a' falach nan eichean; fuasgladh a' cur neoni le sgrìobhadh neo-sheasmhach. `KtlsVersion` 's e `Tls12` / `Tls13`, `KtlsCipher` 's e `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` a' toirmheas luchd a-mhach roghainneil: le àbhaist `ktls_raw_fd` a' tilleadh `None`, `install_ktls` a' tilleadh gun taic, `&T` is `&mut T` a' cur air adhart gu fèin-ghuar.

`UdpDriver` a' toirmheas dà shlighe: asynch is neo-bhloc.

- `udp_bind` / `udp_connect` / `udp_local_addr`; às deidh ceangail, gairmean dàtagram ceangailte nas saoire ri cleachdadh.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: faodaidh an cùl-fhilleadh gabhail is dhì-dhealtachadh; `gso_max_seg` 's e àireamh baid gach earrann ìsg, 1 a' ciallachadh gun taic.
- `udp_recv_from` / `udp_send_to`: dàtagram aon.
- `udp_recv_batch` / `udp_send_batch`: a' tilleadh àireamh dàtagram, chan e àireamh baid.
- `udp_send_gso`: a' gearradh ann an earrannan leantainneach a-rèir `seg_size`, a' tilleadh suim baid an ìsg, chan e àireamh earrannan.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: a' feuchainn aon uair a-mhàin, `None` a-mhàin airson `WouldBlock` no `EAGAIN`.

`UdsDriver` a' cothlamadh sreathan ionadail le slighe.

- `uds_bind`: a' cruthachadh is a' ceangal làimhseachadh èisteachd, air a chumail gu dìreach le an
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`：Gu h-àtomach, cuir a-mach is gabh liosta nan earrainn tùsail còmhla ris a' phuisean.

Cuiridh `WatchDriver` is `MountWatchDriver` sgrùdadh siostam is atharrachaidhean ceangail bhoilge a-steach don aon lùibhear tachartais.

- `WatchDriver`：`dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` is `raw_fd_wait`.
- `MountWatchDriver`：`mount_watch_open`/`mount_watch_next`/`mount_watch_close` is `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

Cuiridh `ProcSpawnDriver` is `TtyDriver` an sàs gealltanais gineadh prosaicean is modh teirmean eadar-ghiùlaidh, far a bheil `ProcSignal` a' còmhdach `Interrupt`, `Terminate`, `Kill`, `Suspend` is `Resume`.

`FsDriver` os cionn `IoDriver` a' toirmheas obair faidhle is roinnean.

- `direct_supported`: le àbhaist `false`; nuair a tha e fìor, feuchaidh an gairmiche `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: a' toirt a-steach an làimhseachadh; a chleachdadh às deidh dùnadh na bu mhearachd ùghail.
- `file_drop`：conradh sguraidh shionchronach; mar as àbhaist, thèid an làmh a sguradh gu dìreach。Nuair a thèid `File` a shùradh, thèid e a leigeil a-mach tro e ann an t-snàithean-gairm gun dhàil, a' cruthachadh dà-shliog le `file_close`; faodaidh an cùl-ghnèach e a thar-sgrìobhadh gus an tuairsear is stàdas a' chruthachd a thilleadh gu sionchronach。
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` a' toirt sgrìobhadh roghainnean fosglaidh: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` is `mode`; gun cheadaidh sam bith a' faighinn le àbhaist, `mode` le àbhaist `0o666`. Nuair nach urrainn don chùl-fhilleadh `direct` a shàsachadh, teipidh an fosgladh, gun bhùs saor; ghabhaidh `no_cache` a bhith air a dhì-dhealbhachadh.

`SyncMode` 's e `Data`, `Barrier` is `Full`, an tè mu dheireadh as làidhre; nuair a tha an t-inneal nas laige, ruithidh e an ùrachadh as làidhire ri fhaighinn is aithrisear toradh. `Advise` 's e `DontNeed`, `Sequential` is `Random`.

`FileStat` a' gabhail `size`, `is_file`, `is_dir` is `mtime_ns`; 's e nanoseconds comharrach a th' ann am mama eileachd, is dòcha ro eilean. `DirEntry` a' gabhail `name`, `is_file` is `is_dir`; a' tilleadh `None` `name_str` nuair nach eil an t-ainm UTF-8.

`AsDriverFile<D>` a' nochdadh `driver` is `driver_file`. `SendFileDriver` a' dèanamh iarrtas `TcpDriver` is `FsDriver` còmhla; a' cur raon faidhle seachad gu làimhseachadh sreath `send_file_raw`, a' tilleadh àireamh baid air a ghiulairt.

### Feartan sreath is càir sgiobaidh

Tha feartan sreath a' còrr airgead a-mhàin; chan eil `Send` air na futures a thillear; `use<..>` a' gabhail aairgidean gu mionaideach, mar sin faodaidh seòrsan cuanachaidh `&mut` a chumail thar `.await`.

`AsyncReadRent` a' leughadh gu h-òrdugh a-steach don bhùs dha fhèin.

- `read`: nuair a tha e soirbh, bidh `Ok(n)` ann an `0..=buf_cap()`, bidh an bùs a' cur an `n` baid sin mar ro-rèiteachadh stèidhte; `Ok(0)` a' ciallachadh crìoch a' bhuinn no gun deach comas a sholair.
- `read_vec`: a' sgrìobhadh thar eileamaidean gu h-òrdugh, co-ionann ri aon `read` air bùs ceangailte.
- `&mut T` a' cur air adhart gu fèin-ghuar.

`AsyncWriteRent` a' sgrìobhadh gu h-òrdugh a-mach às a bhùs fhèin.

- `write`: gu mòr aon chur seachad gach gairm, 's e àireamh ghoirid a th' ann; `Ok(0)` a' ciallachadh gu bheil an bùs falamh no nach gabh am gabhadair tuilleadh.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` a' cur air adhart gu fèin-ghuar.

`AsyncReadAtRent` a' leughadh aig gluasad le `&self`, gun a bhith a' putadh cuirsear faidhle; bidh `&T` is `&mut T` a' cur air adhart.

`AsyncWriteAtRent` a' sgrìobhadh aig gluasad le `&mut self`, gu aonair gus eadar-leabhadh a sheachnadh; bidh `&mut T` a' cur air adhart.

`AsyncReadManaged` a' còrr uinneag leughaidh a-mhàin, a' seachnadh copaidh baid ri baid.

- `fill_buf`: a' tilleadh uinneag a ghabhas a leughadh sa bhad; uinneag fhalach a' ciallachadh crìoch a' bhuinn; chan urrainn an sreath a ghluasad fad an t-airgid.
- `consume`: a' toirt air falbh `amt` baid bhon phrìomh a' chiad uinneag; cha bhi e nas motha na fad na h-uinneig sin; faodaidh an cruinneach gearradh no brosnachadh.
- `&mut T` a' cur air adhart gu fèin-ghuar.

`LocalSpawn` a' cruach bogsa-obrach air an chrìosag-rùin; chan eil `Send` air an obair, faodaidh i staid aon-sreang mar `Rc` is `RefCell` a ghabhail; bidh `&T` is `Rc<T>` a' cur air adhart.

`Clock` a' leughadh nanoseconds cunbhalach bho an chrìosag-rùin; tùs sam bith, chan eil e coimeasach ach le leughaidhean bhon aon chloc; bidh `&T` is `Rc<T>` a' cur air adhart.

`ReclaimHook` a' fo-sgrìobhadh sgaoileadh saor ìse-ghnè a' chearcall; a' gabhail `now_ns` `on_reclaim` is a' co-dhùnadh dè an ìre staid a dh'fhaodas a bhith air a fuasgladh leis a' chàr; bidh dòighean a' gabhail `&self`, faodaidh clàradh gu dìreach le `Rc<dyn ReclaimHook>`; bidh `&T` is `Rc<T>` a' cur air adhart.

### Mearainn is toraidhean

`BufResult<T, B>` 's e `(io::Result<T>, B)` a th' ann; ged a theipidh, thillear an bùs a-rèir; faodaidh tu `let (res, buf)` a chleachdadh airson sgaradh.

`TraitError` a' còmhdach `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` is `InvalidArg`; faodaidh e a bhith air a thionndachadh gu `io::Error`: `Io` a' cur air adhart mar a tha e, bidh na diofarain eile a' mapadh gu `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` is `InvalidInput` fa leth.

`assert_size!` a' stèidheadh meud baid aig ùine ùghail: `assert_size!(T, 64)` co-ionann gu mionaideach ri 64; `assert_size!(T <= 24)` a' bannachadh a-mhàin a bhith thar 24.

`assert_align!` a' stèidheadh co-thaobh aig ùine ùghail: `assert_align!(T, 64)` a' dèanamh iarratas gu bheil an co-thaobh gu mionaideach 64 baid.
