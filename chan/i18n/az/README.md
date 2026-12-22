# hio_chan

hio kanal kitabxanası: eyni qüvsüz növbə nüvəsi həm bloklayıcı, həm də asinxron uçları eyni anda təmin edir.

Kanal yaradıldıqda statik növ müəyyən olunur, uçlar sıfır kopyalama ilə istiqamətdə dəyişdirilə bilər. Dayanma və oyanma gözləmə növləri sabit gələcəkdə və ya çağırıcı stek çərçivəsində saxlanır, normal göndərmə/qəbul yaddaq (heap) bölməsi etmir.

## Performans qiymətləndirməsi

${ ./bench.md }

## Əsas xüsusiyyətlər

- Stekdə sabit gözləmə növləri: `SingleWait` kanal nüvəsində daxili (inline) saxlanır, `WaitNode` birbaşa `RecvFut` və `SendFut` sahələri kimi işlədilir, asinxron dayanma və bloklayıcı dayanma eyni vəziyyət maşınından istifadə edir, gözləmə yolu qutuya qoymur.
- Statik növlər: `spsc`, `mpsc`, `mpmc` kompilyasiya zamanı növbə reallaşmasını, istehsal və istehlak əsasını və gözləmə reestri müəyyən edir; `Single` və `Multi` işarələri əməliyyat saplarının klonlanıb klonlanmamasını və cross-thread paylaşımını müəyyən edir.
- Bloklayıcı və asinxron uçların qarşılıqlı işi: dörd konstruksiyalı kombinasiya bloklayıcı göndərmə/qəbul, asinxron göndərmə/qəbul və hibrid göndərmə/qəbulu əhatə edir; `into_async`, `into_blocking` nüvə məhkumiliyini birbaşa köçürür, məlumatı köçürmür.
- Tək atom oxuma-dəyişmə ilə tək dəfəlik kanal: `oneshot` göndərən və qəbul edən tərəfin çıxış işarələri ilə nüvə məhkumiliyini müəyyən edir, tam olan turda qəbul edən tərəfdə atom əməliyyat yoxdur; `OneshotPool` nüvəni yenidən istifadə edərək təkrar bölmədən qaçır.
- Bağlanma broadkasti: `NullQueue` mesaj daşımır, yalnız bütün göndərən tərəflərin bağlandığını broadkast edir; `CloseHandle` klonlanıla bilər, son sap boşaldıqda və ya `close` açıqça çağırıldıqda qəbul edən tərəf oyandırılır.
- Qısqac gözləmə qrupu: `WaitGroup` gözləmə bitlərini, qovşaq sayını və malik sayını tək 64 bitlik atom sözə qovşudur, `guard` və qovşaq destruktoryası hər biri tək atom yeniləməni icra edir; `InlineWaitGroup` birbaşa daxila (embed) edilə bilər.
- Marşrutlaşma primitivi: `Select` bit xaritasi ilə maksimum 64 kanalın çatma hadisələrini qeydiyyatdan keçirir, həddi aşan qədər tələbə əsasən taşma sözlərini əlavə edir, bloklanmış və asinxron gözləməni dəstəkləyir; aktiv slotlar eyni tipli olduqda bütün tur skaninqi monomorfik funksiya daxilində tamamlanır. `TypedSelect` imzada qəbuledici tipini sabitləşdirir, icarada `Select`-in eyni növbə ilə marşrutlaşmasından keçir, yalnız tip parametrləri ilə derliyə dövründə fərqli tipdə qəbulediciləri rədd edir; `Multiplex` hər kanalın çəkisinə görə izomorf kanalları boşaldır.
- Eyni-thread kanalları: `*_local_async` `!Send` uçlarını qaytarır, kompilator iki ucun eyni thread-də qaldığını təmin edir, nüvə buna görə bütün cross-core oyanma baryerlərini bağlayır.
- Platforma və tutuma görə oyandırma protokolunu seçin: axınlararası uclar qurularkən protokol `barrier::light_barrier_free()` və tutuma görə müəyyən edilir. Linux-da sürətləndirilmiş `membarrier` qeydiyyatdan keçirilir; Windows-da böyük tutumlu və limitsiz uclar "qızdırılmış yolda sıfır aparat maneəsi + dayanma tərəfində bir dəfə proses səviyyəli yeniləmə" qeyri-simmetrik protokolundan istifadə edir. Kiçik tutumlar (`cap <= ASYNC_SC_MAX_BOUND`, 256) və digər platformalarda simmetrik SC saxlanılır; bax: `shared::async_sc_bounded`.
- İxtiyari runtime inteqrasiyası: `rt` aktiv olduqda, eyni-core oyanma 0 atom LIFO növbəyə qoyulur, vaxt məhdudiyyəti 4KB zaman turalı qaytarılır, 1Hz qolqası ilə parçalı növbənin boş bloklarının toplanması həyata keçirilir.

