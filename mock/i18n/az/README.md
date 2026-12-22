# hio_mock

hio-nun deterministik xaos backendi, tək çekirək hadisə dövrü üçün təkrarlanıla bilən xəta enjeksiyası, saf yaddaşda fayl sistemi və şəbəkə, eləcə də əl ilə irəli sürülən saat təqdim edir. O, tamamlayıcı əməliyyatların təqdimetməsini, tamamlayışını, ləğvini və bərpaasını eyni test dövrü ərazisinə yerləşdirir; beləliklə sıfır kopyalama, bufer icarəsi və səhifə bərpaası kimi yollar real kernel olmadan təkrar-təkrar yoxlanıla bilir.

## Performans qiymətləndirməsi

${ ./bench.md }

## Əsas xüsusiyyətlər

- Tək-çəkirək xəta injeksiyası: bütün əməliyyatlar eyni iş parçacığının sürücüsündə növbəyə düzülür, toxuma əsasən tərtibsiz tamamlanma, qısa ötürmə, idarə olunan buferin tükənməsi və gecikmiş tamamlanma injeksiya olunur.
- Səhifələnmiş slot cədvəli: `PagedSlab` 4KB səhifə içində 64 qoşulmamış slot saxlayır, tam boş səhifələr eksponensial hərəkətli orta səviyyəyə görə dövrü təmizləmə və ya əl ilə təmizləmə zamanı azad edilir; təmizləmə `gen_floor`-u qaldırır, gecikmiş tamamlanma yenidən istifadə olunan slotlara düşmür.
- İki mərhələli sıfır kopyalama: `tcp_send_zc` əvvəlcə `MORE` daşıyan tamamlayış qəbul edir, bufer hələ kernel tərəfindən tutulur, sonra `NOTIF` vasitəsilə vəzifə oyanır və eyni blok geri təhdim olunur; vəzifə atılırkən `hio_slab::RawGuard` tokeni malikəni slotda saxlayır, bildiriş gəldikdə buraxılır.
- Qabiliyyət uyğunluğu: `cap()` yalnız real implementasiyanın qabiliyyətlərini elan edir; yaddaş şəbəkəsində kernel TLS desriptoru olmadığı üçün `ktls` yalandır.
- Yalnız yaddaş əsaslı arxa sistem: `MockFs` kataloq ağacını və fayl məzmununu saxlayır, `MockNet` isə axın son nöqtələrini bayt halqası ilə birləşdirir; datagramlar toplu göndərməni və qəbulu, seqmentasiya boşaltmasını, qoşulmuş rejimdə göndərməni və qəbulu (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL-ni və aşkar izdiham bildirişi bitini dəstəkləyir.
- Yadda vəziyyətli siqnal enjeksiyası: `SignalState` yivaz sərbəst siyahısı ilə `MockSignal` dinləmələrini saxlayır, `inject_signal` və `inject_signal_err` siqnal bit xəritəsinə əsasən təhvil verməni və nasazlıqları qülf altında bloklayır, ardıcıl `await` arasında hadisələr itmir, sistem çağırışları və atomik əmrlər tələb olunmur.
- Əl ilə irəlilədirilən saat: `MockClock` əməliyyat sistemi vaxtını oxumur, test dövrü addım-addım irəlilədirir, sürücü hər addımda sabit bir millisaniyə irəliləyir.
- Toxum təkrarlana bilir: eyni `ChaosCfg` toxumu eyni xəta ardıcıllığını yaradır, sayğaçlar və slot-səhifə dəyişiklikləri hər dəfə müqayisə oluna bilər.

## Fayl quruluşu

| Fayl                     | Məzmun                                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modul eksportları; açıq interfeyslər paket kökündən daxil edilir.                               |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` və təsadüfi axın.                              |
| `src/clock.rs`           | `MockClock` və millisaniyə başına nanosaniyə sabiti.                                            |
| `src/wake.rs`            | `MockWake`, iş parçacığı lokal oyanma qeydiyyatı və sürücü nömrəsi.                             |
| `src/signal.rs`          | `SignalState`, `MockSignal` və siqnal yivazı sərbəst siyahısı.                                |
| `src/topo.rs`            | `MockTopo` və sabit 12 prosesor düzülüşü.                                                       |
| `src/fs/`                | `MockFs` yalnız yaddaşda saxlanılan kataloq ağacı və `MockFile` tutacaqları.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` və `FsBulkDirDriver` üçün yaddaş əsaslı implementasiyalar.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` və `MockUnboundSock`.                    |
| `src/net_ext.rs`         | `NetExtDriver` üçün tənzimləmə, öncədən baxış və səpələnmiş datagramlar.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` və `TtyDriver` emulyasiyaları, eləcə də `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` və `UdsHandlePassDriver` emulyasiyaları. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` və genişləndirilmiş nasazlıq inyeksiyası sayğacı.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, əməliyyat növbəsi və müxtəlif async vəzifələr.                        |
| `examples/mock_chaos.rs` | Tam nümunə: topologiya, sıfır kopyalama, ləğv, fayl, icarə buferi, səhifə təmizlənməsi və saat. |

## İstifadə və interfeys

```rust
//! Tək cərgədə deterministik xaos backendini idarə edir: simulyasiya topologiyasını kəşf edir, iki mərhələli sıfır kopyalama göndərişi edərək,
//! kernel buferi tutanda future-lə ləğv edir, simulyasiya fayl axını simulyasiya soketinə axıdır,
//! idarə olunan qəbaliyyət buferi icarəyə alır və 4KB slot səhifəsini daraldır.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its scenario report to stdout"
)]

