# hio_mock

Детерминисани хаос бекенд hio, који једнојнучној петљи догађаја обезбеђује репродуцибилно убацивање квара, чисто меморијски систем датотека и мрежу, као и ручно напредовани сат. Он смешта подношење, завршетак, отказивање и повраћање операција са завршавањем у истом тестном циклусу, тако да се стазе нултог копирања, позајмљивања буфера и повраћања страница могу вишекратно верификовати без стварног кернела.

## Процена перформанси

${ ./bench.md }

## Ključne karakteristike

- Jednonitno ubacivanje kvara: sve operacije se vrstaju na pokretaču istog nita, a po semenu se ubacuju neredovna završavanja, kratki prenosi, iscrpljenje upravljenih bafera i kasna završavanja.
- Tabela slotova sa paginacijom: `PagedSlab` smešta 64 slota u toku u 4KB stranice; potpuno prazne stranice se oslobađaju pri periodičnom ili ručnom opozivu prema eksponencijalnom pokretnom prosečnom nivou; opoziv podiže `gen_floor`, pa kasna završavanja ne pogrešno pogađaju ponovo iskorišćene slotove.
- Двоспратно нулто копирање: `tcp_send_zc` прво добија завршетак са `MORE`, буфер је и даље држан од стране кернела, затим `NOTIF` буди задатак и враћа исти блок; када задатак буде одбачен, `hio_slab::RawGuard` токен оставља власништво у слоту, ослобађање долази тек када стигне обавештење.
- Поравнање моћи: `cap()` декларисје само способности стварне имплементације, мрежа у меморији нема кернелски TLS описник, па је `ktls` лажно.
- Backend isključivo u memoriji: `MockFs` čuva stablo direktorijuma i sadržaj datoteka, `MockNet` povezuje krajeve tokova pomoću bajtnih petlji; paketna komunikacija podržava grupni prijem i slanje, postepeno otpremanje, slanje i prijem preko povezanih veza (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL i eksplicitne oznake saobraćajne zagušenosti.
- Уношење сигнала у меморијском стању: `SignalState` одржава `MockSignal` праћење преко слободне листе слотова, `inject_signal` и `inject_signal_err` лачкају испоруку и неисправности према битовима сигнала, догађаји се не губе између узастопних `await`-ова, без системских позива и атомских инструкција.
- Ručni sat: `MockClock` ne čita vreme operativnog sistema, testni ciklus ga napreduje po koracima, a pokretač svaki korak fiksno pomera za jedan milisekund.
- Reproducibilno seme: isto `ChaosCfg` seme daje istu sekvencu kvara, a promene brojača i slota stranica mogu se upoređivati korak po korak.

## Raspored fajlova

| Fajl                     | Sadržaj                                                                                                        |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Izvoz modula, svi javni interfejsi se uvoze iz korena paketa.                                                  |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` и насумични ток.                              |
| `src/clock.rs`           | `MockClock` i konstanta nanosekundi po milisekundi.                                                            |
| `src/wake.rs`            | `MockWake`, thread-local prijava buđenja i broj pokretača.                                                     |
| `src/signal.rs`          | `SignalState`, `MockSignal` и слободна листа сигналних слотова.                                |
| `src/topo.rs`            | `MockTopo` i fiksna topologija sa 12 procesora.                                                                |
| `src/fs/`                | `MockFs` — stablo direktorijuma isključivo u memoriji i ručke `MockFile`.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Implementacije u memoriji za `FsExtDriver` i `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` i `MockUnboundSock`.                                    |
| `src/net_ext.rs`         | `NetExtDriver`: podešavanje, ispitivanje i heširani paketi.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simulacije za `ProcSpawnDriver`, `ShmDriver` i `TtyDriver`, kao i `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simulacije za `MountWatchDriver`, `WatchDriver` i `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` i brojači za ubrizgavanje grešaka u ekstenzijama.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, редови операција и асинхрони задаци.                        |
| `examples/mock_chaos.rs` | Potpuna demonstracija: topologija, nula-kopiranje, otkazivanje, fajlovi, izdati baferi, opoziv stranica i sat. |

## Korišćenje i interfejs

```rust
//! Покреће детерминисани хаос бекенд у једном нити: открива симуловану топологију, слаше двоспратним нултим копирањем,
//! отказује будућност док кернел и даље држи буфер, стримира симуловану датотеку у симуловани сокет,
//! позајмљује управљани примајући буфер и сужава 4KB страница слота.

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

/// Семе репродуцибилног тока квара.
const SEED: u64 = 0x5eed_cafe;
/// Оптерећење за демонстрацију нултог копирања.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Оптерећење за упис у симуловану датотеку.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Оптерећење за улаз у управљано примање.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Број наносекунди за једну симуловану милисекунду.
const NS_PER_MS: u64 = 1_000_000;
/// Број слотова поднетих у демо сужавања страница, више од две 4KB странице.
const BURST_CNT: usize = 130;

/// Поллира `fut` између корака циклуса, до завршетка.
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

/// Исписује топологију са 12 CPU, два чвора и једно распоређивање на језгро.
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

/// Извршава двоспратно нулто копирање и враћа исти блок буфера.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Прва фаза: кернел испоручује `MORE` и задржава буфер.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Друга фаза: `NOTIF` буди будућност и враћа исти блок буфера.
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

/// Одбацује будућност нултог копирања док кернел и даље држи буфер.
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

  // Будућност је нестала, али слот и даље држи буфер.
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

/// Уписује у симуловану датотеку, резервише простор и стримира је у симуловани сокет.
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

/// Позајмљује управљани примајући буфер и трпи инжирано исцрпљивање.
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

/// Испуњава неколико страница слотова, затим враћа слободне странице алокатору.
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
  // Чека да касни завршетак повраћене странице стигне и буде одбачен.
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

/// Чита два сата и ручно напредује време draјвера.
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

/// Исписује бројаче које хаос инжењ прикупља.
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

Potpuno izvršivi prikaz dat je u [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Interfejs

### Pokretač i platforma

`MockPlatform` implementira `Platform`: `probe_topo` vraća `MockTopo`, `new_driver` vraća pokretač i handle buđenja; asocirani tipovi `Topo`, `Wake` i `Driver` su redom `MockTopo`, `MockWake` i `MockDriver`.

`MockDriver` drži stanje celog testnog ciklusa i može se koristiti samo u nitu koji ga je kreirao.

- `new` / `with_chaos`: на основу `DriverCfg` креира мирни драјвер или драјвер са експлицитном конфигурацијом хаоса; оба враћају `Rc<Self>` и `MockWake`. Неважећу геометрију `DriverCfg` одбија се као `InvalidInput` пре регистрације било каквог стања драјвера.
- `tick`: prenosi privremeni red u listu operacija u toku i napreduje jedan korak, vraća broj operacija završenih u ovom koraku.
- `advance_clock` / `now_ns`: ručno napreduje ili čita simulišano vreme.
- `chaos_stat`: preuzima snapshot brojača.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: broj slotova u toku, broj 4KB stranica, početna generacija i kumulativno opozivene stranice.
- `raw_wait_slot_cnt`: изворни број слотова за чекање на спремност; нула означава да нема протека слотова.
- `tcp_pair` / `uds_pair`: kreira povezani par strujnih krajnjih tačaka.
- `set_direct_io`: бира се прихвата ли улагање без буфера.
- `take_wake_cnt` / `take_wake_record`: čitaju i brišu lokalne zapise buđenja; drugi u istom trenutku vraća poslednje izvorno jezgro registrovano u vlasničkom nitu putem `wake_from_core`.
- Implemetira `Clock`: `now_ns` prosleđuje na simulirani sat.
- Имплементира `IoDriver`: `flush_submit` премешта стагнциони ред, `submit_wait` напредује за један виртуелни корак и игнорише `timeout`, `reclaim_idle` одмах повраћа слободне странице, `local_wake` враћа ручак за буђење који указује на ову петљу. mock не паркира стварне нити: мрежно и датотекарско стање припадају власничкој нити, између два корака нема спољашњег извора који би завршио операцију; даљинско буђење само `unpark`-ује власничку нит, мораш стварно park-овати да бисте то примијетили. Стварно блокирање би разбилио детерминисаност и спречио Miri да провери, па семантику чекања треба да позивач поллира завршетке и поново напредује, не може се схватити као блокирајућа семантика кернелског `submit_wait`.
- Istovremeno implementira `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` i `FsDriver`, ubacujući fajl i soket zahteve u istu listu operacija u toku.

### Haotična konfiguracija i brojači

`ChaosCfg` opisuje stopu kvara; procentualna polja se pri podešavanju preko `with_*` metoda ograničavaju na 100.

- `seed`: seme reproducibilnog slučajnog toka.
- `reorder_pct`: procenat neredovnih završavanja.
- `short_io_pct`: procenat prekinutih prenosa.
- `short_max_len`: maksimalan broj bajtova kratkog prenosa.
- `enobufs_pct`: procenat neuspešnih dodela upravljenih bafera.
- `zc_notif_delay_max`: maksimalan broj taktnih ciklusa kašnjenja pre zero-copy obaveštenja; tip garantuje da je vrednost različita od nule.
- `stale_cqe_pct`: procenat kasnih završavanja koja se ostavljaju.
- `reclaim_every_tick`: na svaka koliko taktova se opoziva slobodne stranice; nula znači isključeno.
- `new`: mirna konfiguracija, ne ubacuje kvar; `Default` je ekvivalentno `new(0)`.
- `stress`: visokointenzivna konfiguracija, nered 40%, kratki prenos 35%, limit kratkog prenosa 64 bajta, iscrpljenost 15%, kašnjenje notifikacije 3 takta, kasno 30%, opoziv na svakih 16 taktova.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: pojedinačno prekrivaju odgovarajuća polja.

`ChaosStat` чува бројаче: `submit_cnt` број поднесака, `complete_cnt` број завршетака, `reorder_cnt` број проређивања, `short_io_cnt` број кратких трансфера, `enobufs_cnt` број исцрпљивања (и исцрпљивање пула и инжирано се рачунају), `zc_more_cnt` број првих завршетака са `MORE`, `zc_notif_cnt` број обавештајних завршетака, `cancel_cnt` број одбаčenih задатака у току, `orphan_drop_cnt` број ослобођених орфан слотова (орфан слотови ослобођени при завршетку и неусвојени крајеви ослобођени при деструкцији у било којој нити се рачунају), `stale_cqe_injected_cnt` број инжираних касних завршетака, `stale_cqe_ignored_cnt` број одбачених касних завршетака, `reclaim_page_cnt` број повраћених страница.

`is_enobufs` одређује да ли је грешка инжирано исцрпљивање: класификована као `OutOfMemory`, а системски код је једнак инжираном маркеру `105`. Вредност грешке не алокује меморију, исцрпљивање пула и инжирано исцрпљивање враћају исту грешку.

### Topologija

`MockTopo` simulira 2 čvora sa nekonzistentnim pristupom memoriji, svaki čvor ima 2 performantna i 2 energijski efikasna jezgra, svako performantno jezgro ima 2 hiper-threadska braća, ukupno 12 logičkih procesora.

- `new` / `with_cpu_li` / `Default`: gradi default topologiju, ili gradi po listi procesora koju je pozivatelj dao.
- `reset_pin`: briše zapis vezivanja jezgra za trenutni nit.
- `Topology`: `probe` vraća fiksnu topologiju, `allowed_cpu_li` daje listu procesora, `pin_current` beleži trenutni procesor, `pin_verify` verifikuje zapis.

### Buđenje

`MockWake` je handle za buđenje između nitova, implementira `RemoteWake`.

- `wake` / `wake_from_core`: u vlasničkom nitu akumulira brojač, `wake_from_core` takođe beleži izvorno jezgro; u drugom nitu oba pozivaju samo `Thread::unpark`, ne menjaju registraciju.
- Buđenje koje stigne nakon uništenja pokretača ne regeneriše registarski stav, thread-local registracija ne ostaje zadržana.
- `MockDriver::take_wake_record` čita i briše brojač i poslednje izvorno jezgro; `take_wake_cnt` vraća samo brojač, ali isto briše taj zapis.

### Sat

`MockClock` je monoton sat koji ne čita vreme operativnog sistema.

- `new`: zaustavljen na nultom trenutku.
- `now_ns` / `tick_cnt`: trenutni broj nanosekundi i izvedenih koraka.
- `advance` / `advance_ns`: napreduje po vremenskom intervalu ili broju nanosekundi, zasićeno sabiranje.
- `step_tick`: napreduje za dato broj nanosekundi i uvećava broj koraka za jedan.
- `Clock::now_ns`: isto imeni kao sopstvena metoda, prosleđuje na isto čitanje.

### Fajlsistem

`MockFs` je čista u memoriji implementacija iza `FsDriver`: koreni direktorijum je `/`, putanje se seku po `/` i `\` i rešavaju `.` i `..`, svaki otvoreni fajl odgovara jednom handle, lista direktorijuma sortirana je po imenu. `MockFile` je handle sa brojem, implementira `Debug`.

- При отварању проверавају се `direct`, `create`, `create_new` и `truncate`; родитељски пут мора бити директоријум, а при ексклузивном креирању већ заузето име (укључујући вешајуће симболичке линкове) враћа `AlreadyExists`, при чему се завршни симболички линк не прати.
- Отварање само за дописивање одмах даје права на писање, а подаци се увек смештају на крај датотеке; за нову датотеку користе се битови дозвола које прослеђује позивалац, без примене домаћег umask-а; поновно отварање не мења постојеће дозволе.
- Читање и писање проверавају дозволе према режиму изабраном при отварању; дописивање смешта податке на крај датотеке; неупражњен запис проширује датотеку нулама; празан запис враћа нулу, а дужина и временска ознака остају непромењени; `file_alloc` само резервише капацитет; `file_set_len` мења дужину; дужине које превазилазе адресни простор одбијају се, а неуспех резервације враћа грешку недостатка меморије.
- Регистровани изворни дескриптори задржавају режим отварања и inode из времена регистрације све док inode постоји; могу се преузети само једном, а затварање након преузимања ослобађа претходну референцу.
- Operacije direktorijuma pokrivaju kreiranje, rekurzivno kreiranje, brisanje fajla, brisanje praznog direktorijuma, preimenovanje, sinhronizaciju direktorijuma i listanje; koreni direktorijum se ne može obrisati niti preimenovati, preimenovanje ne sme da pomere direktorijum u sopstveno podstablo.
- Situacije poput putanje koja nije validan UTF-8, opsega koji prevazilazi adresni prostor, direktorijuma koji nije prazan mapiraju se na odgovarajuću `io::ErrorKind`.

Асоцијативни тип `File` од `FsDriver` је `MockFile`, методе обухватају `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, као и `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` u `SendFileDriver` čita zadati opseg iz simuliranog fajla i piše na strujnu krajnju tačku, vraća stvarni broj bajtova.

### Pool bafera i soketi

`MockBufPool` kreira ga `NetDriver::buf_pool_new`, čuva fiksni broj nule inicijalizovanih blokova.

- `total_cap` / `buf_len` / `free_cnt`: ukupan broj blokova, broj bajtova po bloku i trenutno slobodan broj.
- Неуспех узимања блока пријављује `ENOBUFS`, инжирано исцрпљивање иде на исту грешку; `buf_acquire` и сваки управљани примајући пут деле исти инжиран бројач, па исцрпљивање пула за UDP управљано примање у mock-у је исто видљиво.
- `MockManagedBuf` je izdati blok: `as_slice` daje inicijalizovani prefiks, `cap` daje kapacitet celog bloka, implementira `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` i `SetLen`; pri rastvaranju vraća blok u pool.

`MockSock` је рука сокета регистрована на draјверу. `MockUnboundSock` је рука коју је draјвер отворио али још није предао петљи догађаја; `sock_adopt` проверава draјвер и власничку нит, туђа рука пријављује `Unsupported`; већ прихваћени али неусвојени рука, без обзира на деструкцију у овој или drugoj нити, уписује број краја у заједнички ред ослобађања draјвера, који ga ослобађа у следећем кораку, у складу са `Send` и линеарним уговором власништва за `UnboundSock`.

Metode `NetDriver` su `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` i `sock_close`; dve metode za preuzimanje standardnih socketa vraćaju `Unsupported`.

`TcpDriver` преписује `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`; `tcp_connect_with` прво успоставља везу, затим шаље садржај бафера. Везе примљене на wildcard слушању користе одредиште дијала клијента као локалну адресу, а када се привремене порте потроше, везивање враћа `AddrInUse`. Извршавање `accept` на стрим сокету на којем није позван `listen` завршава се са `InvalidInput`.

`UdpDriver` pokriva `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` i `udp_send_gso`, a tu su i neblokirajući `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` i `try_send_gso`. `udp_recv_meta_from` i grupne putanje prijavljuju iste metapodatke: `len` ne premašuje kapacitet prihvatnog bafera, `truncated` označava da je paket skraćen, dok se veličina segmenata i ECN bitovi ostavljaju nepromenjenim; podrazumevani `udp_recv_managed_from` uzima blokove pomoću `buf_acquire` i deli iscrpljivanje sa drugim blokovima uzimanim putem upravljanja. Podrazumevana veličina tereta po segmentu iznosi 1472 bajta, a privremene porte za pakete dodeljuju se počevši od 50000; kada se iscrpe, bind prijavljuje `AddrInUse`.

`UdsDriver` pokriva `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`; tabela putanja za poslušanje garantuje da se ista putanja može vezati samo jednom, lokalna adresa je predstavljena nepoznatom adresom.

### Проширена хаотска симулација

- `ExtChaosCfg` и `ExtChaosStat`: уносе прелив праћења директоријума (`watch_overflow_pct`), неред (`watch_reorder_pct`), конфликт бајтовских кључева (`lock_conflict_pct`), ограничење квоте UDS ручке (`handle_quota_cap`) и усеченост контролних порука (`cmsg_trunc_pct`).
- Покривање уговора: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (иноте, тврде везе, симболичке везе, опсегни кључеви, временске ознаке и векторско читање/писање), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` и `TtyDriver`, сви чувају једноговезност без системских позива и усклађени су са строгим Miri проверама.
- Odgovarajuće ručke: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` vraća `MockSpawnRecord` za navedeni pid, koji beleži program, parametre, okruženje, radni direktorijum, nasleđene ručke, isporučene signale i status suspendovanosti.

## Детаљи процене перформанси

${ ./bench/detail.md }
