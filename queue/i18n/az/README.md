# hio_queue

hio işçəlik zamanında işləyən kilidsiz növbə və proseslərarası paylaşılan yaddaş komponentləri. O, məhdud dairəvi növbə, tutumu 1 olan bir dəfəlik ötürmə, məhdud olmayan seqmentli növbə, eləcə də paylaşılan yaddaş xəritələməsində dairəvi növbə və səhifələnmiş slab strukturları təqdim edir. Oyanma tərəfi üç vəziyyətli bayraqlar, topologiya-həssas geri çəkilmə (backoff), prosesdaxili ünvan gözləməsi, həmçinin proseslərarası futex və wait-on-address sürücülərini təmin edir.

Növbələrin özü yalnız atomik əməliyyatlardan istifadə edir; dayanma və oyanma platforma sistem çağırışları vasitəsilə həyata keçirilir, ünvan gözləmə primitivləri olmayan sistemlərdə isə prosesdaxili şərait dəyişənləri qutuları cədvəlinə geri qayıdılır. Prosesdaxili dairəvi, bir yuvalı və seqmentli növbələr vahid şəkildə `RawQueue` interfeysinə əsaslanır, seçici və gözləmə məntiqi konkret növbə növünü fərqləndirməli deyil.

## Effektivlik qiymətləndirməsi

${ ./bench.md }

## Əsas xüsusiyyətlər

- Keş xətti təcridi: `CachePad` hədəf arxitekturanın keş xətti ilə uyğunlaşdırılır (x86_64, aarch64, arm64ec, powerpc64 üçün 128 bayt), istehsalçı və istehlakçı imlecləri fərqli xətlərdə yerləşdirilir, saxta paylaşmanın qarşısı alınır.
- Məhdud halqalar: `SpscRing`, `MpscRing`, `MpmcRing` slot düzülüşü məntiqi həcmə görə düzülür, bilətk hər dairədə istifadə olunmayan kənar mövqeləri atlayır, istehsalçı sürətli yolda istehlakçı imlecini oxumur. `SpscRing` və `LazySpscRing` toplu basma və çıxarma dəstəkləyir, `MpscRing` toplu çıxarma dəstəkləyir; `LazySpscRing` ilk yazmadan əvvəl slot yaddaşı qeydə almır.
- Tək slot təhvili: `OneSpsc` tək slot və atomik vəziyyət sözü istifadə edir, `OneMpsc`, `OneMpmc` çift slot və bilətk istifadə edir; məntiqi həcm sabit olaraq 1-dir, saxlama inline edilir, yığın yaddaşı qeydə alınmır.
- Seqmentli növbələr: `SpscSeg`, `MpscSeg` və `MpmcSeg` növbələrinin tutumu məhdud deyil; mesajlar bloklar şəklində təşkil olunur, oxunmuş bloklar ehtiyat bazasına keçir və sabit vəziyyətdə ayırıcı təkrar-təkrar çağırılmır.

  Her bir blok daxilindəki yuvanın `WRITE`, `READ` və `DESTROY` vəziyyətləri var; bloku son oxuyan (reader) geri alır.

  İstehsalçılar CAS vasitəsilə bilet nömrəsini əldə edirlər; blok daxilindəki son sərbəst yuvanı əldə edən istehsalçı dəyəri yazmazdan əvvəl növbəti bloku quraşdırır, buna görə də istehlakçı növbəti bloku axtararkən artıq geri alınmış bloku keçib getmir.

  `MpscSeg` istehlakçıları yalnız yayımlanmış yuvaları oxuyur; `MpmcSeg` istehlakçıları əvvəlcə bilet nömrəsini əldə edir, sonra müvafiq istehsalçının dəyəri yazmasını gözləyir.

  Məhdud olmayan MPMC üçün ayrıca istehsalçı axınları üzrə bölünmüş `MpmcShardSeg` mövcuddur: hər bir zolaq müstəqil seqmentli növbədir və öz geri alma protokolunun bütün dəstinə malikdir; istehsalçılar və istehlakçılar artıq eyni bilet nömrəsi xətti üçün rəqabət aparmır, istehlakçılar isə `used` bit kartına əsasən yalnız istifadə olunan zolaqları skan edir.

  Zolaqlar tələb üzrə quraşdırılır və hər birində yalnız az sayda ehtiyat blok keşlənir; istifadə olunmayan zolaqlara mesaj blokları ayrılmır.