use core::num::NonZeroU32;
use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IntoPathView, IoDriver, NetDriver, OpenOpt, Placement,
  Platform, SendFileDriver, TcpDriver, Topology,
};

/// Təkrarlanıla bilən xəta axınının toxumunu.
const SEED: u64 = 0x5eed_cafe;
/// Sıfır kopyalama nümayişi üçün yük.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Simulyasiya faylını yazmaq üçün yük.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// İdarə olunan qəbaliyyətə göndərilən yük.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Bir simulyasiya millisaniyəsinin nanosaniyə sayı.
const NS_PER_MS: u64 = 1_000_000;
/// Səhifə daraltma nümayişində təqdim olunan slot sayı, iki 4KB səhifədən çox.
const BURST_CNT: usize = 130;

/// Dövr addımları arasında `fut`-ı sorğulayır, tamamlanana qədər.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// 12 CPU, iki düyünün topologiyasını və bir çekirək yerləşdirməsini çap edir.
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// İki mərhələli sıfır kopyalama göndərişini icra edir və eyni buferi geri qaytarır.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Birinci mərhələ: kernel `MORE` göndərir və buferi saxlayır.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // İkinci mərhələ: `NOTIF` future-o oyandırır və eyni buferi geri qaytarır.
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// Kernel buferi tutanda sıfır kopyalama future-ni atır.
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // Future artıq yoxdur, amma slot hələ buferi saxlayır.
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// Simulyasiya faylını yazır, yer ayırır və onu simulyasiya soketinə axıdır.
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(
    driver,
    driver.file_open(Path::new("/mock.bin").into_path_view(), opt),
  )
  .expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// İdarə olunan qəbaliyyət buferi icarəyə alır və enjeksiya edilən tükənməyə dözürlük göstərir.
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// Bir neçə slot səhifəsini doldurur, sonra boş səhifələri təyinatçısına qaytarır.
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // Bərpa olunacaq səhifənin gecikmiş tamamlayışının gəlməsini və atılmasını gözləyir.
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// İki saati oxuyur və sürücü vaxtını əl ilə irəli sürür.
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// Xaos motorunun toplaydığı sayğaçları çap edir.
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(NonZeroU32::new(2).unwrap())
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

Tam işlək demo üçün [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) ünvanına baxın.

## Interfeys

### Sürücü və platforma

