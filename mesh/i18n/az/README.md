# hio_mesh

hio iş vaxtı nüvələr-arası kommunikasiya qatı, paylaşılan yaddaşlı çoxnüvəli və hərifə bağlanmış iş vaxtı mühitləri üçün nəzərdə tutulub. Hər nüvə cütü üçün istiqamətlı tək istehsalçı-tək istehlakçı kanalı saxlayır, hər nüvə üçün xarici istehsalçıların eyni vaxtda yazıya biləcəyi giriş qutusu saxlayır və nüvələr-arası oyaqdanmağı yuxu kənarı ilə koordine edir。

Kanal və qutuların üzərində üç alt sistem təqdim olunur: `SockDispatcher` dinləmə tərəfindən alınan bağlanmamış soketləri yükə görə müxtəlif nüvələrə paylayır; `SpawnHub` nüvələr üzrə qutular yaradır və onları worker və client hissələrinə bölür, `SpawnClient::spawn_on` isə `!Send` future-larını göstərilən nüvəyə icra üçün göndərir; `Sharded<T>` hər nüvə üçün ayrıca treddə bir `!Send` xidmət nümunəsini saxlayır və nüvələr arası çağırış girişləri təmin edir. `Sharded` hər bölmə daxilindəki `SpawnInbox` və oyanma yuvası `WakeSlot`-dan birbaşa istifadə edir, `SpawnHub` və ya `WakeMatrix` vasitəsilə keçmir. Bu yollar yalnız mülkiyyəti ötürür, tapşırıq vəziyyətini paylaşmır.

## Əsas xüsusiyyətlər

