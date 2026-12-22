# hio_mesh

hio çalışma zamanı için çekirler arası iletişim katmanı; ortak bellek çok çekirdekli ve iş parçacığına bağlı çalışma zamanlarına yöneliktir. Her çekirdek çifti için yönlü tek üretici tek tüketici bir kanal, her çekirdek için harici üreticilerin eşzamanlı yazma yapabildiği bir gelen kutusu ve çekirler arası uyandırmayı koordine eden bir uyku kenarı sürdürür

Kanallar ve gelen kutuların üzerine üç alt sistem sunulur: `SockDispatcher`, dinleme tarafında alınan bağlanmamış soketleri yük dağıtımına göre çekirdeklere dağıtır; `SpawnHub`, çekirdek başına gelen kutular oluşturur ve bunları worker ile client olarak ayırır; `SpawnClient::spawn_on`, `!Send` future'ları belirtilen çekirdeğe ileterek orada yürütür; `Sharded<T>`, her çekirdek için özel bir iş parçacığında bir `!Send` hizmet örneği barındırır ve çekirdekler arası çağrı giriş noktaları sağlar. `Sharded`, her parçanın içindeki `SpawnInbox` ve uyandırma yuvası `WakeSlot`'u doğrudan kullanır; `SpawnHub` veya `WakeMatrix` üzerinden geçmez. Bu yollar yalnızca sahipliği aktarır, görev durumunu paylaşmaz.

## Temel Özellikler

