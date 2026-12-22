# hio_mock

hio'ning deterministik xaos backendi bir yadroli hodisalar tsikliga takrorlab ishlab chiqarish mumkin bo'lgan nosozliklarni kiritish, to'liq xotiradagi fayl tizimi va tarmoq hamda qo'lda oldinga suriladigan soatni taqdim etadi. U yakunlanishga asoslangan amallarni yuborish, yakunlash, bekor qilish va qaytarib olish jarayonlarini bir xil test tsikliga joylashtiradi, shuning uchun zero-copy, buferlarni ijaraga olish va sahifalarni qaytarib olish yo'llarini haqiqiy yadrosiz qayta-qayta tekshirish mumkin.

## Performans bahosi

${ ./bench.md }

## Asosiy xususiyatlar

- Yadroli xato kiritish: barcha operatsiyalar bitta uchirishda, xuddi shu uchirishning yordamchisi orqali navbatga qo'yiladi, urug' asosida tartibsiz yakunlanish, qisqa uziluv, boshqariladigan buferning tugashi va kechikkan yakunlanish kiritiladi.
- Sahifalangan slot jadvali: `PagedSlab` 4KB sahifalarda 64 ta borayotgan slotni saqlaydi; to'liq bo'sh sahifalar eksponensial o'rta o'rtacha suv darajasi asosida davriy qayta tiklash yoki qo'lda qayta tiklashda bo'shatiladi; qayta tiklash `gen_floor` ni ko'taradi, kechikkan yakuniy xabarlar qayta ishlatilgan slotga tegmaydi.
- Ikkita bosqichli noldan nusxalash: `tcp_send_zc` avval `MORE` bilan birga keladigan bajarilishni oladi, bufer hali yadro tomonidan ushlab tutilmoqda, keyin `NOTIF` vazifani uyg'otadi va shu blokni qaytaradi; vazifa tashlanganda, `hio_slab::RawGuard` belgisi egallikni o'rinda saqlaydi, bildirish kelganda ozod etiladi.
- Qobiliyat mosligi: `cap()` faqat haqiqiy amalga oshirilgan qobiliyatlarni e'lon qiladi, xotira tarmog'ida yadro TLS deskriptorlari yo'q, shuning uchun `ktls` yolg'on.
- Faqat xotiradagi backend: `MockFs` kataloglar daraxti va fayl mazmunini saqlaydi, `MockNet` esa bayt halqasi orqali oqim uchlari bilan bog'lanadi; datagramlar to'plamli yuborish va qabul qilish, segmentlarga bo'lib yukdan chiqarish, ulangan holatda yuborish va qabul qilish (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL hamda aniq qovushuv bildirishnomasi bitlarini qo'llab-quvvatlaydi.
- Xotira holatidagi signal kiritish: `SignalState` slot erkin ro'yxati orqali `MockSignal` kuzatuvini saqlab turadi, `inject_signal` va `inject_signal_err` signal bitmapi bo'yicha yetkazish va nosozliklarni latch qiladi, ketma-ket `await` lar orasida hodisalar yo'qotilmaydi, tizim chaqiruvlari va atomar ko'rsatmalar talab qilinmaydi.
- Qo'lda soat: `MockClock` operatsion tizim vaqtini o'qimaydi, test sikli har qadamda oldinga siljitadi, yordamchi har qadamda bir millisekundga o'zgaradi.
- Urug' takrorlanadigan: bir xil `ChaosCfg` urug' bir xil xato ketma-ketligini yaratadi, hisoblagichlar va slot-sahifa o'zgarishlari qadamma-qadam taqqoslash mumkin.

## Fayllar joylashuvi