- Oyadma bayrağı: `AwakeFlag` `IDLE`, `NOTIFIED`, `AWAKE` üç vəziyyəti saxlayır; `mark_notified` məqsəd artıq oyananda birbaşa qaytarır, başqasının oyatması hələ yolda olanda əvvəl tələbin qapanmasını gözləyir, geri çəkildikdə təkrar tələb edir və sistəm çağırşını başlatır, `reset_to_idle` uyku ilə yarışan oyatmanı qaytarır, oyatmanın itirilməsinin qarşısını alır.
- Birləşdirilmiş uyku qapısı: `SleepGate` qapı vəziyyətini, keş xətti doldurulmasını və `light_barrier` / `heavy_barrier` cütünü bir yerdə saxlayır, seçici, çatışma vaxtı nüvəsi və UI dövrü üçün ortaq istifadəyə təqdim edir. Vəziyyətlər `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: tələbdən sonra əvvəlcə `PENDING`-də dayanır, oyatma uğurlu olduqda `SIGNALED`-ə qoyulur, uğursuz olduqda `ARMED`-ə geri dönür, buna görə yolda tələb görən tərəf onun qapanmasını gözləyir, çatdırılmamış oyatmanı bildirmiş kimi qəbul etmir. `AwakeFlag` oyatma uğursuz olduqda `NOTIFIED` bitini geri çəkir, yenidən cəhd əvvəlki işarə ilə bloklanmır.
- Bir dəfəlik ötürmə: `oneshot` bir `fetch_or` əməliyyatı ilə dəyəri yayımlayıb oyanma baş verir, qəbul edici onu yalnız bir dəfə oxuyaraq götürə bilər; asinkron waker-lar yerində (inline) saxlanılır, təkrar sorğuda təkrar klonlaşdırılmır və asinkron sorğu, qeyri-bloklayan qəbul, qəbul edicinin ləğvi, eləcə də drop əsaslı bağlanmanı dəstəkləyir.
- Geri çəkilmə və dayandırma: `Backoff` və `BackoffCfg` fırlanma və buraxma iki səviyyəli büdcə ilə irəliləyir, dəfəlik qiymətlər arxitektura və mövcud CPU sayına görə seçilir, `set_cfg` qlobal konfiqurasiyanı əvəz edə bilər. `park` modulu proses daxilində `wait`, `wait_timeout`, `wake_one`, `wake_all`, eləcə də asimmetrik barrier cütü ilə `Doorbell` təqdim edir.
- Xam növbə interfeysi: `RawQueue` basma, çıxarma, uzunluq və həcm sorğularını birləşdirir; `RawSelectQueue` `try_select` ilə token alır, `read_token` ilə elementi köçürür, MPMC həyata keçirməsi select mərhələsində slotu tutur.
- Ortaq yaddaş başlığının düzen parmak izi lokal FNV-1a ilə hesablanır, ortaq halqa və slab hash kitabxanası istifadə etmir; `ihash` yalnız Windows adlanmış semaphore gözləmə cədvəli keşi üçün istifadə olunur.
- Proseslərarası gözləmə: `OsSharedPark` [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) interfeysindəki `SharedPark`ı həyata keçirir; macOS-da `os_sync_wait_on_address`, Linux-da isə `FUTEX_WAIT_BITSET` və monoton saatın bitiş müddəti istifadə olunur. `ShmParkTable` və `ShmParkCtx` gözləmə sayı cədvəlını paylaşılan xəritəməyə yerləşdirir və ofsetləri xəritələmə əsas ünvanına görə hesablayır.
- Ortaq yaddaş halqası və slab: `ShmSpscRing`, `ShmMpscRing` daxili imaləri xəritə əsas ünvanına görə bayt ofseti kimi təsvir edir, fərqli proseslərdə fərqli virtual ünvanlarda əlavə edilə bilər; `ShmPagedSlab` sabit səhifə, bitmap və nəsil seqlock ilə şəkli oxuma təmin edir.

## Xüsusiyyət qapıları

- `default`: həm `std`, həm də `shm` xüsusiyyətlərini eyni anda aktivləşdirir.
- `std`: `hio_trait/std`, `thiserror?/std`, `libc` və yalnız Windows hədəfləri üçün `ihash` xüsusiyyətlərini də aktivləşdirir. Prosesdaxili ünvan gözləməsi və qapı zəngi (`park`, `Doorbell`, `OsSharedPark`), `oneshot` bir dəfəlik ötürmə, `ShmError`-un `std::io::Error`-a çevrilməsi, eləcə də CPU sayına görə geri çəkilmə konfiqurasiyasının aşkarlanması əlavə olunur; Windows-da adlandırılmış semafor gözləmə cədvəli `ihash`-dən istifadə edir.
- `shm`: `thiserror` əlavə olunur. `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` və `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX` əlavə edilir.
- `spin-stats`: `std` xüsusiyyətini də aktivləşdirir. Axın-daxili geri çəkilmə və icra olunan oxuma sayğacaları (`spin_stat::Stats`, `take` və `record_*`) əlavə olunur ki, ölçü alətləri gözləmələri müəyyən axına aid edə bilsin; seçici sayğacaları `hio_chan::spin_stat`-da yerləşir. Varsayılan olaraq qapalıdır, aktivləşdirildikdə isə hər geri çəkilmə addımında bir neçə əlavə təlimat icra olunur.

`std` qapadıldıqda (`--no-default-features`), bütün paket `#![no_std]` + `alloc` ilə kompilyasiya olunur: prosesdaxili dairəvi növbələr, bir yuvalı növbələr, seqmentli növbələr, `Backoff`, `AwakeFlag`, `ShmParkTable`/`ShmParkCtx` yenə də istifadə oluna bilər; geri çəkilmənin axını buraxma mərhələsi `core::hint::spin_loop()`-a sadələşdirilir, baryerlər isə sırf aparat `fence`-lərdən istifadə edir; `park`, `Doorbell`, `OsSharedPark` və `std::io::Error` çevrilməsi aradan qaldırılır. `shm` də qapadıldıqda paylaşılan yaddaş dairəvi növbələri, paylaşılan yaddaş slab-ları, `ShmError` və `thiserror` asılılıqları da aradan qaldırılır; bu vəziyyətdə asılılıq ağacında `std`, `libc` və `windows-sys` olmur.

