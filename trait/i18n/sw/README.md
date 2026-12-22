[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Safu ya mikataba tupu ya runtime ya hio, inashughulikia uhamishaji wa buffer, scatter-gather, batching ya datagramu, topolojia ya vifaa, uamshaji kati ya cores, na interface za jukwaa, itifaki na dereva wa faili。

System call za aina ya completion zikiwa in-flight bado zinahitaji kushikilia buffer, hivyo `IoBuf` hugawanya buffer katika tokeni ya mmiliki na anwani na urefu unaohitajika na kernel; baada ya simu kurudi, tokeni hurejesha。

Tokeni zenye mpangilio sawa hubadilisha moja kwa moja buffer ya heap ya awali; kugawanya na kurejesha hakuzalishi mgao wa ziada; tokeni zenye mpangilio tofauti hutumia jedwali la tokeni huru, na wakati wa kufunua hurejesha vipengele vilivyogawanywa。

## Sifa za msingi

- Hakuna utegemezi wa nje: maktaba ya kawaida pekee; makosa na uchunguzi (diagnostics) zimeandikwa kwa mkono, kwa ajili ya upitishaji wa uwazi na tabaka la juu。
- Hakuna mgao wa ziada kwa buffer moja: kugawanya `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` na frame za urefu maalum zilizobainishwa kunahamisha umiliki pekee。
- Vyombo hubadilishwa mahali pake: `Vec<B>` na `Box<[B]>` hubadilisha moja kwa moja buffer ya heap ya awali wakati tokeni na vipengele vina mpangilio sawa; mpangilio tofauti pekee ndipo hutenga jedwali la tokeni kando; panic unwind wakati wa kugawanya hurejesha tokeni zilizokwisha zalishwa, na haivujishi vipengele。
- Hakuna tawi la jukwaa: hakuna conditional compilation ya jukwaa yoyote inayotokea; ugunduzi, pinning ya core na uamshaji hutekelezwa na backend ya kila mfumo。
- Utoaji wa njia moja: aina zote za umma huingizwa moja kwa moja kutoka mzizi wa crate, kwa mfano `hio_trait::UdpBatch`。
- Vidai vya mpangilio wakati wa kukompili: `assert_size!` na `assert_align!` hutumika kufunga ukubwa wa baiti na alignment ya miundo muhimu。

## Matumizi na interface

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

Onyesho kamili linaonekana katika [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs)。

## Interface

Trait za buffer, scatter-gather na batching zote ni `unsafe`: mtekelezaji lazima ahakikishe anwani ni thabiti katika kipindi cha mkopo, na tokeni inamiliki kwa ukamilifu umiliki wa mgao。

### Uhamishaji wa buffer

`IoBuf` ni buffer ya kusoma pekee。

- `as_init`: prefiksi iliyoanzishwa。
- `buf_ptr` / `buf_len` / `is_empty`: anwani, urefu na ukaguzi wa utupu wa prefiksi。
- `into_raw`: hugawanya kuwa tokeni ya mmiliki, anwani na urefu。
- `from_raw`: hurejesha buffer kutoka kwa tokeni; hukubali tokeni zinazozalishwa na njia mbili za kugawanya: kusoma na kuandika。

`IoBufMut` ni buffer inayoweza kuandikwa, inarithi `IoBuf` na `SetLen`。

- `as_uninit`: mwonekano usioanzishwa wa uwezo wote。
- `buf_mut_ptr` / `buf_cap`: anwani inayoweza kuandikwa na uwezo jumla。
- `into_raw_mut`: hugawanya kuwa tokeni, anwani inayoweza kuandikwa na uwezo wote。

`SetLen` hurekebisha urefu unaoonekana ulioanzishwa。

- `set_len`: urefu mpya haupaswi kuzidi uwezo; baiti zilizo chini yake lazima ziwe zimeanzishwa; buffer isiyo na uwezo uliobaki huendelea kuonekana kwa urefu wote。

`IoBuf` imetekelezwa kwa `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` na `&'static str`; `IoBufMut` na `SetLen` zimetekelezwa kwa tatu za kwanza pekee。

### Scatter-gather

`IoSliceRaw` na `IoSliceMutRaw` ni maingizo ya jedwali ya `#[repr(C)]` yanayolingana na `iovec`; kila moja hutoa konstanti ya ingizo tupu `EMPTY`; mpangilio wa `WSABUF` ni tofauti, hivyo unahitaji ubadilishaji wa kila sehemu。

`IoVecBuf` ni vekta ya buffer ya kusoma pekee。

- `vec_len` / `total_len`: jumla ya idadi ya vipengele na urefu ulioanzishwa。
- `into_raw_vec`: huandika maingizo ya jedwali `min(vec_len, dst_li.len())`, na hurudisha idadi iliyoandikwa。
- `from_raw`: hurejesha chombo kutoka kwa tokeni。

`IoVecBufMut` ni vekta ya buffer inayoweza kuandikwa。

- `vec_len` / `total_cap`: jumla ya idadi ya vipengele na uwezo。
- `into_raw_mut_vec`: huandika maingizo ya jedwali yanayoweza kuandikwa `min(vec_len, dst_li.len())`。
- `from_raw`: hurejesha chombo kutoka kwa tokeni。
- `set_vec_len`: hugawa urefu jumla kwa mfuatano, na vipengele vinavyofuata huwekwa sifuri。

`[B; N]` huweka tokeni kwenye stack; `Vec<B>` na `Box<[B]>` hubadilishwa mahali pake wakati tokeni na vipengele vina mpangilio sawa; mpangilio tofauti pekee ndipo hujenga jedwali la tokeni lingine。

### Batching ya datagramu

`UdpBatch` ni batch ya datagramu inayotumwa kwa simu moja。

- `batch_len` / `batch_cap`: idadi ya sasa ya datagramu na idadi ya juu ya nafasi (slots)。
- `into_raw_batch`: huandika kwa wakati mmoja maingizo ya jedwali la mzigo na anwani za lengo; idadi iliyoandikwa ni ya chini kati ya `batch_len`, jedwali la mzigo na jedwali la anwani。
- `from_raw_batch`: hurejesha batch kutoka kwa tokeni。

`UdpBatchMut` ni batch ya datagramu inayopokelewa kwa simu moja。

- `batch_len` / `batch_cap`: idadi ya nafasi na idadi ya juu ya nafasi。
- `into_raw_mut_batch`: huandika maingizo ya jedwali la mzigo yanayoweza kuandikwa。
- `from_raw_mut_batch`: hurejesha batch kutoka kwa tokeni。
- `set_batch_len`: hutumia metadata kwa mfuatano; nafasi za mwisho ambazo hazikuripotiwa huwekwa sifuri; haibadilishi `batch_len`。

`UdpPktMeta` ni metadata ya kukamilisha datagramu moja。

- `addr`: anwani ya chanzo wakati wa kupokea au anwani ya lengo wakati wa kutuma。
- `len`: urefu wa mzigo。
- `gso_seg`: ukubwa wa baiti za sehemu ulioripotiwa na offload ya upande wa kupokea, si idadi ya sehemu。
- `ecn`: biti ya Explicit Congestion Notification ya datagramu。

### Topolojia ya vifaa na pinning ya core

`Topology` hufafanua cores za kimantiki zinazopatikana kwa mchakato, na huchagua malengo ya pinning kulingana na sera ya placement。

- `probe`: hugundua topolojia ya mashine ya ndani。
- `allowed_cpu_li`: seti ndogo ya cores ambazo mchakato unaweza kuendeshwa, tayari inaakisi vikwazo vya `cpuset` na `taskset` vya container。
- `select_core_li`: huchagua cores hadi `cnt` kulingana na `Placement`; `cnt` ikiwa 0 au seti inayopatikana ikiwa tupu, hurudisha jedwali tupu。
- `pin_current` / `pin_verify`: hufunga thread ya sasa kwenye core iliyobainishwa, na kusoma tena kwa uthibitishaji。

`Placement` kwa default ni `PerfCoreFirst`: kwanza huchukua thread kuu zote za cores za utendaji, kisha thread kuu za cores za ufanisi, na mwisho hujaza siblings za hyperthread za aina mbili za cores; `Auto` kwanza hujaza cores za kimwili kisha hutumia cores za sibling, bila kutofautisha cores kubwa na ndogo; `PinList` huhifadhi mpangilio wa mwita, huacha vitambulisho vilivyo nje ya seti inayopatikana, na vitambulisho vinavyojirudia hubaki tu vilivyotokea kwa mara ya kwanza。

`CpuInfo` hurekodi `id`, `kind` (`Perf` / `Eff`), `numa` na `smt_group`; thread za core moja ya kimwili hushiriki `smt_group`. `CoreId` na `NumaId` ni aina za vitambulisho vinavyolingana。

### Uamshaji kati ya cores na tikiti za destructor

Kila core inamiliki kipekee hali yake ya kazi `!Send`; core nyingine na thread za nje haziwezi kuiachilia. `DropTicket` hurudisha tu pointer na function yake ya kuachilia kwenye core iliyounda, na thread ya core hiyo hutekeleza。

- `RemoteWake`: `wake` hukatiza mzunguko wa matukio wa core lengo; `wake_from_core` kwa default hupitisha kwa `wake`; backend inaweza kubainisha njia ya kutuma moja kwa moja。
- `DropReturn::send_ticket`: mtayarishaji hurudisha tikiti kwenye core lengo; ikishindikana, tikiti inarejeshwa, inaweza kujaribiwa tena au kuachwa hadi core ya mmiliki ifikika kwa ajili ya kuachilia。
- `WakeSink`: foleni ya tikiti upande wa core lengo; `drop_return` huchukua handle ya mtayarishaji; `drain_ticket_li` hutekeleza tikiti moja baada ya nyingine na kurudisha idadi; `has_pending` hutumika na mzunguko mkuu kuamua kama kuna haja ya kuzitoa; closure lazima itekelezwe au ishike tikiti; kuitupa husababisha leak ya mgao inaoilinda。
- `DropTicket`: `new` isiyo salama hufunga pointer na function ya kuachilia; `exec_on_owner` hutekeleza kwenye core ya mmiliki; si `Copy` wala si `Drop`; tikiti moja haiwezi kutekelezwa mara mbili; kuitupa ni leak ya wazi, badala ya kuachilia kimya kimya kwenye thread isiyo sahihi。

### Jukwaa na mtandao wa umma

`Platform` huchagua backend mara moja, na huhusisha `Topo`, `Wake` na `Driver`。

- `probe_topo`: hugundua topolojia ya vifaa。
- `new_driver`: huunda dereva wa mzunguko wa matukio na handle ya wake kulingana na `DriverCfg`; dereva hurudishwa kama `Rc` na hubaki kwenye thread iliyomuunda。

`IoDriver` huendeshwa na thread ya core moja。

- `flush_submit`: huwasilisha operesheni zilizopangwa kwenye foleni, na hurudisha idadi iliyokabidhiwa kwa kernel; kiasi cha kuwasilisha kwa kila mzunguko huamuliwa na `submit_all`。
- `submit_wait`: huwasilisha kwanza kisha husubiri kukamilika; `None` husubiri hadi kukamilika, kuamshwa au ishara; `Some` huweka kikomo cha muda wa kusubiri。
- `reclaim_idle`: ndoano ya urejeshaji wa rasilimali wakati wa bila shughuli, takriban mara moja kwa sekunde; kwa default ni utekelezaji mtupu。
- `local_wake`: hupata handle ya wake ya mzunguko huo。

`DriverCfg` hufafanua uwezo wa ring; ni wa kawaida kwa backend zote。

- Kwa default `sq_cap` ni 256, `cq_mult` ni 2, `fixed_fd_cap` ni 0, na `submit_all` ni `true`。
- `cq_mult` ni kizidishi cha completion queue kuhusiana na submission queue; zaidi ya 1 huweza kufyonza completions zinazofika wakati mzunguko ukiwa na shughuli nyingi。
- `fixed_fd_cap` ikiwa 0, usajili wa kudumu wa descriptor huzimwa; backend hurudi kuwasilisha descriptor kwa kila operesheni。
- `submit_all` ikiwa kweli, kila mzunguko huwasilisha operesheni zote zilizopangwa kwenye foleni; vinginevyo huwasilisha kwa makundi。

`NetDriver` juu ya `IoDriver` hukubaliana tu kuhusu handle na buffer pool。

- Aina zinazohusiana: `UnboundSock` inayoweza kuhamishwa kati ya thread, `Sock` na `BufPool` zinazomilikiwa na dereva, na `ManagedBuf` inayotolewa kutoka kwenye pool。
- `sock_open` / `sock_adopt`: ya kwanza hufungua na kusanidi handle isiyosajiliwa kwenye thread ya dereva, na `UnboundSock` inayorudishwa inaweza kuhamishwa kati ya thread; ya pili huchukua kwenye thread ya core lengo, na kila handle huchukuliwa mara moja pekee。
- `sock_from_std_tcp` / `sock_from_std_udp`: huchukua handle za standard library zilizounganishwa au zilizofungwa, bila kufungua tena descriptor。
- `buf_pool_new`: huunda buffer pool ya buffers `buf_cap`, kila moja ya baiti `buf_len`。
- `sock_close`: hufunga handle, na hukamilika baada ya kernel kuachilia descriptor。
- `sock_drop`: Adili la uharibishaji kwa usawa; kwa chaguo-msingi hutoa handle moja kwa moja. Uharibishaji wa ngazi ya juu unaendeshwa kupitia hilo kwenye thread ya kuita bila mgawo wowote, hupanga kazi kwenye mstari, wala haitaki mzunguko wa matukio uwe na kazi; backend inaweza kugeuza ili kurudisha rejista au nafasi ya utayari mara moja.

`Domain` ni `V4` / `V6`; `from_addr` huchukua familia kutoka kwa anwani. `SockType` ni `Stream` / `Dgram`. `SockCfg` hufafanua chaguo wakati wa kufungua: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` na `v6_only`; kwa default zote zimezimwa au ni `None`, mfumo huamua。

### Itifaki orthogonal na dereva wa faili

`TcpDriver` juu ya `NetDriver` hutoa operesheni za mtiririko wa baiti。

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`。
- `tcp_accept_unbound`: hurudisha handle isiyosajiliwa na anwani ya mwenzake; handle huchukuliwa baadaye na `sock_adopt`。
- `tcp_connect` / `tcp_connect_with`: ya pili inaweza kubeba mzigo wa sehemu ya kwanza ndani ya handshake; backend isiyoweza kubeba hutuma baada ya muunganisho kukamilika。
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: ya mwisho hupata `ManagedBuf` moja kwa moja kutoka kwenye pool, na hairudishi idadi ya baiti tena。
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: zero-copy isipopatikana, hurudi kwenye utumaji wa kawaida; hurudisha idadi ya baiti iliyokabidhiwa kwa kernel, na haiahidi kuwa hakuna kunakili。
- `tcp_shutdown`: hufunga nusu au kufunga kabisa kulingana na `Shutdown`。

`AsDriverSock<D>` hufichua dereva na handle kutoka kwenye wrapper ya socket: `driver` hurudisha `&Rc<D>`, `driver_sock` hurudisha `&D::Sock`。

`KtlsKey` huhifadhi nyenzo za ufunguo za TLS offload ya kernel: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` na `seq`; `key_slice` / `iv_slice` hurudisha baiti halali pekee; `Debug` huficha ufunguo; destructor hutumia uandishi wa volatile kusafisha hadi sifuri. `KtlsVersion` ni `Tls12` / `Tls13`, na `KtlsCipher` ni `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`。

`AsKtlsFd` hutoa offload ya hiari: kwa default `ktls_raw_fd` hurudisha `None`, `install_ktls` hurudisha kutokuauniwa; `&T` na `&mut T` hupitisha kiotomatiki。

`UdpDriver` hutoa kwa wakati mmoja njia mbili: async na isiyozuia。

- `udp_bind` / `udp_connect` / `udp_local_addr`; baada ya kuunganisha, unaweza kutumia simu za datagramu zilizounganishwa kwa gharama ndogo zaidi。
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend inaweza kuzikubali kisha kuzipuuza; `gso_max_seg` ni idadi ya baiti za mzigo kwa kila sehemu; 1 inamaanisha haipatikani。
- `udp_recv_from` / `udp_send_to`: datagramu moja。
- `udp_recv_batch` / `udp_send_batch`: hurudisha idadi ya datagramu, si idadi ya baiti。
- `udp_send_gso`: hukata katika sehemu mfululizo kwa `seg_size`, na hurudisha jumla ya baiti za mzigo, si idadi ya sehemu。
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: hujaribu mara moja pekee; hurudisha `None` tu kwa `WouldBlock` au `EAGAIN`。

`UdsDriver` huunganisha mitiririko ya ndani kwa kutumia path。

- `uds_bind`: huunda na kufunga handle ya kusikiliza, ambayo dereva anamiliki moja kwa moja。
- `uds_listen` / `uds_accept_unbound` / `uds_connect`。
- `uds_recv` / `uds_send` / `uds_shutdown`。
- `UdsHandlePassDriver`: Inatuma na kupokea orodha ya vifunguo vya asili kwa atomiki pamoja na ujumbe.

`WatchDriver` na `MountWatchDriver` huingiza ufuatiliaji wa mfumo na mabadiliko ya uigizaji wa volümü katika mzunguko mmoja wa matukio.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` na `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` na `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` na `TtyDriver` hutoa maktabati ya kuzalisha miradi na maitiano ya modi ya terminal kati ya mafuraha tofauti, ambapo `ProcSignal` inajumuisha `Interrupt`, `Terminate`, `Kill`, `Suspend` na `Resume`.

`FsDriver` juu ya `IoDriver` hutoa operesheni za faili na saraka。

- `direct_supported`: kwa default ni `false`; ikiwa kweli, mwita pekee ndipo hujaribu `OpenOpt::direct`。
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`。
- `file_close`: hutumia handle; kuitumia tena baada ya kufunga ni hitilafu ya kukompili。
- `file_drop`: Adili la uharibishaji kwa usawa; kwa chaguo-msingi hutoa handle moja kwa moja. Wakati `File` inaharibiwa, inatoa kupitia hilo kwenye thread ya kuita bila mgawo wowote, ikitengeneza njia mbili na `file_close`; backend inaweza kugeuza ili kurudisha desipeta na hali ya kufunga kwa usawa.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`。

`OpenOpt` hufafanua chaguo za kufungua: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` na `mode`; kwa default haihitaji ruhusa yoyote, na `mode` kwa default ni `0o666`. Backend isipoweza kutosheleza `direct`, kufungua hushindikana; hakutakuwa na buffering ya kimya; `no_cache` inaweza kupuuzwa。

`SyncMode` ni `Data`, `Barrier` na `Full`; ya mwisho ni yenye nguvu zaidi; kifaa kikiwa dhaifu zaidi, hufanya flush yenye nguvu zaidi inayopatikana na kuripoti mafanikio. `Advise` ni `DontNeed`, `Sequential` na `Random`。

`FileStat` ina `size`, `is_file`, `is_dir` na `mtime_ns`; muda wa mabadiliko ni nanosekunde zenye ishara, unaweza kuwa kabla ya epoch. `DirEntry` ina `name`, `is_file` na `is_dir`; `name_str` hurudisha `None` wakati jina si UTF-8。

`AsDriverFile<D>` hufichua `driver` na `driver_file`. `SendFileDriver` kwa wakati mmoja inahitaji `TcpDriver` na `FsDriver`; `send_file_raw` hutuma kipande cha faili kwenye handle ya mtiririko, na hurudisha idadi ya baiti zilizohamishwa。

### Trait za mtiririko na ndoano za upangaji

Trait za mtiririko hukopesha umiliki tu; future zote zinazorejeshwa hazina kizuizi cha `Send`; `use<..>` hukamata mkopo kwa usahihi; hivyo aina za wrapper zinaweza kushikilia `&mut` kuvuka `.await`。

`AsyncReadRent` husoma kwa mfuatano ndani ya buffer yake yenyewe。

- `read`: ikifanikiwa, `Ok(n)` iko ndani ya `0..=buf_cap()`; buffer huchukua baiti hizi `n` kama prefiksi iliyoanzishwa; `Ok(0)` inamaanisha mwisho wa ingizo au hakuna uwezo uliotolewa。
- `read_vec`: huandika kwa mfuatano kuvuka vipengele; ni sawa na kutekeleza `read` mara moja kwenye buffer iliyounganishwa。
- `&mut T` hupitisha kiotomatiki。

`AsyncWriteRent` huandika kwa mfuatano kutoka kwenye buffer yake yenyewe。

- `write`: simu moja huwasilisha mara moja hadi mara moja; hesabu fupi ni kawaida; `Ok(0)` inamaanisha buffer ni tupu au mpokeaji hakubali tena。
- `write_vec`, `flush`, `shutdown`。
- `&mut T` hupitisha kiotomatiki。

`AsyncReadAtRent` husoma katika offset kwa `&self`, bila kusogeza cursor ya faili; `&T` na `&mut T` zote hupitisha。

`AsyncWriteAtRent` huandika katika offset kwa `&mut self`, kwa umiliki wa kipekee ili kuepusha kuchanganyika; `&mut T` hupitisha。

`AsyncReadManaged` hukopesha dirisha la kusoma pekee, ili kuepuka kunakili baiti kwa baiti。

- `fill_buf`: hurudisha dirisha linaloweza kusomwa mara moja; dirisha tupu inamaanisha mwisho wa ingizo; mtiririko hauwezi kusogezwa tena wakati wa mkopo。
- `consume`: huondoa baiti `amt` kutoka mwanzo wa dirisha la awali; haipaswi kuzidi urefu wa dirisha hilo; utekelezaji unaweza kukata au kusababisha panic。
- `&mut T` hupitisha kiotomatiki。

`LocalSpawn` hupanga kazi iliyoboksiwa kwenye core inayomiliki; kazi haina `Send`, na inaweza kukamata hali za thread moja kama `Rc` na `RefCell`; `&T` na `Rc<T>` hupitisha。

`Clock` husoma nanosekunde za monotonic kutoka core inayomiliki; asili ni ya kiholela; inaweza kulinganishwa tu na usomaji wa saa hiyo hiyo; `&T` na `Rc<T>` hupitisha。

`ReclaimHook` hujisajili kwa urejeshaji wa chini wa mzunguko wakati wa bila shughuli; `on_reclaim` hupokea `now_ns` na ndoano huamua ni kiasi gani cha hali cha kuachilia; methodi huchukua `&self`, hivyo inaweza kusajiliwa moja kwa moja kama `Rc<dyn ReclaimHook>`; `&T` na `Rc<T>` hupitisha。

### Makosa na matokeo

`BufResult<T, B>` ni `(io::Result<T>, B)`; hata ikishindikana, buffer hurudishwa pamoja; inaweza kugawanywa moja kwa moja kwa `let (res, buf)`。

`TraitError` inashughulikia `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` na `InvalidArg`; inaweza kubadilishwa kuwa `io::Error`: `Io` hupitishwa kama ilivyo, na vibadala vingine hupangwa mtawalia kwa `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` na `InvalidInput`。

`assert_size!` hufunga ukubwa wa baiti wakati wa kukompili: `assert_size!(T, 64)` ni sawa kabisa na 64; `assert_size!(T <= 24)` hukataza tu kuzidi 24。

`assert_align!` hufunga alignment wakati wa kukompili: `assert_align!(T, 64)` inahitaji alignment iwe sawa kabisa na baiti 64。