| Fayl                     | Kontent                                                                                                    |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modullar eksporti, ochiq interfeyslar paket ildizidan import qilinadi.                                     |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` va tasodifli oqim.                              |
| `src/clock.rs`           | `MockClock` va har millisekund uchun nanosekund doimiysi.                                                  |
| `src/wake.rs`            | `MockWake`, uchirishdagi mahalliy uyg'onish ro'yxati va yordamchi raqami.                                  |
| `src/signal.rs`          | `SignalState`, `MockSignal` va signal slot erkin ro'yxati.                                |
| `src/topo.rs`            | `MockTopo` va to'rt 12 protsessorga asoslangan tartib.                                                     |
| `src/fs/`                | `MockFs` faqat xotiradagi kataloglar daraxti va `MockFile` desriptorlari.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` va `FsBulkDirDriver` ning xotiradagi implementatsiyalari.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` va `MockUnboundSock`.                               |
| `src/net_ext.rs`         | `NetExtDriver` sozlash, ko'rish va hashlangan datagramlar.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`、`ShmDriver` va `TtyDriver` emulyatsiyalari, shuningdek `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`、`WatchDriver` va `UdsHandlePassDriver` emulyatsiyalari. |
| `src/ext.rs`             | `ExtChaosCfg`、`ExtChaosStat` va kengaytirilgan nosozlik kiritish hisoblagichlari.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, amallar navbati va har xil asinxron vazifalar.                        |
| `examples/mock_chaos.rs` | To'liq namoyish: topologiya, zero-copy, bekor qilish, fayl, ijaradagi bufer, sahifa qayta tiklash va soat. |

## Ishlatish va interfeys