## Xüsusiyyət qapıları

- Standart quraşdırma (xüsusiyyətlər boşdur): kanallar, bloklanma və asinkron uclar, yol seçimi, gözləmə qrupları, birdəfəlik kanallar və bağlanma yayımı
- `rt` (standart deyil): [hio_exec](https://docs.rs/hio_exec) əlavə olunur; asinkron uclar üçün `send_timeout`, `recv_timeout`, eləcə də `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` və UI oyandırma qapısı əlavə edilir
- `spin-stats` (standart deyil): axın-özüllü seçici sayğacı (`spin_stat::Stats`, `take` və `record_*`), həmçinin `hio_queue/spin-stats` ötürülməsi; yol seçicisi axın üzrə yuvanın yoxlanma sayını qeydə alır; standart olaraq qapalı olduqda sayma xərci sıfırdır

`rt` modulu özü `pub(crate)`-dir, xaricə açıq deyil; aktivləşdirildikdə yalnız crate kökündən `TrimSpare` ixrac olunur, UI oyanma qapısı isə `ui_wake` modulu və `ChanUiGate` vasitəsilə ixrac olunur.

Asinxron uçlar `rt`-ə əsaslanmır: `send`, `recv` sıfır qutu futures yaradır, `send_with_timer`, `recv_with_timer` istənilən zaman futures qəbul edir.

## Fayl düzülüşü

- `src/lib.rs`: modul elanları, uç və xəta tiplərinin yenidən ixracı, eləcə də `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` vahid trait-lər.
- `src/error.rs`: kanal əməliyyatı və vaxt məhdudiyyəti xəta tipləri.
- `src/block_tx.rs`: bloklayıcı göndərən tərəf `Tx`, `MTx` və `WeakTx`.
- `src/block_rx.rs`: bloklayıcı qəbul edən tərəf `Rx`, `MRx`, `WeakRx` və iterator görünüşləri.
- `src/async_tx.rs`: asinxron göndərən tərəf `AsyncTx`, `MAsyncTx` və sıfır qutu göndərmə future `SendFut`.
- `src/async_rx.rs`: asinxron qəbul edən tərəf `AsyncRx`, `MAsyncRx` və sıfır qutu qəbul future `RecvFut`.
- `src/local.rs`: eyni-thread uçlar `LocalTx`, `LocalRx` və `!Send` futures `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: tək istehsalçı tək istehlakçı konstruktoryu, eləcə də `Ring`, `One`, `Seg` növ aliasları.
- `src/mpsc.rs`: çoxistehsalçılı, təkistehlakçılı konstruktör və `Ring`, `One`, `Seg`, `SegFifo`, `Null` növlərinin taksonimləri.
- `src/mpmc.rs`: çoxistehsalçılı, çoxistehlakçılı konstruktör və `Ring`, `One`, `Seg`, `SegFifo`, `Null` növlərinin taksonimləri.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` statik növ tərifləri.
- `src/shared.rs`: `ChanShared` nüvəsi, 128 baytlıq keş sətiri ilə növbəni və soyuq referans sayğıacını izolasiya edir.
- `src/wait/`: gözləmə reyestri `WaitReg`, bloklaşma düyümü `BlockNode`, gələcəkdə sabitlənə bilən asimmetric düyü `WaitNode` və daxili `SingleWait`.
- `src/wait_multi.rs`: çox gözləyən reestri `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` və `SelectRx`; asimmetric girişi və slot tətbiqini əhatə edir.
- `src/typed.rs`: `Select`-in eyni tipli qabığı `TypedSelect` və `TypedToken`, tip parametrləri ilə derliyə dövründə qəbuledici tipini sabitləşdirir.
- `src/sel_state.rs`: `Select` və `Multiplex`-in ortaq qüvsüz çatma bitmapası və gözləmə vəziyyəti.
- `src/mux.rs`: çəkili toplu boşaltma `Multiplex`, `Mux` və `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: tək dəfəlik kanal `OneshotTx`, `OneshotRx` və nüvə havuzu `OneshotPool`.
- `src/null.rs`: sıfır bufer bağlanma broadkast növbəsi `NullQueue` və `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` və `WaitGuard`.
- `src/stream.rs`: zaman yarışma köməkçiləri və təkrar istifadə olunan `AsyncStream`, `AsyncSink` sorğu vəziyyəti.
- `src/rt.rs`: `rt` xüsusiyyəti altındakı private modul, `TrimSpare` və boş blok geri qaytarma qanacığını təqdim edir; yalnız crate kökündən `TrimSpare` ixrac olunur.
- `src/ui_wake.rs`: `rt` xüsusiyyəti altında tək-tərəfli UI oyatma qapısı `ChanUiGate`, [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) modulundakı `SleepGate`-dən istifadə edir.
- `src/spin_stat.rs`: `spin-stats` xüsusiyyəti altında axın-özüllü seçici sayma modulu (`Stats`, `take` və `record_*`).
- `examples/basic.rs`: bloklayıcı seçmə və bloklayıcıdan asinxrona çevrilmənin tam demo'su.
- `examples/typed_select.rs`: eyni növlü kanallar üçün `TypedSelect` bloklayıcı seçmə demo'su.
- `examples/mem_audit.rs`: boş kanalların daimi yaddaq istifadəsini sayır, konstruksiyadan sonra, tək göndərmədən sonra və boşaltmadan sonra saxlanılan ehtiyat bloklar üçün üç nöqtəli hesabat verir.

## İstifadə və interfeys

Aşağıdakı tam nümunə `examples/basic.rs`-a uyğundur:

```rust
//! Bloklayıcı və asinxron hibrid hio_chan, Select seçməsi və rt vaxt məhdudiyyəti demo'su.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. Bloklayıcı MPSC və cross-OS-thread çoxlu kanal Select.
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. Bloklayıcı istehsalçı -> asinxron hio_exec qəbul edən tərəf, 4KB zaman turalı vaxt məhdudiyyəti ilə.
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

Demo iki sətir çap edir: `blocking select received: ["alpha", "beta"]` (sıra iki istehsalçı thread-inin ardıcıllığından asılıdır) və `hybrid async value: 42`. İkinci hissə üçün `rt` xüsusiyyətinin aktivləşdirilməsi tələb olunur.

### Konstruktoryular

`hio_chan::spsc`, `mpsc`, `mpmc` hər biri aşağıdakı funksiya

- `bounded_block(cap)`: məhdud halqa, bloklayıcı göndərən və bloklayıcı qəbul edən uçlar.
- `bounded_async(cap)`: məhdud halqa, asinxron göndərən və asinxron qəbul edən uçlar.
- `bounded_block_async(cap)`: məhdud halqa, bloklayıcı göndərən və asinxron qəbul edən uçlar.
- `bounded_async_block(cap)`: məhdud halqa, asinxron göndərən və bloklayıcı qəbul edən uçlar.
- `one_block()`, `one_async()`: tutumu 1 olan növbə növbəsi.
- `unbounded_block()`, `unbounded_async()`: sərhədsiz parçalı növbə.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: sərhədsiz parçalı növbənin qlobal FIFO variantı (`SegFifo`), çeki nömrəsinə görə bütün istehsalçılar arasında və sapların cross-thread köçürülməsindən sonra da qəbul növbəsini təmin edir; qiyməti çox istehsalçının bir çeki sətirini paylaşmasıdır. `mpmc` və `mpsc` hər ikisi təmin edir.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` və `mpsc` eyni-thread kanalları, `LocalTx` və `LocalRx` qaytarır.
- `mpsc` və `mpmc` əlavə olaraq `null_block()`, `null_async()`: bağlanma broadkast kanalı, `CloseHandle` və qəbul edən tərəfi qaytarır.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` və `new::<F, S, R>()`: xüsusi `Flavor`-dan nöqtə qurmaq; `build_sc` hər iki uc üçün oyanma protokolunu məcburi edir.

Konstruktor nöqtə cütü alaqələrini qaytarır: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` və `AsyncBlockPair<F>`; `spsc` və `mpsc` əlavə olaraq eyni axın üçün `LocalPair<F>` təklir.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` və `mpsc::unbounded_local_async()`-dəki `Seg` istehsalçı thread-ə görə ayrılışlı sərhədsiz növbədir: eyni istehsalçı thread daxilində göndərmə strikt FIFO, müxtəlif istehsalçılar arasında növbə zəmanəti yoxdur. Ayrılış thread-ə əsaslanır, göndərmə sapına yox; ona görə `MTx`, `MAsyncTx` sapını başqa thread-ə köçürdükdən sonra, həmin sapın əvvəlki mesajları yeni thread-in göndərdiyi mesajlardan sonra qəbul edilə bilər. Cross-thread köçürülmədən sonra tək sap növbəsini saxlamaq üçün həmin sapı bir thread-də sabit göndərməyə qoyun və ya göndərmələri özünüz sinxronlaşdırın.

Qlobal növbə tələb olunduqda `mpsc::unbounded_block_fifo()` və ya `mpsc::unbounded_async_fifo()` (`SegFifo`) istifadə edin: o, tək çeki zəncirini saxlayır, qəbul edən tərəf bütün istehsalçıların mesajlarını göndərmə növbəsində görür, sap cross-thread köçürülsə belə növbə bozulmur; qiyməti çox istehsalçının hər mesaj üçün eyni çeki keş sətiri uğrunda mübarizə aparmasıdır, proğnoz istehsalçı sayı ilə azalır. Proğroz prioritetli və yalnız tək thread daxilində növbəyə əsaslanırsanız, default `Seg` istifadə edin.

`mpmc::unbounded_block()`, `mpmc::unbounded_async()`-dəki `Seg` eyni cür istehsalçı thread-ə görə ayrılır: 16 müstəqil `MpmcSeg` şərabuğu hər biri bir neçə istehsalçı və bir neçə istehlakçıyı işləyir, istehlakçılar şərabuqlar arasında rotasiya skanlaması aparır. Eyni istehsalçı thread daxilində FIFO, müxtəlif istehsalçılar arasında növbəsiz; sap cross-thread köçürülməsinin təsiri `mpsc` ilə eynidir. Tək sap cross-thread növbəsi və ya qlobal çeki növbəsi tələb olunduqda `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`) istifadə edin, o, tək `tail`/`head` zəncirinə qayıtır, qiyməti bütün thread-lərin eyni çeki sətiri uğrunda mübarizə aparmasıdır.

