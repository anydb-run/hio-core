# hio_queue

hio çalışma zamanının kilit-siz kuyruk ve süreçler arası paylaşımlı bellek bileşenleridir. Sınırlı halkalar, kapasitesi 1 olan el ele verme, sınırsız parçalı kuyruklar ile paylaşımlı bellek eşlemeleri üzerindeki halka ve sayfalama slab'ları sunar. Uyanma tarafında üç durumlu bayraklar, topoloji duyarlı geri çekilme, süreç içi adres bekleme ve süreçler arası futex ile wait-on-address sürücüleri sağlar.

Kuyrukların kendisi yalnızca atomik işlemler kullanır; durma ve uyanma platformun sistem çağrıları üzerinden yapılır, adres bekleme ilkesi bulunmayan sistemlerde süreç içi koşul değişkeni kovası tablosuna düşülür. Süreç içi halkalar, tek yuvalı ve parçalı kuyrukların tümü `RawQueue` arayüzünde birleştirilir; seçici ve bekleme mantığı belirli kuyruk türlerini ayırt etmek zorunda değildir.

## Performans değerlendirmesi

${ ./bench.md }

## Temel özellikler

- Önbellek satırı yalıtımı: `CachePad`, hedef mimarinin önbellek satırına göre hizalanır (x86_64, aarch64, arm64ec, powerpc64 için 128 bayt), üretici ve tüketici imleçleri farklı satırlara yerleştirilerek sahte paylaşım önlenir.
- Sınırlı halka: `SpscRing`, `MpscRing` ve `MpmcRing`'in yuva dizileri mantıksal kapasiteye göre düzenlenir, bilet numaraları her turda kullanılmayan kuyruk konumlarını atlar, üretici hızlı yolda tüketici imlecini okumaz. `SpscRing` ve `LazySpscRing` toplu ekleme ve çıkarma destekler, `MpscRing` toplu çıkarma destekler; `LazySpscRing` ilk yazma işleminden önce yuva belleği ayırmaz.
- Tek yuvalı el ele verme: `OneSpsc` tek yuva ve atomik durum sözcüğü kullanır, `OneMpsc` ve `OneMpmc` çift yuva ve bilet numarası kullanır; mantıksal kapasite 1 olarak sabittir, depolama satır içidir ve yığın belleği ayrılmaz.
- Parçalı kuyruk: `SpscSeg`, `MpscSeg` ve `MpmcSeg`'in kapasitesi sınırsızdır, mesajlar bloklar halinde düzenlenir, okunan bloklar yedek havuzuna girer, kararlı durumda bellek dağıtıcısı tekrar tekrar çağrılmaz.

  Blok içindeki her yuvanın `WRITE`, `READ` ve `DESTROY` durumları bulunur; tüm bloğun geri alınması son okuyucu tarafından yapılır.

  Üreticiler bilet numarasını CAS ile kapar; bir blok içindeki son kullanılabilir yuvayı kapan üretici, değeri yazmadan önce sonraki bloğu kurar, böylece tüketici sonraki bloğu ararken geri alınmış blokları atlamaz.

  `MpscSeg` tüketicileri yalnızca yayınlanmış yuvaları okur; `MpmcSeg` tüketicileri önce bilet numarasını kapar, ardından ilgili üreticinin değeri yazmasını bekler.

  Sınırsız MPMC için ayrıca üretici iş parçacıklarına göre yola ayrılmış `MpmcShardSeg` bulunur: her yol bağımsız bir parçalı kuyruktur ve kendi geri alma protokolünü taşır, üreticiler ve tüketiciler artık aynı bilet numarası satırı için yarışmaz, tüketiciler `used` bitmap'ine göre yalnızca kullanılan yolları tarar.

  Yollar isteğe göre kurulur, her yol yalnızca az sayıda yedek blok önbelleğe alır; kullanılmayan yollara mesaj bloğu ayrılmaz.
