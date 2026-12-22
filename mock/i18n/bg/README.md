# hio_mock

Детерминиран хаотичен бекенд на hio, осигуряващ възпроизвеждаемо инжектиране на повреди, чистомеморен файлов систем и мрежа и ръчно насъстяван часовник за едноядрен събитиев цикъл. Поставя подаване, завършване, отмяна и освобождаване на операции от завършващ тип в един и същ тестов цикъл, така че пътищата за нулево копиране, заеми на буфери и освобождаване на страници могат да се валидират многократно без реално ядро.

## Оценяване на производителността

${ ./bench.md }

## Основни характеристики

- Едроядрова инжекция на повреди: всички операции се подреждат в опашката на драйвъра в един и същ поток; по семенце се инжектират завършвания в разстроен ред, съкратени трансфери, изчерпване на управлявани буфери и закъснели завършвания.
- Пейджингувана таблица със слотове: `PagedSlab` побережда до 64 слотове в движение в страници от 4 KB; напълно празни страници се освобождават при периодично или ръчно възстановяване според нивото на експоненциално средно преместване; възстановяването повдига `gen_floor`, така че закъснели завършвания не угадят повторно използвани слотове.
- Двуетапено нулево копиране: `tcp_send_zc` първо получава завършване с `MORE`, буферът все още е държан от ядрото, след което `NOTIF` събужда задачата и връща същия блок; когато задачата бъде изхвърлена, токенът `hio_slab::RawGuard` оставя собствеността в слота и освобождаването става едва при пристигане на нотификацията.
- Възможностна съответност: `cap()` декларира само възможностите на реалната реализация, мрежата в паметта няма описания на TLS в ядрото, следователно `ktls` е фалшиво.
- Бекенд изцяло в паметта: `MockFs` съхранява дървото на директории и съдържанието на файловете, `MockNet` свързва крайните точки на потоците чрез байтов пръстен, datagramите поддържат пакетно изпращане и приемане, офлоад на сегменти, изпращане и приемане при установена връзка (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL и явен бит за известяване за претоварване.
- Инжектиране на сигнали в паметта: `SignalState` поддържа слушатели на `MockSignal` чрез списък със свободни слотове, `inject_signal` и `inject_signal_err` защелкват доставките и грешките според битовата карта на сигналите, без загуба на събития между последователни `await` и без нужда от системни извиквания и атомарни инструкции.
- Ръчен часовник: `MockClock` не чете системното време на ОС; тестовият цикъл го напредва стъпка по стъпка, а драйвърът фиксирано напредва с един милисекунда на всяка стъпка.
- Възпроизводимост по семенце: едно и също семенце на `ChaosCfg` генерира една и съща последователност от повреди; промените в броителите и в слотовете/страниците могат да се сравняват стъпка по стъпка.

## Файлова структура

| Файл                     | Съдържание                                                                                                                 |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Експорт на модули; всички публични интерфейси се импортират от корена на пакета.                                           |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` и случаен поток.                              |
| `src/clock.rs`           | `MockClock` и константата наносекунди за милисекунда.                                                                      |
| `src/wake.rs`            | `MockWake`, потоково-локална регистрация на събуждане и номер на драйвър.                                                  |
| `src/signal.rs`          | `SignalState`, `MockSignal` и свободен списък със слотове за сигнали.                                |
| `src/topo.rs`            | `MockTopo` и фиксирана конфигурация с 12 процесора.                                                                        |
| `src/fs/`                | `MockFs` – дърво на директории изцяло в паметта и дръжки `MockFile`.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | Паметни реализации на `FsExtDriver` и `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` и `MockUnboundSock`.                                                |
| `src/net_ext.rs`         | `NetExtDriver` – настройване, сондиране и хеширани datagramи.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` и `TtyDriver` – емуляция, както и `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` и `UdsHandlePassDriver` – емуляция. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` и разширени броячи за инжектиране на повреди.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, опашки на операции и различни асинхронни задачи.                        |
| `examples/mock_chaos.rs` | Пълна демонстрация: топология, нулево копиране, отменяне, файлове, заеми на буфери, възстановяване на страници и часовник. |

## Използване и интерфейс

```rust
//! На едно нишко управлява детерминиран хаотичен бекенд: откриване на симулационна топология, изпращане с двеетапно нулево копиране,
//! отмяна на future, докато ядрото все още държи буфера, стриймиране на симулиран файл в симулиран сокет,
//! заема на управляван приемен буфер и свиване на 4KB слот-страници.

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

/// Сиймълово число за възпроизвеждаем поток от повреди.
const SEED: u64 = 0x5eed_cafe;
/// Натоварване за демо на нулево копиране.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Натоварване за писане в симулиран файл.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Натоварване, подавано към управлявано приемане.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Наносекунди в един симулиран милисекунда.
const NS_PER_MS: u64 = 1_000_000;
/// Брой подадени слотове в демо за свиване на страници, повече от две 4KB страници.
const BURST_CNT: usize = 130;

/// Поллиране на `fut` между стъпки на цикъла, докато не завърши.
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

/// Печатане на топология с 12 CPU, два възела и едно разполагане на ядро.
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

/// Изпълнява двеетапно нулево копиране изпращане и връща същия буфер.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Първа фаза: ядрото доставя `MORE` и запазва буфера.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Втора фаза: `NOTIF` събужда future-а и връща същия буфер.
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

/// Изхвърля future за нулево копиране, докато ядрото все още държи буфера.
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

  // future-ът вече е изчезнал, но слотовете все още държат буфера.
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

/// Писане в симулиран файл, резервиране на пространство и стриймиране в симулиран сокет.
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

/// Заема управляван приемен буфер и понася инжектирано изчерпване.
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

/// Пълни няколко слот-страници, после връща свободни страници на разпределителя.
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
  // Чака късно завършване на освободена страница да пристигне и бъде изхвърлено.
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

/// Чете два часовника и ръчно насъства водаческото време.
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

/// Печатане на броячи, събрани от хаотичния двигател.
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

За пълна работеща демонстрация вижте [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Интерфейс

### Драйвър и платформа

`MockPlatform` реализира `Platform`: `probe_topo` връща `MockTopo`, `new_driver` връща драйвър и дръжка за събуждане; асоциираните типове `Topo`, `Wake` и `Driver` съответно са `MockTopo`, `MockWake` и `MockDriver`.

`MockDriver` държи цялото състояние на тестовия цикъл и може да се използва само в потока, който го е създадал.

- `new` / `with_chaos`: Създава спокоен драйвер според `DriverCfg` или с явна хаотична конфигурация; и двата връщат `Rc<Self>` и `MockWake`. Невалиден `DriverCfg` се отхвърля с `InvalidInput`, преди да бъде регистрирано каквото и да било състояние на драйвера.
- `tick`: премества междинната опашка в списъка на операциите в движение и напредва с една стъпка; връща броя завършени операции за тази стъпка.
- `advance_clock` / `now_ns`: ръчно напредване или четене на симулираното време.
- `chaos_stat`: взема снимка на броителите.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: брой слотове в движение, брой страници от 4 KB, долна граница на поколение и общ брой възстановени страници.
- `raw_wait_slot_cnt`: Брой първоначални слотове за изчакване на готовност; нула означава, че няма утечка на слотове.
- `tcp_pair` / `uds_pair`: създава двойка свързани потокови крайни точки.
- `set_direct_io`: изберете дали да приемате отваряне без буфериране.
- `take_wake_cnt` / `take_wake_record`: четат и нулират локалните записи за събуждане; вторият връща и последния източен процесор, регистриран през `wake_from_core` в собствения поток.
- Реализира `Clock`: `now_ns` препратя към симулирания часовник.
- Реализира `IoDriver`: `flush_submit` премества закъслената опашка, `submit_wait` насъства само една виртуална стъпка и игнорира `timeout`, `reclaim_idle` веднага освобождава свободни страници, `local_wake` връща дръжка за събуждане, сочеща към настоящия цикъл. mock не паркира реални нишки: мрежовото и файловото състояние принадлежат на владеещата нишка, между две стъпки няма външен източник, който да завърши операция; далечното събуждане само `unpark` владеещата нишка, трябва реално паркиране за да се наблюдава. Реално блокиране също така ще счупи детерминираността и ще попречи на Miri да проверява, следователно семантиката на чакане изисква позователя да поллира завършване и отново насъства, не може да се разберва като блокираща семантика на `submit_wait` в ядрото.
- Също реализира `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` и `FsDriver`, като подрежда запитванията за файлове и сокове в един и същ списък в движение.

### Хаотна конфигурация и броители

`ChaosCfg` описва честоти на повреди; процентните поля се ограничават до 100 при задаване чрез методи `with_*`.

- `seed`: семенце за възпроизводим случаен поток.
- `reorder_pct`: процент на разстроен ред на завършванията.
- `short_io_pct`: процент на съкратени трансфери.
- `short_max_len`: максимален брой байтове за съкратен трансфер.
- `enobufs_pct`: процент на неуспешни назначения на управлявани буфери.
- `zc_notif_delay_max`: максимален брой тактове закъснение преди известяване при нулево копиране; типът гарантира ненулева стойност.
- `stale_cqe_pct`: процент на оставяни закъснели завършвания.
- `reclaim_every_tick`: на всеки колко такта се възстановяват свободните страници; нула означава изключено.
- `new`: спокойна конфигурация, без инжектиране на повреди; `Default` е еквивалент на `new(0)`.
- `stress`: интензивна конфигурация – разстроен ред 40%, съкратени трансфери 35%, лимит за съкратени 64 байта, изчерпване 15%, закъснение на уведомления 3 такта, закъснели 30%, възстановяване на всеки 16 такта.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: поотделно презаписват съответните поля.

`ChaosStat` съхранява броячи: `submit_cnt` брой подавания, `complete_cnt` брой завършвания, `reorder_cnt` брой разположени извън ред, `short_io_cnt` брой кратки трансфери, `enobufs_cnt` брой изчерпвания (изчерпване на пула и инжектирано изчерпване се броят и двете), `zc_more_cnt` брой първи завършвания с `MORE`, `zc_notif_cnt` брой нотификационни завършвания, `cancel_cnt` брой изхвърлени висящи задачи, `orphan_drop_cnt` брой освободени осиротени слотове (освободени осиротени слотове при завършване и освободени неусвоени крайници при деструкция в която и да е нишка се броят и двете), `stale_cqe_injected_cnt` брой инжектирани късни завършвания, `stale_cqe_ignored_cnt` брой изхвърлени късни завършвания, `reclaim_page_cnt` брой освободени страници.

`is_enobufs` определя дали грешката е инжектирано изчерпване: класифицирана като `OutOfMemory` и системният код е равен на инжектирания маркер `105`. Стойността на грешката нулево алотира, изчерпване на пула и инжектирано изчерпване връщат една и съща грешка.

### Топология

`MockTopo` симулира 2 възела с нехомогенен достъп до памет (NUMA), всеки възел има 2 ядра за производителност и 2 ядра за енергийна ефективност; всяко ядро за производителност има 2 hyperthreading братя – общо 12 логически процесора.

- `new` / `with_cpu_li` / `Default`: конструират по подразбиране или според списък на процесорите, даден от повикалия.
- `reset_pin`: изтрива регистрацията на привързване към ядро за текущия поток.
- `Topology`: `probe` връща фиксираната конфигурация, `allowed_cpu_li` дава списъка на процесорите, `pin_current` записва текущия процесор, `pin_verify` проверява записа.

### Събуждане

`MockWake` е междиннопотокова дръжка за събуждане, реализира `RemoteWake`.

- `wake` / `wake_from_core`: в собствения поток натрупват броиш, `wake_from_core` в записва и източния процесор; в друг поток и двата извикват само `Thread::unpark` и не променят регистрационната таблица.
- Събуждания, пристигнали след унищожаване на драйвъра, не възстановяват регистрационния запис; потоково-локалната регистрационна таблица не се задържа.
- `MockDriver::take_wake_record` чете и нулира броя и последния източен процесор; `take_wake_cnt` връща само броя и също нулира записа.

### Часовник

`MockClock` е монотонен часовник, който не чете системното време на ОС.

- `new`: спира в нулевия момент.
- `now_ns` / `tick_cnt`: текущи наносекунди и извършени стъпки.
- `advance` / `advance_ns`: напредване по интервал на време или по наносекунди, наситящо събиране.
- `step_tick`: напредва с даден брой наносекунди и увеличава броя на стъпките с едно.
- `Clock::now_ns`: същото име като вътрешния метод, препратя към същото четене.

### Файлова система

`MockFs` е чистопаметна имплементация зад `FsDriver`: кореновата директория е `/`, пътищата се разделят по `/` и `\` и се разрешават `.` и `..`, всеки отворен файл съответства на една дръжка, списъкът на директорията се сортира по име. `MockFile` е номерирана дръжка, реализира `Debug`.

- При отваряне се проверяват `direct`, `create`, `create_new` и `truncate`; родителският път трябва да е директория. Ексклузивното създаване при заето име (включително висяща символична връзка) връща `AlreadyExists`, като крайният елемент не се следва.
- Отваряне само за добавяне предоставя права за писане; записите винаги се поставят в края на файла. Новите файлове използват битовете за разрешения, предадени от извикващия, без да се прилага umask на хоста; повторно отваряне не променя съществуващите разрешения.
- Правата при четене и писане се проверяват според режима при отваряне; записите за добавяне се поставят в края на файла; непразен запис разширява файла с нули; празен запис връща нула, дължината и временната марка остават непроменени; `file_alloc` само резервира капацитет; `file_set_len` променя дължината; дължини извън адресното пространство се отхвърлят, а неуспешно резервиране връща недостиг на памет.
- Регистрираният първоначален дескриптор запазва режима на отваряне и съществуването на inode от момента на регистрацията; може да бъде поет само веднъж, а затварянето след поемане освобождава предишната препратка.
- Операциите по директории обхващат създаване, рекурсивно създаване, изтриване на файл, изтриване на празна директория, преименуване, синхронизация на директория и извличане на списък; кореновата директория не може да се изтрие или преименува, преименуването не може да премести директория в собственото ѝ поддърво.
- Нелегален UTF-8 път, надхвърляне на адресното пространство, непразна директория и подобни случаи се мапват в съответния `io::ErrorKind`.

Асоциираният тип `File` на `FsDriver` е `MockFile`, методите включват `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, както и `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` на `SendFileDriver` четe посочен интервал от симулирания файл и го записва в потокова крайна точка; връща реалния брой байтове.

### Пул от буфери и сокове

`MockBufPool` се създава от `NetDriver::buf_pool_new` и съхранява фиксиран брой нулирани блокове.

- `total_cap` / `buf_len` / `free_cnt`: общ брой блокове, брой байтове на блок и текущ брой свободни.
- Неуспех при вземане на блок съобщава `ENOBUFS`, инжектираното изчерпване също стига до същата грешка; `buf_acquire` и всички управлявани приеми споделят същия инжектиран брояч, следователно изчерпване на пула при UDP управляван прием е видимо и в mock.
- `MockManagedBuf` е зает блок: `as_slice` дава инициализираното преденство, `cap` дава пълния капацитет на блока; реализирани са `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` и `SetLen`; при унищожаване блокът се връща в пула.

`MockSock` е дръжка на сокет, регистрирана в водача. `MockUnboundSock` е дръжка, отворена от водача, но още не предадена на събитиевия цикъл; `sock_adopt` проверява водача и владеещата нишка, чужда дръжка съобщава `Unsupported`; приета, но неусвоена дръжка, независимо дали деструкция в настоящата или друга нишка, пише номера на крайника в споделяната опашка за освобождаване на водача, която водачът освобождава в следващата стъпка, в съответствие с `Send` и линейна собственост контракт на `UnboundSock`.

Методите на `NetDriver` са `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` и `sock_close`; двата метода за приемане на сокове от стандартната библиотека връщат `Unsupported`.

`TcpDriver` надписва `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`; `tcp_connect_with` първо се свързва, а след това изпраща буфера. Приеманите връзки от универсален слушател използват адреса на клиентското извикване като локален адрес; при изчерпване на временните портове свързването връща `AddrInUse`. Изпълнението на accept върху потоков сокет, върху който не е извикан `listen`, завършва с `InvalidInput`.

`UdpDriver` пренаписва `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` и `udp_send_gso`, плюс неблокиращи `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` и `try_send_gso`. `udp_recv_meta_from` и пакетният път съобщават едни и същи метаданни: `len` не надвишава капацитета на приемния буфер, `truncated` отбелязва отрязан datagram, размерите на сегментите и битовете ECN се запазват непроменени; по подразбиране `udp_recv_managed_from` получава блок чрез `buf_acquire` и споделя инжектиране на изчерпване с други управлявани получавания на блокове. По подразбиране размерът на сегмента е 1472 байта, временните портове за datagramите се разпределят от 50000; при изчерпване привързването връща `AddrInUse`.

`UdsDriver` покрива `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`; таблицата на слушане по път гарантира, че един и същ път може да се свърже само веднъж, локалата адрес се представя с несъpecified адрес.

### Разширена симулация на хаос

- `ExtChaosCfg` и `ExtChaosStat`: съответно инжектират препълване при наблюдението на директории (`watch_overflow_pct`), пренареждане (`watch_reorder_pct`), конфликти при байтови заключвания (`lock_conflict_pct`), горна граница на квотата за UDS манипулатори (`handle_quota_cap`) и отрязване на контролни съобщения (`cmsg_trunc_pct`).
- Обхванати договори: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, твърди връзки, символични връзки, заключвания на диапазони, времеви маркери и векторизирано четене и запис), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` и `TtyDriver`, като всички остават едноядрени, без системни извиквания, и са адаптирани към строгите проверки на Miri.
- Съответни дръжки: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` връща `MockSpawnRecord` за съответния pid, като записва програмата, аргументите, средата, работната директория, наследените дръжки, доставените сигнали и отложено състояние.

## Детайли за оценяване на производителността

${ ./bench/detail.md }
