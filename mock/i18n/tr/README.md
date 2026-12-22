# hio_mock

hio'nun deterministik kaos arka ucu, tek çekirdek olay döngüsü için yeniden üretilebilir hata enjeksiyonu, saf bellek tabanlı dosya sistemi ve ağı ile manuel ilerletilen bir saat sunar. Tamamlama tabanlı işlemlerin gönderimi, tamamlanması, iptali ve geri kazanımını aynı test döngüsünde ele alır; böylece kopyasız işlem, tampon kiralaması ve sayfa geri kazanımı gibi yollar, gerçek bir çekirdek olmadan defalarca doğrulanabilir.

## Performans Değerlendirmesi

${ ./bench.md }

## Temel Özellikler

- Tek çekirdekli arıza enjeksiyonu: Tüm işlemler aynı iş parçacığının sürücüsünde kuyruğa alınır; tohum üzerinden karışık sıralı tamamlama, kısa iletim, yönetilen tampon tükenmesi ve gecikmeli tamamlama enjekte edilir.
- Sayfalamalı slot tablosu: `PagedSlab`, 4KB sayfalar üzerinde 64 adet in-flight slot barındırır; tamamen boş sayfalar, üstel hareketli ortalama eşik seviyesiyle periyodik veya elle geri kazanımda serbest bırakılır; geri kazanım `gen_floor`'u yükseltir, gecikmeli tamamlamalar yeniden kullanılan slot'lara denk gelmez.
- İki aşamalı kopyasız: `tcp_send_zc` önce `MORE` içeren bir tamamlama alır, tampon hâlâ çekirdek tarafından tutulur; ardından `NOTIF` görevi uyandırır ve aynı bloğu geri verir. Görev atıldığında `hio_slab::RawGuard` jetonu sahipliği yuvada bırakır, bildirim gelince serbest bırakılır.
- Yetkinlik hizalaması: `cap()` yalnızca gerçek uygulamanın yetkinliklerini bildirir; bellek tabanlı ağda çekirdek TLS betiği yoktur, dolayısıyla `ktls` yanlıştır.
- Saf bellek arka ucu: `MockFs` dizin ağacını ve dosya içeriğini saklar, `MockNet` bayt halkalarıyla akış uçlarını birbirine bağlar; veriogram toplu gönderim/alma, parçalanma offload, bağlantılı gönderim/alma (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL ve açık tıkanıklık bildirimi (ECN) biti desteği sunar.
- Bellek içi sinyal enjeksiyonu: `SignalState`, `MockSignal` dinleyicilerini serbest yuva listesiyle yönetir; `inject_signal` ve `inject_signal_err`, teslimat ve hata durumlarını sinyal bit eşlemine göre tutar, ardışık `await` çağrıları arasında olay kaybolmaz; sistem çağrılarına ve atomik komutlara gerek yoktur.
- Elle ilerletilen saat: `MockClock` işletim sistemi saatini okumaz; test döngüsü tarafından adım adım ilerletilir, sürücü her adımda sabit bir milisaniye ilerler.
- Tohumla yeniden üretilebilir: Aynı `ChaosCfg` tohumu aynı arıza dizisini üretir; sayaçlar ve slot/sayfa değişiklikleri adımlar halinde karşılaştırılabilir.

## Dosya Düzeni

| Dosya                    | İçerik                                                                                        |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modül dışa aktarımları; tüm halka arayüzler paket kökünden içe aktarılır.                     |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` ve rastgele akışlar.                              |
| `src/clock.rs`           | `MockClock` ve milisaniye başına nanosaniye sabiti.                                           |
| `src/wake.rs`            | `MockWake`, iş parçacığı yerel uyandırma kaydı ve sürücü numarası.                            |
| `src/signal.rs`          | `SignalState`, `MockSignal` ve sinyal yuvası serbest listesi.                                |
| `src/topo.rs`            | `MockTopo` ve sabit 12 işlemci düzeni.                                                        |
| `src/fs/`                | `MockFs` saf bellek dizin ağacı ve `MockFile` sapı.                          |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` ve `FsBulkDirDriver` için bellek içi implementasyonlar.    |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ve `MockUnboundSock`.                  |
| `src/net_ext.rs`         | `NetExtDriver` için ayarlama, peek ve özlü (hash) veriogram.               |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` ve `TtyDriver` simülasyonları, ayrıca `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` ve `UdsHandlePassDriver` simülasyonları. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` ve genişletilmiş arıza enjeksiyonu sayaçları. |
| `src/driver/`            | `MockDriver`, `MockPlatform`, işlem kuyruğu ve çeşitli asenkron görevler.                        |
| `examples/mock_chaos.rs` | Tam demo: topoloji, sıfır kopyalama, iptal, dosya, ödünç tampon, sayfa geri kazanımı ve saat. |

## Kullanım ve Arayüz

```rust
//! Tek iş parçacığında deterministik kaos arka ucunu sür: sanal topolojiyi keşfet, iki aşamalı kopyasız gönderim yap,
//! çekirdek hâlâ tamponu tutarken future'yi iptal et, sanal dosya akışını sanal sokete aktar,
//! barındırılan alım tamponu kiralayarak 4KB slot sayfasını daralt.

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

/// Yeniden üretilebilir hata akışının tohumu.
const SEED: u64 = 0x5eed_cafe;
/// Kopyasız gösterimin yükü.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Sanal dosyaya yazılacak yük.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Barındırılan alıma gönderilecek yük.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Bir sanal milisaniyedeki nanosaniye sayısı.
const NS_PER_MS: u64 = 1_000_000;
/// Sayfa daraltma gösteriminde gönderilen slot sayısı; iki 4KB sayfayı aşar.
const BURST_CNT: usize = 130;

/// Döngü adımları arasında `fut`'u tamamlanana kadar sorgula.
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

/// 12 CPU, iki düğüm topolojisini ve bir çekirdek yerleştirmesini yazdır.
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

/// İki aşamalı kopyasız gönderimi çalıştır ve aynı tamponu geri al.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Birinci aşama: Çekirdek `MORE` teslim eder ve tamponu korur.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // İkinci aşama: `NOTIF` future'i uyandırır ve aynı tamponu geri verir.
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

/// Çekirdek hâlâ tamponu tutarken kopyasız future'i at.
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

  // future yok, ama yuva hâlâ tamponu tutuyor.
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

/// Sanal dosyaya yaz, alan ayırdır ve içeriği sanal sokete akışla aktar.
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

/// Barındırılan alım tamponu kiralayarak enjekte edilen tükenmeye katlan.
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

/// Birkaç slot sayfasını doldur, sonra boş sayfaları dağıtıcıya iade et.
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
  // Gecikmeli tamamlamaların gelip atılmasını bekle.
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

/// İki saati oku ve sürücü zamanını manuel ilerlet.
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

/// Kaos motorunun topladığı sayaçları yazdır.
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

Tam çalıştırılabilir bir gösterim için [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) dosyasına bakınız.

## Arayüz

### Sürücü ve Platform

`MockPlatform`, `Platform`'u uygular: `probe_topo` `MockTopo` döndürür, `new_driver` sürücü ve uyandırma sapı döndürür; ilişkili tipler `Topo`, `Wake` ve `Driver` sırasıyla `MockTopo`, `MockWake` ve `MockDriver`'dır.

`MockDriver`, tüm test döngüsünün durumunu tutar; yalnızca onu oluşturan iş parçacığında kullanılabilir.

- `new` / `with_chaos`: `DriverCfg`'e göre sakin bir sürücü oluşturur veya açık bir kaos yapılandırmasıyla birlikte sunar; her ikisi de `Rc<Self>` ve `MockWake` döndürür. Geçersiz `DriverCfg` geometrisi, herhangi bir sürücü durumu kaydedilmeden önce `InvalidInput` ile reddedilir.
- `tick`: Geçici kuyruğu in-flight listesine aktarır ve bir adım ilerletir; bu adımda tamamlanan işlem sayısını döndürür.
- `advance_clock` / `now_ns`: Saati elle ilerletir veya simülasyon zamanını okur.
- `chaos_stat`: Sayaç anlık görüntüsünü alır.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: In-flight slot sayısı, 4KB sayfa sayısı, nesil tabanı ve kümülatif geri kazanılan sayfa sayısı.
- `raw_wait_slot_cnt`: Ham hazır bekleme yuvası sayısı; sıfır, yuva sızıntısı olmadığını gösterir.
- `tcp_pair` / `uds_pair`: Bağlı bir çift akış ucu oluşturur.
- `set_direct_io`: Tamponsuz açmanın kabul edilip edilmeyeceğini seçer.
- `take_wake_cnt` / `take_wake_record`: Yerel uyandırma kaydını okur ve sıfırlar; ikincisi aynı zamanda son `wake_from_core` ile sahip iş parçacığında kaydedilen kaynak çekirdeği de döndürür.
- `Clock`'u uygular: `now_ns` simülasyon saatine yönlendirilir.
- `IoDriver` uygulaması: `flush_submit` bekletme kuyruğunu taşır, `submit_wait` yalnızca bir sanal adım ilerletir ve `timeout`'u yok sayar, `reclaim_idle` boşta sayfaları anında geri kazanır, `local_wake` bu döngüye işaret eden bir uyandırma kulpı döndürür. mock gerçek iş parçacıklarını park etmez: ağ ve dosya durumu sahibi iş parçacığına aittir; iki adım arasında işlemleri tamamlayacak harici bir kaynak yoktur; uzak uyandırma yalnızca sahibi iş parçacığını `unpark` eder, gözlemlenebilmesi için gerçek park gerekir. Gerçek blokaj determinizmi bozar ve Miri'nin denetlemesini engeller; bu nedenle bekleme semantiği, çağıran tarafın tamamlamayı sorgulayıp yeniden ilerletmesini gerektirir; çekirdeğin `submit_wait` blokaj semantiği gibi anlaşılamaz.
- Aynı zamanda `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ve `FsDriver`'ı uygular; dosya ve soket isteklerini aynı in-flight listesine alır.

### Kaos Yapılandırması ve Sayaçlar

`ChaosCfg` arıza oranlarını tanımlar; yüzde alanları `with_*` yöntemleriyle ayarlanırken 100'e kesilir.

- `seed`: Yeniden üretilebilir rastgele akışın tohumu.
- `reorder_pct`: Tamamlama sıralaması karışıklığının yüzdesi.
- `short_io_pct`: İletimin kısaltılma yüzdesi.
- `short_max_len`: Kısa iletimin maksimum bayt sayısı.
- `enobufs_pct`: Yönetilen tampon ataması başarısızlığının yüzdesi.
- `zc_notif_delay_max`: Sıfır kopya bildirimi öncesindeki en büyük gecikme adımı sayısı; tip, değerin sıfırdan farklı olduğunu garanti eder.
- `stale_cqe_pct`: Gecikmeli tamamlama bırakılma yüzdesi.
- `reclaim_every_tick`: Her kaç atımda bir boş sayfa geri kazanımı yapılacağını belirtir; sıfır kapalı demektir.
- `new`: Sessiz yapılandırma, arıza enjekte edilmez; `Default`, `new(0)` ile eşdeğerdir.
- `stress`: Yüksek yoğunluklu yapılandırma; karışık sıra %40, kısa iletim %35, kısa iletim üst sınırı 64 bayt, tükenme %15, bildirim gecikmesi 3 atım, gecikme %30, her 16 atımda geri kazanım.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: İlgili alanları tek tek üzerine yazar.

`ChaosStat` sayaçları saklar: `submit_cnt` gönderim sayısı, `complete_cnt` tamamlama sayısı, `reorder_cnt` sırasızlık sayısı, `short_io_cnt` kısa aktarım sayısı, `enobufs_cnt` tükenme sayısı (havuz tükenmesi ve enjekte edilen tükenme birlikte sayılır), `zc_more_cnt` `MORE` içeren ilk tamamlama sayısı, `zc_notif_cnt` bildirim tamamlama sayısı, `cancel_cnt` uçuştaki görevlerin atılma sayısı, `orphan_drop_cnt` serbest bırakılan yetim yuva sayısı (tamamlamada serbest bırakılan yetim yuvalar ile herhangi bir iş parçacığında çözülen benimsenmemiş uç noktalar birlikte sayılır), `stale_cqe_injected_cnt` enjekte edilen gecikmeli tamamlama sayısı, `stale_cqe_ignored_cnt` atılan gecikmeli tamamlama sayısı, `reclaim_page_cnt` geri kazanılan sayfa sayısı.

`is_enobufs`, hatanın enjekte edilen bir tükenme olup olmadığını belirler: sınıf `OutOfMemory`'dir ve sistem kodu enjeksiyon işareti `105`'e eşittir. Hata değeri sıfır ayırma yapar; havuz tükenmesi ve enjekte edilen tükenme aynı hatayı döndürür.

### Topoloji

`MockTopo`, 2 adet tutarsız bellek erişimi (NUMA) düğümünü simüle eder; her düğümde 2 performans çekirdeği ve 2 enerji verimliliği çekirdeği vardır, her performans çekirdeği 2 hiper-işlem kardeşi taşır; toplam 12 mantıksal işlemci.

- `new` / `with_cpu_li` / `Default`: Varsayılan düzeni oluşturur veya çağıran tarafın verdiği işlemci listesine göre oluşturur.
- `reset_pin`: Mevcut iş parçacığının çekirdeğe bağlama kaydını siler.
- `Topology`: `probe` sabit düzeni döndürür, `allowed_cpu_li` işlemci listesini verir, `pin_current` mevcut işlemciyi kaydeder, `pin_verify` kaydı doğrular.

### Uyandırma

`MockWake`, iş parçacıkları arası uyandırma sapıdır ve `RemoteWake`'i uygular.

- `wake` / `wake_from_core`: Sahip iş parçacığında sayaç arttırılır; `wake_from_core` ayrıca kaynak çekirdeği kaydeder; başka bir iş parçacığında her ikisi de yalnızca `Thread::unpark` çağırır, kayıt tablosunu değiştirmez.
- Sürücü imha edildikten sonra gelen uyandırmalar kayıt girdisini yeniden oluşturmaz; iş parçacığı yerel kayıt tablosu birikmez.
- `MockDriver::take_wake_record` sayaç ve en son kaynak çekirdeği okur ve sıfırlar; `take_wake_cnt` yalnızca sayacı döndürür, aynı kaydı sıfırlar.

### Saat

`MockClock`, işletim sistemi saatini okumayan monoton bir saattir.

- `new`: Sıfır anında durur.
- `now_ns` / `tick_cnt`: Mevcut nanosaniye sayısı ve icra edilen adım sayısı.
- `advance` / `advance_ns`: Zaman aralığı veya nanosaniye sayısına göre ilerletir; doyma ile toplar.
- `step_tick`: Verilen nanosaniye kadar ilerletir ve adım sayısını bir artırır.
- `Clock::now_ns`: Intrinsic yöntemle aynı ada sahip; aynı okumaya yönlendirilir.

### Dosya Sistemi

`MockFs`, `FsDriver`'ın arkasındaki saf bellek uygulamasıdır: kök dizin `/`'dur, yollar `/` ve `\` ile bölünerek `.` ve `..` çözümlenir, açılan her dosya bir sapa karşılık gelir, dizin listesi ad sırasındadır. `MockFile` numaralı bir saptır ve `Debug`'u uygular.

- Açma sırasında `direct`, `create`, `create_new` ve `truncate` denetlenir; üst dizin bir dizin olmalıdır, özel oluşturma işlemi zaten kullanımda olan bir isimle (asılı sembolik bağlantılar dahil) karşılaştığında `AlreadyExists` döndürür ve sondaki bağlantıyı takip etmez.
- Yalnızca ekleme modunda açmak yazma izni sağlar; yazma işlemleri her zaman dosyanın sonuna yapılır. Yeni dosyalar çağıran tarafından iletilen izin bitlerini kullanır, ana makinenin umask'ı uygulanmaz; yeniden açma mevcut izinleri değiştirmez.
- Okuma ve yazma işlemleri, açma anındaki moda göre izin denetimi yapar; ekleme yazma işlemleri dosyanın sonuna yapılır; boş olmayan yazma işlemleri dosyayı sıfır genişletir; boş yazma işlemleri sıfır döndürür, uzunluk ve zaman damgası değişmez; `file_alloc` yalnızca kapasite ayırır; `file_set_len` uzunluğu ayarlar; adres alanını aşan uzunluklar reddedilir, ayırma başarısızlığı bellek yetersizliği hatası döndürür.
- Kaydedilen ham tanımlayıcılar, kayıt anındaki açma modunu ve inode'un varlığını korur; yalnızca bir kez devralınabilir. Devralma sonrası kapatma, orijinal referansı serbest bırakır.
- Dizin işlemleri oluşturma, özyinelemeli oluşturma, dosya silme, boş dizin silme, yeniden adlandırma, dizin senkronizasyonu ve listelemeyi kapsar; kök dizin silinemez veya yeniden adlandırılamaz, bir dizin kendi alt ağacına taşınamaz.
- Yol geçerli UTF-8 değilse, aralık adres alanını aşıyorsa veya dizin boş değilse, bunlar karşılık gelen `io::ErrorKind` değerlerine haritalanır.

`FsDriver` ilişkili türü `File`, `MockFile`'dir; yöntemler arasında `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` ile `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` bulunur.

`SendFileDriver`'ın `send_file_raw` yöntemi, sahte dosyadan belirtilen aralığı okur ve akış ucuna yazar; gerçek bayt sayısını döndürür.

### Tampon Havuzu ve Soket

`MockBufPool`, `NetDriver::buf_pool_new` ile oluşturulur; sabit sayıda sıfır başlatılmış bloğu saklar.

- `total_cap` / `buf_len` / `free_cnt`: Toplam blok sayısı, blok başına bayt ve mevcut boş blok sayısı.
- Blok alınamadığında `ENOBUFS` bildirilir; enjekte edilen tükenme de aynı hataya yol açar. `buf_acquire` ile tüm barındırılan alım yolları aynı enjeksiyon sayacını paylaşır; bu nedenle UDP barındırılan alımda havuz tükenmesi mock'ta da görülür.
- `MockManagedBuf`, ödünç verilen bir bloktur: `as_slice` başlatılmış önekiyi verir, `cap` blok toplam kapasitesini verir; `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ve `SetLen`'ı uygular; yıkımda bloğu havuza iade eder.

`MockSock`, sürücüde tescilli bir soket kulpıdır. `MockUnboundSock`, sürücünün açtığı ama henüz olay döngüsüne teslim etmediği kulpdur; `sock_adopt` sürücüyü ve sahibi iş parçacığını doğrular, yabancı kulp `Unsupported` döndürür; kabul edilmiş ama benimsenmemiş kulp, ister bu iş parçacığında ister başka bir iş parçacığında çözülsün, uç nokta numarasını sürücünün paylaşılan serbest bırakma kuyruğuna yazar; sürücü bir sonraki adımda serbest bırakır. Bu, `UnboundSock`'un `Send` ve doğrusal sahiplik sözleşmesine uygundur.

`NetDriver`'ın yöntemleri arasında `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ve `sock_close` vardır; standart kütüphane soketlerinden devralma olan `sock_from_std_tcp` ve `sock_from_std_udp` `Unsupported` döndürür.

`TcpDriver`, `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ve `tcp_shutdown` yöntemlerini geçersiz kılar; `tcp_connect_with` önce bağlanır, ardından arabelleği gönderir. Vahşi kartal dinlemesiyle kabul edilen bağlantılar, istemcinin bağlandığı hedefi yerel adres olarak kullanır; geçici portlar tükendiğinde bağlama işlemi `AddrInUse` hatası verir. `listen` çağrılmamış bir akış soketinde kabul işlemi gerçekleştirilmesi `InvalidInput` ile tamamlanır.

`UdpDriver`, `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` ve `udp_send_gso` yöntemlerini kapsar; ayrıca blok etmeyen `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` ve `try_send_gso` da mevcuttur. `udp_recv_meta_from` ve toplu yol aynı metaveriyi raporlar: `len` alma tamponu kapasitesini aşmaz, `truncated` veriogramın kısaltıldığını belirtir, parça boyutu ve ECN biti olduğu gibi korunur; varsayılan `udp_recv_managed_from`, `buf_acquire` üzerinden blok alır ve diğer yönetilen blok alımlarıyla tükenebilirlik enjeksiyonunu paylaşır. Varsayılan parçalanma yükü 1472 bayttır; veriogram geçici portları 50000'den başlayarak atanır, tükendiğinde bağlama `AddrInUse` hatası döner.

`UdsDriver`; `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ve `uds_shutdown`'u kapsar; yol dinleme tablosu aynı yolun yalnızca bir kez bağlanmasını güvence altına alır; yerel adres, belirtilmemiş adresle temsil edilir.

### Kaos simülasyonunu genişletme

- `ExtChaosCfg` ve `ExtChaosStat`: sırasıyla dizin izleme taşması (`watch_overflow_pct`), yeniden sıralama (`watch_reorder_pct`), bayt kilidi çakışmaları (`lock_conflict_pct`), UDS tanıtıcı kotası üst sınırı (`handle_quota_cap`) ve kontrol iletisi kesilmesi (`cmsg_trunc_pct`) enjekte eder.
- Kapsam sözleşmesi: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, sabit bağlantılar, sembolik bağlantılar, aralık kilitleri, zaman damgaları ve vektörel okuma/yazma), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ve `TtyDriver`; tümü tek çekirdekli ve sistem çağrısız çalışır ve Miri'nin katı denetimleriyle uyumludur.
- Karşılık gelen saplar: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record`, ilgili pid'nin `MockSpawnRecord`'unu döndürür; program, parametreler, ortam, çalışma dizini, devralınan saplar, iletilemiş sinyaller ve beklemede durumunu kaydeder.

## Performans Değerlendirmesi Ayrıntıları

${ ./bench/detail.md }