- Uyanma bayrağı: `AwakeFlag`, `IDLE`, `NOTIFIED` ve `AWAKE` olmak üzere üç durumu yönetir; `mark_notified`, hedefin zaten uyanık olduğu durumda doğrudan döner, başkasının uyanma işleminin hâlâ yolda olduğunu fark ettiğinde önce kapma işleminin sonuçlanmasını bekler, geri çekilme durumunda ise yeniden kapar ve sistem çağrısını başlatır, `reset_to_idle` uykuya geçişle rekabet eden uyanmayı döndürerek uyanma kaybını önler.
- Birleşik uyku kapısı: `SleepGate`, kapı durumunu, önbellek satırı dolgusunu ve `light_barrier` / `heavy_barrier` çiftlerini tek bir yerde toplar; seçici, çalışma zamanı çekirdeği ve UI döngüsü tarafından ortak kullanılır. Durumlar `IDLE`, `ARMED`, `PENDING` ve `SIGNALED`'dir: kapma işleminden sonra önce `PENDING` durumunda beklenir, uyanma başarılı olursa `SIGNALED`'e geçirilir, başarısız olursa `ARMED`'e geri dönülür, bu nedenle yolda olan bir kapma işlemini gören taraf teslim edilmemiş bir uyanmayı bildirilmiş saymak yerine onun sonuçlanmasını bekler. `AwakeFlag`, uyanma başarısız olduğunda `NOTIFIED` bitini geri çeker, böylece yeniden denemeler bir önceki kendi işaretiyle engellenmez.
- Tek seferlik el ele verme: `oneshot`, tek bir `fetch_or` işlemiyle hem değeri yayınlar hem de uyanma tetikler; alıcı taraf tek bir okuma ile değeri alır. Asenkron uyanıcılar satır içi saklanır, tekrarlanan sorgulamalarda yeniden klonlanmaz; asenkron sorgulama, blokalamayan alma, alıcı tarafında iptal ve drop tabanlı kapatmayı destekler.
- Geri çekilme ve durma: `Backoff` ve `BackoffCfg`, spin ve devretme olmak üzere iki aşamalı bütçeyle ilerler, varsayılan değerler mimariye ve kullanılabilir CPU sayısına göre seçilir, `set_cfg` ile genel yapılandırma değiştirilebilir. `park` modülü süreç içi `wait`, `wait_timeout`, `wake_one`, `wake_all` ve eşleşen asimetrik bariyerlere sahip `Doorbell` sağlar.
- Ham kuyruk arayüzü: `RawQueue`, ekleme, çıkarma, uzunluk ve kapasite sorgulamalarını birleştirir; `RawSelectQueue`, token almak için `try_select` ve elemanları taşımak için `read_token` kullanır, MPMC uygulaması seçim aşamasında yuvayı işgal eder.
- Paylaşımlı bellek başlığının düzen parmak izi yerel FNV-1a ile hesaplanır, paylaşımlı halka ve slab'lar hash kütüphanesi kullanmaz; `ihash` yalnızca Windows adlandırılmış semafor bekleme tablosu önbelleği için kullanılır.
- Süreçler arası bekleme: `OsSharedPark`, [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) içindeki `SharedPark`'ı uygular, macOS `os_sync_wait_on_address` kullanırken, Linux `FUTEX_WAIT_BITSET` ve monoton saat bitiş süresi kullanır. `ShmParkTable` ve `ShmParkCtx`, bekleme sayım tablolarını paylaşımlı eşlemeye yerleştirir ve eşleme taban adresine göre ofsetleri hesaplar.
- Paylaşımlı bellek halkası ve slab'ları: `ShmSpscRing` ve `ShmMpscRing`, dahili işaretçileri eşleme taban adresine göre bayt ofseti olarak ifade eder, farklı süreçlerin farklı sanal adreslerine eklenebilir; `ShmPagedSlab`, sabit sayfalar, bitmap'ler ve nesil seqlock'ları ile anlık görüntü okuma sağlar.

## Özellik kontrolü

