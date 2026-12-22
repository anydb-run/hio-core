[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Чисто слој уговора hio runtime-а, покрива пренос буфера, скатер-граџер, серијску прераду података, хардверску топологију, прокерно бужање, као и интерфејсе платформи, протокола и файлских драјвера.

Током боравка завршног системског позива буфер мора и даље бити држан, па `IoBuf` расклапа буфер на власнички токен и адресу, дужину коју кернел захтева, а након повратка позива буфер се рестаура из токена.

Токени истог распореда директно препишу оригинални хип буфер, расклапање и рестаурација не стварају допунске алоцирање; када распоред токена разликује, користи се независна табела токена, а експандовани елементи се враћају при развијању.

## Основне карактеристике

- Нема спољних зависности: само std библиотека, грешке и дијагноза рукописани, за транспарентно пресрнување горњим слојевима.
- Нула допунских алоцирања за један буфер: расклапање `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` и прилагођених фиксне дужине фрумова само преноси власништво.
- Контејнер се препишу на лицу места: `Vec<B>` и `Box<[B]>` директно препишу оригинални хип буфер када токен и елемент деле исти распоред; различит распоред алоцира одвојену табелу токена; паник при расклапању враћа већ створене токене, без цурења елемената.
- Нема платформених гранки: ниједна условна компилација по платформи, детекција, везивање једрица и бужање реализовани од стране сваког системског задњег дела.
- Извоз једним путем: сви јавни типови се импортују директно из корена crate-а, нпр. `hio_trait::UdpBatch`.
- Компилаторска асерција распореда: `assert_size!` и `assert_align!` фиксирају бајт димензију и поравнање кључних структура.

## Корациоње и интерфејси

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

Комплетна демонстрација у [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Интерфејси

Карактеристике буфера, скатер-граџера и серијске прераде су `unsafe`: имплементери морају гарантовати стабилност адресе током периода позајмице и да токен у потпуности држи власништво над алоцирањем.

### Пренос буфера

`IoBuf` буфер само за читање.

- `as_init`: иницијализовани префикс.
- `buf_ptr` / `buf_len` / `is_empty`: адреса, дужина и провера празнине префикса.
- `into_raw`: расклопи на власнички токен, адресу и дужину.
- `from_raw`: рестаура буфер из токена, прихвата токене са обе раскладне путање, читања и писања.

`IoBufMut` буфер за писање, наслеђује `IoBuf` и `SetLen`.

- `as_uninit`: неиницијализовани преглед целог капацитета.
- `buf_mut_ptr` / `buf_cap`: адреса за писање и укупан капацитет.
- `into_raw_mut`: расклопи на токен, адресу за писање и укупан капацитет.

`SetLen` подешава видљиву иницијализовану дужину.

- `set_len`: нова дужина не сме прелазити капацитет, бајтови испод морају бити иницијализовани; буфер без преосталог капацитета држи целу секцију видљивом.

`IoBuf` имплементиран за `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` и `&'static str`; `IoBufMut` и `SetLen` само за прва три.

### Скатер-граџер

`IoSliceRaw` и `IoSliceMutRaw` су `#[repr(C)]` ставке одговарајуће `iovec`-у, свака нуди константу празне ставке `EMPTY`; `WSABUF` има другачији распоред, захтева пољско-пољску конверзију.

`IoVecBuf` вектор буфера само за читање.

- `vec_len` / `total_len`: број елемената и збир иницијализованих дужина.
- `into_raw_vec`: упише `min(vec_len, dst_li.len())` ставки, врати број уписаних.
- `from_raw`: рестаура контејнер из токена.

`IoVecBufMut` вектор буфера за писање.

- `vec_len` / `total_cap`: број елемената и збир капацитета.
- `into_raw_mut_vec`: упише `min(vec_len, dst_li.len())` ставки за писање.
- `from_raw`: рестаура контејнер из токена.
- `set_vec_len`: дodelи укупну дужину по редоследу, следећи елементи се нислирају.

`[B; N]` ставља токен на стуб; `Vec<B>` и `Box<[B]>` препишу на лицу места када токен и елемент деле распоред, иначе граде одвојену табелу токена.

### Серијска прерада података

`UdpBatch` серија датграма сланих у једном позиву.

- `batch_len` / `batch_cap`: тренутан број датграма и максималан број слотова.
- `into_raw_batch`: истовремено упише ставки терета и адресе одредишта, број уписаних је минимум од `batch_len`, табеле терета и табеле адреса.
- `from_raw_batch`: рестаура серију из токена.

`UdpBatchMut` серија датграма примљених у једном позиву.

- `batch_len` / `batch_cap`: број слотова и максималан број слотова.
- `into_raw_mut_batch`: упише ставки терета за писање.
- `from_raw_mut_batch`: рестаура серију из токена.
- `set_batch_len`: примени метаподатке по редоследу, нерапоавштени репни слотови се нислирају, не мења `batch_len`.

`UdpPktMeta` метаподаци завршетка за један датграма.

- `addr`: адреса извора при примању или адреса одредишта при слању.
- `len`: дужина терета.
- `gso_seg`: бајтска величина сегмента коју пријемни део одмерава, није број сегмената.
- `ecn`: бит експлицитног обавештавања о конгестији датграме.

### Хардверска топологија и везивање једрица

`Topology` описује логичке једрице доступне процесу и одабира циљеве везивања према стратегији распоређивања.

- `probe`: детектује локалну топологију.
- `allowed_cpu_li`: подскијуп једрица на којима процес може да ради, одражава ограничења контејнера `cpuset` и `taskset`.
- `select_core_li`: одабери до `cnt` једрица према `Placement`; врати празну листу када је `cnt` 0 или доступан скуп празан.
- `pin_current` / `pin_verify`: вези текући нит на назначену једрицу и верификуј поновним читањем.

`Placement` по подразумевано `PerfCoreFirst`: прво узми све примарне нити перформанс једрица, затим примарне нити ефикасности, на крају допуни хиперцерење брате обое врсте једрица; `Auto` прво попуни физичке једрице, затим брате, без поделе на велике и мале; `PinList` чува редослед позивајућег, одбацује бројеве изван доступног скупа, дупли бројеви држе прво појављивање.

`CpuInfo` забележава `id`, `kind` (`Perf` / `Eff`), `numa` и `smt_group`; нити исте физичке једрице деле `smt_group`. `CoreId` и `NumaId` су одговарајући идентификациони типови.

### Прокерно бужање и депозити деструкције

Свака једрица ексклузивно држи своје `!Send` стање задатка, друга једрица и спољашње нити не могу да га ослободе. `DropTicket` само враћа показивач и функцију ослобађања на креаторску једрицу, где га та нит извршава.

- `RemoteWake`: `wake` прекида евидентни круг циљне једрице; `wake_from_core` подразумевано пресрнува на `wake`, задњи део може специјализовати директни пут.
- `DropReturn::send_ticket`: произвођач враћа депозит на циљну једрицу; при неуспеху депозит се преузима назад, може се покушати поново или чекати док власничка једрица не постане доступна за ослобађање.
- `WakeSink`: реду депозита на страни циљне једрице, `drop_return` преузима рачуницу произвођача, `drain_ticket_li` извршава један по један и враћа број, `has_pending` главном кругу каже да ли треба да испушти; затворена функција мора извршити или држати депозит, одбацивање је експлицитно цурење заштићене алоцирања.
- `DropTicket`: неспрег `new` опакује показивач и функцију ослобађања, `exec_on_owner` извршава на власничкој једрици; није ни `Copy` ни `Drop`, исти депозит не може двапут да се изврши, одбацивање је експлицитно цурење, а не тихо ослобађање на погрешној нити.

### Платформа и општа мрежа

`Platform` изабере једном задњи део, повезује `Topo`, `Wake` и `Driver`.

- `probe_topo`: детектује хардверску топологију.
- `new_driver`: према `DriverCfg` створи драјвер евидентног круга и ручице бужања, драјвер се враћа као `Rc` и остаје на нити која га је створила.

`IoDriver` покреће једна нит на једној једрици.

- `flush_submit`: поднесе наредбене операције, врати број предат кернелу; колико се по кругу подноси одређује `submit_all`.
- `submit_wait`: прво поднесе, затим чека завршетак, `None` чека до завршетка, бужања или сигнала, `Some` ограничава дужину чекања.
- `reclaim_idle`: кука за повлачење при мировању, приближно једном у секунди, подразумавано празна имплементација.
- `local_wake`: преузми ручицу бужања за тај круг.

`DriverCfg` описује капацитет прстена, опште важи за све задње делове.

- Подразумевана вредност `sq_cap` је 256, `cq_mult` је 2, `fixed_fd_cap` је 0, `submit_all` је `true`.
- `cq_mult` је више од редова завршетка у односу на редов подношења, веће од 1 апсорбује завршетке који стигну док је круг заузет.
- Када је `fixed_fd_cap` 0, искључује се фиксна регистрација дескриптора, задњи део се враћа на подношење дескриптора операција по операцију.
- Када је `submit_all` тачно, сваки круг подноси све наредбене операције, иначе у партијама.

`NetDriver` изнад `IoDriver` уговара само ручице и бакар буфера.

- Асоцијални типови: `UnboundSock` који се може превести између нити, `Sock` и `BufPool` које држи драјвер, `ManagedBuf` извлачен из бакра.
- `sock_open` / `sock_adopt`: први отвара и подешава нерегистрована ручица на нити где драјвер живи, вратљив `UnboundSock` може да се преведе између нити; други преузима на нити циљне једрице, свака ручица се преузима једном.
- `sock_from_std_tcp` / `sock_from_std_udp`: преуземи већ повезану или већ везану ручицу std библиотеке, не отвара дескрипор поново.
- `buf_pool_new`: створи бакар од `buf_cap` буфера по `buf_len` бајта.
- `sock_close`: затвори ручицу, заврши након што кернел ослободи дескрипор.
- `sock_drop`: sinhroni ugovor o destrukciji, podrazumevano direktno odbacuje ručku. Gornjoslojna destrukcija preko nje oslobađa bez alociranja u pozivačkoj niti, ne stavlja zadatke u red niti zahteva da event petlja radi; backend može da prepiše radi trenutnog vraćanja registarske tabele ili spremnog slota.

`Domain` је `V4` / `V6`, `from_addr` из адресе узима фамилију. `SockType` је `Stream` / `Dgram`. `SockCfg` описује опције отварања: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` и `v6_only`, подразумевано све искључено или `None`, одлучује систем.

### Ортогонални протоколи и файлски драјвери

`TcpDriver` изнад `NetDriver` пружа операције бита тока.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: врати нерегистровану ручицу и адресу стране, ручица се касније преузима преко `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: други може да носи први део терета у рукоподршавању, задњи део који не може да носи шаље након успостављања везе.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: последњи директно врати `ManagedBuf` из бакра, више не враћа број бајта.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: када нулти копира нје доступан, враћа на обично слање, враћа број бајта предат кернелу, не гарантира да није копирано.
- `tcp_shutdown`: полу-затварање или потпуно затварање према `Shutdown`.

`AsDriverSock<D>` из socket опаке излаже драјвер и ручицу: `driver` враћа `&Rc<D>`, `driver_sock` враћа `&D::Sock`.

`KtlsKey` чува кључни материјал за кернелско TLS одмеравање: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` и `seq`; `key_slice` / `iv_slice` враћају само валидне бајтове; `Debug` крије кључ; деструкција користи volatile писање за нулирање. `KtlsVersion` је `Tls12` / `Tls13`, `KtlsCipher` је `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` пружа опционално одмеравање: подразумевано `ktls_raw_fd` враћа `None`, `install_ktls` враћа није подржано, `&T` и `&mut T` аутоматски пресрнувају.

`UdpDriver` пружа асинхрону и неблокирајућу пут истовремено.

- `udp_bind` / `udp_connect` / `udp_local_addr`; након повезивања доступни је јефтинији позив повезаних датграма.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: задњи део може да прими и игнорише; `gso_max_seg` је број бајта терета по сегменту, 1 значи недоступно.
- `udp_recv_from` / `udp_send_to`: један датграма.
- `udp_recv_batch` / `udp_send_batch`: враћа број датграма, не број бајта.
- `udp_send_gso`: ресече на континуалне сегменте по `seg_size`, враћа укупан број бајта терета, не број сегмената.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: покушај само једном, само `WouldBlock` или `EAGAIN` враћа `None`.

`UdsDriver` уједначава локалне токове преко путања.

- `uds_bind`: створи и вези ручицу слухања, драјвер је директно држи.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`：Atomsko slanje i primitak liste nativnih ručica uz poruke.

`WatchDriver` i `MountWatchDriver` spajaju sistemsko praćenje i promene montaže volymi u istu petlju događaja.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` i `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` i `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` i `TtyDriver` obezbeđuju prenosive ugovore o izvođenju procesa i terminalnom režimu, gde `ProcSignal` obuhvata `Interrupt`, `Terminate`, `Kill`, `Suspend` i `Resume`.

`FsDriver` изнад `IoDriver` пружа операције фајлова и директоријума.

- `direct_supported`: подразумевано `false`; када је тачно, позивајући покушава `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: конзумира ручицу, коришћење након затварања је компилациона грешка.
- `file_drop`: sinhroni ugovor o destrukciji, podrazumevano direktno odbacuje ručku. Pri destrukciji `File` preko nje se oslobađa bez alociranja u pozivačkoj niti i formira dvostruki mehanizam sa `file_close`; backend može da prepiše radi sinhronog vraćanja deskriptora i stanja zaključavanja.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` описује опције отварања: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` и `mode`, подразумевано се не тражи ниједна дозвола, `mode` подразумевано `0o666`. Када задњи део не може да задовољи `direct`, отварање не успева, без тихог мемирања; `no_cache` се може игнорисати.

`SyncMode` је `Data`, `Barrier` и `Full`, последње је најснажније, када уређај подржава слабије извршава најснажније освежавање и пријави успјех. `Advise` је `DontNeed`, `Sequential` и `Random`.

`FileStat` садржи `size`, `is_file`, `is_dir` и `mtime_ns`, време измене је предзнакована наносекунда, може бити пре епохе. `DirEntry` садржи `name`, `is_file` и `is_dir`, `name_str` враћа `None` када име није UTF-8.

`AsDriverFile<D>` излаже `driver` и `driver_file`. `SendFileDriver` захтева и `TcpDriver` и `FsDriver`, `send_file_raw` шаље интервал фајла на ручицу тока, враћа број пренесених бајта.

### Карактеристике тока и куке распоређивања

Карактеристике тока само позајмају власништво, вратљиви futures немају `Send` ограничење, `use<..>` тачно хвата позајмицу, па опаки типови могу држати `&mut` преко `.await`.

`AsyncReadRent` секвенцијално чита у сопствени буфер.

- `read`: при успеху `Ok(n)` је у `0..=buf_cap()`, буфер има ове `n` бајта као иницијализовани префикс; `Ok(0)` значи крај улаза или немогућ капацитет.
- `read_vec`: уписује преко елемената по редоследу, еквивалентно једном `read` на спојеном буферу.
- `&mut T` аутоматски пресрнува.

`AsyncWriteRent` секвенцијално пише из сопственог буфера.

- `write`: један позив до једног подношења, кратка бројања су нормална; `Ok(0)` значи празан буфер или примајући више не прихвата.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` аутоматски пресрнува.

`AsyncReadAtRent` чита на померају са `&self`, не помера фајлски курзор; `&T` и `&mut T` оба пресрнувају.

`AsyncWriteAtRent` пише на померају са `&mut self`, ексклузивно да избега претплетање; `&mut T` пресрнува.

`AsyncReadManaged` позајмљује прозор само за читање, избегавајући бајт-по-бајт копирање.

- `fill_buf`: враћа одмах читљив прозор, празан прозор значи крај улаза, током позајмице ток се не помера.
- `consume`: повуци `amt` бајта из главе претходног прозора; не сме прелазити дужину тог прозора, имплементација може скратити или паниковати.
- `&mut T` аутоматски пресрнува.

`LocalSpawn` стави упакзовану задатак у ред на припадајућој једрици, задатак нема `Send`, може захватити једнонитење стања као `Rc` и `RefCell`; `&T` и `Rc<T>` пресрнувају.

`Clock` чита монотона наносекунде са припадајуће једрице, почетна тачка измишљена, само се упоређује са читањима истог сата; `&T` и `Rc<T>` пресрнувају.

`ReclaimHook` прати ниско-фреквентно повлачење при мировању круга, `on_reclaim` prima `now_ns` и кука одлучује колико стања да се ослободи; метода узима `&self`, може се директно регистровати као `Rc<dyn ReclaimHook>`; `&T` и `Rc<T>` пресрнувају.

### Грешке и резултати

`BufResult<T, B>` је `(io::Result<T>, B)`, чак и при неуспеху врати буфер уз резултат, директно се може деструктуисати као `let (res, buf)`.

`TraitError` покрива `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` и `InvalidArg`, конвертујемо у `io::Error`: `Io` се прослеђује непромењено, остале варијанте мапирају на `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` и `InvalidInput`.

`assert_size!` компилаторски фиксира бајт димензију: `assert_size!(T, 64)` тачно 64, `assert_size!(T <= 24)` забрањује више од 24.

`assert_align!` компилаторски фиксира поравнање: `assert_align!(T, 64)` захтева поравнање тачно 64 бајта.