`MockPlatform` `Platform`-ı təmin edir: `probe_topo` `MockTopo` qaytarır, `new_driver` sürücünü və oyanma əlaqəsini qaytarır; assosiativ tiplər `Topo`, `Wake` və `Driver` uyğun olaraq `MockTopo`, `MockWake` və `MockDriver`-dir.

`MockDriver` bütün test dövrünün vəziyyətini saxlayır və yalnız onu yaradan iş parçacığında istifadə oluna bilər.

- `new` / `with_chaos`: `DriverCfg` əsasından sakit sürücü yaradılır və ya açıq xaos konfiqurasiyası əlavə edilir; hər ikisi `Rc<Self>` və `MockWake` qaytarır. Qeyri-qanuni `DriverCfg` həndəsəsi heç bir sürücü vəziyyəti qeydə alınmazdan əvvəl `InvalidInput` ilə rədd edilir.
- `tick`: müvəqqəti növbəni qoşulmamış siyahıya keçirir və bir addım irəlilədirir, bu addımda tamamlanan əməliyyat sayını qaytarır.
- `advance_clock` / `now_ns`: əl ilə irəlilətmək və ya simulyasiya vaxtını oxumaq.
- `chaos_stat`: sayğaç snapshot-nı almaq.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: qoşulmamış slot sayı, 4KB səhifə sayı, qat səviyyəsi və cəmi təmizlənmiş səhifə sayı.
- `raw_wait_slot_cnt`: ilkin hazır gözləmə yuvalarının sayı; sıfır heç bir yuva sızması olmadığını göstərir.
- `tcp_pair` / `uds_pair`: qoşulmuş axın nöqtələri cütü yaratmaq.
- `set_direct_io`: buferlənmiş olmayan açmanın qəbul edilip-edilməyəcəyini seçir.
- `take_wake_cnt` / `take_wake_record`: lokal oyanma qeydlərini oxuyub sıfla; ikincisi sonuncu dəfə sahib iş parçacığında `wake_from_core` vasitəsilə qeydiyyatdan keçmiş mənbə çəkrini də qaytarır.
- `Clock` təmin olunur: `now_ns` simulyasiya saatına yönəldilir.
- `IoDriver`-ın implementasiyası: `flush_submit` gözləmə növbəsini köçürür, `submit_wait` yalnız bir virtual addımı irəli sürür və `timeout`-u nəzərə almır, `reclaim_idle` boş səhifələri dərhal bərpa edir, `local_wake` bu dövrə baxan oyanma sapasını qaytarır. mock real cərgəni park etmir: şəbəkə və fayl vəziyyəti sahib cərgəyə mənsubdur, iki addım arasında əməliyyatı tamamlaya biləcək xarici mənbə yoxdur; uzaq oyanma yalnız sahib cərgəni `unpark` edir, müşahidə üçün real park tələb olunur. Real bloklaşma deterministikliyi pozacaq və Miri yoxlamasına mane olacaq, buna görə gözləmə semantikasını çağıran tərəf tamamlayışı sorğulayaraq və yenidən irəli sürərək təmin etməlidir; bu, kernel `submit_wait`-ının bloklayıcı semantikasına görə başa düşülməməlidir.
- Eyni zamanda `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` və `FsDriver` təmin olunur, fayl və soket tələbləri eyni qoşulmamış siyahıya düzülür.

### Xaos konfiqurasiyası və sayğaçlar

`ChaosCfg` xəta faillərini təsvir edir, faiz sahələri `with_*` üsulları ilə qurularkən 100-ə kəsilir.