Dəfəlik default `Seg`-in 16 şərabuğu tələbə görə quraşdırılır, hər biri yalnız 1 / 2 ehtiyat bloku keşirləyir; boş kanal daimi təxminən 1.2 KB (MPSC) və 0.9 KB (MPMC), tək şərabuğ `SegFifo` təxminən 2.0 KB və 1.4 KB (`u64` yük). İstifadə olunmayan şərabuqlar mesaj bloku bölmir, hər istehsalçı şərabuğu ilk göndərmə zamanı qabığı quraşdırır və ilk bloku bölmə (`u64`-da qabıq 512 bayt, blok 2072 / 1024 bayt); istehlakçı `used` bitmapası ilə skanlayır, tək istehsalçı yüksək nömrəli şərabuğa düşsə belə yalnız biri yoxlanır. Kanallar çox, göndərmə thread-ləri az olduqda `Ring` və ya `SegFifo` üstün tutulur.

### Bloklayıcı uçlar

`Tx`, `MTx` `try_send`, `send`, `send_timeout`, `send_batch` və `send_batch_vec` təklir; `Rx`, `MRx` isə `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter` təklir.

Hər iki uçda `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` vəziyyət sorğuları var, `into_async` asinxron uca çevrir. `MTx`, `MRx`-in `downgrade` `WeakTx`, `WeakRx` verir, zəif sap kanal ömrünü uzatmır.

