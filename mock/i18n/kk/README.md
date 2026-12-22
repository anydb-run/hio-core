# hio_mock

hio-ның анықталған хаос бекендісі бір ядролы оқиға цикліне қайталанатын ақау енгізуін, таза жадыдағы файлдық жүйесі мен желіні, сондай-ақ қолмен ілгерілететін сағатты ұсынады. Ол аяқталу негізделген операциялардың жіберілуін, аяқталуын, болдырмалуын және жиналуын бір тест цикліне орналастырады, бұл нөл копиялау, буфер жалғау және бет жинау жолдарын нақты ядросыз қайталап тексеруге мүмкіндік береді.

## Өнімділік бағалау

${ ./bench.md }

## Негізгі ерекшеліктер

- Біртұтас ядролы қателікті енгізу: барлық операциялар бір тізбедегі драйверде кезекке тұрады, тиек бойынша ретсіз аяқталу, қысқа трансмиссия, басқарылатын буфердің толуы және кеш аяқталу енгізіледі.
- Беттік слот кестесі: `PagedSlab` 4KB беттерде 64 кезектегі слотты сыйдырады, толық бос беттер экспоненциальды көшпелі орташа деңгей бойынша циклдік немесе қолмен қайта өңдеу кезінде босатылады; қайта өңдеу `gen_floor`-ды көтереді, кеш аяқталу қайта пайдаланылған слотқа тие бермейді.
- Екі кезеңді нөл копиялау: `tcp_send_zc` алдымен `MORE` белгісі бар аяқталуды қабылдайды, буферді әлі ядро ұстайды, содан кейін `NOTIF` тапсырманы оятады және сол бөлікті қайтарады; тапсырма тасталғанда, `hio_slab::RawGuard` токен иелікті қуыста сақтайды, хабарлама жеткенде ғана босатады.
- Қабілет сәйкестігі: `cap()` тек нақты іске асырылған қабілеттерді жариялайды, жады-желісінің ядролық TLS сипаттамасы жоқ, сондықтан `ktls` жалған.
- Тек жадтағы бэкэнд: `MockFs` каталогтар ағашы мен файл мазмұнын сақтайды, `MockNet` байттық сақина арқылы ағын шеттерін жалғайды; дерек пакеттері топтап жіберу-қабылдауды, бөліп жүктеуді, қосылған күйде жіберу-қабылдауды (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL мен ашық конгестиялық хабарлау биттерін қолдайды.
- Жадтағы сигнал енгізу: `SignalState` слоттар бос тізбегі арқылы `MockSignal` тыңдауын ұстайды, `inject_signal` мен `inject_signal_err` сигнал биттік картасы бойынша лач арқылы жеткізу мен ақауды орындайды, қатарғы `await` арасында оқиғалар жоғалмайды, жүйелік шақыру мен атомдық команда қажет емес.
- Қолмен сағат: `MockClock` операциялық жүйе уақытын оқимайды, тесттік цикл қадаммен алға жылжытады, драйвер әр қадамда нақты бір миллисекунд алға жылжиды.
- Тиек қайталануы: бірдей `ChaosCfg` тиегі бірдей қателік тізбегін береді, санағыштар мен слот-бет өзгерістері рет-ретімен салыстырылуы мүмкін.

## Файлдар жайы

| Файл                     | Мазмұны                                                                                              |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Модульді экспорттау, ашық интерфейстердің бәрі пакет тамырынан импортталады.                         |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` және кездейсоқ ағын.                              |
| `src/clock.rs`           | `MockClock` және әр миллисекундтың наносекунд тұрақтысы.                                             |
| `src/wake.rs`            | `MockWake`, тізбелік ояну тіркелеуі және драйвер нөмірі.                                             |
| `src/signal.rs`          | `SignalState`, `MockSignal` және сигнал слот бос тізбегі.                    |
| `src/topo.rs`            | `MockTopo` және бекітілген 12 процессор жайымы.                                                      |
| `src/fs/`                | `MockFs` тек жадтағы каталог ағашы мен `MockFile` дескрипторлары.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver` мен `FsBulkDirDriver` жадтағы іске асырылымы.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` және `MockUnboundSock`.                       |
| `src/net_ext.rs`         | `NetExtDriver` реттеу, оқу және дерек пакеттерін хэштеу.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` және `TtyDriver` эмуляциясы, сондай-ақ `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` және `UdsHandlePassDriver` эмуляциясы. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` және кеңейтілген қателіктерді енгізу санағыштары.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, операциялар кезегі және әр түрлі асинхронды тапсырмалар.                        |
| `examples/mock_chaos.rs` | Толық демо: топология, нөл көшіру, болдырмау, файлдар, жалғау буферлері, бет қайта өңдеу және сағат. |

## Пайдалану және интерфейс

```rust
//! Бір тредте анықталған хаос бекендісін қоздыру: симуляция топологиясын анықтау, екі кезеңді нөл копиялаумен жіберу,
//! ядро буферді ұстап тұрған кезде future-ті болдырмау, симуляциялық файлды симуляциялық сокетке ағын ретінде жіберу,
//! басқарылатын қабылдау буферін жалғау және 4KB қуыс бетін тарқату.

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

/// Қайталанатын ақау ағынының тұқымдасы.
const SEED: u64 = 0x5eed_cafe;
/// Нөл копиялау демоныңының жүктемесі.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Симуляциялық файлға жазатын жүктеме.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Басқарылатын қабылдауға жіберілетін жүктеме.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Бір симуляциялық миллисекундтың наносекунд саны.
const NS_PER_MS: u64 = 1_000_000;
/// Бет тарқату демосында жіберілген қуыс саны, екі 4KB беттен артық.
const BURST_CNT: usize = 130;

/// Цикл қадамы аралығында `fut`-ті аяқталғанша сұрау.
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

/// 12 CPU, 2 түйін топологиясын және бір ядро орналасуын басып шығару.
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

/// Екі кезеңді нөл копиялау жіберілісін орындап, сол буферді қайтару.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Бірінші кезең: ядро `MORE` жеткізеді және буферді ұстайды.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Екінші кезең: `NOTIF` future-ті оятады және сол буферді қайтарады.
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

/// Ядро буферді ұстап тұрған кезде нөл копиялау future-ті тастау.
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

  // Future жоқ болды, бірақ қуыс әлі буферді ұстайды.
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

/// Симуляциялық файлға жазу, орын босату және оны симуляциялық сокетке ағын ретінде жіберу.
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

/// Басқарылатын қабылдау буферін жалғау және енгізілген тапшылыққа төзу.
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

/// Бірнеше қуыс бетін толтыру, содан бос беттерді бөлгішке қайтару.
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
  // Жиналған беттің кешіктірілген аяқталуы келіп, тасталғанша күту.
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

/// Екі сағатты оқу және драйвер уақытын қолмен ілгерілету.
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

/// Хаос қозғалтқышы жинаған санағыштарды басып шығару.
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

Толық іске қосылатын демонстрацияны [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) мекенжайынан көріңіз.

## Интерфейс

### Драйвер және платформа

`MockPlatform` `Platform`-ды іске асырады: `probe_topo` `MockTopo`-ны қайтарады, `new_driver` драйвер мен ояну сақтайынысын қайтарады; байланыстырылған түрлер `Topo`, `Wake` және `Driver` сәйкесінше `MockTopo`, `MockWake` және `MockDriver`.

`MockDriver` бүкіл тесттік циклдің күйін ұстайды, оны қалыптастырған тізбеде ғана пайдалануға болады.

- `new` / `with_chaos`: `DriverCfg` негізінде тыныш драйверді жасайды немесе анық хаос конфигурациясымен қосады; екеуі де `Rc<Self>` пен `MockWake` қайтарады. Жарамсыз `DriverCfg` геометриясы кез келген драйвер жағдайы тіркелмес бұрын-ақ `InvalidInput` арқылы қабылданбайды.
- `tick`: уақытша кезекті кезектегі тізімге жіберіп, бір қадам алға жылжыту, осы қадамда аяқталған операциялар санын қайтару.
- `advance_clock` / `now_ns`: қолмен алға жылжыту немесе модельдеу уақытын оқу.
- `chaos_stat`: санағыштар сәтін алу.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: кезектегі слоттар саны, 4KB беттер саны, код бастамасы және жиынтық қайта өңделген беттер саны.
- `raw_wait_slot_cnt`: дайын күту слоттарының бастапқы саны; нөл болса, слот ағыны жоқ деген сөз.
- `tcp_pair` / `uds_pair`: қосылған ағынды ұштар жұбын құру.
- `set_direct_io`: буферсіз ашу қабылдауды таңдау.
- `take_wake_cnt` / `take_wake_record`: жергілікті ояну жазбаларын оқу және нөлдеу; екіншісі соңғы жазба кезінде иеленуші тізбе арқылы `wake_from_core` жолымен тіркелген көз ядросын қайтарады.
- `Clock`-ты іске асыру: `now_ns` модельдік сағатқа жіберіледі.
- `IoDriver` іске асыру: `flush_submit` уақытша кезекті көшіреді, `submit_wait` тек бір виртуалды қадамды ілгерілетеді және `timeout`-ті елемейді, `reclaim_idle` бос беттерді бірден жинайды, `local_wake` осы циклге сүйемеленетін ояту сөйлеуін қайтарады. Мок нақты тредтерді park етпейді: желі мен файл күйі иелік тредке тиесілі, екі қадам арасында операцияны аяқтайтын сыртқы дереккөз жоқ; алыс ояту тек иелік тредті `unpark` етеді, бақылау үшін нақты park қажет. Нақты блоктау анықталғандықты бұзады және Miri тексеруін тоқтатады, сондықтан күту сөздігі шақырушы жақта аяқталуды сұрап, қайта ілгерілетуі керек, ядролық `submit_wait` блоктау сөздігі ретін түсінбеу керек.
- Бір мезетте `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` және `FsDriver`-ды іске асырып, файлдар мен сокет сұраныстарын бірдей кезектегі тізімге салады.

### Хаос конфигурациясы және санағыштар

`ChaosCfg` қателік жиілігін сипаттайды, пайыздық өрістер `with_*` әдістері арқылы орнатылғанда 100-ге дейін кесіледі.

- `seed`: қайталанатын кездейсоқ ағынның тиегі.
- `reorder_pct`: аяқталудың ретсіз пайызы.
- `short_io_pct`: трансмиссияның қысқартылған пайызы.
- `short_max_len`: қысқа трансмиссияның максималды байт саны.
- `enobufs_pct`: басқарылатын буферді бөлу қатесінің пайызы.
- `zc_notif_delay_max`: нөлдік көшіру хабарламасына дейінгі ең көп кідіріс ритмі; тип нөл емес екенін кепілдік береді.
- `stale_cqe_pct`: кеш аяқталуды қалдыратын пайыз.
- `reclaim_every_tick`: қанша қадам сайын бос бетті қайта өңдеу, нөл – өшу.
- `new`: тыныш конфигурация, қателік енгізілмейді; `Default` `new(0)`-ға тең.
- `stress`: жоғары қарқындылық конфигурациясы, ретсіз 40%, қысқа трансмиссия 35%, қысқа трансмиссия лимиті 64 байт, толу 15%, хабарлама кідірісі 3 қадам, кеш 30%, әр 16 қадам сайын қайта өңдеу.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: сәйкес өрістерді жекелеп бастыру.

`ChaosStat` санағыштарды сақтайды: `submit_cnt` жіберу саны, `complete_cnt` аяқтау саны, `reorder_cnt` тәртіпсіз саны, `short_io_cnt` қысқа тасымал саны, `enobufs_cnt` тапшылық саны (жинақтау тапшылығы мен енгізілген тапшылық екеуі де саналады), `zc_more_cnt` `MORE` бар алғашқы аяқтау саны, `zc_notif_cnt` хабарлама аяқтау саны, `cancel_cnt` жолдағы тапсырмалар тасталу саны, `orphan_drop_cnt` босатылған жетім қуыс саны (аяқталғанда босатылған жетім қуыстар мен кез келген тредте ыдырағанда босатылған қабылданбаған тұлғаарналар саналады), `stale_cqe_injected_cnt` енгізілген кешіктірілген аяқтау саны, `stale_cqe_ignored_cnt` тасталған кешіктірілген аяқтау саны, `reclaim_page_cnt` жиналған бет саны.

`is_enobufs` қатенің енгізілген тапшылық екенін анықтайды: санат `OutOfMemory`, және жүйе коды енгізу белгісі `105`-ке тең. Қате мәні нөл бөлу, жинақтау тапшылығы мен енгізілген тапшылық бір қатені қайтарады.

### Топология

`MockTopo` 2 біріктірілмеген жадыға қол жеткізу торабын модельдейді, әр торапта 2 қуат ядросы мен 2 энергия тиімді ядро, әр қуат ядросы 2 гиперсызық серігін қосады, барлығы 12 логикалық процессор.

- `new` / `with_cpu_li` / `Default`: әдістелген жайымды құру, немесе шақырушы берген процессор тізімі бойынша құру.
- `reset_pin`: ағымдағы тізбенің бекіту жазбасын тазалау.
- `Topology`: `probe` бекітілген жайымды қайтарады, `allowed_cpu_li` процессор тізімін береді, `pin_current` ағымдағы процессорды жазып алады, `pin_verify` жазбаны тексереді.

### Ояну

`MockWake` – тізбелік ояну сақтайынысы, `RemoteWake`-ті іске асырады.

- `wake` / `wake_from_core`: иеленуші тізбеде санақты өсіреді, `wake_from_core` қосымша көз ядросын жазып алады; басқа тізбеде екеуі де тек `Thread::unpark` шақырады, тіркеме кестесін өзгерте алмайды.
- Драйвер жойылғаннан кейін келген ояну тіркеме жазбасын қайта құрмайды, тізбелік тіркеме кестесі қалмайды.
- `MockDriver::take_wake_record` санақты және соңғы көз ядросын оқып нөлдейді; `take_wake_cnt` тек санақты қайтарады, сонымен бірге осы жазбаны нөлдейді.

### Сағат

`MockClock` – операциялық жүйе уақытын оқымайтын монотонды сағат.

- `new`: нөл сәтінде тұрады.
- `now_ns` / `tick_cnt`: ағымдағы наносекунд саны және атқарылған қадам саны.
- `advance` / `advance_ns`: уақыт аралығы немесе наносекунд саны бойынша алға жылжыту, толу қосылуы.
- `step_tick`: берілген наносекунд санын алға жылжытып, қадам санын бірге өсіреді.
- `Clock::now_ns`: өзгеше әдіспен бірдей ат, осы оқуды алға жылжытады.

### Файл жүйесі

`MockFs` – `FsDriver`-дың артындағы таза жадыдағы іске асыру: тамыр қата `/`, жолдар `/` және `\` бойынша бөлініп `.` және `..` жоқтары түсіріледі, әр ашылған файлға бір сақтайын сәйкес, қаталар тізімі ата бойынша реттеледі. `MockFile` – нөмірленген сақтайын, `Debug`-ты іске асырады.

- Ашу кезінде `direct`, `create`, `create_new` және `truncate` белгілері тексеріледі; ата-ана жолы каталог болуы керек, эксклюзивті жасау кезінде бос емес атауға (ілініп қалған символикалық сілтеме қоса) тап болса, `AlreadyExists` қайтарылады және соңғы бөліктегі сілтеме бойынша өтпейді.
- Тек қосу режимінде ашу жазу құқығын береді, жазу әрқашан файлдың соңына орындалады; жаңа файл жасау кезінде шақырушы берген рұқсат биттері қолданылады, хост umask-і есепке алынбайды; қайта ашу бар рұқсаттарды өзгертпейді.
- Оқу-жазу рұқсаттары ашу кезінде белгіленген режим бойынша тексеріледі; қосу жазуы файлдың соңына орындалады; бос емес жазу файлды нөлге дейін кеңейтеді; бос жазу нөл қайтарады, ұзындық пен уақыт белгісі өзгермейді; `file_alloc` тек сыйымдылықты алдын ала бөледі; `file_set_len` ұзындықты өзгертеді; мекенжай кеңістігінен асатын ұзындық қабылданбайды, ал алдын ала бөлу сәтсіз болса, жад жетпейді деген қате қайтарылады.
- Тіркелген бастапқы дескриптор тіркелген кездегі ашу режимін және inode-тің тіршілігін сақтайды; оны тек бір рет иемденуге болады, иемденгеннен кейін жабу бастапқы сілтемелерді босатады.
- Қата операциялары құруды, рекурсивті құруды, файл өшуді, бос қата өшуді, ата алмастыруды, қата синхронизациясын және тізімдеуді қамтиды; тамыр қатаны өшіру немесе ата алмастыруға болмайды, ата алмастыру қатаны өз астындағы ағашқа жылжыта алмайды.
- Жол заңды UTF-8 болмаған, диапазон адрес кеңістігін асып кеткен, қата бос емес сияқты жағдайлар сәйкес `io::ErrorKind`-ке сәйкестендіріледі.

`FsDriver`-дың байланыстырылған `File` түрі `MockFile`, әдістер: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, сондай-ақ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`-дың `send_file_raw` модельдік файлдан белгіленген аралықты оқып, ағынды ұшқа жазады, нақты байт санын қайтарады.

### Буфер пішіні және сокеттер

`MockBufPool` `NetDriver::buf_pool_new` арқылы құрылады, белгілі санынан нөлмен басталған блоктерді сақтайды.

- `total_cap` / `buf_len` / `free_cnt`: блоктар жалпы саны, әр блоктың байт саны және ағымдағы бос саны.
- Бөлік алу сәтсіз болса `ENOBUFS` хабарланады, енгізілген тапшылық та сол қатеден өтеді; `buf_acquire` және барлық басқарылатын қабылдау жолдары бір енгізу санағышын бөліседі, сондықтан UDP басқарылатын қабылдаудағы жинақтау тапшылығы мокта да көрінеді.
- `MockManagedBuf` – жалғанған блок: `as_slice` бастапқы бөлініп орындалған бөлігін береді, `cap` бүкіл блок сыйымдылығын береді, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` және `SetLen`-ді іске асырады; талдану кезінде блокты пішінге қайтарады.

`MockSock` драйверде тіркелген сокет сөйлеуі. `MockUnboundSock` драйвер ашқан, бірақ оқиға цикліне әлі берілмеген сөйлеу; `sock_adopt` драйвер мен иелік тредті сараптайды, бөтен сөйлеу `Unsupported` ретінде хабарланады; қабылданған, бірақ қабылданбаған сөйлеу осы тредте болсын, басқа тредте болсын ыдырағанда, тұлғаарна нөмірін драйвердің ортақ босату кезегіне жазады, драйвер келесі қадамда босатады, бұл `UnboundSock`-тің `Send` және сызықтық иелік шартына сәйкес келеді.

`NetDriver` әдістері: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` және `sock_close`, стандартты кітапхана сокеттерден қолдау екі әдісі `Unsupported` қайтарады.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` және `tcp_shutdown` әдістерін қайта жазып береді; `tcp_connect_with` алдымен қосылып, содан кейін буферді жібереді. Жалпы тыңдау арқылы қабылданған қосылыстарда жергілікті мекенжай ретінде клиенттің қоңырау шалған нысанасы қолданылады; уақытша порттар таусылса, байлау кезінде `AddrInUse` қатесі қайтарылады. `listen` шақырылмаған ағынды сокетте accept орындалса, ол `InvalidInput` арқылы аяқталады.

`UdpDriver` `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` және `udp_send_gso` әдістерін қамтиды; сонымен қатар бөгелмейтін `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` және `try_send_gso` әдістері бар. `udp_recv_meta_from` және топтап қабылдау жолдары бірдей метадеректерді хабарлайды: `len` қабылдау буферынің сыйымдылығынан аспайды, `truncated` дерек пакетінің қысқартылғанын белгілейді, ал сегмент өлшемдері мен ECN биттері өзгеріссіз сақталады; стандартты `udp_recv_managed_from` `buf_acquire` арқылы блок алады және таусылғанда басқа басқарылатын блок алулармен ортақ таусылу енгізуін пайдаланады. Стандартты сегменттік жүктеме — 1472 байт, дерек пакеттерінің уақытша порттары 50000-нан бастап тағайындалады, ал порттар таусылғанда `AddrInUse` қатесі қайтарылады.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` және `uds_shutdown`-ды қамтиды; жол мониторинг кестесі бір жолға бір ғана байлауға рұқсат береді, жергілікті адрес анықталмаған адреспен білдіріледі.

### Кеңейтілген хаос симуляциясы

- `ExtChaosCfg` және `ExtChaosStat`: сәйкесінше каталог тыңдауының артық өлшемі (`watch_overflow_pct`), ретсіздік (`watch_reorder_pct`), байттық құлып қақтығысы (`lock_conflict_pct`), UDS десекел квотасының жоғарғы шегі (`handle_quota_cap`) және басқару пакетінің кесілуі (`cmsg_trunc_pct`) енгізіледі.
- Қамту келісімі: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, қатаң сілтеме, жұмсақ сілтеме, аралық құлып, уақыт белгісі және векторлық оқу/жазу), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` және `TtyDriver` — барлығы бір ядролық, жүйелік шақырусыз және Miri қатты тексеруіне бейімделеді.
- Сәйкес дескрипторлар: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` осы pid-ге тиесілі `MockSpawnRecord` объектісін қайтарады, онда бағдарлама, параметрлер, орта, жұмыс каталогы, мұра етілген дескрипторлар, жіберілген сигналдар және асыра тұрған күй жазылады.

## Өнімділік бағалау мәліметтері

${ ./bench/detail.md }
