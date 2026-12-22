# hio_mock

Deterministický chaos backend hio pro událostní smyčku jednoho jádra poskytuje reprodukovatelné vpravování poruch, čistě paměťový souborový systém a síť a ručně posouvané hodiny. Podání, dokončení, zrušení a zotavení dokončovacích operací se odehrává ve stejné testovací smyčce, což umožňuje opakovaně ověřovat cesty zero-copy, zapůjčování bufferů a zotavení stránek bez skutečného jádra.

## Hodnocení výkonu

${ ./bench.md }

## Hlavní vlastnosti

- Injekce závad na jediném jádru: všechny operace se frontují v ovladači na jednom vlákně; podle seedu se injektují dokončení v nepořadí, zkrácené přenosy, vyčerpání spravovaných bufferů a opožděná dokončení.
- Paggovaná tabulka slotů: `PagedSlab` ve 4 KB stránkách hostí 64 in-flight slotů; zcela prázdné stránky se uvolňují podle hladiny exponenciálně posunuté střední při pravidelném či ručním uvolňování; uvolnění posunuje `gen_floor`, takže opožděné dokončení nenasadí recyklovaný slot.
- Dvoufázové zero-copy: `tcp_send_zc` nejprve přijme dokončení s `MORE`, buffer je stále držán jádrem, teprve `NOTIF` probudí úlohu a vrátí stejný block; když je úloha zahodena, token `hio_slab::RawGuard` nechá vlastnictví ve slotu, uvolnění nastane až po příjmu oznámení.
- Srovnání funkcí: `cap()` deklaruje pouze schopnosti skutečné implementace, paměťová síť nemá jádrový TLS deskriptor, proto je `ktls` nepravdivé.
- Čistě paměťový backend: `MockFs` ukládá strom adresářů a obsah souborů, `MockNet` propojuje streamové koncové body pomocí kruhového bufferu bajtů; datagramy podporují hromadové odesílání a příjem, offload segmentace, odesílání a příjem na zavedeném spojení (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL a bit explicitního oznámení congest (ECN).
- Signálová injekce v paměti: `SignalState` pomocí volného seznamu slotů udržuje naslouchání `MockSignal`, `inject_signal` a `inject_signal_err` podle signálové bitmapy zapamatují doručení i poruchy, mezi po sobě jdoucím `await` se neztrácejí žádné události, není potřeba systémových volání ani atomárních instrukcí.
- Ruční hodiny: `MockClock` nečte systémový čas; posouvá se krok za krokem testovací smyčkou, ovladač posune pevně o jeden milisekundu na každý krok.
- Reprodukovatelnost podle seedu: stejný seed `ChaosCfg` generuje tutéž posloupnost závad; počítadla i změny slotových stránek lze porovnávat krok za krokem.

## Struktura souborů

| Soubor                   | Obsah                                                                                                 |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Exporty modulů; veřejné rozhraní se importuje z kořene balíčku.                                       |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` a náhodné proudy.                              |
| `src/clock.rs`           | `MockClock` a konstanta nanosekund na milisekundu.                                                    |
| `src/wake.rs`            | `MockWake`, vláknomístní registrace probuzení a číslo ovladače.                                       |
| `src/signal.rs`          | `SignalState`, `MockSignal` a volný seznam signálových slotů.                                |
| `src/topo.rs`            | `MockTopo` a pevné uspořádání 12 procesorů.                                                           |
| `src/fs/`                | Čistě paměťový strom adresářů `MockFs` a popisovař `MockFile`.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Paměťová implementace `FsExtDriver` a `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` a `MockUnboundSock`.                           |
| `src/net_ext.rs`         | ladění, proglédávání a hasheované datagramy `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | simulace `ProcSpawnDriver`, `ShmDriver` a `TtyDriver`, a také `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | simulace `MountWatchDriver`, `WatchDriver` a `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` a počítadla rozšířené injektáže selhání.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, fronty operací a různé asynchronní úlohy.                        |
| `examples/mock_chaos.rs` | Kompletní ukázka: topologie, zero-copy, zrušení, soubory, půjčené buffery, uvolnění stránek a hodiny. |

## Použití a rozhraní

```rust
//! Řízení deterministického chaos backendu na jediném vláknu: průzkum simulační topologie, dvoufázové zero-copy odesílání,
//! zrušení future, zatímco jádro stále drží buffer, proudové posílání simulačního souboru do simulačního socketu,
//! zapůjčení spravovaného přijímacího bufferu a změnění 4KB slotových stránek.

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

/// Semeno pro reprodukovatelný proud poruch.
const SEED: u64 = 0x5eed_cafe;
/// Zátěž pro ukázku zero-copy.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Zátěž pro zápis do simulačního souboru.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Zátěž pro vložení do spravovaného příjmu.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Počet nanosekund jednoho simulačního milisekundy.
const NS_PER_MS: u64 = 1_000_000;
/// Počet odeslaných slotů v ukázce změnění stránek, přesahuje dvě 4KB stránky.
const BURST_CNT: usize = 130;

/// Překlikává `fut` mezi kroky smyčky, dokud nedojde ke dokončení.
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

/// Vypíše topologii 12 CPU a dvou uzlů a jedno umístění jádra.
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

/// Provede dvoufázové zero-copy odeslání a vrátí stejný buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // První fáze: jádro dodá `MORE` a buffer ponechá.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Druhá fáze: `NOTIF` probudí future a vrátí stejný buffer.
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

/// Zahodí zero-copy future, zatímco jádro stále drží buffer.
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

  // Future již neexistuje, ale slot stále drží buffer.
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

/// Zapis do simulačního souboru, rezervace prostoru a proudové poslaní do simulačního socketu.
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

/// Zapůjčí spravovaný přijímací buffer a toleruje vpravené vyčerpání.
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

/// Zaplní několik slotových stránek a vrátí volné stránky alokátoru.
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
  // Čeká na pozdní dokončení zotavených stránek, které bude zahodeno.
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

/// Načte dvě hodiny a ručně posune čas řidiče.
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

/// Vypíše počítadla shromážděná chaos engine.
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

Úplně funkční ukázku najdete v [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Rozhraní

### Ovladač a platforma

`MockPlatform` implementuje `Platform`: `probe_topo` vrací `MockTopo`, `new_driver` vrací ovladač a úchyt probuzení; asociační typy `Topo`, `Wake` a `Driver` jsou postupně `MockTopo`, `MockWake` a `MockDriver`.

`MockDriver` drží stav celé testovací smyčky a lze s ním pracovat pouze ve vláknu, kde byl vytvořen.

- `new` / `with_chaos`: Vytvoří klidný ovladač podle `DriverCfg` nebo ovladač s explicitní konfigurací chaosu; obě varianty vrátí `Rc<Self>` a `MockWake`. Neplatný `DriverCfg` je odmítnut jako `InvalidInput` ještě před registrací jakéhokoli stavu ovladače.
- `tick`: přesune dočasné fronty do in-flight seznamu a posune o jeden krok; vrací počet operací dokončených v tomto kroku.
- `advance_clock` / `now_ns`: ruční posun nebo čtení simulovaného času.
- `chaos_stat`: získá snímek počítadel.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: počet in-flight slotů, počet 4 KB stránek, dolní hranice generace a kumulativní počet uvolněných stránek.
- `raw_wait_slot_cnt`: Počet původních slotů pro čekání na připravenost; hodnota nula znamená, že nedošlo k žádnému úniku slotů.
- `tcp_pair` / `uds_pair`: vytvoří pár připojených streamových konců.
- `set_direct_io`: určuje, zda se přijímá otevření bez bufferu.
- `take_wake_cnt` / `take_wake_record`: přečte a vynuluje místní záznam probuzení; druhý vrací i poslední zdrojové jádro zaregistrované v majitelském vlákně přes `wake_from_core`.
- Implementuje `Clock`: `now_ns` předává simulovaným hodinám.
- Implementace `IoDriver`: `flush_submit` přesouvá dočasnou frontu, `submit_wait` posune jen jeden virtuální krok a ignoruje `timeout`, `reclaim_idle` ihned zotaví volné stránky, `local_wake` vrátí úchyt wake směřující k této smyčce. Mock neparkuje skutečná vlákna: síťový i souborový stav patří vláknu vlastníka, mezi dvěma kroky není externí zdroj, který by operaci dokončil; vzdálené wake jen `unpark` vlákno vlastníka, k observaci je nutné skutečné parkování. Skutečné zablokování by navíc rozbili determinismus a znemožnily Miri inspekci, proto sémantika čekání vyžaduje od volajícího překlikávání dokončení a další posouvání, nelze ji chápat jako blokovací sémantiku jádrového `submit_wait`.
- Zároveň implementuje `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` a `FsDriver`; požadavky na soubory i sokety se frontují do stejného in-flight seznamu.

### Chaosová konfigurace a počítadla

`ChaosCfg` popisuje míry závad; procentní pole se při nastavení metodami `with_*` ořezá na 100.

- `seed`: seed reprodukovatelného náhodného proudu.
- `reorder_pct`: procento dokončení v nepořadí.
- `short_io_pct`: procento zkrácených přenosů.
- `short_max_len`: maximální délka zkráceného přenosu v bytech.
- `enobufs_pct`: procento selhání alokace spravovaných bufferů.
- `zc_notif_delay_max`: maximální počet časových kliců zpoždění před oznámením s nulovou kopií; typ zaručuje nenulovou hodnotu.
- `stale_cqe_pct`: procento ponechaných opožděných dokončení.
- `reclaim_every_tick`: interval úderů mezi uvolněními volných stránek; nula znamená vypnuto.
- `new`: klidová konfigurace bez injectovaných závad; `Default` je ekvivalentní `new(0)`.
- `stress`: intenzivní konfigurace – nepořadí 40 %, zkrácené přenosy 35 %, limit zkrácených 64 B, vyčerpání 15 %, opoždění oznámení 3 údery, opožděná dokončení 30 %, uvolnění každých 16 úderů.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: průchodné přepsání příslušných polí.

`ChaosStat` ukládá počítadla: `submit_cnt` počet odeslání, `complete_cnt` počet dokončení, `reorder_cnt` počet přestavování, `short_io_cnt` počet krátkých přenosů, `enobufs_cnt` počet vyčerpání (připočítá se vyčerpání poolu i injektované vyčerpání), `zc_more_cnt` počet prvních dokončení s `MORE`, `zc_notif_cnt` počet oznámených dokončení, `cancel_cnt` počet zahoditých úloh v letu, `orphan_drop_cnt` počet uvolněných sirotčích slotů (připočítají se sirotčí sloty uvolněné při dokončení i neosvojené koncové body uvolněné při destrukci v libovolném vláknu), `stale_cqe_injected_cnt` počet injektovaných pozdních dokončení, `stale_cqe_ignored_cnt` počet zahoditých pozdních dokončení, `reclaim_page_cnt` počet zotavených stránek.

`is_enobufs` určuje, zda je chyba injektované vyčerpání: klasifikována jako `OutOfMemory` a systémový kód se rovná injektované značce `105`. Hodnota chyby je nulové alokace, vyčerpání poolu i injektované vyčerpání vrací stejnou chybu.

### Topologie

`MockTopo` simuluje 2 uzly s nekonzistentním přístupem k paměti; každý uzel má 2 výkonnostní jádra a 2 jádra úsporný režim, každé výkonnostní jádro má 2 superthreadové sourozence – celkem 12 logických procesorů.

- `new` / `with_cpu_li` / `Default`: sestaví výchozí uspořádání nebo uspořádání podle seznamu procesorů zadaného volajícím.
- `reset_pin`: smaže záznam o vázání na jádro v aktuálním vlákně.
- `Topology`: `probe` vrací pevné uspořádání, `allowed_cpu_li` poskytuje seznam procesorů, `pin_current` zaznamená aktuální procesor, `pin_verify` ověří záznam.

### Probuzení

`MockWake` je mezivlákní úchyt probuzení, implementuje `RemoteWake`.

- `wake` / `wake_from_core`: v majitelském vlákně přičítají počítadlo, `wake_from_core` navíc zaznamená zdrojové jádro; v jiném vlákně oba volají pouze `Thread::unpark` a registraci nemění.
- Probuzení dorazící po zničení ovladače nereagoví registrovanou položku; vláknomístní registrace se nezastarají.
- `MockDriver::take_wake_record` přečte a vynuluje počítadlo i poslední zdrojové jádro; `take_wake_cnt` vrátí pouze počítadlo a záznam rovněž vynuluje.

### Hodiny

`MockClock` je monotónní hodiny, které nečtou systémový čas.

- `new`: zastaví na nule.
- `now_ns` / `tick_cnt`: aktuální počet nanosekund a provedených kroků.
- `advance` / `advance_ns`: posun o časový interval nebo počet nanosekund, se saturačním sčítáním.
- `step_tick`: posune zadaný počet nanosekund a přičte jeden krok.
- `Clock::now_ns`: stejné pojmenování jako vnitřní metoda, předává na tentýž odčít.

### Souborový systém

`MockFs` je čistě paměťová implementace za `FsDriver`: kořenový adresář je `/`, cesty se dělí na `/` i `\` a řeší se `.` a `..`, každý otevřený soubor odpovídá jednomu popisovači, výpis adresářů je seřazen abecedně. `MockFile` je číslovaný popisovač, implementuje `Debug`.

- Při otevření se ověřují `direct`, `create`, `create_new` a `truncate`; nadřazená cesta musí být adresář. Při exkluzivním vytvoření se pro již obsazený název (včetně visících symbolických odkazů) vrátí `AlreadyExists` a koncový odkaz se nesleduje.
- Otevření pouze pro připojování automaticky uděluje práva k zápisu a zápisy vždy končí na konci souboru. Nově vytvořené soubory používají práva předaná volajícím bez aplikace umasku hostitelského systému; opětovné otevření stávajícího souboru jeho práva nemění.
- Při čtení a zápisu se práva ověřují podle režimu nastaveného při otevření. Zápisy v režimu připojování končí na konci souboru. Neprázdný zápis soubor prodlouží až po požadovanou délku; prázdný zápis vrátí nulu a délku i časové razítko ponechá beze změny. `file_alloc` pouze rezervuje kapacitu; `file_set_len` upraví délku. Délky přesahující adresní prostor jsou odmítnuty a selhání rezervace vrátí stav nedostatku paměti.
- Registrované původní descriptory si zachovávají režim otevření a existenci inodu z okamžiku registrace. Lze je převzít pouze jednou a jejich uzavření po převzetí uvolní původní reference.
- Adresářové operace pokrývají vytvoření, rekurzivní vytvoření, smazání souboru, smazání prázdného adresáře, přejmenování, synchronizaci adresáře a výpis; kořenový adresář nelze smazat ani přejmenovat, přejmenováním nelze přesunout adresář do vlastní podstromu.
- Neplatný UTF-8 v cestě, překročení adresového prostoru, neprázdný adresář atd. se mapují na odpovídající `io::ErrorKind`.

Asociační typ `File` u `FsDriver` je `MockFile`, metody zahrnují `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` a `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` v `SendFileDriver` přečte zadaný rozsah z mock souboru a zapíše ho do streamového konce; vrací skutečný počet přenesených bytů.

### Pool bufferů a sokety

`MockBufPool` vytvoří `NetDriver::buf_pool_new`, uchovává pevný počet nulově inicializovaných bloků.

- `total_cap` / `buf_len` / `free_cnt`: celkový počet bloků, počet bytů na blok a aktuální počet volných.
- Neúspěšné získání bloku hlásí `ENOBUFS`, injektované vyčerpání končí stejnou chybou; `buf_acquire` a jednotlivé spravované příjmové cesty sdílejí stejný injektovaný počítadlový, proto vyčerpání poolu u spravovaného UDP příjmu je v mocku stejně viditelné.
- `MockManagedBuf` je půjčený blok: `as_slice` vrací inicializovanou předponu, `cap` celkovou kapacitu bloku; implementuje `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` a `SetLen`; při destrucci vrátí blok do poolu.

`MockSock` je socket úchyt registrovaný u řidiče. `MockUnboundSock` je úchyt otevřený řidičem, ale ještě nepředaný událostní smyčce; `sock_adopt` ověří řidiče a vlákno vlastníka, cizí úchyt hlásí `Unsupported`; přijaté, ale neosvojené úchyty jsou při destrukci ať už v tomto či jiném vláknu zapíšou číslo koncového bodu do sdílené uvolňovací fronty řidiče, který ho uvolní při dalším kroku, v souladu se smlouvou `Send` a lineárního vlastnictví `UnboundSock`.

Metody `NetDriver` zahrnují `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` a `sock_close`; dvě metody pro přejímání soketů ze standardní knihovny vrací `Unsupported`.

`TcpDriver` přepisuje `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`; `tcp_connect_with` nejprve naváže spojení a poté odešle obsah vyrovnávací paměti. Přijímaná spojení z univerzálního poslouchání používají jako místní adresu cíl, ke kterému se klient připojil; při vyčerpání dočasných portů vrátí vazba `AddrInUse`. Vyvolání acceptu na tokovém soketu, u něhož nebyl volán `listen`, se dokončí jako `InvalidInput`.

`UdpDriver` přepisuje `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` a `udp_send_gso`; kromě toho nabízí neblokovací metody `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` a `try_send_gso`. `udp_recv_meta_from` a dávková cesta hlásí stejná metadata: `len` nepřesahuje kapacitu přijímacího bufferu, značka `truncated` označuje oříznutí datagramu, velikost segmentu i bity ECN se zachovávají beze změny; výchozí `udp_recv_managed_from` získává bloky pomocí `buf_acquire` a sdílí injektáž vyčerpání s ostatními spravovanými bloky. Výchozí velikost segmentované datové nálože je 1472 bajtů, dočasné porty pro datagramy se přidělují od 50000 a při vyčerpání se při vázání vrátí `AddrInUse`.

`UdsDriver` pokrývá `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`; tabulka posluchačů cest zajišťuje, že stejná cesta se váže pouze jednou; lokální adresa se vyjadřuje nezadanou adresou.

### Rozšířená simulace chaosu

- `ExtChaosCfg` a `ExtChaosStat`: příslušně injektují přeplnění naslouchání adresářů (`watch_overflow_pct`), zaměšení pořadí (`watch_reorder_pct`), kolize bytových zámků (`lock_conflict_pct`), strop kvóty UDS úchytů (`handle_quota_cap`) a truncaci řídicích zpráv (`cmsg_trunc_pct`).
- Smlouvy o pokrytí: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, tvrdé odkazy, symbolické odkazy, rozsahové zámky, časová razítka a vektorové čtení/zápis), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` a `TtyDriver`, vše zůstává jednojádrové bez systémových volání a je kompatibilní s přísnými kontrolami Miri.
- Příslušné rukojeti: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` vrací pro daný pid objekt `MockSpawnRecord`, který zaznamenává program, argumenty, prostředí, pracovní adresář, zděděné rukojeti, odeslané signály a stav pozastavení.

## Detail hodnocení výkonu

${ ./bench/detail.md }