- Lənə ayrılma istiqamətli SPSC matrisi: `MeshSpscMatrix::new(core_cnt, ring_cap)` yalnız `core_cnt²` ədəd `CachePad<LazySpscRing<T>>` başlığını ayrıdır, sahə massivləri ilk yazı zamanı ayrılır. Rabitə qurulmamış istiqamətli cütlər və istifadə olunmayan diaqonal sahə yaddaşını tutmur. `CachePad` x86_64 və aarch64-da 128 bayta əlverişlidir, qonşu istiqamətli cütlər keş sətirləri üçün mübahisə aparmır. Matris `!Sync`-dir, `split` hər nüvə üçün tək `CoreEndpoint` kənarını kəsir; kənar `Send`-dir, lakin `!Sync`, bu, hər halqada yalnız bir istehsalçı iş parçacığı və bir istehlakçı iş parçacığı olduğunu təmin edir.
- Segmental qutusuysız MPSC qəbul qutusu: `MpscInbox<T>` dəyərləri birbaşa `hio_queue::MpscSeg<T>` ilə saxlayır; ilk növbəyə əlavədən əvvəl ayırma aparılmır, sabit axın 64 yuvalı bloklar üzərindən təkrar istifadə olunur və iki ehtiyat blok saxlanılır, artıq hər mesaj ayrıca qutuya yığılmır. Növbəyə əlavə zamanı əvvəlcə `pending_cnt.fetch_add(1, Release)` icra olunur, sonra dəyər yazılır; yuxu sərhədində yenidən yoxlama yayımlanmaqda olan elementləri qaçırmır; `try_pop` çıxardıqdan sonra `fetch_sub(1, Release)` icra edir, yer tutan, lakin hələ yayımlanmamış elementlərlə qarşılaşdıqda boş dövrə etmək əvəzinə geri çəkilir, `trim_spare` ehtiyat blokları geri qaytara bilər. İstehsalçı tutacaqları `MpscPush<'_, T>` və `InboxTx<T>` çoxsaylı istehsalçının paylaşma yazısını dəstəkləmək üçün `Sync`-i həyata keçirir; `InboxRx<T>` və `MpscInbox` isə tək bayt kilidsiz oyanma yuvası `InboxWaker` vasitəsilə sıfır sorğulu `recv_async` və `drain_async` təmin edir.
- Yuxu kənarı oyaqdanma: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` dörd vəziyyətlə hər iki tərəfi koordine edir, vəziyyət avtomatı `hio_queue::SleepGate`-i yenidən istifadə edir, icraçı və digər hio komponentləri ilə eyni Dekker kənarını bağlayır. İstehsalçı əvvəl mesajı dərc edir, `light_barrier` icra etdikdən sonra vəziyyəti oxuyur; yalnız `CORE_SLEEPING -> CORE_PENDING` bu dar kənarıdır ki, `RemoteWake` çağırməsi ilə nüvəyə daxil olur, backend qəbul etdikdən sonra `CORE_NOTIFIED` qoyulur. `CORE_PENDING`-ə toqquşan istehsalçı bu təsdiqləmənin bəyan olunmasını gözləyir, çatdırılmamış təsdiqləməni «bildirilib» kimi qəbul etmir; oyaqdanma uğursuz olsa, kənar `CORE_SLEEPING`-ə qaytarılır, növbəti istehsalçı (və ya çağıranın təkrar cəhdı) oyaqdanmanı yenidən başlatır. İstehlakçı `prepare_sleep` əvvəl yuxu vəziyyətinə keçir (bu əməliyyat öz təbiətində bütün proses yazı buferi təmizləməni daxildir), sonra növbəni yenidən yoxlayır, yalnız həqiqətən iş yoxdursa asılma icazə olunur; asılma qayıtdıqdan sonra `finish_sleep` çağırılır. `WakeMatrix<R>` hər nüvə üçün müstəqil keş sətiri hizalanmış qapı saxlayır, `new` ilə müstəqil vəziyyət qura və ya `new_with_state` ilə icraçının `CoreState`-ini paylaşa bilər。
- Uzaqdan `!Send` future-nin icrasını həyata keçirmək: `SpawnClient::spawn_on`-un məhdudiyyətləri `F: AsyncFnOnce() -> T + Send + 'static` və `T: Send + 'static` şəklindədir; klyozanın mühiti və çıxışı treddlər arasında keçid etməlidir. Klyozanın hədəf nüvədə qurduğu future `!Send` ola bilər, `Rc`, `Cell`, `RefCell` saxlaya bilər. Hədəf nüvə treddin `CoreContext`-ə daxil olmasından sonra klyozanı icra edib future-ni `try_spawn_local` vasitəsilə planlaşdırır; panic tutulub `MeshError::TaskPanicked`-ə çevrilir. Nəticə `RemoteJoinHandle<T>` vasitəsilə qaytarılır; bu handle `hio_queue::Oneshot` əsasında qurulmuş kilidsiz, bir dəyərli kanaldır. Hədəf nüvə nəticəni yayarkən kilidlənmir; gözləməni ilkin nüvədə, üçüncü nüvədə və ya xarici icraçıda aparmaq mümkündür. Handle-in atılması yalnız gözləməni dayandırır, tapşırığı ləğv etmir. Tapşırıq əvvəl növbəyə salınır, sonra oyanadılır; buna görə `spawn_on` `(RemoteJoinHandle<T>, Result<()>)` qaytarır: xarici hissə yalnız növbəyə salınmadığını bildirir, daxili hissə isə artıq növbəyə salınmış tapşırığın oyanma nəticəsini göstərir. Oyanma uğursuz olarsa `MeshError::WakeFailed` qaytarılır; tapşırıq hələ də qəbuledici yastıqda qalır, handle isə etibarlılığını saxlayır. Çağıran tərəf `SpawnClient::notify` vasitəsilə oyanmanı təkrar cəhd etdikdən sonra handle-i əvvəlki kimi `await` edib nəticəni ala bilər; tapşırığı təkrar göndərməyə və ya nəticənin itirilməsindən narahat olmağa ehtiyac yoxdur.
- Simmetrik parçalanma konteyneri: `Sharded<T>` hər nüvə üçün rəsmi treddə bir `!Send` xidmət instansını qurur; `invoke_on` / `invoke_on_all` / `map_reduce` nüvələr arası çağırış aparıb nəticələri birləşdirir, `stop` isə əvvəlcə tapşırıqları boşaldıb sonra onları tədricən geri qaytarır. `invoke_on` yalnız bir dəfə oyanatma göndərir: tapşırıq həmin parçanın `SpawnInbox` yaddaşına yazıldıqdan sonra parçanın öz kök oyanadıcısı hədəf Future-u işarələyərək dövrü oyanadır; parça dövrü ilə dayandırma siqnalı eyni daxili kilidsiz oyanatma yuvası olan `WakeSlot`-u ortaq istifadə edir. Köhnə oyanadıcının əvəzinə yenisi qoyularkən köhnə qutu yalnız təqaüd zəncirinə asılır, yuva destruktorda sərbəst buraxılır. Başlanğıc giriş nöqtələri üç səviyyəlidir: `start_with` vahid parametr ilə başlanır, `start_with_arg` hər nüvə üçün parametr qəbul edir, `start_with_enter` sürücü qurulduqdan sonra iş treddi ilə birlikdə çıxışadək qalan bir giriş qoruyucusu quraşdıraraq `init`-i və bütün çağırışları əhatə edir; `start_with_enter_tick` parça icraçısının çağırış tərəfinin iş vaxtı zamanlayıcı miqyasından istifadə etməsini təmin edir. `core_cnt`, `stop` və `stop_blocking` müvafiq olaraq parça sayını, asinxron və ya sinxron bağlanmanı sorğulayır.
- Soket paylanması: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` nüvə sayını, halqa tutumunu, oyanatma matrisini və seçim strategiyasını sabitləyir; `split` hər nüvəyə bir `SockCorePort`, ortaq `Arc<CoreLoadTable>` və `Arc<WakeMatrix<R>>` verir. `CoreLoadTable` hər nüvə üçün keş xətti hizalanmış bir `AtomicU32` saxlayır; `SelectPolicy::PowerOfTwo` yalnız iki zəif oxuma apararaq sabit vaxtda hədəfi seçir, `RoundRobin` porta məxsus sayğacdır, `LeastLoaded` xətti axtarış aparır; təsadüfi mənbə `fastrand::Rng`-dir, toxumu çağırış tərəfi verir. Hər paylanmada əvvəlcə `OwnedConnGuard::acquire` hədəf yük yuvasını tutur; halqa dolduqda, ləğv edildikdə və ya bağlandıqda konvert destruktorda avtomatik geri götürülür. Hədəf nüvə `try_recv_from` və ya `drain_inbox` vasitəsilə `AdoptedSock<S>` alır; soket mövcud olduğu müddətdə yük sayı saxlanılır, qoruyucu sərbəst buraxıldıqdan sonra həmin nüvənin sayı bir azalır, başqa qoşulma olmadıqda sıfırlanır. `dispatch_to` birbaşa göstərilən nüvəyə çatdırır, `try_recv_envelope_from` qoruyucu ilə birlikdə `SockEnvelope<S>`-i geri alır; `new_from_remote_li` hər nüvənin oyanatma tutucusundan istifadə edərək birbaşa paylayıcı yaradır, `load_table` / `wake_gate` / `has_pending` isə iş treddinin sorğusu üçün xidmət edir.