```rust
//! Bitta parokda deterministik xaos orqasini boshqarish: simulyatsiya topologiyasini kashf etish, ikki bosqichli noldan nusxalash yuborishni,
//! yadro hali buferni ushlab turganda future'ni bekor qilish, simulyatsiya fayl oqimini simulyatsiya soketiga oqdirishni,
//! boshqariladigan qabul buferini ijaraga olish va 4KB sahifa slotlarini qisqartirish.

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

/// Takrorlanadigan xato oqimi uchun urug'.
const SEED: u64 = 0x5eed_cafe;
/// Noldan nusxalash namoyishi uchun yuklama.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Simulyatsiya fayliga yoziladigan yuklama.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Boshqariladigan qabulga yuboriladigan yuklama.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Simulyatsiya millisecond uchun nanosekundlar soni.
const NS_PER_MS: u64 = 1_000_000;
/// Sahifa qisqartirish namoyishida yuboriladigan slotlar soni, ikkita 4KB sahifadan oshadi.
const BURST_CNT: usize = 130;

/// Sikl qadamlari oralig'ida `fut` ni so'roq qilish, toki bajarilmagunicha.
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

/// 12 ta CPU, ikkita tugun topologiyasini va yadro joylashtirishini chop etish.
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

/// Ikkita bosqichli noldan nusxalash yuborishini amalga oshirish va shu buferni qaytarish.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Birinchi bosqich: yadro `MORE` ni yetkazadi va buferni ushlab qoladi.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Ikkinchi bosqich: `NOTIF` future'ni uyg'otadi va shu buferni qaytaradi.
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

/// Yadro hali buferni ushlab turganda noldan nusxalash future'ni tashlamoq.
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

  // Future yo'q bo'lgan, ammo slot hali ham buferni ushlab turadi.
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

/// Simulyatsiya fayliga yozish, joy ajratish va uni simulyatsiya soketiga oqdirish.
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

/// Boshqariladigan qabul buferini ijaraga olish va kiritilgan tanqislikka chidash.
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

/// Bir qancha sahifa slotlarini to'ldirish, keyin bo'sh sahifalarni ajratuvchiga qaytarish.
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
  // Qaytarib olinadigan sahifa uchun kechikib kelgan bajarilishni kutish va tashlash.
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

/// Ikki soatni o'qish va haydov vaqtini qo'lda ilgarilantirish.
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

/// Xaos dvigateli yig'igan hisoblagichlarni chop etish.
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

To'liq ishlaydigan namoyish uchun [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) ga qarang.

## Interfeys

### Yordamchi va platforma

`MockPlatform` `Platform` ni amalga oshiradi: `probe_topo` `MockTopo` ni qaytaradi, `new_driver` yordamchi va uyg'onish uchqichini qaytaradi; bog'liq turlar `Topo`, `Wake` va `Driver` mos ravishda `MockTopo`, `MockWake` va `MockDriver` ga teng.

`MockDriver` butun test sikli holatini ushlab turadi, faqat uni yaratgan uchirishda ishlatilishi mumkin.

- `new` / `with_chaos`: `DriverCfg` asosida sokin drayver yaratiladi yoki aniq xaos konfiguratsiyasi qo'shiladi; ikkalasi ham `Rc<Self>` va `MockWake` ni qaytaradi. Noqonuniy `DriverCfg` geometriyasi har qanday drayver holati ro'yxatdan o'tkazilishidan oldin `InvalidInput` orqali rad etiladi.
- `tick`: vaqtinchalik navbatni borayotgan ro'yxatiga yuboradi va bir qadam siljitadi, ushbu qadamda yakunlangan operatsiyalar sonini qaytaradi.
- `advance_clock` / `now_ns`: qo'lda oldinga siljitish yoki simulyatsiya vaqtini o'qish.
- `chaos_stat`: hisoblagichlar snipketini olish.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: borayotgan slotlar soni, 4KB sahifalar soni, koda boshi va jami qayta tiklangan sahifalar soni.
- `raw_wait_slot_cnt`: asl tayyor kutish slotlari soni; nol bo'lsa, slot oqib ketmaganini anglatadi.
- `tcp_pair` / `uds_pair`: bir juft ulangan oqim nuqtalarini yaratish.
- `set_direct_io`: buferizatsiyasiz ochilishni qabul qilishni tanlash.
- `take_wake_cnt` / `take_wake_record`: mahalliy uyg'onish yozuvini o'qish va nolga o'tkazish; ikkinchisi bir vaqtda so'nggi marta egasining uchirishida `wake_from_core` orqali ro'yxatdan o'tgan manba yadrosini ham qaytaradi.
- `Clock` ni amalga oshiradi: `now_ns` simulyatsiya soatiga yo'naltiriladi.
- `IoDriver` ni amalga oshirish: `flush_submit` o'zak navbatini ko'chiradi, `submit_wait` faqat bitta virtual qadamni ilgarilantiradi va `timeout` ni e'tiborsiz qoldiradi, `reclaim_idle` bo'sh sahifalarni darhol qaytaradi, `local_wake` shu siklga ishoratuvchi uyg'otish tanasini qaytaradi. Mock haqiqiy parokni park qilmaydi: tarmoq va fayl holati egar parok tegishli, ikki qadam oralig'ida amalni bajaradigan tashqi manba yo'q; uzoq masofadan uyg'otish faqat egar parokini `unpark` qiladi, kuzatish uchun haqiqiy park kerak. Haqiqiy bloklash deterministikni buzadi va Miri tekshirishiga imkon bermaydi, shuning uchun kutish semantikasi chaqiruvchi tomonidan bajarilishni so'roq qilish va qayta ilgarilantirishni talab qiladi, yadro `submit_wait` ni bloklash semantikasi bo'yicha tushunish kerak emas.
- Shuningdek `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` va `FsDriver` ni amalga oshiradi, fayllar va soketlar so'rovlari bir xil borayotgan ro'yxatga joylashtiriladi.

### Xaos sozlamalari va hisoblagichlar

`ChaosCfg` xato foizini tavsiflaydi, foiz maydonlari `with_*` usullari orqali sozlanishda 100 ga kesiladi.

- `seed`: takrorlanadigan tasodifiy oqim urug'i.
- `reorder_pct`: yakunlanish tartibsizligi foizi.
- `short_io_pct`: uziluv qisqartirilish foizi.
- `short_max_len`: qisqa uziluv uchun maksimal bayt soni.
- `enobufs_pct`: boshqariladigan bufer ajratish muvaffaqiyatsizligi foizi.
- `zc_notif_delay_max`: nol nusxalash bildirishnomasidan oldingi maksimal kechikish impulslari soni; turi nol bo'lmasligini kafolatlaydi.
- `stale_cqe_pct`: kechikkan yakunlanish qoldirish foizi.
- `reclaim_every_tick`: har necha qadamda bo'sh sahifalar qayta tiklanadi, nol o'chirishni anglatadi.
- `new`: tinch sozlamalar, xato kiritilmaydi; `Default` `new(0)` ga teng.
- `stress`: yuqori intensivlikdagi sozlamalar, tartibsiz 40%, qisqa uziluv 35%, qisqa uziluv yuqori chegarasi 64 bayt, tugash 15%, bildirish kechikishi 3 qadam, kechikkin 30%, har 16 qadamda qayta tiklash.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: har bir mos maydonni qismma-qism yopish.

`ChaosStat` hisoblagichlarni saqlaydi: `submit_cnt` yuborishlar soni, `complete_cnt` bajarilishlar soni, `reorder_cnt` tartibsizliklar soni, `short_io_cnt` qisqa uzatishlar soni, `enobufs_cnt` tanqisliklar soni (hazor tanqisligi va kiritilgan tanqislik ikkalasi hisoblanadi), `zc_more_cnt` `MORE` bilan birga keladigan birinchi bajarilishlar soni, `zc_notif_cnt` bildirish bajarilishlari soni, `cancel_cnt` yo'lda tashlangan vazifalar soni, `orphan_drop_cnt` ozod etilgan yetim slotlar soni (bajarilishda ozod etilgan yetim slotlar va istalgan parokda bekor qilinishda ozod etilgan egalanmagan tugatmalar ikkalasi hisoblanadi), `stale_cqe_injected_cnt` kiritilgan kechikib kelgan bajarilishlar soni, `stale_cqe_ignored_cnt` tashlangan kechikib kelgan bajarilishlar soni, `reclaim_page_cnt` qaytarilgan sahifalar soni.

`is_enobufs` xatolikning kiritilgan tanqislik ekanligini aniqlaydi: `OutOfMemory` toifasiga klassifikatsiya qilinadi va tizim kodi kiritilgan belgi `105` ga teng. Xatolik qiymati noldan ajratiladi, hazor tanqisligi va kiritilgan tanqislik xuddi shu xatolikni qaytaradi.

### Topologiya

`MockTopo` 2 ta nohomogen xotiraga kirish nuqtasini simulyatsiya qiladi, har bir nuqta 2 ta performansi yadro va 2 ta energa samarali yadroga ega, har bir performansi yadro 2 ta superthread akasiga ega, jami 12 ta mantiqiy protsessor.

- `new` / `with_cpu_li` / `Default`: standart tartibni quradi yoki chaqiruvchi berilgan protsessorlar ro'yxati bo'yicha quradi.
- `reset_pin`: joriy uchirishdagi yadro bog'lash yozuvini tozaydi.
- `Topology`: `probe` to'rt tartibni qaytaradi, `allowed_cpu_li` protsessorlar ro'yxatini beradi, `pin_current` joriy protsessorni yozadi, `pin_verify` yozuvni tekshiradi.

### Uyg'onish

`MockWake` uch uchirishli uyg'onish uchqichi, `RemoteWake` ni amalga oshiradi.

- `wake` / `wake_from_core`: egasining uchirishida hisobni oshiradi, `wake_from_core` shuningdek manba yadrosini yozadi; boshqa uchirishda ikkalasi ham faqat `Thread::unpark` ni chaqiradi, ro'yxatni o'zgartirmaydi.
- Yordamchi yo'q qilinishidan keyin yetib kelgan uyg'onishlar ro'yxat qayta yaratilmaydi, uchirishdagi ro'yxat to'planmaydi.
- `MockDriver::take_wake_record` hisob va so'nggi manba yadrosini o'qib nolga o'tkazadi; `take_wake_cnt` faqat hisobni qaytaradi, shuningdek shu yozuvni nolga o'tkazadi.

### Soat

`MockClock` operatsion tizim vaqtini o'qimaydigan monoton soat.

- `new`: nol paytday to'xtaydi.
- `now_ns` / `tick_cnt`: joriy nanosekundlar va bajarilgan qadamlar soni.
- `advance` / `advance_ns`: vaqat oraliqi yoki nanosekundlar asosida oldinga siljitadi, to'ysib qo'shish.
- `step_tick`: berilgan nanosekundlar asosida oldinga siljitadi va qadam sonini bittaga oshiradi.
- `Clock::now_ns`: asl usul bilan bir nomli, bir xil o'qishga yo'naltiriladi.

### Fayl tizimi

`MockFs` `FsDriver` ortidagi faqat xotiradagi amalga oshirish: ildiz katalogi `/`, yo'llar `/` va `\` bilan bo'linadi va `.` hamda `..` yoqiladi, har bir ochilgan fayl uchqichga mos keladi, katalog ro'yxati nom bo'yicha saralanadi. `MockFile` raqamlangan uchqich, `Debug` ni amalga oshiradi.

- Ochishda `direct`, `create`, `create_new` va `truncate` belgilari tekshiriladi; ota yo'l katalog bo'lishi shart. Eksklyuziv yaratishda band nom (shu jumla osilib qolgan simvolik havolalar) uchun `AlreadyExists` qaytariladi va oxirgi segmentdagi havolalar kuzatilmaydi.
- Faqat qo'shib ochish yozish huquqini beradi; yozuvlar doim fayl oxiriga joylashadi. Yangi fayllar uchun chaqiruvchi beradigan ruxsat bitlari ishlatiladi, mezbon umaski qo'llanmaydi; qayta ochishda mavjud ruxsatlar o'zgarmaydi.
- O'qish va yozish huquqlari ochish rejimiga ko'ra tekshiriladi; qo'shib yozish fayl oxiriga amalga oshiriladi; bo'sh bo'lmagan yozuv faylni nol bilan kengaytiradi; bo'sh yozuv nol qaytaradi, uzunlik va vaqt tamg'asi o'zgarmaydi; `file_alloc` faqat sig'imni ajratib qo'yadi; `file_set_len` uzunlikni sozlaydi; manzil makonidan oshgan uzunlik rad etiladi, ajratish muvaffaqiyatsiz bo'lsa xotira yetishmasligi qaytariladi.
- Ro'yxatdan o'tkazilgan asl descriptorlar ro'yxatdan o'tkazilgan paytdagi ochish rejimi va inode yashovchanligini saqlab qoladi; ularni faqat bir marta qabul qilish mumkin, qabul qilishdan keyin yopish avvalgi havolani ozod qiladi.
- Katalog operatsiyalari yaratish, rekursiv yaratish, fayl olib tashlash, bo'sh katalog olib tashlash, qayta nomlash, katalog sinxronlash va ro'yxat olishni qamrab oladi; ildiz katalog olib tashlanmasligi yoki qayta nomlanmasligi kerak, qayta nomlash katalogni o'zining pastki daraxtga joylashtirilmaydi.
- Yo'l to'g'ri UTF-8 bo'lmasa, manzil fazosidan chiqib ketish, katalog bo'sh bo'lmasligi kabi holatlar mos `io::ErrorKind` ga o'zgartiriladi.

`FsDriver` ning bog'liq turi `File` `MockFile` bo'lib, usullar `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, shuningdek `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` ni o'z ichiga oladi.

