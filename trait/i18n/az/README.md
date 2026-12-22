[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio işləmə vaxtı təsnifatının saf müqavilə qatı; bufer ötürülməsi, dağınıq-toplama, məlumat təsdiqi emalı, aparat topologiyası, çekirəklərarası oyatma və platforma, protokol və fayl sürücü interfeyslərini əhatə edir.

Tamamlanma növü sistem çağırışları yol davam edir və buferin saxlanması tələb olunur, buna görə `IoBuf` buferi sahib sertifikatı və kernelin tələb etdiyi ünvan, uzunluğa parçalayır, çağırış qayıtdıqdan sonra sertifikatdan bərpası aparılır.

Eyni düzülüş sertifikatı birbaşa ilkin yığma buferini dəyişdirir; parçalama və bərpa əlavə təyinat törətmir. Sertifikat düzülüşü fərqli olduqda ayrıca sertifikat cədvəli işə salınır və açılan zaman parçalanmış elementlər bərpa olunur.

## Əsas xüsusiyyətlər

- Sıfır xarici asılılıq: yalnız standart kitabxana, xata və diaqnostika əl ilə yazılıb, yuxarı qat üçün şəffaf irəli ötürmə təmin edir.
- Tək bufer üçün sıfır əlavə təyinat: `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` və təyinat verilmiş sabit uzunluq çərçivələrinin parçalanması yalnız mülkiyyəti köçürür.
- Konteynerin yerində dəyişdirilməsi: `Vec<B>` və `Box<[B]>` sertifikat və element eyni düzülüşdə olduqda ilkin yığma buferini birbaşa dəyişdirir, fərqli düzülüşdə ayrıca sertifikat cədvəli ayrılır; parçalama ortağında panika açılanda hazır sertifikatlar bərpa olunur, elementlər sızmır.
- Sıfır platforma qolu: heç bir platforma şərtli kompilyasiyası görünmür; detektləmə, çekirək bağlama və oyatma hər sistem arxa tərəfi tərəfindən həyata keçirilir.
- Tək yol ixracı: bütün ictimai tiplər crate kökündən birbaşa iyrə edilir, məsələn `hio_trait::UdpBatch`.
- Kompilyasiya dövrü düzülüş təsdiqləməsi: `assert_size!` və `assert_align!` əsas strukturların bayt ölçüsünü və düzəlməsini sabitləmək üçün istifadə olunur.

## İstifadə və interfeys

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

Tam demo üçün [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs) baxın.

## Interfeys

Bufer, dağınıq-toplama və topa emal xüsusiyyətləri `unsafe`-dir: həyata keçirən ünvanın ödənç müddətində sabit olduğunu və sertifikatın təyinat mülkiyyətini tam saxladığını təmin etməlidir.

### Bufer ötürülməsi

`IoBuf` yalnız oxu buferi.

- `as_init`: təşkil olunmuş ön hissə.
- `buf_ptr` / `buf_len` / `is_empty`: ön hissənin ünvanı, uzunluğu və boş yoxlaması.
- `into_raw`: sahib sertifikatı, ünvan və uzunluğa parçalamaq.
- `from_raw`: sertifikatdan buferin bərpası; həm oxuma-yazma, həm də yalnız oxuma parçalama yollarından yaranan sertifikatları qəbul edir.

`IoBufMut` yazıla bilən bufer, `IoBuf` və `SetLen`-dən irs alır.

- `as_uninit`: bütün tutumun təşkil edilməmiş görünüşü.
- `buf_mut_ptr` / `buf_cap`: yazıla bilən ünvan və ümumi tutum.
- `into_raw_mut`: sertifikat, yazıla bilən ünvan və bütün tutuma parçalamaq.

`SetLen`: görünən təşkil olunmuş uzunluğu tənzimləyir.

- `set_len`: yeni uzunluq tutumu aşmamalıdır, altındakı baytlar təşkil olunmuş olmalıdır; qalan tutum olmayan buferin bütün segmenti görünür qalır.

`IoBuf` `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` və `&'static str` üçün həyata keçirilib; `IoBufMut` və `SetLen` yalnız ilk üç növ üçün həyata keçirilib.

### Dağınıq-toplama

`IoSliceRaw` və `IoSliceMutRaw` uyğun `iovec`-in `#[repr(C)]` cədvəl elementləridir, hər biri boş cədvəl element sabitini `EMPTY` təqdim edir; `WSABUF` düzülüşü fərqlidir, sahə-bah sahə çevirmə tələb olunur.

`IoVecBuf` yalnız oxu bufer vektoru.

- `vec_len` / `total_len`: element sayı və təşkil olunmuş uzunluqların cəmi.
- `into_raw_vec`: `min(vec_len, dst_li.len())` cədvəl elementini yazır, yazılan sayı qaytarır.
- `from_raw`: sertifikatdan konteynerin bərpası.

`IoVecBufMut` yazıla bilən bufer vektoru.

- `vec_len` / `total_cap`: element sayı və tutumların cəmi.
- `into_raw_mut_vec`: `min(vec_len, dst_li.len())` yazıla bilən cədvəl elementini yazır.
- `from_raw`: sertifikatdan konteynerin bərpası.
- `set_vec_len`: ümumi uzunluğu ardıcıllıqla paylayır, ardı elementləri sıfırlayır.

`[B; N]` sertifikatı avara qoyur; `Vec<B>` və `Box<[B]>` sertifikat və element eyni düzülüşdə olduqda yerində dəyişdirir, fərqli düzülüşdə ayrıca sertifikat cədvəli yaradır.

### Məlumat təsdiqi emalı

`UdpBatch`: tək çağırışda göndərilən dataqram toplusu.

- `batch_len` / `batch_cap`: cari dataqram sayı və maksimum yuva sayı.
- `into_raw_batch`: yükləmə cədvəl elementləri və məqsəd ünvanlarını eyni zamanda yazır; yazılan say `batch_len`, yükləmə cədvəli və ünvan cədvəli üçünün minimumu kimi götürülür.
- `from_raw_batch`: sertifikatdan toplunun bərpası.

`UdpBatchMut`: tək çağırışda qəbul edilən dataqram toplusu.

- `batch_len` / `batch_cap`: yuva sayı və maksimum yuva sayı.
- `into_raw_mut_batch`: yazıla bilən yükləmə cədvəl elementlərini yazır.
- `from_raw_mut_batch`: sertifikatdan toplunun bərpası.
- `set_batch_len`: meta məlumatı ardıcıllıqla tətbiq edir, hesabat edilməmiş son yuvalar sıfırlanır, `batch_len` dəyişdirilmir.

`UdpPktMeta`: tək dataqramın tamamlanma meta məlumatı.

- `addr`: qəbul zamanı mənbə ünvanı və ya göndəriş zamanı məqsəd ünvanı.
- `len`: yükləmə uzunluğu.
- `gso_seg`: qəbul tərəfində axınlama hesabatında segment bayt ölçüsü, segment sayı deyil.
- `ecn`: dataqramın açıq tıxanma bildiriş bitləri.

### Aparat topologiyası və çekirək bağlama

`Topology`: prosesin istifadə edə biləcəyi məntiqi çekirəkləri təsvir edir və yerləşdirmə strategiyası əsasından çekirək bağlama məqsədini seçir.

- `probe`: yerli topologiyanı detektləmək.
- `allowed_cpu_li`: prosesin işlədə biləcəyi çekirək alt çoxluğu; konteyner `cpuset` və `taskset` məhdudiyyətlərini əks etdirir.
- `select_core_li`: `Placement` əsasından `cnt` sayda çekirək seçir; `cnt` 0-dır və ya istifadə olunan çoxluq boşdursa boş cədvəl qaytarır.
- `pin_current` / `pin_verify`: cari axını təyin olunan çekirəyə bağlayır və oxu yoxlaması edir.

`Placement` standart `PerfCoreFirst`: əvvəlcə bütün performansı çekirəklərin baş axınlarını alır, sonra enerji səmərəliliyi çekirəklərin baş axınlarını, sonda iki növ çekirəyin super-xat doğmalarını əlavə edir; `Auto` əvvəlcə fiziki çekirəkləri doldurur, sonra doğma çekirəkləri işlədir, böyük/kiçik çekirək fərqi etmir; `PinList` çağırıcı ardıcıllığını qoruyur, istifadə olunan çoxluqdan kənara nömrələri atır, təkrarlanan nömrələri yalnız ilk qeydə alınmanı saxlayır.

`CpuInfo` `id`, `kind` (`Perf` / `Eff`), `numa` və `smt_group` qeydə alır; eyni fiziki çekirəyin axınları `smt_group`-u paylaşır. `CoreId` və `NumaId` uyğun müəyyən olunma tipləridir.

### Çekirəklərarası oyatma və sökdürmə bileti

Hər çekirək öz `!Send` tapşırıq vəziyyətini özünə xassə saxlayır; digər çekirəklər və xarici axınlar onu azad edə bilməz. `DropTicket` yalnız imti və azad edən funksiyanı yaradan çekirəyə qaytarır, həmin çekirəyin axını icra edir.

- `RemoteWake`: `wake` məqsəd çekirəyin hadisə dövrünü kəsir; `wake_from_core` standart irəli ötürməni `wake`-ə yönləndirir, arxa tərəf birbaşa göndəriş yolunu xüsusiləşdirə bilər.
- `DropReturn::send_ticket`: istehsalçı bileti məqsəd çekirəyə qaytarır; uğursuz olduqda bileti alır, təkrar cəhd edə və ya sahib çekirəyə çatma mümkün olduqda azad edər.
- `WakeSink`: məqsəd çekirək tərəfindəki bilet növbəsi; `drop_return` istehsalçı tutamacını alır, `drain_ticket_li` bilet-bilet icra edir və sayı qaytarır, `has_pending` əsas dövrün boşaltmaq lazımdır yoxsa yox yoxlaması üçün; bağlanıçı bilet ya icra etmeli, ya saxlamalıdır, atmaq onun qoruduğu təyinatın sızməmasına səbəb olur.
- `DropTicket`: təhlükəsiz `new` imti və azad edən funksiyanı qabıqlayır; `exec_on_owner` sahib çekirəkdə icra olunur; nə `Copy`, nə də `Drop`-dur, eyni bilet iki dəfə icra edilə bilməz, atmaq açıq sızmadır, səhv axında sükutlu azadlıq deyil.

### Platforma və ictimai şəbəkə

`Platform`: bir arxa tərəf seçir, `Topo`, `Wake` və `Driver`-i əlaqələndirir.

- `probe_topo`: aparat topologiyasını detektləmək.
- `new_driver`: `DriverCfg` əsasınca hadisə dövrü sürücüsü və oyatma tutamacını yaradır; sürücü `Rc` kimi qaytarılır və yaratdığı axında qalır.

`IoDriver` tək çekirək axını ilə idarə olunur.

- `flush_submit`: növbədəki əməliyyatları təqdim edir, kernelə ötürülən sayı qaytarır; hər dövrdə neçə təqdim edəcəyini `submit_all` müəyyən edir.
- `submit_wait`: əvvəlcə təqdim edir, sonra tamamlanma gözləyir; `None` tamamlanma, oyatma və ya siqnal gözləyir, `Some` gözləmə müddətini məhdudlaşdırır.
- `reclaim_idle`: boş dövrdə bərpa xətəsi, təxminən saniyədə bir; standart boş həyata keçirmə.
- `local_wake`: həmin dövrün oyatma tutamacını almaq.

`DriverCfg`: həlqə tutumunu təsvir edir; arxa tərəflər arası ümumi.

- Standart `sq_cap` 256, `cq_mult` 2, `fixed_fd_cap` 0, `submit_all` `true`-dir.
- `cq_mult` tamamlanma növbəsinin təqdim növbəsinə nisbətidir; 1-dən böyük olunduqda dövr məşğul olduqda gələn tamamlanmaları udur.
- `fixed_fd_cap` 0 olduqda tarrifat sabit qeydiyyatı bağlanır; arxa tərəf əməliyyat-başa tarrifat təqdiminə qayırır.
- `submit_all` doğrudursa hər dövr növbədəki bütün əməliyyatları təqdim edir, əks halda qismə-qismə təqdim edir.

`NetDriver` `IoDriver` üzərində yalnız tutamac və bufer hovuzunu müəyyən edir.

- Əlaqəli tiplər: axınlar arası köçürülməsi olana bilən `UnboundSock`, sürücünün saxladığı `Sock` və `BufPool`, hovuzdan çıxarılan `ManagedBuf`.
- `sock_open` / `sock_adopt`: əvvəlki sürücünün olduğu axında qeydə alınmamış tutamacı açıb konfiqurasiya edir, qaytarılan `UnboundSock` axınlar arası köçürülə bilər; ikincisi məqsəd çekirək axında devralır, hər tutamac yalnız bir dəfə devralınır.
- `sock_from_std_tcp` / `sock_from_std_udp`: artıq qoşulmuş və ya bağlanmış standart kitabxana tutamacını devralır; tarrifatı yenidən açmır.
- `buf_pool_new`: `buf_cap` sayda `buf_len` baytlıq bufer hovuzu yaradır.
- `sock_close`: tutamacı bağlayır; kernel tarrifatı azad etdikdən sonra tamam olur.
- `sock_drop`: sinxron destruktor müqaviləsi, defaolt olaraq handle birbaşa atılır. Yuxarı səviyyə destruktoru bu vasitəsilə çağırış potokunda sıfır aloqasiya ilə buraxır, tapşırıqları növbəyə qoymur, hadisə dövrünün işləməsini isə tələb etmir; backend qeydiyyat cədvəlini və ya hazırlıq slotunu dərhal qaytarmaq üçün override edə bilər.

`Domain` `V4` / `V6`-dır; `from_addr` ünvan üzrə ailəni alır. `SockType` `Stream` / `Dgram`-dır. `SockCfg` açılanda seçeneləri təsvir edir: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` və `v6_only`; standart hamısı söndürülür və ya `None`-dir, sistemi müəyyən edir.

### Perpendikulyar protokollar və fayl sürücüsü

`TcpDriver` `NetDriver` üzərində bayt axını əməliyyatları təqdim edir.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: qeydə alınmamış tutamacı və qarşı tərəf ünvanını qaytarır; tutamac sonrakı `sock_adopt` tərəfindən devralınır.
- `tcp_connect` / `tcp_connect_with`: ikincisi ələkeşmə daxilində ilk yükləmə segmentini daşıya bilər; daşıya bilməyən arxa tərəf qoşulma tamamlandıqdan sonra göndərər.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: sonuncusu birbaşa hovuzdan `ManagedBuf` qaytarır, artıq bayt sayı verməyər.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: sıfır kopya mümkün olmadıqda adi göndərişə qayırır; kernelə ötürülən bayt sayını qaytarır, kopyalanmadığına zəmanət vermir.
- `tcp_shutdown`: `Shutdown` əsasınca yarım bağlama və ya tam bağlama.

`AsDriverSock<D>` soket qabığından sürücünü və tutamacı açıq edir: `driver` `&Rc<D>` qaytarır, `driver_sock` `&D::Sock` qaytarır.

`KtlsKey` kernel TLS axınlamasının açar materialını saxlayır: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` və `seq`; `key_slice` / `iv_slice` yalnız etibarlı baytları qaytarır; `Debug` açarı gizlədir; sökdürmədə volatile yazı sıfırlayır. `KtlsVersion` `Tls12` / `Tls13`-dür, `KtlsCipher` `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`-dür.

`AsKtlsFd` ixtiyari axınlama təqdim edir: standart `ktls_raw_fd` `None` qaytarır, `install_ktls` dəstəklənmədiyini qaytarır; `&T` və `&mut T` avtomatik irəli ötürülür.

`UdpDriver` eyni vaxtda sinxron və blok etməyən iki yol təqdim edir.

- `udp_bind` / `udp_connect` / `udp_local_addr`; qoşulmadan sonra daha ucuz qoşulmuş dataqram çağırışlarından istifadə etmək olar.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: arxa tərəf qəbul edib nəzərə almaya bilər; `gso_max_seg` hər segment üçün yükləmə bayt sayıdır, 1 istifadəyə verilə bilmədiyini göstərir.
- `udp_recv_from` / `udp_send_to`: tək dataqram.
- `udp_recv_batch` / `udp_send_batch`: dataqram sayını qaytarır, bayt sayını deyil.
- `udp_send_gso`: `seg_size` əsasınca ardıcıl segmentlərə bölür; yükləmənin ümumi bayt sayını qaytarır, segment sayını deyil.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: yalnız bir dəfə cəhd edir; yalnız `WouldBlock` və ya `EAGAIN` `None` qaytarır.

`UdsDriver` yol vasitəsilə yerli axınları vahidləşdirir.

- `uds_bind`: dinləmə tutamacını yaradaraq bağlayır; birbaşa sürücü tərəfindən saxlanılır.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Nativ handle siyahısını mesajla birlikdə atomar şəkildə göndərir və qəbul edir.

`WatchDriver` və `MountWatchDriver` sistemi monitorinqi və mount dəyişikliklərini eyni hadisə dövrünə birləşdirir.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` və `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` və `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` və `TtyDriver` platformalararasi proses yaratma və terminal rejimi müqaviləsini təmin edir; burada `ProcSignal` `Interrupt`, `Terminate`, `Kill`, `Suspend` və `Resume`-i əhatə edir.

`FsDriver` `IoDriver` üzərində fayl və qovluq əməliyyatları təqdim edir.

- `direct_supported`: standart `false`-dir; doğru olduqda çağırıcı `OpenOpt::direct` cəhd edir.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: tutamacı istehlak edir; bağlandıqdan sonra istifadə kompilyasiya xətasıdır.
- `file_drop`: sinxron destruktor müqaviləsi, defaolt olaraq handle birbaşa atılır. `File` destruktoru zamanı bu vasitəsilə çağırış potokunda sıfır aloqasiya ilə buraxılır, `file_close` ilə iki paralel xətt təşkil edir; backend deskriptoru və kilid vəziyyətini sinxron qaytarmaq üçün override edə bilər.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` açılanda seçenekleri təsvir edir: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` və `mode`; standart heç bir icazə tələb etmir, `mode` standart `0o666`-dır. Arxa tərəf `direct`-i təmin edə bilməyəndə açma uğursuz olur, sükutlu buferləmə edilmir; `no_cache` nəzərə alınmaya bilər.

`SyncMode` `Data`, `Barrier` və `Full`-dur; sonuncusu ən güclüdür, cihaz zəif olduqda əldə edilə bilən ən güclü tərəzi icra edib uğuru hesabat edir. `Advise` `DontNeed`, `Sequential` və `Random`-dur.

`FileStat` `size`, `is_file`, `is_dir` və `mtime_ns` daxil edir; dəyişmə zamanı işarəli nanosekundda ölçülür, əsrə öncə ola bilər. `DirEntry` `name`, `is_file` və `is_dir` daxil edir; `name_str` ad UTF-8 olmadıqda `None` qaytarır.

`AsDriverFile<D>` `driver` və `driver_file` açıq edir. `SendFileDriver` eyni vaxtda `TcpDriver` və `FsDriver` tələb edir; `send_file_raw` fayl aralıqını axın tutamacına ötürür, ötürülən bayt sayını qaytarır.

### Axın xüsusiyyətləri və proqramlaşdırma xətəsi

Axın xüsusiyyətləri yalnız mülkiyyəti ödənç qaytarır; qaytarılan future-ler `Send` məhdudiyyəti daşımır, `use<..>` ödənçi dəqiq tutaraq, buna görə qabıq tipləri `.await` üzü `&mut` saxlaya bilir.

`AsyncReadRent`: ardıcıllıqla öz buferinə oxumaq.

- `read`: uğurlu olduqda `Ok(n)` `0..=buf_cap()` aralığında olur; bufer bu `n` baytı təşkil olunmuş ön hissə kimi götürür. `Ok(0)` girişin bitdiyini və ya tutum təmin edilmədiyini göstərir.
- `read_vec`: elementlər üzrə ardıcıllıqla yazır; birləşdirilmiş buferə bir dəfə `read` yürütməyə ekvivalentdir.
- `&mut T` avtomatik irəli ötürülür.

`AsyncWriteRent`: öz buferindən ardıcıllıqla yazmaq.

- `write`: bir çağırışda ən çox bir təqdimat; qısa sayma normaldır. `Ok(0)` buferin boş olduğunu və ya qəbulçunun artıq qəbul etmədiyini göstərir.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` avtomatik irəli ötürülür.

`AsyncReadAtRent` `&self` ilə ofsetdə oxuyur; fayl kursorunu irəli aparmır. `&T` və `&mut T` ikisi də irəli ötürülür.

`AsyncWriteAtRent` `&mut self` ilə ofsetdə yazır; qarışdırmadan qaçmaq üçün təkbaşına işləyir. `&mut T` irəli ötürülür.

`AsyncReadManaged`: yalnız oxu pəncərəsi ödənç qaytarır; bayt-bayt kopyalayışdan qaçır.

- `fill_buf`: dərhal oxuna bilən pəncərəni qaytarır; boş pəncərə girişin bitdiyini göstərir, ödənç müddətində axın hərəkət etdirilə bilməz.
- `consume`: əvvəlki pəncərənin əsasından `amt` baytı təyinatdan azad edir; həmin pəncərənin uzunluğunu aşmamalıdır, həyata keçirmə kəsə və ya panika edə bilər.
- `&mut T` avtomatik irəli ötürülür.

`LocalSpawn` aid olduğu çekirəkdə quti halına gətirilmiş tapşırığı növbəyə qoyur; tapşırıq `Send` daşımır, `Rc` və `RefCell` kimi tək-axın vəziyyətlərini tutə bilər. `&T` və `Rc<T>` irəli ötürülür.

`Clock` aid olduğu çekirəkdən monoton nanosekundları oxuyur; başlanğıc nöqtəsi istənilən, yalnız eyni saatın oxunması ilə müqayisə oluna bilər. `&T` və `Rc<T>` irəli ötürülür.

`ReclaimHook` dövrün aşağı tezlikli boş dövrdə bərpasını izləyir; `on_reclaim` `now_ns` alır və xətənin neçə vəziyyət azad edəcəyini müəyyən edir. Üsul `&self` alır, birbaşa `Rc<dyn ReclaimHook>` kimi qeydiyyatdan keçə bilər. `&T` və `Rc<T>` irəli ötürülür.

### Xata və nəticə

`BufResult<T, B>` `(io::Result<T>, B)`-dır; uğursuz olduqda belə buferi birlikdə qaytarır, birbaşa `let (res, buf)` destrukta oluna bilər.

`TraitError` `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` və `InvalidArg` əhatə edir; `io::Error`-a çevrilə bilər: `Io` orijinal kimi ötürülür, qalan variasiyalar müvafiq olaraq `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` və `InvalidInput`-a uyğunlaşdırılır.

`assert_size!` kompilyasiya dövründə bayt ölçüsünü sabitləşdirir: `assert_size!(T, 64)` 64-ə dəqiq bərabər olmalı, `assert_size!(T <= 24)` 24-dən artıq qadağan edir.

`assert_align!` kompilyasiya dövründə düzəlməni sabitləşdirir: `assert_align!(T, 64)` düzəlmənin dəqiq 64 bayt olmasını tələb edir.