## Fail düzülüşü

Yalnız xaricdən yol üzrə istinad edilən implementasiyalar `pub mod` saxlayır (`backoff`, `barrier`, `park`, `spin_stat`); qalan modullar özəl sayılır və açıq elementlər vahid şəkildə crate kökündən yastı (flat) şəkildə ixrac olunur.

- `src/lib.rs`: modul elanları, xüsusiyyət qapıları və ictimai ixrac.
- `src/raw.rs`: `RawQueue` və `RawSelectQueue` trait.
- `src/pad.rs`: keş xətti uyğunlaşdırma qabı `CachePad`.
- `src/lap.rs`: məhdud halqanın bilətk hesablaması və slot xəritəsi.
- `src/heap.rs`: glibc altında yaddaş ayırmasının geri alınması zamanı partiyaların miqyası kiçildilir ki, hər buraxılış zamanı `malloc_trim` bir dəfə çağırılmasın.
- `src/shm_util.rs`: paylaşılan bölgənin hizalanması, yerləşdirmə hesablaması və sərhəd yoxlaması üçün köməkçi alətlər.
- `src/spsc_ring.rs`: məhdud SPSC halqa və tənbəl qeydiyyat dəyişəni.
- `src/mpsc_ring.rs`: məhdud MPSC halqa.
- `src/mpmc_ring.rs`: məhdud MPMC halqa.
- `src/turn_ring.rs`: `MpscRing` və `MpmcRing` tərəfindən ortaq istifadə olunan bilet nömrəsi dairəsi; daxili tiplərdir və xaricə ixrac edilmir.
- `src/seg_spare.rs`: seqmentli növbələrin ehtiyat blok bazası `SparePool` və blok protokolu `SpareBlock`; daxili tiplərdir.
- `src/one.rs`: həcm 1 SPSC, MPSC, MPMC növbələri.
- `src/seg_spsc.rs`: limitsiz SPSC segmə növbə.
- `src/seg_mpsc.rs`: limitsiz MPSC segmə növbə, tək bilətk zənciri, istehsalçılar arasında qlobal FIFO.
- `src/seg_shard.rs`: MPSC və MPMC zolaqlara bölünmüş növbələrdə ortaq istifadə olunan zolaq mexanizmi: axın-daxili zolaq keşi, gecikdirilmiş quraşdırma cədvəli, ilk quraşdırma rəqabəti, ehtiyat blokların geri alınması, bit kartı skanlaması və məhv etmə (`std` xüsusiyyəti).
- `src/seg_mpsc_shard.rs`: məhdud olmayan MPSC üçün istehsalçı axınları üzrə bölünmüş variant; hər zolaq müstəqil `MpscSeg`dir, eyni axın daxilində FIFO, axınlar arası isə qeyri-sıralıdır (`std` xüsusiyyəti).
- `src/seg_mpmc.rs`: limitsiz MPMC segmə növbə, tək bilətk zənciri, istehsalçılar arasında qlobal FIFO.
- `src/seg_mpmc_shard.rs`: məhdud olmayan MPMC üçün istehsalçı axınları üzrə bölünmüş variant; hər zolaq müstəqil `MpmcSeg`dir, istehlakçılar bütün zolaqları skan edir; eyni axın daxilində FIFO, axınlar arası isə qeyri-sıralıdır (`std` xüsusiyyəti).
- `src/awake.rs`: üçlü hallı oyadma bayrağı.
- `src/sleep_gate.rs`: uyku qapısı `SleepGate`, yolda tələb vəziyyəti `PENDING` daxil.
- `src/oneshot.rs`: bir dəfəlik tək dəyər təhvili `OneshotTx`, `OneshotRx` və `oneshot` (`std` xüsusiyyəti).
- `src/backoff.rs`: fırlanma və buraxma geri çəkilməsi.
- `src/park.rs`: proses daxilində ünvan gözləməsi, oyatma və qonq (`std` xüsusiyyəti).
- `src/barrier.rs`: oyanma sərhədləri üçün yaddaş baryerləri; dörd qrupa bölünür.
  - Qeyri-simmetrik cütləşdirmə: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Linux expedited `membarrier`-i qeydiyyata alarkən isti yolda sıfır aparat maneəsi; Windows isə `compiler_fence` + soyuq yolda `FlushProcessWriteBuffers` istifadə edir; `light_barrier_free` yerli yüngül yaranın aparat maneəsindən azad olub-olmadığını bildirir ki, çağırıcı iki protokol arasından seçim edə bilsin.
  - Simmetrik SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - RMW-dan sonrakı axtarış köməkçiləri: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Dayanma maneəsi: `park_fence`.