- `seed`: təkrarlana bilən təsadüfi axının toxumu.
- `reorder_pct`: tamamlanmanın tərtibsizliyi faizi.
- `short_io_pct`: ötürmənin qısaltılması faizi.
- `short_max_len`: qısa ötürmə üçün maksimum bayt sayı.
- `enobufs_pct`: idarə olunan buferin ayrılması uğursuzluğu faizi.
- `zc_notif_delay_max`: sıfır köçürmə bildirişindən əvvəlki gecikmənin maksimum takt sayı; tip onun sıfır olmamasını təmin edir.
- `stale_cqe_pct`: gecikmiş tamamlanma buraxılması faizi.
- `reclaim_every_tick`: boş səhifələrin hər neçə atışda bir təmizləndiyini göstərir, sıfır deməlidir.
- `new`: sakit konfiqurasiya, xəta injeksiyası yoxdur; `Default` `new(0)`-a ekvivalentdir.
- `stress`: yüksək intensivlik konfiqurasiyası, tərtibsizlik 40%, qısa ötürmə 35%, qısa ötürmə limiti 64 bayt, tükənmə 15%, qeyd gecikməsi 3 atış, gecikmə 30%, hər 16 atışda təmizlənmə.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: müvafiq sahələri bənd-bənd əvəz edir.

`ChaosStat` sayğaçları saxlayır: `submit_cnt` təqdim sayı, `complete_cnt` tamamlayış sayı, `reorder_cnt` qarışıq ardıcıllıq sayı, `short_io_cnt` qısa ötürmə sayı, `enobufs_cnt` tükənmə sayı (həm qovq tükənməsi, həm də enjeksiya edilən tükənmə daxil), `zc_more_cnt` `MORE` daşıyan ilk tamamlayış sayı, `zc_notif_cnt` bildiriş tamamlayış sayı, `cancel_cnt` tranzitdəki vəzifələrin atılma sayı, `orphan_drop_cnt` buraxılmış yetim slot sayı (tamamlayışda buraxılan yetim slotlar və istənilən cərgədə desstrukturasiya zamanı buraxılan qəbul edilməmiş nöqtələr daxil), `stale_cqe_injected_cnt` enjeksiya edilən gecikmiş tamamlayış sayı, `stale_cqe_ignored_cnt` atılmış gecikmiş tamamlayış sayı, `reclaim_page_cnt` bərpa edilmiş səhifə sayı.

`is_enobufs` xətanın enjeksiya edilmiş tükənmə olduğunu müəyyən edir: kateqoriyası `OutOfMemory`-dir və sistem kodu enjeksiya işarəsi `105`-ə bərabərdir. Xəta dəyəri sıfır təyinatla, qovq tükənməsi ilə enjeksiya edilmiş tükənmə eyni xətanı qaytarır.

### Topologiya

`MockTopo` 2 qeyri-bərabər yaddaş müraciəti (NUMA) düyünü simulyasiya edir, hər düyündə 2 performans çəkiri və 2 enerji səmərəliliyi çəkiri var, hər performans çəkiri 2 hiperxreyd qardaş daşıyır, ümumi 12 loqik prosesor.

- `new` / `with_cpu_li` / `Default`: defolt düzülüşü qurmaq, ya da çağıran tərəf təqdim etdiyi prosesor siyahısına görə qurmaq.
- `reset_pin`: cari iş parçacığının çəkirə bağlanma qeydini təmizləmək.
- `Topology`: `probe` sabit düzülüşü qaytarır, `allowed_cpu_li` prosesor siyahısını verir, `pin_current` cari prosesoru qeydə alır, `pin_verify` qeydi yoxlayır.

### Oyanma

`MockWake` iş parçacığı üzərində oyanma əlaqəsidir, `RemoteWake` təmin edir.

- `wake` / `wake_from_core`: sahib iş parçacığında sayğacı artırır, `wake_from_core` elə mənbə çəkrini də qeydə alır; başqa iş parçacığında hər ikisi yalnız `Thread::unpark` çağırır, qeydiyyat cədvəlini dəyişdirmir.
- Sürücü ləğv edildikdən sonra gələn oyanma qeydiyyat məqamını yenidən qurmur, iş parçacığı lokal qeydiyyat cədvəli saxlanmır.
- `MockDriver::take_wake_record` sayğacı və son mənbə çəkrini oxuyub sıflayır; `take_wake_cnt` yalnız sayğacı qaytarır, eyni qeydi sıflayır.

### Saat

`MockClock` əməliyyat sistemi vaxtını oxumayan monoton saatdır.