- Tembel atanmış yönlü SPSC matrisi: `MeshSpscMatrix::new(core_cnt, ring_cap)` yalnızca `core_cnt²` adet `CachePad<LazySpscRing<T>>` başlığı ayırır, slot dizileri ilk yazımda ayrılır. İletişim kurulmamış yönlü çiftler ve kullanılmamış çaprazal elemanlar slot belleği işgal etmez. `CachePad`, x86_64 ve aarch64 üzerinde 128 bayt hizalıdır; komşu yönlü çiftler arasında önbellek satırı çakışması olmaz. Matris `!Sync`'tür, `split` çekirdek başına benzersiz bir `CoreEndpoint` çıkarır; uçlar `Send` ama `!Sync`'tir, böylece her halka yalnızca tek üretici ve tek tüketici iş parçacığıyla çalışması garanti edilir.
- Bölümlenmiş kutusuz MPSC gelen kutusu: `MpscInbox<T>`, değerleri doğrudan `hio_queue::MpscSeg<T>` ile saklar; ilk kuyruğa eklemeden önce bellek tahsis etmez, istikrarlı akışta 64 yuvalık blokları yeniden kullanır ve iki yedek blok tutar, böylece her mesaj için ayrı bir kutu oluşturulmaz. Kuyruğa ekleme sırasında önce `pending_cnt.fetch_add(1, Release)` yapılır, ardından değer yazılır; uyku kenarındaki yeniden denetim, yayınlanmakta olan öğeyi kaçırmaz. `try_pop` öğeyi aldıktan sonra `fetch_sub(1, Release)` uygular; yer tutulmuş ancak henüz yayınlanmamış bir öğeyle karşılaşınca boşta dönmek yerine geri çekilir, `trim_spare` ile yedek bloklar iade edilebilir. Üretici tutamacı `MpscPush<'_, T>` ve `InboxTx<T>`, birden çok üreticinin ortak yazmasına olanak tanımak için `Sync` uygular; `InboxRx<T>` ve `MpscInbox`, tek baytlık kilitsiz uyandırma yuvası `InboxWaker` aracılığıyla sıfır anketlemeli `recv_async` ve `drain_async` sağlar.
- Uyku kenarı uyandırma: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` dört durumuyla tarafları koordine eder, durum makinesi `hio_queue::SleepGate`'i yeniden kullanır ve çalıştırıcı ile diğer hio bileşenleriyle aynı Dekker kenarını kapatır. Üretici önce mesajı yayımlar, `light_barrier` çalıştırıp durumu okur; yalnızca `CORE_SLEEPING -> CORE_PENDING` bu dar kenar `RemoteWake` çağrısı yapıp çekirdeğe girer, arka uç kabul ettikten sonra `CORE_NOTIFIED` konur. `CORE_PENDING` durumuna takılan üretici bu devralmanın tamamlanmasını bekler, ulaşılmamış devralmayı bildirilmiş saymaz; uyandırma başarısız olursa kenar `CORE_SLEEPING` durumuna geri döner, sonraki üretici (veya çağırıcı yeniden denemesi) uyandırmayı yeniden başlatır. Tüketici `prepare_sleep` önce uyku durumuna geçer (bu işlem tüm işlem yazma tamponlarını yeniler), ardından kuyruğu yeniden denetler, gerçekten iş yoksa askıya alınmasına izin verir; askıdan döndükten sonra `finish_sleep` çağrılır. `WakeMatrix<R>` her çekirdek için bağımsız bir önbellek satırı hizalı kapı saklar, `new` ile bağımsız olarak kurulabilir veya `new_with_state` ile çalıştırıcının `CoreState`'ini paylaşabilir
- Uzak `!Send` future yürütme: `SpawnClient::spawn_on`'un kısıtlamaları `F: AsyncFnOnce() -> T + Send + 'static` ve `T: Send + 'static`'dir; kaplama ortamı ve çıktı iş parçacıkları arasında aktarılmalıdır. Hedef çekirdekte oluşturulan future `!Send` olabilir; `Rc`, `Cell` veya `RefCell` tutabilir. Hedef çekirdek, iş parçacığı `CoreContext`'e girdikten sonra kaplamayı yürütür ve future'ı `try_spawn_local` ile zamanlar; panic yakalanarak `MeshError::TaskPanicked`'e dönüştürülür. Sonuç `RemoteJoinHandle<T>` üzerinden döndürülür; bu tutamak, `hio_queue::Oneshot` tabanlı kilitsiz tek değerli kanala dayanır, hedef çekirdek sonucu yayımlarken kilit almaz ve sonuç orijinal çekirdekte, üçüncü bir çekirdekte veya harici bir yürütücüde beklenebilir. Tutamacın atılması yalnızca beklemeyi sonlandırır, görevi iptal etmez. Görev önce kuyruğa eklenir, ardından uyandırılır; bu nedenle `spawn_on` `(RemoteJoinHandle<T>, Result<()>)` döndürür: dış katman yalnızca kuyruğa eklenmemiş durumu belirtir, iç katman kuyruğa eklenmiş görevin uyandırma sonucunu bildirir. Uyandırma başarısız olursa `MeshError::WakeFailed` döndürülür; görev hâlâ gelen kutusundadır ve tutamak geçerliliğini korur. Çağıran taraf `SpawnClient::notify` ile uyandırmayı yeniden deneyebilir ve tutamağı normal şekilde await ederek sonucu alabilir; görevin tekrar iletilmesine gerek yoktur ve sonuç kaybolmaz.
- Simetrik parçalama kapsayıcısı: `Sharded<T>`, her çekirdek için özel bir iş parçacığında bir `!Send` hizmet örneği oluşturur; `invoke_on` / `invoke_on_all` / `map_reduce` çekirdekler arası çağrı yapar ve sonuçları birleştirir, `stop` önce görevleri boşaltır ardından tek tek geri alır. `invoke_on` yalnızca bir kez uyandırma gönderir: görev ilgili parçanın `SpawnInbox`'una yazıldıktan sonra parçanın kendi kök uyandırıcısı hem hedef Future'ı işaretler hem de döngüyü uyandırır. Parça döngüsü ve durdurma sinyali aynı dahili kilitsiz uyandırma yuvası `WakeSlot`'u paylaşır; eski uyandırıcı değiştirilirken yalnızca eski kutu emeklilik zincirine eklenir, serbest bırakma yuva yok edilene kadar ertelenir. Başlatma giriş noktaları üç seviyededir: `start_with` birim parametreyle başlatır, `start_with_arg` çekirdek başına parametre alır, `start_with_enter` sürücü kurulduktan sonra iş parçacığıyla birlikte sonlanana kadar kalan bir giriş koruyucusu kurarak `init` ve tüm çağrıları kapsar; `start_with_enter_tick` parça yürütücüsünün çağıran tarafın çalışma zamanındaki zamanlayıcı ölçeğini kullanmasını sağlar. `core_cnt`, `stop` ve `stop_blocking` sırasıyla parça sayısını ve asenkron ya da senkron kapatmayı sorgular.
- Soket dağıtımı: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` çekirdek sayısını, halka kapasitesini, uyandırma matrisini ve seçim politikasını sabitler; `split` her çekirdek için bir `SockCorePort`, paylaşılan bir `Arc<CoreLoadTable>` ve bir `Arc<WakeMatrix<R>>` döndürür. `CoreLoadTable`, çekirdek başına bir önbellek satırı hizalı `AtomicU32` içerir; `SelectPolicy::PowerOfTwo` yalnızca iki gevşek okuma yaparak sabit sürede hedefi seçer, `RoundRobin` porta özel bir imleç kullanır, `LeastLoaded` doğrusal tarama yapar; rastgelelik kaynağı `fastrand::Rng` olup tohumu çağırıcı tarafından sağlanır. Her dağıtım öncesinde hedef yük yuvası `OwnedConnGuard::acquire` ile işgal edilir; halka doluysa, işlem iptal edilirse veya kapatılırsa zarf yok edilirken otomatik olarak geri alınır. Hedef çekirdek `try_recv_from` veya `drain_inbox` aracılığıyla `AdoptedSock<S>` alır; soket hayatta kaldığı sürece yük sayacı korunur, koruyucu serbest bırakıldıktan sonra ilgili çekirdeğin sayacı bir azalır ve başka bağlantı kalmadığında sıfırlanır. `dispatch_to` doğrudan belirtilen çekirdeğe teslimat yapar, `try_recv_envelope_from` koruyucuyla birlikte `SockEnvelope<S>` alır; `new_from_remote_li` her çekirdeğin uyandırma tutamacını kullanarak doğrudan bir dağıtıcı oluşturur, `load_table` / `wake_gate` / `has_pending` iş parçacıklarının sorgulamasına olanak tanır.