- `default`: `std` ve `shm`'yi birlikte etkinleştirir.
- `std`: `hio_trait/std`, `thiserror?/std`, `libc` ve (yalnızca Windows hedefi için) `ihash`'i de etkinleştirir. Süreç içi adres bekleme ve zil (`park`, `Doorbell`, `OsSharedPark`), `oneshot` tek seferlik el ele verme, `ShmError`'dan `std::io::Error`'a dönüştürme ve CPU sayısına göre geri çekilme yapılandırması algılama gibi yeni özellikler ekler; Windows'taki adlandırılmış semafor bekleme tablosu `ihash` kullanır.
- `shm`: `thiserror` bağımlılığı eklendi. `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` ile `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX` tanımlandı.
- `spin-stats`: `std` birlikte etkinleştirilir. İş parçacığına özel geri çekilme ve inflight okuma sayaçları (`spin_stat::Stats`, `take` ve `record_*`) eklendi; ölçüm araçlarının bekleme nedenlerini iş parçacığı düzeyinde belirlemesini sağlar. Seçici sayaçları `hio_chan::spin_stat` içinde yer alır. Varsayılan olarak kapalıdır; etkinleştirildiğinde her geri çekilme adımında birkaç ek komut yürütülür.

`std` devre dışı bırakıldığında (`--no-default-features`), tüm paket `#![no_std]` + `alloc` ile derlenir: işlem içi halkalar, tek yuvalı kuyruklar, bölümlü kuyruklar, `Backoff`, `AwakeFlag` ile `ShmParkTable`/`ShmParkCtx` kullanılabilirliğini korur. Geri çekilmenin devretme aşaması `core::hint::spin_loop()` olarak basitleştirilir ve bariyerler saf donanım `fence` kullanır. `park`, `Doorbell`, `OsSharedPark` ile `std::io::Error` dönüşümleri kaldırılır. `shm` de devre dışı bırakıldığında paylaşılan bellek halkaları, paylaşılan bellek slab'ları, `ShmError` ve `thiserror` bağımlılığı da kaldırılır; bu durumda bağımlılık ağacında `std`, `libc` ve `windows-sys` bulunmaz.

## Dosya düzeni

Sadece dışarıdan yol üzerinden referans verilen uygulamalar (`backoff`, `barrier`, `park`, `spin_stat`) `pub mod` yapısını korur; diğer tüm modüller özneldir ve dışa aktarılan öğeler crate kökünden düz bir şekilde dışa aktarılır.

- `src/lib.rs`: Modül bildirimleri, özellik kontrollü kapılar ve dışa aktarımlar.
- `src/raw.rs`: `RawQueue` ve `RawSelectQueue` trait'leri.
- `src/pad.rs`: Önbellek satırı hizalaması için `CachePad` sarmalayıcısı.
- `src/lap.rs`: Sınırlı halka için bilet numarası işlemleri ve yuva eşlemesi.
- `src/heap.rs`: glibc altında yığın geri kazanımını partileştirerek her serbest bırakma işleminin bir `malloc_trim` tetiklemesini önler.
- `src/shm_util.rs`: Paylaşılan alanın hizalanması, düzen hesaplaması ve sınır doğrulaması için yardımcı fonksiyonlar.
- `src/spsc_ring.rs`: Sınırlı SPSC halkası ve tembel tahsis varyantları.
- `src/mpsc_ring.rs`: Sınırlı MPSC halkası.
- `src/mpmc_ring.rs`: Sınırlı MPMC halkası.
- `src/turn_ring.rs`: `MpscRing` ve `MpmcRing` tarafından ortak kullanılan bilet numarası halkası; dahili bir türdür ve dışa aktarılmaz.
- `src/seg_spare.rs`: Bölümlü kuyruklar için yedek blok havuzu `SparePool` ve blok protokolü `SpareBlock`; dahili türlerdir.
- `src/one.rs`: Kapasitesi 1 olan SPSC, MPSC ve MPMC kuyrukları.
- `src/seg_spsc.rs`: Sınırsız SPSC bölümlü kuyruğu.
- `src/seg_mpsc.rs`: Sınırsız MPSC bölümlü kuyruğu; tek bilet numarası zinciri, üreticiler arası global FIFO.
- `src/seg_shard.rs`: MPSC ve MPMC ayrık kuyrukları tarafından ortak kullanılan şerit mekanizması: iş parçacığı şerit önbelleği, tembel tablo kurulumu, ilk kurulum rekabeti, yedek blok geri kazanımı, bit haritası taraması ve imha (`std` özelliği).
- `src/seg_mpsc_shard.rs`: Sınırsız MPSC'nin üretici iş parçacığına göre şeritlere ayrılan varyantı; her şerit için ayrı bir `MpscSeg`, aynı iş parçacığı içinde FIFO, iş parçacıkları arası sırasız (`std` özelliği).
- `src/seg_mpmc.rs`: Sınırsız MPMC bölümlü kuyruğu; tek bilet numarası zinciri, üreticiler arası global FIFO.
- `src/seg_mpmc_shard.rs`: Sınırsız MPMC'nin üretici iş parçacığına göre şeritlere ayrılan varyantı; her şerit için ayrı bir `MpmcSeg`, tüketiciler tüm şeritleri tarar; aynı iş parçacığı içinde FIFO, iş parçacıkları arası sırasız (`std` özelliği).
- `src/awake.rs`: Üç durumlu uyandırma bayrağı.
- `src/sleep_gate.rs`: Bekleme kapısı `SleepGate`; yolda olan devralma durumu `PENDING` de dahildir.
- `src/oneshot.rs`: Tek seferlik tek değer aktarımı `OneshotTx`, `OneshotRx` ve `oneshot` (`std` özelliği).
- `src/backoff.rs`: Döngüsel bekleme ve devretme yoluyla geri çekilme.
- `src/park.rs`: İşlem içi adres bekleme, uyandırma ve zil çalma (`std` özelliği).
- `src/barrier.rs`: Uyandırma sınırlarında kullanılan bellek bariyerleri; dört gruba ayrılır.
  - Asimetrik eşleştirmeler: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Linux'ta expedited `membarrier` kaydedildiğinde sıcak yol sıfır donanım bariyeri kullanır; Windows'ta `compiler_fence` ile soğuk yol `FlushProcessWriteBuffers` kullanılır. `light_barrier_free`, yerel hafif yarı bariyerin donanım bariyeri gerektirip gerektirmediğini bildirerek çağırıcının iki protokol arasında seçim yapmasını sağlar.
  - Simetrik SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - RMW sonrası tarama yardımcıları: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Durma bariyeri: `park_fence`.
