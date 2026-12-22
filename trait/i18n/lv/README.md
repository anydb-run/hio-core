[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio izpildes vides tīrs līguma slānis, kas aptver buferu nodošanu, izkliedi un savākšanu, datu partiju apstrādi, aparatūras topoloģiju, starpkodolu pamošanu, kā arī platformu, protokolu un failu vadītāju interfeisus.

Pabeiguma tipa sistēmas izsaukumi ceļā joprojām prasa noturēt buferi, tāpēc `IoBuf` sadala buferi īpašnieka žetonā un kodolam nepieciešamajā adresē un garumā, un pēc izsaukuma atgriešanas atjauno no žetona.

Viena izkārtojuma žetoni tieši pārraksta sākotnējo kaudzes buferi — sadalīšana un atjaunošana nerada papildu piešķiršanas; ja žetonu izkārtojumi atšķiras, izmanto atsevišķu žetonu tabulu un izplatīšanas laikā atjauno jau sadalītos elementus.

## Galvenās iezīmes

- Nulles ārējās atkarības: tikai standarta bibliotēka, kļūdas un diagnostika ar roku rakstītas, augšslānim caurlaidīgai tālākšanai.
- Viena bufera nulles papildu piešķiršana: `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` un pielāgotu fiksēta garuma rāmienu sadalīšana tikai nodod īpašumu.
- Konteinera uz vietas pārrakstīšana: `Vec<B>` un `Box<[B]>` ar vienādu žetona un elementa izkārtojumu tieši pārraksta sākotnējo kaudzes buferi; atšķirīgs izkārtojums rada atsevišķu žetonu tabulu; panikas izplatīšana sadalīšanas vidū atjauno jau radītos žetonus, nesniedzot elementu noplūdi.
- Nulles platformas zari: nekādas platformas nosacītās kompilācijas — izpēte, kodolu piesaiste un pamošana ir katras sistēmas backends.
- Viena ceļa eksports: visi publiski tipi tiek importēti tieši no crate saknes, piemēram, `hio_trait::UdpBatch`.
- Kompilācijas laika izkārtojuma apgalvojumi: `assert_size!` un `assert_align!` fiksē galveno struktūru baitu izmēru un izlīdzinājumu.

## Lietošana un interfeisi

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

Pilnu demonstrāciju skatīt [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Interfeisi

Bufery, izkliedes-un-savākšanas un partiju apstrādes raksturojumi ir `unsafe`: īstenojējam jānodrošina, ka adrese aizņēmuma periodā paliek stabilā, un ka žetons pilnībā tur piešķiršanas īpašumu.

### Bufery nodošana

`IoBuf` — tikai lasīšanas buferis.

- `as_init`: inicializētais prefikss.
- `buf_ptr` / `buf_len` / `is_empty`: prefiksa adrese, garums un tukšuma pārbaude.
- `into_raw`: sadalā īpašnieka žetonā, adresē un garumā.
- `from_raw`: atjauno buferi no žetona, pieņemot gan lasīšanas, gan rakstīšanas sadalīšanas ceļu radītos žetonus.

`IoBufMut` — rakstāmais buferis, manto no `IoBuf` un `SetLen`.

- `as_uninit`: neinitializēts skats pār visu kapacitāti.
- `buf_mut_ptr` / `buf_cap`: rakstāmā adrese un kopējā kapacitāte.
- `into_raw_mut`: sadalā žetonā, rakstamā adresē un pilnā kapacitātē.

`SetLen` regulē redzamo inicializēto garumu.

- `set_len`: jaunais garums nedrīkst pārsniegt kapacitāti, zem tā esošie baiti jābūt inicializētiem; buferis bez atlikušās kapacitātes saglabā pilnu redzamību.

`IoBuf` ir īstenots `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` un `&'static str`; `IoBufMut` un `SetLen` ir īstenoti tikai pirmajās trijās.

### Izkliede un savākšana

`IoSliceRaw` un `IoSliceMutRaw` ir atbilstošo `iovec` `#[repr(C)]` tabulas ieraksti, katrs piedāvā tukša ieraksta konstanti `EMPTY`; `WSABUF` izkārtojums atšķiras un prasa lauka-palauka pārveidošanu.

`IoVecBuf` — tikai lasīšanas buferu vektors.

- `vec_len` / `total_len`: elementu skaits un inicializēto garumu kopsaite.
- `into_raw_vec`: ieraksta `min(vec_len, dst_li.len())` tabulas ierakstus, atgriež ierakstīto skaitu.
- `from_raw`: atjauno konteineru no žetona.

`IoVecBufMut` — rakstāmais buferu vektors.

- `vec_len` / `total_cap`: elementu skaits un kapacitāšu kopsaite.
- `into_raw_mut_vec`: ieraksta `min(vec_len, dst_li.len())` rakstāmos tabulas ierakstus.
- `from_raw`: atjauno konteineru no žetona.
- `set_vec_len`: secīgi sadala kopējo garumu, turpmākos elementus nulles.

`[B; N]` liek žetonus uz steika; `Vec<B>` un `Box<[B]>` ar vienādu žetona un elementa izkārtojumu pārraksta uz vietas, atšķirīgs izkārtojums izveido atsevišķu žetonu tabulu.

### Datu partiju apstrāde

`UdpBatch` — datu pakšu partija vienam nosūtīšanas izsaukumam.

- `batch_len` / `batch_cap`: pašreizējais datu pakšu skaits un maksimālais slotu skaits.
- `into_raw_batch`: vienlaikus ieraksta slodzes tabulas ierakstus un mērķa adreses, ierakstāmo skaitu nosaka `batch_len`, slodzes tabulas un adreses tabulas trīs elementu minimālais.
- `from_raw_batch`: atjauno partiju no žetona.

`UdpBatchMut` — datu pakšu partija vienam saņemšanas izsaukumam.

- `batch_len` / `batch_cap`: slotu skaits un maksimālais slotu skaits.
- `into_raw_mut_batch`: ieraksta rakstāmos slodzes tabulas ierakstus.
- `from_raw_mut_batch`: atjauno partiju no žetona.
- `set_batch_len`: secīgi pielieto metadatus, nespēlētos koda slotus nulles, nemainot `batch_len`.

`UdpPktMeta` — vienas datu pakas pabeigšanas metadati.

- `addr`: saņemšanas avota adrese vai nosūtīšanas mērķa adrese.
- `len`: slodzes garums.
- `gso_seg`: saņemšanas puses izkraušanas zināmā segmentu baitu izmērs, nevis segmentu skaits.
- `ecn`: datu pakas eksplicītās pārpīlējuma paziņojuma bits.

### Aparatūras topoloģija un kodolu piesaiste

`Topology` apraksta procesam pieejamos loģiskos kodolus un pēc novietošanas politikas izvēl kodolu piesaistes mērķus.

- `probe`: izpēta lokālās mašīnas topoloģiju.
- `allowed_cpu_li`: procesam pieejamo kodolu kopa, kurā jau atspoguļoti konteinera `cpuset` un `taskset` ierobežojumi.
- `select_core_li`: pēc `Placement` izvēl līdz `cnt` kodolus; ja `cnt` ir 0 vai pieejamā kopa ir tukša, atgriež tukšu tabulu.
- `pin_current` / `pin_verify`: piesaista pašreizējo šādu norādītajam kodolam un pārbaudza ar atpakaļlasīšanu.

`Placement` noklusējumā ir `PerfCoreFirst`: vispirms ņem visu veiktspējas kodolu galvenās šaus, tad enerģijas kodolu galvenās šaus, beidzot papildina abos kodolu pārdēlēšanas brāļus; `Auto` vispirms aizpilda fiziskos kodolus, tad brāļu kodolus, neskatoties uz kodu izmēru; `PinList` saglabā izsaukēja secību, izmet norādījumus ārpus pieejamās kopas, dubultus norādījumus atstāj tikai pirmo.

`CpuInfo` fiksē `id`, `kind` (`Perf` / `Eff`), `numa` un `smt_group`; viena fiziska koda šaus koplieto `smt_group`. `CoreId` un `NumaId` ir atbilstošie identifikācijas tipi.

### Starpkodolu pamošana un destrukcijas biļetes

Katrs kodols ir ekskluzīvs `!Send` uzdevuma stāvoklis; citi kodoli un ārējie šadi to nevar atbrīvot. `DropTicket` tikai atgriež rādi un tā atbrīvošanas funkciju izveidošanas kodolam, ko izpilda tā šau.

- `RemoteWake`: `wake` pārtrauc mērķa koda notikumu ciklu; `wake_from_core` noklusējumā tālākožina uz `wake`, backends var specializēt tiešai nosūtīšanai.
- `DropReturn::send_ticket`: ražotājs atgriež biļeti mērķa kodolam; kļūdas gadījumā atgriež biļeti, to var mēģināt vēlreiz vai atstāt īpašnieka kodolam, kad tas kļūst sasniedzams.
- `WakeSink`: mērķa koda puses biļešu rinda; `drop_return` ņem ražotāja uzņēmumu; `drain_ticket_li` secīgi izpilda un atgriež skaitu; `has_pending` ļauj galvenajam ciklam noteikt, vai jāizgriež; slēgumam ir jāizpilda vai jātur biļete — atlīdzināšana nozīmē apsargāto piešķiršanu noplūdi.
- `DropTicket`: nesekura `new` ietver rādi un atbrīvošanas funkciju; `exec_on_owner` izpilda īpašnieka kodolā; nav ne `Copy`, ne `Drop` — viena biļete nevar tikt izpildīta divreiz, atlīdzināšana ir eksplīta noplūde, nevis klusa atbrīvošana nepareizā šaudā.

### Platformas un kopīgie tīkli

`Platform` izvēl vienu backend, saistot `Topo`, `Wake` un `Driver`.

- `probe_topo`: izpēta aparatūras topoloģiju.
- `new_driver`: pēc `DriverCfg` izveido notikumu cikla vadītāju un pamošanas uzņēmumu; vadītājs tiek atgriezts ar `Rc` un paliek izveidojošajā šaudā.

`IoDriver` tiek vadīts ar viena koda šadi.

- `flush_submit`: iesniedz rindas operācijas, atgriež kodolam nodoto skaitu; katras iteraācijas iesniegto daudzumu nosaka `submit_all`.
- `submit_wait`: vispirms iesniedz, tad gaida pabeigšanu; `None` gaida pabeigšanu, pamošanu vai signālu; `Some` ierobežo gaidīšanas ilgumu.
- `reclaim_idle`: brīvas atgūšanas kaktis, aptuveni reizi sekundē, noklusēts tukšs īstenojums.
- `local_wake`: saņem šī cikla pamošanas uzņēmumu.

`DriverCfg` apraksta gredzenu kapacitāti, visiem backends.

- Noklusēts `sq_cap` ir 256, `cq_mult` ir 2, `fixed_fd_cap` ir 0, `submit_all` ir `true`.
- `cq_mult` ir pabeigšanas rindas reizinātājs pret iesniegšanas rindu; lielāks par 1 absorbē pabeigšanas, kas nonāk, kamēr cikls ir nodarbināts.
- `fixed_fd_cap` ir 0, kad tiek izslēgta deskriptoru fiksēta reģistrācija, backends pāriet uz operāciju pa operāciju deskriptoru iesniegšanu.
- `submit_all` ir patiesi, katru reizi iesniedz visas rindas operācijas; citādi iesniedz partijām.

`NetDriver` uz `IoDriver` vienīgi noteic uzņēmumu un buferu rezervi.

- Saitītie tipi: pārnēsājams starp šadi `UnboundSock`, vadītāja turamais `Sock` un `BufPool`, no rezerves ņemamais `ManagedBuf`.
- `sock_open` / `sock_adopt`: pirmais atver un konfigurē neregistrētu uzņēmumu vadītāja šaudā, atgriežamais `UnboundSock` ir pārnēsājams starp šadi; otrais pārņem mērķa kodola šaudā, katrs uzņēmums tiek pārņemts tikai vienu reizi.
- `sock_from_std_tcp` / `sock_from_std_udp`: pārņem jau savienotu vai piesaistītu standarta bibliotēkas uzņēmumu, neatverot deskriptoru.
- `buf_pool_new`: izveido `buf_cap` buferu ar `buf_len` baitu rezervi.
- `sock_close`: aizver uzņēmumu, pabeidz pēc kodola deskriptora atbrīvošanas.
- `sock_drop`: sinhrona destrukcijas līgums, noklusējumā rokturis tiek tieši atlaists. Augšlīmeņa destrukcija to izmanto, lai izsaukuma pavedienā atbrīvotu ar nulles piešķirim, nekārtē uzdevumus un nepieceprasa, lai notikumu cilpa strādātu; aizmugure to var pārrakstīt, lai nekavējoties atgrieztu reģistru vai gatavības slotus.

`Domain` ir `V4` / `V6`, `from_addr` ņem saimi no adreses. `SockType` ir `Stream` / `Dgram`. `SockCfg` apraksta atvēršanas opcijas: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` un `v6_only`; noklusēti visas izslēgtas vai `None`, sistēma izlemj.

### Ortogonālie protokoli un failu vadītāji

`TcpDriver` uz `NetDriver` nodrošina baitu plūsmas operācijas.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: atgriež neregistrētu uzņēmumu un pretendentu adresi, uzņēmumu vēlāk pārņem `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: otrais var rokasspīlēšanas laikā iekļaut pirmo slodzes fragmentu; backends, kam tas nav iespējams, nosūta to pēc savienojuma pabeigšanas.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: pēdējais tieši no rezerves atgriež `ManagedBuf`, nevis baitu skaitu.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: nulles kopēšana neesot, pāriet parastai nosūtīšanai, atgriež kodolam nodoto baitu skaitu, nesolot nekopētu.
- `tcp_shutdown`: pēc `Shutdown` pusē slēg vai pilnā slēg.

`AsDriverSock<D>` no ligzdas apvalka atklāj vadītāju un uzņēmumu: `driver` atgriež `&Rc<D>`, `driver_sock` atgriež `&D::Sock`.

`KtlsKey` saglabā kodola TLS izkraušanas atslēgas materiālu: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` un `seq`; `key_slice` / `iv_slice` atgriež tikai derīgos baitus; `Debug` slēpj atslēgas; destrukturēšana izmanto nemaināmu rakstīšanu nullesšanai. `KtlsVersion` ir `Tls12` / `Tls13`, `KtlsCipher` ir `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` piedāvā papildu izkraušanu: noklusēts `ktls_raw_fd` atgriež `None`, `install_ktls` atgriež nenoformu; `&T` un `&mut T` automātiski tālākožina.

`UdpDriver` vienlaikus piedāvā asinhrono un neblokojošo ceļu.

- `udp_bind` / `udp_connect` / `udp_local_addr`; savienotā stāvoklī pieejamas lētākas savienotās datu pakas izsaukumus.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backends var pieņemt un ignorēt; `gso_max_seg` ir katra segmenta slodzes baitu skaits, 1 nozīmē neizmantotu.
- `udp_recv_from` / `udp_send_to`: viena datu paka.
- `udp_recv_batch` / `udp_send_batch`: atgriež datu pakšu skaitu, nevis baitu skaitu.
- `udp_send_gso`: sadala pēc `seg_size` secīgos segmentos, atgriež slodzes kopējo baitu skaitu, nevis segmentu skaitu.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: mēģina tikai vienu reizi, atgriež `None` tikai `WouldBlock` vai `EAGAIN`.

`UdsDriver` ar ceļiem apvieno lokālās plūsmas.

- `uds_bind`: izveido un piesaista gaidīšanas uzņēmumu, tieši vadītāja tur.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: atomiski nosūta un saņem natīvo deskriptoru sarakstus kopā ar ziņojumiem.

`WatchDriver` un `MountWatchDriver` sistēmas uzraudzību un sējumu montēšanas izmaiņas iekļauj vienā notikumu cilpā.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` un `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` un `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` un `TtyDriver` nodrošina starpplatformu procesu izveides un termināļa režīmu līgumus, kur `ProcSignal` ietver `Interrupt`, `Terminate`, `Kill`, `Suspend` un `Resume`.

`FsDriver` uz `IoDriver` nodrošina failu un katalogu operācijas.

- `direct_supported`: noklusēts `false`; patiesi, izsaukējs mēģina `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: patērē uzņēmumu, aizveršana pēc tā lietošanas ir kompilācijas kļūda.
- `file_drop`: sinhrona destrukcijas līgums, noklusējumā rokturis tiek tieši atlaists. `File` destrukcijas laikā to izmanto, lai izsaukuma pavedienā atbrīvotu ar nulles piešķirim, kopā ar `file_close` veidojot divus kanālus; aizmugure to var pārrakstīt, lai sinhroni atgrieztu deskriptoru un slēģa stāvokli.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` apraksta atvēršanas opcijas: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` un `mode`; noklusēti neprosa nevienas tiesības, `mode` noklusēts `0o666`. Backends, kam nav iespējams `direct`, atvēršana kļūdās, nesniedz klusējošu buferēšanu; `no_cache` var tikt ignorēts.

`SyncMode` ir `Data`, `Barrier` un `Full`; pēdējais ir spēcīgākais — ierīcē ar vājāku veiktspēju izpilda pieejamo spēcīgāko atsvaidzēšanu un ziņo par panākumu. `Advise` ir `DontNeed`, `Sequential` un `Random`.

`FileStat` ietver `size`, `is_file`, `is_dir` un `mtime_ns`; modificēšanas laiks ir ar zīmi nanosekundēs, var būt pirms ēras. `DirEntry` ietver `name`, `is_file` un `is_dir`; `name_str` ne-UTF-8 vārda gadījumā atgriež `None`.

`AsDriverFile<D>` atklāj `driver` un `driver_file`. `SendFileDriver` vienlaikus prasa `TcpDriver` un `FsDriver`; `send_file_raw` nosūta faila intervālu plūsmas uzņēmumam, atgriež pārsūtīto baitu skaitu.

### Plūsmas raksturojumi un vadības aktes

Plūsmas raksturojumi tikai aizņemas īpašumu; atgriezamās future nesatur `Send` ierobežojumu; `use<..>` precīzi notver aizņēmumu, tāpēc apvalka tipi var turēt `&mut` pār `.await`.

`AsyncReadRent` secīgi lasa savā buferī.

- `read`: panākumi `Ok(n)` ir `0..=buf_cap()`, buferis šos `n` baitus kā inicializētu prefiksu; `Ok(0)` nozīmē ievades beigas vai bez kapacitātes.
- `read_vec`: secīgi raksta pāri elementiem, ekvivalenti vienam `read` pievienotam buferim.
- `&mut T` automātiski tālākožina.

`AsyncWriteRent` secīgi raksta no sava bufera.

- `write`: viens izsaukums vienu reizi iesniedz, īss skaitītājs ir normāls; `Ok(0)` nozīmē tukšu buferi vai saņemšanas puses vairs nepieņem.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` automātiski tālākožina.

`AsyncReadAtRent` ar `&self` lasa nobīdē, nepārvieto faila kursoru; `&T` un `&mut T` abi tālākožina.

`AsyncWriteAtRent` ar `&mut self` raksta nobīdē, ekskluzīvi, lai izvairītos no savilkšanas; `&mut T` tālākožina.

`AsyncReadManaged` aizdod tikai lasīšanas logu, izvairoties baitu-pāri-baita kopēšanu.

- `fill_buf`: atgriež nekavējoties lasāmu logu, tukšs logs nozīmē ievades beigas, aizņēmuma laikā plūsma netiek pārvietota.
- `consume`: no iepriekšējā loga sākuma izslēdz `amt` baitus; nedrīkst pārsniegt šī loga garumu, īstenojums var samazināt vai paniku.
- `&mut T` automātiski tālākožina.

`LocalSpawn` savā kodolā rindā ievieto iepakotu uzdevumu; uzdevums nesatur `Send`, var notvert `Rc` un `RefCell` utt. vienšadas stāvokļus; `&T` un `Rc<T>` tālākožina.

`Clock` no sava koda lasa monotonas nanosekunDES, nulle ir patvaļīga, salīdzināma tikai ar tā paša pulksteņa nolasījumiem; `&T` un `Rc<T>` tālākožina.

`ReclaimHook` abonē cikla zema biežuma brīvas atgūšanas; `on_reclaim` saņem `now_ns` un kaktis izlemj, cik stāvokļa atbrīvot; metodes ņem `&self`, var reģistrēt tieši kā `Rc<dyn ReclaimHook>`; `&T` un `Rc<T>` tālākožina.

### Kļūdas un rezultāti

`BufResult<T, B>` ir `(io::Result<T>, B)`; pat kļūdas gadījumā buferis tiek atgriezts kopā, var tieši `let (res, buf)` dekomponēt.

`TraitError` aptver `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` un `InvalidArg`; var pārvērst par `io::Error`: `Io` tiek caurlaidts nemainīts, pārējie varianti tiek attiecīgi kartoti uz `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` un `InvalidInput`.

`assert_size!` kompilācijas laikā fiksē baitu izmēru: `assert_size!(T, 64)` ir precīzi 64, `assert_size!(T <= 24)` aizliel tikai pārsniegt 24.

`assert_align!` kompilācijas laikā fiksē izlīdzinājumu: `assert_align!(T, 64)` prasa izlīdzinājumu tieši 64 baiti.