### Asinxron uçlar

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, eləcə də `send_with_timer` və `recv_with_timer` təklir. `rt` aktivləşdirildikdə əlavə olaraq `send_timeout`, `recv_timeout`, `bind_ui_wake` və `register_reclaim` mövcuddur. `MAsyncTx`, `MAsyncRx` üçün `downgrade` `WeakAsyncTx` və `WeakAsyncRx` verir; zəif sapaklar kanalın ömrünü uzatmır.

`AsyncTx` və `AsyncRx` tək gözlənti yuvası reyestridən istifadə edir; `send`, `recv` və onların zamanlama variantları `&mut self`-i müstəsna olaraq borc götürdüyündən, eyni ucdan yalnız bir dayandırılmış future ola bilər; `MAsyncTx` və `MAsyncRx` isə çoxgözləntili reyestrdən istifadə edir, yenə də `&self` şəklində olduğundan paralel gözlənti mümkündür.

`AsyncStream` və `AsyncSink` qurularkən müvafiq olaraq `AsyncRx` və `AsyncTx`-i müstəsna olaraq borc götürür (`new(&mut rx)`, `new(&mut tx)`); beləliklə, seç dövrü boyunca təkrar alınıb-verilməni həyata keçirmək üçün future vəziyyəti dövrələr arası saxlanılır.