- `src/park_shared.rs`: İşlemler arası `SharedPark` sürücüsü (`std` özelliği) ve `std` olmadan kullanılabilen paylaşılan bekleme tablosu.
- `src/shm_ring.rs`: Paylaşılan bellek SPSC ve MPSC halkaları (`shm` özelliği).
- `src/shm_slab.rs`: Paylaşılan bellek bölümlü slab (`shm` özelliği).
- `src/spin_stat.rs`: İş parçacığına özel geri çekilme ve inflight okuma sayaçları (`spin-stats` özelliği).
- `src/error.rs`: `ShmError` (`shm` özelliği).

## Kullanım ve arayüzler

İşlem içi halka, tek yuvalı ve parçalı kuyrukların tümü `hio_queue::RawQueue` arayüzünü uygular. Ekleme ve çıkarma uç noktası yöntemleri `unsafe`'dır: çağıran taraf, her kuyruk için yalnızca izin verilen sayıda üretici ve tüketici olacağını garanti etmelidir; SPSC'de bir üretici bir tüketici, MPSC'de çoklu üretici tek tüketici, MPMC'de serbest. `len`, `cap`, `is_empty` ve `is_full` yalnızca okunabilir imleçlerdir ve güvenle paylaşılabilir. `MultiProducer` ve `MultiConsumer`, kuyruğun çoklu üretici veya tüketiciye izin verdiğini işaretler; üst katman kanalları bu bilgiye dayanarak uç nokta tutamacının klonlanmasını sınırlar. `LazySpscRing` yalnızca `RawQueue`'yu uygular; diğer sınırlı halkalar, tek yuvalı kuyruklar ve parçalı kuyruklar ayrıca `RawSelectQueue`'yu da uygular, böylece seçici iki aşamalı veri alımı yapabilir.

### Sınırlı halka

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// GÜVENLİK: Bu örnekte tek üretici ve tek tüketici olarak çalışılmaktadır.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Çalıştırılabilir tam sürüm `examples/queue_basic.rs` dosyasında bulunur (tek yuvalı aktarım ve parçalı kuyrukları da gösterir).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` ve `MpmcRing::new(cap)` yöntemleri mantıksal kapasitesi `cap` olan kuyruklar oluşturur.

