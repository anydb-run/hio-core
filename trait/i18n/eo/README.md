[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Pura kontrakta ŝuto de hio-runtimo, kovranta bufraran transigon, disig-agregadon, partan datpakotan procesadon, hardvaran topologion, transkernalan vekadon, kiel ankaŭ platformajn, protokolajn kaj dosierajn ŝofrajn interfaĉojn.

Dum daŭro de finaj sistemo-vokoj la bufraro restas tenata; tial `IoBuf` dividas la bufraron en poseda markon kaj la adreso-kaj-longo-paron bezonatan de la kerno, kaj post la reveno de la voko la marko restaŭras la bufraron.

Markoj de sama aspekto re-skribas la originalan stekan bufraron; malkompigo kaj restaŭro ne produktas aldonajn alokojn; kiam markoj kaj elementoj havas malsaman aspekton, oni uzas sendependan markotablon kaj dum la disvolvo restaŭras la jam malkompigitajn elementojn.

## Nuklaj trajtoj

- Nulaj eksteraj dependecoj: nur la normlibro, eraroj kaj diagnostiko man-skribitaj, por transparenta transigo al la supra nivelo.
- Unuopaj bufraroj nulajn aldonajn alokojn: la malkompigo de `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` kaj propre difinitaj fikse-longaj kadraroj nur transigas la posedaĵon.
- Konteeneroj en-loko re-skribado: `Vec<B>` kaj `Box<[B]>` re-skribas la originalan stekan bufraron kiam markoj kaj elementoj samaspektas; malsaman aspekton postulas sendepandan markotablon; paniko dum malkompigo restaŭras la jam produktitajn markojn, sen leko de elementoj.
- Nulaj platformaj branĉoj: neniu platforma kondicia kompilo; esploro, kerna fiksado kaj vekado estas implementitaj de ĉiu sistemo-fonaĵo.
- Unu-voja eksporto: ĉiuj publikaj tipoj estas rekte importitaj de la crate-radiko, ekzemple `hio_trait::UdpBatch`.
- Kompil-epokaj aspektaĵoj: `assert_size!` kaj `assert_align!` fiksas la bajtan grandon kaj ĵustadon de ĉefaj strukturoj.

## Uzado kaj interfaĉoj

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

Plena demonstro vidu en [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Interfaĉoj

Bufraroj, disig-agregado kaj parta procesado ĉiuj estas `unsafe`: la realiganto devas garanti la adreso-stabilecon dum la prunt-epoko kaj ke la marko plene tenas la alocan posedaĵon.

### Bufrara transigo

`IoBuf` nur-legebla bufraro.

- `as_init`: inicializita prefikso.
- `buf_ptr` / `buf_len` / `is_empty`: la adreso, longo kaj malplenaĵo de la prefikso.
- `into_raw`: dividu en poseda marko, adreso kaj longo.
- `from_raw`: restaŭru la bufraron el la marko, akceptante ankaŭ markojn produktitajn de la legenda kaj skriba malkompig-vojoj.

`IoBufMut` skribebla bufraro, herodanta `IoBuf` kaj `SetLen`.

- `as_uninit`: ne-inicializita vido de la tuta kapaco.
- `buf_mut_ptr` / `buf_cap`: skribebla adreso kaj totala kapaco.
- `into_raw_mut`: dividu en marko, skribebla adreso kaj tuta kapaco.

`SetLen` regas la videblan inicializitan longon.

- `set_len`: la nova longo ne plu ol la kapaco; bajtoj sub ĝi devas esti jam inicializitaj; bufraroj sen resta kapaco restas plene videblaj.

`IoBuf` estas implementita por `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` kaj `&'static str`; `IoBufMut` kaj `SetLen` nur por la unuaj tri.

### Disig-agregado

`IoSliceRaw` kaj `IoSliceMutRaw` estas `#[repr(C)]` tabeleroj respondantaj al `iovec`, ĉiu havanta malplenan konstanton `EMPTY`; `WSABUF` havas malsaman aspekton kaj postulas po-kampon transformadon.

`IoVecBuf` nur-legebla bufrara vektoro.

- `vec_len` / `total_len`: elementa nombro kaj sumo de inicializitaj longoj.
- `into_raw_vec`: skribu `min(vec_len, dst_li.len())` tabelerojn kaj revenu la skribitajn nombron.
- `from_raw`: restaŭru la konteeneron el la marko.

`IoVecBufMut` skribebla bufrara vektoro.

- `vec_len` / `total_cap`: elementa nombro kaj sumo de kapacoj.
- `into_raw_mut_vec`: skribu `min(vec_len, dst_li.len())` skribeblajn tabelerojn.
- `from_raw`: restaŭru la konteeneron el la marko.
- `set_vec_len`: asignu la totalan longon en ordo kaj nenuligu la posteajn elementojn.

`[B; N]` metas la markon sur la stakon; `Vec<B>` kaj `Box<[B]>` en-loko re-skribas kiam markoj kaj elementoj samaspektas, alikaze kreas separan markotablon.

### Parta datapakota senda procesado

`UdpBatch` datagrama parto por unufoja senda voko.

- `batch_len` / `batch_cap`: nuna nombro de datagramoj kaj maksimuma nombro de ŝeloj.
- `into_raw_batch`: skribu samtempe ŝarĝtabelerojn kaj celadresojn; la skriba nombro estas la minimumo de `batch_len`, la ŝarĝtablo kaj la adresotablo.
- `from_raw_batch`: restaŭru la parton el la marko.

`UdpBatchMut` datagrama parto por unufoja ricevita voko.

- `batch_len` / `batch_cap`: ŝela nombro kaj maksimuma ŝela nombro.
- `into_raw_mut_batch`: skribu skribeblajn ŝarĝtabelerojn.
- `from_raw_mut_batch`: restaŭru la parton el la marko.
- `set_batch_len`: apliku metadatumojn en ordo, nenuligu la neraportitajn voston ŝelojn, ne ŝanĝu `batch_len`.

`UdpPktMeta` kompletiga metadatumo por unuopa datagramo.

- `addr`: fonta adreso ĉe ricevo aŭ cela adreso ĉe sendado.
- `len`: ŝarĝa longo.
- `gso_seg`: segmenta bajtagro raportita de la ricevflanka eksŝarĝo, ne segmenta nombro.
- `ecn`: eksplicita kongest-sciiga bito de la datagramo.

### Hardvara topologio kaj kerna fiksado

`Topology` priskribas la logikajn kernojn disponeblajn al la procezo kaj elektas kernfiksajn celojn laŭ la disponebla strategio.

- `probe`: eksploru la lokalan topologion.
- `allowed_cpu_li`: subaro de kernoje kiujn la procezo povas uzi, jam rifektanta la kontenerajn `cpuset` kaj `taskset` limigojn.
- `select_core_li`: laŭ `Placement` elektu ĝis `cnt` kernojn; kiam `cnt` estas 0 aŭ la disponebla aro estas malplena, revenu malplenan tabelon.
- `pin_current` / `pin_verify`: ligu la nunan fadon al la indikita kerno kaj legu ree por verifiko.

`Placement` defaŭlte `PerfCoreFirst`: unue prenu la ĉefajn fadojn de ĉiuj prestac-kerno, poste de la efikec-kerno, fine kompletigu la super-ŝarĝitajn fratojn de ambaŭ tipoj; `Auto` unue plenigu la fizikajn kernojn kaj poste uzu fratajn kernojn, sen grandetaj/malgrandetaj diferencoj; `PinList` konservas la vok-an orden, forlasas la numerojn ekster la disponebla aro, duplikitajn numerojn konservas nur la unuan aperon.

`CpuInfo` registras `id`, `kind` (`Perf` / `Eff`), `numa` kaj `smt_group`; fadoj de sama fizika kerno dividas `smt_group`. `CoreId` kaj `NumaId` estas laŭtaj identaj tipoj.

### Transkerala vekado kaj dismeta bileto

Ĉiu kerno ekzkluzive tenas sian propran `!Send` task-staton; aliaj kerno kaj eksteraj fadoj ne povas ĝin liberigi. `DropTicket` nur sendas la monilon kaj ĝian liberigan funkciion ree al la kreanta kerno, kie la kerna fado ĝin ekzecu.

- `RemoteWake`: `wake` interrompu la celeran eventan ciklon; `wake_from_core` defaŭlte transigu al `wake`, la fonaĵo povas specializi rektan sendvojon.
- `DropReturn::send_ticket`: la produktanto sendu la bileton ree al la celta kerno; ĉe malsukceso, prenu ĝin ree, povu riprovi aŭ atendi ĝis la havanta kerno estas atingebla por liberigi.
- `WakeSink`: la bileta vico ĉe la celta kerno; `drop_return` prenu la produktant-manieron; `drain_ticket_li` ekzecu po bileto kaj revenu la nombron; `has_pending` por la ĉefa ciklo juĝi ĉu necesas elsendi; la fermita funkcio devas ekzecen aŭ teni la bileton, forlaso lekas la garditan alokon.
- `DropTicket`: nesekura `new` pakas monilon kaj liberigan funkciion; `exec_on_owner` ekzecu ĉe la havanta kerno; ne `Copy` nek `Drop`, sama bileto ne povas ekzecen dufoje; forlaso estas eksplicita leko, ne singila liberigo ĉe mal ĝusta fado.

### Platformo kaj komuna reto

`Platform` elektu unufoje la fonaĵon, kunligante `Topo`, `Wake` kaj `Driver`.

- `probe_topo`: eksploru la hardvaran topologion.
- `new_driver`: laŭ `DriverCfg` kreu la eventa-ciklan ŝofron kaj vekmanieron; la ŝofro revenu kiel `Rc` kaj restu en la kreanta fado.

`IoDriver` estas operata de unukerna fado.

- `flush_submit`: sendu la vicitajn operaciojn kaj revenu la nombron transdonitan al la kerno; kiom oni sendas ĉu ciklo deponas estas decidita de `submit_all`.
- `submit_wait`: unue sendu kaj poste atendu kompletigon; `None` atendas ĝis kompleto, vekado aŭ signalo; `Some` limas la atendadon.
- `reclaim_idle`: senokupa rekviza kancro, proksimume foje sekunde, defaŭlte malplena implemento.
- `local_wake`: prenu la vekmanieron de tiu ciklo.

`DriverCfg` priskribas la ringan kapaciton, universalan tra fonaĵoj.

- Defaŭlte `sq_cap` estas 256, `cq_mult` estas 2, `fixed_fd_cap` estas 0, `submit_all` estas `true`.
- `cq_mult` estas la multipliko de la kompleta vico rilate al la senda vico; pli ol 1 povas absorbi kompletigojn kiuj alvenas dum la ciklo estas okupita.
- Kiam `fixed_fd_cap` estas 0, la fiksita priskribila registrado estas malŝaltita; la fonaĵo revenas al po-operacia priskribila sendado.
- Kiam `submit_all` estas vera, ĉiu ciklo sendas ĉiujn vicitajn operaciojn; alikaze, sendu partojn.

`NetDriver` super `IoDriver` nur difinas manieron kaj bufraron.

- Ligitaj tipoj: `UnboundSock` movebla trans fadojn, `Sock` kaj `BufPool` tenitaj de la ŝofro, `ManagedBuf` eltirita el la bufraro.
- `sock_open` / `sock_adopt`: la unua malfermu kaj konfiguru ne-restran manieron en la ŝofro-havanta fado; la revena `UnboundSock` estas movebla trans fadojn; la dua prenu en la celta kerna fado; ĉiu maniero estas prenata nur unufoje.
- `sock_from_std_tcp` / `sock_from_std_udp`: prenu jam-kunligitan aŭ jam-ligitan standardlibro-manieron; ne remalfermu la priskribilon.
- `buf_pool_new`: kreu `buf_cap` bufrarojn de `buf_len` bajtoj.
- `sock_close`: fermu la manieron kaj kompletigu post kerna liberigo de la priskribilo.
- `sock_drop`: Sinkrona detru-kontrakto, per defaŭto rekte forlasas la priskribilon. La supra nivelo, tra ĝi, maldetru-liberigas en la vokanta fadeno per nul-alokado, ne metas taskojn en vicon, kaj ne postulas, ke la eventa bukle funkcias; la malantaĵo povas superverki por tuj restarigi la registaron aŭ pretajn fosaĵojn.

`Domain` estas `V4` / `V6`; `from_addr` prenu la familion el la adreso. `SockType` estas `Stream` / `Dgram`. `SockCfg` priskribas la malfermajn opciojn: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` kaj `v6_only`; defaŭlte ĉiuj malŝaltitaj aŭ `None`, decizita de la sistemo.

### Ortogonaj protokoloj kaj dosieraj ŝofroj

`TcpDriver` super `NetDriver` provizas bajt-flujajn operaciojn.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: revenu ne-restran manieron kaj la kontraŭan adreson; la maniero estas poste prenita de `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: la dua povas porti la unuan ŝarĝ-fragmenton en la manikuro; fonaĵoj kiuj ne povas porti ĝin sendu ĝin post kunligo-kompleto.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: la lasta rekuperu `ManagedBuf` rekte el la bufraro; ne plu revenu bajtan nombron.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: kiam nul-kopia ne disponeblas, falu al normala sendado; revenu la nombron de bajtoj transdonitaj al la kerno; ne promesante nekopiadon.
- `tcp_shutdown`: laŭ `Shutdown` duon-fermu aŭ plene fermu.

`AsDriverSock<D>` ekspozu la ŝofron kaj la manieron el la soket-paĉo: `driver` revenu `&Rc<D>`; `driver_sock` revenu `&D::Sock`.

`KtlsKey` konservas la kernan TLS-eksŝarĝan ŝlosilan materialon: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` kaj `seq`; `key_slice` / `iv_slice` revenu nur validajn bajtojn; `Debug` kaŝu la ŝlosilon; dismeta uzas volatile-skribon por nuligo. `KtlsVersion` estas `Tls12` / `Tls13`; `KtlsCipher` estas `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` provizu elekteblan eksŝarĝon: defaŭlte `ktls_raw_fd` revenu `None`; `install_ktls` revenu ne-subte; `&T` kaj `&mut T` aŭtomate transigu.

`UdpDriver` samtempe provizas asinĝkan kaj ne-blokan du vojoj.

- `udp_bind` / `udp_connect` / `udp_local_addr`; post kunligo, pli malkostaj kunligitaj datagramaj vokiĝoj estas disponeblaj.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: la fonaĵo povas akcepti kaj ignori; `gso_max_seg` estas la ŝarĝa bajta nombro per segmento; 1 indikas ne-disponeblecon.
- `udp_recv_from` / `udp_send_to`: unuopa datagramo.
- `udp_recv_batch` / `udp_send_batch`: revenu la datagraman nombron, ne la bajtan nombron.
- `udp_send_gso`: dividu en kontinuajn segmentojn laŭ `seg_size`; revenu la totalan ŝarĝan bajtan nombron, ne la segmentan nombron.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: provu nur unufoje; nur `WouldBlock` aŭ `EAGAIN` revenu `None`.

`UdsDriver` unigu lokajn fluojn per vojoj.

- `uds_bind`: kreu kaj ligu la aŭskultan manieron; rekte tenita de la ŝofro.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`：Atome sendas kaj ricevas listojn de naturaj henloj kun mesaĝoj.

`WatchDriver` kaj `MountWatchDriver` integras sisteman observadon kaj ŝanĝojn de voluma montado en la saman eventociklon.

- `WatchDriver`：`dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` kaj `raw_fd_wait`.
- `MountWatchDriver`：`mount_watch_open`/`mount_watch_next`/`mount_watch_close` kaj `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` kaj `TtyDriver` provizas transplatforman procezan generadon kaj kontrakton pri terminala reĝimo, kie `ProcSignal` kovras `Interrupt`, `Terminate`, `Kill`, `Suspend` kaj `Resume`.

`FsDriver` super `IoDriver` provizas dosierajn kaj dosierujajn operaciojn.

- `direct_supported`: defaŭlte `false`; kiam vera, la vokanto provas `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: konsumu la manieron; post fermito, rekta uzado estas kompila eraro.
- `file_drop`: Sinkrona detru-kontrakto, per defaŭto rekte forlasas la priskribilon. Kiam `File` detruas, tra ĝi liberigas en la vokanta fadeno per nul-alokado, formante dufakan trakon kun `file_close`; la malantaĵo povas superverki por sinkrone restarigi la deskriptorojn kaj la ŝlosostatojn.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` priskribas la opciojn por malfermo: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` kaj `mode`; defaŭlte neniu permeso estas petita; `mode` defaŭlte `0o666`. Kiam la fonaĵo ne povas kontentigi `direct`, la malfermo malsukcesas; ne silentas en bufrado; `no_cache` povas esti ignorita.

`SyncMode` estas `Data`, `Barrier` kaj `Full`; la lasta estas la plej forta; kiam la aparato estas pli malforta, ekzecu la plej fortan disponeblan refreŝigon kaj raportu sukceson. `Advise` estas `DontNeed`, `Sequential` kaj `Random`.

`FileStat` enhavas `size`, `is_file`, `is_dir` kaj `mtime_ns`; la modifa tempo estas signitaj nanosekundoj, eble antaŭ la epoko. `DirEntry` enhavas `name`, `is_file` kaj `is_dir`; `name_str` revenu `None` kiam la nomo ne estas UTF-8.

`AsDriverFile<D>` ekspozu `driver` kaj `driver_file`. `SendFileDriver` postulas samtempe `TcpDriver` kaj `FsDriver`; `send_file_raw` sendu dosieran intervallon al la flua maniero kaj revenu la transdonitajn bajtojn.

### Fluaj trajtoj kaj planaj kankroj

Fluaj trajtoj nur pruntas la posedaĵon; la revenataj futuroj ne portas `Send`-limigojn; `use<..>` precize kaptas la prunton, do paĉ-tipoj povas teni `&mut` trans `.await`.

`AsyncReadRent` sekvence legu en propra bufraro.

- `read`: ĉe sukceso `Ok(n)` falas inter `0..=buf_cap()`; la bufraro havas tiujn `n` bajtojn kiel inicializitan prefikson; `Ok(0)` indikas enirejon aŭ ne-provitan kapaciton.
- `read_vec`: skribu elementojn trans sekvence; ekvivalente al unu `read` sur la konkatigita bufraro.
- `&mut T` aŭtomate transigu.

`AsyncWriteRent` sekvence skribu el propra bufraro.

- `write`: unu voko aldonas maksimume unu sendon; kurta nombro estas normala; `Ok(0)` indikas malplenan bufraron aŭ ke la ricevanto ne plu akceptas.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` aŭtomate transigu.

`AsyncReadAtRent` legu per `&self` ĉe la deplaso; ne antaŭenigu la dosieran kursoron; `&T` kaj `&mut T` ambaŭ transigu.

`AsyncWriteAtRent` skribu per `&mut self` ĉe la deplaso; ekskluzive por eviti interkonfuzon; `&mut T` transigu.

`AsyncReadManaged` pruntu nur-legen fenestron; evitante po-bajan kopiadon.

- `fill_buf`: revenu tuj-legeblan fenestron; malplena fenestro indikas enirejon; dum la prunto la fluo ne plu moviĝas.
- `consume`: elretu `amt` bajtojn de la antaŭa fenestra kapo; ne plu ol la fenestra longo; la implemento povas trankonduki aŭ pani.
- `&mut T` aŭtomate transigu.

`LocalSpawn` metu skatolitan taskon en vicon ĉe la apartenanta kerno; la tasko ne portas `Send` kaj povas kapti `Rc` kaj `RefCell` kaj aliajn unufadajn staton; `&T` kaj `Rc<T>` transigu.

`Clock` legu monotajn nanosekundojn de la apartenanta kerno; la origino estas arbitra; komparebla nur kun la samhorloĝa legado; `&T` kaj `Rc<T>` transigu.

`ReclaimHook` abonu la malaltfrekvencan senokupon de la ciklo; `on_reclaim` ricevu `now_ns` kaj la kancro decizu kiom staton liberigi; la metodo prenas `&self`; rekte registrebla kiel `Rc<dyn ReclaimHook>`; `&T` kaj `Rc<T>` transigu.

### Eraroj kaj rezultoj

`BufResult<T, B>` estas `(io::Result<T>, B)`; eĉ ĉe malsukceso la bufraro estas kun komunkunigo; rekta malkonstruo per `let (res, buf)` estas ebla.

`TraitError` kovras `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` kaj `InvalidArg`; konvertebla al `io::Error`: `Io` transpasas senŝanĝe; la ceteraj variaĵoj mapas respektive al `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` kaj `InvalidInput`.

`assert_size!` fiksas la bajtan grandon en la kompil-epoko: `assert_size!(T, 64)` precize egalas 64; `assert_size!(T <= 24)` nur malpermas pli ol 24.

`assert_align!` fiksas la ĵustadon en la kompil-epoko: `assert_align!(T, 64)` postulas ĵustadon precize de 64 bajtoj.