## Dosya Düzeni

- `src/lib.rs`: Modül bildirimleri, crate kök yeniden dışa aktarma, crate düzeyi belgelendirme ve genel lint kısıtları.
- `src/error.rs`: `MeshError` başarısız dalları ve `Result<T>` takma adı.
- `src/spsc.rs`: `MeshSpscMatrix` ve çekirdek başına uç `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ve üretici sapı `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` dört durum kenarı ve `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` ve `hio_queue::Oneshot` tabanlı `RemoteJoinHandle`.
- `src/sharded/`: `Sharded<T>` simetrik parçalama kapsayıcısıdır; her parçanın gelen kutusunu, uyandırma yuvasını, başlatma el sıkışmasını, durdurma sinyalini ve iş parçacığı yaşam döngüsünü içerir. İş parçacığı yığınının alt sınırı çalışma zamanıyla tutarlıdır.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ve `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` future'ü uzaktan çalıştırma ve çekirdek başına soket dağıtımının tam örneği.

## Kullanım ve Arayüz

Aşağıdaki tam çalıştırılabilir örnek, `examples/spawn_dispatch.rs` dosyasına karşılık gelir:

```rust
//! Çalışan çekirdekte `!Send` future çalıştır ve mesh çekirdekleri arasında soket dağıt.