`SendFileDriver` ning `send_file_raw` simulyatsiya fayldan ko'rsatilgan oralig'ni o'qib oqim nuqtasiga yozadi, haqiqiy baytlar sonini qaytaradi.

### Bufer havuzi va soketlar

`MockBufPool` `NetDriver::buf_pool_new` tomonidan yaratiladi, o'z ichiga aniq sonidagi nol boshlang'ich bloklarni saqlaydi.

- `total_cap` / `buf_len` / `free_cnt`: bloklar umumiy soni, har bir blok baytlari va joriy bo'sh soni.
- Blok olish muvaffaqiyatsizligi `ENOBUFS` xatoligini qaytaradi, kiritilgan tanqislik ham shu xuddi shu xatolikga olib keladi; `buf_acquire` va har bir boshqariladigan qabul yo'li bir xil kiritish hisoblagichini ulashadi, shuning uchun UDP boshqariladigan qabul paketlarining hazor tanqisligi mock da ham ko'rinadi.
- `MockManagedBuf` ijaradagi blok: `as_slice` boshlang'ida ishlatilgan qismini beradi, `cap` butun blok sig'imini beradi, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` va `SetLen` ni amalga oshiradi; so'ndirishda blok havuzga qaytariladi.

`MockSock` haydovchiga ro'yxatdan o'tgan soket tasi. `MockUnboundSock` haydovchi ochgan, lekin hali hodisa sikli bermagan tasi; `sock_adopt` haydovchi va egar parokni tekshiradi, tashqi tasa `Unsupported` xatoligini qaytaradi; qabul qilingan lekin egalanmagan tasalar, bu yoki boshqa parokda bekor qilinsada, tugatma raqamini haydovchining umumiy ozod qilish navbatiga yozadi, haydovchi keyingi qadamda ozod etadi, bu `UnboundSock` ning `Send` va chiziqli egallik shartnomasiga mos keladi.

`NetDriver` usullari: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` va `sock_close`; standart kutubxona soketlari uchun qo'shni olib olish usullari `Unsupported` qaytaradi.