- `src/park_shared.rs`: proseslərarası `SharedPark` sürücüsü (`std` xüsusiyyəti) və `std`-sız ortaq gözləmə cədvəli.
- `src/shm_ring.rs`: ortaq yaddaş SPSC və MPSC halqaları (`shm` xüsusiyyəti).
- `src/shm_slab.rs`: ortaq yaddaş səhifəli slab (`shm` xüsusiyyəti).
- `src/spin_stat.rs`: iplik-özüllü yayındırma və icra olunan oxuma sayğacı (`spin-stats` xüsusiyyəti).
- `src/error.rs`: `ShmError` (`shm` xüsusiyyəti).

## İstifadə və interfeys

Proses daxilindəki dövrə, tək yuvalı və seqmentli növbələrin hamısı `hio_queue::RawQueue`-u həyata keçirir. Yığma və çıxarma uc metodu `unsafe`-dır: çağırıcı hər növbədə yalnız icazə verilmiş istehsalçı və istehlakçı sayının qorunmasını təmin etməlidir — SPSC-də bir istehsalçı və bir istehlakçı, MPSC-də çox istehsalçı və bir istehlakçı, MPMC-də isə istənilən sayda. `len`, `cap`, `is_empty` və `is_full` yalnız-oxunur imleclərdir, təhlükəsiz şəkildə paylaşıla bilər. `MultiProducer` və `MultiConsumer` nişanları növbənin müvafiq olaraq çox istehsalçı və ya istehlakçıya icazə verdiyini bildirir; yüksək səviyyəli kanallar buna əsasən uc tutacaqlarının klonlaşdırılmasını məhdudlaşdırır. `LazySpscRing` yalnız `RawQueue`-u həyata keçirir; qalan limitli dövrə, tək yuvalı növbə və seqmentli növbələr isə həm `RawSelectQueue`-u həyata keçirərək seçicinin iki mərhələli oxumasına imkan verir.