`SpscRing` ve `LazySpscRing` `unsafe push_batch` ile `unsafe pop_batch` yöntemlerini sunar; `MpscRing` ise `unsafe pop_batch` yöntemini sunar (çağıran taraf tek tüketici olmalıdır). SPSC'deki `unsafe pop_batch_mapped`, eşleme kapatması panic tetiklediğinde bile tüketici imlecini ilerletir; alınmış yuvalar tekrar okunmaz. Eşleme kapatması aynı halkaya geri çağrı yapamaz. `LazySpscRing`, ilk yazma işleminden önce yuva dizisini tahsis etmez; `is_allocated` bu durumu bildirir.

`MpscRing` ve `MpmcRing`, yuvaları bilet numarasına göre konumlandırmak için ortak dahili bilet halkası `TurnRing`'i kullanır. Elemanlar `Release` yuva damgasıyla yayınlanır ve asimetrik bariyerler kullanılır (üretici tarafında hafif bariyer, bekleme tarafında ağır bariyer); bu yapı, seçicinin boş kuyruk tespitine eşlenir. `MpscRing`'in tüketici tarafı yalnızca kendi önbellek kelimesini yazar, CAS kullanmaz.

### Tek yuvalı aktarım ve parçalı kuyruklar

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// GÜVENLİK: Bu örnekte tek üretici ve tek tüketici olarak çalışılmaktadır.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` ve `OneMpmc::new()` yöntemleri kapasite parametresi almaz; mantıksal kapasite sabit olarak 1'dir ve durum ile yuvalar yapı içinde iç içe saklanır.

`SpscSeg::new()`, `MpscSeg::new()` ve `MpmcSeg::new()` yöntemleri sınırsız kuyruklar oluşturur. `push` başarısızlık döndürmez ancak `unsafe`'dır; çağıran tarafın tek üretici olması gerekir. `try_pop` da tek tüketici olma gerekliliğini taşır. `trim_spare`, yedek havuzdaki blokları serbest bırakır ve serbest bırakılan blok sayısını döndürür.

### Uyandırma, geri çekilme ve bekleme

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Gönderici: Hedef zaten uyanıksa true döndürür, sistem çağrısına gerek yoktur; yoldaki uyandırma henüz tamamlanmadıysa sistem çağrısını kendisi başlatır
let already_awake = flag.mark_notified();
// Hedef döngüsü: IDLE durumunu yayınlar ve rekabet eden bir uyandırma olup olmadığını döndürür
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Çalıştırılabilir tam sürüm `examples/wake_backoff.rs` dosyasında bulunur.

`AwakeFlag`'in `new` yöntemi `AWAKE` durumu döndürür; `set_awake` bekleyen bildirimleri temizler, `reset_to_idle` ise uykuya geçmeden önce `IDLE` durumunu yayınlar. `mark_notified` uyandırmayı kaydeder ve bu sefer sistem çağrısı gerekip gerekmediğini bildirir: hedef uyanıksa true döndürür; yalnızca `NOTIFIED` biti varsa başka bir göndericinin çağrısının hâlâ yolda olduğu anlaşılır, önce sınırlı bir spin döngüsüyle devretme yapılarak tamamlanması beklenir. Hedef `AWAKE` durumuna geçerse bildirim ulaştığı kabul edilir; talep geri çekilirse talep yeniden yapılır ve false döndürülür, ardından çağıran taraf sistem çağrısını başlatır.

`BackoffCfg::new(spin_limit, yield_limit)` bütçeyi belirler; `Backoff::new` mevcut küresel yapılandırmayı kullanır, `with_cfg` açık yapılandırmayı kullanır, `with_profile` `HardwareProfile`'den türetilen spin ve devretme derinliklerini alır, `for_selector_wait` ise seçicinin bloklayarak bekleme durumu için kullanılır. `spin`, `snooze` ve `yield_now` diziyi ilerletir, `is_done` bütçenin tükendiğini bildirir, `reset` işlemi yeniden başlatır. `set_cfg` işlem düzeyindeki yapılandırmayı değiştirir, `active_cfg` geçerli yapılandırmayı döndürür.

