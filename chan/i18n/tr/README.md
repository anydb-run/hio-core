# hio_chan

hio kanal kütüphanesi: Aynı kilit içermeyen kuyruk çekirdeği, hem blocking uçları hem de asenkron uçları birlikte sağlar.

Kanal oluşturulduğunda statik tür belirlenir, uçlar sıfır kopya ile yönlendirme değiştirebilir. Askıya alma ve uyandırma için bekleme düğümleri bir future'a veya çağıran yığın çerçevesine sabitlenir, normal gönderme/almada yığın bellek ayırtılmaz.

## Performans Değerlendirmesi

${ ./bench.md }

## Temel Özellikler

- Yığına sabitlenmiş bekleme düğümü: `SingleWait`, kanal çekirdeğinin satır içindedir; `WaitNode`, doğrudan `RecvFut` ve `SendFut`'un alanı olarak kullanılır. Asenkron askıya alma ile blocking askıya alma aynı durum makinesini paylaşır, bekleme yolu kutulama yapmaz.
- Statik türler: `spsc`, `mpsc`, `mpmc` derleme zamanında kuyruk uygulamasını, üretim-tüketim kardinalitesini ve bekleme kayıt defterini seçer; `Single` ve `Multi`, handle'ın klonlanabilir ve işler arası paylaşılabilir olduğunu belirtir.
- Blocking ve asenkron uçlar birbiriyle değiştirilebilir: Dört yapı kombinasyonu, blocking gönderim/almayı, asenkron gönderim/almayı ve karışık gönderim/almayı kapsar; `into_async` ve `into_blocking`, çekirdek sahipliğini doğrudan devreder, veri kopyalamaz.
- Tek seferlik atomik oku-değiştir tek kullanımlık kanalı: `oneshot`, gönderici ve alıcının kendi çıkış bayraklarıyla çekirdek sahipliğini belirler; tamamlanmış bir turda alıcı tarafında atomik işlem yoktur. `OneshotPool`, tekrarlayan atamalardan kaçınmak için çekirdekleri yeniden kullanır.
- Kapatma yayını: `NullQueue`, mesaj taşımaz, yalnızca tüm göndericilerin kapandığını yayınlar; `CloseHandle` klonlanabilir, son handle serbest bırakıldığında veya açıkça `close` çağrıldığında alıcı uyanır.
- Kompakt bekleme grubu: `WaitGroup`, bekleme bitlerini, guard sayısını ve sahip sayısını tek 64 bit atomik kelimeye paketler; `guard` ve guard yıkımı her birinde tek atomik güncelleme yapar. `InlineWaitGroup` doğrudan gömülebilir.
- Rotalama primi: `Select`, en fazla 64 kanalın varış olayını bit haritasıyla kaydeder, sınırı aşıldığında taşma kelimeleri ihtiyaç halinde bağlanır, engelleyici ve asenkron bekleme desteklenir; etkin yuvalar aynı tip olduğunda tam tur tarama monomorf fonksiyon içinde tamamlanır. `TypedSelect` imzada alıcı tipini sabitler, çalışma zamanında `Select`'in aynı turun rotalamasını izler, yalnızca tip parametreleriyle derleme zamanında farklı tip alıcıları reddeder; `Multiplex` kanal başına ağırlığa göre izomorf kanalları boşaltır.
- Aynı işçi kanalları: `*_local_async`, `!Send` uçlar döndürür, derleyici her iki ucun aynı işçiye kalmasını garanti eder, çekirdek buna göre tüm çekirdekler arası uyandırma barikatlarını kapatır.
- Platforma ve kapasiteye göre uyanma protokolü seçin: İşler arası uç noktalar oluşturulurken protokol, `barrier::light_barrier_free()` ve kapasiteye göre belirlenir; Linux hızlandırılmış `membarrier` kaydeder; Windows'ta büyük kapasiteli ve sınırsız uç noktalar "sıcak yol sıfır donanım bariyeri + bekleme tarafında tek seferlik işlem düzeyinde yenileme" içeren asimetrik protokolü kullanır; küçük kapasiteler (`cap <= ASYNC_SC_MAX_BOUND`, 256) ve diğer platformlar simetrik SC'yi korur, bkz. `shared::async_sc_bounded`.
- İsteğe bağlı çalışma zamanı entegrasyonu: `rt` etkinleştirildiğinde, aynı çekirdek uyandırma 0 atomik LIFO kuyruğa eklenir, zaman aşımı 4KB zamanlama tekerleğini yeniden kullanır ve 1Hz kancası parçalı kuyruğun boş bloklarını toplar.

