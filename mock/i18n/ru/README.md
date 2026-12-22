# hio_mock

Детерминированный хаотный бэкенд hio, предоставляющий воспроизводимое внедрение сбоев, файловую систему и сеть чисто в памяти, а также вручную продвигаемые часы для однопоточного цикла событий. Он помещает отправку, завершение, отмену и освобождение операций с завершениями в один и тот же тестовый цикл, позволяя многократно верифицировать пути zero-copy, аренды буферов и освобождения страниц без реального ядра.

## Оценка производительности

${ ./bench.md }

## Основные особенности

- Внедрение отказов на одном ядре: все операции выстраиваются в очередь драйвера на одном потоке; по семени внедряются завершение в неправильном порядке, укороченная передача, исчерпание управляемых буферов и запоздалые завершения.
- Страничная таблица слотов: `PagedSlab` размещает 64 активных слотов в 4-КБ страницах; полностью пустые страницы освобождаются при периодическом или ручном сборе по уровню экспоненциального скользящего среднего; освобождение повышает `gen_floor`, и запоздалые завершения не попадают в переиспользуемые слоты.
- Двухфазный zero-copy: `tcp_send_zc` сначала получает завершение с `MORE`, буфер ещё удерживается ядром, затем `NOTIF` пробуждает задачу и возвращает тот же блок; при отбрасывании задачи токен `hio_slab::RawGuard` оставляет владение в слоте, а освобождение происходит только по прибытии уведомления.
- Совпадение возможностей: `cap()` декларирует только реально реализованные возможности, сеть в памяти не имеет дескриптора TLS ядра, поэтому `ktls` — ложь.
- Чисто-памятный бэкенд: `MockFs` хранит дерево каталогов и содержимое файлов, `MockNet` связывает потоковые конечные точки с помощью кольцевых буферов; для датаграмм поддерживаются пакетная отправка/приём, разгрузка по сегментам, работа в связанном режиме (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL и бит явного уведомления о переполнении.
- Инъекция сигналов в памяти: `SignalState` поддерживает наблюдение `MockSignal` через свободный список слотов, `inject_signal` и `inject_signal_err` фиксируют доставку и сбой по маске сигнала, не теряя событий между последовательными `await`, без системных вызовов и атомарных инструкций.
- Ручные часы: `MockClock` не читает время ОС; тестовый цикл продвигает его по шагам, и драйвер на каждом шаге сдвигает время ровно на 1 мс.
- Воспроизводимость по семени: одинаковое семя `ChaosCfg` порождает ту же последовательность отказов; изменения счётчиков и страниц слотов можно сравнивать шаг за шагом.

## Структура файлов

| Файл                     | Содержимое                                                                                                       |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Экспорт модулей; все публичные интерфейсы импортируются из корня пакета.                                         |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` и случайные потоки.                              |
| `src/clock.rs`           | `MockClock` и константа наносекунд в миллисекунде.                                                               |
| `src/wake.rs`            | `MockWake`, потоколокальная регистрация пробуждений и номера драйверов.                                          |
| `src/signal.rs`          | `SignalState`, `MockSignal` и свободный список сигнальных слотов.                                |
| `src/topo.rs`            | `MockTopo` и фиксированная топология из 12 процессоров.                                                          |
| `src/fs/`                | `MockFs` — чисто-памятное дерево каталогов и дескрипторы `MockFile`.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Памятная реализация `FsExtDriver` и `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` и `MockUnboundSock`.                                      |
| `src/net_ext.rs`         | Тонкая настройка, перехват и хэшированные датаграммы в `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Модели `ProcSpawnDriver`, `ShmDriver` и `TtyDriver`, а также `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Модели `MountWatchDriver`, `WatchDriver` и `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` и счётчики расширения для внедрения отказов.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, очередь операций и различные асинхронные задачи.                        |
| `examples/mock_chaos.rs` | Полная демонстрация: топология, нулевое копирование, отмена, файлы, аренда буферов, освобождение страниц и часы. |

## Использование и интерфейсы

```rust
//! Управляет детерминированным хаотным бэкендом в одном потоке: обнаруживает симулированную топологию, отправляет двухфазным zero-copy,
//! отменяет future, пока ядро ещё удерживает буфер, потоково передаёт симулированный файл в симулированный сокет,
//! арендует управляемый буфер приёма и сокращает 4KB-страницы слотов.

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

/// Значение-семя для воспроизводимого потока сбоев.
const SEED: u64 = 0x5eed_cafe;
/// Нагрузочные данные для демонстрации zero-copy.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Нагрузочные данные для записи в симулированный файл.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Нагрузочные данные для отправки в управляемый приём.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Число наносекунд в одном симулированном миллисекунде.
const NS_PER_MS: u64 = 1_000_000;
/// Число отправляемых слотов в демонстрации сокращения страниц, превышающее две 4KB-страницы.
const BURST_CNT: usize = 130;

/// Опрашивает `fut` между шагами цикла до завершения.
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

/// Выводит топологию 12 CPU и двух узлов и одно размещение на ядре.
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

/// Выполняет двухфазную zero-copy отправку и возвращает тот же буфер.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Первая фаза: ядро доставляет `MORE` и удерживает буфер.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Вторая фаза: `NOTIF` пробуждает future и возвращает тот же буфер.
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

/// Отбрасывает zero-copy future, пока ядро ещё удерживает буфер.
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

  // Future исчез, но слот всё ещё удерживает буфер.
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

/// Записывает в симулированный файл, резервирует пространство и потоково передаёт в симулированный сокет.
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

/// Арендует управляемый буфер приёма и терпит внедрённое истощение.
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

/// Заполняет несколько страниц слотов, затем возвращает свободные страницы аллокатору.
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
  // Ждёт прибытия запоздалого завершения освобождённой страницы и его отбрасывания.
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

/// Читает два часов и вручную продвигает время драйвера.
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

/// Выводит счётчики, собранные хаотным движком.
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

Полный пример запускаемого демо см. [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Интерфейсы

### Драйвер и платформа

`MockPlatform` реализует `Platform`: `probe_topo` возвращает `MockTopo`, `new_driver` — драйвер и дескриптор пробуждения; ассоциативные типы `Topo`, `Wake` и `Driver` — это `MockTopo`, `MockWake` и `MockDriver` соответственно.

`MockDriver` хранит состояние всего тестового цикла и может использоваться только в потоке, где он был создан.

- `new` / `with_chaos`: создаёт спокойный драйвер в соответствии с `DriverCfg` или с явной конфигурацией хаоса; оба возвращают `Rc<Self>` и `MockWake`. Неверный `DriverCfg` отклоняется ошибкой `InvalidInput` ещё до регистрации какого-либо состояния драйвера.
- `tick`: переносит отложенную очередь в список операций в перелёте и делает один шаг; возвращает число завершённых операций на данном шаге.
- `advance_clock` / `now_ns`: ручное продвижение или чтение симулированного времени.
- `chaos_stat`: извлекает снимок счётчиков.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: число активных слотов, число страниц 4 КБ, нижняя граница поколения и накопленное число освобождённых страниц.
- `raw_wait_slot_cnt`: исходное количество слотов ожидания готовности; ноль означает отсутствие утечек слотов.
- `tcp_pair` / `uds_pair`: создаёт пару подключённых потоковых конечных точек.
- `set_direct_io`: задаёт, принимать ли небуферизованное открытие.
- `take_wake_cnt` / `take_wake_record`: считывает и обнуляет локальную запись о пробуждениях; вторая также возвращает последнее исходное ядро, зарегистрированное в потоке-владельце через `wake_from_core`.
- Реализация `Clock`: `now_ns` пересылает запрос в симулированные часы.
- Реализует `IoDriver`: `flush_submit` переносит очередь ожидания, `submit_wait` продвигает лишь один виртуальный шаг и игнорирует `timeout`, `reclaim_idle` немедленно освобождает свободные страницы, `local_wake` возвращает дескриптор пробуждения, указывающий на данный цикл. Mock не блокирует реальные потоки: сетевое и файловое состояние принадлежат владельческому потоку, между двумя шагами нет внешнего источника, способного завершить операцию; удалённое пробуждение лишь `unpark`-ует владельческий поток — для наблюдения требуется реальный park. Реальная блокировка также нарушает детерминированность и делает невозможной проверку Miri, поэтому семантика ожидания требует от вызывающего опрашивать завершения и продвигать цикл снова, а не интерпретировать её как блокирующую семантику `submit_wait` ядра.
- Также реализует `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` и `FsDriver`, помещая запросы к файлам и сокетам в один и тот же список операций в перелёте.

### Конфигурация хаоса и счётчики

`ChaosCfg` описывает вероятности отказов; процентные поля при установке через методы `with_*` ограничиваются значением 100.

- `seed`: семя воспроизводимого потока случайных чисел.
- `reorder_pct`: процент завершений в неправильном порядке.
- `short_io_pct`: процент укороченных передач.
- `short_max_len`: максимальная длина укороченной передачи в байтах.
- `enobufs_pct`: процент неудачных аллокаций управляемых буферов.
- `zc_notif_delay_max` — максимальное число тактов задержки перед уведомлением о нулевой копии, тип гарантирует ненулевое значение.
- `stale_cqe_pct`: процент запоздалых завершений.
- `reclaim_every_tick`: период освобождения неиспользуемых страниц в тактах; ноль означает отключение.
- `new`: «тихая» конфигурация без внедрения отказов; `Default` эквивалентен `new(0)`.
- `stress`: высоконагруженная конфигурация — 40 % завершений в неправильном порядке, 35 % укороченных передач, лимит 64 байта, 15 % исчерпаний, задержка уведомления 3 такта, 30 % запоздалых, освобождение каждые 16 тактов.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: поэлементная переопределение соответствующих полей.

`ChaosStat` хранит счётчики: `submit_cnt` — число отправлений, `complete_cnt` — число завершений, `reorder_cnt` — число переупорядочений, `short_io_cnt` — число коротких передач, `enobufs_cnt` — число истощений (учитываются как исчерпание пула, так и внедрённое истощение), `zc_more_cnt` — число первых завершений с `MORE`, `zc_notif_cnt` — число уведомительных завершений, `cancel_cnt` — число отброшенных задач в пути, `orphan_drop_cnt` — число освобождённых осиротевших слотов (освобождаемые при завершении осиротевшие слоты и неусыновлённые конечные точки, освобождаемые при деструкции в любом потоке, учитываются обе), `stale_cqe_injected_cnt` — число внедрённых запоздалых завершений, `stale_cqe_ignored_cnt` — число отброшенных запоздалых завершений, `reclaim_page_cnt` — число освобождённых страниц.

`is_enobufs` определяет, является ли ошибка внедрённым истощением: категория `OutOfMemory` и системный код, равный метке внедрения `105`. Значение ошибки выделяется без аллокаций; исчерпание пула и внедрённое истощение возвращают одну и ту же ошибку.

### Топология

`MockTopo` моделирует 2 узла NUMA; каждый содержит 2 производительных ядра и 2 энергоэффективных ядра; каждое производительное ядро имеет 2 SMT-потока, итого 12 логических процессоров.

- `new` / `with_cpu_li` / `Default`: создаёт топологию по умолчанию или по списку процессоров, переданному вызывающей стороной.
- `reset_pin`: сбрасывает запись о привязке к ядру для текущего потока.
- `Topology`: `probe` возвращает фиксированную топологию, `allowed_cpu_li` выдаёт список процессоров, `pin_current` фиксирует текущий процессор, `pin_verify` проверяет привязку.

### Пробуждение

`MockWake` — дескриптор межпоточного пробуждения, реализует `RemoteWake`.

- `wake` / `wake_from_core`: в потоке-владельце инкрементируют счётчик, `wake_from_core` дополнительно фиксирует исходное ядро; в ином потоке оба просто вызывают `Thread::unpark`, не изменяя таблицу регистрации.
- Пробуждения, пришедшие после уничтожения драйвера, не восстанавливают запись в таблице; потоколокальная таблица не удерживается.
- `MockDriver::take_wake_record` читает и обнуляет счётчик и последнее исходное ядро; `take_wake_cnt` возвращает только счётчик, также обнуляя запись.

### Часы

`MockClock` — монотонные часы, не читающие время операционной системы.

- `new`: нулевая точка отсчёта.
- `now_ns` / `tick_cnt`: текущее время в наносекундах и число выполненных шагов.
- `advance` / `advance_ns`: продвижение на временной интервал или на число наносекунд; сложение с насыщением.
- `step_tick`: продвигает на заданное число наносекунд и увеличивает счётчик шагов на единицу.
- `Clock::now_ns`: одноимённый метод трейта; пересылает запрос к тому же значению.

### Файловая система

`MockFs` — реализация `FsDriver` на чистой памяти: корневой каталог — `/`, пути разбиваются по `/` и `\`, компоненты `.` и `..` разрешаются; каждому открытому файлу соответствует дескриптор, список каталогов сортируется по имени. `MockFile` — дескриптор с номером, реализует `Debug`.

- При открытии проверяются `direct`, `create`, `create_new` и `truncate`; родительский путь должен быть каталогом. При эксклюзивном создании уже занятое имя (включая висячие символические ссылки) приводит к `AlreadyExists`, при этом конечные ссылки не разрешаются.
- Открытие только для добавления сразу даёт права на запись; запись всегда выполняется в конец файла. Для новых файлов используются переданные вызывающей стороной биты прав, без применения umask хоста; повторное открытие не изменяет существующие права.
- При чтении и записи права проверяются в соответствии с режимом открытия; запись с добавлением выполняется в конец файла; ненулевая запись расширяет файл нулями; пустая запись возвращает ноль, не изменяя ни длину, ни метки времени; `file_alloc` только резервирует ёмкость; `file_set_len` изменяет длину; длина, выходящая за пределы адресного пространства, отклоняется, а неудача резервирования возвращает ошибку нехватки памяти.
- Зарегистрированные исходные дескрипторы сохраняют режим открытия и существование inode на момент регистрации; их можно перехватить только один раз, а закрытие после перехвата освобождает исходные ссылки.
- Операции с каталогами: создание, рекурсивное создание, удаление файла, удаление пустого каталога, переименование, синхронизация и перечисление; корневой каталог нельзя удалить или переименовать, каталог нельзя переместить в собственное поддерево.
- Недопустимый UTF-8 в пути, выход за пределы пространства адресов, непустой каталог и подобные ситуации отображаются в соответствующие значения `io::ErrorKind`.

Связанный тип `File` у `FsDriver` — `MockFile`, методы включают `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, а также `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` в `SendFileDriver` считывает заданный диапазон из симулируемого файла и записывает его в потоковую конечную точку, возвращая фактическое число байтов.

### Пул буферов и сокеты

`MockBufPool` создаётся через `NetDriver::buf_pool_new` и хранит фиксированное число нулевых блоков.

- `total_cap` / `buf_len` / `free_cnt`: общее число блоков, размер блока в байтах и текущее число свободных.
- Сбой при получении блока отчитывает `ENOBUFS`, внедрённое истощение приводит к той же ошибке; `buf_acquire` и все пути управляемого приёма разделяют один и тот же счётчик внедрения, поэтому исчерпание пула при управляемом приёме UDP также видимо в mock.
- `MockManagedBuf` — выданный блок: `as_slice` возвращает инициализированный префикс, `cap` — полный объём блока; реализует `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` и `SetLen`; при деструкции блок возвращается в пул.

`MockSock` — дескриптор сокета, зарегистрированный на драйвере. `MockUnboundSock` — дескриптор, открытый драйвером, но ещё не переданный циклу событий; `sock_adopt` сверяет драйвер и владельческий поток, чужой дескриптор отчитывает `Unsupported`; принятый, но неусыновлённый дескриптор при деструкции в любом потоке записывает номер конечной точки в общую очередь освобождения драйвера, где он будет освобождён на следующем шаге, что соответствует контрактам `Send` и линейного владения для `UnboundSock`.

Методы `NetDriver`: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` и `sock_close`; два метода перехвата стандартных сокетов возвращают `Unsupported`.

`TcpDriver` переопределяет `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`; `tcp_connect_with` сначала устанавливает соединение, а затем отправляет буфер. При приёме соединений с подстановочным прослушиванием в качестве локального адреса используется целевой адрес подключения клиента; при исчерпании временных портов привязка завершается ошибкой `AddrInUse`. Выполнение accept на сокете потока, для которого не вызывался `listen`, завершается ошибкой `InvalidInput`.

`UdpDriver` реализует `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` и `udp_send_gso`; дополнительно — неблокирующие `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` и `try_send_gso`. `udp_recv_meta_from` и пакетный путь сообщают одинаковые метаданные: `len` не превышает ёмкость буфера приёма, `truncated` отмечает обрезку датаграммы, размер сегмента и биты ECN сохраняются как есть; по умолчанию `udp_recv_managed_from` выделяет буфер через `buf_acquire`, общая с другими управляемыми выделениями инъекция исчерпания. По умолчанию размер полезной нагрузки сегмента — 1472 байта; временные порты датаграмм выделяются начиная с 50000, при исчерпании `bind` возвращает `AddrInUse`.

`UdsDriver` покрывает `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`; таблица прослушивания по пути гарантирует, что один путь может быть привязан только один раз; локальный адрес представлен неопределённым адресом.

### Расширенная хаотическая симуляция

- `ExtChaosCfg` и `ExtChaosStat`: инжектируют переполнение наблюдения каталога (`watch_overflow_pct`), нарушение порядка (`watch_reorder_pct`), конфликт байтовых блокировок (`lock_conflict_pct`), лимит квоты дескрипторов UDS (`handle_quota_cap`) и усечение контрольных сообщений (`cmsg_trunc_pct`).
- Покрытие контрактов: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, жёсткие и символические ссылки, диапазоновые блокировки, метки времени и векторные операции чтения/записи), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` и `TtyDriver` — все в однопоточном режиме без системных вызовов и совместимые со строгими проверками Miri.
- Соответствующие дескрипторы: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` возвращает `MockSpawnRecord` для данного pid, фиксирующий программу, аргументы, окружение, рабочий каталог, унаследованные дескрипторы, доставленные сигналы и состояние приостановки.

## Детальная оценка производительности

${ ./bench/detail.md }