`hio_queue::park` modülündeki `wait`, `wait_timeout`, `wake_one` ve `wake_all` yöntemleri `AtomicU32` üzerinde işlem yapar. `Doorbell` ise `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` ve `park_until` yöntemlerini sunar.

### Ham kuyruk arayüzü

`RawQueue`, `Item` ve `IS_BOUNDED` tanımlar ve aşağıdaki yöntemleri sunar:

- `unsafe try_push_ptr`: Bir elemanı işaretçiden taşır; başarılı olursa mülkiyet kuyruğa geçer.
- `unsafe try_push` ve `unsafe try_push_one`: Elemanı değer olarak ekler; başarısız olursa orijinal değeri döndürür. Çağıran tarafın kuyruk tarafından izin verilen bir üretici olması gerekir. `try_push_one` yalnızca bir kez kontrol yapar: halka doluysa hemen başarısız olur, bloklayan göndericinin dolu halka tolerans spin döngüsünü çalıştırmaz; bu, asenkron gönderim ve `try_send`'in yeniden deneme bütçesini kendisinin yönetmesi içindir.
- `unsafe try_pop` ve `unsafe try_pop_final`: Elemanı çıkarır; çağıran tarafın kuyruk tarafından izin verilen bir tüketici olması gerekir. İkinci yöntem, bekleme ve seçme yollarının yeniden kontrolü için kullanılır.
- `len`, `cap`, `is_empty` ve `is_full`: Uzunluğu ve kapasiteyi sorgular; sınırsız kuyruklarda `cap` değeri `None` döndürür.

`RawSelectQueue`, `Token` ve `CLAIM_ON_SELECT` ekler ve aşağıdaki yöntemleri sunar:

- `unsafe try_select`: Bir sonraki okunabilir elemanı seçmeye çalışır ve bir token döndürür; `CLAIM_ON_SELECT` true ise yuva aynı zamanda rezerve edilir.
- `unsafe read_token`: Tokene göre elemanı kuyruktan çıkarır.
- `unsafe drop_token`: Okunmamış slot token'larını atar; `CLAIM_ON_SELECT` true olduğunda çağrılması gerekir.

`MpmcRing`, `OneMpmc`, `MpmcSeg` ve `MpmcShardSeg` için `CLAIM_ON_SELECT` true; diğer uygulamalar için false'tur.

`CachePad<T>`, değerleri önbellek satırı hizalamasına göre düzenler; `CachePad::new` ile oluşturulur, açık alanlar iç değeri doğrudan taşır.

### İşlemler arası bekleme

`OsSharedPark`, `hio_trait::SharedPark` arayüzünün `wait_u32`, `wake_one` ve `wake_all` yöntemlerini uygular. macOS, `os_sync_wait_on_address` sembolünü `dlsym` ile çözer; Linux, `FUTEX_WAIT_BITSET` ve monoton saat bitiş süresini kullanır; Miri işlem içi tabloyu kullanır; diğer sistemler `Unsupported` döndürür. İşlem içi tablo adrese göre hash'lenerek yuvalara ayrılır; `wake_one` tüm yuvayı uyandırır, yuvadaki diğer bekleyenler kendi değerlerini yeniden kontrol ettikten sonra tekrar beklemeye geçer; çakışan adreslerde uyarılma kaybolmaz.

`ShmParkTable<BUCKET>`, paylaşılan alanın başında yer alan bir bekleme sayım tablosudur; `magic`, `region_hash` ve `wait_cnt_li` alanlarını içerir, `init_in_place(region_hash)` ile başlatılır. Her yuvadaki kelimenin üst 16 biti döngüsel epoch'u, alt 16 biti mevcut epoch'taki bekleme sayısını taşır. Windows'ta işlemler arası bekleme, `epoch & 15` değerine göre 16 adlandırılmış semafor arasında döngüsel olarak sıralanır; aynı yuvadaki farklı adresler birbirinin uyarılmasını ele geçiremez.

`ShmParkCtx::new(table, base_addr)`, bekleme tablosunu mevcut işlemin eşleme temel adresine bağlar; `rel_offset`, atomik adresi eşleme içi ofsete dönüştürür. Windows altında bu bağlam, işlemler arası bekleme için açılmış adlandırılmış semafor tutamaklarını barındırır ve bağlam yok edildiğinde hepsi `CloseHandle` ile kapatılır; işlem düzeyinde kalıcı önbellek artık bulunmaz.