### Eyni-thread kanalları

Hər iki uc eyni thread-də istifadə olunduqda, oyanma protokolünün baryerləri yalnız xərç əhəmiyyət kəsb edir. `spsc::bounded_local_async`, `mpsc::bounded_local_async` kimi konstruktoryular `LocalTx`, `LocalRx` qaytarır, onlar `PhantomData<Rc<()>>` sayəsində uçların və `send`, `recv` yaradılan futures-in hamısı `!Send` olur, kompilator cross-thread köçürməni rədd edir, nüvə buna görə `sc_fence`, `light_barrier` və dayanma tərəf baryerlərini atlayır.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Eyni thread daxilində birbaşa bloklayıxmaz göndərmə/qəbul mümkündür, növbəli işləməkdə heç vaxt asılı qalmır.
tx.try_send(1).expect("boş yer var");
assert_eq!(rx.try_recv().expect("növbəyə daxil edilib"), 1);

// Halqa dolu olduqda send future oyanma qeydiyyatı aparır, eyni thread-in digər ucunun növbədən çıxmasını gözləyir.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` `try_send`, `send`, `try_send_batch` və vəziyyət sorğuları təmin edir, `LocalRx` `try_recv`, `recv`, `try_recv_batch` və vəziyyət sorğuları təmin edir. `mpsc`-in `LocalTx` eyni thread daxilində `clone` edilə bilər, `spsc`-in klonlanılmır.

Eyni-thread uçlar bloklayıcı göndərmə/qəbul, `into_blocking`, zəif sap, `Select` qeydiyyatı və `register_reclaim` təmin etmir: bu interfeyslər nüvəni başqa thread-ə verir və ya cross-thread sərhədini daxil edir, baryersiz şərt ilə ziddiyyət təşkil edir.

### Oyanma protokolü

İpliklər arası ucların bağlanması üçün iki Dekker kənarı yolu mövcuddur; quruluş zamanı platforma və tutuma görə bunlardan biri seçilir (`shared::async_sc` / `shared::async_sc_bounded`); bloklanma ucları ilə asinxron uclar eyni qaydaya tabedir, yalnız qarışıq quruluşda bloklanma ucu qeyri-simmetrik tərəf kimi sabitlənir:

- Qeyri-simetrik: isti yolda istehsalçı yalnız `light_barrier` icra edir, Linux-da `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (və ya Windows) qeydə alınsa, bu `compiler_fence` olur, yəni hər mesajda sıfır hardware baryer; dayanma tərəfi tək proses səviyyəli `heavy_barrier` ödəyir (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Simmetrik SC: hər iki tərəf yayım və prob arasında `fence(SeqCst)`-i bir dəfə icra edir, hər mesaj təxminən 7.5 ns, amma dayanma üçün proses səviyyəli yeniləmə tələb olunmur.

Asimmetrik həll hər mesajda iki barriyer qənaət edir, qiymət isə yalnız real parklanma zamanı ödənir. Parklanma dərəcəsi aşağı olduqda o daha sürətli olur (təchlik səhnələrində −25% −44%), amma parklanma sıx olduqda 1,5–1,6 dəfə geriyə düşür (tutum 1 olan ping-pong forması). Buna görə sərhədlı ucların ödəmə qiyməti: `cap <= ASYNC_SC_MAX_BOUND` (256) SC-dən istifadə edir, `cap > 256` və sərhədsiz uclar platformanın ödəmə asimmetrik protokolundan istifadə edir; `Multiplex` hər axını öz tutumuna görə tərəf seçir. `chan/rt_*_park` səhnələri `_asym` müqayisə sətirləri, `chan/rt_*_b100` səhnələri isə `_sc` müqayisə sətirləri daşıyır, `./tool/benchGuard.js` onların median nisbəti ilə bu qaydanın iki ucunu qoruyur.

### Seçmə

`Select::new(mode)` seçici yaradır; `add` metodu uğurlu olduqda yuva nömrəsini daşıyan `Result<usize, SelectError>` qaytarır; `remove` qeydiyyatı ləğv edir, `active_cnt` isə qeydiyyatda olan kanalları sayır. Eyni qəbuledici ucu seçicidə ən çox bir yuvanı tutur; vahid gözləntili (SPSC/MPSC) qəbuledicilər eyni anda yalnız bir seçiciyə bağlana bilər; bu məhdudiyyətlərdən hər hansı biri pozulduqda `SelectError::AlreadySelected` qaytarılır və əvvəlki bağlanma dəyişməz qalır. Çoxgözləntili (MPMC) qəbuledicilər isə bir neçə seçici tərəfindən paylaşıla bilər. Seçici ən çox `sel_state::SLOT_CAP` yuvanı qeydə ala bilər; bu hədd aşdıqda `add` metodu `SelectError::Full` qaytarır. Rədd edilmiş `add` əməliyyatı hazır bitlər masasını dəyişdirmir və qeydiyyat xərci qeydiyyatda olan kanal sayından asılı deyil.

Bloklayıcı gözləmə `try_select`, `select`, `select_timeout` istifadə edir; asinxron gözləmə `select_async`, `select_with_timer` istifadə edir, `select_timeout_async` `rt`-də zaman turalını qaytarır. `SelectMode`-in `Rr`, `Rand`, `Bias` çox kanal eyni anda hazırlaşdıqda skanlama növbəsini müəyyən edir.

`SelectToken::slot_idx` slot nömrəsini oxuyur, `recv` müvafiq qəbul edən tərəfdən mesaj çıxarır; token tüketilmədən destruksiyada önələnən slot azad edilir.

`state` metodu seçici ilə kanallar arasında paylaşılan `sel_state::SelState`-i qaytarır; digər ipliklər gözlənti vəziyyətini (`is_waiting_sc`) müşahidə etmək üçün bundan istifadə edə bilər, çünki seçicinin özü ipliklər arası paylaşılmır.

Bir neçə qəbuledici növü eyni olduqda `TypedSelect` istifadə oluna bilər: o, imzada qəbuledici növünü sabitləyir, iş zamanı isə `SelectMode::Rr` üzrə işləyən `Select` olur; yuvalar, bit xəritəsi, eyni növlü skan və oyandırma protokolu tamamilə eynidir; növ parametri yalnız kompilyasiya zamanı fərqli növlü qəbuledicilərin qadağa edilməsindən məsuliyyət daşır. Arayüz `Select` ilə eynidir: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; `rt` altında ayrıca `select_timeout_async` mövcuddur. `TypedToken::slot_idx` yuvanın indeksini verir, `recv(&R)` isə mesajı çıxarır.

Aşağıdakı demo `examples/typed_select.rs`-a uyğundur:

```rust
//! Eyni növ kanallarda tipləri sabit olan `TypedSelect`-dən istifadə nümunəsi.

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` izomorflu çoxlu axın mux yaradır, `bounded_tx`, `bounded_tx_with_weight` göndərən tərəfi qoşur və `MTx` qaytarır. Bloklayıcı boşaltma `try_recv`, `recv`, `recv_timeout` istifadə edir, asinxron boşaltma `recv_async`, `recv_with_timer` istifadə edir, `recv_timeout_async` `rt`-də zaman turalını qaytarır. Hər kanal hər turda maksimum çəki sayında mesaj boşaldir, `DEFAULT_WEIGHT` 128-dir.

### Tək dəfəlik kanallar

`oneshot::channel()` `(OneshotTx, OneshotRx)` qaytarır. Göndərən tərəfin `send(self, val)` metodu yalnız bir dəfə çağırıla bilər; qəbuledən tərəf `try_recv`, `recv`, `recv_timeout` vasitəsilə bloklanaraq oxuyur, həmçinin birbaşa `Future` kimi istifadə edilə və ya `recv_with_timer` çağırılaraq asinkron gözlənilə bilər; `rt` aktivləşdirildikdən sonra `recv_timeout_async` və `bind_ui_wake` təmin olunur.

`OneshotPool::new(cap)` maksimum `cap` nüvəni keşirləyir, `channel()` istifadə alır və tamamlanandan sonra qaytarır, sonrakı tələblər öncəliklə keş nüvəsini qaytarır.

### Bağlanma broadkasti

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` `CloseHandle` və qəbul edən tərəfi qaytarır.

