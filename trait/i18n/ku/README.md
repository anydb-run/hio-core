[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Qata peymanê ya saf a runtime-a hio; veguhestina bufîran, scatter-gather, pêvajoya koma datayê, topolojiya doneriyê, vexwarina navber-navokî, û rûberên platform, protokol û drivêrê pelan vedigire.

Ji ber ku bixwepêkarên sîstemê yên dawîbûyî dema di nav rê de hîn jî bufîrê digiring, `IoBuf` bufîrê parçe dike bo jêra xwedîtiyê û naverok û dirêjahiya ku kernel hewce dike; piştî vegerandina bixwepê, bufîr bi jêr ve tê vegerandin.

Jêrên heman rêzîkî rasterast bufîra pîvê ya orîjînal nûs dikin; dabeşkirin û vegerandin belavkirina zêde nabin; dema rêzîkî jêr cuda be, dîsa tîrêka jêran a serbixwe bikar tînin, û dema vekirinê elementên hatine parçekirin dîsa vedigerînin.

## Taybetmendiyên sereke

- Belavkirina derve ya sifir: tenê kûta standard; şax û dîyagnostîk bi dest tên nivîsandin, ji bo veguherandina şefalî ya qatê jor ve.
- Belavkirina zêde ya sifir ji bo bufîrê tenê: dabeşkirina `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` û çarçevexanên dirêjahiya destxweş tenê xwedîtiyê veguherîne.
- Nûsina cihê xwe ya konteyneran: `Vec<B>` û `Box<[B]>` dema jêr û element heman rêzika xwe digrin rasterast bufîra pîvê ya orîjînal nûs dikin; tenê dema rêzik cuda be tîrêka jêran a serbixwe tê veqandin; dema di navbera dabeşkirinê de paîk çêbibe, jêrên hatine çêkirin têne vegerandin, element windanabe.
- Şaxên platformê yên sifir: tu şerta kompîlasyonê platformê nîne; ceribandin (probe), girêdana navok û vexwarin ji hêla paşperên her sîstemê ve tên çarkirin.
- Veguherandina rêyek tenê: hemû cûreyên vekirî rasterast ji kokê crate tên bikaranîn, wek `hio_trait::UdpBatch`.
- Rêzandina rêzika dema kompîlasyonê: `assert_size!` û `assert_align!` ji bo girtina dirêjahiya baytan û rêzandina (alignment) avahiya sereke tên bikaranîn.

## Bikaranîn û rûber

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

Dînamoka temam li [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Rûber

Taybetmendiyên bufîran, scatter-gather û koman hemû `unsafe` in: çêker divê garantî bike ku naverok di dema girtinê de aram e û jêr bi tevahî xwedîtiya belavkirinê digire.

### Veguhestina bufîran

`IoBuf` bufîra tenê-şandî.

- `as_init`: pêşiya hatî avakirin (initialized prefix).
- `buf_ptr` / `buf_len` / `is_empty`: naverok, dirêjahî û ceribana valahî ya pêşiyê.
- `into_raw`: dabeşkirin bo jêrê xwedîtiyê, naverok û dirêjahî.
- `from_raw`: bufîr bi jêr ve tê vegerandin; jêrên ji her du rêyên dabeşkirinê (şandî û nivîsandin) qebûl dike.

`IoBufMut` bufîra nivîsbar, `IoBuf` û `SetLen` vedigire.

- `as_uninit`: dîtina ne-avakirî ya kapasîteya giştî.
- `buf_mut_ptr` / `buf_cap`: naveroka nivîsbar û kapasîteya giştî.
- `into_raw_mut`: dabeşkirin bo jêr, naveroka nivîsbar û kapasîteya giştî.

`SetLen` dirêjahiya avakirî ya diyar dibe diguherîne.

- `set_len`: dirêjahiya nve divê ji kapasîteyê zêde nebe; baytên ji jê ve divê hatibin avakirin; bufîrên ku kapasîteya zêde nîne hemû beşa xwe dide dîtin.

`IoBuf` li ser `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` û `&'static str` hatî çêkirin; `IoBufMut` û `SetLen` tenê li sê yekem hatine çêkirin.

### Scatter-gather

`IoSliceRaw` û `IoSliceMutRaw` nûzdeynên `#[repr(C)]` ne yên li gor `iovec` in; her yek sabîta nûzdeya vala `EMPTY` pêşkêş dike; rêzika `WSABUF` cuda ye, veguherandina nûzde-ber-nûzde hewce dike.

`IoVecBuf` vektorê bufîran ê tenê-şandî.

- `vec_len` / `total_len`: hejmarê elementan û komê dirêjahiya avakirî.
- `into_raw_vec`: `min(vec_len, dst_li.len())` nûzdeyan dinivîse; hejmarê ku hatî nivîsandin vedigerîne.
- `from_raw`: konteyner bi jêr ve tê vegerandin.

`IoVecBufMut` vektorê bufîran ê nivîsbar.

- `vec_len` / `total_cap`: hejmarê elementan û komê kapasîteyan.
- `into_raw_mut_vec`: `min(vec_len, dst_li.len())` nûzdeyên nivîsbar dinivîse.
- `from_raw`: konteyner bi jêr ve tê vegerandin.
- `set_vec_len`: dirêjahiya giştî bi rêz ve belav dike; elementên dûbê veqetî dibin sifir.

`[B; N]` jêran li stûkê dixe; `Vec<B>` û `Box<[B]>` dema jêr û element heman rêzika xwe digrin cihê xwe nûs dikin, neyên, tîrêka jêran a cuda tê çêkirin.

### Pêvanderîna koma datagraman

`UdpBatch` komê datagraman ji bo bixwepêkeke şandinê.

- `batch_len` / `batch_cap`: hejmarê datagraman ê niha û hejmara herî zêde ya cihan.
- `into_raw_batch`: nûzdeyên bar (payload) û naverokên armancê bi hev dinivîse; hejmarê nivîsandinê herî biçûk ji `batch_len`, tîrêka baran û tîrêka naverokan girtî ye.
- `from_raw_batch`: kom bi jêr ve tê vegerandin.

`UdpBatchMut` komê datagraman ji bo bixwepêkeke wergirtinê.

- `batch_len` / `batch_cap`: hejmarê cihan û hejmara herî zêde ya cihan.
- `into_raw_mut_batch`: nûzdeyên baran ên nivîsbar dinivîse.
- `from_raw_mut_batch`: kom bi jêr ve tê vegerandin.
- `set_batch_len`: metadata bi rêz ve tîne ser; cihên dawî yên nebêjkirî dibin sifir; `batch_len` nayê guhertin.

`UdpPktMeta` metadata ya dawîbûnê ji bo datagrama yekane.

- `addr`: naveroka çavkaniyê di wergirtinê de an naveroka armancê di şandinê de.
- `len`: dirêjahiya bar.
- `gso_seg`: mezinahiya baytan ji bo her perçeyê ku ji aliyê offload-a wergirtinê ve tê ragihandin; ne hejmarê perçeyan e.
- `ecn`: bîta agahdariya bask-a diyarkerî ya datagramê.

### Topolojiya doneriyê û girêdana navokan

`Topology` navokên lojîk ên ji bo prosese ve gihîşbar dibe û li gor polîtîkaya bicihkirinê armancên girêdanê hilbijêre.

- `probe`: topolojiya xweş lêkolîn dike.
- `allowed_cpu_li`: koma navokan ku proses li serê dikare bixebite; sînorkirina `cpuset` a kûnteyner û `taskset` dihundirîne.
- `select_core_li`: li gor `Placement` heta `cnt` navokan hilbijêre; dema `cnt` sifir e an komê gihîşbarê vala be, tîrêka vala vedigerîne.
- `pin_current` / `pin_verify`: xêla niha girêdide navoka diyarkirî û ji bo kontrolê vedixwîne.

`Placement` bi renka destpêkê `PerfCoreFirst` e: pêşî hemû xêlên serok ên navokên lezgîn (performance) digire, dûv re xêlên serok ên navokên enerjiyê (efficiency), dawî jî nêv-dorperçeyên SMT yên her du cureyan temam dike; `Auto` pêşî navokên fîzîkî tijî dike dûv re nêv-dorperçeyan bikar tîne, navok mezin/biçûk nayê dabeşkirin; `PinList` rêza xweşiyê dihundirîne, hejmarên di derveyî komê gihîşbarê de diavêje, hejmarên dubare tenê peyama yekem dihundirîne.

`CpuInfo` `id`, `kind` (`Perf` / `Eff`), `numa` û `smt_group` tomar dike; xêlên li ser navoka fîzîkî heman `smt_group` parve dikin. `CoreId` û `NumaId` cûreyên nîşankera wekhev in.

### Vexwarina navberî û bîletên vegerandinê

Her navok bi taybetî rewşa xebata xwe ya `!Send` digire; navokên din û xêlên derve nikarin wê berdin. `DropTicket` tenê nîşan û fonksiyona berdana wê dîsa vegerîne navoka çêker, û xêla wê navokê wê dike.

- `RemoteWake`: `wake` çembera bûyeran a navoka armancê qut dike; `wake_from_core` bi renka destpêkê ber `wake` ve dişîne; paşper dikare rêya rast-xweşê diyar bike.
- `DropReturn::send_ticket`: çêker bîletê dîsa vegerîne navoka armancê; dema ne-serkeftî be, bîletê digire — dikare dîsa biceribîne an heta ku navoka xwedî gihîşbar be wê bide.
- `WakeSink`: rêza bîletan li aliyê navoka armancê; `drop_return` desteka çêker digire, `drain_ticket_li` her bîletê bi rêz ve dike û hejmarê vedigerîne, `has_pending` ji çembera sereke re dibêje çiyeke drain pêwîst e; closure divê bîletê bike an bigire — avêtina wê windana belavkirina ku wê diparêse dike.
- `DropTicket`: `new` a neewledar nîşan û fonksiyona berdanê girê dide; `exec_on_owner` li navoka xwedî dike; ne `Copy` e ne `Drop` — heman bîlet nikare du caran were kirin; avêtina wê windana diyarker e, ne berdana bêdeng li ser xêla neewle.

### Platform û tora giştî

`Platform` yek paşperê diyar dike; `Topo`, `Wake` û `Driver` girê dide.

- `probe_topo`: topolojiya doneriyê lêkolîn dike.
- `new_driver`: li gor `DriverCfg` drivêra çembera bûyeran û desteka vexwarinê çê dike; drivêr wek `Rc` vedigerîne û li xêla ku wê çêkirî dimîne.

`IoDriver` ji hêla xêla yekane ya navok ve tê lûtandin.

- `flush_submit`: karûbarên rêzdar dike; hejmarê ku bo kernelê hate danî vevedigerîne; çi hejar di her gûrê de ji `submit_all` ve tê diyarkirin.
- `submit_wait`: pêşî dike dûv re li ser dawîbûnê çavdêrî dike; `None` heta dawîbûn, vexwarin an sînyalê çavdêrî dike; `Some` dirêjahiya çavdêrîyê sînordar dike.
- `reclaim_idle`: kancikê vegerandina bêkar, bi nêzîkî her çirye car; bi renka destpêkê vala ye.
- `local_wake`: desteka vexwarinê ya wê çemberê digire.

`DriverCfg` kapasîteyên çemberan diyar dike; di nav paşperan de giştî ye.

- Bi renka destpêkê `sq_cap` 256 e, `cq_mult` 2 e, `fixed_fd_cap` 0 e, `submit_all` `true` e.
- `cq_mult` rêjeya çembera dawîbûnê li ser çembera şandinê ye; zêdetirî 1 dikare dawîbûnên ku dema çember meş e digihîn bigire.
- Dema `fixed_fd_cap` 0 be, qeydkirina nîşankera sabit tên girtin; paşper dîsa dibe ser şandina nîşankeran ji bo her karûbarê.
- Dema `submit_all` `true` be hemû karûbarên rêzdar di her gûrê de tên şandin; neyên, bi koman tên şandin.

`NetDriver` li ser `IoDriver` tenê destek û xwaza bufîran destnîşan dike.

- Cûreyên girêdayî: `UnboundSock` (dikişandina nav xêlan), `Sock` û `BufPool` (drivêr dihundirîne), `ManagedBuf` (ji xwazê hate standin).
- `sock_open` / `sock_adopt`: yekem li xêla drivêrê desteka ne-qeydkirî vedike û saz dike; `UnboundSock` a veveyî dikare nav xêlan bike; duyem li xêla navoka armancê derdikeve; her destek tenê yek car tê girtin.
- `sock_from_std_tcp` / `sock_from_std_udp`: destekên kûta standard ên ku girêdayî an rabindî ne digire; nîşankerê dîsa nayê vekirin.
- `buf_pool_new`: xwaza `buf_cap` bufîrên `buf_len` baytan çê dike.
- `sock_close`: destekê diqede û piştî ku kernel nîşankerê berde dawî dibe.
- `sock_drop`: peymana parçandina heman-dem, bi xwestina berdest dest rasterast tên berdana. Parçandina asta jor bi vê rêberî li ser xêta bexwadayê bi veqetanina sifir tên berdan, kar qop nabe, û hewcedariya xêla bûyeran çalak be jî tune ye; beşa paşîn dikare sererandin da ku qeydname an cihê amadebûyî rasterast bîne.

`Domain` `V4` / `V6` ye; `from_addr` ji naverokê malbatê (family) distêne. `SockType` `Stream` / `Dgram` e. `SockCfg` vebijarkên dema vekirinê diyar dike: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` û `v6_only`; bi renka destpêkê hemû girtî an `None`, ji sîstemê ve tê diyarkirin.

### Protokol û drivêrê pelê yên asayî (orthogonal)

`TcpDriver` li ser `NetDriver` karûbarên berhilê baytan (byte-stream) pêşkêş dike.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: desteka ne-qeydkirî û naveroka hemberî vevedigerîne; destek dûv re bi `sock_adopt` tê girtin.
- `tcp_connect` / `tcp_connect_with`: duyem dikare perçeya yekem a baran di nav destpêka (handshake) de bibe; paşperên ku nikarin bibin, piştî dawîbûna girêdanê dişînin.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: dawî rasterast `ManagedBuf` ji xwazê distîne; dîsa hejmarê baytan nayê veguherandin.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: dema ne-copy ne-mebaz be, dîsa dibe ser şandina asayî; hejmarê baytan ê ku bo kernelê hate danî vevedigerîne; peymana ne-copy nadin.
- `tcp_shutdown`: li gor `Shutdown` nîv-qetandin an qetandina temam.

`AsDriverSock<D>` drivêr û destekê ji pakêjê soketê derdixe: `driver` `&Rc<D>` vedigerîne, `driver_sock` `&D::Sock` vedigerîne.

`KtlsKey` materyalê kera offload-a TLS a kernelê dihundirîne: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` û `seq`; `key_slice` / `iv_slice` tenê baytên derbasdar vedigerîne; `Debug` kerê veşêre; berdana dema vegerandinê bi nivîsandina volatile tê sifirkirin. `KtlsVersion` `Tls12` / `Tls13` e; `KtlsCipher` `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305` e.

`AsKtlsFd` offload-a vebijêrkî pêşkêş dike: bi renka destpêkê `ktls_raw_fd` `None` vedigerîne, `install_ktls` ne-mebaz vedigerîne; `&T` û `&mut T` otomatîk dişînin.

`UdpDriver` hem rêya asînk û hem rêya ne-sermavê (non-blocking) pêşkêş dike.

- `udp_bind` / `udp_connect` / `udp_local_addr`; piştî girêdanê, karûbarên datagramê yên girêdayî yên biha-tir gihîşbar in.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: paşper dikare qebûl bike û bişize; `gso_max_seg` hejmarê baytan ji bo her perçeyê bar e; 1 tê wateya ne-mebaz.
- `udp_recv_from` / `udp_send_to`: datagrama yekane.
- `udp_recv_batch` / `udp_send_batch`: hejmarê datagraman vedigerîne, ne hejmarê baytan.
- `udp_send_gso`: li gor `seg_size` dabeş dike bo perçeyên pêşêpêş (contiguous); hejmarê giştî baytan ê bar vedigerîne, ne hejmarê perçeyan.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: tenê yek car dike; tenê `WouldBlock` an `EAGAIN` `None` vedigerîne.

`UdsDriver` bi rê (path) berhilên herêmî (local) yekdide.

- `uds_bind`: desteka ragihandinê (listen) çê dike û rabîn dike; rasterast ji hêla drivêrê ve tê girtin.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: bi awayekî atomîk ligel peyaman listeyên handle-ên xwerû dişîne û werdigire.

`WatchDriver` û `MountWatchDriver` çavdêriya pergalê û guherînên mount-kirina cildan di nav heman çirxa bûyeran de yek dikin.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` û `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` û `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` û `TtyDriver` ji bo çêkirina pêvajoyan a pir-platform û modên termînalê peymanan peyda dikin, ku `ProcSignal` `Interrupt`, `Terminate`, `Kill`, `Suspend` û `Resume` digire nav xwe.

`FsDriver` li ser `IoDriver` karûbarên pel û peldaran pêşkêş dike.

- `direct_supported`: bi renka destpêkê `false` e; dema `true` be, xweş dikare `OpenOpt::direct` biceribîne.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: destekê dixwîne; bikaranîna piştî qetandinê şaxa kompîlasyonê ye.
- `file_drop`: peymana parçandina heman-dem, bi xwestina berdest dest rasterast tên berdana. Gava `File` tê parçandin, bi vê rêberî li ser xêta bexwadayê bi veqetanina sifir tên berdan, û bi `file_close` re du-xet pêk tîne; beşa paşîn dikare sererandin da ku nîşander û rewşa qefilê bi heman-dem bîne.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` vebijarkên vekirinê diyar dike: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` û `mode`; bi renka destpêkê tu hêza (permission) nayê xwestin; `mode` bi renka destpêkê `0o666` e. Dema paşper `direct` nayê qebûlkirin, vekirin tê kexşandin; ne bufera bêdeng; `no_cache` dikare were bişandin.

`SyncMode` `Data`, `Barrier` û `Full` e; dawî herî bihêz e — dema perçeyê (device) lawaztir be, herî bihêza sync a gihîşbar tê kirin û serkeftin tê ragihandin. `Advise` `DontNeed`, `Sequential` û `Random` e.

`FileStat` `size`, `is_file`, `is_dir` û `mtime_ns` dihundirîne; dema guhertinê nanosecondên bi nîşan (signed) in û dikarin ji epoch'ê berê bin. `DirEntry` `name`, `is_file` û `is_dir` dihundirîne; `name_str` dema nav ne-UTF-8 be `None` vedigerîne.

`AsDriverFile<D>` `driver` û `driver_file` derdixe. `SendFileDriver` hem `TcpDriver` û hem `FsDriver` hewce dike; `send_file_raw` navbera pelê dibe ser desteka berhilê; hejmarê baytan ê veguherandî vedigerîne.

### Taybetmendiyên berhil û kancikên lûtandinê

Taybetmendiyên berhilê tenê xwedîtiyê digirin; futureyên veveyî hevgirtina `Send` nîne; `use<..>` girtina girtinê (borrow) bi rastî distîne; ji ber vê cûreyên pakêj dikarin `&mut` di nav `.await` de bigirin.

`AsyncReadRent` bi rêz ve bo bufîra xweş (owned) dixwîne.

- `read`: dema serkeftî `Ok(n)` di navbera `0..=buf_cap()` de ye; bufîr bi vê `n` baytan wek pêşiya avakirî ye; `Ok(0)` tê wateya dawîbûna daxû an kapasîteya nayê peyda kirin.
- `read_vec`: di nav elementan de bi rêz ve dinivîse; wek yek `read` li ser bufîra komkirî ye.
- `&mut T` otomatîk dişîne.

`AsyncWriteRent` ji bufîra xweş bi rêz ve derdixe.

- `write`: di bixwepêkeke de herî zêde yek car tê şandin; hejmarên kurt asayî in; `Ok(0)` tê wateya bufîr vala ye an wergirêr dîsa qebûl nake.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` otomatîk dişîne.

`AsyncReadAtRent` bi `&self` li naverokê (offset) dixwîne; nîşaneya pelê nabeşîne; `&T` û `&mut T` her du dişînin.

`AsyncWriteAtRent` bi `&mut self` li naverokê dinivîse; yekane ye ji bo pêşveçûna tevlihevbûnê (interleaving); `&mut T` dişîne.

`AsyncReadManaged` pencevayeke tenê-şandî (read-only window) dide; kopîkirina bayt-ber-bayt a xwe diparêze.

- `fill_buf`: pencavayeke ji niha ve gihîşbar vedigerîne; pencaveya vala tê wateya dawîbûna daxû; di dema girtinê de berhil nayê lûtandin.
- `consume`: ji sereya pencaveya pêşiyê `amt` baytan derdixe; divê ji dirêjahiya wê pencavayê zêde nebe; çêker dikare bişkîne an paîk bike.
- `&mut T` otomatîk dişîne.

`LocalSpawn` li navoka xweş karûbareke box-ku (boxed) li rêzê dixe; karûbar `Send` nîne û dikare rewşên yek-xêl wek `Rc` û `RefCell` bigire; `&T` û `Rc<T>` dişînin.

`Clock` ji navoka xweş nanosecondên monotonî di xwîne; orîjîn belê ye û xwendinên tenê bi xwendinên heman saetê ve tên berhevkirin; `&T` û `Rc<T>` dişînin.

`ReclaimHook` vegerandina bêkar a herêmî ya çemberê abonatî dike; `on_reclaim` `now_ns` digire û kancik diyar dike çiqas rewş were berdan; metod `&self` digire û dikare rasterast wek `Rc<dyn ReclaimHook>` were qeydkirin; `&T` û `Rc<T>` dişînin.

### Şax û encam

`BufResult<T, B>` `(io::Result<T>, B)` ye; her caran dema ne-serkeftî jî bufîr bi hev ve vedigerîne; rasterast `let (res, buf)` tê perçevkirin.

`TraitError` `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` û `InvalidArg` vedigire; dikare bibe `io::Error`: `Io` wek e tê veguherandin; varyantên mayî bi rêz ve dênin ser `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` û `InvalidInput`.

`assert_size!` dirêjahiya baytan di dema kompîlasyonê de dikişîne: `assert_size!(T, 64)` divê tam 64 be; `assert_size!(T <= 24)` tenê zêdetirî 24 qedexe dike.

`assert_align!` rêzandina (alignment) di dema kompîlasyonê de dikişîne: `assert_align!(T, 64)` rêzandina tam 64 baytan dixwaze.