`TcpDriver` quyidagilarni qayta yozadi: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` va `tcp_shutdown`; `tcp_connect_with` avval ulanadi, keyin buferdagi ma'lumotlarni yuboradi. Wildcard tinglashda qabul qilingan ulanishlarda mahalliy manzil sifatida mijoz qo'ng'iroq qilgan manzil ishlatiladi; vaqtinchalik portlar tugab qolsa, bog'lashda `AddrInUse` xatosi chiqadi. `listen` chaqirilmagan oqim soketida accept bajarilsa `InvalidInput` bilan yakunlanadi.

`UdpDriver` quyidagi metodlarni qayta yozadi: `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`、`udp_recv_from`、`udp_recv_connected`、`udp_recv_meta_from`、`udp_recv_batch`、`udp_send_to`、`udp_send_connected`、`udp_send_batch` va `udp_send_gso`; bundan tashqari, to'silmaydigan `try_recv_from`、`try_recv_connected`、`try_send_to`、`try_send_connected`、`try_recv_batch`、`try_send_batch` va `try_send_gso` mavjud. `udp_recv_meta_from` va to'plamli yo'l bir xil metama'lumotlarni qaytaradi: `len` qabul qilish buferi sig'imidan oshmaydi, `truncated` bayrog'i datagram kesilganini bildiradi, segment o'lchamlari va ECN bitlari o'zgarisiz saqlanadi; standart `udp_recv_managed_from` `buf_acquire` orqali blok oladi va boshqa boshqariladigan blok olishlar bilan resurslar tugashi nosozligini birgalikda kiritadi. Standart segmentlangan yuk 1472 bayt, datagramlar uchun vaqtinchalik portlar 50000 dan boshlab ajratiladi; ular tugab qolsa, bog'lanishda `AddrInUse` xatosi qaytariladi.

`UdsDriver` quyidagilarni qamrab oladi: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` va `uds_shutdown`; yo'l eshik jadvali bir xil yo'lni faqat bir marta bog'lashni ta'minlaydi, mahalliy manzil belgilanmagan manzil bilan ifodalanadi.