## Özellik Kapıları

- Varsayılan derleme (boş özellik seti): Kanallar, bloklayan ve asenkron uç noktalar, yol seçimi, bekleme grupları, tek seferlik kanallar ve kapatma yayını
- `rt` (varsayılan değil): [hio_exec](https://docs.rs/hio_exec) entegrasyonu; asenkron uç noktalara `send_timeout`, `recv_timeout`, ayrıca `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` ve UI uyanma kapısı eklenir
- `spin-stats` (varsayılan değil): İş parçacığı yerel seçici sayaçları (`spin_stat::Stats`, `take` ve `record_*`) ile `hio_queue/spin-stats` iletimi; yol seçici, iş parçacığı başına yuva keşif sayısını kaydeder; varsayılan olarak kapalıyken sayım ek yükü sıfırdır

`rt` modülü `pub(crate)` olduğundan dışa ifşa edilmez; etkinleştirildikten sonra yalnızca crate kökünden `TrimSpare` dışa aktarılır, UI uyandırma kapısı ise `ui_wake` modülü ve `ChanUiGate` üzerinden dışa aktarılır.

Asenkron uçlar `rt`'ye bağımlı değildir: `send`, `recv` sıfır kutulama future üretir; `send_with_timer`, `recv_with_timer` herhangi bir zamanlayıcı future kabul eder.

## Dosya Düzeni

- `src/lib.rs`: Modül bildirimleri, uç ve hata türlerinin yeniden dışa aktarımı, ayrıca `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` birleşik trait'leri.
- `src/error.rs`: Kanal operasyonu ve zaman aşımı hata türleri.
- `src/block_tx.rs`: Blocking gönderim ucu `Tx`, `MTx` ve `WeakTx`.
- `src/block_rx.rs`: Blocking alım ucu `Rx`, `MRx`, `WeakRx` ve iteratör görünümleri.
- `src/async_tx.rs`: Asenkron gönderim ucu `AsyncTx`, `MAsyncTx` ve sıfır kutulama gönderim future'u `SendFut`.
- `src/async_rx.rs`: Asenkron alım ucu `AsyncRx`, `MAsyncRx` ve sıfır kutulama alım future'u `RecvFut`.
- `src/local.rs`: Aynı işçi uçları `LocalTx`, `LocalRx` ve `!Send` future'lar `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: Tek üretici tek tüketici yapılandırıcısı, ayrıca `Ring`, `One`, `Seg` tür takma adları.
- `src/mpsc.rs`: Çok üreticili tek alıcılı oluşturucular ile `Ring`, `One`, `Seg`, `SegFifo` ve `Null` tür takma adları.
- `src/mpmc.rs`: Çok üreticili çok alıcılı oluşturucular ile `Ring`, `One`, `Seg`, `SegFifo` ve `Null` tür takma adları.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` statik tür tanımları.
- `src/shared.rs`: `ChanShared` çekirdek, 128 bayt önbellek satırıyla kuyruğu soğuk referans sayacından ayırır.
- `src/wait/`: Bekleme kayıt defteri `WaitReg`, engelleme düğümü `BlockNode`, geleceğe sabitlenebilen asenkron düğüm `WaitNode` ve satır içi `SingleWait`.
- `src/wait_multi.rs`: Çoklu bekleyen kayıt defteri `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` ve `SelectRx`; asenkron giriş ve slot içermesi.
- `src/typed.rs`: `Select`'in aynı tip kabuğu `TypedSelect` ve `TypedToken`; tip parametreleriyle alıcı tarafı derleme zamanında sabitlenir.
- `src/sel_state.rs`: `Select` ve `Multiplex`'in ortak kullandığı kilit içermeyen varış bitmap'i ve bekleme durumu.
- `src/mux.rs`: Ağırlıklı toplu boşaltma yapan `Multiplex`, `Mux` ve `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: Tek kullanımlık kanal `OneshotTx`, `OneshotRx` ve çekirdek havuzu `OneshotPool`.
- `src/null.rs`: Sıfır tamponlu kapatma yayın kuyruğu `NullQueue` ve `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` ve `WaitGuard`.
- `src/stream.rs`: Zamanlama yarış yardımcıları ve yeniden kullanılabilir `AsyncStream`, `AsyncSink` poll durumu.
- `src/rt.rs`: `rt` özelliği altındaki özel modül; `TrimSpare` ve boş blok geri kazanım kancasını sağlar, yalnızca crate kökünden `TrimSpare` dışa aktarılır.
- `src/ui_wake.rs`: `rt` özelliği altında tek kenar UI uyandırma kapısı `ChanUiGate`, [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) içindeki `SleepGate`'i yeniden kullanır.
- `src/spin_stat.rs`: `spin-stats` özelliği altındaki iş parçacığı yerel seçici sayım modülü (`Stats`, `take` ve `record_*`).
- `examples/basic.rs`: Blocking yönlendirme ve blocking'ten asenkrona dönüşümün tam demosu.
- `examples/typed_select.rs`: Aynı tür kanallar için `TypedSelect` blocking yönlendirme demosu.
- `examples/mem_audit.rs`: Boş kanalların kalıcı bellek kullanımını sayar; yapılandırma, tek gönderim ve boşaltma sonrası olmak üzere üç kalemda atama olaylarını raporlar.

## Kullanım ve Arayüz

Aşağıdaki tam örnek `examples/basic.rs`'a karşılık gelir:

```rust
//! Blocking ile asenkron karışık hio_chan, Select yönlendirmesi ve rt zaman aşımı demosu.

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
  // 1. Blocking MPSC ve işletim sistemi işleri arası çoklu kanal Select.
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

  // 2. Blocking üretici -> asenkron hio_exec alım ucu, 4KB zamanlama tekeri zaman aşımıyla.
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

Demo iki satır çıktırır: `blocking select received: ["alpha", "beta"]` (sıra, iki üretici işin tamamlanma sırasına bağlıdır) ve `hybrid async value: 42`. İkinci kısım için `rt` özelliğinin etkin olması gerekir.

### Yapılandırıcılar

`hio_chan::spsc`, `mpsc`, `mpmc` her biri aşağıdaki fonksiyonları dışa aktarır:

- `bounded_block(cap)`: Sınırlı halka, blocking gönderim ucu ve blocking alım ucu.
- `bounded_async(cap)`: Sınırlı halka, asenkron gönderim ucu ve asenkron alım ucu.
- `bounded_block_async(cap)`: Sınırlı halka, blocking gönderim ucu ve asenkron alım ucu.
- `bounded_async_block(cap)`: Sınırlı halka, asenkron gönderim ucu ve blocking alım ucu.
- `one_block()`, `one_async()`: Kapasitesi 1 devir kuyruğu.
- `unbounded_block()`, `unbounded_async()`: Sınırsız parçalı kuyruk.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: Sınırsız parçalı kuyruğun küresel FIFO varyantı (`SegFifo`), bilet numarasıyla tüm üreticiler arasında ve handle'ın işler arası taşınmasından sonra bile alım sırasını garanti eder; bedel, çok üreticinin tek bilet önbellek satırı paylaşmasıdır. `mpmc` ve `mpsc` ikisi de sağlar.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` ve `mpsc`'nin aynı işçi kanalları, `LocalTx` ve `LocalRx` döndürür.
- `mpsc` ve `mpmc`'de ayrıca `null_block()`, `null_async()` vardır: Kapatma yayın kanalı, `CloseHandle` ve alım ucu döndürür.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` ve `new::<F, S, R>()`: Özel `Flavor`'dan uç nokta oluşturur; `build_sc` her iki uçta uyandırma protokolünü zorlar.

Oluşturucular uç nokta çifti takma adlarını döndürür: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` ve `AsyncBlockPair<F>`; `spsc` ve `mpsc` için ayrıca aynı iş parçacığının `LocalPair<F>`'i vardır.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` ve `mpsc::unbounded_local_async()`'deki `Seg`, üretici işine göre bölümlenmiş sınırsız kuyruktur: Aynı üretici işi içindeki göndermeler katı FIFO'dur, farklı üreticiler arasında sıralama garantisi yoktur. Bölümleme işe göre handle'a göre değil; bu yüzden bir `MTx` veya `MAsyncTx` handle'ı başka bir işe taşındığında, o handle'ın daha önce gönderdiği mesajlar yeni işin gönderdiklerinden sonra görülebilir. İşler arası taşımada bile tek handle sırasını korumak gerekiyorsa, o handle'ı tek bir işte sabit gönderim yapacak şekilde kullanın veya gönderimleri kendiniz senkronize edin.

Küresel sıra gerekiyorsa `mpsc::unbounded_block_fifo()` veya `mpsc::unbounded_async_fifo()` (`SegFifo`) kullanın: Tek bilet zincirini korur, alıcı taraf tüm üreticilerin mesajlarını gönderim sırasına göre görür, handle işler arası taşınmaz bile sıralama bozulmaz; bedel, çok üreticinin her mesajda aynı bilet önbellek satırı için rekabet etmesidir, yerleşik geçiş hızı üretici sayısı arttıkça düşer. Geçiş hızı öncelikli ve yalnızca tek iş içi sıraya bağımlıysanız varsayılan `Seg` kullanın.

`mpmc::unbounded_block()`, `mpmc::unbounded_async()`'deki `Seg` de üretici işine göre bölümlenir: 16 bağımsız `MpmcSeg` şeridi, birden fazla üretici ve tüketiciyi ayrı ayrı işler; tüketiciler şeritler arasında sırayla tarar. Aynı üretici işi içinde FIFO, farklı üreticiler arasında sıralamasız; handle işler arası taşınmanın etkisi `mpsc` ile aynıdır. Tek handle işler arası sıra veya küresel bilet sırası gerekiyorsa `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`) kullanın; tek `tail`/`head` zincirine döner, bedel tüm işlerin aynı bilet satırı için rekabet etmesidir.

İki varsayılan `Seg`'in 16 şeridi gereksinime göre kurulur, her şerit yalnızca 1 / 2 yedek blok saklar; boş kanal kalıcı olarak yaklaşık 1.2 KB (MPSC) ve 0.9 KB (MPMC), tek şerit `SegFifo` yaklaşık 2.0 KB ve 1.4 KB (`u64` yük) tutar. Kullanılmayan şeritler mesaj bloğu ayırmaz; her üretici şeridi ilk göndermede kabuk kurar ve ilk bloğu ayırır (`u64` altında kabuk 512 bayt, blok 2072 / 1024 bayt). Tüketici `used` bitmap'ini tarar, tek üretici yüksek numaralı şeride düşse bile yalnızca bir şerit incelenir. Kanal çok, gönderme iş parçacığı azken `Ring` veya `SegFifo` tercih edin.

### Blocking Uçlar

`Tx`, `MTx` `try_send`, `send`, `send_timeout`, `send_batch` ve `send_batch_vec` sağlar; `Rx`, `MRx` `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` ve `iter` sağlar.

Her iki uçta da `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` durum sorguları vardır; `into_async` ile asenkron uca dönüşür. `MTx` ve `MRx`'in `downgrade`'ı `WeakTx`, `WeakRx` verir; zayıf handle, kanal yaşam süresini uzatmaz.

### Asenkron Uçlar

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` ile `send_with_timer`, `recv_with_timer` sağlar. `rt` etkinleştirildikten sonra ayrıca `send_timeout`, `recv_timeout`, `bind_ui_wake` ve `register_reclaim` mevcut. `MAsyncTx`, `MAsyncRx`'in `downgrade`'ı `WeakAsyncTx`, `WeakAsyncRx` verir; zayıf tutamaç kanal ömrünü uzatmaz.

`AsyncTx` ve `AsyncRx`, tek bekleme yuvası kayıt defteri kullanır; `send`, `recv` ve bunların zamanlama varyantları `&mut self`'i tek başına kullanır, bu nedenle aynı uç nokta yalnızca bir askıda future'a sahip olabilir; `MAsyncTx` ve `MAsyncRx` çoklu bekleyici kayıt defteri kullanır, yine de `&self` üzerinden eşzamanlı bekleme imkânı sağlar.

`AsyncStream` ve `AsyncSink`, oluşturma sırasında sırasıyla `AsyncRx` ve `AsyncTx`'i tek başına kullanır (`new(&mut rx)`, `new(&mut tx)`); bu sayede future durumunu çevrimler arası saklar ve select döngüsünün gönderme/alma işlemlerini tekrarlı çevrimlemesini sağlar.

### Aynı İşçi Kanalları

Her iki uç da aynı işçi kullanıldığında, uyandırma protokolünün barikatları yalnızca maliyettir. `spsc::bounded_local_async`, `mpsc::bounded_local_async` gibi yapılandırıcılar `LocalTx`, `LocalRx` döndürür; `PhantomData<Rc<()>>` uçları ve `send`, `recv` ürettiği future'ları `!Send` yapar, derleyici işler arası taşımayı reddeder, çekirdek buna göre `sc_fence`, `light_barrier` ve park kenar barikatlarını atlar.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Aynı işçi içinde doğrudan non-blocking gönderim/almak mümkün, dönüşümlü çalışmada asla askıya alınmaz.
tx.try_send(1).expect("boş yer var");
assert_eq!(rx.try_recv().expect("kuyruğa girdi"), 1);

// Halka doluyken send future uyandırmayı kaydeder, aynı işçinin karşı ucundan çıkışı bekler.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx`: `try_send`, `send`, `try_send_batch` ve durum sorguları sağlar; `LocalRx`: `try_recv`, `recv`, `try_recv_batch` ve durum sorguları sağlar. `mpsc`'in `LocalTx`'i aynı işçi içinde `clone` edilebilir, `spsc`'in klonlanamaz.

Aynı işçi uçlar, blocking gönderim/almı, `into_blocking`, zayıf handle, `Select` kaydı ve `register_reclaim` sağlamaz: Bu arayüzler çekirdeği başka işlere devreder veya işler arası sınırlar getirir, barikatsız önkoşulla çelişir.

### Uyandırma Protokolü

İş parçacıkları arası uç noktalar için Dekker kenarını kapatma konusunda iki yol vardır; oluşturma sırasında platform ve kapasiteye göre ikisinden biri seçilir (`shared::async_sc` / `shared::async_sc_bounded`); bloklayan ve asenkron uç noktalar aynı kuralı izler, yalnızca karma yapılandırmada bloklayan uç asimetrik olandan sabitlenir:

- Asimetrik: Sıcak yolda üretici yalnızca `light_barrier` yapar; Linux'ta `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (veya Windows) kayıtlıysa bu `compiler_fence` olur, yani mesaj başına sıfır donanım barikatı. Park tarafı bir kez süreç düzeyi `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`) öder.
- Simetrik SC: İki uç, yayınlama ile keşif arasında birer `fence(SeqCst)` çalıştırır, mesaj başına yaklaşık 7.5 ns; ancak park için süreç düzeyi yenileme gerektirmez.

Asimetrik çözüm, mesaj başına iki fence tasarruf eder; maliyet yalnızca gerçekten park olduğunda ortaya çıkar. Park oranı düşükken daha hızlıdır (işlenebilirlik senaryolarında −%25 −%44), ancak park yoğunken 1,5–1,6 kat geride kalır (kapasite 1 ping-pong biçimi). Bu nedenle sınırlı uçların varsayılan değeri: `cap <= ASYNC_SC_MAX_BOUND` (256) için SC, `cap > 256` ve sınırsız uçlar için platform varsayılanı asimetrik protokol; `Multiplex` her akışın kendi kapasitesine göre taraf seçer. `chan/rt_*_park` senaryoları `_asym` karşılaştırma satırı, `chan/rt_*_b100` senaryoları `_sc` karşılaştırma satırı taşır; `./tool/benchGuard.js` bu kuralın iki ucunu onların medyan oranlarıyla denetler.

### Yönlendirme

`Select::new(mode)` bir seçici oluşturur; `add`, `Result<usize, SelectError>` döndürür ve başarılı olduğunda yuva numarasını taşır; `remove` kaydını iptal eder, `active_cnt` ise kayıtlı kanalları sayar. Aynı alıcı uç nokta bir seçicide en fazla bir yuva işgal edebilir; tek bekleyicili (SPSC/MPSC) alıcılar aynı anda yalnızca bir seçiciye bağlanabilir; herhangi bir kısıtlamanın ihlali `SelectError::AlreadySelected` döndürür ve mevcut bağlama değişmeden kalır. Çoklu bekleyicili (MPMC) alıcılar birden fazla seçici tarafından paylaşılabilir. Bir seçici en fazla `sel_state::SLOT_CAP` yuva kaydeder; bu sınırı aşması durumunda `add` `SelectError::Full` döndürür; reddedilen `add` hazır bit haritasını değiştirmez ve kayıt maliyeti kayıtlı kanal sayısından bağımsızdır.

Blocking bekleme: `try_select`, `select`, `select_timeout` kullanılır; asenkron bekleme: `select_async`, `select_with_timer` kullanılır, `select_timeout_async` `rt` altında zamanlama tekerini yeniden kullanır. `SelectMode`'un `Rr`, `Rand`, `Bias` değerleri, çoklu kanal aynı anda hazır olduğunda tarama sırasını belirler.

`SelectToken::slot_idx` slot numarasını okur, `recv` ilgili alıcı uctan mesajı alır; token tüketilmeden yıkımlanırsa önceden ayrılmış slot serbest bırakılır.

`state`, seçici ile ilgili kanallar arasında paylaşılan `sel_state::SelState`'i döndürür; seçici kendisi iş parçacıkları arası olmadığından diğer iş parçacıkları bu yapıyı bekleme durumunu gözlemlemek için (`is_waiting_sc`) kullanabilir.

Birden fazla alıcı türü aynıysa `TypedSelect` kullanılabilir: İmzada alıcı türünü sabitler ve çalışma zamanında `SelectMode::Rr` üzerinden çalışan bir `Select` olur; yuvalar, bit haritaları, aynı tür taraması ve uyanma protokolü tamamen aynıdır. Tür parametresi yalnızca derleme zamanında farklı türdeki alıcıları reddeder. Arayüz `Select` ile aynıdır: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; `rt` altında ayrıca `select_timeout_async` bulunur. `TypedToken::slot_idx` yuvayı verir, `recv(&R)` mesajı alır.

Aşağıdaki demo `examples/typed_select.rs`'a karşılık gelir:

```rust
//! Aynı türdeki kanallarda türü sabitlenmiş `TypedSelect` kullanımını gösterir.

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

`Multiplex::new()` izomorf çoklu akış çoklayıcısı oluşturur; `bounded_tx`, `bounded_tx_with_weight` gönderim uçlarını bağlar ve `MTx` döndürür. Blocking boşaltma: `try_recv`, `recv`, `recv_timeout`; asenkron boşaltma: `recv_async`, `recv_with_timer`; `recv_timeout_async` `rt` altında zamanlama tekerini yeniden kullanır. Her kanal her turda en fazla ağırlık sayısı mesaj boşaltır; `DEFAULT_WEIGHT` 128'dir.

### Tek Kullanımlık Kanallar

`oneshot::channel()` bir `(OneshotTx, OneshotRx)` döndürür. Gönderici `send(self, val)` yalnızca bir kez çağrılabilir; alıcı `try_recv`, `recv` ve `recv_timeout` ile bloklayarak okur, ayrıca doğrudan bir `Future` olarak kullanılabilir veya asenkron bekleme için `recv_with_timer` çağrılabilir. `rt` etkinleştirildiğinde `recv_timeout_async` ve `bind_ui_wake` sağlanır.

`OneshotPool::new(cap)`, en fazla `cap` çekirdeği önbellekte tutar; `channel()` çekirdek alır ve tamamlanınca geri verir, sonraki istekler öncelikle önbellekteki çekirdekleri yeniden kullanır.

### Kapatma Yayını

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` `CloseHandle` ve alım ucu döndürür.

`CloseHandle` klonlanabilir; `tx_cnt` kalan tutamak sayısını döndürür, `close` mevcut tutamacı açıkça tüketir; gönderici tutamacının `is_closed` metodu, tüm alıcı uç noktaların çıkıp çıkmadığını bildirir. Son tutamak serbest bırakıldığında alıcı tarafın `recv` metodu bir kapatma hatası ile döner.

### Bekleme Grupları

`WaitGroup::new`, `with_data` ve `with_threshold` bekleme grupları oluşturur; `guard` bir `WaitGuard` türetir, koruyucu ayrılırken sayacı bir azaltır; `set_threshold` uyanma eşiğini dinamik olarak ayarlar; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` ve `wait_async` sorgulama ve bekleme işlemlerini gerçekleştirir. `rt` etkinleştirildiğinde ayrıca `bind_ui_wake` bulunur.

`InlineWaitGroup`, sabit generics ile eşiği verir; `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` sağlar, kendisi yapı içine gömülebilir.

### Bellek Ölçümü

`examples/mem_audit.rs` sayaçlı ayırıcı kurar, her kanal türü için üç hassas yığın atama olayını yazdırır: yapılandırmadan sonra, tek mesaj gönderimden sonra, boşaltma sonrası hâlâ tutulan yedek bloklar.

```sh
cargo run -p hio_chan --example mem_audit
```

Satır içi kısımlar ayrıca `size_of` ile ayrı yazdırılır. Sınırlı halkalar ve mesaj blokları yığın kısmı ağırlıklıdır; handle'lar ve bölüm şerit dizileri satır içi kısım ağırlıklıdır.

### Birleşik Operasyonlar ve Hatalar

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`, generics kodun aynı tür uçları birleşik olarak işlemesini sağlar.

Hatalar operasyona göre ayrılır: `TrySendErr`'de `Full`, `Closed`; `SendErr` alıcı tarafın tamamının kapandığını gösterir; `SendTimeoutErr`'de `Timeout`, `Closed`; `TryRecvErr`'de `Empty`, `Closed`; `RecvErr` gönderici tarafın tamamının kapandığını gösterir; `RecvTimeoutErr`'de `Timeout`, `Closed`. Gönderim hatası olan tüm hatalar `into_inner` ile mesajı geri alabilir.

## Performans Değerlendirme Detayları

${ ./bench/detail.md }