`CloseHandle` klonlaşdırıla bilər; `tx_cnt` qalan handle sayını qaytarır, `close` isə cari handle-i aşkar şəkildə istehlak edir. Göndərən ucun `is_closed` metodu bütün qəbuledici ucların çıxıb-çıxmadığını bildirir. Sonuncu handle sərbəst buraxıldıqda qəbuledicidəki `recv` bağlanma xətası ilə nəticələnir.

### Gözləmə qrupları

`WaitGroup::new`, `with_data`, `with_threshold` gözləmə qrupu yaradır; `guard` `WaitGuard` törədir və qoruyucu məhv edilərkən sayacı bir azaldır; `set_threshold` oyandırma həddini dinamik olaraq dəyişir; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` sorğu və gözləmə üsullarıdır; `rt` aktivləşdirildikdən sonra ayrıca `bind_ui_wake` mövcuddur.

`InlineWaitGroup` sabit universal ilə eyni müəyyən edir, `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` təmin edir, öz struktur daxilinə embed edilə bilər.

### Yaddaq ölçməsi

`examples/mem_audit.rs` sayğac bölməçi quraşdırır, hər kanal üçün üç dəqiq yaddaq bölmə hadisəsini çap edir: konstruksiyadan sonra, tək mesaj göndərmədən sonra və boşaltmadan sonra hələ də tutulan ehtiyat bloklar.

```sh
cargo run -p hio_chan --example mem_audit
```

Daxili (inline) hissələr ayrıca `size_of` ilə çap olunur. Məhdud halqalar və mesaj bloklarının əsasən yaddaq hissəsi var, saplar və ayrılış şərabuğ arrayləri əsasən daxili hissədə.

### Vahid əməliyyatlar və xətalər

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` ünsuri kodun eyni növ uçları vahid şəkildə emal etməsini təmin edir.

Xətalər əməliyyata görə fərqlənir: `TrySendErr`-də `Full`, `Closed`, `SendErr` qəbul edən tərəfin tam bağlandığını bildirir, `SendTimeoutErr`-də `Timeout`, `Closed`, `TryRecvErr`-də `Empty`, `Closed`, `RecvErr` göndərən tərəfin tam bağlandığını bildirir, `RecvTimeoutErr`-də `Timeout`, `Closed`. Göndərmə uğursuzluq xətalərinin hamısı `into_inner` vasitəsilə mesajı qaytarır.

## Performans qiymətləndirməsinin detalları

${ ./bench/detail.md }