#![expect(
  clippy::disallowed_methods,
  reason = "the example dispatches with real threads and a std mpsc channel"
)]
use std::{
  cell::Cell,
  error::Error,
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::{IoResult, RemoteWake};

/// Uzaktan türetilmiş çalışan çekirdeği kabul eder.
const SPAWN_CORE: usize = 0;

/// Dağıtıcıya teslim edilen soket sayısı.
const CONN_CNT: usize = 16;

/// Dağıtıcının kapsadığı çekirdek sayısı.
const CORE_CNT: usize = 3;

/// Halka kapasitesi: her dağıtılan soket sığabilir, kuyruk dolması nedeniyle geri alma olmaz.
const RING_CAP: usize = CONN_CNT;

/// Her turda çalışan iş parçacığının işlediği iş ve görev bütçesi.
const BUDGET: usize = 32;

/// Doğrusal soketi taklit et: `Copy` değil, bu yüzden dağıtım sırasında gerçek tanımlayıcılar gibi taşınır.
struct MockUnboundSock {
  /// Dosya tanımlayıcısı yerine benzersiz kimlik.
  fd_id: usize,
}

/// Soket kimliğinden türetilmiş deterministik karşı taraf adresi.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Sınırsız kanala dayanan uyandırma tutamaçı.
///
/// Uyku yeniden denetimi ile askı arasında gönderilen uyandırmalar kuyrukta kalır, bu yüzden
/// çalışan iş parçacığı zaten gerçekleşmiş bir bildirime takılmaz.
#[derive(Clone)]
struct ParkWake {
  /// Askıdaki çalışan iş parçacığını uykur.
  tx: Sender<()>,
}

impl ParkWake {
  /// Çalışan iş parçacığının tuttuğu alıcı tarafı ve karşı tutamaç oluşturur.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Asla askıya almayan çekirdekler için tutamaç oluşturur.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Bekleyen iş parçacığını askıdan kurtaran yerel görev uyandırıcısı.
struct ThreadWake {
  /// `block_on` içinde takılan iş parçacığı.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Çağıran iş parçacığında `fut`'u tamamlanana kadar sürer.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Tek bir çekirdek için türetilmiş işleri ve yerel görevleri `stop` kurulana kadar boşaltır.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` önce kuyruktaki işleri çalıştırır, sonra uyku kapısının tüm bariyeri altında
    // gelen kutusunu ve yerel kuyruğu yeniden denetler, ardından askıya almayı izin verir.
    let may_park = worker.run_step(BUDGET, || ctx.has_queued());
    ctx.drive_budget(BUDGET);
    if may_park {
      if !ctx.has_queued() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep();
    }
  }
}

/// `SPAWN_CORE` üzerinde `!Send` future çalıştır ve sonucu bekle.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // İç katman sonucu, kuyruğa alınmış görevlerin uyandırma sonucunu bildirir; uyandırmanın yeniden denenmesi gerekse bile tutamak geçerliliğini korur.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // İki `Rc<Cell>` yerel değişken bu future'ı `!Send` yapar; ikisi de yalnızca
      // çalışan çekirdekte oluşturulur ve kullanılır, asla çağıran iş parçacığında değil.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Askıdaki çalışan iş parçacığını bırak, döngüsünün durma bayrağını görmesini sağla.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// İkinci dereceden rastgele seçimle taklit soket dağıt ve yük serbest bırakmayı denetle.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Çekirdek 0 kabul edici rolünde: her soket ikinci dereceden rastgele
  // politikayla seçilir ve hedef çekirdeğin yönlü halkası üzerinden taşınır.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Her port kendi çekirdeğine gelen soketleri boşaltır.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Kabul edilen soketleri atarak tüm koruyucuları serbest bırakır ve yük tablosunu sıfırlar.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Tasarım Arka Planı

Çekirler arası iletişimde yaygın iki yaklaşım vardır: küresel bir kuyruk paylaşmak veya her çekirdek çifti için bağımsız bir kanal oluşturmak. Küresel kuyruk küresel eşitleme gerektirir, çekirdek arttıkça rekabet ağırlaşır; bağımsız kanallar rekabeti tek çekirdek çifti arasında sınırlar, ancak `core_cnt²` halkanın slot belleği gerçek iletişim hacminden çok daha fazla olabilir. `hio_mesh` bağımsız kanalların kilitlenmemiş doğasını korur, aynı zamanda slot ayırımını ilk yazmaya erteler: sabit maliyet yalnızca `core_cnt²` halka başlığı ve `core_cnt` uyandırma kapısıdır, gerçek maliyet etkin yönlü çiftlerle artar. Boşta çekirdek çiftleri ne slot ayırır ne de önbellek satırı rekabeti yaratır

Uyku kenarı tasarımı taraflar arasındaki maliyet asimetrisine yöneliktir. Üretici her mesajda yalnızca bir `light_barrier` ve bir durum okuma yapar; `CORE_RUNNING` veya `CORE_NOTIFIED` hedefleri sistem çağrısı tetiklemez; tüketici her askıda yalnızca bir `heavy_barrier` çalıştırır ve uyku durumuna geçişten sonraki kuyruk yeniden denetimi ile kayıp uyandırma penceresini kapatır. Yalnızca `CORE_SLEEPING` durumundan `CORE_PENDING`'e devralan üretici arka uç uyandırmayı çağırır, arka uç kabul ettikten sonra `CORE_NOTIFIED` yayımlar; başarısız olursa `CORE_SLEEPING`'e geri döner, sonraki üreticilerin bildirimleri bu uyandırmayı yeniden başlatır. `CORE_PENDING` durumundaki devam eden devralmaya takılan üretici tamamlanana kadar bekler, böylece «devralınmış ama asla ulaştırılmamış» durum bildirilmiş sayılan bir kenar oluşmaz. Kapılar çekirdek bazında bağımsız önbellek satırında doldurulur, bir üreticinin bildirimi komşu çekirdeklerin uyku durumunu geçersiz kılmaz

Soket yerleştirme, ikili rastgele seçim kullanır: her seferinde yalnızca iki çekirdeğin gevşek sayaçları okunur ve daha hafif olanı seçilir; küresel kilit gerekmez, tüm çekirdeklerin atomik anlık görüntüsü de gerekmez. `CoreLoadTable` sayaçları birbirinden bağımsızdır; seçim sonucu yalnızca yerleştirme ipucudur, senkronizasyon noktası değildir. Gerçek doğruluk `OwnedConnGuard` tarafından garanti edilir; halka dolu, iptal ya da kapatma durumunda zarfın yıkımıyla tam olarak bir kaplama geri alınır. Seçici durumu porta bağlı olarak kendi çekirdeğinde kalır; `PowerOfTwo` ve `RoundRobin` sabit süredir, `LeastLoaded` doğrusal taramadır.