### Məhdud halqalar

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// TƏHLÜKƏSİZLİK: Bu nümunədə yeganə istehsalçı və istehlakçı var.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Tam işləyən versiya `examples/queue_basic.rs`-də (tək yuvalı ötürməni və seqmentli növbəni də nümayiş etdirir).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` məntiqi həcmi `cap` olan növbə yaradır.

`SpscRing` və `LazySpscRing` `unsafe push_batch` və `unsafe pop_batch` metodlarını təmin edir; `MpscRing` isə `unsafe pop_batch` metodunu təmin edir (çağırıcı yeganə istehlakçı olmalıdır). SPSC-dəki `unsafe pop_batch_mapped` maplama qapalı ifadəsi panik etsə belə istehlakçı imlecini irəlilədir; artıq çıxarılmış yuvalar yenidən oxunmur. Maplama qapalı ifadəsi eyni dövrəyə geri çağırış etməməlidir. `LazySpscRing` ilk yazılışdan əvvəl yuva massivini ayırmır; `is_allocated` bu vəziyyəti bildirir.

`MpscRing` və `MpmcRing` daxili nömrə dövrəsi `TurnRing`-i ortaq şəkildə istifadə edərək yuvaları nömrəyə görə müəyyənləşdirir, elementləri `Release` yuva damğası ilə yayımlayır və qeyri-simmetrik maneələr tətbiq edir (istehsalçı üçün yüngül maneə, dayanma tərəfi üçün ağır maneə); bunlar seçicinin boş növbə axtarışı ilə cütləşir. `MpscRing`-in istehlakçı tərəfi yalnız öz keş sözünü yazır, CAS istifadə etmir.

### Tək slot təhvili və segmə növbələr

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// TƏHLÜKƏSİZLİK: Bu nümunədə yeganə istehsalçı və istehlakçı var.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` həcmi qəbul etmir, məntiqi həcm sabit 1-dir, vəziyyət və slot strukturda inline saxlanılır.

`SpscSeg::new()`, `MpscSeg::new()` və `MpmcSeg::new()` limitsiz növbələr yaradır. `push` uğursuzluq qaytarmır, lakin `unsafe`-dır; çağırıcı yeganə istehsalçı olmalıdır. `try_pop` da yeganə istehlakçı tələb edir. `trim_spare` ehtiyat hovuzundakı blokları sərbəst buraxır və sayını qaytarır.

### Oyadma, geri çəkilmə və dayandırma

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Göndərən: məqsəd artıq oyananda true qaytarır, sistəm çağırışı tələb olunmur; yolda oyatma qapanmayıb zaman öz başlat
let already_awake = flag.mark_notified();
// Məqsəd dövrü: IDLE yayımla, onunla yarışan oyatma varmı-qayıt
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Tam işləyən versiya `examples/wake_backoff.rs`-də yerləşir.

`AwakeFlag`-in `new` `AWAKE` vəziyyətini qaytarır; `set_awake` gözləyən bildirişləri təmizləyir, `reset_to_idle` uyku öncəsi `IDLE` yayımlayır. `mark_notified` oyatmanı qeyd edir və bu dəfə sistəm çağırşının tələb olunub-olunmadığını bildirir: məqsəd ayıq olduqda doğrudur; yalnız `NOTIFIED` biti olduğunda başqa göndərən tərəfin çağırışı hələ yoldadır, əvvəl məhdud fırlanma buraxma ilə qapanmasını gözlə, məqsəd `AWAKE`-ə çevrildikdə çatdırılmış sayılır, tələb geri çəkildikdə təkrar tələb et və yalan qaytar, çağıran tərəf sistəm çağırşını başlasın.

`BackoffCfg::new(spin_limit, yield_limit)` büdcəni müəyyən edir; `Backoff::new` cari qlobal konfiqurasiyadan istifadə edir, `with_cfg` açıq konfiqurasiyadan istifadə edir, `with_profile` `HardwareProfile`-dan törədilən fırlanma və buraxma dərinliyini qəbul edir, `for_selector_wait` seçicinin bloklayıcı gözləməsi üçün. `spin`, `snooze`, `yield_now` ardıcıllığı irəliləyir, `is_done` büdcənin bitdiyini bildirir, `reset` yenidən başlayır. `set_cfg` proses səviyyəli konfiqurasiyanı əvəz edir, `active_cfg` fəaliyyətə keçən konfiqurasiyanı qaytarır.

