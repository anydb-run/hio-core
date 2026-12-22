[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio çalışma zamanının saf sözleşme katmanı; tampon devri, dağıt-topla, veri parti işleme, donanım topolojisi, çekirler arası uyandırma ile platform, protokol ve dosya sürücü arayüzlerini kapsar.

Tamamlama tabanlı sistem çağrıları askıda iken tamponu hâlâ elde tutmak zorundadır; bu nedenle `IoBuf` tamponu sahip jetonu ile çekirdeğin gerektirdiği adres ve uzunluğa böler, çağrı döndüğünde jetonla geri yükler.

Aynı yerleşime sahip jeton, orijinal yığın tamponunu doğrudan yeniden yazar; ayrıştırma ve geri yükleme ek tahsis üretmez. Jeton yerleşimi farklıysa bağımsız jeton tablosu kullanılır ve açığa çıkarılırken ayrıştırılmış öğeler geri yüklenir.

## Temel Özellikler

- Sıfır dış bağımlılık: yalnızca standart kütüphane; hatalar ve tanılama elle yazılmış, üst katmanlara şeffaf olarak iletir.
- Tekil tampon için sıfır ek tahsis: `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` ve özel sabit uzunlukta çerçeve ayrıştırmaları yalnızca sahipliği devreder.
- Konteyner yerinde yeniden yazma: `Vec<B>` ve `Box<[B]>`, jeton ile öğe yerleşimi aynıysa orijinal yığın tamponunu doğrudan yeniden yazar; farklı yerleşimde yalnızca ayrı jeton tablosu tahsis edilir. Ayrıştırma ortasında panik, üretilmiş jetonları geri yükler; öğe sızıntısı vermez.
- Sıfır platform dallanması: hiçbir platform koşullu derlemesi yoktur; keşif, çekirde bağlama ve uyandırma her sistem arka ucu tarafından uygulanır.
- Tek yol dışa aktarımı: tüm herkese açık tipler doğrudan crate kökünden içe aktarılır, örneğin `hio_trait::UdpBatch`.
- Derleme zamanı yerleşim denetimi: `assert_size!` ve `assert_align!`, kritik yapıların bayt boyutunu ve hizalamasını sabitler.

## Kullanım ve Arayüz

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

Tam gösterim için [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs) dosyasına bakın.

## Arayüz

Tampon, dağıt-topla ve parti işleme özellikleri `unsafe`'dir: uygulayıcılar, adreslerin ödünç kullanım süresince kararlı olduğunu ve jetonların tahsis sahipliğini tam olarak elde tuttuğunu garanti etmelidir.

### Tampon Devri

`IoBuf` salt okunur tampon.

- `as_init`: başlatılmış önek.
- `buf_ptr` / `buf_len` / `is_empty`: önekin adresi, uzunluğu ve boşluk denetimi.
- `into_raw`: sahip jetonu, adres ve uzunluk olarak ayrıştırır.
- `from_raw`: jetondan tamponu geri yükler; hem oku-yaz hem de salt okunur ayrıştırma yollarından üretilen jetonları kabul eder.

`IoBufMut` yazılabilir tampon; `IoBuf` ve `SetLen`'i devralır.

- `as_uninit`: tam kapasitenin başlatılmamış görünümü.
- `buf_mut_ptr` / `buf_cap`: yazılabilir adres ve toplam kapasite.
- `into_raw_mut`: jeton, yazılabilir adres ve tam kapasite olarak ayrıştırır.

`SetLen` görünür başlatılmış uzunluğu ayarlar.

- `set_len`: yeni uzunluk kapasiteyi aşamaz; alttaki baytlar başlatılmış olmalıdır; kalan kapasitesi olmayan tampon tam olarak görünür kalır.

`IoBuf`, `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` ve `&'static str` üzerinde uygulanır; `IoBufMut` ve `SetLen` yalnızca ilk üçünde uygulanır.

### Dağıt-Topla

`IoSliceRaw` ve `IoSliceMutRaw`, karşılık gelen `iovec` için `#[repr(C)]` tablo öğeleridir; her biri boş tablo öğesi sabiti `EMPTY` sağlar. `WSABUF` yerleşimi farklıdır, alan bazında dönüştürme gerekir.

`IoVecBuf` salt okunur tampon vektörü.

- `vec_len` / `total_len`: öğe sayısı ve başlatılmış uzunluk toplamı.
- `into_raw_vec`: `min(vec_len, dst_li.len())` tablo öğesini yazar, yazılan sayıyı döndürür.
- `from_raw`: jetondan konteyneri geri yükler.

`IoVecBufMut` yazılabilir tampon vektörü.

- `vec_len` / `total_cap`: öğe sayısı ve kapasite toplamı.
- `into_raw_mut_vec`: `min(vec_len, dst_li.len())` yazılabilir tablo öğesini yazar.
- `from_raw`: jetondan konteyneri geri yükler.
- `set_vec_len`: sırayla toplam uzunluğu dağıtır, sonraki öğeleri sıfırlar.

`[B; N]` jetonu yığın üzerinde tutar; `Vec<B>` ve `Box<[B]>`, jeton ile öğe yerleşimi aynıysa yerinde yeniden yazar, farklı yerleşimde ayrı jeton tablosu oluşturur.

### Veri Parti İşleme

`UdpBatch` tek çağrıda gönderilen datagram partisi.

- `batch_len` / `batch_cap`: mevcut datagram sayısı ve maksimum slot sayısı.
- `into_raw_batch`: hem yük tablo öğelerini hem de hedef adresleri yazar; yazılan sayı `batch_len`, yük tablosu ve adres tablosu üçünün en küçük değerini alır.
- `from_raw_batch`: jetondan partiyi geri yükler.

`UdpBatchMut` tek çağrıda alınan datagram partisi.

- `batch_len` / `batch_cap`: slot sayısı ve maksimum slot sayısı.
- `into_raw_mut_batch`: yazılabilir yük tablo öğelerini yazar.
- `from_raw_mut_batch`: jetondan partiyi geri yükler.
- `set_batch_len`: sırayla meta veriyi uygular, raporlanmayan kuyruk slotlarını sıfırlar; `batch_len`'i değiştirmez.

`UdpPktMeta` tekil datagramın tamamlanma meta verisi.

- `addr`: alımda kaynak adresi veya gönderimde hedef adres.
- `len`: yük uzunluğu.
- `gso_seg`: alım tarafı offload'ın bildirdiği segment bayt boyutu; segment sayısı değil.
- `ecn`: datagramın açık tıkanıklık bildirimi biti.

### Donanım Topolojisi ve Çekirde Bağlama

`Topology`, sürecin kullanabileceği mantıksal çekirdekleri açıklar ve yerleşim stratejisine göre çekirde bağlama hedefini seçer.

- `probe`: yerel topolojiyi keşfeder.
- `allowed_cpu_li`: sürecin çalıştırabileceği çekirdek altkümesi; konteyner `cpuset` ve `taskset` kısıtlamaları yansıtılmıştır.
- `select_core_li`: `Placement`'a göre en fazla `cnt` çekirdek seçer; `cnt` sıfır veya kullanılabilir küme boşsa boş tablo döndürür.
- `pin_current` / `pin_verify`: mevcut iş parçacığını verilen çekirdeğe bağlar ve geri okuyarak doğrular.

`Placement` varsayılanı `PerfCoreFirst`: önce tüm performans çekirdeklerinin ana iş parçacıklarını alır, ardından enerji verimliliği çekirdeklerinin ana iş parçacıklarını, en son iki tür çekirdeğin SMT kardeşlerini tamamlar; `Auto` önce fiziksel çekirdekleri doldurur sonra kardeş çekirdekleri kullanır, büyük/küçük çekirdek ayrımı yapmaz; `PinList` çağıran sırasını korur, kullanılabilir küme dışındaki kimlikleri atar, tekrarlanan kimliklerde yalnızca ilk görünümü bırakır.

`CpuInfo`, `id`, `kind` (`Perf` / `Eff`), `numa` ve `smt_group` kaydeder; aynı fiziksel çekirdeğin iş parçacıkları `smt_group`'u paylaşır. `CoreId` ve `NumaId` karşılık gelen kimlik tipleridir.

### Çekirler Arası Uyandırma ve Çözümleme Bileti

Her çekirdek kendi `!Send` görev durumunu münhasıran elde tutar; başka çekirdekler ve dış iş parçacıkları onu serbest bırakamaz. `DropTicket` yalnızca işaretleyi ve serbest bırakma fonksiyonunu oluşturan çekirdeğe geri gönderir; bu çekirdek iş parçacığı tarafından çalıştırılır.

- `RemoteWake`: `wake`, hedef çekirdek olay döngüsünü yarıdan geçirir; `wake_from_core` varsayılan olarak `wake`'e iletir, arka uç doğrudan gönderim yolunu özelleştirebilir.
- `DropReturn::send_ticket`: üretici bileti hedef çekirdeğe geri gönderir; başarısızlıkta bileti geri alır, yeniden denemeye veya sahiplik çekirdeğe erişilebilir olduğunda serbest bırakmaya bırakılabilir.
- `WakeSink`: hedef çekirdek tarafındaki bilet kuyruğu; `drop_return` üretici tutamacını alır, `drain_ticket_li` her birini sırayla çalıştırır ve sayıyı döndürür, `has_pending` ana döngünün boşaltma gerekip gerekmediğini belirlemesi için kullanılır; kapalı fonksiyon ya bileti çalıştırmalı ya da elde tutmalı, atılması koruduğu tahsisi sızdırır.
- `DropTicket`: güvensiz `new` işaretleyi ve serbest bırakma fonksiyonunu sarar; `exec_on_owner` sahiplik çekirdeğinde çalıştırır. Ne `Copy` ne de `Drop`'tür; aynı bilet iki kez çalıştırılamaz, atılması açık bir sızıntıdır, yanlış iş parçacığında sessizce serbest bırakma değildir.

### Platform ve Ortak Ağ

`Platform`, tek bir arka uç seçer; `Topo`, `Wake` ve `Driver`'ı ilişkilendirir.

- `probe_topo`: donanım topolojisini keşfeder.
- `new_driver`: `DriverCfg`'e göre olay döngüsü sürücüsünü ve uyandırma tutamacını oluşturur; sürücü `Rc` ile döndürülür ve onu oluşturan iş parçacığında kalır.

`IoDriver` tek çekirdek iş parçacığı tarafından sürülür.

- `flush_submit`: kuyruktaki işlemleri gönderir, çekirdeğe devredilen sayıyı döndürür; her turda ne kadarın gönderileceğini `submit_all` belirler.
- `submit_wait`: önce gönderir sonra tamamlanmayı bekler; `None` tamamlanma, uyandırma veya sinyale kadar bekler, `Some` bekleme süresini sınırlar.
- `reclaim_idle`: boşta kurtarma kanca noktası, yaklaşık saniyede bir; varsayılan olarak boş uygulama.
- `local_wake`: bu döngünün uyandırma tutamacını alır.

`DriverCfg`, halka kapasitesini açıklar; arka uçlar arası ortaktır.

- Varsayılan `sq_cap` 256, `cq_mult` 2, `fixed_fd_cap` 0, `submit_all` `true`'dur.
- `cq_mult`, tamamlama kuyruğunun gönderim kuyruğuna oranıdır; 1'den büyük, döngü yoğunken ulaşan tamamlayıcıları emebilir.
- `fixed_fd_cap` 0 iken betik sabitleme devre dışıdır; arka uç işlem bazlı betik gönderimine döner.
- `submit_all` gerçekse her turda tüm kuyruktaki işlemler gönderilir, aksi halde parti parti gönderilir.

`NetDriver`, `IoDriver` üzerinde yalnızca tutamaç ve tampon havuzunu sözleşmeye bağlar.

- İlişkili tipler: iş parçacıkları arası taşınabilir `UnboundSock`, sürücünün tuttuğu `Sock` ve `BufPool`, havuzdan alınan `ManagedBuf`.
- `sock_open` / `sock_adopt`: ilki, sürücünün olduğu iş parçacığında kayıtlı olmayan tutamaçı açar ve yapılandırır; döndürülen `UnboundSock` iş parçacıkları arası taşınabilir. İkincisi, hedef çekirdek iş parçacığında devralır; her tutamaç yalnızca bir kez devralınır.
- `sock_from_std_tcp` / `sock_from_std_udp`: bağlantı kurulmuş veya bağlanmış standart kütüphane tutamacını devralır; betiği yeniden açmaz.
- `buf_pool_new`: `buf_cap` adet `buf_len` baytlık tampon havuzu oluşturur.
- `sock_close`: tutamaçı kapatır; çekirdek betiği serbest bıraktıktan sonra tamamlanır.
- `sock_drop`: Senkron yıkım sözleşmesi; varsayılan olarak colü doğrudan bırakır. Üst katman yıkımı, bu işlev üzerinden çağıran iş parçacığında sıfır ayırma ile serbest bırakılır; görev kuyruğa alınmaz ve olay döngüsünün çalışıyor olması gerekmez. Arka uç, kayıt tablosunu veya hazır yuvayı derhal iade etmek için bunu geçersiz kılabilir.

`Domain` `V4` / `V6`'dir, `from_addr` adresden aileyi alır. `SockType` `Stream` / `Dgram`'dir. `SockCfg`, açma seçeneklerini açıklar: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` ve `v6_only`; varsayılan olarak tümü kapalı veya `None`, sistem karar verir.

### Ortogonal Protokol ve Dosya Sürücüsü

`TcpDriver`, `NetDriver` üzerinde bayt akışı işlemleri sağlar.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: kayıtlı olmayan tutamaçı ve karşı uç adresini döndürür; tutamaç daha sonra `sock_adopt` ile devralınır.
- `tcp_connect` / `tcp_connect_with`: ikincisi el sıkışma içinde ilk bölüm yükünü taşıyabilir; taşıyamayan arka uç bağlantı tamamlanınca gönderir.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: sonuncusu doğrudan havuzdan `ManagedBuf` geri alır, bayt sayısı döndürmez.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: sıfır kopyalama kullanılamazsa sıradan göndermeye düşer; çekirdeğe devredilen bayt sayısını döndürür, kopyalanmadığını garanti etmez.
- `tcp_shutdown`: `Shutdown` ile yarı kapatma veya tam kapatma.

`AsDriverSock<D>`, soket sarmalayıcısından sürücüyü ve tutamaçı açıklar: `driver` `&Rc<D>` döndürür, `driver_sock` `&D::Sock` döndürür.

`KtlsKey`, çekirdek TLS offload anahtar malzemesini saklar: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` ve `seq`; `key_slice` / `iv_slice` yalnızca geçerli baytları döndürür; `Debug` anahtarı gizler; çözümleme volatile yazıyla sıfırlar. `KtlsVersion` `Tls12` / `Tls13`'tür, `KtlsCipher` `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`'tür.

`AsKtlsFd`, opsiyonel offload sağlar: varsayılan `ktls_raw_fd` `None` döndürür, `install_ktls` desteklenmiyor döndürür; `&T` ve `&mut T` otomatik iletir.

`UdpDriver`, hem asenkron hem de engelleyici olmayan iki yol sağlar.

- `udp_bind` / `udp_connect` / `udp_local_addr`; bağlandıktan sonra daha ucuz bağlı datagram çağrıları kullanılabilir.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: arka uç kabul edip yok sayabilir; `gso_max_seg`, segment başına yük bayt sayısıdır; 1 kullanılamaz demektir.
- `udp_recv_from` / `udp_send_to`: tekil datagram.
- `udp_recv_batch` / `udp_send_batch`: datagram sayısını döndürür, bayt sayısı değil.
- `udp_send_gso`: `seg_size`'e göre ardışık segmentlere böler, toplam yük bayt sayısını döndürür, segment sayısı değil.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: yalnızca bir kez dener; yalnızca `WouldBlock` veya `EAGAIN` `None` döndürür.

`UdsDriver`, yol ile yerel akışı birleştirir.

- `uds_bind`: dinleme tutamacı oluşturur ve bağlar; doğrudan sürücü tarafından tutulur.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Yerel tutamaç listelerini iletilerle birlikte atomik olarak gönderir ve alır.

`WatchDriver` ve `MountWatchDriver`, sistem izlemeyi ve birim bağlama değişikliklerini aynı olay döngüsünde birleştirir.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` ve `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` ve `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` ve `TtyDriver`, platformlar arası süreç türetme ve terminal modu sözleşmeleri sağlar; bu kapsamda `ProcSignal`, `Interrupt`, `Terminate`, `Kill`, `Suspend` ve `Resume` sinyallerini içerir.

`FsDriver`, `IoDriver` üzerinde dosya ve dizin işlemleri sağlar.

- `direct_supported`: varsayılan `false`; gerçekse çağıran `OpenOpt::direct` denemeye çalışır.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: tutamaçı tüketir; kapatıldıktan sonra kullanım derleme hatasıdır.
- `file_drop`: Senkron yıkım sözleşmesi; varsayılan olarak colü doğrudan bırakır. `File` yıkımı sırasında bu işlev üzerinden çağıran iş parçacığında sıfır ayırma ile serbest bırakılır ve `file_close` ile çift yollu mekanizma oluşturur. Arka uç, betimleyiciyi ve kilit durumunu senkron olarak iade etmek için bunu geçersiz kılabilir.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt`, açma seçeneklerini açıklar: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` ve `mode`; varsayılan olarak hiçbir yetki istenmez, `mode` varsayılan `0o666`. Arka uç `direct` karşılayamazsa açma başarısız olur, sessizce önbelleğe alınmaz; `no_cache` yok sayılabilir.

`SyncMode` `Data`, `Barrier` ve `Full`'dür; sonuncusu en güçlüdür, cihaz daha zayıfsa elde edilebilen en güçlü tazeleme yapılır ve başarı raporlanır. `Advise` `DontNeed`, `Sequential` ve `Random`'dır.

`FileStat`, `size`, `is_file`, `is_dir` ve `mtime_ns` içerir; değişiklik zamanı işaretli nanosaniyedir, döneme göre öncesi olabilir. `DirEntry`, `name`, `is_file` ve `is_dir` içerir; `name_str`, ad UTF-8 değilse `None` döndürür.

`AsDriverFile<D>`, `driver` ve `driver_file`'ı açıklar. `SendFileDriver`, hem `TcpDriver` hem de `FsDriver` gerektirir; `send_file_raw`, dosya aralığını akış tutamacına gönderir, aktarılan bayt sayısını döndürür.

### Akış Özellikleri ve Zamanlama Kanca Noktaları

Akış özellikleri yalnızca sahipliği ödünç verir; döndürülen future'ler `Send` kısıtı taşımaz; `use<..>` ödünç alımları tam olarak yakalar, dolayısıyla sarmalayan tipler `.await` boyunca `&mut` elde tutabilir.

`AsyncReadRent`, kendi tamponuna sırayla okur.

- `read`: başarıda `Ok(n)`, `0..=buf_cap()` aralığındadır; tampon bu `n` bayt başlatılmış önek olarak işaretlenir; `Ok(0)`, girdi sonu veya kapasite sağlanmadığını gösterir.
- `read_vec`: öğeler arası sırayla yazar; birleştirilmiş tampona tek `read` uygulamasına denktir.
- `&mut T` otomatik iletir.

`AsyncWriteRent`, kendi tamponundan sırayla yazar.

- `write`: tek çağrıda en fazla bir gönderim; kısa sayaç normaldir; `Ok(0)`, tamponun boş veya alıcının artık kabul etmediğini gösterir.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` otomatik iletir.

`AsyncReadAtRent`, `&self` ile ofsette okur; dosya imlecini ileri götürmez; `&T` ve `&mut T` iletir.

`AsyncWriteAtRent`, `&mut self` ile ofsette yazar; çakışmayı önlemek için münhasıp; `&mut T` iletir.

`AsyncReadManaged`, salt okunur pencereyi ödünç verir; bayt bazlı kopyayı önler.

- `fill_buf`: hemen okunabilir pencereyi döndürür; boş pencere girdi sonunu gösterir; ödünç kullanım süresince akış artık hareket ettirilemez.
- `consume`: önceki pencere başından `amt` bayt emekli eder; pencere uzunluğunu aşamaz; uygulama kırpabilir veya panik yapabilir.
- `&mut T` otomatik iletir.

`LocalSpawn`, ait olduğu çekirdekte bir kutulu görev sıraya alır; görev `Send` taşımaz, `Rc` ve `RefCell` gibi tek iş parçacıklı durumları yakalayabilir; `&T` ve `Rc<T>` iletir.

`Clock`, ait olduğu çekirdekten monoton nanosaniye okur; başlangıç noktası keyfidir, yalnızca aynı saatin okumalarıyla karşılaştırılabilir; `&T` ve `Rc<T>` iletir.

`ReclaimHook`, döngünün düşük frekanslı boşta kurtarmasını abonelik alır; `on_reclaim` `now_ns` alır ve kanca ne kadar durumun serbest bırakılacağını belirler; yöntem `&self` alır, doğrudan `Rc<dyn ReclaimHook>` ile kaydedilebilir; `&T` ve `Rc<T>` iletir.

### Hata ve Sonuç

`BufResult<T, B>`, `(io::Result<T>, B)`'dir; başarısızlıkta bile tampon birlikte geri verilir; doğrudan `let (res, buf)` olarak çözülebilir.

`TraitError`, `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` ve `InvalidArg`'ı kapsar; `io::Error`'ya dönüştürülebilir: `Io` olduğu gibi geçirilir, diğer varyantlar sırasıyla `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` ve `InvalidInput`'a eşlenir.

`assert_size!`, derleme zamanında bayt boyutunu sabitler: `assert_size!(T, 64)` tam olarak 64'e eşittir; `assert_size!(T <= 24)` yalnızca 24'ü aşmayı yasaklar.

`assert_align!`, derleme zamanında hizalamayı sabitler: `assert_align!(T, 64)` hizalamanın tam olarak 64 bayt olmasını gerektirir.