### Paylaşılan bellek halkası ve sayfalama yapısı

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

Çalışır durumdaki tam sürüm `examples/shm_ring.rs` dosyasında bulunur.

`ShmSpscRing` ve `ShmMpscRing` için paylaşılan alanın temel adresi en az 128 bayt hizalanmalıdır; `ShmRingHdr`, `ShmProducerLine` ve `ShmConsumerLine` sırasıyla 0, 128 ve 256 ofsetlerinde yer alır. Her iki halkanın eleman türü `Copy` gerektirir; `ShmPagedSlab` ise `ShmPlain` gerektirir, yani padding'siz, pointer içermeyen ve herhangi bir bit deseninin geçerli olduğu `Copy` türü; skalerler ve diziler için uygulanmıştır. `usize` ve `isize`, her iki tarafın aynı kelime genişliğini kullanması durumunda kullanılabilir; mimariler arası paylaşım yapıldığında sabit genişlikli türler kullanılmalıdır.

`#[repr(C)]` ile tanımlanan özel yapılar, alanları padding içermiyorsa kendi başlarına uygulanabilir:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// GÜVENLİK: Alanlar sıkışık sıralanmıştır, padding yoktur; tüm tamsayı bit desenleri geçerlidir.
unsafe impl ShmPlain for Row {}
```

Oluşturma ve ekleme:

- `required_byte_len(cap)` kesin bayt sayısını döndürür.
- `init_in_slice`, yazılabilir bir dilim içinde başlatma yapar.
- `unsafe init_raw`, ham eşleme işaretçisi üzerinde başlatma yapar.
- `unsafe attach_raw` ve `unsafe attach_shm`, zaten başlatılmış bir eşleme üzerinde ekleme yapar; `attach_shm`, `hio_trait::ShmRegion` alır.

`ShmSpscRing`, `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` ve `cap` yöntemlerini sunar. `ShmMpscRing` ise `try_push`, `try_pop`, `len`, `is_empty` ve `cap` yöntemlerini sunar.

SPSC halkası üretici ve tüketici durumlarını birbirinden ayırır; her çalışma işlemi PID'si için ayrı bir halka kullanılmaya uygundur. MPSC halkası üreticilerin birbirine güvendiğini varsayar: bir üretici `tail`'i devraldıktan sonra `slot.turn`'u yayınlamadan önce çökerse, tüketici bu tamamlanmamış slot'ta takılı kalır.

`ShmPagedSlab<T: ShmPlain>`, önceden eşlenmiş sabit bir alanda slot tahsis eder ve `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` ve `for_each_live` yöntemlerini sunar.

`update` içindeki kapalı ifade panic yaparsa, slot güncelleme öncesi `TAG_LIVE` durumuna geri döner; yük değiştirilmemiş olur ve eski tutamak geçerliliğini korur. Tahsis edilmiş slot, gecikmiş bir `free` tarafından yanlışlıkla temizlenen bitmap bitini onarır.

Yazma tarafı `alloc` veya `update` sırasında çökerse, ilgili slot kalıcı olarak yazma durumunda kalır: `free`, `update` ve `try_read_snapshot` bu slot üzerinde başarısız olur ve slot bir daha tahsis edilmez. Halka tarafındaki çökme sınırları `src/shm_ring.rs` dosyasındaki modül belgesinde açıklanmıştır; slab tarafındaki sınır ise bu maddedir.

Slot durumları `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` ve `TAG_RETIRED` ile işaretlenir; nesil sayısı `SHM_GEN_MAX` değerine ulaştığında slot kalıcı olarak emekli edilir. `ShmHandle`, sayfa numarası, slot numarası ve nesil sayısını paketler; `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` ve `from_u64` yöntemlerini sunar.

`ShmError`, `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` ve `SlabFull` durumlarını içerir. `ShmSlabHdr`, dışa ihraç edilen slab başlık yapısıdır; slot yapıları dışa ihraç edilmez.

## Performans değerlendirmesi detayları

${ ./bench/detail.md }