`hio_queue::park` modulu `wait`, `wait_timeout`, `wake_one`, `wake_all` `AtomicU32` üzərində işləyir. `Doorbell` `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` və `park_until` təqdim edir.

### Xam növbə interfeysi

`RawQueue` `Item` və `IS_BOUNDED`-ı təyin edir və aşağıdakı metodları təqdim edir:

- `unsafe try_push_ptr`: imaldan bir elementi köçürür, uğur olduqda mülkiyyət növbəyə keçir.
- `unsafe try_push`, `unsafe try_push_one`: dəyəri yığır, uğursuz olduqda ilkin dəyəri qaytarır; çağırıcı həmin növbəyə icazə verilmiş istehsalçı olmalıdır. `try_push_one` yalnız bir dəfə yoxlayır: dövrə dolu olarsa dərhal uğursuzluq qaytarır və bloklanmış göndərən tərəfin dolu dövrədə genişləndirilmiş fırlanmasını işə salmır; bu, asinkron göndərmənin və `try_send`-in yenidən cəhd büdcəsini öz idarəetməsi üçün nəzərdə tutulub.
- `unsafe try_pop`, `unsafe try_pop_final`: elementi çıxarır; çağırıcı həmin növbəyə icazə verilmiş istehlakçı olmalıdır, sonuncu isə gözləmə və seçmə yollarının yenidən yoxlaması üçündür.
- `len`, `cap`, `is_empty`, `is_full`: uzunluq və həcm sorğusu, limitsiz növbənin `cap` `None` qaytarır.

`RawSelectQueue` `Token` və `CLAIM_ON_SELECT` əlavə edir və təqdim edir:

- `unsafe try_select`: növbəti oxuna bilən elementi seçməyə çalışır və token qaytarır; `CLAIM_ON_SELECT` true olduqda yuvanı da eyni anda zəbt edir.
- `unsafe read_token`: token üzrə elementi çıxarır.
- `unsafe drop_token`: oxunmamış slot tutan tokeni atır; `CLAIM_ON_SELECT` doğrudur zaman çağırılmalıdır.

`MpmcRing`, `OneMpmc`, `MpmcSeg` və `MpmcShardSeg` üçün `CLAIM_ON_SELECT` true, qalan implementasiyalar üçün isə false-dur.

`CachePad<T>` dəyəri keş xətti üzrə hizalayır; `CachePad::new` ilə yaradılır və açıq sahələr daxili dəyəri birbaşa daşıyır.

### Proseslərarası gözləmə

`OsSharedPark` `hio_trait::SharedPark` interfeysinin `wait_u32`, `wake_one` və `wake_all` metodlarını həyata keçirir. macOS `dlsym` vasitəsilə `os_sync_wait_on_address`-i aydınlaşdırır, Linux `FUTEX_WAIT_BITSET` və monoton saatın bitiş müddətindən istifadə edir, Miri isə prosesdaxili cədvəldən istifadə edir; digər sistemlər `Unsupported` qaytarır. Prosesdaxili cədvəl ünvanın hasına görə qutulara bölünür; `wake_one` bütün qutunu oyadır, qutudakı digər gözləyən tərəflər öz dəyərlərini yenidən yoxlayaraq təkrar dayanır, toqquşan ünvanlar oyandırma mesajını itirmir.

`ShmParkTable<BUCKET>` paylaşılan bölmənin başlanğıcında yerləşən gözləmə sayı cədvəlidir; `magic`, `region_hash` və `wait_cnt_li` sahələrini ehtiva edir və `init_in_place(region_hash)` ilə başlanğıc vəziyyətinə gətirilir. Hər qutunun sözündə növbəli epoch yuxarı 16 bitdə, cari epoch-un gözləmə sayı isə aşağı 16 bitdə saxlanılır. Windows-da proseslərarası gözləmə `epoch & 15` əsasında 16 adlandırılmış semafor arasında növbəli keçir; eyni qutudakı müxtəlif ünvanlar bir-birinin oyandırma mesajını ələ keçirmir.