## Fayl yerləşdirməsi

- `src/lib.rs`: modul bəyanları, crate kök yenidən ixracı, crate səviyyəli sənədləşmə və global lint məhdudiyyətləri.
- `src/error.rs`: `MeshError`-ın hər uğursuzluq qolu və `Result<T>` alias-ı.
- `src/spsc.rs`: `MeshSpscMatrix` və hər nüvə üçün `CoreEndpoint` kənarı.
- `src/mpsc.rs`: `MpscInbox` və istehsalçı tutması `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` dörd vəziyyətli kənar və `WakeMatrix`。
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` və `hio_queue::Oneshot` əsaslanan `RemoteJoinHandle`。
- `src/sharded/`: `Sharded<T>` simmetrik parçalanma konteyneridir; hər parçanın daxilolma qutusu, oyanatma yuvası, başlanğıc əl-sıxışması, dayandırma siqnalı və iş treddinin ömrünü əhatə edir; iş treddinin yığa alt həddi iş vaxtı (runtime) ilə eynidir.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` və `SelectPolicy`.
- `examples/spawn_dispatch.rs`: uzaqdan `!Send` future icrası və nüvə üzrə socket paylamasının tam nümayişi.

## İstifadə və interfeys

Aşağıdakı tam icra oluna bilən nümunə `examples/spawn_dispatch.rs`-ə uyğundur:

```rust
//! İş nüvəsində `!Send` future icra etmək və mesh nüvələri arasında soketləri paylamaq。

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

/// Uzaqdan yaradılmış iş nüvəsini qəbul etmək。
const SPAWN_CORE: usize = 0;

/// Paylayıcıya verilən soket sayı。
const CONN_CNT: usize = 16;

/// Paylayıcının əhatə etdiyi nüvə sayı。
const CORE_CNT: usize = 3;

/// Halqa tutumu: hər paylanmış soket yerləşə bilir, növbə dolması səbəbindən geri çəkilmə baş vermir。
const RING_CAP: usize = CONN_CNT;

/// Hər turda iş hərfinin işlədiyi əməliyyat və tapşırıq büdcəsi。
const BUDGET: usize = 32;

/// Xətti soketi modelləşdirmək: `Copy` deyil, ona görə paylananda real descriptor kimi köçürülür。
struct MockUnboundSock {
  /// Fayl descriptorunun yerinə birbaşa identifikator。
  fd_id: usize,
}

/// Soket identifikatorundan törədilən deterministik qarşı tərəf ünvanı。
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Bəndəsiz kanal üzərində qurulan oyaqdanma məsaməsi。
///
/// Yuxu yenidən yoxlanışı ilə asılma arasında göndərilən oyaqdanma növbədə qalır, ona görə
/// iş hərfi baş vermiş bildiridə bloklaşmır。
#[derive(Clone)]
struct ParkWake {
  /// Asılmış iş hərfini oyaqdanmaq。
  tx: Sender<()>,
}

impl ParkWake {
  /// İş hərfinin saxladığı qəbuz edən tərəfi və müvafiq məsaməni yaratmaq。
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Heç vaxt asılmayan nüvə üçün məsamə yaratmaq。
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

/// Gözləyən hərifin asılmasını ləğv edən lokal tapşırıq oyaqdanmaçı。
struct ThreadWake {
  /// `block_on`-da bloklaşan hərif。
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

/// Çağırış hərəfində `fut`-u tamamlanana qədər idarə etmək。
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

/// Tək nüvə üçün törədilmiş əməliyyatları və lokal tapşırıqları `stop` qoyulana qədər boşaltmaq。
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` əvvəl növbədəki əməliyyatları icra edir, sonra yuxu qapısının tam maneəsi altında
    // giriş qutusu və lokal növbəni yenidən yoxlayır, ondan sonra asılmaya icazə verir。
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

/// `SPAWN_CORE`-də `!Send` future icra etmək və nəticəni gözləmək。
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Daxili nəticə hesabatı növbəyə daxil edilmiş tapşırığın oyanatma nəticəsini bildirir; oyanatmanın yenidən cəhdini tələb etsə belə, tutucu yenə də etibarlı qalır.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // İki `Rc<Cell>` lokal dəyişən bu future-i `!Send` edir; ikisi yalnız
      // iş nüvəsində yaradılır və istifadə olunur, heç vaxt çağırış hərəfində deyil。
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Asılmış iş hərəfini azad etmək, dövrünün dayandırma nişanəsini müşahidə etməsi üçün。
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Qatı təsadüfi seçimlə modelləşdirilmiş soketləri paylamaq və yüklə azadlaşmanı yoxlamaq。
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

  // Nüvə 0 qəbuz edən kimi işləyir: hər soket qatı təsadüfi
  // siyasəti ilə seçilir və hədəf nüvənin istiqamətlı halqası ilə köçürülür。
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Hər port öz nüvəsinə göndərilən soketləri boşaldır。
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

  // Qəbul edilmiş soketlərin atılması bütün qoruyucuları azad edir və yüklə cədvəlini sıfırlayır。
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