- `new`: sıfır vaxtda dayanır.
- `now_ns` / `tick_cnt`: cari nanosaniyə sayı və icra olunan addım sayı.
- `advance` / `advance_ns`: vaxt aralığına və ya nanosaniyə sayına görə irəlilətmək, doymuş toplama.
- `step_tick`: verilmiş nanosaniyə sayı qədər irəlilətmək və addım sayını bir artırmaq.
- `Clock::now_ns`: daxili metodla eyni ad, eyni oxunuşa yönəldilir.

### Fayl sistemi

`MockFs` `FsDriver`-in arxasındakı saf yaddaş tədbiqetməsidir: kök qovluq `/`-dir, yollar `/` və `\` ilə bölünür və `.` ilə `..` həll edilir, hər açılmış fayla bir əlaqə uyğundur, qovluq siyahısı ad ilə sıralanır. `MockFile` nömrələnmiş əlaqədir, `Debug` təmin edir.

- Açarkən `direct`, `create`, `create_new` və `truncate` yoxlanılır; ana yol kataloq olmalıdır, eksklüziv yaratma zamanı artıq işğal olunmuş adla (asılı simvolik keçidlər də daxil olmaqla) qarşılaşıldıqda `AlreadyExists` qaytarılır və son hissədəki keçid izlənilmir.
- Yalnız əlavə etmə rejimində açılma yazma icazəsi verir; yazma həmişə faylın sonuna baş verir. Yeni fayl yaradarkən çağırışçının ötürdüyü icazə bitlərindən istifadə olunur, ev sahibinin umask-ı tətbiq edilmir; faylın yenidən açılması mövcud icazələri dəyişdirmir.
- Oxuma və yazma icazələri açılma zamanı seçilmiş rejimə görə yoxlanılır; əlavə etmə rejimində yazma faylın sonuna baş verir; sıfırdan fərqli yazma faylı sıfırla genişləndirir; boş yazma sıfır qaytarır, uzunluq və zaman damğası dəyişmir; `file_alloc` yalnız yer ayırır; `file_set_len` uzunluğu tənzimləyir; ünvan sahəsini aşan uzunluqlar rədd edilir, yer ayırma uğursuz olarsa, yaddaş çatışmazlığı qaytarılır.
- Qeydə alınmış ilkin handle-lər qeydə alındığı zaman seçilmiş açılma rejimini saxlayır və inode sağ qaldığı müddətdə mövcud qalır; yalnız bir dəfə ələ keçirilə bilər, ələ keçirildikdən sonra bağlanma ilkin istinadı sərbəst buraxır.
- Qovluq əməliyyatları yaratma, rekursiv yaratma, fayl silmə, boş qovluq silmə, ad dəyişdirmə, qovluq sinxronizasiyası və siyahılandırmanı əhatə edir; kök qovluq silinməz və ad dəyişdirilə bilməz, ad dəyişdirmə qovluğu öz alt-ağacına köçürə bilməz.
- Yol qanuni UTF-8 olmadıqda, aralık ünvan fəzasını aşırdıqda, qovluq boş olmadıqda və s. hallar uyğun `io::ErrorKind`-a çevrilir.

`FsDriver`-ın əlaqəli tipi `File` `MockFile`-dir; üsullar: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, eləcə də `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`-in `send_file_raw` üsulu simulyasiya faylindən verilmiş aralığı oxuyub axın nöqtəsinə yazır, əsl bayt sayını qaytarır.

### Bufer havuzu və soketlər

`MockBufPool` `NetDriver::buf_pool_new` ilə yaradılır, sabit sayda sıfırla təsbit olunmuş blokları saxlayır.

- `total_cap` / `buf_len` / `free_cnt`: ümumi blok sayı, blok başına bayt sayı və cari boş sayı.
- Blok qəbaliyyətində uğursuzluq `ENOBUFS` report edir, enjeksiya edilmiş tükənmə də eyni xətaya gedir; `buf_acquire` və bütün idarə olunan qəbaliyyət yolları eyni enjeksiya sayğacını paylaşır, beləliklə UDP idarə olunan qəbaliyyətinin qovq tükənməsi mock-da da görünür.
- `MockManagedBuf` icarəyə verilən blokdur: `as_slice` təsbit olunmuş prefiksi verir, `cap` tam blok tutumunu verir, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` və `SetLen` təmin edir; ləğv zamanı bloku havuza qaytarır.