`ShmParkCtx::new(table, base_addr)` gözləmə cədvəlini cari prosesin maplama baz ünvanına bağlayır; `rel_offset` atomik ünvanı maplama daxilindəki ofsetə çevirir. Windows-da bu kontekst proseslərarası gözləmə üçün açılmış adlandırılmış semafor tutacaqlarını saxlayır və kontekst məhv edilərkən hamısını birtəhər `CloseHandle` ilə bağlayır; artıq proses səviyyəsində daimi keş qalmır.

### Ortaq yaddaş halqaları və səhifəli strukturlar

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

Tam işləyən versiya `examples/shm_ring.rs`-də yerləşir.

`ShmSpscRing` və `ShmMpscRing`-in paylaşılıq ərazisinin baz ünvanı ən azı 128 bayta uyğunlaşdırılmalıdır; `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` sırasıyla 0, 128, 256 ofsetlərində yerləşir. Hər iki halqanın element tipi `Copy` tələb edir; `ShmPagedSlab` `ShmPlain` tələb edir, yəni padding-i olmayan, göstərici içərməyən və istənilən bit nümunəsi üçün keçərli olan `Copy` tipi, skalyarlar və massivlər üçün həyata keçirilib. `usize` və `isize` hər iki tərəf tərəfindən eyni söz eni ilə istifadə olunur, arxitekturalar arasında paylaşılarkən sabit en tiplərdən istifadə olunmalıdır.

`#[repr(C)]` xüsusi strukturlar sahələrdə padding olmadıqda özünə `ShmPlain` həyata keçirə bilər:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Sahələr sıx düzülüb, padding yoxdur; tam ədədi bit nümunələri keçərlidir.
unsafe impl ShmPlain for Row {}
```

Konstruksiya və əlavə:

- `required_byte_len(cap)` dəqiq bayt sayını qaytarır.
- `init_in_slice` yazıla bilən dilimində təşkil edir.
- `unsafe init_raw` xam xəritə imalında təşkil edir.
- `unsafe attach_raw` və `unsafe attach_shm` təşkil olunmuş xəritədə əlavə edir; `attach_shm` `hio_trait::ShmRegion` qəbul edir.

`ShmSpscRing` `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap` təqdim edir. `ShmMpscRing` `try_push`, `try_pop`, `len`, `is_empty`, `cap` təqdim edir.

SPSC halqa istehsalçı və istehlakçı vəziyyətini təcrid edir, hər iş prosesinin PID-si üçün bir halqa uyğundur. MPSC halqa istehsalçıların bir-birinə etibar etməsini fərz edir: istehsalçı `tail`-ı tələb etdikdən sonra, `slot.turn` yayımlamadan əvvəl partladıqda, istehlakçı bu tamamlanmamış slotda dayanır.

`ShmPagedSlab<T: ShmPlain>` öncədən xəritələnmiş sabit ərazidə slot təyin edir və `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` və `for_each_live` təqdim edir.

`update` bağlanmasının panic olması halında slot yenidən yeniləmədən əvvəlki `TAG_LIVE` vəziyyətinə bərpa edilir, yük dəyişdirilmir, köhnə handle davam etdirilir. Təyin olunmuş slotlar, gecikmiş `free` tərəfindən yanlış təmizlənən bitmap bitlərini bərpa edir.

Yazıcı tərəf `alloc` və ya `update` ərzində sınırsırsa, həmin slot sonsuza qədər yazılma vəziyyətində qalır: `free`, `update` və `try_read_snapshot` ona münasibətlə uğursuz olur, həmin slot daha heç zaman təyin edilmir. Halqa tərəfində sın sərhədləri `src/shm_ring.rs`-ın modulu sənədlərində yazılır, slab tərəfi isə bu maddədir.

Slot vəziyyəti `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED` işarələri ilə qeyd olunur; nəsl `SHM_GEN_MAX`-a çatdıqda slot sonsuza qədər pensiyaya çıxarılır. `ShmHandle` səhifə nömrəsini, slot nömrəsini və nəsl paketlənir və `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` və `from_u64` təqdim edir.

`ShmError` `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` və `SlabFull` ehtiva edir. `ShmSlabHdr` ixrac olunan slab baş strukturdur; slot strukturu xaricə ixrac edilmir.

## Effektivlik qiymətləndirməsi ətraflı

${ ./bench/detail.md }
