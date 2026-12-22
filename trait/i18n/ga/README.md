[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Sraith chomhaireachta ghlan d'fhágán rith hio, a chlúdaíonn aistear buafáil, scaip-bhailíú, próiseáil bratach sonraí, toipeolaíocht cáithíochta, cúisiú idirchoinn, agus eangairí cearnóige, comhshocruithe agus tiomóirí comhaid.

Le linn rath ghlaoch córais chríochnaithe, caithfear an bhufáil a choimeád; mar sin, briseann `IoBuf` í ina tic úinéireachta, ina seoladh agus ina fhad a theastaíonn ón gcro, agus athchuireann an tic í nuair a fhilleann an glaoch.

I gcás leagan amach comhionann, athscríobhann an tic an buafáil ch ró bunaidh go díreach; ní dhéanann an bhriseadh ná an t-athchur aon dháile breise. I gcás leagan amach éagsúil, úsáidtear tábla tic neamhspleách, agus athchlaistítear na heilimintí a bhris cheana le linn an leathnaithe.

## Príomhghnéithe

- Nialas spleáchais seachtraí: leabharlann chaighdeánach amháin, earráidí agus déanamh diagnóstach de láimh, chun aistriú trédhearcach don chiseal uachtarach.
- Nialas dáile bhreise do bhufáil aonair: ní bhaineann briseadh `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` agus frámaí sainaitheanta faid shainithe ach aistear úinéireachta.
- Comhordóirí in áit: nuair atá leagan amach an tic agus na neilimintí comhionann, athscríobhann `Vec<B>` agus `Box<[B]>` an buafáil ch ró bunaidh go díreach; níl tábla tic á dháileadh ach i gcás leagan amach éagsúil. Má tharlann creach i lár an bhriseadh, athchlaistítear na tic a ghná cheana; ní scaoiltear aon eilimint.
- Nialas idirleabhair cearnóige: ní léir aon chomhpháil choinníollach cearnóige; tairiseáil, ceangal le coine agus cúisiú a dhéanann gach cúlra córais.
- Slí amháin iompórtála: iompórtáiltear gach cineál phoiblí go díreach ó bhun an chráite, mar shampla `hio_trait::UdpBatch`.
- Dearctadh leagan amach ag am comhpháirte: úsáidtear `assert_size!` agus `assert_align!` chun méid beith agus ailíniú na struchtúr lárnach a shocrú.

## Úsáid agus eangair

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

Féach ar [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs) le haghaidh taispeántais iomláine.

## Eangair

Is `unsafe` iad gnéthe bhufála, scaip-bhailíochta agus bratach: ní mór don cur i bhfeidhm a chinntiú go bhfuil seoltaí cobhsaí le linn na gaire, agus go mbíonn úinéireacht iomlán an dáile ag an tic.

### Aistear buafála

`IoBuf` buafáil ar leamh amháin.

- `as_init`: réamhfhilleadh ábhair.
- `buf_ptr` / `buf_len` / `is_empty`: seoladh, fad agus tástáil foluaine an réamhfhilleach.
- `into_raw`: briseadh ina tic úinéireachta, seoladh agus fad.
- `from_raw`: athchur na buafála ón tic; glacann sé tic ón mbhealach briseadh léimh agus ón mbhealach briseadh scríbhne, araon.

`IoBufMut` buafáil in-athscríobh, a dhíorthaíonn ó `IoBuf` agus ó `SetLen`.

- `as_uninit`: radharc neamhábhair ar an gcumhacht iomlán.
- `buf_mut_ptr` / `buf_cap`: seoladh in-athscríobh agus cumhacht iomlán.
- `into_raw_mut`: briseadh ina tic, seoladh in-athscríobh agus cumhacht iomlán.

`SetLen` chun an fhaid ábhair in-fheiceál a athrú.

- `set_len`: ní mhaodhféidir an fhad nua dul thar an gcumhacht; caithfear na bithe faoina bhun a bheith ábharaithe; coimeádann buafáil gan chumhacht fágtha an t-ábhar iomlán in-fheiceál.

Tá `IoBuf` curtha i bhfeidhm ar `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` agus `&'static str`; níl `IoBufMut` agus `SetLen` curtha i bhfeidhm ach ar na trí chiúnas ar dtús.

### Scaip-bhailíú

`IoSliceRaw` agus `IoSliceMutRaw` éirí `#[repr(C)]` don `iovec` comhoibrithe; soláthraíonn gach ceann tairiseach éirí folamh `EMPTY`; tá leagan amach éagsúil ag `WSABUF`, mar sin ní mór é a thiontú réimse ar réimse.

`IoVecBuf` vecta bhufála ar leamh amháin.

- `vec_len` / `total_len`: líon eilimintí agus suim fhaid ábhair.
- `into_raw_vec`: scríobh `min(vec_len, dst_li.len())` éirí, agus fill líon a scríobhadh.
- `from_raw`: athchur an chomhordóir ón tic.

`IoVecBufMut` vecta bhufála in-athscríobh.

- `vec_len` / `total_cap`: líon eilimintí agus suim chumhachta.
- `into_raw_mut_vec`: scríobh `min(vec_len, dst_li.len())` éirí in-athscríobh.
- `from_raw`: athchur an chomhordóir ón tic.
- `set_vec_len`: dáile an fhad iomlán i gclár; nialaítear na heilimintí ina ndiaidh.

Cuireann `[B; N]` an tic ar an gcromach; nuair atá leagan amach an tic agus na neilimintí comhionann, athscríobhann `Vec<B>` agus `Box<[B]>` in áit; níl tábla tic á dháileadh ar leith ach i gcás leagan amach éagsúil.

### Próiseáil bratach sonraí

`UdpBatch` bratach pacáistí a sheoltar i ngath amháin.

- `batch_len` / `batch_cap`: líon pacáistí ratha agus líon uasta cionn.
- `into_raw_batch`: scríobh éirí ualaí agus seoltaí sprioc ar an am céanna; glacann an líon a scríobhtar is lú de `batch_len`, den tábla ualaí agus den tábla seoltaí.
- `from_raw_batch`: athchur an bhataigh ón tic.

`UdpBatchMut` bratach pacáistí a ghlactar i ngath amháin.

- `batch_len` / `batch_cap`: líon cionn agus líon uasta cionn.
- `into_raw_mut_batch`: scríobh éirí ualaí in-athscríobh.
- `from_raw_mut_batch`: athchur an bhataigh ón tic.
- `set_batch_len`: cuir meiteashonraí i bhfeidhm i gclár; nialaítear cionn taobh gan tuairisciú; ní athraíonn sé `batch_len`.

`UdpPktMeta` meiteashonraí críochnaithe don phacáiste aonair.

- `addr`: seoladh foinsí ar fhogairt nó seoladh sprioc ar sheoladh.
- `len`: fad an ualaí.
- `gso_seg`: méid beith a thuairiscíonn oilliúchán taobh glactha, ní líon codán.
- `ecn`: tairseáil foirmiúcháin ghéilleach inbhíonta don phacáiste.

### Toipeolaíocht cáithíochta agus ceangal le coine

Cuirtear síos ar na coinn loighciúla atá ar fáil don phróiseas le `Topology`, agus roghnaíonn sé sprioc cheangail le coine de réir straitéise suímh.

- `probe`: tairiseáil ar an toipeolaíocht áitiúil.
- `allowed_cpu_li`: fochomhpháirt cionn ar a d'fhéadfadh an próiseas a rith, a ghléir srianta `cpuset` agus `taskset` an tsoicind.
- `select_core_li`: roghnaíonn go háirde `cnt` coine de réir `Placement`; filleann sé tábla folamh nuair atá `cnt` cothrom le 0 nó an tacar inúsáide folamh.
- `pin_current` / `pin_verify`: ceanglaíonn an tsnáith reatha le coine ar leith, agus déanann athghinint.

`Placement` de réir réamhshocraithe `PerfCoreFirst`: glacanna snaoith phríomh gach coinn feabhsa ar dtús, ansin snaoith phríomh cionn éifeachta, ansin comhlánaíonn bráithre SMT na gcéanna; `Auto` lánaíonn cionn fisiciúil ar dtús ansin bráithreach, gan aon idirleabhar idir cionn mhóra agus bheaga; `PinList` coimeádann ord an ghlaóigh, scriobhann sé uimhreacha thar an tacar inúsáide, agus níl ach an chéad shcoillean de dhúbláil fágtha.

Ciomhlaíonn `CpuInfo` `id`, `kind` (`Perf` / `Eff`), `numa` agus `smt_group`; roinneann snaoith an chois fisiciúil chéanna `smt_group`. Is cineálacha aitheantais comhfreagairt iad `CoreId` agus `NumaId`.

### Cúisiú idirchoinn agus bileáin dréana

Tá staid gníomha `!Send` ar leith gach coine; ní féidir le coine eile ná snáith sheachtrach é a scaoileadh. Níl `DropTicket` ach a chuirtear an tairseach agus a fheidhm scaoilte ar ais chuig an cro a chruthaigh, chun an snáith aige sin é a chur i bhfeidhm.

- `RemoteWake`: briseann `wake` isteach i gciar imeachtaí an chois sprioc; aghaidhsamhlaíonn `wake_from_core` go `wake` de réir réamhshocraithe, is féidir le cúlra é a chur i bhfeidhm ar shlí dhíreach.
- `DropReturn::send_ticket`: cuireann an t-áirí an bileáin ar ais chuig an cro sprioc; má theipeann, gairtear an bileáin ar ais; is féidir iarracht a dhéanamh arís nó é a choimeád go dtí go mbeidh an cro úinéara inrochtaineach.
- `WakeSink`: ciu bileán ar thaobh an chois sprioc; `drop_return` faigh an lámhán táirgigh, `drain_ticket_li` rith gach bileáin ar leith agus fill líon, `has_pending` chun don chiorcal príomhúil aithint a dhéanamh an gcaithfear dréanadh; ní mór don chiont an bileáin a rith nó a choimeád; is scaoileáil í a dhúchtaigh a scaoileadh má dhúchtaítear é.
- `DropTicket`: is é `new` neamhchíseach a phacálaíonn an tairseach agus an fheidhm scaoilte; `exec_on_owner` a chuirtear i bhfeidhm ar an cro úinéara; ní `Copy` ná `Drop` é; ní féidir an bileáin chéanna a rith dhá uair; is scaoileáil inbhíonta í an scaoileáil, ní scaoileáil chiúnach ar an snáith mhícheart í.

### Cearnóg agus aolár coiteann

Roghaíonn `Platform` cúlra amháin, agus nascann sé `Topo`, `Wake` agus `Driver`.

- `probe_topo`: tairiseáil ar an toipeolaíocht cháithíochta.
- `new_driver`: cruthaigh tiomóir chiorcail imeachtaí agus lámhán cúisithe de réir `DriverCfg`; filleann an tiomóir mar `Rc` agus fanann sé ar an snáith a chruthaigh é.

Tiomóítear `IoDriver` ag snáith aonchoinn.

- `flush_submit`: seol oibríochtaí ar feabhadh, fill líon a tugtar don chro; cinnteoidh `submit_all` cé mhéad a seoltar gach cascadh.
- `submit_wait`: seol ar dtús ansin fan ar chomhlánaíocht; `None` fanann go dtí comhlánaíocht, cúisiú nó comhartha; `Some` srian ar fhad na fanachta.
- `reclaim_idle`: croite sáruithe saoire, thart ar uair in aghaidh an tsoicind, réamhshocrú fál.
- `local_wake`: faigh lámhán cúisithe don chiorcall sin.

Cuirtear síos ar chumhacht an chiorcail le `DriverCfg`, ginearálta trasna na gcúlraí.

- De réir réamhshocraithe, `sq_cap` 256, `cq_mult` 2, `fixed_fd_cap` 0, `submit_all` `true`.
- Is iolraíocht an chiú críochnaithe i gcomparáid leis an ciu seolta é `cq_mult`; má tá sé níos mó ná 1, is féidir críochnuithe a shú isteach nuair atá an ciorcal míleata.
- Nuair atá `fixed_fd_cap` 0, deirtear clárú deascaigh seasta, agus fanann an cúlra ar sheoladh deascaigh gach oibríochta ar leith.
- Nuair atá `submit_all` fíor, seoltar gach oibríocht ar feabhadh gach cascadh; seoltar i gcaipilí ina dhiaidh sin.

Os cionn `IoDriver`, sainíonn `NetDriver` níl ach lámhán agus pool chumhachta.

- Cineálacha nasctha: `UnboundSock` a shiolfar idir snaoith, `Sock` agus `BufPool` a bhíonn leis an tiomóir, agus `ManagedBuf` a thógann ón bpool.
- `sock_open` / `sock_adopt`: oscillaíonn an chéad cheann an lámhán neamhchláraithe ar an snáith a bhfuil an tiomóir uirthi agus socraíonn sí é; is féidir an `UnboundSock` a fhilleann a iompar idir snaoith; glacann an dara ceann ar snáith an chois sprioc, níl ach glacadh amháin ar gach lámhán.
- `sock_from_std_tcp` / `sock_from_std_udp`: glac le lámhán ceangailte nó ceangailte ón leabharlann chaighdeánach, gan an deascach a oscailt arís.
- `buf_pool_new`: cruthaigh pool chumhachta de `buf_cap` buafáilí `buf_len` beith.
- `sock_close`: dún an lámhán; críohtar é nuair a bheidh an cro an deascach scaoilte.
- `sock_drop`: Conradh mhilleáin chomhshincrithe; de réir réamhshocrait, tarchuirtear an lámhach go díreach. Tríd, déanann an mhilleoir uachtarach scaoileadh gan aon dháileacht ar an snáithe glaoigh, gan tascanna a chur sa chait, agus gan éiríonn don timthriall eachtra a bheith ar siúl; is féidir leis an gcúlra é a athscríobh chun an clár scríofa nó suíon réidh a chur ar ais go láithreach.

Is `V4` / `V6` iad `Domain`, glacann `from_addr` an teaghlach ón seoladh. Is `Stream` / `Dgram` iad `SockType`. Cuirtear síos ar roghanna ar oscailt le `SockCfg`: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` agus `v6_only`; de réir réamhshocraithe gach ceann as nó `None`, cinneann an córas é.

### Comhshocruithe oirdheacha agus tiomóirí comhaid

Os cionn `NetDriver`, soláthraíonn `TcpDriver` oibríochtaí srutha beith.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: fill lámhán neamhchláraithe agus seoladh an pháirteora; glacfaidh `sock_adopt` an lámhán ina dhiaidh sin.
- `tcp_connect` / `tcp_connect_with`: is féidir leis an dara ceann an chéad chodán ualaí a iomlú laistigh den lámhán cluiche; seolfaidh cúlra nach féidir é a iomlú é nuair a bhíonn an ceangal déanta.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: glacann an ceann deireanach `ManagedBuf` go díreach ón bpool, gan líon beith a fhilleadh.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: nuair nach bhfuil cóipeáil nialasach ar fáil, fanann sé ar sheoladh ginearálta; fill líon beith a tugtar don chro, gan ráth nach gceannófar.
- `tcp_shutdown`: dhúnann sé leath nó slán de réir `Shutdown`.

Nochtann `AsDriverSock<D>` an tiomóir agus an lámhán ón gcuimhneáil socaid: filltear `&Rc<D>` le `driver`, filltear `&D::Sock` le `driver_sock`.

Coimeádann `KtlsKey` ábhar eochrach d'ollnúchán TLS an chro: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` agus `seq`; níl `key_slice` / `iv_slice` ach a fhilleadh ar na bithe inbhail; caelann `Debug` na heochraí; úsáidtear scribhdhír le cur i nialas ag dréanadh. Is `Tls12` / `Tls13` iad `KtlsVersion`, is `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305` iad `KtlsCipher`.

Soláthraíonn `AsKtlsFd` ollnúchán roghnach: de réir réamhshocraithe, filltear `None` le `ktls_raw_fd`, filltear neamhthaca le `install_ktls`; aghaidhsamhlaíonn `&T` agus `&mut T` go huathoibríoch.

Soláthraíonn `UdpDriver` bealaí asinkronacha agus neamhbhlóigeacha araon.

- `udp_bind` / `udp_connect` / `udp_local_addr`; tar éis ceangail, is féidir glaoicheadar pacáistí níos saoire ceangailte a úsáid.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: is féidir le cúlra iad a ghlacadh agus a dhéanamh as; is é `gso_max_seg` méid beith ualaí in aghaidh an chodáin, 1 a chiallaíonn neamh-inúsáideach.
- `udp_recv_from` / `udp_send_to`: aon phacáiste.
- `udp_recv_batch` / `udp_send_batch`: fill líon na bpacáistí, ní líon beith.
- `udp_send_gso`: gearrann sé de réir `seg_size` ina gcodáin leanúnacha, fill líon beith iomlán an ualaí, ní líon codán.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: triail amháin amháin, níl `None` ach i gcás `WouldBlock` nó `EAGAIN`.

Uníonn `UdsDriver` sruthanna áitiúil trí shlabhra.

- `uds_bind`: cruthaíonn agus ceanglaíonn sé lámhán éisteach, a bhíonn leis an tiomóir go díreach.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Seolann agus glacann liosta lámhálacha nathúrach in éineacht le teidle go himneonach.

Cuireann `WatchDriver` agus `MountWatchDriver` monárú córais agus athruithe ceanglaíochta toirne isteach san lúib thionscanta céanna.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` agus `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` agus `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

Cuireann `ProcSpawnDriver` agus `TtyDriver` giniún próisis trédheighleach agus coincheál modháin teirmínéil ar fáil, áit a gcuimsíonn `ProcSignal` `Interrupt`, `Terminate`, `Kill`, `Suspend` agus `Resume`.

Os cionn `IoDriver`, soláthraíonn `FsDriver` oibríochtaí comhaid agus comhthaid.

- `direct_supported`: de réir réamhshocraithe `false`; nuair atá sé fíor, ní dhéanann an t-úsáideoir iarracht ar `OpenOpt::direct` ach ansin.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: ianlaíonn an lámhán; úsáid tar éis dréana a bheadh earráid chomhpháirte.
- `file_drop`: Conradh mhilleáin chomhshincrithe; de réir réamhshocrait, tarchuirtear an lámhach go díreach. Ag milleáil `File`, déantar scaoileadh gan aon dháileacht ar an snáithe glaoigh tríd, ag cruthú tuasail dhúbailte le `file_close`; is féidir leis an gcúlra é a athscríobh chun an curadhoir agus staid an lochta a chur ar ais go comhshincrithe.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

Cuirtear síos ar roghanna ar oscailt le `OpenOpt`: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` agus `mode`; de réir réamhshocraithe, ní iarrtar cead ar bith, `mode` de réir réamhshocraithe `0o666`. Má níl féidir leis an gcúlra `direct` a shású, teipeann ar an oscailt, ní dhéanfaidh sé buafáil ciúnach; is féidir `no_cache` a dhéanamh as.

Is `Data`, `Barrier` agus `Full` iad `SyncMode`; is í `Full` is láidre, nuair atá an gléas níos laige, rítear an nuashonrú is láidre ar fáil agus tuairiscítear rath. Is `DontNeed`, `Sequential` agus `Random` iad `Advise`.

Tá `size`, `is_file`, `is_dir` agus `mtime_ns` ag `FileStat`; is tseicnámh eatarleithneach é am athraithe, d'fhéadfadh sé a bheith roimh an éigse. Tá `name`, `is_file` agus `is_dir` ag `DirEntry`; filleann `name_str` `None` nuair nach bhfuil an t-ainm ina UTF-8.

Nochtann `AsDriverFile<D>` `driver` agus `driver_file`. Téann `SendFileDriver` le `TcpDriver` agus `FsDriver` araon; cuireann `send_file_raw` earráin chomhaid chuig lámhán srutha, fill líon beith a iompaíodh.

### Gnéthe srutha agus croite socrúcháin

Ní iasachtaíonn na gnéthe srutha ach úinéireacht; níl aon choinn `Send` ar na ceithre a fhilleann siad; ghabhann `use<..>` na gaire go beacht; mar sin is féidir do chineál cuimhneachta `&mut` a choimeád trasna `.await`.

Leiaítear le `AsyncReadRent` go seachmhnach isteach i mbuafáil féin.

- `read`: nuair a bhíonn rath ann, filltear `Ok(n)` sa raon `0..=buf_cap()`, tá an buafáil leis na `n` beith sin mar réamhfhilleadh ábhair; `Ok(0)` a chiallaíonn críoch ionchuir nó nach raibh cumhacht ar fáil.
- `read_vec`: scríobhtar trasna eilimintí i gclár, comhionann le `read` aonair ar an mbuafáil a chomhcheanglaíodh.
- Aghaidhsamhlaíonn `&mut T` go huathoibríoch.

Scríobhtar le `AsyncWriteRent` go seachmhnach as buafáil féin.

- `write`: glaoch amháin, seoladh amháin ar a mhéad; is éagsúl é ghearr-áireamh; `Ok(0)` a chiallaíonn buafáil folamh nó nach nglacfaidh an taobh glactha níos mó.
- `write_vec`, `flush`, `shutdown`.
- Aghaidhsamhlaíonn `&mut T` go huathoibríoch.

Leiaítear le `AsyncReadAtRent` le `&self` ag tosa, gan an marcán comhaid a bhrú; aghaidhsamhlaíonn `&T` agus `&mut T` araon.

Scríobhtar le `AsyncWriteAtRent` le `&mut self` ag tosa, monacht chun idirleabhar a sheachaint; aghaidhsamhlaíonn `&mut T`.

Iasachtaíonn `AsyncReadManaged` fuinneog ar leamh amháin, chun cóipeáil beith ar bheith a sheachaint.

- `fill_buf`: fill fuinneog inléite láithreach; fuinneog fholamh a chiallaíonn críoch ionchuir; le linn na gaire, ní féidir an sruth a bhrú.
- `consume`: dréanann sé `amt` beith ó cheann na fuinneoige roimhe; ní mhaodhféidir dul thar fad na fuinneoige sin; is féidir leis an gcur i bhfeidhm gearradh nó creach.
- Aghaidhsamhlaíonn `&mut T` go huathoibríoch.

Cuireann `LocalSpawn` gníomh pacáilte ar feabhadh ar an cro aige féin; níl aon choinn `Send` ar an ngníomh, is féidir sé ghabháil ar staid aonshnáith amhail `Rc` agus `RefCell`; aghaidhsamhlaíonn `&T` agus `Rc<T>`.

Leiaítear nanaimheicriméad monatóna le `Clock` ón gcoine aige féin; bunphointe ar bith, níl comparáid ach le léamh ón uncas céanna; aghaidhsamhlaíonn `&T` agus `Rc<T>`.

Clúdaíonn `ReclaimHook` dréanadh sáoire íon-chasta an chiorcail; glacann `on_reclaim` `now_ns` agus cinneann an croite cé chomh mór staid a scaoilear; glacann na himeachtaí `&self`, is féidir iad a chláradh go díreach mar `Rc<dyn ReclaimHook>`; aghaidhsamhlaíonn `&T` agus `Rc<T>`.

### Earráidí agus torthaí

Is `(io::Result<T>, B)` é `BufResult<T, B>`; fiú i gcás teip, filltear an buafáil le chéile; is féidir `let (res, buf)` a dhíghníomhú go díreach.

Clúdaíonn `TraitError` `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` agus `InvalidArg`; is féidir é a thiontú go `io::Error`: aistrítear `Io` mar atá, aistrítear na himeachtaí eile go `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` agus `InvalidInput` faoi seach.

Socríonn `assert_size!` méid beith ag am comhpháirte: `assert_size!(T, 64)` go beacht 64, `assert_size!(T <= 24)` níl ann ach séasamh thar 24.

Socríonn `assert_align!` ailíniú ag am comhpháirte: `assert_align!(T, 64)` a éileoidh ailíniú go díreach 64 beith.
