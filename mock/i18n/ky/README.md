# hio_mock

hio nuң determinantтık хаос арткы кызмети, бир ядролук окуя цикли үчүн кайра түзүлгөн илгечки каталык киргизүү, таза эс тутум файл системасы жана тору, ошондой эле кол менен алдын кеткен сааттарды сунат. Ал аяктоочу операциялардын жөнөтүү, аяктоо, жокко чыгаруу жана кайра тапшырууну бир тест циклине коёт, нөл-копия, буфер ижарасы жана баракча кайра тапшыруу жолдорун чыныгы ядросуз кайра-кайра текшерүүгө мүмкүндүк берет.

## Иш өндүрүмдүүлүк баалоо

${ ./bench.md }

## Негизги өзгөчөлүктөр

- Бир ядрoluу чыңкыларды киргизүү: бардык операциялар бир эле потоктун айдоочусунда кезекке турат, жумуш менен ыңгайсыз аяктоолор, кыска өткөрүүлөр, башкаруу буферинин жетишсиздиги жана кеч аяктоолор киргизилет.
- Беттүү слот таблицасы: `PagedSlab` 4KB беттерге 64 жол болуп жаткан слотторду сактайт, толук бош беттер экспоненциалдык жылдыруу орточосу деңгээли аркылуу периоддук же кол калыбына келтирүү учурунда бошотулат; калыбына келтирүү `gen_floor` дү жогорулатат, кеч аяктоолор кайра колдонулган слотторду баспайт.
- Эки баскычтуу нөл-копия: `tcp_send_zc` алгач `MORE` менен аяктоону кабыл алат, буфер дагы ядро кармашында болот, андан кийин `NOTIF` гана кезекти ойготуп, ошол эле блокти кайра тапшырат; кезек ташталганда, `hio_slab::RawGuard` тикмени мүлктү слотто калтырат, билдирүү келгенче бошотпойт.
- Мүмкүнчүлүк ылайыктыгы: `cap()` чыныгы иштетүүчүнүн мүмкүнчүлүктөрүн гана жарыялайт, эс тутум торода ядролук TLS дескриптору жок, ошондуктан `ktls` жалган.
- Таза эстеликтеги арткы интерфейс: `MockFs` каталогдор даракчасын жана файлдардын мазмунун сактайт, ал эми `MockNet` байттык илмек аркылуу агым учтарын туташтырат; маалымат пакеттери топтомдук жөнөтүү-кабыл алууну, бөлүктөп жүктөмдү азайтууну, туташкан абалда жөнөтүү-кабыл алууну (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL жана көрсөтмөлүү кысым билдирүү биттерин колдойт.
- Эстектөрдөк сыйнал коюп берүү: `SignalState` слоттук бош тизме аркылуу `MockSignal` тыктоочту сактайт, `inject_signal` жана `inject_signal_err` сигнал бит картасы боюнча латчтап жөнөтүү жана кемчиликтерди ишке ашырат, кезектешкен `await` аралыгында окуялар жоголбойт, системдик чалуулар жана атомдук буйруктар талап кылынбайт.
- Кол саат: `MockClock` операциялык системанын убактысын окуп чыкпайт, тест цикли аркылуу кадам менен жылдырылат, айдоочу ар бир кадамда так бир миллисекунда алга жылат.
- Жумуш кайра жасалгыс: бир эле `ChaosCfg` жумушу бир эле чыңкы ыраатын берет, эсептегичтер жана слот бет өзгөрүүлөрү ар бир жолу салыштырыла берет.

## Файл жайгашуусу

| Файл                     | Мазмун                                                                                                             |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Модул экспорттору, ачык интерфейс кети пакет тамырынан импорттолот.                                                |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` жана кокустук агым.                              |
| `src/clock.rs`           | `MockClock` жана миллисекундага туура келген нано секундасы туруктуусу.                                            |
| `src/wake.rs`            | `MockWake`, поток жергиликтүү ойготуу каттоосу жана айдоо номери.                                                  |
| `src/signal.rs`          | `SignalState`, `MockSignal` жана сигнал слоттук бош тизме.                                |
| `src/topo.rs`            | `MockTopo` жана 12 процесстордуң туруктуу жайгашуусу.                                                              |
| `src/fs/`                | `MockFs` таза эстеликтеги каталогдор даракчасы жана `MockFile` кол туткалары.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` жана `FsBulkDirDriver` драйверлеринин эстеликтеги ишке ашырылышы.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` жана `MockUnboundSock`.                                     |
| `src/net_ext.rs`         | `NetExtDriver` драйверин жөндөө, маалыматты жутпай окуу жана чачылган маалымат пакеттерин иштетүү.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` жана `TtyDriver` драйверлеринин симуляциясы, ошондой эле `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` жана `UdsHandlePassDriver` драйверлеринин симуляциясы. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` жана кеңейтилген ката салуу эсептегичтери.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, операция кезеги жана ар кандай асинхрондук кезектер.                        |
| `examples/mock_chaos.rs` | Толук демонстрация: топология, нулдук копиялоо, жокко чыгаруу, файл, жашоо буфер, бет калыбына келтирүү жана саат. |

## Колдонуу жана интерфейс

```rust
//! Бир шпарда determinantтık хаос арткы кызметин иштетүү: симуляция топологиясын аныктоо, эки баскычтуу нөл-копия жөнөтүү менен,
//! ядро дагы буфер кармашында future'ну жокко чыгаруу, симуляция файл агымын симуляция сокке жөнөтүү,
//! башкарылган кабыл алуу буферин ижарага алуу жана 4KB слот баракчаларын кичирейтүү.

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

/// Кайра түзүлгөн каталык агымдын үлгүсү.
const SEED: u64 = 0x5eed_cafe;
/// Нөл-копия көрсөтүүсүнүн жүгү.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Симуляция файлга жазылган жүк.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Башкарылган кабыл алууга жөнөтүлгөн жүк.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Симуляциялган миллисекундун наносекунддору.
const NS_PER_MS: u64 = 1_000_000;
/// Баракча кичирейтүү көрсөтүүсүндө тапшырылган слот саны, эки 4KB баракчадан ашык.
const BURST_CNT: usize = 130;

/// Цикл кадамдарынын аралыгында `fut`'ну аяктайынча опрос кылуу.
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

/// 12 ЦПУ, эки түйүн топологиясын жана бир ядро жайгаштырууну басып чыгаруу.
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

/// Эки баскычтуу нөл-копия жөнөтүүнү аткаруу жана ошол эле буферди кайра тапшыруу.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Биринчи баскыч: ядро `MORE` жөнөтүп буферди сактайт.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Экинчи баскыч: `NOTIF` future'ну ойготуп ошол эле буферди кайра тапшырат.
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

/// Ядро дагы буфер кармашында нөл-копия future'ну жокко чыгаруу.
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

  // future жок болгон, бирок слот дагы буферди кармоодо.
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

/// Симуляция файлга жазуу, орун бөлүп алуу жана аны симуляция сокко агымында жөнөтүү.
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

/// Башкарылган кабыл алуу буферин ижарага алуу жана киргизилген бошотууну көтөрүү.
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

/// Бир нече слот баракчаларын толтуруу, андан кийин бош баракчаларды бөлүп берүүчүгө кайтаруу.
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
  // Кайра тапшырылган баракчанын кеч аяктоосу келген жана ташталганын күтүү.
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

/// Эки саатты окуу жана жайгаштыруу убактысын кол менен алдын кетирүү.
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

/// Хаос механизми чогулгөн эсептепчилерди басып чыгаруу.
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

Толук иштөөчү демонстрацияны [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) дарегинен караңыз.

## Интерфейс

### Айдоочу жана платформа

`MockPlatform` `Platform` дон иштейт: `probe_topo` `MockTopo` кайтарат, `new_driver` айдоочу жана ойготуу колдоочусун кайтарат; байланыштырылган типтер `Topo`, `Wake` жана `Driver` ти `MockTopo`, `MockWake` жана `MockDriver` болуп саналат.

`MockDriver` бүтөлүк тест циклинин абалын кармаша турат жана аны жараткан потоокто гана колдонсо болот.

- `new` / `with_chaos`: `DriverCfg` боюнча тынч драйверди түзөт же ага ачык түрдө хаос конфигурациясын кошот; экөө тең `Rc<Self>` жана `MockWake` кайтарат. Жараксыз `DriverCfg` драйвердин абалы катталганга чейин эле `InvalidInput` менен четтетилет.
- `tick`: даяр кезекти жол болуп жаткан тизмеге жеткирип бир кадам алдыга жылдырат, бул кадамда аякталган операциялардын санын кайтарат.
- `advance_clock` / `now_ns`: симуляциялык убактыны кол менен жылдыруу же окуу.
- `chaos_stat`: эсептегичтөрдүн учурдагы абалын алуу.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: жол болуп жаткан слот саны, 4KB бет саны, код деңгээли жана жыйынтыктолгон калыбына келтирилген бет саны.
- `raw_wait_slot_cnt`: даярдыкты күтүүчү слоттордун түпнуска саны; нөл болсо, слоттордун агып кетиши жок дегенди билдирет.
- `tcp_pair` / `uds_pair`: туташкан агым чекиттеринин жубун жаратат.
- `set_direct_io`: буферсиз ачууну кабыл алуу же албоону тандоо.
- `take_wake_cnt` / `take_wake_record`: жергиликтүү ойготуу жазуусун окуп нөлгө кайтаруу; экинчиси акыркы жолу ээ болгон потоокто `wake_from_core` аркылуу катталган булак ядрону да кайтарып берет.
- `Clock` дон иштейт: `now_ns` симуляциялык саатка жөнөтүлөт.
- `IoDriver` иштетүү: `flush_submit` убактылуу кезекти жылыштырат, `submit_wait` бир гана виртуалдык кадамды алдын кетерип `timeout`'ту эске алуу жок, `reclaim_idle` бош баракчаларды дароо кайра тапшырат, `local_wake` бул циклге багытталган ойготуу колу кайтарат. mock чыныгы шпарды парктабайт: тор жана файл абалы менгерүүчү шпарга таандык, эки кадамдын ортосунда операцияны аяктай турган сырткы булак жок; алыскы ойготуу гана менгерүүчү шпарды `unpark` кылат, байкоо үчүн чыныгы парклаш керек. Чыныгы блоктоо determinantтүүлүктү бузабыш жана Miri текшерүүсүн мүмкүн кылбашат, ошондуктан күтүү семантигасы колдонуучу аяктоону опрос кып кайра алдын кетирүүсү керек, ядролук `submit_wait` блоктоо семантигасы боюнча түшүнбөйсүз.
- Ошондой эле `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` жана `FsDriver` дон иштейт, файл жана сокет суроо-талаптарын бир эле жол болуп жаткан тизмеге коёт.

### Хаос конфигурациясы жана эсептөө

`ChaosCfg` чыңкылардын пайызын сүрөттөйт, пайыз талаалары `with_*` ыкмалары аркылуу коюлганда 100 гө чейин кесилет.

- `seed`: кайра жасалгыс кокустук агымдын жумушу.
- `reorder_pct`: аяктоолордун ыңгайсыз тартибинин пайызы.
- `short_io_pct`: өткөрүү кыскартылган пайызы.
- `short_max_len`: кыска өткөрүүнүн максималдуу байт саны.
- `enobufs_pct`: башкаруу буферини бөлүштүрүү жетишсиздигинин пайызы.
- `zc_notif_delay_max`: нөл-көчүрмө билдирүүсүнөн мурунку максималдуу задержка такталарынын саны; түрү нөлдөн айырмалуу экени кепилденет.
- `stale_cqe_pct`: кеч аяктоолорду калтыруунун пайызы.
- `reclaim_every_tick`: ар канча кадам боюнча боштук бетти калыбына келтирүү, нөл дегенде өчүрүлөт.
- `new`: тынч конфигурация, чыңкы киргизбейт; `Default` `new(0)` ге барабар.
- `stress`: жогорку катуу конфигурация, ыңгайсыз 40%, кыска өткөрүү 35%, кыска өткөрүү чектери 64 байт, жетишсиздик 15%, кабар кечигүүсү 3 кадам, кеч 30%, ар 16 кадамда калыбына келтирүү.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ар бир талааны өз алдынча жабуу.

`ChaosStat` эсептепчилерди сактайт: `submit_cnt` жөнөтүү саны, `complete_cnt` аяктоо саны, `reorder_cnt` тизимсиз саны, `short_io_cnt` кыска өткөрүү саны, `enobufs_cnt` бошотуу саны (топ бошотуу жана киргизилген бошотуу экөө тең эсептелет), `zc_more_cnt` `MORE` менен биринчи аяктоо саны, `zc_notif_cnt` билдирүү аяктоо саны, `cancel_cnt` жолдогу кезектердин ташталуу саны, `orphan_drop_cnt` бошотулган боот слоттордун саны (аяктоодо бошотулган боот слоттор менен каалаган шпарда ыдыратууда бошотулган кабыл алынбаган чекиттер экөө тең эсептелет), `stale_cqe_injected_cnt` киргизилген кеч аяктоолордун саны, `stale_cqe_ignored_cnt` ташталган кеч аяктоолордун саны, `reclaim_page_cnt` кайра тапшырылган баракчалардын саны.

`is_enobufs` катанын киргизилген бошотууба экенин аныктайт: `OutOfMemory` классына таандык, жана системалык код киргизилген белги `105`'ке барабар. Ката мааниси нөл бөлүп алуу, топ бошотуу жана киргизилген бошотуу бир эле катаны кайтарат.

### Топология

`MockTopo` 2 бирдиктүү эмес жадка жетүү түйүнүн симуляциялайт, ар бир түйүндө 2 ишмердүүлүк ядросу жана 2 энергия натыйжалуулугу ядросу бар, ар бир ишмердүүлүк ядросу 2 өткөрмө туугал менен, жалпы 12 логикалык процессор.

- `new` / `with_cpu_li` / `Default`: жергиликтүү жайгашууну жаратат, же чалуучу берген процессор тизмеси боюнча жаратат.
- `reset_pin`: азыркы потооктун ядро боно жазуусун тазалоо.
- `Topology`: `probe` туруктуу жайгашууну кайтарат, `allowed_cpu_li` процессор тизмесин берет, `pin_current` азыркы процессорду каттайт, `pin_verify` жазууну текшерет.

### Ойготуу

`MockWake` — ар-поток ойготуу колдоочусу, `RemoteWake` дон иштейт.

- `wake` / `wake_from_core`: ээ болгон потоокта эсепти кошуп барат, `wake_from_core` булак ядрону да каттайт; башка потоокта экөө тең жөн `Thread::unpark` чакырат, каттоо таблицага өзгөртпөйт.
- Айдоочу жок кылынгандан кийин келген ойготуу каттоо киржигин кайра жаратпайт, потоок жергиликтүү каттоо таблица калбайт.
- `MockDriver::take_wake_record` эсеп менен акыркы булак ядрону окуп нөлгө кайтарат; `take_wake_cnt` жөн эсепти кайтарат, ошол эле жазууну нөлгө кайтарат.

### Саат

`MockClock` — операциялык системанын убактысын окуп чыкпайт моноктондук саат.

- `new`: нөл убакытта токтотулат.
- `now_ns` / `tick_cnt`: учурдагы нано секундасы жана аткарылган кадам саны.
- `advance` / `advance_ns`: убакыт аралыгы же нано секундасы боюнча жылдыруу, насыруу менен кошуп.
- `step_tick`: берилген нано секундасын жылдырып кадам санын бирге кошот.
- `Clock::now_ns`: өз ыкмасы менен бирдей аталышта, ошол эле окууга жөнөтүлөт.

### Файл системасы

`MockFs` — `FsDriver` аркасындагы жадыдагы ишмер: тамыр директория `/`, жолдор `/` жана `\` менен бөлүнүп `.` жана `..` чечилет, ар бир ачылган файл бир колдоочу таандык, директория тизмеси аталыш боюнча тартиптелет. `MockFile` номери бар колдоочу, `Debug` дон иштейт.

- ачууда `direct`, `create`, `create_new` жана `truncate` белгилери текшерилет; ата-эне жолу каталог болушу керек. Эксклюзивдүү түзүүдө ээси бар аталыш (анын ичинде илинип калган символдук шилтеме да) кездешсе, `AlreadyExists` кайтарылат жана акыркы бөлүгүндөгү шилтеме изилденбейт.
- кошуу режиминде гана ачылса, жазуу укугу алынат жана жазуулар дайыма файлдын аягына түшөт; жаңы файл үчүн чакыруучу берген уруксат биттери колдонулат, хосттун umask'ы таасир этпейт; кайра ачканда мурдагы уруксаттар өзгөрбөйт.
- окуу-жазуу уруксаттары ачкандагы режим боюнча текшерилет; кошуу режиминдеги жазуу файлдын аягына түшөт; нөлдөн айырмалуу жазуу файлдын көлөмүн нөлгө чейин кеңейтет; бош жазуу нөлдү кайтарат, узундугу жана убакыт тамгасы өзгөрбөйт; `file_alloc` болгону орун камсыздайт; `file_set_len` узундугун өзгөртөт; даректик мейкиндиктен ашкан узундук четтетилет, ал эми орун камсыздай албаса, эстутум жетишсиз деген ката кайтарылат.
- катталган түпнуска дескриптор катталгандагы ачуу режимин жана inode'унун жашоо мөөнөтүн сактайт; аны бир гана жолу башкарууга өткөрүүгө болот, башкарууга өткөрүлгөндөн кийин жабуу мурдагы шилтемелерди бошотот.
- Директория операциялары жаратуу, рекурсивдүү жаратуу, файлды өчүрүү, бош директорияны өчүрүү, атын өзгөртүү, директорияны синхрондоштуруу жана тизме көрсөтүүнү камтыйт; тамыр директорияны өчүрүү же атын өзгөртүү болбойт, атын өзгөртүү директорияны өзүнүн бөлүгүнө жылдыра албайт.
- Жол мыйзамдуу UTF-8 эмес, диапазон мейкиндигинен чыгуу, директория бош эмес ж.б. учурлар тиешелүү `io::ErrorKind` ге таандык болот.

`FsDriver`'нун байланышкан тиби `File` `MockFile` болуп, ыкмалар: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ошондой эле `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver` дун `send_file_raw` симуляциялык файлдан берилген аралыкты окуп агым чекитине жазат, чыныгы байт санын кайтарат.

### Буфер жыйноосу жана сокеттер

`MockBufPool` `NetDriver::buf_pool_new` аркылуу жаратылат, туруктуу санды нөл башталган блоктору сактайт.

- `total_cap` / `buf_len` / `free_cnt`: блоктордун жалпы саны, ар бир блоктун байт саны жана азыркы бош саны.
- Блок алуу ийгиликсиз болсо `ENOBUFS` билдирилет, киргизилген бошотуу дагы ошол катаны жетет; `buf_acquire` жана ар кайсы башкарылган кабыл алуу жолдору бир эле киргизүү эсептепчисин бөлүшөт, ошондуктан UDP башкарылган кабыл алуунун топ бошотуусу mock-то дагы көрүнөт.
- `MockManagedBuf` жашоого берилген блок: `as_slice` башталган алдын кыймылды кайтарат, `cap` бүт блоктун сыймукун берет, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` жана `SetLen` дон иштейт; жок кылууда блоку жыйноого кайтарат.

`MockSock` драйверде катталган сокке колу. `MockUnboundSock` драйвер ачкан бирок окуя циклине берилбеген кол; `sock_adopt` драйверди жана менгерүүчү шпарды текшерет, тышкы кол `Unsupported` катасын билдирет; кабыл алынган бирок кабыл алынбаган кол каалаган шпарда ыдыратууда чекит номерин драйвердин бөлүшкөн бошотуу кезегиине жазат, драйвер кийинки кадамда бошотот, `UnboundSock`'нун `Send` жана сызыктуу мүлктүктүктүк контрактына ылайык.

`NetDriver` дун ыкмалары `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` жана `sock_close`, эки стандарттык китепкана сокеттен кабыл алуу ыкмасы `Unsupported` кайтарат.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` жана `tcp_shutdown` ыкмаларын жаңыртат; `tcp_connect_with` адегенде туташып, андан соң буферди жөнөтөт. Жалпылоочу тыңдоодо кабыл алынган туташуулар үчүн кардардын байланышкан максаттуу дареги жергиликтүү дарек катары колдонулат; убактылуу порттор бүтсө, байланыштырууда `AddrInUse` кайтарылат. `listen` чакырылбаган поток сокетинде accept аткарылса, `InvalidInput` менен аяктайт.

`UdpDriver` `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` жана `udp_send_gso` ыкмаларын ишке ашырат; мындан тышкары, бөгөтсүз `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` жана `try_send_gso` ыкмалары бар. `udp_recv_meta_from` жана топтомдук жол бирдей метаданы билдирет: `len` кабыл алуу буферинин көлөмүнөн ашпайт, `truncated` белгиси маалымат пакети кыскартылганын көрсөтөт, ал эми сегменттердин өлчөмү жана ECN биттери өзгөртүүсүз калат; демейки `udp_recv_managed_from` `buf_acquire` аркылуу блокторду алат жана башка башкарылган блоктор менен бирге алардын бүтүп калышын салуучу механизмге кошот. Демейки сегмент жүгү 1472 байт, маалымат пакеттери үчүн убактылуу порттор 50000ден баштап бөлүштүрүлөт, алар бүтүп калса, `AddrInUse` ката берилет.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` жана `uds_shutdown` дон камтыйт; жол угуу таблица бир жолду бир гана жолу байлошу мүмкүндүгү камсыз кылат, жергиликтүү адрес көрсөтүлгөн эмес адрес менен билдирилет.

### Күтүмдүү чаташуу симуляциясын кеңейтүү

- `ExtChaosCfg` жана `ExtChaosStat`: катмардык тыктоо ашымын (`watch_overflow_pct`), тартипсиздүүлүктү (`watch_reorder_pct`), байт блоктоочу кагылыштарын (`lock_conflict_pct`), UDS колдонуу чектерин (`handle_quota_cap`) жана башкаруу пакекттерин кыскартууну (`cmsg_trunc_pct`) коюп берет.
- Контракттык камсыздоо: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, катуу шилтемелер, жумшак шилтемелер, диапазондук блоктоочтор, убакыт белгилери жана вектордук окуу-жазуу), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` жана `TtyDriver` — баары бир ядролук системдик чалуусуз жана Miri катуу текшерүүгө ылайыкташтырылган.
- Тиешелүү кол туткалары: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` ушул pid үчүн `MockSpawnRecord` кол туткасын кайтарат; анда программа, аргументтер, чөйрө, иштөө каталогу, мураска алынган кол туткалары, жеткирилген сигналдар жана токтотулуп турган абал жазылат.

## Иш өндүрүмдүүлүк баалоо деталдары

${ ./bench/detail.md }