## Dizayn fonu

Nüvələr-arası kommunikasiyada iki adi yanaşma var: bir global növbəni paylaşmaq və ya hər nüvə cütü üçün müstəqil kanal yaratmaq. Paylaşılan növbə global sinxronizasiya tələb edir, nüvələr artdıqda mübahisə ağırlaşır; müstəqil kanallar mübahisəni bir nüvə cütü arasında məhdudlaşdırır, amma `core_cnt²` halqanın yuva yaddaşı həqiqi kommunikasiya həcmindən qat-qat böyük ola bilər. `hio_mesh` müstəqil kanallın qıfalsız xassəsini qoruyub saxlayır, eyni zamanda yuva ayrılmasını ilk yazıya qədər təxirə salır: sabit xərac yalnız `core_cnt²` halqa başı və `core_cnt` oyaqdanma qapısıdır, faktiki xərac aktiv istiqamətlı cütlərlə artır. Boşda duran nüvə cütü nə yuva ayırmır, nə də keş sətiri mübahisəsi yaradır。

Yuxu kənarı dizaynı hər iki tərəfin xərac asimmetriyasına yönəldilib. İstehsalçı hər mesajda yalnız bir `light_barrier` və bir vəziyyət oxuması icra edir, `CORE_RUNNING` və ya `CORE_NOTIFIED` hədəfi sistem çağırışını tetikləmir; istehlakçı hər asılma anında yalnız bir `heavy_barrier` icra edir və yuxu vəziyyətinə keçdikdən sonra növbənin yenidən yoxlanılması ilə itkin oyaqdanma pəncərəsini bağlayır. Yalnız `CORE_SLEEPING`-dən `CORE_PENDING`-ə təsdiqləmə edən istehsalçı backend oyaqdanmasını çağırır, backend qəbul etdikdən sonra `CORE_NOTIFIED` dərc olunur; uğursuzluqda `CORE_SLEEPING`-ə qaytarılır, növbəti istehsalçının bildirişi bu oyaqdanmanı yenidən başlatır. `CORE_PENDING`-də olan in-transit təsdiqləməyə toqquşan istehsalçı onun bəyan olunacağını gözləyərək qərar verir, beləliklə «təsdiqlənib amma heç çatdırılmayıb» vəziyyəti «bildirilib» kimi qəbul olunmır. Qapılar nüvə üzrə müstəqil keş sətiri doldurulur, bir istehsalçının bildirişi qonşu nüvələrin yuxu vəziyyətini etiraf etməz。

Socket yerləşdirməsi ikincili təsadüfi seçimdən istifadə edir: hər dəfə yalnız iki nüvənin rahat sayını oxuyub yüngül olanı seçir, global kilid tələb etmir, bütün nüvələrin atom surətini tələb etmir. `CoreLoadTable` sayğaçları müstəqildir, seçmə nəticəsi yalnız yerləşdirmə işarəsi, sinxronizasiya nöqtəsi deyil; həqiqi düzgünlük `OwnedConnGuard` tərəfindən təmin edilir, halqa dolması, ləğv və bağlanma zərfin parçalanması zamanı bir məşğuliyyəti dəqiq geri çəkir. Seçici vəziyyəti portla birlikdə bu nüvədə qalır, `PowerOfTwo` və `RoundRobin` sabit müddətdir, `LeastLoaded` xətti skandırır.
