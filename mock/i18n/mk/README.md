# hio_mock

Детерминистичкиот хаос-бекенд на hio обезбедува репродуцибилно вбризгување грешки, датотечен систем и мрежа целосно во меморија, како и часовник што се поместува рачно, за еднојадрен циклус на настани. Тој ги сместува поднесувањето, завршувањето, откажувањето и повторното преземање на операции засновани на завршување во ист тест-циклус, со што патеките за копирање со нула копии, изнајмување бафери и повторно преземање страници можат постојано да се проверуваат без вистинско јадро.

## Оценување на перформансите

${ ./bench.md }

## Клучни карактеристики

- Еднојадерно инжектирање на повреди: сите операции се ставаат во редица на возачот на истото мотче; според семето се инжикираат реаранжирани завршувања, скратени преноси, исцрпување на управувани буфери и закасни завршувања.
- Страничен систем со слотови: `PagedSlab` со страници од 4KB сместува 64 слотови во тек на пренос; целосно празните страници се ослободуваат според експоненцијално подвижно просечно ниво при периодско или рачно отповикување; отповикувањето ја подига `gen_floor`, а закасните завршувања не ќе го погодат повторно искористениот слот.
- Двофазно копирање со нула копии: `tcp_send_zc` најпрво добива завршување со `MORE`, додека баферот сè уште го држи јадрото, а дури потоа `NOTIF` ја буди задачата и го враќа истиот бафер; кога задачата ќе биде отфрлена, токенот `hio_slab::RawGuard` ја остава сопственоста во слотот и ја ослободува дури кога ќе пристигне известувањето.
- Усогласување на можностите: `cap()` ги наведува само навистина имплементираните можности; мрежата во меморија нема дескриптори за TLS на јадрото, затоа вредноста на `ktls` е false.
- Backend што работи целосно во меморија: `MockFs` го зачувува дрвото на директориумите и содржината на датотеките, `MockNet` ги поврзува крајните точки на струите со бајтовски прстен; пакетите поддржуваат групно испраќање и примање, одлагање на сегментирање, испраќање и примање преку поврзани врски (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL и бит за ECN.
- Мемориско инжектирање на сигнали: `SignalState` со слободен список на слотови го одржува надгледувањето на `MockSignal`, `inject_signal` и `inject_signal_err` според бит-мапата на сигнали ги лачат предавањата и отказите, не се губат настани помеѓу последователни `await`, без системски повици и атомски наредби.
- Рачен часовник: `MockClock` не чита системско време од оперативниот систем; тестниот циклус го напредува чекор по чекор, секој чекор го поместува за една милисекунда.
- Сејка за репродуктивност: исто семе на `ChaosCfg` дава иста низа на повреди; броечите и промените на страничните слотови може да се споредуваат чекор по чекор.

## Поделба на фајлови

| Фајл                     | Содржина                                                                                                                      |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Модулски извози; јавниот интерфејс се уведува од коренот на пакетот.                                                          |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` и случаен тек.                              |
| `src/clock.rs`           | `MockClock` и константите за наносекунди по милисекунда.                                                                      |
| `src/wake.rs`            | `MockWake`, регистар за бидење локален на мотчето и бројач на возачот.                                                        |
| `src/signal.rs`          | `SignalState`, `MockSignal` и слободен список на слотови за сигнали.                                |
| `src/topo.rs`            | `MockTopo` и фиксна распоред со 12 процесори.                                                                                 |
| `src/fs/`                | Мемориско дрво на директориуми за `MockFs` и рачки `MockFile`.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Мемориски имплементации на `FsExtDriver` и `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` и `MockUnboundSock`.                                                   |
| `src/net_ext.rs`         | Дотерување, преглед и хеширани пакети на `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Симулации на `ProcSpawnDriver`, `ShmDriver` и `TtyDriver`, како и `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Симулации на `MountWatchDriver`, `WatchDriver` и `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` и бројачи за екстензиони вбризгувања на грешки.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, редица на операции и разни асинхрони задачи.                        |
| `examples/mock_chaos.rs` | Целосна демонстрација: топологија, нула-копирање, откажување, фајлови, изнајмани буфери, отповикување на страници и часовник. |

## Користење и интерфејси

```rust
//! Извршување на детерминистичкиот хаос-бекенд на една нишка: истражување на симулираната топологија, двофазно праќање со нула копии,
//! откажување на future додека јадрото сè уште го држи баферот, проточно пренесување на симулирана датотека во симулиран сокет,
//! изнајмување управуван примен бафер и намалување на страниците со слотови од 4KB.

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

/// Семе за репродуцибилен тек на грешки.
const SEED: u64 = 0x5eed_cafe;
/// Полезен товар за демонстрацијата на копирање со нула копии.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Полезен товар за запишување во симулираната датотека.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Полезен товар што се доставува до управуваниот прием.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Број наносекунди во една симулирана милисекунда.
const NS_PER_MS: u64 = 1_000_000;
/// Број слотови поднесени во демонстрацијата за намалување страници, повеќе од две страници од 4KB.
const BURST_CNT: usize = 130;

/// Периодично го проверува `fut` помеѓу чекорите на циклусот, сè додека не заврши.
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

/// Ја печати топологијата со 12 процесори и два јазла и едно поставување на јадро.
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

/// Извршува двофазно праќање со нула копии и го враќа истиот бафер.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Прва фаза: јадрото доставува `MORE` и го задржува баферот.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Втора фаза: `NOTIF` го буди future-от и го враќа истиот бафер.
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

/// Го отфрла future-от за копирање со нула копии додека јадрото сè уште го држи баферот.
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

  // future-от веќе исчезна, но слотот сè уште го држи баферот.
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

/// Запишува во симулирана датотека, резервира простор и ја пренесува проточно во симулиран сокет.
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

/// Изнајмува управуван примен бафер и го толерира вбризганиот недостаток на ресурси.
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

/// Пополнува неколку страници со слотови, а потоа ги враќа слободните страници на алокаторот.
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
  // Чека да пристигнат и да бидат отфрлени задоцнетите завршувања за повторно преземените страници.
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

/// Ги чита двата часовника и рачно го поместува времето на драјверот.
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

/// Ги печати бројачите што ги собира механизмот за хаос.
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

Целосен работлив пример е достапен во [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Интерфејси

### Возач и платформа

`MockPlatform` ја имплементира `Platform`: `probe_topo` враќа `MockTopo`, `new_driver` враќа возач и рачка за бидење; асоцираните типови `Topo`, `Wake` и `Driver` се `MockTopo`, `MockWake` и `MockDriver` соодветно.

`MockDriver` ја држи сета состојба на тестниот циклус и може да се користи само на мотчето на кое е креирано.

- `new` / `with_chaos`: Создава мирен драйвер според `DriverCfg`, или со експлицитна хаос конфигурација; и двете враќаат `Rc<Self>` и `MockWake`. Неважечка `DriverCfg` геометрија се одбива со `InvalidInput` пред да се регистрира било каква состојба на драйверот.
- `tick`: ја внесува привремената редица во листата на активни операции и напредува еден чекор; враќа број на завршени операции во тековниот чекор.
- `advance_clock` / `now_ns`: рачно напредување или читање на симулирано време.
- `chaos_stat`: ги извлечува моментните снимки на броечите.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: број на активни слотови, број на страници од 4KB, долна граница на генерација и вкупно отповикани страници.
- `raw_wait_slot_cnt`: Број на сурови слотови за чекање на подготвеност; нула значи дека нема истекување на слотови.
- `tcp_pair` / `uds_pair`: креира пар поврзани стрим-точки.
- `set_direct_io`: избира дали да се прифати небаферирано отворање.
- `take_wake_cnt` / `take_wake_record`: чита и нулира локален запис за бидење; вториот истовремено враќа последен изворен јадар кој бил регистриран преку `wake_from_core` на сопственичкото мотче.
- Имплементација на `Clock`: `now_ns` го преправува кон симулираниот часовник.
- Имплементација на `IoDriver`: `flush_submit` ја префрла привремената редица, `submit_wait` напредува само за еден виртуелен чекор и го игнорира `timeout`, `reclaim_idle` веднаш ги повторно презема неактивните страници, а `local_wake` враќа рачка за будење што укажува на овој циклус. mock не паркира вистински нишки: состојбата на мрежата и датотеките му припаѓа на сопственичката нишка, а меѓу два чекори нема надворешен извор што би можел да заврши операции; оддалеченото будење само повикува `unpark` врз сопственичката нишка, па за да се набљудува, таа мора навистина да биде паркирана. Вистинското блокирање исто така ја нарушува детерминистичноста и му оневозможува на Miri да врши проверки, затоа семантиката на чекање бара повикувачот периодично да го проверува завршувањето и повторно да поместува, а не смее да се толкува според блокирачката семантика на `submit_wait` во јадрото.
- Истовремено имплементира `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` и `FsDriver`, ставајќи барања за фајлови и сокети во иста листа на активни операции.

### Хаосна поставка и броења

`ChaosCfg` ја опишува стапката на повреди; процентните полев се сечат на 100 кога се поставуваат преку `with_*` методи.

- `seed`: семе за репродуктивен случаен проток.
- `reorder_pct`: процент на реаранжирани завршувања.
- `short_io_pct`: процент на пресечени преноси.
- `short_max_len`: максимален број на бајти за краток пренос.
- `enobufs_pct`: процент на неуспешно алокирање на управувани буфери.
- `zc_notif_delay_max`: максимален број тактови на доцнење пред известувањето за нула-копирање; типот гарантира дека вредноста не е нула.
- `stale_cqe_pct`: процент на оставање на закасни завршувања.
- `reclaim_every_tick`: на секој колку тактови да се отповикаат неискористените страници; нула значи исклучено.
- `new`: мирна поставка, без инжектирање на повреди; `Default` е еквивалентно на `new(0)`.
- `stress`: високоинтензивна поставка, реаранжирани 40%, скратени преноси 35%, горна граница за скратени преноси 64 бајта, исцрпување 15%, одлагање на обавести 3 тактови, закасно 30%, отповикување на секој 16 тактов.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: поединечно задржување соодветни полев.

`ChaosStat` ги чува бројачите: `submit_cnt` — број поднесувања, `complete_cnt` — број завршувања, `reorder_cnt` — број случаи на нарушен редослед, `short_io_cnt` — број кратки преноси, `enobufs_cnt` — број настани на исцрпување (се вбројуваат и исцрпувањето на базенот и вбризганото исцрпување), `zc_more_cnt` — број први завршувања со `MORE`, `zc_notif_cnt` — број завршувања со известување, `cancel_cnt` — број отфрлени задачи во тек, `orphan_drop_cnt` — број ослободени осиротени слотови (се вбројуваат и осиротените слотови ослободени при завршување и неусвоените крајни точки ослободени при уништување од која било нишка), `stale_cqe_injected_cnt` — број вбризгани задоцнети завршувања, `stale_cqe_ignored_cnt` — број отфрлени задоцнети завршувања, `reclaim_page_cnt` — број повторно преземени страници.

`is_enobufs` проверува дали грешката е вбризгано исцрпување: се класифицира како `OutOfMemory`, а системскиот код е еднаков на ознаката за вбризгување `105`. Вредноста на грешката не врши алокација; исцрпувањето на базенот и вбризганото исцрпување ја враќаат истата грешка.

### Топологија

`MockTopo` симулира 2 јазли за нехомоген пристап до меморија, секое со 2 перформансни јадра и 2 јадра за ефикасност, секое перформансно јадро со 2 хипернитски брат, вкупно 12 логички процесори.

- `new` / `with_cpu_li` / `Default`: креира дефолтна распоред, или според листа на процесори дадена од повикот.
- `reset_pin`: го чисти текувото бележење за врзување на мотче.
- `Topology`: `probe` враќа фиксна распоред, `allowed_cpu_li` дава листа на процесори, `pin_current` го бележи текувиот процесор, `pin_verify` го проверува бележењето.

### Бидење

`MockWake` е рачка за бидење меѓу мотча, имплементира `RemoteWake`.

- `wake` / `wake_from_core`: на сопственичкото мотче ги собира броечите, `wake_from_core` исто така го бележи изворниот јадар; на други мотча и двете само го повикуваат `Thread::unpark`, не менуваат го регистарот.
- Бидења што пристигнуваат откако возачот е уништен не го обновуваат регистарот; локалниот на мотчето регистар не останува.
- `MockDriver::take_wake_record` ги чита и нулира броечите и последниот изворен јадар; `take_wake_cnt` враќа само броечник, исто така нулирајќи го записот.

### Часовник

`MockClock` е монотон часовник што не чита системско време од оперативниот систем.

- `new`: стои на нула момент.
- `now_ns` / `tick_cnt`: тековни наносекунди и извршени чекори.
- `advance` / `advance_ns`: напредување по времен интервал или наносекунди, сатурадно собирање.
- `step_tick`: напредување за дадени наносекунди и зголемување на бројот на чекори.
- `Clock::now_ns`: исто име како вродената метода, преправува кон истото читање.

### Фаски систем

`MockFs` е чист мемориска имплементација зад `FsDriver`: коренската фаска е `/`, патеките се делат според `/` и `\` и се отстрануваат `.` и `..`, секој отворен фајл одговара на рачка, листата на фаски се сортира според име. `MockFile` е бројчана рачка, имплементира `Debug`.

- При отворање се проверуваат `direct`, `create`, `create_new` и `truncate`; родителскиот пат мора да биде директориум, ексклузивното создавање среќава зафатено име (вклучувајќи и виси симболички линкови) и враќа `AlreadyExists`, без да ги следи последните линкови.
- Отворање само за припојување дава права за пишување, а пишувањето секогаш се случува на крајот на датотеката; новата датотека ги користи битовите за дозволи пренесени од повикувачот, без примена на umask на домаќинот; повторното отворање не ги менува постоечките дозволи.
- Читањето и пишувањето ги проверуваат правата според режимот при отворање; пишувањето за припојување се случува на крајот на датотеката; непразно пишување ја проширува датотеката со нули; празно пишување враќа нула, без промена на должина и временска ознака; `file_alloc` само резервира капацитет; `file_set_len` ја прилагодува должината; должина што надминува адресен простор се одбива, неуспешна резервација враќа недостаток на меморија.
- Регистрираните сурови рачки го задржуваат режимот на отворање и inode-от од моментот на регистрација и можат да бидат преземени само еднаш; затворањето по преземањето ја ослободува претходната референца.
- Фаски операции покриваат креирање, рекурзивно креирање, бришење фајл, бришење празна фаска, преименување, синхронизација на фаска и наведување; коренската фаска не може да се избрише или преименува, преименувањето не може да ја премести фаската во сопствено поддерево.
- Патеки кои не се валиден UTF-8, области кои надминуват адресен простор, непокрити фаски и слични се мапираат на соодветни `io::ErrorKind`.

Здружениот тип `File` на `FsDriver` е `MockFile`, а методите се `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, како и `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` на `SendFileDriver` чита одреден интервал од симулиран фајл и го пишува во стрим-точка, враќајќи го реалниот број на бајти.

### Пул на буфери и сокети

`MockBufPool` се креира преку `NetDriver::buf_pool_new`, чува фиксен број нула-иницијализирани парчиња.

- `total_cap` / `buf_len` / `free_cnt`: вкупен број парчиња, бајти по парче и тековен слободен број.
- Ако земањето блок не успее, се пријавува `ENOBUFS`, а вбризганото исцрпување исто така води до истата грешка; `buf_acquire` и сите патеки на управуван прием го делат истиот бројач за вбризгување, затоа исцрпувањето на базенот при управувано примање UDP пакети е исто така видливо во mock.
- `MockManagedBuf` е изнајмано парче: `as_slice` дава иницијализиран префикс, `cap` дава вкупен капацитет на парчето, имплементира `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` и `SetLen`; при деструкција парчето се враќа во пул.

`MockSock` е рачка за сокет регистрирана во драјверот. `MockUnboundSock` е рачка што драјверот ја отворил, но сè уште не му ја предал на циклусот на настани; `sock_adopt` ги проверува драјверот и сопственичката нишка, а за странска рачка пријавува `Unsupported`; прифатената, но сè уште неусвоена рачка, без разлика дали се уништува на оваа или на друга нишка, го запишува бројот на крајната точка во споделената редица за ослободување на драјверот, а драјверот ја ослободува во следниот чекор, во согласност со договорот за `Send` и линеарна сопственост на `UnboundSock`.

Методите на `NetDriver` се `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` и `sock_close`; двете методи за преземање од стандардна библиотека-сокети враќаат `Unsupported`.

`TcpDriver` ги прекупишува `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`; `tcp_connect_with` прво се поврзува, потоа го праќа баферот. При прифаќање врски од слушачка со жокер, локалната адреса е целта на повикот на клиентот; кога привремените порти се исцрпени, врзувањето јавува `AddrInUse`. Извршување accept на потоен сокет каде што не е повикуван `listen` завршува со `InvalidInput`.

`UdpDriver` ги преоптоварува `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` и `udp_send_gso`, а има и неблокирачки `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` и `try_send_gso`. `udp_recv_meta_from` и пакетниот пат пријавуваат исти метадата: `len` не ја надминува капацитетот на приемот бафер, ознаката `truncated` означува дека датаграмот е скратен, а големината на сегментите и ECN-битовите се зачувуваат непроменети; стандардниот `udp_recv_managed_from` зема блокови преку `buf_acquire`, при што внесувањето на исцрпување е споделено со другите управувани земања на блокови. Стандардниот сегментиран товар е 1472 бајти, привремените порти за датаграми се доделуваат почнувајќи од 50000, а кога ќе се потрошат, при врзувањето се враќа `AddrInUse`.

`UdsDriver` ги покрива `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`; табелата за патеки-слушење гарантира дека иста патека може да се врзе само еднаш; локалната адреса се претставува со неспецифицирана адреса.

### Проширена хаос-симулација

- `ExtChaosCfg` и `ExtChaosStat`: респективно инжектираат прелив на директориумско надгледување (`watch_overflow_pct`), неред (`watch_reorder_pct`), конфликти на бајтни заклучоци (`lock_conflict_pct`), горна граница на кота за UDS ручни (`handle_quota_cap`) и скратување на контролни пораки (`cmsg_trunc_pct`).
- Обухват на договори: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, тврди врски, меки врски, опсегни заклучоци, временски печати и векторско читање/пишување), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` и `TtyDriver`, сите остануваат на едно јадро без системски повици и се прилагуваат на строгите прегледи на Miri.
- Соодветни рачки: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` враќа `MockSpawnRecord` за дадениот pid, во кој се бележат програмата, параметрите, средината, работната директорија, наследените рачки, доставените сигнали и статусот на суспендираност.

## Детали од оценувањето на перформансите

${ ./bench/detail.md }