### Xaos simulyatsiyasini kengaytirish

- `ExtChaosCfg` va `ExtChaosStat`: mos ravishda katalog kuzatuvining to'lishi (`watch_overflow_pct`), tartibsizlik (`watch_reorder_pct`), bayt qulfi to'qnashuvi (`lock_conflict_pct`), UDS qo'li kvota cheklovi (`handle_quota_cap`) va boshqaruv xabarini qisqartirish (`cmsg_trunc_pct`) kiritiladi.
- Qamrov shartnomasi: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, qattiq havola, yumshoq havola, diapazon qulfi, vaqt belgisi va vektor o'qish/yozish), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` va `TtyDriver`, barchasi yagona yadroda tizim chaqiruvsiz ishlashni saqlaydi va Miri qat'iy tekshiruvida moslashadi.
- Tegishli desriptorlar: `MockDirWatch`、`MockMountWatch`、`MockShm`、`MockSignal`、`MockRawGuard`; `MockDriver::proc_record` ushbu pid uchun `MockSpawnRecord` ni qaytaradi, unda dastur, parametrlar, muhit, ish katalogi, meros qilingan desriptorlar, yuborilgan signallar hamda kutilmoqda bo'lgan holat qayd etiladi.

## Performans bahosi tafsiloti

${ ./bench/detail.md }