`MockSock` sürücüdə qeydiyyatlı soket sapasıdır. `MockUnboundSock` sürücünün açıb amma hadisə dövrünə hələ təhdim etmədiyi sapadır; `sock_adopt` sürücü və sahib cərgəni yoxlayır, xarici sapa `Unsupported` report edir; qəbul edilmiş amma qəbul edilməmiş sapa istər bu cərgədə, istərsə də digər cərgədə desstrukturasiya zamanı nöqtə nömrəsini sürücünün ortaq buraxma növbəsinə yazır, sürücü növbəti addımda buraxır; bu, `UnboundSock`-ın `Send` və xətti maliklik müqaviləsinə uyğundur.

`NetDriver` üsulları: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` və `sock_close`; standart kitabxana soketlərindən devralma üsullarının ikisi `Unsupported` qaytarır.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` və `tcp_shutdown` metodlarını əvəz edir; `tcp_connect_with` əvvəl qoşulur, sonra buferi göndərir. Wildcard dinləməsi ilə qəbul edilən bağlantılarda müştərinin zəng etdiyi hədəf yerli ünvan kimi qəbul edilir; müvəqqəti portlar tükənəndə bağlanma `AddrInUse` xətası verir. `listen` çağırılmamış axın soketində `accept` icra olunarsa, `InvalidInput` ilə tamamlanır.

`UdpDriver` `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` və `udp_send_gso` metodlarını əhatə edir; bundan əlavə, qeyri-bloklayan `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` və `try_send_gso` metodları da mövcuddur. `udp_recv_meta_from` və toplu yol eyni metadatanı bildirirlər: `len` qəbul buferinin tutumunu aşmır, `truncated` datagramın kəsildiyini göstərir, seqment ölçüsü və ECN bitləri olduğu kimi saxlanılır; standart `udp_recv_managed_from` `buf_acquire` vasitəsilə bufer əldə edir və digər idarə olunan bufer əldəetmə əməliyyatları ilə eyni tükənmə inyeksiyasını paylaşır. Standart olaraq seqment yükü 1472 baytdır, datagramlar üçün müvəqqəti portlar 50000-dən başlayaraq təyin edilir və portlar tükəndikdə bağlama əməliyyatı `AddrInUse` xətası bildirir.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` və `uds_shutdown`-i əhatə edir; yol qəbul cədvəli eyni yolun yalnız bir dəfə bağlanacağını təmin edir, lokal ünvan müəyyən edilməmiş ünvan ilə ifadə olunur.

### Genişləndirilmiş xaotik simulyasiya

- `ExtChaosCfg` və `ExtChaosStat`: müvafiq olaraq kataloq dinləmə taşması (`watch_overflow_pct`), qarışıq ardıcıllıq (`watch_reorder_pct`), bayt qülfü toqquşması (`lock_conflict_pct`), UDS əmranı kotlası limiti (`handle_quota_cap`) və idarəetmə mesajının kəsilməsi (`cmsg_trunc_pct`) enjeksiyası.
- Konttrakt örtüyü: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, sərt keçid, yumşaq keçid, diapazon qülfü, tarixçə damğası və vektor oxuma-yazma), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` və `TtyDriver` — hamısı tək nüvəli, sistem çağırışsız qalır və Miri sərt yoxlamalarına uyğunlaşdırılır.
- Əlaqəli tutacaqlar: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` həmin pid-ə aid `MockSpawnRecord` qaytarır; bu qeyddə proqram, arqumentlər, mühit, işçi kataloq, miras alınmış tutacaqlar, çatdırılmış siqnallar və dayandırılmış vəziyyət saxlanılır.

## Performans qiymətləndirməsi detalları

${ ./bench/detail.md }
